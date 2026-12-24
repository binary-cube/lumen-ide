//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

impl ConsentView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette, icons, .. } = ctx;
        let ds = Ctx::new(palette, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let foot_h = px(ds::MODAL_FOOTER_H);
        let foot = Rect::new((b.min_x(), b.max_y() - foot_h), (b.size.width, foot_h));
        let inner = Rect::new(
            (b.min_x() + px(PAD), b.min_y() + px(PAD) * 0.6),
            (
                b.size.width - 2.0 * px(PAD),
                (foot.min_y() - b.min_y() - px(PAD) - px(ROW_H) - px(space::LG)).max(0.0),
            ),
        );
        self.text.paint(&mut ScenePen { scene, text, icons, ds: &ds }, inner);
        // The length: its label, its field.
        let row = Rect::new(
            (inner.min_x(), inner.max_y() + px(space::SM)),
            (inner.size.width, px(ROW_H)),
        );
        let layer = scene.push_layer(Some(b));
        let font = ds.ui_font(type_scale::BODY);
        let label = text.shape_line(&t("profiler.length"), &font);
        ui_kit::draw_text(
            layer,
            (
                &label,
                (row.min_x(), ds::optical_baseline(row.min_y(), row.size.height, &font)),
                palette.text,
            ),
        );
        self.field =
            Rect::new((row.max_x() - px(FIELD_W), row.min_y()), (px(FIELD_W), row.size.height));
        let value = Self::length_label(self.length);
        let spec = ds::DropdownSpec {
            value: &value,
            open: self.picker.is_open(),
            hovered: self.hover == Some(Hit::Length),
            enabled: true,
            note: None,
            placeholder: None,
        };
        ds::dropdown(&mut Pen { layer, text, icons, ds: &ds }, self.field, spec);
        self.hits.push((self.field, Hit::Length));
        // The footer: the keys on the left, the buttons on the right.
        let layer = ds::modal_footer_bar(scene, &ds, foot);
        let mid = foot.min_y() + foot.size.height / 2.0;
        let start_label = t("profiler.start");
        let cancel_label = t("profiler.cancel");
        let buttons = [
            ds::FooterButton {
                label: &start_label,
                main: true,
                enabled: true,
                hovered: self.hover == Some(Hit::Start),
                ..ds::FooterButton::default()
            },
            ds::FooterButton {
                label: &cancel_label,
                enabled: true,
                hovered: self.hover == Some(Hit::Cancel),
                ..ds::FooterButton::default()
            },
        ];
        let right = foot.max_x() - px(PAD);
        let (areas, left) =
            ds::footer_buttons(&mut Pen { layer, text, icons, ds: &ds }, (right, mid), &buttons);
        self.hits.extend(areas.into_iter().zip([Hit::Start, Hit::Cancel]));
        let hints = self.key_hints();
        let hints: Vec<ui_kit::KeyHint<'_>> =
            hints.iter().map(|(k, w)| (k.as_slice(), w.as_str())).collect();
        let keys = Rect::new(
            (foot.min_x() + px(PAD), foot.min_y()),
            ((left - foot.min_x() - px(PAD)).max(0.0), foot.size.height),
        );
        ui_kit::paint_key_hints((layer, text), (&hints, keys, &palette.key_hints(scale)));
        // The length's list, over everything.
        if self.picker.is_open() {
            self.picker.paint(&mut ScenePen { scene, text, icons, ds: &ds }, (self.field, b), "");
        }
    }
}
