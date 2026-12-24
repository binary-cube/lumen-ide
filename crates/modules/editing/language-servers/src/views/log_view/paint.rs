//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;

/// A log line's row and the room around the lines (logical pixels).
const ROW_H: f32 = 20.0;
const PAD: f32 = 10.0;

impl LogView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let Some(status) = self.status() else {
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                b,
                (&t("lsp.log_gone"), None),
            );
            return;
        };
        let row_h = px(ROW_H);
        let pad = px(PAD);
        // Only the rows in view are copied out of the log (up to 2000 lines, each frame).
        let (lines, len, generation) = status.log_window(|len| {
            self.max_scroll = (len as f32 * row_h + 2.0 * pad - b.size.height).max(0.0);
            if self.follow {
                self.scroll = self.max_scroll;
            }
            self.scroll = self.scroll.min(self.max_scroll);
            let first = ((self.scroll.round() - pad).max(0.0) / row_h) as usize;
            (first, (b.size.height / row_h) as usize + 2)
        });
        self.seen = generation;
        self.list = b;
        if len == 0 {
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                b,
                (&t("lsp.log_empty"), None),
            );
            return;
        }
        let mono = ds.code_font(-1.0);
        let scroll = self.scroll.round();
        let rows = ctx.scene.push_layer(Some(b));
        let first = ((scroll - pad).max(0.0) / row_h) as usize;
        for (i, line) in (first..).zip(lines.iter()) {
            let top = b.min_y() + pad + i as f32 * row_h - scroll;
            let color = if line.starts_with("error:") {
                p.danger
            } else if line.starts_with('→') || line.starts_with('←') {
                p.text_muted
            } else {
                p.text
            };
            let shown = ds::ellipsize(
                ctx.text,
                (line, &mono),
                (b.size.width - 2.0 * pad - px(space::MD)).max(0.0),
            );
            let shaped = ctx.text.shape_line(&shown, &mono);
            draw_text(
                rows,
                (&shaped, (b.min_x() + pad, ds::optical_baseline(top, row_h, &mono)), color),
            );
        }
        let content = self.max_scroll + b.size.height;
        self.bar.paint(ctx.scene, (p, ctx.scale), (b, content, scroll));
    }
}
