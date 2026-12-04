//! Key caps: a field's corner key, its sizes, a key drawn over content.

use super::*;

/// A single key (e.g. `esc` in a field's corner), vertically centered on `mid`, right-aligned
/// at `right`. Returns the rectangle.
pub fn keycap(
    pen: &mut Pen<'_, '_>,
    (key, hovered): (&str, bool),
    (right, mid): (f32, f32),
) -> Rect {
    let Pen { layer, text, icons, ds: ctx } = pen.lend();
    Keycap::new(key)
        .hovered(hovered)
        .paint_right(&mut Pen { layer, text, icons, ds: ctx }, (right, mid))
}

/// The width [`keycap`] draws `key` at (physical pixels), to place it.
pub fn keycap_width(text: &mut TextSystem, ctx: &Ctx<'_>, key: &str) -> f32 {
    Keycap::new(key).width(text, ctx)
}

/// A key cap's size, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeycapSize {
    /// 26 high, at least 28 wide: a field's or a modal's corner (`esc`).
    #[default]
    Regular,
    /// 20 high, at least 22 wide: a key in a dense row.
    Small,
}

impl KeycapSize {
    /// Its height, its least width, the room around its label (logical pixels) and its
    /// font (relative to the UI's).
    pub(super) fn metrics(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Regular => (26.0, 28.0, 16.0, -2.0),
            Self::Small => (20.0, 22.0, 12.0, -2.5),
        }
    }
}

/// A key cap in a field's corner, as configured: its key, lit under the mouse, its size.
/// Drawn by the one key cap ([`ui_kit::paint_keycap`]).
#[derive(Debug, Clone, Copy)]
pub struct Keycap<'a> {
    pub key: &'a str,
    pub hovered: bool,
    pub size: KeycapSize,
}

/// A field's key cap under the mouse: its fill's alpha (of the text) and its outline's.
pub(super) const KEYCAP_HOVER_FILL: f32 = 0.06;

pub(super) const KEYCAP_HOVER_BORDER: f32 = 0.5;

impl<'a> Keycap<'a> {
    pub fn new(key: &'a str) -> Self {
        Self { key, hovered: false, size: KeycapSize::Regular }
    }

    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    pub fn size(mut self, size: KeycapSize) -> Self {
        self.size = size;
        self
    }

    pub(super) fn font(&self, ctx: &Ctx<'_>) -> Font {
        ctx.ui_font(self.size.metrics().3)
    }

    /// Its width (physical pixels).
    pub fn width(&self, text: &mut TextSystem, ctx: &Ctx<'_>) -> f32 {
        let (_, least, room, _) = self.size.metrics();
        (text.shape_line(self.key, &self.font(ctx)).width + ctx.px(room)).max(ctx.px(least))
    }

    /// Its look: the popup's fill and the border at rest, lit under the mouse.
    pub fn look(&self, ctx: &Ctx<'_>) -> ui_kit::KeycapLook {
        let p = ctx.palette;
        let (fill, border, label) = if self.hovered {
            (
                p.text.with_alpha(KEYCAP_HOVER_FILL),
                p.text_muted.with_alpha(KEYCAP_HOVER_BORDER),
                p.text,
            )
        } else {
            (p.popup_background, p.border, p.text_muted)
        };
        ui_kit::KeycapLook {
            background: ctx.fade(fill),
            border: Some(ui_kit::KeycapBorder { width: ctx.line(), color: ctx.fade(border) }),
            relief: None,
            radius: ctx.px(radius::SM),
            text: ctx.fade(label),
        }
    }

    /// Drawn ending at `right`, centered on `mid`. Returns its rectangle.
    pub fn paint_right(&self, pen: &mut Pen<'_, '_>, (right, mid): (f32, f32)) -> Rect {
        let Pen { layer, text, icons, ds: ctx } = pen.lend();
        let w = self.width(text, ctx);
        self.paint_at(&mut Pen { layer, text, icons, ds: ctx }, (right - w, mid, w))
    }

    /// Drawn from `left`, centered on `mid`. Returns its rectangle.
    pub fn paint(&self, pen: &mut Pen<'_, '_>, left: f32, mid: f32) -> Rect {
        let Pen { layer, text, icons, ds: ctx } = pen.lend();
        let w = self.width(text, ctx);
        self.paint_at(&mut Pen { layer, text, icons, ds: ctx }, (left, mid, w))
    }

    pub(super) fn paint_at(&self, pen: &mut Pen<'_, '_>, (left, mid, w): (f32, f32, f32)) -> Rect {
        let Pen { layer, text, ds: ctx, .. } = pen.lend();
        let font = self.font(ctx);
        let shaped = text.shape_line(self.key, &font);
        let h = ctx.px(self.size.metrics().0);
        let rect = Rect::new((left.round(), (mid - h / 2.0).round()), (w.round(), h));
        let base = optical_baseline(rect.min_y(), h, &font);
        let x = ui_kit::keycap_label_x(rect.min_x(), w, shaped.width);
        ui_kit::paint_keycap(layer, (rect, &shaped), ((x, base), &self.look(ctx)));
        rect
    }
}

/// A key drawn over a picture (About's illustration, a full-window scene): a dark,
/// translucent chip — night blue, a thin light border, near-white label — readable over
/// anything, a bright sky included. Its top-right corner at `top_right` (logical sizes:
/// 22 high, the label 11 with 8 on each side). Returns the rectangle.
pub fn overlay_key(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    (shaped, font): (&text_layout::ShapedLine, &Font),
    top_right: Point,
) -> Rect {
    let px = |v: f32| ctx.px(v);
    let h = px(22.0);
    let w = shaped.width + px(16.0);
    let rect = Rect::new(((top_right.x - w).round(), top_right.y.round()), (w.round(), h));
    layer.quad(
        Quad::filled(rect, ctx.fade(OVERLAY_KEY_FILL))
            .rounded(px(6.0))
            .bordered(ctx.line(), ctx.fade(Rgba::WHITE.with_alpha(0.28))),
    );
    draw_text(
        layer,
        (
            shaped,
            (rect.min_x() + px(8.0), optical_baseline(rect.min_y(), h, font)),
            ctx.fade(Rgba::WHITE.with_alpha(0.95)),
        ),
    );
    rect
}

/// [`overlay_key`]'s fill: night blue, 62 %.
pub const OVERLAY_KEY_FILL: Rgba = Rgba::rgb(0x0d0f24).with_alpha(0.62);

/// [`overlay_key`]'s label font at `ctx`'s scale.
pub fn overlay_key_font(ctx: &Ctx<'_>) -> Font {
    Font::new(ctx.palette.ui_font.clone(), ctx.px(11.0))
}
