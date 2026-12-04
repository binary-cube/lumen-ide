//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::ScenePen;

impl TransferReview {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.waker.clone_from(&ctx.waker);
        }
        if !self.started {
            self.start();
        }
        self.hits.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let Some(data) = self.review.model().data.get().clone() else { return };
        let width = px(860.0).min(b.size.width - px(48.0));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = b.min_y() + px(24.0);

        // The header: which way, what (the project, a folder, a file), what was found.
        let (icon, key) = match data.direction {
            Direction::Pull => ("download", "remote.review_pull"),
            Direction::Push => ("upload", "remote.review_push"),
            Direction::Sync => ("refresh", "remote.review_sync"),
        };
        let title_font = ds.ui_font(3.0).with_weight(Font::SEMIBOLD);
        if let Some(id) = ctx.icons.id(icon) {
            let s = px(20.0);
            ui_kit::draw_icon(
                (layer, ctx.icons),
                (id, Rect::new((x0, y + px(4.0)), (s, s)), p.accent),
            );
        }
        let what = if data.scope.is_empty() { t("remote.review_project") } else { data.scope };
        let title = ctx.text.shape_line(&format!("{} · {what}", t(key)), &title_font);
        draw_text(layer, (&title, (x0 + px(30.0), y + title_font.size + px(2.0)), p.text));
        y += px(40.0);
        let small = ds.ui_font(-1.0);
        let line = match &self.phase() {
            Phase::Review | Phase::Applying | Phase::Done { .. } => self.summary(),
            _ => String::new(),
        };
        let shaped = ctx.text.shape_line(&line, &small);
        draw_text(layer, (&shaped, (x0, ds::optical_baseline(y, px(18.0), &small)), p.text_muted));
        y += px(30.0);
        // Above the list: everything, and every removal, checked at once.
        let listed = matches!(self.phase(), Phase::Review | Phase::Applying | Phase::Done { .. });
        if listed && self.checked_of(Reach::Every).1 > 0 {
            let pen = Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
            self.paint_check_all(pen, x0, y);
            y += px(38.0);
        }

        let footer_h = px(64.0);
        let list = Rect::new((b.min_x(), y), (b.size.width, (b.max_y() - footer_h - y).max(0.0)));
        match &self.phase() {
            Phase::Planning => {
                let label = t("remote.review_comparing");
                ds::loader(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    (x0, y + px(16.0)),
                    &ds::Loader::with_text(&label),
                );
            }
            Phase::Failed(why) => {
                ds::empty_state(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    list,
                    (why, None),
                );
            }
            _ if self.rows().is_empty() => {
                ds::empty_state(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    list,
                    (&t("remote.review_nothing"), None),
                );
            }
            _ => self.paint_rows(
                &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                Column { x0, width },
                list,
            ),
        }
        let foot = Rect::new((b.min_x(), b.max_y() - footer_h), (b.size.width, footer_h));
        self.paint_footer(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            Column { x0, width },
            foot,
        );
    }
}
