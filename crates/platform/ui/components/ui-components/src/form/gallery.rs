//! A form's gallery of cards: their grid and each card.

use super::*;

/// A gallery card's tag: the room on each side of its label (logical pixels).
pub(super) const CARD_BADGE_PAD: f32 = 6.0;

/// Cells in rows: as many columns as fit cells at least `min_cell` wide, sharing the
/// width; nothing allocated (a cell's place is worked out when asked).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub x: f32,
    pub y: f32,
    pub columns: usize,
    pub cell_w: f32,
    pub cell_h: f32,
    pub gap: f32,
}

impl Grid {
    pub fn new(
        ((x, y), width): ((f32, f32), f32),
        (min_cell, cell_h, gap): (f32, f32, f32),
    ) -> Self {
        let columns = (((width + gap) / (min_cell + gap)).floor() as usize).max(1);
        let cell_w = ((width - gap * (columns - 1) as f32) / columns as f32).floor();
        Self { x, y, columns, cell_w, cell_h, gap }
    }

    /// Cell `i`.
    pub fn cell(&self, i: usize) -> Rect {
        let (row, col) = (i / self.columns, i % self.columns);
        Rect::new(
            (
                (self.x + col as f32 * (self.cell_w + self.gap)).round(),
                (self.y + row as f32 * (self.cell_h + self.gap)).round(),
            ),
            (self.cell_w, self.cell_h),
        )
    }

    /// How tall `count` cells are.
    pub fn height(&self, count: usize) -> f32 {
        if count == 0 {
            return 0.0;
        }
        let rows = count.div_ceil(self.columns);
        rows as f32 * self.cell_h + (rows - 1) as f32 * self.gap
    }
}

/// What [`gallery_card`] draws, and where.
#[derive(Debug, Clone, Copy)]
pub struct GalleryCardSpec<'a> {
    pub rect: Rect,
    /// The thumbnail's height (logical pixels; its width the card's, inset).
    pub thumb_h: f32,
    pub title: &'a str,
    /// One line under the title (none: the title alone).
    pub detail: Option<&'a str>,
    /// A small tag after the title ("light", "medium").
    pub badge: Option<(&'a str, Tone)>,
    pub selected: bool,
    pub hovered: bool,
}

/// A gallery's card: its frame, room for its thumbnail at the top (returned: the caller
/// draws it), the title (and the tag), the line under it. Selected: ringed in the accent.
pub fn gallery_card(pen: &mut Pen<'_, '_>, spec: GalleryCardSpec<'_>) -> Rect {
    let Pen { layer, text, icons, ds: ctx } = pen.lend();
    let p = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let r = spec.rect;
    let (fill, border, width) = if spec.selected {
        (p.accent.with_alpha(0.07), p.accent, px(1.5))
    } else if spec.hovered {
        (p.text.with_alpha(0.045), p.text_muted.with_alpha(0.5), ctx.line())
    } else {
        (p.text.with_alpha(0.02), p.border, ctx.line())
    };
    layer.quad(
        Quad::filled(r, ctx.fade(fill)).rounded(px(radius::LG)).bordered(width, ctx.fade(border)),
    );
    let inset = px(6.0);
    let thumb = Rect::new(
        (r.min_x() + inset, r.min_y() + inset),
        (r.size.width - 2.0 * inset, px(spec.thumb_h)),
    );
    let pad = px(10.0);
    let title_font = ctx.ui_font(-1.0).with_weight(Font::SEMIBOLD);
    let small = ctx.ui_font(-2.5);
    let mut room = r.size.width - 2.0 * pad;
    let badge = spec.badge.map(|(label, tone)| {
        let badge = crate::ds::Badge::new(label)
            .color(tone.color(p))
            .size(crate::ds::BadgeSize::Small)
            .pad(CARD_BADGE_PAD)
            .font(&small);
        room -= badge.width(text, ctx) + px(6.0);
        badge
    });
    let title = ellipsize(text, (spec.title, &title_font), room.max(0.0));
    let shaped = text.shape_line(&title, &title_font);
    let ty = thumb.max_y() + px(8.0);
    draw_text(
        layer,
        (
            &shaped,
            (r.min_x() + pad, optical_baseline(ty, px(18.0), &title_font)),
            ctx.fade(if spec.selected { p.accent } else { p.text }),
        ),
    );
    if let Some(badge) = badge {
        badge.paint_right(
            &mut Pen { layer, text, icons, ds: ctx },
            r.max_x() - pad,
            ty + px(18.0) / 2.0,
        );
    }
    if let Some(detail) = spec.detail {
        let font = ctx.ui_font(-2.5);
        let line = ellipsize(text, (detail, &font), r.size.width - 2.0 * pad);
        let shaped = text.shape_line(&line, &font);
        draw_text(
            layer,
            (
                &shaped,
                (r.min_x() + pad, optical_baseline(ty + px(18.0), px(16.0), &font)),
                ctx.fade(p.text_muted),
            ),
        );
    }
    thumb
}

// ---------------------------------------------------------------------------------------
// The navigation between a form's categories.
