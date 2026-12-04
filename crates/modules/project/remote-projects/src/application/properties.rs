//! "Properties…" of files and folders on the server as a model (the component rule): what's
//! chosen and where, what the server said of it, the permissions as edited, the owner and
//! the group chosen, the folders' size (measured), how far applying is. What the server says
//! is read when it opens; measuring and applying are writes of the session's own (each a
//! Task Manager operation, stopped from there or here): they run to their end even if the
//! dialog closes first.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use i18n::{t, tr};
use kernel::sync::Locked;
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use remote::application::{Applied, Measured, apply_properties, measure};
use remote::properties::{
    Accounts, Bit, Capabilities, ModeEdit, Principal, Properties, PropertiesChange,
};

use crate::session::{self, State};

/// The pools: reading, measuring, applying.
const READ: &str = "remote-properties";
const MEASURE: &str = "remote-measure";
const APPLY: &str = "remote-permissions";

/// How often a measure or an apply wakes the dialog to show its count.
const SHOWN_EVERY: std::time::Duration = std::time::Duration::from_millis(150);

/// What the server said of the chosen.
#[derive(Debug, Clone, Default)]
pub(crate) struct Loaded {
    /// Those on the server (one only here is left out).
    pub props: Vec<Properties>,
    pub accounts: Accounts,
    pub caps: Capabilities,
}

/// Reads `paths`' properties, the server's accounts and what the session can do.
pub(crate) fn load(
    connector: &dyn remote::application::Connector,
    paths: &[String],
) -> Result<Loaded, String> {
    let mut fs = connector.connect().map_err(|e| e.to_string())?;
    let props: Vec<Properties> =
        fs.properties(paths).map_err(|e| e.to_string())?.into_iter().flatten().collect();
    // The accounts are a help (the lists): without them, those the files have.
    let accounts = fs.accounts().unwrap_or_default().with_seen(
        props.iter().filter_map(|p| p.owner.as_ref()),
        props.iter().filter_map(|p| p.group.as_ref()),
    );
    let props = props.into_iter().map(|p| accounts.naming(p)).collect();
    Ok(Loaded { caps: fs.capabilities(), props, accounts })
}

/// The two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Choice {
    Owner,
    Group,
}

/// Where applying is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Phase {
    #[default]
    Editing,
    /// Recursively: what's in the folders counted first (the measure), then asked.
    Counting,
    /// "N items will change": asked before it runs.
    Confirm(u64),
    /// Running: how many it looks at.
    Applying(u64),
    /// Done, some refused: each and why.
    Failed(Vec<(String, String)>),
}

/// Where the chosen are: the project's folder on the server, the connection's name, the
/// server (`user@host/root`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Place {
    pub root: String,
    pub name: String,
    pub address: String,
}

/// The dialog's state.
#[derive(Default)]
pub(crate) struct PropertiesEdit {
    /// The session reached (`None`: not a remote project, or a sample).
    state: Option<Arc<State>>,
    pub paths: Tracked<Vec<String>>,
    pub place: Tracked<Place>,
    pub loaded: Tracked<Option<Loaded>>,
    pub failed: Tracked<Option<String>>,
    /// The permissions as edited (all of those whose mode the server says).
    pub edit: Tracked<Option<ModeEdit>>,
    /// The owner and the group chosen (`None`: as they are).
    pub owner: Tracked<Option<Principal>>,
    pub group: Tracked<Option<Principal>>,
    /// Into the chosen folders, and X on folders where readable.
    pub recursive: Tracked<bool>,
    pub x_on_folders: Tracked<bool>,
    /// The folders being measured (counted so far, shared with the measure), their size.
    pub measuring: Tracked<bool>,
    // shared with workers: what's counted so far, written as it goes, read when drawn.
    pub so_far: Arc<Mutex<Measured>>,
    pub measured: Tracked<Option<Result<Measured, String>>>,
    pub phase: Tracked<Phase>,
    /// Applying: how many were looked at (written as it goes, read when drawn).
    pub seen: Arc<AtomicU64>,
    /// What it tells once applied (the dialog then closes).
    pub told: Tracked<Option<workbench_model::Notification>>,
    /// What the server says is being read.
    reading: bool,
    measure_stop: Arc<AtomicBool>,
    apply_stop: Arc<AtomicBool>,
    asked: Option<Asked>,
    asks: Tracked<u64>,
    started: u64,
}

/// The work waiting for the effects.
#[derive(Debug)]
enum Asked {
    Load,
    Measure(Vec<String>),
    Apply(u64, PropertiesChange),
}

impl std::fmt::Debug for PropertiesEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PropertiesEdit")
            .field("paths", &self.paths.get().len())
            .finish_non_exhaustive()
    }
}

impl Drop for PropertiesEdit {
    /// Closed: a measure still going stops (an apply runs on: it was asked).
    fn drop(&mut self) {
        self.measure_stop.store(true, Ordering::Relaxed);
    }
}

/// What changes the dialog.
pub(crate) enum PropertiesMessage {
    /// The chosen of `project` (relative to its root, `""`: the root): their properties read.
    Open {
        project: kernel::ProjectId,
        paths: Vec<String>,
    },
    /// A sample's (the snapshots'): no server.
    #[cfg(feature = "snapshot")]
    Sample {
        place: Place,
        paths: Vec<String>,
        loaded: Loaded,
    },
    Read(Result<Loaded, String>),
    Toggle(Bit),
    /// The octal typed: the boxes follow once it's a mode.
    Octal(String),
    /// An owner or a group chosen (`None`: as they are).
    Choose(Choice, Option<Principal>),
    Recursive,
    XOnFolders,
    /// The chosen folders measured, or the measure stopped.
    Measure,
    StopMeasure,
    Measured(Result<Measured, String>),
    /// OK: applied, or (recursively) counted and asked first; asked, applied.
    Ok,
    /// From the confirmation back to the edits.
    Back,
    /// Applying stopped.
    Stop,
    Applied(Result<Applied, String>),
    /// What a test starts from, put as it says.
    #[cfg(any(test, feature = "snapshot"))]
    Seed(Seed),
}

/// What a test (or a sample) puts in the dialog to start from.
#[cfg(any(test, feature = "snapshot"))]
pub(crate) type Seed = Box<dyn FnOnce(&mut PropertiesEdit, &mut Write) + Send>;

impl std::fmt::Debug for PropertiesMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PropertiesMessage")
    }
}

impl PropertiesEdit {
    /// What the server says is being read.
    pub fn reading(&self) -> bool {
        self.reading || matches!(self.asked, Some(Asked::Load))
    }

    /// The session is reached (a remote project's, not a sample).
    pub fn reachable(&self) -> bool {
        self.state.is_some()
    }

    pub fn props(&self) -> &[Properties] {
        self.loaded.get().as_ref().map_or(&[], |l| l.props.as_slice())
    }

    pub fn has_folders(&self) -> bool {
        self.props().iter().any(|p| p.is_dir)
    }

    /// The owner or the group all have (`None`: they differ, or the server doesn't say).
    pub fn shared_of(&self, choice: Choice) -> Option<Principal> {
        let of = |p: &Properties| match choice {
            Choice::Owner => p.owner.clone(),
            Choice::Group => p.group.clone(),
        };
        remote::properties::shared(self.props().iter().map(of)).flatten()
    }

    /// The account chosen as a change (`None`: none chosen, or the one all have).
    pub fn chosen_id(&self, choice: Choice) -> Option<u32> {
        let chosen = match choice {
            Choice::Owner => self.owner.get().as_ref(),
            Choice::Group => self.group.get().as_ref(),
        }?;
        let unchanged = self.shared_of(choice).is_some_and(|s| s.same(chosen));
        if unchanged { None } else { chosen.id }
    }

    /// `octal` isn't a mode (its field marked).
    pub fn octal_invalid(octal: &str) -> bool {
        let text = octal.trim();
        !text.is_empty() && remote::properties::Mode::parse_octal(text).is_none()
    }

    /// What OK applies (`None`: nothing changed). Recursively, the permissions shown go down
    /// the folders even when they weren't changed here.
    pub fn change(&self) -> Option<PropertiesChange> {
        let recursive = *self.recursive.get() && self.has_folders();
        let mode = self.edit.get().filter(|e| e.is_changed() || recursive);
        let change = PropertiesChange {
            mode,
            owner: self.chosen_id(Choice::Owner),
            group: self.chosen_id(Choice::Group),
            recursive,
            x_on_folders: recursive && *self.x_on_folders.get(),
        };
        let any = change.mode.is_some() || change.owner.is_some() || change.group.is_some();
        any.then_some(change)
    }

    /// How many a recursive change looks at: the chosen and all in their folders.
    pub fn items_with(&self, m: Measured) -> u64 {
        self.props().len() as u64 + m.files + m.folders
    }

    fn ask(&mut self, write: &mut Write, asked: Asked) {
        self.asked = Some(asked);
        self.asks.update(write, |n| *n += 1);
    }

    fn take_read(&mut self, write: &mut Write, loaded: Loaded) {
        if loaded.props.is_empty() {
            self.failed.set(write, Some(t("remote.props_not_there")));
            return;
        }
        let modes: Vec<_> = loaded.props.iter().filter_map(|p| p.mode).collect();
        self.edit.set(write, (!modes.is_empty()).then(|| ModeEdit::of(modes)));
        self.loaded.set(write, Some(loaded));
    }

    fn measure(&mut self, write: &mut Write) {
        if *self.measuring.get() || self.state.is_none() {
            return;
        }
        let folders: Vec<String> =
            self.props().iter().filter(|p| p.is_dir).map(|p| p.path.clone()).collect();
        if folders.is_empty() {
            return;
        }
        self.measure_stop = Arc::default();
        *self.so_far.locked() = Measured::default();
        self.measured.set(write, None);
        self.measuring.set(write, true);
        self.ask(write, Asked::Measure(folders));
    }

    fn ok(&mut self, write: &mut Write) {
        if let Phase::Confirm(total) = self.phase.get().clone() {
            return self.apply(write, total);
        }
        let Some(change) = self.change() else { return };
        if *self.phase.get() != Phase::Editing {
            return;
        }
        if !change.recursive {
            return self.apply(write, self.props().len() as u64);
        }
        match self.measured.get() {
            Some(Ok(m)) => {
                let total = self.items_with(*m);
                self.phase.set(write, Phase::Confirm(total));
            }
            _ => {
                self.phase.set(write, Phase::Counting);
                self.measure(write);
            }
        }
    }

    fn apply(&mut self, write: &mut Write, total: u64) {
        let (Some(_), Some(change)) = (&self.state, self.change()) else { return };
        self.apply_stop = Arc::default();
        self.seen.store(0, Ordering::Relaxed);
        self.phase.set(write, Phase::Applying(total));
        self.ask(write, Asked::Apply(total, change));
    }

    fn measured(&mut self, write: &mut Write, result: Result<Measured, String>) {
        self.measuring.set(write, false);
        // Stopped: nothing said (it can be asked again).
        let measured = match result {
            Err(why) if why == remote::RemoteError::Cancelled.to_string() => None,
            other => Some(other),
        };
        // Counted for a recursive change: asked now (or back to the edits).
        if *self.phase.get() == Phase::Counting {
            let next = match &measured {
                Some(Ok(m)) => Phase::Confirm(self.items_with(*m)),
                _ => Phase::Editing,
            };
            self.phase.set(write, next);
        }
        self.measured.set(write, measured);
    }

    fn applied(&mut self, write: &mut Write, result: Result<Applied, String>) {
        use workbench_model::Notification;
        // What the tree shows of the server's permissions read again.
        if let Some(state) = &self.state {
            state.forget_all_permissions();
        }
        match result {
            Ok(a) if a.failed.is_empty() => {
                let note = if a.stopped {
                    Notification::info(tr!("remote.props_stopped", count = a.changed))
                } else {
                    Notification::success(tr!("remote.props_applied", count = a.changed))
                };
                self.phase.set(write, Phase::Editing);
                self.told.set(write, Some(note));
            }
            Ok(a) => self.phase.set(write, Phase::Failed(a.failed)),
            Err(why) => self.phase.set(write, Phase::Failed(vec![(String::new(), why)])),
        }
    }
}

impl Model for PropertiesEdit {
    type Message = PropertiesMessage;
    const NAME: &'static str = "remote-properties";

    fn apply(&mut self, message: PropertiesMessage, write: &mut Write) {
        use PropertiesMessage as M;
        // Asked or running: only the footer's answers change it.
        let editable = matches!(self.phase.get(), Phase::Editing | Phase::Failed(_));
        match message {
            M::Open { project, paths } => {
                self.paths.set(write, paths);
                self.state = session::session(project);
                let Some(state) = &self.state else {
                    self.failed.set(write, Some(t("remote.not_remote")));
                    return;
                };
                let c = &state.saved.connection;
                let place =
                    Place { root: c.root.clone(), name: c.name.clone(), address: c.address() };
                self.place.set(write, place);
                self.ask(write, Asked::Load);
            }
            #[cfg(feature = "snapshot")]
            M::Sample { place, paths, loaded } => {
                self.place.set(write, place);
                self.paths.set(write, paths);
                self.take_read(write, loaded);
            }
            M::Read(Ok(loaded)) => {
                self.reading = false;
                self.take_read(write, loaded);
            }
            M::Read(Err(why)) => {
                self.reading = false;
                self.failed.set(write, Some(why));
            }
            M::Toggle(bit) if editable => {
                if self.edit.get().is_some() {
                    self.edit.update(write, |e| {
                        if let Some(e) = e {
                            e.toggle(bit);
                        }
                    });
                }
            }
            M::Octal(text) if editable => {
                if self.edit.get().is_some() {
                    self.edit.update(write, |e| {
                        if let Some(e) = e {
                            e.set_octal(&text);
                        }
                    });
                }
            }
            M::Choose(Choice::Owner, chosen) if editable => self.owner.set(write, chosen),
            M::Choose(Choice::Group, chosen) if editable => self.group.set(write, chosen),
            M::Recursive if editable => self.recursive.update(write, |r| *r = !*r),
            M::XOnFolders if editable => self.x_on_folders.update(write, |x| *x = !*x),
            M::Measure if editable => self.measure(write),
            M::StopMeasure => self.measure_stop.store(true, Ordering::Relaxed),
            M::Measured(result) => self.measured(write, result),
            M::Ok => self.ok(write),
            M::Back => {
                self.measure_stop.store(true, Ordering::Relaxed);
                self.phase.set(write, Phase::Editing);
            }
            M::Stop => self.apply_stop.store(true, Ordering::Relaxed),
            M::Applied(result) => self.applied(write, result),
            #[cfg(any(test, feature = "snapshot"))]
            M::Seed(seed) => seed(self, write),
            M::Toggle(_)
            | M::Octal(_)
            | M::Choose(..)
            | M::Recursive
            | M::XOnFolders
            | M::Measure => {}
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, PropertiesMessage>) {
        let Some(asked) = self.asked.take() else { return };
        let Some(state) = self.state.clone() else { return };
        self.started += 1;
        match asked {
            Asked::Load => {
                self.reading = true;
                let paths = self.paths.get().clone();
                let job = move || PropertiesMessage::Read(load(state.connector.as_ref(), &paths));
                let gave = PropertiesMessage::Read(Err(i18n::t("remote.work_stopped")));
                run.start_or(Work::on(READ), ("read", self.started), (job, gave));
            }
            Asked::Measure(folders) => {
                let job = Measuring {
                    state,
                    folders,
                    stop: Arc::clone(&self.measure_stop),
                    told: Arc::clone(&self.so_far),
                };
                // Run to its end even if the dialog closes first: its activity is ended there.
                let job = move || PropertiesMessage::Measured(job.run());
                let gave = PropertiesMessage::Measured(Err(i18n::t("remote.work_stopped")));
                run.start_kept_or(Work::on(MEASURE), ("measure", self.started), (job, gave));
            }
            Asked::Apply(total, change) => {
                let job = Applying {
                    state,
                    targets: self.props().to_vec(),
                    change,
                    total,
                    stop: Arc::clone(&self.apply_stop),
                    seen: Arc::clone(&self.seen),
                };
                // A change on the server: it runs to its end (its activity ended there).
                let job = move || PropertiesMessage::Applied(job.run());
                // A change that fell: said, the dialog may be left.
                let gave = PropertiesMessage::Applied(Err(i18n::t("remote.work_stopped")));
                run.start_kept_or(Work::on(APPLY), ("apply", self.started), (job, gave));
            }
        }
    }
}

/// The chosen folders measured together (a Task Manager operation, stopped by `stop`).
struct Measuring {
    state: Arc<State>,
    folders: Vec<String>,
    stop: Arc<AtomicBool>,
    // shared with workers: the model's `so_far`, written here as it counts.
    told: Arc<Mutex<Measured>>,
}

impl Measuring {
    fn run(self) -> Result<Measured, String> {
        use workbench_model::{ActivityKind, ActivityUnit, Outcome};
        let Self { state, folders, stop, told } = self;
        let subject = match folders.as_slice() {
            [one] => format!("/{one}"),
            many => tr!("remote.props_items", count = many.len()),
        };
        let id = state.activities.start(
            (Some(state.project), ActivityKind::Measure),
            (subject, ActivityUnit::Files, None),
        );
        state.activities.stoppable(id, Arc::clone(&stop));
        let wake = state.wake();
        let result = state.connector.connect().and_then(|mut fs| {
            let mut total = Measured::default();
            let mut last_wake = std::time::Instant::now();
            for folder in &folders {
                let base = total;
                let counted = measure(
                    fs.as_mut(),
                    (folder, &|| stop.load(Ordering::Relaxed), &mut |m| {
                        let now = Measured {
                            bytes: base.bytes + m.bytes,
                            files: base.files + m.files,
                            folders: base.folders + m.folders,
                        };
                        let before = told.lock().map(|t| t.files).unwrap_or(now.files);
                        state.activities.advance(id, now.files.saturating_sub(before));
                        if let Ok(mut t) = told.lock() {
                            *t = now;
                        }
                        // A redraw now and then, not per folder.
                        if last_wake.elapsed() > SHOWN_EVERY {
                            last_wake = std::time::Instant::now();
                            wake();
                        }
                    }),
                )?;
                total = Measured {
                    bytes: base.bytes + counted.bytes,
                    files: base.files + counted.files,
                    folders: base.folders + counted.folders,
                };
            }
            Ok(total)
        });
        let outcome = match &result {
            Ok(_) => Outcome::Done,
            Err(remote::RemoteError::Cancelled) => Outcome::Stopped,
            Err(e) => Outcome::Failed(e.to_string()),
        };
        state.activities.end(id, outcome);
        result.map_err(|e| e.to_string())
    }
}

/// The change applied to the chosen (a Task Manager operation, stopped by `stop`).
struct Applying {
    state: Arc<State>,
    targets: Vec<Properties>,
    change: PropertiesChange,
    /// How many it looks at; how many it did (read when drawn).
    total: u64,
    stop: Arc<AtomicBool>,
    seen: Arc<AtomicU64>,
}

impl Applying {
    fn run(self) -> Result<Applied, String> {
        use workbench_model::{ActivityKind, ActivityUnit, Outcome};
        let Self { state, targets, change, total, stop, seen } = self;
        let subject = match targets.as_slice() {
            [one] => format!("/{}", one.path),
            many => tr!("remote.props_items", count = many.len()),
        };
        let id = state.activities.start(
            (Some(state.project), ActivityKind::Permissions),
            (subject, ActivityUnit::Files, Some(total)),
        );
        state.activities.stoppable(id, Arc::clone(&stop));
        let wake = state.wake();
        let mut last_wake = std::time::Instant::now();
        let result = state.connector.connect().and_then(|mut fs| {
            apply_properties(
                fs.as_mut(),
                (&targets, &change),
                (&|| stop.load(Ordering::Relaxed), &mut |n| {
                    let before = seen.swap(n, Ordering::Relaxed);
                    state.activities.advance(id, n.saturating_sub(before));
                    if last_wake.elapsed() > SHOWN_EVERY {
                        last_wake = std::time::Instant::now();
                        wake();
                    }
                }),
            )
        });
        let outcome = match &result {
            Ok(a) if a.stopped => Outcome::Stopped,
            Ok(a) if !a.failed.is_empty() => {
                Outcome::Failed(tr!("remote.props_refused", count = a.failed.len()))
            }
            Ok(_) => Outcome::Done,
            Err(e) => Outcome::Failed(e.to_string()),
        };
        state.activities.end(id, outcome);
        result.map_err(|e| e.to_string())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/properties.rs"]
mod tests;
