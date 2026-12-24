//! A diagram's own bar: its back button and its toolbar.

use super::*;
use crate::ds::type_scale;

/// The toolbar's back button: the shared ghost button with its ← (what a caller draws with
/// [`ds::button`] in its rect).
pub fn back_button_spec(hovered: bool) -> ds::ButtonSpec<'static> {
    ds::ButtonSpec::new(ds::ButtonKind::Ghost).icon("arrow-left").hovered(hovered)
}

/// The toolbar's ← at `r`: [`back_button_spec`] drawn with the shared button.
pub fn back_button(pen: Pen<'_, '_>, r: Rect, hovered: bool) {
    let Pen { layer, text, icons, ds } = pen;
    ds::button(&mut Pen { layer, text, icons, ds }, r, back_button_spec(hovered));
}

/// The toolbar's ← at `r`, without the icons at hand: its hover, the arrow as text. A
/// caller with the icons draws [`back_button`] (the shared button) instead.
pub fn back_button_text(pen: Pen<'_, '_>, r: Rect, hovered: bool) {
    let Pen { layer, text, ds, .. } = pen;
    let p = ds.palette;
    if hovered {
        layer.quad(Quad::filled(r, p.text.with_alpha(0.08)).rounded(ds.px(crate::ds::radius::MD)));
    }
    let font = ds.ui_font(type_scale::HEADING_LG);
    let shaped = text.shape_line("←", &font);
    let tx = (r.min_x() + (r.size.width - shaped.width) / 2.0).round();
    draw_text(
        layer,
        (&shaped, (tx, ds::optical_baseline(r.min_y(), r.size.height, &font)), p.text),
    );
}

/// A diagram's toolbar band across the top of `b`, `h` logical pixels high, with the line
/// under it. Returns its rectangle.
pub fn toolbar((layer, ds): (&mut Layer, &Ctx<'_>), b: Rect, h: f32) -> Rect {
    let p = ds.palette;
    let bar = Rect::new((b.min_x(), b.min_y()), (b.size.width, ds.px(h)));
    layer.quad(Quad::filled(bar, p.editor_background).rounded(ds.px(crate::ds::radius::CARD)));
    layer.quad(Quad::filled(
        Rect::new((bar.min_x(), bar.max_y() - ds.line()), (bar.size.width, ds.line())),
        p.card_border,
    ));
    bar
}

/// The diagram's title in the toolbar, at `x`: returns where what follows it starts.
pub fn toolbar_title(pen: &mut Pen<'_, '_>, (bar, x): (Rect, f32), title: &str) -> f32 {
    let ds = pen.ds;
    let title_font = ds.ui_font(type_scale::HEADING_LG).with_weight(Font::SEMIBOLD);
    let shaped = pen.text.shape_line(title, &title_font);
    draw_text(
        pen.layer,
        (
            &shaped,
            (x, ds::optical_baseline(bar.min_y(), bar.size.height, &title_font)),
            ds.palette.text,
        ),
    );
    x + shaped.width
}
