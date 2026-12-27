//! macOS Keychain / Linux Secret Service hold the vault key, never the data file.
use anyhow::{Context, Result, anyhow, ensure};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, AeadCore, KeyInit, OsRng},
};
use std::{env, fs, os::unix::fs::DirBuilderExt, path::PathBuf};

pub fn directory() -> Result<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME").context("HOME")?);
    #[cfg(target_os = "macos")]
    let data = home.join("Library/Application Support");
    #[cfg(target_os = "linux")]
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    let path = data.join("spacelibre/terminal");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)?;
    Ok(path)
}

#[cfg(not(test))]
fn key(create: bool) -> Result<[u8; 32]> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    #[cfg(target_os = "macos")]
    use keyring::Error;
    #[cfg(target_os = "linux")]
    use keyring_core::{Error, api::CredentialStoreApi};

    const SERVICE: &str = "cn.spacelibre.ssh";
    const USER: &str = "vault-v1";
    #[cfg(target_os = "macos")]
    let slot = keyring::Entry::new(SERVICE, USER)?;
    #[cfg(target_os = "linux")]
    let slot = {
        // keyring 3 recorded an explicit target. Do not match an entry in
        // another collection that happens to have the same service and user.
        let modifiers = std::collections::HashMap::from([("target", "default")]);
        dbus_secret_service_keyring_store::Store::new()?.build(SERVICE, USER, Some(&modifiers))?
    };
    match slot.get_password() {
        Ok(encoded) => STANDARD
            .decode(encoded)?
            .try_into()
            .map_err(|_| anyhow!("Invalid keychain entry")),
        Err(Error::NoEntry) if create && !directory()?.join("vault.bin").try_exists()? => {
            let bytes = XChaCha20Poly1305::generate_key(&mut OsRng);
            slot.set_password(&STANDARD.encode(bytes))?;
            Ok(bytes.into())
        }
        Err(e) => Err(e.into()),
    }
}
#[cfg(test)]
fn key(_: bool) -> Result<[u8; 32]> {
    static KEY: std::sync::OnceLock<[u8; 32]> = std::sync::OnceLock::new();
    Ok(*KEY.get_or_init(|| XChaCha20Poly1305::generate_key(&mut OsRng).into()))
}

pub fn protect(input: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(&key(encrypt)?.into());
    if encrypt {
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let mut bytes = b"SLV1".to_vec();
        bytes.extend_from_slice(&nonce);
        bytes.extend(
            cipher
                .encrypt(&nonce, input)
                .map_err(|_| anyhow!("Vault encryption failed"))?,
        );
        Ok(bytes)
    } else {
        ensure!(
            input.starts_with(b"SLV1") && input.len() >= 44,
            "Invalid vault"
        );
        let nonce = XNonce::from(<[u8; 24]>::try_from(&input[4..28])?);
        cipher
            .decrypt(&nonce, &input[28..])
            .map_err(|_| anyhow!("Vault authentication failed"))
    }
}
