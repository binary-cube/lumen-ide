//! A lane of the keyboard for rows a view routes itself (a tree whose clicks are the view's
//! hits, lists whose keys move across several): it has no place of its own — the view gives it
//! the focus when its rows are clicked — and takes what moves through rows (↑ ↓, Home / End,
//! Page Up / Down, → / ← on folders, ↵) and letters jumping to a name, writing them down for
//! the view to hand to its list or tree (`ListView::key`, `TreeView::key`, `typed`) or to do
//! itself. So the keys go to the rows clicked last, never to a field or a list beside them.
//! A part of the chain of responsibility the view's [`super::Controls`] walk.

use super::Control;
use crate::tools::panel::KeyReach;
use crate::{ViewerKey, row_keys};

/// What the rows were asked while they had the keys (a key with what it reaches: ⇧ choosing a
/// run).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowsAsked {
    Key(ViewerKey, KeyReach),
    Text(String),
}

/// What a lane takes besides the rows' keys; all off by default (a tree's lane).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaneLook {
    /// Tab kept, written down for the view (it hands the focus on as it says).
    pub keeps_tab: bool,
    /// Rows without folds: → / ← left to the others.
    pub flat: bool,
    /// Whatever is typed, a space too (the view gives it a meaning), not only letters.
    pub any_text: bool,
}

/// The rows' lane (see the module's doc).
#[derive(Debug)]
pub struct RowsLane<'a> {
    pub asked: &'a mut Option<RowsAsked>,
    pub look: LaneLook,
}

impl<'a> RowsLane<'a> {
    /// A tree's lane: the rows' keys and letters, writing to `asked`.
    pub fn new(asked: &'a mut Option<RowsAsked>) -> Self {
        Self { asked, look: LaneLook::default() }
    }

    /// The key is one the lane takes.
    fn takes(&self, key: ViewerKey) -> bool {
        match key {
            ViewerKey::Left | ViewerKey::Right => !self.look.flat,
            ViewerKey::Enter => true,
            ViewerKey::Tab => self.look.keeps_tab,
            _ => row_keys::is_row_key(key),
        }
    }
}

impl Control for RowsLane<'_> {
    fn focusable(&self) -> bool {
        true
    }

    fn keeps_tab(&self) -> bool {
        self.look.keeps_tab
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let used = self.takes(key);
        if used {
            *self.asked = Some(RowsAsked::Key(key, reach));
        }
        used
    }

    /// Letters (not spaces alone, nor controls): a name jumped to; anything with `any_text`.
    fn text(&mut self, typed: &str) -> bool {
        let letters = !typed.trim().is_empty() && !typed.chars().any(char::is_control);
        if !letters && !self.look.any_text {
            return false;
        }
        *self.asked = Some(RowsAsked::Text(typed.to_owned()));
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/control/lanes.rs"]
mod tests;
