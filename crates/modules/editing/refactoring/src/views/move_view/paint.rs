//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;

impl MoveView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.scanning.set_waker(&ctx.waker);
        }
        self.hits.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let footer_h = px(40.0);
        // The page above the keys, scrolled when the group is short.
        let (page_area, y0) = self.page.begin(b, footer_h, px(28.0));
        let layer = ctx.scene.push_layer(Some(page_area));
        let width = px(860.0).min(b.size.width - px(48.0));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = y0;
        let title_font = ds.ui_font(4.0).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(-1.0);
        let font = ds.ui_font(0.0);

        // Header: the title and what moves.
        let title = ctx.text.shape_line(&t("refactor.move_title"), &title_font);
        draw_text(layer, (&title, (x0, y + title_font.size), p.text));
        let moved =
            self.context.as_ref().map(|c| self.relative(&c.target.from)).unwrap_or_default();
        let bx = x0 + title.width + px(space::MD);
        ds::badge(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            ds::BadgeSpec {
                label: &moved,
                x: bx,
                mid: y + px(14.0),
                align_right: false,
                tone: Tone::Accent,
            },
        );
        let hovered = self.hover == Some(Hit::Close);
        let cap = ds::keycap(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            ("esc", hovered),
            (x0 + width, y + px(14.0)),
        );
        self.hits.push((cap, Hit::Close));
        y += px(48.0);

        // The field (namespace or folder) and the button.
        let label =
            t(if self.by_namespace() { "refactor.move_namespace" } else { "refactor.move_folder" });
        let shaped = ctx.text.shape_line(&label, &small);
        draw_text(layer, (&shaped, (x0, ds::optical_baseline(y, px(18.0), &small)), p.text_muted));
        y += px(22.0);
        let problem = self.problem();
        let button_w = ds::primary_width(ctx.text, &ds, &[&t("refactor.move_apply")]);
        let field = Rect::new((x0, y), (width - button_w - px(space::MD), px(ds::BUTTON_H)));
        let style = TextInputStyle {
            font,
            background: p.input_background,
            border: p.input_border,
            border_focused: if matches!(problem, None | Some(Problem::Same)) {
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
        let placeholder = t(if self.by_namespace() {
            "refactor.global_namespace"
        } else {
            "refactor.project_root"
        });
        self.field.paint((layer, ctx.text), (field, true), (&placeholder, &style));
        self.field_area = Some(field);
        let button = Rect::new((field.max_x() + px(space::MD), y), (button_w, px(ds::BUTTON_H)));
        let hovered = self.hover == Some(Hit::Apply);
        ds::primary_button(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            (button, &t("refactor.move_apply")),
            (self.can_apply(), hovered),
        );
        self.hits.push((button, Hit::Apply));
        y += px(46.0);

        // Where it goes, or why not; then the summary.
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
        let note = ds::ellipsize(ctx.text, (&note, &small), width);
        let shaped = ctx.text.shape_line(&note, &small);
        draw_text(layer, (&shaped, (x0, ds::optical_baseline(y, px(20.0), &small)), color));
        y += px(22.0);
        let summary = match self.shown.model().plan.get() {
            Some(plan) if plan.files.is_empty() => t("refactor.move_only"),
            plan => PlanList::summary(plan.as_ref()),
        };
        let shaped = ctx.text.shape_line(&summary, &small);
        draw_text(layer, (&shaped, (x0, ds::optical_baseline(y, px(20.0), &small)), p.text_muted));
        y += px(28.0);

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
        let root = self.context.as_ref().map(|c| c.root.clone());
        self.list.paint(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (plan, root.as_deref()),
            area,
        );
    }
}
