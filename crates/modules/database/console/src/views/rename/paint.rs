//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

impl RenameView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let pad = px(20.0);
        let layer = scene.push_layer(Some(b));
        let field = Rect::new(
            (b.min_x() + pad, b.min_y() + px(10.0)),
            (b.size.width - 2.0 * pad, px(36.0)),
        );
        let problem = self.problem();
        let style = name_style(&ds, p, problem.is_some());
        self.input.paint((layer, text), (field, true), (&t("console.rename_placeholder"), &style));
        // `.sql` after the name, as the file will be.
        let suffix = text.shape_line(".sql", &style.font);
        draw_text(
            layer,
            (
                &suffix,
                (
                    (field.max_x() - px(10.0) - suffix.width).round(),
                    ds::optical_baseline(field.min_y(), field.size.height, &style.font),
                ),
                p.text_muted,
            ),
        );
        self.field = field;
        let small = ds.ui_font(type_scale::SECONDARY);
        let note_y = field.max_y() + px(space::SM);
        let (note, color) = match &problem {
            Some(why) => (why.clone(), p.danger),
            None => (t("console.rename_note"), p.text_muted),
        };
        let mut x = b.min_x() + pad;
        if problem.is_some()
            && let Some(icon) = icons.id("circle-alert")
        {
            let s = px(13.0);
            draw_icon(
                (layer, icons),
                (
                    icon,
                    Rect::new((x.round(), (note_y + px(10.0) - s / 2.0).round()), (s, s)),
                    p.danger,
                ),
            );
            x += px(20.0);
        }
        let shown = ds::ellipsize(text, (&note, &small), b.max_x() - pad - x);
        let shaped = text.shape_line(&shown, &small);
        draw_text(
            layer,
            (&shaped, (x.round(), ds::optical_baseline(note_y, px(20.0), &small)), color),
        );
        // The buttons.
        let bh = px(ds::BUTTON_H);
        let by = b.max_y() - px(56.0) + (px(56.0) - bh) / 2.0;
        let go = t("console.rename");
        let w = ds::primary_width(text, &ds, &[&go]);
        let g = Rect::new((b.max_x() - pad - w, by), (w, bh));
        ds::primary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (g, &go),
            (problem.is_none(), self.hover == Some(Hit::Go)),
        );
        self.hits.push((g, Hit::Go));
        let cancel = t("console.confirm_cancel");
        let cw = ds::primary_width(text, &ds, &[&cancel]);
        let c = Rect::new((g.min_x() - px(10.0) - cw, by), (cw, bh));
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (c, &cancel),
            (true, self.hover == Some(Hit::Cancel)),
        );
        self.hits.push((c, Hit::Cancel));
    }
}

/// The name's field: in the danger color while the name is refused.
fn name_style(ds: &Ctx, p: &ui_components::Palette, refused: bool) -> TextInputStyle {
    let px = |v: f32| ds.px(v);
    TextInputStyle {
        font: ds.code_font(-0.5),
        background: p.input_background,
        border: if refused { p.danger } else { p.input_border },
        border_focused: if refused { p.danger } else { p.accent },
        text: p.text,
        placeholder: p.text_muted,
        selection: p.selection,
        caret: p.caret,
        radius: px(ds::radius::MD),
        border_width: ds.line(),
        padding: px(10.0),
        caret_width: px(1.5).max(1.0),
        lead: 0.0,
        trail: 0.0,
    }
}
