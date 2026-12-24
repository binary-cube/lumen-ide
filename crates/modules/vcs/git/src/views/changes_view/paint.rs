//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The view's header (logical pixels).
const HEADER_H: f32 = 44.0;

impl ChangesList {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.opening.set_waker(&ctx.waker);
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        // The header: the title (or that it's being read), "Commit…".
        let header_h = px(HEADER_H);
        let strong = ds.ui_font(type_scale::BODY).with_weight(Font::SEMIBOLD);
        let title =
            if self.generation == 0 { t("git.changes_reading") } else { t("git.changes_tab") };
        let shaped = ctx.text.shape_line(&title, &strong);
        let baseline = ds::optical_baseline(b.min_y(), header_h, &strong);
        draw_text(layer, (&shaped, (b.min_x() + px(space::LG), baseline), p.text));
        self.commit = Rect::default();
        if !self.files.is_empty() {
            // A header's button, as the log's; in the accent: the main action.
            let label = t("command.git_commit");
            let width = ds::toolbar_button_width(ctx.text, &ds, &label);
            let h = px(ds::TOOLBAR_BUTTON_H);
            let top = b.min_y() + ((header_h - h) / 2.0).round();
            let button = Rect::new((b.max_x() - px(space::LG) - width, top), (width, h));
            let spec = ds::ToolbarButton {
                label: &label,
                icon: "git-commit",
                accent: true,
                hovered: self.commit_hover,
            };
            ds::toolbar_button(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                button,
                spec,
            );
            self.commit = button;
        }
        ds::Divider::across((b.min_x(), b.max_x()), b.min_y() + header_h)
            .card()
            .paint((layer, &ds));
        let list =
            Rect::new((b.min_x(), b.min_y() + header_h), (b.size.width, b.size.height - header_h));
        if self.files.is_empty() {
            if self.generation > 0 {
                ds::empty_state(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    list,
                    (&t("git.changes_none"), None),
                );
            }
            return;
        }
        let queries = self.queries.clone();
        self.tree.paint(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (list, ctx.focused),
            queries.as_deref(),
        );
    }
}
