//! The work behind what the editor shows beside the code: the parameters' names at calls
//! (inlay hints) and the usages / implementations after declarations (code lenses). It
//! paces the asks (a pause after typing, at once after a scroll), runs the built-in engine
//! on a worker, keeps the language server's reply while it's waited for, and counts the
//! usages in the other files once per files' generation. The window says what it shows
//! (a key per ask) and takes the answers ([`InsightJobs::poll`]); it keeps them per tab.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use code_intelligence::servers::{Polled, Reply, ServedLens};
use code_intelligence::usages::UsageQuery;
use code_intelligence::{LanguageIntelligence, SymbolIndex, SymbolKind, inlay::InlayHint};
use kernel::DocumentId;

/// How long typing pauses before the hints are worked out again (scrolling: at once).
pub const HINTS_DELAY: Duration = Duration::from_millis(300);
/// How long typing pauses before the lenses are counted again.
pub const LENSES_DELAY: Duration = Duration::from_millis(600);
/// The lines worked out around the visible ones (a small scroll asks nothing).
pub const MARGIN: usize = 60;
/// More project files than this: the usages aren't counted (only the implementations).
const MAX_COUNTED_FILES: usize = 5000;

/// What the hints are for: the document, its version, the lines (a window around the
/// visible ones, by [`MARGIN`]), and whether a server answers there (one getting ready
/// after the built-in engine's are shown: its own asked then).
pub type HintKey = (DocumentId, u64, usize, usize, bool);
/// What the lenses are for: the document, its version, the index's builds and the files'
/// generation, and whether a server answers there.
pub type LensKey = (DocumentId, u64, u64, u64, bool);

/// A lens part: what a click on it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LensAction {
    Usages,
    Implementations,
    Nothing,
}

/// A lens as worked out: the declaration's name offset, its parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lens {
    pub offset: usize,
    pub parts: Vec<(String, LensAction)>,
}

/// What came back, for the window to show in the tab of its key's document.
#[derive(Debug)]
pub enum Answer {
    Hints(HintKey, Vec<InlayHint>),
    Lenses(LensKey, Vec<Lens>),
    /// The server's hints came empty (or it went): the built-in engine's are asked.
    HintsFromEngine(HintKey),
    /// The server's lenses came empty (or it went): the built-in engine's are asked.
    LensesFromEngine(LensKey),
}

/// Where a job runs and whom it wakes when it's done.
pub struct Runner<'a> {
    pub pool: &'a kernel::Pool,
    pub cancel: &'a kernel::Cancel,
    pub wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// What the built-in engine reads for the hints: the file's language, the index, the
/// file and its text, the bytes asked about.
pub struct HintsInput {
    pub intel: Arc<dyn LanguageIntelligence>,
    pub index: SymbolIndex,
    pub path: PathBuf,
    pub text: Arc<str>,
    pub range: Range<usize>,
}

impl std::fmt::Debug for Runner<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runner").field("wakes", &self.wake.is_some()).finish_non_exhaustive()
    }
}

impl std::fmt::Debug for HintsInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HintsInput").field("range", &self.range).finish_non_exhaustive()
    }
}

/// What a lens job reads: the file's language, the index, the file and its text, the
/// project (its files read for the usages), the files' generation.
pub struct LensInput {
    pub intel: Arc<dyn LanguageIntelligence>,
    pub index: SymbolIndex,
    pub path: PathBuf,
    pub text: Arc<str>,
    pub root: Option<PathBuf>,
    pub queries: Option<Arc<dyn workbench_model::ProjectQueries>>,
    pub generation: u64,
}

impl std::fmt::Debug for LensInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LensInput").field("generation", &self.generation).finish_non_exhaustive()
    }
}

/// What came back from a background job.
#[derive(Debug)]
enum Done {
    Hints(HintKey, Vec<InlayHint>),
    Lenses(LensKey, Vec<Lens>),
}

/// The project's hints and lenses being worked out: what's waited for, the jobs' answers,
/// the usages counted in its files.
#[derive(Debug)]
pub struct InsightJobs {
    tx: Sender<Done>,
    rx: Receiver<Done>,
    hints_due: Option<(HintKey, Instant)>,
    hints_running: Option<HintKey>,
    hints_served: Option<(HintKey, Reply<Vec<InlayHint>>)>,
    lenses_due: Option<(LensKey, Instant)>,
    lenses_running: Option<LensKey>,
    lenses_served: Option<(LensKey, Reply<Vec<ServedLens>>)>,
    /// The usages counted in each file but the one asked about, per files' generation.
    counted: Arc<Mutex<Counted>>,
    /// How many asks were started: a job of the built-in engine, or a server's (the tests check
    /// it's never per frame, whichever answers).
    pub started: u32,
    /// Of them, the hints' (the lenses may start on their own: the index caught up).
    pub hints_started: u32,
}

impl Default for InsightJobs {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx,
            hints_due: None,
            hints_running: None,
            hints_served: None,
            hints_started: 0,
            lenses_due: None,
            lenses_running: None,
            lenses_served: None,
            counted: Arc::default(),
            started: 0,
        }
    }
}

/// When an ask starts: now, later (after its pause), or not at all (already asked).
fn pace<K: PartialEq + Copy>(
    due: &mut Option<(K, Instant)>,
    key: K,
    (delay, now): (Duration, Instant),
) -> bool {
    match *due {
        Some((due_key, at)) if due_key == key => {
            if at > now {
                return false;
            }
            *due = None;
            true
        }
        _ if delay.is_zero() => {
            *due = None;
            true
        }
        _ => {
            *due = Some((key, now + delay));
            false
        }
    }
}

/// A server's reply polled: `None` while it's waited for, its answer (empty if it went).
fn answered<T>(reply: &mut Reply<Vec<T>>) -> Option<Vec<T>> {
    match reply.poll() {
        Polled::Waiting => None,
        Polled::Ready(answer) => Some(answer),
        Polled::Gone => Some(Vec::new()),
    }
}

impl InsightJobs {
    /// The hints for `key` are asked now: `true` when they should start (after the pause
    /// a typed change waits, at once otherwise); `false` while they're worked out or waited.
    pub fn hints_start(&mut self, key: HintKey, typed: bool) -> bool {
        if self.hints_running == Some(key)
            || self.hints_served.as_ref().is_some_and(|(k, _)| *k == key)
        {
            return false;
        }
        let delay = if typed { HINTS_DELAY } else { Duration::ZERO };
        pace(&mut self.hints_due, key, (delay, kernel::time::now()))
    }

    /// The lenses for `key` are asked now: as [`Self::hints_start`], with their own pause.
    pub fn lenses_start(&mut self, key: LensKey, typed: bool) -> bool {
        if self.lenses_running == Some(key)
            || self.lenses_served.as_ref().is_some_and(|(k, _)| *k == key)
        {
            return false;
        }
        let delay = if typed { LENSES_DELAY } else { Duration::ZERO };
        pace(&mut self.lenses_due, key, (delay, kernel::time::now()))
    }

    /// The server's reply for the hints of `key`, waited for.
    pub fn hints_served(&mut self, key: HintKey, reply: Reply<Vec<InlayHint>>) {
        self.started += 1;
        self.hints_started += 1;
        self.hints_served = Some((key, reply));
    }

    /// The server's reply for the lenses of `key`, waited for.
    pub fn lenses_served(&mut self, key: LensKey, reply: Reply<Vec<ServedLens>>) {
        self.started += 1;
        self.lenses_served = Some((key, reply));
    }

    /// The built-in engine's hints for `key`, worked out on a worker.
    pub fn run_hints(&mut self, key: HintKey, input: HintsInput, runner: Runner<'_>) {
        let tx = self.tx.clone();
        self.hints_running = Some(key);
        self.started += 1;
        self.hints_started += 1;
        let Runner { pool, cancel, wake } = runner;
        pool.spawn(kernel::Priority::Background, Some(cancel), move || {
            let hints = built_in_hints(input);
            if tx.send(Done::Hints(key, hints)).is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
    }

    /// The built-in engine's lenses for `key`, counted on a worker.
    pub fn run_lenses(&mut self, key: LensKey, input: LensInput, runner: Runner<'_>) {
        let tx = self.tx.clone();
        let counted = Arc::clone(&self.counted);
        self.lenses_running = Some(key);
        self.started += 1;
        let Runner { pool, cancel, wake } = runner;
        pool.spawn(kernel::Priority::Background, Some(cancel), move || {
            let lenses = built_in_lenses(&input, &counted);
            if tx.send(Done::Lenses(key, lenses)).is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
    }

    /// The servers' answers and the jobs' results that came, in that order.
    pub fn poll(&mut self) -> Vec<Answer> {
        let mut answers = Vec::new();
        if let Some(hints) = self.hints_served.as_mut().and_then(|(_, r)| answered(r))
            && let Some((key, _)) = self.hints_served.take()
        {
            answers.push(if hints.is_empty() {
                Answer::HintsFromEngine(key)
            } else {
                Answer::Hints(key, hints)
            });
        }
        if let Some(served) = self.lenses_served.as_mut().and_then(|(_, r)| answered(r))
            && let Some((key, _)) = self.lenses_served.take()
        {
            answers.push(if served.is_empty() {
                Answer::LensesFromEngine(key)
            } else {
                let lenses = served
                    .into_iter()
                    .map(|l| Lens { offset: l.offset, parts: vec![(l.title, usages_action(true))] })
                    .collect();
                Answer::Lenses(key, lenses)
            });
        }
        for done in self.rx.try_iter() {
            answers.push(match done {
                Done::Hints(key, hints) => {
                    self.hints_running = None;
                    Answer::Hints(key, hints)
                }
                Done::Lenses(key, lenses) => {
                    self.lenses_running = None;
                    Answer::Lenses(key, lenses)
                }
            });
        }
        answers
    }

    /// When a pause ends, for the document `shown` (the editor in front's: a pause waited
    /// for by a tab no longer shown would be due for ever, a frame asked at every frame).
    pub fn deadline(&self, shown: Option<DocumentId>) -> Option<Instant> {
        let ours = |doc| shown == Some(doc);
        [
            self.hints_due.filter(|(k, _)| ours(k.0)).map(|(_, at)| at),
            self.lenses_due.filter(|(k, _)| ours(k.0)).map(|(_, at)| at),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Nothing is waited for or worked out.
    pub fn idle(&self) -> bool {
        self.hints_due.is_none()
            && self.hints_running.is_none()
            && self.hints_served.is_none()
            && self.lenses_due.is_none()
            && self.lenses_running.is_none()
            && self.lenses_served.is_none()
    }
}

/// Usages counted in the other files, per declaration (name, kind, the file it's in),
/// valid for one files' generation.
#[derive(Debug, Default)]
struct Counted {
    generation: u64,
    counts: HashMap<(String, SymbolKind, PathBuf), usize>,
}

/// `offset` moved through `changes` (`None`: it was inside a replaced zone).
pub fn moved(changes: &[document::TextChange], mut offset: usize) -> Option<usize> {
    for change in changes {
        if offset > change.start && offset < change.old_end {
            return None;
        }
        offset = change.map(offset);
    }
    Some(offset)
}

/// The parameters' names at the calls in the bytes asked about, the file's own
/// declarations as its text has them now (not yet in the index).
fn built_in_hints(input: HintsInput) -> Vec<InlayHint> {
    let HintsInput { intel, mut index, path, text, range } = input;
    let mut own = intel.extract(&text);
    own.language = intel.language().to_string().into();
    index.set_file(&path, own);
    let project = code_intelligence::Project::none();
    code_intelligence::inlay::parameter_hints(
        (intel.as_ref(), &index, &project),
        (&path, &text),
        range,
    )
}

/// The lenses of a file's declarations (its types, functions and methods, constructors
/// aside): how many lines use each in the project's own files (not its libraries), how
/// many types implement it / methods override it.
fn built_in_lenses(input: &LensInput, counted: &Mutex<Counted>) -> Vec<Lens> {
    let intel = input.intel.as_ref();
    let naming = intel.naming();
    let file = intel.extract(&input.text);
    let declared: Vec<&code_intelligence::Symbol> = file
        .symbols
        .iter()
        .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method) || s.kind.is_type())
        .filter(|s| !(s.kind == SymbolKind::Method && naming.is_constructor(&s.name)))
        .collect();
    if declared.is_empty() {
        return Vec::new();
    }
    let subtypes = code_intelligence::hierarchy::Subtypes::of(&input.index);
    let relative =
        input.root.as_ref().and_then(|r| input.path.strip_prefix(r).ok()).map(Path::to_path_buf);
    let usages = count_lens_usages(input, (&declared, relative.as_deref()), counted);
    declared
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut parts = Vec::new();
            if let Some(n) = usages.as_ref().and_then(|u| u.get(i)).copied() {
                let label = match n {
                    0 => i18n::t("insight.no_usages"),
                    1 => i18n::t("insight.one_usage"),
                    n if n >= code_intelligence::usages::LIMIT => {
                        i18n::tr!("insight.usages_many", count = n)
                    }
                    n => i18n::tr!("insight.usages", count = n),
                };
                parts.push((label, usages_action(n != 0)));
            }
            let (count, key_one, key_many) = if s.kind.is_type() {
                (
                    subtypes.implementations(&s.fqn).len(),
                    "insight.one_implementation",
                    "insight.implementations",
                )
            } else if let (SymbolKind::Method, Some(container)) = (s.kind, &s.container) {
                (
                    subtypes.overrides(&input.index, (container, &s.name), &naming).len(),
                    "insight.one_override",
                    "insight.overrides",
                )
            } else {
                (0, "", "")
            };
            if count > 0 {
                let label =
                    if count == 1 { i18n::t(key_one) } else { i18n::tr!(key_many, count = count) };
                parts.push((label, LensAction::Implementations));
            }
            Lens { offset: s.offset, parts }
        })
        .filter(|l| !l.parts.is_empty())
        .collect()
}

/// Each declaration's usages (lines) in the project's own files: the other files' counts
/// kept for the files' generation, this file's counted in its text now. `None`: not
/// counted (too many files, no project, its language not searchable).
fn count_lens_usages(
    input: &LensInput,
    (declared, relative): (&[&code_intelligence::Symbol], Option<&Path>),
    counted: &Mutex<Counted>,
) -> Option<Vec<usize>> {
    let queries = input.queries.as_ref()?;
    let relative = relative?;
    let language = input.intel.language().to_string();
    let (extensions, rules) = queries.usage_search(&language, SymbolKind::Class)?;
    let filter = workspace::FileFilter::code(extensions);
    let files: Vec<String> = queries
        .file_list()
        .iter()
        .filter(|f| {
            filter.accepts(f)
                && !kernel::in_dependencies(Path::new(f.as_str()))
                && Path::new(f.as_str()) != relative
        })
        .cloned()
        .collect();
    if files.len() > MAX_COUNTED_FILES {
        return None;
    }
    let query = |s: &code_intelligence::Symbol| UsageQuery {
        name: s.name.to_string(),
        kind: s.kind,
        language: language.clone(),
        declared_in: Some(relative.to_path_buf()),
        declared_line: s.line,
    };
    let all: Vec<UsageQuery> = declared.iter().map(|s| query(s)).collect();
    // This file's own text, as it is now.
    let own_path = relative.to_string_lossy().into_owned();
    let text = Arc::clone(&input.text);
    let read_own = |_: &Path| Some(text.to_string());
    let own = code_intelligence::usages::count_usages(
        (&[own_path], &all, &rules),
        (&read_own, &|| false),
    );
    // The other files': kept for the generation, the missing ones counted (each file read
    // once for all of them).
    let mut kept = counted.lock().ok()?;
    if kept.generation != input.generation {
        kept.generation = input.generation;
        kept.counts.clear();
    }
    let key = |q: &UsageQuery| (q.name.clone(), q.kind, relative.to_path_buf());
    let missing: Vec<UsageQuery> =
        all.iter().filter(|q| !kept.counts.contains_key(&key(q))).cloned().collect();
    if !missing.is_empty() {
        let read = |p: &Path| queries.read_source(p);
        let found =
            code_intelligence::usages::count_usages((&files, &missing, &rules), (&read, &|| false));
        for (q, n) in missing.iter().zip(found) {
            kept.counts.insert(key(q), n);
        }
    }
    Some(
        all.iter()
            .zip(own)
            .map(|(q, own)| {
                (own + kept.counts.get(&key(q)).copied().unwrap_or(0))
                    .min(code_intelligence::usages::LIMIT)
            })
            .collect(),
    )
}

/// What a lens counting usages does: lists them, while someone can and there are some.
pub fn usages_action(any: bool) -> LensAction {
    if any && workbench_model::presence::command(workbench_model::FIND_USAGES) {
        LensAction::Usages
    } else {
        LensAction::Nothing
    }
}

#[cfg(test)]
#[path = "../tests/unit/insight.rs"]
mod tests;
