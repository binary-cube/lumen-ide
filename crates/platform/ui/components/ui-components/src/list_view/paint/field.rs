//! The field naming a row drawn in its label's place, a new row's with its icon, and why a
//! name is refused, in a tip under it.

use super::*;
use crate::ds::type_scale;

/// How much of the danger color tints the field of a name refused.
const REFUSED_TINT: f32 = 0.1;

impl<K: Clone + Eq + Hash> ListView<K> {
    /// The field being edited, in a label's place: from `x`, `room` wide, over the row at
    /// `top`, `row_h` high (the shared field's look), in the label's `font`.
    pub(super) fn paint_field(
        &mut self,
        pen: &mut Pen<'_, '_>,
        ((x, room), (top, row_h)): ((f32, f32), (f32, f32)),
        font: text_layout::Font,
    ) {
        let ctx = pen.ds;
        let at = Rect::new(
            (x - ctx.px(FIELD_INSET_X), top + ctx.px(FIELD_INSET_Y)),
            (room + ctx.px(FIELD_INSET_X), row_h - 2.0 * ctx.px(FIELD_INSET_Y)),
        );
        self.editing_at = Some(at);
        if let Some(field) = &self.field {
            let style = ds::field_style(ctx, font, self.edit_error.is_some());
            let background = match self.edit_error {
                Some(_) => style.background.mix(ctx.palette.alarm(), REFUSED_TINT),
                None => style.background,
            };
            let style = ui_kit::TextInputStyle { background, ..style };
            // Fitted to a row: smaller corners, less room before its text.
            let style = match self.look.snug_field {
                true => ui_kit::TextInputStyle {
                    radius: ctx.px(SNUG_RADIUS),
                    padding: ctx.px(SNUG_PADDING),
                    ..style
                },
                false => style,
            };
            let hint = self.new_item().map_or("", |item| item.hint.as_str());
            field.paint((pen.layer, pen.text), (at, true), (hint, &style));
        }
    }

    /// The new row being named, at `top` and `depth`: its icon, its field.
    pub(super) fn paint_new(
        &mut self,
        pen: &mut Pen<'_, '_>,
        layout: &EntryLayout,
        (top, depth): (f32, usize),
    ) {
        let Some(item) = self.new_item() else { return };
        let (icon, folder) = (item.icon, item.folder.then_some(false));
        let bounds = self.bounds;
        let x = layout.x(bounds.min_x(), depth);
        let icon = draw_icon(pen, (layout, (x, top)), ((icon, false), folder));
        let label_x = self.label_start(layout, (x, icon));
        let room = (bounds.max_x() - pen.ds.px(RIGHT_PAD) - label_x).max(0.0);
        let font = pen.ds.ui_font(type_scale::BODY);
        self.paint_field(pen, ((label_x, room), (top, self.row_h())), font);
    }

    /// Why the name typed is refused, in a tip under its field (above it at the bottom), over
    /// the rows: shown while it's so, wherever the mouse is.
    pub(super) fn paint_refusal(&self, pen: &mut ScenePen<'_, '_>) {
        let (Some(why), Some(field)) = (self.edit_error.as_deref(), self.editing_at) else {
            return;
        };
        // Scrolled out of view: nothing to point at.
        if why.is_empty() || field.intersect(&self.scrolled).is_none() {
            return;
        }
        let (icons, ds) = (pen.icons, pen.ds);
        let layer = pen.scene.push_layer(None);
        let spec = ds::TooltipSpec {
            anchor: field,
            label: why,
            shortcut: None,
            bounds: self.bounds,
            pointer: None,
        };
        ds::tooltip(&mut Pen { layer, text: pen.text, icons, ds }, &spec);
    }
}
