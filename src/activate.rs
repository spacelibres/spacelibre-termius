//! One-time, opt-in migration of known pre-updater Windows releases.
use crate::updates;
use anyhow::{Context, Result, ensure};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
};

pub fn requested() -> bool {
    env::current_exe()
        .ok()
        .and_then(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().ends_with("-enable-updates.exe"))
        })
        .unwrap_or(false)
}
fn legacy(dir: &Path) -> Result<[PathBuf; 2]> {
    let files = ["spacelibre-termius.exe", "spacelibre-gateway.exe"].map(|name| dir.join(name));
    let known: HashMap<String, [String; 2]> =
        serde_json::from_str(include_str!("../updates/windows-legacy.json"))?;
    let mut hashes = Vec::new();
    for file in &files {
        let info = file.symlink_metadata()?;
        ensure!(
            info.is_file() && info.len() < 64 * 1024 * 1024,
            "Invalid program file"
        );
        hashes.push(updates::hex(&Sha256::digest(fs::read(file)?)));
    }
    ensure!(
        known.values().any(|pair| hashes == *pair),
        "仅支持官方旧版 / Unrecognized or already updated installation"
    );
    Ok(files)
}
fn replace(dir: &Path, source: [PathBuf; 2]) -> Result<()> {
    let files = legacy(dir)?;
    let backup = tempfile::tempdir_in(dir)?;
    let mut next = Vec::new();
    for (index, src) in source.iter().enumerate() {
        let path = backup.path().join(format!("next-{index}"));
        fs::copy(src, &path)?;
        ensure!(fs::read(&path)? == fs::read(src)?, "Copy failed");
        next.push(path);
    }
    let old = backup.path().join("previous-gateway");
    fs::copy(&files[1], &old)?;
    fs::rename(&next[1], &files[1])?;
    if let Err(error) = fs::rename(&next[0], &files[0]) {
        if fs::rename(&old, &files[1]).is_err() {
            let kept = backup.keep();
            anyhow::bail!("Restore previous-gateway from {}", kept.display());
        }
        return Err(error.into());
    }
    Ok(())
}
fn activate() -> Result<()> {
    let installed = PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?)
        .join("Programs/spacelibre SSH");
    let dir = if installed.join("spacelibre-termius.exe").is_file() {
        installed
    } else if let Some(dir) = rfd::FileDialog::new()
        .set_title("选择旧版目录 / Select your spacelibre SSH folder")
        .pick_folder()
    {
        dir
    } else {
        return Ok(());
    };
    legacy(&dir)?;
    if MessageDialog::new().set_title("spacelibre SSH").set_description(format!(
        "请先关闭桌面端和网关。更新以下目录中的两个程序并启用自动升级？保险库和设置将保留。\nClose the app and gateway first. Update both programs here and enable automatic updates? Settings and vault are kept.\n\n{}",dir.display()))
        .set_buttons(MessageButtons::YesNo).show()!=MessageDialogResult::Yes{return Ok(());}
    let cache = updates::root()?;
    updates::run_check(&cache, true, "0.0.0")?;
    let (path, release) =
        updates::candidate(&cache, "0.0.0", &updates::pin()?, updates::platform()?)?
            .context("No verified release")?;
    replace(
        &dir,
        [path.join(&release.names[0]), path.join(&release.names[1])],
    )?;
    updates::request("on")?;
    MessageDialog::new().set_title("spacelibre SSH").set_description("已启用自动升级。请从原入口启动。\nAutomatic updates enabled. Open your usual shortcut.").show();
    Ok(())
}
pub fn run() {
    if let Err(e) = activate() {
        MessageDialog::new()
            .set_title("spacelibre SSH")
            .set_level(MessageLevel::Error)
            .set_description(format!("无法升级 / Update failed\n{e:#}"))
            .show();
    }
}

#[test]
fn migration_preserves_files_when_desktop_is_busy() -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    for name in ["spacelibre-termius.exe", "spacelibre-gateway.exe"] {
        fs::write(dir.join(name), b"foreign")?;
    }
    assert!(legacy(dir).is_err());
    let Some(fixture) = env::var_os("SPACELIBRE_TEST_LEGACY") else {
        return Ok(());
    };
    let fixture = PathBuf::from(fixture);
    for name in ["spacelibre-termius.exe", "spacelibre-gateway.exe"] {
        fs::copy(fixture.join(name), dir.join(name))?;
    }
    let [app, gateway] = legacy(dir)?;
    fs::write(dir.join("vault.bin"), b"untouched")?;
    let new = [dir.join("new-app"), dir.join("new-web")];
    fs::write(&new[0], b"new-desktop")?;
    fs::write(&new[1], b"new-gateway")?;
    let lock = fs::OpenOptions::new().read(true).share_mode(1).open(&app)?;
    assert!(replace(dir, new.clone()).is_err());
    legacy(dir)?;
    drop(lock);
    replace(dir, new)?;
    assert_eq!(fs::read(&app)?, b"new-desktop");
    assert_eq!(fs::read(&gateway)?, b"new-gateway");
    assert_eq!(fs::read(dir.join("vault.bin"))?, b"untouched");
    Ok(())
}
