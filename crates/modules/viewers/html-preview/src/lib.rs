//! A page shown as it renders (plan 112g), only when asked: an `.html` file opens as its code
//! (its corner shows the browsers, another module's); "Preview here" by an engine there is, in
//! its "Open In ›", or "Preview Page" from the palette shows the page beside the code
//! (`WorkbenchHost::show_preview`: this module's provider is offered only on request). The page is served from its folder by the
//! host's engine (the app's own while it's there, or the system's, as chosen), its scripts on
//! or off, made again when the file is saved; its corner offers the engine, the scripts and
//! "Open In" any browser installed (`contracts::browsers`: whoever finds them answers; nobody,
//! the default browser). What's chosen for a page is kept while the app runs.

pub mod application;
mod corner;
pub mod settings;
pub mod sleeping;
pub mod views;

use std::path::Path;
use std::sync::Arc;

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use html_preview_domain::is_page;
use ui_components::{Viewer, ViewerKind, ViewerProvider};
use workbench_model::{CommandContribution, CommandHandler, WorkbenchHost};

use views::{Chosen, HtmlPreview};

/// Its view's provider's id (what the host is asked to show).
pub const PROVIDER: &str = "html-preview";

/// Shows the active page beside its code.
pub const SHOW: command_model::CommandId = command_model::CommandId("html_preview.show");

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("viewer.html-preview"),
    name: "Page Preview",
    description: "A page shown as it renders, beside its code, when asked",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "eye", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct HtmlPreviewModule;

impl Module for HtmlPreviewModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        let chosen = Chosen::default();
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(Provider(Arc::clone(&chosen))));
        // "Preview here" by an engine there is, in the page's "Open In ›" (the tab's, the
        // editor's menus), beside the browsers the corner shows.
        ctx.contribute(workbench_model::ListedMenuItems {
            id: "html_preview.here",
            icon: Some("eye"),
            places: &[workbench_model::MenuPlace::Tab, workbench_model::MenuPlace::Editor],
            section: workbench_model::MenuSection::OpenIn,
            list: Arc::new(corner::HowToShow { chosen }),
        });
        ctx.contribute(CommandContribution {
            spec: command_model::CommandSpec {
                id: SHOW,
                label: "Preview Page",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("eye"),
            handler: Arc::new(Show),
        });
        // Its pages left alone, asleep when the user chose it (the shared settings block).
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            &settings::SLEEP,
        ));
        Ok(())
    }
}

/// The page's view, offered only on request.
#[derive(Debug)]
struct Provider(Chosen);

impl ViewerProvider for Provider {
    fn id(&self) -> &'static str {
        PROVIDER
    }

    fn on_request(&self) -> bool {
        true
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        is_page(path).then_some(ViewerKind::Preview)
    }

    fn open(&self, path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(HtmlPreview::new(path, Arc::clone(&self.0))))
    }
}

/// "Preview Page" (the palette's): the active page shown beside its code, by the engine chosen
/// for it before (else the default one). The corner's eye offers the choice first.
#[derive(Debug)]
struct Show;

impl CommandHandler for Show {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.active_path().is_some_and(|p| is_page(&p))
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        host.active_path().is_some_and(|p| is_page(&p)) && host.show_preview(PROVIDER)
    }
}

i18n::module_texts!();
