//! A form's folding cards: their head, their surface, their sections.

use super::*;
use crate::ds::Pen;
use crate::ds::type_scale;

/// A foldable card's header (logical pixels).
pub const FOLD_HEAD: f32 = 56.0;

/// A foldable section's header inside a card (logical pixels).
pub const FOLD_SECTION: f32 = 32.0;

/// The rule after a fold section's title: the border at this alpha.
pub(super) const FOLD_RULE: f32 = 0.6;

/// The parts of a foldable card's header the mouse may be over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldPart {
    Header,
    Handle,
    Toggle,
    Menu,
}

/// What [`fold_card_head`] draws, and where.
#[derive(Debug, Clone, Copy)]
pub struct FoldCardSpec<'a> {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    /// The entry's icon (shown in a small tile tinted with `tint`).
    pub icon: &'a str,
    pub tint: Rgba,
    pub title: &'a str,
    /// What it's set to, in a few words ("Background · dense · slow").
    pub summary: &'a str,
    pub expanded: bool,
    /// Its switch (on: drawn; off: kept but not drawn, muted).
    pub enabled: bool,
    pub hovered: Option<FoldPart>,
}

/// Where a foldable card's header parts went.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldCardArea {
    /// The whole header (a click opens / closes it).
    pub header: Rect,
    /// The handle it's dragged by (its order).
    pub handle: Rect,
    pub toggle: Rect,
    /// "⋯": its menu.
    pub menu: Rect,
}

/// A foldable card's header: the handle, the icon in its tile, the title and the summary
/// under it, the switch, "⋯" and the chevron (down when opened). The card's background is
/// [`fold_card_quad`], under the header and the options.
pub fn fold_card_head(pen: &mut Pen<'_, '_>, spec: FoldCardSpec<'_>) -> FoldCardArea {
    let (icons, ctx) = (pen.icons, pen.ds);
    let p = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let h = px(FOLD_HEAD);
    let header = Rect::new((spec.x, spec.y), (spec.width, h));
    let mid = spec.y + h / 2.0;
    let muted = !spec.enabled;
    // The handle: two columns of three dots.
    let handle = Rect::new((spec.x + px(6.0), (mid - px(14.0)).round()), (px(18.0), px(28.0)));
    paint_handle(pen, (handle, mid), spec.hovered == Some(FoldPart::Handle));
    // The icon in its tile.
    let tile = px(32.0);
    let tile_r = Rect::new((handle.max_x() + px(6.0), (mid - tile / 2.0).round()), (tile, tile));
    paint_tile(pen, tile_r, (if muted { p.text_muted } else { spec.tint }, spec.icon));
    // On the right: the chevron, "⋯", the switch.
    let chevron = px(16.0);
    let chevron_r = Rect::new(
        (header.max_x() - px(14.0) - chevron, (mid - chevron / 2.0).round()),
        (chevron, chevron),
    );
    let chevron_icon = if spec.expanded { "chevron-up" } else { "chevron-down" };
    if let Some(id) = icons.id(chevron_icon) {
        let color = if spec.hovered == Some(FoldPart::Header) { p.text } else { p.text_muted };
        ui_kit::draw_icon((pen.layer, icons), (id, chevron_r, ctx.fade(color)));
    }
    let menu_side = px(ds::button_size::MEDIUM);
    let menu = Rect::new(
        (chevron_r.min_x() - px(8.0) - menu_side, (mid - menu_side / 2.0).round()),
        (menu_side, menu_side),
    );
    let more = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
        .icon("more-horizontal")
        .rest_tone(Tone::Neutral)
        .hovered(spec.hovered == Some(FoldPart::Menu));
    ds::button(pen, menu, more);
    let switch_x = menu.min_x() - px(10.0) - px(36.0);
    let toggle = ds::switch(
        (pen.layer, ctx),
        (switch_x, mid),
        (spec.enabled, spec.hovered == Some(FoldPart::Toggle)),
    );
    // The title and the summary under it.
    let tx = tile_r.max_x() + px(12.0);
    let room = (toggle.min_x() - px(12.0) - tx).max(0.0);
    let title_font = ctx.ui_font(type_scale::BODY).with_weight(Font::SEMIBOLD);
    let small = ctx.ui_font(type_scale::SMALL);
    let title = ellipsize(pen.text, (spec.title, &title_font), room);
    let shaped = pen.text.shape_line(&title, &title_font);
    let has_summary = !spec.summary.is_empty();
    let title_top = if has_summary { mid - px(19.0) } else { mid - px(10.0) };
    draw_text(
        pen.layer,
        (
            &shaped,
            (tx, optical_baseline(title_top.round(), px(20.0), &title_font)),
            ctx.fade(if muted { p.text_muted } else { p.text }),
        ),
    );
    if has_summary {
        let summary = ellipsize(pen.text, (spec.summary, &small), room);
        let shaped = pen.text.shape_line(&summary, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (tx, optical_baseline((mid + px(1.0)).round(), px(18.0), &small)),
                ctx.fade(p.text_muted),
            ),
        );
    }
    FoldCardArea { header, handle, toggle, menu }
}

/// A card's handle: two columns of three dots, lit under the mouse.
fn paint_handle(pen: &mut Pen<'_, '_>, (handle, mid): (Rect, f32), lit: bool) {
    let ctx = pen.ds;
    let p = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let dot = px(2.5).max(2.0);
    let handle_color = if lit { p.text } else { p.text_muted.with_alpha(0.55) };
    for col in 0..2 {
        for row in 0..3 {
            let cx = handle.min_x() + px(6.0) + col as f32 * px(5.5);
            let cy = mid - px(5.5) + row as f32 * px(5.5);
            pen.layer.quad(
                Quad::filled(
                    Rect::new(((cx - dot / 2.0).round(), (cy - dot / 2.0).round()), (dot, dot)),
                    ctx.fade(handle_color),
                )
                .rounded(dot / 2.0),
            );
        }
    }
}

/// A card's icon in its tile, in its tint.
fn paint_tile(pen: &mut Pen<'_, '_>, tile_r: Rect, (tint, icon): (Rgba, &str)) {
    let (icons, ctx) = (pen.icons, pen.ds);
    let px = |v: f32| ctx.px(v);
    let tile = tile_r.size.width;
    pen.layer.quad(
        Quad::filled(tile_r, ctx.fade(tint.with_alpha(0.14)))
            .rounded(px(radius::MD))
            .bordered(ctx.line(), ctx.fade(tint.with_alpha(0.28))),
    );
    if let Some(id) = icons.id(icon) {
        let side = px(16.0);
        let at = Rect::new(
            (
                (tile_r.min_x() + (tile - side) / 2.0).round(),
                (tile_r.min_y() + (tile - side) / 2.0).round(),
            ),
            (side, side),
        );
        ui_kit::draw_icon((pen.layer, icons), (id, at, ctx.fade(tint)));
    }
}

/// What a foldable card is going through: the mouse over it, it being dragged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardState {
    pub hovered: bool,
    pub dragging: bool,
}

/// A foldable card's background (lifted under the mouse, ringed in the accent while it's
/// dragged).
pub fn fold_card_quad(ctx: &Ctx<'_>, rect: Rect, state: CardState) -> Quad {
    let CardState { hovered, dragging } = state;
    let p = ctx.palette;
    let (fill, border) = if dragging {
        (p.popup_background, p.accent.with_alpha(0.8))
    } else if hovered {
        (p.text.with_alpha(0.04), p.border)
    } else {
        (p.text.with_alpha(ds::BAND_TINT), p.border.with_alpha(0.8))
    };
    Quad::filled(rect, ctx.fade(fill))
        .rounded(ctx.px(radius::LG))
        .bordered(if dragging { ctx.px(1.5) } else { ctx.line() }, ctx.fade(border))
}

/// A foldable section's header inside a card ("▾ Look"): the chevron, the title, and a
/// line to the end. Returns its area (a click opens / closes it).
pub fn fold_section(
    pen: &mut Pen<'_, '_>,
    (x, y, width): (f32, f32, f32),
    (title, expanded, hovered): (&str, bool, bool),
) -> Rect {
    let (layer, text, icons, ctx) = (&mut *pen.layer, &mut *pen.text, pen.icons, &pen.ds);
    let p = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let h = px(FOLD_SECTION);
    let r = Rect::new((x, y), (width, h));
    let mid = y + h / 2.0;
    let side = px(12.0);
    let color = if hovered { p.text } else { p.text_muted };
    let at = Rect::new((x, (mid - side / 2.0).round()), (side, side));
    crate::tree::chevron((layer, icons), at, (expanded, ctx.fade(color)));
    let font = ctx.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
    let shaped = text.shape_line(title, &font);
    let tx = x + side + px(8.0);
    draw_text(layer, (&shaped, (tx, optical_baseline(y, h, &font)), ctx.fade(color)));
    let line_x = (tx + shaped.width + px(10.0)).round();
    if r.max_x() > line_x {
        let line = p.border.with_alpha(FOLD_RULE);
        crate::ds::Divider::across((line_x, r.max_x()), mid.round())
            .color(line)
            .paint((layer, ctx));
    }
    r
}

// ---------------------------------------------------------------------------------------
// A gallery of cards.
