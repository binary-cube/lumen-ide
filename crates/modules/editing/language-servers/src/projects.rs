//! Each open project's servers: started at the first document of their language (one per
//! server and root — the project's, unless the server's root markers say a folder of it),
//! told about the documents as the editor announces them on the project's bus and about the
//! files that change on disk, stopped when unused (by their drivers), when their language's
//! engine stops being theirs, and when the project closes. Their diagnostics are announced
//! on the project's bus; the edits they ask for are made on the UI thread ([`Self::poll`]).
//! "Clear and Rebuild Caches" (`CachesCleared`) stops the servers that write in their own
//! folder of the project's data folder (`${cache}`), removes those folders and starts them
//! again for the documents open.

mod documents;
mod process_wide;
mod standby;
use kernel::sync::Locked;
use process_wide::BEHIND_AFTER;
use process_wide::IDLE_AFTER;
use process_wide::LAUNCH;
use process_wide::LEFT_FORCED;
use process_wide::REQUEST_TIMEOUT;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use code_intelligence::servers::{Engine, Kept, WorkspaceChange};
use document::TextSnapshot;
use document::events::{DocumentChanged, DocumentClosed, DocumentOpened, FileSaved};
use kernel::{DocumentId, EventBus, ProjectId, Subscription};
use lsp_client::client::{Client, Config, Event, FileEvent, RestartPolicy, Timeouts};
use lsp_client::launch::{Launcher, ProcessLauncher};
use lsp_client::spec::{Launch, ServerSpec};
use workbench_model::{DiagnosticsFound, DiagnosticsScope, ProjectContext};
use workspace::events::{
    CachesCleared, EntriesChanged, EntriesDeleted, FileRenamed, FilesWritten, PathMarksChanged,
    ProjectBroughtForward, ProjectLeft,
};

use crate::catalog;
use crate::settings;

/// How long the editor's changes are gathered before they're sent.
pub const DEBOUNCE: Duration = Duration::from_millis(25);

/// The worker asking the disk which entries changed are there (one: the batches told in
/// order).
pub(crate) const ENTRIES_THREAD: &str = "lsp-entries";

/// A server running for the project.
pub struct Running {
    /// Its identity (UUID v4): the Task Manager's actions and the log find it by it.
    pub id: u128,
    pub spec: ServerSpec,
    pub root: PathBuf,
    pub client: Arc<Client>,
    /// Its bundled version, if it's bundled.
    pub version: Option<String>,
    /// The languages of the documents it was given.
    pub languages: BTreeSet<String>,
    /// Its own folder in the project's data folder, if its description names it.
    pub cache: Option<PathBuf>,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Running")
            .field("name", &self.spec.name)
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

/// A document open in the project's editor.
#[derive(Debug, Clone)]
struct OpenDoc {
    path: PathBuf,
    language: String,
    version: u64,
    text: TextSnapshot,
    /// The server it's open in.
    server: Option<u128>,
}

#[derive(Debug, Default)]
struct State {
    docs: HashMap<DocumentId, OpenDoc>,
    servers: Vec<Running>,
    /// What the servers asked to change, for the UI thread.
    edits: Vec<(Option<String>, WorkspaceChange)>,
    /// Why a language has no server (the first server's reason), for the settings.
    missing: HashMap<String, String>,
    /// Servers stopped from the Task Manager: not started again until a restart.
    stopped: BTreeSet<String>,
    /// The servers' folders are being cleared: nothing starts until they're gone.
    purging: bool,
    /// Behind another project's window, or left: dropping this ends the wait to stop its
    /// servers.
    behind: Option<kernel::work::Later>,
    /// Stopped for being behind: its documents go back to servers when it comes forward.
    parked: bool,
}

/// What starts a server (a process; a test's fake in memory).
pub type LaunchWith = Box<dyn Fn(&ServerSpec, &Launch, &Path) -> Box<dyn Launcher> + Send + Sync>;

/// Questions to the servers started from now on time out after `timeout` (tests).
pub fn request_timeout(timeout: std::time::Duration) {
    if let Ok(mut t) = REQUEST_TIMEOUT.lock() {
        *t = Some(timeout);
    }
}

/// Servers started from now on stop after `idle` without documents (measurements, tests).
pub fn idle_after(idle: std::time::Duration) {
    if let Ok(mut t) = IDLE_AFTER.lock() {
        *t = Some(idle);
    }
}

/// A project behind another's stops its servers after `after` (tests).
pub fn behind_after(after: Duration) {
    if let Ok(mut t) = BEHIND_AFTER.lock() {
        *t = Some(after);
    }
}

/// How long a project's window stays left (another program in front, minimized) before its
/// servers stop: at least this, longer if the setting says so (the one the user comes back
/// to would start its servers again).
const LEFT_AFTER: Duration = Duration::from_secs(600);

/// A project whose window was left stops its servers after `after` (`None`: as said by
/// [`LEFT_AFTER`] and the setting; tests).
pub fn left_after(after: Option<Duration>) {
    if let Ok(mut t) = LEFT_FORCED.lock() {
        *t = after;
    }
}

/// Servers are started by `launch` (tests: a fake server in memory).
pub fn launch_with(launch: LaunchWith) {
    if let Ok(mut l) = LAUNCH.lock() {
        *l = Some(launch);
    }
}

fn launcher(spec: &ServerSpec, launch: &Launch, root: &Path) -> Box<dyn Launcher> {
    if let Ok(l) = LAUNCH.lock()
        && let Some(with) = l.as_ref()
    {
        return with(spec, launch, root);
    }
    Box::new(ProcessLauncher { launch: launch.clone(), dir: root.to_path_buf() })
}

/// A project's servers.
pub struct ProjectServers {
    /// The server whose log the next "Show Log" shows (chosen in the Task Manager).
    log_choice: Mutex<Option<u128>>,
    pub id: ProjectId,
    pub root: PathBuf,
    events: EventBus,
    marks: workspace::marks::ProjectMarks,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// The project's own settings (the settings window finds the project by them).
    settings: Option<Arc<settings_model::SettingsService>>,
    /// Tells the user what a server asks to be shown (`show-messages`).
    notifier: Arc<dyn workbench_model::Notifier>,
    state: Mutex<State>,
    me: Weak<ProjectServers>,
}

impl std::fmt::Debug for ProjectServers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectServers").field("root", &self.root).finish_non_exhaustive()
    }
}

/// The open projects' servers, by their identity.
static PROJECTS: workbench_model::PerProject<ProjectServers> = workbench_model::PerProject::new();

/// Project `id`'s servers, if it's open.
pub fn project(id: ProjectId) -> Option<Arc<ProjectServers>> {
    PROJECTS.get(id)
}

/// Every open project's servers.
pub fn all() -> Vec<Arc<ProjectServers>> {
    PROJECTS.all()
}

/// The settings changed: every project's documents go to the engines chosen now.
pub fn refresh_all() {
    for project in all() {
        project.refresh();
    }
}

/// The servers named `name` in every open project, waited for until they end or `until`
/// comes (told by each as it ends, outside any lock).
pub fn wait_stopped(name: &str, until: std::time::Instant) {
    let endings: Vec<_> = all()
        .iter()
        .flat_map(|p| {
            p.servers(|s| {
                s.iter()
                    .filter(|r| r.spec.name == name)
                    .map(|r| r.client.ending())
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    for ending in endings {
        ending.wait_until(until);
    }
}

/// The servers given secret `id` start again (with it as it's now).
pub fn restart_using_secret(id: &str) {
    for project in all() {
        let ids: Vec<u128> = project.servers(|s| {
            s.iter()
                .filter(|r| r.spec.secret_options.values().any(|v| v == id))
                .map(|r| r.id)
                .collect()
        });
        for id in ids {
            project.restart(id);
        }
    }
}

/// The source the diagnostics of server `name` are announced as.
pub fn source(name: &str) -> String {
    code_intelligence::servers::diagnostics_source(name)
}

impl ProjectServers {
    /// Starts following project `context`: its documents and its files' changes. The
    /// subscriptions hold it; when they end (the project closes), its servers stop.
    pub fn attach(context: &ProjectContext<'_>) -> (Arc<Self>, Vec<Subscription>) {
        let servers = Arc::new_cyclic(|me| Self {
            log_choice: Mutex::default(),
            id: context.id,
            root: context.root.to_path_buf(),
            events: context.events.clone(),
            marks: context.marks.clone(),
            wake: Arc::clone(&context.wake),
            settings: context.settings.clone(),
            notifier: Arc::clone(&context.notifier),
            state: Mutex::default(),
            me: me.clone(),
        });
        PROJECTS.insert(context.id, &servers);
        // Left until its window comes forward (opened with the app behind: it may never).
        servers.left();
        let on = |servers: &Arc<Self>| Arc::clone(servers);
        let (opened, changed, closed, saved) =
            (on(&servers), on(&servers), on(&servers), on(&servers));
        let (written, entries, deleted, renamed) =
            (on(&servers), on(&servers), on(&servers), on(&servers));
        let (ended, purged, forward, remarked) =
            (on(&servers), on(&servers), on(&servers), on(&servers));
        let left = on(&servers);
        let id = context.id;
        let subscriptions = vec![
            context.events.subscribe(move |e: &DocumentOpened| opened.opened(e)),
            context.events.subscribe(move |e: &DocumentChanged| changed.changed(e)),
            context.events.subscribe(move |e: &DocumentClosed| closed.closed(e.document)),
            context.events.subscribe(move |e: &FileSaved| saved.saved(&e.path)),
            context.events.subscribe(move |e: &FilesWritten| {
                written.disk(e.paths.iter().map(|p| (p.clone(), FileEvent::Changed)).collect());
            }),
            context.events.subscribe(move |e: &EntriesChanged| {
                entries.entries_changed(&e.paths);
            }),
            context.events.subscribe(move |e: &EntriesDeleted| {
                deleted.disk(e.paths.iter().map(|p| (p.clone(), FileEvent::Deleted)).collect());
            }),
            context.events.subscribe(move |e: &FileRenamed| {
                renamed.disk(vec![
                    (e.from.clone(), FileEvent::Deleted),
                    (e.to.clone(), FileEvent::Created),
                ]);
            }),
            context.events.subscribe(move |_: &CachesCleared| purged.purge_caches()),
            context.events.subscribe(move |_: &PathMarksChanged| remarked.marks_changed()),
            context.events.subscribe(move |_: &ProjectBroughtForward| forward.brought_forward()),
            context.events.subscribe(move |_: &ProjectLeft| left.left()),
            Subscription::on_end(move || {
                ended.close();
                PROJECTS.remove(id);
            }),
        ];
        (servers, subscriptions)
    }

    /// Whether `settings` are this project's own.
    pub fn uses(&self, settings: &settings_model::SettingsService) -> bool {
        self.settings.as_deref().is_some_and(|s| std::ptr::eq(s, settings))
    }

    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        let mut state = self.state.locked();
        f(&mut state)
    }

    /// Opens document `document` in its language's server, starting it if needed (when the
    /// language's engine is a server's).
    fn route(&self, s: &mut State, document: DocumentId) {
        let Some(doc) = s.docs.get(&document).cloned() else { return };
        if s.purging || s.parked {
            return;
        }
        let config = settings::config();
        let choice = config.choice(&doc.language);
        if !choice.engine.uses_server() {
            return;
        }
        let catalog = catalog::catalog();
        if catalog.for_language(&doc.language).next().is_none() {
            return;
        }
        // Ended ones (unused for long, crashed for good) make room for new ones.
        s.servers.retain(|r| !r.client.ended());
        let bundle = catalog::bundle();
        let chosen =
            catalog.choose((&doc.language, choice.server.as_deref()), &config.disabled, |spec| {
                catalog::places((bundle.as_deref(), spec), &self.root, config.max_memory)
            });
        let (spec, launch) = match chosen {
            Ok(found) => found,
            Err(missing) => {
                let why = missing.map_or_else(|| "turned off".to_owned(), |m| m.to_string());
                s.missing.insert(doc.language.clone(), why);
                return;
            }
        };
        s.missing.remove(&doc.language);
        if s.stopped.contains(&spec.name) {
            return;
        }
        let root = lsp_client::spec::root_for(&doc.path, &spec.root_markers, &self.root);
        let index = match s.servers.iter().position(|r| r.spec.name == spec.name && r.root == root)
        {
            Some(i) => i,
            None => match self.start((spec, &launch), (root, bundle.as_deref())) {
                Some(running) => {
                    s.servers.push(running);
                    s.servers.len() - 1
                }
                None => return,
            },
        };
        let server = &mut s.servers[index];
        server.languages.insert(doc.language.clone());
        let language_id = server.spec.language_id(&doc.language, &doc.path);
        server.client.open(
            (document, doc.path.clone()),
            (language_id, doc.version),
            doc.text.clone(),
        );
        let id = server.id;
        if let Some(doc) = s.docs.get_mut(&document) {
            doc.server = Some(id);
        }
    }

    /// The client's settings for server `spec` at `root`: what it's told, its timeouts and
    /// idling, its secrets (read on its thread when it starts: never here, the keychain may
    /// wait), the wake.
    fn client_config(
        &self,
        (spec, launch): (&ServerSpec, &Launch),
        root: &std::path::Path,
    ) -> Config {
        Config {
            name: spec.name.clone(),
            root: root.to_path_buf(),
            project_root: self.root.clone(),
            initialization_options: launch.initialization_options.clone(),
            settings: launch.settings.clone(),
            contents: launch.contents.clone(),
            completion_kinds: launch.completion_kinds.clone(),
            on_initialized: launch.on_initialized.clone(),
            debounce: DEBOUNCE,
            timeouts: Timeouts {
                request: REQUEST_TIMEOUT
                    .lock()
                    .ok()
                    .and_then(|t| *t)
                    .unwrap_or_else(|| Timeouts::default().request),
                ..Timeouts::default()
            },
            restart: RestartPolicy::default(),
            idle: IDLE_AFTER.lock().ok().and_then(|t| *t).or(settings::config().idle),
            trace: settings::tracing_flag(),
            secret_options: launch.secret_options.clone(),
            // Read on its thread when it starts (never here: the keychain may wait).
            secrets: (!launch.secret_options.is_empty()).then(crate::licence::store),
            show_messages: launch.show_messages,
            wake: Arc::clone(&self.wake),
        }
    }

    /// What server `id` (`name`) says, followed: its diagnostics published on the project's
    /// bus, the edits it asks made on the UI thread, its end forgotten (its documents freed),
    /// its messages shown.
    fn on_event(&self, id: u128, name: &str) -> Arc<dyn Fn(Event) + Send + Sync> {
        let me = self.me.clone();
        let events = self.events.clone();
        let source = source(name);
        let notifier = Arc::clone(&self.notifier);
        let server_name = name.to_owned();
        Arc::new(move |event: Event| match event {
            Event::Diagnostics { path, diagnostics } => {
                events.publish(&DiagnosticsFound {
                    source: source.clone(),
                    scope: DiagnosticsScope::File(path),
                    diagnostics,
                });
            }
            Event::DiagnosticsCleared => {
                events.publish(&DiagnosticsFound {
                    source: source.clone(),
                    scope: DiagnosticsScope::Project,
                    diagnostics: Vec::new(),
                });
            }
            Event::ApplyEdit { label, change } => {
                if let Some(me) = me.upgrade() {
                    me.with(|s| s.edits.push((label, change)));
                }
            }
            Event::Ended => {
                if let Some(me) = me.upgrade() {
                    me.with(|s| {
                        s.servers.retain(|r| r.id != id);
                        for doc in s.docs.values_mut().filter(|d| d.server == Some(id)) {
                            doc.server = None;
                        }
                    });
                }
            }
            Event::Changed => {}
            Event::Message { kind, text } => {
                let title = i18n::tr!("lsp.server_message", name = server_name.as_str());
                let notification = match kind {
                    lsp_client::client::MessageKind::Error => {
                        workbench_model::Notification::error(title)
                    }
                    lsp_client::client::MessageKind::Warning => {
                        workbench_model::Notification::warning(title)
                    }
                    lsp_client::client::MessageKind::Info => {
                        workbench_model::Notification::info(title)
                    }
                };
                notifier.show(notification.with_detail(text));
            }
        })
    }

    /// The server's log kept on disk too (`<project>/<project dir>/lsp/logs/<server>.log`),
    /// opened off this thread.
    fn keep_log(&self, server: &str, client: &Client) {
        let log = kernel::paths::project_data(&self.root).join("lsp").join("logs");
        let name: String = server
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '-' })
            .collect();
        let log = log.join(format!("{name}.log"));
        let status = Arc::clone(client.status());
        let project = self.root.clone();
        kernel::work::run("lsp-log", move || status.keep_log_in((&project, &log)));
    }

    /// Starts server `spec` at `root`.
    fn start(
        &self,
        (spec, launch): (ServerSpec, &Launch),
        (root, bundle): (PathBuf, Option<&lsp_client::bundle::Bundle>),
    ) -> Option<Running> {
        let id = kernel::id::new_uuid();
        let excluded = self.excluded_paths();
        let launch = &launch.excluding(&spec, &excluded);
        // Its own folders (its log, what it generates): in the project's data folder, in the
        // app's.
        for dir in launch.cache.iter().chain(&launch.data) {
            if let Err(e) = crate::OUTSIDE.make_dir(dir) {
                tracing::warn!(server = %spec.name, dir = %dir.display(), error = %e, "its folder can't be made");
            }
        }
        let client_config = self.client_config((&spec, launch), &root);
        let on_event = self.on_event(id, &spec.name);
        let version = catalog::bundled_version(bundle, &spec);
        match Client::start(client_config, launcher(&spec, launch, &root), on_event) {
            Ok(client) => {
                tracing::info!(server = %spec.name, root = %root.display(), "language server started");
                self.keep_log(&spec.name, &client);
                Some(Running {
                    id,
                    spec,
                    root,
                    client: Arc::new(client),
                    version,
                    languages: BTreeSet::new(),
                    cache: launch.cache.clone(),
                })
            }
            Err(e) => {
                tracing::warn!(server = %spec.name, error = %e, "a language server's thread didn't start");
                None
            }
        }
    }

    /// The documents go to the engines chosen now: those whose language's engine isn't a
    /// server any more (or whose server is turned off) are closed in it, those whose is are
    /// opened; servers left without documents and not chosen stop.
    pub fn refresh(&self) {
        self.with(|s| {
            let config = settings::config();
            let catalog = catalog::catalog();
            let ids: Vec<DocumentId> = s.docs.keys().copied().collect();
            for document in ids {
                let Some(doc) = s.docs.get(&document).cloned() else { continue };
                let choice = config.choice(&doc.language);
                let current = doc.server.and_then(|id| s.servers.iter().find(|r| r.id == id));
                let wanted = choice.engine.uses_server()
                    && current.is_none_or(|r| {
                        !config.disabled.contains(&r.spec.name)
                            && choice.server.as_ref().is_none_or(|n| *n == r.spec.name)
                    });
                match (current, wanted) {
                    (Some(server), false) => {
                        server.client.close(document);
                        if let Some(d) = s.docs.get_mut(&document) {
                            d.server = None;
                        }
                        if choice.engine.uses_server() {
                            self.route(s, document);
                        }
                    }
                    (None, true) => self.route(s, document),
                    _ => {}
                }
            }
            // Servers no document uses and nothing chooses: stopped now.
            let used: BTreeSet<u128> = s.docs.values().filter_map(|d| d.server).collect();
            s.servers.retain(|r| {
                let chosen = r.languages.iter().any(|l| {
                    let choice = config.choice(l);
                    choice.engine.uses_server()
                        && choice.server.as_ref().is_none_or(|n| *n == r.spec.name)
                }) && !config.disabled.contains(&r.spec.name)
                    && catalog.named(&r.spec.name).is_some();
                used.contains(&r.id) || chosen
            });
        });
    }

    /// What the user excluded, as paths from the project's root.
    fn excluded_paths(&self) -> Vec<String> {
        use workspace::marks::PathMark;
        let marks = self.marks.get();
        marks
            .iter()
            .filter(|(_, mark)| *mark == PathMark::Excluded)
            .map(|(path, _)| path.to_owned())
            .collect()
    }

    /// The user's marks changed: the servers told what to leave out start again with it
    /// (none of them takes it while running); their documents go back to them.
    fn marks_changed(&self) {
        let gone = self.with(|s| {
            let (gone, kept): (Vec<Running>, Vec<Running>) = std::mem::take(&mut s.servers)
                .into_iter()
                .partition(|r| r.spec.excluded_paths.is_some());
            s.servers = kept;
            for doc in s.docs.values_mut() {
                if doc.server.is_some_and(|id| gone.iter().any(|r| r.id == id)) {
                    doc.server = None;
                }
            }
            gone
        });
        if gone.is_empty() {
            return;
        }
        for server in &gone {
            server.client.stop();
        }
        self.with(|s| {
            let waiting: Vec<DocumentId> =
                s.docs.iter().filter(|(_, d)| d.server.is_none()).map(|(id, _)| *id).collect();
            for document in waiting {
                self.route(s, document);
            }
        });
    }

    /// The edits the servers asked for since the last look.
    pub fn take_edits(&self) -> Vec<(Option<String>, WorkspaceChange)> {
        self.with(|s| std::mem::take(&mut s.edits))
    }

    /// The client serving document `document` (its server's, whatever its state).
    pub fn client_of(&self, document: DocumentId) -> Option<Arc<Client>> {
        self.with(|s| {
            let id = s.docs.get(&document)?.server?;
            s.servers.iter().find(|r| r.id == id).map(|r| Arc::clone(&r.client))
        })
    }

    /// What answers language `language`'s documents now: its engine, the built-in one while
    /// none of its servers is ready.
    pub fn served(&self, language: &str) -> Engine {
        let choice = settings::config().choice(language);
        if !choice.engine.uses_server() {
            return Engine::BuiltIn;
        }
        let ready = self.with(|s| {
            s.servers.iter().any(|r| {
                r.languages.contains(language)
                    && matches!(
                        r.client.status().state(),
                        lsp_client::status::State::Ready | lsp_client::status::State::Idle
                    )
            })
        });
        if ready { choice.engine } else { Engine::BuiltIn }
    }

    /// What the built-in engine keeps answering for `language`, as its running servers'
    /// descriptions say (none running: nothing — it answers everything anyway).
    pub fn kept(&self, language: &str) -> Kept {
        self.with(|s| {
            s.servers
                .iter()
                .filter(|r| r.languages.contains(language))
                .map(|r| Kept::from_names(r.spec.built_in.iter().map(String::as_str)))
                .fold(Kept::default(), Kept::union)
        })
    }

    /// The languages the server answering `language` answers too (its description's),
    /// `language` included.
    pub fn languages_with(&self, language: &str) -> Vec<String> {
        let mut all: Vec<String> = self.with(|s| {
            s.servers
                .iter()
                .filter(|r| r.languages.contains(language))
                .flat_map(|r| r.spec.languages.iter().cloned())
                .collect()
        });
        all.push(language.to_owned());
        all.sort();
        all.dedup();
        all
    }

    /// The servers running, as `f` sees them.
    pub fn servers<R>(&self, f: impl FnOnce(&[Running]) -> R) -> R {
        self.with(|s| f(&s.servers))
    }

    /// Why `language` has no server, if it hasn't.
    pub fn missing(&self, language: &str) -> Option<String> {
        self.with(|s| s.missing.get(language).cloned())
    }

    /// Server `id` started again (its crashes forgotten).
    /// Server `id`'s log is the one the next "Show Log" shows.
    pub fn choose_log(&self, id: u128) {
        if let Ok(mut choice) = self.log_choice.lock() {
            *choice = Some(id);
        }
    }

    pub(crate) fn take_log_choice(&self) -> Option<u128> {
        self.log_choice.lock().ok().and_then(|mut choice| choice.take())
    }

    pub fn restart(&self, id: u128) -> bool {
        self.with(|s| {
            let Some(server) = s.servers.iter().find(|r| r.id == id) else { return false };
            s.stopped.remove(&server.spec.name);
            server.client.restart();
            true
        })
    }

    /// Server `id` stopped (its documents answered by the built-in engine) until it's
    /// restarted (from the settings or a new start).
    pub fn stop(&self, id: u128) -> bool {
        let stopped = self.with(|s| {
            let i = s.servers.iter().position(|r| r.id == id)?;
            let server = s.servers.remove(i);
            s.stopped.insert(server.spec.name.clone());
            for doc in s.docs.values_mut().filter(|d| d.server == Some(id)) {
                doc.server = None;
            }
            Some(server)
        });
        stopped.is_some()
    }

    /// The servers `uses` says let go (their files are about to be removed): stopped, their
    /// documents answered by the built-in engine, not marked stopped (they start again once
    /// what they need is back). Their clients, to wait for them to end.
    pub fn let_go(&self, uses: &dyn Fn(&ServerSpec) -> bool) -> Vec<Arc<Client>> {
        self.with(|s| {
            let (gone, kept): (Vec<Running>, Vec<Running>) =
                std::mem::take(&mut s.servers).into_iter().partition(|r| uses(&r.spec));
            s.servers = kept;
            for doc in s.docs.values_mut() {
                if doc.server.is_some_and(|id| gone.iter().any(|r| r.id == id)) {
                    doc.server = None;
                }
            }
            gone.into_iter()
                .map(|r| {
                    r.client.stop();
                    r.client
                })
                .collect()
        })
    }

    /// Every server of the project started again (the stopped ones too).
    pub fn restart_all(&self) {
        let stopped = self.with(|s| {
            for server in &s.servers {
                server.client.restart();
            }
            !std::mem::take(&mut s.stopped).is_empty()
        });
        if stopped {
            self.refresh();
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/projects.rs"]
mod tests;
