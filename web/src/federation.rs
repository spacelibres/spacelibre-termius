//! Direct SP-initiated SAML. Metadata is provisioned out of band by the local admin.
use crate::{Service, store};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::{Form, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use saml_rs::{
    AcsEndpoint, CertificatePem, Credentials, EndpointUrl, EntityId, FormField, IdpDescriptor,
    InMemoryReplayCache, MetadataTrustPolicy, PendingAuthnRequest, PrivateKeyPem, RelayState,
    ServiceProvider, SsoResponseBinding,
};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    issuer: String,
    domains: Vec<String>,
}
struct Request {
    expiry: u64,
    pending: PendingAuthnRequest,
}
pub struct Broker {
    sp: ServiceProvider,
    idp: IdpDescriptor,
    acs: EndpointUrl,
    domains: Vec<String>,
    pending: HashMap<String, Request>,
    tickets: HashMap<String, (u64, String, u64)>,
    replay: InMemoryReplayCache,
}
pub type Federation = Option<Arc<Mutex<Broker>>>;
fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
pub fn setup(dir: &Path, origin: &str) -> Result<Federation> {
    if !dir.join("saml.json").try_exists()? {
        return Ok(None);
    }
    ensure!(
        origin.starts_with("https://"),
        "SAML requires a public HTTPS origin"
    );
    ensure!(
        !dir.join("sso.json").try_exists()?,
        "Select either native SAML or the trusted proxy"
    );
    let cfg: Config = serde_json::from_slice(&fs::read(dir.join("saml.json"))?)?;
    ensure!(
        !cfg.domains.is_empty()
            && cfg.domains.iter().all(|d| !d.is_empty()
                && d.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')))
    );
    let acs = EndpointUrl::try_new(format!("{origin}/saml/acs"))?;
    let mut builder = ServiceProvider::builder(format!("{origin}/saml/metadata"))
        .acs_endpoint(AcsEndpoint::new(SsoResponseBinding::Post, acs.clone()));
    if dir.join("sp.crt").try_exists()? || dir.join("sp.key").try_exists()? {
        builder = builder.credentials(Credentials::signing(
            CertificatePem::new(fs::read_to_string(dir.join("sp.crt"))?),
            PrivateKeyPem::new(fs::read_to_string(dir.join("sp.key"))?),
        ));
    }
    let sp = builder.build()?;
    // Trust only the administrator's local XML. No URLs or keys from assertions are used as metadata.
    let idp = IdpDescriptor::from_metadata_xml(
        EntityId::try_new(cfg.issuer)?,
        &fs::read_to_string(dir.join("idp.xml"))?,
        MetadataTrustPolicy::Unverified,
    )?;
    Ok(Some(Arc::new(Mutex::new(Broker {
        sp,
        idp,
        acs,
        domains: cfg.domains,
        pending: Default::default(),
        tickets: Default::default(),
        replay: InMemoryReplayCache::new(),
    }))))
}
impl Broker {
    fn prune(&mut self) {
        let now = store::now();
        self.pending.retain(|_, v| v.expiry > now);
        self.tickets.retain(|_, (ttl, _, _)| *ttl > now);
    }
    fn start(&mut self) -> Result<(String, String)> {
        self.prune();
        ensure!(self.pending.len() < 512);
        let handle = random()?;
        let started = self
            .sp
            .identity_provider(&self.idp)
            .login()
            .require_https()
            .relay_state(RelayState::try_new(random()?)?)
            .redirect()?;
        let url = started.outbound.redirect_url()?.to_owned();
        ensure!(url.starts_with("https://"));
        self.pending.insert(
            handle.clone(),
            Request {
                expiry: store::now() + 300,
                pending: started.pending,
            },
        );
        Ok((url, handle))
    }
    fn complete(&mut self, handle: &str, fields: Vec<FormField>) -> Result<String> {
        self.prune();
        let request = self.pending.remove(handle).context("Login expired")?;
        let session = self
            .sp
            .identity_provider(&self.idp)
            .finish_login(&request.pending)
            .recipient_endpoint(self.acs.clone())
            .post(fields, &mut self.replay)?;
        let email = session
            .name_id_value()
            .context("Email NameID required")?
            .to_ascii_lowercase();
        let (local, domain) = email.split_once('@').context("Email NameID required")?;
        ensure!(
            !local.is_empty()
                && !email.chars().any(|c| c.is_control() || c.is_whitespace())
                && self.domains.iter().any(|d| domain.eq_ignore_ascii_case(d))
        );
        ensure!(self.tickets.len() < 512);
        let grant = random()?;
        let deadline = session
            .session_not_on_or_after()
            .map(|time| {
                time.duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
            })
            .unwrap_or(u64::MAX);
        ensure!(deadline > store::now());
        self.tickets.insert(
            grant.clone(),
            ((store::now() + 120).min(deadline), email, deadline),
        );
        Ok(grant)
    }
}
fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut keys = headers
        .get_all("cookie")
        .iter()
        .filter_map(|val| val.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|s| s.trim().split_once('='))
        .filter(|(k, _)| *k == name);
    let first = keys.next()?.1;
    (keys.next().is_none() && first.len() == 43).then_some(first)
}
const FLOW: &str = "__Host-sl-flow";
const GRANT: &str = "__Host-sl-grant";
pub fn consume(s: &Service, h: &HeaderMap) -> Option<(String, u64)> {
    let key = cookie(h, GRANT)?;
    let mut broker = s.saml.as_ref()?.lock().ok()?;
    broker.prune();
    broker
        .tickets
        .remove(key)
        .map(|(_, email, deadline)| (email, deadline))
}
pub async fn status(State(s): State<Service>, h: HeaderMap) -> Response {
    let ready = s.saml.as_ref().is_some_and(|b| {
        cookie(&h, GRANT).is_some_and(|key| {
            b.lock().is_ok_and(|b| {
                b.tickets
                    .get(key)
                    .is_some_and(|(ttl, _, _)| *ttl > store::now())
            })
        })
    });
    (
        [("cache-control", "no-store")],
        Json(serde_json::json!({"enabled":s.saml.is_some(),"ready":ready})),
    )
        .into_response()
}
pub async fn metadata(State(s): State<Service>) -> Response {
    let Some(b) = s.saml else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(b) = b.lock() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    (
        [
            ("content-type", "application/samlmetadata+xml"),
            ("cache-control", "no-store"),
        ],
        b.sp.metadata_xml().to_owned(),
    )
        .into_response()
}
fn redirect(url: &str, cookie: String) -> Response {
    (
        StatusCode::SEE_OTHER,
        [
            ("location", url),
            ("cache-control", "no-store"),
            ("referrer-policy", "no-referrer"),
            ("set-cookie", &cookie),
        ],
    )
        .into_response()
}
pub async fn login(State(s): State<Service>) -> Response {
    let Some(b) = s.saml else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some((url, handle)) = b.lock().ok().and_then(|mut b| b.start().ok()) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    redirect(
        &url,
        format!("{FLOW}={handle}; Path=/; Max-Age=300; SameSite=None; HttpOnly; Secure"),
    )
}
pub async fn acs(
    State(s): State<Service>,
    headers: HeaderMap,
    Form(form): Form<Vec<(String, String)>>,
) -> Response {
    let Some(b) = s.saml else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(handle) = cookie(&headers, FLOW).map(String::from) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if form.len() > 8 {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let fields = form
        .into_iter()
        .map(|(k, v)| FormField::new(k, v))
        .collect();
    let result =
        tokio::task::spawn_blocking(move || b.lock().ok()?.complete(&handle, fields).ok()).await;
    let Ok(Some(key)) = result else {
        let _ = store::audit(&s.dir, "@saml", "saml.denied", "");
        return StatusCode::FORBIDDEN.into_response();
    };
    let mut r = redirect(
        "/",
        format!("{GRANT}={key}; Path=/; Max-Age=120; SameSite=Strict; HttpOnly; Secure"),
    );
    r.headers_mut().append(
        "set-cookie",
        "__Host-sl-flow=; Path=/; Max-Age=0; SameSite=None; Secure; HttpOnly"
            .parse()
            .unwrap(),
    );
    r
}

#[test]
fn signed_login() -> Result<()> {
    use saml_rs::{IdentityProvider, NameId, SpDescriptor, SsoAssertion};
    use std::time::{Duration, SystemTime};
    let dir = tempfile::tempdir()?;
    let path = dir.path();
    let ssl = Path::new("C:/Program Files/Git/usr/bin/openssl.exe");
    let openssl = if cfg!(windows) && ssl.is_file() {
        ssl
    } else {
        Path::new("openssl")
    };
    let keygen = std::process::Command::new(openssl)
        .current_dir(path)
        .args([
            "req",
            "-new",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-subj",
            "/CN=idp.example.org",
            "-keyout",
            "idp.key",
            "-out",
            "idp.crt",
        ])
        .output()?;
    ensure!(keygen.status.success(), "OpenSSL fixture failed");
    let issuer = "https://idp.example.org/metadata";
    let idp = IdentityProvider::builder(issuer)
        .sso_redirect("https://idp.example.org/login")
        .credentials(Credentials::signing(
            CertificatePem::new(fs::read_to_string(path.join("idp.crt"))?),
            PrivateKeyPem::new(fs::read_to_string(path.join("idp.key"))?),
        ))
        .build()?;
    fs::write(path.join("idp.xml"), idp.metadata_xml())?;
    store::save(
        &path.join("saml.json"),
        &serde_json::json!({"issuer":issuer,"domains":["example.org"]}),
    )?;
    let handle = setup(path, "https://gateway.example.org")?.unwrap();
    let mut broker = handle.lock().unwrap();
    let sp = SpDescriptor::from_metadata_xml(
        EntityId::try_new("https://gateway.example.org/saml/metadata")?,
        broker.sp.metadata_xml(),
        MetadataTrustPolicy::Unverified,
    )?;
    let app = idp.service_provider(&sp);
    let response = |url: &str, name: &str| -> Result<Vec<FormField>> {
        let req = app.receive_login(Duration::from_secs(300)).redirect(
            url.split_once('?').unwrap().1,
            &mut InMemoryReplayCache::new(),
        )?;
        let assertion = SsoAssertion::new(NameId::email_address(name), SystemTime::now());
        let reply = app.respond_login(&req, assertion).post()?;
        Ok(reply.post_form()?.fields().to_vec())
    };
    let (url, key) = broker.start()?;
    let fields = response(&url, "me@example.org")?;
    let ticket = broker.complete(&key, fields.clone())?;
    assert_eq!(broker.tickets[&ticket].1, "me@example.org");
    assert!(broker.complete(&key, fields.clone()).is_err());
    let (url, key) = broker.start()?;
    assert!(
        broker
            .complete(&key, response(&url, "me@other.org")?)
            .is_err()
    );
    let (url, key) = broker.start()?;
    broker.pending.get_mut(&key).unwrap().expiry = 0;
    assert!(
        broker
            .complete(&key, response(&url, "me@example.org")?)
            .is_err()
    );
    let (_, key) = broker.start()?;
    assert!(broker.complete(&key, fields).is_err());
    Ok(())
}
