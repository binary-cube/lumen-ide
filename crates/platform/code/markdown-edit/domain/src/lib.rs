//! Markdown's formatting as edits (plan 118h): a [`Format`] asked on a text and its
//! selection gives the [`Edit`] that does it — or undoes it when it's there already (bold
//! on bold text takes the bold away) — and [`Format::active`] says whether it's there at the
//! cursor (its button shown pressed). Pure: nothing knows of an editor, a view or a module;
//! whoever writes Markdown (a note's bar today, any `.md` tomorrow) applies the edit its own
//! way.
//!
//! A strategy per kind of format: marks around words ([`inline`]), marks before lines
//! ([`lines`]), blocks inserted ([`blocks`]).

mod blocks;
mod inline;
mod lines;

use std::ops::Range;

/// A format a button or a key asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Bold,
    Italic,
    Strike,
    /// The heading's level goes round: none, `#`, `##`, `###`, none.
    Heading,
    Bullets,
    Numbers,
    Tasks,
    Quote,
    /// A code span on a selection within a line, a fenced block over several lines.
    Code,
    /// A table to fill in.
    Table,
    /// A link around the selection (or a placeholder), its address chosen.
    Link,
}

impl Format {
    /// Every format, in a bar's order.
    pub const ALL: [Format; 11] = [
        Format::Bold,
        Format::Italic,
        Format::Strike,
        Format::Heading,
        Format::Bullets,
        Format::Numbers,
        Format::Tasks,
        Format::Table,
        Format::Quote,
        Format::Code,
        Format::Link,
    ];

    /// The edit doing it on `text` with `selection` (bytes); `None`: nothing to do (a
    /// selection outside the text).
    pub fn apply(self, text: &str, selection: Range<usize>) -> Option<Edit> {
        let selection = clamp(text, selection)?;
        match self {
            Format::Bold => inline::toggle(text, selection, inline::BOLD),
            Format::Italic => inline::toggle(text, selection, inline::ITALIC),
            Format::Strike => inline::toggle(text, selection, inline::STRIKE),
            Format::Code => inline::code(text, selection),
            Format::Heading => lines::heading(text, selection),
            Format::Bullets => lines::toggle(text, selection, lines::Marker::Bullet),
            Format::Numbers => lines::toggle(text, selection, lines::Marker::Number),
            Format::Tasks => lines::toggle(text, selection, lines::Marker::Task),
            Format::Quote => lines::toggle(text, selection, lines::Marker::Quote),
            Format::Table => Some(blocks::table(text, selection)),
            Format::Link => Some(blocks::link(text, selection, None)),
        }
    }

    /// It's there at `selection` (bold text, a list's line): its button shows pressed.
    pub fn active(self, text: &str, selection: Range<usize>) -> bool {
        let Some(selection) = clamp(text, selection) else { return false };
        match self {
            Format::Bold => inline::within(text, selection, inline::BOLD),
            Format::Italic => inline::within(text, selection, inline::ITALIC),
            Format::Strike => inline::within(text, selection, inline::STRIKE),
            Format::Code => inline::within(text, selection, inline::CODE),
            Format::Heading => lines::heading_level(text, selection.start) > 0,
            Format::Bullets => lines::marked(text, selection, lines::Marker::Bullet),
            Format::Numbers => lines::marked(text, selection, lines::Marker::Number),
            Format::Tasks => lines::marked(text, selection, lines::Marker::Task),
            Format::Quote => lines::marked(text, selection, lines::Marker::Quote),
            Format::Table | Format::Link => false,
        }
    }
}

/// An edit: `range` (of the text before it) replaced by `text`, then `select` chosen (bytes
/// of the text after it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
    pub select: Range<usize>,
}

impl Edit {
    /// `text` with the edit done (for tests and whoever holds the text whole).
    pub fn applied_to(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len() + self.text.len());
        out.push_str(&text[..self.range.start]);
        out.push_str(&self.text);
        out.push_str(&text[self.range.end..]);
        out
    }
}

/// A link asked for: where it goes, and its label when nothing's selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkTo<'a> {
    pub label: &'a str,
    pub target: &'a str,
}

/// A link to `target` labeled by the selection (or `label` when nothing's selected): the
/// edit inserting it, the label chosen after (a reference to a page, an attachment).
pub fn link_to(
    text: &str,
    selection: Range<usize>,
    LinkTo { label, target }: LinkTo<'_>,
) -> Option<Edit> {
    let selection = clamp(text, selection)?;
    Some(blocks::link(text, selection, Some((label, target))))
}

/// `snippet` put in place of the selection, on lines of its own when `block` (an image,
/// a file's link), the cursor after it.
pub fn insert(text: &str, selection: Range<usize>, (snippet, block): (&str, bool)) -> Option<Edit> {
    let selection = clamp(text, selection)?;
    Some(blocks::insert(text, selection, (snippet, block)))
}

/// `selection` inside `text`, ordered, on characters' edges; `None` when it's outside.
fn clamp(text: &str, selection: Range<usize>) -> Option<Range<usize>> {
    let (start, end) = (selection.start.min(selection.end), selection.start.max(selection.end));
    (end <= text.len() && text.is_char_boundary(start) && text.is_char_boundary(end))
        .then_some(start..end)
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
