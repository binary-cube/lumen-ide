//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

/// The grid's and the bar's top, under the view's (points).
const TOP_INSET: f32 = 6.0;

impl TerminalView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        // Selecting with the mouse held past an edge: the history goes on scrolling.
        self.auto_scroll(kernel::time::now());
        let b = ctx.bounds;
        if b.size.width <= 0.0 || b.size.height <= 0.0 {
            return;
        }
        self.tell_sleep(&ctx.waker, ctx.focused);
        let palette = ctx.palette;
        let s = ctx.scale;
        let px = |v: f32| (v * s).round();
        let config = self.config();
        let colors = self.term_colors(palette, config.colors);
        ctx.scene.push_layer(Some(b)).quad(Quad::filled(b, colors.background));
        self.place_areas(b, s);
        // Cell size from the code font, at the size and line height chosen.
        let size = config.font_size.unwrap_or(palette.code_font_size);
        let font = Font::new(palette.code_font.clone(), px(size));
        let cell_w = ctx.text.shape_line("M", &font).width;
        let cell_h = (px(size) * config.line_height).round();
        self.cell = (cell_w, cell_h);
        self.follow_session(&ctx.waker, &colors);
        let layer = ctx.scene.push_layer(Some(self.grid_area));
        if let Some(why) = &self.failed {
            let message = i18n::tr!("terminal.failed", reason = why.as_str());
            let at = (self.grid_area.min_x(), self.grid_area.min_y());
            paint_line((layer, ctx.text), (&message, &font), (at, cell_h, palette.danger));
            return;
        }
        let size = self.term_size();
        self.snap_to_bottom();
        let resuming = self.resuming && self.settling.is_some();
        // Asleep: its last screen stays, nothing runs until the user wakes it.
        let look = ScreenLook {
            font: &font,
            colors: &colors,
            palette,
            cell: (cell_w, cell_h),
            focused: ctx.focused,
            scale: s,
            blink: config.blink,
            bold_bright: config.bold_bright,
        };
        if self.session.is_none() {
            if self.held {
                self.paint_screen(layer, ctx.text, &look);
                let over = (&mut *ctx.scene, (&mut *ctx.text, ctx.icons));
                self.paint_over_screen(over, (&colors, &font, (palette, s)), (None, Some(false)));
                self.paint_bar(ctx.scene, palette, s);
            }
            return;
        }
        self.sync_session(size, &config);
        // Its first output still coming: not drawn (a loader instead), the reader let run —
        // woken from a sleep, its last screen stays meanwhile (with a band saying so).
        if self.settling.is_some() && !resuming {
            let ds = ui_components::ds::Ctx::new(palette, s);
            self.paint_loading(&mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds });
            return;
        }
        if !resuming {
            self.catch_up();
        }
        // Ended, its tab kept — or woken from a sleep, its last screen shown while it's
        // resumed: said on a band at the grid's foot.
        let notice = self.ended().map(|code| i18n::tr!("settings.terminal_ended", code = code));
        self.paint_screen(layer, ctx.text, &look);
        if notice.is_some() || resuming {
            let over = (&mut *ctx.scene, (&mut *ctx.text, ctx.icons));
            let asleep = resuming.then_some(true);
            self.paint_over_screen(over, (&colors, &font, (palette, s)), (notice, asleep));
        }
        if !resuming && let Some(part) = &mut self.sleep {
            part.forget_card();
        }
        self.paint_bar(ctx.scene, palette, s);
    }

    /// The grid's area in `b` (on whole pixels: the rows, whole pixels tall, never straddle
    /// one, nor overlap) and the bar's lane right of it, its whole height (always kept: the
    /// columns don't change when history appears).
    fn place_areas(&mut self, b: Rect, s: f32) {
        let px = |v: f32| (v * s).round();
        let pad = px(PADDING);
        let lane = px(LANE);
        let top = (b.min_y() + px(TOP_INSET)).round();
        self.grid_area = Rect::new(
            ((b.min_x() + pad).round(), top),
            ((b.size.width - 2.0 * pad - lane).max(0.0), (b.max_y() - pad - top).max(0.0)),
        );
        self.bar_area = Rect::new(
            (b.max_x() - pad / 2.0 - lane, b.min_y() + px(TOP_INSET)),
            (lane, (b.size.height - px(TOP_INSET) - pad / 2.0).max(0.0)),
        );
    }

    /// The session told the screen's `size` (resized: the screen is the program's again, at
    /// a whole line) and the options chosen, when they changed.
    fn sync_session(&mut self, size: TermSize, config: &crate::config::TerminalConfig) {
        let Some(session) = self.session.as_mut() else { return };
        if size != self.size {
            session.resize(size);
            self.size = size;
            // Resized: the screen is the program's again, at a whole line.
            self.smooth.reset();
        }
        let options = TermOptions {
            scrollback: config.scrollback,
            history_clear: config.history_clear,
            cursor: match config.cursor {
                Cursor::Block => CursorShape::Block,
                Cursor::Bar => CursorShape::Beam,
                Cursor::Underline => CursorShape::Underline,
            },
        };
        if self.options != Some(options) {
            session.set_options(options);
            self.options = Some(options);
        }
    }

    /// The program's output caught up with: never waiting for it being parsed (keys and
    /// frames go on) — the screen it had stays, and the next frame tries again; waiting only
    /// once it's been behind for a while, so the screen is never further behind than that.
    fn catch_up(&mut self) {
        let Some(session) = self.session.as_mut() else { return };
        self.grid.want_above = self.smooth.partial();
        let behind = self.stale_since.is_some_and(|t| kernel::time::since(t) >= MAX_BEHIND);
        if self.pending_scroll != 0 {
            if behind {
                session.scroll(self.pending_scroll);
                self.pending_scroll = 0;
            } else if session.try_scroll(self.pending_scroll) {
                self.pending_scroll = 0;
            }
        }
        let taken = if behind {
            session.snapshot(&mut self.grid);
            self.snapshot_waited();
            true
        } else {
            self.try_snapshot()
        };
        if taken {
            self.stale_since = None;
        } else {
            self.stale_since.get_or_insert_with(std::time::Instant::now);
        }
    }

    /// A part of a line at the bottom (where the output is followed) once the gesture is
    /// over: gone — the screen exactly at its bottom, its first row whole at the top.
    fn snap_to_bottom(&mut self) {
        let gesture_over = self.last_wheel.is_none_or(|at| kernel::time::since(at) >= SNAP_AFTER);
        if self.grid.display_offset == 0 && gesture_over {
            self.smooth.reset();
        }
    }

    /// The sleeping told what wakes its window (for orders from elsewhere) and, with the
    /// keyboard, what "Put Tab to Sleep" acts on (drawn without it, no longer).
    fn tell_sleep(&self, waker: &Option<std::sync::Arc<dyn Fn() + Send + Sync>>, focused: bool) {
        if let Some(part) = &self.sleep {
            if let Some(waker) = waker {
                part.give_waker(waker);
            }
            part.focus(focused);
        }
    }

    /// The session started (or followed), the files its links name looked at, its start
    /// (or failure) said at once, the programs asking its colors (a light or a dark
    /// background) answered `colors`.
    fn follow_session(
        &mut self,
        waker: &Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
        colors: &TermColors,
    ) {
        self.start(waker.clone());
        self.link_files.0.set_wake(waker);
        self.poll_link_files();
        self.announce();
        let answered = colors.palette();
        if let Some(session) = &self.session
            && self.answered != Some(answered)
        {
            session.set_palette(answered);
            self.answered = Some(answered);
        }
    }

    /// What's said over the screen, in a layer of its own (a layer draws its quads before its
    /// glyphs: in the grid's, the text would show through): a band at its foot (`notice`:
    /// ended, its tab kept), the scrim and the asleep card (`asleep`: `Some(waking)`).
    fn paint_over_screen(
        &mut self,
        (scene, (text, icons)): (&mut render_api::Scene, (&mut TextSystem, &icons::Icons)),
        (colors, font, (palette, s)): (&TermColors, &Font, (&Palette, f32)),
        (notice, asleep): (Option<String>, Option<bool>),
    ) {
        let over = scene.push_layer(Some(self.grid_area));
        if let Some(notice) = notice {
            let band = Band { text: &notice, font, background: colors.background };
            self.paint_band(over, text, (band, palette.text_muted));
        }
        if let Some(waking) = asleep {
            self.paint_scrim(over, colors);
            self.paint_asleep(over, (text, icons), ((palette, s), waking));
        }
    }

    /// Its first output still coming: a loader in the grid's middle.
    fn paint_loading(&self, pen: &mut Pen<'_, '_>) {
        let label = i18n::t("terminal.loading");
        let loader = ui_components::ds::Loader::with_text(&label);
        let width = loader.width(pen.text, pen.ds);
        let x = self.grid_area.min_x() + (self.grid_area.size.width - width) / 2.0;
        let mid = self.grid_area.min_y() + self.grid_area.size.height / 2.0;
        ui_components::ds::loader(pen, (x, mid), &loader);
    }
}

/// A line of `text` in `font` on a row `cell_h` tall from `at`, in `color` (why the program
/// didn't start).
fn paint_line(
    (layer, text): (&mut render_api::Layer, &mut TextSystem),
    (line, font): (&str, &Font),
    ((x, y), cell_h, color): ((f32, f32), f32, Rgba),
) {
    let shaped = text.shape_line(line, font);
    let metrics = text.metrics(font);
    draw_text(layer, (&shaped, (x, centered_baseline(y, cell_h, &metrics)), color));
}
