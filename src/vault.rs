use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
#[cfg(windows)]
use std::ptr::{null, null_mut};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::LocalFree, Security::Cryptography::*, Storage::FileSystem::*,
};

#[cfg(unix)]
#[path = "unix_vault.rs"]
mod unix_vault;
#[cfg(unix)]
pub use unix_vault::{directory, protect};

#[cfg(windows)]
pub fn directory() -> Result<PathBuf> {
    let dir = PathBuf::from(env::var_os("LOCALAPPDATA").context(tr("Missing LOCALAPPDATA"))?)
        .join("spacelibre/terminal");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[cfg(windows)]
pub fn protect(input: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let data = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into()?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut result = CRYPT_INTEGER_BLOB::default();
    // DPAPI borrows the input and allocates the returned blob with LocalAlloc.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &data,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut result,
            )
        } else {
            CryptUnprotectData(
                &data,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut result,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error())
                .context(tr("Windows cannot process the vault for this user."));
        }
        let bytes = std::slice::from_raw_parts(result.pbData, result.cbData as usize).to_vec();
        LocalFree(result.pbData.cast());
        Ok(bytes)
    }
}

pub fn load(path: &Path) -> Result<Value> {
    if !path.try_exists()? {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_slice(&protect(&fs::read(path)?, false)?)?)
}

pub fn save(path: &Path, value: &Value) -> Result<()> {
    #[cfg(windows)]
    use std::os::windows::ffi::OsStrExt;
    ensure!(value["schema"] == 1, tr("Unsupported vault version"));
    #[cfg(windows)]
    let temp = path.with_extension("new");
    #[cfg(unix)]
    let temp = path.with_extension(format!("{}.new", std::process::id()));
    let bytes = protect(&serde_json::to_vec(value)?, true)?;
    #[cfg(windows)]
    let mut file = fs::File::create(&temp)?;
    #[cfg(unix)]
    let mut file = {
        use std::os::unix::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)?
    };
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    #[cfg(unix)]
    fs::rename(&temp, path)?;
    #[cfg(windows)]
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    #[cfg(windows)]
    // Both paths are NUL terminated and remain alive until MoveFileExW returns.
    if unsafe {
        MoveFileExW(
            wide(&temp).as_ptr(),
            wide(path).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn encrypted_replace_and_damage_detection() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("vault");
        assert!(load(&path)?.is_null());
        for i in 1..=2 {
            let value = json!({"schema":1,"revision":i,"hosts":["private-test.internal"]});
            save(&path, &value)?;
            assert_eq!(load(&path)?, value);
            assert!(!String::from_utf8_lossy(&fs::read(&path)?).contains("private-test"));
        }
        fs::write(&path, b"bad file")?;
        assert!(load(&path).is_err());
        assert!(save(&path, &json!({"schema":2})).is_err());
        assert_eq!(fs::read(path)?, b"bad file");
        Ok(())
    }
}
