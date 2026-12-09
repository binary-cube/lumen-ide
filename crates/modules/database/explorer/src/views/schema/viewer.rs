//! The modal as a view (`Viewer`): its frame's title, buttons and status, the keys, the
//! text, the commands, the mouse.

use super::controls::LIST;
use super::*;
mod capabilities;

impl Viewer for SchemaView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(request) = data.downcast_ref::<SchemaRequest>() {
            self.take(request.clone());
        }
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        // Woken by the app's waker (none in a snapshot: the replies are polled anyway).
        let wake = ctx.waker.clone().unwrap_or_else(|| Arc::new(|| {}));
        self.connect(wake);
        self.hits.clear();
        self.tips.clear();
        self.paint_modal(ctx.lend());
        ui_components::Frames {
            loading: self.work.model().busy(),
            ..ui_components::Frames::default()
        }
        .ask(ctx.scene, "database-schema");
    }

    fn poll(&mut self) -> bool {
        self.take_replies()
    }

    fn command(&mut self, id: &str) -> bool {
        // The footer's buttons (the window draws them).
        match id {
            SUBMIT => return self.submit(),
            CANCEL => {
                self.cancel();
                return true;
            }
            _ => {}
        }
        // A choice's list's search gets the edit commands.
        if self.choosing() {
            return self.picker.command(id);
        }
        let field = self.focus;
        let (used, changed) = match id {
            "submit" => (self.submit(), false),
            #[cfg(feature = "snapshot")]
            id if id.starts_with("snapshot:") => (self.snapshot(&id["snapshot:".len()..]), false),
            // The edit commands every field runs (`TextInput::edit_command`).
            _ => match self.focused_input().and_then(|i| i.edit_command(id)) {
                Some(done) => (done.used, done.changed),
                None => return false,
            },
        };
        if changed && let Some(field) = field {
            self.edited(field);
        }
        used
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    /// The part under the mouse (an open list over everything, the preview, the form), as
    /// it is now (a list may have opened under it since it last moved).
    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        let at = self.last_hover;
        self.with_controls(|c, parts| {
            c.hover(parts, at);
            c.scroll_hovered(parts, (dx, dy))
        })
        .is_some()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        let inside = self.picker.contains(p);
        let opener = self.popup;
        let pressed = self.with_controls(|c, parts| c.press(parts, p, 1));
        // A choice's list takes the click: a row taken; outside it, it closes — and the click
        // goes on, but on the field that opened it (that only closes it).
        if let Some((part, _)) = pressed {
            if part != LIST {
                return None;
            }
            let event = self.picker.take_event();
            self.picked(event);
            let same = matches!((&self.hit(p), opener), (Some(Hit::Choice(c)), Some(Popup::Choice(o))) if *c == o);
            if inside || same {
                return self.action.take();
            }
        }
        let hit = self.hit(p);

        match hit? {
            Hit::Field(field) => {
                self.focus = Some(field);
                if let Text::Name(i) | Text::Type(i) | Text::Default(i) = field {
                    self.selected = i;
                }
                if let Some(input) = self.focused_input() {
                    input.click(p.x);
                }
                // Clicked: every one, its value ticked (chosen once, it's offered again).
                self.suggest(field, true);
            }
            Hit::Tick(tick) => self.tick(tick),
            Hit::Choice(choice) => self.open_choice(choice),
            Hit::SelectColumn(i) => self.selected = i,
            Hit::RemoveColumn(i) => self.remove_column(i),
            Hit::AddKey => {
                if let Some(form) = &mut self.form {
                    form.keys.push(KeyRow::default());
                }
                self.replan();
            }
            Hit::RemoveKey(i) => {
                if let Some(form) = &mut self.form
                    && i < form.keys.len()
                {
                    form.keys.remove(i);
                }
                self.replan();
            }
            Hit::IndexColumn(name) => {
                if let Some(form) = &mut self.form {
                    form.toggle_index_column(&name);
                }
                self.replan();
            }
            Hit::IndexOrder(name) => {
                if let Some(form) = &mut self.form {
                    form.flip_index_order(&name);
                }
                self.replan();
            }
        }
        self.action.take()
    }

    fn drag(&mut self, p: Point) -> bool {
        if self.with_controls(|c, parts| c.drag(parts, p)).is_some() {
            return true;
        }
        match self.focused_input() {
            Some(input) if input.contains(p) => {
                input.extend_to(p.x);
                true
            }
            _ => false,
        }
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        self.last_hover = Some(p);
        // An open list takes the mouse over everything.
        let parts = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        if self.choosing() || self.suggesting() {
            return parts;
        }
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        changed | parts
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
