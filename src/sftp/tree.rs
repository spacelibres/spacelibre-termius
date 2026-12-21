//! Scan a bounded tree before creating anything. A retry merges existing
//! directories but only accepts a completed file after a full comparison.
use super::*;

const MAX_ITEMS: usize = 20_000;
const MAX_DEPTH: usize = 48;
const MAX_NAMES: usize = 16 * 1024 * 1024;
#[derive(Clone, Copy)]
enum Side<'a> {
    Disk,
    Sftp(&'a SftpSession),
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Entry {
    Folder,
    File(u64),
}
fn no_conflict() -> &'static str {
    tr("The partial file does not match the source.")
}
impl Side<'_> {
    fn child(&self, parent: &str, name: &str) -> Result<String> {
        match self {
            Self::Disk => {
                let path = Path::new(parent);
                ensure!(path.is_absolute(), tr("Invalid local folder"));
                Ok(path
                    .join(local_leaf(name)?)
                    .to_str()
                    .context(tr("Invalid local folder"))?
                    .to_owned())
            }
            Self::Sftp(_) => join(parent, name),
        }
    }
    async fn entry(&self, path: &str) -> Result<Option<Entry>> {
        let entry = match self {
            Self::Disk => {
                let info = match fs::symlink_metadata(path).await {
                    Ok(m) => m,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                    Err(e) => return Err(e.into()),
                };
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    ensure!(
                        info.file_attributes() & 0x400 == 0,
                        tr("Not a regular file")
                    );
                }
                if info.is_dir() {
                    Entry::Folder
                } else {
                    ensure!(info.is_file(), tr("Not a regular file"));
                    Entry::File(info.len())
                }
            }
            Self::Sftp(s) => {
                let info = match s.symlink_metadata(path).await {
                    Ok(m) => m,
                    Err(russh_sftp::client::error::Error::Status(st))
                        if st.status_code == russh_sftp::protocol::StatusCode::NoSuchFile =>
                    {
                        return Ok(None);
                    }
                    Err(e) => return Err(e.into()),
                };
                ensure!(!info.is_symlink(), tr("Not a regular file"));
                if info.is_dir() {
                    Entry::Folder
                } else {
                    ensure!(info.is_regular(), tr("Not a regular file"));
                    Entry::File(info.size.context(changed())?)
                }
            }
        };
        Ok(Some(entry))
    }
    async fn names(&self, path: &str, left: usize) -> Result<Vec<String>> {
        let mut names = vec![];
        match self {
            Self::Disk => {
                let mut entries = fs::read_dir(path).await?;
                while let Some(e) = entries.next_entry().await? {
                    ensure!(names.len() < left, tr("File too large"));
                    names.push(
                        e.file_name()
                            .into_string()
                            .map_err(|_| anyhow::anyhow!(tr("Invalid local folder")))?,
                    );
                }
            }
            Self::Sftp(s) => {
                for e in s.read_dir(path).await? {
                    let raw = e.file_name();
                    let name = raw.as_str();
                    if !matches!(name, "." | "..") {
                        ensure!(names.len() < left, tr("File too large"));
                        names.push(name.to_owned());
                    }
                }
            }
        }
        names.sort_unstable();
        ensure!(
            names.windows(2).all(|pair| pair[0] != pair[1]),
            no_conflict()
        );
        Ok(names)
    }
    async fn mkdir(&self, path: &str) -> Result<()> {
        match self {
            Self::Disk => fs::create_dir(path).await?,
            Self::Sftp(s) => s.create_dir(path).await?,
        }
        Ok(())
    }
}

struct Item {
    parent: Option<usize>,
    name: String,
    src: String,
    dst: String,
    kind: Entry,
    depth: usize,
}

async fn plan(
    from: Side<'_>,
    to: Side<'_>,
    root: Item,
    batch: u64,
    control: &mut watch::Receiver<Control>,
) -> Result<Vec<Item>> {
    let mut todo = vec![root];
    let mut index = 0;
    let mut stored = 0;
    while index < todo.len() {
        checkpoint(control, batch).await?;
        let current = &todo[index];
        if current.kind == Entry::Folder {
            let src = current.src.clone();
            let dst = current.dst.clone();
            let depth = current.depth + 1;
            ensure!(
                from.entry(&src).await? == Some(Entry::Folder),
                tr("Not a regular file")
            );
            let names = from.names(&src, MAX_ITEMS - todo.len()).await?;
            for name in names {
                checkpoint(control, batch).await?;
                ensure!(depth <= MAX_DEPTH, tr("File too large"));
                let source = from.child(&src, &name)?;
                let target = to.child(&dst, &name)?;
                stored += source.len() + target.len() + name.len();
                ensure!(stored <= MAX_NAMES, tr("File too large"));
                let kind = from.entry(&source).await?.context(changed())?;
                todo.push(Item {
                    parent: Some(index),
                    name,
                    src: source,
                    dst: target,
                    kind,
                    depth,
                });
            }
        }
        index += 1;
    }
    Ok(todo)
}

async fn equal(
    from: Side<'_>,
    to: Side<'_>,
    item: &Item,
    batch: u64,
    size: u64,
    control: &mut watch::Receiver<Control>,
) -> Result<()> {
    let check = CopyPlan {
        batch,
        expected: size,
        offset: None,
        staged: false,
    };
    match (from, to) {
        (Side::Disk, Side::Sftp(b)) => {
            let src = fs::File::open(&item.src).await?;
            let mut dst = b.open(item.dst.as_str()).await?;
            let result = check.verify(src, &mut dst, control).await;
            let closed = dst.close().await;
            result?;
            closed?;
        }
        (Side::Sftp(a), Side::Disk) => {
            let dst = fs::File::open(&item.dst).await?;
            let mut src = a.open(item.src.as_str()).await?;
            let result = check.verify(&mut src, dst, control).await;
            let closed = src.close().await;
            result?;
            closed?;
        }
        (Side::Sftp(a), Side::Sftp(b)) => {
            let mut src = a.open(item.src.as_str()).await?;
            let mut dst = b.open(item.dst.as_str()).await?;
            let result = check.verify(&mut src, &mut dst, control).await;
            let (r, s) = tokio::join!(src.close(), dst.close());
            result?;
            r?;
            s?;
        }
        _ => bail!(tr("Reconnect to SFTP.")),
    }
    Ok(())
}

impl FilePair {
    pub(super) async fn planned_transfer(
        &mut self,
        p: &Value,
        control: &mut watch::Receiver<Control>,
        mut report: impl FnMut(u64),
    ) -> Result<Value> {
        let batch = p["batch"].as_u64().unwrap_or(0);
        let from_right = match (field(p, "action")?, self.peer.is_some()) {
            ("upload", false) => false,
            ("download", false) => true,
            ("copy", true) => p["toPeer"].as_bool().context(tr("Reconnect to SFTP."))?,
            _ => bail!(tr("Reconnect to SFTP.")),
        };
        let left = field(p, "local")?;
        let right = field(p, "remote")?;
        let name = field(p, "name")?;
        let (origin, dest) = if from_right {
            (right, left)
        } else {
            (left, right)
        };
        fn sides(pair: &FilePair, from_right: bool) -> (Side<'_>, Side<'_>) {
            let l = pair
                .peer
                .as_ref()
                .map_or(Side::Disk, |peer| Side::Sftp(&peer.client));
            let r = Side::Sftp(&pair.primary.client);
            if from_right { (r, l) } else { (l, r) }
        }
        let (from, to) = sides(self, from_right);
        let root = Item {
            parent: None,
            src: from.child(origin, name)?,
            dst: to.child(dest, name)?,
            name: name.to_owned(),
            kind: if p["folder"] == true {
                Entry::Folder
            } else {
                Entry::File(p["expectedSize"].as_u64().context(changed())?)
            },
            depth: 0,
        };
        let items = plan(from, to, root, batch, control).await?;
        let mut total = 0u64;
        let merge = p["merge"] == true || p["recover"] == true;
        for item in &items {
            checkpoint(control, batch).await?;
            let (from, to) = sides(self, from_right);
            let mut src = origin;
            let mut dst = dest;
            let mut ancestor = item.parent;
            while let Some(i) = ancestor {
                let parent = &items[i];
                ensure!(
                    from.entry(&parent.src).await? == Some(Entry::Folder)
                        && to.entry(&parent.dst).await? == Some(Entry::Folder),
                    tr("Not a regular file")
                );
                if Some(i) == item.parent {
                    src = &parent.src;
                    dst = &parent.dst;
                }
                ancestor = parent.parent;
            }
            ensure!(from.entry(&item.src).await? == Some(item.kind), changed());
            let existing = to.entry(&item.dst).await?;
            if item.kind == Entry::Folder {
                if existing.is_none() {
                    to.mkdir(&item.dst).await?;
                } else {
                    ensure!(
                        merge && existing == Some(Entry::Folder),
                        "{} · {}",
                        no_conflict(),
                        item.name
                    );
                }
                continue;
            }
            let Entry::File(size) = item.kind else {
                unreachable!()
            };
            let mut req = p.clone();
            req["name"] = json!(item.name);
            req["expectedSize"] = json!(size);
            req["local"] = json!(if from_right { dst } else { src });
            req["remote"] = json!(if from_right { src } else { dst });
            let obj = req.as_object_mut().unwrap();
            for key in ["folder", "resumeAt", "staged"] {
                obj.remove(key);
            }
            if let Some(value) = existing {
                ensure!(
                    merge && value == item.kind,
                    "{} · {}",
                    no_conflict(),
                    item.name
                );
                equal(from, to, item, batch, size, control)
                    .await
                    .with_context(|| item.name.clone())?;
                total = total.checked_add(size).context(changed())?;
                report(total);
                continue;
            } else if merge
                && let Some(Entry::File(n)) = to.entry(&format!("{}{PART}", item.dst)).await?
            {
                req["resumeAt"] = json!(n);
                req["staged"] = json!(true);
            }
            self.single(&req, control, |n| report(total.saturating_add(n)))
                .await
                .with_context(|| item.name.clone())?;
            total = total.checked_add(size).context(changed())?;
            report(total);
        }
        checkpoint(control, batch).await?;
        Ok(json!(total))
    }
}
