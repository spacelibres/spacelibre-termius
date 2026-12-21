//! Opt-in, per-account AI requests. Only the edited text is sent. No tools or command execution.
use crate::{services, store};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::Path, sync::Arc};
use tokio::sync::{Semaphore, mpsc::Sender};

#[derive(Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    provider: String,
    model: String,
    accounts: Vec<String>,
    daily_limit: u32,
    #[serde(default)]
    port: Option<u16>,
}
#[derive(Deserialize, Serialize, Default)]
struct Counter {
    day: u64,
    count: u32,
}

pub fn load(dir: &Path, name: &str) -> Option<Config> {
    let c: Config = serde_json::from_slice(&fs::read(dir.join("ai.json")).ok()?).ok()?;
    (c.accounts.iter().any(|u| u == name)
        && c.daily_limit > 0
        && c.daily_limit <= 10000
        && matches!(c.provider.as_str(), "ollama" | "openai")
        && !c.model.is_empty()
        && c.model.len() <= 128
        && !c.model.chars().any(char::is_control))
    .then_some(c)
}
fn extract(response: &Value) -> Result<String> {
    ensure!(
        response["status"] == "completed",
        "Incomplete model response"
    );
    let text = response["output"]
        .as_array()
        .context("Response output")?
        .iter()
        .filter(|row| row["type"] == "message" && row["role"] == "assistant")
        .flat_map(|m| m["content"].as_array().into_iter().flatten())
        .filter(|x| x["type"] == "output_text")
        .filter_map(|x| x["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    ensure!(!text.is_empty());
    Ok(text)
}
impl Config {
    pub fn public(&self) -> Value {
        json!({"provider":self.provider,"model":self.model})
    }
    fn query(&self, dir: &Path, name: &str, prompt: &str) -> Result<String> {
        ensure!(!prompt.trim().is_empty() && prompt.len() <= 16384);
        {
            let _lock = store::lock(dir)?;
            ensure!(
                load(dir, name).as_ref() == Some(self),
                "Configuration changed"
            );
            let path = dir.join(format!("ai-usage-{name}.json"));
            let mut counter: Counter = if path.try_exists()? {
                serde_json::from_slice(&fs::read(&path)?)?
            } else {
                Counter::default()
            };
            let day = store::now() / 86400;
            if counter.day != day {
                counter = Counter { day, count: 0 };
            }
            ensure!(counter.count < self.daily_limit, "Daily limit reached");
            counter.count += 1;
            store::save(&path, &counter)?;
            store::audit(dir, name, "ai.request", &self.provider)?;
        }
        let answer = match self.provider.as_str() {
            "ollama" => services::generate(&self.model, prompt, self.port.unwrap_or(11434))?,
            "openai" => {
                let key = services::setting("OPENAI_API_KEY")?;
                let mut response=services::https().post("https://api.openai.com/v1/responses")
     .header("Authorization",format!("Bearer {key}"))
     .send_json(json!({"model":self.model,"input":prompt,"store":false,"max_output_tokens":2048}))?;
                ensure!(response.status().is_success());
                extract(
                    &response
                        .body_mut()
                        .with_config()
                        .limit(2 * 1024 * 1024)
                        .read_json()?,
                )?
            }
            _ => bail!("Unknown provider"),
        };
        ensure!(answer.len() <= 32768, "Answer too large");
        Ok(answer
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect())
    }
}
pub fn submit(
    peer: &crate::team::Peer,
    config: Option<&Config>,
    slots: &Arc<Semaphore>,
    rpc: u32,
    prompt: String,
) -> bool {
    let (Some(config), Ok(permit)) = (config.cloned(), slots.clone().try_acquire_owned()) else {
        return false;
    };
    let (name, dir, tx) = (peer.name.clone(), peer.dir.clone(), peer.tx.clone());
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let tx: Sender<Value> = tx;
        if tx.is_closed() {
            return;
        }
        let result = match config.query(&dir, &name, &prompt) {
            Ok(text) => json!({"rpc":rpc,"data":text}),
            Err(_) => json!({"rpc":rpc,"error":true}),
        };
        let _ = tx.try_send(result);
    });
    true
}
#[test]
fn handles_output_items() -> Result<()> {
    let r = json!({"status":"completed","output":[{"type":"reasoning"},{"role":"assistant","type":"message","content":[{"type":"output_text","text":"first"},{"type":"output_text","text":"second"}]}]});
    assert_eq!(extract(&r)?, "first\nsecond");
    assert!(extract(&json!({"status":"failed"})).is_err());
    Ok(())
}
