//! Local housekeeping only. Never accept a user-supplied deletion path.
use std::env;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::Path;

const PROFILES: [&str; 6] = [
    "target/objects/debug",
    "target/objects/release",
    "web/target/objects/debug",
    "web/target/objects/release",
    "web/target/objects/wasm32-unknown-unknown/debug",
    "web/target/objects/wasm32-unknown-unknown/release",
];

// Walk from a canonical checkout, not through a linked target or output tree.
fn local(root: &Path, path: &Path) -> io::Result<bool> {
    let mut at = root.to_owned();
    for part in path.strip_prefix(root).map_err(io::Error::other)? {
        at.push(part);
        let info = match at.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
            result => result?,
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if info.file_attributes() & 0x400 != 0 {
                // FILE_ATTRIBUTE_REPARSE_POINT
                return Ok(false);
            }
        }
        if info.is_symlink() || at.canonicalize()? != at {
            return Ok(false);
        }
    }
    Ok(true)
}

const DESKTOP: &str = if cfg!(windows) {
    "spacelibre-termius.exe"
} else {
    "spacelibre-termius"
};

fn trim_products(root: &Path, profile: &str, keep: Option<&str>) -> io::Result<()> {
    let output = profile.replace("/objects/", "/");
    let dir = root.join(&output);
    let web = profile.starts_with("web/");
    if !web && env::var_os("CARGO_TARGET_DIR").is_some() {
        return Ok(());
    }
    let byproducts: &[&str] = if web {
        &[
            "spacelibre-gateway.d",
            "spacelibre_gateway.pdb",
            "libspacelibre_web.d",
            "libspacelibre_web.rlib",
            "spacelibre_web.d",
            "spacelibre_web.pdb",
        ]
    } else {
        &[
            "spacelibre-termius.d",
            "spacelibre_termius.pdb",
            "libspacelibre_termius.d",
            "libspacelibre_termius.rlib",
        ]
    };
    for name in byproducts {
        remove_file(root, &dir.join(name))?;
    }
    if !web
        && let Some(keep) = keep
        && output != format!("target/{keep}")
    {
        let replacement = root.join("target").join(keep).join(DESKTOP);
        if local(root, &replacement)? && replacement.is_file() && replacement.metadata()?.len() > 0
        {
            remove_file(root, &dir.join(DESKTOP))?;
        }
    }
    Ok(())
}

fn clear_profile(root: &Path, profile: &str, keep: Option<&str>) -> io::Result<()> {
    let dir = root.join(profile);
    let lock = dir.join(".cargo-build-lock");
    if !local(root, &lock)? || !lock.is_file() {
        return Ok(());
    }
    let guard = File::options().read(true).write(true).open(lock)?;
    if let Err(e) = guard.try_lock() {
        eprintln!("Skipping {profile} ({e})");
        return Ok(());
    }
    trim_products(root, profile, keep)?;
    // Keep Cargo's lock inode, the profile directory and all release products.
    for name in [".fingerprint", "incremental", "build", "deps", "examples"] {
        let cache = dir.join(name);
        if local(root, &cache)? && cache.is_dir() {
            fs::remove_dir_all(&cache)?;
            println!("Removed {profile}/{name}");
        }
    }
    Ok(())
}

const PRODUCTS: [&str; 10] = [
    "windows-x64-setup.exe",
    "windows-x64.zip",
    "linux-amd64.deb",
    "macos-universal.pkg",
    "android-preview.apk",
    "ios-simulator-arm64.zip",
    "windows-x64.update",
    "linux-amd64.update",
    "macos-universal.update",
    "update.signed",
];
const ARCHIVES: [&str; 5] = [
    "desktop-Linux.zip",
    "desktop-macOS.zip",
    "desktop-Windows.zip",
    "mobile-android.zip",
    "mobile-ios.zip",
];

fn remove_file(root: &Path, path: &Path) -> io::Result<()> {
    if local(root, path)? && path.is_file() {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn patch(s: &str) -> Option<u32> {
    let n = s.strip_prefix("0.0.")?.parse::<u32>().ok()?;
    (s == format!("0.0.{n}")).then_some(n)
}

// Only called after the publisher verified GitHub Latest. A failed/dry run
// must keep the last release. Do not delete notes or whole channel folders.
fn published(root: &Path, version: &str) -> io::Result<()> {
    let current = patch(version).ok_or_else(|| io::Error::other("Invalid version"))?;
    let output = root.join("output");
    let latest = output.join(format!("channel-{version}"));
    for suffix in PRODUCTS {
        let file = latest.join(format!("spacelibre-ssh-{version}-{suffix}"));
        if !local(root, &file)? || !file.is_file() || file.metadata()?.len() == 0 {
            return Err(io::Error::other(format!("Incomplete release: {suffix}")));
        }
    }
    let index = latest.join("spacelibre-update-v1.json");
    if !local(root, &index)?
        || fs::read(index)?
            != fs::read(latest.join(format!("spacelibre-ssh-{version}-update.signed")))?
    {
        return Err(io::Error::other("Local manifest mismatch"));
    }
    for entry in fs::read_dir(&output)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(v) = name.to_str().and_then(|s| s.strip_prefix("channel-")) else {
            continue;
        };
        let Some(old) = patch(v) else { continue };
        if old > current {
            continue;
        }
        let dir = entry.path();
        for archive in ARCHIVES {
            remove_file(root, &dir.join(archive))?;
        }
        if old < current {
            for suffix in PRODUCTS {
                remove_file(root, &dir.join(format!("spacelibre-ssh-{v}-{suffix}")))?;
            }
            remove_file(root, &dir.join("spacelibre-update-v1.json"))?;
        }
    }
    let unsigned = output.join("unsigned");
    if local(root, &unsigned)? && unsigned.is_dir() {
        for file in fs::read_dir(unsigned)? {
            let file = file?;
            let name = file.file_name();
            if let Some((v, "windows-x64-setup.exe" | "windows-x64.zip")) = name
                .to_str()
                .and_then(|s| s.strip_prefix("spacelibre-ssh-"))
                .and_then(|s| s.split_once('-'))
                && patch(v).is_some_and(|n| n <= current)
            {
                remove_file(root, &file.path())?;
            }
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = env::current_dir()?.canonicalize()?;
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    if !manifest
        .lines()
        .any(|l| l == "name = \"spacelibre-termius\"")
    {
        return Err(io::Error::other("Run in the spacelibre SSH checkout"));
    }
    let args: Vec<_> = env::args().skip(1).collect();
    let mut stage = None;
    let mut launch = false;
    let keep = match args.as_slice() {
        [] => None,
        [flag] if flag == "--verified" => Some("release"),
        [flag] if flag == "--debug" => Some("debug"),
        [flag] if flag == "--published" => {
            let version = manifest
                .lines()
                .find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"'))
                .ok_or_else(|| io::Error::other("Missing version"))?;
            published(&root, version)?;
            None
        }
        [flag, task, ..] if flag == "--cycle" => {
            let choice = match task.as_str() {
                "desktop" => {
                    launch = true;
                    Some("debug")
                }
                "release" => Some("release"),
                "build:web" | "gateway" => None,
                _ => return Err(io::Error::other("Unsupported build")),
            };
            // The internal stages share intermediates until the outer command ends.
            // Invoke npm through its current Node executable, without a shell.
            let result = std::process::Command::new(
                env::var_os("npm_node_execpath").ok_or_else(|| io::Error::other("Run via npm"))?,
            )
            .arg(env::var_os("npm_execpath").ok_or_else(|| io::Error::other("Missing npm"))?)
            .args(["run", &format!("{task}:stage")])
            .status();
            let ok = result.as_ref().is_ok_and(|s| s.success());
            stage = Some(result);
            if ok { choice } else { None }
        }
        _ => return Err(io::Error::other("Unexpected argument")),
    };
    let mut cleanup = Ok(());
    for profile in PROFILES {
        if let Err(e) = clear_profile(&root, profile, keep) {
            eprintln!("Cleanup failed in {profile}: {e}");
            cleanup = Err(e);
        }
    }
    cleanup?;
    if let Some(result) = stage
        && !result?.success()
    {
        return Err(io::Error::other("Build failed"));
    }
    if launch {
        let target = env::var_os("CARGO_TARGET_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("target"));
        let status = std::process::Command::new(target.join("debug").join(DESKTOP))
            .args(&args[2..])
            .status()?;
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NUM: AtomicUsize = AtomicUsize::new(0);
            let path = env::temp_dir().join(format!(
                "ssh-retain-{}-{}",
                std::process::id(),
                NUM.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path.canonicalize().unwrap())
        }
        fn file(&self, path: &str) -> PathBuf {
            let p = self.0.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, "fixture").unwrap();
            p
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn only_idle_cargo_caches_are_reclaimed() {
        let tmp = Fixture::new();
        for profile in PROFILES {
            let cache = tmp.file(&format!("{profile}/deps/old.rlib"));
            let note = tmp.file(&format!("{profile}/keep.txt"));
            clear_profile(&tmp.0, profile, None).unwrap();
            assert!(cache.is_file());
            let path = tmp.file(&format!("{profile}/.cargo-build-lock"));
            let lock = File::options().read(true).write(true).open(path).unwrap();
            lock.lock().unwrap();
            clear_profile(&tmp.0, profile, None).unwrap();
            assert!(cache.is_file());
            drop(lock);
            clear_profile(&tmp.0, profile, None).unwrap();
            clear_profile(&tmp.0, profile, None).unwrap();
            assert!(!cache.exists() && note.is_file());
        }
    }

    #[test]
    fn keep_last_working_executable_until_a_successful_replacement() {
        let tmp = Fixture::new();
        let debug = tmp.file(&format!("target/debug/{DESKTOP}"));
        let extra = tmp.file("target/debug/caller.txt");
        tmp.file("target/debug/spacelibre_termius.pdb");
        trim_products(&tmp.0, PROFILES[0], Some("release")).unwrap();
        assert!(debug.is_file());
        let release = tmp.file(&format!("target/release/{DESKTOP}"));
        trim_products(&tmp.0, PROFILES[0], None).unwrap();
        assert!(debug.is_file() && release.is_file());
        trim_products(&tmp.0, PROFILES[0], Some("release")).unwrap();
        assert!(release.is_file() && extra.is_file());
        if env::var_os("CARGO_TARGET_DIR").is_none() {
            assert!(!debug.exists());
            assert!(!tmp.0.join("target/debug/spacelibre_termius.pdb").exists());
        }
    }

    #[test]
    fn require_complete_release_and_match_exact_older_names() {
        let tmp = Fixture::new();
        let old = tmp.file("output/channel-0.0.9/desktop-Linux.zip");
        let zip = tmp.file("output/channel-0.0.9/spacelibre-ssh-0.0.9-windows-x64.zip");
        let pending = tmp.file("output/unsigned/spacelibre-ssh-0.0.11-windows-x64.zip");
        let setup = tmp.file("output/unsigned/spacelibre-ssh-0.0.10-windows-x64-setup.exe");
        let note = tmp.file("output/channel-0.0.9/notes.md");
        let other = tmp.file("output/channel-0.0.9/my.zip");
        let next = tmp.file("output/channel-0.0.11/desktop-Linux.zip");
        let odd = tmp.file("output/channel-0.0.009/desktop-Linux.zip");
        let index = tmp.file("output/channel-0.0.10/spacelibre-update-v1.json");
        assert!(published(&tmp.0, "0.0.10").is_err());
        for suffix in PRODUCTS {
            tmp.file(&format!(
                "output/channel-0.0.10/spacelibre-ssh-0.0.10-{suffix}"
            ));
        }
        fs::write(&index, "mismatch").unwrap();
        assert!(published(&tmp.0, "0.0.10").is_err());
        assert!(old.exists() && zip.exists() && setup.exists());
        fs::write(&index, "fixture").unwrap();
        published(&tmp.0, "0.0.10").unwrap();
        published(&tmp.0, "0.0.10").unwrap();
        assert!(!old.exists() && !zip.exists() && !setup.exists());
        for file in [pending, note, other, next, odd, index] {
            assert!(file.is_file());
        }
        for suffix in PRODUCTS {
            assert!(
                tmp.0
                    .join(format!(
                        "output/channel-0.0.10/spacelibre-ssh-0.0.10-{suffix}"
                    ))
                    .is_file()
            );
        }
    }
}
