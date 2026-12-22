//! Password-only browser access to a device's sync view. This namespace cannot
//! authenticate a WebSocket, a gateway account, MCP or an SSH target.
use super::{Book, Service, accounts, portal, storage, store};
use crate::records::{Action, Peer, quick_digest};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex, MutexGuard},
};

struct Workspace {
    peer: Peer,
    expires: u64,
    password: Option<(String, u64)>,
    browser: Option<String>,
    owner: Option<(String, String)>,
    guest: Book,
}

type Spaces = HashMap<(PathBuf, String), Workspace>;
fn spaces() -> Result<MutexGuard<'static, Spaces>> {
    static STATE: LazyLock<Mutex<Spaces>> = LazyLock::new(Default::default);
    let mut all = STATE.lock().map_err(|_| anyhow::anyhow!("busy"))?;
    let now = store::now();
    all.retain(|_, v| v.expires > now);
    Ok(all)
}

pub(super) fn revoke(dir: &Path, name: &str) -> Result<()> {
    spaces()?.retain(|(d, _), w| d != dir || w.owner.as_ref().is_none_or(|(n, _)| n != name));
    Ok(())
}

fn location(dir: &Path, bearer: &str) -> (PathBuf, String) {
    (dir.to_owned(), accounts::hash(bearer))
}

impl Workspace {
    // Caller holds the account lock while checking a persistent device.
    fn view(&self, dir: &Path) -> Result<Value> {
        let (account, rows) = if let Some((name, digest)) = &self.owner {
            let owner = portal::device_owner(dir, name, digest)?;
            let book = Book::load(&dir.join(format!("records-{name}.json")))?;
            (name.as_str(), book.rows(&owner))
        } else {
            ("PC", self.guest.rows(&accounts::Account::default()))
        };
        Ok(json!({"account":account,"rows":rows,"peer":self.peer}))
    }
}

// PC is outside the lowercase gateway account namespace. There is no durable
// guest account, grant, SSH relay or registration credential.
pub(super) fn issue(dir: &Path, bearer: &str, peer: Peer, digest: String) -> Result<Value> {
    let (name, secret) = bearer.split_once('.').context("device")?;
    ensure!(secret.len() == 43 && spacelibre_web::identifier(secret));
    ensure!(digest.len() == 43 && spacelibre_web::identifier(&digest));
    let _lock = store::lock(dir)?;
    let owner = if name == "PC" {
        None
    } else {
        accounts::account_file(dir, name)?;
        let hash = accounts::hash(secret);
        portal::device_owner(dir, name, &hash)?;
        Some((name.to_owned(), hash))
    };
    let now = store::now();
    let mut all = spaces()?;
    let key = location(dir, bearer);
    ensure!(
        !all.values()
            .any(|w| w.password.as_ref().is_some_and(|(d, _)| d == &digest))
    );
    if !all.contains_key(&key) {
        ensure!(all.len() < 256 && all.values().filter(|w| w.peer.ip == peer.ip).count() < 16);
    }
    let space = all.entry(key).or_insert_with(|| Workspace {
        peer,
        expires: now + 8 * 3600,
        password: None,
        browser: None,
        owner,
        guest: Book::default(),
    });
    space.peer = peer;
    let mut data = space.view(dir)?;
    data["expires"] = json!(space.expires);
    space.password = Some((digest, now + 300));
    Ok(data)
}

pub(super) fn desktop(dir: &Path, bearer: &str, action: Action) -> Result<Value> {
    let mut all = spaces()?;
    let key = location(dir, bearer);
    let space = all.get_mut(&key).context("inactive")?;
    ensure!(space.owner.is_none());
    match action {
        Action::Stop => {
            all.remove(&key);
            Ok(Value::Null)
        }
        Action::Sync { hosts } => {
            if !hosts.is_empty() {
                let mut next = space.guest.clone();
                next.merge(hosts)?;
                space.guest = next;
            }
            Ok(json!({"account":"PC","rows":space.guest.rows(&accounts::Account::default())}))
        }
        _ => anyhow::bail!("unknown action"),
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Browser {
    Login { password: String },
    Records,
    Logout,
}

fn browser(dir: &Path, bearer: &str, action: Browser) -> Result<Value> {
    let _lock = store::lock(dir)?;
    let mut all = spaces()?;
    if let Browser::Login { password } = action {
        ensure!(password.len() == 16 && spacelibre_web::identifier(&password));
        let hash = quick_digest(&password);
        let (_, space) = all
            .iter_mut()
            .find(|((d, _), w)| {
                d == dir
                    && w.password
                        .as_ref()
                        .is_some_and(|(secret, end)| *end > store::now() && *secret == hash)
            })
            .context("invalid")?;
        space.password = None;
        let mut data = space.view(dir)?;
        let token = portal::random()?;
        space.browser = Some(accounts::hash(&token));
        data["token"] = json!(token);
        return Ok(data);
    }
    ensure!(bearer.len() == 43);
    let hash = accounts::hash(bearer);
    let (_, space) = all
        .iter_mut()
        .find(|((d, _), w)| d == dir && w.browser.as_ref() == Some(&hash))
        .context("invalid")?;
    if matches!(action, Browser::Logout) {
        space.browser = None;
        return Ok(Value::Null);
    }
    space.view(dir)
}

pub async fn http(State(s): State<Service>, h: HeaderMap, Json(action): Json<Browser>) -> Response {
    if h.get(header::ORIGIN).is_none_or(|v| v != s.origin.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let bearer = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or_default()
        .to_owned();
    match storage(move || browser(&s.dir, &bearer, action)).await {
        Ok(data) => ([("cache-control", "no-store")], Json(data)).into_response(),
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
        spaces()?
            .get_mut(&location(dir, &two))
            .unwrap()
            .password
            .as_mut()
            .unwrap()
            .1 = 0;
        assert!(login(dir, &expired).is_err());
        spaces()?.get_mut(&location(dir, &two)).unwrap().expires = 0;
        assert!(desktop(dir, &two, Action::Sync { hosts: vec![] }).is_err());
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
        assert!(!user.permits(&accounts::hash(browser_key)));
        assert!(portal::redeem(dir, &path, browser_key).is_err());
        assert!(!view.to_string().contains(&token));
        portal::issue(&path, "alice", &user, 3600, Some(peer()))?;
        assert!(browser(dir, browser_key, Browser::Records).is_err());
        Ok(())
    }
}
