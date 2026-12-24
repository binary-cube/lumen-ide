//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

use crate::views::parts::PAD;

/// The "open in a browser" button's place from the bar's end (logical pixels).
const BROWSER_RIGHT: f32 = 10.0;

impl PreviewView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, waker, .. } = ctx;
        self.writing.set_waker(&waker);
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background));
        let bar = diagram::toolbar((layer, &ds), b, BAR);
        let label = t("http.open_in_browser");
        let w = ds::toolbar_button_width(text, &ds, &label);
        let h = px(ds::TOOLBAR_BUTTON_H);
        self.browser = Rect::new(
            (bar.max_x() - w - px(BROWSER_RIGHT), bar.min_y() + (bar.size.height - h) / 2.0),
            (w, h),
        );
        let url = self.data.as_ref().map_or("", |d| d.url.as_str());
        let room = (self.browser.min_x() - bar.min_x() - px(PAD * 2.0)).max(0.0);
        let font = ds.ui_font(type_scale::BODY);
        let shown = ds::ellipsize(text, (url, &font), room);
        let shaped = text.shape_line(&shown, &font);
        ui_kit::draw_text(
            layer,
            (
                &shaped,
                (bar.min_x() + px(PAD), ds::optical_baseline(bar.min_y(), bar.size.height, &font)),
                p.text_muted,
            ),
        );
        let button =
            ToolbarButton { label: &label, icon: "globe", accent: false, hovered: self.hover };
        ds::toolbar_button(&mut Pen { layer, text, icons, ds: &ds }, self.browser, button);
        self.area =
            Rect::new((b.min_x(), bar.max_y()), (b.size.width, (b.max_y() - bar.max_y()).max(0.0)));
        // Seen only while the page isn't over it.
        ds::empty_state(
            &mut Pen { layer, text, icons, ds: &ds },
            self.area,
            (&t("http.preview_title"), Some(&t("http.preview_detail"))),
        );
    }
}
