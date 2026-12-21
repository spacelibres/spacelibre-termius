//! One OpenSSH subsystem process per remote file panel. Binary SFTP never passes
//! through ConPTY, which would transform its bytes as terminal data.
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

async fn transfer(
    src: &mut (impl AsyncRead + Unpin),
    dst: &mut (impl AsyncWrite + Unpin),
    control: &mut watch::Receiver<Control>,
    batch: u64,
    mut report: impl FnMut(u64),
) -> Result<u64> {
    let mut buffer = vec![0; 64 * 1024];
    let mut bytes = 0u64;
    let mut last = Instant::now();
    loop {
        checkpoint(control, batch).await?;
        let n = src.read(&mut buffer).await?;
        if n == 0 {
            break;
        }
        checkpoint(control, batch).await?;
        dst.write_all(&buffer[..n]).await?;
        bytes += n as u64;
        if last.elapsed() >= Duration::from_millis(100) {
            report(bytes);
            last = Instant::now();
        }
    }
    dst.flush().await?;
    report(bytes);
    Ok(bytes)
}

// Only an explicit resume request may open an existing destination for writing.
// Compare every byte on the same handles used to append, including the end of
// the partial file. An old directory listing alone is never proof of a match.
async fn resume(
    src: &mut (impl AsyncRead + Unpin),
    dst: &mut (impl AsyncRead + AsyncWrite + AsyncSeek + Unpin),
    offset: u64,
    control: &mut watch::Receiver<Control>,
    batch: u64,
    mut report: impl FnMut(u64),
) -> Result<u64> {
    let mismatch = tr("The partial file does not match the source.");
    ensure!(offset > 0, mismatch);
    dst.rewind().await?;
    let mut left = vec![0u8; 64 * 1024];
    let mut right = vec![0u8; left.len()];
    let mut checked = 0u64;
    let mut last = Instant::now();
    while checked < offset {
        checkpoint(control, batch).await?;
        let n = (offset - checked).min(left.len() as u64) as usize;
        src.read_exact(&mut left[..n]).await.context(mismatch)?;
        dst.read_exact(&mut right[..n]).await.context(mismatch)?;
        ensure!(left[..n] == right[..n], mismatch);
        checked += n as u64;
        if last.elapsed() >= Duration::from_millis(100) {
            report(checked);
            last = Instant::now();
        }
    }
    ensure!(dst.read(&mut right[..1]).await? == 0, mismatch);
    report(offset);
    let appended = transfer(src, dst, control, batch, |n| report(offset + n)).await?;
    ensure!(appended > 0, mismatch);
    Ok(appended)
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
        rows.push(json!({"name":e.file_name().to_string_lossy(),"dir":m.is_dir(),"size":m.len(),"link":m.is_symlink()}));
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
                let batch = p["batch"].as_u64().context(reconnect)?;
                checkpoint(control, batch).await?;
                let meta = from.symlink_metadata(source.as_str()).await?;
                ensure!(meta.is_regular(), tr("Not a regular file"));
                let mismatch = tr("The partial file does not match the source.");
                let offset = p
                    .get("resumeAt")
                    .map(|n| n.as_u64().context(mismatch))
                    .transpose()?;
                let flags = if let Some(offset) = offset {
                    let existing = to.symlink_metadata(target.as_str()).await?;
                    ensure!(
                        existing.is_regular()
                            && existing.size == Some(offset)
                            && meta.size.is_some_and(|s| s > offset),
                        mismatch
                    );
                    OpenFlags::READ | OpenFlags::WRITE | OpenFlags::APPEND
                } else {
                    OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE
                };
                let mut src = from.open(source).await?;
                let mut dest = match to.open_with_flags(target, flags).await {
                    Ok(file) => file,
                    Err(error) => {
                        let _ = src.close().await;
                        if offset.is_some() {
                            return Err(error.into());
                        }
                        return Err(error)
                            .context(tr("The remote file already exists or cannot be written."));
                    }
                };
                let result = if let Some(offset) = offset {
                    resume(&mut src, &mut dest, offset, control, batch, report).await
                } else {
                    transfer(&mut src, &mut dest, control, batch, report).await
                };
                // Drop merely queues SSH_FXP_CLOSE. Wait for both servers before
                // returning control so the next operation can rename or delete.
                let (source_closed, destination_closed) = tokio::join!(src.close(), dest.close());
                let bytes = result?;
                destination_closed?;
                source_closed?;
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
        command.args(h.args("sftp", None)?).envs(h.helper_env()?);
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
            Ok(dir.join(name))
        };
        let new = OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE;
        let batch = p["batch"].as_u64().unwrap_or(0);
        let offset = p
            .get("resumeAt")
            .map(|n| {
                n.as_u64()
                    .context(tr("The partial file does not match the source."))
            })
            .transpose()?;
        match action {
            "mkdir" => s.create_dir(path).await?,
            "rename" => s.rename(path, join(dir, field(p, "to")?)?).await?,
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
                checkpoint(control, batch).await?;
                let remote = s.symlink_metadata(path.as_str()).await?;
                ensure!(remote.is_regular(), tr("Not a regular file"));
                let mut source = s.open(path).await?;
                if let Some(offset) = offset {
                    let file = local()?;
                    let meta = fs::symlink_metadata(&file).await?;
                    ensure!(
                        meta.is_file()
                            && meta.len() == offset
                            && remote.size.is_some_and(|size| size > offset),
                        tr("The partial file does not match the source.")
                    );
                    let mut options = fs::OpenOptions::new();
                    #[cfg(windows)]
                    options.share_mode(1);
                    let mut dest = options.read(true).append(true).open(file).await?;
                    let appended =
                        resume(&mut source, &mut dest, offset, control, batch, report).await?;
                    dest.sync_all().await?;
                    return Ok(json!(appended));
                }
                let mut dest = fs::File::create_new(local()?)
                    .await
                    .context(tr("The local file already exists or cannot be written."))?;
                let size = transfer(&mut source, &mut dest, control, batch, report).await?;
                dest.sync_all().await?;
                return Ok(json!(size));
            }
            "upload" => {
                checkpoint(control, batch).await?;
                let input = local()?;
                ensure!(
                    fs::symlink_metadata(&input).await?.is_file(),
                    tr("Not a regular file")
                );
                let mut source = fs::File::open(input).await?;
                if let Some(offset) = offset {
                    let meta = s.symlink_metadata(path.as_str()).await?;
                    ensure!(
                        meta.is_regular()
                            && meta.size == Some(offset)
                            && source.metadata().await?.len() > offset,
                        tr("The partial file does not match the source.")
                    );
                    let mut dest = s
                        .open_with_flags(
                            path,
                            OpenFlags::READ | OpenFlags::WRITE | OpenFlags::APPEND,
                        )
                        .await?;
                    let appended =
                        resume(&mut source, &mut dest, offset, control, batch, report).await?;
                    dest.close().await?;
                    return Ok(json!(appended));
                }
                let mut dest = s
                    .open_with_flags(path, new)
                    .await
                    .context(tr("The remote file already exists or cannot be written."))?;
                let size = transfer(&mut source, &mut dest, control, batch, report).await?;
                dest.close().await?;
                return Ok(json!(size));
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
                let tmp = format!("{path}.spacelibre-{}.tmp", std::process::id());
                let attrs = FileAttributes {
                    permissions: Some(meta.permissions.unwrap_or(0o600) & 0o777),
                    ..FileAttributes::empty()
                };
                let mut f = s
                    .open_with_flags_and_attributes(tmp.as_str(), new, attrs)
                    .await?;
                let result: Result<()> = async {
                    f.write_all(text.as_bytes()).await?;
                    f.flush().await?;
                    f.close().await?;
                    ensure!(
                        s.posix_rename(tmp.as_str(), path).await?,
                        tr("The server does not support atomic replacement. The original file was preserved.")
                    );
                    Ok(())
                }
                .await;
                if result.is_err() {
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
    for n in [
        "", "..", "../bad", r"C:\test", "NUL.txt", "a:b", "LPT1", "bad.",
    ] {
        assert!(join("/home", n).is_err())
    }
    assert_eq!(join("/", "中文 文本.txt").unwrap(), "/中文 文本.txt");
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
        let task = transfer(&mut source, &mut dest, &mut rx, 1, |n| sent = n);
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
            transfer(&mut input, &mut output, &mut rx, 1, |_| {}),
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
    let call =
        |action: &str| json!({"action":action,"local":base,"remote":"/","name":"sample.txt"});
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
    // Two independent OpenSSH subsystem sessions against the loopback server.
    // No local destination is used in either direction.
    let mut pair = FilePair::new(b);
    let (_sender, mut ctrl) = watch::channel((0, TransferState::Running));
    let other = base.join("remote").join("other");
    fs::create_dir(&other).await?;
    let mut op = json!({"action":"copy","name":"sample.txt","local":"/other","remote":"/","batch":1,"toPeer":true});
    assert!(pair.run(&op, &mut ctrl, |_| {}).await.is_err());
    pair.peer = Some(Browser::open(client("sftp")?).await?);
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
