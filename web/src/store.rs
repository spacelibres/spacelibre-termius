//! Private gateway storage. Writers in both the CLI and the server take the same OS lock.
use anyhow::Result;
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn open(path: &Path) -> Result<File> {
    let mut opts = OpenOptions::new();
    opts.create(true).append(true).read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    Ok(opts.open(path)?)
}
pub fn lock(dir: &Path) -> Result<File> {
    let f = open(&dir.join(".gateway.lock"))?;
    f.lock()?;
    Ok(f)
}
pub fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    serde_json::to_writer(&mut tmp, value)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
// Callers pass only validated identifiers. Never serialize arbitrary client messages.
pub fn audit(dir: &Path, actor: &str, event: &str, resource: &str) -> Result<()> {
    let _guard = audit_guard(dir)?;
    let mut file = open(&dir.join("audit.jsonl"))?;
    file.lock()?;
    let row = serde_json::json!({"time":now(),"actor":actor,"event":event,"resource":resource});
    writeln!(file, "{row}")?;
    Ok(())
}

fn audit_guard(dir: &Path) -> Result<File> {
    let f = open(&dir.join(".audit.lock"))?;
    f.lock()?;
    Ok(f)
}

// Keep a fixed view across append/rotation without blocking writers on stdout.
pub fn audit_snapshot(dir: &Path) -> Result<(File, std::io::Take<File>)> {
    use std::io::Read;
    let _guard = audit_guard(dir)?;
    let reader = open(&dir.join(".audit-rotation.lock"))?;
    reader.lock_shared()?;
    let f = File::open(dir.join("audit.jsonl"))?;
    let len = f.metadata()?.len();
    Ok((reader, f.take(len)))
}

pub fn archive(dir: &Path, days: u64) -> Result<u64> {
    use std::io::{BufRead, BufReader};
    anyhow::ensure!((1..=36500).contains(&days), "expected 1..36500 days");
    let _guard = audit_guard(dir)?;
    let writers = open(&dir.join(".audit-rotation.lock"))?;
    writers
        .try_lock()
        .map_err(|e| anyhow::anyhow!("cannot archive during audit export: {e}"))?;
    let path = dir.join("audit.jsonl");
    let stamp = now();
    let cutoff = stamp.saturating_sub(days * 86400);
    let mut active = tempfile::NamedTempFile::new_in(dir)?;
    let mut old = tempfile::NamedTempFile::new_in(dir)?;
    let mut count = 0;
    let mut input = BufReader::new(File::open(&path)?);
    let mut row = String::new();
    while input.read_line(&mut row)? != 0 {
        anyhow::ensure!(row.ends_with('\n'), "incomplete audit record");
        let record: serde_json::Value = serde_json::from_str(&row)?;
        let time = record["time"]
            .as_u64()
            .ok_or_else(|| anyhow::anyhow!("invalid audit time"))?;
        if time < cutoff {
            old.write_all(row.as_bytes())?;
            count += 1;
        } else {
            active.write_all(row.as_bytes())?;
        }
        row.clear();
    }
    if count != 0 {
        drop(input);
        old.as_file().sync_all()?;
        active.as_file().sync_all()?;
        // Publish the archive first. An interruption can duplicate records, never discard them.
        let name = format!(
            "audit-{stamp}-{}.jsonl",
            old.path().file_name().unwrap().to_string_lossy()
        );
        old.persist_noclobber(dir.join(name))?;
        #[cfg(unix)]
        File::open(dir)?.sync_all()?;
        active.persist(path)?;
        #[cfg(unix)]
        File::open(dir)?.sync_all()?;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Read};
    #[test]
    fn audit_rotation_and_snapshot() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let path = dir.join("audit.jsonl");
        let old = "{\"time\":1,\"actor\":\"test\"}\n";
        fs::write(&path, old)?;
        let (reader, mut before) = audit_snapshot(dir)?;
        audit(dir, "user", "login", "")?;
        assert!(archive(dir, 1).is_err());
        let mut first = String::new();
        before.read_to_string(&mut first)?;
        assert_eq!(first, old);
        drop((before, reader));
        assert_eq!(archive(dir, 1)?, 1);
        assert_eq!(archive(dir, 1)?, 0);
        let mut archives = fs::read_dir(dir)?
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with("audit-"));
        let file = archives.next().unwrap().path();
        assert_eq!(fs::read_to_string(&file)?, old);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(file.metadata()?.permissions().mode() & 0o077, 0);
        }
        assert!(archives.next().is_none());
        audit(dir, "user2", "login", "")?;
        let current = fs::read_to_string(path)?;
        assert_eq!(current.lines().count(), 2);
        assert!(current.contains("user2") && !current.contains("test"));
        Ok(())
    }
    #[test]
    fn invalid_archive_preserves_original() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let path = dir.join("audit.jsonl");
        for tail in ["bad\n", "{}\n", "{\"time\":2}"] {
            let input = format!("{{\"time\":1}}\n{tail}");
            fs::write(&path, &input)?;
            for days in [0, 1, 36501] {
                assert!(archive(dir, days).is_err());
                assert_eq!(fs::read_to_string(&path)?, input);
            }
        }
        Ok(())
    }
}
