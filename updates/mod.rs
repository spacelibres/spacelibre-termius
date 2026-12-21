//! Shared by the native desktop and gateway. The installed binary remains a
//! fallback. Only a completely verified, newer directory can take over.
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
const MAX_INDEX: u64 = 32 * 1024;
const MAX_BYTES: u64 = 128 * 1024 * 1024;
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

fn number(v: &str) -> Result<[u32; 3]> {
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
struct Manifest {
    schema: String,
    version: String,
    targets: HashMap<String, Package>,
}
#[derive(Deserialize)]
struct Package {
    #[serde(flatten)]
    archive: Entry,
    files: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    bytes: u64,
    sha256: String,
}

pub(super) struct Release {
    pub(super) version: String,
    package: Package,
    pub(super) names: Vec<String>,
}
pub(super) fn pin() -> Result<Vec<u8>> {
    Ok(STANDARD.decode(include_str!("public-key.txt").trim())?)
}
fn decode(raw: &[u8], key: &[u8], target: &str) -> Result<Release> {
    ensure!(raw.len() as u64 <= MAX_INDEX, "Index too large");
    let msg: Envelope = serde_json::from_slice(raw)?;
    let data = STANDARD.decode(msg.payload)?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&data, &STANDARD.decode(msg.signature)?)
        .map_err(|_| anyhow::anyhow!("Update signature rejected"))?;
    let mut manifest: Manifest = serde_json::from_slice(&data)?;
    ensure!(
        manifest.schema == "spacelibre-ssh/1",
        "Unexpected update format"
    );
    number(&manifest.version)?;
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
fn verify(file: &mut File, entry: &Entry) -> Result<()> {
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
fn verified(dir: &Path, version: &str, key: &[u8], target: &str) -> Result<Release> {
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
    io::copy(
        &mut input.take(release.package.archive.bytes + 1),
        &mut archive,
    )?;
    verify(&mut archive, &release.package.archive)?;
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
        verify(&mut file, entry)?;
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
    for name in &release.names[..2] {
        check(&temp.path().join(name), &release.version)?;
    }
    fs::write(temp.path().join("signed.json"), raw)?;
    let dest = dir.join(format!("v{}", release.version));
    if dest.try_exists()? {
        // The caller skips already valid releases. Isolate a damaged copy.
        let broken = tempfile::tempdir_in(dir)?;
        fs::rename(&dest, broken.path().join("damaged"))?;
    }
    fs::rename(temp.path(), &dest)?;
    Ok(dest)
}

fn get(url: &str, seconds: u64) -> Result<ureq::BodyReader<'static>> {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(5)
        .timeout_connect(Some(Duration::from_secs(7)))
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
fn asset(tag: Option<&str>, name: &str, seconds: u64) -> Result<ureq::BodyReader<'static>> {
    let path = tag.map_or_else(
        || "latest/download".to_owned(),
        |v| format!("download/v{v}"),
    );
    get(&format!("{RELEASES}/{path}/{name}"), seconds).or_else(|_| api_asset(tag, name, seconds))
}

#[derive(Serialize, Deserialize, Default)]
struct Status {
    stage: String,
    version: String,
    #[serde(default)]
    auto: bool,
}

fn atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(bytes)?;
    f.as_file().sync_all()?;
    f.persist(dir.join(name))?;
    Ok(())
}
fn enabled(dir: &Path) -> bool {
    matches!(dir.join("disabled").try_exists(), Ok(false))
}
fn record(dir: &Path, stage: &str, version: &str) -> Result<()> {
    let state = Status {
        stage: stage.into(),
        version: version.into(),
        auto: enabled(dir),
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
    }
    state
}

fn refresh(dir: &Path, base: &str) -> Result<()> {
    let key = pin()?;
    let target = platform()?;
    let raw = bounded(asset(None, "spacelibre-update-v1.json", 30)?, MAX_INDEX)?;
    let release = decode(&raw, &key, target)?;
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
    stage(dir, &release, &raw, asset(Some(v), &name, 300)?, probe)?;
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
    let _lock = writer(dir)?;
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
        record(dir, "error", "")?;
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
pub fn background() {
    if cfg!(debug_assertions) {
        return;
    }
    thread::spawn(|| {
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
    command.args(env::args_os().skip(1));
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
