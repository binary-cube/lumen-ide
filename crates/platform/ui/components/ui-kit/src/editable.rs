//! What every text field does the same way ([`EditableText`]): the edit commands (select
//! all, cut, undo, redo) and the text transforms (`kernel::transforms`: a case changed…),
//! written once over a field's few basic operations. A field (one line, several lines, a
//! module's own) implements those and gets the rest: a template method, each field only its
//! steps.

use kernel::transforms::{TextTransform, named, word_around};

/// What an edit command did to a field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edited {
    /// The field took it (else another part may).
    pub used: bool,
    /// Its text changed (what follows it, a list filtered, looks again).
    pub changed: bool,
}

/// Whether `id` is an edit command every field runs ([`EditableText::edit_command`]): what a
/// part routing commands to its field asks, never a list of ids of its own.
pub fn is_edit_command(id: &str) -> bool {
    matches!(id, "select_all" | "cut" | "undo" | "redo") || named(id).is_some()
}

/// A text field's basic operations, and what every field does with them.
pub trait EditableText {
    /// Its whole text.
    fn editable_text(&self) -> &str;
    /// The selection's ends: where it began and where the caret is (bytes).
    fn ends(&self) -> (usize, usize);
    /// The selection set: from `anchor` to the caret at `caret` (bytes, on characters).
    fn set_ends(&mut self, anchor: usize, caret: usize);
    /// The selection replaced by `text`, one undo step, the caret after it.
    fn replace(&mut self, text: &str);
    fn undo_step(&mut self) -> bool;
    fn redo_step(&mut self) -> bool;
    /// Its text isn't shown (a password): never transformed.
    fn hidden(&self) -> bool {
        false
    }

    /// Edit command `id` run on the field: `select_all`, `cut` (what's selected deleted: the
    /// app has copied it; nothing selected, not used), `undo`, `redo`, or a text transform's
    /// id. `None`: not one of them
    /// (the field's own commands go on).
    fn edit_command(&mut self, id: &str) -> Option<Edited> {
        let done = |changed: bool| Edited { used: true, changed };
        Some(match id {
            "select_all" => {
                let all = self.editable_text().len();
                self.set_ends(0, all);
                done(false)
            }
            // Nothing selected: not used (what holds the field may give it a meaning).
            "cut" => {
                let (a, b) = self.ends();
                let had = a != b;
                if had {
                    self.replace("");
                }
                Edited { used: had, changed: had }
            }
            "undo" | "redo" => {
                let moved = if id == "redo" { self.redo_step() } else { self.undo_step() };
                Edited { used: moved, changed: moved }
            }
            _ => done(self.transform(named(id)?)),
        })
    }

    /// The selection (or the word at the caret, when `transform` works on it) changed by
    /// `transform`, one undo step: what was selected stays selected over its new text, the
    /// same way round; a caret stays where it was in its word. `false`: nothing changed (a
    /// hidden text never is).
    fn transform(&mut self, transform: &TextTransform) -> bool {
        if self.hidden() {
            return false;
        }
        let (anchor, caret) = self.ends();
        let range = if anchor != caret {
            anchor.min(caret)..anchor.max(caret)
        } else if transform.word_at_caret {
            let Some(word) = word_around(self.editable_text(), caret) else { return false };
            word
        } else {
            return false;
        };
        let old = &self.editable_text()[range.clone()];
        let Some(new) = (transform.apply)(&[old]).into_iter().next() else { return false };
        if new == old {
            return false;
        }
        self.set_ends(range.start, range.end);
        self.replace(&new);
        let (_, end) = self.ends();
        match () {
            () if anchor == caret => self.set_ends(caret.min(end), caret.min(end)),
            () if caret < anchor => self.set_ends(end, range.start),
            () => self.set_ends(range.start, end),
        }
        true
    }
}

#[cfg(test)]
#[path = "../tests/unit/editable.rs"]
mod tests;
