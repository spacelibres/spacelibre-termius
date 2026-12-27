//! Desktop pairing. Only Rust can read the scoped bearer from the protected device file.
mod handoff;
mod personal;
use crate::records::{Action, Host, Os, Peer, Request, Row, Upload};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{sync::Mutex, time::Duration};

#[derive(Clone, Deserialize, serde::Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Profile {
    id: String,
    host: Host,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    id: String,
    date: u64,
    #[serde(rename = "hostId")]
    host_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(default)]
    intent: String,
    #[serde(default)]
    recovery: String,
    profiles: Vec<Profile>,
    selected: Vec<Profile>,
    history: Vec<Launch>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    account: String,
    session: Option<String>,
    rows: Vec<Row>,
}

fn project(input: &Input) -> Result<Vec<Upload>> {
    let mut result = Vec::new();
    for profile in &input.selected {
        // Consent covers one exact profile, not future edits or an ID reused for another server.
        ensure!(input.profiles.contains(profile) && profile.host.valid());
        let requests = input
            .history
            .iter()
            .filter(|r| r.host_id == profile.id)
            .map(|r| Request {
                id: r.id.clone(),
                date: r.date,
            })
            .collect();
        result.push(Upload {
            host: profile.host.clone(),
            requests,
        });
    }
    Ok(result)
}

fn send(bearer: &str, action: &Action) -> Result<Vec<u8>> {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(15)))
        .build();
    let mut response = ureq::Agent::new_with_config(config)
        .post("https://termius.spacelibre.cn/api/v1/desktop")
        .header("Authorization", format!("Bearer {bearer}"))
        .header("Content-Type", "application/json")
        .send(serde_json::to_vec(action)?)?;
    ensure!(response.status().is_success());
    Ok(response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_vec()?)
}

fn valid(value: &str) -> bool {
    if let Some((id, secret)) = value.strip_prefix("PC.").and_then(|v| v.split_once('.')) {
        return [id, secret].iter().all(|s| {
            s.len() == 43
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
        });
    }
    value.split_once('.').is_some_and(|(name, code)| {
        (1..=64).contains(&name.len())
            && code.len() == 43
            && name
                .bytes()
                .chain(code.bytes())
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}

#[derive(serde::Serialize, Deserialize)]
struct Device {
    schema: u8,
    bearer: String,
    expires: u64,
    selected: Vec<Profile>,
    #[serde(default)]
    all: bool,
    #[serde(default)]
    cloud: Option<personal::Cloud>,
}

const PERSONAL_AGE: u64 = 180 * 86400;
const QUICK_URL: &str = "https://termius.spacelibre.cn/quick";

// The WebView never supplies a target or any part of the command line.
pub fn open_browser() -> Result<()> {
    open_url(QUICK_URL)
}

fn open_url(target: &str) -> Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let url: Vec<u16> = target.encode_utf16().chain([0]).collect();
        // Both strings are terminated and live until ShellExecuteW returns.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                windows_sys::w!("open"),
                url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        ensure!(result as isize > 32);
    }
    #[cfg(not(windows))]
    {
        let open = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "/usr/bin/xdg-open"
        };
        let mut child = std::process::Command::new(open).arg(target).spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    Ok(())
}

pub fn run(path: &std::path::Path, payload: Value) -> Result<Value> {
    let launch = (payload["intent"] == "quick")
        .then(handoff::Launch::bind)
        .and_then(Result::ok);
    let mut data = process(path, payload, launch.as_ref().map(|l| l.port), send)?;
    if let Some(password) = data["quick"].as_str() {
        let opened = if let Some(launch) = launch {
            launch.start(password, open_url).is_ok()
        } else {
            let _ = open_browser();
            false
        };
        data["opened"] = json!(opened);
    }
    Ok(data)
}

fn process(
    path: &std::path::Path,
    payload: Value,
    port: Option<u16>,
    send: impl Fn(&str, &Action) -> Result<Vec<u8>>,
) -> Result<Value> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ring::rand::{SecureRandom, SystemRandom};
    use spacelibre_termius::vault;
    static PROOF: Mutex<Option<String>> = Mutex::new(None);
    let mut pending = PROOF.try_lock().map_err(|_| anyhow::anyhow!("busy"))?;
    let mut input: Input = serde_json::from_value(payload)?;
    let mode = input.intent.as_str();
    if matches!(mode, "begin" | "quick" | "restore" | "personal_login") {
        let mut random = [0; 32];
        SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| anyhow::anyhow!("rng"))?;
        let proof = URL_SAFE_NO_PAD.encode(random);
        let os = match std::env::consts::OS {
            "windows" => Os::Windows,
            "macos" => Os::Mac,
            "linux" => Os::Linux,
            _ => anyhow::bail!("OS"),
        };
        if mode == "personal_login" {
            *pending = None;
            return personal::login(path, &input, os, &proof, send);
        }
        if mode == "restore" {
            if path.try_exists()? {
                let saved: Device = serde_json::from_value(vault::load(path)?)?;
                ensure!(
                    saved.bearer.starts_with("PC.")
                        && saved.selected.is_empty()
                        && !saved.all
                        && saved.cloud.is_none()
                );
            }
            // A new machine gets its own device key. Never send that machine's
            // local hosts until the user has approved a sync in this workspace.
            ensure!(input.recovery.len() == 87 && valid(&format!("PC.{}", input.recovery)));
            let id = input.recovery.split_once('.').context("code")?.0.to_owned();
            let reply = send(
                &format!("PC.{proof}"),
                &Action::Restore {
                    os,
                    code: input.recovery,
                },
            )?;
            let mut data: Snapshot = serde_json::from_slice(&reply)?;
            let bearer = data.session.take().context("device")?;
            ensure!(
                data.account == "PC"
                    && bearer == format!("PC.{id}.{proof}")
                    && data.rows.iter().all(|r| r.host.valid())
            );
            let device = Device {
                schema: 1,
                bearer,
                expires: now()? + PERSONAL_AGE,
                selected: vec![],
                all: false,
                cloud: None,
            };
            vault::save(path, &serde_json::to_value(device)?)?;
            *pending = None;
            return Ok(json!({"account":"PC","approved":[],"rows":data.rows,"all":false}));
        }
        if mode == "quick" {
            *pending = None;
            let mut saved: Option<Device> = if path.try_exists()? {
                Some(serde_json::from_value(vault::load(path)?)?)
            } else {
                None
            };
            let current = now()?;
            if saved.as_ref().is_some_and(|v| v.expires <= current) {
                ensure!(saved.as_ref().is_none_or(|s| s.cloud.is_none()));
                std::fs::remove_file(path)?;
                saved = None;
            }
            let mut device = if let Some(existing) = saved {
                existing
            } else {
                let mut secret = [0; 32];
                SystemRandom::new()
                    .fill(&mut secret)
                    .map_err(|_| anyhow::anyhow!("rng"))?;
                Device {
                    schema: 1,
                    bearer: format!("PC.{}", URL_SAFE_NO_PAD.encode(secret)),
                    expires: now()? + PERSONAL_AGE,
                    all: false,
                    cloud: None,
                    selected: vec![],
                }
            };
            ensure!(valid(&device.bearer));
            let password = crate::records::pairing_code(&proof);
            let action = Action::Quick {
                os,
                digest: crate::records::quick_digest(&password),
                port,
            };
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct QuickReply {
                peer: Peer,
                account: String,
                rows: Vec<Row>,
                expires: u64,
            }
            // An unavailable quick-login slot must not discard a working account pairing.
            let data: QuickReply = serde_json::from_slice(&send(&device.bearer, &action)?)?;
            ensure!(
                device.bearer.starts_with(&format!("{}.", data.account))
                    && data.rows.iter().all(|r| r.host.valid())
            );
            device.expires = if device.bearer.starts_with("PC.") {
                data.expires
            } else {
                device.expires.min(data.expires)
            };
            device.selected.retain(|p| input.profiles.contains(p));
            vault::save(path, &serde_json::to_value(&device)?)?;
            return Ok(
                json!({"account":data.account,"peer":data.peer,"quick":password,"all":device.all,"approved":device.selected,"rows":data.rows,"personal":device.cloud.is_some(),"upload":device.cloud.as_ref().is_some_and(|c| c.upload)}),
            );
        }
        let peer: Peer = serde_json::from_slice(&send(&proof, &Action::Begin { os })?)?;
        let code = crate::records::pairing_code(&proof);
        *pending = Some(proof);
        return Ok(json!({"code":code,"peer":peer}));
    }
    if mode == "cancel" {
        if let Some(proof) = pending.take() {
            send(&proof, &Action::Cancel)?;
        }
        return Ok(Value::Null);
    }
    let (data, device, write) = if mode == "poll" {
        let proof = pending.as_ref().context("expired")?;
        let reply = send(proof, &Action::Poll)?;
        if serde_json::from_slice::<Value>(&reply)?["pending"] == true {
            return Ok(json!({"code":crate::records::pairing_code(proof)}));
        }
        *pending = None;
        let mut data: Snapshot = serde_json::from_slice(&reply)?;
        let bearer = data.session.take().context("session")?;
        let device = Device {
            schema: 1,
            bearer,
            expires: now()? + 30 * 86400,
            all: false,
            cloud: None,
            selected: vec![],
        };
        (data, device, true)
    } else {
        ensure!(matches!(
            mode,
            "resume"
                | "select"
                | "all"
                | "refresh"
                | "stop"
                | "personal"
                | "personal_code"
                | "personal_remove"
        ));
        if !path.try_exists()? {
            if mode != "personal" {
                return Ok(Value::Null);
            }
            // Enrol a personal space only after the user clicked the consent action.
            let bearer = format!("PC.{}", personal::fresh()?);
            let os = match std::env::consts::OS {
                "windows" => Os::Windows,
                "macos" => Os::Mac,
                "linux" => Os::Linux,
                _ => anyhow::bail!("OS"),
            };
            let issued: Value = serde_json::from_slice(&send(
                &bearer,
                &Action::Quick {
                    os,
                    digest: personal::fresh()?,
                    port: None,
                },
            )?)?;
            ensure!(issued["account"] == "PC");
            let device = Device {
                schema: 1,
                bearer,
                expires: issued["expires"].as_u64().context("expiry")?,
                all: false,
                selected: vec![],
                cloud: None,
            };
            vault::save(path, &serde_json::to_value(device)?)?;
        }
        let mut device: Device = serde_json::from_value(vault::load(path)?)?;
        if mode == "personal_code" {
            return Ok(json!({"login":device.cloud.as_ref().context("personal")?.login_code()}));
        }
        if mode == "stop" || device.expires <= now()? {
            if mode != "stop" && device.cloud.is_some() {
                return Ok(
                    json!({"account":"PC","rows":[],"approved":[],"personal":true,"upload":false,"expired":true}),
                );
            }
            if mode == "stop" {
                let result = send(&device.bearer, &Action::Stop);
                if let Err(e) = result
                    && !matches!(
                        e.downcast_ref::<ureq::Error>(),
                        Some(ureq::Error::StatusCode(403))
                    )
                {
                    return Err(e);
                }
            }
            std::fs::remove_file(path)?;
            return Ok(Value::Null);
        }
        if mode == "personal_remove" {
            let cloud = device.cloud.as_ref().context("personal")?;
            send(
                &device.bearer,
                &Action::PersonalRemove {
                    proof: cloud.proof()?,
                },
            )?;
            device.cloud = None;
            device.all = false;
            device.selected.clear();
            vault::save(path, &serde_json::to_value(&device)?)?;
        }
        if matches!(mode, "all" | "select") {
            device.all = mode == "all";
            if let Some(cloud) = &mut device.cloud {
                cloud.upload = false;
            }
        }
        if mode == "personal" {
            ensure!(device.bearer.starts_with("PC.") && input.profiles.len() <= 100);
            if device.cloud.is_none() {
                device.cloud = Some(personal::Cloud::new(&device.bearer)?);
                // Persist the recovery key before the first network write.
                vault::save(path, &serde_json::to_value(&device)?)?;
            }
            device.all = true;
        }
        if device.all {
            input.selected = input.profiles.clone();
        } else if mode != "select" {
            input.selected = std::mem::take(&mut device.selected);
        }
        let previous = input.selected.len();
        input.selected.retain(|p| input.profiles.contains(p));
        let mut write = matches!(mode, "all" | "select" | "personal" | "personal_remove")
            || input.selected.len() != previous
            || (device.all && input.selected != device.selected);
        ensure!(input.selected.len() <= 100);
        let hosts = project(&input)?;
        ensure!(hosts.iter().map(|u| u.requests.len()).sum::<usize>() <= 300);
        for h in &hosts {
            ensure!(h.host.valid());
        }
        if let Some(cloud) = &mut device.cloud
            && (mode == "personal" || cloud.upload)
        {
            write |= cloud.push(
                path,
                &device.bearer,
                &input.selected,
                mode == "personal",
                &send,
            )?;
        }
        device.selected = input.selected;
        let reply = send(&device.bearer, &Action::Sync { hosts });
        if reply.as_ref().is_err_and(|e| {
            matches!(
                e.downcast_ref::<ureq::Error>(),
                Some(ureq::Error::StatusCode(403))
            )
        }) && device.cloud.is_none()
        {
            std::fs::remove_file(path)?;
        }
        (serde_json::from_slice(&reply?)?, device, write)
    };
    ensure!(valid(&device.bearer) && device.bearer.starts_with(&format!("{}.", data.account)));
    let mut rows = Vec::new();
    for row in data.rows {
        ensure!(row.host.valid());
        let matched = input
            .profiles
            .iter()
            .find(|p| p.host.same(&row.host))
            .map(|p| &p.id);
        rows.push(json!({"host":row.host,"grant":row.grant,"local":row.local,"visits":row.visits,"matched":matched}));
    }
    if write {
        vault::save(path, &serde_json::to_value(&device)?)?;
    }
    let login = if mode == "personal" {
        device.cloud.as_ref().map(personal::Cloud::login_code)
    } else {
        None
    };
    Ok(
        json!({"account":data.account,"rows":rows,"approved":device.selected,"all":device.all,"personal":device.cloud.is_some(),"upload":device.cloud.as_ref().is_some_and(|c|c.upload),"login":login}),
    )
}
#[test]
fn only_approved_ssh_fields_leave_this_device() {
    let mut input:Input=serde_json::from_value(json!({
        "profiles":[{"id":"p","host":{"name":"Dev","user":"me","port":22,"address":"dev.invalid"}}],
        "selected":[{"id":"p","host":{"name":"Dev","user":"me","port":22,"address":"dev.invalid"}}],
        "history":[{"hostId":"p","date":1000,"id":"one"},{"hostId":"private","date":2000,"id":"two"}]
    })).unwrap();
    assert_eq!(
        serde_json::to_value(project(&input).unwrap()).unwrap(),
        json!([
            {"host":{"name":"Dev","user":"me","port":22,"address":"dev.invalid"},"requests":[{"id":"one","date":1000}]}
        ])
    );
    input.profiles[0].host.address = "changed.invalid".into();
    assert!(project(&input).is_err());
    assert!(!valid("password"));
}

// These two tests drive the same process-wide pairing state as the single desktop window.
#[cfg(all(windows, test))]
static TEST_DEVICE: Mutex<()> = Mutex::new(());
#[cfg(windows)]
#[test]
fn recover_on_another_machine_without_uploading_its_local_profiles() -> Result<()> {
    let _guard = TEST_DEVICE.lock().unwrap();
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("device.bin");
    let id = "s".repeat(43);
    let key = format!("{id}.{}", "k".repeat(43));
    let profile = json!({"id":"unapproved","host":{"name":"Private","address":"hidden.invalid","user":"dev","port":22}});
    let data = process(
        &path,
        json!({"intent":"restore","profiles":[profile],"selected":[],"history":[],"recovery":key}),
        None,
        |bearer, action| {
            let Action::Restore { code, .. } = action else {
                anyhow::bail!("unexpected upload")
            };
            assert_eq!(code, &key);
            let secret = bearer.strip_prefix("PC.").unwrap();
            Ok(serde_json::to_vec(
                &json!({"account":"PC","rows":[],"session":format!("PC.{id}.{secret}")}),
            )?)
        },
    )?;
    assert_eq!(data["approved"], json!([]));
    assert!(!data.to_string().contains(&key));
    process(
        &path,
        json!({"intent":"resume","profiles":[profile],"selected":[],"history":[]}),
        None,
        |bearer, action| {
            assert!(bearer.starts_with(&format!("PC.{id}.")));
            assert!(matches!(action,Action::Sync{hosts} if hosts.is_empty()));
            Ok(serde_json::to_vec(&json!({"account":"PC","rows":[]}))?)
        },
    )?;
    Ok(())
}
#[cfg(windows)]
#[test]
fn resume_only_the_same_device_and_consent() -> Result<()> {
    let _guard = TEST_DEVICE.lock().unwrap();
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("device.bin");
    let token = format!("user.{}", "x".repeat(43));
    let code = std::cell::RefCell::new(String::new());
    let sizes = std::cell::RefCell::new(Vec::new());
    let transport = |bearer: &str, action: &Action| -> Result<Vec<u8>> {
        let reply = match action {
            Action::Begin { .. } => {
                assert_eq!(
                    serde_json::to_value(action)?,
                    json!({"op":"begin","os":"Windows"})
                );
                *code.borrow_mut() = crate::records::pairing_code(bearer);
                json!({"os":"Windows","ip":"192.0.2.5"})
            }
            Action::Poll => {
                assert_eq!(*code.borrow(), crate::records::pairing_code(bearer));
                json!({"session":token,"account":"user","rows":[]})
            }
            Action::Sync { hosts } => {
                assert_eq!(bearer, token);
                sizes.borrow_mut().push(hosts.len());
                json!({"account":"user","rows":[]})
            }
            Action::Stop => {
                assert_eq!(bearer, token);
                Value::Null
            }
            Action::Quick { os, digest, port } => {
                assert_eq!(*port, Some(49200));
                assert_eq!(bearer, token);
                *code.borrow_mut() = digest.clone();
                json!({"peer":{"os":os,"ip":"192.0.2.5"},"account":"user","rows":[],"expires":now()?+600})
            }
            _ => unreachable!(),
        };
        Ok(serde_json::to_vec(&reply)?)
    };
    let call = |intent: &str, address: &str| {
        let profiles =
            json!([{"id":"a","host":{"name":"Dev","user":"me","address":address,"port":22}}]);
        let selected = if intent == "select" {
            profiles.clone()
        } else {
            json!([])
        };
        process(
            &path,
            json!({"intent":intent,"profiles":profiles,"selected":selected,"history":[]}),
            Some(49200),
            transport,
        )
    };
    let host = "example.invalid";
    assert!(call("resume", host)?.is_null());
    assert_eq!(call("begin", host)?["code"], *code.borrow());
    assert!(!call("poll", host)?.to_string().contains(&token));
    call("select", host)?;
    let quick = call("quick", host)?;
    assert_eq!(quick["approved"].as_array().unwrap().len(), 1);
    assert_eq!(
        crate::records::quick_digest(quick["quick"].as_str().unwrap()),
        *code.borrow()
    );
    assert!(!quick.to_string().contains(&token));
    assert_eq!(QUICK_URL, "https://termius.spacelibre.cn/quick");
    assert!(!String::from_utf8_lossy(&std::fs::read(&path)?).contains(&token));
    call("resume", host)?;
    call("refresh", "changed.invalid")?;
    call("resume", host)?;
    assert_eq!(*sizes.borrow(), vec![1, 1, 0, 0]);
    assert_eq!(call("all", host)?["all"], true);
    assert_eq!(
        call("refresh", "new.invalid")?["approved"][0]["host"]["address"],
        "new.invalid"
    );
    assert_eq!(call("select", host)?["all"], false);
    call("stop", host)?;
    assert!(!path.exists());
    Ok(())
}
