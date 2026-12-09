//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for DiagramWebView {
    fn pointer_down(&mut self, p: Point, _clicks: u32, _mods: PressMods) -> Option<ViewerAction> {
        // Asleep: a click wakes it.
        if self.wake_by_user() {
            return None;
        }
        match self.button_at(p)? {
            Button::Download | Button::Retry => install::start(),
            Button::Stop => install::stop(),
        }
        None
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.button_at(p).map(|_| ViewerCursor::Pointer)
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        let (r, button) = self.buttons.iter().find(|(r, _)| r.contains(p))?;
        let label = match button {
            Button::Download | Button::Retry => tr!(
                "diagram_web.download_tip",
                path = install::root().map_or_else(String::new, |r| r.display().to_string())
            ),
            Button::Stop => t("diagram_web.stop_tip"),
        };
        Some(Tip::new(*r, label))
    }
}

impl ui_components::Placed for DiagramWebView {
    /// Its tab chosen: touched (its time left alone starts again). Asleep, it stays so: only
    /// a key, a click in it or "Wake Up" wakes it.
    fn set_active(&mut self, active: bool) {
        if active {
            self.touch();
        }
    }

    fn set_shown(&mut self, shown: bool) {
        self.hidden = !shown;
    }
}

impl ui_components::Upkeep for DiagramWebView {
    /// An order to sleep or to wake waits (given while it's unseen): polled.
    fn wants_poll(&self) -> bool {
        self.sleep.as_ref().is_some_and(|s| s.part().order_waits())
    }

    fn memory(&self) -> ViewMemory {
        let held = self.session().xml().map_or(0, |x| x.len() as u64);
        ViewMemory { ram: held.saturating_mul(2), gpu: 0 }
    }
}

impl ui_components::FileView for DiagramWebView {
    /// The file it shows renamed or moved (its tab is the file's own: draw.io the file's
    /// default).
    fn moved(&mut self, path: &Path) {
        if let Some(from) = self.path().cloned() {
            self.tell(DocMessage::Renamed { from, to: path.to_path_buf() });
        }
    }

    /// The file changed on disk (its tab is the file's own): read again, merged in as a
    /// change heard from the project's events is.
    fn file_changed(&mut self) {
        if self.doc.model().read_once {
            self.read();
        }
    }

    fn is_dirty(&self) -> bool {
        self.session().dirty()
    }

    /// Saved now (the tab closing, the app quitting): the latest text the page sent, written
    /// here (a small file), never over someone else's change.
    fn save(&mut self) -> std::io::Result<()> {
        let (Some(path), Some(xml)) = (self.path().cloned(), self.session().unsaved()) else {
            return Ok(());
        };
        let expected = self.session().on_disk();
        // Written here and now (a small file): the tab closes, the app quits.
        let wrote =
            file::write_over(&path, &xml, expected.as_deref()).map_err(std::io::Error::other)?;
        self.tell(DocMessage::Written { xml, result: Ok(wrote) });
        Ok(())
    }
}

impl ui_components::TextEditing for DiagramWebView {
    /// Asleep, the keys are its own (any wakes it); else its page's.
    fn takes_keyboard(&self) -> bool {
        self.asleep()
    }

    fn key_press(&mut self, _key: ui_components::KeyPress) -> bool {
        self.wake_by_user()
    }

    fn wants_text(&self) -> bool {
        self.takes_keyboard()
    }

    fn text_input(&mut self, _text: &str) -> bool {
        self.wake_by_user()
    }
}

impl DiagramWebView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames {
            at: self.next_frame(),
            loading: self.loading(),
            ..ui_components::Frames::default()
        }
    }

    /// A frame at a time of its own.
    fn next_frame(&self) -> Option<std::time::Instant> {
        // Asleep, its picture's copy not made yet: a frame (the renderer makes it then; its
        // page is let go at the one after).
        if self.copy_waits() {
            return Some(kernel::time::now());
        }
        let doc = self.doc.model();
        (doc.read_once && !self.hidden)
            .then(|| doc.looked_at.map_or_else(std::time::Instant::now, |t| t + LOOK_EVERY))
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        // Only an unknown amount sweeps (the download wakes it as it goes); the page loading
        // turns the loader under it until it's drawn (coming back from a sleep: its card,
        // still).
        match self.page_ready() {
            true => self.page == PageState::Opening && !self.hidden && !self.sleeping(),
            false => matches!(self.status, Status::Unpacking | Status::Looking),
        }
    }
}
