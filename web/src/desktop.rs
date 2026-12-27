//! Per-account SSH bookmarks and connection requests. Never a grant source.
pub mod quick;
use crate::{
    Service,
    accounts::{self, Account},
    portal,
    records::{Action, Host, Row, Upload, Visit},
    storage, store,
};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spacelibre_web::Target;
use std::{fs, path::Path};

#[derive(Clone, Default, Serialize, Deserialize)]
struct Book {
    hosts: Vec<Host>,
    history: Vec<Entry>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    key: String,
    date: u64,
    id: String,
    grant: Option<String>,
}
fn key(host: &Host) -> String {
    accounts::hash(&format!(
        "{}:{}:{}",
        host.user,
        host.port,
        host.address.to_ascii_lowercase()
    ))
}

fn endpoint(t: &Target) -> Host {
    Host {
        name: t.name.clone(),
        address: t.address.clone(),
        port: t.port,
        user: t.user.clone(),
    }
}

// Reject a malformed or over-quota upload without invalidating a valid device.
#[derive(Debug)]
struct InvalidUpload;
impl std::fmt::Display for InvalidUpload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Invalid sync upload")
    }
}
impl std::error::Error for InvalidUpload {}

impl Book {
    fn load(path: &Path) -> Result<Self> {
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }

    fn merge(&mut self, uploads: Vec<Upload>) -> Result<bool> {
        self.merge_checked(uploads).context(InvalidUpload)
    }

    fn merge_checked(&mut self, uploads: Vec<Upload>) -> Result<bool> {
        ensure!(
            uploads.len() <= 100 && uploads.iter().map(|u| u.requests.len()).sum::<usize>() <= 300
        );
        let mut changed = false;
        for Upload { host, requests } in uploads {
            ensure!(host.valid());
            let k = key(&host);
            if let Some(existing) = self.hosts.iter_mut().find(|h| h.same(&host)) {
                if existing.name != host.name {
                    existing.name = host.name;
                    changed = true;
                }
            } else {
                ensure!(self.hosts.len() < 100);
                self.hosts.push(host);
                changed = true;
            }
            for r in requests {
                ensure!(
                    spacelibre_web::identifier(&r.id)
                        && r.date > 0
                        && r.date <= (store::now() + 300) * 1000
                );
                if self
                    .history
                    .iter()
                    .any(|e| e.grant.is_none() && e.id == r.id)
                {
                    continue;
                }
                if self.history.len() == 300
                    && self.history.last().is_some_and(|e| e.date >= r.date)
                {
                    continue;
                }
                self.history.push(Entry {
                    key: k.clone(),
                    date: r.date,
                    id: r.id,
                    grant: None,
                });
                changed = true;
            }
        }
        self.trim();
        Ok(changed)
    }

    fn record(&mut self, target: &Target) {
        self.history.push(Entry {
            key: key(&endpoint(target)),
            date: store::now() * 1000,
            id: String::new(),
            grant: Some(target.id.clone()),
        });
        self.trim();
    }
    fn trim(&mut self) {
        self.history.sort_by_key(|e| std::cmp::Reverse(e.date));
        self.history.truncate(300);
    }

    fn rows(&self, account: &Account) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        for t in &account.targets {
            let host = endpoint(t);
            if !rows.iter().any(|r| r.host.same(&host)) {
                rows.push(Row {
                    host,
                    grant: Some(t.id.clone()),
                    local: false,
                    visits: vec![],
                });
            }
        }
        for h in &self.hosts {
            if let Some(r) = rows.iter_mut().find(|r| r.host.same(h)) {
                r.local = true;
            } else {
                rows.push(Row {
                    host: h.clone(),
                    grant: None,
                    local: true,
                    visits: vec![],
                });
            }
        }
        for r in &mut rows {
            let k = key(&r.host);
            for e in &self.history {
                if e.key == k
                    && e.grant.as_ref().is_none_or(|id| {
                        account
                            .targets
                            .iter()
                            .any(|t| t.id == *id && endpoint(t).same(&r.host))
                    })
                {
                    r.visits.push(Visit {
                        date: e.date,
                        web: e.grant.is_some(),
                    });
                }
            }
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.visits.first().map(|e| e.date)));
        rows
    }
}

fn remove(path: &Path) -> Result<()> {
    if path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(())
}

struct Pending {
    proof: String,
    peer: crate::records::Peer,
    expires: u64,
    approved: Option<(String, String)>,
}
type Challenges = std::collections::HashMap<(std::path::PathBuf, String), Pending>;
fn challenges() -> Result<std::sync::MutexGuard<'static, Challenges>> {
    static WAITING: std::sync::LazyLock<std::sync::Mutex<Challenges>> =
        std::sync::LazyLock::new(Default::default);
    let mut entries = WAITING.lock().map_err(|_| anyhow::anyhow!("busy"))?;
    let now = store::now();
    entries.retain(|_, v| v.expires > now);
    Ok(entries)
}

// portal::command holds the account lock and revalidates the session.
pub fn manage(dir: &Path, name: &str, account: &Account, op: &str, code: &str) -> Result<Value> {
    let session = dir.join(format!("device-{name}.json"));
    let data = dir.join(format!("records-{name}.json"));
    match op {
        "pair_approve" | "pair_preview" => {
            ensure!(code.len() == 16);
            let mut pending = challenges()?;
            let key = (dir.to_owned(), code.to_owned());
            ensure!(pending.get(&key).is_some_and(|p| p.approved.is_none()));
            if op == "pair_preview" {
                return Ok(json!(pending[&key].peer));
            }
            store::audit(dir, name, "desktop.approve", "")?;
            pending
                .retain(|(d, _), p| d != dir || p.approved.as_ref().is_none_or(|(n, _)| n != name));
            pending.get_mut(&key).context("challenge")?.approved =
                Some((name.to_owned(), account.fingerprint()?));
            Ok(Value::Null)
        }
        "pair_revoke" | "records_clear" => {
            store::audit(
                dir,
                name,
                if op == "records_clear" {
                    "desktop.clear"
                } else {
                    "desktop.revoke"
                },
                "",
            )?;
            challenges()?
                .retain(|(d, _), p| d != dir || p.approved.as_ref().is_none_or(|(n, _)| n != name));
            remove(&session)?;
            quick::revoke(dir, name)?;
            if op == "records_clear" {
                remove(&data)?;
            }
            Ok(Value::Null)
        }
        "records" => Ok(
            json!({"peer":portal::active(&session,name,account)?,"rows":Book::load(&data)?.rows(account)}),
        ),
        _ => anyhow::bail!("Unknown operation"),
    }
}

// Browser-only accounts also retain their SSH request history. Never block SSH on a corrupt record file.
pub fn record(dir: &Path, name: &str, account: &Account, id: &str) -> Result<()> {
    let _lock = store::lock(dir)?;
    let current = accounts::read(dir, name)?;
    ensure!(current.enabled() && current.fingerprint()? == account.fingerprint()?);
    let target = account
        .targets
        .iter()
        .find(|t| t.id == id)
        .context("grant")?;
    let path = dir.join(format!("records-{name}.json"));
    let mut book = Book::load(&path)?;
    book.record(target);
    store::save(&path, &book)
}

fn handshake(dir: &Path, proof: &str, action: Action, ip: std::net::IpAddr) -> Result<Value> {
    ensure!(proof.len() == 43 && spacelibre_web::identifier(proof));
    let key = (dir.to_owned(), crate::records::pairing_code(proof));
    let digest = accounts::hash(proof);
    {
        let mut pending = challenges()?;
        if let Action::Begin { os } = action {
            let peer = crate::records::Peer { os, ip };
            ensure!(pending.values().filter(|v| v.peer.ip == ip).count() < 16);
            ensure!(pending.len() < 512 && !pending.contains_key(&key));
            pending.insert(
                key,
                Pending {
                    peer,
                    proof: digest,
                    expires: store::now() + 300,
                    approved: None,
                },
            );
            return Ok(json!(peer));
        }
        let entry = pending.get(&key).context("expired")?;
        ensure!(entry.proof == digest);
        if matches!(action, Action::Cancel) {
            pending.remove(&key);
            return Ok(Value::Null);
        }
        if entry.approved.is_none() {
            return Ok(json!({"pending":true}));
        }
    }
    let _lock = store::lock(dir)?;
    let (name, fingerprint, peer) = challenges()?
        .remove(&key)
        .filter(|p| p.proof == digest)
        .and_then(|p| p.approved.map(|(a, f)| (a, f, p.peer)))
        .context("approval")?;
    let account = accounts::read(dir, &name)?;
    ensure!(account.enabled() && account.fingerprint()? == fingerprint);
    let book = Book::load(&dir.join(format!("records-{name}.json")))?;
    store::audit(dir, &name, "desktop.pair", "")?;
    let session = dir.join(format!("device-{name}.json"));
    quick::revoke(dir, &name)?;
    let token = portal::issue(
        &session,
        &name,
        &account,
        crate::remember::MONTH,
        Some(peer),
    )?;
    Ok(json!({"account":name,"session":format!("{name}.{token}"),"rows":book.rows(&account)}))
}

fn exchange(dir: &Path, bearer: &str, action: Action, ip: std::net::IpAddr) -> Result<Value> {
    if matches!(action, Action::Begin { .. } | Action::Poll | Action::Cancel) {
        return handshake(dir, bearer, action, ip);
    }
    if let Action::Quick { os, digest, port } = action {
        return quick::issue_at(dir, bearer, crate::records::Peer { os, ip }, digest, port);
    }
    if let Action::Restore { os, code } = action {
        return quick::restore(dir, bearer, crate::records::Peer { os, ip }, &code);
    }
    match action {
        Action::PersonalLogin {
            os,
            username,
            proof,
        } => {
            return quick::personal::login(
                dir,
                bearer,
                crate::records::Peer { os, ip },
                &username,
                &proof,
            );
        }
        Action::Personal {
            proof,
            enroll,
            entries,
        } => return quick::personal::update(dir, bearer, &proof, enroll, Some(entries)),
        Action::PersonalRemove { proof } => {
            return quick::personal::update(dir, bearer, &proof, false, None);
        }
        _ => {}
    }
    if bearer.starts_with("PC.") {
        return quick::desktop(dir, bearer, action);
    }
    let (name, secret) = bearer.split_once('.').context("bearer")?;
    accounts::account_file(dir, name)?;
    let session = dir.join(format!("device-{name}.json"));
    let path = dir.join(format!("records-{name}.json"));
    let _lock = store::lock(dir)?;
    let (actor, account) = portal::redeem(dir, &session, secret)?;
    ensure!(actor == name);
    if let Action::Sync { hosts } = action {
        let mut book = Book::load(&path)?;
        if book.merge(hosts)? {
            store::audit(dir, name, "desktop.sync", "")?;
            store::save(&path, &book)?;
        }
        return Ok(json!({"account":name,"rows":book.rows(&account)}));
    }
    ensure!(matches!(action, Action::Stop));
    remove(&session)?;
    quick::revoke(dir, name)?;
    store::audit(dir, name, "desktop.stop", "")?;
    Ok(Value::Null)
}

fn source(origin: &str, remote: std::net::IpAddr, h: &HeaderMap) -> Option<std::net::IpAddr> {
    // Only the deployed loopback Caddy proxy owns the forwarded address.
    if origin == "https://termius.spacelibre.cn" && remote.is_loopback() {
        let mut all = h.get_all("x-forwarded-for").iter();
        let ip = all.next()?.to_str().ok()?.parse().ok()?;
        return all.next().is_none().then_some(ip);
    }
    Some(remote)
}

pub async fn http(
    State(s): State<Service>,
    axum::extract::ConnectInfo(remote): axum::extract::ConnectInfo<std::net::SocketAddr>,
    h: HeaderMap,
    Json(action): Json<Action>,
) -> Response {
    let Some(ip) = source(&s.origin, remote.ip(), &h) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if h.contains_key(header::ORIGIN) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(bearer) = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(str::to_owned)
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match storage(move || exchange(&s.dir, &bearer, action, ip)).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(e) if e.is::<InvalidUpload>() => StatusCode::UNPROCESSABLE_ENTITY.into_response(),
        Err(e)
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.kind() != std::io::ErrorKind::NotFound) =>
        {
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
        Err(_) => StatusCode::FORBIDDEN.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::{Os, pairing_code};

    #[test]
    fn only_trust_single_proxy_ip_on_the_deployed_origin() {
        let origin = "https://termius.spacelibre.cn";
        let local = "127.0.0.1".parse().unwrap();
        let mut headers = HeaderMap::new();
        assert_eq!(source(origin, local, &headers), None);
        headers.insert("x-forwarded-for", "2001:db8::1".parse().unwrap());
        assert_eq!(source("http://127.0.0.1", local, &headers), Some(local));
        assert_eq!(
            source(origin, local, &headers),
            Some("2001:db8::1".parse().unwrap())
        );
        headers.append("x-forwarded-for", "192.0.2.8".parse().unwrap());
        assert_eq!(source(origin, local, &headers), None);
        headers.insert("x-forwarded-for", "192.0.2.1, 127.0.0.1".parse().unwrap());
        assert_eq!(source(origin, local, &headers), None);
        assert!(
            serde_json::from_value::<Action>(
                json!({"op":"begin","os":"Windows","ip":"192.0.2.99"})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<Action>(
                json!({"op":"begin","os":"Linux","hostname":"private"})
            )
            .is_err()
        );
    }

    #[test]
    fn paired_metadata_is_scoped_revocable_and_idempotent() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let d = tmp.path();
        let ip = "192.0.2.100".parse()?;
        let mut a = Account::new_token("fixture");
        a.targets.push(Target {
            id: "dev".into(),
            name: "Grant".into(),
            address: "Dev.invalid".into(),
            user: "dev".into(),
            port: 22,
        });
        let path = accounts::account_file(d, "user")?;
        store::save(&path, &a)?;
        let proof = "a".repeat(43);
        let code = pairing_code(&proof);
        let call = |token: &str, op: Action| exchange(d, token, op, ip);
        let begin = || call(&proof, Action::Begin { os: Os::Windows });
        let manage_user = |op: &str| manage(d, "user", &a, op, &code);
        assert_eq!(begin()?, json!({"ip":"192.0.2.100","os":"Windows"}));
        assert_eq!(call(&proof, Action::Poll)?["pending"], true);
        assert!(call(&code, Action::Poll).is_err());
        assert_eq!(manage_user("pair_preview")?["ip"], "192.0.2.100");
        manage_user("pair_approve")?;
        assert!(manage_user("pair_approve").is_err());
        let pair = call(&proof, Action::Poll)?;
        assert!(call(&proof, Action::Poll).is_err());
        let token = pair["session"].as_str().unwrap();
        assert!(
            call(
                &format!("other.{}", token.split_once('.').unwrap().1),
                Action::Stop
            )
            .is_err()
        );
        let upload = || {
            serde_json::from_value::<Action>(json!({"op":"sync","hosts":[
          {"host":{"name":"PC","address":"dev.invalid","user":"dev","port":22},"requests":[{"id":"local","date":12500}]},
          {"host":{"name":"Other","address":"dev.invalid","user":"other","port":22},"requests":[]}
        ]})).unwrap()
        };
        call(token, upload())?;
        record(d, "user", &a, "dev")?;
        let rows = call(token, upload())?["rows"].clone();
        assert_eq!(rows.as_array().unwrap().len(), 2);
        assert_eq!(rows[0]["grant"], "dev");
        assert_eq!(rows[0]["local"], true);
        assert_eq!(rows[0]["visits"].as_array().unwrap().len(), 2);
        assert_eq!(rows[0]["visits"][0]["web"], true);
        assert!(rows[1]["grant"].is_null());
        assert_eq!(accounts::read(d, "user")?.targets.len(), 1);
        assert_eq!(
            manage(d, "other", &Account::default(), "records", "")?["rows"],
            json!([])
        );
        manage_user("pair_revoke")?;
        assert!(call(token, upload()).is_err());
        assert!(manage_user("records")?["peer"].is_null());
        manage_user("records_clear")?;
        assert_eq!(manage_user("records")?["rows"].as_array().unwrap().len(), 1);
        begin()?;
        manage_user("pair_approve")?;
        store::save(&path, &Account::new_token("rotated"))?;
        assert!(call(&proof, Action::Poll).is_err());
        begin()?;
        challenges()?
            .get_mut(&(d.to_owned(), code.clone()))
            .unwrap()
            .expires = 0;
        assert!(manage_user("pair_preview").is_err());
        assert!(!fs::read_to_string(d.join("audit.jsonl"))?.contains(&code));
        Ok(())
    }
}
