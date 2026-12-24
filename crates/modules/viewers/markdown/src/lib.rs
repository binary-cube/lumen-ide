//! Markdown module: rendered preview of `.md` files, next to the source (Editor /
//! Split / Preview). Layout is built directly from `pulldown-cmark` events — CommonMark
//! with GitHub's flavor (tables, task lists, alerts, footnotes, autolinks, emoji, anchors)
//! and the HTML READMEs use — and reused as long as the source and width stay the same.
//! Everything is drawn on the GPU, like the editor.

mod application;
mod blocks;
mod budget;
mod build;
mod building;
mod diagrams;
use markdown_text::{html, inline};
mod jobs;
mod layout;
mod math;
mod mermaid;
mod pressing;
mod select;
mod settings;
mod sync;
mod tiles;
mod views;
use views::view;
mod walk;
mod web;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::control::{BarThumb, Control, Controls, Thumb};
use ui_components::ds;
use ui_components::{AppRequest, Viewer, ViewerAction, ViewerKind, ViewerPaint, ViewerProvider};
use ui_kit::{draw_icon, draw_text};

use crate::layout::{Hit, Item, Layout, Page};
use crate::select::Selection;

/// The images read from the disk (the Task Manager's disk column).
pub(crate) static DISK: workbench_model::DiskIo = workbench_model::DiskIo::new();

/// The local files a document reads and writes through: its port, answered by the local system.
pub(crate) const OUTSIDE: &dyn markdown_files::Outside = &web_fetch::local::Local;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("viewer.markdown"),
    name: "Markdown",
    description: "A rendered preview for Markdown files, next to the source",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "markdown", ..extensions::ModuleInfo::BUILT_IN },
};

#[derive(Debug, Default)]
pub struct MarkdownViewerModule;

/// A diagram of a Markdown text (a Mermaid block), as its preview gives it to the others'
/// menus (plan 108): its file's, by its place among the text's diagrams.
pub const DIAGRAM: workbench_model::TargetKind = workbench_model::TargetKind("markdown.diagram");

/// Diagram `i` of the text at `path`, as a target of its kind.
pub(crate) fn diagram_target(path: std::path::PathBuf, i: usize) -> workbench_model::Target {
    workbench_model::Target::thing(DIAGRAM, path, i.to_string())
}

impl Module for MarkdownViewerModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    /// "Clear and Rebuild Caches" (an idle of zero): the images downloaded from the web go.
    fn release_idle(&self, idle: std::time::Duration) -> bool {
        if !idle.is_zero() {
            return false;
        }
        if let Some(cache) = web::cache() {
            cache.clear();
        }
        true
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Its own things the others' menus may be asked about (plan 108).
        ctx.contribute(workbench_model::TargetKindSpec {
            kind: DIAGRAM,
            sample: || diagram_target("/project/README.md".into(), 0),
        });
        kernel::work::limit(build::LAYOUT_THREAD, build::LAYOUT_THREADS);
        ctx.contribute(workbench_model::ModuleCounters { disk: Some(&DISK), traffic: None });
        ctx.contribute(workbench_model::ModuleThreads(&[
            layout::DECODE_THREAD,
            build::LAYOUT_THREAD,
            jobs::RENDER_THREAD,
            web::WEB_THREAD,
        ]));
        ctx.contribute::<Arc<dyn workbench_model::SettingsContribution>>(Arc::new(
            settings::MarkdownSettings,
        ));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(MarkdownProvider));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(view::DiagramProvider));
        Ok(())
    }
}

#[derive(Debug)]
struct MarkdownProvider;

const EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd"];

impl ViewerProvider for MarkdownProvider {
    fn id(&self) -> &'static str {
        "markdown"
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        EXTENSIONS.contains(&ext.as_str()).then_some(ViewerKind::Preview)
    }

    fn open(&self, path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(MarkdownViewer::new(path)))
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod state;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub(crate) use state::*;
