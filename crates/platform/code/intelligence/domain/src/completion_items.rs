//! A completion's rows: their kinds and what each inserts.

use super::*;

/// The kind of a suggestion (for the icon).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CompletionKind {
    Class,
    Interface,
    Function,
    Method,
    Property,
    Constant,
    Variable,
    #[default]
    Keyword,
    /// HTML tag.
    Tag,
    /// HTML attribute or CSS property.
    Attribute,
    /// Value (CSS) or language constant.
    Value,
    /// CSS selector (class, id) or CSS variable.
    Selector,
    /// A database's table.
    Table,
    /// A database's view.
    View,
    /// A table's column.
    Column,
    /// A database's schema.
    Schema,
    /// A piece of code made for the place (a whole join condition, a column list).
    Snippet,
    /// A namespace (a part of a qualified name: `Models` in `App\Models\User`).
    Namespace,
}

impl CompletionItem {
    /// A simple suggestion, from a language's vocabulary (the engine assigns the score).
    pub fn word(label: &str, kind: CompletionKind, detail: Option<&str>) -> Self {
        Self {
            label: label.to_owned(),
            kind,
            detail: detail.map(str::to_owned),
            insert: label.to_owned(),
            cursor_back: 0,
            score: 0,
            import: None,
            visibility: None,
            replace: None,
            edits: Vec::new(),
            resolve: None,
            places: Places::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompletionItem {
    pub label: String,
    pub kind: CompletionKind,
    /// Detail shown on the right (the signature, the namespace, the class).
    pub detail: Option<String>,
    /// The text inserted in place of the prefix.
    pub insert: String,
    /// How many chars back the cursor moves after insertion (e.g. into the parens of `foo()`).
    pub cursor_back: usize,
    pub score: i32,
    /// The type to import on accept (e.g. `use App\Models\User;` in PHP).
    pub import: Option<String>,
    /// The member's visibility (a marker in the list).
    pub visibility: Option<Visibility>,
    /// The text it replaces, when it isn't the typed prefix (a language server's own range,
    /// starting where it says, ending at the cursor). Bytes of the document it was made for.
    pub replace: Option<Range<usize>>,
    /// What it changes elsewhere in the document when it's accepted (a language server's
    /// import): bytes of the document it was made for, before `replace`'s start.
    pub edits: Vec<(Range<usize>, String)>,
    /// A language server works it out in full when it's accepted (its handle: the import
    /// it adds comes then).
    pub resolve: Option<u64>,
    /// The places Tab goes through in `insert` once it's in (a snippet's), none for most.
    pub places: Places,
}

/// [`LanguageIntelligence::fits_kind`]'s default (also for files no language claims): a type
/// isn't written after a member access (`rules`) nor right after the sigil.
pub fn fits_kind_plainly(
    (text, range): (&str, &Range<usize>),
    kind: SymbolKind,
    rules: Option<&SourceRules>,
) -> bool {
    let Some(rules) = rules else { return true };
    let head = text[..range.start].trim_end_matches([' ', '\t']);
    let member = rules.member_access.iter().any(|a| head.ends_with(a));
    let sigil = rules.naming.sigil.is_some_and(|s| text[..range.start].ends_with(s));
    !kind.is_type() || (!member && !sigil)
}
