//! "Open Remote Project…" as a model (the component rule): the wizard's step, the choices
//! made on its form, what the server said (its fingerprint, its folders, its accounts), the
//! folder chosen and what's left out of it, the connection being edited, and the work going
//! on — signing in, browsing, downloading, saving, reading the kept password, the local
//! folders that complete a typed path.
//!
//! What the user does is a message; the text fields stay the view's controls, and their
//! values come with the message that needs them ([`Form`]). Browsing keeps one session open
//! on the `remote-browse` pool for as long as the wizard browses: its requests go down a
//! channel, its replies come back as messages. The download and the save are writes: they
//! run to their end even if the wizard closes first.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;

use i18n::{t, tr};
use kernel::work::Work;
use reactive::{Effects, Inbox, Model, Tracked, Write};
use remote::application::{Connector, RemoteFs};
use remote::properties::{Accounts, Properties};
use remote::{
    Auth, Connection, Mode, Protocol, RemoteEntry, RemoteError, SavedIn, Secret, SecretStore,
    SecretsIn, WriteAs,
};

use crate::config::{self, Saved};
use crate::session;

mod browse;
mod form;
mod steps;

pub use browse::{Reply, Request, ServerAccounts, join, parent};
pub use form::{Form, Invalid};

/// The pools its work runs on: the browsing session (held while it browses), the download,
/// the save and the kept password, the local folders.
const BROWSE: &str = "remote-browse";
const DOWNLOAD: &str = "remote-download";
const SAVE: &str = "remote-save";
const SECRET: &str = "remote-secret";
const SUGGEST: &str = "remote-suggest";

/// How the form reaches a server (the real connectors; a test's fake).
pub(crate) type Connectors = fn(&Saved, Option<Secret>, Option<String>) -> Arc<dyn Connector>;
/// Where a connection's secret is kept (the keychain, the vault; a test's memory).
pub(crate) type Stores = fn(&Saved) -> Arc<dyn SecretStore>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Connection,
    Folder,
    Contents,
}

/// The wizard's text fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Host,
    Port,
    User,
    Secret,
    Key,
    /// The project's name (its local folder follows it).
    Name,
    /// The connection's name (the project's, unless typed).
    Label,
    Local,
    /// Step 2: the server's folder, typed to go there.
    Path,
}

pub const FIELDS: [Field; 9] = [
    Field::Host,
    Field::Port,
    Field::User,
    Field::Secret,
    Field::Key,
    Field::Name,
    Field::Label,
    Field::Local,
    Field::Path,
];

pub const PROTOCOLS: [Protocol; 4] = [
    Protocol::Sftp,
    Protocol::Ftp,
    Protocol::Ftps { implicit: false },
    Protocol::Ftps { implicit: true },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthKind {
    Password,
    Key,
    Agent,
}

/// How what's said in the footer reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Neutral,
    Success,
    Danger,
}

/// A row of the project's tree (step 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Relative to the chosen folder, with `/`.
    pub path: String,
    pub is_dir: bool,
    pub depth: usize,
    pub expanded: bool,
    pub loaded: bool,
}

/// What the download reports.
pub type Downloaded = Result<(PathBuf, usize, usize), Failure>;

/// Why the download stopped.
#[derive(Debug)]
pub enum Failure {
    Remote(RemoteError),
    /// The secret couldn't be kept (the keychain, the vault).
    Secret(String),
    /// The connection couldn't be saved.
    Save(String),
}

impl From<RemoteError> for Failure {
    fn from(e: RemoteError) -> Self {
        Self::Remote(e)
    }
}

/// What keeping an edited connection reports: it, with its new secret — or why not.
pub type Kept = Result<(Saved, Option<Secret>), config::Unsaved>;

/// What went wrong, for the user (the server's own words after it).
pub(crate) fn explain(e: &RemoteError) -> String {
    match e {
        RemoteError::Connect(why) => tr!("remote.error_connect", reason = why.as_str()),
        RemoteError::Auth(why) => tr!("remote.error_auth", reason = why.as_str()),
        RemoteError::HostKey(why) => tr!("remote.error_host_key", reason = why.as_str()),
        RemoteError::NotFound(path) => tr!("remote.error_not_found", path = path.as_str()),
        RemoteError::Server(why) => tr!("remote.error_server", reason = why.as_str()),
        RemoteError::TimedOut => t("remote.error_timeout"),
        RemoteError::Cancelled => t("remote.error_cancelled"),
    }
}

/// What the wizard ends with (once): closed (saved), or the local copy opened as the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Closed,
    Opened(PathBuf),
}

/// Which of the fields that follow one another were typed (else they follow).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Typed {
    pub local: bool,
    pub name: bool,
    pub label: bool,
}

/// The form's choices (not its texts).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    pub protocol: Protocol,
    pub auth: AuthKind,
    pub mode: Mode,
    /// Uploads / downloads at once (`None`: the global settings).
    pub uploads: Option<usize>,
    pub downloads: Option<usize>,
    /// Moves and deletions made here go to the server too.
    pub moves: bool,
    /// A save uploads at once.
    pub auto_upload: bool,
    pub saved_in: SavedIn,
    pub secrets_in: SecretsIn,
    pub write_as: WriteAs,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            protocol: Protocol::Sftp,
            auth: AuthKind::Password,
            mode: Mode::Mirror,
            uploads: None,
            downloads: None,
            moves: false,
            auto_upload: true,
            saved_in: SavedIn::Project,
            secrets_in: SecretsIn::Keychain,
            write_as: WriteAs::Server,
        }
    }
}

/// The wizard's state.
pub struct Wizard {
    /// The local folders (the domain's port), to suggest one while a path is typed.
    folders: remote_projects_domain::Folders,
    pub step: Tracked<Step>,
    pub choices: Tracked<Choices>,
    pub typed: Tracked<Typed>,
    pub status: Tracked<Option<(String, Said)>>,
    /// The field the last check found wrong (outlined until it's typed in).
    pub invalid: Tracked<Option<Field>>,
    /// An unknown server's fingerprint, waiting to be trusted; the one trusted.
    pub unknown: Tracked<Option<String>>,
    accepted: Option<String>,
    /// Requests asked of the browsing session not answered yet; signing in only to test.
    pub waiting: Tracked<usize>,
    pub testing: Tracked<bool>,
    /// Step 2: where we are on the server, and what's there.
    pub current: Tracked<String>,
    pub listing: Tracked<Vec<RemoteEntry>>,
    /// Step 3: the chosen folder, its tree, what's left out.
    pub root: Tracked<String>,
    pub tree: Tracked<Vec<Node>>,
    pub excluded: Tracked<BTreeSet<String>>,
    /// Step 2: the server's folders already read, by folder (`None`: asked, not answered).
    pub server_folders: Tracked<HashMap<String, Option<Vec<String>>>>,
    /// The server's accounts (`None`: being read).
    pub server_accounts: Tracked<Option<ServerAccounts>>,
    /// Editing this saved connection (else making a new one).
    pub editing: Tracked<Option<Saved>>,
    /// The texts the view puts in its fields (a name followed, a protocol's port, what's
    /// kept prefilled): its stamp says when.
    pub fills: Tracked<Vec<(Field, String)>>,
    /// The local folders read for a typed path: that text, and what completes it.
    pub local_folders: Tracked<Option<(String, Vec<String>)>>,
    /// Editing: the kept password, once read (the view puts it in its field if that's still
    /// empty).
    pub kept: Tracked<Option<Secret>>,
    /// How it ended (once).
    pub ended: Tracked<Option<Ended>>,
    /// The download's files done and in all (written by it, read when drawn).
    pub progress: Arc<(AtomicUsize, AtomicUsize)>,
    downloading: bool,
    saving: bool,
    /// Editing: the kept password being read; the local folders being looked at.
    reading: bool,
    looking: bool,
    /// The new connection's identity (UUID v4, made once: its secret is kept under it).
    connection_id: String,
    /// Editing: the kept password as read (while it's the field's text, it's the one kept).
    kept_secret: Option<Secret>,
    /// The browsing session: its requests, its number (a reply from an older one is let go),
    /// one to open (with its connector), the requests waiting for it to open.
    session: Option<Sender<Request>>,
    sessions: u64,
    opening: Option<Arc<dyn Connector>>,
    queued: Vec<Request>,
    /// The work asked and not started yet: a download, a save, a look at the kept password,
    /// a look at the local folders.
    asked: Asked,
    cancel: Arc<AtomicBool>,
    started: u64,
    /// Where it sends what comes back from its own threads, and who it wakes as a download
    /// goes (its progress is read when drawn).
    inbox: Option<Inbox<WizardMessage>>,
    wake: kernel::WakeSlot,
    connectors: Connectors,
    stores: Stores,
}

/// The work asked, waiting for the effects.
#[derive(Default)]
struct Asked {
    download: Option<(Saved, Option<Secret>)>,
    save: Option<(Saved, Saved, Option<Secret>)>,
    secret: Option<Saved>,
    folders: Option<String>,
    /// Something was asked (the effects run once something moved).
    count: Tracked<u64>,
}

impl std::fmt::Debug for Wizard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the secret.
        f.debug_struct("Wizard").field("step", self.step.get()).finish_non_exhaustive()
    }
}

impl Default for Wizard {
    fn default() -> Self {
        Self::with(session::connector, config::secret_store)
    }
}

impl Wizard {
    /// Protocol `index` chosen: the port follows unless one was typed (`port`), and only SFTP
    /// signs in with a key.
    fn choose_protocol(&mut self, write: &mut Write, (index, port): (usize, &str)) {
        let Some(protocol) = PROTOCOLS.get(index).copied() else { return };
        let before = self.choices.get().protocol;
        if port.trim().is_empty() || port.trim() == before.default_port().to_string() {
            self.fill(write, vec![(Field::Port, protocol.default_port().to_string())]);
        }
        self.choices.update(write, |c| {
            c.protocol = protocol;
            if protocol != Protocol::Sftp {
                c.auth = AuthKind::Password;
            }
        });
    }

    /// Who the files written belong to: the server's way, the project's, or chosen (what was
    /// chosen kept).
    fn choose_write_as(&mut self, write: &mut Write, i: usize) {
        self.choices.update(write, |c| {
            c.write_as = match i {
                0 => WriteAs::Server,
                1 => WriteAs::Project,
                _ => match &c.write_as {
                    chosen @ WriteAs::Chosen { .. } => chosen.clone(),
                    _ => WriteAs::Chosen { owner: None, group: None },
                },
            };
        });
    }

    /// The owner (or the group) chosen for the files written.
    fn choose_account(
        &mut self,
        write: &mut Write,
        (is_owner, chosen): (bool, Option<remote::properties::Principal>),
    ) {
        self.choices.update(write, |c| {
            if let WriteAs::Chosen { owner, group } = &mut c.write_as {
                if is_owner {
                    *owner = chosen;
                } else {
                    *group = chosen;
                }
            }
        });
    }

    /// A server folder's folders asked for, once.
    fn ask_folders(&mut self, write: &mut Write, dir: String) {
        if self.server_folders.get().contains_key(&dir) {
            return;
        }
        self.server_folders.update(write, |f| {
            f.insert(dir.clone(), None);
        });
        self.ask(write, Request::Folders(dir));
    }
    /// The wizard reading the local folders through `folders`.
    pub fn with_folders(mut self, folders: remote_projects_domain::Folders) -> Self {
        self.folders = folders;
        self
    }
}

impl Drop for Wizard {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// What a test puts in the wizard to start from.
#[cfg(test)]
pub type Seed = Box<dyn FnOnce(&mut Wizard, &mut Write) + Send>;

/// What changes the wizard.
pub enum WizardMessage {
    /// Where its threads send what they find, and who to wake as a download goes (given
    /// once, by its view).
    Wire(Inbox<WizardMessage>, kernel::WakeSlot),
    /// `saved` edited: the form prefilled with it (the password read in the background).
    Edit(Saved),
    /// A protocol chosen (`port`: the port as typed: it follows unless one was typed).
    Protocol {
        index: usize,
        port: String,
    },
    Auth(AuthKind),
    SavedIn(SavedIn),
    SecretsIn(SecretsIn),
    Mode(Mode),
    Uploads(Option<usize>),
    Downloads(Option<usize>),
    ToggleMoves,
    ToggleAutoUpload,
    /// Who files written belong to: a pill (0 the server's way, 1 the project's, 2 chosen).
    WriteAsKind(usize),
    /// The owner (`owner: true`) or the group chosen from the server's accounts (`None`:
    /// as the server makes it).
    Account {
        owner: bool,
        chosen: Option<remote::properties::Principal>,
    },
    /// `field` typed in (`form`: every field now).
    Edited(Field, Form),
    /// The local folder chosen in the system's picker.
    Picked(String),
    /// Step 1 → 2 (or, editing, a test that stays): signs in with what's typed.
    SignIn {
        form: Form,
        test: bool,
    },
    /// Step 2: goes into `dir` (absolute).
    Go(String),
    /// Step 2 → 3: the folder shown chosen (the names follow it unless typed).
    Choose,
    /// Step 3: row `i`'s checkbox, its folder opened or closed; an exclusion taken back.
    Toggle(usize),
    Expand(usize),
    Unexclude(usize),
    /// The server's folders asked, to complete the path typed in step 2 (`dir` a key).
    Folders(String),
    /// Everything (but what's left out) downloaded, the connection saved.
    Connect(Form),
    /// Editing: the connection kept as typed.
    Save(Form),
    Back,
    /// What's going on stopped (the wizard stays).
    Stop,
    /// What came back.
    Browsed(u64, Reply),
    Downloaded(Downloaded),
    Kept(Kept),
    SecretRead(Option<Secret>),
    /// The browsing session ended (let go, or the server gone).
    SessionEnded,
    FoldersRead(String, Vec<String>),
    /// A test's fakes to reach the server and keep its secret.
    #[cfg(test)]
    Ports(Connectors, Stores),
    /// What a test starts from, put as it says.
    #[cfg(test)]
    Seed(Seed),
}

impl std::fmt::Debug for WizardMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never a password typed or kept.
        f.write_str("WizardMessage")
    }
}

/// `My Shop!` → `my-shop`.
pub fn slug(name: &str) -> String {
    kernel::Text::of(name).slug("-").or("remote").into_string()
}

/// Where a connection's local copy goes by default.
pub fn default_local(name: &str) -> String {
    dirs::home_dir()
        .map(|h| h.join("remote-projects").join(slug(name)))
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl Wizard {
    /// A wizard reaching servers with `connectors` and keeping secrets in `stores`.
    pub(crate) fn with(connectors: Connectors, stores: Stores) -> Self {
        Self {
            step: Tracked::new(Step::Connection),
            choices: Tracked::default(),
            typed: Tracked::default(),
            status: Tracked::default(),
            invalid: Tracked::default(),
            unknown: Tracked::default(),
            accepted: None,
            waiting: Tracked::default(),
            testing: Tracked::default(),
            current: Tracked::default(),
            listing: Tracked::default(),
            root: Tracked::default(),
            tree: Tracked::default(),
            excluded: Tracked::default(),
            server_folders: Tracked::default(),
            server_accounts: Tracked::default(),
            editing: Tracked::default(),
            fills: Tracked::default(),
            local_folders: Tracked::default(),
            kept: Tracked::default(),
            ended: Tracked::default(),
            progress: Arc::default(),
            downloading: false,
            saving: false,
            reading: false,
            looking: false,
            connection_id: uuid::Uuid::new_v4().to_string(),
            kept_secret: None,
            session: None,
            sessions: 0,
            opening: None,
            queued: Vec::new(),
            asked: Asked::default(),
            cancel: Arc::default(),
            started: 0,
            inbox: None,
            folders: remote_projects_domain::Folders::default(),
            wake: kernel::WakeSlot::default(),
            connectors,
            stores,
        }
    }

    /// A test's session: its requests go down `tx` (its number returned, for its replies).
    #[cfg(test)]
    pub(crate) fn attach_session(&mut self, tx: Sender<Request>) {
        self.session = Some(tx);
        self.opening = None;
    }

    /// The browsing session's number (a test's replies carry it).
    #[cfg(test)]
    pub(crate) fn session_number(&self) -> u64 {
        self.sessions
    }

    /// Connecting, listing, downloading or saving.
    pub fn busy(&self) -> bool {
        *self.waiting.get() > 0 || self.downloading || self.saving
    }

    /// A download is going.
    pub fn downloading(&self) -> bool {
        self.downloading
    }

    /// The edited connection is being kept.
    #[cfg(test)]
    pub fn saving(&self) -> bool {
        self.saving
    }

    /// The local folders completing a typed path are being looked at.
    #[cfg(test)]
    pub fn looking_folders(&self) -> bool {
        self.looking || self.asked.folders.is_some()
    }

    /// Editing: the kept password is being read.
    pub fn reading_secret(&self) -> bool {
        self.reading || self.asked.secret.is_some()
    }

    /// Owners can be changed over this protocol.
    pub fn owners_changeable(&self) -> bool {
        self.choices.get().protocol == Protocol::Sftp
    }

    /// `field` is one of the current step's (a key's path only with a key, no secret with
    /// the agent).
    pub fn in_step(&self, field: Field) -> bool {
        let auth = self.choices.get().auth;
        match self.step.get() {
            Step::Connection => match field {
                Field::Host | Field::Port | Field::User => true,
                Field::Key => auth == AuthKind::Key,
                Field::Secret => auth != AuthKind::Agent,
                _ => false,
            },
            Step::Folder => field == Field::Path,
            // Editing: the project's folder (its name and local copy) stays.
            Step::Contents if self.editing.get().is_some() => field == Field::Label,
            Step::Contents => matches!(field, Field::Name | Field::Label | Field::Local),
        }
    }

    /// A tree path's absolute place on the server.
    pub fn absolute(&self, relative: &str) -> String {
        let root = self.root.get();
        if relative.is_empty() { root.clone() } else { join(root, relative) }
    }

    /// `path` (relative) is left out: it or a folder above it is.
    pub fn is_excluded(&self, path: &str) -> bool {
        self.excluded
            .get()
            .iter()
            .any(|e| path == e || path.strip_prefix(e.as_str()).is_some_and(|r| r.starts_with('/')))
    }

    /// Exclusions with their full paths on the server.
    pub fn exclusions(&self) -> Vec<String> {
        self.excluded.get().iter().map(|e| self.absolute(e)).collect()
    }

    fn say(&mut self, write: &mut Write, text: String, said: Said) {
        self.status.set(write, Some((text, said)));
    }

    /// What's wrong said in the footer, its field outlined.
    fn reject(&mut self, write: &mut Write, invalid: Invalid) {
        self.say(write, invalid.why, Said::Danger);
        self.invalid.set(write, invalid.field);
    }

    /// The fields' texts put in by the model (the view takes them at its poll).
    fn fill(&mut self, write: &mut Write, texts: Vec<(Field, String)>) {
        self.fills.set(write, texts);
    }
}

impl Model for Wizard {
    type Message = WizardMessage;
    const NAME: &'static str = "remote-wizard";

    fn apply(&mut self, message: WizardMessage, write: &mut Write) {
        use WizardMessage as M;
        match message {
            M::Wire(inbox, wake) => (self.inbox, self.wake) = (Some(inbox), wake),
            M::Edit(saved) => self.edit(write, saved),
            M::Protocol { index, port } => self.choose_protocol(write, (index, &port)),
            M::Auth(auth) => self.choices.update(write, |c| c.auth = auth),
            M::SavedIn(at) => self.choices.update(write, |c| c.saved_in = at),
            M::SecretsIn(at) => self.choices.update(write, |c| c.secrets_in = at),
            M::Mode(mode) => self.choices.update(write, |c| c.mode = mode),
            M::Uploads(n) => self.choices.update(write, |c| c.uploads = n),
            M::Downloads(n) => self.choices.update(write, |c| c.downloads = n),
            M::ToggleMoves => self.choices.update(write, |c| c.moves = !c.moves),
            M::ToggleAutoUpload => self.choices.update(write, |c| c.auto_upload = !c.auto_upload),
            M::WriteAsKind(i) => self.choose_write_as(write, i),
            M::Account { owner, chosen } => self.choose_account(write, (owner, chosen)),
            M::Edited(field, form) => self.edited(write, field, &form),
            M::Picked(path) => {
                self.fill(write, vec![(Field::Local, path)]);
                self.typed.update(write, |t| t.local = true);
                self.local_folders.set(write, None);
            }
            M::SignIn { form, test } => self.sign_in(write, &form, test),
            M::Go(dir) => self.go(write, dir),
            M::Choose => self.choose(write),
            M::Toggle(i) => self.toggle(write, i),
            M::Expand(i) => self.expand(write, i),
            M::Unexclude(i) => {
                if let Some(path) = self.excluded.get().iter().nth(i).cloned() {
                    self.excluded.update(write, |e| {
                        e.remove(&path);
                    });
                }
            }
            M::Folders(dir) => self.ask_folders(write, dir),
            M::Connect(form) => self.connect(write, &form),
            M::Save(form) => self.save(write, &form),
            M::Back => self.back(write),
            M::Stop => self.stop(write),
            M::Browsed(number, reply) => {
                // An older session's (signed in again since): let go.
                if number == self.sessions && self.session.is_some() {
                    self.browsed(write, reply);
                }
            }
            M::Downloaded(outcome) => self.downloaded(write, outcome),
            M::Kept(outcome) => self.kept(write, outcome),
            M::SecretRead(secret) => {
                self.reading = false;
                let Some(secret) = secret else { return };
                self.kept_secret = Some(secret.clone());
                self.kept.set(write, Some(secret));
            }
            M::SessionEnded => {}
            M::FoldersRead(typed, found) => {
                self.looking = false;
                self.local_folders.set(write, Some((typed, found)));
            }
            #[cfg(test)]
            M::Ports(connectors, stores) => (self.connectors, self.stores) = (connectors, stores),
            #[cfg(test)]
            M::Seed(seed) => seed(self, write),
        }
    }

    /// What's asked started: the browsing session, the download, the save, the kept
    /// password, the local folders.
    fn effects(&mut self, run: &mut Effects<'_, WizardMessage>) {
        if self.opening.is_some() {
            self.open_session(run);
        }
        if let Some((saved, secret)) = self.asked.download.take() {
            let connector = (self.connectors)(&saved, secret.clone(), self.accepted.clone());
            // Its downloads share a pool: cautious for FTP (the server may take only a few).
            let limit = crate::settings::defaults().limits.downloads;
            let connector: Arc<dyn Connector> =
                Arc::new(crate::pool::Pooled(session::pool_for(&saved, connector, limit)));
            let progress = Arc::clone(&self.progress);
            progress.0.store(0, Ordering::Relaxed);
            progress.1.store(0, Ordering::Relaxed);
            self.cancel = Arc::default();
            let (cancel, waker) = (Arc::clone(&self.cancel), self.wake.clone());
            self.started += 1;
            let stopped = RemoteError::Server(i18n::t("remote.work_stopped"));
            let gave = WizardMessage::Downloaded(Err(Failure::Remote(stopped)));
            let job = move || {
                // A redraw as each file comes (the progress is read when drawn).
                let wake = || waker.wake();
                // The Task Manager shows it while it runs.
                session::OPENING.0.fetch_add(1, Ordering::Relaxed);
                let outcome = super::download::download(super::download::Download {
                    saved: &saved,
                    secret,
                    connector: connector.as_ref(),
                    progress: &progress,
                    cancel: &cancel,
                    wake: &wake,
                });
                session::OPENING.0.fetch_sub(1, Ordering::Relaxed);
                WizardMessage::Downloaded(outcome)
            };
            run.start_kept_or(Work::on(DOWNLOAD), ("download", self.started), (job, gave));
        }
        if let Some((original, saved, secret)) = self.asked.save.take() {
            let stores = self.stores;
            self.started += 1;
            let gave =
                WizardMessage::Kept(Err(config::Unsaved::Save(i18n::t("remote.work_stopped"))));
            let job = move || {
                let outcome =
                    config::update((&original, &saved), (secret.as_ref(), &|s| stores(s)));
                WizardMessage::Kept(outcome.map(|()| (saved, secret)))
            };
            run.start_kept_or(Work::on(SAVE), ("save", self.started), (job, gave));
        }
        if let Some(saved) = self.asked.secret.take() {
            self.reading = true;
            let store = (self.stores)(&saved);
            let id = saved.connection.id.clone();
            self.started += 1;
            let job = move || WizardMessage::SecretRead(store.get(&id).filter(|s| !s.is_empty()));
            run.start_or(
                Work::on(SECRET),
                ("secret", self.started),
                (job, WizardMessage::SecretRead(None)),
            );
        }
        if let Some(typed) = self.asked.folders.take() {
            self.looking = true;
            self.started += 1;
            let gave = WizardMessage::FoldersRead(typed.clone(), Vec::new());
            let folders = self.folders.clone();
            let job = move || {
                let found = remote_projects_domain::suggestions::local(&typed, folders.0.as_ref());
                WizardMessage::FoldersRead(typed, found)
            };
            run.start_or(Work::on(SUGGEST), ("folders", self.started), (job, gave));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/wizard.rs"]
mod tests;
