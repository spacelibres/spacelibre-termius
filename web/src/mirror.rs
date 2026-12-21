//! Separate read-only origin worker. Never load account data, run packages,
//! follow manifest-supplied URLs or read from our own mirror.
use crate::{
    deployment,
    updates::{self, Entry, Source},
};
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

const ORIGIN: &[Source] = &[Source::Github, Source::Api];
use spacelibre_web::INSTALLERS;
const TARGETS: &[&str] = &["windows-x64", "linux-amd64", "macos-universal"];

fn readable(path: &Path, directory: bool) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            path,
            fs::Permissions::from_mode(if directory { 0o755 } else { 0o644 }),
        )?;
    }
    #[cfg(not(unix))]
    let _ = (path, directory);
    Ok(())
}

fn publish(
    root: &Path,
    raw: &[u8],
    key: &[u8],
    mut fetch: impl FnMut(&str, &str, &Entry, &Path) -> Result<()>,
) -> Result<u32> {
    let manifest = updates::manifest(raw, key)?;
    let version = &manifest.version;
    let patch = deployment::patch(version)?;
    let public = root.join("public");
    fs::create_dir_all(&public)?;
    let index = public.join(updates::INDEX);
    if index.try_exists()? {
        let old = fs::read(&index)?;
        let prior = updates::manifest(&old, key)?;
        ensure!(
            patch >= deployment::patch(&prior.version)?,
            "Older signed release"
        );
        if version == &prior.version {
            ensure!(old == raw, "Release changed in place");
        }
    }
    let prefix = format!("spacelibre-ssh-{version}-");
    let folder = public.join(format!("v{version}"));
    let signature = format!("{prefix}update.signed");
    let mut files = Vec::new();
    for suffix in INSTALLERS {
        let entry = manifest
            .downloads
            .get(*suffix)
            .context("Missing installer")?;
        ensure!((1..=updates::MAX_BYTES).contains(&entry.bytes));
        files.push((format!("{prefix}{suffix}"), entry));
    }
    for target in TARGETS {
        updates::decode(raw, key, target)?;
        files.push((
            format!("{prefix}{target}.update"),
            &manifest.targets[*target].archive,
        ));
    }
    // Stage outside Caddy's root. Nothing becomes public until every byte is verified.
    if !folder.try_exists()? {
        let tmp = tempfile::tempdir_in(root)?;
        for (name, entry) in &files {
            let path = tmp.path().join(name);
            fetch(version, name, entry, &path)?;
            let mut file = File::open(&path)?;
            updates::verify(&mut file, entry)?;
            readable(&path, false)?;
        }
        fs::write(tmp.path().join(&signature), raw)?;
        readable(&tmp.path().join(&signature), false)?;
        readable(tmp.path(), true)?;
        fs::rename(tmp.path(), &folder)?;
    } else {
        // Recover a crash between the directory rename and index replacement.
        ensure!(
            fs::read(folder.join(signature))? == raw,
            "Conflicting release"
        );
        for (name, entry) in &files {
            updates::verify(&mut File::open(folder.join(name))?, entry)?;
        }
    }
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    file.write_all(raw)?;
    file.as_file().sync_all()?;
    readable(file.path(), false)?;
    file.persist(index)?;
    Ok(patch)
}

fn sync(root: &Path) -> Result<u32> {
    let (raw, _) = updates::index(ORIGIN)?;
    publish(
        root,
        &raw,
        &updates::pin()?,
        |version, name, entry, path| {
            updates::package(ORIGIN, version, name, |input| {
                let mut file = File::create(path)?;
                std::io::copy(&mut input.take(entry.bytes + 1), &mut file)
                    .context(updates::Phase("package-read"))?;
                file.sync_all()?;
                Ok(())
            })
        },
    )
}

pub fn watch() -> Result<()> {
    ensure!(cfg!(target_os = "linux"), "Linux service only");
    let root = Path::new("/var/lib/slssh-mirror");
    let mut seen = 0;
    let mut next = Instant::now();
    loop {
        let announced =
            deployment::published(Path::new(deployment::RELEASE_DIR)).unwrap_or_default();
        if announced > seen || Instant::now() >= next {
            seen = seen.max(announced);
            let delay = match sync(root) {
                Ok(patch) if patch >= seen => {
                    println!("Verified download mirror 0.0.{patch}");
                    3600
                }
                Ok(_) => 120,
                Err(e) => {
                    eprintln!("Download mirror deferred: {}", updates::category(&e));
                    120
                }
            };
            next = Instant::now() + Duration::from_secs(delay);
        }
        thread::sleep(Duration::from_secs(6));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    use serde_json::json;
    use sha2::{Digest, Sha256};

    fn fixture(k: &Ed25519KeyPair, v: &str) -> Vec<u8> {
        let mut data = json!({"schema":"spacelibre-ssh/1","version":v,"targets":{},"downloads":{}});
        let meta = json!({"bytes":4,"sha256":updates::hex(&Sha256::digest(b"test"))});
        for name in INSTALLERS {
            data["downloads"][name] = meta.clone();
        }
        for target in TARGETS {
            let mut package = meta.clone();
            package["files"] = json!(vec![
                meta.clone();
                if *target == "macos-universal" { 10 } else { 3 }
            ]);
            data["targets"][target] = package;
        }
        let bytes = serde_json::to_vec(&data).unwrap();
        serde_json::to_vec(
            &json!({"payload":STANDARD.encode(&bytes),"signature":STANDARD.encode(k.sign(&bytes))}),
        )
        .unwrap()
    }

    #[test]
    fn mirror_requires_complete_authenticated_release_and_preserves_previous_index() -> Result<()> {
        let k = Ed25519KeyPair::from_pkcs8(
            Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
                .unwrap()
                .as_ref(),
        )
        .unwrap();
        let key = k.public_key().as_ref();
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let public = root.join("public");
        let first = fixture(&k, "0.0.44");
        let next = fixture(&k, "0.0.45");
        let good = |_: &str, _: &str, _: &Entry, path: &Path| -> Result<()> {
            fs::write(path, b"test")?;
            Ok(())
        };
        assert!(publish(root, &first, &[0; 32], |_, _, _, _| panic!()).is_err());
        assert_eq!(publish(root, &first, key, good)?, 44);
        assert_eq!(publish(root, &first, key, |_, _, _, _| panic!())?, 44);
        assert_eq!(fs::read_dir(public.join("v0.0.44"))?.count(), 10);
        let mut count = 0;
        assert!(
            publish(root, &next, key, |_, _, _, p| {
                count += 1;
                fs::write(p, if count == 9 { b"oops" } else { b"test" })?;
                Ok(())
            })
            .is_err()
        );
        assert_eq!(count, 9);
        assert!(!public.join("v0.0.45").exists());
        assert_eq!(fs::read(public.join(updates::INDEX))?, first);
        assert_eq!(publish(root, &next, key, good)?, 45);
        assert!(publish(root, &first, key, good).is_err());
        assert_eq!(fs::read(public.join(updates::INDEX))?, next);
        assert!(public.join("v0.0.44").is_dir());
        Ok(())
    }
}
