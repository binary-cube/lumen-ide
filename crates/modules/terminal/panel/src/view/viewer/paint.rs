//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

impl TerminalView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        // Selecting with the mouse held past an edge: the history goes on scrolling.
        self.auto_scroll(kernel::time::now());
        let b = ctx.bounds;
        if b.size.width <= 0.0 || b.size.height <= 0.0 {
            return;
        }
        // What wakes its window, for orders from elsewhere; with the keyboard, what "Put Tab
        // to Sleep" acts on (drawn without it, no longer).
        if let Some(part) = &self.sleep {
            if let Some(waker) = &ctx.waker {
                part.give_waker(waker);
            }
            part.focus(ctx.focused);
        }
        let palette = ctx.palette;
        let s = ctx.scale;
        let px = |v: f32| (v * s).round();
        let config = self.config();
        let colors = self.term_colors(palette, config.colors);
        ctx.scene.push_layer(Some(b)).quad(Quad::filled(b, colors.background));
        let pad = px(PADDING);
        let lane = px(LANE);
        // On whole pixels: the rows (whole pixels tall) never straddle one, nor overlap.
        let top = (b.min_y() + px(6.0)).round();
        self.grid_area = Rect::new(
            ((b.min_x() + pad).round(), top),
            ((b.size.width - 2.0 * pad - lane).max(0.0), (b.max_y() - pad - top).max(0.0)),
        );
        // The bar's lane: right of the grid, its whole height (always kept: the columns
        // don't change when history appears).
        self.bar_area = Rect::new(
            (b.max_x() - pad / 2.0 - lane, b.min_y() + px(6.0)),
            (lane, (b.size.height - px(6.0) - pad / 2.0).max(0.0)),
        );
        // Cell size from the code font, at the size and line height chosen.
        let size = config.font_size.unwrap_or(palette.code_font_size);
        let font = Font::new(palette.code_font.clone(), px(size));
        let cell_w = ctx.text.shape_line("M", &font).width;
        let cell_h = (px(size) * config.line_height).round();
        self.cell = (cell_w, cell_h);
        self.start(ctx.waker.clone());
        // Started again (or failed to): said at once.
        self.announce();
        // Programs asking its colors (a light or a dark background) are answered these.
        let answered = colors.palette();
        if let Some(session) = &self.session
            && self.answered != Some(answered)
        {
            session.set_palette(answered);
            self.answered = Some(answered);
        }
        let layer = ctx.scene.push_layer(Some(self.grid_area));
        if let Some(why) = &self.failed {
            let message = i18n::tr!("terminal.failed", reason = why.as_str());
            let shaped = ctx.text.shape_line(&message, &font);
            let metrics = ctx.text.metrics(&font);
            let baseline = centered_baseline(self.grid_area.min_y(), cell_h, &metrics);
            draw_text(layer, (&shaped, (self.grid_area.min_x(), baseline), palette.danger));
            return;
        }
        let size = self.term_size();
        // A part of a line at the bottom (where the output is followed) once the gesture is
        // over: gone — the screen exactly at its bottom, its first row whole at the top.
        let gesture_over = self.last_wheel.is_none_or(|at| kernel::time::since(at) >= SNAP_AFTER);
        if self.grid.display_offset == 0 && gesture_over {
            self.smooth.reset();
        }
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
        let Some(session) = self.session.as_mut() else {
            if self.held {
                self.paint_screen(layer, ctx.text, &look);
                // Over the screen's text in a layer of its own (a layer draws its quads
                // before its glyphs: in the grid's, the text would show through).
                let over = ctx.scene.push_layer(Some(self.grid_area));
                self.paint_scrim(over, &colors);
                self.paint_asleep(over, (ctx.text, ctx.icons), ((palette, s), false));
                self.paint_bar(ctx.scene, palette, s);
            }
            return;
        };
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
        // Its first output still coming: not drawn (a loader instead), the reader let run —
        // woken from a sleep, its last screen stays meanwhile (with a band saying so).
        if self.settling.is_some() && !resuming {
            let ds = ui_components::ds::Ctx::new(palette, s);
            let label = i18n::t("terminal.loading");
            let loader = ui_components::ds::Loader::with_text(&label);
            let width = loader.width(ctx.text, &ds);
            let x = self.grid_area.min_x() + (self.grid_area.size.width - width) / 2.0;
            let mid = self.grid_area.min_y() + self.grid_area.size.height / 2.0;
            ui_components::ds::loader(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                (x, mid),
                &loader,
            );
            return;
        }
        if !resuming {
            self.grid.want_above = self.smooth.partial();
            // Never waiting for the program's output being parsed (keys and frames go on): the
            // screen it had stays, and the next frame tries again — waiting only once it's been
            // behind for a while, so the screen is never further behind than that.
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
        // Ended, its tab kept — or woken from a sleep, its last screen shown while it's
        // resumed: said on a band at the grid's foot.
        let notice = self.ended().map(|code| i18n::tr!("settings.terminal_ended", code = code));
        self.paint_screen(layer, ctx.text, &look);
        // What's said over the screen: in a layer of its own, over the grid's text.
        if notice.is_some() || resuming {
            let over = ctx.scene.push_layer(Some(self.grid_area));
            if let Some(notice) = notice {
                let band = Band { text: &notice, font: &font, background: colors.background };
                self.paint_band(over, ctx.text, (band, palette.text_muted));
            }
            if resuming {
                self.paint_scrim(over, &colors);
                self.paint_asleep(over, (ctx.text, ctx.icons), ((palette, s), true));
            }
        }
        if !resuming && let Some(part) = &mut self.sleep {
            part.forget_card();
        }
        self.paint_bar(ctx.scene, palette, s);
    }
}
