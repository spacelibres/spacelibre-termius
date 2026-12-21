//! Self-hosted help desk. Only explicitly designated agents see the shared queue.
use crate::{accounts, services, store};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};
const PAGE: usize = 6;
#[derive(Serialize, Deserialize)]
struct Message {
    actor: String,
    at: u64,
    text: String,
}
#[derive(Serialize, Deserialize)]
struct Ticket {
    id: u64,
    created: u64,
    question: String,
    reply: Option<String>,
    closed: bool,
    #[serde(default = "standard")]
    priority: u8,
    #[serde(default)]
    assigned: Option<String>,
    #[serde(default)]
    thread: Vec<Message>,
    #[serde(default)]
    due: Option<u64>,
    #[serde(default)]
    notified: bool,
}
fn standard() -> u8 {
    2
}
fn path(dir: &Path, name: &str) -> Result<PathBuf> {
    accounts::account_file(dir, name)?;
    Ok(dir.join(format!("tickets-{name}.json")))
}
fn deadline(dir: &Path, priority: u8, now: u64) -> Result<u64> {
    let config = dir.join("support.json");
    let minutes: [u32; 3] = if config.try_exists()? {
        serde_json::from_slice(&fs::read(config)?)?
    } else {
        [60, 480, 1440]
    };
    ensure!((1..=3).contains(&priority) && minutes.iter().all(|n| (1..=43200).contains(n)));
    Ok(now + u64::from(minutes[usize::from(priority - 1)]) * 60)
}
fn read(file: &Path) -> Result<Vec<Ticket>> {
    if !file.try_exists()? {
        return Ok(Vec::new());
    }
    let mut items: Vec<Ticket> = serde_json::from_slice(&fs::read(file)?)?;
    for t in &mut items {
        if t.thread.is_empty() {
            if let Some(reply) = &t.reply {
                t.thread.push(Message {
                    actor: "@admin".into(),
                    text: reply.clone(),
                    at: 0,
                })
            } else if !t.closed && t.due.is_none() {
                t.due = Some(t.created + 8 * 3600)
            }
        }
    }
    Ok(items)
}
fn valid(text: &str) -> Result<()> {
    ensure!(
        !text.trim().is_empty()
            && text.len() <= 4096
            && !text.chars().any(|c| c.is_control() && !c.is_whitespace()),
        "Invalid ticket text"
    );
    Ok(())
}
fn ticket(name: &str, item: &Ticket) -> Value {
    let mut v = json!(item);
    v["owner"] = json!(name);
    v["overdue"] = json!(!item.closed && item.due.is_some_and(|t| t <= store::now()));
    v
}
pub fn user(dir: &Path, name: &str, question: Option<(String, u8)>, page: usize) -> Result<Value> {
    let file = path(dir, name)?;
    let _lock = store::lock(dir)?;
    let mut items = read(&file)?;
    if let Some((body, priority)) = question {
        valid(&body)?;
        ensure!(
            items.iter().filter(|t| !t.closed).count() < 8,
            "Too many open tickets"
        );
        let id = items.last().map_or(1, |x| x.id + 1);
        let now = store::now();
        items.push(Ticket {
            id,
            created: now,
            question: body,
            reply: None,
            closed: false,
            priority,
            assigned: None,
            thread: vec![],
            due: Some(deadline(dir, priority, now)?),
            notified: false,
        });
        if items.len() > 100 {
            let i = items.iter().position(|t| t.closed).context("limit")?;
            items.remove(i);
        }
        store::audit(dir, name, "ticket.create", &id.to_string())?;
        store::save(&file, &items)?;
    }
    Ok(json!(
        items
            .iter()
            .rev()
            .skip(page.saturating_mul(PAGE))
            .take(PAGE)
            .map(|t| ticket(name, t))
            .collect::<Vec<_>>()
    ))
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Claim,
    Release,
    Reply { text: String },
    Close,
    Reopen,
    Assign { agent: String },
}
pub fn update(dir: &Path, actor: &str, name: &str, id: u64, change: Change) -> Result<()> {
    let file = path(dir, name)?;
    let _lock = store::lock(dir)?;
    let admin = actor == "@admin";
    let staff = admin || accounts::read(dir, actor)?.support_agent;
    let owner = actor == name;
    ensure!(staff || owner, "Not authorized");
    let mut items = read(&file)?;
    let open = items.iter().filter(|t| !t.closed).count();
    let t = items
        .iter_mut()
        .find(|t| t.id == id)
        .context("Ticket not found")?;
    let mine = admin || t.assigned.as_deref() == Some(actor);
    let now = store::now();
    let action = match change {
        Change::Assign { agent } if admin && !t.closed => {
            if agent == "-" {
                t.assigned = None
            } else {
                let a = accounts::read(dir, &agent)?;
                ensure!(a.enabled() && a.support_agent && agent != name);
                t.assigned = Some(agent);
            }
            "ticket.assign"
        }
        Change::Claim if staff && !owner && !t.closed && t.assigned.is_none() => {
            t.assigned = Some(actor.into());
            "ticket.claim"
        }
        Change::Release if staff && mine && !t.closed => {
            t.assigned = None;
            "ticket.release"
        }
        Change::Close if !t.closed && (owner || mine) => {
            t.closed = true;
            t.due = None;
            "ticket.close"
        }
        Change::Reopen if t.closed && open < 8 && (owner || admin) => {
            t.closed = false;
            t.assigned = None;
            t.due = Some(deadline(dir, t.priority, now)?);
            t.notified = false;
            "ticket.reopen"
        }
        Change::Reply { text } if !t.closed && (owner || mine) => {
            valid(&text)?;
            ensure!(
                t.thread.len() < 64
                    && t.thread.iter().map(|x| x.text.len()).sum::<usize>() + text.len() <= 32768,
                "Thread limit"
            );
            if owner {
                if t.due.is_none() {
                    t.due = Some(deadline(dir, t.priority, now)?);
                    t.notified = false
                }
            } else {
                t.due = None;
                t.reply = Some(text.clone())
            }
            t.thread.push(Message {
                actor: actor.into(),
                at: now,
                text,
            });
            "ticket.reply"
        }
        _ => bail!("Invalid ticket transition"),
    };
    store::audit(dir, actor, action, &format!("{name}/{id}"))?;
    store::save(&file, &items)
}
// Queue indices omit questions and responses. Only load the selected page of conversations.
fn index(dir: &Path) -> Result<Vec<(u64, String, u64)>> {
    let mut all = vec![];
    for file in fs::read_dir(dir)? {
        let file = file?;
        let f = file.file_name();
        let Some(name) = f
            .to_str()
            .and_then(|s| s.strip_prefix("tickets-"))
            .and_then(|s| s.strip_suffix(".json"))
        else {
            continue;
        };
        for t in read(&path(dir, name)?)?.into_iter().filter(|t| !t.closed) {
            all.push((t.due.unwrap_or(u64::MAX), name.to_string(), t.id))
        }
    }
    all.sort();
    Ok(all)
}
pub fn queue(dir: &Path, actor: &str, page: usize) -> Result<Value> {
    let _lock = store::lock(dir)?;
    ensure!(actor == "@admin" || accounts::read(dir, actor)?.support_agent);
    let mut rows = vec![];
    for (_, name, id) in index(dir)?
        .into_iter()
        .skip(page.saturating_mul(PAGE))
        .take(PAGE)
    {
        if let Some(item) = read(&path(dir, &name)?)?.iter().find(|t| t.id == id) {
            rows.push(ticket(&name, item))
        }
    }
    store::audit(dir, actor, "ticket.queue", "open")?;
    Ok(json!(rows))
}
fn alerts(dir: &Path) -> Result<Vec<Value>> {
    let _lock = store::lock(dir)?;
    let mut alerts = vec![];
    for (due, name, id) in index(dir)? {
        if due > store::now() {
            break;
        }
        if let Some(t) = read(&path(dir, &name)?)?
            .iter()
            .find(|t| t.id == id && !t.notified)
        {
            alerts.push(json!({"event":"ticket.overdue","owner":name,"id":id,"priority":t.priority,"assigned":t.assigned,"due":due}))
        }
    }
    Ok(alerts)
}
fn notify(dir: &Path) -> Result<()> {
    let url = services::setting("SPACELIBRE_SUPPORT_URL")?;
    let token = services::setting("SPACELIBRE_SUPPORT_TOKEN")?;
    ensure!(url.starts_with("https://") && token.len() >= 24);
    for v in alerts(dir)? {
        let r = services::https()
            .post(&url)
            .header("Authorization", format!("Bearer {token}"))
            .send_json(&v)?;
        ensure!(r.status().is_success());
        let _lock = store::lock(dir)?;
        let name = v["owner"].as_str().context("owner")?;
        let file = path(dir, name)?;
        let mut items = read(&file)?;
        if let Some(t) = items
            .iter_mut()
            .find(|t| v["id"] == t.id && t.due == v["due"].as_u64())
        {
            t.notified = true;
            store::save(&file, &items)?;
            store::audit(dir, "@admin", "ticket.escalated", name)?;
        }
    }
    Ok(())
}
pub fn admin(dir: &Path, op: &str, args: &[String]) -> Result<()> {
    match (op, args) {
        ("support-queue", a) if a.len() <= 1 => println!(
            "{}",
            queue(
                dir,
                "@admin",
                a.first().map(|s| s.parse()).transpose()?.unwrap_or(0)
            )?
        ),
        ("support-alerts", []) => println!("{}", json!(alerts(dir)?)),
        ("support-notify", []) => notify(dir)?,
        ("support-watch", []) => loop {
            if notify(dir).is_err() {
                eprintln!("Support delivery failed. Retrying in 60 seconds.");
            }
            std::thread::sleep(Duration::from_secs(60))
        },
        ("tickets", [name]) => {
            println!("{}", json!(read(&path(dir, name)?)?));
            store::audit(dir, "@admin", "tickets.read", name)?;
        }
        (_, [name, id, rest @ ..]) => {
            let action = match (op, rest) {
                ("ticket-reply", []) => {
                    let mut text = String::new();
                    std::io::stdin().take(4097).read_to_string(&mut text)?;
                    Change::Reply { text }
                }
                ("ticket-close", []) => Change::Close,
                ("ticket-reopen", []) => Change::Reopen,
                ("ticket-assign", [agent]) => Change::Assign {
                    agent: agent.clone(),
                },
                _ => bail!(crate::USAGE),
            };
            update(dir, "@admin", name, id.parse()?, action)?;
        }
        _ => bail!(crate::USAGE),
    }
    Ok(())
}
#[test]
fn access_and_escalation() -> Result<()> {
    let d = tempfile::tempdir()?;
    let dir = d.path();
    for name in ["staff", "owner", "other"] {
        accounts::change(dir, "add-user", &[name.into()])?;
    }
    accounts::change(dir, "support-agent", &["staff".into(), "on".into()])?;
    user(dir, "owner", Some(("private case".into(), 1)), 0)?;
    assert!(queue(dir, "other", 0).is_err());
    assert!(update(dir, "other", "owner", 1, Change::Close).is_err());
    assert!(update(dir, "owner", "owner", 1, Change::Claim).is_err());
    let file = path(dir, "owner")?;
    let mut items = read(&file)?;
    items[0].due = Some(1);
    store::save(&file, &items)?;
    let a = alerts(dir)?;
    assert_eq!(a.len(), 1);
    assert!(!json!(a).to_string().contains("private case"));
    update(dir, "staff", "owner", 1, Change::Claim)?;
    update(
        dir,
        "staff",
        "owner",
        1,
        Change::Reply {
            text: "answer".into(),
        },
    )?;
    assert!(alerts(dir)?.is_empty());
    update(
        dir,
        "owner",
        "owner",
        1,
        Change::Reply {
            text: "more".into(),
        },
    )?;
    update(dir, "owner", "owner", 1, Change::Close)?;
    update(dir, "owner", "owner", 1, Change::Reopen)?;
    assert_eq!(
        queue(dir, "staff", 0)?[0]["thread"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    Ok(())
}
