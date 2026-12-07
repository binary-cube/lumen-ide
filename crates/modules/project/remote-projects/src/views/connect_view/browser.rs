//! What the server's folders look like from the view (steps 2 and 3): a path left out, the
//! exclusions in full (the model decides, the view asks).

use super::*;

impl ConnectView {
    /// `path` (relative) is left out: it or a folder above it is.
    #[cfg(test)]
    pub(super) fn is_excluded(&self, path: &str) -> bool {
        self.model().is_excluded(path)
    }

    /// Exclusions with their full paths on the server.
    pub(super) fn exclusions(&self) -> Vec<String> {
        self.model().exclusions()
    }
}
