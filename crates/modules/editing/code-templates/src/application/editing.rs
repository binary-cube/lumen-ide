//! The templates' manager, its model: every template listed (the built-in ones, the global
//! ones, the project's; the broken ones too, to be mended), the one chosen as a draft, its
//! changes saved after a pause in typing — the pause waited on the clock, the write itself
//! kept (a closing manager never loses it) —, a new one, a copy, one moved to another place,
//! one deleted. Its files are read and written on the `templates-io` pool through the store's
//! port; nothing here touches a disk.

use std::sync::Arc;
use std::time::Duration;

use code_intelligence::templates::{TemplateData, TemplateProblem};
use code_templates_domain::{
    Entry, EntryKey, FileProblem, Scope, TemplateStore, entries, file_for, removed, replaced, taken,
};
use kernel::work::Work;
use reactive::{Effects, Later, Model, Tracked, Write};

use super::catalog::POOL;

/// The pause in typing after which a draft is saved.
pub const SAVE_PAUSE: Duration = Duration::from_millis(600);

/// The template being edited: where it's kept (none: new, not saved yet), the place it goes,
/// what it says, and what keeps it from being saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub key: Option<EntryKey>,
    pub scope: Scope,
    pub data: TemplateData,
    pub problem: Option<Problem>,
}

impl Draft {
    /// Whether it can be changed (a built-in one is duplicated first).
    pub fn editable(&self) -> bool {
        self.scope != Scope::BuiltIn
    }
}

/// What keeps a draft from being saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The template's own (no abbreviation, a body that can't be read…).
    Template(TemplateProblem),
    /// An abbreviation another template of its place has in one of its languages.
    Taken(String),
}

/// Where the draft's saving is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Saving {
    /// Nothing to save.
    #[default]
    Saved,
    /// Changed: saved after the pause.
    Waiting,
    /// Being written.
    Writing,
    /// The last write failed (why).
    Failed(String),
}

/// The manager.
pub struct Manager {
    store: Arc<dyn TemplateStore>,
    built_in: Arc<Vec<Entry>>,
    /// Every template, the built-in ones first, then the global ones, then the project's.
    pub listed: Tracked<Arc<Vec<Entry>>>,
    /// The files that can't be read.
    pub problems: Tracked<Arc<Vec<FileProblem>>>,
    pub draft: Tracked<Option<Draft>>,
    pub saving: Tracked<Saving>,
    /// Templates were written: the editor's catalogs are read again (the view says so).
    pub written: Tracked<u64>,
    /// Readings asked and started, the last come.
    asked: Tracked<u64>,
    started: u64,
    read: u64,
    /// Saves asked (each change: one more), waited out, written.
    changes: Tracked<u64>,
    due: Tracked<u64>,
    saved: u64,
    /// The draft as it was when its save fell due (another chosen since is not the one
    /// written), and those being written, by their save.
    due_draft: Option<Draft>,
    writing: Vec<(u64, Draft)>,
    /// What's to be done to the files besides saving the draft (a deletion), in order.
    orders: Tracked<Vec<(u64, Order)>>,
    ordered: u64,
}

impl std::fmt::Debug for Manager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Manager").field("draft", self.draft.get()).finish()
    }
}

/// A change to the files other than the draft's save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    Delete(EntryKey, Option<String>),
}

/// What reaches it.
#[derive(Debug)]
pub enum ManagerMessage {
    /// The files may have changed: read them again.
    Stale,
    Read(u64, Option<(Vec<Entry>, Vec<FileProblem>)>),
    /// The template at this key chosen: its draft.
    Choose(EntryKey),
    /// A new template in a place (its first language, if any).
    New(Scope, Option<String>),
    /// A copy of the template at this key, in a place one can change.
    Duplicate(EntryKey),
    /// The draft changed.
    Edit(TemplateData),
    /// The draft kept somewhere else.
    Move(Scope),
    /// The template at this key deleted.
    Delete(EntryKey),
    /// Save now (the manager closing).
    Flush,
    /// The pause after change `n` passed.
    Due(u64),
    /// Change `n` written (where it's kept now) or not (why).
    Written(u64, Result<EntryKey, String>),
    /// Order `n` done.
    Done(u64, Result<(), String>),
}

impl Manager {
    /// A manager over `store`, with the load's built-in templates: its files read once it's
    /// sent [`ManagerMessage::Stale`].
    pub fn new(store: Arc<dyn TemplateStore>, built_in: Vec<Entry>) -> Self {
        let built_in = Arc::new(built_in);
        Self {
            store,
            listed: Tracked::new(Arc::clone(&built_in)),
            built_in,
            problems: Tracked::new(Arc::new(Vec::new())),
            draft: Tracked::new(None),
            saving: Tracked::new(Saving::Saved),
            written: Tracked::new(0),
            asked: Tracked::new(0),
            started: 0,
            read: 0,
            changes: Tracked::new(0),
            due: Tracked::new(0),
            saved: 0,
            due_draft: None,
            writing: Vec::new(),
            orders: Tracked::new(Vec::new()),
            ordered: 0,
        }
    }

    /// A reading is going on.
    pub fn reading(&self) -> bool {
        self.read < *self.asked.get()
    }

    /// The draft's problem, against what's listed.
    fn checked(&self, mut draft: Draft) -> Draft {
        draft.problem = match draft.data.problem() {
            Some(problem) => Some(Problem::Template(problem)),
            None => taken(self.listed.get(), (draft.scope, draft.key.as_ref()), &draft.data)
                .map(|a| Problem::Taken(a.to_owned())),
        };
        draft
    }

    /// `draft` shown and, if it can be, saved after the pause.
    fn change(&mut self, draft: Draft, write: &mut Write) {
        let draft = self.checked(draft);
        let savable = draft.editable() && draft.problem.is_none();
        self.draft.set(write, Some(draft));
        if savable {
            self.saving.set_if_changed(write, Saving::Waiting);
            self.changes.update(write, |n| *n += 1);
        }
    }

    /// The draft's waiting save made due now (before another draft takes its place).
    fn flush(&mut self, write: &mut Write) {
        if *self.saving.get() == Saving::Waiting {
            let n = *self.changes.get();
            self.due_draft = self.draft.get().clone();
            self.due.set_if_changed(write, n);
            self.saving.set(write, Saving::Writing);
        }
    }

    fn entry(&self, key: &EntryKey) -> Option<&Entry> {
        self.listed.get().iter().find(|e| &e.key == key)
    }
}

impl Model for Manager {
    type Message = ManagerMessage;
    const NAME: &'static str = "code-templates-manager";

    fn apply(&mut self, message: ManagerMessage, write: &mut Write) {
        match message {
            ManagerMessage::Stale => self.asked.update(write, |n| *n += 1),
            ManagerMessage::Read(n, read) => {
                if n <= self.read {
                    return;
                }
                self.read = n;
                let Some((mut listed, problems)) = read else { return };
                let mut all = (*self.built_in).clone();
                all.append(&mut listed);
                self.listed.set(write, Arc::new(all));
                self.problems.set(write, Arc::new(problems));
                // The draft's problem against what's there now.
                if let Some(draft) = self.draft.get().clone() {
                    let draft = self.checked(draft);
                    self.draft.set_if_changed(write, Some(draft));
                }
            }
            ManagerMessage::Choose(key) => {
                let Some(entry) = self.entry(&key) else { return };
                let entry = entry.clone();
                self.flush(write);
                let draft = Draft {
                    key: Some(key.clone()),
                    scope: key.scope,
                    data: entry.data,
                    problem: None,
                };
                let draft = self.checked(draft);
                self.draft.set(write, Some(draft));
            }
            ManagerMessage::New(scope, language) => {
                self.flush(write);
                let data = TemplateData {
                    id: Some(new_id()),
                    languages: language.into_iter().collect(),
                    ..TemplateData::default()
                };
                let draft = self.checked(Draft { key: None, scope, data, problem: None });
                self.draft.set(write, Some(draft));
            }
            ManagerMessage::Duplicate(key) => {
                let Some(entry) = self.entry(&key).cloned() else { return };
                self.flush(write);
                let scope = if key.scope == Scope::BuiltIn { Scope::Global } else { key.scope };
                let mut data = entry.data;
                data.id = Some(new_id());
                // A copy beside it: renamed, so the two don't answer the same Tab. A built-in
                // one's copy keeps its name: it hides the built-in one, as meant.
                if scope == key.scope {
                    data.abbreviations =
                        data.abbreviations.iter().map(|a| format!("{a}-copy")).collect();
                }
                self.change(Draft { key: None, scope, data, problem: None }, write);
            }
            ManagerMessage::Edit(data) => {
                let Some(mut draft) = self.draft.get().clone() else { return };
                if !draft.editable() || draft.data == data {
                    return;
                }
                draft.data = data;
                self.change(draft, write);
            }
            ManagerMessage::Move(scope) => {
                let Some(mut draft) = self.draft.get().clone() else { return };
                if scope == Scope::BuiltIn || !draft.editable() || draft.scope == scope {
                    return;
                }
                draft.scope = scope;
                self.change(draft, write);
            }
            ManagerMessage::Delete(key) => {
                if key.scope == Scope::BuiltIn {
                    return;
                }
                let id = self.entry(&key).and_then(|e| e.data.id.clone());
                if self.draft.get().as_ref().is_some_and(|d| d.key.as_ref() == Some(&key)) {
                    self.draft.set(write, None);
                    self.saving.set_if_changed(write, Saving::Saved);
                }
                let n = self.ordered + self.orders.get().len() as u64 + 1;
                self.orders.update(write, |o| o.push((n, Order::Delete(key, id))));
            }
            ManagerMessage::Flush => self.flush(write),
            ManagerMessage::Due(n) => {
                if n == *self.changes.get() {
                    self.flush(write);
                }
            }
            ManagerMessage::Written(n, result) => {
                self.saved = self.saved.max(n);
                let at = self.writing.iter().position(|(m, _)| *m == n);
                let written = at.map(|at| self.writing.remove(at).1);
                match result {
                    Ok(key) => {
                        // Where it's kept now, told only to the draft that was written.
                        if let Some(mut draft) = self.draft.get().clone()
                            && written.as_ref().is_some_and(|w| same_template(w, &draft))
                        {
                            draft.key = Some(key);
                            self.draft.set(write, Some(draft));
                        }
                        if n == *self.changes.get() {
                            self.saving.set(write, Saving::Saved);
                        }
                        self.written.update(write, |w| *w += 1);
                    }
                    Err(why) => self.saving.set(write, Saving::Failed(why)),
                }
                self.asked.update(write, |a| *a += 1);
            }
            ManagerMessage::Done(n, result) => {
                self.ordered = self.ordered.max(n);
                self.orders.update(write, |o| o.retain(|(m, _)| *m > n));
                if let Err(why) = result {
                    self.saving.set(write, Saving::Failed(why));
                }
                self.written.update(write, |w| *w += 1);
                self.asked.update(write, |a| *a += 1);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ManagerMessage>) {
        let asked = *self.asked.get();
        if self.started < asked {
            self.started = asked;
            let store = Arc::clone(&self.store);
            let job = move || ManagerMessage::Read(asked, Some(read_listed(store.as_ref())));
            run.start_or(Work::on(POOL), ("read", asked), (job, ManagerMessage::Read(asked, None)));
        }
        let changes = *self.changes.get();
        if *self.saving.get() == Saving::Waiting {
            let later = Later { delay: SAVE_PAUSE, work: Work::on(POOL) };
            run.start_after(later, ("pause", changes), move || ManagerMessage::Due(changes));
        }
        let due = *self.due.get();
        if due > self.saved
            && let Some(draft) = self.due_draft.take()
        {
            self.saved = due;
            self.writing.push((due, draft.clone()));
            let store = Arc::clone(&self.store);
            let job = move || ManagerMessage::Written(due, save(store.as_ref(), &draft));
            let fell = ManagerMessage::Written(due, Err("the write stopped".to_owned()));
            run.start_kept_or(Work::on(POOL), ("write", due), (job, fell));
        }
        if let Some((n, order)) = self.orders.get().first().cloned()
            && n > self.ordered
        {
            let store = Arc::clone(&self.store);
            let job = move || ManagerMessage::Done(n, carry_out(store.as_ref(), &order));
            let fell = ManagerMessage::Done(n, Err("the change stopped".to_owned()));
            run.start_kept_or(Work::on(POOL), ("order", n), (job, fell));
        }
    }
}

/// Whether `a` and `b` are drafts of one template: the same identity, else (one without, a
/// file written by hand) kept in the same place.
fn same_template(a: &Draft, b: &Draft) -> bool {
    match (&a.data.id, &b.data.id) {
        (Some(x), Some(y)) => x == y,
        _ => a.key == b.key && a.scope == b.scope,
    }
}

/// A new template's identity.
fn new_id() -> String {
    kernel::id::uuid_text(kernel::id::new_uuid())
}

/// The global templates and the project's as the manager lists them, and the files that
/// can't be read.
fn read_listed(store: &dyn TemplateStore) -> (Vec<Entry>, Vec<FileProblem>) {
    let mut listed = Vec::new();
    let mut problems = Vec::new();
    for scope in [Scope::Global, Scope::Project] {
        let (files, unread) = store.files(scope);
        let (read, wrong) = entries(scope, &files);
        listed.extend(read);
        problems.extend(unread);
        problems.extend(wrong);
    }
    (listed, problems)
}

/// The text of file `file` of `scope` ("" if it isn't there yet); refused when it's there but
/// couldn't be read (too long, not text): writing over it would lose it.
fn text_of(store: &dyn TemplateStore, (scope, file): (Scope, &str)) -> Result<String, String> {
    let (files, unread) = store.files(scope);
    if let Some(problem) = unread.iter().find(|p| p.file == file) {
        return Err(format!("{file} can't be read: {}", problem.message));
    }
    Ok(files.into_iter().find(|(name, _)| name == file).map(|(_, text)| text).unwrap_or_default())
}

/// `draft` written where it goes (its own file, or its first language's when it's new or
/// moved, taken out of where it was): where it's kept now.
fn save(store: &dyn TemplateStore, draft: &Draft) -> Result<EntryKey, String> {
    let stays = draft.key.as_ref().filter(|k| k.scope == draft.scope);
    let file = stays.map_or_else(|| file_for(&draft.data), |k| k.file.clone());
    let index = stays.map(|k| k.index);
    let text = text_of(store, (draft.scope, &file))?;
    let written = replaced(&text, (index, &draft.data)).map_err(|e| e.to_string())?;
    store.write(draft.scope, (&file, &written))?;
    // Moved: taken out of where it was.
    if let Some(old) = draft.key.as_ref().filter(|k| k.scope != draft.scope) {
        carry_out(store, &Order::Delete(old.clone(), draft.data.id.clone()))?;
    }
    let read = code_intelligence::templates::read(&written).map_err(|e| e.to_string())?;
    let at = read
        .iter()
        .position(|t| t.id.is_some() && t.id == draft.data.id)
        .or(index)
        .unwrap_or(read.len().saturating_sub(1));
    Ok(EntryKey { scope: draft.scope, file, index: at })
}

/// `order` done on the files.
fn carry_out(store: &dyn TemplateStore, order: &Order) -> Result<(), String> {
    match order {
        Order::Delete(key, id) => {
            let text = text_of(store, (key.scope, &key.file))?;
            match removed(&text, (key.index, id.as_deref())).map_err(|e| e.to_string())? {
                Some(left) => store.write(key.scope, (&key.file, &left)),
                None => store.remove(key.scope, &key.file),
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/editing.rs"]
mod tests;
