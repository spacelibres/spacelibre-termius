//! Durable private device workspaces. Browser tickets, recovery codes and
//! desktop keys are independent capabilities. None is a gateway SSH grant.
pub mod personal;
pub mod review;
pub mod shell;
use super::{Book, Service, accounts, portal, storage, store};
use crate::{
    records::{Action, Peer, quick_digest},
    remember,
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
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex, MutexGuard},
};
use subtle::ConstantTimeEq;

const RETAIN: u64 = 180 * 86400;
#[derive(Serialize, Deserialize)]
struct Ticket {
    digest: String,
    expires: u64,
}
#[derive(Serialize, Deserialize)]
struct Workspace {
    id: String,
    peer: Peer,
    devices: Vec<Ticket>,
    browsers: Vec<Ticket>,
    owner: Option<(String, String)>,
    recovery: Option<String>,
    guest: Book,
    #[serde(default)]
    ssh_id: Option<String>,
    #[serde(default)]
    reviews: Vec<review::Review>,
    #[serde(default)]
    cloud: Option<personal::Cloud>,
}
struct Password {
    digest: String,
    port: Option<u16>,
    expires: u64,
}
type Pending = HashMap<(PathBuf, String), Password>;
fn pending() -> Result<MutexGuard<'static, Pending>> {
    static STATE: LazyLock<Mutex<Pending>> = LazyLock::new(Default::default);
    let mut map = STATE.lock().map_err(|_| anyhow::anyhow!("busy"))?;
    map.retain(|_, p| p.expires > store::now());
    Ok(map)
}

fn key(s: &str) -> bool {
    s.len() == 43 && spacelibre_web::identifier(s)
}
fn parts(s: &str) -> Result<(&str, &str)> {
    let (id, secret) = s.split_once('.').context("missing key")?;
    ensure!(key(id) && key(secret));
    Ok((id, secret))
}
fn device_id(bearer: &str) -> Result<String> {
    let (_, secret) = bearer.split_once('.').context("device")?;
    if key(secret) {
        return Ok(accounts::hash(bearer));
    }
    ensure!(bearer.starts_with("PC."));
    Ok(parts(secret)?.0.to_owned())
}
fn path(dir: &Path, id: &str) -> Result<PathBuf> {
    ensure!(key(id));
    Ok(dir.join("device-spaces").join(format!("{id}.json")))
}
fn matches(digest: &str, secret: &str) -> bool {
    bool::from(digest.as_bytes().ct_eq(accounts::hash(secret).as_bytes()))
}
fn ticket(list: &[Ticket], value: &str) -> bool {
    list.iter()
        .any(|t| t.expires > store::now() && matches(&t.digest, value))
}
fn add(list: &mut Vec<Ticket>, value: &str, age: u64) {
    list.retain(|t| t.expires > store::now() && !matches(&t.digest, value));
    if list.len() >= 8 {
        list.remove(0);
    }
    list.push(Ticket {
        digest: accounts::hash(value),
        expires: store::now() + age,
    });
}

// Called under the same gateway lock as account changes and sync merges.
fn reserve(dir: &Path, peer: Peer) -> Result<()> {
    static NEW: LazyLock<Mutex<Vec<(std::net::IpAddr, u64)>>> = LazyLock::new(Default::default);
    let mut recent = NEW.lock().map_err(|_| anyhow::anyhow!("busy"))?;
    recent.retain(|(_, end)| *end > store::now());
    ensure!(recent.len() < 256 && recent.iter().filter(|(ip, _)| *ip == peer.ip).count() < 16);
    let base = dir.join("device-spaces");
    fs::create_dir_all(&base)?;
    let mut count = 0;
    for item in fs::read_dir(base)? {
        let item = item?;
        if item.file_type()?.is_file()
            && item
                .path()
                .file_stem()
                .and_then(|n| n.to_str())
                .is_some_and(key)
            && item.path().extension().is_some_and(|ext| ext == "json")
        {
            if item
                .metadata()?
                .modified()?
                .elapsed()
                .is_ok_and(|d| d.as_secs() > RETAIN)
            {
                fs::remove_file(item.path())?;
            } else {
                count += 1;
            }
        }
    }
    ensure!(count < 4096);
    recent.push((peer.ip, store::now() + 3600));
    Ok(())
}
impl Workspace {
    fn load(dir: &Path, id: &str) -> Result<Self> {
        let p = path(dir, id)?;
        ensure!(
            fs::metadata(&p)?
                .modified()?
                .elapsed()
                .is_ok_and(|d| d.as_secs() <= RETAIN)
        );
        let w: Self = serde_json::from_slice(&fs::read(p)?)?;
        ensure!(w.id == id);
        Ok(w)
    }
    fn from_browser(dir: &Path, bearer: &str) -> Result<Self> {
        let (id, _) = parts(bearer)?;
        let w = Self::load(dir, id)?;
        ensure!(ticket(&w.browsers, bearer));
        Ok(w)
    }
    fn save(&self, dir: &Path) -> Result<()> {
        store::save(&path(dir, &self.id)?, self)
    }
    fn view(&self, dir: &Path) -> Result<Value> {
        let (account, rows) = if let Some((name, digest)) = &self.owner {
            let mut owner = portal::device_owner(dir, name, digest)?;
            let book = Book::load(&dir.join(format!("records-{name}.json")))?;
            self.extend(&book, &mut owner)?;
            (name.as_str(), book.rows(&owner))
        } else {
            ("PC", self.guest.rows(&self.approved(dir)?))
        };
        Ok(json!({"account":account,"rows":rows,"peer":self.peer}))
    }
    fn recover(dir: &Path, code: &str) -> Result<Self> {
        let (id, secret) = parts(code)?;
        let w = Self::load(dir, id)?;
        ensure!(w.owner.is_none() && w.recovery.as_ref().is_some_and(|d| matches(d, secret)));
        Ok(w)
    }
}

// Paired accounts use a deterministic, separate namespace and are always
// checked against the original device grant on every browser request.
fn paired_id(name: &str) -> String {
    accounts::hash(&format!("linked/{name}"))
}
pub(super) fn revoke(dir: &Path, name: &str) -> Result<()> {
    let id = paired_id(name);
    pending()?.remove(&(dir.to_owned(), id.clone()));
    super::remove(&path(dir, &id)?)
}

#[cfg(test)]
fn issue(dir: &Path, bearer: &str, peer: Peer, digest: String) -> Result<Value> {
    issue_at(dir, bearer, peer, digest, None)
}

pub(super) fn issue_at(
    dir: &Path,
    bearer: &str,
    peer: Peer,
    digest: String,
    port: Option<u16>,
) -> Result<Value> {
    ensure!(port.is_none_or(|p| p >= 1024));
    ensure!(key(&digest));
    let _guard = store::lock(dir)?;
    let (name, secret) = bearer.split_once('.').context("device")?;
    let (id, owner, age) = if name == "PC" {
        (device_id(bearer)?, None, RETAIN)
    } else {
        ensure!(key(secret));
        accounts::account_file(dir, name)?;
        let hash = accounts::hash(secret);
        portal::device_owner(dir, name, &hash)?;
        (
            paired_id(name),
            Some((name.to_owned(), hash)),
            remember::MONTH,
        )
    };
    let mut map = pending()?;
    ensure!(map.len() < 512 && !map.values().any(|p| p.digest == digest));
    let mut space = if path(dir, &id)?.try_exists()? {
        let w = Workspace::load(dir, &id)?;
        ensure!(w.owner == owner && ticket(&w.devices, bearer));
        w
    } else {
        ensure!(key(secret));
        reserve(dir, peer)?;
        let mut w = Workspace {
            id: id.clone(),
            peer,
            owner,
            devices: vec![],
            browsers: vec![],
            recovery: None,
            guest: Book::default(),
            ssh_id: None,
            reviews: vec![],
            cloud: None,
        };
        add(&mut w.devices, bearer, age);
        w
    };
    space.peer = peer;
    let mut data = space.view(dir)?;
    data["expires"] = json!(
        space
            .devices
            .iter()
            .find(|t| matches(&t.digest, bearer))
            .context("device")?
            .expires
    );
    space.save(dir)?;
    map.insert(
        (dir.to_owned(), id),
        Password {
            digest,
            port,
            expires: store::now() + 300,
        },
    );
    Ok(data)
}

pub(super) fn restore(dir: &Path, bearer: &str, peer: Peer, code: &str) -> Result<Value> {
    let secret = bearer.strip_prefix("PC.").context("desktop")?;
    ensure!(key(secret));
    let _guard = store::lock(dir)?;
    let mut w = Workspace::recover(dir, code)?;
    let session = format!("PC.{}.{}", w.id, secret);
    add(&mut w.devices, &session, RETAIN);
    w.peer = peer;
    w.save(dir)?;
    Ok(json!({"account":"PC","session":session,"rows":w.guest.rows(&w.approved(dir)?)}))
}
pub(super) fn desktop(dir: &Path, bearer: &str, action: Action) -> Result<Value> {
    let _guard = store::lock(dir)?;
    let id = device_id(bearer)?;
    let mut w = Workspace::load(dir, &id)?;
    ensure!(w.owner.is_none() && ticket(&w.devices, bearer));
    match action {
        Action::Stop => {
            pending()?.remove(&(dir.to_owned(), id.clone()));
            w.browsers.clear();
            w.devices.retain(|t| !matches(&t.digest, bearer));
            if w.devices.is_empty() && w.recovery.is_none() && w.cloud.is_none() {
                super::remove(&path(dir, &id)?)?
            } else {
                w.save(dir)?
            }
            Ok(Value::Null)
        }
        Action::Sync { hosts } => {
            if w.guest.merge(hosts)? {
                w.save(dir)?;
            }
            Ok(json!({"account":"PC","rows":w.guest.rows(&w.approved(dir)?)}))
        }
        _ => anyhow::bail!("unknown action"),
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Browser {
    Resume,
    Login { password: String },
    Records,
    HostRole,
    HostRequest { host: crate::records::Host },
    HostAllow { host: crate::records::Host },
    HostCancel { id: String },
    Logout,
    Recovery,
    Clear,
}

#[cfg(test)]
fn browser(dir: &Path, bearer: &str, action: Browser) -> Result<Value> {
    browser_as(dir, bearer, action, None)
}
// Caller holds the store lock. Both paths consume the same password, so
// a retry, a second tab and manual login cannot issue duplicate tickets.
fn exchange(dir: &Path, password: &str, port: Option<u16>, operator: bool) -> Result<Value> {
    let mut w = if password.len() == 16 && spacelibre_web::identifier(password) {
        let digest = quick_digest(password);
        let mut map = pending()?;
        let key = map
            .iter()
            .find(|((d, _), p)| {
                d == dir
                    && (port.is_none() || port == p.port)
                    && p.expires > store::now()
                    && bool::from(p.digest.as_bytes().ct_eq(digest.as_bytes()))
            })
            .map(|(k, _)| k.clone())
            .context("invalid")?;
        map.remove(&key);
        Workspace::load(dir, &key.1)?
    } else {
        ensure!(port.is_none());
        Workspace::recover(dir, password)?
    };
    let mut data = w.browser_view(dir, operator)?;
    let token = format!("{}.{}", w.id, portal::random()?);
    add(&mut w.browsers, &token, remember::MONTH);
    w.save(dir)?;
    data["token"] = json!(token);
    Ok(data)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launch {
    password: String,
}

fn launch_port(h: &HeaderMap) -> Option<u16> {
    let mut origins = h.get_all(header::ORIGIN).iter();
    let origin = origins.next()?.to_str().ok()?;
    let port: u16 = origin.strip_prefix("http://127.0.0.1:")?.parse().ok()?;
    (origins.next().is_none()
        && port >= 1024
        && origin == format!("http://127.0.0.1:{port}")
        && h.get("sec-fetch-mode").is_none_or(|v| v == "navigate")
        && h.get("sec-fetch-dest").is_none_or(|v| v == "document"))
    .then_some(port)
}

// Only a loopback form can enter here. Never accept a recovery code, reuse
// operator authority, return tokens in the body or redirect outside /quick.
pub async fn launch(
    State(s): State<Service>,
    h: HeaderMap,
    form: Result<axum::Form<Launch>, axum::extract::rejection::FormRejection>,
) -> Response {
    let (Some(port), Ok(axum::Form(Launch { password }))) = (launch_port(&h), form) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let mut response = (
        [
            ("cache-control", "no-store"),
            ("referrer-policy", "no-referrer"),
        ],
        axum::response::Redirect::to("/quick"),
    )
        .into_response();
    if let Ok(data) = storage(move || {
        let _guard = store::lock(&s.dir)?;
        exchange(&s.dir, &password, Some(port), false)
    })
    .await
        && let Some(token) = data["token"].as_str()
    {
        response.headers_mut().insert(
            header::SET_COOKIE,
            remember::cookie(&s.origin, remember::QUICK, token, remember::MONTH)
                .parse()
                .unwrap(),
        );
    }
    response
}

fn browser_as(dir: &Path, bearer: &str, action: Browser, saved: Option<&str>) -> Result<Value> {
    let _guard = store::lock(dir)?;
    let operator = review::operator(dir, saved);
    if let Browser::Login { password } = action {
        return exchange(dir, &password, None, operator.is_some());
    }
    let mut w = Workspace::from_browser(dir, bearer)?;
    match &action {
        Browser::HostRole => return Ok(json!({"operator":operator.is_some()})),
        Browser::HostRequest { host } => w.submit(dir, host, None)?,
        Browser::HostAllow { host } => w.submit(
            dir,
            host,
            Some(operator.as_deref().context("Administrator required")?),
        )?,
        Browser::HostCancel { id } => w.cancel(dir, id)?,
        _ => {}
    }
    let id = w.id.as_str();
    if matches!(action, Browser::Logout) {
        w.browsers.retain(|t| !matches(&t.digest, bearer));
        w.save(dir)?;
        return Ok(Value::Null);
    }
    let mut data = w.browser_view(dir, operator.is_some())?;
    if matches!(action, Browser::Recovery) {
        ensure!(w.owner.is_none());
        let secret = portal::random()?;
        w.recovery = Some(accounts::hash(&secret));
        w.save(dir)?;
        data["recovery"] = json!(format!("{id}.{secret}"));
    }
    if matches!(action, Browser::Clear) {
        ensure!(w.owner.is_none());
        pending()?.remove(&(dir.to_owned(), id.to_owned()));
        super::remove(&path(dir, id)?)?;
        return Ok(Value::Null);
    }
    Ok(data)
}

// Browsers share cookies across tabs. Bind actions to the ticket that rendered
// a view so an older tab cannot change a different space after a new login.
fn view_id(bearer: &str) -> String {
    accounts::hash(&format!("quick-view/{bearer}"))
}

pub async fn http(State(s): State<Service>, h: HeaderMap, Json(action): Json<Browser>) -> Response {
    if h.get(header::ORIGIN).is_none_or(|v| v != s.origin.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let bearer = remember::get(&s.origin, &h, remember::QUICK).unwrap_or_default();
    let binding = view_id(&bearer);
    if h.get("x-sync-view").is_some_and(|v| v != binding.as_str()) {
        return StatusCode::CONFLICT.into_response();
    }
    let resume = matches!(action, Browser::Resume);
    let exit = matches!(action, Browser::Logout | Browser::Clear);
    let login = matches!(action, Browser::Login { .. });
    let saved = remember::get(&s.origin, &h, remember::LOGIN);
    match storage(move || browser_as(&s.dir, &bearer, action, saved.as_deref())).await {
        Ok(mut data) => {
            let token = data.as_object_mut().and_then(|m| m.remove("token"));
            if data.is_object() {
                data["binding"] = json!(
                    token
                        .as_ref()
                        .and_then(Value::as_str)
                        .map(view_id)
                        .unwrap_or(binding)
                );
            }
            let mut r = ([("cache-control", "no-store")], Json(data)).into_response();
            if exit || login {
                let value = token.as_ref().and_then(Value::as_str).unwrap_or_default();
                let age = if login { remember::MONTH } else { 0 };
                r.headers_mut().insert(
                    header::SET_COOKIE,
                    remember::cookie(&s.origin, remember::QUICK, value, age)
                        .parse()
                        .unwrap(),
                );
            }
            r
        }
        Err(_) if resume => ([("cache-control", "no-store")], Json(Value::Null)).into_response(),
        Err(_) => StatusCode::FORBIDDEN.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Os;

    fn peer() -> Peer {
        Peer {
            ip: "192.0.2.6".parse().unwrap(),
            os: Os::Linux,
        }
    }
    fn password() -> String {
        portal::random().unwrap()[..16].to_owned()
    }
    fn login(dir: &Path, code: &str) -> Result<Value> {
        browser(
            dir,
            "",
            Browser::Login {
                password: code.to_owned(),
            },
        )
    }

    #[test]
    fn launch_requires_the_issuing_port_and_excludes_recovery() -> Result<()> {
        let mut headers = HeaderMap::new();
        assert_eq!(launch_port(&headers), None);
        for bad in [
            "null",
            "http://localhost:50123",
            "http://127.0.0.1:80",
            "https://127.0.0.1:50123",
            "http://127.0.0.1:50123.example.org",
            "http://127.0.0.1:050123",
        ] {
            headers.insert(header::ORIGIN, bad.parse()?);
            assert_eq!(launch_port(&headers), None);
        }
        headers.insert(header::ORIGIN, "http://127.0.0.1:50123".parse()?);
        assert_eq!(launch_port(&headers), Some(50123));
        headers.append(header::ORIGIN, "http://127.0.0.1:50123".parse()?);
        assert_eq!(launch_port(&headers), None);
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let pc = format!("PC.{}", portal::random()?);
        let first = password();
        let code = password();
        let port = Some(50123);
        let redeem = |password: &str, port| {
            let _guard = store::lock(dir)?;
            exchange(dir, password, port, false)
        };
        issue(dir, &pc, peer(), quick_digest(&first))?;
        assert!(redeem(&first, port).is_err());
        issue_at(dir, &pc, peer(), quick_digest(&code), port)?;
        assert!(redeem(&first, port).is_err());
        assert!(redeem(&code, Some(50124)).is_err());
        let data = redeem(&code, port)?;
        assert!(redeem(&code, port).is_err() && login(dir, &code).is_err());
        let recovery = browser(dir, data["token"].as_str().unwrap(), Browser::Recovery)?;
        assert!(redeem(recovery["recovery"].as_str().unwrap(), port).is_err());
        issue_at(dir, &pc, peer(), quick_digest(&first), port)?;
        login(dir, &first)?;
        assert!(redeem(&first, port).is_err());
        issue_at(dir, &pc, peer(), quick_digest(&code), port)?;
        pending()?
            .get_mut(&(dir.to_owned(), device_id(&pc)?))
            .unwrap()
            .expires = 0;
        assert!(redeem(&code, port).is_err());
        Ok(())
    }

    #[test]
    fn guest_scope_is_separate_single_use_and_revocable() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let one = format!("PC.{}", portal::random()?);
        let two = format!("PC.{}", portal::random()?);
        let first = password();
        let second = password();
        issue(dir, &one, peer(), quick_digest(&first))?;
        issue(dir, &one, peer(), quick_digest(&second))?;
        assert!(login(dir, &first).is_err());
        let v = login(dir, &second)?;
        let bearer = v["token"].as_str().unwrap();
        assert!(login(dir, &second).is_err());
        assert!(browser(dir, &one, Browser::Records).is_err());
        assert!(desktop(dir, bearer, Action::Stop).is_err());
        assert!(desktop(dir, &two, Action::Stop).is_err());
        assert!(serde_json::from_str::<Browser>(r#"{"op":"start","target":"dev"}"#).is_err());
        assert!(!accounts::account_file(dir, "guest")?.exists());
        let action = serde_json::from_value(
            json!({"op":"sync","hosts":[{"host":{"name":"A","address":"a.invalid","user":"u","port":22},"requests":[]}]}),
        )?;
        desktop(dir, &one, action)?;
        assert_eq!(
            browser(dir, bearer, Browser::Records)?["rows"][0]["host"]["name"],
            "A"
        );
        let other = password();
        assert_eq!(
            issue(dir, &two, peer(), quick_digest(&other))?["rows"],
            json!([])
        );
        let other_session = login(dir, &other)?;
        let other_token = other_session["token"].as_str().unwrap();
        browser(dir, other_token, Browser::Logout)?;
        assert!(browser(dir, other_token, Browser::Records).is_err());
        desktop(dir, &one, Action::Stop)?;
        assert!(browser(dir, bearer, Browser::Records).is_err());
        let expired = password();
        issue(dir, &two, peer(), quick_digest(&expired))?;
        pending()?
            .get_mut(&(dir.to_owned(), device_id(&two)?))
            .unwrap()
            .expires = 0;
        assert!(login(dir, &expired).is_err());
        let mut space = Workspace::load(dir, &device_id(&two)?)?;
        space.devices[0].expires = 0;
        space.save(dir)?;
        assert!(desktop(dir, &two, Action::Sync { hosts: vec![] }).is_err());
        Ok(())
    }

    #[test]
    fn terminal_grants_are_operator_owned_exact_revocable_and_scoped() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let pc = format!("PC.{}", portal::random()?);
        let code = password();
        issue(dir, &pc, peer(), quick_digest(&code))?;
        let view = login(dir, &code)?;
        let bearer = view["token"].as_str().unwrap();
        let host = json!({"name":"A","address":"a.invalid","user":"u","port":22});
        let action =
            serde_json::from_value(json!({"op":"sync","hosts":[{"host":host,"requests":[]}]}))?;
        desktop(dir, &pc, action)?;
        assert!(shell::open(dir, &pc, None).is_err());
        let (user, empty, meta) = shell::open(dir, bearer, None)?;
        assert!(empty.targets.is_empty());
        assert!(shell::check(dir, bearer, &user, &empty.targets, Some("dev")).is_err());
        let meta = meta.unwrap();
        assert_eq!(meta["blocked"][0], host);
        let id = meta["pc"].as_str().unwrap();
        let path = dir.join(format!("quick-grants-{id}.json"));
        let mut target = host.clone();
        target["id"] = json!("dev");
        target["address"] = json!("A.invalid");
        for (field, bad) in [
            ("address", json!("b.invalid")),
            ("port", json!(23)),
            ("user", json!("U")),
        ] {
            let mut mismatch = target.clone();
            mismatch[field] = bad;
            store::save(&path, &vec![mismatch])?;
            assert!(shell::open(dir, bearer, None)?.1.targets.is_empty());
        }
        store::save(&path, &vec![&target, &target])?;
        assert!(shell::open(dir, bearer, None).is_err());
        store::save(&path, &vec![target])?;
        let (_, granted, _) = shell::open(dir, bearer, None)?;
        let fp = granted.targets.clone();
        assert!(!granted.enabled());
        shell::check(dir, bearer, &user, &fp, Some("dev"))?;
        assert_eq!(
            browser(dir, bearer, Browser::Records)?["rows"][0]["visits"][0]["web"],
            true
        );
        fs::remove_file(path)?;
        assert!(shell::check(dir, bearer, &user, &fp, None).is_err());
        browser(dir, bearer, Browser::Clear)?;
        assert!(shell::open(dir, bearer, None).is_err());
        issue(dir, &pc, peer(), quick_digest(&code))?;
        let replacement = login(dir, &code)?;
        let new = shell::open(dir, replacement["token"].as_str().unwrap(), None)?;
        assert_ne!(new.0, user);
        Ok(())
    }

    #[test]
    fn host_inbox_checks_scope_expiry_and_replayed_decisions() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let pc = format!("PC.{}", portal::random()?);
        let code = password();
        issue(dir, &pc, peer(), quick_digest(&code))?;
        let host = crate::records::Host {
            name: "Lab".into(),
            user: "alice".into(),
            address: "dev.invalid".into(),
            port: 22,
        };
        desktop(
            dir,
            &pc,
            serde_json::from_value(json!({"op":"sync","hosts":[{"host":host,"requests":[]}]}))?,
        )?;
        let v = login(dir, &code)?;
        let token = v["token"].as_str().unwrap();
        let ask = || browser(dir, token, Browser::HostRequest { host: host.clone() });
        let first = ask()?;
        let id = first["reviews"][0]["id"].as_str().unwrap();
        assert_eq!(ask()?["reviews"], first["reviews"]);
        assert!(browser(dir, token, Browser::HostAllow { host: host.clone() }).is_err());
        let mut operator = accounts::Account::new_token("operator-test");
        store::save(&accounts::account_file(dir, "reviewer")?, &operator)?;
        let act = |user: &accounts::Account, op: &str, key: &str| {
            portal::command(
                dir,
                "reviewer",
                user,
                serde_json::from_value(json!({"action":op,"resource":key}))?,
            )
        };
        assert!(act(&operator, "host_inbox", "").is_err());
        assert!(act(&operator, "host_approve", id).is_err());
        operator.portal_admin = true;
        store::save(&accounts::account_file(dir, "reviewer")?, &operator)?;
        let inbox = act(&operator, "host_inbox", "")?;
        assert_eq!(inbox["total"], 1);
        assert!(!inbox.to_string().contains(token));
        let mut workspace = Workspace::from_browser(dir, token)?;
        workspace.reviews[0].time = 0;
        workspace.save(dir)?;
        assert!(act(&operator, "host_approve", id).is_err());
        assert_eq!(act(&operator, "host_inbox", "")?["total"], 0);
        let next = ask()?;
        let current = next["reviews"][0]["id"].as_str().unwrap();
        assert_ne!(id, current);
        act(&operator, "host_approve", current)?;
        assert!(act(&operator, "host_approve", current).is_err());
        let (name, allowed, _) = shell::open(dir, token, None)?;
        assert_eq!(allowed.targets.len(), 1);
        assert!(shell::check(dir, token, &name, &[], Some(current)).is_err());
        browser(dir, token, Browser::HostCancel { id: current.into() })?;
        assert!(shell::check(dir, token, &name, &allowed.targets, None).is_err());
        assert_eq!(act(&operator, "host_inbox", "")?["total"], 0);
        Ok(())
    }

    #[test]
    fn independent_browsers_and_new_desktop_recover_saved_records() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let pc = format!("PC.{}", portal::random()?);
        let code = password();
        issue(dir, &pc, peer(), quick_digest(&code))?;
        let first = login(dir, &code)?;
        let session = first["token"].as_str().unwrap();
        let sync = || {
            serde_json::from_value::<Action>(json!({"op":"sync","hosts":[{"host":{"name":"Cloud","address":"demo.invalid","user":"one","port":22},"requests":[{"id":"req","date":1234}]}]})).unwrap()
        };
        desktop(dir, &pc, sync())?;
        let secret = browser(dir, session, Browser::Recovery)?["recovery"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(browser(dir, &secret, Browser::Records).is_err());
        pending()?.retain(|(d, _), _| d != dir);
        assert_eq!(
            browser(dir, session, Browser::Records)?["rows"][0]["visits"][0]["date"],
            1234
        );
        let other = login(dir, &secret)?;
        let tab = other["token"].as_str().unwrap();
        assert_eq!(other["rows"][0]["host"]["name"], "Cloud");
        browser(dir, session, Browser::Logout)?;
        assert!(browser(dir, session, Browser::Records).is_err());
        let two = restore(dir, &format!("PC.{}", portal::random()?), peer(), &secret)?;
        let second = two["session"].as_str().unwrap();
        assert_eq!(
            desktop(dir, second, sync())?["rows"][0]["visits"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let raw = fs::read_to_string(path(dir, &device_id(&pc)?)?)?;
        for value in [session, tab, &pc, &secret, second] {
            assert!(!raw.contains(value));
        }
        browser(dir, tab, Browser::Recovery)?;
        assert!(login(dir, &secret).is_err());
        browser(dir, tab, Browser::Clear)?;
        assert!(desktop(dir, second, sync()).is_err());
        assert!(browser(dir, tab, Browser::Records).is_err());
        Ok(())
    }
    #[test]
    fn existing_pairing_does_not_grant_an_account_session() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let mut user = accounts::Account::new_token("local-test-only");
        user.portal_admin = true;
        user.targets.push(spacelibre_web::Target {
            id: "dev".into(),
            name: "Stage".into(),
            address: "stage.invalid".into(),
            user: "alice".into(),
            port: 22,
        });
        store::save(&accounts::account_file(dir, "alice")?, &user)?;
        let path = dir.join("device-alice.json");
        let token = portal::issue(&path, "alice", &user, 3600, Some(peer()))?;
        let device = format!("alice.{token}");
        let code = password();
        assert!(
            issue(
                dir,
                &format!("alice.{}", portal::random()?),
                peer(),
                quick_digest(&code)
            )
            .is_err()
        );
        issue(dir, &device, peer(), quick_digest(&code))?;
        let view = login(dir, &code)?;
        assert_eq!(view["rows"][0]["grant"], "dev");
        let browser_key = view["token"].as_str().unwrap();
        let (actor, limited, _) = shell::open(dir, browser_key, None)?;
        assert_eq!(actor, "alice");
        assert!(!limited.enabled() && !limited.privileged_session() && limited.targets.is_empty());
        assert!(!user.permits(&accounts::hash(browser_key)));
        assert!(portal::redeem(dir, &path, browser_key).is_err());
        assert!(!view.to_string().contains(&token));
        portal::issue(&path, "alice", &user, 3600, Some(peer()))?;
        assert!(browser(dir, browser_key, Browser::Records).is_err());
        assert!(shell::check(dir, browser_key, &actor, &limited.targets, None).is_err());
        Ok(())
    }
}
