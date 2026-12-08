//! Code templates: an abbreviation written, then Tab, puts a template's text with places the
//! cursor goes through (`doc` in a page: the whole HTML document). The templates are the
//! languages' (each module's built-in pack, contributed as data and read once when the load
//! is joined), the user's for every project (the config folder's `templates/`) and the
//! project's own (its data folder's `templates/`): the nearer wins. A project's are read on
//! the `templates-io` pool when it opens and when that folder changes, then looked up in
//! memory at Tab; they go with the project. The module names no language and no other module.

use std::sync::Arc;

use code_intelligence::templates::{TemplateLanguage, TemplatePack, TemplateVariable};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};

pub mod application;
mod commands;
mod diagnostics;
mod expander;
mod service;
pub mod settings;
mod state;
pub mod variables;
mod views;

pub use commands::{FROM_SELECTION, MANAGE};
pub use views::manager::{EXTENSION, ManagerView, Opening};

pub use state::State;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("editing.code-templates"),
    name: "Code templates",
    description: "An abbreviation and Tab put a template with places for the cursor: the languages', yours, the project's",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "code", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct CodeTemplatesModule {
    state: Arc<State>,
}

impl Module for CodeTemplatesModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // The user's global templates, for the windows without a project (read when asked).
        let global = code_templates_infra::FsStore::new(None, storage::config_dir());
        self.state.use_global_store(Arc::new(global));
        ctx.contribute(workbench_model::ModuleThreads(&[application::catalog::POOL]));
        ctx.contribute::<Arc<dyn code_intelligence::Expander>>(Arc::new(
            expander::TemplatesExpander(Arc::clone(&self.state)),
        ));
        ctx.contribute::<Arc<dyn code_intelligence::CompletionSource>>(Arc::new(
            expander::TemplatesSource(Arc::clone(&self.state)),
        ));
        for command in commands::contributions() {
            ctx.contribute(command);
        }
        ctx.contribute::<Arc<dyn ui_components::ViewerProvider>>(Arc::new(commands::Views(
            Arc::clone(&self.state),
        )));
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::TemplateSettings(Arc::clone(&self.state)),
        ));
        ctx.contribute::<Arc<dyn workbench_model::ProjectService>>(Arc::new(
            service::TemplatesService(Arc::clone(&self.state)),
        ));
        Ok(())
    }

    /// The load's built-in templates (every module's pack), read once, the variables the
    /// modules contributed and what the languages tell of their templates.
    fn release_idle(&self, idle: std::time::Duration) -> bool {
        self.state.release_idle(idle)
    }

    fn loaded(&self) -> bool {
        self.state.loaded()
    }

    fn joined(&self, loaded: &Arc<extensions::Loaded>) {
        self.state.use_packs(&loaded.all::<TemplatePack>());
        self.state.use_variables(loaded.all::<TemplateVariable>());
        self.state.use_languages(loaded.all::<TemplateLanguage>());
    }

    fn deactivate(&self) {
        self.state.forget();
    }
}

#[cfg(test)]
#[path = "../tests/unit/memory.rs"]
mod memory;

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
