//! The server browsed (steps 2 and 3): one session held on its pool while the wizard
//! browses, its requests down a channel and its replies back as messages; the listing, the
//! tree and what's left out of it.

use super::*;

/// What the browsing session is asked.
#[derive(Debug)]
pub enum Request {
    Home,
    List(String),
    /// A folder's folders, to complete the typed path (never waited for: no spinner).
    Folders(String),
    /// The server's accounts, and those of the project's folder (absolute).
    Accounts(String),
}
/// What it answers.
#[derive(Debug)]
pub enum Reply {
    Home(Result<String, RemoteError>),
    Listed(String, Result<Vec<RemoteEntry>, RemoteError>),
    /// A folder's folders (their names); one that can't be listed has none.
    Folders(String, Vec<String>),
    Accounts(ServerAccounts),
}
/// The server's accounts for the lists, and the project folder's owner and group.
#[derive(Debug, Default, Clone)]
pub struct ServerAccounts {
    pub accounts: Accounts,
    pub project: Option<Properties>,
}
/// What the browsing session reads for the lists: the accounts, and those the project's
/// folder (`dir`, from the server's root) has (added: the lists may lack them).
pub fn read_accounts(fs: &mut dyn RemoteFs, dir: &str) -> ServerAccounts {
    let relative = dir.trim_start_matches('/').to_owned();
    let project = fs.properties(&[relative]).ok().and_then(|p| p.into_iter().next().flatten());
    let owner = project.as_ref().and_then(|p| p.owner.clone());
    let group = project.as_ref().and_then(|p| p.group.clone());
    let accounts = fs.accounts().unwrap_or_default().with_seen(owner.iter(), group.iter());
    ServerAccounts { accounts, project }
}
pub use remote_projects_domain::paths::{folder_key, join, parent};
/// The names of a listing's folders.
pub fn names(listing: &[RemoteEntry]) -> Vec<String> {
    listing
        .iter()
        .filter(|e| e.is_dir)
        .filter_map(|e| e.path.rsplit('/').next().map(str::to_owned))
        .collect()
}
/// The browsing session: requests answered in order on one connection (made again if it
/// dropped), until the wizard lets the channel go or isn't there any more (`tell` refused).
fn browse(
    connector: &dyn Connector,
    requests: &std::sync::mpsc::Receiver<Request>,
    tell: &dyn Fn(Reply) -> bool,
) {
    let mut fs: Option<Box<dyn RemoteFs>> = None;
    for request in requests {
        let mut attempt = || {
            if fs.is_none() {
                fs = Some(connector.connect()?);
            }
            let Some(session) = fs.as_mut() else { return Err(RemoteError::TimedOut) };
            match &request {
                Request::Home => session.home().map(|h| Reply::Home(Ok(h))),
                Request::List(dir) => {
                    let relative = dir.trim_start_matches('/').to_owned();
                    session.list(&relative).map(|l| Reply::Listed(dir.clone(), Ok(l)))
                }
                Request::Folders(dir) => {
                    let relative = dir.trim_start_matches('/').to_owned();
                    session.list(&relative).map(|l| Reply::Folders(dir.clone(), names(&l)))
                }
                Request::Accounts(dir) => Ok(Reply::Accounts(read_accounts(session.as_mut(), dir))),
            }
        };
        let reply = match attempt() {
            Ok(reply) => reply,
            Err(e) => {
                if e.is_transient() {
                    fs = None;
                }
                match &request {
                    Request::Home => Reply::Home(Err(e)),
                    Request::List(dir) => Reply::Listed(dir.clone(), Err(e)),
                    Request::Folders(dir) => Reply::Folders(dir.clone(), Vec::new()),
                    Request::Accounts(_) => Reply::Accounts(ServerAccounts::default()),
                }
            }
        };
        if !tell(reply) {
            break;
        }
    }
}

impl Wizard {
    /// `request` asked of the browsing session (one being opened: once it is).
    pub(super) fn ask(&mut self, write: &mut Write, request: Request) {
        let waited = !matches!(request, Request::Folders(_) | Request::Accounts(_));
        match &self.session {
            Some(tx) if self.opening.is_none() => {
                if tx.send(request).is_err() {
                    return;
                }
            }
            _ if self.opening.is_some() => self.queued.push(request),
            _ => return,
        }
        if waited {
            self.waiting.update(write, |n| *n += 1);
        }
    }
    /// The browsing session closed (a new one when it signs in again).
    pub(super) fn close_session(&mut self, write: &mut Write) {
        self.session = None;
        self.opening = None;
        self.queued.clear();
        self.waiting.set_if_changed(write, 0);
    }
    /// Step 2: goes into `dir` (absolute).
    pub(super) fn go(&mut self, write: &mut Write, dir: String) {
        self.fill(write, vec![(Field::Path, dir.clone())]);
        self.current.set(write, dir.clone());
        self.listing.set(write, Vec::new());
        self.ask(write, Request::List(dir));
    }
    pub(super) fn choose(&mut self, write: &mut Write) {
        // Editing, the same folder again: its exclusions stay.
        let current = self.current.get().clone();
        let same = self.editing.get().is_some() && *self.root.get() == current;
        self.root.set(write, current);
        self.step.set(write, Step::Contents);
        self.tree.set(write, Vec::new());
        if !same {
            self.excluded.set(write, BTreeSet::new());
        }
        let typed = *self.typed.get();
        if !typed.name {
            let root = self.root.get();
            let name = root.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_owned();
            let mut texts = vec![(Field::Name, name.clone())];
            if !typed.label {
                texts.push((Field::Label, name.clone()));
            }
            if !typed.local {
                texts.push((Field::Local, default_local(&name)));
            }
            self.fill(write, texts);
        }
        let root = self.root.get().clone();
        self.ask(write, Request::List(root.clone()));
        if self.owners_changeable() {
            self.server_accounts.set(write, None);
            self.ask(write, Request::Accounts(root));
        }
    }
    pub(super) fn toggle(&mut self, write: &mut Write, i: usize) {
        let Some(node) = self.tree.get().get(i) else { return };
        let path = node.path.clone();
        if self.excluded.get().contains(&path) {
            self.excluded.update(write, |e| {
                e.remove(&path);
            });
            return;
        }
        // Left out by a folder above: that one decides.
        if self.is_excluded(&path) {
            return;
        }
        // What was excluded inside goes with it.
        self.excluded.update(write, |e| {
            e.retain(|x| !x.starts_with(&format!("{path}/")));
            e.insert(path);
        });
    }
    pub(super) fn expand(&mut self, write: &mut Write, i: usize) {
        let Some(node) = self.tree.get().get(i) else { return };
        if !node.is_dir {
            return;
        }
        let (path, expanded, loaded, depth) =
            (node.path.clone(), !node.expanded, node.loaded, node.depth);
        self.tree.update(write, |tree| {
            tree[i].expanded = expanded;
            if !expanded {
                // Its rows go (they come back when it opens again).
                let end = tree[i + 1..]
                    .iter()
                    .position(|n| n.depth <= depth)
                    .map_or(tree.len(), |p| i + 1 + p);
                tree.drain(i + 1..end);
                tree[i].loaded = false;
            }
        });
        if expanded && !loaded {
            let dir = self.absolute(&path);
            self.ask(write, Request::List(dir));
        }
    }
    /// A listing for the tree: its rows under their folder.
    pub(crate) fn place_listing(
        &mut self,
        write: &mut Write,
        dir: &str,
        entries: Vec<RemoteEntry>,
    ) {
        let root = self.root.get().clone();
        let relative =
            dir.strip_prefix(root.as_str()).unwrap_or("").trim_start_matches('/').to_owned();
        let (at, depth) = if relative.is_empty() {
            (0, 0)
        } else {
            let Some(i) = self.tree.get().iter().position(|n| n.path == relative) else { return };
            (i + 1, self.tree.get()[i].depth + 1)
        };
        let mut rows: Vec<Node> = entries
            .into_iter()
            .filter_map(|e| {
                let name = e.path.rsplit('/').next()?.to_owned();
                // The project's data and git's folder never travel: not shown.
                (name != ".git" && name != kernel::brand::PROJECT_DIR).then(|| Node {
                    path: if relative.is_empty() { name } else { format!("{relative}/{name}") },
                    is_dir: e.is_dir,
                    depth,
                    expanded: false,
                    loaded: false,
                })
            })
            .collect();
        // Folders first, then by name.
        rows.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
        });
        self.tree.update(write, |tree| {
            if relative.is_empty() {
                tree.clear();
            } else {
                tree[at - 1].loaded = true;
            }
            tree.splice(at..at, rows);
        });
    }
    pub(super) fn failed(&mut self, write: &mut Write, e: RemoteError) {
        self.testing.set_if_changed(write, false);
        match e {
            // An unknown server: its fingerprint, to trust.
            RemoteError::HostKey(f) if !f.starts_with("changed") => {
                self.say(write, t("remote.unknown_server"), Said::Neutral);
                self.unknown.set(write, Some(f));
                self.close_session(write);
            }
            other => self.say(write, explain(&other), Said::Danger),
        }
    }
    pub(super) fn browsed(&mut self, write: &mut Write, reply: Reply) {
        // Completions are never waited for.
        if !matches!(reply, Reply::Folders(..) | Reply::Accounts(_)) {
            self.waiting.update(write, |n| *n = n.saturating_sub(1));
        }
        match reply {
            // Testing: signed in, said so (the step stays; the session kept to browse).
            Reply::Home(Ok(_)) if *self.testing.get() => {
                self.testing.set(write, false);
                self.say(write, t("remote.test_ok"), Said::Success);
            }
            Reply::Home(Ok(home)) => {
                self.status.set(write, None);
                self.step.set(write, Step::Folder);
                // Editing: from the saved folder.
                let start =
                    if self.editing.get().is_some() { self.root.get().clone() } else { home };
                self.go(write, start);
            }
            Reply::Listed(dir, Ok(entries))
                if *self.step.get() == Step::Folder && dir == *self.current.get() =>
            {
                let mut entries = entries;
                entries.sort_by(|a, b| {
                    b.is_dir
                        .cmp(&a.is_dir)
                        .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
                });
                // Its folders complete a path typed in it, without asking again.
                let folders = names(&entries);
                self.server_folders.update(write, |f| {
                    f.insert(folder_key(&dir), Some(folders));
                });
                self.listing.set(write, entries);
            }
            Reply::Folders(dir, folders) => {
                self.server_folders.update(write, |f| {
                    f.insert(folder_key(&dir), Some(folders));
                });
            }
            Reply::Accounts(read) => self.server_accounts.set(write, Some(read)),
            Reply::Listed(dir, Ok(entries)) if *self.step.get() == Step::Contents => {
                self.place_listing(write, &dir, entries);
            }
            Reply::Listed(_, Ok(_)) => {}
            Reply::Home(Err(e)) | Reply::Listed(_, Err(e)) => self.failed(write, e),
        }
    }
    /// Opens the browsing session asked (on its pool, held while it browses), and sends it
    /// what waited for it.
    pub(super) fn open_session(&mut self, run: &mut Effects<'_, WizardMessage>) {
        let (Some(connector), Some(inbox)) = (self.opening.take(), self.inbox.clone()) else {
            return;
        };
        // a stream: the wizard's requests to the server, while it browses.
        let (tx, requests) = std::sync::mpsc::channel::<Request>();
        for request in std::mem::take(&mut self.queued) {
            let _ = tx.send(request);
        }
        self.session = Some(tx);
        let number = self.sessions;
        self.started += 1;
        let job = move || {
            browse(connector.as_ref(), &requests, &|reply| {
                inbox.send(WizardMessage::Browsed(number, reply))
            });
            WizardMessage::SessionEnded
        };
        // A session that fell ends as one that closed.
        let gave = WizardMessage::SessionEnded;
        run.start_kept_or(Work::on(BROWSE), ("session", self.started), (job, gave));
    }
}
