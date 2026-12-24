//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::page::{
    FIELD_ROW_H, FOOTER_H, HEAD_H, HEAD_MID, NARROW_W, NOTE_H, NOTE_ROOM, PAGE_MARGINS, PAGE_TOP,
};

/// The room a told note takes (what the rename finds; logical pixels).
const TOLD_ROOM: f32 = 24.0;

impl RenameView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.planning.set_waker(&ctx.waker);
            self.checking.set_waker(&ctx.waker);
        }
        self.hits.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        // Rounded like the editor's card it fills (its bottom corners show).
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let width = px(NARROW_W).min(b.size.width - px(PAGE_MARGINS));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let footer_h = px(FOOTER_H);
        // The page above the keys, scrolled when the group is short.
        let (page_area, mut y) = self.page.begin(b, footer_h, px(PAGE_TOP));
        let layer = ctx.scene.push_layer(Some(page_area));
        let pen = &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
        y = self.paint_head(pen, (x0, width, y));
        y = self.paint_name_row(pen, (x0, width, y));
        y = self.paint_notes(pen, (x0, width, y));

        // The keys, at the bottom; the places above them.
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
        let root = self.context.as_ref().and_then(|c| c.sources.root());
        self.list.paint(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (plan, root),
            area,
        );
    }

    /// The header from `y`: the title, the old name, `esc` closing it (clickable too). Where
    /// what follows starts.
    fn paint_head(&mut self, pen: &mut Pen<'_, '_>, (x0, width, mut y): (f32, f32, f32)) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let title_font = ds.ui_font(type_scale::DISPLAY_SM).with_weight(Font::SEMIBOLD);
        let title = pen.text.shape_line(&t("refactor.rename_title"), &title_font);
        draw_text(pen.layer, (&title, (x0, y + title_font.size), p.text));
        let old = self.old_name().to_owned();
        ds::Badge::new(&old).tone(Tone::Accent).paint(
            &mut pen.lend(),
            x0 + title.width + px(space::MD),
            y + px(HEAD_MID),
        );
        // `esc` closes it (clickable too).
        let hovered = self.hover == Some(Hit::Close);
        let cap = ds::keycap(&mut pen.lend(), ("esc", hovered), (x0 + width, y + px(HEAD_MID)));
        self.hits.push((cap, Hit::Close));
        y += px(HEAD_H);

        y
    }

    /// The new name's field (red when it isn't a name) and Apply (anyway, with clashes).
    fn paint_name_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width, mut y): (f32, f32, f32),
    ) -> f32 {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::BODY);
        let (apply, anyway) = (t("refactor.apply"), t("refactor.apply_anyway"));
        let button_w = ds::primary_width(pen.text, ds, &[&apply, &anyway]);
        let field = Rect::new((x0, y), (width - button_w - px(space::MD), px(ds::BUTTON_H)));
        let style = crate::views::name_field::field_style(
            ds,
            font,
            self.name_ok() || self.name.text().is_empty(),
        );
        self.name.paint(
            (&mut *pen.layer, &mut *pen.text),
            (field, true),
            (&t("refactor.new_name"), &style),
        );
        self.name_area = Some(field);
        let button = Rect::new((field.max_x() + px(space::MD), y), (button_w, px(ds::BUTTON_H)));
        let hovered = self.hover == Some(Hit::Apply);
        ds::primary_button(
            &mut pen.lend(),
            (button, if self.conflicts.is_empty() { &apply } else { &anyway }),
            (self.can_apply(), hovered),
        );
        self.hits.push((button, Hit::Apply));
        y += px(FIELD_ROW_H);
        y
    }

    /// Under it: why the name won't do, or what renaming changes; then the clashes (what
    /// already has the name, where).
    fn paint_notes(&mut self, pen: &mut Pen<'_, '_>, (x0, width, mut y): (f32, f32, f32)) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let small = ds.ui_font(type_scale::SECONDARY);
        let old = self.old_name().to_owned();
        let note = if !self.name.text().is_empty() && !self.name_ok() && self.new_name() != old {
            (t("refactor.invalid_name"), p.danger)
        } else {
            (PlanList::summary(self.shown.model().plan.get().as_ref()), p.text_muted)
        };
        let shaped = pen.text.shape_line(&note.0, &small);
        draw_text(pen.layer, (&shaped, (x0, ds::optical_baseline(y, px(NOTE_H), &small)), note.1));
        y += px(TOLD_ROOM);
        // The clashes: what already has the name, where.
        for conflict in &self.conflicts {
            let place = tr!(
                "refactor.conflict",
                name = self.new_name().as_str(),
                code = conflict.line_text.as_str(),
                file = kernel::paths::file_name(&conflict.path).as_str(),
                line = conflict.line + 1
            );
            let place = ds::ellipsize(pen.text, (&format!("⚠ {place}"), &small), width);
            let shaped = pen.text.shape_line(&place, &small);
            draw_text(
                pen.layer,
                (&shaped, (x0, ds::optical_baseline(y, px(NOTE_H), &small)), p.danger),
            );
            y += px(NOTE_ROOM);
        }
        y += px(space::XS);

        y
    }
}
