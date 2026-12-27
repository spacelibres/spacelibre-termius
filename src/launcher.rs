//! Promote only the desktop executable, after a cached Windows release has
//! actually rendered. No installer, service, shortcut rewrite or elevation.
use crate::updates;
use anyhow::{Context, Result, ensure};
use std::{
    env,
    fs::File,
    io,
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    ptr, thread,
};
use tempfile::NamedTempFile;
use windows_sys::Win32::{
    Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, GetFileInformationByHandle, GetFileVersionInfoSizeW, GetFileVersionInfoW,
        VerQueryValueW,
    },
    System::Diagnostics::Debug::{CERT_SECTION_TYPE_ANY, ImageEnumerateCertificates},
    UI::Shell::IsUserAnAdmin,
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const APP: &str = "spacelibre SSH";
const EXE: &str = "spacelibre-termius.exe";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\spacelibreSSH";

pub fn background() {
    // Normal shortcut launches do no registry, signature or backup work.
    if cfg!(debug_assertions)
        || !env::current_exe().is_ok_and(|path| {
            path.ends_with(Path::new(concat!("v", env!("CARGO_PKG_VERSION"))).join(EXE))
        })
    {
        return;
    }
    let _ = thread::Builder::new()
        .name("launcher-update".into())
        .spawn(|| {
            let _ = refresh();
        });
}

pub(super) fn installed() -> Result<PathBuf> {
    // SAFETY: the shell checks the current process token, no arguments.
    ensure!(unsafe { IsUserAnAdmin() } == 0, "Elevated process");
    let install = PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?)
        .join("Programs")
        .join(APP);
    let registration = RegKey::predef(HKEY_CURRENT_USER).open_subkey(UNINSTALL)?;
    registered(&install, |name| Ok(registration.get_value(name)?))?;
    plain_dir(&install)?;
    let target = install.join(EXE);
    ensure!(plain_file(&target)?, "Missing installed desktop");
    Ok(target)
}

fn refresh() -> Result<()> {
    let target = installed()?;
    let install = target.parent().context("Missing install directory")?;
    let root = updates::root()?;
    promote(
        &root,
        install,
        &env::current_exe()?,
        VERSION,
        &updates::pin()?,
        installed_version,
    )?;
    Ok(())
}

// HKCU is evidence of an NSIS install, never a source of writable paths.
// DisplayVersion describes the installer, not necessarily the current desktop.
fn registered(install: &Path, value: impl Fn(&str) -> Result<String>) -> Result<()> {
    let uninstall = install.join("Uninstall.exe");
    ensure!(
        value("Publisher")? == "spacelibre"
            && value("DisplayName")? == APP
            && Path::new(&value("InstallLocation")?) == install
            && Path::new(&value("DisplayIcon")?) == install.join(EXE)
            && value("UninstallString")? == format!("\"{}\"", uninstall.display())
            && plain_file(&uninstall)?
            && plain_file(&install.join("spacelibre-gateway.exe"))?,
        "No matching per-user installation"
    );
    Ok(())
}

fn plain_file(path: &Path) -> Result<bool> {
    let meta = path.symlink_metadata()?;
    Ok(meta.is_file() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
}

fn plain_dir(path: &Path) -> Result<()> {
    for parent in path.ancestors() {
        let meta = parent.symlink_metadata()?;
        ensure!(
            meta.is_dir() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "Unexpected directory link"
        );
    }
    Ok(())
}

fn identity(file: &File) -> io::Result<(u32, u32, u32)> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the open file owns the handle and info is writable.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

fn installed_version(path: &Path, file: &File) -> Result<[u32; 3]> {
    // The channel signature does not replace Authenticode trust. Never
    // overwrite an existing publisher-signed or uninspectable installation.
    let mut count = 0;
    // SAFETY: file remains open. A null index array requests only the count.
    let ok = unsafe {
        ImageEnumerateCertificates(
            file.as_raw_handle(),
            CERT_SECTION_TYPE_ANY as u16,
            &mut count,
            ptr::null_mut(),
            0,
        )
    };
    ensure!(ok != 0 && count == 0, "Protected Windows publisher");
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: wide is terminated and the output buffer below is sized in bytes.
    let len = unsafe { GetFileVersionInfoSizeW(wide.as_ptr(), ptr::null_mut()) };
    ensure!((1..=1024 * 1024).contains(&len), "Missing version resource");
    let mut data = vec![0u32; (len as usize).div_ceil(4)];
    let block = data.as_mut_ptr().cast();
    ensure!(
        unsafe { GetFileVersionInfoW(wide.as_ptr(), 0, len, block) } != 0,
        "Cannot read version"
    );
    let field = |name: &str| -> Result<String> {
        // Neutral Unicode string table produced by build.rs / winresource.
        let key: Vec<_> = format!("\\StringFileInfo\\000004b0\\{name}\0")
            .encode_utf16()
            .collect();
        let mut buf = ptr::null_mut();
        let mut n = 0;
        // SAFETY: VerQueryValueW returns a pointer into the live version block.
        ensure!(
            unsafe { VerQueryValueW(block, key.as_ptr(), &mut buf, &mut n) } != 0
                && (1..=128).contains(&n),
            "Missing version field"
        );
        let offset = (buf as usize)
            .checked_sub(block as usize)
            .context("Version field offset")?;
        ensure!(
            offset % 2 == 0 && offset + n as usize * 2 <= len as usize,
            "Invalid version field"
        );
        // SAFETY: alignment and bounds checked above, data is still live.
        let units = unsafe { std::slice::from_raw_parts(buf.cast::<u16>(), n as usize) };
        Ok(String::from_utf16(
            units.strip_suffix(&[0]).context("Version terminator")?,
        )?)
    };
    ensure!(
        field("ProductName")? == APP && field("FileDescription")? == APP,
        "Unexpected Windows product"
    );
    updates::number(&field("ProductVersion")?)
}

fn promote(
    root: &Path,
    install: &Path,
    running: &Path,
    version: &str,
    key: &[u8],
    identify: impl Fn(&Path, &File) -> Result<[u32; 3]>,
) -> Result<bool> {
    let cache = root.join(format!("v{version}"));
    ensure!(
        running == cache.join(EXE) && updates::enabled(root),
        "Inactive cached desktop"
    );
    plain_dir(&cache)?;
    plain_dir(install)?;
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("launcher.lock"))?;
    lock.try_lock()?;
    let target = install.join(EXE);
    ensure!(
        plain_file(&target)? && plain_file(running)?,
        "Invalid desktop path"
    );
    let mut old = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .open(&target)?;
    let original = identity(&old)?;
    let previous = identify(&target, &old)?;
    if previous >= updates::number(version)? {
        return Ok(false);
    }
    let release = updates::verified(&cache, version, key, "windows-x64")?;
    ensure!(release.names[0] == EXE, "Wrong desktop entry");
    let mut staged = NamedTempFile::new_in(install)?;
    io::copy(&mut File::open(running)?, staged.as_file_mut())?;
    staged.as_file().sync_all()?;
    let staged = staged.into_temp_path();
    let mut replacement = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .open(&staged)?;
    updates::verify(&mut replacement, &release.package.files[0])?;
    let replacement_id = identity(&replacement)?;

    // Publish one complete previous launcher before changing the shortcut target.
    let mut backup = NamedTempFile::new_in(root)?;
    io::Seek::rewind(&mut old)?;
    ensure!(
        io::copy(&mut old, backup.as_file_mut())? == old.metadata()?.len(),
        "Incomplete backup"
    );
    backup.as_file().sync_all()?;
    backup.persist(root.join("previous-launcher.exe.bak"))?;
    // MoveFileEx cannot overwrite an open destination on Windows. Drop our
    // backup handle, then check file identity again before every attempt.
    drop(old);
    let mut pending = Some(staged);
    updates::retry_rename(
        || {
            if !updates::enabled(root)
                || !plain_file(&target).unwrap_or(false)
                || identity(&File::open(&target)?)? != original
                || identity(&File::open(pending.as_ref().unwrap())?)? != replacement_id
            {
                return Err(io::Error::other("Installation changed"));
            }
            // Same-directory atomic replacement. Never delete a busy launcher.
            pending.take().unwrap().persist(&target).map_err(|err| {
                pending = Some(err.path);
                err.error
            })
        },
        true,
        thread::sleep,
    )?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::fs;

    fn fixture(root: &Path, version: &str) -> Result<(PathBuf, Vec<u8>)> {
        let cache = root.join(format!("v{version}"));
        fs::create_dir(&cache)?;
        let signer = Ed25519KeyPair::from_seed_unchecked(&[42; 32]).unwrap();
        let files = [
            (EXE, version),
            ("spacelibre-gateway.exe", "gateway"),
            ("THIRD-PARTY-NOTICES.txt", "notice"),
        ];
        let entry = |s: &str| json!({"bytes": s.len(), "sha256": updates::hex(&Sha256::digest(s.as_bytes()))});
        let mut package = entry("archive");
        package["files"] = json!(files.map(|(_, data)| entry(data)));
        for (name, data) in files {
            fs::write(cache.join(name), data)?;
        }
        let raw = serde_json::to_vec(&json!({"schema":"spacelibre-ssh/1","version":version,
            "targets":{"windows-x64":package}}))?;
        fs::write(
            cache.join("signed.json"),
            serde_json::to_vec(&json!({
                "payload": STANDARD.encode(&raw), "signature": STANDARD.encode(signer.sign(&raw))
            }))?,
        )?;
        Ok((cache.join(EXE), signer.public_key().as_ref().to_vec()))
    }

    fn version_file(path: &Path, _: &File) -> Result<[u32; 3]> {
        updates::number(&fs::read_to_string(path)?)
    }

    #[test]
    fn consecutive_upgrades_preserve_shortcut_path_and_previous_version() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let install = root.join(APP);
        fs::create_dir(&install)?;
        let shortcut_target = install.join(EXE);
        fs::write(&shortcut_target, "0.0.35")?;
        for (previous, version) in [("0.0.35", "0.0.56"), ("0.0.56", "0.0.57")] {
            let (running, key) = fixture(root, version)?;
            let run = || promote(root, &install, &running, version, &key, version_file);
            assert!(run()?);
            assert_eq!(fs::read_to_string(&shortcut_target)?, version);
            assert!(!run()?);
            assert_eq!(
                fs::read_to_string(root.join("previous-launcher.exe.bak"))?,
                previous
            );
        }
        let (older, key) = fixture(root, "0.0.55")?;
        assert!(!promote(
            root,
            &install,
            &older,
            "0.0.55",
            &key,
            version_file
        )?);
        assert_eq!(fs::read_to_string(shortcut_target)?, "0.0.57");
        Ok(())
    }

    #[test]
    fn busy_launcher_stays_intact_until_next_cached_start() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let (running, key) = fixture(root, VERSION)?;
        let target = root.join(EXE);
        fs::write(&target, "0.0.35")?;
        let busy = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&target)?;
        let run = || promote(root, root, &running, VERSION, &key, version_file);
        assert!(run().is_err());
        assert_eq!(fs::read_to_string(&target)?, "0.0.35");
        drop(busy);
        assert!(run()?);
        assert_eq!(fs::read_to_string(&target)?, VERSION);
        Ok(())
    }

    #[test]
    fn rejects_wrong_source_disabled_lock_and_tampered_package() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let (running, key) = fixture(root, VERSION)?;
        let target = root.join(EXE);
        fs::write(&target, "0.0.35")?;
        let run = |path: &Path, pin: &[u8]| promote(root, root, path, VERSION, pin, version_file);
        assert!(run(&target, &key).is_err());
        fs::write(root.join("disabled"), "")?;
        assert!(run(&running, &key).is_err());
        fs::remove_file(root.join("disabled"))?;
        let lock = File::create(root.join("launcher.lock"))?;
        lock.try_lock()?;
        assert!(run(&running, &key).is_err());
        drop(lock);
        assert!(run(&running, &[0; 32]).is_err());
        fs::write(running.with_file_name("spacelibre-gateway.exe"), "changed")?;
        assert!(run(&running, &key).is_err());
        assert_eq!(fs::read_to_string(&target)?, "0.0.35");
        assert!(!root.join("previous-launcher.exe.bak").exists());
        Ok(())
    }

    #[test]
    fn requires_matching_installer_registration_and_product() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let uninstall = root.join("Uninstall.exe");
        fs::write(&uninstall, "")?;
        fs::write(root.join("spacelibre-gateway.exe"), "")?;
        let value = |name: &str| {
            Ok(match name {
                "Publisher" => "spacelibre".into(),
                "DisplayName" => APP.into(),
                "InstallLocation" => root.display().to_string(),
                "DisplayIcon" => root.join(EXE).display().to_string(),
                "UninstallString" => format!("\"{}\"", uninstall.display()),
                _ => panic!("unexpected key"),
            })
        };
        registered(root, value)?;
        assert!(
            registered(root, |name| if name == "DisplayIcon" {
                Ok("other.exe".into())
            } else {
                value(name)
            })
            .is_err()
        );
        assert!(installed_version(&uninstall, &File::open(&uninstall)?).is_err());
        if Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dist/app.ico")
            .exists()
        {
            let exe = env::current_exe()?;
            assert_eq!(
                installed_version(&exe, &File::open(&exe)?)?,
                updates::number(VERSION)?
            );
        }
        Ok(())
    }
}
