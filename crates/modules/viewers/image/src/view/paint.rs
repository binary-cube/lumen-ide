//! Drawing the view: what it shows, laid out from its state.

use super::*;

impl ImageViewer {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.bounds = ctx.bounds;
        self.scale = ctx.scale;
        self.waker.clone_from(&ctx.waker);
        self.clamp_pan();
        let s = ctx.scale;
        let px = |v: f32| (v * s).round();
        let palette = ctx.palette;
        let layer = ctx.scene.push_layer(Some(ctx.bounds));
        layer.quad(Quad::filled(ctx.bounds, palette.editor_background));
        let rect = self.rect();
        // Background under the image (transparency shows); only in the visible area.
        if let Some(visible) = rect.intersect(&ctx.bounds) {
            match self.background {
                Background::Dark => {
                    layer.quad(Quad::filled(visible, DARK_GROUND));
                }
                Background::Light => {
                    layer.quad(Quad::filled(visible, Rgba::WHITE));
                }
                Background::Checker => {
                    let cell = px(8.0).max(4.0);
                    layer.quad(Quad::filled(visible, palette.text.with_alpha(0.04)));
                    let dark = palette.text.with_alpha(0.09);
                    let first_row = ((visible.min_y() - rect.min_y()) / cell).floor() as i32;
                    let last_row = ((visible.max_y() - rect.min_y()) / cell).ceil() as i32;
                    let first_col = ((visible.min_x() - rect.min_x()) / cell).floor() as i32;
                    let last_col = ((visible.max_x() - rect.min_x()) / cell).ceil() as i32;
                    for row in first_row.max(0)..last_row {
                        let y = rect.min_y() + row as f32 * cell;
                        let start = first_col.max(0);
                        let start = start + (start + row).rem_euclid(2);
                        for col in (start..last_col).step_by(2) {
                            let x = rect.min_x() + col as f32 * cell;
                            if let Some(c) = Rect::new((x, y), (cell, cell)).intersect(&visible) {
                                layer.quad(Quad::filled(c, dark));
                            }
                        }
                    }
                }
            }
        }
        if let Some(image) = self.image_for(rect, ctx.waker.as_ref()) {
            layer.image(&image, rect);
        }
        layer.quad(
            Quad::filled(rect, Rgba::TRANSPARENT).bordered(s.round().max(1.0), palette.border),
        );

        // Bottom badge: dimensions, format, file size (or a message).
        let (w, h) = self.size();
        let dirty = if self.is_dirty() {
            format!("  ·  {}", i18n::t("image.modified"))
        } else {
            String::new()
        };
        let info = self.message.clone().unwrap_or_else(|| {
            format!(
                "{} × {}  ·  {}  ·  {}{dirty}",
                w as u32,
                h as u32,
                self.format,
                i18n::bytes(self.bytes)
            )
        });
        let font = Font::new(palette.ui_font.clone(), px(palette.ui_font_size - 1.0));
        let metrics = ctx.text.metrics(&font);
        let shaped = ctx.text.shape_line(&info, &font);
        let (pw, ph) = (shaped.width + px(24.0), px(28.0));
        let b = ctx.bounds;
        let pill = Rect::new(
            ((b.min_x() + (b.size.width - pw) / 2.0).round(), b.max_y() - ph - px(14.0)),
            (pw.round(), ph),
        );
        let layer = ctx.scene.push_layer(Some(ctx.bounds));
        layer.quad(
            Quad::filled(pill, palette.popup_background.with_alpha(0.92))
                .rounded(ph / 2.0)
                .bordered(s.round().max(1.0), palette.popup_border),
        );
        draw_text(
            layer,
            (
                &shaped,
                (pill.min_x() + px(12.0), centered_baseline(pill.min_y(), ph, &metrics)),
                palette.text_muted,
            ),
        );

        let zoom = (self.current_zoom() / s * 100.0).round() as u32;
        let can_save = self.is_dirty() && image_decode::can_save(&self.path);
        let painter = Painter { text: ctx.text, scene: ctx.scene, palette, icons: ctx.icons };
        self.toolbar.paint((ctx.bounds, s), (zoom, can_save), painter);
    }
}
