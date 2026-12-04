//! The diagrams' rows moved through with the keys once the window is clicked into (no name
//! being typed): ↑ ↓, Home / End, Page Up / Down, → / ← unfolding and folding a folder (or
//! going up to it), ↵ opening a diagram (its tab then has the keyboard) or folding a folder —
//! the shared `ui_components::row_keys`. The row chosen is kept by its path (a listing again
//! keeps it).

use ui_components::row_keys::{self, At, Rows, Step};
use ui_components::{ToolPanelAction, ViewerKey};

use super::{DiagramsPanel, ROW_H};

/// The rows shown (the entries' places), as the keys see them.
struct Shown<'a> {
    panel: &'a DiagramsPanel,
    rows: Vec<usize>,
}

impl Rows for Shown<'_> {
    fn len(&self) -> usize {
        self.rows.len()
    }

    fn depth(&self, n: usize) -> usize {
        self.rows.get(n).and_then(|i| self.panel.entries.get(*i)).map_or(0, |e| e.depth)
    }

    fn folder(&self, n: usize) -> Option<bool> {
        let e = self.panel.entries.get(*self.rows.get(n)?)?;
        e.is_dir.then(|| !self.panel.folded.contains(&e.path))
    }

    fn name(&self, n: usize) -> &str {
        self.rows.get(n).and_then(|i| self.panel.entries.get(*i)).map_or("", |e| &e.name)
    }
}

impl DiagramsPanel {
    /// Letters typed while the window has the keys: the next entry starting with them chosen
    /// (`false`: not its keys, or none matches).
    pub(super) fn type_ahead(&mut self, text: &str) -> bool {
        // A key reaching the window: it has the keyboard.
        self.cursor.take_keys();
        let mut ahead = std::mem::take(&mut self.ahead);
        let shown = Shown { panel: self, rows: self.visible() };
        let current = self.cursor.chosen().and_then(|path| {
            shown.rows.iter().position(|i| self.entries.get(*i).is_some_and(|e| &e.path == path))
        });
        let found = ahead.typed(text, (current, kernel::time::now()), &shown);
        let path = found.and_then(|n| shown.rows.get(n)).and_then(|i| self.entries.get(*i));
        let path = path.map(|e| e.path.clone());
        self.ahead = ahead;
        let Some(path) = path else { return false };
        self.cursor.choose(path);
        true
    }

    /// A key on the rows: `true` if it moved or opened something.
    pub(super) fn row_key(&mut self, key: ViewerKey) -> bool {
        // A key reaching the window: it has the keyboard.
        self.cursor.take_keys();
        let shown = Shown { panel: self, rows: self.visible() };
        let row_h = (ROW_H * self.content_scale).round();
        let page = if row_h > 0.0 { (self.bounds.size.height / row_h) as usize } else { 1 };
        let current = self.cursor.chosen().and_then(|path| {
            shown.rows.iter().position(|i| self.entries.get(*i).is_some_and(|e| &e.path == path))
        });
        let Some(step) = row_keys::step(key, At { current, page }, &shown) else {
            // At an end, on a leaf: taken all the same.
            return row_keys::is_row_key(key);
        };
        let n = match step {
            Step::Select(n) | Step::Unfold(n) | Step::Fold(n) | Step::Open(n) => n,
        };
        let Some(entry) = shown.rows.get(n).and_then(|i| self.entries.get(*i)).cloned() else {
            return false;
        };
        match step {
            Step::Select(_) => {
                // Where something new goes, as a click says it: the folder, or the diagram's.
                let parent =
                    entry.path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
                self.current = Some(if entry.is_dir { entry.path.clone() } else { parent });
                self.cursor.choose(entry.path);
                let max = self.content_h - self.bounds.size.height;
                let view = (self.scroll, self.bounds.size.height, max);
                self.scroll = row_keys::scrolled_to((n as f32 * row_h, row_h), view);
            }
            Step::Unfold(_) => {
                self.folded.remove(&entry.path);
            }
            Step::Fold(_) => {
                self.folded.insert(entry.path);
            }
            Step::Open(_) if entry.is_dir => {
                if !self.folded.remove(&entry.path) {
                    self.folded.insert(entry.path);
                }
            }
            Step::Open(_) => {
                self.action = Some(ToolPanelAction::Open { path: entry.path, line: 0 });
                // Its tab opened: the keyboard goes to it.
                self.cursor.hand_over();
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/window/keys.rs"]
mod tests;
