//! "Structure" module: a side panel with the declaration at the cursor (its colored header,
//! visibility, class, lines), where it is used in the project, the problems in it and
//! the tree of declarations in the file. Everything is clickable: jumps to that location.
//!
//! The panel reads nothing on its own: the app gives it a [`PanelContext`] only when the
//! file, the text or the cursor changes; rows are prepared here once, and drawing only
//! lays them out.

mod application;
mod views;
// The views' parts, named as the crate's own (its files see them so).
use views::usages;

use std::ops::Range;
use std::sync::Arc;

use code_intelligence::{Symbol, SymbolKind, Visibility};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use i18n::{t, tr};
use kernel::cache::{GenerationalCache, Memo};
use kernel::{Point, Rect, Rgba};
use languages::IconSvg;
use render_api::{Layer, Quad, Scene};
use text_layout::{Font, TextSystem};
use ui_components::control::{Control, Controls, Thumb};
use ui_components::ds::{self, Ctx};
use ui_components::{
    Dock, PanelContext, Problem, ToolContent, ToolPanel, ToolPanelAction, ToolWindowProvider,
    Usage, ViewerPaint,
};
use ui_kit::draw_text;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("panel.structure"),
    name: "Structure",
    description: "The panel with the declaration at the cursor, its usages and the file's structure",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "braces", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct StructureModule;

impl Module for StructureModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        kernel::work::limit(views::usages::POOL, views::usages::THREADS);
        ctx.contribute(IconSvg { name: "structure", svg: include_str!("../svg/structure.svg") });
        // Its usages' search: the thread, the files read.
        ctx.contribute(workbench_model::ModuleThreads(&["usages"]));
        ctx.contribute(workbench_model::ModuleCounters {
            disk: Some(&views::usages::DISK),
            traffic: None,
        });
        ctx.contribute::<Arc<dyn ToolWindowProvider>>(Arc::new(Provider));
        // Its toggle, with its shortcut (⌘7 / Alt+7).
        ctx.contribute(workbench_model::CommandContribution {
            spec: command_model::CommandSpec {
                id: TOGGLE,
                label: "Structure",
                // In View › Tool Windows: its tool window's row.
                menu: None,
                shortcuts: &["CmdOrCtrl+7", "Alt+7"],
            },
            icon: Some("structure"),
            handler: Arc::new(workbench_model::ToggleTool("structure")),
        });
        Ok(())
    }
}

/// Shows / hides its panel.
pub const TOGGLE: command_model::CommandId = command_model::CommandId("view.toggle_structure");

#[derive(Debug)]
struct Provider;

/// Its window: a panel on the right, toggled by the app's "Structure" command.
impl ToolWindowProvider for Provider {
    fn id(&self) -> &'static str {
        "structure"
    }

    fn icon(&self) -> &'static str {
        "structure"
    }

    fn title(&self) -> String {
        t("structure.title")
    }

    fn dock(&self) -> Dock {
        Dock::Right
    }

    fn order(&self) -> u16 {
        10
    }

    /// Its group on the strip: what the code holds.
    fn group(&self) -> &'static str {
        "code"
    }

    fn toggle_command(&self) -> Option<&'static str> {
        Some(TOGGLE.0)
    }

    fn content(&self) -> ToolContent {
        ToolContent::Panel
    }

    fn create(&self) -> Option<Box<dyn ToolPanel>> {
        Some(Box::new(StructurePanel::default()))
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub use views::panel::*;
