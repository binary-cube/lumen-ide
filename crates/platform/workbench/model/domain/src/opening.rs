//! A file asked to open, and how: browsing (its group's provisional tab, recycled by the next
//! file browsed) or kept (a tab of its own). A module says only what it asks; the app decides
//! where the file goes (its tabs, its setting), so no module knows of tabs.

use std::path::PathBuf;

/// How a file is asked to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Opening {
    /// Browsed (a row clicked, a list walked with the keys): in its group's provisional tab,
    /// which the next file browsed takes over unless it was kept meanwhile.
    Provisional,
    /// Asked for itself (a double click, ↵, a definition, a link): a tab that stays.
    #[default]
    Kept,
}

/// A file asked to open: where in it, and how. A builder, each step giving the value back:
/// `FileOpening::of(path).at(line, Some(column)).provisional()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOpening {
    /// The file (absolute).
    pub path: PathBuf,
    /// The place shown: a line and maybe a column, both 0-based (`None`: where it was).
    pub place: Option<(u32, Option<u32>)>,
    pub opening: Opening,
    /// A look while moving through rows with the keys: opened only while files browsed go
    /// to a provisional tab (the app's setting on); off, nothing opens, as before it.
    pub glance: bool,
}

impl FileOpening {
    /// `path` asked for itself, at no place.
    pub fn of(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into(), place: None, opening: Opening::Kept, glance: false }
    }

    /// At `line` and maybe `column` (0-based).
    pub fn at(self, line: u32, column: Option<u32>) -> Self {
        Self { place: Some((line, column)), ..self }
    }

    /// At `line` and maybe `column` as written (1-based: a `file:line:column` link, a
    /// stack's frame), when a line is given; 0 counts as the first.
    pub fn written_at(self, line: Option<u32>, column: Option<u32>) -> Self {
        let Some(line) = line else { return self };
        self.at(line.saturating_sub(1), column.map(|c| c.saturating_sub(1)))
    }

    /// Browsed: in its group's provisional tab.
    pub fn provisional(self) -> Self {
        self.opening(Opening::Provisional)
    }

    /// A look while the keys move through rows (a row rested on): browsed, and only while
    /// browsing has a provisional tab.
    pub fn glance(self) -> Self {
        Self { glance: true, ..self.provisional() }
    }

    /// Opened as `opening` says (a row's click count decides it).
    pub fn opening(self, opening: Opening) -> Self {
        Self { opening, ..self }
    }

    /// It's browsed (in the provisional tab).
    pub fn is_provisional(&self) -> bool {
        self.opening == Opening::Provisional
    }
}

impl Opening {
    /// A row's press with `clicks` clicks: one browses, two (or more) keep.
    pub fn of_clicks(clicks: u32) -> Self {
        if clicks >= 2 { Self::Kept } else { Self::Provisional }
    }
}

#[cfg(test)]
#[path = "../tests/unit/opening.rs"]
mod tests;
