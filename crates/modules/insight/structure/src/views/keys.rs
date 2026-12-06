//! The outline's rows moved through with the keys once the panel is clicked into: ↑ ↓,
//! Home / End, Page Up / Down, → / ← opening and folding a class (← on a member: up to the
//! declaration holding it), ↵ revealing the one chosen in the editor (which then has the
//! keyboard), letters jumping to a name — the shared tree's.
//! The row lit is the one chosen while the panel has the keys, the one at the cursor otherwise.

use ui_components::ToolPanelAction;
use ui_components::ViewerKey;
use ui_components::list_view::ListEvent;
use ui_components::row_keys;

use super::panel::StructurePanel;
use crate::Rgba;

/// The rows' colors don't matter to the keys.
const NO_COLORS: (Rgba, Rgba) = (Rgba::TRANSPARENT, Rgba::TRANSPARENT);

impl StructurePanel {
    /// The outline row lit: the one chosen while the panel has the keys, else the one at the
    /// cursor.
    pub(crate) fn lit_row(&self) -> Option<usize> {
        let keyed = self.outline.0.list().cursor().keyed();
        self.kept.filter(|i| keyed && *i < self.nodes.len()).or_else(|| self.at_cursor_row())
    }

    /// The outline row of the declaration at the cursor.
    fn at_cursor_row(&self) -> Option<usize> {
        self.nodes.iter().position(|n| n.active)
    }

    /// Where the keys start: the row they chose last, else the one at the cursor (chosen in
    /// the tree, so ↓ goes on from it, never from the top).
    fn start_keys(&mut self) {
        let start = self.kept.filter(|i| *i < self.nodes.len()).or_else(|| self.at_cursor_row());
        match start {
            Some(i) => self.outline.0.list_mut().choose(i),
            None => self.outline.0.list_mut().cursor_mut().forget(),
        }
    }

    /// The row chosen in the tree, kept as the keys' (`chosen` and its scroll follow).
    fn keep_chosen(&mut self) {
        self.kept = self.outline.0.list().chosen().copied();
        self.scroll_to_active = true;
    }

    /// The row the tree shows chosen: the keys' while the panel has them, else the one at the
    /// cursor (none outside declarations); the keys' is kept apart meanwhile.
    pub(crate) fn follow_lit(&mut self) {
        match self.lit_row() {
            Some(i) => self.outline.0.list_mut().choose(i),
            None => self.outline.0.list_mut().cursor_mut().forget(),
        }
    }

    /// A key on the outline: `true` if it moved or revealed something.
    pub(crate) fn row_key(&mut self, key: ViewerKey) -> bool {
        self.start_keys();
        // ↵ shows the declaration in the editor, a class too (its chevron, → and ← fold it).
        if key == ViewerKey::Enter {
            self.outline.0.list_mut().cursor_mut().take_keys();
            let Some(i) = self.lit_row() else { return false };
            let Some(node) = self.nodes.get(i) else { return false };
            self.action = Some(ToolPanelAction::Reveal(node.offset));
            self.kept = Some(i);
            self.outline.0.list_mut().cursor_mut().hand_over();
            return true;
        }
        let Self { outline, nodes, outline_generation, .. } = self;
        let source = super::outline::OutlineRows {
            nodes,
            generation: *outline_generation,
            colors: NO_COLORS,
        };
        match outline.0.key(key, &source) {
            Some(ListEvent::Chosen(_)) => self.keep_chosen(),
            Some(ListEvent::Toggled(i)) => self.note_fold(i),
            Some(ListEvent::Opened(i)) => {
                self.kept = Some(i);
                let Some(node) = self.nodes.get(i) else { return false };
                self.action = Some(ToolPanelAction::Reveal(node.offset));
            }
            // At an end, on the top level: taken all the same.
            _ => return row_keys::is_row_key(key),
        }
        true
    }

    /// Letters typed while the panel has the keys: the next declaration starting with them
    /// chosen (`false`: not its keys, or none matches).
    pub(crate) fn type_ahead(&mut self, text: &str) -> bool {
        self.start_keys();
        let Self { outline, nodes, outline_generation, .. } = self;
        let source = super::outline::OutlineRows {
            nodes,
            generation: *outline_generation,
            colors: NO_COLORS,
        };
        if outline.0.typed(text, &source).is_none() {
            return false;
        }
        self.keep_chosen();
        true
    }

    /// The declaration chosen (its name and level), to be found again in an outline made anew.
    pub(crate) fn chosen_declaration(&self) -> Option<(String, usize)> {
        let node = self.kept.and_then(|i| self.nodes.get(i))?;
        Some((node.label.clone(), node.depth))
    }

    /// `chosen` found again in the outline made anew (gone: none chosen).
    pub(crate) fn choose_again(&mut self, chosen: Option<(String, usize)>) {
        let Some((label, depth)) = chosen else { return };
        self.kept = self.nodes.iter().position(|n| n.label == label && n.depth == depth);
    }

    /// A click on another target than a row (a usage, a problem, the declaration's header):
    /// the panel has the keys, the row lit (the one chosen, else the one at the cursor) chosen.
    pub(crate) fn choose_at(&mut self) {
        let Some(row) = self.lit_row() else { return };
        self.kept = Some(row);
        self.outline.0.list_mut().choose(row);
        self.outline.0.list_mut().cursor_mut().click(row);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/keys.rs"]
mod tests;
