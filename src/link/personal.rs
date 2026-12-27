//! Personal sign-in and password sync stay in Rust. Only the explicit show
//! action exposes the login code. Restored passwords return as local seals.
use super::{Device, Input, PERSONAL_AGE, Profile, now};
use crate::records::{Action, Capsule, Host, Os, Row};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::{
    aead, hmac,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use spacelibre_termius::{connection::Host as Connection, vault};
use std::{collections::BTreeMap, path::Path};

#[derive(Serialize, Deserialize)]
pub(super) struct Cloud {
    username: String,
    password: String,
    pub(super) upload: bool,
    stamps: BTreeMap<String, String>,
}

pub(super) fn fresh() -> Result<String> {
    Ok(B64.encode(random::<32>()?))
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| anyhow::anyhow!("random"))?;
    Ok(bytes)
}

fn local(host: &Host) -> Connection {
    Connection {
        address: host.address.clone(),
        port: host.port,
        user: host.user.clone(),
        ..Default::default()
    }
}

fn username(bearer: &str) -> Result<String> {
    let rest = bearer.strip_prefix("PC.").context("personal")?;
    Ok(match rest.split_once('.') {
        Some((id, _)) => id.to_owned(),
        None => B64.encode(Sha256::digest(bearer)),
    })
}

impl Cloud {
    pub(super) fn new(bearer: &str) -> Result<Self> {
        Ok(Self {
            username: username(bearer)?,
            password: B64.encode(random::<32>()?),
            upload: false,
            stamps: BTreeMap::new(),
        })
    }
    pub(super) fn login_code(&self) -> String {
        format!("sl1:{}.{}", self.username, self.password)
    }
    fn derive(&self, purpose: &str) -> Result<hmac::Tag> {
        let master = B64.decode(&self.password)?;
        ensure!(master.len() == 32 && B64.decode(&self.username)?.len() == 32);
        let key = hmac::Key::new(hmac::HMAC_SHA256, &master);
        Ok(hmac::sign(
            &key,
            format!("spacelibre/personal/v1/{purpose}/{}", self.username).as_bytes(),
        ))
    }
    pub(super) fn proof(&self) -> Result<String> {
        Ok(B64.encode(self.derive("login")?.as_ref()))
    }
    fn cipher(&self) -> Result<aead::LessSafeKey> {
        let key = aead::UnboundKey::new(&aead::AES_256_GCM, self.derive("vault")?.as_ref())
            .map_err(|_| anyhow::anyhow!("key"))?;
        Ok(aead::LessSafeKey::new(key))
    }
    fn seal(&self, host: &Host, secret: Option<String>) -> Result<Capsule> {
        let mut bytes = serde_json::to_vec(&secret)?;
        let nonce = random::<12>()?;
        self.cipher()?
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(serde_json::to_vec(host)?),
                &mut bytes,
            )
            .map_err(|_| anyhow::anyhow!("seal"))?;
        let sealed = B64.encode([nonce.as_slice(), bytes.as_slice()].concat());
        ensure!(sealed.len() <= 4096);
        Ok(Capsule {
            host: host.clone(),
            sealed,
        })
    }
    fn open(&self, item: &Capsule) -> Result<Option<String>> {
        ensure!(item.host.valid() && item.sealed.len() <= 4096);
        let mut bytes = B64.decode(&item.sealed)?;
        ensure!(bytes.len() >= 29);
        let (prefix, body) = bytes.split_at_mut(12);
        let nonce = aead::Nonce::assume_unique_for_key(prefix.try_into()?);
        let msg = self
            .cipher()?
            .open_in_place(
                nonce,
                aead::Aad::from(serde_json::to_vec(&item.host)?),
                body,
            )
            .map_err(|_| anyhow::anyhow!("Invalid personal record"))?;
        Ok(serde_json::from_slice(msg)?)
    }

    pub(super) fn push(
        &mut self,
        path: &Path,
        bearer: &str,
        profiles: &[Profile],
        explicit: bool,
        send: impl Fn(&str, &Action) -> Result<Vec<u8>>,
    ) -> Result<bool> {
        ensure!(username(bearer)? == self.username);
        let vault = vault::load(&path.with_file_name("vault.bin"))?;
        let saved = vault["hosts"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut stamps = BTreeMap::new();
        let mut entries: Vec<Capsule> = vec![];
        for p in profiles {
            ensure!(p.host.valid());
            let code = saved
                .iter()
                .find(|h| h["id"] == p.id && h["protocol"] == "ssh")
                .and_then(|h| h["credential"].as_str())
                .unwrap_or_default();
            // Fingerprint the OS-sealed value, never a low-entropy password.
            let stamp = B64.encode(Sha256::digest(serde_json::to_vec(&(&p.host, code))?));
            let unchanged = self.stamps.get(&p.id) == Some(&stamp);
            stamps.insert(p.id.clone(), stamp);
            if !explicit && unchanged {
                continue;
            }
            let secret = if code.is_empty() {
                None
            } else {
                let (address, port, user, password) = Connection::unseal(code)?;
                ensure!(address == p.host.address && port == p.host.port && user == p.host.user);
                Some(password)
            };
            if let Some(old) = entries.iter_mut().find(|e| e.host.same(&p.host)) {
                // A second alias without a password must not erase a saved one.
                let prior = self.open(old)?;
                ensure!(prior.is_none() || secret.is_none() || prior == secret);
                if secret.is_some() {
                    *old = self.seal(&p.host, secret)?
                }
            } else {
                entries.push(self.seal(&p.host, secret)?);
            }
        }
        if !explicit && entries.is_empty() {
            return Ok(false);
        }
        let ack: super::Snapshot = serde_json::from_slice(&send(
            bearer,
            &Action::Personal {
                proof: self.proof()?,
                enroll: explicit,
                entries,
            },
        )?)?;
        ensure!(ack.account == "PC");
        self.upload = true;
        self.stamps = stamps;
        Ok(true)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    account: String,
    session: String,
    rows: Vec<Row>,
    entries: Vec<Capsule>,
}

pub(super) fn login(
    path: &Path,
    input: &Input,
    os: Os,
    nonce: &str,
    send: impl Fn(&str, &Action) -> Result<Vec<u8>>,
) -> Result<Value> {
    let existing: Option<Device> = if path.try_exists()? {
        Some(serde_json::from_value(vault::load(path)?)?)
    } else {
        None
    };
    let refresh = input.recovery.is_empty();
    let mut bearer = format!("PC.{nonce}");
    let mut all = false;
    let mut selected = vec![];
    let cloud = if refresh {
        let current = existing.context("personal")?;
        if current.expires > now()? {
            bearer = current.bearer;
        }
        all = current.all;
        selected = current.selected;
        current.cloud.context("personal")?
    } else {
        if let Some(old) = existing {
            ensure!(
                old.bearer.starts_with("PC.")
                    && old.selected.is_empty()
                    && !old.all
                    && old.cloud.is_none()
            );
        }
        let (user, secret) = input
            .recovery
            .trim()
            .strip_prefix("sl1:")
            .and_then(|s| s.split_once('.'))
            .context("login")?;
        ensure!(user.len() == 43 && secret.len() == 43);
        Cloud {
            username: user.to_string(),
            password: secret.to_string(),
            upload: false,
            stamps: BTreeMap::new(),
        }
    };
    let username = cloud.username.clone();
    let reply: Reply = serde_json::from_slice(&send(
        &bearer,
        &Action::PersonalLogin {
            os,
            username: username.clone(),
            proof: cloud.proof()?,
        },
    )?)?;
    ensure!(
        reply.account == "PC"
            && (reply.session == format!("PC.{username}.{nonce}")
                || (refresh && reply.session == bearer && super::valid(&bearer)))
            && reply.entries.len() <= 100
            && reply.rows.iter().all(|r| r.host.valid())
    );
    let mut recovered = vec![];
    let mut seen: Vec<&Host> = vec![];
    for item in &reply.entries {
        let password = cloud.open(item)?;
        let host = &item.host;
        ensure!(!seen.iter().any(|other| other.same(host)));
        seen.push(host);
        if input.profiles.iter().any(|p| p.host.same(host)) {
            continue;
        }
        let credential = password.map(|s| local(host).seal(&s)).transpose()?;
        recovered.push(json!({"host":host,"credential":credential}));
    }
    let upload = cloud.upload;
    let device = Device {
        schema: 1,
        bearer: reply.session,
        expires: now()? + PERSONAL_AGE,
        all,
        selected,
        cloud: Some(cloud),
    };
    vault::save(path, &serde_json::to_value(&device)?)?;
    Ok(
        json!({"account":"PC","rows":reply.rows,"approved":device.selected,"all":all,"personal":true,"upload":upload,"recovered":recovered}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn host() -> Host {
        Host {
            name: "Dev".into(),
            user: "alice".into(),
            address: "host.invalid".into(),
            port: 2222,
        }
    }

    #[test]
    fn every_capsule_is_bound_to_its_login_and_endpoint() -> Result<()> {
        let bearer = format!("PC.{}", fresh()?);
        let a = Cloud::new(&bearer)?;
        let b = Cloud::new(&bearer)?;
        let sample = a.seal(&host(), Some("fixture password".into()))?;
        ensure!(a.open(&sample)?.as_deref() == Some("fixture password"));
        ensure!(a.seal(&host(), Some("fixture password".into()))?.sealed != sample.sealed);
        ensure!(b.open(&sample).is_err());
        let mut changed = sample.clone();
        changed.host.port = 22;
        ensure!(a.open(&changed).is_err());
        let mut changed = sample.clone();
        changed.host.user = "bob".into();
        ensure!(a.open(&changed).is_err());
        let mut changed = sample;
        let mut bytes = B64.decode(changed.sealed)?;
        bytes[12] ^= 1;
        changed.sealed = B64.encode(bytes);
        ensure!(a.open(&changed).is_err());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn opt_in_encrypts_saved_password_and_restores_without_uploading_locals() -> Result<()> {
        use std::cell::RefCell;
        let _guard = super::super::TEST_DEVICE.lock().unwrap();
        let dir = tempfile::tempdir()?;
        let origin = dir.path().join("device.bin");
        let dest = dir.path().join("new.bin");
        let h = host();
        let example = "fixture-long-pass-甲";
        let local_credential = local(&h).seal(example)?;
        vault::save(
            &dir.path().join("vault.bin"),
            &json!({"schema":1,"hosts":[{"protocol":"ssh","id":"h","credential":local_credential}]}),
        )?;
        let inbox = RefCell::new(Vec::<Capsule>::new());
        let user = RefCell::new(String::new());
        let proof = RefCell::new(String::new());
        let send = |bearer: &str, op: &Action| -> Result<Vec<u8>> {
            let wire = serde_json::to_string(op)?;
            ensure!(!wire.contains(example) && !wire.contains(&local_credential));
            let answer = match op {
                Action::Quick { .. } => {
                    *user.borrow_mut() = username(bearer)?;
                    json!({"account":"PC","expires":now()?+PERSONAL_AGE})
                }
                Action::Personal {
                    entries,
                    proof: check,
                    enroll,
                } => {
                    ensure!(*enroll && entries.len() == 1);
                    *inbox.borrow_mut() = entries.clone();
                    *proof.borrow_mut() = check.clone();
                    json!({"account":"PC","rows":[]})
                }
                Action::PersonalLogin {
                    username,
                    proof: check,
                    ..
                } => {
                    ensure!(*username == *user.borrow() && *check == *proof.borrow());
                    json!({"account":"PC","session":format!("PC.{username}.{}",&bearer[3..]),"entries":*inbox.borrow(),"rows":[]})
                }
                Action::Sync { hosts } => {
                    ensure!(hosts.iter().all(|x| x.host == h));
                    json!({"account":"PC","rows":[]})
                }
                Action::PersonalRemove { .. } => Value::Null,
                _ => anyhow::bail!("unexpected"),
            };
            Ok(serde_json::to_vec(&answer)?)
        };
        let call = |file: &Path, intent: &str, code: &str| {
            super::super::process(
                file,
                json!({"intent":intent,"recovery":code,"profiles":if file==origin{json!([{"id":"h","host":h}])}else{json!([{"id":"local","host":{"name":"Local","user":"dev","address":"local.invalid","port":22}}])},"selected":[],"history":[]}),
                None,
                send,
            )
        };
        ensure!(call(&origin, "resume", "")?.is_null() && inbox.borrow().is_empty());
        let result = call(&origin, "personal", "")?;
        let code = result["login"].as_str().unwrap();
        ensure!(code.len() == 91 && !code.contains(proof.borrow().as_str()));
        ensure!(call(&origin, "refresh", "")?["login"].is_null());
        ensure!(
            call(
                &dest,
                "personal_login",
                &format!("sl1:{}.{}", user.borrow(), fresh()?)
            )
            .is_err()
                && !dest.exists()
        );
        let restored = call(&dest, "personal_login", code)?;
        ensure!(restored["upload"] == false && !restored.to_string().contains(example));
        let item = &restored["recovered"][0];
        ensure!(item["host"] == json!(h));
        ensure!(Connection::unseal(item["credential"].as_str().unwrap())?.3 == example);
        ensure!(call(&dest, "resume", "")?["approved"] == json!([]));
        ensure!(call(&origin, "personal_remove", "")?["personal"] == false);
        Ok(())
    }
}
