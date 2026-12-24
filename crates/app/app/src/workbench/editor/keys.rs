//! The editing keys: first to what has the keyboard over the editor (pickers, dialogs,
//! menus, searches, the tree's new entry), then to the editor (completion, movement, doc
//! comments, expansions, edits).

use super::super::editing::panel_key;
use super::super::*;

impl Workbench {
    pub fn edit_key(&mut self, text: &mut TextSystem, key: EditKey) -> bool {
        self.tips.code.hide();
        if let Some(used) = self.key_overlays(text, key) {
            return used;
        }
        self.key_editor(text, key)
    }

    /// A key on the empty screen (nothing open): the project list's (its search, moving,
    /// ⌦ taking a recent project off the list — its menu's "Remove from list", the project
    /// staying where it is —, a group folded, ↵ opening). `false`: not one of its keys.
    fn home_key(&mut self, key: EditKey) -> bool {
        match key {
            EditKey::Escape if self.home.picker.has_query() => self.home.picker.clear_query(),
            EditKey::Move { motion: Motion::Up, .. } | EditKey::Tab { shift: true } => {
                self.home.picker.step(-1)
            }
            EditKey::Move { motion: Motion::Down, .. } | EditKey::Tab { shift: false } => {
                self.home.picker.step(1)
            }
            EditKey::Backspace { .. } => self.home.picker.backspace(),
            // ⌦ on a recent project: off the list (its menu's "Remove from list"; the
            // project stays where it is).
            EditKey::Delete => {
                let Some(ui_workbench::ProjectsAction::OpenRecent(path)) =
                    self.home.picker.confirm()
                else {
                    return false;
                };
                self.change_recent(|list| list.forget(&path));
            }
            EditKey::Move { motion: Motion::Left, .. } if self.fold_selected_group(false, true) => {
            }
            EditKey::Move { motion: Motion::Right, .. }
                if self.fold_selected_group(false, false) => {}
            EditKey::Enter { .. } => {
                let action = self.home.picker.confirm();
                self.actions.request = action.map(|a| self.picker_action(a, false));
            }
            _ => return false,
        }
        true
    }

    /// A key while an overlay or a text field has the keyboard (pickers, dialogs, menus,
    /// settings, searches, the tree's new entry). `None`: the editor gets it.
    fn key_overlays(&mut self, text: &mut TextSystem, key: EditKey) -> Option<bool> {
        // Esc with the mouse over the notifications closes them (they never have the
        // keyboard otherwise).
        if key == EditKey::Escape && self.escape_toasts() {
            return Some(true);
        }
        // The overlays, topmost first: the first that keeps the key gets it (a modal keeps
        // them all); what they all let go on goes down the focus chain below.
        if let Some(o) = self.overlay_for_key(&key) {
            let slot = o.slot();
            // Common to all: Esc first clears a search typed in it; the cursor keys it
            // doesn't use move in its field.
            if key == EditKey::Escape && slot.clear_query(self) {
                return Some(true);
            }
            if slot.key(self, text, key) {
                return Some(true);
            }
            return Some(slot.has_input(self) && self.move_in_field(&key));
        }
        // The side panel has the keyboard (the Task Manager's filter, its rows).
        if let Some((viewer_key, reach)) = panel_key(&key)
            && let Some(side) = self.focused_side()
        {
            let used = side.panel.edit_key_with(viewer_key, reach);
            let action = side.panel.take_action();
            let keeps = side.panel.keeps_keyboard();
            if let Some(action) = action {
                let focus = self.focus.owner;
                self.side_action(text, action);
                if keeps {
                    self.move_focus(focus);
                }
            }
            return Some(used);
        }
        // The bottom tool window's view has the keyboard (↑ ↓ ↵ Esc through the Git log).
        if self.focus.owner == Focus::Panel
            && let Some((viewer_key, reach)) = panel_key(&key)
            && let Some(used) = self.tool_window_key(text, viewer_key, reach)
        {
            return Some(used);
        }
        if self.focus.owner == Focus::Editor
            && let Some(v) = self.tabs.get_mut(self.active).and_then(|t| t.viewer.as_mut())
            && v.has_keys()
        {
            // A view without text (the Git log, the local history) gets the navigation keys
            // too; what it doesn't use goes on as before.
            let wants_text = v.viewer.wants_text();
            let (key, reach) = viewer_key_of(key);
            let used = key.is_some_and(|k| v.viewer.edit_key_with(k, reach));
            // Beside the text (Split), what the view doesn't use isn't the text's either.
            let beside = v.editor_visible();
            self.take_viewer_action(text);
            if used || wants_text || beside {
                return Some(used);
            }
        }
        // The empty screen (nothing open): the project list gets the keys.
        if self.home_visible() && self.focus.owner == Focus::Editor {
            return Some(self.home_key(key));
        }
        if self.focus.owner == Focus::Find {
            return Some(self.find_key(text, key));
        }
        None
    }

    /// A key in the editor: completion, movement, doc comments, expansions, edits.
    fn key_editor(&mut self, text: &mut TextSystem, key: EditKey) -> bool {
        let refresh_completion = match self.completion_list_key(text, key) {
            ListKey::Used(used) => return used,
            ListKey::Refresh => true,
            ListKey::Passed => false,
        };
        // A list still waited for from a server (not shown yet): it never shows.
        if key == EditKey::Escape {
            self.dismiss_served_completion();
        }
        if key == EditKey::Escape && self.cards.param_hint.hide() {
            return true;
        }
        // A snippet's places: Tab goes through them before it expands or indents.
        if let Some(used) = self.tab_stop_key(text, key) {
            return used;
        }
        let page = self.tabs.get(self.active).map_or(10, |t| t.view.page_lines());
        if self.row_home_end_key(text, key)
            || self.row_move_key(text, (key, page))
            || self.folded_move_key(text, (key, page))
        {
            return true;
        }
        let doc_stub = self.opens_doc_stub(key);
        // Tab: expansions first (e.g. Emmet in HTML), then the usual indentation.
        if matches!(key, EditKey::Tab { shift: false }) && self.expand_abbreviation(text) {
            return true;
        }
        let changed = self.key_edit(text, (key, page));
        if doc_stub {
            self.fill_doc_comment(text);
        }
        if refresh_completion {
            self.completion_after_erase(text);
        }
        if changed {
            self.update_param_hint(false);
        }
        changed
    }

    /// A key while the completion list is open: moving in it, accepting, closing it.
    fn completion_list_key(&mut self, text: &mut TextSystem, key: EditKey) -> ListKey {
        if !self.completion.popup.is_open() {
            return ListKey::Passed;
        }
        match key {
            EditKey::Move { motion: Motion::Up, extend: false } => {
                self.completion.popup.move_selection(-1);
                return ListKey::Used(true);
            }
            EditKey::Move { motion: Motion::Down, extend: false } => {
                self.completion.popup.move_selection(1);
                return ListKey::Used(true);
            }
            EditKey::Move { motion: Motion::PageUp(_), .. } => {
                self.completion.popup.move_selection(-8);
                return ListKey::Used(true);
            }
            EditKey::Move { motion: Motion::PageDown(_), .. } => {
                self.completion.popup.move_selection(8);
                return ListKey::Used(true);
            }
            // Tab on a suggestion that writes only what's typed (a keyword named like a
            // template): the template is put, as without the list.
            EditKey::Tab { shift: false }
                if self.completion_is_typed() && self.expand_abbreviation(text) =>
            {
                self.completion.popup.close();
                self.completion.replace = None;
                self.dismiss_served_completion();
                return ListKey::Used(true);
            }
            EditKey::Enter { shift: false } | EditKey::Tab { shift: false } => {
                return ListKey::Used(self.accept_completion(text));
            }
            EditKey::Escape => {
                self.completion.popup.close();
                self.dismiss_served_completion();
                return ListKey::Used(true);
            }
            EditKey::Backspace { .. } => return ListKey::Refresh,
            _ => {
                self.completion.popup.close();
                self.dismiss_served_completion();
            }
        }
        ListKey::Passed
    }

    /// Home / End while lines wrap: to the row's start and end first (a second press, the
    /// line's). Whether it moved.
    fn row_home_end_key(&mut self, text: &mut TextSystem, key: EditKey) -> bool {
        if let EditKey::Move { motion: motion @ (Motion::LineStart | Motion::LineEnd), extend } =
            key
            && let Some(tab) = self.tabs.get_mut(self.active)
            && tab.view.wraps()
        {
            let end = motion == Motion::LineEnd;
            let (view, doc, folds) = (&mut tab.view, &tab.doc, &tab.folds);
            let targets: Vec<Option<usize>> = doc
                .selections()
                .iter()
                .map(|s| view.row_home_end((doc, folds), (s.head, end)))
                .collect();
            if targets.iter().any(Option::is_some) {
                let mut targets = targets.into_iter();
                let moved = doc.selections().transform(|s| {
                    let Some(Some(head)) = targets.next() else { return *s };
                    let anchor = if extend { s.anchor } else { head };
                    document::Selection { anchor, head, goal: None }
                });
                tab.doc.set_selections(moved);
                tab.view.reveal_cursor((&tab.doc, &tab.folds), (text, &self.palette));
                return true;
            }
        }
        false
    }

    /// ↑ / ↓ / PageUp / PageDown while lines wrap: over the rows shown, not the lines.
    fn row_move_key(&mut self, text: &mut TextSystem, (key, page): (EditKey, u32)) -> bool {
        if let EditKey::Move { motion, extend } = key
            && let Some(tab) = self.tabs.get_mut(self.active)
            && tab.view.wraps()
        {
            let rows = match motion {
                Motion::Up => -1,
                Motion::Down => 1,
                Motion::PageUp(_) => -i64::from(page),
                Motion::PageDown(_) => i64::from(page),
                _ => 0,
            };
            if rows != 0 {
                let (view, doc, folds) = (&mut tab.view, &tab.doc, &tab.folds);
                let palette = &self.palette;
                let moved = doc.selections().transform(|s| {
                    let goal = s.goal.map(|g| g as usize);
                    let step = ui_workbench::RowMove { head: s.head, goal, rows };
                    let (head, goal) = view.moved_by_rows((doc, folds), (text, palette), step);
                    let anchor = if extend { s.anchor } else { head };
                    let goal = u32::try_from(goal).unwrap_or(u32::MAX);
                    document::Selection { anchor, head, goal: Some(goal) }
                });
                tab.doc.set_selections(moved);
                tab.view.reveal_cursor((&tab.doc, &tab.folds), (text, &self.palette));
                return true;
            }
        }
        false
    }

    /// ↑ / ↓ / PageUp / PageDown with collapsed regions: over the lines displayed.
    fn folded_move_key(&mut self, text: &mut TextSystem, (key, page): (EditKey, u32)) -> bool {
        if let EditKey::Move { motion, extend } = key
            && let Some(tab) = self.tabs.get_mut(self.active)
            && tab.folds.has_any()
        {
            let (down, steps) = match motion {
                Motion::Up => (false, 1),
                Motion::Down => (true, 1),
                Motion::PageUp(_) => (false, page),
                Motion::PageDown(_) => (true, page),
                _ => (false, 0),
            };
            if steps > 0 {
                let folds = &tab.folds;
                let lines = tab.doc.buffer().line_count() as u32;
                commands::move_vertical(
                    &mut tab.doc,
                    (down, extend, &|line| {
                        let mut current = line as u32;
                        for _ in 0..steps {
                            match folds.next_visible(current, down, lines) {
                                Some(next) => current = next,
                                None if current == line as u32 => return None,
                                None => break,
                            }
                        }
                        Some(current as usize)
                    }),
                );
                tab.view.reveal_cursor((&tab.doc, &tab.folds), (text, &self.palette));
                return true;
            }
        }
        false
    }

    /// Enter after the language's doc block opener (`/**`) above a declaration: the block is to
    /// be filled in from the signature.
    fn opens_doc_stub(&self, key: EditKey) -> bool {
        let opener = matches!(key, EditKey::Enter { .. })
            .then(|| self.intelligence().and_then(|i| i.doc_rules()).map(|r| r.opener))
            .flatten();
        opener.is_some_and(|opener| {
            self.tabs.get(self.active).is_some_and(|tab| {
                let doc = &tab.doc;
                let head = doc.selections().primary().head;
                let buffer = doc.buffer();
                let line = buffer.line_of(head);
                doc.selections().len() == 1
                    && buffer.slice(buffer.line_start(line)..head).trim_end().ends_with(opener)
                    && buffer.slice(head..buffer.line_end(line)).trim().is_empty()
            })
        })
    }

    /// The key's edit or movement on every cursor (Enter indented by the syntax tree when it
    /// knows). Whether the text changed.
    fn key_edit(&mut self, text: &mut TextSystem, (key, page): (EditKey, u32)) -> bool {
        // Enter: indented by the syntax tree when it knows.
        let bases =
            if matches!(key, EditKey::Enter { .. }) { self.enter_bases() } else { Vec::new() };
        let base_of =
            |offset: usize| bases.iter().find(|(o, _)| *o == offset).and_then(|(_, b)| b.clone());
        let moves = matches!(key, EditKey::Move { .. } | EditKey::Escape);
        self.edit_folded(text, !moves, |doc| match key {
            EditKey::Move { motion, extend } => {
                let motion = match motion {
                    Motion::PageUp(_) => Motion::PageUp(page),
                    Motion::PageDown(_) => Motion::PageDown(page),
                    m => m,
                };
                commands::move_cursors(doc, motion, extend);
            }
            EditKey::Enter { .. } => commands::newline_with(doc, &base_of),
            EditKey::Backspace { word: true } => commands::delete_word_left(doc),
            EditKey::Backspace { word: false } => commands::backspace(doc),
            EditKey::Delete => commands::delete_forward(doc),
            EditKey::Tab { shift: false } => commands::indent(doc),
            EditKey::Tab { shift: true } => commands::outdent(doc),
            EditKey::Escape => {
                commands::collapse_to_primary(doc);
            }
        })
    }

    /// The word erased with the list open (nothing typed, no `.` before): the list closes, as
    /// it opened — only where a server answers (the built-in engine decides alone); else it's
    /// asked again.
    fn completion_after_erase(&mut self, text: &mut TextSystem) {
        let erased = self.tabs.get(self.active).is_some_and(|t| {
            let head = t.doc.selections().primary().head;
            self.served_at(head).uses_server() && !self.suggests_after_erase(&t.text(), head)
        });
        if erased {
            self.completion.popup.close();
            self.dismiss_served_completion();
        } else {
            self.update_completion(text);
        }
    }

    /// Fills in the doc block just opened (the cursor on the ` * ` line) with the lines
    /// generated by the language (`@param`, `@return`…), below an empty line for the description.
    pub(in crate::workbench) fn fill_doc_comment(&mut self, text: &mut TextSystem) {
        let Some(intel) = self.intelligence() else { return };
        let Some(tab) = self.tabs.get(self.active) else { return };
        let head = tab.doc.selections().primary().head;
        let lines = intel.doc_comment(&tab.text(), head);
        if lines.is_empty() {
            return;
        }
        let buffer = tab.doc.buffer();
        let line = buffer.line_of(head);
        // The current line's prefix, e.g. `     * `.
        let prefix = buffer.slice(buffer.line_start(line)..head);
        let star = prefix.trim_end();
        let mut insert = format!("\n{star}");
        for l in &lines {
            insert.push_str(&format!("\n{prefix}{l}"));
        }
        self.edit(text, |doc| {
            commands::insert_text(doc, &insert);
            commands::click(doc, (head, false, false));
        });
    }
}

/// What the open completion list made of a key.
enum ListKey {
    /// Taken by the list (whether it did anything): the key goes no further.
    Used(bool),
    /// A letter erased: the key edits, then the list is asked again.
    Refresh,
    /// Not the list's: the key goes on.
    Passed,
}

/// The key a view without text gets (the Git log, the local history: the navigation keys
/// too), with how far it reaches (⇧ extends, ⌥ / Ctrl by word, ⌘ to the end): a view that
/// reads it (a grid) does; the others get the key as before.
fn viewer_key_of(key: EditKey) -> (Option<ui_workbench::ViewerKey>, ui_workbench::KeyReach) {
    use ui_workbench::ViewerKey;
    let plain = ui_workbench::KeyReach::default();
    let reach = |word, extend| ui_workbench::KeyReach { word, extend };
    match key {
        EditKey::Backspace { word } => (Some(ViewerKey::Backspace), reach(word, false)),
        EditKey::Delete => (Some(ViewerKey::Delete), plain),
        EditKey::Enter { shift } => (Some(ViewerKey::Enter), reach(false, shift)),
        EditKey::Tab { shift } => (Some(ViewerKey::Tab), reach(false, shift)),
        EditKey::Escape => (Some(ViewerKey::Escape), plain),
        EditKey::Move { motion, extend } => match motion {
            Motion::Left => (Some(ViewerKey::Left), reach(false, extend)),
            Motion::Right => (Some(ViewerKey::Right), reach(false, extend)),
            // By word (⌥ / Ctrl): a field's word moves.
            Motion::WordLeft => (Some(ViewerKey::Left), reach(true, extend)),
            Motion::WordRight => (Some(ViewerKey::Right), reach(true, extend)),
            Motion::Up => (Some(ViewerKey::Up), reach(false, extend)),
            Motion::Down => (Some(ViewerKey::Down), reach(false, extend)),
            Motion::LineStart => (Some(ViewerKey::Home), reach(false, extend)),
            Motion::LineEnd => (Some(ViewerKey::End), reach(false, extend)),
            Motion::DocumentStart => (Some(ViewerKey::Home), reach(true, extend)),
            Motion::DocumentEnd => (Some(ViewerKey::End), reach(true, extend)),
            Motion::PageUp(_) => (Some(ViewerKey::PageUp), reach(false, extend)),
            Motion::PageDown(_) => (Some(ViewerKey::PageDown), reach(false, extend)),
        },
    }
}
