mod accounts;
mod menu;
mod terminal;
use anyhow::{Result, bail, ensure};
use axum::{
    Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::get,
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
const USAGE: &str = "spacelibre-gateway <command> <private-directory> ...
  add-user DIR account    (prints a new access token once)
  rotate DIR account      (invalidates previous token)
  disable DIR account
  grant DIR account id label hostname port ssh-username
  revoke DIR account id
  serve DIR [port] [https://external-origin]";
#[derive(Clone)]
struct Service {
    dir: PathBuf,
    origin: String,
    capacity: Arc<Semaphore>,
    limits: Arc<Mutex<HashMap<String, Arc<Semaphore>>>>,
}
async fn resource(uri: Uri) -> Response {
    let Some((mime, body)) = asset(if uri.path() == "/" {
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
    ws.max_message_size(100_000)
        .max_frame_size(100_000)
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            let _ = session(socket, service).await;
        })
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    account: String,
    token: String,
}
async fn send(ws: &mut WebSocket, data: impl serde::Serialize) -> Result<()> {
    timeout(
        Duration::from_secs(12),
        ws.send(Message::Text(serde_json::to_string(&data)?.into())),
    )
    .await??;
    Ok(())
}
async fn session(mut ws: WebSocket, service: Service) -> Result<()> {
    let (account, hash) = {
        let Some(Ok(Message::Text(text))) = timeout(Duration::from_secs(8), ws.recv()).await?
        else {
            bail!("Login required")
        };
        let Login { account, token } = serde_json::from_str(&text)?;
        ensure!(token.len() == 43);
        (account, accounts::hash(&token))
    };
    let account_data = accounts::read(&service.dir, &account)?;
    ensure!(account_data.permits(&hash));
    let limit = service
        .limits
        .lock()
        .unwrap()
        .entry(account.clone())
        .or_insert_with(|| Arc::new(Semaphore::new(4)))
        .clone();
    let _slot = limit.try_acquire_owned()?;
    let targets = serde_json::to_vec(&account_data.targets)?;
    let access = Access {
        account: account.clone(),
        targets: account_data.targets,
    };
    send(&mut ws, &access).await?;
    let (tx, mut output) = mpsc::channel(48);
    let mut pool = terminal::Pool::new(service.dir.clone(), access, tx);
    let mut check = tokio::time::interval(Duration::from_secs(3));
    let start = Instant::now();
    let mut last = start;
    loop {
        tokio::select! {
            _=check.tick()=>{
                let fresh=accounts::read(&service.dir,&account)?;
                ensure!(fresh.permits(&hash)&&serde_json::to_vec(&fresh.targets)?==targets);
                ensure!(start.elapsed().as_secs()<8*3600 && last.elapsed().as_secs()<1800);
            }
            message=ws.recv()=>match message{
                Some(Ok(Message::Text(raw)))=>{
                    let msg:Frame=serde_json::from_str(&raw)?;
                    last=Instant::now();
                    pool.command(msg)?;
                },
                Some(Ok(Message::Ping(_)|Message::Pong(_)))=>{},
                _=>break
            },
            Some(event)=output.recv()=>if pool.current(&event){send(&mut ws,&event).await?;}
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() {
        args = menu::run()?;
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
    if op != "serve" {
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
        dir,
        origin: origin.clone(),
        capacity: Arc::new(Semaphore::new(64)),
        limits: Default::default(),
    };
    let app = Router::new()
        .route("/session", get(upgrade))
        .fallback(get(resource))
        .with_state(service);
    println!(
        "spacelibre SSH Web {} · {origin}",
        env!("CARGO_PKG_VERSION")
    );
    axum::serve(listener, app).await?;
    Ok(())
}
