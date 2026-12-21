//! Local stdio client and server, with shared read-only tools for the authenticated HTTP endpoint.
use anyhow::{Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Read, Write},
    path::Path,
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout, Command},
    time::timeout,
};

const LIMIT: u64 = 1024 * 1024;
pub(super) const MODERN: &str = "2026-07-28";
pub(super) const LEGACY: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
pub(super) const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPS: &str = "io.modelcontextprotocol/clientCapabilities";
type Scope<'a> = Option<(&'a Path, &'a str)>;

fn info() -> Value {
    json!({"name":"spacelibre-ssh","version":env!("CARGO_PKG_VERSION")})
}
fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn tool(name: &str, description: &str) -> Value {
    json!({"name":name,"description":description,
        "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"openWorldHint":false}})
}

fn invoke(name: &str, scope: Scope<'_>) -> Result<Value> {
    match (name, scope) {
        ("app_info", _) => Ok(
            json!({"application":info(),"platform":std::env::consts::OS,"arch":std::env::consts::ARCH}),
        ),
        ("ssh_engine", _) => crate::engine::report(),
        ("host_inventory", Some((dir, account))) => {
            let a = crate::accounts::read(dir, account)?;
            ensure!(a.enabled(), "Disabled");
            Ok(json!({"hosts":a.targets}))
        }
        _ => bail!("Unavailable"),
    }
}
pub(super) fn reply(r: Value, scope: Scope<'_>, legacy: &mut bool) -> Option<Value> {
    let id = &r["id"];
    let invalid = || Some(error(id, -32602, "Invalid params"));
    let method = r["method"].as_str()?;
    r.get("id")?;
    if !(id.is_string() || id.is_i64() || id.is_u64()) || r["jsonrpc"] != "2.0" {
        return Some(error(&Value::Null, -32600, "Invalid request"));
    }
    let p = &r["params"];
    if r.get("params").is_some() && !p.is_object() {
        return invalid();
    }
    let meta = &p["_meta"];
    let modern =
        meta.get(VERSION).is_some() || !*legacy && !matches!(method, "initialize" | "ping");
    if modern {
        let Some(version) = meta[VERSION].as_str() else {
            return invalid();
        };
        if !meta[CAPS].is_object() {
            return invalid();
        }
        if version != MODERN {
            let mut e = error(id, -32022, "Unsupported protocol version");
            e["error"]["data"] = json!({"requested":version,"supported":[MODERN]});
            return Some(e);
        }
    }
    let mut result = match method {
        "initialize" if !modern => {
            let Some(wanted) = p["protocolVersion"].as_str() else {
                return invalid();
            };
            if !p["clientInfo"].is_object() || !p["capabilities"].is_object() {
                return invalid();
            }
            *legacy = true;
            let selected = if LEGACY.contains(&wanted) {
                wanted
            } else {
                LEGACY[0]
            };
            json!({"protocolVersion":selected,"capabilities":{"tools":{}},"serverInfo":info()})
        }
        "server/discover" if modern => {
            json!({"supportedVersions":[MODERN],"capabilities":{"tools":{}}})
        }
        "ping" => json!({}),
        "tools/list" => {
            if p.get("cursor").is_some() {
                return invalid();
            }
            let mut tools = vec![
                tool(
                    "app_info",
                    "Report this spacelibre SSH version and platform.",
                ),
                tool(
                    "ssh_engine",
                    "List installed OpenSSH capabilities and built-in defaults without connecting.",
                ),
            ];
            if scope.is_some() {
                tools.push(tool(
                    "host_inventory",
                    "Read the current host grants of the account selected by the operator.",
                ));
            }
            json!({"tools":tools})
        }
        "tools/call" => {
            let Some(name) = p["name"].as_str() else {
                return invalid();
            };
            if p.get("arguments").is_some_and(|v| v != &json!({}))
                || !(matches!(name, "app_info" | "ssh_engine")
                    || (name == "host_inventory" && scope.is_some()))
            {
                return invalid();
            }
            match invoke(name, scope) {
                Ok(data) => {
                    json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data,"isError":false})
                }
                Err(_) => {
                    json!({"content":[{"type":"text","text":"Local resource unavailable"}],"isError":true})
                }
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    if modern {
        result["resultType"] = json!("complete");
        result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":info()});
    }
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
fn line(input: &mut impl BufRead) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    input.take(LIMIT + 1).read_until(b'\n', &mut buf)?;
    ensure!(buf.len() as u64 <= LIMIT, "MCP input exceeds 1 MiB");
    Ok(buf)
}
fn server(scope: Scope<'_>) -> Result<()> {
    let mut legacy = false;
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    loop {
        let buf = line(&mut input)?;
        if buf.is_empty() {
            return Ok(());
        }
        let response = match serde_json::from_slice::<Value>(&buf) {
            Ok(v) if v["method"].is_string() && v["jsonrpc"] == "2.0" => {
                reply(v, scope, &mut legacy)
            }
            Ok(_) => Some(error(&Value::Null, -32600, "Invalid request")),
            Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
        };
        if let Some(v) = response {
            let mut b = serde_json::to_vec(&v)?;
            if b.len() as u64 >= LIMIT {
                b = serde_json::to_vec(&error(&v["id"], -32603, "Response too large"))?;
                ensure!((b.len() as u64) < LIMIT, "ID too long");
            }
            b.push(b'\n');
            out.write_all(&b)?;
            out.flush()?;
        }
    }
}

struct Peer {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    modern: bool,
    id: u64,
    bytes: usize,
}

impl Peer {
    async fn send(&mut self, v: Value) -> Result<()> {
        let mut b = serde_json::to_vec(&v)?;
        b.push(b'\n');
        ensure!((b.len() as u64) <= LIMIT, "Message too large");
        self.input.write_all(&b).await?;
        Ok(())
    }
    async fn request(&mut self, method: &str, mut params: Value) -> Result<Value> {
        self.id += 1;
        if self.modern {
            params["_meta"] =
                json!({(VERSION):MODERN,(CAPS):{},"io.modelcontextprotocol/clientInfo":info()});
        }
        self.send(json!({"jsonrpc":"2.0","method":method,"id":self.id,"params":params}))
            .await?;
        loop {
            let mut b = vec![];
            let n = (&mut self.output)
                .take(LIMIT + 1)
                .read_until(b'\n', &mut b)
                .await?;
            self.bytes += n;
            ensure!(
                n > 0 && n as u64 <= LIMIT && self.bytes <= 8 * LIMIT as usize,
                "MCP disconnected or response limit exceeded"
            );
            let response = serde_json::from_slice::<Value>(&b)?;
            ensure!(response["jsonrpc"] == "2.0", "Invalid MCP response");
            if let Some(method) = response["method"].as_str() {
                if let Some(id) = response.get("id") {
                    let res = if method == "ping" {
                        json!({"jsonrpc":"2.0","id":id,"result":{}})
                    } else {
                        error(id, -32601, "Method not found")
                    };
                    self.send(res).await?;
                }
                continue;
            }
            ensure!(
                response["id"] == self.id
                    && (response["result"].is_object() ^ response["error"]["code"].is_i64()),
                "Unexpected MCP response or ID"
            );
            return Ok(response);
        }
    }
    async fn rpc(&mut self, method: &str, params: Value) -> Result<Value> {
        let mut r = self.request(method, params).await?;
        if let Some(code) = r["error"]["code"].as_i64() {
            bail!("MCP {method} failed ({code})");
        }
        if self.modern {
            ensure!(
                r["result"]["resultType"] == "complete",
                "Unsupported MCP result"
            );
        }
        Ok(r["result"].take())
    }
    async fn handshake(&mut self) -> Result<()> {
        let d = timeout(
            Duration::from_secs(4),
            self.request("server/discover", json!({})),
        )
        .await;
        let capabilities = if let Ok(found) = d {
            let mut found = found?;
            if let Some(code) = found["error"]["code"].as_i64() {
                ensure!(
                    !matches!(code, -32021 | -32022),
                    "MCP version or capabilities incompatible"
                );
                self.modern = false;
                None
            } else {
                let r = &mut found["result"];
                ensure!(
                    r["resultType"] == "complete"
                        && r["supportedVersions"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|s| s == MODERN)),
                    "Incompatible MCP discovery"
                );
                Some(r["capabilities"].take())
            }
        } else {
            self.modern = false;
            None
        };
        let caps = if let Some(c) = capabilities {
            c
        } else {
            let mut r = self
                .rpc(
                    "initialize",
                    json!({"protocolVersion":LEGACY[0],"capabilities":{},"clientInfo":info()}),
                )
                .await?;
            ensure!(
                r["protocolVersion"]
                    .as_str()
                    .is_some_and(|v| LEGACY.contains(&v)),
                "Incompatible legacy MCP version"
            );
            self.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
                .await?;
            r["capabilities"].take()
        };
        ensure!(caps["tools"].is_object(), "Server has no tools");
        Ok(())
    }
    async fn exchange(mut self, call: Option<(&str, Value)>) -> Result<Value> {
        self.handshake().await?;
        if let Some((name, args)) = call {
            let r = self
                .rpc("tools/call", json!({"name":name,"arguments":args}))
                .await?;
            ensure!(r["content"].is_array(), "Invalid tool response");
            return Ok(r);
        }
        let mut tools = vec![];
        let mut p = json!({});
        for _ in 0..64 {
            let r = self.rpc("tools/list", p).await?;
            let Some(items) = r["tools"].as_array() else {
                bail!("Invalid MCP tools")
            };
            ensure!(
                items
                    .iter()
                    .all(|t| t["name"].is_string() && t["inputSchema"].is_object()),
                "Invalid tool schema"
            );
            tools.extend_from_slice(items);
            match r.get("nextCursor") {
                None => return Ok(json!({"tools":tools})),
                Some(Value::String(c)) => p = json!({"cursor":c}),
                _ => bail!("Invalid MCP cursor"),
            }
        }
        bail!("MCP page limit exceeded")
    }
}
async fn client(exe: &str, args: &[String], call: Option<(&str, Value)>) -> Result<()> {
    let path = Path::new(exe);
    ensure!(
        path.is_absolute() && path.is_file(),
        "Supply an absolute executable path"
    );
    #[cfg(windows)]
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("exe")),
        "Use an .exe path"
    );
    let mut cmd = Command::new(path);
    cmd.args(args)
        .env_clear()
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for k in [
        "SystemRoot",
        "ProgramData",
        "WINDIR",
        "TEMP",
        "TMP",
        "HOME",
        "USERPROFILE",
        "LANG",
        "LOCALAPPDATA",
        "XDG_DATA_HOME",
    ] {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    let mut child = cmd.spawn()?;
    let peer = Peer {
        input: child.stdin.take().unwrap(),
        output: BufReader::new(child.stdout.take().unwrap()),
        modern: true,
        id: 0,
        bytes: 0,
    };
    let answer = timeout(Duration::from_secs(30), peer.exchange(call)).await;
    if timeout(Duration::from_millis(500), child.wait())
        .await
        .is_err()
    {
        child.kill().await?;
    }
    let result = answer??;
    println!("{result}");
    ensure!(result["isError"] != true, "MCP tool reported an error");
    Ok(())
}

pub async fn run(args: &[String]) -> Result<()> {
    match args {
        [s] if s == "mcp-server" => server(None),
        [s, d, a] if s == "mcp-server" => {
            let dir = Path::new(d);
            ensure!(crate::accounts::read(dir, a)?.enabled(), "Disabled");
            server(Some((dir, a)))
        }
        [s, exe, rest @ ..] if s == "mcp-list" => client(exe, rest, None).await,
        [s, name, exe, rest @ ..] if s == "mcp-call" => {
            let arg = serde_json::from_slice::<Value>(&line(&mut io::stdin().lock())?)?;
            ensure!(arg.is_object(), "Supply one JSON object on stdin");
            client(exe, rest, Some((name, arg))).await
        }
        _ => bail!(crate::USAGE),
    }
}
