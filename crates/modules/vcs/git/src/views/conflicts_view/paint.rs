//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;

impl ConflictsList {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.write.set_waker(&ctx.waker);
        }
        self.opening.set_waker(&ctx.waker);
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        // The header: what's in progress, its steps on the right (Continue in the accent once
        // nothing is left to resolve).
        let header_h = px(44.0);
        let strong = ds.ui_font(0.0).with_weight(Font::SEMIBOLD);
        let shaped = ctx.text.shape_line(&self.title(), &strong);
        let baseline = ds::optical_baseline(b.min_y(), header_h, &strong);
        draw_text(layer, (&shaped, (b.min_x() + px(16.0), baseline), p.text));
        self.buttons.clear();
        if let Some(operation) = &self.operation {
            let h = px(ds::TOOLBAR_BUTTON_H);
            let top = b.min_y() + ((header_h - h) / 2.0).round();
            let mut right = b.max_x() - px(16.0);
            for (step, command, key, icon) in STEPS.iter().rev() {
                if !operation.kind.allows(*step) {
                    continue;
                }
                let label = t(key);
                let width = ds::toolbar_button_width(ctx.text, &ds, &label);
                let button = Rect::new((right - width, top), (width, h));
                let spec = ds::ToolbarButton {
                    label: &label,
                    icon,
                    accent: *step == OperationStep::Continue && self.files.is_empty(),
                    hovered: self.hovered == Some(self.buttons.len()),
                };
                ds::toolbar_button(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    button,
                    spec,
                );
                self.buttons.push((button, *command));
                right -= width + px(8.0);
            }
        }
        let mut top = b.min_y() + header_h;
        ds::divider_card((layer, &ds), (b.min_x(), b.max_x()), top);
        // The last action's failure, on its own line.
        if let Some(failure) = self.write.model().failed() {
            let line_h = px(28.0);
            let font = ds.ui_font(0.0);
            let shaped = ctx.text.shape_line(failure, &font);
            let baseline = ds::optical_baseline(top, line_h, &font);
            draw_text(layer, (&shaped, (b.min_x() + px(16.0), baseline), p.danger));
            top += line_h;
        }
        let list = Rect::new((b.min_x(), top), (b.size.width, (b.max_y() - top).max(0.0)));
        if self.files.is_empty() {
            if self.generation > 0 {
                let message = if self.operation.is_some() {
                    t("git.conflicts_none_continue")
                } else {
                    t("git.conflicts_none")
                };
                ds::empty_state(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    list,
                    (&message, None),
                );
            }
            self.with_controls(|c, parts| c.settle(parts));
            return;
        }
        let queries = self.queries.clone();
        self.tree.paint(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (list, ctx.focused),
            queries.as_deref(),
        );
        self.with_controls(|c, parts| c.settle(parts));
    }
}
