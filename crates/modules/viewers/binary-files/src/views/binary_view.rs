//! The notice shown instead of a file that isn't text (or too large): what it is, its size, a
//! button showing it in the system's file manager.

use std::path::PathBuf;

use document::{MAX_LARGE_LEN, MAX_TEXT_LEN, TextCheck};
use i18n::{t, tr};
use kernel::{Point, Rect};
use render_api::Quad;
use text_layout::Font;
use ui_components::ds::{self, Ctx, radius};
use ui_components::{AppRequest, Viewer, ViewerAction, ViewerPaint};
use ui_kit::draw_text;

/// The notice shown instead of the file.
#[derive(Debug)]
pub struct BinaryView {
    path: PathBuf,
    check: TextCheck,
    size: u64,
    pub(crate) reveal: Rect,
    reveal_hovered: bool,
}

impl BinaryView {
    pub fn new(path: PathBuf, check: TextCheck, size: u64) -> Self {
        Self { path, check, size, reveal: Rect::default(), reveal_hovered: false }
    }

    /// Why it isn't shown (for the user).
    fn reason(&self) -> String {
        match self.check {
            // Past what's opened at all, or in an encoding read only whole.
            TextCheck::TooLarge => tr!(
                "binary.too_large",
                size = i18n::bytes(self.size),
                limit = i18n::bytes(if self.size > MAX_LARGE_LEN {
                    MAX_LARGE_LEN
                } else {
                    MAX_TEXT_LEN
                })
            ),
            _ => t("binary.not_text"),
        }
    }
}

/// The file manager's name on this system (the button's label).
fn reveal_label() -> String {
    if cfg!(target_os = "macos") {
        t("command.reveal_finder")
    } else if cfg!(target_os = "windows") {
        t("command.reveal_explorer")
    } else {
        t("command.reveal_folder")
    }
}

impl Viewer for BinaryView {
    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.reveal
            .contains(p)
            .then(|| ViewerAction::Request(AppRequest::Reveal(self.path.clone())))
    }

    fn hover(&mut self, p: Point) -> bool {
        let hovered = self.reveal.contains(p);
        let changed = hovered != self.reveal_hovered;
        self.reveal_hovered = hovered;
        changed
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }
}

mod capabilities;
mod paint;
