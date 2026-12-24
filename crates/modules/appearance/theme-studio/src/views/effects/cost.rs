//! What the effects cost: the performance card and each layer's cost badge.

use super::*;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The cost's card (logical pixels): its label's top and line, its note's.
const LABEL_TOP: f32 = 10.0;
const LABEL_H: f32 = 20.0;
const NOTE_TOP: f32 = 31.0;
const NOTE_H: f32 = 18.0;

impl Studio {
    /// "Performance and accessibility": the decorations' own settings (for every theme,
    /// saved at once), and what the effects in use cost.
    pub(super) fn paint_performance(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        draft: &ThemeDraft,
        y: f32,
    ) -> f32 {
        let y =
            self.header((pen, col), y, (("performance", "gpu"), &model::group_name("performance")));
        let rows = [
            Some(Global::Mode),
            Some(Global::Fps),
            Some(Global::Idle),
            Some(Global::ReduceMotion),
            None,
        ];
        self.group((pen, col), (y, rows.len()), |s, pen, n, y| match rows[n] {
            Some(g) => s.paint_setting(
                pen,
                draft,
                RowAt {
                    col,
                    y,
                    id: Some(SettingId::Global(g)),
                    label: t(&format!("studio.global_{}", g.key())),
                    detail: Some(t(&format!("studio.global_{}_detail", g.key()))),
                    control: Control::Global(g),
                    reset: None,
                },
            ),
            None => s.paint_cost((pen, col), draft, y),
        })
    }

    /// The estimated cost of the effects in use: a row with its tag.
    pub(super) fn paint_cost(
        &mut self,
        (pen, col): (&mut Pen<'_, '_>, &Column<'_>),
        draft: &ThemeDraft,
        y: f32,
    ) -> f32 {
        let ds = col.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let drawn = resolved(draft);
        let score: usize = drawn
            .layers
            .iter()
            .map(|l| match l.cost() {
                Cost::Light => 1,
                Cost::Medium => 2,
            })
            .sum();
        let (key, tone) = match score {
            0 => ("studio.cost_none", ds::Tone::Neutral),
            1..=3 => ("studio.cost_light", ds::Tone::Accent),
            4..=7 => ("studio.cost_medium", ds::Tone::Warning),
            _ => ("studio.cost_heavy", ds::Tone::Danger),
        };
        let h = px(form::ROW_H_DETAIL);
        let x = col.x0 + px(form::ROW_PAD);
        let label_font = ds.ui_font(type_scale::FIELD);
        let small = ds.ui_font(type_scale::SMALL);
        let shaped = pen.text.shape_line(&t("studio.cost"), &label_font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (x, ds::optical_baseline(y + px(LABEL_TOP), px(LABEL_H), &label_font)),
                p.text,
            ),
        );
        let detail = i18n::tr!("studio.cost_detail", n = drawn.layers.len() as i64);
        let detail = ds::ellipsize(pen.text, (&detail, &small), col.w * 0.6);
        let shaped = pen.text.shape_line(&detail, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (x, ds::optical_baseline(y + px(NOTE_TOP), px(NOTE_H), &small)),
                p.text_muted,
            ),
        );
        let label = t(key);
        let font = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
        let right = col.x0 + col.w - px(form::ROW_PAD) - px(form::RESET_W) - px(space::SM);
        ds::Badge::new(&label)
            .color(tone.color(p))
            .fill_alpha(COST_FILL)
            .size(ds::BadgeSize::Custom(COST_H))
            .pad(COST_PAD)
            .font(&font)
            .paint_right(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds: &ds },
                right,
                y + h / 2.0,
            );
        y + h
    }
}
