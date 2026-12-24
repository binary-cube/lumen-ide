//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

/// The room kept beside the file's name, both sides together (points).
const SIDES: f32 = 64.0;
/// Between the lines and before the button (points).
const LINE_GAP: f32 = 10.0;

impl BinaryView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));

        let name = self.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into());
        let title_font = ds.ui_font(type_scale::HEADING_XL).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(type_scale::FIELD);
        let max = b.size.width - px(SIDES);
        let lines = [
            (ds::ellipsize_middle(ctx.text, (&name, &title_font), max), &title_font, p.text),
            (t("binary.title"), &small, p.text_muted),
            (self.reason(), &small, p.text_muted),
        ];
        let button_h = px(ds::BUTTON_H);
        let gap = px(LINE_GAP);
        let height: f32 =
            lines.iter().map(|(_, f, _)| f.size * 1.4).sum::<f32>() + gap * 2.0 + button_h;
        let mut y = (b.min_y() + (b.size.height - height) / 2.0).round();
        for (i, (line, font, color)) in lines.iter().enumerate() {
            let shaped = ctx.text.shape_line(line, font);
            let x = (b.min_x() + (b.size.width - shaped.width) / 2.0).round();
            draw_text(layer, (&shaped, (x, (y + font.size).round()), *color));
            y += font.size * 1.4 + if i == 0 { gap } else { 0.0 };
        }
        y += gap;
        let label = reveal_label();
        let w = ds::primary_width(ctx.text, &ds, &[&label]);
        self.reveal = Rect::new(((b.min_x() + (b.size.width - w) / 2.0).round(), y), (w, button_h));
        ds::primary_button(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            (self.reveal, &label),
            (true, self.reveal_hovered),
        );
    }
}
