//! What a hover card says: its text, the parameters, its notes.

use super::*;

/// What the mouse rests on, explained: a signature or a syntax, with notes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HoverInfo {
    /// The word it is about.
    pub range: std::ops::Range<usize>,
    /// `strlen(string $string): int`, `display: [ <display-outside> || … ]`, `<center>`.
    pub code: String,
    pub notes: Vec<HoverNote>,
    /// A short explanation (a doc comment's summary, a framework's documentation).
    pub doc: Option<String>,
    /// The card's header: the type declaring it (`DeviceRegistration`) with its kind, or
    /// a type's namespace.
    pub title: Option<(String, Option<CompletionKind>)>,
    /// Shown dimmed after the title (the type's namespace).
    pub subtitle: Option<String>,
    /// The parameters, with their documentation (`@param`).
    pub params: Vec<HoverParam>,
    /// What those rows are called on the card when they aren't parameters (a table's
    /// columns); `None`: "Parameters".
    pub params_label: Option<String>,
    /// Where it is declared (relative to the project).
    pub source: Option<String>,
}

/// A parameter on the hover card: `Device` `$device` – the managed row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HoverParam {
    pub ty: Option<String>,
    pub name: String,
    pub doc: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverNote {
    /// Available from this language level on.
    Since(&'static str),
    /// Removed in this language level.
    Removed(&'static str),
    Deprecated,
    Experimental,
    NonStandard,
    /// Provided by a language extension (e.g. PHP's `redis`), not the language itself.
    Extension(&'static str),
}

impl HoverNote {
    /// From the data files' flags (`d` deprecated, `x` experimental, `n` non-standard).
    pub fn from_flags(flags: &str) -> Vec<Self> {
        let mut notes = Vec::new();
        if flags.contains('d') {
            notes.push(Self::Deprecated);
        }
        if flags.contains('x') {
            notes.push(Self::Experimental);
        }
        if flags.contains('n') {
            notes.push(Self::NonStandard);
        }
        notes
    }
}
