mod accounts;
mod api;
mod assistant;
mod billing;
mod cloud;
mod deployment;
mod desktop;
#[path = "../../src/engine.rs"]
mod engine;
mod federation;
mod managed;
mod mcp;
mod menu;
mod mirror;
mod portal;
#[path = "../../src/records.rs"]
mod records;
mod remember;
mod services;
mod store;
mod support;
mod team;
mod terminal;
#[path = "../../updates/mod.rs"]
mod updates;
mod vanta;
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use spacelibre_web::{Access, Frame};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    sync::{Semaphore, mpsc},
    time::timeout,
};
include!(concat!(env!("OUT_DIR"), "/assets.rs"));
const USAGE: &str = "spacelibre-gateway [command] [arguments...]
  --help | --version | --ssh-info
  mcp-server [DIR account]
  mcp-list ABSOLUTE_PROGRAM [args...]
  mcp-call TOOL ABSOLUTE_PROGRAM [args...]
  --check-update | --update-status | --auto-update-on | --auto-update-off
  add-user DIR account    (prints a new access token once)
  rotate DIR account      (invalidates previous token)
  disable DIR account
  grant DIR account id label hostname port ssh-username
  revoke DIR account id
  managed-key DIR account id on|off
  portal-admin DIR account on|off
  team DIR account team-name read|write|remove
  totp-enable DIR account
  totp-disable DIR account
  sso-link DIR account verified-email
  sso-unlink DIR account
  audit DIR [account]
  audit-archive DIR days
  inventory DIR account
  --list | --host ssh_ID    (Ansible dynamic inventory via SPACELIBRE_API_URL)
  cloud-list DIR aws|azure|gcp|do [snapshot.json]
  cloud-plan|cloud-sync|cloud-watch DIR provider account ssh-user ID,ID [snapshot.json]
  do-list DIR
  do-grant DIR account droplet-id ssh-user
  aws-list DIR file
  aws-grant DIR file account instance-id ssh-user
  tickets DIR account
  ticket-reply DIR account number < response.txt
  ticket-close DIR account number
  ticket-reopen DIR account number
  ticket-assign DIR account number agent|-
  support-agent DIR account on|off
  support-queue DIR [page]
  support-alerts|support-notify|support-watch DIR
  vanta-tests|vanta-report|vanta-documents|vanta-summary DIR
  vanta-upload DIR document-id file|--summary
  vanta-submit DIR document-id
  ai DIR ollama-model < question.txt
  checkout DIR account
  billing-require DIR account
  billing-reset DIR account
  billing-portal DIR account
  billing-watch DIR account
  billing-sync DIR account sub_id
  billing-off DIR account
  serve DIR [port] [https://external-origin]
  serve-managed DIR [port] [https://external-origin]    (Linux systemd)
  release-hook    (Linux systemd, loopback port 18788)
  mirror-watch    (Linux systemd, verified public downloads)";
#[derive(Clone)]
struct Service {
    dir: PathBuf,
    origin: String,
    hub: team::Hub,
    saml: federation::Federation,
    capacity: Arc<Semaphore>,
    ai_slots: Arc<Semaphore>,
    limits: Arc<Mutex<HashMap<String, Arc<Semaphore>>>>,
}
async fn version() -> impl IntoResponse {
    ([("cache-control", "no-store")], env!("CARGO_PKG_VERSION"))
}
async fn resource(uri: Uri) -> Response {
    let Some((mime, body)) = asset(if matches!(uri.path(), "/" | "/downloads" | "/quick") {
        "/index.html"
    } else {
        uri.path()
    }) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ([
        ("content-type",mime),("x-content-type-options","nosniff"),("referrer-policy","no-referrer"),
        ("cache-control","no-store"),("cross-origin-resource-policy","same-origin"),
        ("content-security-policy","default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; manifest-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; object-src 'none'")
    ],body).into_response()
}
async fn upgrade(
    State(service): State<Service>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(service.origin.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(permit) = service.capacity.clone().try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let saved = remember::get(&service.origin, &headers, remember::LOGIN);
    let quick = remember::get(&service.origin, &headers, remember::QUICK);
    let identity = federation::consume(&service, &headers)
        .or_else(|| api::sso(&service, &headers).map(|mail| (mail, u64::MAX)));
    ws.max_message_size(100_000)
        .max_frame_size(100_000)
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            let _ = session(socket, service, identity, saved, quick).await;
        })
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    account: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    otp: String,
}
async fn send(ws: &mut WebSocket, data: impl serde::Serialize) -> Result<()> {
    timeout(
        Duration::from_secs(12),
        ws.send(Message::Text(serde_json::to_string(&data)?.into())),
    )
    .await??;
    Ok(())
}
// Keep disk IO and file locks off the async runtime. Backpressure applies to
// each connection, and a slow disk cannot spawn unbounded blocking workers.
async fn storage<T: Send + 'static>(op: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    static SLOTS: Semaphore = Semaphore::const_new(16);
    let permit = timeout(Duration::from_secs(10), SLOTS.acquire()).await??;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        op()
    })
    .await?
}
async fn session(
    mut ws: WebSocket,
    service: Service,
    identity: Option<(String, u64)>,
    saved: Option<String>,
    quick: Option<String>,
) -> Result<()> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let Some(Ok(Message::Text(text))) = timeout(Duration::from_secs(8), ws.recv()).await? else {
        bail!("Login required")
    };
    let first = serde_json::from_str::<serde_json::Value>(&text)?;
    let resume = first == serde_json::json!({"resume":true});
    let live_grants = first == serde_json::json!({"quick":true,"live":true});
    let sync = live_grants || first == serde_json::json!({"quick":true});
    let deadline = if resume || sync {
        u64::MAX
    } else {
        identity.as_ref().map_or(u64::MAX, |(_, t)| *t)
    };
    ensure!(deadline > store::now());
    let auth_service = service.clone();
    let ticket = saved.clone();
    let cookie = quick.clone();
    let (account, account_data, restricted) = storage(move || {
        if sync {
            return desktop::quick::shell::open(
                &auth_service.dir,
                &cookie.context("Quick sign-in required")?,
                ticket.as_deref(),
            );
        }
        if resume {
            let (user, data) = remember::redeem(
                &auth_service.dir,
                &ticket.context("Browser login required")?,
            )?;
            return Ok((user, data, None));
        }
        let credentials: Login = serde_json::from_str(&text)?;
        let user = api::login(
            &auth_service,
            &credentials,
            identity.as_ref().map(|(m, _)| m.as_str()),
        )?;
        Ok((credentials.account, user, None))
    })
    .await?;
    let fingerprint = account_data.fingerprint()?;
    let limited = restricted.is_some();
    let mut live = if live_grants && limited {
        Some(desktop::quick::shell::Live {
            dir: service.dir.clone(),
            bearer: quick.clone().context("Missing quick ticket")?,
            user: account.clone(),
            saved: saved.clone(),
            details: restricted.clone().context("Missing quick access")?,
        })
    } else {
        None
    };
    let quick = quick.filter(|_| limited);
    let saved = saved.filter(|_| resume || (sync && !limited));
    let _slot = {
        let mut limits = service.limits.lock().unwrap();
        limits.retain(|_, limit| Arc::strong_count(limit) > 1);
        limits
            .entry(account.clone())
            .or_insert_with(|| Arc::new(Semaphore::new(4)))
            .clone()
            .try_acquire_owned()?
    };
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = service.dir.clone();
    let user = account.clone();
    let assistant = storage(move || {
        if limited {
            store::audit(&dir, &user, "login.quick", &id.to_string())?;
            return Ok(None);
        }
        store::audit(&dir, &user, "login", &id.to_string())?;
        Ok(assistant::load(&dir, &user))
    })
    .await?;
    let access = Access {
        account: account.clone(),
        targets: account_data.targets.clone(),
    };
    send(
        &mut ws,
        serde_json::json!({"account":account,"quick":restricted,"targets":access.targets,"teams":account_data.teams,"agent":account_data.support_agent,"admin":account_data.portal_admin,"ai":assistant.as_ref().map(assistant::Config::public)}),
    )
    .await?;
    let (tx, mut output) = mpsc::channel(48);
    let (events, mut incoming) = mpsc::channel(64);
    let keys = account_data.managed_keys.clone();
    let mut peer = team::Peer {
        name: account.clone(),
        account: account_data,
        dir: service.dir.clone(),
        id,
        tx: events,
        hub: service.hub,
    };
    let expected = limited.then(|| Arc::new(access.targets.clone()));
    let mut pool = terminal::Pool::new(service.dir.clone(), access, tx, keys);
    let check_account = |start: Option<String>| {
        let dir = service.dir.clone();
        let user = account.clone();
        let fingerprint = fingerprint.clone();
        let ticket = saved.clone();
        let cookie = quick.clone();
        let expected = expected.clone();
        storage(move || {
            ensure!(deadline > store::now());
            if let Some(token) = cookie {
                return desktop::quick::shell::check(
                    &dir,
                    &token,
                    &user,
                    expected.as_deref().context("Missing grants")?,
                    start.as_deref(),
                );
            }
            let fresh = if let Some(t) = ticket {
                let (name, a) = remember::redeem(&dir, &t)?;
                ensure!(name == user);
                a
            } else {
                accounts::read(&dir, &user)?
            };
            ensure!(fresh.enabled() && fresh.fingerprint()? == fingerprint);
            if let Some(target) = start {
                if fresh.managed_keys.contains(&target) {
                    managed::validate(&dir, &user, &fresh, &target)?;
                    store::audit(&dir, &user, "terminal.managed", &target)?;
                } else {
                    store::audit(&dir, &user, "terminal.request", &target)?;
                }
                let _ = desktop::record(&dir, &user, &fresh, &target);
            }
            Ok(())
        })
    };
    let mut check = tokio::time::interval(Duration::from_secs(3));
    let start = Instant::now();
    let mut last = start;
    loop {
        tokio::select! {
            _=check.tick()=>{
                if let Some(sync)=&mut live {
                    sync.sync(&mut ws,&mut pool,None).await?;
                } else {
                    check_account(None).await?;
                }
                ensure!(start.elapsed().as_secs()<8*3600 && last.elapsed().as_secs()<1800);
            }
            message=ws.recv()=>match message{
                Some(Ok(Message::Text(raw)))=>{
                    if let Ok(msg)=serde_json::from_str::<Frame>(&raw){
                        last=Instant::now();
                        if let spacelibre_web::Action::Start{target,..}=&msg.action{
                           ensure!(spacelibre_web::identifier(target));
                           if let Some(sync)=&mut live {
                              if !sync.sync(&mut ws,&mut pool,Some(target)).await? {
                                  send(&mut ws,spacelibre_web::Output{session:msg.session,epoch:msg.epoch,chunk:None,ended:Some("Revoked".into())}).await?;
                                  continue;
                              }
                           }else{
                              check_account(Some(target.clone())).await?;
                           }
                        }
                        let stop=matches!(msg.action,spacelibre_web::Action::Stop);
                        if let Some(denied)=pool.command(msg).await?{send(&mut ws,denied).await?;}
                        if stop {peer.prune(&pool);}
                    }else{
                       ensure!(!limited);
                       let call:team::Call=serde_json::from_str(&raw)?;
                       check_account(None).await?;
                       if !matches!(call.request,team::Request::List|team::Request::Sync{..})
                          && !matches!(&call.request,team::Request::Portal{change} if matches!(change.action.as_str(),"records"|"host_inbox")){last=Instant::now();}
                       if let team::Request::Ai{prompt}=call.request{
                         if !assistant::submit(&peer,assistant.as_ref(),&service.ai_slots,call.rpc,prompt){
                            send(&mut ws,serde_json::json!({"rpc":call.rpc,"error":true})).await?;
                         }
                         continue
                       }
                       let (p,w,response)=storage(move||{
                            let response=peer.call(&pool,call.request);
                            Ok((peer,pool,response))
                       }).await?;
                       peer=p;
                       pool=w;
                       let result=match response{
                           Ok(data)=>serde_json::json!({"rpc":call.rpc,"data":data}),
                           Err(_)=>serde_json::json!({"rpc":call.rpc,"error":true}),
                       };
                       send(&mut ws,result).await?;
                    }
                },
                Some(Ok(Message::Ping(_)|Message::Pong(_)))=>{},
                _=>break
            },
            Some(event)=output.recv()=>if pool.current(&event){
                peer.forward(&event);
                if event.ended.is_some(){peer.prune(&pool);}
                send(&mut ws,&event).await?;
            },
            Some(event)=incoming.recv()=>send(&mut ws,event).await?,
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    if std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsString::from("mirror-watch")])
    {
        return mirror::watch();
    }
    // The credential reader must never load the gateway user's update cache.
    if std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsString::from("release-hook")])
    {
        return tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(deployment::receive());
    }
    updates::bootstrap(false);
    if let [action] = std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        let action = match action.as_str() {
            "--check-update" => Some("check"),
            "--update-status" => Some("status"),
            "--auto-update-on" => Some("on"),
            "--auto-update-off" => Some("off"),
            _ => None,
        };
        if let Some(op) = action {
            println!("{}", updates::request(op)?);
            return Ok(());
        }
    }
    run()
}

#[tokio::main]
async fn run() -> Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() {
        args = menu::run()?;
    }
    if matches!(args.first().map(String::as_str), Some("--list" | "--host")) {
        return services::ansible(&args);
    }
    if args == ["--ssh-info"] {
        println!("{}", engine::report()?);
        return Ok(());
    }
    if args[0].starts_with("mcp-") {
        return mcp::run(&args).await;
    }
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    if args == ["--version"] {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let [op, path, rest @ ..] = args.as_slice() else {
        bail!(USAGE)
    };
    let dir = PathBuf::from(path);
    if op == "add-user" && !dir.try_exists()? {
        let mut create = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            create.mode(0o700);
        }
        create.recursive(true).create(&dir)?;
    }
    let dir = dir.canonicalize()?;
    if op.starts_with("ticket") || (op.starts_with("support-") && op != "support-agent") {
        return support::admin(&dir, op, rest);
    }
    if op.starts_with("cloud-") {
        return cloud::run(&dir, op, rest);
    }
    if op.starts_with("vanta-") {
        return vanta::run(&dir, op, rest);
    }
    if op == "audit-archive" {
        let [days] = rest else { bail!(USAGE) };
        println!("{}", store::archive(&dir, days.parse()?)?);
        return Ok(());
    }
    if op == "audit" || op == "inventory" {
        return api::export(&dir, op, rest);
    }
    if matches!(
        op.as_str(),
        "do-list"
            | "do-grant"
            | "aws-list"
            | "aws-grant"
            | "ai"
            | "checkout"
            | "billing-sync"
            | "billing-portal"
            | "billing-watch"
    ) {
        return services::dispatch(&dir, op, rest);
    }
    let managed = op == "serve-managed";
    if managed {
        ensure!(
            cfg!(target_os = "linux") && !cfg!(debug_assertions),
            "Use a release build on Linux"
        );
    } else if op != "serve" {
        return accounts::change(&dir, op, rest);
    }
    ensure!(
        asset("/index.html").is_some(),
        "Build the WASM browser client first"
    );
    ensure!(rest.len() <= 2, USAGE);
    let port: u16 = rest.first().map(|x| x.parse()).transpose()?.unwrap_or(8787);
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let local = format!("http://{}", listener.local_addr()?);
    let origin = rest.get(1).cloned().unwrap_or_else(|| local.clone());
    let url: Uri = origin.parse()?;
    ensure!(
        origin == local
            || (url.scheme_str() == Some("https")
                && url
                    .authority()
                    .is_some_and(|s| origin == format!("https://{s}"))),
        "Use an exact HTTPS origin without a trailing slash"
    );
    let service = Service {
        saml: federation::setup(&dir, &origin)?,
        dir,
        origin: origin.clone(),
        hub: Default::default(),
        capacity: Arc::new(Semaphore::new(deployment::SESSIONS as usize)),
        ai_slots: Arc::new(Semaphore::new(4)),
        limits: Default::default(),
    };
    let sessions = service.capacity.clone();
    let app = Router::new()
        .route("/session", get(upgrade))
        .route("/api/v1/version", get(version))
        .route("/api/v1/register", post(portal::register))
        .route("/api/v1/session", post(remember::http))
        .route("/api/v1/quick", post(desktop::quick::http))
        .route("/api/v1/quick/launch", post(desktop::quick::launch))
        .route("/mcp", post(portal::http))
        .route("/api/v1/hosts", post(api::hosts))
        .route("/api/v1/inventory", post(api::inventory))
        .layer(axum::extract::DefaultBodyLimit::max(4096))
        .route(
            "/api/v1/desktop",
            post(desktop::http).layer(axum::extract::DefaultBodyLimit::max(512 * 1024)),
        )
        .route(
            "/api/v1/stripe/webhook",
            post(billing::webhook).layer(axum::extract::DefaultBodyLimit::max(512 * 1024)),
        )
        .route("/saml/status", get(federation::status))
        .route("/saml/login", get(federation::login))
        .route("/saml/metadata", get(federation::metadata))
        .route(
            "/saml/acs",
            post(federation::acs).layer(axum::extract::DefaultBodyLimit::max(512 * 1024)),
        )
        .fallback(get(resource))
        .with_state(service)
        .into_make_service_with_connect_info::<std::net::SocketAddr>();
    println!(
        "spacelibre SSH Web {} · {origin}",
        env!("CARGO_PKG_VERSION")
    );
    if managed {
        axum::serve(listener, app)
            .with_graceful_shutdown(deployment::wait_for_update(sessions))
            .await?;
    } else {
        updates::background(std::time::Duration::ZERO);
        axum::serve(listener, app).await?;
    }
    Ok(())
}
