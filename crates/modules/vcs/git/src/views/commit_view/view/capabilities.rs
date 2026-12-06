//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for CommitView {
    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        let (r, state) = self.badges.iter().rev().find(|(r, _)| r.contains(p))?;
        Some(ui_components::Tip::new(*r, crate::views::files_tree::state_name(*state)))
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // A divider dragged keeps its cursor wherever the pointer goes (the parts answer
        // only where the mouse hovered).
        let divider = self.dividers.0.iter().find_map(|divider| divider.cursor(p));
        divider.or_else(|| {
            // A bar (over it, or held) over everything under it.
            if let Some(bar) = self.controls.bar_cursor(p) {
                return Some(bar);
            }
            // A hunk's buttons are over the code: theirs first.
            let hit = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
            if matches!(hit, Some(Hit::StageHunk(_) | Hit::DiscardHunk(_))) {
                return Some(ViewerCursor::Pointer);
            }
            if let Some(cursor) = self.controls.cursor_at(p) {
                return Some(cursor);
            }
            Some(match hit? {
                Hit::Message => ViewerCursor::Text,
                Hit::Commit if !self.can_commit() => ViewerCursor::Arrow,
                _ => ViewerCursor::Pointer,
            })
        })
    }

    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.mods = mods;
        let action = self.press(p, clicks);
        self.mods = ui_components::PressMods::default();
        action
    }

    /// Docked in the Git window (a bottom window's view): the same press, its modifiers
    /// kept (⇧ / ⌘ choose several files there too).
    fn press_with(
        &mut self,
        p: Point,
        clicks: u32,
        mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.pointer_down(p, clicks, mods)
    }
}

impl ui_components::Selecting for CommitView {
    /// Read from `&self`: the lane with the keys' own.
    fn selected_text(&self) -> Option<String> {
        if self.keys() == Keys::Places {
            let selected = self.places_filter.input.selected_text();
            return (!selected.is_empty()).then(|| selected.to_owned());
        }
        if let Some(code) = self.selected_code() {
            return Some(code);
        }
        let selected = self.message.selected_text();
        (!selected.is_empty()).then(|| selected.to_owned())
    }
}

impl ui_components::Placed for CommitView {
    /// Word wrap: the changes' lines go on in rows under them (no scroll sideways then).
    fn set_text_options(&mut self, options: &ui_components::TextOptions) {
        self.wrap = options.word_wrap;
    }
    fn follows_text_options(&self) -> bool {
        true
    }
}

impl ui_components::Upkeep for CommitView {
    fn is_animating(&self) -> bool {
        self.controls.is_animating()
            || self.place_tree.is_animating()
            || self.file_lists.views.iter().any(|v| v.is_animating())
    }

    /// The panes' scrollbars and the message's fading: a frame when they next change.
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        let lists = self.file_lists.views.iter().filter_map(|v| v.next_frame());
        [self.controls.next_frame(), self.place_tree.next_frame()]
            .into_iter()
            .flatten()
            .chain(lists)
            .min()
    }
}

impl ui_components::InTab for CommitView {
    /// Opened again in another group (split): the same repository.
    fn mirror_data(&self) -> Option<Box<dyn std::any::Any>> {
        let repo = Arc::clone(self.repo.as_ref()?);
        Some(Box::new(CommitData { repo, project: self.project, docked: false }))
    }

    /// Docked, a fixed tab of the Git window (made again at the next start); else a tab.
    fn closable(&self) -> bool {
        !self.docked
    }

    fn restorable(&self) -> bool {
        self.docked
    }

    fn panel_key(&self) -> Option<&'static str> {
        self.docked.then_some(KEY)
    }

    /// Made again where there's no repository any more: it goes.
    fn closed(&self) -> bool {
        self.gone
    }
}

impl ui_components::TextEditing for CommitView {
    fn wants_text(&self) -> bool {
        true
    }

    /// The message takes several lines (a summary, a blank line, the details).
    fn field_takes_lines(&self) -> bool {
        self.keys() == Keys::Message
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.take_text(text, false)
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, ui_components::KeyReach::default())
    }

    /// To the lane with the keys ([`super::super::parts`]); Tab moves between the message and the
    /// lists (to the lists only when there are files), Esc or Tab from the places' filter
    /// back to the message. ⌘ / Ctrl+↵ commits (the view's `commit`).
    fn edit_key_with(&mut self, key: ViewerKey, reach: ui_components::KeyReach) -> bool {
        match self.with_controls(|c, parts| c.key(parts, key, reach)) {
            Some(MESSAGE) if key == ViewerKey::Tab => {
                if !self.files().is_empty() {
                    self.set_keys(Keys::Lists);
                }
            }
            Some(PLACES) if std::mem::take(&mut self.leave_places) => {
                self.set_keys(Keys::Message);
            }
            Some(PLACE_ROWS) => self.place_asked_now(),
            Some(LISTS) => {
                if let Some(ui_components::control::RowsAsked::Key(key, reach)) =
                    self.lists_asked.take()
                {
                    self.lists_key(key, reach);
                }
            }
            Some(_) => {}
            None => return false,
        }
        true
    }

    fn paste(&mut self, text: &str) -> bool {
        self.take_text(text, true)
    }
}
