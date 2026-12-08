//! A note: its metadata (`note.toml`: title, color, labels, its main page, when it was made
//! and changed) and what's read of it beside (its pages' names, the start of its main
//! page's text). Its text is its pages: Markdown, as long as it needs, never in the
//! metadata.

use crate::ids::{LabelId, NoteId};
use crate::names;

/// The longest title kept (characters).
pub const MAX_TITLE: usize = 200;
/// How many labels a note carries at most.
pub const MAX_LABELS: usize = 32;
/// How many pages a note lists at most.
pub const MAX_PAGES: usize = 500;
/// How many attachments a note lists at most (in its tree).
pub const MAX_ATTACHMENTS: usize = 1000;

/// A note's metadata, as kept in its `note.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteMeta {
    pub title: String,
    /// A tag color's name (`red`, `blue`); `None`: none.
    pub color: Option<String>,
    pub labels: Vec<LabelId>,
    /// Its main page (a file of its `pages/`).
    pub main: String,
    /// When it was made and last changed (seconds since 1970).
    pub created: i64,
    pub updated: i64,
}

impl NoteMeta {
    /// A new note's: titled `title`, made `now`, its main page the usual one.
    pub fn new(title: &str, now: i64) -> Self {
        Self {
            title: tidy_title(title),
            color: None,
            labels: Vec::new(),
            main: crate::MAIN_PAGE.to_owned(),
            created: now,
            updated: now,
        }
    }

    /// As kept: a title of one line, a color's name only if it's one, labels unique and
    /// bounded, a main page that's a page's name.
    pub fn tidied(mut self) -> Self {
        self.title = tidy_title(&self.title);
        self.color = self.color.and_then(|c| tidy_color(&c));
        let mut seen = std::collections::HashSet::new();
        self.labels.retain(|l| seen.insert(*l));
        self.labels.truncate(MAX_LABELS);
        if !names::is_page(&self.main) {
            self.main = crate::MAIN_PAGE.to_owned();
        }
        self
    }
}

/// A title as kept: one line, no control characters, trimmed, cut.
pub fn tidy_title(title: &str) -> String {
    kernel::Text::of(title)
        .one_line()
        .without_controls()
        .without_invisible()
        .trim()
        .limit(MAX_TITLE)
        .into_string()
}

/// A color's name as kept (`red`): a short word of lowercase letters, else none.
pub fn tidy_color(color: &str) -> Option<String> {
    let color = color.trim().to_ascii_lowercase();
    let word =
        !color.is_empty() && color.len() <= 16 && color.chars().all(|c| c.is_ascii_lowercase());
    word.then_some(color)
}

/// A file attached to a note: its name in the note's `attachments/` and its size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedFile {
    pub name: String,
    pub bytes: u64,
}

/// A note as the module knows it: its metadata, its pages (file names, the main one
/// first), the start of its main page's text, its attachments (by name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: NoteId,
    pub meta: NoteMeta,
    pub pages: Vec<String>,
    pub excerpt: String,
    pub attachments: Vec<AttachedFile>,
}

impl Note {
    /// Its main page's file name.
    pub fn main(&self) -> &str {
        &self.meta.main
    }

    /// Its title, or `untitled` when it has none.
    pub fn title_or<'a>(&'a self, untitled: &'a str) -> &'a str {
        if self.meta.title.is_empty() { untitled } else { &self.meta.title }
    }

    /// Its main page's path, relative to the notes' folder (`<id>/pages/index.md`).
    pub fn main_path(&self) -> String {
        crate::links::page_path(self.id, self.main())
    }
}

#[cfg(test)]
#[path = "../tests/unit/note.rs"]
mod tests;
