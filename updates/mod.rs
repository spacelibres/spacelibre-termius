//! Shared by desktop and gateway. Only a completely verified, newer directory
//! can take over. The Windows desktop may later refresh its installed launcher.
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::GzDecoder;
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES: &str = "https://github.com/spacelibres/spacelibre-termius/releases";
pub(super) const MAX_INDEX: u64 = 32 * 1024;
pub(super) const MAX_BYTES: u64 = 128 * 1024 * 1024;
const INTERVAL: u64 = 15 * 60;

pub(super) fn platform() -> Result<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("windows", "x86_64") => Ok("windows-x64"),
        ("linux", "x86_64") => Ok("linux-amd64"),
        ("macos", "x86_64" | "aarch64") => Ok("macos-universal"),
        _ => bail!("No update channel for this platform"),
    }
}

pub(super) fn root() -> Result<PathBuf> {
    ensure!(
        env::var_os("SPACELIBRE_DISABLE_UPDATES").is_none(),
        "Updates disabled by administrator"
    );
    #[cfg(windows)]
    let home = PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?);
    #[cfg(unix)]
    let home = {
        // Never run a user's download in an elevated Unix process.
        ensure!(
            unsafe { libc::geteuid() != 0 && libc::geteuid() == libc::getuid() },
            "Run as an ordinary user"
        );
        PathBuf::from(env::var_os("HOME").context("HOME")?)
    };
    #[cfg(target_os = "macos")]
    let home = home.join("Library/Application Support");
    #[cfg(target_os = "linux")]
    let home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    ensure!(home.is_absolute(), "Invalid data directory");
    let dir = home.join("spacelibre/updates-v1").join(platform()?);
    let mut create = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        create.mode(0o700);
    }
    create.recursive(true).create(&dir)?;
    Ok(dir)
}

pub(super) fn number(v: &str) -> Result<[u32; 3]> {
    let p: Vec<_> = v.split('.').collect();
    ensure!(p.len() == 3, "Invalid release number");
    let n = [p[0].parse()?, p[1].parse()?, p[2].parse()?];
    ensure!(
        format!("{}.{}.{}", n[0], n[1], n[2]) == v,
        "Noncanonical release"
    );
    Ok(n)
}

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}
#[derive(Deserialize)]
pub(super) struct Manifest {
    schema: String,
    pub(super) version: String,
    pub(super) targets: HashMap<String, Package>,
    #[serde(default)]
    #[allow(dead_code)] // Used only by the gateway's mirror worker.
    pub(super) downloads: HashMap<String, Entry>,
}
#[derive(Deserialize)]
pub(super) struct Package {
    #[serde(flatten)]
    pub(super) archive: Entry,
    pub(super) files: Vec<Entry>,
}
#[derive(Deserialize)]
pub(super) struct Entry {
    pub(super) bytes: u64,
    pub(super) sha256: String,
}

pub(super) struct Release {
    pub(super) version: String,
    pub(super) package: Package,
    pub(super) names: Vec<String>,
}
pub(super) fn pin() -> Result<Vec<u8>> {
    Ok(STANDARD.decode(include_str!("public-key.txt").trim())?)
}
pub(super) fn manifest(raw: &[u8], key: &[u8]) -> Result<Manifest> {
    ensure!(raw.len() as u64 <= MAX_INDEX, "Index too large");
    let msg: Envelope = serde_json::from_slice(raw)?;
    let data = STANDARD.decode(msg.payload)?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&data, &STANDARD.decode(msg.signature)?)
        .map_err(|_| anyhow::anyhow!("Update signature rejected"))?;
    let manifest: Manifest = serde_json::from_slice(&data)?;
    ensure!(
        manifest.schema == "spacelibre-ssh/1",
        "Unexpected update format"
    );
    number(&manifest.version)?;
    Ok(manifest)
}

pub(super) fn decode(raw: &[u8], key: &[u8], target: &str) -> Result<Release> {
    let mut manifest = manifest(raw, key)?;
    let package = manifest.targets.remove(target).context("Missing target")?;
    // File names are compiled in. A release cannot supply paths or arguments.
    let mut paths: HashMap<String, Vec<String>> = serde_json::from_str(include_str!("files.json"))?;
    let names = paths.remove(target).context("Unsupported target")?;
    ensure!(names.len() == package.files.len(), "Missing update files");
    for entry in std::iter::once(&package.archive).chain(&package.files) {
        ensure!(
            (1..=MAX_BYTES).contains(&entry.bytes)
                && entry.sha256.len() == 64
                && entry.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid size or digest"
        );
    }
    ensure!(
        package.files.iter().map(|f| f.bytes).sum::<u64>() <= MAX_BYTES,
        "Update too large"
    );
    Ok(Release {
        version: manifest.version,
        package,
        names,
    })
}

fn bounded(input: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    input.take(limit + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= limit, "Response too large");
    Ok(data)
}
pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for b in bytes {
        write!(out, "{b:02x}").unwrap();
    }
    out
}
pub(super) fn verify(file: &mut File, entry: &Entry) -> Result<()> {
    ensure!(
        file.metadata()?.len() == entry.bytes,
        "Update length mismatch"
    );
    file.rewind()?;
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    ensure!(
        hex(&hash.finalize()) == entry.sha256,
        "Update checksum mismatch"
    );
    Ok(())
}
pub(super) fn verified(dir: &Path, version: &str, key: &[u8], target: &str) -> Result<Release> {
    let raw = bounded(File::open(dir.join("signed.json"))?, MAX_INDEX)?;
    let release = decode(&raw, key, target)?;
    ensure!(release.version == version, "Wrong update directory");
    for (name, entry) in release.names.iter().zip(&release.package.files) {
        let path = dir.join(name);
        ensure!(
            path.symlink_metadata()?.is_file(),
            "Expected a regular file"
        );
        verify(&mut File::open(path)?, entry)?;
    }
    Ok(release)
}
fn versions(dir: &Path, newer_than: [u32; 3]) -> Result<Vec<([u32; 3], PathBuf)>> {
    let mut found = Vec::new();
    for item in fs::read_dir(dir)?.flatten() {
        if let Some(name) = item.file_name().to_str()
            && let Some(version) = name.strip_prefix('v')
            && let Ok(n) = number(version)
            && n > newer_than
            && item.file_type()?.is_dir()
        {
            found.push((n, item.path()));
        }
    }
    found.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
    Ok(found)
}
pub(super) fn candidate(
    dir: &Path,
    base: &str,
    key: &[u8],
    target: &str,
) -> Result<Option<(PathBuf, Release)>> {
    for (_, path) in versions(dir, number(base)?)? {
        let v = path.file_name().unwrap().to_str().unwrap();
        if let Ok(release) = verified(&path, &v[1..], key, target) {
            return Ok(Some((path, release)));
        }
    }
    Ok(None)
}
pub(super) fn probe(path: &Path, version: &str) -> Result<()> {
    let mut cmd = Command::new(path);
    cmd.args(["--update-probe", version])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn()?;
    let start = Instant::now();
    loop {
        if let Some(result) = child.try_wait()? {
            ensure!(result.success(), "Update startup check failed");
            return Ok(());
        }
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Update startup check timed out");
        }
        thread::sleep(Duration::from_millis(40));
    }
}

// In the dedicated Linux server cache all package and file hashes still
// have to match. Only the gateway runs on this machine.
fn startup_targets(names: &[String], linux_gateway: bool, dedicated: bool) -> &[String] {
    if linux_gateway && dedicated {
        &names[1..2]
    } else {
        &names[..2]
    }
}

#[test]
fn dedicated_gateway_always_probes_the_gateway() {
    let names = [
        "desktop".to_owned(),
        "gateway".to_owned(),
        "notices".to_owned(),
    ];
    for (server, dedicated) in [(false, true), (false, false), (true, false)] {
        assert_eq!(startup_targets(&names, server, dedicated), &names[..2]);
    }
    assert_eq!(startup_targets(&names, true, true), &names[1..2]);
}

// Windows can hold the freshly probed executables briefly after process exit.
// Retry the same atomic rename only, never download or verification errors.
pub(super) fn retry_rename(
    mut rename: impl FnMut() -> io::Result<()>,
    windows: bool,
    sleep: impl Fn(Duration),
) -> io::Result<()> {
    for millis in [50, 100, 200, 400, 800, 1200] {
        match rename() {
            Err(e) if windows && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                sleep(Duration::from_millis(millis));
            }
            result => return result,
        }
    }
    rename()
}

fn stage(
    dir: &Path,
    release: &Release,
    raw: &[u8],
    input: impl Read,
    check: impl Fn(&Path, &str) -> Result<()>,
) -> Result<PathBuf> {
    let temp = tempfile::Builder::new()
        .prefix("pending-")
        .tempdir_in(dir)?;
    let mut archive = tempfile::tempfile_in(dir)?;
    let mut reader = input.take(release.package.archive.bytes + 1);
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let n = match reader.read(&mut buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => result.context(Phase("package-read"))?,
        };
        if n == 0 {
            break;
        }
        archive.write_all(&buffer[..n])?;
    }
    verify(&mut archive, &release.package.archive).context(Phase("archive-integrity"))?;
    archive.rewind()?;
    let mut decoder = GzDecoder::new(archive);
    for (i, (name, entry)) in release.names.iter().zip(&release.package.files).enumerate() {
        let path = temp.path().join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut file = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)?;
        io::copy(&mut Read::by_ref(&mut decoder).take(entry.bytes), &mut file)?;
        verify(&mut file, entry).context(Phase("file-integrity"))?;
        #[cfg(unix)]
        if i < 2 {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o700))?;
        }
        #[cfg(windows)]
        let _ = i;
        file.sync_all()?;
    }
    ensure!(decoder.read(&mut [0])? == 0, "Unexpected data in update");
    let linux_gateway = cfg!(target_os = "linux") && env!("CARGO_PKG_NAME") == "spacelibre-web";
    let dedicated =
        env::var_os("SPACELIBRE_HEADLESS_GATEWAY").as_deref() == Some(std::ffi::OsStr::new("1"));
    for name in startup_targets(&release.names, linux_gateway, dedicated) {
        check(&temp.path().join(name), &release.version).context(Phase("startup-probe"))?;
    }
    fs::write(temp.path().join("signed.json"), raw)?;
    let dest = dir.join(format!("v{}", release.version));
    if dest.try_exists()? {
        // The caller skips already valid releases. Isolate a damaged copy.
        let broken = tempfile::tempdir_in(dir)?;
        fs::rename(&dest, broken.path().join("damaged"))?;
    }
    retry_rename(
        || fs::rename(temp.path(), &dest),
        cfg!(windows),
        thread::sleep,
    )
    .context(Phase("cache-activate"))?;
    Ok(dest)
}

#[cfg(windows)]
fn manual_proxy(setting: &str, bypass: &str) -> Option<ureq::Proxy> {
    let entry = if setting.contains('=') {
        setting
            .split(';')
            .filter_map(|item| item.split_once('='))
            .find(|(scheme, _)| scheme.trim().eq_ignore_ascii_case("https"))?
            .1
    } else {
        setting
    };
    let endpoint = entry.trim().strip_prefix("http://").unwrap_or(entry.trim());
    if endpoint.contains(['@', '/', '?', '#', ';']) {
        return None;
    }
    let parsed = ureq::Proxy::new(&format!("http://{endpoint}")).ok()?;
    let mut builder = ureq::Proxy::builder(parsed.protocol())
        .host(parsed.host())
        .port(parsed.port());
    for host in bypass
        .split([';', ','])
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        builder = builder.no_proxy(host);
    }
    builder.build().ok()
}
#[cfg(windows)]
fn update_proxy() -> Option<ureq::Proxy> {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, KEY_READ},
    };
    if let Some(proxy) = ureq::Proxy::try_from_env() {
        return Some(proxy);
    }
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            KEY_READ,
        )
        .ok()?;
    if key.get_value::<u32, _>("ProxyEnable").ok()? != 1 {
        return None;
    }
    let server = key.get_value::<String, _>("ProxyServer").ok()?;
    let local = key
        .get_value::<String, _>("ProxyOverride")
        .unwrap_or_default();
    let exclusions = env::var("NO_PROXY")
        .or_else(|_| env::var("no_proxy"))
        .unwrap_or_default();
    manual_proxy(&server, &format!("{local};{exclusions}"))
}

fn get(url: &str, seconds: u64) -> Result<ureq::BodyReader<'static>> {
    let config = ureq::Agent::config_builder();
    #[cfg(windows)]
    let config = config.proxy(update_proxy());
    let config = config
        .https_only(true)
        .max_redirects(5)
        .timeout_connect(Some(Duration::from_secs(7)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build();
    let response = ureq::Agent::new_with_config(config)
        .get(url)
        .header("User-Agent", "spacelibre-SSH-updater/1")
        .header("Accept-Encoding", "identity")
        .header(
            "Accept",
            if url.contains("/releases/assets/") {
                "application/octet-stream"
            } else {
                "*/*"
            },
        )
        .call()?;
    ensure!(response.status() == 200, "Unexpected update response");
    Ok(response.into_body().into_reader())
}

const API: &str = "https://api.github.com/repos/spacelibres/spacelibre-termius/releases";

fn api_asset(tag: Option<&str>, name: &str, seconds: u64) -> Result<ureq::BodyReader<'static>> {
    let endpoint = tag.map_or_else(|| "latest".to_owned(), |v| format!("tags/v{v}"));
    let meta: serde_json::Value = serde_json::from_slice(&bounded(
        get(&format!("{API}/{endpoint}"), 20)?,
        512 * 1024,
    )?)?;
    ensure!(
        meta["draft"] == false && meta["prerelease"] == false,
        "Expected a stable release"
    );
    if let Some(v) = tag {
        ensure!(
            meta["tag_name"] == format!("v{v}"),
            "Unexpected release tag"
        );
    }
    let id = meta["assets"]
        .as_array()
        .context("Missing release assets")?
        .iter()
        .find(|a| a["name"] == name && a["state"] == "uploaded")
        .and_then(|a| a["id"].as_u64())
        .context("Update not published")?;
    // Only use a numeric id from the release. Never follow a URL in metadata.
    get(&format!("{API}/assets/{id}"), seconds)
}
#[derive(Debug)]
pub(super) struct Phase(pub(super) &'static str);
impl std::fmt::Display for Phase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
pub(super) fn category(error: &anyhow::Error) -> &'static str {
    if let Some(e) = error.downcast_ref::<ureq::Error>() {
        return match e {
            ureq::Error::HostNotFound => "dns",
            ureq::Error::Timeout(_) => "timeout",
            ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "connection",
            ureq::Error::StatusCode(500..=599) => "server",
            ureq::Error::StatusCode(_) => "http",
            _ => "transport",
        };
    }
    if let Some(e) = error.chain().find_map(|v| v.downcast_ref::<io::Error>()) {
        if e.kind() == io::ErrorKind::TimedOut {
            return "timeout";
        }
        if matches!(
            e.kind(),
            io::ErrorKind::ConnectionAborted
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::BrokenPipe
        ) {
            return "connection";
        }
        "io"
    } else {
        "validation"
    }
}
#[derive(Debug)]
struct Direct(&'static str);
impl std::fmt::Display for Direct {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "direct: {}", self.0)
    }
}
pub(super) const INDEX: &str = "spacelibre-update-v1.json";
const SITE: &str = "https://termius.spacelibre.cn/releases";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Source {
    Github,
    Website,
    Api,
}

fn open(
    source: Source,
    tag: Option<&str>,
    name: &str,
    seconds: u64,
) -> Result<ureq::BodyReader<'static>> {
    match source {
        Source::Github => {
            let path = tag.map_or_else(
                || "latest/download".to_owned(),
                |v| format!("download/v{v}"),
            );
            get(&format!("{RELEASES}/{path}/{name}"), seconds)
        }
        Source::Website => {
            let path = tag.map_or_else(String::new, |v| format!("v{v}/"));
            get(&format!("{SITE}/{path}{name}"), seconds)
        }
        Source::Api => {
            let result = api_asset(tag, name, seconds);
            if result
                .as_ref()
                .is_err_and(|e| matches!(category(e), "dns" | "timeout" | "connection" | "server"))
            {
                thread::sleep(Duration::from_millis(500));
                api_asset(tag, name, seconds)
            } else {
                result
            }
        }
    }
}

// Each attempt owns its reader and temporary directory. Never try another
// source after a signature, archive, file, disk or startup failure.
fn through<T>(
    order: &[Source],
    mut attempt: impl FnMut(Source) -> Result<T>,
) -> Result<(T, Source)> {
    let mut first = None;
    for (i, &source) in order.iter().enumerate() {
        match attempt(source) {
            Ok(value) => return Ok((value, source)),
            Err(e) => {
                let opening = e
                    .downcast_ref::<Phase>()
                    .is_some_and(|p| matches!(p.0, "index-download" | "package-download"));
                if i + 1 == order.len() || !(opening || lost_stream(&e)) {
                    return match first {
                        None => Err(e),
                        Some(kind) => Err(e.context(Direct(kind))),
                    };
                }
                first.get_or_insert_with(|| category(&e));
            }
        }
    }
    bail!("No update source")
}

pub(super) fn index(order: &[Source]) -> Result<(Vec<u8>, Source)> {
    through(order, |source| {
        let reader = open(source, None, INDEX, 30).context(Phase("index-download"))?;
        bounded(reader, MAX_INDEX).context(Phase("index-read"))
    })
}

pub(super) fn package<T>(
    order: &[Source],
    version: &str,
    name: &str,
    mut consume: impl FnMut(ureq::BodyReader<'static>) -> Result<T>,
) -> Result<T> {
    through(order, |source| {
        let reader =
            open(source, Some(version), name, 30 * 60).context(Phase("package-download"))?;
        consume(reader)
    })
    .map(|x| x.0)
}

#[derive(Serialize, Deserialize, Default)]
struct Status {
    stage: String,
    version: String,
    #[serde(default)]
    auto: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failure: Option<serde_json::Value>,
}
fn failure(e: &anyhow::Error) -> serde_json::Value {
    let code = e.chain().find_map(|v| {
        v.downcast_ref::<io::Error>()
            .and_then(io::Error::raw_os_error)
    });
    let phase = e.downcast_ref::<Phase>().map_or("storage", |v| v.0);
    let direct = e.downcast_ref::<Direct>().map(|v| v.0);
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    serde_json::json!({"phase":phase,"kind":category(e),"os":code,"at":time,"direct":direct})
}

fn atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(bytes)?;
    f.as_file().sync_all()?;
    f.persist(dir.join(name))?;
    Ok(())
}
pub(super) fn enabled(dir: &Path) -> bool {
    matches!(dir.join("disabled").try_exists(), Ok(false))
}
fn record(dir: &Path, stage: &str, version: &str) -> Result<()> {
    let state = Status {
        stage: stage.into(),
        version: version.into(),
        auto: enabled(dir),
        failure: None,
    };
    atomic(dir, "state.json", &serde_json::to_vec(&state)?)
}
fn writer(dir: &Path) -> Result<File> {
    let f = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("check.lock"))?;
    f.try_lock().context("Update in progress")?;
    Ok(f)
}
fn status(dir: &Path) -> Status {
    let mut state = fs::read(dir.join("state.json"))
        .ok()
        .and_then(|v| serde_json::from_slice::<Status>(&v).ok())
        .unwrap_or_default();
    state.auto = enabled(dir);
    if matches!(state.stage.as_str(), "ready" | "current") {
        // A gateway using the new cache may report "current" before an older
        // desktop notices it. Never act on state.json alone.
        if let (Ok(found), Ok(running)) = (number(&state.version), number(VERSION)) {
            if found > running
                && dir
                    .join(format!("v{}", state.version))
                    .join("signed.json")
                    .is_file()
            {
                state.stage = "ready".into();
            } else if found <= running {
                state.stage = "current".into();
                state.version = VERSION.into();
            }
        }
    }
    if matches!(state.stage.as_str(), "checking" | "downloading") && writer(dir).is_ok() {
        state.stage = "error".into();
        state.failure = Some(serde_json::json!({"phase":"interrupted","kind":"incomplete"}));
    }
    state
}

fn lost_stream(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Phase>()
        .is_some_and(|phase| matches!(phase.0, "package-read" | "index-read"))
        && (matches!(category(e), "timeout" | "connection")
            || e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::UnexpectedEof))
}
fn refresh(dir: &Path, base: &str) -> Result<()> {
    let key = pin()?;
    let target = platform()?;
    let (raw, origin) = index(&[Source::Github, Source::Website, Source::Api])?;
    let release = decode(&raw, &key, target).context(Phase("signed-index"))?;
    let current = candidate(dir, base, &key, target)?;
    let newest = current.as_ref().map_or(base, |(_, r)| r.version.as_str());
    if number(&release.version)? <= number(newest)? {
        return record(
            dir,
            if current.is_some() {
                "ready"
            } else {
                "current"
            },
            newest,
        );
    }
    let v = &release.version;
    record(dir, "downloading", v)?;
    let name = format!("spacelibre-ssh-{v}-{target}.update");
    let order = match origin {
        Source::Website => [Source::Website, Source::Github, Source::Api],
        Source::Github | Source::Api => [Source::Github, Source::Website, Source::Api],
    };
    package(&order, v, &name, |input| {
        stage(dir, &release, &raw, input, probe)
    })?;
    record(dir, "ready", v)?;
    // Keep the last two verified releases as well as the original installation.
    let mut good = 0;
    for (_, path) in versions(dir, [0; 3])? {
        let name = path.file_name().unwrap().to_string_lossy();
        if verified(&path, &name[1..], &key, target).is_ok() {
            good += 1;
            if good > 2 && &name[1..] != VERSION {
                let _ = fs::remove_dir_all(path);
            }
        }
    }
    Ok(())
}
pub(super) fn run_check(dir: &Path, manual: bool, base: &str) -> Result<()> {
    let _lock = writer(dir).context(Phase("cache-lock"))?;
    if !manual {
        if !enabled(dir) {
            return Ok(());
        }
        let last = status(dir);
        if matches!(last.stage.as_str(), "current" | "ready")
            && fs::metadata(dir.join("state.json"))?
                .modified()?
                .elapsed()
                .is_ok_and(|elapsed| elapsed.as_secs() < INTERVAL)
        {
            return Ok(());
        }
    }
    record(dir, "checking", "")?;
    if let Err(e) = refresh(dir, base) {
        let mut state = status(dir);
        state.stage = "error".into();
        state.failure = Some(failure(&e));
        atomic(dir, "state.json", &serde_json::to_vec(&state)?)?;
        return Err(e);
    }
    Ok(())
}
pub fn request(action: &str) -> Result<serde_json::Value> {
    let dir = root()?;
    match action {
        "status" => (),
        "check" => run_check(&dir, true, VERSION)?,
        "off" | "on" => {
            let _lock = writer(&dir)?;
            let flag = dir.join("disabled");
            if action == "off" {
                atomic(&dir, "disabled", b"1")?;
            } else if flag.try_exists()? {
                fs::remove_file(flag)?;
            }
        }
        _ => bail!("Unknown update action"),
    }
    Ok(serde_json::to_value(status(&dir))?)
}
pub fn background(initial_delay: Duration) {
    if cfg!(debug_assertions) {
        return;
    }
    thread::spawn(move || {
        if !initial_delay.is_zero() {
            thread::sleep(initial_delay);
        }
        let Ok(dir) = root() else { return };
        loop {
            let _ = run_check(&dir, false, VERSION);
            thread::sleep(Duration::from_secs(INTERVAL));
        }
    });
}

pub fn bootstrap(desktop: bool) {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--update-probe")) {
        std::process::exit(i32::from(
            args.next().as_deref() != Some(std::ffi::OsStr::new(VERSION)),
        ));
    }
    if cfg!(debug_assertions) {
        return;
    }
    let Ok(dir) = root() else { return };
    let Ok(Some((path, release))) = (|| candidate(&dir, VERSION, &pin()?, platform()?))() else {
        return;
    };
    let exe = path.join(&release.names[usize::from(!desktop)]);
    let mut command = Command::new(exe);
    let mut args = env::args_os().skip(1).peekable();
    // Setup has already received Run. A newer cache must not wait a second
    // time for the same (now closed) installer or inherit its window handle.
    if !(cfg!(windows)
        && desktop
        && args
            .peek()
            .is_some_and(|arg| arg == "--prepare-install" || arg == "--finish-install"))
    {
        command.args(args);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let _ = command.exec();
    }
    #[cfg(windows)]
    if desktop {
        if command.spawn().is_ok() {
            std::process::exit(0);
        }
    } else if let Ok(status) = command.status() {
        std::process::exit(status.code().unwrap_or(1));
    }
}

#[cfg(test)]
mod tests;
