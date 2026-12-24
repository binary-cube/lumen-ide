//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The review (logical pixels): its column at most this wide and its room on both sides
/// together, the step after its head, its footer; its head's icon, its title after the icon
/// (nudged down) and the room it takes, its summary's line and the room it takes.
const PAGE_W: f32 = 860.0;
const PAGE_MARGINS: f32 = 48.0;
const HEAD_STEP: f32 = 38.0;
const FOOTER_H: f32 = 64.0;
const HEAD_ICON: f32 = 20.0;
const TITLE_X: f32 = 30.0;
const TITLE_NUDGE: f32 = 2.0;
const TITLE_ROOM: f32 = 40.0;
const SUMMARY_H: f32 = 18.0;
const SUMMARY_ROOM: f32 = 30.0;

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
        let width = px(PAGE_W).min(b.size.width - px(PAGE_MARGINS));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = b.min_y() + px(space::XL);

        // The header: which way, what (the project, a folder, a file), what was found.
        let head_pen = &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
        y = self.paint_review_head(head_pen, (data.direction, data.scope), (x0, y));
        // Above the list: everything, and every removal, checked at once.
        let listed = matches!(self.phase(), Phase::Review | Phase::Applying | Phase::Done { .. });
        if listed && self.checked_of(Reach::Every).1 > 0 {
            let pen = Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
            self.paint_check_all(pen, x0, y);
            y += px(HEAD_STEP);
        }

        let footer_h = px(FOOTER_H);
        let list = Rect::new((b.min_x(), y), (b.size.width, (b.max_y() - footer_h - y).max(0.0)));
        match &self.phase() {
            Phase::Planning => {
                let label = t("remote.review_comparing");
                ds::loader(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    (x0, y + px(space::LG)),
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

    /// The header from `y`: which way (its icon), what (the project, a folder, a file), what
    /// was found. Where the list's top starts.
    fn paint_review_head(
        &self,
        pen: &mut Pen<'_, '_>,
        (direction, scope): (Direction, String),
        (x0, mut y): (f32, f32),
    ) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let (icon, key) = match direction {
            Direction::Pull => ("download", "remote.review_pull"),
            Direction::Push => ("upload", "remote.review_push"),
            Direction::Sync => ("refresh", "remote.review_sync"),
        };
        let title_font = ds.ui_font(type_scale::HEADING_XL).with_weight(Font::SEMIBOLD);
        if let Some(id) = pen.icons.id(icon) {
            let s = px(HEAD_ICON);
            ui_kit::draw_icon(
                (&mut *pen.layer, pen.icons),
                (id, Rect::new((x0, y + px(space::XS)), (s, s)), p.accent),
            );
        }
        let what = if scope.is_empty() { t("remote.review_project") } else { scope };
        let title = pen.text.shape_line(&format!("{} · {what}", t(key)), &title_font);
        draw_text(
            pen.layer,
            (&title, (x0 + px(TITLE_X), y + title_font.size + px(TITLE_NUDGE)), p.text),
        );
        y += px(TITLE_ROOM);
        let small = ds.ui_font(type_scale::SECONDARY);
        let line = match &self.phase() {
            Phase::Review | Phase::Applying | Phase::Done { .. } => self.summary(),
            _ => String::new(),
        };
        let shaped = pen.text.shape_line(&line, &small);
        draw_text(
            pen.layer,
            (&shaped, (x0, ds::optical_baseline(y, px(SUMMARY_H), &small)), p.text_muted),
        );
        y += px(SUMMARY_ROOM);
        y
    }
}
