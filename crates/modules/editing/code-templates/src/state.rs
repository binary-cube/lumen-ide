//! What the module keeps while it's on: the built-in templates of the load (its languages'
//! packs, read at their first use and let go when unused for a while: [`State::release_idle`]),
//! the variables other modules contributed, and each open project's templates (held by the
//! project: gone with it).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use code_intelligence::ExpandAt;
use code_intelligence::templates::{TemplateLanguage, TemplatePack, TemplateVariable};
use code_templates_domain::{Catalog, Entry, EntryKey, FileProblem, Scope, Template};
use kernel::sync::Locked;
use reactive::{Inbox, Shared};
use workbench_model::PerProject;

use crate::application::catalog::{TemplatesMessage, TemplatesModel};

/// The module's state, shared by its expander and its service.
#[derive(Default)]
pub struct State {
    /// The load's packs (their texts are the binary's: borrowed, never copied).
    packs: Mutex<Arc<Vec<TemplatePack>>>,
    /// The packs' templates read, and when they were last used (none: not read now).
    built_in: Mutex<Option<(Arc<Catalog>, Instant)>>,
    /// The packs' templates as the manager lists them (the broken ones too), while read.
    built_in_listed: Mutex<Option<(Arc<Vec<Entry>>, Instant)>>,
    variables: Mutex<Arc<Vec<TemplateVariable>>>,
    /// What the load's languages tell of their templates (their places, their parents).
    languages: Mutex<Arc<Vec<TemplateLanguage>>>,
    pub(crate) projects: PerProject<ProjectTemplates>,
    /// Where the user's global templates are kept (given when the module is on; none: a test).
    global_store: Mutex<Option<Arc<dyn code_templates_domain::TemplateStore>>>,
    /// The user's global templates for a window without a project, read when first asked.
    /// When they were last asked for.
    alone: Mutex<Option<(Arc<ProjectTemplates>, Instant)>>,
    /// What the settings switch on.
    switches: Mutex<crate::settings::Switches>,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State").field("projects", &self.projects).finish_non_exhaustive()
    }
}

impl State {
    /// The load's packs, read at their first use.
    pub fn use_packs(&self, packs: &[TemplatePack]) {
        *self.packs.locked() = Arc::new(packs.to_vec());
        *self.built_in.locked() = None;
        *self.built_in_listed.locked() = None;
    }

    /// The built-in templates as the manager lists them (read now if they aren't).
    pub fn built_in_listed(&self) -> Arc<Vec<Entry>> {
        let packs = Arc::clone(&self.packs.locked());
        let mut listed = self.built_in_listed.locked();
        let (entries, used) =
            listed.get_or_insert_with(|| (Arc::new(listed_of(&packs)), kernel::time::now()));
        *used = kernel::time::now();
        Arc::clone(entries)
    }

    /// The built-in templates (those with a problem left out: the load's check says so), read
    /// now if they aren't.
    pub fn built_in(&self) -> Arc<Catalog> {
        let packs = Arc::clone(&self.packs.locked());
        let mut built_in = self.built_in.locked();
        let (catalog, used) =
            built_in.get_or_insert_with(|| (Arc::new(catalog_of(&packs)), kernel::time::now()));
        *used = kernel::time::now();
        Arc::clone(catalog)
    }

    /// What wasn't used for `idle` let go (read again when needed): the built-in templates,
    /// and the global ones of a window without a project. `true` if something was.
    pub fn release_idle(&self, idle: Duration) -> bool {
        let unused = |used: &Instant| used.elapsed() >= idle;
        let catalog = take_if(&self.built_in, |(_, used)| unused(used));
        let listed = take_if(&self.built_in_listed, |(_, used)| unused(used));
        let alone = take_if(&self.alone, |(_, used)| unused(used));
        catalog || listed || alone
    }

    /// Some of its templates are read now (the built-in ones, a window's without a project).
    pub fn loaded(&self) -> bool {
        self.built_in.locked().is_some()
            || self.built_in_listed.locked().is_some()
            || self.alone.locked().is_some()
    }

    /// Every open project's templates read again (a template was written: a global one
    /// reaches them all).
    pub fn stale_all(&self) {
        for templates in self.projects.all() {
            templates.stale();
        }
        if let Some((alone, _)) = self.alone.locked().as_ref() {
            alone.stale();
        }
    }

    /// The variables the load's modules contributed.
    pub fn use_variables(&self, variables: Vec<TemplateVariable>) {
        *self.variables.locked() = Arc::new(variables);
    }

    /// Where the global templates are kept, for a window without a project.
    pub fn use_global_store(&self, store: Arc<dyn code_templates_domain::TemplateStore>) {
        *self.global_store.locked() = Some(store);
    }

    /// What the load's languages tell of their templates.
    pub fn use_languages(&self, languages: Vec<TemplateLanguage>) {
        *self.languages.locked() = Arc::new(languages);
    }

    pub fn languages(&self) -> Arc<Vec<TemplateLanguage>> {
        Arc::clone(&self.languages.locked())
    }

    /// The languages whose templates `language` takes too (nearest first) and the places it
    /// names.
    pub fn lineage(&self, language: &str) -> (Vec<&'static str>, Vec<&'static str>) {
        let places = self
            .languages()
            .iter()
            .filter(|l| l.language == language)
            .flat_map(|l| l.contexts.iter().map(|c| c.id))
            .collect();
        (self.parents(language), places)
    }

    /// The languages whose templates `language` takes too, nearest first (their own parents
    /// after them, each once).
    pub fn parents(&self, language: &str) -> Vec<&'static str> {
        let languages = self.languages();
        let mut found: Vec<&'static str> = Vec::new();
        let mut next = 0;
        let mut asked = language;
        loop {
            let parents = languages.iter().filter(|l| l.language == asked).flat_map(|l| l.parents);
            for parent in parents {
                if *parent != language && !found.contains(parent) {
                    found.push(parent);
                }
            }
            let Some(parent) = found.get(next) else { return found };
            asked = parent;
            next += 1;
        }
    }

    /// What it holds of the load let go (the module turned off).
    pub fn forget(&self) {
        *self.packs.locked() = Arc::default();
        *self.built_in.locked() = None;
        *self.built_in_listed.locked() = None;
        *self.variables.locked() = Arc::default();
        *self.languages.locked() = Arc::default();
        *self.alone.locked() = None;
        *self.global_store.locked() = None;
    }

    /// What the settings switch on, from now on.
    pub fn switch(&self, switches: crate::settings::Switches) {
        *self.switches.locked() = switches;
    }

    pub fn switches(&self) -> crate::settings::Switches {
        *self.switches.locked()
    }

    pub fn variables(&self) -> Arc<Vec<TemplateVariable>> {
        Arc::clone(&self.variables.locked())
    }

    /// The catalogs in force where `at` asks, nearest first: the project's (if it's read),
    /// then the built-in ones.
    pub fn catalogs(&self, at: &ExpandAt<'_>) -> Vec<Arc<Catalog>> {
        let own = match at.project {
            Some(id) => self.projects.get(id).map(|p| p.catalog()),
            None => Some(self.alone()),
        };
        let built_in = self.switches().built_in.then(|| self.built_in());
        own.into_iter().chain(built_in).collect()
    }

    /// The global templates of a window without a project: asked to be read the first time
    /// (on the pool; nothing until then, Tab never waits), what came applied at each ask.
    fn alone(&self) -> Arc<Catalog> {
        let store = self.global_store.locked().clone();
        let mut alone = self.alone.locked();
        if alone.is_none()
            && let Some(store) = store
        {
            let templates = ProjectTemplates::new(store, (None, None));
            templates.stale();
            *alone = Some((Arc::new(templates), kernel::time::now()));
        }
        let Some((templates, used)) = alone.as_mut() else { return Arc::default() };
        *used = kernel::time::now();
        let templates = Arc::clone(templates);
        drop(alone);
        // Applied outside the lock (nothing done while it's held).
        templates.poll();
        templates.catalog()
    }
}

/// `slot`'s value taken if `idle` says so: `true` if it was.
fn take_if<T>(slot: &Mutex<Option<T>>, idle: impl Fn(&T) -> bool) -> bool {
    let mut held = slot.locked();
    let gone = held.as_ref().is_some_and(idle);
    let taken = if gone { held.take() } else { None };
    drop(held);
    // Let go outside the lock.
    taken.is_some()
}

/// The packs' templates that can be used.
fn catalog_of(packs: &[TemplatePack]) -> Catalog {
    Catalog::new(packs.iter().flat_map(|pack| {
        pack.templates()
            .into_iter()
            .filter_map(|data| Template::new(data, (Scope::BuiltIn, pack.module)))
    }))
}

/// The packs' templates as the manager lists them (the broken ones too).
fn listed_of(packs: &[TemplatePack]) -> Vec<Entry> {
    let listed = packs.iter().flat_map(|pack| {
        let read = code_intelligence::templates::read(pack.toml).unwrap_or_default();
        read.into_iter().enumerate().map(|(index, data)| Entry {
            key: EntryKey { scope: Scope::BuiltIn, file: pack.module.to_owned(), index },
            problem: data.problem().map(|p| p.to_string()),
            data,
        })
    });
    listed.collect()
}

/// A project's templates: its model, what reaches it from any thread.
pub struct ProjectTemplates {
    model: Shared<TemplatesModel>,
    inbox: Inbox<TemplatesMessage>,
    /// The project woken when a reading comes (while it's held).
    _woken: Option<kernel::Subscription>,
    /// What tells its files' errors as diagnostics (a project's; none without one).
    reporter: Mutex<Option<crate::diagnostics::Reporter>>,
}

impl std::fmt::Debug for ProjectTemplates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProjectTemplates").field("model", &self.model).finish_non_exhaustive()
    }
}

impl ProjectTemplates {
    /// `store`'s templates (read on `runner`, the pool's by default), `wake` woken when a
    /// reading comes.
    pub fn new(
        store: Arc<dyn code_templates_domain::TemplateStore>,
        (runner, wake): (Option<Arc<dyn kernel::work::Runner>>, Option<kernel::Wake>),
    ) -> Self {
        let model = TemplatesModel::new(store);
        let store = match runner {
            Some(runner) => reactive::Store::run_by(model, runner),
            None => reactive::Store::new(model),
        };
        let model = Shared::from_store(store);
        let inbox = model.inbox();
        let woken = wake.map(|wake| model.add_waker(wake));
        Self { model, inbox, _woken: woken, reporter: Mutex::new(None) }
    }

    /// Its files' errors told by `reporter` from now on.
    pub fn report_to(&self, reporter: crate::diagnostics::Reporter) {
        *self.reporter.locked() = Some(reporter);
    }

    /// Its files' errors told, once per reading (the UI thread).
    pub fn report(&self) {
        let (reading, problems) = self.problems();
        if let Some(reporter) = self.reporter.locked().as_mut() {
            reporter.report((reading, &problems));
        }
    }

    /// Asks for a reading (from any thread).
    pub fn stale(&self) {
        self.inbox.send(TemplatesMessage::Stale);
    }

    /// What came, applied (the UI thread). `true`: something changed.
    pub fn poll(&self) -> bool {
        self.model.drain().changed
    }

    /// The templates as last read.
    pub fn catalog(&self) -> Arc<Catalog> {
        self.model.read(|s| Arc::clone(s.model().catalog.get()))
    }

    /// A reading is asked or going on.
    pub fn busy(&self) -> bool {
        self.model.read(|s| s.model().busy())
    }

    /// What's wrong in their files as last read, and when that was set (its generation's
    /// number: a reporter tells it once per change).
    pub fn problems(&self) -> (u64, Arc<Vec<(Scope, FileProblem)>>) {
        self.model.read(|s| {
            let problems = &s.model().problems;
            (problems.stamp().get(), Arc::clone(problems.get()))
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/state.rs"]
mod tests;
