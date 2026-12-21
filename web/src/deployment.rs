//! Only the loopback receiver reads the GitHub credential. The gateway reads
//! a monotonically increasing patch hint and independently verifies releases.
use crate::updates;
use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use hmac::{Hmac, Mac};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    sync::Semaphore,
    time::{sleep, timeout},
};

const REPOSITORY: &str = "spacelibres/spacelibre-termius";
pub(super) const RELEASE_DIR: &str = "/var/lib/slssh-release";
const LIMIT: usize = 1024 * 1024;
const VERSION: &str = env!("CARGO_PKG_VERSION");
type Hmac256 = Hmac<sha2_compat::Sha256>;

pub(super) fn patch(version: &str) -> Result<u32> {
    let digits = version.strip_prefix("0.0.").context("version")?;
    ensure!(
        (1..=9).contains(&digits.len())
            && !digits.starts_with('0')
            && digits.bytes().all(|b| b.is_ascii_digit())
    );
    Ok(digits.parse()?)
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next().context("missing header")?.to_str()?;
    ensure!(values.next().is_none());
    Ok(value)
}

fn verify(secret: &[u8], headers: &HeaderMap, raw: &[u8]) -> Result<Option<u32>> {
    ensure!(secret.len() >= 32 && (1..=LIMIT).contains(&raw.len()));
    let signature = header(headers, "x-hub-signature-256")?
        .strip_prefix("sha256=")
        .context("signature")?;
    ensure!(signature.len() == 64 && signature.is_ascii());
    let mut bytes = [0_u8; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&signature[2 * i..2 * i + 2], 16)?;
    }
    let mut mac = Hmac256::new_from_slice(secret)?;
    mac.update(raw);
    mac.verify_slice(&bytes)
        .map_err(|_| anyhow::anyhow!("invalid signature"))?;
    let body: Value = serde_json::from_slice(raw)?;
    ensure!(body["repository"]["full_name"] == REPOSITORY);
    let release = &body["release"];
    if header(headers, "x-github-event")? != "release"
        || body["action"] != "published"
        || release["draft"] != false
        || release["prerelease"] != false
    {
        return Ok(None);
    }
    let version = release["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .context("tag")?;
    Ok(Some(patch(version)?))
}

pub(super) fn published(dir: &Path) -> Result<u32> {
    match fs::read_to_string(dir.join("published")) {
        Ok(value) => Ok(value.trim().parse()?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(e.into()),
    }
}

fn record(dir: &Path, number: u32) -> Result<bool> {
    if number <= published(dir)? {
        return Ok(false);
    }
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    write!(file, "{number}")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o644))?;
    }
    file.as_file().sync_all()?;
    file.persist(dir.join("published"))?;
    Ok(true)
}

struct Receiver {
    secret: Vec<u8>,
    dir: Mutex<PathBuf>,
}

async fn handle(State(hook): State<Arc<Receiver>>, request: Request) -> StatusCode {
    let (parts, body) = request.into_parts();
    let Ok(Ok(raw)) = timeout(Duration::from_secs(6), to_bytes(body, LIMIT)).await else {
        return StatusCode::PAYLOAD_TOO_LARGE;
    };
    let number = match verify(&hook.secret, &parts.headers, &raw) {
        Ok(Some(number)) => number,
        Ok(None) => return StatusCode::ACCEPTED,
        Err(_) => return StatusCode::FORBIDDEN,
    };
    let result = tokio::task::spawn_blocking(move || {
        let dir = hook
            .dir
            .lock()
            .map_err(|_| anyhow::anyhow!("release lock"))?;
        record(&dir, number)
    })
    .await;
    match result {
        Ok(Ok(changed)) => {
            if changed {
                println!("Accepted signed GitHub release v0.0.{number}");
            }
            StatusCode::ACCEPTED
        }
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub async fn receive() -> Result<()> {
    ensure!(cfg!(target_os = "linux"), "Linux service only");
    let credentials =
        PathBuf::from(std::env::var_os("CREDENTIALS_DIRECTORY").context("systemd credentials")?);
    let secret = fs::read(credentials.join("hook"))?.trim_ascii().to_vec();
    ensure!(secret.len() >= 32, "Missing webhook secret");
    let receiver = Receiver {
        secret,
        dir: Mutex::new(RELEASE_DIR.into()),
    };
    let app = Router::new()
        .route("/hooks/github", post(handle))
        .with_state(Arc::new(receiver));
    let listener = TcpListener::bind(("127.0.0.1", 18788)).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

// A marker is never authority to activate code. Use the same pinned manifest,
// file digests and startup probe as a direct check and reverify the candidate.
fn candidate() -> Result<Option<u32>> {
    let dir = updates::root()?;
    if !updates::enabled(&dir) {
        return Ok(None);
    }
    let found = updates::candidate(&dir, VERSION, &updates::pin()?, updates::platform()?)?;
    found
        .map(|(_, release)| patch(&release.version))
        .transpose()
}

fn refresh() -> Result<Option<u32>> {
    if !updates::enabled(&updates::root()?) {
        return Ok(None);
    }
    updates::request("check")?;
    candidate()
}

pub const SESSIONS: u32 = 64;

fn idle(sessions: &Semaphore) -> bool {
    sessions.available_permits() == SESSIONS as usize
}

fn drain(sessions: &Semaphore) -> bool {
    // A WebSocket may arrive during the idle delay. Claim every permit in
    // one operation, then prevent upgrades during HTTP graceful shutdown.
    let Ok(_permits) = sessions.try_acquire_many(SESSIONS) else {
        return false;
    };
    sessions.close();
    true
}

pub async fn wait_for_update(sessions: Arc<Semaphore>) {
    let current = patch(VERSION).expect("package version");
    let mut seen = current;
    let mut next = Instant::now();
    let mut pending = None;
    loop {
        let announced = published(Path::new(RELEASE_DIR)).unwrap_or(0);
        if announced > seen || Instant::now() >= next {
            seen = seen.max(announced);
            let result = tokio::task::spawn_blocking(refresh).await;
            let delay = match result {
                Ok(Ok(target)) => {
                    pending = target;
                    if target.unwrap_or(current) < seen {
                        120
                    } else {
                        3600
                    }
                }
                _ => {
                    eprintln!("Gateway update check deferred");
                    120
                }
            };
            next = Instant::now() + Duration::from_secs(delay);
        }
        if let Some(version) = pending
            && idle(&sessions)
        {
            sleep(Duration::from_secs(4)).await;
            match tokio::task::spawn_blocking(candidate).await {
                Ok(Ok(Some(staged))) if staged == version => {
                    if drain(&sessions) {
                        println!("Activating verified gateway 0.0.{version}");
                        return;
                    }
                }
                _ => {
                    pending = None;
                    next = Instant::now() + Duration::from_secs(120);
                }
            }
        }
        sleep(Duration::from_secs(6)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use serde_json::json;

    const KEY: &[u8] = b"fixture only 1234567890123456789012";

    fn event() -> Value {
        json!({"action":"published","repository":{"full_name": REPOSITORY},
            "release":{"tag_name":"v0.0.44","draft":false,"prerelease":false}})
    }

    fn signed(body: &Value) -> (HeaderMap, Vec<u8>) {
        let raw = serde_json::to_vec(body).unwrap();
        let mut mac = Hmac256::new_from_slice(KEY).unwrap();
        mac.update(&raw);
        let signature = format!("sha256={}", updates::hex(&mac.finalize().into_bytes()));
        let mut headers = HeaderMap::new();
        headers.insert("x-hub-signature-256", signature.parse().unwrap());
        headers.insert("x-github-event", "release".parse().unwrap());
        (headers, raw)
    }

    #[test]
    fn signature_and_repository() {
        let (mut headers, raw) = signed(&event());
        assert_eq!(verify(KEY, &headers, &raw).unwrap(), Some(44));
        assert!(verify(KEY, &headers, b"changed").is_err());
        assert!(verify(b"", &headers, &raw).is_err());
        headers.insert("x-github-event", "ping".parse().unwrap());
        assert_eq!(verify(KEY, &headers, &raw).unwrap(), None);
        headers.append("x-hub-signature-256", "other".parse().unwrap());
        assert!(verify(KEY, &headers, &raw).is_err());
        let mut body = event();
        body["repository"]["full_name"] = json!("unrelated");
        let (headers, raw) = signed(&body);
        assert!(verify(KEY, &headers, &raw).is_err());
    }

    #[test]
    fn only_stable_publications() {
        for tag in [
            "v0.0.44?",
            "v0.0.44-rc",
            "0.0.42",
            "v0.0.04",
            "v0.0.0",
            "v0.0.1234567890",
        ] {
            let mut body = event();
            body["release"]["tag_name"] = json!(tag);
            let (headers, raw) = signed(&body);
            assert!(verify(KEY, &headers, &raw).is_err());
        }
        for (pointer, value) in [
            ("/release/draft", json!(true)),
            ("/release/prerelease", json!(true)),
            ("/action", json!("edited")),
        ] {
            let mut body = event();
            *body.pointer_mut(pointer).unwrap() = value;
            let (headers, raw) = signed(&body);
            assert_eq!(verify(KEY, &headers, &raw).unwrap(), None);
        }
    }

    #[tokio::test]
    async fn bounded_atomic_delivery_and_replay() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let hook = Arc::new(Receiver {
            secret: KEY.to_vec(),
            dir: Mutex::new(tmp.path().into()),
        });
        let (headers, raw) = signed(&event());
        for (bytes, expected) in [
            (vec![0; LIMIT + 1], StatusCode::PAYLOAD_TOO_LARGE),
            (vec![0], StatusCode::FORBIDDEN),
            (raw, StatusCode::ACCEPTED),
        ] {
            let mut req = Request::new(Body::from(bytes));
            *req.headers_mut() = headers.clone();
            assert_eq!(handle(State(hook.clone()), req).await, expected);
            assert_eq!(
                published(tmp.path())?,
                if expected == StatusCode::ACCEPTED {
                    44
                } else {
                    0
                }
            );
        }
        assert!(!record(tmp.path(), 44)?);
        assert!(!record(tmp.path(), 43)?);
        assert!(record(tmp.path(), 45)?);
        assert_eq!(published(tmp.path())?, 45);
        Ok(())
    }

    #[test]
    fn reconnect_during_idle_delay_prevents_restart() {
        let slots = Semaphore::new(SESSIONS as usize);
        assert!(idle(&slots));
        let ws = slots.try_acquire().unwrap();
        assert!(!idle(&slots));
        assert!(!drain(&slots));
        assert!(!slots.is_closed());
        drop(ws);
        assert!(drain(&slots));
        assert!(slots.try_acquire().is_err());
    }
}
