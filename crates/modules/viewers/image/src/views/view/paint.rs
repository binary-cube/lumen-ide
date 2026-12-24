//! Drawing the view: what it shows, laid out from its state.

use super::*;

/// The checkerboard behind a transparent picture: a square's side (logical pixels), its light
/// and dark squares (of the text's color).
const CHECKER_CELL: f32 = 8.0;
const CHECKER_LIGHT: f32 = 0.04;
const CHECKER_DARK: f32 = 0.09;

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
                    let cell = px(CHECKER_CELL).max(4.0);
                    layer.quad(Quad::filled(visible, palette.text.with_alpha(CHECKER_LIGHT)));
                    let dark = palette.text.with_alpha(CHECKER_DARK);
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

        // Bottom pill: dimensions, format, file size (or the note over it).
        let (w, h) = self.size();
        let dirty = if self.is_dirty() {
            format!("  ·  {}", i18n::t("image.modified"))
        } else {
            String::new()
        };
        let info = format!(
            "{} × {}  ·  {}  ·  {}{dirty}",
            w as u32,
            h as u32,
            self.format,
            i18n::bytes(self.bytes)
        );
        let pill = ds::InfoPill::new(&info).noted(&self.note, kernel::time::now());
        let layer = ctx.scene.push_layer(Some(ctx.bounds));
        let look = ds::Ctx::new(palette, s);
        let mut pen = ds::Pen { layer, text: ctx.text, icons: ctx.icons, ds: &look };
        ds::info_pill_moving(&mut pen, (ctx.bounds, &pill), &mut self.pill);

        let zoom = (self.current_zoom() / s * 100.0).round() as u32;
        let can_save = self.is_dirty() && image_decode::can_save(&self.path);
        let painter = Painter { text: ctx.text, scene: ctx.scene, palette, icons: ctx.icons };
        self.toolbar.paint((ctx.bounds, s), (zoom, can_save), painter);
    }
}
