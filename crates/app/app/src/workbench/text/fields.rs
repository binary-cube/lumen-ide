//! The text field that has the keyboard: whose it is (a window over the editor, the empty
//! screen, the find bar), its cursor keys and a selection set from outside.

use super::super::editing::move_cursor;
use super::super::*;

impl Workbench {
    /// A modal or a window over the editor with a text field has the keyboard: what's
    /// behind it shows no caret (and gets no keys).
    pub(in crate::workbench) fn keyboard_in_overlay(&self) -> bool {
        self.modal_open()
            || self.active_overlay().is_some_and(|o| {
                let slot = o.slot();
                slot.has_input(self) || slot.input(self).is_some()
            })
    }

    /// Who has the keyboard's text field that the app edits: the window over the editor on
    /// top when it has one (none when it hasn't, or its view edits its own: nothing behind
    /// it is edited), else the app's screens (the empty screen's search, the find bar).
    pub(in crate::workbench) fn input_owner(&self) -> Option<InputOwner> {
        // Down the open windows over the editor: the first with a field has it; a popover
        // without one (a context menu) lets it through to what's under it, a modal never.
        if self.active_overlay().is_some() {
            for o in Overlay::ALL {
                let slot = o.slot();
                if slot.floats(self) || !slot.is_open(self) {
                    continue;
                }
                if slot.input(self).is_some() {
                    return Some(InputOwner::Overlay(o));
                }
                if slot.kind(self) == OverlayKind::Modal {
                    return None;
                }
            }
            return None;
        }
        if self.home_visible() && self.focus.owner == Focus::Editor {
            return Some(InputOwner::Home);
        }
        let find = self.focus.owner == Focus::Find
            && self.tabs.get(self.active).is_some_and(|t| t.find_open);
        find.then_some(InputOwner::Find)
    }

    /// The side panel having the keyboard, while it takes text (its field: the project
    /// panel's search, a new entry's name).
    pub(in crate::workbench) fn side_typing(&self) -> Option<&SidePanel> {
        let Focus::Side(dock) = self.focus.owner else { return None };
        if self.keyboard_in_overlay() {
            return None;
        }
        self.tools.side_on(dock).filter(|s| s.panel.wants_text())
    }

    /// The text field that has the keyboard (see `input_owner`).
    pub(in crate::workbench) fn active_input(&self) -> Option<&ui_kit::TextInput> {
        Some(match self.input_owner()? {
            InputOwner::Overlay(o) => o.slot().input(self)?,
            InputOwner::Home => &self.home.picker.query.input,
            InputOwner::Find => self.tabs.get(self.active)?.find_bar.focused_input_ref(),
        })
    }

    /// A cursor key for the text field having the keyboard. `true` if it moved in it.
    pub(in crate::workbench) fn move_in_field(&mut self, key: &EditKey) -> bool {
        let EditKey::Move { motion, extend } = *key else { return false };
        self.active_input_mut().is_some_and(|input| move_cursor(input, motion, extend))
    }

    /// The text field with the keyboard's selection set to `range` (bytes: a screen reader
    /// moved its caret) — only if it's the field the reader meant, its text `meant` (the
    /// node's value); `false`: no field has the keyboard, or another one has it (a find
    /// bar's while the reader was in a setting's), or the node wasn't a field's whole text
    /// (a code editor tells only its lines shown).
    pub fn select_in_field(&mut self, range: std::ops::Range<usize>, meant: &str) -> bool {
        let Some(input) = self.active_input_mut() else { return false };
        let text = input.text();
        if text != meant {
            return false;
        }
        let fit = |b: usize| text.floor_char_boundary(b.min(text.len()));
        let range = fit(range.start)..fit(range.end);
        input.select(range);
        true
    }

    /// The code editor with the keyboard: the selection set from a screen reader's places,
    /// each (the line among those it told, a character in it); `false`: the editor hasn't
    /// the keyboard (a field has it), or the line isn't one it told.
    pub fn select_in_editor(&mut self, anchor: (usize, usize), head: (usize, usize)) -> bool {
        if self.focus.owner != Focus::Editor || self.active_input_mut().is_some() {
            return false;
        }
        let Some(tab) = self.tabs.get_mut(self.active) else { return false };
        let buffer = tab.doc.buffer();
        let offset = |(told, character): (usize, usize)| {
            let line = tab.view.told_line(told)? as usize;
            let text = buffer.line_text(line);
            let inside = text.char_indices().nth(character).map_or(text.len(), |(at, _)| at);
            Some(buffer.line_start(line) + inside)
        };
        let (Some(anchor), Some(head)) = (offset(anchor), offset(head)) else { return false };
        let selection = document::Selection { anchor, head, goal: None };
        tab.doc.set_selections(document::Selections::single(selection));
        true
    }

    /// A field takes what's typed, wherever it is: a window over the editor's, the empty
    /// screen's search, the find bar, a side panel's (its search, a name), a view's (the
    /// bottom one's, the tab's). There a key that types (a letter, a digit, a sign) is text,
    /// never a shortcut of what's around it (an image's `b`, a tree's letters).
    pub fn typing_in_field(&self) -> bool {
        if self.keyboard_in_overlay() {
            return self.active_overlay().is_some_and(|o| {
                let slot = o.slot();
                slot.has_input(self) || slot.input(self).is_some()
            });
        }
        if self.active_input().is_some() || self.side_typing().is_some() {
            return true;
        }
        let types = |view: &dyn ui_workbench::Viewer| view.wants_text() && !view.takes_keyboard();
        match self.focus.owner {
            Focus::Panel => self
                .tools
                .window()
                .and_then(|w| w.group().active_view())
                .is_some_and(|v| types(&*v.viewer)),
            Focus::Editor => self
                .tabs
                .get(self.active)
                .and_then(|t| t.viewer.as_ref())
                .is_some_and(|v| v.has_keys() && types(&*v.viewer)),
            _ => false,
        }
    }

    /// A text field of the window's has the keyboard (a screen reader's value goes in it).
    pub fn text_field_focused(&mut self) -> bool {
        self.active_input_mut().is_some()
    }

    pub(in crate::workbench) fn active_input_mut(&mut self) -> Option<&mut ui_kit::TextInput> {
        Some(match self.input_owner()? {
            InputOwner::Overlay(o) => o.slot().input_mut(self)?,
            InputOwner::Home => &mut self.home.picker.query.input,
            InputOwner::Find => self.tabs.get_mut(self.active)?.find_bar.focused_input(),
        })
    }
}

/// Who has the keyboard's text field (see `Workbench::input_owner`): a window over the
/// editor (its slot says which field), or one of the app's screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workbench) enum InputOwner {
    Overlay(Overlay),
    Home,
    Find,
}
