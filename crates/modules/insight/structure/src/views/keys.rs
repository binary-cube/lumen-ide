//! The outline's rows moved through with the keys once the panel is clicked into: ↑ ↓,
//! Home / End, Page Up / Down, ← up to the declaration holding it, ↵ revealing the one chosen
//! in the editor (which then has the keyboard) — the shared `ui_components::row_keys`. The
//! row lit is the one chosen while the panel has the keys, the one at the cursor otherwise.

use ui_components::ToolPanelAction;
use ui_components::ViewerKey;
use ui_components::row_keys::{self, At, Rows, Step};

use super::panel::StructurePanel;

/// How many rows a page holds when the panel's height isn't known yet.
const PAGE: usize = 10;

/// The outline's rows, as the keys see them (none folds).
struct Outline<'a>(&'a StructurePanel);

impl Rows for Outline<'_> {
    fn len(&self) -> usize {
        self.0.nodes.len()
    }

    fn depth(&self, i: usize) -> usize {
        self.0.nodes.get(i).map_or(0, |n| n.depth)
    }

    fn folder(&self, _: usize) -> Option<bool> {
        None
    }

    fn name(&self, i: usize) -> &str {
        self.0.nodes.get(i).map_or("", |n| n.label.as_str())
    }
}

impl StructurePanel {
    /// The outline row lit: the one chosen while the panel has the keys, else the one at the
    /// cursor.
    pub(crate) fn lit_row(&self) -> Option<usize> {
        let chosen = self.cursor.chosen().copied().filter(|_| self.cursor.keyed());
        match chosen.filter(|i| *i < self.nodes.len()) {
            Some(i) => Some(i),
            None => self.nodes.iter().position(|n| n.active),
        }
    }

    /// A key on the outline: `true` if it moved or revealed something.
    pub(crate) fn row_key(&mut self, key: ViewerKey) -> bool {
        // A key reaching the panel: it has the keyboard.
        self.cursor.take_keys();
        let page =
            if self.row_h > 0.0 { (self.bounds.size.height / self.row_h) as usize } else { PAGE };
        let at = At { current: self.lit_row(), page };
        match row_keys::step(key, at, &Outline(self)) {
            Some(Step::Select(i)) => {
                self.cursor.choose(i);
                self.scroll_to_active = true;
            }
            Some(Step::Open(i)) => {
                let Some(node) = self.nodes.get(i) else { return false };
                self.action = Some(ToolPanelAction::Reveal(node.offset));
                // The declaration shown: the editor takes the keyboard.
                self.cursor.hand_over();
            }
            // At an end, on the top level: taken all the same.
            Some(Step::Unfold(_) | Step::Fold(_)) | None => return row_keys::is_row_key(key),
        }
        true
    }

    /// Letters typed while the panel has the keys: the next declaration starting with them
    /// chosen (`false`: not its keys, or none matches).
    pub(crate) fn type_ahead(&mut self, text: &str) -> bool {
        // A key reaching the panel: it has the keyboard.
        self.cursor.take_keys();
        let now = (self.lit_row(), kernel::time::now());
        let mut ahead = std::mem::take(&mut self.ahead);
        let found = ahead.typed(text, now, &Outline(self));
        self.ahead = ahead;
        let Some(i) = found else { return false };
        self.cursor.choose(i);
        self.scroll_to_active = true;
        true
    }

    /// The declaration chosen (its name and level), to be found again in an outline made anew.
    pub(crate) fn chosen_declaration(&self) -> Option<(String, usize)> {
        let node = self.cursor.chosen().and_then(|i| self.nodes.get(*i))?;
        Some((node.label.clone(), node.depth))
    }

    /// `chosen` found again in the outline made anew (gone: none chosen).
    pub(crate) fn choose_again(&mut self, chosen: Option<(String, usize)>) {
        let Some((label, depth)) = chosen else { return };
        match self.nodes.iter().position(|n| n.label == label && n.depth == depth) {
            Some(i) => self.cursor.choose(i),
            None => self.cursor.forget(),
        }
    }

    /// A click on an outline row: chosen, the panel having the keys.
    pub(crate) fn choose_at(&mut self, action: &ToolPanelAction) {
        let row = match action {
            ToolPanelAction::Reveal(offset) => self.nodes.iter().position(|n| n.offset == *offset),
            _ => None,
        };
        // A row of the outline chosen; another target (a usage, a problem) keeps the row lit
        // (the one chosen, else the one at the cursor).
        let Some(row) = row.or_else(|| self.lit_row()) else { return };
        self.cursor.click(row);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/keys.rs"]
mod tests;
