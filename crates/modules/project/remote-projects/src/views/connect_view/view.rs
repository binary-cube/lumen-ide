//! The wizard as a view: what it reacts to (clicks, keys, typing, scrolling) and the requests it
//! makes.

use super::*;
mod capabilities;
mod paint;

impl Viewer for ConnectView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    /// Editing a saved connection: the form prefilled with it.
    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(edit) = data.downcast_ref::<EditConnection>() {
            self.edit(edit.saved.clone());
        }
    }

    fn poll(&mut self) -> bool {
        if let Some(action) = self.browsing.poll() {
            self.action = Some(action);
            return true;
        }
        let changed = self.wizard.drain().changed;
        if changed {
            self.take_model();
        }
        changed
    }

    fn command(&mut self, id: &str) -> bool {
        // An open list's search gets the edit commands (⌘A…).
        if self.picker.is_open() {
            return self.picker.command(id);
        }
        // The folder chosen in the system's picker.
        if let Some(path) = id.strip_prefix("picked-folder:") {
            self.close_suggestions();
            self.tell(WizardMessage::Picked(path.to_owned()));
            return true;
        }
        // Select All in the focused field, when it's the step's.
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        if self.picker.is_open() {
            return self.picker.scroll(dy);
        }
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        self.scroll != before
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Its controls first: an open list takes the click (outside it, it closes; one
        // click: its search selects no word; the keys stay in the field), the scrollbar's
        // thumb is held or jumped to, a field takes the caret and the keys.
        let before = self.focused();
        let pressed = self.with_controls(|c, parts| {
            let had = c.focused();
            let pressed = c.press(parts, p, 1);
            if pressed.is_some_and(|(part, _)| !Self::is_field(part)) {
                c.focus(parts, had);
            }
            pressed
        });
        match pressed {
            Some((part, _)) if Self::is_field(part) => {
                if self.focused() != before {
                    self.close_suggestions();
                }
                self.on_list = false;
                return None;
            }
            Some(_) => {
                let event = self.picker.take_event();
                self.picked(event);
                return None;
            }
            None => {}
        }
        match self.hit(p)? {
            // Taken by its control above.
            Hit::Field(_) => {}
            Hit::Protocol(i) => self.select_protocol(i),
            Hit::Auth(kind) => self.tell(WizardMessage::Auth(kind)),
            Hit::SavedIn(at) => self.tell(WizardMessage::SavedIn(at)),
            Hit::Mode(mode) => self.tell(WizardMessage::Mode(mode)),
            Hit::Uploads(n) => self.tell(WizardMessage::Uploads(n)),
            Hit::Downloads(n) => self.tell(WizardMessage::Downloads(n)),
            Hit::Moves => self.tell(WizardMessage::ToggleMoves),
            Hit::AutoUpload => self.tell(WizardMessage::ToggleAutoUpload),
            Hit::SecretsIn(at) => self.tell(WizardMessage::SecretsIn(at)),
            Hit::Cancel => self.stop(),
            Hit::Browse => {
                let typed = PathBuf::from(self.value(Field::Local));
                // Opened where the typed folder is (or the closest folder above it).
                self.browsing.start("remote-browse", move || {
                    let start = typed.ancestors().find(|a| a.is_dir()).map(Path::to_path_buf);
                    Some(ViewerAction::Request(AppRequest::PickFolder(start)))
                });
                return None;
            }
            Hit::Suggestion(i) => self.complete(i),
            Hit::Eye => {
                let secret = self.input_mut(Field::Secret);
                let masked = secret.is_masked();
                secret.set_masked(!masked);
            }
            Hit::Next if self.step() == Step::Connection => self.browse(),
            Hit::Next => self.next(),
            Hit::Test => self.test(),
            Hit::Save => self.save(),
            Hit::Back => self.back(),
            Hit::Enter(i) => {
                if let Some(entry) = self.listing().get(i).filter(|e| e.is_dir) {
                    let name = entry.path.rsplit('/').next().unwrap_or("").to_owned();
                    let dir = join(self.current(), &name);
                    self.go(dir);
                }
            }
            Hit::Up => {
                let up = parent(self.current());
                self.go(up);
            }
            Hit::Choose => self.choose(),
            Hit::Check(i) => {
                (self.on_list, self.highlight) = (true, Some(i));
                self.toggle(i);
            }
            Hit::Expand(i) => {
                (self.on_list, self.highlight) = (true, Some(i));
                self.expand(i);
            }
            Hit::Unexclude(i) => self.tell(WizardMessage::Unexclude(i)),
            Hit::Connect => self.connect(),
            Hit::WriteAs(i) => self.write_as_kind(i),
            Hit::Account(account) => self.open_accounts(account),
        }
        None
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        // Its controls: an open list takes the mouse over everything.
        let bar = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        if self.picker.is_open() {
            return bar;
        }
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        changed || bar
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}
