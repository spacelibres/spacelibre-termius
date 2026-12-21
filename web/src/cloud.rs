//! Reconcile only explicitly selected instances. Never adopt a manual grant.
use crate::{accounts, services, store};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use spacelibre_web::{Target, identifier};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    net::IpAddr,
    path::Path,
    process::Command,
    time::Duration,
};
type Row = (String, String, String);

fn fetch(provider: &str, file: Option<&String>) -> Result<Value> {
    if let Some(file) = file {
        let f = fs::File::open(file)?;
        ensure!(f.metadata()?.len() <= 16 * 1024 * 1024);
        return Ok(serde_json::from_reader(f)?);
    }
    let (tool, args): (&str, &[&str]) = match provider {
        "aws" => (
            "aws",
            &[
                "ec2",
                "describe-instances",
                "--no-cli-pager",
                "--output",
                "json",
            ],
        ),
        "azure" => (
            if cfg!(windows) { "az.cmd" } else { "az" },
            &[
                "vm",
                "list",
                "--show-details",
                "--output",
                "json",
                "--only-show-errors",
            ],
        ),
        "gcp" => (
            if cfg!(windows) {
                "gcloud.cmd"
            } else {
                "gcloud"
            },
            &["compute", "instances", "list", "--format=json", "--quiet"],
        ),
        "do" => {
            let mut all = vec![];
            for page in 1..=100 {
                let v = services::get(
                    &format!("https://api.digitalocean.com/v2/droplets?page={page}&per_page=200"),
                    "DIGITALOCEAN_TOKEN",
                )?;
                all.extend(
                    v["droplets"]
                        .as_array()
                        .context("Droplets")?
                        .iter()
                        .cloned(),
                );
                if v["links"]["pages"]["next"].is_null() {
                    return Ok(json!({"droplets":all}));
                }
            }
            bail!("Provider page limit")
        }
        _ => bail!(crate::USAGE),
    };
    let mut cmd = Command::new(tool);
    for key in services::CREDENTIALS {
        if !key.starts_with("AWS_") {
            cmd.env_remove(key);
        }
    }
    let result = cmd
        .args(args)
        .output()
        .context("Install the official provider CLI and sign in first")?;
    ensure!(
        result.status.success() && result.stdout.len() <= 16 * 1024 * 1024,
        "Provider query failed or exceeded 16 MiB"
    );
    Ok(serde_json::from_slice(&result.stdout)?)
}
pub fn droplets() -> Result<Vec<Row>> {
    let v = fetch("do", None)?;
    Ok(v["droplets"]
        .as_array()
        .context("Droplets")?
        .iter()
        .filter_map(|v| services::droplet(v).ok())
        .collect())
}
fn rows(provider: &str, v: &Value) -> Result<Vec<Row>> {
    let mut out = vec![];
    match provider {
        "aws" => return services::aws_instances(v),
        "do" => {
            for item in v["droplets"].as_array().context("droplets")? {
                if item["status"] == "active" {
                    out.push(services::droplet(item)?)
                }
            }
        }
        "azure" | "gcp" => {
            for item in v.as_array().context("Expected VM list")? {
                let (id, addr) = if provider == "azure" {
                    if item["powerState"] != "VM running" {
                        continue;
                    }
                    let addr = ["publicIps", "privateIps"]
                        .iter()
                        .find_map(|k| item[k].as_str().filter(|s| !s.is_empty()));
                    (item["vmId"].as_str().context("vmId")?, addr)
                } else {
                    if item["status"] != "RUNNING" {
                        continue;
                    }
                    let nic = &item["networkInterfaces"][0];
                    (
                        item["id"].as_str().context("id")?,
                        nic["accessConfigs"][0]["natIP"]
                            .as_str()
                            .or(nic["networkIP"].as_str()),
                    )
                };
                if let Some(addr) = addr {
                    let ip: IpAddr = addr.split(',').next().context("address")?.trim().parse()?;
                    out.push((
                        id.into(),
                        item["name"].as_str().unwrap_or(id).into(),
                        ip.to_string(),
                    ))
                }
            }
        }
        _ => bail!(crate::USAGE),
    }
    Ok(out)
}
fn reconcile(
    dir: &Path,
    provider: &str,
    name: &str,
    user: &str,
    selected: &str,
    rows: Vec<Row>,
    apply: bool,
) -> Result<Value> {
    let wanted: BTreeSet<_> = selected.split(',').filter(|s| *s != "-").collect();
    ensure!(wanted.len() <= 256 && wanted.iter().all(|id| identifier(id)));
    let mut next = BTreeMap::new();
    for (id, label, addr) in rows {
        if !wanted.contains(id.as_str()) {
            continue;
        }
        let key = format!("cloud-{provider}-{id}");
        let target = Target {
            id: key.clone(),
            name: label,
            address: addr,
            port: 22,
            user: user.into(),
        };
        accounts::validate(&target)?;
        ensure!(next.insert(key, target).is_none(), "Duplicate instance")
    }
    let _lock = store::lock(dir)?;
    let mut a = accounts::read(dir, name)?;
    let managed = a.cloud.entry(provider.into()).or_default();
    let mut removed = vec![];
    a.targets.retain(|t| {
        if managed.contains(&t.id) {
            if !next.contains_key(&t.id) {
                removed.push(t.id.clone())
            }
            false
        } else {
            true
        }
    });
    ensure!(
        !a.targets.iter().any(|t| next.contains_key(&t.id)),
        "Refusing to replace manual grant"
    );
    let report =
        json!({"account":name,"provider":provider,"active":next,"revoked":removed,"applied":apply});
    *managed = next.keys().cloned().collect();
    a.targets.extend(next.into_values());
    a.targets.sort_by_key(|t| t.id.clone());
    if apply {
        store::audit(dir, "@admin", "cloud.sync", &format!("{name}/{provider}"))?;
        store::save(&accounts::account_file(dir, name)?, &a)?;
    }
    Ok(report)
}
pub fn run(dir: &Path, op: &str, args: &[String]) -> Result<()> {
    let [provider, tail @ ..] = args else {
        bail!(crate::USAGE)
    };
    if op == "cloud-list" && tail.len() <= 1 {
        let data = rows(provider, &fetch(provider, tail.first())?)?;
        store::audit(dir, "@admin", op, provider)?;
        println!("{}", json!(data));
        return Ok(());
    }
    let [account, user, selected, rest @ ..] = tail else {
        bail!(crate::USAGE)
    };
    ensure!(rest.len() <= 1 && matches!(op, "cloud-plan" | "cloud-sync" | "cloud-watch"));
    accounts::read(dir, account)?;
    loop {
        let update = || {
            reconcile(
                dir,
                provider,
                account,
                user,
                selected,
                rows(provider, &fetch(provider, rest.first())?)?,
                op != "cloud-plan",
            )
        };
        match update() {
            Ok(report) => println!("{report}"),
            Err(e) if op == "cloud-watch" => {
                store::audit(dir, "@admin", "cloud.error", account)?;
                eprintln!("Refresh failed, grants unchanged: {e}")
            }
            Err(e) => return Err(e),
        }
        if op != "cloud-watch" {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(300));
    }
}
#[test]
fn provider_addresses() -> Result<()> {
    let v = json!([{"powerState":"VM running","vmId":"abc","name":"test","publicIps":"192.0.2.1,192.0.2.2"}]);
    assert_eq!(rows("azure", &v)?[0].2, "192.0.2.1");
    let v =
        json!([{"status":"RUNNING","id":"123","networkInterfaces":[{"networkIP":"192.0.2.8"}]}]);
    assert_eq!(rows("gcp", &v)?[0].2, "192.0.2.8");
    Ok(())
}
