use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use spacelibre_web::{Action, Output, Target};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use tokio::sync::mpsc::Sender;

pub struct Terminal {
    pub epoch: u32,
    target: Target,
    pub input: mpsc::SyncSender<Action>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        cols: cols.clamp(2, 500),
        rows: rows.clamp(2, 300),
        pixel_height: 0,
        pixel_width: 0,
    }
}

fn command(
    dir: &Path,
    account: &str,
    t: &Target,
    managed: bool,
    pin: Option<(std::net::IpAddr, String)>,
) -> Result<CommandBuilder> {
    let mut c = CommandBuilder::new(crate::engine::program());
    c.cwd(dir);
    // Use only the target held by the server. No local shell escapes, proxy
    // commands, inherited keys, agent, X11, shared SSH masters, or tunnels.
    c.args([
        "-F",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
        "-tt",
        "-e",
        "none",
        "-a",
        "-x",
    ]);
    for option in [
        "PermitLocalCommand=no",
        "ClearAllForwardings=yes",
        "IdentityAgent=none",
        "GSSAPIAuthentication=no",
        "UpdateHostKeys=no",
        "ConnectTimeout=20",
        "ServerAliveInterval=30",
        "ServerAliveCountMax=3",
    ] {
        c.args(["-o", option]);
    }
    if managed {
        let base = crate::managed::basename(account, &t.id)?;
        c.args(["-i", &format!("{base}.key")]);
        for option in [
            "BatchMode=yes",
            "IdentitiesOnly=yes",
            "PubkeyAuthentication=yes",
            "PasswordAuthentication=no",
            "KbdInteractiveAuthentication=no",
            "PreferredAuthentications=publickey",
            "StrictHostKeyChecking=yes",
            &format!("UserKnownHostsFile={base}.known"),
            &format!("GlobalKnownHostsFile={base}.known"),
        ] {
            c.args(["-o", option]);
        }
    } else {
        for option in [
            "PubkeyAuthentication=no",
            "PasswordAuthentication=yes",
            "PreferredAuthentications=keyboard-interactive,password",
            "StrictHostKeyChecking=ask",
            &format!("UserKnownHostsFile=known-{account}"),
        ] {
            c.args(["-o", option]);
        }
    }
    if let Some((ip, alias)) = pin {
        c.args([
            "-o",
            &format!("HostKeyAlias={alias}"),
            "-o",
            "CheckHostIP=no",
            "-l",
            &t.user,
            "-p",
            &t.port.to_string(),
            &ip.to_string(),
        ]);
    } else {
        c.args(["-l", &t.user, "-p", &t.port.to_string(), &t.address]);
    }
    for var in crate::services::CREDENTIALS {
        c.env_remove(var);
    }
    c.env("TERM", "xterm-256color");
    c.env("SSH_ASKPASS_REQUIRE", "never");
    Ok(c)
}

impl Terminal {
    pub fn start(
        command: CommandBuilder,
        target: Target,
        session: String,
        epoch: u32,
        dims: PtySize,
        out: Sender<Output>,
    ) -> Result<Self> {
        let (input, rx) = mpsc::sync_channel(64);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        thread::Builder::new().spawn(move || {
            let result = pump(command, dims, rx, session.clone(), epoch, out.clone(), stop);
            let status = match result {
                Ok(()) => "Closed",
                Err(_) => "Could not start or continue OpenSSH",
            };
            let _ = out.blocking_send(Output {
                session,
                epoch,
                ended: Some(status.into()),
                chunk: None,
            });
        })?;
        Ok(Self {
            epoch,
            input,
            cancelled,
            target,
        })
    }
}

fn pump(
    command: CommandBuilder,
    dims: PtySize,
    rx: mpsc::Receiver<Action>,
    session: String,
    epoch: u32,
    out: Sender<Output>,
    stop: Arc<AtomicBool>,
) -> Result<()> {
    let pair = native_pty_system().openpty(dims)?;
    let mut reader = pair.master.try_clone_reader()?;
    let mut writer = pair.master.take_writer()?;
    let mut child = pair.slave.spawn_command(command)?;
    drop(pair.slave);
    let send = thread::spawn(move || {
        let mut bytes = [0; 8192];
        while let Ok(n) = reader.read(&mut bytes) {
            if n == 0
                || out
                    .blocking_send(Output {
                        session: session.clone(),
                        epoch,
                        chunk: Some(STANDARD.encode(&bytes[..n])),
                        ended: None,
                    })
                    .is_err()
            {
                break;
            }
        }
    });
    loop {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        if stop.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Action::Input { text }) => {
                if writer.write_all(text.as_bytes()).is_ok() {
                    continue;
                }
            }
            Ok(Action::Resize { cols, rows }) => {
                let _ = pair.master.resize(size(cols, rows));
                continue;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            _ => (),
        }
        let _ = child.kill();
        let _ = child.wait();
        break;
    }
    drop(writer);
    drop(pair.master);
    let _ = send.join();
    Ok(())
}

pub struct Pool {
    active: std::collections::HashMap<String, Terminal>,
    output: Sender<Output>,
    dir: PathBuf,
    user: String,
    targets: Vec<Target>,
    keys: std::collections::BTreeSet<String>,
    last_epoch: u32,
    starts: std::collections::VecDeque<std::time::Instant>,
}
impl Pool {
    pub fn new(
        dir: PathBuf,
        access: spacelibre_web::Access,
        output: Sender<Output>,
        keys: std::collections::BTreeSet<String>,
    ) -> Self {
        Self {
            dir,
            user: access.account,
            targets: access.targets,
            keys,
            active: Default::default(),
            output,
            last_epoch: 0,
            starts: Default::default(),
        }
    }
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    // Dropping the worker signals cancellation. The epoch check in current()
    // also discards late output from a revoked worker.
    pub fn replace_targets(&mut self, targets: Vec<Target>) -> Vec<Output> {
        let mut closed = Vec::new();
        self.active.retain(|session, worker| {
            if targets.contains(&worker.target) {
                return true;
            }
            closed.push(Output {
                session: session.clone(),
                epoch: worker.epoch,
                chunk: None,
                ended: Some("Revoked".into()),
            });
            false
        });
        self.targets = targets;
        closed
    }

    pub async fn command(&mut self, msg: spacelibre_web::Frame) -> Result<Option<Output>> {
        let id = msg.session;
        ensure!(spacelibre_web::identifier(&id));
        let epoch = msg.epoch;
        if let Action::Start { target, cols, rows } = msg.action {
            ensure!(
                self.active.len() < spacelibre_web::LIMIT
                    && epoch > self.last_epoch
                    && !self.active.contains_key(&id)
            );
            let t = self
                .targets
                .iter()
                .find(|t| t.id == target)
                .ok_or_else(|| anyhow::anyhow!("Not authorized"))?;
            self.starts
                .retain(|time| time.elapsed() < Duration::from_secs(5));
            ensure!(self.starts.len() < 16, "Too many connection attempts");
            self.starts.push_back(std::time::Instant::now());
            let pin = if self.user.starts_with("@pc-") && t.id.starts_with("personal-") {
                let Some(ip) =
                    crate::desktop::quick::personal::connect_ip(&self.user, &t.address, t.port)
                        .await
                else {
                    self.last_epoch = epoch;
                    return Ok(Some(Output {
                        session: id,
                        epoch,
                        ended: Some("Revoked".into()),
                        chunk: None,
                    }));
                };
                // Bind the checked address to this SSH process. OpenSSH must never resolve it again.
                let alias = if t.port == 22 {
                    t.address.clone()
                } else {
                    format!("[{}]:{}", t.address, t.port)
                };
                Some((ip, alias))
            } else {
                None
            };
            let cmd = command(&self.dir, &self.user, t, self.keys.contains(&t.id), pin)?;
            let worker = Terminal::start(
                cmd,
                t.clone(),
                id.clone(),
                epoch,
                size(cols, rows),
                self.output.clone(),
            )?;
            self.last_epoch = epoch;
            self.active.insert(id, worker);
        } else if let Some(worker) = self.active.get(&id).filter(|t| t.epoch == epoch) {
            match msg.action {
                Action::Stop => {
                    self.active.remove(&id);
                }
                Action::Input { ref text } if text.len() > 65536 => anyhow::bail!("Input too long"),
                action => {
                    ensure!(worker.input.try_send(action).is_ok())
                }
            }
        }
        Ok(None)
    }
    pub fn live(&self, id: &str, epoch: u32) -> bool {
        self.active.get(id).is_some_and(|t| t.epoch == epoch)
    }
    pub fn share(&self, id: &str) -> Option<(u32, Target, mpsc::SyncSender<Action>)> {
        self.active
            .get(id)
            .map(|t| (t.epoch, t.target.clone(), t.input.clone()))
    }
    pub fn current(&mut self, msg: &Output) -> bool {
        if !self
            .active
            .get(&msg.session)
            .is_some_and(|t| t.epoch == msg.epoch)
        {
            return false;
        }
        if msg.ended.is_some() {
            self.active.remove(&msg.session);
        }
        true
    }
}
