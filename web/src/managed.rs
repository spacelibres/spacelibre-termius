//! Only server-side operators can enable one provisioned identity on a manual grant.
//! Never accept a file name, host key or SSH option from the browser.
use crate::accounts::{self, Account};
use anyhow::{Context, Result, ensure};
use spacelibre_web::{Target, identifier};
use std::{fs, path::Path};

pub fn basename(account: &str, id: &str) -> Result<String> {
    for part in [account, id] {
        ensure!(
            identifier(part) && part == part.to_ascii_lowercase(),
            "Use lowercase identifiers for managed keys"
        );
    }
    Ok(format!("managed.{account}.{id}"))
}

pub fn validate(dir: &Path, user: &str, account: &Account, id: &str) -> Result<()> {
    let target = account
        .targets
        .iter()
        .find(|t| t.id == id)
        .context("Unknown target")?;
    accounts::validate(target)?;
    ensure!(
        !account.cloud.values().flatten().any(|name| name == id),
        "Manual grants only"
    );
    let prefix = basename(user, id)?;
    for ext in ["key", "known"] {
        let meta = dir.join(format!("{prefix}.{ext}")).symlink_metadata()?;
        ensure!(
            meta.is_file() && (1..=262144).contains(&meta.len()),
            "Expected a non-empty regular file up to 256 KiB"
        );
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            ensure!(meta.file_attributes() & 0x400 == 0, "No reparse points");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if ext == "key" {
                ensure!(
                    meta.permissions().mode() & 0o077 == 0,
                    "Private key must be owner-only"
                );
            }
        }
    }
    // No automatically selected sibling certificate or public identity.
    for suffix in ["-cert.pub", ".pub"] {
        ensure!(
            !dir.join(format!("{prefix}.key{suffix}")).try_exists()?,
            "Unexpected companion identity"
        );
    }
    pinned(
        &fs::read_to_string(dir.join(format!("{prefix}.known")))?,
        target,
    )
}

fn pinned(text: &str, target: &Target) -> Result<()> {
    let label = if target.port == 22 {
        target.address.clone()
    } else {
        format!("[{}]:{}", target.address, target.port)
    };
    let mut lines = text.lines();
    let mut fields = lines.next().unwrap_or_default().split_ascii_whitespace();
    ensure!(
        fields.next() == Some(&label)
            && fields.next().is_some()
            && fields.next().is_some()
            && lines.next().is_none(),
        "Expected a single exact known_hosts entry for the granted endpoint"
    );
    Ok(())
}

#[test]
fn exact_binding() -> Result<()> {
    let mut t = Target {
        id: "db".into(),
        name: "example".into(),
        address: "db.invalid".into(),
        user: "test".into(),
        port: 2222,
    };
    assert!(basename("user", "a/b").is_err());
    assert!(basename("user", "DB").is_err());
    assert_ne!(basename("user", "db")?, basename("user2", "db")?);
    pinned("[db.invalid]:2222 ssh-ed25519 example\n", &t)?;
    assert!(pinned("[db.invalid]:2222 ssh-ed25519 example\n* other key", &t).is_err());
    assert!(pinned("* ssh-ed25519 example", &t).is_err());
    t.port = 22;
    assert!(pinned("[db.invalid]:2222 ssh-ed25519 example", &t).is_err());
    pinned("db.invalid ssh-ed25519 example", &t)
}
