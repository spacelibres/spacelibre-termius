#![windows_subsystem = "windows"]
#[cfg(windows)]
mod activate;
mod askpass;
mod hello;
#[cfg(windows)]
mod install_start;
#[cfg(windows)]
mod launch_window;
#[cfg(windows)]
mod launcher;
mod link;
mod records;
#[cfg(windows)]
mod tray;
#[path = "../updates/mod.rs"]
mod updates;
use spacelibre_termius::i18n::tr;
#[cfg(windows)]
use tao::platform::windows::WindowExtWindows;

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use spacelibre_termius::{
    session::{self, Action},
    sftp::{Control, TransferState},
    vault,
};
use std::{borrow::Cow, collections::HashMap, fs, path::PathBuf, sync::mpsc::Sender, thread};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, WindowBuilder},
};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;
use wry::{NewWindowResponse, WebContext, WebViewBuilder, http::Response};

#[derive(Deserialize)]
struct Request {
    rid: u64,
    op: String,
    payload: Value,
}

enum Message {
    #[cfg(windows)]
    Installer(bool),
    #[cfg(windows)]
    Tray(tray::Action),
    Access(Result<fs::File>),
    Loaded(Result<Value>),
    Request(Request),
    Reply(Value),
    Saved(u64, String, bool, bool, Result<()>),
    Chunk(String, u64, Vec<u8>),
    Exit(String, u64, String),
    #[cfg(windows)]
    Verified(u64, bool, Result<()>),
}
type Proxy = EventLoopProxy<Message>;

struct FileWorker {
    jobs: tokio::sync::mpsc::UnboundedSender<Request>,
    control: tokio::sync::watch::Sender<Control>,
}

struct App {
    initial: Option<Value>,
    language: String,
    gate: hello::Gate,
    #[cfg(windows)]
    hwnd: isize,
    sessions: HashMap<String, (u64, Sender<Action>)>,
    credits: HashMap<String, std::sync::mpsc::SyncSender<()>>,
    saving: bool,
    unsaved: bool,
    queued: std::collections::VecDeque<Request>,
    files: HashMap<String, FileWorker>,
    path: PathBuf,
    proxy: Proxy,
}

fn reply(proxy: &Proxy, rid: u64, result: Result<Value>) {
    let msg = match result {
        Ok(v) => json!({"rid":rid,"result":v}),
        Err(e) => json!({"rid":rid,"error":format!("{e:#}")}),
    };
    let _ = proxy.send_event(Message::Reply(msg));
}

fn dialog(op: &str, p: &Value) -> Result<Value> {
    let dialog = rfd::FileDialog::new();
    match op {
        "password" => {
            let host: spacelibre_termius::connection::Host = serde_json::from_value(p.clone())?;
            host.validate()?;
            ensure!(
                !host.user.is_empty() && host.jump.is_empty(),
                tr("Enter the username for the direct connection.")
            );
            let msg = format!(
                "{}@{}:{}\n{}",
                host.user,
                host.address,
                host.port,
                tr("Save the SSH password. It will only be used for a trusted host fingerprint.")
            );
            let password = askpass::secret(&msg).context(tr("Password saving canceled"))?;
            Ok(json!(host.seal(&password)?))
        }
        "pick" => {
            let path = if p["save"] == true {
                dialog.save_file()
            } else {
                dialog.pick_file()
            };
            Ok(json!(path.unwrap_or_default()))
        }
        "import" => {
            let Some(file) = dialog.set_title(tr("Select OpenSSH config")).pick_file() else {
                return Ok(json!(""));
            };
            ensure!(
                fs::metadata(&file)?.len() < 4_000_000,
                tr("Configuration file is too large.")
            );
            Ok(json!(fs::read_to_string(file)?))
        }
        "log" => {
            let Some(file) = dialog
                .set_file_name(if p["plain"] == true {
                    "session.txt"
                } else {
                    "session.ansi"
                })
                .save_file()
            else {
                return Ok(json!(false));
            };
            fs::write(file, p["text"].as_str().context(tr("Missing log"))?)?;
            Ok(json!(true))
        }
        _ => bail!(tr("Unknown file operation")),
    }
}

impl App {
    fn save_next(&mut self) {
        while !self.saving {
            let Some(r) = self.queued.pop_front() else {
                return;
            };
            let enabled = r.payload["hello"] == true;
            let changed = match self.gate.check_change(enabled) {
                Ok(value) => value,
                Err(e) => {
                    self.unsaved = true;
                    reply(&self.proxy, r.rid, Err(e));
                    continue;
                }
            };
            self.saving = true;
            let path = self.path.clone();
            let proxy = self.proxy.clone();
            thread::spawn(move || {
                let result = vault::save(&path, &r.payload);
                let language = r.payload["language"].as_str().unwrap_or("auto").to_owned();
                let _ = proxy.send_event(Message::Saved(r.rid, language, enabled, changed, result));
            });
        }
    }
    fn handle(&mut self, r: Request) {
        if r.op == "rendered" {
            let id = r.payload["session"].as_str().unwrap_or("");
            if self
                .sessions
                .get(id)
                .is_some_and(|s| Some(s.0) == r.payload["desktopEpoch"].as_u64())
                && let Some(tx) = self.credits.get(id)
            {
                let _ = tx.try_send(());
            }
            return;
        }
        if r.op == "language" {
            if let Some(code) = r.payload.as_str() {
                spacelibre_termius::i18n::set(code)
            }
            return reply(&self.proxy, r.rid, Ok(json!(self.language)));
        }
        if r.op == "startup" {
            let result = startup(
                &self.language,
                self.gate.locked,
                &mut self.initial,
                &self.path,
            );
            return reply(&self.proxy, r.rid, result);
        }
        #[cfg(windows)]
        if r.op == "verify" {
            if self.gate.busy {
                return reply(
                    &self.proxy,
                    r.rid,
                    Err(anyhow::anyhow!(tr(
                        "Waiting for Windows Hello verification"
                    ))),
                );
            }
            let unlock = self.gate.locked;
            match hello::begin(self.hwnd) {
                Err(e) => reply(&self.proxy, r.rid, Err(e)),
                Ok(operation) => {
                    self.gate.busy = true;
                    let proxy = self.proxy.clone();
                    thread::spawn(move || {
                        let _ = proxy.send_event(Message::Verified(
                            r.rid,
                            unlock,
                            hello::finish(operation),
                        ));
                    });
                }
            }
            return;
        }
        if self.gate.locked {
            return reply(&self.proxy, r.rid, Err(anyhow::anyhow!(tr("App locked"))));
        }
        match r.op.as_str() {
            "save" => {
                self.queued.push_back(r);
                self.save_next();
            }
            "certificate" => {
                let proxy = self.proxy.clone();
                thread::spawn(move || {
                    let path = PathBuf::from(r.payload.as_str().unwrap_or_default());
                    reply(
                        &proxy,
                        r.rid,
                        spacelibre_termius::known::inspect(&path).map(Value::String),
                    );
                });
            }
            "engine" => {
                let proxy = self.proxy.clone();
                thread::spawn(move || reply(&proxy, r.rid, spacelibre_termius::engine::report()));
            }
            "openQuick" => {
                reply(
                    &self.proxy,
                    r.rid,
                    link::open_browser()
                        .map(|_| Value::Null)
                        .map_err(|_| anyhow::anyhow!(tr("Failed"))),
                );
            }
            "desktopLink" => {
                let proxy = self.proxy.clone();
                let path = self.path.with_file_name("device.bin");
                thread::spawn(move || {
                    reply(
                        &proxy,
                        r.rid,
                        link::run(&path, r.payload).map_err(|_| anyhow::anyhow!(tr("Failed"))),
                    );
                });
            }
            "updates" => {
                let proxy = self.proxy.clone();
                thread::spawn(move || {
                    reply(
                        &proxy,
                        r.rid,
                        updates::request(r.payload.as_str().unwrap_or_default()),
                    );
                });
            }
            "files" => {
                let id = r.payload["id"].as_str().unwrap_or_default().to_string();
                match r.payload["action"].as_str() {
                    Some("open") => {
                        let proxy = self.proxy.clone();
                        let (sender, mut jobs) = tokio::sync::mpsc::unbounded_channel::<Request>();
                        let (control, mut commands) =
                            tokio::sync::watch::channel((0, TransferState::Running));
                        self.files.insert(
                            id,
                            FileWorker {
                                jobs: sender,
                                control,
                            },
                        );
                        thread::spawn(move || {
                            let runtime = match tokio::runtime::Builder::new_current_thread()
                                .enable_all()
                                .build()
                            {
                                Ok(rt) => rt,
                                Err(e) => {
                                    reply(&proxy, r.rid, Err(e.into()));
                                    return;
                                }
                            };
                            runtime.block_on(async move {
                                let open = async {
                                    let host = serde_json::from_value(r.payload["host"].clone())?;
                                    spacelibre_termius::sftp::Browser::connect(&host).await
                                };
                                let browser = tokio::select! {
                                    _=jobs.recv()=>{reply(&proxy,r.rid,Err(anyhow::anyhow!(tr("Closed"))));return},
                                    result=open=>match result{
                                        Ok(b)=>b,Err(e)=>{reply(&proxy,r.rid,Err(e));return}
                                    }
                                };
                                let mut browser = spacelibre_termius::sftp::FilePair::new(browser);
                                reply(&proxy, r.rid, Ok(Value::Null));
                                while let Some(job) = jobs.recv().await {
                                    let progress=|bytes| {
                                        let _=proxy.send_event(Message::Reply(json!({"rid":job.rid,"progress":bytes})));
                                    };
                                    reply(&proxy, job.rid, browser.run(&job.payload,&mut commands,progress).await)
                                }
                            });
                        });
                    }
                    Some("close") => {
                        self.files.remove(&id);
                        reply(&self.proxy, r.rid, Ok(Value::Null));
                    }
                    Some(command @ ("pause" | "resume" | "cancel")) => {
                        let state = match command {
                            "pause" => TransferState::Paused,
                            "resume" => TransferState::Running,
                            _ => TransferState::Canceled,
                        };
                        let batch = r.payload["batch"].as_u64().unwrap_or_default();
                        let result = self
                            .files
                            .get(&id)
                            .filter(|w| w.control.send((batch, state)).is_ok())
                            .map(|_| Value::Null)
                            .context(tr("Reconnect to SFTP."));
                        reply(&self.proxy, r.rid, result);
                    }
                    _ => {
                        let seq = r.rid;
                        if !self
                            .files
                            .get(&id)
                            .is_some_and(|worker| worker.jobs.send(r).is_ok())
                        {
                            reply(
                                &self.proxy,
                                seq,
                                Err(anyhow::anyhow!(tr("Reconnect to SFTP."))),
                            )
                        }
                    }
                }
            }
            "pick" | "import" | "log" | "password" => {
                let proxy = self.proxy.clone();
                thread::spawn(move || reply(&proxy, r.rid, dialog(&r.op, &r.payload)));
            }
            _ => {
                let result = self.run(&r);
                reply(&self.proxy, r.rid, result);
            }
        }
    }
    fn run(&mut self, r: &Request) -> Result<Value> {
        let p = &r.payload;
        let id = p["session"].as_str().unwrap_or("");
        match r.op.as_str() {
            "lock" => {
                ensure!(!self.saving && !self.unsaved, tr("Save failed"));
                self.gate.lock()?
            }
            "start" => {
                ensure!(
                    !id.is_empty() && !self.sessions.contains_key(id),
                    tr("Session already exists")
                );
                let (output, exit) = (self.proxy.clone(), self.proxy.clone());
                let (a, b, seq) = (id.to_string(), id.to_string(), r.rid);
                let (tx, rx) = std::sync::mpsc::sync_channel(16);
                for _ in 0..16 {
                    tx.try_send(())?;
                }
                let input = session::spawn(
                    serde_json::from_value(p.clone())?,
                    Box::new(move |bytes| {
                        if rx.recv().is_ok() {
                            let _ = output.send_event(Message::Chunk(a.clone(), seq, bytes));
                        }
                    }),
                    move |s| {
                        let _ = exit.send_event(Message::Exit(b, seq, s));
                    },
                );
                self.sessions.insert(id.into(), (seq, input));
                self.credits.insert(id.into(), tx);
            }
            "input" | "resize" => {
                if let Some((_, tx)) = self.sessions.get(id) {
                    let act = if r.op == "input" {
                        Action::Input(
                            p["text"]
                                .as_str()
                                .context(tr("Missing input"))?
                                .as_bytes()
                                .to_vec(),
                        )
                    } else {
                        Action::Size(
                            serde_json::from_value(p["cols"].clone())?,
                            serde_json::from_value(p["rows"].clone())?,
                        )
                    };
                    let _ = tx.send(act);
                }
            }
            "stop" => {
                self.credits.remove(id);
                if let Some((_, tx)) = self.sessions.remove(id) {
                    let _ = tx.send(Action::Stop);
                }
            }
            "known" => {
                let path = PathBuf::from(
                    std::env::var_os(spacelibre_termius::connection::HOME)
                        .context(tr("Missing user directory"))?,
                )
                .join(".ssh/known_hosts");
                let text = if path.try_exists()? {
                    fs::read_to_string(path)?
                } else {
                    String::new()
                };
                return Ok(json!(spacelibre_termius::known::records(&text)));
            }
            _ => bail!(tr("Unknown request")),
        }
        Ok(Value::Null)
    }
}

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

fn asset(path: &str) -> Response<Cow<'static, [u8]>> {
    let (mime, bytes): (&str, &[u8]) = match path {
        "/" => (
            "text/html; charset=utf-8",
            include_bytes!("../dist/index.html"),
        ),
        "/app.css" => ("text/css", include_bytes!("../dist/app.css")),
        "/app.js" => ("text/javascript", include_bytes!("../dist/app.js")),
        _ if let Some(module) = locale_module(path) => ("text/javascript", module),
        _ => {
            return Response::builder()
                .status(404)
                .body(Cow::Borrowed(&[][..]))
                .unwrap();
        }
    };
    Response::builder().header("Content-Type",mime)
      .header("Content-Security-Policy","default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src data: 'self'; font-src 'self' data:; base-uri 'none'; form-action 'none'; frame-src 'none'")
      .body(Cow::Borrowed(bytes)).unwrap()
}

// Only an already verified, newer cache entry can be launched. Neither a path
// nor command-line arguments come from the webview or the status file.
fn restart_desktop(requested: &str, hidden: bool) -> Result<()> {
    let (directory, release) = updates::candidate(
        &updates::root()?,
        env!("CARGO_PKG_VERSION"),
        &updates::pin()?,
        updates::platform()?,
    )?
    .context("No verified desktop update")?;
    ensure!(requested == release.version, "Update changed");
    let binary = directory.join(&release.names[0]);
    updates::probe(&binary, &release.version)?;
    let mut command = std::process::Command::new(binary);
    command.arg("--after-update");
    if hidden {
        command.arg("--background");
    }
    command.spawn()?;
    Ok(())
}

fn window_lock(path: &std::path::Path, handoff: bool) -> Result<fs::File> {
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    let started = std::time::Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(std::fs::TryLockError::WouldBlock)
                if handoff && started.elapsed().as_secs() < 15 =>
            {
                thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => return Err(e).context(tr("A spacelibre SSH window is already open.")),
        }
    }
}

#[test]
fn updated_window_waits_for_previous_process_lock() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("window.lock");
    let first = window_lock(&path, false).unwrap();
    assert!(window_lock(&path, false).is_err());
    let release = thread::spawn(move || {
        thread::sleep(std::time::Duration::from_millis(120));
        drop(first);
    });
    let replacement = window_lock(&path, true).unwrap();
    release.join().unwrap();
    assert!(window_lock(&path, false).is_err());
    drop(replacement);
}

fn startup(
    language: &str,
    locked: bool,
    initial: &mut Option<Value>,
    path: &std::path::Path,
) -> Result<Value> {
    let mut snapshot = json!({"language":language,"locked":locked,"vault":null});
    if !locked {
        snapshot["vault"] = match initial.take() {
            Some(value) => value,
            None => vault::load(path)?,
        };
    }
    Ok(snapshot)
}

#[test]
fn startup_snapshot_is_single_use_and_never_unlocks_the_vault() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("vault.bin");
    let mut first = Some(json!({"schema":1,"hosts":["local"]}));
    let locked = startup("ar", true, &mut first, &path)?;
    assert_eq!(locked, json!({"language":"ar","locked":true,"vault":null}));
    assert_eq!(
        startup("ar", false, &mut first, &path)?["vault"]["hosts"][0],
        "local"
    );
    assert!(first.is_none());
    assert!(startup("ar", false, &mut first, &path)?["vault"].is_null());
    fs::write(&path, b"bad vault")?;
    assert!(startup("ar", true, &mut first, &path)?["vault"].is_null());
    assert!(startup("ar", false, &mut first, &path).is_err());
    Ok(())
}

fn create_webview(
    window: &tao::window::Window,
    context: &mut WebContext,
    proxy: Proxy,
    smoke: bool,
) -> Result<wry::WebView> {
    let mut builder = WebViewBuilder::new_with_web_context(context);
    if smoke {
        builder = builder.with_initialization_script(include_str!("../tests/desktop.js"));
        thread::spawn(|| {
            thread::sleep(std::time::Duration::from_secs(25));
            std::process::exit(90);
        });
    }
    let builder = builder.with_initialization_script(format!(
        "window.desktopOS='{}';window.desktopUpdates={};",
        std::env::consts::OS,
        !cfg!(debug_assertions)
    ));
    #[cfg(windows)]
    let builder = builder
        .with_browser_accelerator_keys(false)
        .with_visible(false);
    let builder = builder
        .with_custom_protocol("spacelibre".into(), |_, req| asset(req.uri().path()))
        .with_navigation_handler(|url| {
            matches!(
                url.trim_end_matches('/'),
                "http://spacelibre.localhost" | "spacelibre://localhost"
            )
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |req| {
            if let Ok(r) = serde_json::from_str(req.body()) {
                let _ = proxy.send_event(Message::Request(r));
            }
        })
        .with_url("spacelibre://localhost/");
    #[cfg(target_os = "linux")]
    let web = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().context("GTK container unavailable")?)?
    };
    #[cfg(not(target_os = "linux"))]
    let web = builder.build(window)?;
    Ok(web)
}

fn show_error(e: anyhow::Error) {
    rfd::MessageDialog::new()
        .set_title("spacelibre SSH")
        .set_description(format!("{e:#}"))
        .set_level(rfd::MessageLevel::Error)
        .show();
}

fn desktop() -> Result<()> {
    #[cfg(windows)]
    let (gate, mut renderer) = match install_start::launch() {
        install_start::Launch::Normal => (None, None),
        install_start::Launch::Prepare(gate, renderer) => (Some(gate), Some(renderer)),
        install_start::Launch::Exit => return Ok(()),
    };
    #[cfg(windows)]
    let preparing = gate.is_some();
    #[cfg(not(windows))]
    let preparing = false;
    let handoff =
        std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--after-update"));
    let background = cfg!(windows) && std::env::args_os().skip(1).any(|a| a == "--background");
    let defer_vault = background && !handoff;
    #[cfg(windows)]
    let mut awaiting_open = defer_vault;
    #[cfg(windows)]
    let mut tray: Option<tray::Tray> = None;
    #[cfg(windows)]
    let mut relocking = false;
    #[cfg(windows)]
    {
        let first = std::env::args_os().nth(1);
        let quit = first.as_deref() == Some(std::ffi::OsStr::new("--quit"));
        if !handoff && !preparing && (first.is_none() || background || quit) {
            let found = tray::existing(background, quit);
            if found || quit {
                return Ok(());
            }
        }
    }
    let smoke = cfg!(debug_assertions) && std::env::args().nth(1).as_deref() == Some("--smoke");
    let events = EventLoopBuilder::<Message>::with_user_event().build();
    let icon = Icon::from_rgba(include_bytes!("../dist/icon.rgba").to_vec(), 64, 64)?;
    let window = WindowBuilder::new()
        .with_visible(!smoke && !preparing && !background)
        .with_background_color((241, 245, 249, 255))
        .with_title(concat!("spacelibre SSH   ·   ", env!("CARGO_PKG_VERSION")))
        .with_inner_size(LogicalSize::new(1280., 820.))
        .with_min_inner_size(LogicalSize::new(800., 540.))
        .with_window_icon(Some(icon))
        .build(&events)?;
    #[cfg(windows)]
    let mut panel = (!smoke && !preparing && !background)
        .then(|| launch_window::Panel::show(&window))
        .flatten();
    let root = if smoke {
        let d = std::env::temp_dir().join(format!("spacelibre-test-{}", std::process::id()));
        fs::create_dir_all(&d)?;
        d
    } else {
        vault::directory()?
    };
    let proxy = events.create_proxy();
    let sender = proxy.clone();
    let dir = root.clone();
    thread::spawn(move || {
        #[cfg(windows)]
        if let Some(gate) = gate {
            let start = gate.wait();
            if sender.send_event(Message::Installer(start)).is_err() || !start {
                return;
            }
        }
        // The original launcher must verify a cached release before opening any
        // user data. The UI stays responsive even while waiting for the old lock.
        #[cfg(windows)]
        updates::bootstrap(true);
        let lock = window_lock(&dir.join("window.lock"), handoff);
        let acquired = lock.is_ok();
        if sender.send_event(Message::Access(lock)).is_err() || !acquired {
            return;
        }
        if !defer_vault {
            let _ = sender.send_event(Message::Loaded(vault::load(&dir.join("vault.bin"))));
        }
    });
    let mut lock = None;
    let mut context = WebContext::new(Some(root.join("webview")));
    // The hidden renderer loads packaged assets only. Its startup IPC stays
    // pending until Run, cache verification and exclusive vault access.
    let mut preload = if preparing {
        create_webview(&window, &mut context, proxy.clone(), smoke).ok()
    } else {
        None
    };
    // Don't make setup wait for IPC from a failed WebView. Retry normally
    // after Run so that cancellation never produces an error dialog.
    #[cfg(windows)]
    if preload.is_none()
        && let Some(signal) = renderer.take()
    {
        signal.ready();
    }
    let mut web: Option<wry::WebView> = None;
    let mut app = None;
    let mut pending = None;
    let mut ready = false;
    let mut deadline = None;
    events.run(move |event, _, flow| {
        let _keep_alive = &lock;
        *flow = if let Some(limit) = deadline {
            if std::time::Instant::now() >= limit {
                // A broken renderer must not leave a permanent loading panel.
                deadline = None;
                show_error(anyhow::anyhow!("{} · WebView", tr("Failed")));
                *flow = ControlFlow::Exit;
                return;
            }
            ControlFlow::WaitUntil(limit)
        } else {
            ControlFlow::Wait
        };
        #[cfg(windows)]
        let quitting = matches!(event, Event::UserEvent(Message::Tray(tray::Action::Quit)));
        #[cfg(not(windows))]
        let quitting = false;
        if quitting && app.is_none() {
            *flow = ControlFlow::Exit;
            return;
        }
        // A preloaded WebView must not receive data before vault access. Until
        // both are ready no requests except the initial handshake are accepted.
        match event {
            #[cfg(windows)]
            Event::UserEvent(Message::Installer(start)) => {
                renderer = None;
                if start {
                    window.set_visible(true);
                    panel = launch_window::Panel::show(&window);
                    window.set_focus();
                } else {
                    *flow = ControlFlow::Exit;
                }
                return;
            }
            #[cfg(windows)]
            Event::UserEvent(Message::Tray(action)) if !quitting => {
                let Some(tray) = tray.as_mut() else { return };
                match action {
                    tray::Action::Open => {
                        tray.show(&window);
                        if awaiting_open {
                            awaiting_open = false;
                            panel = launch_window::Panel::show(&window);
                            let path = root.join("vault.bin");
                            let sender = proxy.clone();
                            thread::spawn(move || {
                                let _ = sender.send_event(Message::Loaded(vault::load(&path)));
                            });
                        } else if ready
                            && !relocking
                            && let Some(view) = &web
                        {
                            let _ = view.focus();
                        }
                    }
                    tray::Action::Menu => match tray.menu() {
                        Ok(Some(action)) => {
                            let _ = proxy.send_event(Message::Tray(action));
                        }
                        Ok(None) => {}
                        Err(e) => show_error(e),
                    },
                    tray::Action::RestoreIcon => tray.restore_icon(),
                    tray::Action::Quit => unreachable!(),
                }
                return;
            }
            Event::UserEvent(Message::Access(result)) => {
                #[cfg(windows)]
                if result.is_err() && !handoff && tray::existing(background, false) {
                    *flow = ControlFlow::Exit;
                    return;
                }
                let opened = result.and_then(|file| {
                    lock = Some(file);
                    #[cfg(windows)]
                    if !smoke && std::env::var_os("SPACELIBRE_EXIT_ON_CLOSE").is_none() {
                        tray = tray::Tray::attach(window.hwnd(), &root, &proxy, background);
                        ensure!(!background || tray.is_some(), tr("Failed"));
                    }
                    preload.take().map(Ok).unwrap_or_else(|| {
                        create_webview(&window, &mut context, proxy.clone(), smoke)
                    })
                });
                match opened {
                    Ok(view) => web = Some(view),
                    Err(e) => {
                        show_error(e);
                        *flow = ControlFlow::Exit;
                    }
                }
                return;
            }
            Event::UserEvent(Message::Loaded(result)) => {
                let saved = match result {
                    Ok(saved) => saved,
                    Err(e) => {
                        show_error(e);
                        *flow = ControlFlow::Exit;
                        return;
                    }
                };
                let mut opened = App {
                    language: saved["language"].as_str().unwrap_or("auto").to_owned(),
                    gate: hello::Gate::startup(saved["hello"] == true),
                    #[cfg(windows)]
                    hwnd: window.hwnd(),
                    proxy: proxy.clone(),
                    initial: (saved["hello"] != true).then_some(saved),
                    path: root.join("vault.bin"),
                    sessions: HashMap::new(),
                    credits: HashMap::new(),
                    saving: false,
                    unsaved: false,
                    queued: Default::default(),
                    files: HashMap::new(),
                };

                if let Some(request) = pending.take() {
                    opened.handle(request);
                }
                app = Some(opened);
                deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(30));
                return;
            }
            Event::UserEvent(Message::Request(r)) if app.is_none() => {
                if r.op == "startup" && pending.is_none() {
                    #[cfg(windows)]
                    if let Some(renderer) = &renderer {
                        renderer.ready();
                    }
                    #[cfg(windows)]
                    if awaiting_open && let Some(tray) = tray.as_mut() {
                        tray.prepared();
                    }
                    pending = Some(r);
                } else {
                    reply(&proxy, r.rid, Err(anyhow::anyhow!(tr("App locked"))));
                }
                return;
            }
            #[cfg(windows)]
            Event::WindowEvent {
                event: WindowEvent::Resized(size),
                ..
            } if panel.is_some() => {
                if let Some(panel) = &panel {
                    panel.resize(size.width, size.height);
                }
                return;
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } if app.is_none() => {
                *flow = ControlFlow::Exit;
                return;
            }
            _ => {}
        }
        let (Some(app), Some(web)) = (&mut app, &web) else {
            return;
        };
        match event {
            #[cfg(windows)]
            Event::UserEvent(Message::Request(r)) if relocking && r.op == "ready" => {
                relocking = false;
                deadline = None;
                *flow = ControlFlow::Wait;
                if web.set_visible(true).is_err() {
                    *flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(Message::Request(r)) if r.op == "ready" => {
                if !ready {
                    ready = true;
                    deadline = None;
                    *flow = ControlFlow::Wait;
                    #[cfg(windows)]
                    {
                        if let Err(e) = web.set_visible(true) {
                            show_error(e.into());
                            *flow = ControlFlow::Exit;
                            return;
                        }
                        drop(panel.take());
                        if let Some(tray) = tray.as_mut() {
                            tray.prepared();
                        }
                        launcher::background();
                    }
                    // Keep the first interaction free of network and update I/O.
                    updates::background(std::time::Duration::from_secs(2));
                }
            }
            #[cfg(windows)]
            Event::UserEvent(Message::Verified(seq, unlock, result)) => {
                app.gate.complete(unlock, result.is_ok());
                reply(&app.proxy, seq, result.map(|_| Value::Null));
            }
            Event::UserEvent(Message::Request(r)) if smoke && r.op == "smoke" => {
                *flow = ControlFlow::ExitWithCode(r.payload.as_i64().unwrap_or(99) as i32)
            }
            Event::UserEvent(Message::Request(r)) if r.op == "restart" => {
                #[cfg(windows)]
                let hidden = tray.as_ref().is_some_and(|t| t.hidden);
                #[cfg(not(windows))]
                let hidden = false;
                if cfg!(debug_assertions)
                    || app.saving
                    || app.unsaved
                    || app.gate.locked
                    || app.gate.busy
                    || !app.sessions.is_empty()
                    || !app.files.is_empty()
                {
                    reply(&app.proxy, r.rid, Ok(json!(false)));
                } else if restart_desktop(r.payload.as_str().unwrap_or_default(), hidden).is_ok() {
                    *flow = ControlFlow::Exit;
                } else {
                    reply(
                        &app.proxy,
                        r.rid,
                        Err(anyhow::anyhow!(tr("Update failed. Try again later."))),
                    );
                }
            }
            Event::UserEvent(Message::Request(r)) => app.handle(r),
            Event::UserEvent(Message::Saved(rid, language, enabled, changed, result)) => {
                app.saving = false;
                app.unsaved = result.is_err();
                if result.is_ok() {
                    app.language = language;
                    if changed {
                        app.gate = hello::Gate::open(enabled);
                    }
                }
                reply(&app.proxy, rid, result.map(|_| Value::Null));
                app.save_next();
            }
            Event::UserEvent(Message::Chunk(id, seq, bytes)) => {
                if app.sessions.get(&id).is_some_and(|s| s.0 == seq) {
                    let value =
                        json!({"session":id,"desktopEpoch":seq,"chunk":STANDARD.encode(bytes)});
                    let _ = web.evaluate_script(&format!("window.receive({value})"));
                }
            }
            Event::UserEvent(Message::Reply(value)) => {
                let _ = web.evaluate_script(&format!("window.receive({value})"));
            }
            Event::UserEvent(Message::Exit(id, seq, status)) => {
                if app.sessions.get(&id).is_some_and(|(n, _)| *n == seq) {
                    app.sessions.remove(&id);
                    app.credits.remove(&id);
                    let _ = app.proxy.send_event(Message::Reply(
                        json!({"session":id,"desktopEpoch":seq,"ended":status}),
                    ));
                }
            }
            _ if quitting
                || matches!(
                    event,
                    Event::WindowEvent {
                        event: WindowEvent::CloseRequested,
                        ..
                    }
                ) =>
            {
                if app.saving || app.gate.busy {
                    return;
                }
                #[cfg(windows)]
                if !quitting
                    && ready
                    && !app.unsaved
                    && app.queued.is_empty()
                    && app.sessions.is_empty()
                    && app.files.is_empty()
                    && let Some(tray) = tray.as_mut()
                    && tray.can_hide()
                {
                    window.set_visible(false);
                    tray.hidden = true;
                    if app.gate.enabled() && !app.gate.locked {
                        // Mask the old document before reload. Only the locked
                        // startup handshake can make the WebView visible again.
                        if app.gate.lock().is_err()
                            || web.set_visible(false).is_err()
                            || web.reload().is_err()
                        {
                            *flow = ControlFlow::Exit;
                            return;
                        }
                        relocking = true;
                        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
                        deadline = Some(until);
                        *flow = ControlFlow::WaitUntil(until);
                    }
                    return;
                }
                if app.unsaved
                    && rfd::MessageDialog::new()
                        .set_title(tr("Save failed"))
                        .set_description(tr("Discard unsaved changes?"))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        != rfd::MessageDialogResult::Yes
                {
                    return;
                }
                if (!app.sessions.is_empty() || !app.files.is_empty())
                    && rfd::MessageDialog::new()
                        .set_title(tr("Quit spacelibre SSH"))
                        .set_description(tr("Close all terminals and forwarding connections?"))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        != rfd::MessageDialogResult::Yes
                {
                    return;
                }
                for (_, (_, tx)) in app.sessions.drain() {
                    let _ = tx.send(Action::Stop);
                }
                *flow = ControlFlow::Exit
            }
            _ => (),
        }
    })
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--proxy") {
        let result = spacelibre_termius::proxy::run(&std::env::args().skip(2).collect::<Vec<_>>());
        std::process::exit(i32::from(result.is_err()));
    }
    if std::env::var_os("SPACELIBRE_ASKPASS").is_some() {
        std::process::exit(askpass::prompt());
    }
    #[cfg(windows)]
    if activate::requested() {
        activate::run();
        return;
    }
    // Probes and gateway helpers must remain headless. Unix exec must happen
    // before the platform event loop starts.
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--update-probe")) {
        updates::bootstrap(true);
        return;
    }
    #[cfg(not(windows))]
    updates::bootstrap(true);
    if let Err(e) = desktop() {
        show_error(e);
    }
}
