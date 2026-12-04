//! How a server's completion kinds are shown: LSP's kinds by their number and name, ours by
//! name, and what a server's description maps (`completion-kinds`).

use crate::CompletionKind;

/// LSP's completion kinds as ours.
pub fn completion_kind(kind: u64) -> CompletionKind {
    match kind {
        2 => CompletionKind::Method,
        3 | 4 => CompletionKind::Function,
        5 | 10 => CompletionKind::Property,
        6 | 18 => CompletionKind::Variable,
        7 | 22 | 25 => CompletionKind::Class,
        8 | 9 => CompletionKind::Interface,
        13 => CompletionKind::Class,
        14 | 24 => CompletionKind::Keyword,
        15 => CompletionKind::Snippet,
        20 | 21 => CompletionKind::Constant,
        12 | 11 | 16 => CompletionKind::Value,
        17 | 19 => CompletionKind::Value,
        _ => CompletionKind::Value,
    }
}

/// LSP's completion kinds by name (`CompletionItemKind`, 1–25), as a server's description
/// names them (`completion-kinds`).
pub const LSP_COMPLETION_KINDS: [&str; 25] = [
    "text",
    "method",
    "function",
    "constructor",
    "field",
    "variable",
    "class",
    "interface",
    "module",
    "property",
    "unit",
    "value",
    "enum",
    "keyword",
    "snippet",
    "color",
    "file",
    "reference",
    "folder",
    "enum-member",
    "constant",
    "struct",
    "event",
    "operator",
    "type-parameter",
];

/// Our completion kinds by name (what a description may map LSP's to).
const OUR_COMPLETION_KINDS: [(&str, CompletionKind); 17] = [
    ("class", CompletionKind::Class),
    ("interface", CompletionKind::Interface),
    ("function", CompletionKind::Function),
    ("method", CompletionKind::Method),
    ("property", CompletionKind::Property),
    ("constant", CompletionKind::Constant),
    ("variable", CompletionKind::Variable),
    ("keyword", CompletionKind::Keyword),
    ("tag", CompletionKind::Tag),
    ("attribute", CompletionKind::Attribute),
    ("value", CompletionKind::Value),
    ("selector", CompletionKind::Selector),
    ("table", CompletionKind::Table),
    ("view", CompletionKind::View),
    ("column", CompletionKind::Column),
    ("schema", CompletionKind::Schema),
    ("snippet", CompletionKind::Snippet),
];

/// How a server's completion kinds are shown: LSP's general meaning ([`completion_kind`]),
/// except where its description says otherwise (`completion-kinds`: the CSS server's
/// properties are CSS properties, shown as the built-in engine shows them; the HTML
/// server's are tags).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompletionKinds(Vec<(u64, CompletionKind)>);

impl CompletionKinds {
    /// From a description's map (LSP's kind's name → ours); an unknown name is an error.
    pub fn parse<'a>(
        map: impl IntoIterator<Item = (&'a String, &'a String)>,
    ) -> Result<Self, String> {
        let mut out = Vec::new();
        for (theirs, ours) in map {
            let Some(index) = LSP_COMPLETION_KINDS.iter().position(|k| k == theirs) else {
                return Err(format!(
                    "completion kind `{theirs}` isn't one of LSP's ({})",
                    LSP_COMPLETION_KINDS.join(", ")
                ));
            };
            let Some((_, kind)) = OUR_COMPLETION_KINDS.iter().find(|(name, _)| name == ours) else {
                let names: Vec<&str> = OUR_COMPLETION_KINDS.iter().map(|(n, _)| *n).collect();
                return Err(format!("completion kind `{ours}` isn't one of {}", names.join(", ")));
            };
            out.push((index as u64 + 1, *kind));
        }
        Ok(Self(out))
    }

    /// LSP's kind `kind` as shown.
    pub fn of(&self, kind: u64) -> CompletionKind {
        self.0.iter().find(|(k, _)| *k == kind).map_or_else(|| completion_kind(kind), |(_, c)| *c)
    }
}
