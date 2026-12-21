use crate::{
    services::{https, setting},
    store,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
};
const BASE: &str = "https://api.vanta.com/v1";
fn token(write: bool) -> Result<String> {
    if std::env::var_os("VANTA_ACCESS_TOKEN").is_some() {
        return setting("VANTA_ACCESS_TOKEN");
    }
    let scope = if write {
        "vanta-api.all:read vanta-api.all:write vanta-api.documents:upload"
    } else {
        "vanta-api.all:read"
    };
    let mut r=https().post("https://api.vanta.com/oauth/token").send_json(json!({"client_id":setting("VANTA_CLIENT_ID")?,"client_secret":setting("VANTA_CLIENT_SECRET")?,"grant_type":"client_credentials","scope":scope}))?;
    ensure!(r.status().is_success());
    let result: Value = r.body_mut().read_json()?;
    Ok(result["access_token"]
        .as_str()
        .context("Vanta token")?
        .into())
}
fn id(s: &str) -> Result<&str> {
    ensure!(
        !s.is_empty()
            && s.len() <= 160
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    );
    Ok(s)
}
fn pages(mut fetch: impl FnMut(Option<&str>) -> Result<Value>) -> Result<Vec<Value>> {
    let mut cursor = None;
    let mut data = vec![];
    for _ in 0..100 {
        let page = fetch(cursor.as_deref())?;
        let result = &page["results"];
        data.extend(
            result["data"]
                .as_array()
                .context("Vanta data")?
                .iter()
                .cloned(),
        );
        let info = &result["pageInfo"];
        if !info["hasNextPage"].as_bool().context("Vanta page info")? {
            return Ok(data);
        }
        let next = info["endCursor"].as_str().context("Vanta cursor")?;
        ensure!(!next.is_empty() && Some(next) != cursor.as_deref());
        cursor = Some(next.to_string());
    }
    bail!("More than 100 pages")
}
fn list(path: &str, key: &str) -> Result<Vec<Value>> {
    let agent = https();
    pages(|cursor| {
        let mut req = agent
            .get(format!("{BASE}/{path}"))
            .header("Authorization", format!("Bearer {key}"))
            .query("pageSize", "100");
        if let Some(c) = cursor {
            req = req.query("pageCursor", c)
        }
        let mut r = req.call()?;
        ensure!(r.status().is_success());
        Ok(r.body_mut()
            .with_config()
            .limit(4 * 1024 * 1024)
            .read_json()?)
    })
}
// Aggregate only event counts. No identities, host names, messages or terminal data.
fn summary(dir: &Path) -> Result<Value> {
    let f = File::open(dir.join("audit.jsonl"))?;
    f.lock_shared()?;
    let mut counts = BTreeMap::<String, u64>::new();
    let now = store::now();
    let since = now.saturating_sub(86400);
    for line in BufReader::new(f).lines() {
        let row: Value = serde_json::from_str(&line?)?;
        if (since..=now).contains(&row["time"].as_u64().context("Audit time")?) {
            let event = row["event"].as_str().context("Audit event")?;
            ensure!(
                event.len() <= 64
                    && event
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
            );
            *counts.entry(event.to_string()).or_default() += 1;
        }
    }
    Ok(json!({"from":since,"until":now,"events":counts}))
}
fn multipart(bytes: &[u8], ext: &str, mime: &str) -> Result<(String, Vec<u8>)> {
    let mut rnd = [0u8; 16];
    getrandom::fill(&mut rnd).map_err(|e| anyhow::anyhow!("{e}"))?;
    let b = format!("spacelibre{:032x}", u128::from_ne_bytes(rnd));
    let mut buf=format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"evidence.{ext}\"\r\nContent-Type: {mime}\r\n\r\n").into_bytes();
    buf.extend_from_slice(bytes);
    buf.extend_from_slice(format!("\r\n--{b}\r\nContent-Disposition: form-data; name=\"description\"\r\n\r\nspacelibre SSH evidence\r\n--{b}--\r\n").as_bytes());
    Ok((format!("multipart/form-data; boundary={b}"), buf))
}
pub fn run(dir: &Path, op: &str, args: &[String]) -> Result<()> {
    let out = match (op, args) {
        ("vanta-summary", []) => summary(dir)?,
        ("vanta-tests" | "vanta-documents" | "vanta-report", []) => {
            let key = token(false)?;
            let mut items = list(
                if op == "vanta-documents" {
                    "documents"
                } else {
                    "tests?statusFilter=NEEDS_ATTENTION"
                },
                &key,
            )?;
            if op == "vanta-report" {
                for row in &mut items {
                    let tid = id(row["id"].as_str().context("test ID")?)?;
                    let failing =
                        list(&format!("tests/{tid}/entities?entityStatus=FAILING"), &key)?;
                    row["failingEntities"] = json!(failing);
                }
            }
            json!({"results":{"data":items,"pageInfo":{"hasNextPage":false}}})
        }
        ("vanta-upload", [doc, file]) => {
            let url = format!("{BASE}/documents/{}/uploads", id(doc)?);
            let (bytes, ext, mime) = if file == "--summary" {
                (
                    serde_json::to_vec_pretty(&summary(dir)?)?,
                    "json",
                    "application/json",
                )
            } else {
                let path = Path::new(file);
                let (ext, mime) = match path.extension().and_then(|s| s.to_str()) {
                    Some("pdf") => ("pdf", "application/pdf"),
                    Some("csv") => ("csv", "text/csv"),
                    Some("json") => ("json", "application/json"),
                    Some("png") => ("png", "image/png"),
                    _ => bail!("Choose a PDF, CSV, JSON or PNG"),
                };
                let mut bytes = vec![];
                File::open(path)?
                    .take(16 * 1024 * 1024 + 1)
                    .read_to_end(&mut bytes)?;
                ensure!(!bytes.is_empty() && bytes.len() <= 16 * 1024 * 1024);
                (bytes, ext, mime)
            };
            let (mime, body) = multipart(&bytes, ext, mime)?;
            let key = token(true)?;
            store::audit(dir, "@admin", "vanta.upload.request", doc)?;
            let mut r = https()
                .post(url)
                .header("Authorization", format!("Bearer {key}"))
                .header("Content-Type", mime)
                .send(body.as_slice())?;
            ensure!(r.status().is_success());
            r.body_mut().read_json()?
        }
        ("vanta-submit", [doc]) => {
            let url = format!("{BASE}/documents/{}/submit", id(doc)?);
            let key = token(true)?;
            store::audit(dir, "@admin", "vanta.submit.request", doc)?;
            let r = https()
                .post(url)
                .header("Authorization", format!("Bearer {key}"))
                .send_empty()?;
            ensure!(r.status().is_success());
            json!({"submitted":doc})
        }
        _ => bail!(crate::USAGE),
    };
    store::audit(dir, "@admin", op, "vanta")?;
    println!("{out}");
    Ok(())
}
#[test]
fn report_and_evidence() -> Result<()> {
    let p = pages(|cursor| {
        Ok(if let Some(c) = cursor {
            assert_eq!(c, "p2");
            json!({"results":{"data":[2],"pageInfo":{"hasNextPage":false}}})
        } else {
            json!({"results":{"data":[1],"pageInfo":{"hasNextPage":true,"endCursor":"p2"}}})
        })
    })?;
    assert_eq!(p, vec![json!(1), json!(2)]);
    assert!(
        pages(|_| Ok(
            json!({"results":{"data":[],"pageInfo":{"hasNextPage":true,"endCursor":"same"}}})
        ))
        .is_err()
    );
    let d = tempfile::tempdir()?;
    store::audit(d.path(), "alice", "login", "hidden-host")?;
    let s = summary(d.path())?.to_string();
    assert!(!s.contains("alice") && !s.contains("hidden-host") && s.contains("login"));
    let (mime, b) = multipart(s.as_bytes(), "json", "application/json")?;
    let wire = String::from_utf8(b)?;
    assert!(
        wire.contains("name=\"file\"")
            && wire.contains(&s)
            && wire.contains(mime.split('=').nth(1).unwrap())
    );
    Ok(())
}
