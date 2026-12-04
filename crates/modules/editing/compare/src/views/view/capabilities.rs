//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for Compare {
    fn status(&self) -> Option<String> {
        if let Some(resolving) = &self.resolving {
            return Some(resolving_status(resolving));
        }
        Some(tr!("compare.changes", count = self.changes() as i64))
    }
}

impl ui_components::Pointing for Compare {
    /// A press: `clicks` in a row select a word (two) or a line (three) in the code.
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.press_clicks = clicks;
        let action = self.click(p);
        self.press_clicks = 1;
        action
    }

    /// A separator held or under the mouse: its resize cursor; a bar's (over it, or held):
    /// the bar's; on the code, the text's; else its parts' (a button's hand).
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        let part = self.controls.cursor_at(p);
        let selectable = matches!(
            self.hits.iter().rev().find(|(r, _)| r.contains(p)),
            None | Some((_, Hit::Select(_)))
        );
        if self.resizing || part == Some(ViewerCursor::ResizeHorizontal) {
            Some(ViewerCursor::ResizeHorizontal)
        } else if let Some(bar) = self.controls.bar_cursor(p) {
            // A bar across lies over the code: its own cursor, never the text's.
            Some(bar)
        } else if selectable && self.code_at(p).is_some() {
            Some(ViewerCursor::Text)
        } else {
            part
        }
    }
}

impl ui_components::Selecting for Compare {
    /// What's selected: in the part with the keys (the field written by hand), else in a
    /// column.
    fn selected_text(&self) -> Option<String> {
        if self.controls.focused().is_none() {
            return self.selection_text();
        }
        self.controls.selected_text_with(|part| match part {
            FIELD => self
                .resolving
                .as_ref()
                .and_then(|r| r.by_hand.as_ref())
                .map(|f| f as &dyn ui_components::control::Control),
            _ => None,
        })
    }

    /// ⌘A: the column selected last (else the one under the mouse, else the right one).
    fn select_all(&mut self) -> bool {
        // A part with the keys (the field written by hand) keeps ⌘A for itself.
        if !self.loaded || self.with_controls(|c, _| c.focused()).is_some() {
            return false;
        }
        let which =
            self.selection.map(|s| s.which).or_else(|| self.code_at(self.pointer)).unwrap_or(2);
        self.select_column(which);
        true
    }
}

impl ui_components::Placed for Compare {
    /// Word wrap: its columns' lines go on in rows under them (no scroll across then).
    fn set_text_options(&mut self, options: &ui_components::TextOptions) {
        self.wrap = options.word_wrap;
    }
    fn follows_text_options(&self) -> bool {
        true
    }
}

impl ui_components::Upkeep for Compare {
    fn working(&self) -> bool {
        self.diffing.model().busy
    }

    fn is_animating(&self) -> bool {
        self.controls.is_animating()
    }
}

impl ui_components::FileView for Compare {
    fn is_dirty(&self) -> bool {
        match &self.resolving {
            // Not written yet: closing it leaves the conflict as it was.
            Some(resolving) => {
                self.loaded && !resolving.written && resolving.chosen.contains(&true)
            }
            None => {
                !self.saved
                    && self.writable()
                    && self.merge
                    && self.picks.iter().any(|&p| p != self.default_pick())
            }
        }
    }

    fn save(&mut self) -> std::io::Result<()> {
        if !self.can_save() {
            return Ok(());
        }
        if let Some(resolving) = &mut self.resolving {
            // Written as ours was (its line endings); the comparison stays as it is.
            let (crlf, trailing) = (self.crlf.0, self.trailing_newline.0);
            let newline = if crlf { "\r\n" } else { "\n" };
            let mut text = match &resolving.by_hand {
                Some(field) => field.text().replace('\n', newline),
                None => {
                    compose((&self.left, &self.right), (&self.chunks, &self.picks)).join(newline)
                }
            };
            if trailing && !text.ends_with('\n') {
                text.push_str(newline);
            }
            resolving.written = true;
            self.pending = Some(ViewerAction::SaveText { path: resolving.result.clone(), text });
            return Ok(());
        }
        let (path, crlf, trailing) = match self.target() {
            Side::Left => (&self.left_path, self.crlf.0, self.trailing_newline.0),
            Side::Right => (&self.right_path, self.crlf.1, self.trailing_newline.1),
        };
        let mut text = self.result().join(if crlf { "\r\n" } else { "\n" });
        if trailing {
            text.push_str(if crlf { "\r\n" } else { "\n" });
        }
        // Saved by the app from the file's tab (it shows the result; the save is announced:
        // the local history, a remote project's upload).
        self.pending = Some(ViewerAction::SaveText { path: path.clone(), text });
        // The written file becomes its new side: the comparison continues from there (its
        // differences found on a thread: a big file's take a while).
        let lines: Vec<String> = self.result();
        self.diff_saved(self.target(), lines);
        Ok(())
    }
}

impl ui_components::TextEditing for Compare {
    /// The field written by hand, while it's open, has the keys and the typing.
    fn wants_text(&self) -> bool {
        self.controls.focused() == Some(FIELD)
    }

    fn text_input(&mut self, text: &str) -> bool {
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    /// The arrows go from change to change (navigation, not remapped).
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        match key {
            // Esc: what's selected goes first.
            ViewerKey::Escape if self.selection.is_some() => {
                self.selection = None;
                true
            }
            ViewerKey::Down => self.command("next"),
            ViewerKey::Up => self.command("previous"),
            _ => false,
        }
    }

    /// A part with the keys (the field written by hand) takes them all; else the view's.
    fn edit_key_with(&mut self, key: ViewerKey, reach: ui_components::KeyReach) -> bool {
        let (used, focused) =
            self.with_controls(|c, parts| (c.key(parts, key, reach), c.focused()));
        match (used, focused) {
            (Some(_), _) => true,
            (None, Some(_)) => false,
            (None, None) => self.edit_key(key),
        }
    }

    fn paste(&mut self, text: &str) -> bool {
        self.text_input(text)
    }
}
