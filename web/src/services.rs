//! Explicit local administrator commands. No service credentials travel over WebSocket.
use crate::{accounts, store};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use spacelibre_web::identifier;
use std::{env, io::Read, path::Path, time::Duration};

pub const CREDENTIALS: [&str; 13] = [
    "SPACELIBRE_TOKEN",
    "SPACELIBRE_OTP",
    "DIGITALOCEAN_TOKEN",
    "VANTA_ACCESS_TOKEN",
    "STRIPE_SECRET_KEY",
    "STRIPE_WEBHOOK_SECRET",
    "VANTA_CLIENT_ID",
    "VANTA_CLIENT_SECRET",
    "AWS_ACCESS_KEY_ID",
    "AWS_SECRET_ACCESS_KEY",
    "AWS_SESSION_TOKEN",
    "OPENAI_API_KEY",
    "SPACELIBRE_SUPPORT_TOKEN",
];
pub fn setting(name: &str) -> Result<String> {
    let value = env::var(name).with_context(|| format!("Set {name}"))?;
    ensure!(
        !value.is_empty() && !value.chars().any(char::is_control),
        "Invalid setting {name}"
    );
    Ok(value)
}
pub fn https() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}
pub fn get(url: &str, key: &str) -> Result<Value> {
    let token = setting(key)?;
    let mut r = https()
        .get(url)
        .header("Authorization", format!("Bearer {token}"))
        .call()?;
    ensure!(r.status().is_success());
    Ok(r.body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_json()?)
}
fn stripe(path: &str, body: &[(&str, &str)]) -> Result<Value> {
    let key = setting("STRIPE_SECRET_KEY")?;
    let mut r = https()
        .post(format!("https://api.stripe.com/v1/{path}"))
        .header("Authorization", format!("Bearer {key}"))
        .send_form(body.iter().copied())?;
    ensure!(r.status().is_success());
    Ok(r.body_mut().read_json()?)
}
fn text(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .context("Missing response field")
}
pub fn safe_id(id: &str, prefix: &str) -> Result<()> {
    ensure!(
        id.starts_with(prefix)
            && id.len() > prefix.len()
            && id.len() < 160
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
        "Invalid provider ID"
    );
    Ok(())
}
pub fn droplet(row: &Value) -> Result<(String, String, String)> {
    let id = row["id"].as_u64().context("Droplet id")?;
    let address = row["networks"]["v4"]
        .as_array()
        .context("IPv4")?
        .iter()
        .find(|v| v["type"] == "public")
        .context("No public IPv4 address")?;
    let ip = text(&address["ip_address"])?.parse::<std::net::Ipv4Addr>()?;
    Ok((
        format!("do-{id}"),
        text(&row["name"])?.into(),
        ip.to_string(),
    ))
}
pub fn aws_instances(value: &Value) -> Result<Vec<(String, String, String)>> {
    let mut rows = vec![];
    for group in value["Reservations"]
        .as_array()
        .context("Expected AWS describe-instances JSON")?
    {
        for item in group["Instances"].as_array().context("Instances")? {
            if item["State"]["Name"] != "running" {
                continue;
            }
            let id = text(&item["InstanceId"])?;
            ensure!(identifier(id) && id.starts_with("i-"));
            let name = item["Tags"]
                .as_array()
                .and_then(|tags| tags.iter().find(|t| t["Key"] == "Name"))
                .and_then(|t| t["Value"].as_str())
                .unwrap_or(id);
            let Some(ip) = item["PublicIpAddress"]
                .as_str()
                .or_else(|| item["PrivateIpAddress"].as_str())
            else {
                continue;
            };
            rows.push((
                id.into(),
                name.to_string(),
                ip.parse::<std::net::Ipv4Addr>()?.to_string(),
            ))
        }
    }
    Ok(rows)
}
fn grant(
    dir: &Path,
    user: &str,
    login: &str,
    (id, name, ip): (String, String, String),
) -> Result<()> {
    accounts::change(
        dir,
        "grant",
        &[user.into(), id, name, ip, "22".into(), login.into()],
    )
}
pub fn expiry(row: &Value, name: &str, id: &str, price: &str) -> Result<u64> {
    ensure!(
        row["id"] == id && row["metadata"]["spacelibre_account"] == name,
        "Wrong subscription or account"
    );
    if !matches!(row["status"].as_str(), Some("active" | "trialing")) {
        return Ok(0);
    }
    let items = row["items"]["data"]
        .as_array()
        .context("Subscription items")?;
    let Some(item) = items.iter().find(|v| v["price"]["id"] == price) else {
        return Ok(0);
    };
    let end = item["current_period_end"]
        .as_u64()
        .or_else(|| row["current_period_end"].as_u64())
        .context("Period end")?;
    Ok(end.min(row["cancel_at"].as_u64().unwrap_or(end)))
}
fn billing(dir: &Path, op: &str, name: &str, args: &[String]) -> Result<()> {
    let account = accounts::read(dir, name)?;
    let price = setting("STRIPE_PRICE_ID")?;
    safe_id(&price, "price_")?;
    if matches!(op, "checkout" | "billing-portal") {
        ensure!(args.is_empty());
        let url = setting("SPACELIBRE_RETURN_URL")?;
        let uri: axum::http::Uri = url.parse()?;
        ensure!(uri.scheme_str() == Some("https") && uri.host().is_some());
        if op == "billing-portal" {
            let customer = account
                .stripe
                .customer
                .as_deref()
                .context("Sync the subscription first")?;
            safe_id(customer, "cus_")?;
            let session = stripe(
                "billing_portal/sessions",
                &[("customer", customer), ("return_url", &url)],
            )?;
            let url = text(&session["url"])?;
            ensure!(
                url.starts_with("https://billing.stripe.com/")
                    && !url.chars().any(char::is_control)
            );
            store::audit(dir, "@admin", "billing.portal", name)?;
            println!("{url}");
            return Ok(());
        }
        ensure!(
            account.stripe.subscription.is_none(),
            "Subscription already linked"
        );
        store::audit(dir, "@admin", "billing.checkout", name)?;
        let response = stripe(
            "checkout/sessions",
            &[
                ("mode", "subscription"),
                ("line_items[0][price]", &price),
                ("line_items[0][quantity]", "1"),
                ("client_reference_id", name),
                ("subscription_data[metadata][spacelibre_account]", name),
                (
                    "subscription_data[metadata][spacelibre_reference]",
                    &account.stripe.reference,
                ),
                ("success_url", &url),
                ("cancel_url", &url),
            ],
        )?;
        let checkout = text(&response["url"])?;
        ensure!(
            checkout.starts_with("https://checkout.stripe.com/")
                && !checkout.chars().any(char::is_control)
        );
        println!("{checkout}");
        return Ok(());
    }
    let [id] = args else {
        bail!("Provide subscription ID")
    };
    safe_id(id, "sub_")?;
    let row = get(
        &format!("https://api.stripe.com/v1/subscriptions/{id}"),
        "STRIPE_SECRET_KEY",
    )?;
    let until = expiry(&row, name, id, &price)?;
    ensure!(
        account.paid_until.is_some(),
        "First enable the subscription requirement explicitly"
    );
    let _guard = store::lock(dir)?;
    let mut fresh = accounts::read(dir, name)?;
    ensure!(
        fresh.fingerprint()? == account.fingerprint()?,
        "Concurrent account update"
    );
    fresh.stripe.bind(&row)?;
    if fresh.stripe.created == 0 || fresh.paid_until != Some(until) {
        fresh.stripe.created = store::now();
    }
    fresh.paid_until = Some(until);
    store::save(&accounts::account_file(dir, name)?, &fresh)?;
    store::audit(dir, "@admin", "billing.sync", name)?;
    println!(
        "{}",
        json!({"account":name,"paid_until":until,"enabled":fresh.enabled()})
    );
    Ok(())
}

pub fn generate(model: &str, prompt: &str, port: u16) -> Result<String> {
    ensure!(
        model.len() <= 128
            && !model.is_empty()
            && prompt.len() <= 16384
            && !prompt.trim().is_empty()
    );
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into();
    let result: Value = agent
        .post(format!("http://127.0.0.1:{port}/api/generate"))
        .send_json(json!({"model":model,"prompt":prompt,"stream":false}))?
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_json()?;
    Ok(text(&result["response"])?
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect())
}
// Ansible's inventory script protocol. Credentials stay in the request body.
pub fn ansible(args: &[String]) -> Result<()> {
    let base = setting("SPACELIBRE_API_URL")?;
    let uri: axum::http::Uri = base.parse()?;
    let authority = uri.authority().context("Gateway origin")?;
    let scheme = uri.scheme_str().context("Gateway scheme")?;
    ensure!(!authority.as_str().contains('@') && base == format!("{scheme}://{authority}"));
    let local = uri.host() == Some("127.0.0.1") && scheme == "http";
    ensure!(
        scheme == "https" || local,
        "Use the exact HTTPS gateway origin or local loopback"
    );
    let client: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .https_only(!local)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let mut response = client
        .post(format!("{base}/api/v1/inventory"))
        .send_json(json!({
            "account":setting("SPACELIBRE_ACCOUNT")?,"token":setting("SPACELIBRE_TOKEN")?,
            "otp":env::var("SPACELIBRE_OTP").unwrap_or_default()
        }))?;
    ensure!(response.status().is_success());
    let data: Value = response
        .body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_json()?;
    ensure!(data["_meta"]["hostvars"].is_object());
    match args {
        [flag] if flag == "--list" => println!("{data}"),
        [flag, host] if flag == "--host" => println!(
            "{}",
            data["_meta"]["hostvars"]
                .get(host)
                .cloned()
                .unwrap_or_else(|| json!({}))
        ),
        _ => bail!("Use --list or --host ssh_ID"),
    }
    Ok(())
}
pub fn dispatch(dir: &Path, op: &str, args: &[String]) -> Result<()> {
    match (op, args) {
        ("do-list", []) => {
            let rows = crate::cloud::droplets()?;
            store::audit(dir, "@admin", op, "digitalocean")?;
            println!("{}", json!(rows))
        }
        ("do-grant", [account, id, login]) => {
            let id = id.strip_prefix("do-").unwrap_or(id).parse::<u64>()?;
            let v = get(
                &format!("https://api.digitalocean.com/v2/droplets/{id}"),
                "DIGITALOCEAN_TOKEN",
            )?;
            let row = droplet(&v["droplet"])?;
            ensure!(row.0 == format!("do-{id}"));
            grant(dir, account, login, row)?
        }
        ("aws-list" | "aws-grant", [file, rest @ ..]) => {
            let input = std::fs::File::open(file)?;
            ensure!(input.metadata()?.len() <= 16 * 1024 * 1024);
            let rows = aws_instances(&serde_json::from_reader(input)?)?;
            if op == "aws-list" {
                ensure!(rest.is_empty());
                println!("{}", json!(rows))
            } else {
                let [account, id, login] = rest else {
                    bail!("account instance-id ssh-user")
                };
                let row = rows
                    .into_iter()
                    .find(|x| x.0 == *id)
                    .context("Instance not found")?;
                grant(dir, account, login, row)?
            }
        }
        ("ai", [model]) => {
            let mut prompt = String::new();
            std::io::stdin().take(16385).read_to_string(&mut prompt)?;
            store::audit(dir, "@admin", op, "ollama")?;
            println!("{}", generate(model, &prompt, 11434)?)
        }
        ("billing-watch", [name]) => loop {
            let a = accounts::read(dir, name)?;
            let id = a.stripe.subscription.context("First bind a subscription")?;
            if a.stripe.canceled {
                break;
            }
            if let Err(e) = billing(dir, "billing-sync", name, &[id]) {
                eprintln!("Refresh failed: {e}")
            }
            std::thread::sleep(Duration::from_secs(3600));
        },
        ("checkout" | "billing-portal" | "billing-sync", [account, rest @ ..]) => {
            billing(dir, op, account, rest)?
        }
        _ => bail!(super::USAGE),
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ollama_loopback() -> Result<()> {
        use std::io::{BufRead, BufReader, Write};
        let test = std::net::TcpListener::bind("127.0.0.1:0")?;
        let port = test.local_addr()?.port();
        let server = std::thread::spawn(move || -> Result<()> {
            let (mut socket, _) = test.accept()?;
            socket.set_read_timeout(Some(Duration::from_secs(5)))?;
            let mut reader = BufReader::new(socket.try_clone()?);
            let mut length = None;
            for line in reader.by_ref().lines() {
                let line = line?;
                if line.is_empty() {
                    break;
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length: ") {
                    length = Some(n.parse::<usize>()?)
                }
            }
            let mut body = vec![0; length.context("Missing length")?];
            reader.read_exact(&mut body)?;
            assert_eq!(
                serde_json::from_slice::<Value>(&body)?,
                json!({"model":"test","prompt":"hello","stream":false})
            );
            let reply = json!({"response":"local answer"}).to_string();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                reply.len(),
                reply
            )?;
            Ok(())
        });
        let answer = generate("test", "hello", port);
        server.join().unwrap()?;
        assert_eq!(answer?, "local answer");
        Ok(())
    }
    #[test]
    fn select_cloud_targets() -> Result<()> {
        let row = json!({"id":23,"name":"app","networks":{"v4":[{"type":"private","ip_address":"10.0.0.2"},{"type":"public","ip_address":"192.0.2.1"}]}});
        assert_eq!(droplet(&row)?.2, "192.0.2.1");
        assert!(droplet(&json!({"id":3})).is_err());
        let aws = json!({"Reservations":[{"Instances":[{"State":{"Name":"stopped"}},{"State":{"Name":"running"},"InstanceId":"i-test","PrivateIpAddress":"192.0.2.2"}]}]});
        assert_eq!(
            aws_instances(&aws)?,
            vec![("i-test".into(), "i-test".into(), "192.0.2.2".into())]
        );
        Ok(())
    }
    #[test]
    fn match_paid_plan() -> Result<()> {
        let mut v = json!({"id":"sub_1","metadata":{"spacelibre_account":"alice"},"status":"active","items":{"data":[{"price":{"id":"price_1"},"current_period_end":3000}]}});
        assert_eq!(expiry(&v, "alice", "sub_1", "price_1")?, 3000);
        assert_eq!(expiry(&v, "alice", "sub_1", "price_other")?, 0);
        assert!(expiry(&v, "bob", "sub_1", "price_1").is_err());
        v["status"] = json!("canceled");
        assert_eq!(expiry(&v, "alice", "sub_1", "price_1")?, 0);
        Ok(())
    }
}
