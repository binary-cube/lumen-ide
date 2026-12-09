//! "Compare" module: two files side by side, with aligned differences (lines
//! deleted on the left, added on the right, modified on both, with the changed part of the
//! line highlighted) and a strip with all differences on the right.
//!
//! In "Compose" mode, the result appears in the middle: for each difference you pick left
//! (›), right (‹), both or neither, like resolving a merge conflict. ⌘S writes
//! the result to the chosen file ("Write to: left / right").
//!
//! Given a [`diff::MergeInput`] (a conflicted file), it resolves it in three parts: ours on
//! the left, theirs on the right (both read-only), the result in the middle, written to the
//! file. What one side changed alone is taken already; each conflict waits for a choice,
//! and the result is written once none is left.
//!
//! "Compare with Clipboard": the clipboard's text (read-only) against the active file, or
//! its selection (then read-only too: there's nothing to write it to). A tab's "Compare
//! with ›" lists the group's other tabs with files ([`OtherTabs`]).

mod application;
mod views;
use application::diffing::{DiffAsked, DiffMessage, Diffing};
// The views and their parts, named as the crate's own (its files see them so).
use views::{select, wrap};
mod contributions;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ui_components::ds::Pen;

use command_model::{CommandId, CommandSpec};
use diff::{Chunk, CompareInput, MergeChunks, MergeInput, Pick, compose, inline_change};
use extensions::{Module, ModuleContext, ModuleError, ModuleId, ModuleManifest};
use i18n::{t, tr};
use kernel::{Point, Rect, Rgba};
use render_api::{Layer, Quad};
use text_layout::Font;
use ui_components::ds::{self, Ctx};
use ui_components::{
    Palette, Splitter, SplitterStyle, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind,
    ViewerPaint, ViewerProvider,
};
use ui_kit::draw_text;
use workbench_model::{
    ActionContext, ActiveFile, CommandContribution, CommandHandler, ContextMenuItem,
    ListedMenuItems, ListedRow, MenuList, MenuPlace, MenuSection, ViewAction, WorkbenchHost,
};

mod diff_job;

static MANIFEST: ModuleManifest = ModuleManifest {
    id: ModuleId::new_static("view.compare"),
    name: "Compare",
    description: "The differences between two files and composing a new one from them",
    depends_on: &[],
    info: extensions::ModuleInfo { icon: "compare", ..extensions::ModuleInfo::BUILT_IN },
};

pub const COMPARE_CLIPBOARD: CommandId = CommandId("compare.clipboard");
/// A tree file compared with the active one (its id from when it was the tree's).
pub const COMPARE_WITH_ACTIVE: CommandId = CommandId("tree.compare_with_active");

#[derive(Debug, Default)]
pub struct CompareModule;

impl Module for CompareModule {
    fn manifest(&self) -> &ModuleManifest {
        &MANIFEST
    }

    fn activate(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        self.contribute(ctx)
    }
}

/// The comparison's viewer (where its actions' keys work).
const VIEW: &str = "compare";

/// The comparison's actions (remappable; the keys they always had): the command, its
/// label, its keys, what the view is sent.
pub const ACTIONS: [(CommandId, &str, &[&str], &str); 5] = [
    (CommandId("compare.next"), "Next Change", &["n", "j"], "next"),
    (CommandId("compare.previous"), "Previous Change", &["p", "k"], "previous"),
    (CommandId("compare.take_left"), "Take Left", &["["], "take_left"),
    (CommandId("compare.take_right"), "Take Right", &["]"], "take_right"),
    (CommandId("compare.merge"), "Compose Mode", &["m"], "merge"),
];

/// The clipboard against the active file (or its selection).
struct CompareClipboard;

impl CommandHandler for CompareClipboard {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        // On a tree's file only with something to compare (the editor's tells when empty).
        let tree = host.context().place == MenuPlace::TreeFile;
        host.active_path().is_some()
            && (!tree || host.clipboard_text().is_some_and(|t| !t.is_empty()))
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(file) = host.active_file() else { return false };
        let Some(clipboard) = host.clipboard_text().filter(|t| !t.is_empty()) else {
            host.notify(workbench_model::Notification::info(t("compare.clipboard_empty")));
            return false;
        };
        let input = clipboard_input(&file, clipboard);
        let title = format!("{} ↔ {}", file_name(&file.path), t("compare.clipboard"));
        host.compare(input, &title)
    }
}

/// The file the tree's menu was opened on, against the active one (each as the editor has
/// it, unsaved changes included).
struct CompareWithActive;

impl CompareWithActive {
    /// The two files, from what's known in memory (the tree's entry, the active tab's
    /// file): the disk isn't asked.
    fn files(host: &dyn WorkbenchHost) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
        let target = host.context().file()?.to_path_buf();
        let active = host.active_path().filter(|a| *a != target)?;
        Some((target, active))
    }
}

impl CommandHandler for CompareWithActive {
    fn enabled(&self, host: &dyn WorkbenchHost) -> bool {
        Self::files(host).is_some()
    }

    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some((left, right)) = Self::files(host) else { return false };
        compare_files(host, &left, &right)
    }
}

/// The rows of a tab's "Compare with ›" listing the other tabs (`compare.tabs:<tab>:<other>`,
/// by their documents' identities).
pub const OTHER_TABS: &str = "compare.tabs";

/// How many other tabs "Compare with ›" lists.
pub const OTHER_TABS_SHOWN: usize = 6;

/// A tab's "Compare with ›": the group's other tabs with files, each compared with it.
struct OtherTabs;

impl MenuList for OtherTabs {
    fn rows(&self, host: &dyn WorkbenchHost, context: &ActionContext) -> Vec<ListedRow> {
        // A tab without a file has nothing to compare.
        let Some(path) = context.path() else { return Vec::new() };
        let tabs = host.tabs();
        // Only texts compare: a view running something of its own (an agent, a diagram) isn't
        // one, neither as this tab nor as the other.
        let Some(this) = tabs.iter().find(|t| t.text && t.path.as_deref() == Some(path)) else {
            return Vec::new();
        };
        tabs.iter()
            .filter(|t| t.id != this.id && t.text && t.path.is_some())
            .take(OTHER_TABS_SHOWN)
            .map(|t| ListedRow {
                label: t.title.clone(),
                argument: format!("{}:{}", this.id.get(), t.id.get()),
                icon: None,
            })
            .collect()
    }

    fn run(&self, host: &mut dyn WorkbenchHost, argument: &str) -> bool {
        let tabs = host.tabs();
        let path = |raw: &str| {
            let raw = raw.parse::<u64>().ok()?;
            tabs.iter().find(|t| t.id.get() == raw)?.path.clone()
        };
        let Some((a, b)) = argument.split_once(':') else { return false };
        let (Some(left), Some(right)) = (path(a), path(b)) else { return false };
        compare_files(host, &left, &right)
    }
}

/// Opens the comparison of two files, each as the editor has it (unsaved changes included),
/// else as on disk: a closed one read in the background, the comparison opened once both
/// are there.
pub fn compare_files(host: &mut dyn WorkbenchHost, left: &Path, right: &Path) -> bool {
    let (a, b) = (host.file_text_later(left), host.file_text_later(right));
    let (left, right) = (left.to_path_buf(), right.to_path_buf());
    host.spawn(Box::new(move || {
        let texts = a.take().zip(b.take());
        Box::new(move |host: &mut dyn WorkbenchHost| {
            let Some((a, b)) = texts else {
                tracing::warn!("can't read the files to compare");
                return;
            };
            let title = format!("{} ↔ {}", file_name(&left), file_name(&right));
            host.compare(CompareInput::files((left, a), (right, b)), &title);
        }) as workbench_model::Completion
    }));
    true
}

/// The comparison: the clipboard on the left (read-only), the file on the right — or its
/// selection, read-only as well (it can't be written back as a whole file).
fn clipboard_input(file: &ActiveFile, clipboard: String) -> CompareInput {
    let name = file_name(&file.path);
    let selected = file.selection.clone().and_then(|r| file.text.get(r));
    let (right, label) = match selected {
        Some(text) => (text.to_owned(), Some(format!("{name} · {}", t("compare.selection")))),
        None => (file.text.to_string(), None),
    };
    CompareInput {
        left: (file.path.clone(), clipboard),
        right: (file.path.clone(), right),
        labels: [Some(t("compare.clipboard")), label],
        read_only: [true, selected.is_some()],
    }
}

/// Extension of the compare view's virtual path (anyone's comparison opens it).
const EXTENSION: &str = diff::COMPARE_VIEW;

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
        Ok(Box::new(Compare::default()))
    }
}

// Its texts: `locales/{ro,en}.toml`.
i18n::module_texts!();

mod model;
#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
pub use model::*;
