//! A form's navigation: its list of pages (groups, counts, the chosen one) and its tabs.

use super::*;
use crate::ds::Pen;
use crate::ds::type_scale;

/// A side nav's row: the chosen one's accent alpha, the hovered one's text alpha; its
/// count's fill alpha and the room on each side of it (logical pixels).
pub(super) const NAV_SELECTED: f32 = 0.12;

pub(super) const NAV_HOVER: f32 = 0.05;

pub(super) const NAV_COUNT_FILL: f32 = 0.14;

pub(super) const NAV_COUNT_PAD: f32 = 5.0;

/// A category: its icon, its name, a number after it (how many effects…) and a dot (it
/// has unsaved changes).
#[derive(Debug, Clone, Copy)]
pub struct NavItem<'a> {
    pub icon: &'a str,
    pub label: &'a str,
    pub count: Option<usize>,
    pub dot: bool,
}

/// The categories of a [`nav_list`] or [`nav_tabs`]: the chosen one and the one under the
/// mouse.
#[derive(Debug, Clone, Copy)]
pub struct Nav<'a> {
    pub items: &'a [NavItem<'a>],
    pub selected: usize,
    pub hovered: Option<usize>,
}

impl<'a> Nav<'a> {
    pub fn new(items: &'a [NavItem<'a>], selected: usize, hovered: Option<usize>) -> Self {
        Self { items, selected, hovered }
    }
}

/// A category to a screen reader, while the guard lives: a tab naming the page it opens,
/// chosen while that page shows (its name's text is its own, its number read under it).
pub(super) fn nav_node(item: &NavItem<'_>, r: Rect, on: bool) -> Option<ui_kit::access::Opened> {
    ui_kit::access::open(|| {
        ui_kit::access::Described::new(ui_kit::access::Role::Tab, item.label, r).selected(on)
    })
}

/// A category's row in [`nav_list`] (logical pixels).
pub const NAV_ROW: f32 = 36.0;

/// The tabs' height in [`nav_tabs`] (logical pixels).
pub const NAV_TAB: f32 = 34.0;

/// Where a [`nav_list`] goes: its left edge, top and width (physical pixels) and its rows'
/// height (logical: [`NAV_ROW`], or less for a long list).
#[derive(Debug, Clone, Copy)]
pub struct NavPlace {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub row_h: f32,
}

impl NavPlace {
    /// At `x`, `y`, `width` wide, its rows [`NAV_ROW`] high.
    pub fn new(x: f32, y: f32, width: f32) -> Self {
        Self { x, y, width, row_h: NAV_ROW }
    }
}

/// The categories down the side: a row each (its icon, its name, its number, its dot),
/// the chosen one on a tinted pill with its icon in the accent. Hands each row's area to
/// `each`; returns the y below the last.
pub fn nav_list(
    pen: &mut Pen<'_, '_>,
    (place, nav): (NavPlace, Nav<'_>),
    mut each: impl FnMut(usize, Rect),
) -> f32 {
    let NavPlace { x, y, width, row_h } = place;
    let Nav { items, selected, hovered } = nav;
    let (layer, text, icons, ctx) = (&mut *pen.layer, &mut *pen.text, pen.icons, &pen.ds);
    let p = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let h = px(row_h);
    let font = ctx.ui_font(type_scale::FIELD);
    let strong = font.clone().with_weight(Font::SEMIBOLD);
    let small = ctx.ui_font(type_scale::COUNT).with_weight(Font::SEMIBOLD);
    let mut top = y;
    for (i, item) in items.iter().enumerate() {
        let r = Rect::new((x, top), (width, h));
        let on = i == selected;
        let _told = nav_node(item, r, on);
        crate::ds::RowHighlight::new(on, hovered == Some(i))
            .selected_alpha(NAV_SELECTED)
            .hover(crate::ds::HoverFill::Faint(NAV_HOVER))
            .paint(layer, ctx, r);
        let mid = top + h / 2.0;
        let side = px(16.0);
        let ix = x + px(10.0);
        if let Some(id) = icons.id(item.icon) {
            let color = if on { p.accent } else { p.text_muted };
            ui_kit::draw_icon(
                (layer, icons),
                (id, Rect::new((ix, (mid - side / 2.0).round()), (side, side)), ctx.fade(color)),
            );
        }
        let tx = ix + side + px(10.0);
        // On the right: the dot, then the number.
        let mut right = r.max_x() - px(10.0);
        if let Some(n) = item.count.filter(|n| *n > 0) {
            let label = n.to_string();
            let br = crate::ds::Badge::new(&label)
                .color(if on { p.accent } else { p.text_muted })
                .fill_alpha(NAV_COUNT_FILL)
                .size(crate::ds::BadgeSize::Medium)
                .pad(NAV_COUNT_PAD)
                .min_width(crate::ds::BadgeSize::Medium.height())
                .centered()
                .font(&small)
                .paint_right(&mut Pen { layer, text, icons, ds: ctx }, right, mid);
            right = br.min_x() - px(6.0);
        }
        if item.dot {
            let d = px(7.0);
            let dr = Rect::new((right - d, (mid - d / 2.0).round()), (d, d));
            layer.quad(Quad::filled(dr, ctx.fade(p.accent)).rounded(d / 2.0));
            right = dr.min_x() - px(6.0);
        }
        let f = if on { &strong } else { &font };
        let label = ellipsize(text, (item.label, f), (right - tx).max(0.0));
        let shaped = text.shape_line(&label, f);
        draw_text(
            layer,
            (
                &shaped,
                (tx, optical_baseline(top, h, f)),
                ctx.fade(if on { p.text } else { p.text_muted.mix(p.text, 0.45) }),
            ),
        );
        each(i, r);
        top += h + px(2.0);
    }
    top
}

/// A group's caption over its categories in a [`nav_list`] ("EDITING"): small capitals,
/// muted, then a line on the same row from right after the name to the right edge, fading
/// out ([`crate::ds::divider_faded_right`]). The group holding the open page (`active`) has
/// its name and the start of its line in the accent, subtly. Returns the y below it.
pub fn nav_caption(
    pen: &mut Pen<'_, '_>,
    (x, y, width): (f32, f32, f32),
    (caption, active): (&str, bool),
) -> f32 {
    let (layer, text, ctx) = (&mut *pen.layer, &mut *pen.text, &pen.ds);
    let px = |v: f32| ctx.px(v);
    let p = ctx.palette;
    let font = ctx.ui_font(type_scale::TINY).with_weight(Font::BOLD);
    let caption = caption.to_uppercase();
    let label = ellipsize(text, (&caption, &font), (width - px(20.0)).max(0.0));
    let shaped = text.shape_line(&label, &font);
    let h = px(NAV_CAPTION);
    let (text_color, line_color) = if active {
        (p.accent.with_alpha(0.9), p.accent.with_alpha(0.55))
    } else {
        (p.text_muted.with_alpha(0.9), p.border)
    };
    let tx = x + px(10.0);
    let baseline = optical_baseline(y + px(8.0), h - px(8.0), &font);
    draw_text(layer, (&shaped, (tx, baseline), ctx.fade(text_color)));
    // The line through the middle of the capitals, after a small gap.
    let line_x = (tx + shaped.width + px(8.0)).round();
    let mid = (baseline - font.size * 0.36).round();
    crate::ds::Divider::across((line_x, x + width), mid)
        .color(line_color)
        .fade(crate::ds::Fade::ToEnd)
        .paint((layer, ctx));
    y + h
}

/// A group caption's height in a [`nav_list`] (logical pixels).
pub const NAV_CAPTION: f32 = 24.0;

/// How wide a tab of [`nav_tabs`] is for `item`.
pub(super) fn tab_width(
    (text, ctx): (&mut TextSystem, &Ctx<'_>),
    item: &NavItem<'_>,
    with_label: bool,
) -> f32 {
    let font = ctx.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
    let label =
        if with_label { text.shape_line(item.label, &font).width + ctx.px(8.0) } else { 0.0 };
    let extra = if item.dot { ctx.px(11.0) } else { 0.0 };
    (ctx.px(16.0) + label + extra + ctx.px(20.0)).round()
}

/// The categories as a row of tabs (a narrow form): each its icon and name (only the chosen
/// one named when they don't all fit), the chosen one underlined in the accent. Hands each
/// tab's area to `each`; returns the y below them.
pub fn nav_tabs(
    pen: &mut Pen<'_, '_>,
    ((x, y, width), nav): ((f32, f32, f32), Nav<'_>),
    mut each: impl FnMut(usize, Rect),
) -> f32 {
    let Nav { items, selected, hovered } = nav;
    let (layer, text, icons, ctx) = (&mut *pen.layer, &mut *pen.text, pen.icons, &pen.ds);
    let p = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let h = px(NAV_TAB);
    let full: f32 = items.iter().map(|i| tab_width((text, ctx), i, true)).sum();
    let named = |i: usize| full <= width || i == selected;
    let font = ctx.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
    let mut tx = x;
    for (i, item) in items.iter().enumerate() {
        let w = tab_width((text, ctx), item, named(i));
        let r = Rect::new((tx, y), (w, h));
        let on = i == selected;
        let _told = nav_node(item, r, on);
        crate::ds::RowHighlight::new(false, hovered == Some(i) && !on)
            .radius(radius::SM)
            .hover(crate::ds::HoverFill::Faint(NAV_HOVER))
            .paint(layer, ctx, r);
        let color = if on { p.text } else { p.text_muted };
        let mid = y + h / 2.0;
        let side = px(16.0);
        let ix = tx + px(10.0);
        if let Some(id) = icons.id(item.icon) {
            ui_kit::draw_icon(
                (layer, icons),
                (
                    id,
                    Rect::new((ix, (mid - side / 2.0).round()), (side, side)),
                    ctx.fade(if on { p.accent } else { color }),
                ),
            );
        }
        let mut after = ix + side;
        if named(i) {
            let shaped = text.shape_line(item.label, &font);
            draw_text(
                layer,
                (&shaped, (after + px(8.0), optical_baseline(y, h, &font)), ctx.fade(color)),
            );
            after += px(8.0) + shaped.width;
        }
        if item.dot {
            let d = px(6.0);
            layer.quad(
                Quad::filled(
                    Rect::new((after + px(5.0), (mid - px(8.0)).round()), (d, d)),
                    ctx.fade(p.accent),
                )
                .rounded(d / 2.0),
            );
        }
        if on {
            layer.quad(
                Quad::filled(
                    Rect::new((tx + px(6.0), y + h - px(2.0)), (w - px(12.0), px(2.0))),
                    ctx.fade(p.accent),
                )
                .rounded(px(1.0)),
            );
        }
        each(i, r);
        tx += w;
    }
    crate::ds::Divider::across((x, x + width), y + h).paint((layer, ctx));
    y + h + ctx.line()
}
