//! A setting's row and its control drawn: sizes, pills, swatches.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;

/// A control's sizes (logical pixels): a field's width at least and at most, a switch's
/// width, a segment's; a row this low draws its segments compact; between swatches.
const FIELD_LEAST: f32 = 220.0;
const FIELD_MOST: f32 = 340.0;
const SWITCH_W: f32 = 36.0;
const SEGMENT_W: f32 = 32.0;
const COMPACT_H: f32 = 32.0;
const SWATCH_GAP: f32 = 6.0;

impl Studio {
    /// A setting's row and its control; returns the y below it.
    pub(crate) fn paint_setting(
        &mut self,
        pen: &mut Pen<'_, '_>,
        draft: &ThemeDraft,
        at: RowAt<'_>,
    ) -> f32 {
        let col = at.col;
        let ds = &col.ds;
        let px = |v: f32| ds.px(v);
        let inner_w = col.w - 2.0 * px(form::ROW_PAD) - px(form::RESET_W) - px(space::SM);
        let (control_w, control_h) =
            self.control_size((pen.text, ds), (draft, &at.control), (inner_w, col.w));
        let highlight = match (&self.highlight, &at.id) {
            (Some(h), Some(id)) if h == id => 1.0,
            _ => 0.0,
        };
        let reset_hovered = at.reset.as_ref().is_some_and(|r| self.hover.as_ref() == Some(r));
        let area = form::setting_row(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            RowSpec {
                x: col.x0,
                y: at.y,
                width: col.w,
                label: &at.label,
                detail: at.detail.as_deref(),
                control_w,
                control_h,
                icon: None,
                modified: at.reset.is_some(),
                reset_hovered,
                highlight,
            },
        );
        if let (Some(r), Some(hit)) = (area.reset, at.reset.clone()) {
            self.push_list_hit(r, hit);
        }
        if let Some(id) = at.id {
            self.rows_at.push((id, area.rect));
        }
        self.paint_control(pen, (ds, draft), (&at.control, area.control));
        area.rect.max_y()
    }

    /// How wide and tall (logical) a control is, for a row whose controls may take `room`.
    pub(super) fn control_size(
        &self,
        (text, ds): (&mut TextSystem, &Ctx<'_>),
        (draft, control): (&ThemeDraft, &Control),
        (room, width): (f32, f32),
    ) -> (f32, f32) {
        let px = |v: f32| ds.px(v);
        let full = width - 2.0 * px(form::ROW_PAD);
        match control {
            Control::Segmented(row) => {
                let labels = row.choices(draft);
                let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                let w = ds::segmented_width(text, ds, &refs);
                if w <= room * 0.62 {
                    (w, 32.0)
                } else {
                    (full, pills_height((text, ds), &labels, full) / ds.scale)
                }
            }
            Control::Pills(row) => {
                let labels = row.choices(draft);
                (full, pills_height((text, ds), &labels, full) / ds.scale)
            }
            Control::Icons(row) => {
                let n = row.choices(draft).len() as f32;
                let w = n * px(PILL_H) + (n - 1.0).max(0.0) * px(PILL_GAP);
                (w.min(full), PILL_H)
            }
            Control::Slider(_) => (
                (room * 0.55).clamp(px(FIELD_LEAST), px(FIELD_MOST)).min(full),
                form::VALUE_SLIDER_H,
            ),
            Control::Switch(_) => (px(SWITCH_W), 20.0),
            Control::Swatch(_) => (px(SWATCH_W), 26.0),
            Control::Swatches(layer, key) => {
                let n = draft
                    .decorations
                    .layers
                    .get(*layer)
                    .and_then(|l| match l.spec.get(key) {
                        Some(theming::decorations::FieldValue::Colors(list)) => Some(list.len()),
                        Some(theming::decorations::FieldValue::Color(_)) => Some(1),
                        _ => None,
                    })
                    .unwrap_or(1) as f32
                    + 2.0;
                ((n * px(SEGMENT_W)).min(full), 26.0)
            }
            Control::Name => ((room * 0.6).clamp(px(FIELD_LEAST), px(FIELD_MOST)).min(full), 34.0),
            Control::Global(model::Global::ReduceMotion) => (px(SWITCH_W), 20.0),
            Control::Global(g) => {
                let (choices, _) = self.global_choices(*g);
                let refs: Vec<&str> = choices.iter().map(|(_, l)| l.as_str()).collect();
                (ds::segmented_width(text, ds, &refs).min(full), 32.0)
            }
        }
    }

    /// Draws a control in its place.
    pub(super) fn paint_control(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (ds, draft): (&Ctx<'_>, &ThemeDraft),
        (control, r): (&Control, Rect),
    ) {
        let px = |v: f32| ds.px(v);
        let mid = r.min_y() + r.size.height / 2.0;
        match control {
            Control::Segmented(row) if r.size.height <= px(COMPACT_H) + 1.0 => {
                self.paint_segments(pen, (ds, draft), (*row, r));
            }
            Control::Segmented(row) | Control::Pills(row) => {
                self.paint_pills(pen, (ds, draft), (*row, r));
            }
            Control::Icons(row) => self.paint_icons(pen, (ds, draft), (*row, r)),
            Control::Slider(row) => {
                let lit = self.slider_held == Some(*row) || self.slider_focused == Some(*row);
                let area = form::value_slider(
                    &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                    form::ValueSliderSpec {
                        x: r.min_x(),
                        mid,
                        width: r.size.width,
                        stops: row.stops(draft),
                        current: row.current(draft),
                        value: &row.value_text(draft),
                        hovered: lit,
                    },
                );
                self.sliders.push((area, *row));
            }
            Control::Switch(row) => {
                let on = row.current(draft) == 1;
                let hovered = self.hover == Some(Hit::Choice(*row, usize::from(!on)));
                let sw = ds::switch((pen.layer, ds), (r.min_x(), mid), (on, hovered));
                self.push_list_hit(sw, Hit::Choice(*row, usize::from(!on)));
            }
            Control::Swatch(key) => {
                let color = draft.get(key).unwrap_or(Rgba::WHITE);
                let editing = self.picking.as_ref().is_some_and(|(k, _)| k == key);
                let hovered = self.hover == Some(Hit::Token(key.clone()));
                let hex = Hex.format(color, ColorFormat::Hex);
                ds::ColorField::new(color, &hex)
                    .hovered(hovered)
                    .editing(editing)
                    .paint(&mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds }, r);
                self.push_list_hit(r, Hit::Token(key.clone()));
            }
            Control::Swatches(i, key) => self.paint_swatches(pen, (ds, draft), (*i, key, r)),
            Control::Global(g) => self.paint_global(pen, ds, (*g, r)),
            Control::Name => {
                // The field itself is drawn with the name (its frame the shared field's).
                let field = r;
                self.push_list_hit(field, Hit::Name);
                self.name_field = Some(field);
            }
        }
    }

    /// A few short choices side by side, in segments.
    fn paint_segments(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (ds, draft): (&Ctx<'_>, &ThemeDraft),
        (row, r): (Row, Rect),
    ) {
        let row = &row;
        let mid = r.min_y() + r.size.height / 2.0;
        let labels = row.choices(draft);
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let hovered = match &self.hover {
            Some(Hit::Choice(h, i)) if h == row => Some(*i),
            _ => None,
        };
        let current = row.current(draft);
        let mut segs = Vec::with_capacity(refs.len());
        ds::segmented_with(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            ds::SegmentedSpec { right: r.max_x(), mid, labels: &refs, selected: current, hovered },
            |i, seg| segs.push((seg, Hit::Choice(*row, i))),
        );
        for (seg, hit) in segs {
            self.push_list_hit(seg, hit);
        }
    }

    /// A corner's icons, one button each, the chosen one on.
    fn paint_icons(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (ds, draft): (&Ctx<'_>, &ThemeDraft),
        (row, r): (Row, Rect),
    ) {
        let row = &row;
        let px = |v: f32| ds.px(v);
        let current = row.current(draft);
        let side = px(PILL_H);
        let mut x = r.min_x();
        for (i, name) in row.choices(draft).iter().enumerate() {
            let cell = Rect::new((x, r.min_y()), (side, side));
            let hovered = self.hover == Some(Hit::Choice(*row, i));
            let spec =
                ButtonSpec::new(ButtonKind::Ghost).icon(name).on(i == current).hovered(hovered);
            ds::button(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                cell,
                spec,
            );
            self.push_list_hit(cell, Hit::Choice(*row, i));
            x += side + px(PILL_GAP);
        }
    }

    /// A setting of the decorations' own (`g`): reducing motion a switch, the others in
    /// segments.
    fn paint_global(&mut self, pen: &mut Pen<'_, '_>, ds: &Ctx<'_>, (g, r): (model::Global, Rect)) {
        let g = &g;
        let mid = r.min_y() + r.size.height / 2.0;
        let (choices, current) = self.global_choices(*g);
        if *g == model::Global::ReduceMotion {
            let on = current == 1;
            let hit = Hit::Global(*g, i64::from(!on));
            let sw = ds::switch(
                (pen.layer, ds),
                (r.min_x(), mid),
                (on, self.hover == Some(hit.clone())),
            );
            self.push_list_hit(sw, hit);
            return;
        }
        let refs: Vec<&str> = choices.iter().map(|(_, l)| l.as_str()).collect();
        let selected = choices.iter().position(|(v, _)| *v == current).unwrap_or(0);
        let hovered = choices.iter().position(|(v, _)| self.hover == Some(Hit::Global(*g, *v)));
        let mut segs = Vec::with_capacity(refs.len());
        ds::segmented_with(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            ds::SegmentedSpec { right: r.max_x(), mid, labels: &refs, selected, hovered },
            |i, seg| segs.push((seg, Hit::Global(*g, choices[i].0))),
        );
        for (seg, hit) in segs {
            self.push_list_hit(seg, hit);
        }
    }

    /// A row's choices as pills, wrapped in `r`.
    pub(super) fn paint_pills(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (ds, draft): (&Ctx<'_>, &ThemeDraft),
        (row, r): (Row, Rect),
    ) {
        let px = |v: f32| ds.px(v);
        let h = px(PILL_H);
        let current = row.current(draft);
        let (mut x, mut y) = (r.min_x(), r.min_y());
        for (i, label) in row.choices(draft).iter().enumerate() {
            let w = ds::choice_width(pen.text, ds, label);
            if x + w > r.max_x() && x > r.min_x() {
                x = r.min_x();
                y += h + px(PILL_GAP);
            }
            let spec = ds::ChoiceSpec {
                x,
                mid: y + h / 2.0,
                label,
                selected: i == current,
                hovered: self.hover == Some(Hit::Choice(row, i)),
            };
            let cell = ds::choice(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                spec,
            );
            self.push_list_hit(cell, Hit::Choice(row, i));
            x += w + px(PILL_GAP);
        }
    }

    /// A layer's colors: a swatch each (each opens the picker), "+" / "−" within its limits.
    pub(super) fn paint_swatches(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (ds, draft): (&Ctx<'_>, &ThemeDraft),
        (i, key, r): (usize, &'static str, Rect),
    ) {
        use theming::decorations::{FieldKind, FieldValue};
        use theming::studio::layer_color_key;
        let px = |v: f32| ds.px(v);
        let Some(deco) = draft.decorations.layers.get(i) else { return };
        let Some(field) = deco.spec.kind().field(key) else { return };
        let colors = match deco.spec.get(key) {
            Some(FieldValue::Color(c)) => vec![c],
            Some(FieldValue::Colors(list)) => list,
            _ => return,
        };
        let side = px(button_size::MEDIUM);
        let mut x = r.min_x();
        let mid = r.min_y() + r.size.height / 2.0;
        for (k, color) in colors.iter().enumerate() {
            let cell = Rect::new((x, (mid - side / 2.0).round()), (side, side));
            let token = layer_color_key(i, key, k);
            let editing = self.picking.as_ref().is_some_and(|(key, _)| *key == token);
            let hovered = self.hover == Some(Hit::Token(token.clone()));
            ds::ColorSwatch::new(*color)
                .hovered(hovered)
                .editing(editing)
                .paint(pen.layer, ds, cell);
            self.push_list_hit(cell, Hit::Token(token));
            x += side + px(SWATCH_GAP);
        }
        if let FieldKind::Colors { min, max } = field.kind {
            for (sign, hit, shown) in [
                ("+", Hit::AddColor(i, key), colors.len() < max),
                ("−", Hit::DropColor(i, key), colors.len() > min),
            ] {
                if !shown {
                    continue;
                }
                let cell = Rect::new((x, (mid - side / 2.0).round()), (side, side));
                let spec = ButtonSpec::new(ButtonKind::Soft)
                    .label(sign)
                    .hovered(self.hover == Some(hit.clone()));
                ds::button(
                    &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                    cell,
                    spec,
                );
                self.push_list_hit(cell, hit);
                x += side + px(SWATCH_GAP);
            }
        }
    }
}
