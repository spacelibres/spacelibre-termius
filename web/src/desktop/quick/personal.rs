//! Opt-in personal password sync. The gateway only sees a derived login proof,
//! the ordinary host directory and authenticated ciphertext for each endpoint.
use super::{Peer, RETAIN, Workspace, accounts, add, device_id, key, matches, store, ticket};
use crate::{
    desktop::endpoint,
    records::{Capsule, Upload},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spacelibre_web::Target;
use std::{
    net::{IpAddr, UdpSocket},
    path::Path,
    time::Duration,
};

#[derive(Serialize, Deserialize)]
pub(super) struct Cloud {
    verifier: String,
    entries: Vec<Capsule>,
    public: Vec<String>,
}

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            a != 0
                && a < 224
                && !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_documentation()
                && !(a == 100 && (64..=127).contains(&b))
                && !(a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
                && !(a == 198 && matches!(b, 18 | 19))
                && v.octets() != [168, 63, 129, 16]
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            // Unicast allocations only. Exclude transition, protocol, documentation and special prefixes.
            (0x2000..=0x3fff).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
                && a & 0xfff0 != 0x3ff0
        }
    }
}

fn remote(ip: IpAddr) -> bool {
    // A local interface can itself have a globally routable address.
    public(ip)
        && UdpSocket::bind((ip, 0)).is_err_and(|e| e.kind() == std::io::ErrorKind::AddrNotAvailable)
}

fn domain(name: &str) -> bool {
    name.len() <= 253
        && name.contains('.')
        && name.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && name
            .rsplit('.')
            .next()
            .is_some_and(|s| s.bytes().any(|b| b.is_ascii_alphabetic()))
        && ![
            ".local",
            ".invalid",
            ".localhost",
            ".internal",
            ".test",
            ".home.arpa",
            ".onion",
        ]
        .iter()
        .any(|s| name.to_ascii_lowercase().ends_with(s))
}

// Cap public starts across browser tabs and distinct personal workspaces.
// Keep only a bounded minute of in-memory accounting; never log addresses.
pub(crate) async fn connect_ip(user: &str, address: &str, port: u16) -> Option<IpAddr> {
    use std::{collections::VecDeque, sync::Mutex, time::Instant};
    struct Start {
        time: Instant,
        user: String,
        ip: IpAddr,
    }
    static RECENT: Mutex<VecDeque<Start>> = Mutex::new(VecDeque::new());
    let ip = destination(address, port).await?;
    let mut recent = RECENT.lock().ok()?;
    while recent
        .front()
        .is_some_and(|r| r.time.elapsed() >= Duration::from_secs(60))
    {
        recent.pop_front();
    }
    if recent.len() >= 2048
        || recent.iter().filter(|r| r.user == user).count() >= 24
        || recent.iter().filter(|r| r.ip == ip).count() >= 32
    {
        return None;
    }
    recent.push_back(Start {
        time: Instant::now(),
        user: user.into(),
        ip,
    });
    Some(ip)
}

async fn destination(address: &str, port: u16) -> Option<IpAddr> {
    if let Ok(ip) = address.parse() {
        return remote(ip).then_some(ip);
    }
    if !domain(address) {
        return None;
    }
    let answers = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::lookup_host((format!("{address}."), port)),
    )
    .await
    .ok()?
    .ok()?;
    let mut best = None;
    for addr in answers {
        let ip = addr.ip();
        if !remote(ip) {
            return None;
        }
        if best.is_none() || ip.is_ipv4() {
            best = Some(ip)
        }
    }
    best
}

fn classify(entries: &[Capsule]) -> Vec<String> {
    let mut result = Vec::new();
    let mut names = Vec::new();
    for item in entries {
        let h = &item.host;
        if let Ok(ip) = h.address.parse() {
            if remote(ip) {
                result.push(crate::desktop::key(h))
            }
        } else if domain(&h.address) {
            names.push(h);
        }
    }
    // exchange runs in the gateway's bounded blocking pool. Never hold the
    // store lock while resolving names. Unresolved names stay review-only.
    if !names.is_empty()
        && let Ok(runtime) = tokio::runtime::Handle::try_current()
    {
        runtime.block_on(async {
            let mut work = tokio::task::JoinSet::new();
            let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
            for batch in names.chunks(8) {
                for h in batch {
                    let h = (*h).clone();
                    work.spawn(async move {
                        destination(&h.address, h.port)
                            .await
                            .map(|_| crate::desktop::key(&h))
                    });
                }
                while !work.is_empty() {
                    let Ok(out) = tokio::time::timeout_at(deadline, work.join_next()).await else {
                        return;
                    };
                    if let Some(Ok(Some(k))) = out {
                        result.push(k)
                    }
                }
            }
        });
    }
    result
}

impl Workspace {
    pub(super) fn personal_targets(&self, account: &mut accounts::Account) -> Result<()> {
        let Some(cloud) = &self.cloud else {
            return Ok(());
        };
        ensure!(self.owner.is_none());
        for item in &cloud.entries {
            let h = &item.host;
            let k = crate::desktop::key(h);
            if h.user.is_empty()
                || !cloud.public.contains(&k)
                || self.reviewed(h)
                || !self.guest.hosts.iter().any(|r| r.same(h))
                || account.targets.iter().any(|t| endpoint(t).same(h))
            {
                continue;
            }
            let t = Target {
                id: format!("personal-{k}"),
                name: h.name.clone(),
                address: h.address.clone(),
                user: h.user.clone(),
                port: h.port,
            };
            accounts::validate(&t)?;
            ensure!(!account.targets.iter().any(|r| r.id == t.id));
            account.targets.push(t);
        }
        Ok(())
    }
}

fn checked(dir: &Path, bearer: &str, proof: &str, enroll: bool) -> Result<Workspace> {
    ensure!(bearer.starts_with("PC.") && key(proof));
    let w = Workspace::load(dir, &device_id(bearer)?)?;
    ensure!(w.owner.is_none() && ticket(&w.devices, bearer));
    if let Some(cloud) = &w.cloud {
        ensure!(matches(&cloud.verifier, proof))
    } else {
        ensure!(enroll)
    }
    Ok(w)
}

fn validate(entries: &[Capsule]) -> Result<()> {
    ensure!(entries.len() <= 100);
    for (i, item) in entries.iter().enumerate() {
        ensure!(
            item.host.valid()
                && item.sealed.len() <= 4096
                && URL_SAFE_NO_PAD.decode(&item.sealed)?.len() >= 29
        );
        ensure!(!entries[..i].iter().any(|e| e.host.same(&item.host)));
    }
    Ok(())
}

pub(crate) fn update(
    dir: &Path,
    bearer: &str,
    proof: &str,
    enroll: bool,
    entries: Option<Vec<Capsule>>,
) -> Result<Value> {
    let approved = if let Some(list) = &entries {
        validate(list)?;
        {
            let _guard = store::lock(dir)?;
            checked(dir, bearer, proof, enroll)?;
        }
        classify(list)
    } else {
        vec![]
    };
    let _guard = store::lock(dir)?;
    let mut w = checked(dir, bearer, proof, enroll)?;
    let id = w.handle(dir)?;
    if let Some(list) = entries {
        let mut cloud = w.cloud.take().unwrap_or_else(|| Cloud {
            verifier: accounts::hash(proof),
            entries: vec![],
            public: vec![],
        });
        w.guest.merge(
            list.iter()
                .map(|e| Upload {
                    host: e.host.clone(),
                    requests: vec![],
                })
                .collect(),
        )?;
        for entry in list {
            let h = &entry.host;
            cloud.entries.retain(|e| !e.host.same(h));
            let k = crate::desktop::key(h);
            cloud.public.retain(|v| *v != k);
            if approved.contains(&k) {
                w.drop_pending(h);
                cloud.public.push(k);
            }
            cloud.entries.push(entry);
        }
        ensure!(cloud.entries.len() <= 100);
        w.cloud = Some(cloud);
        store::audit(dir, &id, "personal.sync", "")?;
    } else {
        w.cloud = None;
        store::audit(dir, &id, "personal.remove", "")?;
    }
    w.save(dir)?;
    Ok(json!({"account":"PC","rows":w.guest.rows(&w.approved(dir)?)}))
}

pub(crate) fn login(
    dir: &Path,
    bearer: &str,
    peer: Peer,
    username: &str,
    proof: &str,
) -> Result<Value> {
    let secret = bearer.strip_prefix("PC.").context("personal")?;
    ensure!(key(username) && key(proof));
    let _guard = store::lock(dir)?;
    let mut w = Workspace::load(dir, username)?;
    ensure!(w.owner.is_none());
    let cloud = w.cloud.as_ref().context("personal")?;
    ensure!(matches(&cloud.verifier, proof));
    let session = if ticket(&w.devices, bearer) && device_id(bearer)? == username {
        bearer.to_owned()
    } else {
        ensure!(key(secret));
        format!("PC.{username}.{secret}")
    };
    add(&mut w.devices, &session, RETAIN);
    w.peer = peer;
    w.save(dir)?;
    Ok(
        json!({"account":"PC","session":session,"entries":cloud.entries,"rows":w.guest.rows(&w.approved(dir)?)}),
    )
}

#[cfg(test)]
mod tests {
    use super::super::{Browser, browser, desktop, issue, shell};
    use super::*;
    use crate::records::Action;
    use crate::records::{Host, Os, quick_digest};
    #[test]
    fn special_and_private_destinations_never_get_public_routes() {
        for a in [
            "0.0.0.0",
            "127.0.0.1",
            "10.12.0.1",
            "100.100.100.200",
            "168.63.129.16",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.2.1",
            "192.0.2.30",
            "198.19.0.1",
            "198.51.100.7",
            "203.0.113.2",
            "239.0.0.5",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "fc00::1",
            "fe80::1",
            "2001:db8::2",
            "2002:7f00:1::",
            "64:ff9b::7f00:1",
            "3fff::1",
        ] {
            assert!(!public(a.parse().unwrap()), "{a}");
        }
        for name in [
            "localhost",
            "metadata.internal",
            "0177.0.0.1",
            "2130706433",
            "host.local",
            "a..b",
            "[::1]",
            "alias",
            "-h.example.org",
        ] {
            assert!(!domain(name), "{name}");
        }
        assert!(public("8.8.8.8".parse().unwrap()));
        assert!(public("2606:4700:4700::1111".parse().unwrap()));
        assert!(domain("node.example.org"));
    }
    #[test]
    fn personal_sync_is_explicit_scoped_and_revocable() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let peer = Peer {
            os: Os::Windows,
            ip: "192.0.2.1".parse()?,
        };
        let pc = format!("PC.{}", super::super::portal::random()?);
        let password = "0123456789abcdef";
        issue(dir, &pc, peer, quick_digest(password))?;
        let proof = super::super::portal::random()?;
        let username = device_id(&pc)?;
        let other = super::super::portal::random()?;
        let entry = |address: &str| Capsule {
            host: Host {
                name: "Example".into(),
                user: "dev".into(),
                address: address.into(),
                port: 2222,
            },
            sealed: URL_SAFE_NO_PAD.encode([7; 52]),
        };
        let open = entry("8.8.8.8");
        let private = entry("10.0.0.1");
        desktop(
            dir,
            &pc,
            Action::Sync {
                hosts: vec![Upload {
                    host: open.host.clone(),
                    requests: vec![],
                }],
            },
        )?;
        let first = browser(
            dir,
            "",
            Browser::Login {
                password: password.into(),
            },
        )?;
        let token = first["token"].as_str().unwrap();
        ensure!(shell::open(dir, token, None)?.1.targets.is_empty());
        browser(
            dir,
            token,
            Browser::HostRequest {
                host: open.host.clone(),
            },
        )?;
        ensure!(update(dir, &pc, &proof, false, Some(vec![open.clone()])).is_err());
        ensure!(
            update(
                dir,
                &pc,
                &proof,
                true,
                Some(vec![open.clone(), open.clone()])
            )
            .is_err()
        );
        update(
            dir,
            &pc,
            &proof,
            true,
            Some(vec![open.clone(), private.clone()]),
        )?;
        let browser_data = browser(dir, token, Browser::Records)?;
        ensure!(browser_data["reviews"] == json!([]));
        ensure!(
            !browser_data.to_string().contains(&open.sealed)
                && !browser_data.to_string().contains(&proof)
        );
        let (account, access, _) = shell::open(dir, token, None)?;
        ensure!(
            access.targets.len() == 1
                && access.targets[0].address == open.host.address
                && access.targets[0].id.starts_with("personal-")
        );
        ensure!(
            browser(
                dir,
                token,
                Browser::HostAllow {
                    host: private.host.clone()
                }
            )
            .is_err()
        );
        ensure!(update(dir, &pc, &other, true, Some(vec![])).is_err());
        ensure!(update(dir, "member.invalid", &proof, true, Some(vec![])).is_err());
        let fresh = format!("PC.{}", super::super::portal::random()?);
        ensure!(login(dir, &fresh, peer, &username, &other).is_err());
        let signed = login(dir, &fresh, peer, &username, &proof)?;
        ensure!(signed["entries"].as_array().unwrap().len() == 2);
        ensure!(signed["session"] != pc);
        ensure!(login(dir, &pc, peer, &username, &proof)?["session"] == pc);
        update(dir, &pc, &proof, false, None)?;
        ensure!(login(dir, &fresh, peer, &username, &proof).is_err());
        ensure!(shell::check(dir, token, &account, &access.targets, None).is_err());
        ensure!(shell::open(dir, token, None)?.1.targets.is_empty());
        Ok(())
    }
}
