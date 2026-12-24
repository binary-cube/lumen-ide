//! The tree painted: the search, the rows (by the shared tree: the one being named a field of
//! its own), the buttons and the footer telling which collection.

use super::*;
use ui_components::ds::space;
use ui_components::ds::{Pen, ScenePen};

/// The room above the rows (logical pixels).
const ROWS_TOP: f32 = 6.0;
use crate::views::parts::PAD;

/// Between the header's buttons (logical pixels); the footer's ground (of the text's color).
const BUTTON_GAP: f32 = 2.0;
const FOOTER_FILL: f32 = 0.022;

impl RequestTree {
    pub fn paint(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint {
            bounds: b, scale, text, scene, palette: p, icons, waker, focused, ..
        } = ctx;
        if self.palette != *p {
            self.palette = p.clone();
        }
        self.work.set_waker(&waker);
        // Seen: read again if the project's files changed (cheap when they didn't).
        self.take_read();
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let base = scene.push_layer(Some(b));
        base.quad(Quad::filled(b, p.sidebar_background));
        let buttons = if self.buttons {
            Button::ALL.len() as f32 * (px(BUTTON) + px(BUTTON_GAP))
        } else {
            0.0
        };
        self.field = Rect::new(
            (b.min_x() + px(PADDING), b.min_y() + px(FIELD_TOP)),
            ((b.size.width - 2.0 * px(PADDING) - buttons).max(0.0), px(FIELD_HEIGHT)),
        );
        let typing = focused && self.typing && self.naming.is_none();
        let placeholder = t("http.search_requests");
        self.filter.paint(
            &mut Pen { layer: base, text, icons, ds: &ds },
            (self.field, typing),
            &placeholder,
        );
        self.buttons_at.clear();
        if self.buttons {
            let size = px(BUTTON);
            let mut x = self.field.max_x() + px(space::XS);
            for button in Button::ALL {
                let r = Rect::new((x, self.field.min_y()), (size, size));
                let spec = ButtonSpec::new(ButtonKind::Ghost)
                    .icon(button.icon())
                    .rest_tone(ds::Tone::Neutral)
                    .hovered(self.hover_button == Some(button));
                ds::button(&mut Pen { layer: base, text, icons, ds: &ds }, r, spec);
                self.buttons_at.push((r, button));
                x = r.max_x() + px(BUTTON_GAP);
            }
        }
        // The shared tree gave the name up by itself (a drag): nothing is named.
        if self.naming.is_some() && !self.tree.0.list().is_editing() {
            self.naming = None;
        }
        let footer = Rect::new((b.min_x(), b.max_y() - px(FOOTER)), (b.size.width, px(FOOTER)));
        self.paint_footer(&mut Pen { layer: base, text, icons, ds: &ds }, footer);
        let top = b.min_y() + px(LIST_TOP);
        self.list = Rect::new((b.min_x(), top), (b.size.width, (footer.min_y() - top).max(0.0)));
        if self.rows.is_empty() && self.naming.is_none() {
            let (title, detail) = if !self.filter.text().trim().is_empty() {
                (t("http.no_match"), None)
            } else if self.within.is_empty() {
                (t("http.no_files"), Some(t("http.no_files_detail")))
            } else {
                (t("http.empty_collection"), Some(t("http.empty_collection_detail")))
            };
            ds::empty_state(
                &mut Pen { layer: base, text, icons, ds: &ds },
                self.list,
                (&title, detail.as_deref()),
            );
            return;
        }
        let rows = Rect::new(
            (self.list.min_x(), self.list.min_y() + px(ROWS_TOP)),
            (self.list.size.width, (self.list.size.height - px(ROWS_TOP)).max(0.0)),
        );
        self.tree.0.list_mut().cursor_mut().follow_focus(focused && !self.typing);
        let source = requests!(self);
        let mut pen = ScenePen { scene, text, icons, ds: &ds };
        self.tree.0.paint(&mut pen, (rows, &source));
    }

    /// The keys' footer: how the rows are walked (or, a name being typed, how it's kept).
    fn paint_footer(&self, pen: &mut Pen<'_, '_>, footer: Rect) {
        let ds = pen.ds;
        let p = ds.palette;
        pen.layer.quad(Quad::filled(footer, ds.fade(p.text.with_alpha(FOOTER_FILL))));
        ds::Divider::across((footer.min_x(), footer.max_x()), footer.min_y())
            .paint((pen.layer, ds));
        let naming = self.naming.is_some();
        let labels: Vec<String> = if naming {
            vec![t("http.keys_keep"), t("http.keys_cancel")]
        } else {
            vec![t("http.keys_navigate"), t("http.keys_fold"), t("http.keys_open")]
        };
        let hints: Vec<ui_kit::KeyHint<'_>> = if naming {
            vec![(&["↵"], &labels[0]), (&["esc"], &labels[1])]
        } else {
            vec![(&["↑", "↓"], &labels[0]), (&["←", "→"], &labels[1]), (&["↵"], &labels[2])]
        };
        let row = Rect::new(
            (footer.min_x() + ds.px(PAD), footer.min_y()),
            ((footer.size.width - ds.px(PAD * 2.0)).max(0.0), footer.size.height),
        );
        ui_kit::paint_key_hints((pen.layer, pen.text), (&hints, row, &p.key_hints(ds.scale)));
    }
}
