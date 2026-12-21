use super::{Login, Service, accounts, store};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{io::BufRead, path::Path};
use subtle::ConstantTimeEq;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Federation {
    proxy_secret: String,
    domains: Vec<String>,
}

// Only the trusted SAML service provider may assert an already verified identity.
// Never accept a browser-selected email or an assertion sent through a login frame.
pub fn sso(service: &Service, headers: &HeaderMap) -> Option<String> {
    if service.saml.is_some() || !service.origin.starts_with("https://") {
        return None;
    }
    let cfg: Federation =
        serde_json::from_slice(&std::fs::read(service.dir.join("sso.json")).ok()?).ok()?;
    let key = headers.get("x-spacelibre-proxy")?.as_bytes();
    if cfg.proxy_secret.len() < 32 || !bool::from(key.ct_eq(cfg.proxy_secret.as_bytes())) {
        return None;
    }
    let email = headers
        .get("x-spacelibre-email")?
        .to_str()
        .ok()?
        .to_ascii_lowercase();
    let (_, domain) = email.split_once('@')?;
    cfg.domains
        .iter()
        .any(|s| domain.eq_ignore_ascii_case(s))
        .then_some(email)
}

pub fn login(service: &Service, auth: &Login, identity: Option<&str>) -> Result<accounts::Account> {
    let result = accounts::authenticate(
        &service.dir,
        &auth.account,
        &auth.token,
        &auth.otp,
        identity,
    );
    if result.is_err() {
        let actor = if accounts::account_file(&service.dir, &auth.account).is_ok() {
            &auth.account
        } else {
            "@unknown"
        };
        store::audit(&service.dir, actor, "login.denied", "")?;
    }
    result
}
fn inventory_json(account: &accounts::Account) -> Value {
    let mut names = vec![];
    let mut vars = serde_json::Map::new();
    for target in &account.targets {
        let name = format!("ssh_{}", target.id);
        names.push(name.clone());
        vars.insert(name,json!({"ansible_host":target.address,"ansible_port":target.port,"ansible_user":target.user,"spacelibre_label":target.name}));
    }
    json!({"_meta":{"hostvars":vars},"all":{"children":["spacelibre"]},"spacelibre":{"hosts":names}})
}
fn serve(service: Service, headers: HeaderMap, auth: Login, inventory: bool) -> Response {
    if headers
        .get("origin")
        .is_some_and(|v| v != service.origin.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(account) = login(&service, &auth, sso(&service, &headers).as_deref()) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let action = if inventory { "inventory" } else { "hosts" };
    if store::audit(&service.dir, &auth.account, "api.read", action).is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let value = if inventory {
        inventory_json(&account)
    } else {
        json!({"targets":account.targets})
    };
    ([("cache-control", "no-store")], Json(value)).into_response()
}
pub async fn hosts(State(s): State<Service>, h: HeaderMap, Json(auth): Json<Login>) -> Response {
    serve(s, h, auth, false)
}
pub async fn inventory(
    State(s): State<Service>,
    h: HeaderMap,
    Json(auth): Json<Login>,
) -> Response {
    serve(s, h, auth, true)
}
pub fn export(dir: &Path, op: &str, args: &[String]) -> Result<()> {
    ensure!(args.len() <= 1);
    if op == "inventory" {
        let name = args.first().context("account")?;
        let info = accounts::read(dir, name)?;
        ensure!(info.enabled());
        store::audit(dir, "@admin", "inventory", name)?;
        println!("{}", inventory_json(&info));
    } else {
        let f = std::fs::File::open(dir.join("audit.jsonl"))?;
        for line in std::io::BufReader::new(f).lines() {
            let line = line?;
            let row: Value = serde_json::from_str(&line)?;
            if args.first().is_none_or(|v| row["actor"] == v.as_str()) {
                println!("{line}")
            }
        }
    }
    Ok(())
}
