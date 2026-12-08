//! Expanding what's written before the cursor on Tab (an abbreviation, a template's name):
//! the text put in its place and the places Tab goes through in it afterwards.

use std::fmt::Debug;
use std::ops::Range;
use std::path::Path;

use snippet_syntax::Rendered;

/// Expanding an abbreviation on Tab (e.g. Emmet: `div.card#main` → `<div class="card"
/// id="main"></div>`), contributed by a module.
pub trait Expander: Send + Sync + Debug {
    /// The languages (at the cursor) in which it applies, e.g. `html`, `twig`.
    fn languages(&self) -> &[&'static str];
    /// Whether it may answer in `language` (the one at the cursor): one of [`Self::languages`]
    /// by default; one whose languages are data (templates) says so itself.
    fn applies(&self, language: &str) -> bool {
        self.languages().contains(&language)
    }
    /// The expansion of the abbreviation at the end of what's before the cursor, or `None` if
    /// there is none there.
    fn expand(&self, at: &ExpandAt<'_>) -> Option<Expansion>;
    /// Asked before the others where several apply (higher first): a user's template named
    /// as an abbreviation wins over the abbreviation.
    fn priority(&self) -> i32 {
        0
    }
}

/// Suggestions a module adds to the completion list where the cursor is (a language's
/// templates), from memory only: asked as one types, on the UI thread.
pub trait CompletionSource: Send + Sync + Debug {
    /// The suggestions for what's before the cursor (none: nothing here).
    fn items(&self, at: &ExpandAt<'_>) -> Vec<SourceItem>;
}

/// A source's suggestion: the item, and how many bytes before the cursor it replaces (what
/// was typed of it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceItem {
    pub item: crate::CompletionItem,
    pub replace: usize,
}

/// Where an expansion is asked: the line up to the cursor (its number, from 1), its indentation
/// and the file's unit, the language at the cursor, the project and the file (none: a file of
/// no project, a text not yet saved), the text chosen to be surrounded, and the clipboard (read
/// only if asked).
#[derive(Debug, Clone, Copy, Default)]
pub struct ExpandAt<'a> {
    /// The line's text up to the cursor.
    pub line_before: &'a str,
    /// The line's own indentation.
    pub indent: &'a str,
    /// One indentation step of the file (spaces or a tab).
    pub unit: &'a str,
    pub language: &'a str,
    pub project: Option<kernel::ProjectId>,
    /// The project's root (none: no project).
    pub root: Option<&'a Path>,
    pub file: Option<&'a Path>,
    /// The cursor's line, from 1.
    pub line: usize,
    /// The text a template surrounds (none: nothing chosen).
    pub selection: Option<&'a str>,
    pub clipboard: Option<ClipboardAt<'a>>,
    /// Where in its language the cursor is (a place it names: `class-body`), found only when
    /// a template asks (none: the language names no places, or nobody tells).
    pub context: Option<ContextAt<'a>>,
}

impl ExpandAt<'_> {
    /// The place in its language the cursor is in, if the language names one there.
    pub fn context(&self) -> Option<&'static str> {
        self.context.and_then(|c| c.0.context())
    }
}

/// Where in its language the cursor is, found when first asked (a scan of the text before it).
pub trait ContextOf {
    fn context(&self) -> Option<&'static str>;
}

/// The cursor's place as an [`ExpandAt`] lends it.
#[derive(Clone, Copy)]
pub struct ContextAt<'a>(pub &'a dyn ContextOf);

impl Debug for ContextAt<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ContextAt")
    }
}

/// The system's clipboard, read only when a template names it.
pub trait Clipboard {
    fn text(&self) -> Option<String>;
}

/// The clipboard as an [`ExpandAt`] lends it.
#[derive(Clone, Copy)]
pub struct ClipboardAt<'a>(pub &'a dyn Clipboard);

impl Debug for ClipboardAt<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClipboardAt")
    }
}

/// The result of an expansion: how many bytes before the cursor are replaced, the new text,
/// where the cursor ends up in it (bytes), and the places Tab then goes through (in order;
/// none: the cursor just stays).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expansion {
    pub replace: usize,
    pub text: String,
    pub cursor: usize,
    pub places: Places,
}

/// A place in an expansion's text: every range it shows in (the first is where the cursor
/// goes) and its options when it's a choice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpansionPlace {
    pub ranges: Vec<Range<usize>>,
    pub choices: Vec<String>,
}

/// The places Tab goes through in an inserted text (bytes in it) and where the cursor stays
/// after the last (`None`: the text's end). Empty: none, the cursor just stays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    pub places: Vec<ExpansionPlace>,
    pub end: Option<usize>,
}

impl Places {
    /// A snippet's places, written out.
    pub fn of(rendered: &Rendered) -> Self {
        let places = rendered
            .stops
            .iter()
            .map(|stop| ExpansionPlace {
                ranges: stop.ranges.clone(),
                choices: stop.choices.clone(),
            })
            .collect();
        Self { places, end: rendered.end }
    }
}

impl Expansion {
    /// A snippet written out, replacing `replace` bytes: the cursor in its first place.
    pub fn snippet(replace: usize, rendered: Rendered) -> Self {
        let cursor = rendered.first_cursor();
        let places = Places::of(&rendered);
        Self { replace, text: rendered.text, cursor, places }
    }
}
