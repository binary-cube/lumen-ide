//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

impl DiagramWebView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        self.look_at_file();
        if let Some(waker) = &ctx.waker
            && !self.wake.is_set()
        {
            self.wake.set(Some(waker));
            install::follow(waker);
        }
        // What wakes its window, for the sleeping's orders (taken at once, not at an unrelated
        // poll); with the keyboard, what "Put Tab to Sleep" acts on.
        if let Some(part) = self.sleep.as_ref().map(ui_components::sleep::PageSleep::part) {
            if let Some(waker) = &ctx.waker {
                part.give_waker(waker);
            }
            part.focus(ctx.focused);
        }
        self.follow_theme(ctx.palette);
        self.follow_install();
        self.take_doc();
        // Asleep or coming back: its picture and its card in its page's place.
        if self.paint_asleep(&mut ctx) {
            self.area = ctx.bounds;
            self.buttons.clear();
            return;
        }
        if self.page_ready() {
            self.area = ctx.bounds;
            self.buttons.clear();
            // Seen only while the page isn't over it: the loader while it opens, why it
            // never will; once drawn, only the background (what opens over a page later
            // uncovers no loader stopped mid-turn).
            let ds = Ctx::new(ctx.palette, ctx.scale);
            let layer = ctx.scene.push_layer(Some(ctx.bounds));
            layer.quad(Quad::filled(ctx.bounds, ctx.palette.editor_background));
            match self.page {
                PageState::Opening => ds::loading_state(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    ctx.bounds,
                    (&t("diagram_web.opening"), Some(&t("diagram_web.attribution"))),
                ),
                PageState::Failed => ds::empty_state(
                    &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                    ctx.bounds,
                    (&t("diagram_web.no_engine"), Some(&t("diagram_web.no_engine_detail"))),
                ),
                PageState::Shown => {}
            }
        } else {
            self.area = Rect::default();
            self.paint_offer(&mut ctx);
        }
    }
}
