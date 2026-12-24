//! What the view shows before draw.io is there: the install offered and followed, its buttons, the theme followed once the page is ready.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The offer to install draw.io's page (logical pixels): its width at most and the room it
/// leaves on both sides together, its icon and the room after it, below its title, a line of
/// its text, its note's line and the room the note takes, the download's bar, a button's
/// height and its room around the label.
const CARD_W: f32 = 440.0;
const CARD_MARGINS: f32 = 32.0;
const ICON: f32 = 20.0;
const ICON_GAP: f32 = 10.0;
const TITLE_GAP: f32 = 14.0;
const LINE_H: f32 = 20.0;
const NOTE_H: f32 = 18.0;
const NOTE_ROOM: f32 = 30.0;
const BAR_H: f32 = 4.0;
const BUTTON_H: f32 = 28.0;
const BUTTON_TEXT_ROOM: f32 = 32.0;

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
        let h = px(BUTTON_H);
        let button_font = ds::button_font(&ds);
        for button in self.button_list() {
            let label = Self::label(button);
            let w = (text.shape_line(&label, &button_font).width + px(BUTTON_TEXT_ROOM)).round();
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
        let width = px(CARD_W).min(b.size.width - px(CARD_MARGINS)).max(0.0);
        let x = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = (b.min_y() + b.size.height * 0.32).round();
        let title_font = ds.ui_font(type_scale::HEADING_LG).with_weight(600);
        let font = ds.ui_font(type_scale::FIELD);
        let small = ds.ui_font(type_scale::LABEL);
        let text = &mut *ctx.text;
        // Its icon and title.
        let s = px(ICON);
        if let Some(id) = ctx.icons.id("file-pen") {
            draw_icon((layer, ctx.icons), (id, Rect::new((x, y), (s, s)), p.accent));
        }
        let title = ds::ellipsize(text, (&t("diagram_web.offer_title"), &title_font), width - s);
        let line = text.shape_line(&title, &title_font);
        draw_text(
            layer,
            (&line, (x + s + px(ICON_GAP), ds::optical_baseline(y, s, &title_font)), p.text),
        );
        y += s + px(TITLE_GAP);
        // What it says, on as many lines as it needs (at most four).
        let said = self.offer_text();
        let color = if matches!(self.status, Status::Failed { .. }) { p.warning } else { p.text };
        for part in wrap(&said, 4, |l| text.shape_line(l, &font).width <= width) {
            let shown = ds::ellipsize(text, (&part, &font), width);
            let line = text.shape_line(&shown, &font);
            draw_text(layer, (&line, (x, ds::optical_baseline(y, px(LINE_H), &font)), color));
            y += px(LINE_H);
        }
        // The attribution, muted.
        y += px(space::XS);
        let credit = ds::ellipsize(text, (&t("diagram_web.attribution"), &small), width);
        let line = text.shape_line(&credit, &small);
        draw_text(layer, (&line, (x, ds::optical_baseline(y, px(NOTE_H), &small)), p.text_muted));
        y += px(NOTE_ROOM);
        // The progress.
        if let Status::Downloading { received, total } = self.status {
            let fraction = (total > 0).then(|| received as f32 / total as f32);
            ds::ProgressBar::from(fraction).paint_bar(
                layer,
                &ds,
                Rect::new((x, y), (width, px(BAR_H))),
            );
            y += px(space::LG);
        } else if matches!(self.status, Status::Unpacking | Status::Looking) {
            ds::ProgressBar::unknown().paint_bar(layer, &ds, Rect::new((x, y), (width, px(BAR_H))));
            y += px(space::LG);
        }
        self.paint_offer_buttons(ctx, (x, y));
    }
}
