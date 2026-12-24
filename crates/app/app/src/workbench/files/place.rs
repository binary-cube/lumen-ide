//! A place in a file the cursor goes to (a definition, a search's result, a link's
//! `file:line:column`, a panel's row): gone to at once when the file's tab is here, else kept
//! on the file's reading and gone to when its document arrives (`opening.rs`). The window
//! never waits for a file to be read to jump into it.
//!
//! A command: the place is a value told now or later, the same way. What's read of a line to
//! find a column is bounded (a minified file's line is hundreds of megabytes).

use document::TextBuffer;
use std::path::Path;

use super::*;

/// What's read of a line for its indentation (bytes).
const INDENT_READ: usize = 4 * 1024;

/// Where in a file the cursor goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workbench) enum Place {
    /// A byte offset (clamped to the text).
    Offset(usize),
    /// A line's text, after its indentation (0-based).
    Line(usize),
    /// A line and a column in characters (both 0-based).
    Position(usize, usize),
}

impl Place {
    /// Its offset in `buffer` (clamped: a line past the end is the last one).
    pub(in crate::workbench) fn offset_in(self, buffer: &TextBuffer) -> usize {
        let line_of = |line: usize| line.min(buffer.line_count().saturating_sub(1));
        match self {
            Place::Offset(offset) => offset.min(buffer.len()),
            Place::Line(line) => {
                let line = line_of(line);
                let mut start = String::new();
                buffer.write_line_upto(line, INDENT_READ, &mut start);
                let indent = start.len() - start.trim_start().len();
                buffer.line_start(line) + indent
            }
            Place::Position(line, column) => {
                let line = line_of(line);
                buffer.char_offset(buffer.line_start(line), (column, buffer.line_end(line)))
            }
        }
    }
}

impl Workbench {
    /// The cursor at `place` in the active tab, centered; the editor takes the keys.
    pub(in crate::workbench) fn go_to(&mut self, text: &mut TextSystem, place: Place) -> bool {
        self.move_focus(Focus::Editor);
        self.jump(text, |doc| {
            let at = place.offset_in(doc.buffer());
            commands::click(doc, (at, false, false));
        })
    }

    /// `path` shown with the cursor at `place`: at once when it's the active file or open
    /// already, else when it's read (on a worker: nothing waits). `false`: it can't be opened.
    pub(in crate::workbench) fn open_at(
        &mut self,
        text: &mut TextSystem,
        (path, place): (&Path, Place),
    ) -> bool {
        // Only a large file's start shown: the place waits for the whole (below).
        let active = self.tabs.get(self.active).filter(|t| !t.partial);
        if active.map(Self::index_path).as_deref() == Some(path) {
            return self.go_to(text, place);
        }
        let open = self.tabs.iter().any(|t| t.doc.path() == Some(path) && !t.partial);
        if open || self.from_app.waker.is_none() {
            if let Err(e) = self.open_file(path) {
                tracing::warn!(path = %path.display(), error = %e, "can't open");
                return false;
            }
            return self.go_to(text, place);
        }
        if let Err(e) = self.show_file_then(path, Some(place)) {
            tracing::warn!(path = %path.display(), error = %e, "can't open");
            return false;
        }
        self.move_focus(Focus::Editor);
        true
    }

    /// The place a file's reading kept, gone to now its tab is here (needs the text system:
    /// before a frame). A file browsed (its tab provisional) leaves the keys where the
    /// browsing goes on, as it did when it was asked.
    pub(in crate::workbench) fn go_to_pending_place(&mut self, text: &mut TextSystem) {
        let Some((path, place)) = self.going_to.place.take() else { return };
        let keys = self.focus.owner;
        let browsed = self.tabs.iter().any(|t| {
            t.doc.path() == Some(path.as_path())
                && t.keeping == crate::workbench::tab::keeping::Keeping::Provisional
        });
        self.open_at(text, (&path, place));
        if browsed {
            self.move_focus(keys);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/files/place.rs"]
mod tests;
