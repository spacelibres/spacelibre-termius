//! Host approvals belong to one sync space. The inbox is a lookup index,
//! never an authorization source. All operations hold the gateway store lock.
use super::{Book, Workspace, accounts, portal, remember, store};
use crate::{accounts::Account, desktop::endpoint, records::Host};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spacelibre_web::Target;
use std::{fs, path::Path};

const WEEK: u64 = 7 * 86400;
const PAGE: usize = 16;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum State {
    Pending,
    Approved,
    Declined,
    Revoked,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Review {
    id: String,
    host: Host,
    state: State,
    pub(super) time: u64,
}

impl Review {
    fn active(&self) -> bool {
        self.state == State::Approved || self.time.saturating_add(WEEK) > store::now()
    }

    fn target(&self) -> Target {
        Target {
            id: self.id.clone(),
            name: self.host.name.clone(),
            address: self.host.address.clone(),
            port: self.host.port,
            user: self.host.user.clone(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Pointer {
    id: String,
    space: String,
}

fn inbox(dir: &Path) -> Result<Vec<Pointer>> {
    let file = dir.join("host-inbox.json");
    if file.try_exists()? {
        return Ok(serde_json::from_slice(&fs::read(file)?)?);
    }
    Ok(Vec::new())
}

pub(super) fn operator(dir: &Path, saved: Option<&str>) -> Option<String> {
    let (name, account) = remember::redeem(dir, saved?).ok()?;
    account.portal_admin.then_some(name)
}

fn eligible(a: &Account) -> bool {
    a.email.is_none() && !a.privileged_session()
}

impl Workspace {
    fn source(&self, dir: &Path) -> Result<(Book, Account)> {
        if let Some((name, digest)) = &self.owner {
            let owner = portal::device_owner(dir, name, digest)?;
            ensure!(eligible(&owner));
            Ok((
                Book::load(&dir.join(format!("records-{name}.json")))?,
                owner,
            ))
        } else {
            Ok((self.guest.clone(), self.personal_grants(dir)?))
        }
    }

    fn requested(&self, dir: &Path, host: &Host) -> Result<Host> {
        let (book, account) = self.source(dir)?;
        ensure!(!account.targets.iter().any(|t| endpoint(t).same(host)));
        let saved = book
            .hosts
            .into_iter()
            .find(|h| h.same(host))
            .context("Unknown bookmark")?;
        ensure!(saved == *host);
        Ok(saved)
    }

    pub(super) fn extend(&self, book: &Book, account: &mut Account) -> Result<()> {
        if eligible(account) {
            for r in &self.reviews {
                if r.state == State::Approved
                    && book.hosts.iter().any(|h| h.same(&r.host))
                    && !account
                        .targets
                        .iter()
                        .any(|t| t.id == r.id || endpoint(t).same(&r.host))
                {
                    let t = r.target();
                    accounts::validate(&t)?;
                    account.targets.push(t);
                }
            }
        }
        Ok(())
    }

    pub(super) fn drop_pending(&mut self, host: &Host) {
        self.reviews
            .retain(|r| !r.host.same(host) || r.state != State::Pending);
    }
    pub(super) fn reviewed(&self, host: &Host) -> bool {
        self.reviews.iter().any(|r| r.host.same(host))
    }

    pub(super) fn active_reviews(&self) -> Vec<&Review> {
        self.reviews.iter().filter(|r| r.active()).collect()
    }

    pub(super) fn browser_view(&self, dir: &Path, admin: bool) -> Result<Value> {
        let mut data = self.view(dir)?;
        let eligible = match &self.owner {
            Some((name, digest)) => eligible(&portal::device_owner(dir, name, digest)?),
            None => true,
        };
        data["canRequest"] = json!(eligible);
        data["operator"] = json!(admin);
        data["pc"] = json!(self.ssh_id);
        data["reviews"] = json!(self.active_reviews());
        Ok(data)
    }

    pub(super) fn submit(&mut self, dir: &Path, host: &Host, admin: Option<&str>) -> Result<()> {
        let host = self.requested(dir, host)?;
        let actor = self.handle(dir)?;
        self.reviews.retain(Review::active);
        let mut index = inbox(dir)?;
        if let Some(old) = self.reviews.iter().find(|r| r.host.same(&host)) {
            ensure!(old.state != State::Approved);
            if old.state == State::Pending && admin.is_none() {
                return Ok(());
            }
            index.retain(|p| p.id != old.id);
        }
        self.reviews.retain(|r| !r.host.same(&host));
        ensure!(self.reviews.len() < 100);
        if admin.is_none() {
            ensure!(
                self.reviews
                    .iter()
                    .filter(|r| r.state == State::Pending)
                    .count()
                    < 16
            );
        }
        let id = format!("web-{}", portal::random()?);
        let review = Review {
            id: id.clone(),
            host,
            state: if admin.is_some() {
                State::Approved
            } else {
                State::Pending
            },
            time: store::now(),
        };
        accounts::validate(&review.target())?;
        // Store the pointer first. A failed workspace write cannot grant access.
        index.retain(|p| p.space != self.id || self.reviews.iter().any(|r| r.id == p.id));
        ensure!(index.len() < 8192);
        index.insert(
            0,
            Pointer {
                id: id.clone(),
                space: self.id.clone(),
            },
        );
        store::audit(
            dir,
            admin.unwrap_or(&actor),
            if admin.is_some() {
                "host.allow"
            } else {
                "host.request"
            },
            &id,
        )?;
        store::save(&dir.join("host-inbox.json"), &index)?;
        self.reviews.push(review);
        self.save(dir)
    }

    pub(super) fn cancel(&mut self, dir: &Path, id: &str) -> Result<()> {
        if let Some((name, digest)) = &self.owner {
            portal::device_owner(dir, name, digest)?;
        }
        let r = self
            .reviews
            .iter()
            .find(|r| r.id == id)
            .context("Unknown request")?;
        ensure!(matches!(r.state, State::Pending | State::Approved));
        store::audit(
            dir,
            self.ssh_id.as_deref().context("Missing ID")?,
            "host.cancel",
            id,
        )?;
        self.reviews.retain(|r| r.id != id);
        self.save(dir)?;
        let mut index = inbox(dir)?;
        index.retain(|p| p.id != id);
        store::save(&dir.join("host-inbox.json"), &index)
    }
}

pub fn manage(dir: &Path, actor: &str, action: &str, id: &str, offset: usize) -> Result<Value> {
    let mut index = inbox(dir)?;
    if action == "host_inbox" {
        let mut rows = Vec::new();
        let mut stale = Vec::new();
        for p in index.iter().skip(offset).take(PAGE * 8) {
            if rows.len() == PAGE {
                break;
            }
            // A transient read or parse error must not hide a live approval
            // from the operator who needs to revoke it.
            let file = super::path(dir, &p.space)?;
            if !file.try_exists()?
                || fs::metadata(file)?
                    .modified()?
                    .elapsed()
                    .is_ok_and(|age| age.as_secs() > super::RETAIN)
            {
                stale.push(p.id.clone());
                continue;
            }
            let w = Workspace::load(dir, &p.space)?;
            let Some(r) = w.reviews.iter().find(|r| {
                r.id == p.id && r.active() && matches!(r.state, State::Pending | State::Approved)
            }) else {
                stale.push(p.id.clone());
                continue;
            };
            rows.push(json!({"review":r,"pc":w.ssh_id,"account":w.owner.as_ref().map(|o|&o.0),"peer":w.peer}));
        }
        if !stale.is_empty() {
            index.retain(|p| !stale.contains(&p.id));
            store::save(&dir.join("host-inbox.json"), &index)?;
        }
        return Ok(json!({"rows":rows,"total":index.len(),"page":PAGE}));
    }
    let p = index
        .iter()
        .find(|p| p.id == id)
        .context("Unknown request")?;
    let mut w = Workspace::load(dir, &p.space)?;
    let i = w
        .reviews
        .iter()
        .position(|r| r.id == id && r.active())
        .context("Expired")?;
    let r = &w.reviews[i];
    let state = match (action, r.state) {
        ("host_approve", State::Pending) => {
            w.requested(dir, &r.host)?;
            accounts::validate(&r.target())?;
            State::Approved
        }
        ("host_decline", State::Pending) => State::Declined,
        ("host_revoke", State::Approved) => State::Revoked,
        _ => bail!("Invalid transition"),
    };
    store::audit(dir, actor, action, id)?;
    w.reviews[i].state = state;
    w.reviews[i].time = store::now();
    w.save(dir)?;
    if state != State::Approved {
        index.retain(|p| p.id != id);
        store::save(&dir.join("host-inbox.json"), &index)?;
    }
    Ok(Value::Null)
}
