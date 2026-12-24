//! Parameter help while typing a call: the callee's signature above the cursor, with the
//! parameter being typed highlighted. It follows the cursor (computed at paint time).

use crate::ds::space;
use std::ops::Range;

use kernel::Rect;
use render_api::{Quad, Scene};
use text_layout::{Font, TextSystem};
use ui_kit::{centered_baseline, draw_text};

use crate::anim::Tween;
use crate::ds::{self, Ctx};
use crate::palette::Palette;

/// The parameters' hint (logical pixels): its inset, its most width, what a line takes
/// besides its font, a wrapped line's indent; the parameter in force (its lead, its top, its
/// height trimmed, its corners; its ground of the accent).
const HINT_PAD: f32 = 10.0;
const HINT_MAX_W: f32 = 720.0;
const LINE_EXTRA: f32 = 5.0;
const WRAP_INDENT: f32 = 16.0;
const LIT_LEAD: f32 = 2.0;
const LIT_TOP: f32 = 1.0;
const LIT_TRIM: f32 = 3.0;
const LIT_RADIUS: f32 = 3.0;
const LIT_FILL: f32 = 0.14;

/// A signature split into parameters (ranges in `code`), with the one being typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamHintCard {
    pub code: String,
    pub params: Vec<Range<usize>>,
    pub active: Option<usize>,
}

#[derive(Debug)]
struct Shown {
    /// The call's `(` (document offset): the same call keeps the card.
    open: usize,
    card: ParamHintCard,
    appear: Tween,
}

#[derive(Debug, Default)]
pub struct ParamHint {
    shown: Option<Shown>,
}

impl ParamHint {
    /// The call (its `(`) whose signature is shown.
    pub fn open_at(&self) -> Option<usize> {
        self.shown.as_ref().map(|s| s.open)
    }

    pub fn card(&self) -> Option<&ParamHintCard> {
        self.shown.as_ref().map(|s| &s.card)
    }

    pub fn is_open(&self) -> bool {
        self.shown.is_some()
    }

    /// Shows the card for the call at `open` (keeps the animation if it's the same call).
    pub fn show(&mut self, open: usize, card: ParamHintCard) {
        if let Some(shown) = self.shown.as_mut().filter(|s| s.open == open) {
            shown.card = card;
            return;
        }
        let mut appear = Tween::new(0.0, kernel::anim::look::POPOVER.time);
        appear.retarget(1.0);
        self.shown = Some(Shown { open, card, appear });
    }

    /// Another argument of the same call is being typed.
    pub fn set_active(&mut self, active: Option<usize>) -> bool {
        match &mut self.shown {
            Some(s) if s.card.active != active => {
                s.card.active = active;
                true
            }
            _ => false,
        }
    }

    pub fn hide(&mut self) -> bool {
        self.shown.take().is_some()
    }

    pub fn moving(&self) -> bool {
        self.shown.as_ref().is_some_and(|s| s.appear.animating())
    }

    /// Draws the card above the `caret` line (below it if there is no room), within `bounds`.
    pub fn paint(
        &mut self,
        (caret, bounds, scale): (Rect, Rect, f32),
        (text, scene, palette): (&mut TextSystem, &mut Scene, &Palette),
    ) {
        let Some(shown) = &self.shown else { return };
        if !bounds.contains(caret.origin) {
            return;
        }
        // Appearing: it asks for its own frames while it's drawn.
        if self.moving() {
            scene.want_frame(kernel::time::now(), "param-hint");
        }

        let px = |v: f32| (v * scale).round();
        let font = Font::new(palette.code_font.clone(), px(palette.code_font_size - 0.5));
        let metrics = text.metrics(&font);
        let pad = px(HINT_PAD);
        let max_w = (bounds.size.width * 0.8).min(px(HINT_MAX_W)) - 2.0 * pad;
        let line_h = (metrics.ascent + metrics.descent + px(LINE_EXTRA)).round();

        let card = &shown.card;
        let (lines, widest) = code_lines(card, (text, &font), (max_w, px(WRAP_INDENT)));
        let w = (widest + 2.0 * pad).round();
        let h = (2.0 * pad + line_h * lines.len() as f32 - px(LINE_EXTRA)).round();
        let left = caret
            .min_x()
            .min(bounds.max_x() - w - px(space::SM))
            .max(bounds.min_x() + px(space::XS));
        let mut top = caret.min_y() - h - px(space::XS);
        if top < bounds.min_y() {
            top = caret.max_y() + px(space::XS);
        }
        let rect = Rect::new((left.round(), top.round()), (w, h));
        let alpha = shown.appear.value();
        let ctx = Ctx::new(palette, scale).with_opacity(alpha);
        let layer = scene.push_layer(None);
        ds::surface((layer, &ctx), rect, (ds::Elevation::Low, ds::radius::MD));
        let mut y = rect.min_y() + pad;
        for line in &lines {
            let baseline = centered_baseline(y, line_h - px(LINE_EXTRA), &metrics);
            for (dx, shaped, active) in line {
                let x = rect.min_x() + pad + dx;
                let color = if *active {
                    // The parameter being typed: accent text on a soft highlight.
                    let bg = Rect::new(
                        (x - px(LIT_LEAD), y - px(LIT_TOP)),
                        (shaped.width + px(space::XS), line_h - px(LIT_TRIM)),
                    );
                    layer.quad(
                        Quad::filled(bg, palette.accent.with_alpha(LIT_FILL * alpha))
                            .rounded(px(LIT_RADIUS)),
                    );
                    palette.accent
                } else {
                    palette.text_muted
                };
                draw_text(layer, (shaped, (x, baseline), color.with_alpha(alpha)));
            }
            y += line_h;
        }
    }
}

/// A line of the card: its pieces, each where it starts, shaped, and whether it's the
/// parameter being typed.
type HintLine = Vec<(f32, std::sync::Arc<text_layout::ShapedLine>, bool)>;

/// The code in pieces (between and on the parameters), laid out in lines that break only
/// before a parameter (a new line `indent` in): the lines and the widest one's width.
fn code_lines(
    card: &ParamHintCard,
    (text, font): (&mut TextSystem, &Font),
    (max_w, indent): (f32, f32),
) -> (Vec<HintLine>, f32) {
    let mut pieces: Vec<(Range<usize>, bool)> = Vec::new();
    let mut at = 0;
    for (i, p) in card.params.iter().enumerate() {
        pieces.push((at..p.start, false));
        pieces.push((p.clone(), card.active == Some(i)));
        at = p.end;
    }
    pieces.push((at..card.code.len(), false));
    let mut lines: Vec<HintLine> = vec![Vec::new()];
    let mut x = 0.0;
    let mut widest: f32 = 0.0;
    for (range, active) in pieces {
        let piece = &card.code[range.clone()];
        if piece.is_empty() {
            continue;
        }
        let shaped = text.shape_line(piece, font);
        // A parameter that doesn't fit goes on a new, indented line.
        if x > 0.0 && x + shaped.width > max_w && card.params.contains(&range) {
            lines.push(Vec::new());
            x = indent;
        }
        let w = shaped.width;
        if let Some(line) = lines.last_mut() {
            line.push((x, shaped, active));
        }
        x += w;
        widest = widest.max(x);
    }
    (lines, widest)
}
#[cfg(test)]
#[path = "../tests/unit/param_hint.rs"]
mod tests;
