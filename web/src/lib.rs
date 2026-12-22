//! Browser session routing and the wire format shared with the gateway.
use serde::{Deserialize, Serialize};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

pub const LIMIT: usize = 8;

pub const INSTALLERS: &[&str] = &[
    "windows-x64-setup.exe",
    "windows-x64.zip",
    "linux-amd64.deb",
    "macos-universal.pkg",
    "android-preview.apk",
    "ios-simulator-arm64.zip",
];

// Display only. The mirror authenticates the manifest before publication.
// Native clients independently verify its signature before trusting any data.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn download_catalog(payload: &str) -> Option<String> {
    if payload.len() > 32 * 1024 {
        return None;
    }
    let data: serde_json::Value = serde_json::from_str(payload).ok()?;
    let v = data["version"].as_str()?;
    let patch = v.strip_prefix("0.0.")?.parse::<u32>().ok()?;
    if patch == 0 || v != format!("0.0.{patch}") || data["schema"] != "spacelibre-ssh/1" {
        return None;
    }
    let mut files = Vec::new();
    for suffix in INSTALLERS {
        let meta = &data["downloads"][*suffix];
        let bytes = meta["bytes"].as_u64()?;
        let sha = meta["sha256"].as_str()?;
        if !(1..=128 * 1024 * 1024).contains(&bytes)
            || sha.len() != 64
            || !sha.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        files.push(serde_json::json!({"href":format!("/releases/v{v}/spacelibre-ssh-{v}-{suffix}"),"bytes":bytes,"sha":sha}));
    }
    Some(serde_json::json!({"version":v,"files":files,"unsigned":data["distribution"]!="windows-signed"}).to_string())
}
#[derive(Serialize, Deserialize, Clone, Debug, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub id: String,
    pub name: String,
    pub address: String,
    pub user: String,
    pub port: u16,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    pub account: String,
    pub targets: Vec<Target>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub session: String,
    pub epoch: u32,
    pub action: Action,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub enum Action {
    Start {
        target: String,
        cols: u16,
        rows: u16,
    },
    Input {
        text: String,
    },
    Resize {
        cols: u16,
        rows: u16,
    },
    Stop,
}
#[derive(Serialize, Deserialize)]
pub struct Output {
    pub session: String,
    pub epoch: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunk: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
}
pub fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}

use std::collections::HashMap;

// A reconnect can have the same terminal id. Epochs prevent late output or
// termination events from reaching a replacement terminal.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Client {
    access: Access,
    open: HashMap<String, u32>,
    seq: u32,
}
#[derive(Deserialize)]
struct Local {
    session: String,
    cols: Option<u16>,
    rows: Option<u16>,
    text: Option<String>,
    target: Option<String>,
}
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl Client {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(json: &str) -> Result<Client, String> {
        let access = serde_json::from_str(json).map_err(|_| "Invalid access")?;
        Ok(Self {
            access,
            open: HashMap::new(),
            seq: 0,
        })
    }
    // A live grant change must preserve open terminal epochs and routing.
    pub fn update_access(&mut self, json: &str) -> Result<(), String> {
        let next: Access = serde_json::from_str(json).map_err(|_| "Invalid access")?;
        let mut ids = std::collections::HashSet::new();
        if next.account != self.access.account
            || !next
                .targets
                .iter()
                .all(|t| identifier(&t.id) && ids.insert(&t.id))
        {
            return Err("Invalid access change".into());
        }
        self.access = next;
        Ok(())
    }

    pub fn request(&mut self, op: &str, payload: &str) -> Result<String, String> {
        let x: Local = serde_json::from_str(payload).map_err(|_| "Invalid payload")?;
        if !identifier(&x.session) {
            return Err("Invalid session".into());
        }
        let cols = x.cols.unwrap_or(80).clamp(2, 500);
        let rows = x.rows.unwrap_or(24).clamp(2, 300);
        let session = x.session;
        let (epoch, action) = if op == "start" {
            let target = x.target.ok_or("No target")?;
            if !self.access.targets.iter().any(|t| t.id == target)
                || self.open.len() >= LIMIT
                || self.open.contains_key(&session)
            {
                return Err("Target unavailable or session limit reached".into());
            }
            self.seq = self.seq.checked_add(1).ok_or("Reconnect")?;
            self.open.insert(session.clone(), self.seq);
            (self.seq, Action::Start { target, cols, rows })
        } else {
            let Some(&epoch) = self.open.get(&session) else {
                return Ok(String::new());
            };
            let action = match op {
                "input" => {
                    let text = x.text.ok_or("Missing input")?;
                    if text.len() > 65536 {
                        return Err("Input too long".into());
                    }
                    Action::Input { text }
                }
                "resize" => Action::Resize { cols, rows },
                "stop" => {
                    self.open.remove(&session);
                    Action::Stop
                }
                _ => return Err("Unsupported request".into()),
            };
            (epoch, action)
        };
        serde_json::to_string(&Frame {
            session,
            epoch,
            action,
        })
        .map_err(|e| e.to_string())
    }
    pub fn event(&mut self, text: &str) -> Option<String> {
        let event: Output = serde_json::from_str(text).ok()?;
        if self.open.get(&event.session) != Some(&event.epoch) {
            return None;
        }
        if event.ended.is_some() {
            self.open.remove(&event.session);
        }
        serde_json::to_string(&event).ok()
    }
}

#[test]
fn live_targets_preserve_epochs_and_reject_account_switches() {
    let a = serde_json::json!({"id":"a","name":"one","user":"u","address":"a.invalid","port":22});
    let b = serde_json::json!({"id":"b","name":"two","user":"u","address":"b.invalid","port":22});
    let view = |user: &str, targets: Vec<&serde_json::Value>| {
        serde_json::json!({"account":user,"targets":targets}).to_string()
    };
    let mut client = Client::new(&view("pc", vec![&a])).unwrap();
    let one = r#"{"session":"one","target":"a"}"#;
    let two = r#"{"session":"two","target":"b"}"#;
    client.request("start", one).unwrap();
    assert!(client.update_access(&view("other", vec![&b])).is_err());
    assert!(client.update_access(&view("pc", vec![&b, &b])).is_err());
    assert!(client.request("start", two).is_err());
    client.update_access(&view("pc", vec![&a, &b])).unwrap();
    let frame: Frame = serde_json::from_str(&client.request("start", two).unwrap()).unwrap();
    assert_eq!(frame.epoch, 2);
    client.update_access(&view("pc", vec![&b])).unwrap();
    assert!(
        client
            .event(r#"{"session":"one","epoch":1,"ended":"Revoked"}"#)
            .is_some()
    );
    assert!(client.request("start", one).is_err());
    assert!(
        client
            .event(r#"{"session":"two","epoch":2,"chunk":"YQ=="}"#)
            .is_some()
    );
}

#[test]
fn routes_only_current_authorized_sessions() {
    let mut c=Client::new(r#"{"account":"user","targets":[{"id":"a","name":"test","address":"localhost","user":"test","port":22}]}"#).unwrap();
    let p = r#"{"session":"1","target":"a"}"#;
    assert!(
        c.request("start", r#"{"session":"x","target":"b"}"#)
            .is_err()
    );
    c.request("start", p).unwrap();
    c.request("stop", p).unwrap();
    c.request("start", p).unwrap();
    assert!(
        c.event(r#"{"session":"1","epoch":1,"ended":"exit"}"#)
            .is_none()
    );
    assert!(
        c.event(r#"{"session":"1","epoch":2,"chunk":"SGk="}"#)
            .is_some()
    );
}
