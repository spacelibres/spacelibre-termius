//! Stripe snapshot events. The public listener never needs a Stripe API secret.
use crate::{
    Service, accounts,
    services::{expiry, safe_id, setting},
    store,
};
use anyhow::{Context, Result, ensure};
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Serialize, Deserialize, Default)]
pub struct Binding {
    pub reference: String,
    pub subscription: Option<String>,
    pub customer: Option<String>,
    pub created: u64,
    pub last_event: String,
    pub canceled: bool,
}
impl Binding {
    pub fn new() -> Result<Self> {
        let mut key = [0u8; 24];
        getrandom::fill(&mut key).map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(Self {
            reference: base64::Engine::encode(
                &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                key,
            ),
            ..Self::default()
        })
    }
    pub fn bind(&mut self, row: &Value) -> Result<()> {
        let sub = row["id"].as_str().context("Subscription")?;
        let customer = row["customer"].as_str().context("Customer")?;
        safe_id(sub, "sub_")?;
        safe_id(customer, "cus_")?;
        ensure!(
            self.subscription.as_deref().is_none_or(|id| id == sub)
                && self.customer.as_deref().is_none_or(|id| id == customer),
            "Conflicting subscription"
        );
        self.subscription = Some(sub.into());
        self.customer = Some(customer.into());
        self.canceled = row["status"] == "canceled";
        Ok(())
    }
}
fn verify(raw: &[u8], header: &str, secret: &str, now: u64) -> Result<()> {
    let mut times = header
        .split(',')
        .filter_map(|part| part.trim().strip_prefix("t="));
    let ts = times.next().context("No timestamp")?;
    ensure!(times.next().is_none() && now.abs_diff(ts.parse::<u64>()?) <= 300);
    let mut mac = Hmac::<sha2_compat::Sha256>::new_from_slice(secret.as_bytes())?;
    mac.update(ts.as_bytes());
    mac.update(b".");
    mac.update(raw);
    ensure!(
        header
            .split(',')
            .filter_map(|part| part.trim().strip_prefix("v1="))
            .any(|sig| {
                if sig.len() != 64 || !sig.is_ascii() {
                    return false;
                }
                let mut bytes = [0u8; 32];
                for (i, byte) in bytes.iter_mut().enumerate() {
                    let Ok(v) = u8::from_str_radix(&sig[i * 2..i * 2 + 2], 16) else {
                        return false;
                    };
                    *byte = v;
                }
                mac.clone().verify_slice(&bytes).is_ok()
            })
    );
    Ok(())
}
fn apply(dir: &Path, v: &Value, price: &str) -> Result<()> {
    let kind = v["type"].as_str().context("Event type")?;
    if !matches!(
        kind,
        "customer.subscription.created"
            | "customer.subscription.updated"
            | "customer.subscription.deleted"
            | "customer.subscription.paused"
            | "customer.subscription.resumed"
    ) {
        return Ok(());
    }
    let row = &v["data"]["object"];
    ensure!(row["object"] == "subscription");
    let Some(name) = row["metadata"]["spacelibre_account"].as_str() else {
        return Ok(());
    };
    let sub = row["id"].as_str().context("Subscription")?;
    let event = v["id"].as_str().context("Event id")?;
    safe_id(event, "evt_")?;
    let created = v["created"].as_u64().context("Created")?;
    ensure!(created <= store::now() + 300);
    let _lock = store::lock(dir)?;
    let Ok(path) = accounts::account_file(dir, name) else {
        return Ok(());
    };
    if !path.try_exists()? {
        return Ok(());
    }
    let mut a = accounts::read(dir, name)?;
    let b = &mut a.stripe;
    if a.paid_until.is_none() || b.canceled || b.last_event == event || created < b.created {
        return Ok(());
    }
    if let Some(bound) = b.subscription.as_deref() {
        if sub != bound {
            return Ok(());
        }
    } else if b.reference.is_empty() || row["metadata"]["spacelibre_reference"] != b.reference {
        return Ok(());
    }
    let until = if kind == "customer.subscription.deleted" || kind == "customer.subscription.paused"
    {
        0
    } else {
        expiry(row, name, sub, price)?
    };
    // Same-second delivery order is undefined. A denial takes precedence.
    if created == b.created && until > 0 && a.paid_until == Some(0) {
        return Ok(());
    }
    b.bind(row)?;
    b.canceled |= kind == "customer.subscription.deleted";
    b.last_event = event.into();
    b.created = created;
    a.paid_until = Some(until);
    store::audit(dir, "@stripe", kind, name)?;
    store::save(&path, &a)
}
pub async fn webhook(State(s): State<Service>, headers: HeaderMap, raw: Bytes) -> StatusCode {
    let (Ok(secret), Ok(price), Ok(mode)) = (
        setting("STRIPE_WEBHOOK_SECRET"),
        setting("STRIPE_PRICE_ID"),
        setting("STRIPE_WEBHOOK_MODE"),
    ) else {
        return StatusCode::NOT_FOUND;
    };
    if !s.origin.starts_with("https://")
        || !secret.starts_with("whsec_")
        || !matches!(mode.as_str(), "test" | "live")
        || safe_id(&price, "price_").is_err()
    {
        return StatusCode::NOT_FOUND;
    }
    let signature = headers
        .get("stripe-signature")
        .and_then(|x| x.to_str().ok())
        .unwrap_or("");
    if verify(&raw, signature, &secret, store::now()).is_err() {
        return StatusCode::BAD_REQUEST;
    }
    let Ok(event) = serde_json::from_slice::<Value>(&raw) else {
        return StatusCode::BAD_REQUEST;
    };
    if event["livemode"] != (mode == "live") {
        return StatusCode::BAD_REQUEST;
    }
    if apply(&s.dir, &event, &price).is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR;
    }
    StatusCode::NO_CONTENT
}
