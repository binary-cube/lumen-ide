//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::ScenePen;
use ui_components::ds::space;

impl ConnectView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        self.browsing.set_waker(&ctx.waker);
        if ctx.waker.is_some() {
            self.waker.clone_from(&ctx.waker);
            self.wizard.set_waker(&ctx.waker);
            self.wake.set(ctx.waker.as_ref());
        }
        self.hits.clear();
        self.account_fields.clear();
        self.scale = ctx.scale;
        self.has_keys = ctx.focused;
        self.list_place.rows = Rect::default();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        // In the app's modal frame (its title, `esc`, the keys): the steps, the step, the
        // buttons.
        let layer = ctx.scene.push_layer(Some(b));
        let width = (b.size.width - px(56.0)).max(0.0);
        let x0 = b.min_x() + px(28.0);
        let mut y = b.min_y() + px(18.0);
        self.paint_steps(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            (b, x0, width, y),
        );
        y += px(20.0);
        y += px(36.0);
        let footer_h = px(60.0);
        let body = Rect::new((b.min_x(), y), (b.size.width, (b.max_y() - footer_h - y).max(0.0)));
        self.paint_step(&mut ctx, (body, Column { x0, width }));
        // The step's list, in the part of the body it shows in.
        self.paint_list(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            body,
        );
        // More above / below: faded edges with a chevron.
        let hints = ctx.scene.push_layer(Some(body));
        ds::scroll_hints(
            (hints, ctx.icons, &ds),
            ds::ScrollHintsSpec {
                area: body,
                axis: ds::Axis::Vertical,
                before: self.scroll > 0.5,
                after: self.scroll < self.max_scroll - 0.5,
                background: p.popup_background,
                chip: true,
            },
        );
        let content = self.max_scroll + body.size.height;
        self.bar.paint(ctx.scene, (p, ctx.scale), (body, content, self.scroll.round()));
        let completing = match self.step() {
            Step::Folder => self.focused() == Field::Path,
            Step::Contents => self.focused() == Field::Local,
            Step::Connection => false,
        };
        if completing && !self.on_list {
            self.paint_suggestions(&mut ScenePen {
                scene: ctx.scene,
                text: ctx.text,
                icons: ctx.icons,
                ds: &ds,
            });
        }
        // The open list, over everything (its field still in the step: else it closes).
        self.paint_accounts(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            b,
        );
        self.paint_footer(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            Column { x0, width },
            Rect::new((b.min_x(), b.max_y() - footer_h), (b.size.width, footer_h)),
        );
    }

    /// The steps: done ones checked, the current one ringed, joined by lines (the editing
    /// wizard's last step: its options), a line under them.
    fn paint_steps(&self, pen: &mut Pen<'_, '_>, (b, x0, width, y): (Rect, f32, f32, f32)) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let steps = [
            (Step::Connection, "remote.step_connection"),
            (Step::Folder, "remote.step_folder"),
            (
                Step::Contents,
                if self.editing() { "remote.step_options" } else { "remote.step_contents" },
            ),
        ];
        let current = steps.iter().position(|(s, _)| *s == self.step()).unwrap_or(0);
        let labels: Vec<String> = steps.iter().map(|(_, key)| t(key)).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        ds::stepper(
            &mut pen.lend(),
            ds::StepperSpec { x: x0, width, mid: y + px(space::MD), labels: &labels, current },
        );
        ds::Divider::across((b.min_x(), b.max_x()), y + px(38.0))
            .card()
            .paint((&mut *pen.layer, ds));
    }

    /// The step's own part in `body` (scrolled by whole pixels: a fractional scroll would move
    /// text and boxes out of step by a pixel), measured for the wheel; its hits keep only their
    /// visible part (one scrolled under the steps or the footer must not take their clicks).
    fn paint_step(&mut self, ctx: &mut ViewerPaint<'_>, (body, column): (Rect, Column)) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let px = |v: f32| ds.px(v);
        let y = body.min_y();
        let body_hits = self.hits.len();
        {
            let clip = ctx.scene.push_layer(Some(body));
            // Whole pixels: a fractional scroll (trackpad momentum) would move text and
            // boxes out of step by a pixel (jitter).
            let mut yy = y - self.scroll.round();
            let pen = Pen { layer: clip, text: ctx.text, icons: ctx.icons, ds: &ds };
            match self.step() {
                Step::Connection => self.paint_connection(pen, column, &mut yy),
                Step::Folder => self.paint_folder(pen, column, &mut yy),
                Step::Contents => self.paint_contents(pen, column, &mut yy),
            }
            // Measured here (it doesn't depend on the scroll): the wheel never goes past it,
            // so no frame is drawn past the end and then snapped back.
            self.max_scroll =
                (yy + self.scroll.round() - y + px(space::LG) - body.size.height).max(0.0);
            self.scroll = self.scroll.min(self.max_scroll);
        }
        // The step's hits keep only their visible part: one scrolled under the steps or the
        // footer must not take their clicks (hidden ones: empty, never hit).
        for (r, _) in &mut self.hits[body_hits..] {
            *r = r.intersect(&body).unwrap_or_default();
        }
    }

    /// The accounts' list open under its field (closed once its field isn't shown).
    fn paint_accounts(&mut self, pen: &mut ScenePen<'_, '_>, b: Rect) {
        let anchor = self
            .picking
            .and_then(|a| self.account_fields.iter().find(|(f, _)| *f == a))
            .map(|(_, r)| *r);
        match anchor {
            Some(anchor) => {
                let search = t("remote.props_find_account");
                self.picker.paint(pen, (anchor, b), &search);
            }
            None if self.picker.is_open() => {
                self.picker.close();
                self.picking = None;
            }
            None => {}
        }
    }
}
