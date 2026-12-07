//! The guide of the chosen row's folder, drawn stronger (a tree's).

/// The guide drawn stronger: the chosen row's folder's level, over the rows it holds (their
/// places among those shown), for the rows shown and the row chosen it was found for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ActiveGuide {
    pub(crate) found_for: (u64, usize),
    pub(crate) level: usize,
    /// The rows it's stronger on: from the first, up to the one past the last.
    pub(crate) rows: (usize, usize),
}

impl ActiveGuide {
    /// Row `n` (among those shown) is one it's stronger on.
    pub(crate) fn holds(&self, n: usize) -> bool {
        (self.rows.0..self.rows.1).contains(&n)
    }
}
