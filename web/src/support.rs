//! Support requests stay on the gateway and are visible to the account and local administrator.
use crate::{accounts, store};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
struct Ticket {
    id: u64,
    created: u64,
    question: String,
    reply: Option<String>,
    closed: bool,
}
fn path(dir: &Path, name: &str) -> Result<PathBuf> {
    accounts::account_file(dir, name)?;
    Ok(dir.join(format!("tickets-{name}.json")))
}
fn read(file: &Path) -> Result<Vec<Ticket>> {
    if !file.try_exists()? {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_slice(&fs::read(file)?)?)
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
pub fn user(dir: &Path, name: &str, question: Option<String>) -> Result<Value> {
    let file = path(dir, name)?;
    let _lock = store::lock(dir)?;
    let mut items = read(&file)?;
    if let Some(body) = question {
        valid(&body)?;
        ensure!(
            items.iter().filter(|x| !x.closed).count() < 8,
            "Too many open tickets"
        );
        let id = items.last().map_or(1, |x| x.id + 1);
        items.push(Ticket {
            id,
            created: store::now(),
            question: body,
            reply: None,
            closed: false,
        });
        if items.len() > 100 {
            let i = items.iter().position(|x| x.closed).context("limit")?;
            items.remove(i);
        }
        store::audit(dir, name, "ticket.create", &id.to_string())?;
        store::save(&file, &items)?;
    }
    Ok(json!(items))
}
pub fn admin(dir: &Path, op: &str, args: &[String]) -> Result<()> {
    let name = args.first().context("account")?;
    let file = path(dir, name)?;
    let mut text = String::new();
    if op == "ticket-reply" {
        std::io::stdin().take(4097).read_to_string(&mut text)?;
        valid(&text)?;
    }
    let _lock = store::lock(dir)?;
    let mut items = read(&file)?;
    if op == "tickets" && args.len() == 1 {
        println!("{}", json!(items));
        store::audit(dir, "@admin", "tickets.read", name)?;
        return Ok(());
    }
    ensure!(args.len() == 2);
    let id = args[1].parse::<u64>()?;
    let item = items
        .iter_mut()
        .find(|x| x.id == id)
        .context("Ticket not found")?;
    ensure!(!item.closed, "Ticket already closed");
    match op {
        "ticket-reply" => item.reply = Some(text),
        "ticket-close" => item.closed = true,
        _ => bail!(crate::USAGE),
    }
    store::audit(dir, "@admin", op, &format!("{name}/{id}"))?;
    store::save(&file, &items)
}
