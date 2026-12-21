use super::*;
use flate2::{Compression, write::GzEncoder};
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{Value, json};

fn keys() -> Ed25519KeyPair {
    Ed25519KeyPair::from_pkcs8(
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .unwrap()
            .as_ref(),
    )
    .unwrap()
}
fn fixture(k: &Ed25519KeyPair, v: &str) -> (Vec<u8>, Vec<u8>) {
    let parts = [b"desk".as_slice(), b"gateway", b"notices"];
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&parts.concat()).unwrap();
    let data = gz.finish().unwrap();
    let entry = |buf: &[u8]| json!({"bytes":buf.len(),"sha256":hex(&Sha256::digest(buf))});
    let mut package = entry(&data);
    package["files"] = json!(parts.map(entry));
    let raw = serde_json::to_vec(
        &json!({"schema":"spacelibre-ssh/1","version":v,"targets":{"windows-x64":package}}),
    )
    .unwrap();
    let envelope =
        json!({"payload":STANDARD.encode(&raw),"signature":STANDARD.encode(k.sign(&raw))});
    (serde_json::to_vec(&envelope).unwrap(), data)
}

#[test]
fn network_errors_switch_sources_but_verification_stops() {
    let order = [Source::Github, Source::Website, Source::Api];
    let mut tried = Vec::new();
    let result = through(&order, |s| {
        tried.push(s);
        match s {
            Source::Github => Err(anyhow::anyhow!("offline").context(Phase("index-download"))),
            Source::Website => Ok(42),
            Source::Api => panic!("mirror suffices"),
        }
    })
    .unwrap();
    assert_eq!(result, (42, Source::Website));
    assert_eq!(tried, &order[..2]);
    let mut attempted = Vec::new();
    through(&order, |s| {
        attempted.push(s);
        if s != Source::Api {
            return Err(
                anyhow::Error::new(io::Error::from(io::ErrorKind::ConnectionReset))
                    .context(Phase("package-read")),
            );
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(attempted, order);
    for phase in [
        "index-read",
        "signed-index",
        "archive-integrity",
        "file-integrity",
        "startup-probe",
        "cache-activate",
    ] {
        let mut calls = 0;
        let result: Result<((), Source)> = through(&order, |_| {
            calls += 1;
            Err(anyhow::anyhow!("untrusted data").context(Phase(phase)))
        });
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }
}

#[test]
fn refuses_untrusted_channel_and_noncanonical_versions() {
    let k = keys();
    let key = k.public_key().as_ref();
    let (raw, _) = fixture(&k, "0.0.31");
    assert!(decode(&raw, key, "linux-amd64").is_err());
    assert!(decode(&raw, keys().public_key().as_ref(), "windows-x64").is_err());
    let mut altered: Value = serde_json::from_slice(&raw).unwrap();
    altered["payload"] = json!(STANDARD.encode("changed"));
    assert!(decode(&serde_json::to_vec(&altered).unwrap(), key, "windows-x64").is_err());
    for bad in [
        "0.0.31/../",
        "0.0.031",
        "-1.2.4",
        "0.0.30-rc",
        "0.1",
        "0.1.2.3",
        "v1.2.3",
    ] {
        assert!(decode(&fixture(&k, bad).0, key, "windows-x64").is_err());
    }
    assert!(number("0.0.10").unwrap() > number("0.0.9").unwrap());
    assert!(bounded(b"toolong".as_slice(), 4).is_err());
}

#[test]
fn protects_existing_installation_on_partial_download_tampering_and_probe_failure() -> Result<()> {
    let k = keys();
    let key = k.public_key().as_ref();
    let root = tempfile::tempdir()?;
    let dir = root.path();
    let target = "windows-x64";
    let get = |base: &str| {
        candidate(dir, base, key, target)
            .unwrap()
            .map(|(_, r)| r.version)
    };
    let (raw, data) = fixture(&k, "0.0.29");
    let first = decode(&raw, key, target)?;
    stage(dir, &first, &raw, &data[..], |_, _| Ok(()))?;
    assert_eq!(get("0.0.28").as_deref(), Some("0.0.29"));
    assert!(get("0.0.29").is_none());
    assert!(get("0.0.30").is_none());
    let (raw, data) = fixture(&k, "0.0.30");
    let next = decode(&raw, key, target)?;
    struct Stalled;
    impl Read for Stalled {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::TimedOut.into())
        }
    }
    let stalled = stage(dir, &next, &raw, Stalled, |_, _| panic!("invalid stream")).unwrap_err();
    assert!(lost_stream(&stalled));
    assert_eq!(failure(&stalled)["phase"], "package-read");
    let mut changed = data.clone();
    changed[2] ^= 1;
    for bad in [
        &data[..data.len() - 1],
        &changed[..],
        &[data.clone(), vec![1]].concat()[..],
    ] {
        let broken = stage(dir, &next, &raw, bad, |_, _| panic!("must not execute")).unwrap_err();
        assert!(!lost_stream(&broken));
    }
    assert!(stage(dir, &next, &raw, &data[..], |_, _| bail!("won't boot")).is_err());
    assert!(!dir.join("v0.0.30").exists());
    let installed = stage(dir, &next, &raw, &data[..], |_, _| Ok(()))?;
    assert_eq!(get("0.0.28").as_deref(), Some("0.0.30"));
    fs::write(installed.join("spacelibre-gateway.exe"), b"changed")?;
    assert_eq!(get("0.0.28").as_deref(), Some("0.0.29"));
    Ok(())
}

#[test]
fn persistent_opt_out_and_single_writer() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path();
    assert!(enabled(dir));
    atomic(dir, "disabled", b"1")?;
    run_check(dir, false, VERSION)?;
    assert!(!status(dir).auto);
    assert!(!dir.join("state.json").exists());
    let guard = writer(dir)?;
    assert!(writer(dir).is_err());
    record(dir, "downloading", "0.0.30")?;
    assert_eq!(status(dir).stage, "downloading");
    drop(guard);
    assert_eq!(status(dir).stage, "error");
    Ok(())
}

#[test]
fn failure_summary_excludes_raw_errors() {
    #[cfg(windows)]
    {
        let proxy = manual_proxy(
            "http=localhost:8080;https=127.0.0.1:8090",
            "*.example.org;github.com",
        )
        .unwrap();
        assert_eq!(proxy.port(), 8090);
        assert!(proxy.is_no_proxy(&"https://github.com".parse().unwrap()));
        assert!(!proxy.is_no_proxy(&"https://api.github.com".parse().unwrap()));
        assert!(manual_proxy("http=only:8080", "").is_none());
        assert!(manual_proxy("user@example.org:80", "").is_none());
    }
    let e = anyhow::anyhow!("private path and query")
        .context(Direct("dns"))
        .context(Phase("signed-index"));
    let summary = failure(&e);
    assert_eq!(summary["phase"], "signed-index");
    assert_eq!(summary["direct"], "dns");
    assert!(!summary.to_string().contains("private"));
    let e = anyhow::Error::from(io::Error::from_raw_os_error(5)).context(Phase("startup-probe"));
    assert_eq!(failure(&e)["os"], 5);
    assert_eq!(failure(&e)["kind"], "io");
}

#[test]
fn activation_retries_only_transient_windows_locks() {
    for (windows, code, attempts) in [
        (true, 5, 7),
        (true, 32, 7),
        (true, 33, 7),
        (false, 5, 1),
        (true, 3, 1),
    ] {
        let mut count = 0;
        let result = retry_rename(
            || {
                count += 1;
                Err(io::Error::from_raw_os_error(code))
            },
            windows,
            |_| {},
        );
        assert_eq!(result.unwrap_err().raw_os_error(), Some(code));
        assert_eq!(count, attempts);
    }
    let mut calls = 0;
    retry_rename(
        || {
            calls += 1;
            if calls < 3 {
                return Err(io::Error::from_raw_os_error(5));
            }
            Ok(())
        },
        true,
        |_| {},
    )
    .unwrap();
    assert_eq!(calls, 3);
}

// Explicit release smoke run only. Uses production trust, URLs and probes but a
// disposable cache, never the user's installed programs or vault.
#[test]
#[ignore = "Requires a published release matching this build"]
fn published_channel() -> Result<()> {
    let cache = tempfile::tempdir()?;
    run_check(cache.path(), true, "0.0.0")?;
    let (_, r) =
        candidate(cache.path(), "0.0.0", &pin()?, platform()?)?.context("No staged update")?;
    assert_eq!(r.version, VERSION);
    assert!(candidate(cache.path(), VERSION, &pin()?, platform()?)?.is_none());
    Ok(())
}

#[test]
#[ignore = "Requires access to the GitHub release API"]
fn release_asset_api_fallback() -> Result<()> {
    let name = "spacelibre-ssh-0.0.28-SHA256SUMS.txt";
    let data = bounded(api_asset(Some("0.0.28"), name, 30)?, 4096)?;
    assert_eq!(
        hex(&Sha256::digest(&data)),
        "fe6f23a3a0d76e07eeff399aa022a738ec7c09d8a00eb7bedcb69a2a506bc5c8"
    );
    assert_eq!(
        package(&[Source::Github, Source::Api], "0.0.28", name, |r| bounded(
            r, 4096
        ))?,
        data
    );
    Ok(())
}
