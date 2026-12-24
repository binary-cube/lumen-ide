//! The line naming a console's source at the top of its windows (its parameters, a
//! confirmation): the database's icon in the source's color, its name, and "production" when
//! it is one.

use database::SourceColor;
use i18n::t;
use kernel::Rect;
use ui_components::ds::{self, Pen, space, type_scale};
use ui_kit::{draw_icon, draw_text};

/// The source's icon, a text's line beside it, the room before the "production" badge
/// (logical pixels).
pub(crate) const SOURCE_ICON: f32 = 16.0;
pub(crate) const TEXT_H: f32 = 20.0;
const BADGE_GAP: f32 = 10.0;

/// The windows that start with this line (logical pixels): their inside's inset, the line's
/// top and its middle below it, their footer; a statements' box (its inset across and down, a
/// code row); between two footer buttons.
pub(crate) const WINDOW_PAD: f32 = 20.0;
pub(crate) const SOURCE_TOP: f32 = 6.0;
pub(crate) const SOURCE_MID: f32 = 14.0;
pub(crate) const FOOTER_H: f32 = 64.0;
pub(crate) const CODE_PAD_X: f32 = 14.0;
pub(crate) const CODE_PAD_Y: f32 = 10.0;
pub(crate) const CODE_ROW: f32 = 21.0;
pub(crate) const BUTTON_GAP: f32 = 10.0;

/// What the line says of the source.
pub(crate) struct Source<'a> {
    pub name: &'a str,
    pub color: Option<SourceColor>,
    pub production: bool,
}

/// The line from `x`, centered on `mid`.
pub(crate) fn paint(pen: &mut Pen<'_, '_>, (mut x, mid): (f32, f32), source: &Source<'_>) {
    let p = pen.ds.palette;
    let px = |v: f32| pen.ds.px(v);
    let font = pen.ds.ui_font(type_scale::BODY).with_weight(text_layout::Font::SEMIBOLD);
    let color = source.color.and_then(|c| ui_components::tag_colors::named(&c.name(), p));
    if let Some(icon) = pen.icons.id("database") {
        let s = px(SOURCE_ICON);
        let r = Rect::new((x.round(), (mid - s / 2.0).round()), (s, s));
        draw_icon((pen.layer, pen.icons), (icon, r, color.unwrap_or(p.text_muted)));
        x += s + px(space::SM);
    }
    let shaped = pen.text.shape_line(source.name, &font);
    draw_text(
        pen.layer,
        (
            &shaped,
            (x.round(), ds::optical_baseline(mid - px(TEXT_H / 2.0), px(TEXT_H), &font)),
            p.text,
        ),
    );
    x += shaped.width + px(BADGE_GAP);
    if source.production {
        let label = t("console.production");
        ds::Badge::new(&label).tone(ds::Tone::Danger).paint(pen, x, mid);
    }
}
