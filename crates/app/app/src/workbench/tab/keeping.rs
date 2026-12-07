//! A tab browsed or kept (plan 117): a file opened by a click (a row of the tree, a search's
//! result) takes its group's provisional tab, recycled by the next file browsed; asked for
//! itself (a double click, ↵, a definition), or changed, a tab stays.

/// Whether a tab stays or is the group's provisional one (a state: what the next file
/// browsed does with it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::workbench) enum Keeping {
    /// Browsed: the next file browsed in its group takes its place.
    Provisional,
    #[default]
    Kept,
}

/// What [`placement`] reads of a group's tab.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::workbench) struct TabFacts {
    pub provisional: bool,
    /// Its text changed since it was saved: never recycled.
    pub dirty: bool,
    /// A new, untitled tab with nothing in it.
    pub empty_untitled: bool,
}

/// Where a new tab goes among its group's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workbench) enum Placement {
    /// In the place of tab `i` (let go).
    Replace(usize),
    /// Beside the active one.
    Insert,
}

/// Where a new tab goes among `tabs`: in the place of an empty untitled tab alone (the first
/// file opened), or of the group's provisional one unchanged when it's browsed itself;
/// else beside the active one.
pub(in crate::workbench) fn placement(tabs: &[TabFacts], provisional: bool) -> Placement {
    if let [only] = tabs
        && only.empty_untitled
    {
        return Placement::Replace(0);
    }
    let recycled = tabs.iter().position(|t| t.provisional && !t.dirty);
    match recycled {
        Some(i) if provisional => Placement::Replace(i),
        _ => Placement::Insert,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/tab/keeping.rs"]
mod tests;
