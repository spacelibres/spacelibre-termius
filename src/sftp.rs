//! One OpenSSH subsystem process per remote file panel. Binary SFTP never passes
//! through ConPTY, which would transform its bytes as terminal data.
mod tree;
use crate::connection::{Host, ssh};
use crate::i18n::tr;
use anyhow::{Context, Result, bail, ensure};
use russh_sftp::{
    client::SftpSession,
    protocol::{FileAttributes, OpenFlags},
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    fs,
    io::{self, AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt, AsyncWrite, AsyncWriteExt},
    process::{Child, Command},
    sync::watch,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TransferState {
    Running,
    Paused,
    Canceled,
}
pub type Control = (u64, TransferState);

// Controls bypass the file request queue, so a paused copy cannot block its
// own resume message. A batch number scopes controls to a single selection.
async fn checkpoint(control: &mut watch::Receiver<Control>, batch: u64) -> Result<()> {
    let event = control
        .wait_for(|&(id, state)| id != batch || state != TransferState::Paused)
        .await
        .map(|current| *current);
    if control.has_changed().is_err()
        || !event.is_ok_and(|value| value != (batch, TransferState::Canceled))
    {
        bail!(tr("Transfer canceled"))
    }
    Ok(())
}

const PART: &str = ".spacelibre-part";
fn changed() -> &'static str {
    tr("The file size changed or could not be verified.")
}

// Keep one in-flight operation while paused. A canceled write is never retried
// automatically. Any uncommitted bytes stay in the partial file.
async fn controlled<T>(
    control: &mut watch::Receiver<Control>,
    batch: u64,
    future: impl std::future::Future<Output = std::io::Result<T>>,
) -> Result<T> {
    tokio::pin!(future);
    loop {
        checkpoint(control, batch).await?;
        tokio::select! {
            biased;
            res=control.changed()=>{res.context(tr("Transfer canceled"))?;}
            result=&mut future=>{
                let value=result?;
                checkpoint(control,batch).await?;
                return Ok(value);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct CopyPlan {
    batch: u64,
    expected: u64,
    offset: Option<u64>,
    staged: bool,
}
impl CopyPlan {
    fn new(p: &Value, expected: Option<u64>) -> Result<Self> {
        let expected = expected.context(changed())?;
        if let Some(selected) = p.get("expectedSize") {
            ensure!(selected.as_u64() == Some(expected), changed());
        }
        let offset = p
            .get("resumeAt")
            .map(|v| v.as_u64().context(changed()))
            .transpose()?;
        let staged = offset.is_none() || p["staged"] == true;
        if let Some(n) = offset {
            ensure!(
                n <= expected && (staged || (n > 0 && n < expected)),
                tr("The partial file does not match the source.")
            );
        }
        Ok(Self {
            batch: p["batch"].as_u64().unwrap_or(0),
            expected,
            offset,
            staged,
        })
    }
    async fn copy(
        self,
        src: &mut (impl AsyncRead + Unpin),
        dst: &mut (impl AsyncRead + AsyncWrite + AsyncSeek + Unpin),
        control: &mut watch::Receiver<Control>,
        mut report: impl FnMut(u64),
    ) -> Result<u64> {
        let batch = self.batch;
        let offset = self.offset.unwrap_or(0);
        let mut buf = vec![0; 64 * 1024];
        let mut bytes = 0;
        let mut last = Instant::now();
        if self.offset.is_some() {
            let mismatch = tr("The partial file does not match the source.");
            let mut right = vec![0; buf.len()];
            controlled(control, batch, dst.rewind()).await?;
            while bytes < offset {
                let n = (offset - bytes).min(buf.len() as u64) as usize;
                controlled(control, batch, src.read_exact(&mut buf[..n])).await?;
                controlled(control, batch, dst.read_exact(&mut right[..n])).await?;
                ensure!(buf[..n] == right[..n], mismatch);
                bytes += n as u64;
                if last.elapsed() >= Duration::from_millis(100) {
                    report(bytes);
                    last = Instant::now();
                }
            }
            ensure!(
                controlled(control, batch, dst.read(&mut right[..1])).await? == 0,
                mismatch
            );
            report(bytes);
        }
        self.stream(src, dst, control, report).await
    }
    async fn stream(
        self,
        src: &mut (impl AsyncRead + Unpin),
        dst: &mut (impl AsyncWrite + Unpin),
        control: &mut watch::Receiver<Control>,
        mut report: impl FnMut(u64),
    ) -> Result<u64> {
        let batch = self.batch;
        let offset = self.offset.unwrap_or(0);
        let mut bytes = offset;
        let mut last = Instant::now();
        let mut buf = vec![0; 64 * 1024];
        loop {
            let n = controlled(control, batch, src.read(&mut buf)).await?;
            if n == 0 {
                break;
            }
            bytes = bytes.checked_add(n as u64).context(changed())?;
            ensure!(bytes <= self.expected, changed());
            controlled(control, batch, dst.write_all(&buf[..n])).await?;
            if last.elapsed() >= Duration::from_millis(100) {
                report(bytes);
                last = Instant::now();
            }
        }
        ensure!(bytes == self.expected, changed());
        controlled(control, batch, dst.flush()).await?;
        report(bytes);
        Ok(bytes - offset)
    }
    async fn remote_dest(
        self,
        to: &SftpSession,
        target: &str,
        src: &mut (impl AsyncRead + Unpin),
        control: &mut watch::Receiver<Control>,
        report: impl FnMut(u64),
    ) -> Result<(String, u64)> {
        checkpoint(control, self.batch).await?;
        let path = if self.staged {
            vacant(to, target).await?;
            format!("{target}{PART}")
        } else {
            target.to_owned()
        };
        let flags = if let Some(offset) = self.offset {
            let m = to.symlink_metadata(path.as_str()).await?;
            ensure!(
                m.is_regular() && m.size == Some(offset),
                tr("The partial file does not match the source.")
            );
            OpenFlags::READ | OpenFlags::WRITE | OpenFlags::APPEND
        } else {
            OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE
        };
        let mut dest = to
            .open_with_flags(path.as_str(), flags)
            .await
            .context(tr("The remote file already exists or cannot be written."))?;
        let outcome = self.copy(src, &mut dest, control, report).await;
        let closed = dest.close().await;
        let bytes = outcome?;
        closed?;
        Ok((path, bytes))
    }
    async fn verify(
        self,
        mut a: impl AsyncRead + Unpin,
        mut b: impl AsyncRead + Unpin,
        control: &mut watch::Receiver<Control>,
    ) -> Result<()> {
        let mut left = vec![0; 65536];
        let mut right = vec![0; 65536];
        let mut remaining = self.expected;
        while remaining > 0 {
            let n = remaining.min(left.len() as u64) as usize;
            controlled(control, self.batch, a.read_exact(&mut left[..n])).await?;
            controlled(control, self.batch, b.read_exact(&mut right[..n])).await?;
            ensure!(
                left[..n] == right[..n],
                tr("The partial file does not match the source.")
            );
            remaining -= n as u64;
        }
        ensure!(
            controlled(control, self.batch, a.read(&mut left[..1])).await? == 0
                && controlled(control, self.batch, b.read(&mut right[..1])).await? == 0,
            changed()
        );
        Ok(())
    }

    async fn publish_remote(
        self,
        to: &SftpSession,
        path: &str,
        target: &str,
        control: &mut watch::Receiver<Control>,
    ) -> Result<()> {
        let m = to.symlink_metadata(path).await?;
        ensure!(m.is_regular() && m.size == Some(self.expected), changed());
        if self.staged {
            vacant(to, target).await?;
        }
        checkpoint(control, self.batch).await?;
        // SFTP v3 RENAME must fail for existing destinations. POSIX rename
        // would replace them, so it is reserved for explicit text edits.
        if self.staged {
            to.rename(path, target).await?;
        }
        Ok(())
    }
}

async fn vacant(s: &SftpSession, path: &str) -> Result<()> {
    match s.symlink_metadata(path).await {
        Err(russh_sftp::client::error::Error::Status(st))
            if st.status_code == russh_sftp::protocol::StatusCode::NoSuchFile =>
        {
            Ok(())
        }
        Err(e) => Err(e.into()),
        Ok(_) => bail!(tr("The remote file already exists or cannot be written.")),
    }
}

async fn unchanged(s: &SftpSession, path: &str, before: &FileAttributes) -> Result<()> {
    let after = s.symlink_metadata(path).await?;
    ensure!(
        after.is_regular() && after.size == before.size && after.mtime == before.mtime,
        changed()
    );
    Ok(())
}

pub struct Browser {
    client: SftpSession,
    _process: Child,
}

fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .with_context(|| format!("{} {k}", tr("Missing parameter")))
}

fn leaf(name: &str) -> Result<&str> {
    ensure!(
        !matches!(name, "" | "." | "..")
            && !name.contains(['/', '\\'])
            && !name.chars().any(char::is_control),
        tr("Invalid local folder")
    );
    Ok(name)
}

fn local_leaf(name: &str) -> Result<&str> {
    leaf(name)?;
    if !cfg!(windows) {
        return Ok(name);
    }
    let special = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    ensure!(
        !name.is_empty()
            && !name.ends_with(['.', ' '])
            && !name.contains(['/', '\\', ':', '<', '>', '|', '"', '?', '*'])
            && !name.chars().any(char::is_control)
            && !matches!(
                special.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            && !((special.starts_with("COM") || special.starts_with("LPT"))
                && special.chars().count() == 4
                && special.ends_with(char::is_numeric)),
        tr("This file name is invalid on Windows.")
    );
    Ok(name)
}

fn join(dir: &str, name: &str) -> Result<String> {
    ensure!(
        dir.starts_with('/') && !dir.contains('\0'),
        tr("The remote folder requires an absolute path.")
    );
    Ok(format!("{}/{}", dir.trim_end_matches('/'), leaf(name)?))
}

async fn list_local(dir: &str) -> Result<Value> {
    let path = if dir.is_empty() {
        PathBuf::from(
            std::env::var_os(crate::connection::HOME).context(tr("Missing user directory"))?,
        )
    } else {
        PathBuf::from(dir)
    };
    ensure!(path.is_absolute(), tr("Enter an absolute local path."));
    let mut entries = fs::read_dir(&path).await?;
    let mut rows = vec![];
    while let Some(e) = entries.next_entry().await? {
        let Ok(m) = e.metadata().await else { continue };
        rows.push(json!({"name":e.file_name().to_str().context(tr("Invalid local folder"))?,"dir":m.is_dir(),"size":m.len(),"link":m.is_symlink()}));
    }
    Ok(json!({"path":path,"parent":path.parent(),"rows":rows}))
}

const LIMIT: u64 = 1_048_576;

/// Both SSH subprocesses belong to one file window. Keep paths and controls
/// scoped to it; file contents travel in bounded buffers, never via JS.
pub struct FilePair {
    primary: Browser,
    peer: Option<Browser>,
}

impl FilePair {
    pub fn new(primary: Browser) -> Self {
        Self {
            primary,
            peer: None,
        }
    }
    pub async fn run(
        &mut self,
        p: &Value,
        control: &mut watch::Receiver<Control>,
        report: impl FnMut(u64),
    ) -> Result<Value> {
        if p["folder"] == true || p["recover"] == true {
            return self.planned_transfer(p, control, report).await;
        }
        self.single(p, control, report).await
    }
    async fn single(
        &mut self,
        p: &Value,
        control: &mut watch::Receiver<Control>,
        report: impl FnMut(u64),
    ) -> Result<Value> {
        let action = field(p, "action")?;
        let reconnect = tr("Reconnect to SFTP.");
        match action {
            "peer" => {
                if p["peer"].is_null() {
                    let listing = list_local("").await?;
                    self.peer = None;
                    return Ok(listing);
                }
                let host: Host = serde_json::from_value(p["peer"].clone())?;
                let peer = Browser::connect(&host).await?;
                let listing = peer
                    .run(&json!({"action":"list","remote":""}), control, report)
                    .await?;
                // Only switch the panel if both login and the first listing succeeded.
                self.peer = Some(peer);
                Ok(listing)
            }
            "peerList" => {
                let peer = self.peer.as_ref().context(reconnect)?;
                peer.run(
                    &json!({"action":"list","remote":field(p,"local")?}),
                    control,
                    report,
                )
                .await
            }
            "copy" => {
                let peer = self.peer.as_ref().context(reconnect)?;
                let name = leaf(field(p, "name")?)?;
                let left = join(field(p, "local")?, name)?;
                let right = join(field(p, "remote")?, name)?;
                let (from, source, to, target) = if p["toPeer"].as_bool().context(reconnect)? {
                    (&self.primary.client, right, &peer.client, left)
                } else {
                    (&peer.client, left, &self.primary.client, right)
                };
                let meta = from.symlink_metadata(source.as_str()).await?;
                ensure!(meta.is_regular(), tr("Not a regular file"));
                let plan = CopyPlan::new(p, meta.size)?;
                let mut src = from.open(source.as_str()).await?;
                let result = plan
                    .remote_dest(to, &target, &mut src, control, report)
                    .await;
                let closed = src.close().await;
                let (partial, bytes) = result?;
                closed?;
                if p["verify"] == true {
                    let mut a = from.open(source.as_str()).await?;
                    let mut b = to.open(partial.as_str()).await?;
                    let check = plan.verify(&mut a, &mut b, control).await;
                    let (x, y) = tokio::join!(a.close(), b.close());
                    check?;
                    x?;
                    y?;
                }
                unchanged(from, &source, &meta).await?;
                plan.publish_remote(to, &partial, &target, control).await?;
                Ok(json!(bytes))
            }
            "upload" | "download" | "local" if self.peer.is_some() => bail!(reconnect),
            _ => self.primary.run(p, control, report).await,
        }
    }
}

impl Browser {
    pub async fn connect(h: &Host) -> Result<Self> {
        let mut command = Command::new(ssh("ssh.exe"));
        let profile = h.clone();
        let args = tokio::task::spawn_blocking(move || profile.launch_args("sftp", None)).await??;
        command.args(args).envs(h.helper_env()?);
        Self::open(command).await
    }
    async fn open(mut command: Command) -> Result<Self> {
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let channel = io::join(child.stdout.take().unwrap(), child.stdin.take().unwrap());
        let mut stderr = child.stderr.take().unwrap();
        let errors = tokio::spawn(async move {
            let mut message = Vec::new();
            let _ = (&mut stderr).take(16384).read_to_end(&mut message).await;
            let _ = io::copy(&mut stderr, &mut io::sink()).await;
            String::from_utf8_lossy(&message).into_owned()
        });
        let cfg = russh_sftp::client::Config {
            request_timeout_secs: 90,
            ..Default::default()
        };

        let result = tokio::time::timeout(
            Duration::from_secs(95),
            SftpSession::new_with_config(channel, cfg),
        )
        .await?;
        let client = match result {
            Ok(s) => s,
            Err(e) => {
                let _ = child.kill().await;
                let reason = tokio::time::timeout(Duration::from_secs(1), errors)
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .unwrap_or_default();
                bail!("{} · {e} {reason}", tr("SFTP connection failed"))
            }
        };
        client.set_timeout(45);
        Ok(Self {
            client,
            _process: child,
        })
    }
    async fn text(&self, path: &str) -> Result<String> {
        let mut data = Vec::new();
        self.client
            .open(path)
            .await?
            .take(LIMIT + 1)
            .read_to_end(&mut data)
            .await?;
        ensure!(
            data.len() as u64 <= LIMIT && !data.contains(&0),
            tr("Only UTF-8 text up to 1 MiB is supported.")
        );
        Ok(String::from_utf8(data)?)
    }
    #[cfg(test)]
    async fn execute(&self, p: &Value) -> Result<Value> {
        let (_tx, mut rx) = watch::channel((0, TransferState::Running));
        self.run(p, &mut rx, |_| {}).await
    }
    pub async fn run(
        &self,
        p: &Value,
        control: &mut watch::Receiver<Control>,
        report: impl FnMut(u64),
    ) -> Result<Value> {
        let s = &self.client;
        let action = field(p, "action")?;
        let dir = field(p, "remote")?;
        if action == "local" {
            return list_local(field(p, "local")?).await;
        }
        if action == "list" {
            let path = s
                .canonicalize(if dir.is_empty() { "." } else { dir })
                .await?;
            let mut rows = Vec::new();
            for entry in s.read_dir(path.as_str()).await? {
                let name = entry.file_name();
                let name = name.as_str();
                if matches!(name, "." | "..") {
                    continue;
                }
                let meta = entry.metadata();
                rows.push(json!({"name":name,"dir":meta.is_dir(),"size":meta.size,"link":meta.is_symlink(),
                    "mode":meta.permissions.map(|m|format!("{:03o}",m&0o7777))}));
            }
            let parent = path
                .rsplit_once('/')
                .map(|(d, _)| d)
                .filter(|d| !d.is_empty())
                .unwrap_or("/");
            return Ok(json!({"path":path,"parent":parent,"rows":rows}));
        }
        let name = leaf(field(p, "name")?)?;
        let path = join(dir, name)?;
        let local = || -> Result<PathBuf> {
            let dir = Path::new(field(p, "local")?);
            ensure!(dir.is_absolute(), tr("Invalid local folder"));
            Ok(dir.join(local_leaf(name)?))
        };
        let new = OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE;
        match action {
            "mkdir" => s.create_dir(path).await?,
            "rename" => {
                let target = join(dir, field(p, "to")?)?;
                vacant(s, &target).await?;
                s.rename(path, target).await?
            }
            "remove" => {
                if s.symlink_metadata(path.as_str()).await?.is_dir() {
                    s.remove_dir(path).await?
                } else {
                    s.remove_file(path).await?
                }
            }
            "chmod" => {
                let permissions = u32::from_str_radix(field(p, "mode")?, 8)?;
                ensure!(
                    permissions <= 0o777,
                    tr("Permissions must be between 000 and 777.")
                );
                s.set_metadata(
                    path,
                    FileAttributes {
                        permissions: Some(permissions),
                        ..FileAttributes::empty()
                    },
                )
                .await?
            }
            "download" => {
                let remote = s.symlink_metadata(path.as_str()).await?;
                ensure!(remote.is_regular(), tr("Not a regular file"));
                let plan = CopyPlan::new(p, remote.size)?;
                let target = local()?;
                let exists = tr("The local file already exists or cannot be written.");
                let partial = if plan.staged {
                    ensure!(!target.try_exists()?, exists);
                    target.with_file_name(format!("{name}{PART}"))
                } else {
                    target.clone()
                };
                let mut options = fs::OpenOptions::new();
                #[cfg(windows)]
                options.share_mode(1);
                if let Some(offset) = plan.offset {
                    let before = fs::symlink_metadata(&partial).await?;
                    ensure!(
                        before.is_file() && before.len() == offset,
                        tr("The partial file does not match the source.")
                    );
                    options.read(true).append(true);
                } else {
                    options.create_new(true).write(true);
                }
                checkpoint(control, plan.batch).await?;
                let mut source = s.open(path.as_str()).await?;
                let result: Result<u64> = async {
                    let mut dest = options.open(&partial).await.context(exists)?;
                    let n = plan.copy(&mut source, &mut dest, control, report).await?;
                    controlled(control, plan.batch, dest.sync_all()).await?;
                    ensure!(dest.metadata().await?.len() == plan.expected, changed());
                    Ok(n)
                }
                .await;
                let closed = source.close().await;
                let n = result?;
                closed?;
                if p["verify"] == true {
                    let mut a = s.open(path.as_str()).await?;
                    let check = plan
                        .verify(&mut a, fs::File::open(&partial).await?, control)
                        .await;
                    let closed = a.close().await;
                    check?;
                    closed?;
                }
                unchanged(s, &path, &remote).await?;
                let finished = fs::symlink_metadata(&partial).await?;
                ensure!(
                    finished.is_file() && finished.len() == plan.expected,
                    changed()
                );
                checkpoint(control, plan.batch).await?;
                if plan.staged {
                    // An exclusive link cannot overwrite a file created by a competing copy.
                    fs::hard_link(&partial, &target).await.context(exists)?;
                    fs::remove_file(&partial).await?;
                }
                return Ok(json!(n));
            }
            "upload" => {
                let input = local()?;
                ensure!(
                    fs::symlink_metadata(&input).await?.is_file(),
                    tr("Not a regular file")
                );
                let mut src = fs::File::open(&input).await?;
                let before = src.metadata().await?;
                let plan = CopyPlan::new(p, Some(before.len()))?;
                let (partial, bytes) = plan
                    .remote_dest(s, &path, &mut src, control, report)
                    .await?;
                if p["verify"] == true {
                    src.rewind().await?;
                    let mut b = s.open(partial.as_str()).await?;
                    let check = plan.verify(&mut src, &mut b, control).await;
                    let closed = b.close().await;
                    check?;
                    closed?;
                }
                let after = src.metadata().await?;
                ensure!(
                    after.len() == before.len() && after.modified().ok() == before.modified().ok(),
                    changed()
                );
                plan.publish_remote(s, &partial, &path, control).await?;
                return Ok(json!(bytes));
            }
            "read" => return Ok(json!(self.text(&path).await?)),
            "write" => {
                let text = field(p, "text")?;
                ensure!(text.len() as u64 <= LIMIT, tr("File too large"));
                let meta = s.symlink_metadata(path.as_str()).await?;
                ensure!(
                    meta.is_regular() && !meta.is_symlink(),
                    tr("Only regular files can be edited.")
                );
                ensure!(
                    self.text(&path).await? == field(p, "original")?,
                    tr("The remote file changed. Please reopen it.")
                );
                use ring::rand::{SecureRandom, SystemRandom};
                let mut nonce = [0u8; 12];
                SystemRandom::new()
                    .fill(&mut nonce)
                    .map_err(|_| anyhow::anyhow!("Random ID unavailable"))?;
                let suffix: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
                let tmp = format!("{path}.spacelibre-{suffix}.tmp");
                let attrs = FileAttributes {
                    permissions: Some(meta.permissions.unwrap_or(0o600) & 0o777),
                    ..FileAttributes::empty()
                };
                let mut f = s
                    .open_with_flags_and_attributes(tmp.as_str(), new, attrs)
                    .await?;
                let mut conflict = false;
                let result: Result<()> = async {
                    f.write_all(text.as_bytes()).await?;
                    f.flush().await?;
                    f.close().await?;
                    let current=s.symlink_metadata(path.as_str()).await?;
                    if !current.is_regular() || current.permissions!=meta.permissions ||
                       current.size!=meta.size || current.mtime!=meta.mtime ||
                       self.text(&path).await? != field(p,"original")? {
                        conflict=true;
                        bail!("{} · {}",tr("The remote file changed. Please reopen it."),tmp);
                    }
                    ensure!(
                        s.posix_rename(tmp.as_str(), path).await?,
                        tr("The server does not support atomic replacement. The original file was preserved.")
                    );
                    Ok(())
                }
                .await;
                if result.is_err() && !conflict {
                    let _ = s.remove_file(tmp).await;
                }
                result?;
            }
            _ => bail!(tr("Unknown file operation")),
        }
        Ok(Value::Null)
    }
}

#[test]
fn refuse_unsafe_names() {
    for n in ["", ".", "..", "../bad", r"C:\test", "x\n"] {
        assert!(join("/home", n).is_err());
    }
    for n in ["NUL.txt", "report:2026.txt", "LPT1", "bad."] {
        assert!(join("/home", n).is_ok());
        assert_eq!(local_leaf(n).is_err(), cfg!(windows));
    }
    assert_eq!(join("/", "中文 文本.txt").unwrap(), "/中文 文本.txt");
}

#[cfg(test)]
fn test_plan(expected: u64) -> CopyPlan {
    CopyPlan {
        batch: 1,
        expected,
        offset: None,
        staged: true,
    }
}

#[tokio::test]
async fn incomplete_files_never_succeed() -> Result<()> {
    let (_tx, mut rx) = watch::channel((1, TransferState::Running));
    test_plan(4)
        .verify(&b"abcd"[..], &b"abcd"[..], &mut rx)
        .await?;
    assert!(
        test_plan(4)
            .verify(&b"abcd"[..], &b"abce"[..], &mut rx)
            .await
            .is_err()
    );
    for length in [4, 9] {
        for offset in [None, Some(3)] {
            let plan = CopyPlan {
                offset,
                ..test_plan(length)
            };
            let mut input = &b"abcde"[..];
            let mut output = std::io::Cursor::new(if offset.is_some() {
                b"abc".to_vec()
            } else {
                vec![]
            });
            assert!(
                plan.copy(&mut input, &mut output, &mut rx, |_| {})
                    .await
                    .is_err()
            );
        }
    }
    assert!(CopyPlan::new(&json!({"expectedSize":9}), Some(5)).is_err());
    assert!(CopyPlan::new(&json!({}), None).is_err());
    Ok(())
}

#[tokio::test]
async fn cancel_blocked_read() -> Result<()> {
    let (tx, mut rx) = watch::channel((1, TransferState::Running));
    let (mut src, _writer) = io::duplex(8);
    let mut dest = vec![];
    let task = test_plan(0).stream(&mut src, &mut dest, &mut rx, |_| {});
    tokio::pin!(task);
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut task)
            .await
            .is_err()
    );
    tx.send_replace((1, TransferState::Canceled));
    assert!(
        tokio::time::timeout(Duration::from_secs(1), task)
            .await?
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn cancel_blocked_write() -> Result<()> {
    let (tx, mut rx) = watch::channel((1, TransferState::Running));
    let (mut dst, _reader) = io::duplex(1);
    let mut src = &b"abcd"[..];
    let task = test_plan(4).stream(&mut src, &mut dst, &mut rx, |_| {});
    tokio::pin!(task);
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut task)
            .await
            .is_err()
    );
    tx.send_replace((1, TransferState::Canceled));
    assert!(
        tokio::time::timeout(Duration::from_secs(1), task)
            .await?
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn control_while_transferring() -> Result<()> {
    use TransferState::*;
    use tokio::time::timeout;
    let (tx, mut rx) = watch::channel((1, Paused));
    let mut source = &b"original bytes"[..];
    let mut dest = Vec::new();
    let mut sent = 0;
    {
        let task = test_plan(14).stream(&mut source, &mut dest, &mut rx, |n| sent = n);
        tokio::pin!(task);
        assert!(timeout(Duration::from_millis(10), &mut task).await.is_err());
        tx.send_replace((1, Running));
        assert_eq!(task.await?, 14);
    }
    assert_eq!(dest, b"original bytes");
    assert_eq!(sent, 14);
    // Pause in the middle of a live stream and cancel while paused.
    let (mut input, mut writer) = io::duplex(32);
    let (mut output, mut reader) = io::duplex(32);
    let action = async {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        writer.write_all(b"first").await?;
        let mut data = [0u8; 5];
        reader.read_exact(&mut data).await?;
        assert_eq!(&data, b"first");
        tx.send_replace((1, Paused));
        writer.write_all(b"later").await?;
        assert!(
            timeout(Duration::from_millis(20), reader.read_exact(&mut data))
                .await
                .is_err()
        );
        tx.send_replace((1, Canceled));
        Ok::<(), anyhow::Error>(())
    };
    let (result, actions) = timeout(Duration::from_secs(2), async {
        tokio::join!(
            test_plan(10).stream(&mut input, &mut output, &mut rx, |_| {}),
            action
        )
    })
    .await?;
    actions?;
    assert_eq!(result.unwrap_err().to_string(), tr("Transfer canceled"));
    checkpoint(&mut rx, 2).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires python with paramiko and Windows OpenSSH"]
async fn loopback_ssh_sftp() -> Result<()> {
    use tokio::io::AsyncBufReadExt;
    let temp = tempfile::tempdir()?;
    let base = temp.path();
    let mut server = Command::new("python")
        .arg("tests/ssh_fixture.py")
        .arg(base)
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut line = String::new();
    io::BufReader::new(server.stdout.take().unwrap())
        .read_line(&mut line)
        .await?;
    let host = Host {
        port: line.trim().parse()?,
        address: "127.0.0.1".into(),
        user: "test".into(),
        key: base.join("identity").to_string_lossy().into_owned(),
        startup: "echo ready".into(),
        ..Host::default()
    };
    let client = |kind: &str| -> Result<Command> {
        let mut c = Command::new(ssh("ssh.exe"));
        c.current_dir(base).args([
            "-F",
            "NUL",
            "-o",
            "BatchMode=yes",
            "-o",
            "UserKnownHostsFile=known",
            "-o",
            "GlobalKnownHostsFile=NUL",
        ]);
        c.args(host.args(kind, None)?);
        Ok(c)
    };
    let shell = client("ssh")?.output().await?;
    ensure!(
        String::from_utf8_lossy(&shell.stdout).contains("loopback ready"),
        "{}",
        String::from_utf8_lossy(&shell.stderr)
    );
    let b = Browser::open(client("sftp")?).await?;
    let call = |action: &str| json!({"action":action,"local":base,"remote":"/","name":"sample.txt","verify":true});
    assert_eq!(b.execute(&call("list")).await?["path"], "/");
    let file = base.join("sample.txt");
    let body = "abc\n中文\r\n".repeat(12000);
    fs::write(&file, &body).await?;
    assert_eq!(b.execute(&call("upload")).await?, body.len());
    let mut permissions = call("chmod");
    permissions["mode"] = json!("640");
    b.execute(&permissions).await?;
    assert_eq!(b.execute(&call("list")).await?["rows"][0]["mode"], "640");
    permissions["mode"] = json!("1777");
    assert!(b.execute(&permissions).await.is_err());
    assert_eq!(b.execute(&call("list")).await?["rows"][0]["mode"], "640");
    assert!(b.execute(&call("upload")).await.is_err());
    assert!(b.execute(&call("download")).await.is_err());
    assert_eq!(b.execute(&call("read")).await?, body);
    // Simulate an interrupted copy inside the fixture only. Split in the middle
    // of a UTF-8 sequence and beyond the first 64 KiB verification block.
    let partial = &body.as_bytes()[..72005];
    let mut corrupt = partial.to_vec();
    *corrupt.last_mut().unwrap() ^= 1;
    let remote_file = base.join("remote").join("sample.txt");
    for (direction, destination) in [("download", &file), ("upload", &remote_file)] {
        let mut op = call(direction);
        op["resumeAt"] = json!(partial.len());
        assert!(b.execute(&op).await.is_err());
        assert_eq!(fs::read(destination).await?, body.as_bytes());
        fs::write(destination, &corrupt).await?;
        assert!(b.execute(&op).await.is_err());
        assert_eq!(fs::read(destination).await?, corrupt);
        fs::write(destination, partial).await?;
        assert!(b.execute(&call(direction)).await.is_err());
        assert_eq!(b.execute(&op).await?, body.len() - partial.len());
        assert_eq!(fs::read(destination).await?, body.as_bytes());
        assert!(b.execute(&op).await.is_err());
    }
    // Publish only after verification, including a full part left before commit.
    for (direction, destination) in [("download", &file), ("upload", &remote_file)] {
        fs::remove_file(destination).await?;
        let part = destination.with_file_name("sample.txt.spacelibre-part");
        fs::write(&part, partial).await?;
        let mut request = call(direction);
        request["expectedSize"] = json!(body.len() + 1);
        assert!(b.execute(&request).await.is_err());
        assert!(!destination.exists());
        request["expectedSize"] = json!(body.len());
        request["staged"] = json!(true);
        request["resumeAt"] = json!(partial.len());
        fs::write(destination, b"conflict").await?;
        assert!(b.execute(&request).await.is_err());
        assert_eq!(fs::read(destination).await?, b"conflict");
        assert_eq!(fs::read(&part).await?, partial);
        fs::remove_file(destination).await?;
        assert_eq!(b.execute(&request).await?, body.len() - partial.len());
        assert!(!part.exists());
        assert_eq!(fs::read(destination).await?, body.as_bytes());
        fs::rename(destination, &part).await?;
        request["resumeAt"] = json!(body.len());
        assert_eq!(b.execute(&request).await?, 0);
        assert!(!part.exists());
        assert_eq!(fs::read(destination).await?, body.as_bytes());
    }
    // Two independent OpenSSH subsystem sessions against the loopback server.
    // No local destination is used in either direction.
    let mut pair = FilePair::new(b);
    let (_sender, mut ctrl) = watch::channel((0, TransferState::Running));
    let local = base.join("tree/nested");
    fs::create_dir_all(local.join("empty")).await?;
    fs::write(local.join("a"), b"payload").await?;
    let mut recovered = json!({"action":"upload","recover":true,"name":"sample.txt","local":base,"remote":"/","expectedSize":body.len()});
    assert_eq!(pair.run(&recovered, &mut ctrl, |_| {}).await?, body.len());
    recovered["expectedSize"] = json!(1);
    assert!(pair.run(&recovered, &mut ctrl, |_| {}).await.is_err());
    let mut tree = json!({"action":"upload","local":base,"remote":"/","name":"tree","folder":true,"verify":true});
    assert_eq!(pair.run(&tree, &mut ctrl, |_| {}).await?, 7);
    let sub = base.join("remote/tree/nested");
    assert!(sub.join("empty").is_dir());
    assert!(pair.run(&tree, &mut ctrl, |_| {}).await.is_err());
    tree["merge"] = json!(true);
    fs::write(sub.join("a"), b"changed").await?;
    assert!(pair.run(&tree, &mut ctrl, |_| {}).await.is_err());
    assert_eq!(fs::read(sub.join("a")).await?, b"changed");
    fs::remove_file(sub.join("a")).await?;
    fs::write(sub.join("a.spacelibre-part"), b"pay").await?;
    assert_eq!(pair.run(&tree, &mut ctrl, |_| {}).await?, 7);
    assert_eq!(pair.run(&tree, &mut ctrl, |_| {}).await?, 7);
    assert_eq!(fs::read(sub.join("a")).await?, b"payload");
    tree["action"] = json!("download");
    tree["name"] = json!("../tree");
    assert!(pair.run(&tree, &mut ctrl, |_| {}).await.is_err());
    tree["name"] = json!("tree");
    fs::remove_file(local.join("a")).await?;
    assert_eq!(pair.run(&tree, &mut ctrl, |_| {}).await?, 7);
    assert_eq!(fs::read(local.join("a")).await?, b"payload");
    let other = base.join("remote").join("other");
    fs::create_dir(&other).await?;
    let mut op = json!({"action":"copy","name":"sample.txt","local":"/other","remote":"/","batch":1,"toPeer":true});
    assert!(pair.run(&op, &mut ctrl, |_| {}).await.is_err());
    pair.peer = Some(Browser::open(client("sftp")?).await?);
    let tree_copy = json!({"action":"copy","local":"/other","remote":"/","name":"tree","folder":true,"toPeer":true,"verify":true});
    assert_eq!(pair.run(&tree_copy, &mut ctrl, |_| {}).await?, 7);
    assert_eq!(fs::read(other.join("tree/nested/a")).await?, b"payload");
    // Separate server process, namespace, port, host key and login identity.
    let second = tempfile::tempdir()?;
    let mut server2 = Command::new("python")
        .arg("tests/ssh_fixture.py")
        .arg(second.path())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut port = String::new();
    io::BufReader::new(server2.stdout.take().unwrap())
        .read_line(&mut port)
        .await?;
    let target = Host {
        port: port.trim().parse()?,
        address: "127.0.0.1".into(),
        user: "test".into(),
        key: second
            .path()
            .join("identity")
            .to_string_lossy()
            .into_owned(),
        strict_host_key: true,
        ..Host::default()
    };
    assert_ne!(target.port, host.port);
    let peer = || -> Result<Command> {
        let mut c = Command::new(ssh("ssh.exe"));
        c.current_dir(second.path()).args([
            "-F",
            "NUL",
            "-o",
            "BatchMode=yes",
            "-o",
            "UserKnownHostsFile=known",
            "-o",
            "GlobalKnownHostsFile=NUL",
        ]);
        c.args(target.args("sftp", None)?);
        Ok(c)
    };
    let same = pair.peer.take();
    pair.peer = Some(Browser::open(peer()?).await?);
    let root2 = second.path().join("remote");
    fs::create_dir(root2.join("other")).await?;
    let denied = base.join("remote/.deny-read");
    fs::write(&denied, "").await?;
    assert!(pair.run(&tree_copy, &mut ctrl, |_| {}).await.is_err());
    assert!(!root2.join("other/tree/nested/a").exists());
    fs::remove_file(denied).await?;
    drop(pair.peer.take());
    pair.peer = Some(Browser::open(peer()?).await?);
    let mut recovery = tree_copy.clone();
    recovery["recover"] = json!(true);
    assert_eq!(pair.run(&recovery, &mut ctrl, |_| {}).await?, 7);
    assert_eq!(
        fs::read(root2.join("other/tree/nested/a")).await?,
        b"payload"
    );
    assert!(root2.join("other/tree/nested/empty").is_dir());
    pair.peer = same;
    server2.kill().await?;
    fs::remove_dir_all(other.join("tree")).await?;
    fs::remove_dir_all(base.join("remote/tree")).await?;
    assert!(
        pair.run(&call("download"), &mut ctrl, |_| {})
            .await
            .is_err()
    );
    assert_eq!(pair.run(&op, &mut ctrl, |_| {}).await?, body.len());
    assert_eq!(fs::read(other.join("sample.txt")).await?, body.as_bytes());
    assert!(pair.run(&op, &mut ctrl, |_| {}).await.is_err());
    op["toPeer"] = json!(false);
    op["resumeAt"] = json!(partial.len());
    fs::write(&remote_file, &corrupt).await?;
    assert!(pair.run(&op, &mut ctrl, |_| {}).await.is_err());
    assert_eq!(fs::read(&remote_file).await?, corrupt);
    fs::write(&remote_file, partial).await?;
    assert_eq!(
        pair.run(&op, &mut ctrl, |_| {}).await?,
        body.len() - partial.len()
    );
    assert_eq!(fs::read(&remote_file).await?, body.as_bytes());
    fs::remove_file(other.join("sample.txt"))
        .await
        .context("remove the peer source immediately after resume")?;
    fs::remove_dir(other).await?;
    let b = pair.primary;
    drop(pair.peer);
    let mut edit = call("write");
    edit["text"] = json!("changed");
    edit["original"] = json!("stale");
    assert!(b.execute(&edit).await.is_err());
    edit["original"] = json!(body);
    let folder = base.join("remote");
    fs::write(folder.join(".simulate-edit"), "").await?;
    let err = b.execute(&edit).await.unwrap_err().to_string();
    assert_eq!(fs::read_to_string(&remote_file).await?, "other editor");
    let mut entries = fs::read_dir(&folder).await?;
    let mut saved = false;
    while let Some(e) = entries.next_entry().await? {
        let name = e.file_name();
        if name.to_string_lossy().ends_with(".tmp") {
            assert!(err.contains(name.to_str().unwrap()));
            assert_eq!(fs::read_to_string(e.path()).await?, "changed");
            fs::remove_file(e.path()).await?;
            saved = true;
        }
    }
    assert!(saved);
    fs::write(&remote_file, &body).await?;
    b.execute(&edit).await?;
    fs::remove_file(&file).await?;
    assert_eq!(b.execute(&call("download")).await?, 7);
    assert_eq!(fs::read_to_string(&file).await?, "changed");
    let mut op = call("rename");
    op["to"] = json!("second.txt");
    b.execute(&op).await?;
    op["name"] = op["to"].clone();
    op["action"] = json!("remove");
    b.execute(&op).await?;
    b.execute(&call("mkdir")).await?;
    b.execute(&call("remove")).await?;
    assert_eq!(b.execute(&call("list")).await?["rows"], json!([]));
    drop(b);
    fs::write(base.join("known"), "").await?;
    assert!(!client("ssh")?.output().await?.status.success());
    server.kill().await?;
    Ok(())
}
