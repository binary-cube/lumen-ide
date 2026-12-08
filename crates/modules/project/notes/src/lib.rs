//! The project's notes (plan 118): notes with a title and as much Markdown as they need,
//! split into pages linked to each other by relative paths, with images and files attached,
//! colored, labeled, pinned, kept in folders — all in the project's own folder
//! (`<project dir>/notes/<uuid>/`), never in Git's way.
//!
//! - **The Notes window** (left, after the agents'): the notes' tree, its search and
//!   filters, what a row's menu does.
//! - **A note's page** opens as any Markdown file does (its text beside its preview), with
//!   the note's bar above it: its title, color and labels, its pages, the formats, a
//!   reference to another note or page, an attachment.
//!
//! Lazy: the project's service only notes where the project is; the notes are read when the
//! window or a page first shows, and let go with the last of them.

mod application;
mod views;

use std::path::Path;
use std::sync::Arc;

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use notes_domain::NotesStore;
use ui_components::editor_toolbar::{EditorToolbar, EditorToolbarProvider, ToolbarContext};
use ui_components::{Dock, ToolContent, ToolPanel, ToolWindowProvider};

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("project.notes"),
    name: "Notes",
    description: "Notes kept in the project: Markdown pages, attachments, folders, labels, search",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "notebook", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct NotesModule;

impl Module for NotesModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        ctx.contribute(workbench_model::ModuleThreads(&[application::notes::POOL]));
        ctx.contribute::<Arc<dyn ToolWindowProvider>>(Arc::new(Window));
        ctx.contribute::<Arc<dyn workbench_model::ProjectService>>(Arc::new(Service));
        ctx.contribute::<Arc<dyn EditorToolbarProvider>>(Arc::new(PageBar));
        Ok(())
    }
}

/// The disk's port for the project at `root` (the one place naming the infrastructure).
fn store(root: &Path) -> Arc<dyn NotesStore> {
    Arc::new(notes_infra::FsNotes::new(root))
}

/// Project `id`'s notes (made now if nothing shows them).
pub(crate) fn live(id: kernel::ProjectId) -> Option<Arc<application::Live>> {
    application::live(id, store)
}

/// The Notes window: a panel on the left, after the agents'.
#[derive(Debug)]
struct Window;

impl ToolWindowProvider for Window {
    fn id(&self) -> &'static str {
        "notes"
    }

    fn icon(&self) -> &'static str {
        "notebook"
    }

    fn title(&self) -> String {
        i18n::t("notes.window")
    }

    fn dock(&self) -> Dock {
        Dock::Left
    }

    /// After the agents' sessions.
    fn order(&self) -> u16 {
        120
    }

    fn requires(&self) -> &'static [command_model::Requires] {
        &[command_model::Requires::Project]
    }

    fn content(&self) -> ToolContent {
        ToolContent::Panel
    }

    fn create(&self) -> Option<Box<dyn ToolPanel>> {
        Some(Box::new(views::panel::NotesPanel::default()))
    }
}

/// The project's service: where the project is noted (nothing read), the notes' folder
/// heard as the user's files.
#[derive(Debug)]
struct Service;

impl workbench_model::ProjectService for Service {
    fn attach(&self, project: &workbench_model::ProjectContext<'_>) -> Vec<kernel::Subscription> {
        vec![application::attach(project.id, (project.root, project.events))]
    }

    fn own_dirs(&self) -> &'static [&'static str] {
        &[notes_domain::FOLDER]
    }
}

/// The bar of a note's pages.
#[derive(Debug)]
struct PageBar;

impl EditorToolbarProvider for PageBar {
    fn id(&self) -> &'static str {
        "notes.page"
    }

    fn by_place(&self) -> bool {
        true
    }

    /// Only a page of a note of the open project (`<notes>/<uuid>/pages/<name>.md`); its
    /// notes taken when it opens (read then if nothing showed them).
    fn open(&self, context: &ToolbarContext<'_>) -> Option<Box<dyn EditorToolbar>> {
        let id = context.project?;
        let (note, page) = views::bar::page_at(context.path)?;
        let live = live(id)?;
        Some(Box::new(views::bar::NoteBar::new(live, (note, page), Arc::clone(&context.wake))))
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
