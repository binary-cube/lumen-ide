//! What the module keeps while it's on: the built-in templates of the load (its languages'
//! packs, read once), the variables other modules contributed, and each open project's
//! templates (held by the project: gone with it).

use std::sync::{Arc, Mutex};

use code_intelligence::ExpandAt;
use code_intelligence::templates::{TemplateLanguage, TemplatePack, TemplateVariable};
use code_templates_domain::{Catalog, Entry, EntryKey, Scope, Template};
use kernel::sync::Locked;
use reactive::{Inbox, Shared};
use workbench_model::PerProject;

use crate::application::catalog::{TemplatesMessage, TemplatesModel};

/// The module's state, shared by its expander and its service.
#[derive(Default)]
pub struct State {
    built_in: Mutex<Arc<Catalog>>,
    /// The packs' templates as the manager lists them (the broken ones too).
    built_in_listed: Mutex<Arc<Vec<Entry>>>,
    variables: Mutex<Arc<Vec<TemplateVariable>>>,
    /// What the load's languages tell of their templates (their places, their parents).
    languages: Mutex<Arc<Vec<TemplateLanguage>>>,
    pub(crate) projects: PerProject<ProjectTemplates>,
    /// Where the user's global templates are kept (given when the module is on; none: a test).
    global_store: Mutex<Option<Arc<dyn code_templates_domain::TemplateStore>>>,
    /// The user's global templates for a window without a project, read when first asked.
    alone: Mutex<Option<Arc<ProjectTemplates>>>,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State").field("projects", &self.projects).finish_non_exhaustive()
    }
}

impl State {
    /// The load's packs read (those with a problem left out: the load's check says so).
    pub fn use_packs(&self, packs: &[TemplatePack]) {
        let templates = packs.iter().flat_map(|pack| {
            pack.templates()
                .into_iter()
                .filter_map(|data| Template::new(data, (Scope::BuiltIn, pack.module)))
        });
        *self.built_in.locked() = Arc::new(Catalog::new(templates));
        let listed = packs.iter().flat_map(|pack| {
            let read = code_intelligence::templates::read(pack.toml).unwrap_or_default();
            read.into_iter().enumerate().map(|(index, data)| Entry {
                key: EntryKey { scope: Scope::BuiltIn, file: pack.module.to_owned(), index },
                problem: data.problem().map(|p| p.to_string()),
                data,
            })
        });
        *self.built_in_listed.locked() = Arc::new(listed.collect());
    }

    /// The built-in templates as the manager lists them.
    pub fn built_in_listed(&self) -> Arc<Vec<Entry>> {
        Arc::clone(&self.built_in_listed.locked())
    }

    /// Every open project's templates read again (a template was written: a global one
    /// reaches them all).
    pub fn stale_all(&self) {
        for templates in self.projects.all() {
            templates.stale();
        }
        if let Some(alone) = self.alone.locked().as_ref() {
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
        *self.built_in.locked() = Arc::new(Catalog::default());
        *self.built_in_listed.locked() = Arc::default();
        *self.variables.locked() = Arc::default();
        *self.languages.locked() = Arc::default();
        *self.alone.locked() = None;
        *self.global_store.locked() = None;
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
        own.into_iter().chain(std::iter::once(self.built_in())).collect()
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
            *alone = Some(Arc::new(templates));
        }
        let Some(templates) = alone.clone() else { return Arc::default() };
        drop(alone);
        // Applied outside the lock (nothing done while it's held).
        templates.poll();
        templates.catalog()
    }

    pub fn built_in(&self) -> Arc<Catalog> {
        Arc::clone(&self.built_in.locked())
    }
}

/// A project's templates: its model, what reaches it from any thread.
pub struct ProjectTemplates {
    model: Shared<TemplatesModel>,
    inbox: Inbox<TemplatesMessage>,
    /// The project woken when a reading comes (while it's held).
    _woken: Option<kernel::Subscription>,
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
        Self { model, inbox, _woken: woken }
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
}
