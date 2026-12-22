use crate::store;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use spacelibre_web::{Target, identifier};
use std::collections::BTreeMap;
use std::{
    fs,
    path::{Path, PathBuf},
};
use subtle::ConstantTimeEq;
use totp_rs::{Algorithm, Secret, TOTP};

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Read,
    Write,
}
fn otp(name: &str, secret: Vec<u8>) -> Result<TOTP> {
    Ok(TOTP::new(
        Algorithm::SHA1,
        6,
        0,
        30,
        secret,
        Some("spacelibre SSH".into()),
        name.into(),
    )?)
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub(super) token_hash: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub portal_admin: bool,
    pub targets: Vec<Target>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub managed_keys: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub teams: BTreeMap<String, Role>,
    #[serde(default)]
    totp: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub paid_until: Option<u64>,
    #[serde(default)]
    pub stripe: crate::billing::Binding,
    #[serde(default)]
    pub support_agent: bool,
    #[serde(default)]
    pub cloud: BTreeMap<String, Vec<String>>,
}
pub fn account_file(dir: &Path, name: &str) -> Result<PathBuf> {
    ensure!(
        identifier(name) && name == name.to_ascii_lowercase(),
        "Use lowercase a-z, 0-9, _ or - for accounts"
    );
    Ok(dir.join(format!("account-{name}.json")))
}
pub fn read(dir: &Path, name: &str) -> Result<Account> {
    let account: Account = serde_json::from_slice(&fs::read(account_file(dir, name)?)?)?;
    for target in &account.targets {
        validate(target)?;
    }
    Ok(account)
}
pub fn validate(t: &Target) -> Result<()> {
    ensure!(
        identifier(&t.id)
            && t.port != 0
            && !t.name.is_empty()
            && t.name.len() <= 128
            && !t.name.chars().any(char::is_control),
        "Invalid target"
    );
    for (v, extra) in [(&t.address, ".:-_"), (&t.user, ".-_@")] {
        ensure!(
            !v.is_empty()
                && v.len() <= 255
                && !v.starts_with('-')
                && v.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || extra.as_bytes().contains(&c)),
            "Invalid address or username"
        );
    }
    Ok(())
}
pub fn hash(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token))
}
impl Account {
    pub fn privileged_session(&self) -> bool {
        self.portal_admin
            || self.totp.is_some()
            || self.support_agent
            || !self.managed_keys.is_empty()
    }
    pub fn new_token(token: &str) -> Self {
        Self {
            token_hash: hash(token),
            ..Default::default()
        }
    }
    pub fn fingerprint(&self) -> Result<String> {
        Ok(hash(&serde_json::to_string(self)?))
    }
    pub fn enabled(&self) -> bool {
        !self.token_hash.is_empty() && self.paid_until.is_none_or(|end| end > store::now())
    }
    pub fn permits(&self, hash: &str) -> bool {
        hash.len() == 43 && bool::from(self.token_hash.as_bytes().ct_eq(hash.as_bytes()))
    }
}
pub fn change(dir: &Path, op: &str, args: &[String]) -> Result<()> {
    let _lock = store::lock(dir)?;
    let name = args.first().context("Missing account")?;
    let path = account_file(dir, name)?;
    let mut account = if op == "add-user" {
        ensure!(!path.try_exists()?, "Account exists");
        Account {
            token_hash: String::new(),
            ..Default::default()
        }
    } else {
        read(dir, name)?
    };
    let mut reveal = None;
    match op {
        "add-user" | "rotate" if args.len() == 1 => {
            let mut secret = [0u8; 32];
            getrandom::fill(&mut secret).map_err(|e| anyhow::anyhow!("{e}"))?;
            let token = URL_SAFE_NO_PAD.encode(secret);
            account.token_hash = hash(&token);
            reveal = Some(token);
        }
        "team" if args.len() == 3 => {
            let team = &args[1];
            ensure!(
                identifier(team) && team == &team.to_ascii_lowercase(),
                "Invalid team"
            );
            match args[2].as_str() {
                "read" => {
                    account.teams.insert(team.clone(), Role::Read);
                }
                "write" => {
                    account.teams.insert(team.clone(), Role::Write);
                }
                "remove" => {
                    ensure!(account.teams.remove(team).is_some(), "Unknown membership");
                }
                _ => bail!("Use read, write or remove"),
            }
        }
        "totp-enable" if args.len() == 1 => {
            ensure!(account.totp.is_none(), "Already enrolled");
            let mut bytes = vec![0; 20];
            getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
            let authenticator = otp(name, bytes)?;
            account.totp = Some(authenticator.get_secret_base32());
            reveal = Some(authenticator.get_url());
        }
        "totp-disable" if args.len() == 1 => account.totp = None,
        "sso-link" if args.len() == 2 => {
            let email = args[1].to_ascii_lowercase();
            ensure!(
                email.split('@').count() == 2
                    && !email.starts_with('@')
                    && !email.ends_with('@')
                    && !email.chars().any(char::is_whitespace),
                "Invalid email"
            );
            account.email = Some(email)
        }
        "sso-unlink" if args.len() == 1 => account.email = None,
        "portal-admin" if args.len() == 2 => {
            account.portal_admin = match args[1].as_str() {
                "on" if account.enabled() => true,
                "off" => false,
                _ => bail!("Expected active account and on or off"),
            };
        }
        "support-agent" if args.len() == 2 => {
            account.support_agent = match args[1].as_str() {
                "on" => true,
                "off" => false,
                _ => bail!("Use on or off"),
            }
        }
        "billing-require" if args.len() == 1 => {
            ensure!(account.paid_until.is_none(), "Subscription already enabled");
            account.stripe = crate::billing::Binding::new()?;
            account.paid_until = Some(0)
        }
        "billing-off" if args.len() == 1 => {
            account.paid_until = None;
            account.stripe = Default::default();
        }
        "billing-reset" if args.len() == 1 && account.paid_until.is_some() => {
            account.stripe = crate::billing::Binding::new()?;
            account.paid_until = Some(0)
        }
        "disable" if args.len() == 1 => account.token_hash.clear(),
        "grant" if args.len() == 6 => {
            let t = Target {
                id: args[1].clone(),
                name: args[2].clone(),
                address: args[3].clone(),
                port: args[4].parse()?,
                user: args[5].clone(),
            };
            validate(&t)?;
            ensure!(
                !account.targets.iter().any(|v| v.id == t.id),
                "Target exists"
            );
            account.targets.push(t);
        }
        "managed-key" if args.len() == 3 => {
            let id = &args[1];
            match args[2].as_str() {
                "on" => {
                    crate::managed::validate(dir, name, &account, id)?;
                    ensure!(account.managed_keys.insert(id.clone()), "Already enabled");
                }
                "off" => ensure!(account.managed_keys.remove(id), "No managed key"),
                _ => bail!("Use on or off"),
            }
        }
        "revoke" if args.len() == 2 => {
            account.managed_keys.remove(&args[1]);
            ensure!(
                account.targets.iter().any(|v| v.id == args[1]),
                "Unknown target"
            );
            account.targets.retain(|v| v.id != args[1]);
            for ids in account.cloud.values_mut() {
                ids.retain(|id| id != &args[1]);
            }
        }
        _ => bail!(super::USAGE),
    }
    let mut out = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut out, &account)?;
    out.as_file().sync_all()?;
    if op == "add-user" {
        out.persist_noclobber(path)?;
    } else {
        out.persist(path)?;
    }
    let resource = match op {
        "team" => format!("{name}/{}/{}", args[1], args[2]),
        "managed-key" => format!("{name}/{}/{}", args[1], args[2]),
        "grant" | "revoke" => format!("{name}/{}", args[1]),
        _ => name.to_string(),
    };
    store::audit(dir, "@admin", op, &resource)?;
    if let Some(token) = reveal {
        println!("{token}")
    }
    Ok(())
}
#[derive(Default, Serialize, Deserialize)]
struct Attempts {
    step: u64,
    count: u8,
    accepted: bool,
}

pub fn authenticate(
    dir: &Path,
    name: &str,
    token: &str,
    code: &str,
    identity: Option<&str>,
) -> Result<Account> {
    let _lock = store::lock(dir)?;
    let account = read(dir, name)?;
    ensure!(account.enabled());
    if let Some(email) = &account.email {
        ensure!(identity.is_some_and(|v| email.eq_ignore_ascii_case(v)));
    } else {
        ensure!(token.len() == 43 && account.permits(&hash(token)));
    }
    if let Some(secret) = &account.totp {
        let now = store::now();
        let path = dir.join(format!("attempts-{name}.json"));
        let mut state: Attempts = if path.try_exists()? {
            serde_json::from_slice(&fs::read(&path)?)?
        } else {
            Attempts::default()
        };
        if now / 30 > state.step {
            state = Attempts {
                step: now / 30,
                ..Default::default()
            };
        }
        ensure!(now / 30 == state.step && !state.accepted && state.count < 5);
        state.count += 1;
        state.accepted = code.len() == 6
            && otp(name, Secret::Encoded(secret.clone()).to_bytes()?)?.check(code, now);
        store::save(&path, &state)?;
        ensure!(state.accepted);
    }
    Ok(account)
}

#[test]
fn scoped_credentials() -> Result<()> {
    let dir = tempfile::tempdir()?;
    assert!(account_file(dir.path(), "../account").is_err());
    assert!(account_file(dir.path(), "ALICE").is_err());
    let a = Account {
        token_hash: hash("private"),
        ..Default::default()
    };
    assert!(a.permits(&hash("private")));
    assert!(!a.permits(&hash("not-the-same")));
    let mut t = Target {
        id: "a".into(),
        name: "test".into(),
        address: "-F".into(),
        user: "admin".into(),
        port: 22,
    };
    assert!(validate(&t).is_err());
    t.address = "::1".into();
    validate(&t)
}
