//! Account registration, delegated grants and short-lived MCP access.
//! Account mutations use the same OS lock as the CLI, including token rotation.
use crate::{
    Service,
    accounts::{self, Account, Role},
    mcp, storage, store,
};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::Path};
use subtle::ConstantTimeEq;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub action: String,
    #[serde(default)]
    account: String,
    #[serde(default)]
    resource: String,
    #[serde(default)]
    offset: usize,
    #[serde(default)]
    target: Option<spacelibre_web::Target>,
}

#[derive(Serialize, Deserialize)]
struct Ticket {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    peer: Option<crate::records::Peer>,
    digest: String,
    expires: u64,
    issuer: String,
    fingerprint: String,
}

pub fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub fn issue(
    path: &Path,
    issuer: &str,
    account: &Account,
    lifetime: u64,
    peer: Option<crate::records::Peer>,
) -> Result<String> {
    let secret = random()?;
    store::save(
        path,
        &Ticket {
            peer,
            digest: accounts::hash(&secret),
            expires: store::now() + lifetime,
            issuer: issuer.to_owned(),
            fingerprint: account.fingerprint()?,
        },
    )?;
    Ok(secret)
}

pub fn active(path: &Path, name: &str, account: &Account) -> Result<Option<crate::records::Peer>> {
    if !path.try_exists()? {
        return Ok(None);
    }
    let t: Ticket = serde_json::from_slice(&fs::read(path)?)?;
    Ok(
        (t.issuer == name && t.expires > store::now() && t.fingerprint == account.fingerprint()?)
            .then_some(t.peer)
            .flatten(),
    )
}

pub fn device_owner(dir: &Path, name: &str, digest: &str) -> Result<Account> {
    let ticket: Ticket =
        serde_json::from_slice(&fs::read(dir.join(format!("device-{name}.json")))?)?;
    ensure!(
        ticket.issuer == name
            && ticket.expires > store::now()
            && bool::from(ticket.digest.as_bytes().ct_eq(digest.as_bytes()))
            && ticket.peer.is_some()
    );
    let a = accounts::read(dir, name)?;
    ensure!(a.enabled() && a.fingerprint()? == ticket.fingerprint);
    Ok(a)
}

pub fn redeem(dir: &Path, path: &Path, secret: &str) -> Result<(String, Account)> {
    ensure!(secret.len() == 43);
    let ticket: Ticket = serde_json::from_slice(&fs::read(path)?)?;
    ensure!(
        ticket.expires > store::now()
            && bool::from(
                ticket
                    .digest
                    .as_bytes()
                    .ct_eq(accounts::hash(secret).as_bytes())
            )
    );
    let a = accounts::read(dir, &ticket.issuer)?;
    ensure!(a.enabled() && a.fingerprint()? == ticket.fingerprint);
    Ok((ticket.issuer, a))
}

pub fn command(dir: &Path, actor: &str, session: &Account, op: Change) -> Result<Value> {
    let _guard = store::lock(dir)?;
    let mut admin = accounts::read(dir, actor)?;
    ensure!(admin.enabled() && admin.fingerprint()? == session.fingerprint()?);
    let action = op.action.as_str();
    let key = dir.join(format!("mcp-{actor}.json"));
    match action {
        "pair_preview" | "pair_approve" | "pair_revoke" | "records_clear" | "records" => {
            return crate::desktop::manage(dir, actor, &admin, action, &op.resource);
        }
        "mcp_issue" => {
            store::audit(dir, actor, "mcp.issue", "")?;
            return Ok(json!({"token":format!("{actor}.{}",issue(&key,actor,&admin,3600,None)?)}));
        }
        "mcp_revoke" => {
            store::audit(dir, actor, "mcp.revoke", "")?;
            if key.try_exists()? {
                fs::remove_file(key)?;
            }
            return Ok(Value::Null);
        }
        _ => ensure!(admin.portal_admin, "Administrator required"),
    }
    if matches!(
        action,
        "host_inbox" | "host_approve" | "host_decline" | "host_revoke"
    ) {
        return crate::desktop::quick::review::manage(dir, actor, action, &op.resource, op.offset);
    }
    if matches!(
        action,
        "directory" | "new_host" | "new_team" | "remove_host"
    ) {
        let mut names = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let file = entry.file_name();
            if let Some(name) = file
                .to_str()
                .and_then(|s| s.strip_prefix("account-"))
                .and_then(|s| s.strip_suffix(".json"))
                && accounts::account_file(dir, name).is_ok()
            {
                names.push(name.to_owned());
            }
        }
        // Catalog edits deliberately invalidate the operator session. Never
        // revive a stale vault or silently orphan delegated host grants.
        if action != "directory" {
            let id = &op.resource;
            ensure!(spacelibre_web::identifier(id) && op.account.is_empty());
            match action {
                "new_host" => {
                    let t = op.target.context("Missing target")?;
                    accounts::validate(&t)?;
                    ensure!(t.id == *id && !admin.targets.iter().any(|x| x.id == *id));
                    admin.targets.push(t);
                }
                "remove_host" => {
                    let original = admin
                        .targets
                        .iter()
                        .find(|x| x.id == *id)
                        .context("Unknown host")?;
                    ensure!(
                        !admin.managed_keys.contains(id)
                            && !admin.cloud.values().flatten().any(|i| i == id)
                    );
                    for other in names.iter().filter(|v| v.as_str() != actor) {
                        ensure!(
                            !accounts::read(dir, other)?
                                .targets
                                .iter()
                                .any(|t| t.id == *id
                                    && t.address == original.address
                                    && t.port == original.port
                                    && t.user == original.user),
                            "Revoke delegated grants first"
                        );
                    }
                    admin.targets.retain(|t| t.id != *id);
                }
                "new_team" => {
                    ensure!(
                        id == &id.to_ascii_lowercase()
                            && !dir.join(format!("vault-team-{id}.json")).try_exists()?
                    );
                    for name in &names {
                        ensure!(
                            !accounts::read(dir, name)?.teams.contains_key(id),
                            "Existing team"
                        );
                    }
                    admin.teams.insert(id.clone(), Role::Write);
                }
                _ => unreachable!(),
            }
            store::audit(dir, actor, &format!("catalog.{action}"), id)?;
            store::save(&accounts::account_file(dir, actor)?, &admin)?;
            return Ok(json!({"signin":true}));
        }
        names.sort();
        let mut rows = Vec::new();
        for name in names.iter().skip(op.offset).take(25) {
            let a = accounts::read(dir, name)?;
            rows.push(json!({"account":name,"enabled":a.enabled(),"admin":a.portal_admin,"hosts":a.targets.len(),"teams":a.teams.len()}));
        }
        store::audit(dir, actor, "portal.directory", "")?;
        return Ok(json!({"total":names.len(),"users":rows}));
    }
    let name = &op.account;
    let path = accounts::account_file(dir, name)?;
    ensure!(name != actor);
    let invite = dir.join(format!("invitation-{name}.json"));
    if action == "invite" || action == "uninvite" {
        ensure!(!path.try_exists()?);
        store::audit(
            dir,
            actor,
            if action == "invite" {
                "portal.invite"
            } else {
                "portal.uninvite"
            },
            name,
        )?;
        if action == "uninvite" {
            fs::remove_file(invite)?;
            return Ok(Value::Null);
        }
        return Ok(json!({"token":issue(&invite,actor,&admin,900,None)?}));
    }
    let mut a = accounts::read(dir, name)?;
    ensure!(!a.portal_admin);
    if action == "inspect" {
        store::audit(dir, actor, "portal.inspect", name)?;
        return Ok(
            json!({"targets":a.targets.iter().map(|x|&x.id).collect::<Vec<_>>(),"teams":a.teams}),
        );
    }
    let id = &op.resource;
    if action == "disable" {
        a.token_hash.clear();
    } else {
        ensure!(spacelibre_web::identifier(id));
        match action {
            "grant" => {
                let t = admin
                    .targets
                    .iter()
                    .find(|t| &t.id == id)
                    .context("Not granted")?;
                ensure!(!a.targets.iter().any(|t| &t.id == id));
                a.targets.push(t.clone());
            }
            "revoke" => {
                ensure!(a.targets.iter().any(|t| &t.id == id));
                a.targets.retain(|t| &t.id != id);
                a.managed_keys.remove(id);
                for ids in a.cloud.values_mut() {
                    ids.retain(|v| v != id)
                }
            }
            "read" | "write" | "remove" => {
                ensure!(admin.teams.get(id) == Some(&Role::Write));
                if action == "remove" {
                    ensure!(a.teams.remove(id).is_some())
                } else {
                    a.teams.insert(
                        id.to_owned(),
                        if action == "read" {
                            Role::Read
                        } else {
                            Role::Write
                        },
                    );
                }
            }
            _ => bail!("Unknown management action"),
        }
    }
    let resource = if action == "disable" {
        name.clone()
    } else {
        format!("{name}/{id}")
    };
    store::audit(dir, actor, &format!("portal.{action}"), &resource)?;
    store::save(&path, &a)?;
    Ok(Value::Null)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    account: String,
    invitation: String,
}

fn enroll(dir: &Path, r: Registration) -> Result<Value> {
    let _guard = store::lock(dir)?;
    let path = accounts::account_file(dir, &r.account)?;
    let invitation = dir.join(format!("invitation-{}.json", r.account));
    let (issuer, a) = redeem(dir, &invitation, &r.invitation)?;
    ensure!(a.portal_admin && !path.try_exists()?);
    let token = random()?;
    let account = Account::new_token(&token);
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut tmp, &account)?;
    tmp.as_file().sync_all()?;
    store::audit(dir, &issuer, "portal.register", &r.account)?;
    tmp.persist_noclobber(path)?;
    fs::remove_file(invitation)?;
    Ok(json!({"token":token}))
}

pub async fn register(
    State(s): State<Service>,
    h: HeaderMap,
    Json(r): Json<Registration>,
) -> Response {
    if h.get(header::ORIGIN)
        .is_none_or(|origin| origin != s.origin.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    match storage(move || enroll(&s.dir, r)).await {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(_) => StatusCode::FORBIDDEN.into_response(),
    }
}

pub async fn http(State(s): State<Service>, h: HeaderMap, Json(r): Json<Value>) -> Response {
    if h.get(header::ORIGIN)
        .is_some_and(|origin| origin != s.origin.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(token) = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_owned)
    else {
        return unauthorized();
    };
    let Some(method) = r["method"].as_str() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let protocol = h.get("mcp-protocol-version").and_then(|v| v.to_str().ok());
    let modern = protocol == Some(mcp::MODERN);
    let meta = &r["params"]["_meta"][mcp::VERSION];
    if r["jsonrpc"] != "2.0"
        || modern
            && (meta != mcp::MODERN
                || h.get("mcp-method").is_none_or(|m| m != method)
                || method == "tools/call"
                    && h.get("mcp-name").and_then(|x| x.to_str().ok())
                        != r["params"]["name"].as_str())
        || !modern && (!meta.is_null() || protocol.is_some_and(|v| !mcp::LEGACY.contains(&v)))
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let result = storage(move || {
        let mut legacy = !modern;
        let (name, secret) = token.split_once('.').context("Bearer")?;
        accounts::account_file(&s.dir, name)?;
        {
            let _guard = store::lock(&s.dir)?;
            let (user, _) = redeem(&s.dir, &s.dir.join(format!("mcp-{name}.json")), secret)?;
            ensure!(user == name);
            store::audit(&s.dir, name, "mcp.request", "")?;
            // Keep the account lock while reading the authenticated inventory.
            if r["params"]["name"] == "host_inventory" {
                return Ok(mcp::reply(r, Some((&s.dir, name)), &mut legacy));
            }
        }
        Ok(mcp::reply(r, Some((&s.dir, name)), &mut legacy))
    })
    .await;
    match result {
        Ok(Some(value)) => ([("cache-control", "no-store")], Json(value)).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(_) => unauthorized(),
    }
}
fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [
            ("www-authenticate", "Bearer"),
            ("cache-control", "no-store"),
        ],
    )
        .into_response()
}
