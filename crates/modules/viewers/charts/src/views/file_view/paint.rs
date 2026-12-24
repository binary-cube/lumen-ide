//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;

/// The table's chooser in the bar (logical pixels): its height, its width at most, its
/// place from the bar's start.
const FIELD_H: f32 = 26.0;
const FIELD_MAX_W: f32 = 420.0;
const FIELD_X: f32 = 10.0;

impl ChartFileView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let b = ctx.bounds;
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, ctx.palette.editor_background));
        if !self.read() || self.found().is_empty() {
            let message =
                if self.read() { i18n::t("charts.no_tables") } else { i18n::t("charts.reading") };
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                b,
                (&message, self.read().then(|| i18n::t("charts.no_tables_detail")).as_deref()),
            );
            return;
        }
        let bar = Rect::new((b.min_x(), b.min_y()), (b.size.width, px(BAR_H)));
        ds::Divider::across((bar.min_x(), bar.max_x()), bar.max_y() - ds.line())
            .paint((layer, &ds));
        let label = self.found().get(self.shown()).map(|t| Self::label(t)).unwrap_or_default();
        let h = px(FIELD_H);
        let w = (b.size.width * 0.5).min(px(FIELD_MAX_W));
        self.choice = Rect::new(
            (bar.min_x() + px(FIELD_X), bar.min_y() + (bar.size.height - h) / 2.0),
            (w, h),
        );
        let many = self.found().len() > 1;
        let spec = DropdownSpec {
            value: &label,
            open: self.picker.is_open(),
            hovered: self.choice_hover,
            enabled: many,
            note: None,
            placeholder: None,
        };
        ds::dropdown(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            self.choice,
            spec,
        );
        self.pane_area =
            Rect::new((b.min_x(), bar.max_y()), (b.size.width, (b.max_y() - bar.max_y()).max(0.0)));
        let (scene, text, icons, palette) =
            (&mut *ctx.scene, &mut *ctx.text, ctx.icons, ctx.palette);
        self.pane.paint(ViewerPaint {
            bounds: self.pane_area,
            scale: ctx.scale,
            text,
            scene,
            palette,
            icons,
            focused: ctx.focused,
            waker: ctx.waker.clone(),
        });
        self.picker.paint(&mut ScenePen { scene, text, icons, ds: &ds }, (self.choice, b), "");
    }
}
