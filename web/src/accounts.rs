use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use spacelibre_web::{Target, identifier};
use std::{
    fs,
    path::{Path, PathBuf},
};
use subtle::ConstantTimeEq;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    token_hash: String,
    pub targets: Vec<Target>,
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
fn validate(t: &Target) -> Result<()> {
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
    pub fn permits(&self, hash: &str) -> bool {
        hash.len() == 43 && bool::from(self.token_hash.as_bytes().ct_eq(hash.as_bytes()))
    }
}
pub fn change(dir: &Path, op: &str, args: &[String]) -> Result<()> {
    let name = args.first().context("Missing account")?;
    let path = account_file(dir, name)?;
    let mut account = if op == "add-user" {
        ensure!(!path.try_exists()?, "Account exists");
        Account {
            token_hash: String::new(),
            targets: vec![],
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
        "revoke" if args.len() == 2 => {
            ensure!(
                account.targets.iter().any(|v| v.id == args[1]),
                "Unknown target"
            );
            account.targets.retain(|v| v.id != args[1]);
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
    if let Some(token) = reveal {
        println!("{token}")
    }
    Ok(())
}
#[test]
fn scoped_credentials() -> Result<()> {
    let dir = tempfile::tempdir()?;
    assert!(account_file(dir.path(), "../account").is_err());
    assert!(account_file(dir.path(), "ALICE").is_err());
    let a = Account {
        token_hash: hash("private"),
        targets: vec![],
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
