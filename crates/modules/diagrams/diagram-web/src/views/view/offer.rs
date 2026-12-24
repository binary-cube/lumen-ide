//! What the view shows before draw.io is there: the install offered and followed, its buttons, the theme followed once the page is ready.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

impl DiagramWebView {
    /// The palette's colors followed: the configuration made once per palette; a change
    /// while the tab is open makes the page anew (now, or after the write under way).
    pub(super) fn follow_theme(&mut self, palette: &Palette) {
        let key = theme_key(palette);
        if self.theme.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let first = self.theme.is_none();
        let made = Theme::from_palette(palette);
        let config = theme::config(&made);
        self.change(move |session| {
            session.set_config(config);
            Vec::new()
        });
        self.theme = Some((key, made));
        if first {
            if let Some((_, theme)) = &self.theme {
                self.entry = Arc::from(page::entry(&i18n::locale(), theme.look()));
            }
        } else if self.session().dirty() {
            // What the page holds and hasn't saved isn't lost to new colors: made anew after
            // its next save (it saves each change at once).
            self.reload_after_save = true;
        } else {
            self.new_page();
        }
    }

    /// The install looked at again when it changed: our page written into it once it's
    /// there. `true` if what's shown changed.
    pub(super) fn follow_install(&mut self) -> bool {
        let now = install::generation();
        if self.seen == Some(now) {
            return false;
        }
        self.seen = Some(now);
        let status = install::status();
        let changed = status != self.status;
        self.status = status;
        if let Status::Installed(dir) = &self.status {
            let dir = Arc::clone(dir);
            self.tell(DocMessage::WritePage(dir));
        }
        changed
    }

    /// The offer's text, by where the install stands.
    pub(super) fn offer_text(&self) -> String {
        let version = package::VERSION;
        match &self.status {
            Status::Looking => t("diagram_web.looking"),
            Status::Missing => tr!(
                "diagram_web.offer",
                version = version,
                size = i18n::bytes(package::DOWNLOAD_SIZE),
                disk = i18n::bytes(package::INSTALLED_SIZE)
            ),
            Status::Downloading { received, total } => tr!(
                "diagram_web.downloading",
                version = version,
                received = i18n::bytes(*received),
                total = i18n::bytes(*total)
            ),
            Status::Unpacking => t("diagram_web.unpacking"),
            Status::Failed { offline: true, .. } => t("diagram_web.offline"),
            Status::Failed { reason, .. } => tr!("diagram_web.failed", reason = reason.as_str()),
            Status::Installed(_) => t("diagram_web.opening"),
        }
    }

    pub(super) fn button_list(&self) -> Vec<Button> {
        match self.status {
            Status::Missing => vec![Button::Download],
            Status::Downloading { .. } => vec![Button::Stop],
            Status::Failed { .. } => vec![Button::Retry],
            _ => Vec::new(),
        }
    }

    pub(super) fn label(button: Button) -> String {
        t(match button {
            Button::Download => "diagram_web.download",
            Button::Stop => "diagram_web.stop",
            Button::Retry => "diagram_web.retry",
        })
    }

    pub(super) fn button_at(&self, p: Point) -> Option<Button> {
        self.buttons.iter().find(|(r, _)| r.contains(p)).map(|(_, b)| *b)
    }

    /// The page is shown (installed, our page written, a file to show).
    pub(super) fn page_ready(&self) -> bool {
        self.path().is_some()
            && self.doc.model().page_dir.is_some()
            && matches!(self.status, Status::Installed(_))
            && !self.entry.is_empty()
    }

    /// The offer's buttons in a row from `(x, y)`: Stop the secondary one, the others primary.
    fn paint_offer_buttons(&mut self, ctx: &mut ViewerPaint<'_>, (x, y): (f32, f32)) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(ctx.bounds));
        let text = &mut *ctx.text;
        let mut buttons = Vec::new();
        let mut left = x;
        let h = px(28.0);
        let button_font = ds::button_font(&ds);
        for button in self.button_list() {
            let label = Self::label(button);
            let w = (text.shape_line(&label, &button_font).width + px(32.0)).round();
            let r = Rect::new((left, y), (w, h));
            let hovered = self.hovered == Some(button);
            if button == Button::Stop {
                ds::secondary_button(
                    &mut Pen { layer, text, icons: ctx.icons, ds: &ds },
                    (r, &label),
                    (true, hovered),
                );
            } else {
                ds::primary_button(
                    &mut Pen { layer, text, icons: ctx.icons, ds: &ds },
                    (r, &label),
                    (true, hovered),
                );
            }
            buttons.push((r, button));
            left = r.max_x() + px(space::SM);
        }
        self.buttons = buttons;
    }

    /// The offer, in the middle of the tab.
    pub(super) fn paint_offer(&mut self, ctx: &mut ViewerPaint<'_>) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let b = ctx.bounds;
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background));
        let width = px(440.0).min(b.size.width - px(32.0)).max(0.0);
        let x = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = (b.min_y() + b.size.height * 0.32).round();
        let title_font = ds.ui_font(type_scale::HEADING_LG).with_weight(600);
        let font = ds.ui_font(type_scale::FIELD);
        let small = ds.ui_font(type_scale::LABEL);
        let text = &mut *ctx.text;
        // Its icon and title.
        let s = px(20.0);
        if let Some(id) = ctx.icons.id("file-pen") {
            draw_icon((layer, ctx.icons), (id, Rect::new((x, y), (s, s)), p.accent));
        }
        let title = ds::ellipsize(text, (&t("diagram_web.offer_title"), &title_font), width - s);
        let line = text.shape_line(&title, &title_font);
        draw_text(
            layer,
            (&line, (x + s + px(10.0), ds::optical_baseline(y, s, &title_font)), p.text),
        );
        y += s + px(14.0);
        // What it says, on as many lines as it needs (at most four).
        let said = self.offer_text();
        let color = if matches!(self.status, Status::Failed { .. }) { p.warning } else { p.text };
        for part in wrap(&said, 4, |l| text.shape_line(l, &font).width <= width) {
            let shown = ds::ellipsize(text, (&part, &font), width);
            let line = text.shape_line(&shown, &font);
            draw_text(layer, (&line, (x, ds::optical_baseline(y, px(20.0), &font)), color));
            y += px(20.0);
        }
        // The attribution, muted.
        y += px(4.0);
        let credit = ds::ellipsize(text, (&t("diagram_web.attribution"), &small), width);
        let line = text.shape_line(&credit, &small);
        draw_text(layer, (&line, (x, ds::optical_baseline(y, px(18.0), &small)), p.text_muted));
        y += px(30.0);
        // The progress.
        if let Status::Downloading { received, total } = self.status {
            let fraction = (total > 0).then(|| received as f32 / total as f32);
            ds::ProgressBar::from(fraction).paint_bar(
                layer,
                &ds,
                Rect::new((x, y), (width, px(4.0))),
            );
            y += px(16.0);
        } else if matches!(self.status, Status::Unpacking | Status::Looking) {
            ds::ProgressBar::unknown().paint_bar(layer, &ds, Rect::new((x, y), (width, px(4.0))));
            y += px(16.0);
        }
        self.paint_offer_buttons(ctx, (x, y));
    }
}
