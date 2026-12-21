#[cfg(windows)]
use crate::connection::system;
use crate::i18n::tr;
use crate::{
    connection::{Forward, HOME, Host, ssh},
    telnet,
};
use anyhow::{Context, Result, bail, ensure};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use serde::Deserialize;
use std::{
    io::{ErrorKind, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::Duration,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    pub kind: String,
    #[serde(default)]
    pub host: Host,
    pub rule: Option<Forward>,
    pub cols: u16,
    pub rows: u16,
}

pub enum Action {
    Input(Vec<u8>),
    Size(u16, u16),
    Stop,
}
pub type Output = Box<dyn Fn(Vec<u8>) + Send>;

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.clamp(2, 1000),
        cols: cols.clamp(2, 1000),
        pixel_width: 0,
        pixel_height: 0,
    }
}

pub fn spawn(
    start: Start,
    data: Output,
    ended: impl FnOnce(String) + Send + 'static,
) -> Sender<Action> {
    let (send, recv) = mpsc::channel();
    thread::spawn(move || {
        let result = match start.kind.as_str() {
            "serial" | "telnet" => stream(start, recv, data),
            _ => pty(start, recv, data),
        };
        ended(match result {
            Ok(s) => s,
            Err(e) => format!("{e:#}"),
        });
    });
    send
}

fn pty(start: Start, rx: Receiver<Action>, data: Output) -> Result<String> {
    let h = &start.host;
    let mut command = match start.kind.as_str() {
        #[cfg(unix)]
        "shell" => CommandBuilder::new(
            std::env::var_os("SHELL")
                .filter(|p| std::path::Path::new(p).is_absolute())
                .unwrap_or_else(|| "/bin/sh".into()),
        ),
        #[cfg(windows)]
        "powershell" => CommandBuilder::new(system(r"WindowsPowerShell\v1.0\powershell.exe")),
        #[cfg(windows)]
        "cmd" => CommandBuilder::new(system("cmd.exe")),
        #[cfg(windows)]
        "wsl" => CommandBuilder::new(system("wsl.exe")),
        "ssh" | "forward" => {
            let mut cmd = CommandBuilder::new(ssh("ssh.exe"));
            cmd.args(h.launch_args(&start.kind, start.rule.as_ref())?);
            if !h.credential.is_empty() {
                for (k, v) in h.helper_env()? {
                    cmd.env(k, v);
                }
            }
            cmd
        }
        "keygen" => {
            ensure!(
                matches!(
                    h.address.as_str(),
                    "ed25519" | "rsa" | "ecdsa" | "ed25519-sk" | "ecdsa-sk"
                ),
                tr("Unknown algorithm")
            );
            ensure!(
                !h.key.is_empty() && !std::path::Path::new(&h.key).exists(),
                tr("Choose an unused path for the key.")
            );
            let mut cmd = CommandBuilder::new(ssh("ssh-keygen.exe"));
            cmd.args(["-t", &h.address, "-f", &h.key]);
            cmd
        }
        "mosh" => {
            h.validate()?;
            let mut cmd = CommandBuilder::new(if cfg!(windows) { "mosh.exe" } else { "mosh" });
            cmd.arg(format!("--ssh=ssh -p {}", h.port));
            cmd.arg(if h.user.is_empty() {
                h.address.clone()
            } else {
                format!("{}@{}", h.user, h.address)
            });
            cmd
        }
        _ => bail!(tr("Unknown terminal type")),
    };
    command.env("TERM", "xterm-256color");
    if let Some(home) = std::env::var_os(HOME) {
        command.cwd(home);
    }
    let pair = native_pty_system().openpty(size(start.cols, start.rows))?;
    let mut reader = pair.master.try_clone_reader()?;
    let mut writer = pair.master.take_writer()?;
    let mut child = pair.slave.spawn_command(command).context(tr(
        "Could not start the program. Check that it is installed.",
    ))?;
    drop(pair.slave);
    let pump = thread::spawn(move || {
        let mut buffer = [0; 16384];
        while let Ok(n) = reader.read(&mut buffer) {
            if n == 0 {
                break;
            }
            data(buffer[..n].to_vec());
        }
    });
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Action::Input(buf)) => {
                if writer.write_all(&buf).is_ok() {
                    continue;
                }
            }
            Ok(Action::Size(c, r)) => {
                let _ = pair.master.resize(size(c, r));
                continue;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            _ => (),
        }
        let _ = child.kill();
        break child.wait()?;
    };
    drop(writer);
    drop(pair.master);
    let _ = pump.join();
    Ok(format!("{} · {}", tr("Process exited"), status.exit_code()))
}

trait Duplex: Read + Write {}
impl<T: Read + Write> Duplex for T {}

fn stream(start: Start, rx: Receiver<Action>, data: Output) -> Result<String> {
    let h = &start.host;
    let is_telnet = start.kind == "telnet";
    let delay = Duration::from_millis(25);
    let mut pipe: Box<dyn Duplex> = if is_telnet {
        h.validate()?;
        let addr = (h.address.as_str(), h.port)
            .to_socket_addrs()?
            .next()
            .context(tr("Cannot resolve the address."))?;
        let conn = TcpStream::connect_timeout(&addr, Duration::from_secs(12))?;
        conn.set_read_timeout(Some(delay))?;
        conn.set_write_timeout(Some(Duration::from_secs(10)))?;
        Box::new(conn)
    } else {
        #[cfg(unix)]
        ensure!(
            serialport::available_ports()?
                .iter()
                .any(|port| port.port_name == h.address),
            tr("Serial port")
        );
        #[cfg(windows)]
        ensure!(
            h.address
                .strip_prefix("COM")
                .and_then(|s| s.parse::<u16>().ok())
                .is_some_and(|v| v > 0),
            tr("Enter a COM port.")
        );
        Box::new(serialport::new(&h.address, h.baud).timeout(delay).open()?)
    };
    let mut buffer = [0; 8192];
    let mut decoder = telnet::Decoder::default();
    let (mut cols, mut rows) = (start.cols, start.rows);
    loop {
        loop {
            match rx.try_recv() {
                Ok(Action::Input(buf)) => {
                    if is_telnet {
                        pipe.write_all(&telnet::input(&buf))?
                    } else {
                        pipe.write_all(&buf)?
                    }
                }
                Ok(Action::Size(c, r)) => {
                    cols = c;
                    rows = r;
                    if is_telnet {
                        pipe.write_all(&telnet::window(c, r))?
                    }
                }
                Err(TryRecvError::Empty) => break,
                _ => return Ok(tr("Closed").into()),
            }
        }
        match pipe.read(&mut buffer) {
            Ok(0) if is_telnet => return Ok(tr("Remote host disconnected").into()),
            Ok(n) if is_telnet => {
                let (text, reply) = decoder.parse(&buffer[..n], cols, rows);
                if !reply.is_empty() {
                    pipe.write_all(&reply)?;
                }
                if !text.is_empty() {
                    data(text);
                }
            }
            Ok(n) => {
                if n > 0 {
                    data(buffer[..n].to_vec())
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e.into()),
        }
    }
}

#[cfg(windows)]
#[test]
fn conpty_round_trip() {
    let (out, inbox) = mpsc::channel();
    let (done, closed) = mpsc::channel();
    let ctrl = spawn(
        Start {
            kind: "cmd".into(),
            cols: 80,
            rows: 24,
            host: Host::default(),
            rule: None,
        },
        Box::new(move |b| out.send(b).unwrap()),
        move |s| done.send(s).unwrap(),
    );
    // ConPTY requests the initial cursor position before resuming the child.
    let first = inbox.recv_timeout(Duration::from_secs(5)).unwrap();
    if first.windows(4).any(|w| w == b"\x1b[6n") {
        ctrl.send(Action::Input(b"\x1b[1;1R".to_vec())).unwrap();
    }
    ctrl.send(Action::Size(100, 30)).unwrap();
    ctrl.send(Action::Input(b"echo RUST%OS%OK\rexit\r".to_vec()))
        .unwrap();
    let status = closed.recv_timeout(Duration::from_secs(15)).unwrap();
    let output = inbox.try_iter().flatten().collect::<Vec<_>>();
    assert!(
        String::from_utf8_lossy(&output).contains("RUSTWindows_NTOK"),
        "{status}: {}",
        String::from_utf8_lossy(&output)
    );
}
