//! The module's commands and its tab: "Code Templates…" opens the manager (brought to the
//! front if it's open), "Save Selection as Template…" opens it on a new template holding the
//! editor's selection, in the file's language.

use std::path::Path;
use std::sync::Arc;

use command_model::{CommandId, CommandSpec, MenuAt, Requires};
use ui_components::{Viewer, ViewerKind, ViewerProvider};
use workbench_model::{CommandContribution, CommandHandler, WorkbenchHost};

use crate::state::State;
use crate::views::manager::{self, ManagerView, Opening};

/// The templates' manager, in its tab.
pub const MANAGE: CommandId = CommandId("code.templates");
/// A new template from what's selected in the editor.
pub const FROM_SELECTION: CommandId = CommandId("code.template_from_selection");

/// Its commands, in the Code menu's assists (after "Surround with Template").
pub(crate) fn contributions() -> [CommandContribution; 2] {
    [
        CommandContribution {
            spec: CommandSpec {
                id: MANAGE,
                label: "Code Templates…",
                menu: Some(MenuAt::new(workbench_model::menus::sections::CODE_ASSIST, 16)),
                shortcuts: &[],
            },
            icon: Some("braces"),
            handler: Arc::new(Manage),
        },
        CommandContribution {
            spec: CommandSpec {
                id: FROM_SELECTION,
                label: "Save Selection as Template…",
                menu: Some(MenuAt::new(workbench_model::menus::sections::CODE_ASSIST, 17)),
                shortcuts: &[],
            },
            icon: Some("copy-plus"),
            handler: Arc::new(FromSelection),
        },
    ]
}

/// The manager's tab, opened or brought to the front, told the window's project and, if
/// given, a new template's body and language.
fn open(host: &mut dyn WorkbenchHost, new: Option<(String, Option<String>)>) -> bool {
    let opening = Opening { project: host.project_root(), new };
    host.open_view(&i18n::t("code_templates.window"), manager::EXTENSION, &opening)
}

/// [`MANAGE`].
struct Manage;

impl CommandHandler for Manage {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        open(host, None)
    }
}

/// [`FROM_SELECTION`]: only while text is selected in a file's editor.
struct FromSelection;

impl CommandHandler for FromSelection {
    fn requires(&self) -> &'static [Requires] {
        &[Requires::TextFile]
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(body) = host.selected_text().filter(|s| !s.trim().is_empty()) else {
            return false;
        };
        let language = host.active_path().and_then(|path| host.language_of(&path));
        open(host, Some((body, language)))
    }
}

/// The manager's tab, by its extension.
#[derive(Debug)]
pub(crate) struct Views(pub Arc<State>);

impl ViewerProvider for Views {
    fn id(&self) -> &'static str {
        "code-templates"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == manager::EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ManagerView::new(Arc::clone(&self.0))))
    }
}
