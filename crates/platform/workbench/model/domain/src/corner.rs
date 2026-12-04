//! A button a module puts in the editor's top-right corner for the files it knows by their
//! extension (an `.html` file's "Preview"), floating over the text where a preview's
//! Editor / Split / Preview switch is: the app draws it (the same bar, the same buttons), its
//! tooltip and its click; the click runs the module's command or, when it has a menu, opens it
//! under it (its list prepared first: what its rows show asked of the host, then its rows). One
//! may show its list's rows as buttons of their own instead (a page's browsers, each its mark). Nothing of the module is made for it: what it shows is known at start, and
//! what it does happens on the click.

use std::sync::Arc;

use command_model::CommandId;

extensions::shows!(FileCornerContribution);

/// A file's corner button.
#[derive(Clone)]
pub struct FileCornerContribution {
    /// Its id (ours, static).
    pub id: &'static str,
    /// The files it shows on: their extensions, lowercase, without the dot.
    pub extensions: &'static [&'static str],
    /// Its icon (a name of the app's set).
    pub icon: &'static str,
    /// Its tooltip's text key (`t(key)`).
    pub tooltip_key: &'static str,
    /// What a click runs (on the active file) when it has no menu; with one, the menu's own
    /// way of doing the same (the palette's).
    pub command: CommandId,
    /// The menu it opens under it in place of its command (`None`: none): prepared, its rows
    /// made for the active file, a row's id `<id>:<argument>`, a click on one run by the list.
    pub menu: Option<Arc<dyn crate::MenuList>>,
    /// Its list's rows shown as buttons of their own, in its place (`None`: one button): each
    /// with its row's icon (else this one's) and its label as its tooltip, made from memory as
    /// the corner is drawn (the browsers found, each its mark); a click runs the row.
    pub rows: Option<Arc<dyn crate::MenuList>>,
}

impl std::fmt::Debug for FileCornerContribution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileCornerContribution").field("id", &self.id).finish_non_exhaustive()
    }
}

impl FileCornerContribution {
    /// It shows on a file with extension `extension` (any case).
    pub fn shows_on(&self, extension: &str) -> bool {
        self.extensions.iter().any(|e| e.eq_ignore_ascii_case(extension))
    }

    /// The menu id of its row with `argument`.
    pub fn row_id(&self, argument: &str) -> String {
        format!("{}:{argument}", self.id)
    }

    /// The argument of a row's menu id, if the row is one of its menu's.
    pub fn argument<'a>(&self, menu_id: &'a str) -> Option<&'a str> {
        self.menu.as_ref()?;
        menu_id.strip_prefix(self.id)?.strip_prefix(':')
    }
}

#[cfg(test)]
#[path = "../tests/unit/corner.rs"]
mod tests;
