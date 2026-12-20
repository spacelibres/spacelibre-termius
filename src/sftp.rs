//! One OpenSSH subsystem process per file browser. Binary SFTP never passes
//! through ConPTY, which would transform its bytes as terminal data.
use crate::connection::{Host, ssh};
use crate::i18n::tr;
use anyhow::{Context, Result, bail, ensure};
use russh_sftp::{
    client::SftpSession,
    protocol::{FileAttributes, OpenFlags},
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    fs,
    io::{self, AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
};

pub struct Browser {
    client: SftpSession,
    _process: Child,
}

fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .with_context(|| format!("{} {k}", tr("Missing parameter")))
}

fn leaf(name: &str) -> Result<&str> {
    let special = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    ensure!(
        !name.is_empty()
            && !name.ends_with(['.', ' '])
            && !name.contains(['/', '\\', ':', '<', '>', '|', '"', '?', '*'])
            && !name.chars().any(char::is_control)
            && !matches!(
                special.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            && !((special.starts_with("COM") || special.starts_with("LPT"))
                && special.chars().count() == 4
                && special.ends_with(char::is_numeric)),
        tr("This file name is invalid on Windows.")
    );
    Ok(name)
}

fn join(dir: &str, name: &str) -> Result<String> {
    ensure!(
        dir.starts_with('/') && !dir.contains('\0'),
        tr("The remote folder requires an absolute path.")
    );
    Ok(format!("{}/{}", dir.trim_end_matches('/'), leaf(name)?))
}

async fn list_local(dir: &str) -> Result<Value> {
    let path = if dir.is_empty() {
        PathBuf::from(std::env::var_os("USERPROFILE").context(tr("Missing user directory"))?)
    } else {
        PathBuf::from(dir)
    };
    ensure!(path.is_absolute(), tr("Enter an absolute local path."));
    let mut entries = fs::read_dir(&path).await?;
    let mut rows = vec![];
    while let Some(e) = entries.next_entry().await? {
        let Ok(m) = e.metadata().await else { continue };
        rows.push(json!({"name":e.file_name().to_string_lossy(),"dir":m.is_dir(),"size":m.len(),"link":m.is_symlink()}));
    }
    Ok(json!({"path":path,"parent":path.parent(),"rows":rows}))
}

const LIMIT: u64 = 1_048_576;

impl Browser {
    pub async fn connect(h: &Host) -> Result<Self> {
        let mut command = Command::new(ssh("ssh.exe"));
        command.args(h.args("sftp", None)?).envs(h.helper_env()?);
        Self::open(command).await
    }
    async fn open(mut command: Command) -> Result<Self> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(0x08000000)
            .kill_on_drop(true)
            .spawn()?;
        let channel = io::join(child.stdout.take().unwrap(), child.stdin.take().unwrap());
        let mut stderr = child.stderr.take().unwrap();
        let errors = tokio::spawn(async move {
            let mut message = Vec::new();
            let _ = (&mut stderr).take(16384).read_to_end(&mut message).await;
            let _ = io::copy(&mut stderr, &mut io::sink()).await;
            String::from_utf8_lossy(&message).into_owned()
        });
        let cfg = russh_sftp::client::Config {
            request_timeout_secs: 90,
            ..Default::default()
        };

        let result = tokio::time::timeout(
            Duration::from_secs(95),
            SftpSession::new_with_config(channel, cfg),
        )
        .await?;
        let client = match result {
            Ok(s) => s,
            Err(e) => {
                let _ = child.kill().await;
                let reason = tokio::time::timeout(Duration::from_secs(1), errors)
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .unwrap_or_default();
                bail!("{} · {e} {reason}", tr("SFTP connection failed"))
            }
        };
        client.set_timeout(45);
        Ok(Self {
            client,
            _process: child,
        })
    }
    async fn text(&self, path: &str) -> Result<String> {
        let mut data = Vec::new();
        self.client
            .open(path)
            .await?
            .take(LIMIT + 1)
            .read_to_end(&mut data)
            .await?;
        ensure!(
            data.len() as u64 <= LIMIT && !data.contains(&0),
            tr("Only UTF-8 text up to 1 MiB is supported.")
        );
        Ok(String::from_utf8(data)?)
    }
    pub async fn execute(&self, p: &Value) -> Result<Value> {
        let s = &self.client;
        let action = field(p, "action")?;
        let dir = field(p, "remote")?;
        if action == "local" {
            return list_local(field(p, "local")?).await;
        }
        if action == "list" {
            let path = s
                .canonicalize(if dir.is_empty() { "." } else { dir })
                .await?;
            let mut rows = Vec::new();
            for entry in s.read_dir(path.as_str()).await? {
                let name = entry.file_name();
                let name = name.as_str();
                if matches!(name, "." | "..") {
                    continue;
                }
                let meta = entry.metadata();
                rows.push(json!({"name":name,"dir":meta.is_dir(),"size":meta.size,"link":meta.is_symlink(),
                    "mode":meta.permissions.map(|m|format!("{:03o}",m&0o7777))}));
            }
            let parent = path
                .rsplit_once('/')
                .map(|(d, _)| d)
                .filter(|d| !d.is_empty())
                .unwrap_or("/");
            return Ok(json!({"path":path,"parent":parent,"rows":rows}));
        }
        let name = leaf(field(p, "name")?)?;
        let path = join(dir, name)?;
        let local = || -> Result<PathBuf> {
            let dir = Path::new(field(p, "local")?);
            ensure!(dir.is_absolute(), tr("Invalid local folder"));
            Ok(dir.join(name))
        };
        let new = OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE;
        match action {
            "mkdir" => s.create_dir(path).await?,
            "rename" => s.rename(path, join(dir, field(p, "to")?)?).await?,
            "remove" => {
                if s.symlink_metadata(path.as_str()).await?.is_dir() {
                    s.remove_dir(path).await?
                } else {
                    s.remove_file(path).await?
                }
            }
            "chmod" => {
                let permissions = u32::from_str_radix(field(p, "mode")?, 8)?;
                ensure!(
                    permissions <= 0o777,
                    tr("Permissions must be between 000 and 777.")
                );
                s.set_metadata(
                    path,
                    FileAttributes {
                        permissions: Some(permissions),
                        ..FileAttributes::empty()
                    },
                )
                .await?
            }
            "download" => {
                let mut source = s.open(path).await?;
                let mut dest = fs::File::create_new(local()?)
                    .await
                    .context(tr("The local file already exists or cannot be written."))?;
                let size = io::copy(&mut source, &mut dest).await?;
                dest.sync_all().await?;
                return Ok(json!(size));
            }
            "upload" => {
                let mut source = fs::File::open(local()?).await?;
                let mut dest = s
                    .open_with_flags(path, new)
                    .await
                    .context(tr("The remote file already exists or cannot be written."))?;
                let size = io::copy(&mut source, &mut dest).await?;
                dest.flush().await?;
                dest.close().await?;
                return Ok(json!(size));
            }
            "read" => return Ok(json!(self.text(&path).await?)),
            "write" => {
                let text = field(p, "text")?;
                ensure!(text.len() as u64 <= LIMIT, tr("File too large"));
                let meta = s.symlink_metadata(path.as_str()).await?;
                ensure!(
                    meta.is_regular() && !meta.is_symlink(),
                    tr("Only regular files can be edited.")
                );
                ensure!(
                    self.text(&path).await? == field(p, "original")?,
                    tr("The remote file changed. Please reopen it.")
                );
                let tmp = format!("{path}.spacelibre-{}.tmp", std::process::id());
                let attrs = FileAttributes {
                    permissions: Some(meta.permissions.unwrap_or(0o600) & 0o777),
                    ..FileAttributes::empty()
                };
                let mut f = s
                    .open_with_flags_and_attributes(tmp.as_str(), new, attrs)
                    .await?;
                let result: Result<()> = async {
                    f.write_all(text.as_bytes()).await?;
                    f.flush().await?;
                    f.close().await?;
                    ensure!(
                        s.posix_rename(tmp.as_str(), path).await?,
                        tr("The server does not support atomic replacement. The original file was preserved.")
                    );
                    Ok(())
                }
                .await;
                if result.is_err() {
                    let _ = s.remove_file(tmp).await;
                }
                result?;
            }
            _ => bail!(tr("Unknown file operation")),
        }
        Ok(Value::Null)
    }
}

#[test]
fn refuse_unsafe_names() {
    for n in [
        "", "..", "../bad", r"C:\test", "NUL.txt", "a:b", "LPT1", "bad.",
    ] {
        assert!(join("/home", n).is_err())
    }
    assert_eq!(join("/", "中文 文本.txt").unwrap(), "/中文 文本.txt");
}

#[tokio::test]
#[ignore = "requires python with paramiko and Windows OpenSSH"]
async fn loopback_ssh_sftp() -> Result<()> {
    use tokio::io::AsyncBufReadExt;
    let temp = tempfile::tempdir()?;
    let base = temp.path();
    let mut server = Command::new("python")
        .arg("tests/ssh_fixture.py")
        .arg(base)
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut line = String::new();
    io::BufReader::new(server.stdout.take().unwrap())
        .read_line(&mut line)
        .await?;
    let host = Host {
        port: line.trim().parse()?,
        address: "127.0.0.1".into(),
        user: "test".into(),
        key: base.join("identity").to_string_lossy().into_owned(),
        startup: "echo ready".into(),
        ..Host::default()
    };
    let client = |kind: &str| -> Result<Command> {
        let mut c = Command::new(ssh("ssh.exe"));
        c.current_dir(base).args([
            "-F",
            "NUL",
            "-o",
            "BatchMode=yes",
            "-o",
            "UserKnownHostsFile=known",
            "-o",
            "GlobalKnownHostsFile=NUL",
        ]);
        c.args(host.args(kind, None)?);
        Ok(c)
    };
    let shell = client("ssh")?.output().await?;
    ensure!(
        String::from_utf8_lossy(&shell.stdout).contains("loopback ready"),
        "{}",
        String::from_utf8_lossy(&shell.stderr)
    );
    let b = Browser::open(client("sftp")?).await?;
    let call =
        |action: &str| json!({"action":action,"local":base,"remote":"/","name":"sample.txt"});
    assert_eq!(b.execute(&call("list")).await?["path"], "/");
    let file = base.join("sample.txt");
    let body = "abc\n中文\r\n".repeat(12000);
    fs::write(&file, &body).await?;
    assert_eq!(b.execute(&call("upload")).await?, body.len());
    assert!(b.execute(&call("upload")).await.is_err());
    assert!(b.execute(&call("download")).await.is_err());
    assert_eq!(b.execute(&call("read")).await?, body);
    let mut edit = call("write");
    edit["text"] = json!("changed");
    edit["original"] = json!("stale");
    assert!(b.execute(&edit).await.is_err());
    edit["original"] = json!(body);
    b.execute(&edit).await?;
    fs::remove_file(&file).await?;
    assert_eq!(b.execute(&call("download")).await?, 7);
    assert_eq!(fs::read_to_string(&file).await?, "changed");
    let mut op = call("rename");
    op["to"] = json!("second.txt");
    b.execute(&op).await?;
    op["name"] = op["to"].clone();
    op["action"] = json!("remove");
    b.execute(&op).await?;
    b.execute(&call("mkdir")).await?;
    b.execute(&call("remove")).await?;
    assert_eq!(b.execute(&call("list")).await?["rows"], json!([]));
    drop(b);
    fs::write(base.join("known"), "").await?;
    assert!(!client("ssh")?.output().await?.status.success());
    server.kill().await?;
    Ok(())
}
