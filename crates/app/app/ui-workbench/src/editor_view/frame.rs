//! What one frame of the editor draws from, worked out once at its start.

use super::*;

/// What one frame of [`EditorView::paint`] draws from, computed once at its start: the
/// document and its decorations, the layout, the fonts, where the text and the rows are.
pub(super) struct Frame<'a> {
    pub(super) doc: &'a Document,
    /// The icons and the design context, for what's drawn with a pen (a fold's label).
    pub(super) icons: &'a icons::Icons,
    pub(super) ds: crate::ds::Ctx<'a>,
    pub(super) deco: Decorations<'a>,
    pub(super) focused: bool,
    pub(super) layout: Layout,
    pub(super) font: Font,
    /// The collapsed regions' labels.
    pub(super) ui_font: Font,
    pub(super) scale: f32,
    pub(super) bounds: Rect,
    pub(super) text_area: Rect,
    /// Where the text starts (scrolled), in whole pixels.
    pub(super) x0: f32,
    /// How many displayed characters a row can show (the rest is not shaped).
    pub(super) max_columns: usize,
    pub(super) first_row: u32,
    pub(super) scroll_y: f32,
}

impl Frame<'_> {
    /// The top of visible row `i`. Whole pixels: with a fractional scroll (trackpad
    /// momentum) text, selections and the gutter would round differently and shift by a
    /// pixel between frames (jitter).
    pub(super) fn row_top(&self, i: usize) -> f32 {
        (self.bounds.min_y() + (self.first_row as usize + i) as f32 * self.layout.line_height
            - self.scroll_y)
            .round()
    }

    pub(super) fn row_baseline(&self, i: usize) -> f32 {
        baseline(&self.layout, self.row_top(i))
    }
}
