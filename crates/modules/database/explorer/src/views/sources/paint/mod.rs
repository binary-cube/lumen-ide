//! Drawing the data sources' modal: the sources on the left (filtered, by list: the
//! project's, then every project's), the selected one's name, comment and tabs on the
//! right, the footer's test and buttons (or the question before changes are let go), and
//! the open list over all.

use database::{FieldKind, FieldSpec, FieldTab, Scope, SourceColor};
use i18n::{t, tr};
use kernel::Rect;
use text_layout::Font;
use ui_components::ViewerPaint;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Check, Ctx, button_size, radius};
use ui_kit::{TextInputStyle, draw_text};

use super::{Choice, Hit, SourcesView, Tool, field_error_text, url_error_text};
use crate::sources::form::{Field, Tab, policy_key};

mod general;
mod list;
mod parts;
mod tabs;

use ui_components::ds::Pen;

const PAD: f32 = 24.0;
const LIST_W: f32 = 268.0;
const FIELD_H: f32 = 34.0;
/// A labeled field: its label, the field, the gap after it.
const GROUP_H: f32 = 68.0;
const TOOLBAR_H: f32 = 40.0;
/// A list's chosen row: its accent's alpha.
const ROW_CHOSEN: f32 = 0.14;

/// A row of the list (a source, a folder, a choice): the chosen one in the accent, the one
/// under the mouse in the hover's background.
fn list_row(selected: bool, hovered: bool) -> ds::RowHighlight {
    ds::RowHighlight::new(selected, hovered)
        .selected_alpha(ROW_CHOSEN)
        .hover(ds::HoverFill::Background)
        .radius(radius::SM)
}

/// A named color's round swatch's side (logical pixels).
const SWATCH: f32 = 20.0;

impl SourcesView {
    fn style(ds: &Ctx<'_>, enabled: bool) -> TextInputStyle {
        let p = ds.palette;
        TextInputStyle {
            font: ds.ui_font(type_scale::FIELD),
            background: if enabled { p.input_background } else { p.text.with_alpha(0.03) },
            border: p.input_border,
            border_focused: p.accent,
            text: if enabled { p.text } else { p.text_muted },
            placeholder: p.text_muted,
            selection: p.selection,
            caret: p.caret,
            radius: ds.px(radius::MD),
            border_width: ds.line(),
            padding: ds.px(10.0),
            caret_width: ds.px(1.5).max(1.0),
            lead: 0.0,
            trail: 0.0,
        }
    }

    pub(super) fn paint_modal(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.anchors.clear();
        self.bounds = b;
        // The footer (its buttons, the test's outcome) is the window's.
        let body = b;
        if self.editor.is_none() {
            let layer = scene.push_layer(Some(b));
            let font = ds.ui_font(type_scale::BODY);
            let shaped = text.shape_line(&t("datasources.loading"), &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (
                        b.min_x() + (b.size.width - shaped.width) / 2.0,
                        ds::optical_baseline(b.min_y(), b.size.height, &font),
                    ),
                    p.text_muted,
                ),
            );
            return;
        }
        // The list, on the left.
        let left = Rect::new(
            (b.min_x() + px(PAD), body.min_y() + px(space::LG)),
            (px(LIST_W), body.size.height - px(space::LG)),
        );
        let list = {
            let layer = scene.push_layer(Some(b));
            let mut pen = Pen { layer, text, icons, ds: &ds };
            self.paint_list(&mut pen, left)
        };
        self.paint_rows(&mut ScenePen { scene, text, icons, ds: &ds }, list);
        {
            let layer = scene.push_layer(Some(b));
            let x = left.max_x() + px(PAD) - px(1.0);
            ds::Divider::down(x, (body.min_y(), body.max_y())).paint((layer, &ds));
        }
        // The selected source, on the right.
        let x0 = left.max_x() + px(2.0 * PAD);
        let width = b.max_x() - px(PAD) - x0;
        let right = Rect::new(
            (x0, body.min_y() + px(space::LG)),
            (width, body.size.height - px(space::LG)),
        );
        if self.editor.as_ref().is_some_and(|e| e.current().is_some()) {
            self.paint_source((scene, text, icons, &ds), (b, right, (x0, width)));
        } else if self.editor.as_ref().is_some_and(|e| e.current_folder().is_some()) {
            let layer = scene.push_layer(Some(b));
            let mut pen = Pen { layer, text, icons, ds: &ds };
            self.paint_folder(&mut pen, (x0, right.min_y()), width);
        } else {
            let layer = scene.push_layer(Some(b));
            let font = ds.ui_font(type_scale::FIELD);
            let shaped = text.shape_line(&t("datasources.none_selected"), &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (
                        x0 + (width - shaped.width) / 2.0,
                        ds::optical_baseline(right.min_y(), right.size.height, &font),
                    ),
                    p.text_muted,
                ),
            );
        }
        // The open list (the shared picker), over all.
        if let Some(anchor) = self.popup.as_ref().and_then(|c| self.anchors.get(c)).copied() {
            let search = t("datasources.find_option");
            self.picker.paint(&mut ScenePen { scene, text, icons, ds: &ds }, (anchor, b), &search);
        }
    }

    /// The source chosen: its header, then its tab's form, scrolled within its area (its
    /// hits kept inside it), its scrollbar.
    fn paint_source(
        &mut self,
        (scene, text, icons, ds): (
            &mut render_api::Scene,
            &mut text_layout::TextSystem,
            &icons::Icons,
            &Ctx<'_>,
        ),
        (b, right, (x0, width)): (Rect, Rect, (f32, f32)),
    ) {
        let px = |v: f32| ds.px(v);
        let header_h = px(GROUP_H + 46.0);
        {
            let layer = scene.push_layer(Some(b));
            let mut pen = Pen { layer, text, icons, ds };
            self.paint_header(&mut pen, Rect::new((x0, right.min_y()), (width, header_h)));
        }
        let area = Rect::new(
            (b.min_x(), right.min_y() + header_h),
            (b.size.width, right.max_y() - right.min_y() - header_h),
        );
        let form = Rect::new(
            (x0 - px(space::XS), area.min_y()),
            (width + px(space::SM), area.size.height),
        );
        self.form_area = form;
        let before = self.hits.len();
        let layer = scene.push_layer(Some(form));
        let mut pen = Pen { layer, text, icons, ds };
        let mut y = form.min_y() + px(space::XS) - self.form_scroll.round();
        self.paint_tab(&mut pen, (x0, width), &mut y);
        let used = y + self.form_scroll.round() - form.min_y();
        self.form_max = (used - form.size.height).max(0.0);
        self.form_scroll = self.form_scroll.min(self.form_max);
        for (r, _) in &mut self.hits[before..] {
            *r = r.intersect(&form).unwrap_or_default();
        }
        let content = self.form_max + form.size.height;
        let offset = self.form_scroll.round();
        self.form_bar.paint(
            scene,
            (ds.palette, ds.scale),
            (
                Rect::new(
                    (form.min_x(), form.min_y()),
                    (form.size.width + px(PAD) - px(6.0), form.size.height),
                ),
                content,
                offset,
            ),
        );
    }
}
