//! Browser-only sessions. Never store an account token, OTP or a client-selected grant.
use crate::{
    Login, Service,
    accounts::{self, Account},
    api, portal, storage, store,
};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const MONTH: u64 = 30 * 86400;
pub const LOGIN: &str = "sl-login";
pub const QUICK: &str = "sl-sync";

fn name(origin: &str, key: &str) -> String {
    if origin.starts_with("https://") {
        format!("__Host-{key}")
    } else {
        key.to_owned()
    }
}

pub fn get(origin: &str, h: &HeaderMap, key: &str) -> Option<String> {
    let prefix = name(origin, key) + "=";
    let mut values = h
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|v| v.trim().strip_prefix(&prefix));
    let cookie = values.next()?;
    (values.next().is_none() && cookie.len() <= 180).then(|| cookie.to_owned())
}
pub fn cookie(origin: &str, key: &str, value: &str, age: u64) -> String {
    let secure = if origin.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    format!(
        "{}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={age}{secure}",
        name(origin, key)
    )
}

fn path(dir: &Path, account: &str, slot: u8) -> Result<PathBuf> {
    accounts::account_file(dir, account)?;
    ensure!(slot < 8);
    Ok(dir.join(format!("browser-{slot}-{account}.json")))
}
fn split<'a>(dir: &Path, token: &'a str) -> Result<(PathBuf, &'a str)> {
    let (account, rest) = token.split_once('.').context("account")?;
    let (slot, secret) = rest.split_once('.').context("browser")?;
    Ok((path(dir, account, slot.parse()?)?, secret))
}
pub fn redeem(dir: &Path, token: &str) -> Result<(String, Account)> {
    let (file, secret) = split(dir, token)?;
    portal::redeem(dir, &file, secret)
}

fn issue(dir: &Path, account: &str, user: &Account, age: u64) -> Result<String> {
    let _lock = store::lock(dir)?;
    let current = accounts::read(dir, account)?;
    ensure!(current.enabled() && current.fingerprint()? == user.fingerprint()?);
    let slot = (0..8)
        .min_by_key(|i| {
            path(dir, account, *i)
                .ok()
                .and_then(|p| fs::metadata(p).ok()?.modified().ok())
        })
        .unwrap();
    let token = portal::issue(&path(dir, account, slot)?, account, user, age, None)?;
    Ok(format!("{account}.{slot}.{token}"))
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Login {
        account: String,
        token: String,
        otp: String,
    },
    Resume,
    Logout,
}

pub async fn http(State(s): State<Service>, h: HeaderMap, Json(op): Json<Operation>) -> Response {
    if h.get(header::ORIGIN).is_none_or(|v| v != s.origin.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let saved = get(&s.origin, &h, LOGIN).unwrap_or_default();
    let origin = s.origin.clone();
    let quick = get(&origin, &h, QUICK).is_some();
    let result = storage(move || match op {
        Operation::Login {
            account,
            token,
            otp,
        } => {
            let auth = Login {
                account,
                token,
                otp,
            };
            let user = api::login(&s, &auth, None)?;
            ensure!(user.email.is_none());
            let age = if user.privileged_session() {
                8 * 3600
            } else {
                MONTH
            };
            let value = issue(&s.dir, &auth.account, &user, age)?;
            Ok((auth.account, Some((value, age))))
        }
        Operation::Resume => Ok((
            redeem(&s.dir, &saved).map(|v| v.0).unwrap_or_default(),
            None,
        )),
        Operation::Logout => {
            let _guard = store::lock(&s.dir)?;
            if let Ok((path, secret)) = split(&s.dir, &saved)
                && portal::redeem(&s.dir, &path, secret).is_ok()
            {
                fs::remove_file(path)?;
            }
            Ok((String::new(), Some((String::new(), 0))))
        }
    })
    .await;
    let Ok((account, change)) = result else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let mut response = (
        [("cache-control", "no-store")],
        Json(json!({"account":account,"quick":quick})),
    )
        .into_response();
    if let Some((value, age)) = change {
        response.headers_mut().insert(
            header::SET_COOKIE,
            cookie(&origin, LOGIN, &value, age).parse().unwrap(),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_persistent_cookie_and_rotation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = accounts::account_file(dir.path(), "ada")?;
        let mut user = Account::new_token(&portal::random()?);
        store::save(&file, &user)?;
        let token = issue(dir.path(), "ada", &user, MONTH)?;
        let header = cookie("https://gateway.invalid", LOGIN, &token, MONTH);
        assert!(header.starts_with("__Host-sl-login="));
        assert!(header.contains("HttpOnly; SameSite=Strict; Max-Age=2592000; Secure"));
        assert_eq!(redeem(dir.path(), &token)?.0, "ada");
        assert!(redeem(dir.path(), "../invalid.0.x").is_err());
        user.portal_admin = true;
        store::save(&file, &user)?;
        assert!(redeem(dir.path(), &token).is_err());
        Ok(())
    }
}
