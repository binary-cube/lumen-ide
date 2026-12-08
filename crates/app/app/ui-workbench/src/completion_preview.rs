//! The preview beside the completion list for a template: a card holding the template as it
//! would be put (`ui_components::template_preview`), right of the list, or left where there's
//! no room. Drawn from the item alone: nothing parsed, nothing kept.

use code_intelligence::CompletionItem;
use kernel::Rect;
use render_api::Scene;
use text_layout::TextSystem;
use ui_components::template_preview::{self, Shown};

use crate::palette::Palette;

/// The most lines shown (a longer template ends in "…").
const MAX_LINES: usize = 14;
/// Its width's bounds and its padding (logical pixels).
const MIN_WIDTH: f32 = 220.0;
const MAX_WIDTH: f32 = 480.0;
const PAD: f32 = 10.0;
/// The room between it and the list (logical pixels).
const GAP: f32 = 6.0;

/// What the preview is drawn for: the item, its file's extension (its language colors it),
/// the list it stands beside and the window's room, the scale and the list's opacity.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PreviewAt<'a> {
    pub item: &'a CompletionItem,
    pub extension: &'a str,
    pub beside: Rect,
    pub viewport: Rect,
    pub scale: f32,
    pub opacity: f32,
}

/// Whether `item` gets a preview: a template's text, more than its label says.
pub(crate) fn previewed(item: &CompletionItem) -> bool {
    item.kind == code_intelligence::CompletionKind::Snippet && !item.insert.trim().is_empty()
}

/// Draws the preview beside the list (right of it, or left where there's no room; nothing
/// where neither fits).
pub(crate) fn paint(
    (scene, text): (&mut Scene, &mut TextSystem),
    palette: &Palette,
    at: PreviewAt,
) {
    let s = at.scale;
    let px = |v: f32| (v * s).round();
    let shown = Shown {
        text: &at.item.insert,
        places: &at.item.places,
        extension: at.extension,
        most_lines: MAX_LINES,
        numbered: false,
    };
    let (w, h) = template_preview::size(text, (palette, s), &shown);
    let width = (w + 2.0 * px(PAD)).clamp(px(MIN_WIDTH), px(MAX_WIDTH));
    let height = h + 2.0 * px(PAD);
    let right = at.beside.max_x() + px(GAP);
    let x = if right + width <= at.viewport.max_x() {
        right
    } else {
        at.beside.min_x() - px(GAP) - width
    };
    if x < at.viewport.min_x() {
        return;
    }
    let y = at.beside.min_y().min(at.viewport.max_y() - height).max(at.viewport.min_y());
    let card = Rect::new((x.round(), y.round()), (width.round(), height.round()));
    let layer = scene.push_layer(None);
    let ctx = crate::ds::Ctx::new(palette, s).with_opacity(at.opacity);
    crate::ds::surface((layer, &ctx), card, (crate::ds::Elevation::Medium, 8.0));
    let layer = scene.push_layer(Some(card));
    let inside = Rect::new(
        (card.min_x() + px(PAD), card.min_y() + px(PAD)),
        (card.size.width - 2.0 * px(PAD), card.size.height - 2.0 * px(PAD)),
    );
    template_preview::paint(layer, text, ((palette, s, at.opacity), &shown, inside));
}

#[cfg(test)]
#[path = "../tests/unit/completion_preview.rs"]
mod tests;
