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
    let mut file = open(&dir.join("audit.jsonl"))?;
    file.lock()?;
    let row = serde_json::json!({"time":now(),"actor":actor,"event":event,"resource":resource});
    writeln!(file, "{row}")?;
    Ok(())
}
