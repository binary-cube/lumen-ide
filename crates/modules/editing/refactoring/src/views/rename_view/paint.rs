//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;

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
        let width = px(860.0).min(b.size.width - px(48.0));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let footer_h = px(40.0);
        // The page above the keys, scrolled when the group is short.
        let (page_area, mut y) = self.page.begin(b, footer_h, px(28.0));
        let layer = ctx.scene.push_layer(Some(page_area));
        let title_font = ds.ui_font(4.0).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(-1.0);
        let font = ds.ui_font(0.0);

        // Header: the title and the old name.
        let title = ctx.text.shape_line(&t("refactor.rename_title"), &title_font);
        draw_text(layer, (&title, (x0, y + title_font.size), p.text));
        let old = self.old_name().to_owned();
        ds::badge(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            ds::BadgeSpec {
                label: &old,
                x: x0 + title.width + px(space::MD),
                mid: y + px(14.0),
                align_right: false,
                tone: Tone::Accent,
            },
        );
        // `esc` closes it (clickable too).
        let hovered = self.hover == Some(Hit::Close);
        let cap = ds::keycap(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            ("esc", hovered),
            (x0 + width, y + px(14.0)),
        );
        self.hits.push((cap, Hit::Close));
        y += px(48.0);

        // The new name and the button.
        let (apply, anyway) = (t("refactor.apply"), t("refactor.apply_anyway"));
        let button_w = ds::primary_width(ctx.text, &ds, &[&apply, &anyway]);
        let field = Rect::new((x0, y), (width - button_w - px(space::MD), px(ds::BUTTON_H)));
        let style = TextInputStyle {
            font,
            background: p.input_background,
            border: p.input_border,
            border_focused: if self.name_ok() || self.name.text().is_empty() {
                p.accent
            } else {
                p.danger
            },
            text: p.text,
            placeholder: p.text_muted,
            selection: p.selection,
            caret: p.caret,
            radius: px(radius::MD),
            border_width: ds.line(),
            padding: px(12.0),
            caret_width: px(1.5).max(1.0),
            lead: 0.0,
            trail: 0.0,
        };
        self.name.paint((layer, ctx.text), (field, true), (&t("refactor.new_name"), &style));
        self.name_area = Some(field);
        let button = Rect::new((field.max_x() + px(space::MD), y), (button_w, px(ds::BUTTON_H)));
        let hovered = self.hover == Some(Hit::Apply);
        ds::primary_button(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            (button, if self.conflicts.is_empty() { &apply } else { &anyway }),
            (self.can_apply(), hovered),
        );
        self.hits.push((button, Hit::Apply));
        y += px(46.0);
        let note = if !self.name.text().is_empty() && !self.name_ok() && self.new_name() != old {
            (t("refactor.invalid_name"), p.danger)
        } else {
            (PlanList::summary(self.shown.model().plan.get().as_ref()), p.text_muted)
        };
        let shaped = ctx.text.shape_line(&note.0, &small);
        draw_text(layer, (&shaped, (x0, ds::optical_baseline(y, px(20.0), &small)), note.1));
        y += px(24.0);
        // The clashes: what already has the name, where.
        for conflict in &self.conflicts {
            let place = tr!(
                "refactor.conflict",
                name = self.new_name().as_str(),
                code = conflict.line_text.as_str(),
                file = kernel::paths::file_name(&conflict.path).as_str(),
                line = conflict.line + 1
            );
            let place = ds::ellipsize(ctx.text, (&format!("⚠ {place}"), &small), width);
            let shaped = ctx.text.shape_line(&place, &small);
            draw_text(layer, (&shaped, (x0, ds::optical_baseline(y, px(20.0), &small)), p.danger));
            y += px(22.0);
        }
        y += px(4.0);

        // The keys, at the bottom; the places above them.
        let foot = Rect::new((b.min_x(), b.max_y() - footer_h), (b.size.width, footer_h));
        let (apply, cancel) = (t("refactor.apply_key"), t("refactor.cancel_key"));
        let hints: &[ui_kit::KeyHint<'_>] = &[(&["↵"], &apply), (&["esc"], &cancel)];
        ds::footer_in_card(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (foot, radius::CARD),
            hints,
        );
        let bottom = foot.min_y() - px(8.0);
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
}
