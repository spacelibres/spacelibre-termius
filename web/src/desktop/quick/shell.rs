//! A sync ticket can open the terminal UI, never an account or a team session.
use super::{Book, Workspace, accounts, portal, remember, store};
use crate::{accounts::Account, desktop::endpoint, send, storage, terminal::Pool};
use anyhow::{Context, Result, ensure};
use axum::extract::ws::WebSocket;
use serde_json::{Value, json};
use spacelibre_web::Target;
use std::{collections::HashSet, fs, path::Path};

impl Workspace {
    // This public handle is neither a login key nor derived from one. Clearing a
    // space and creating it again must not resurrect an operator's old grants.
    pub(super) fn handle(&mut self, dir: &Path) -> Result<String> {
        if let Some(id) = &self.ssh_id {
            ensure!(id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()));
            return Ok(id.clone());
        }
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
        let id = u128::from_be_bytes(bytes);
        let id = format!("{id:032x}");
        self.ssh_id = Some(id.clone());
        self.save(dir)?;
        Ok(id)
    }

    pub(super) fn personal_grants(&self, dir: &Path) -> Result<Account> {
        let mut access = Account::default();
        let Some(id) = &self.ssh_id else {
            return Ok(access);
        };
        ensure!(id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()));
        let path = dir.join(format!("quick-grants-{id}.json"));
        if path.try_exists()? {
            let grants: Vec<Target> = serde_json::from_slice(&fs::read(path)?)?;
            ensure!(grants.len() <= 100);
            let mut ids = HashSet::new();
            for target in grants {
                accounts::validate(&target)?;
                ensure!(ids.insert(target.id.clone()));
                if self.guest.hosts.iter().any(|h| h.same(&endpoint(&target))) {
                    access.targets.push(target);
                }
            }
        }
        self.personal_targets(&mut access)?;
        Ok(access)
    }

    pub(super) fn approved(&self, dir: &Path) -> Result<Account> {
        let mut access = self.personal_grants(dir)?;
        self.extend(&self.guest, &mut access)?;
        Ok(access)
    }

    fn scope(&mut self, dir: &Path) -> Result<(String, Account)> {
        if let Some((name, digest)) = &self.owner {
            let mut owner = portal::device_owner(dir, name, digest)?;
            if !self.reviews.is_empty() {
                let book = Book::load(&dir.join(format!("records-{name}.json")))?;
                self.extend(&book, &mut owner)?;
            }
            Ok((name.clone(), owner))
        } else {
            // @ is outside the account namespace, even on case-insensitive disks.
            Ok((format!("@pc-{}", self.handle(dir)?), self.approved(dir)?))
        }
    }
}

fn terminal_only(source: Account) -> Account {
    let mut access = Account::default();
    if source.email.is_none() && !source.privileged_session() {
        access.targets = source.targets;
    }
    access
}

pub fn open(
    dir: &Path,
    bearer: &str,
    saved: Option<&str>,
) -> Result<(String, Account, Option<Value>)> {
    let _guard = store::lock(dir)?;
    let mut space = Workspace::from_browser(dir, bearer)?;
    let (name, access) = space.scope(dir)?;
    // Preserve a separately authenticated gateway login only for the same
    // linked user or an existing PC bookmark already granted to that login.
    if let Some((user, account)) = saved.and_then(|t| remember::redeem(dir, t).ok())
        && ((name == user && account.targets.len() == access.targets.len())
            || (space.owner.is_none()
                && access.targets.is_empty()
                && account
                    .targets
                    .iter()
                    .any(|t| space.guest.hosts.iter().any(|h| h.same(&endpoint(t))))))
    {
        return Ok((user, account, None));
    }
    let (access, details) = terminal_view(dir, &space, &name, access, saved, bearer)?;
    Ok((name, access, Some(details)))
}

fn terminal_view(
    dir: &Path,
    space: &Workspace,
    name: &str,
    access: Account,
    saved: Option<&str>,
    bearer: &str,
) -> Result<(Account, Value)> {
    let rows = if space.owner.is_some() {
        let book = Book::load(&dir.join(format!("records-{name}.json")))?;
        book.rows(&access)
    } else {
        space.guest.rows(&access)
    };
    let can_request = access.email.is_none() && !access.privileged_session();
    let admin = super::review::operator(dir, saved).is_some();
    let access = terminal_only(access);
    let blocked = rows
        .into_iter()
        .filter(|r| !access.targets.iter().any(|t| r.host.same(&endpoint(t))))
        .map(|r| r.host)
        .collect::<Vec<_>>();
    Ok((
        access,
        json!({
            "pc":if space.owner.is_none(){space.ssh_id.as_deref()}else{None},
            "binding":super::view_id(bearer),
            "blocked":blocked,
            "canRequest":can_request,
            "operator":admin,
            "reviews":space.active_reviews(),
        }),
    ))
}

fn record(dir: &Path, user: &str, space: &mut Workspace, target: &Target) -> Result<()> {
    let id = target.id.as_str();
    store::audit(dir, user, "terminal.request", id)?;
    if space.owner.is_some() {
        let path = dir.join(format!("records-{user}.json"));
        let mut book = Book::load(&path)?;
        book.record(target);
        store::save(&path, &book)?;
    } else {
        space.guest.record(target);
        space.save(dir)?;
    }
    Ok(())
}

// Only live terminal clients negotiate this extension. Never run the initial
// login selection again: a refresh must not become a full account session.
pub struct Live {
    pub dir: std::path::PathBuf,
    pub bearer: String,
    pub user: String,
    pub saved: Option<String>,
    pub details: Value,
}

impl Live {
    pub async fn sync(
        &mut self,
        ws: &mut WebSocket,
        pool: &mut Pool,
        start: Option<&str>,
    ) -> Result<bool> {
        let known = start.and_then(|id| pool.targets().iter().find(|t| t.id == id).cloned());
        if start.is_some() && known.is_none() {
            return Ok(false);
        }
        let dir = self.dir.clone();
        let token = self.bearer.clone();
        let saved = self.saved.clone();
        let user = self.user.clone();
        let (targets, details, allowed) = storage(move || {
            let _guard = store::lock(&dir)?;
            let mut space = Workspace::from_browser(&dir, &token)?;
            let (name, access) = space.scope(&dir)?;
            ensure!(name == user);
            let (access, details) =
                terminal_view(&dir, &space, &name, access, saved.as_deref(), &token)?;
            let mut allowed = true;
            if let Some(t) = known {
                allowed = access.targets.contains(&t);
                if allowed {
                    record(&dir, &user, &mut space, &t)?;
                }
            }
            Ok((access.targets, details, allowed))
        })
        .await?;
        if self.details != details || pool.targets() != targets {
            self.details = details;
            let closed = pool.replace_targets(targets);
            send(ws,json!({"grants":{"account":self.user,"targets":pool.targets(),"quick":self.details}})).await?;
            for event in closed {
                send(ws, event).await?;
            }
        }
        Ok(allowed)
    }
}

pub fn check(
    dir: &Path,
    bearer: &str,
    user: &str,
    expected: &[Target],
    start: Option<&str>,
) -> Result<()> {
    let _guard = store::lock(dir)?;
    let mut space = Workspace::from_browser(dir, bearer)?;
    let (name, access) = space.scope(dir)?;
    let access = terminal_only(access);
    // A new approval must not interrupt an existing terminal. Removing or
    // changing any target previously handed to this socket still closes it.
    ensure!(
        name == user
            && expected.iter().all(|known| access
                .targets
                .iter()
                .any(|t| t.id == known.id && endpoint(t) == endpoint(known)))
    );
    if let Some(id) = start {
        ensure!(expected.iter().any(|t| t.id == id));
    }
    if let Some(id) = start {
        let target = access
            .targets
            .iter()
            .find(|t| t.id == id)
            .context("grant")?;
        record(dir, user, &mut space, target)?;
    }
    Ok(())
}
