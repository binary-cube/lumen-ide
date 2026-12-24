//! The view's answers to the app: its shell started at the first paint, its grid drawn,
//! the output polled, the mouse (selection, links, the scrollbar), the keys and the text
//! typed, renaming, its commands.

use super::*;
use kernel::sync::Locked;

/// Its menu's rows: Copy what's selected, Paste the clipboard.
pub(super) const COPY_ROW: &str = "copy";
pub(super) const PASTE_ROW: &str = crate::PASTE_ACTION;
/// The command whose keys its Copy row shows: the app's Copy (⌘C; elsewhere Ctrl+C copies
/// what's selected).
const COPY_KEYS: &str = workbench_model::COPY.0;
mod capabilities;
mod paint;

impl TerminalView {
    /// Where it starts and what it runs, as asked; a terminal asked for by its key gets its
    /// slot (it can be named, woken, put to sleep from elsewhere).
    fn start_as(&mut self, start: &TerminalStart) {
        self.cwd.clone_from(&start.cwd);
        self.launch.clone_from(&start.launch);
        self.icon = start.icon;
        self.title.clone_from(&start.title);
        self.key.clone_from(&start.key);
        self.root.clone_from(&start.root);
        if let Some(key) = &start.key {
            // Asked again by its name, its tab comes to the front (woken from elsewhere).
            let name = contracts::terminal::tab_key(key);
            let place = if start.in_editor {
                SleepPlace::Editor { name, extension: crate::EXTENSION }
            } else {
                SleepPlace::Panel { tool: crate::TOOL, name, extension: crate::EXTENSION }
            };
            let part = SleepPart::new(&crate::sleep::SESSIONS, (key.clone(), start.project), place);
            let asked = Asked {
                project: start.project,
                title: start.title.clone(),
                // Made to run a program: running until its view says otherwise.
                running: true,
                sleeping: Some(Arc::clone(part.slot())),
                ..Asked::default()
            };
            let slot = Arc::new(Mutex::new(asked));
            NAMED.locked().push((key.clone(), Arc::downgrade(&slot)));
            self.renamed = Some(slot);
            self.sleep = Some(part);
        }
        self.project = start.project;
        // A program another module runs isn't one of the shells (they're numbered apart).
        if start.launch.is_none() {
            self._live = Some(Live::new(start.project));
        }
    }
}

impl Viewer for TerminalView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        // Where it starts (only before it has): as asked, or — reopened from the session —
        // in its project. Asked again by its key (brought forward from the sessions' panel),
        // it keeps what it is: asleep stays asleep, its slot and its state the same.
        if self.session.is_some() || self.renamed.is_some() || self.asleep {
            return;
        }
        ui_components::Given::of(data).on(|start: &TerminalStart| self.start_as(start)).on(
            |restored: &ui_components::Restored| {
                self.cwd.clone_from(&restored.project);
                self.root.clone_from(&restored.project);
                self._live = Some(Live::new(restored.id));
                self.project = restored.id;
            },
        );
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "terminal");
    }

    fn poll(&mut self) -> bool {
        // The shell started on the worker: its session taken, its screen drawn.
        if let Some(started) = self.starting.take() {
            self.started(started);
            return true;
        }
        // A frame that found the screen busy asks for the next one.
        let dirty = self.session.as_ref().is_some_and(|s| s.take_dirty());
        // Orders first, a session still settling too. Woken from elsewhere (the sessions'
        // panel): started again at the next paint.
        let woken = self.sleep.as_ref().is_some_and(SleepPart::take_wake);
        if woken && self.wake_by_user() {
            return true;
        }
        // Back (or never asleep): no longer waking, whatever ended the coming back (a key
        // pressed while it settled, its program failing to start).
        if !self.asleep
            && !(self.resuming && self.settling.is_some())
            && let Some(part) = &mut self.sleep
            && part.slot().lock().waking
        {
            part.waking(false);
        }
        // Put to sleep: by hand now, shown or not (it stays asleep until the user acts on
        // it); when idle, unless it was touched since it was asked (used again: awake).
        if let Some(why) = self.sleep.as_ref().and_then(SleepPart::take_order) {
            self.fall_asleep(why);
            return true;
        }
        // What changed since (typed, measured, back, an order let go): said to whoever
        // shows it.
        self.announce();
        // Its first output: the screen shows once it's quiet (else nothing to draw yet).
        if let Some(settling) = &mut self.settling {
            let now = kernel::time::now();
            if dirty {
                settling.last = now;
            }
            if now < settling.ends() {
                return false;
            }
            self.settling = None;
            self.resuming = false;
            if let Some(part) = &mut self.sleep {
                part.waking(false);
            }
            return true;
        }
        // The screen changed: what the program calls itself may have too.
        let mut renamed = dirty && self.refresh_title();
        // Known by a key: renamed by it (its session renamed), and says whether it runs.
        let running = self.session.as_ref().is_some_and(|s| s.exit_status().is_none());
        let mut ended = false;
        let name = self.renamed.as_ref().and_then(|slot| {
            let mut asked = asked(slot);
            // Asleep, it isn't running (its owner may write over its files), yet resumes.
            ended = asked.running && !running;
            asked.running = running;
            asked.name.take()
        });
        // Its program ended by itself: nothing left to put to sleep.
        if ended && let (Some(slot), Some(part)) = (&self.renamed, &self.sleep) {
            part.ended();
            crate::sleep::tell_veto(slot);
        }
        if let Some(title) = name {
            renamed |= self.title.as_deref() != Some(title.as_str());
            if let Some(slot) = &self.renamed {
                asked(slot).title = Some(title.clone());
            }
            self.title = Some(title);
        }
        self.stale_since.is_some() | dirty | renamed
    }

    fn take_notifications(&mut self) -> Vec<workbench_model::Notification> {
        std::mem::take(&mut self.notices)
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    /// A right click: Copy (what's selected), Paste, Clear Terminal — as the keys do.
    fn context_menu(&mut self, _p: Point) -> Option<Vec<ui_components::ViewMenuEntry>> {
        use ui_components::ViewMenuEntry;
        let selected = self.selection.is_some_and(|s| !s.is_empty());
        Some(vec![
            ViewMenuEntry::item(COPY_ROW, i18n::t("terminal.copy"))
                .with_icon("copy")
                .with_keys_of(COPY_KEYS)
                .disabled_if(!selected),
            ViewMenuEntry::item(PASTE_ROW, i18n::t("terminal.paste"))
                .with_icon("clipboard")
                .with_keys_of(crate::PASTE.0),
            ViewMenuEntry::Separator,
            ViewMenuEntry::item(crate::CLEAR_ACTION, i18n::t("command.terminal_clear"))
                .with_icon("trash")
                .with_keys_of(crate::CLEAR.0),
        ])
    }

    /// The wheel: the history scrolls by pixels (a trackpad's steps and its momentum
    /// continuous; a wheel's notch its lines): the emulator by whole lines, the grid drawn
    /// shifted by the rest. A program that asked for the mouse, or a full-screen one, gets it
    /// instead, at once, in lines.
    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        self.touch();
        // Asleep (or coming back): its last screen stays still, nothing sent anywhere.
        if self.frozen() {
            return false;
        }
        self.settling = None;
        let line = self.cell.1.max(1.0);
        let at = self.pointer.and_then(|p| self.cell_at(p, true)).unwrap_or((0, 0));
        // A program that asked for the mouse gets the wheel, unless the settings say not.
        let reported = self.config().mouse_reporting
            && terminal_session::encode_wheel(1, at, &self.grid).is_some();
        if !reported {
            let (offset, history) = (self.grid.display_offset, self.grid.history);
            let before = self.smooth;
            let lines = self.smooth.wheel((dy, line), (offset, history));
            self.last_wheel = Some(kernel::time::now());
            if self.session.is_none() {
                return false;
            }
            if lines != 0 {
                self.scroll_lines(lines);
            }
            if lines == 0 && self.smooth == before {
                return false;
            }
            // Shown now (not at the next output), the line above with it when partial.
            self.grid.want_above = self.smooth.partial();
            self.show_scrolled();
            return true;
        }
        self.wheel_rest += -dy / line;
        let lines = self.wheel_rest.trunc();
        self.wheel_rest -= lines;
        let lines = lines as i32;
        if lines == 0 {
            return false;
        }
        let at = self.pointer.and_then(|p| self.cell_at(p, true)).unwrap_or((0, 0));
        let report = encode_wheel(lines, at, &self.grid);
        let Some(session) = self.session.as_mut() else { return false };
        match report {
            Some(bytes) => {
                session.write(&bytes);
                false
            }
            None => {
                self.scroll_lines(lines);
                // Shown now (not at the next output).
                self.show_scrolled();
                true
            }
        }
    }

    fn hover(&mut self, p: Point) -> bool {
        self.pointer = Some(p);
        if self.frozen() {
            return false;
        }
        self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        self.touch();
        // Asleep: a click resumes it; coming back: nothing to press yet.
        if self.wake_by_user() || self.frozen() {
            return None;
        }
        // Its parts: the scrollbar's thumb taken, or the history jumped there.
        if self.with_controls(|c, parts| c.press(parts, p, clicks)).is_some() {
            return None;
        }
        self.begin_selection(p, clicks);
        None
    }

    /// The part holding the pointer follows it (`true` if the history moved), else the
    /// selection does.
    fn drag(&mut self, p: Point) -> bool {
        if self.frozen() {
            return false;
        }
        let shown = self.grid.display_offset;
        if self.with_controls(|c, parts| c.drag(parts, p)).is_some() {
            return self.grid.display_offset != shown;
        }
        self.drag_selection(p)
    }

    fn release(&mut self) -> bool {
        if self.frozen() {
            self.selecting = false;
            return false;
        }
        let part = self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, c)| c);
        part | self.end_selection()
    }

    /// Clear Terminal (⌘K / Ctrl+Shift+K): the history emptied, whatever programs may do;
    /// Put to Sleep (by hand).
    fn command(&mut self, id: &str) -> bool {
        #[cfg(feature = "snapshot")]
        if id == "snapshot:asleep" {
            return self.asleep_for_snapshot();
        }
        // Acted on (Clear, Wake Up): its time untouched starts again (put to sleep by hand,
        // it sleeps whatever).
        self.touch();
        if id == crate::WAKE_ACTION {
            return self.wake_by_user();
        }
        if id == crate::SLEEP_ACTION {
            let Some(part) = &self.sleep else { return false };
            if let Err(can) = part.sleep_by_hand() {
                // Never silently nothing: why it can't, told.
                self.notices.push(part.refusal(can));
                return true;
            }
            // Asleep at once (this frame draws it), not at a later poll.
            return self.poll();
        }
        // Its menu's Copy and Paste: the clipboard is the app's.
        if id == COPY_ROW {
            let Some(text) = ui_components::Selecting::selected_text(self) else { return false };
            self.action = Some(ViewerAction::Request(ui_components::AppRequest::CopyText(text)));
            return true;
        }
        if id == PASTE_ROW {
            self.action = Some(ViewerAction::Request(ui_components::AppRequest::Paste));
            return true;
        }
        if id != crate::CLEAR_ACTION {
            return false;
        }
        let Some(session) = self.session.as_mut() else { return false };
        session.clear_history();
        self.selection = None;
        session.snapshot(&mut self.grid);
        self.snapshot_waited();
        true
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn placed(&self) -> Option<&dyn ui_components::Placed> {
        Some(self)
    }

    fn placed_mut(&mut self) -> Option<&mut dyn ui_components::Placed> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}
