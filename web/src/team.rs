use crate::{
    accounts::{Account, Role},
    store,
    terminal::Pool,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spacelibre_web::{Action, Output, Target};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc::SyncSender},
};
use tokio::sync::mpsc::Sender;

#[derive(Default, Serialize, Deserialize)]
pub struct Vault {
    revision: u64,
    data: String,
}

fn vault(
    dir: &Path,
    name: &str,
    account: &Account,
    team: &str,
    update: Option<(u64, String)>,
    after: Option<u64>,
) -> Result<Value> {
    let key = if team.is_empty() {
        format!("user-{name}")
    } else {
        let role = account.teams.get(team).context("membership")?;
        ensure!(update.is_none() || *role == Role::Write);
        format!("team-{team}")
    };
    let file = dir.join(format!("vault-{key}.json"));
    let _lock = store::lock(dir)?;
    let mut current: Vault = if file.try_exists()? {
        serde_json::from_slice(&std::fs::read(&file)?)?
    } else {
        Vault::default()
    };
    if after == Some(current.revision) {
        return Ok(Value::Null);
    }
    if let Some((rev, data)) = update {
        if rev != current.revision {
            return Ok(json!({"conflict":true}));
        }
        use base64::{Engine, engine::general_purpose::STANDARD};
        ensure!(data.len() <= 86000 && STANDARD.decode(&data)?.len() >= 28);
        current = Vault {
            revision: rev.checked_add(1).context("revision")?,
            data,
        };
        store::audit(dir, name, "vault.save", &key)?;
        store::save(&file, &current)?;
    } else {
        store::audit(dir, name, "vault.open", &key)?
    }
    Ok(serde_json::to_value(current)?)
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Portal {
        change: crate::portal::Change,
    },
    Ai {
        prompt: String,
    },
    List,
    Tickets {
        #[serde(default)]
        page: usize,
    },
    Ticket {
        question: String,
        #[serde(default)]
        priority: Option<u8>,
    },
    Queue {
        page: usize,
    },
    UpdateTicket {
        owner: String,
        id: u64,
        change: crate::support::Change,
    },
    Share {
        team: String,
        session: String,
        control: bool,
    },
    Unshare {
        room: String,
    },
    Join {
        room: String,
    },
    Leave {
        room: String,
    },
    Type {
        room: String,
        text: String,
    },
    Sync {
        team: String,
        revision: u64,
    },
    Load {
        team: String,
    },
    Save {
        team: String,
        revision: u64,
        data: String,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub rpc: u32,
    pub request: Request,
}

struct Room {
    owner: String,
    connection: u64,
    session: String,
    epoch: u32,
    team: String,
    target: Target,
    control: bool,
    input: SyncSender<Action>,
    listeners: HashMap<u64, (String, Sender<Value>)>,
}
impl Room {
    fn access(&self, user: &Account) -> Option<bool> {
        let role = user.teams.get(&self.team)?;
        user.targets
            .iter()
            .any(|t| {
                t.address == self.target.address
                    && t.port == self.target.port
                    && t.user == self.target.user
            })
            .then_some(self.control && *role == Role::Write)
    }
}
#[derive(Default, Clone)]
pub struct Hub(Arc<Mutex<HashMap<String, Room>>>);

pub struct Peer {
    pub name: String,
    pub account: Account,
    pub dir: PathBuf,
    pub id: u64,
    pub tx: Sender<Value>,
    pub hub: Hub,
}

fn close(room: &mut Room, key: &str) {
    for (_, tx) in room.listeners.values() {
        let _ = tx.try_send(json!({"room":key,"closed":true}));
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        if let Ok(mut rooms) = self.hub.0.lock() {
            rooms.retain(|key, room| {
                room.listeners.remove(&self.id);
                if room.connection == self.id {
                    close(room, key);
                    false
                } else {
                    true
                }
            });
        }
        let _ = store::audit(&self.dir, &self.name, "logout", &self.id.to_string());
    }
}
impl Peer {
    pub fn forward(&self, event: &Output) {
        let mut rooms = self.hub.0.lock().unwrap();
        for (key, r) in rooms.iter_mut() {
            if r.connection == self.id && event.session == r.session && event.epoch == r.epoch {
                let msg = json!({"room":key,"chunk":event.chunk,"closed":event.ended.is_some()});
                r.listeners
                    .retain(|_, (_, tx)| tx.try_send(msg.clone()).is_ok());
            }
        }
    }
    pub fn prune(&self, pool: &Pool) {
        self.hub.0.lock().unwrap().retain(|key, r| {
            if r.connection != self.id || pool.live(&r.session, r.epoch) {
                true
            } else {
                close(r, key);
                false
            }
        })
    }
    pub fn call(&self, pool: &Pool, request: Request) -> Result<Value> {
        let user = &self.account;
        let audit =
            |event: &str, resource: &str| store::audit(&self.dir, &self.name, event, resource);
        match request {
            Request::Portal { change } => {
                return crate::portal::command(&self.dir, &self.name, user, change);
            }
            Request::Tickets { page } => {
                return crate::support::user(&self.dir, &self.name, None, page);
            }
            Request::Ticket { question, priority } => {
                return crate::support::user(
                    &self.dir,
                    &self.name,
                    Some((question, priority.unwrap_or(2))),
                    0,
                );
            }
            Request::Queue { page } => return crate::support::queue(&self.dir, &self.name, page),
            Request::UpdateTicket { owner, id, change } => {
                crate::support::update(&self.dir, &self.name, &owner, id, change)?;
                return Ok(Value::Null);
            }
            Request::Load { team } => return vault(&self.dir, &self.name, user, &team, None, None),
            Request::Sync { team, revision } => {
                return vault(&self.dir, &self.name, user, &team, None, Some(revision));
            }
            Request::Save {
                team,
                revision,
                data,
            } => {
                return vault(
                    &self.dir,
                    &self.name,
                    user,
                    &team,
                    Some((revision, data)),
                    None,
                );
            }
            _ => (),
        }
        let mut rooms = self.hub.0.lock().unwrap();
        match request {
            Request::List => {
                let mut list = Vec::new();
                for (id, r) in rooms.iter() {
                    let Some(control) = r.access(user) else {
                        continue;
                    };
                    let mine = r.connection == self.id;
                    let viewers = if mine {
                        r.listeners
                            .values()
                            .map(|(name, _)| name)
                            .collect::<Vec<_>>()
                    } else {
                        vec![]
                    };
                    let session = if mine { r.session.as_str() } else { "" };
                    list.push(
                        json!({"id":id,"team":r.team,"owner":r.owner,"control":control,
                         "mine":mine,"joined":r.listeners.contains_key(&self.id),"session":session,"target":r.target.name,"viewers":viewers}),
                    );
                }
                return Ok(json!(list));
            }
            Request::Share {
                team,
                session,
                control,
            } => {
                ensure!(user.teams.get(&team) == Some(&Role::Write));
                let (epoch, target, input) = pool.share(&session).context("inactive")?;
                ensure!(
                    !rooms
                        .values()
                        .any(|r| r.connection == self.id && r.session == session)
                );
                let mut bytes = [0u8; 16];
                getrandom::fill(&mut bytes).map_err(|_| anyhow::anyhow!("random"))?;
                let key = format!("{:032x}", u128::from_be_bytes(bytes));
                audit(
                    if control {
                        "share.control"
                    } else {
                        "share.view"
                    },
                    &format!("{team}/{}/{key}", target.id),
                )?;
                rooms.insert(
                    key.clone(),
                    Room {
                        owner: self.name.clone(),
                        connection: self.id,
                        team,
                        session,
                        epoch,
                        target,
                        control,
                        input,
                        listeners: Default::default(),
                    },
                );
                return Ok(json!(key));
            }
            Request::Unshare { room } => {
                ensure!(rooms.get(&room).is_some_and(|r| r.connection == self.id));
                audit("share.stop", &room)?;
                close(&mut rooms.remove(&room).unwrap(), &room);
            }
            Request::Join { room } => {
                let r = rooms.get_mut(&room).context("unknown")?;
                ensure!(r.connection != self.id);
                let can_type = r.access(user).context("no permission")?;
                audit("share.join", &room)?;
                r.listeners
                    .insert(self.id, (self.name.clone(), self.tx.clone()));
                return Ok(json!(can_type));
            }
            Request::Leave { room } => {
                if let Some(r) = rooms.get_mut(&room)
                    && r.listeners.remove(&self.id).is_some()
                {
                    audit("share.leave", &room)?
                }
            }
            Request::Type { room, text } => {
                let r = rooms.get(&room).context("unknown")?;
                ensure!(
                    r.listeners.contains_key(&self.id)
                        && r.access(user) == Some(true)
                        && text.len() <= 16384
                );
                r.input
                    .try_send(Action::Input { text })
                    .map_err(|_| anyhow::anyhow!("busy"))?;
            }
            _ => bail!("unknown"),
        }
        Ok(Value::Null)
    }
}
