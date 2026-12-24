//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::page::{
    FIELD_ROW_H, FOOTER_H, HEAD_H, HEAD_MID, NARROW_W, NOTE_H, NOTE_ROOM, PAGE_MARGINS, PAGE_TOP,
};

/// A field's label above it and the room it takes; after the notes (logical pixels).
const LABEL_H: f32 = 18.0;
const LABEL_ROOM: f32 = 22.0;
const NOTES_END: f32 = 28.0;

impl MoveView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.scanning.set_waker(&ctx.waker);
        }
        self.taken.0.set_wake(&ctx.waker);
        self.taken.0.poll();
        self.ask_taken();
        self.hits.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let footer_h = px(FOOTER_H);
        // The page above the keys, scrolled when the group is short.
        let (page_area, y0) = self.page.begin(b, footer_h, px(PAGE_TOP));
        let layer = ctx.scene.push_layer(Some(page_area));
        let width = px(NARROW_W).min(b.size.width - px(PAGE_MARGINS));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = y0;
        let pen = &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
        y = self.paint_head(pen, (x0, width, y));
        y = self.paint_field_row(pen, (x0, width, y));
        y = self.paint_notes(pen, (x0, width, y));

        let foot = Rect::new((b.min_x(), b.max_y() - footer_h), (b.size.width, footer_h));
        let (apply, cancel) = (t("refactor.apply_key"), t("refactor.cancel_key"));
        let hints: &[ui_kit::KeyHint<'_>] = &[(&["↵"], &apply), (&["esc"], &cancel)];
        ds::footer_in_card(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (foot, radius::CARD),
            hints,
        );
        let bottom = foot.min_y() - px(space::SM);
        let area = self.page.list_area((x0, width), (y, bottom), px(MIN_LIST));
        self.page.paint_bar(ctx.scene, p, ctx.scale);
        let Some(plan) = self.shown.model().plan.get() else { return };
        let root = self.context.as_ref().map(|c| c.root.clone());
        self.list.paint(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (plan, root.as_deref()),
            area,
        );
    }

    /// The header from `y`: the title, what moves, `esc` closing it (clickable too). Where
    /// what follows starts.
    fn paint_head(&mut self, pen: &mut Pen<'_, '_>, (x0, width, mut y): (f32, f32, f32)) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let title_font = ds.ui_font(type_scale::DISPLAY_SM).with_weight(Font::SEMIBOLD);
        let title = pen.text.shape_line(&t("refactor.move_title"), &title_font);
        draw_text(pen.layer, (&title, (x0, y + title_font.size), p.text));
        let moved =
            self.context.as_ref().map(|c| self.relative(&c.target.from)).unwrap_or_default();
        let bx = x0 + title.width + px(space::MD);
        ds::Badge::new(&moved).tone(Tone::Accent).paint(&mut pen.lend(), bx, y + px(HEAD_MID));
        let hovered = self.hover == Some(Hit::Close);
        let cap = ds::keycap(&mut pen.lend(), ("esc", hovered), (x0 + width, y + px(HEAD_MID)));
        self.hits.push((cap, Hit::Close));
        y += px(HEAD_H);

        y
    }

    /// The destination's field (a namespace or a folder: its label over it; red when it
    /// won't do) and Move.
    fn paint_field_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width, mut y): (f32, f32, f32),
    ) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let small = ds.ui_font(type_scale::SECONDARY);
        let font = ds.ui_font(type_scale::BODY);
        let label =
            t(if self.by_namespace() { "refactor.move_namespace" } else { "refactor.move_folder" });
        let shaped = pen.text.shape_line(&label, &small);
        draw_text(
            pen.layer,
            (&shaped, (x0, ds::optical_baseline(y, px(LABEL_H), &small)), p.text_muted),
        );
        y += px(LABEL_ROOM);
        let problem = self.problem();
        let button_w = ds::primary_width(pen.text, ds, &[&t("refactor.move_apply")]);
        let field = Rect::new((x0, y), (width - button_w - px(space::MD), px(ds::BUTTON_H)));
        let style = crate::views::name_field::field_style(
            ds,
            font,
            matches!(problem, None | Some(Problem::Same)),
        );
        let placeholder = t(if self.by_namespace() {
            "refactor.global_namespace"
        } else {
            "refactor.project_root"
        });
        self.field.paint((&mut *pen.layer, &mut *pen.text), (field, true), (&placeholder, &style));
        self.field_area = Some(field);
        let button = Rect::new((field.max_x() + px(space::MD), y), (button_w, px(ds::BUTTON_H)));
        let hovered = self.hover == Some(Hit::Apply);
        ds::primary_button(
            &mut pen.lend(),
            (button, &t("refactor.move_apply")),
            (self.can_apply(), hovered),
        );
        self.hits.push((button, Hit::Apply));
        y += px(FIELD_ROW_H);

        y
    }

    /// Where it goes, or why not; then what moving changes.
    fn paint_notes(&mut self, pen: &mut Pen<'_, '_>, (x0, width, mut y): (f32, f32, f32)) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let small = ds.ui_font(type_scale::SECONDARY);
        let problem = self.problem();
        let (note, color) = match problem {
            Some(Problem::InvalidNamespace) => (t("refactor.invalid_namespace"), p.danger),
            Some(Problem::Exists) => (t("refactor.move_exists"), p.danger),
            Some(Problem::IntoItself) => (t("refactor.move_into_itself"), p.danger),
            Some(Problem::Same) => (t("refactor.move_same"), p.text_muted),
            None => {
                let to = self.destination().map(|d| self.relative(&d)).unwrap_or_default();
                (tr!("refactor.move_to", path = to.as_str()), p.text)
            }
        };
        let note = ds::ellipsize(pen.text, (&note, &small), width);
        let shaped = pen.text.shape_line(&note, &small);
        draw_text(pen.layer, (&shaped, (x0, ds::optical_baseline(y, px(NOTE_H), &small)), color));
        y += px(NOTE_ROOM);
        let summary = match self.shown.model().plan.get() {
            Some(plan) if plan.files.is_empty() => t("refactor.move_only"),
            plan => PlanList::summary(plan.as_ref()),
        };
        let shaped = pen.text.shape_line(&summary, &small);
        draw_text(
            pen.layer,
            (&shaped, (x0, ds::optical_baseline(y, px(NOTE_H), &small)), p.text_muted),
        );
        y += px(NOTES_END);

        y
    }
}
