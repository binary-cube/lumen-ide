//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for TerminalView {
    /// In an editor's tab (an agent's session): a press as at the bottom — the scrollbar's
    /// thumb taken, a selection started.
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.press(p, clicks)
    }

    fn link_hover(&mut self, p: Option<Point>) -> bool {
        let link = p
            .filter(|_| !self.frozen())
            .and_then(|p| self.link_under(p))
            .map(|(line, cols, _)| (line, cols));
        let changed = link != self.link;
        self.link = link;
        changed
    }

    fn link_at(&self, p: Point) -> Option<ViewerAction> {
        if self.frozen() {
            return None;
        }
        Some(match self.link_under(p)?.2 {
            TerminalLink::Url(url) => ViewerAction::OpenLink(url),
            TerminalLink::File { path, line, column } => {
                ViewerAction::Open(workbench_model::FileOpening::of(path).written_at(line, column))
            }
        })
    }

    /// The history's bar (over it, or held): the bar's; a hand on a link; the text's on the
    /// grid.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // Asleep: the arrow, a hand over the card's button.
        if self.frozen() {
            let on_button =
                self.sleep.as_ref().and_then(SleepPart::wake_button).is_some_and(|b| b.contains(p));
            return Some(if on_button { ViewerCursor::Pointer } else { ViewerCursor::Arrow });
        }
        self.controls.bar_or(p, || match self.link {
            Some(_) => Some(ViewerCursor::Pointer),
            None => self.grid_area.contains(p).then_some(ViewerCursor::Text),
        })
    }
}

impl ui_components::Selecting for TerminalView {
    fn selected_text(&self) -> Option<String> {
        let selection = self.selection.filter(|s| !s.is_empty())?;
        // All of it, what scrolled off the screen while it was made too. The emulator busy:
        // the whole text made ready at its last free moment, else the screen's part (the
        // whole selection is on it then).
        let whole = self
            .session
            .as_ref()
            .and_then(|s| s.selection_text(&selection, self.grid.history))
            .or_else(|| self.ready_copy_of(&selection));
        whole.or_else(|| Some(selection.text(&self.grid))).filter(|t| !t.is_empty())
    }

    fn clear_selection(&mut self) -> bool {
        self.selection.take().is_some()
    }
}

impl ui_components::Placed for TerminalView {
    /// Its tab chosen or left: chosen, it's touched (its time untouched starts again). Asleep,
    /// it stays so (moving through the tabs onto it by mistake wakes nothing): only a key, a
    /// click in it or "Wake Up" does.
    fn set_active(&mut self, active: bool) {
        self.active = active;
        if active {
            self.touch();
        }
    }
}

impl ui_components::Upkeep for TerminalView {
    fn memory(&self) -> ui_components::ViewMemory {
        // Its screen and history (what the scrollback setting allows, as filled); asleep,
        // the last screen it keeps.
        let ram = self.session.as_ref().map_or(0, |s| s.memory());
        ui_components::ViewMemory { ram, gpu: 0 }
    }

    /// An order to sleep or to wake waits (given from elsewhere while it's idle): polled.
    fn wants_poll(&self) -> bool {
        self.sleep.as_ref().is_some_and(ui_components::sleep::SleepPart::order_waits)
    }
}

impl ui_components::TextEditing for TerminalView {
    fn takes_keyboard(&self) -> bool {
        true
    }

    fn key_press(&mut self, key: KeyPress) -> bool {
        self.touch();
        // Asleep: a key resumes it (the key itself goes to nothing yet).
        if self.wake_by_user() {
            return true;
        }
        self.settling = None;
        self.selection = None;
        // Typing: the cursor shows solid, its blinking starts again.
        ui_kit::caret::reset();
        let Some(session) = self.session.as_ref() else { return false };
        let modes = session.try_modes().unwrap_or_else(|| InputModes::of(&self.grid));
        let mods = TermModifiers { shift: key.shift, ctrl: key.ctrl, alt: key.alt };
        let Some(bytes) = encode_key(term_key(key.key), mods, modes.app_cursor) else {
            return false;
        };
        // ↵ sends what was typed (⇧↵ / ⌥↵ only add a line to it); Ctrl+C, Ctrl+U and Esc
        // drop it; ⌫ takes a character back.
        let sent = match key.key {
            PressedKey::Enter => !key.shift && !key.alt,
            PressedKey::Escape => true,
            PressedKey::Char('c' | 'C' | 'u' | 'U') => key.ctrl,
            _ => false,
        };
        if sent {
            self.note_typed(Typing::Sent);
        } else if matches!(key.key, PressedKey::Backspace) {
            self.note_typed(Typing::Erased);
        }
        self.write(&bytes)
    }

    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.touch();
        if self.wake_by_user() {
            return true;
        }
        self.settling = None;
        self.selection = None;
        ui_kit::caret::reset();
        self.note_typed(Typing::Typed(text.chars().count()));
        self.write(text.as_bytes())
    }

    fn paste(&mut self, text: &str) -> bool {
        self.touch();
        if self.wake_by_user() {
            return true;
        }
        let Some(session) = self.session.as_ref() else { return false };
        let modes = session.try_modes().unwrap_or_else(|| InputModes::of(&self.grid));
        let bytes = encode_paste(text, modes.bracketed_paste);
        // Ending in a new line, it's sent as it lands.
        if text.ends_with(['\n', '\r']) {
            self.note_typed(Typing::Sent);
        } else {
            self.note_typed(Typing::Typed(text.chars().count()));
        }
        self.write(&bytes)
    }
}

impl ui_components::InTab for TerminalView {
    /// A keyed session: its sleeping's rows ("Put to Sleep", greyed out with why; asleep,
    /// "Wake Up"), read from memory.
    fn tab_menu(&self) -> Vec<ui_components::ViewMenuEntry> {
        self.sleep.as_ref().map(SleepPart::tab_menu).unwrap_or_default()
    }

    /// A program another module runs by a key (an agent's session) can be renamed.
    fn renamable(&self) -> bool {
        self.key.is_some()
    }

    /// Asleep: a moon in its icon's place (resumed once woken).
    fn tab_icon(&self) -> Option<&'static str> {
        if self.asleep { Some(ASLEEP_ICON) } else { self.icon }
    }

    /// What the program calls itself, else its name — but a terminal known by a key (an
    /// agent's session) keeps the name it's given (followed, or the user's) over the program's.
    fn live_title(&self) -> Option<&str> {
        if self.key.is_some() {
            return self.title.as_deref().or(self.program_title.as_deref());
        }
        self.program_title.as_deref().or(self.title.as_deref())
    }

    /// The shell exited (`exit`; its tab stays when the settings say so), or was asked to
    /// close from the Task Manager: its tab closes (its session with it).
    fn closed(&self) -> bool {
        let asked = self
            .shell
            .as_ref()
            .is_some_and(|ShellPid(pid)| CLOSING.lock().is_ok_and(|c| c.contains(pid)));
        let exited = self.session.as_ref().is_some_and(|s| s.exit_status().is_some());
        asked || (exited && self.ended().is_none())
    }

    /// A shell is opened again at the next start; a program a module asked for isn't (that
    /// module takes it up again its own way: an agent's session resumed).
    fn restorable(&self) -> bool {
        self.launch.is_none()
    }

    /// Its tab renamed, and its session asked to be so too (whoever follows it, its agent's
    /// own way).
    fn rename(&mut self, title: &str) -> Option<ViewerAction> {
        let key = self.key.clone()?;
        self.title = Some(title.chars().take(TITLE_MOST).collect());
        if let Some(slot) = &self.renamed {
            asked(slot).title.clone_from(&self.title);
        }
        let asked = contracts::agents::RenameSession { key, title: title.to_owned() };
        self.action = Some(ViewerAction::Ask(ui_components::Asked::new(asked)));
        None
    }

    /// "Wake Up" brings its tab to the front first: shown, it starts again.
    fn tab_row_activates(&self, id: &str) -> bool {
        id == crate::WAKE_ACTION
    }
}

impl TerminalView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames {
            moving: self.moving(),
            at: self.next_frame(),
            loading: self.loading(),
        }
    }

    /// It moves now (the display's pace).
    fn moving(&self) -> bool {
        self.grid.display_offset == 0
            && self.smooth.partial()
            && self.last_wheel.is_some_and(|at| kernel::time::since(at) < SNAP_AFTER)
    }

    /// A frame at a time of its own.
    fn next_frame(&self) -> Option<std::time::Instant> {
        let settling = self.settling.map(Settling::ends);
        // The next step of a selection scrolling past an edge.
        match (settling, self.auto_next) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.settling.is_some() || self.starting.is_busy()
    }
}
