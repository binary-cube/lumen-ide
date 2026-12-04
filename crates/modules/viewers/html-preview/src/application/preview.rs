//! A page's preview, as a model: the page and what's chosen for it, its state, and its id —
//! a new one each time it must be made again (the file saved, an engine or the scripts
//! changed), since another id is another page for the host.

use std::path::{Path, PathBuf};

use contracts::browsers::BrowserChoice;
use html_preview_domain::{Choices, EngineChoice, Page};
use workbench_model::WebEngines;

/// What the page is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageState {
    /// Asked of the engine, not drawn yet.
    Loading,
    Shown,
    /// No engine could make it (none here, the one chosen missing).
    Failed,
}

/// What the host told last, for the view's menus: the engines here, the browsers found
/// (`None`: being looked for, or nobody finds them).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub engines: WebEngines,
    pub browsers: Option<Vec<BrowserChoice>>,
}

/// A page's preview (see the module's doc).
#[derive(Debug, Clone)]
pub struct Preview {
    path: PathBuf,
    page: Option<Page>,
    choices: Choices,
    state: PageState,
    id: u128,
    /// The editor's text had unsaved changes at the last word (a save is the change back).
    unsaved: bool,
}

impl Preview {
    /// The preview of the page at `path`, with what was chosen for it before.
    pub fn new(path: &Path, choices: Choices) -> Self {
        Self {
            path: path.to_path_buf(),
            page: html_preview_domain::page_of(path, None),
            choices,
            state: PageState::Loading,
            id: kernel::id::new_uuid(),
            unsaved: false,
        }
    }

    /// The project it's in known (told as its view opens): served from it, the page made
    /// again if that changed it.
    pub fn set_project(&mut self, project: Option<&Path>) {
        let page = html_preview_domain::page_of(&self.path, project);
        if page != self.page {
            self.page = page;
            self.again();
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn page(&self) -> Option<&Page> {
        self.page.as_ref()
    }

    pub fn choices(&self) -> Choices {
        self.choices
    }

    pub fn state(&self) -> PageState {
        self.state
    }

    /// The page's id now (another: another page).
    pub fn id(&self) -> u128 {
        self.id
    }

    /// The page made again: a new id, loading.
    fn again(&mut self) {
        self.id = kernel::id::new_uuid();
        self.state = PageState::Loading;
    }

    /// The engine chosen; the page made again if it's another (`true` then).
    pub fn choose_engine(&mut self, engine: EngineChoice) -> bool {
        if self.choices.engine == engine {
            return false;
        }
        self.choices.engine = engine;
        self.again();
        true
    }

    /// The page made again from its files (asked: a stylesheet changed beside it).
    pub fn reload(&mut self) {
        self.again();
    }

    /// The scripts turned on or off; the page made again.
    pub fn toggle_scripts(&mut self) {
        self.choices.scripts = !self.choices.scripts;
        self.again();
    }

    /// Whether the editor's text has unsaved changes now: a save (unsaved, then not) makes the
    /// page again from the file (`true` then).
    pub fn set_unsaved(&mut self, unsaved: bool) -> bool {
        let saved = self.unsaved && !unsaved;
        if saved {
            self.again();
        }
        self.unsaved = unsaved;
        saved
    }

    /// The page drawn (`true`), or not made (`false`).
    pub fn told(&mut self, shown: bool) {
        self.state = if shown { PageState::Shown } else { PageState::Failed };
    }

    /// The engine that shows it, given those here: the one chosen, else the app's own while
    /// it's there, else the system's.
    pub fn engine_shown(&self, engines: WebEngines) -> EngineChoice {
        match self.choices.engine {
            EngineChoice::Default if engines.own => EngineChoice::Own,
            EngineChoice::Default => EngineChoice::System,
            chosen => chosen,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/preview.rs"]
mod tests;
