//! "Canvas" module: the dependency graph around a file, as a canvas you can
//! pan and zoom. On the left, who uses the file; in the center, the file with its classes and
//! functions; on the right, the code of each declaration (the selected one large, with where
//! it is called from) and the files it depends on. Edges link exactly the rows involved.
//!
//! Modes: "Functions" (declarations and their code), "Files" (files only) and "Full
//! code" (files with their first lines of code). Click a file: the canvas centers on
//! it; click a declaration: selects it; click the selected code: opens it in the editor.
//!
//! Drawing is just quads and text (edges are dense dots along a Bézier
//! curve); layout is computed once per graph / mode, not every frame.
//!
//! The module does it all: its command (⌘⇧D) opens the tab, its graph is built here from
//! the project's queries ([`graph`]), a click on a file re-centers it without the app.

mod application;
mod views;
// The views' parts, named as the crate's own (its files see them so).
use views::{edit, graph, keys, layout, paint, search};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ui_components::ds::Pen;

use command_model::{CommandId, CommandSpec};
use workbench_model::{CommandContribution, CommandHandler, ViewAction, WorkbenchHost};

pub use views::graph::CanvasStart;

use code_intelligence::DepGraph;
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use i18n::{t, tr};
use kernel::{Point, Rect, Rgba};
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_components::ds::{self, Ctx};
use ui_components::{
    Dock, ToolContent, ToolWindow, ToolWindowProvider, Viewer, ViewerAction, ViewerKey, ViewerKind,
    ViewerPaint, ViewerProvider,
};
use ui_kit::draw_text;

use views::layout::{Card, CardKind, Layout, Mode};

/// The files the graph reads (the Task Manager's disk column).
pub(crate) static DISK: workbench_model::DiskIo = workbench_model::DiskIo::new();

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("view.canvas"),
    name: "Canvas",
    description: "The dependency graph between files, classes and functions, with their code",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "graph", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct CanvasModule;

impl Module for CanvasModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Its threads: their CPU counts on its row in the Task Manager.
        ctx.contribute(workbench_model::ModuleThreads(&["graph"]));
        ctx.contribute(workbench_model::ModuleCounters { disk: Some(&DISK), traffic: None });
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(Provider));
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: OPEN,
                label: "Dependency Canvas",
                menu: Some(command_model::MenuAt::new(
                    workbench_model::menus::sections::NAVIGATE_HIERARCHY,
                    30,
                )),
                shortcuts: &["CmdOrCtrl+Shift+D"],
            },
            icon: Some("graph"),
            handler: workbench_model::Requiring::new(
                &[command_model::Requires::Project],
                Arc::new(Open),
            ),
        });
        // The zed and sublime presets duplicate the line with ⌘⇧D: no key of the canvas's
        // there.
        for preset in ["zed", "sublime"] {
            ctx.contribute(command_model::bindings::PresetShortcuts {
                preset,
                command: OPEN,
                shortcuts: &[],
            });
        }
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: SEARCH,
                label: "Jump on Canvas",
                menu: None,
                shortcuts: &["CmdOrCtrl+K"],
            },
            icon: Some("search"),
            handler: Arc::new(Search),
        });
        for (id, label, shortcuts, action) in ACTIONS {
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu: None, shortcuts },
                icon: None,
                handler: Arc::new(ViewAction { view: VIEW, action }),
            });
        }
        // Its button on the right: the canvas opens as a tab (lit while it's the active one).
        ctx.contribute::<Arc<dyn ToolWindowProvider>>(Arc::new(ToolWindow {
            id: "canvas",
            icon: "graph",
            title_key: "tooltip.canvas",
            dock: Dock::Right,
            order: 30,
            strip_end: false,
            group: "code",
            toggle: Some(OPEN.0),
            content: ToolContent::Command { command: OPEN.0, tab: Some(EXTENSION) },
        }));
        Ok(())
    }
}

/// The canvas's viewer (where its actions' keys work).
const VIEW: &str = "canvas";

/// The canvas's actions (remappable; the keys they always had): the command, its label, its
/// keys, what the canvas is sent.
pub const ACTIONS: [(CommandId, &str, &[&str], &str); 6] = [
    (CommandId("canvas.zoom_in"), "Zoom In (Canvas)", &["=", "Shift+="], "zoom_in"),
    (CommandId("canvas.zoom_out"), "Zoom Out (Canvas)", &["-"], "zoom_out"),
    (CommandId("canvas.fit"), "Fit (Canvas)", &["0"], "fit"),
    (CommandId("canvas.functions"), "Functions (Canvas)", &["1"], "functions"),
    (CommandId("canvas.files"), "Files (Canvas)", &["2"], "files"),
    (CommandId("canvas.code"), "Code (Canvas)", &["3"], "code"),
];

/// Extension of the canvas's virtual path.
const EXTENSION: &str = "view-canvas";
/// Opens the canvas, centered on the active file (its declaration at the cursor).
pub const OPEN: CommandId = CommandId("view.canvas");
/// "Jump to file or function" on the canvas.
pub const SEARCH: CommandId = CommandId("view.canvas_search");

/// Opens the canvas (with a project): its tab, the graph around the active file.
struct Open;

impl CommandHandler for Open {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        host.project_root().is_some()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(queries) = host.queries() else { return false };
        let focus = host
            .active_file()
            .filter(|f| f.path.extension().is_none_or(|e| e != EXTENSION))
            .map(|f| (f.path, Some(f.line as u32)));
        host.open_view(&t("canvas.title"), EXTENSION, &CanvasStart { queries, focus })
    }
}

/// ⌘K on the canvas: its search.
struct Search;

impl CommandHandler for Search {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        host.view_command("search")
    }
}

#[derive(Debug)]
struct Provider;

impl ViewerProvider for Provider {
    fn id(&self) -> &'static str {
        VIEW
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        let sources = canvas_infra::LocalSources { disk: &DISK };
        Ok(Box::new(Canvas::new(std::sync::Arc::new(sources))))
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub(crate) use views::board::*;
