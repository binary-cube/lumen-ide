//! The templates as the manager edits them: every one of a place, the broken ones too (to be
//! mended), each known by where it's kept ([`EntryKey`]: its place, its file, its rank there);
//! and the files' texts made again with one changed, added or taken out — written the way the
//! format writes them, the others in the file untouched in what they say.

use code_intelligence::templates::{self, FormatError, TemplateData};

use crate::template::{FileProblem, Scope};

/// Where a template is kept: its place, its file (a built-in one: its module's id) and its
/// rank in the file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryKey {
    pub scope: Scope,
    pub file: String,
    pub index: usize,
}

/// A template in the manager: where it's kept, what it says, what keeps it from being used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: EntryKey,
    pub data: TemplateData,
    pub problem: Option<String>,
}

impl Entry {
    /// Whether it can be changed where it is (a built-in one can't: it's duplicated first).
    pub fn editable(&self) -> bool {
        self.key.scope != Scope::BuiltIn
    }
}

/// Every template of a place's files (`(file name, text)`), the broken ones with their problem,
/// and the files that can't be read at all.
pub fn entries(scope: Scope, files: &[(String, String)]) -> (Vec<Entry>, Vec<FileProblem>) {
    let mut listed = Vec::new();
    let mut problems = Vec::new();
    for (file, text) in files {
        let read = match templates::read(text) {
            Ok(read) => read,
            Err(e) => {
                problems.push(FileProblem { file: file.clone(), line: e.line, message: e.message });
                continue;
            }
        };
        for (index, data) in read.into_iter().enumerate() {
            let problem = data.problem().map(|p| p.to_string());
            listed.push(Entry {
                key: EntryKey { scope, file: file.clone(), index },
                data,
                problem,
            });
        }
    }
    (listed, problems)
}

/// File `text` with its template at `index` (found by its id first, when it has one) made
/// `data`; `None`: `data` added at its end.
pub fn replaced(
    text: &str,
    (index, data): (Option<usize>, &TemplateData),
) -> Result<String, FormatError> {
    let mut all = templates::read(text)?;
    match at(&all, (index, data.id.as_deref())) {
        Some(found) => {
            if let Some(slot) = all.get_mut(found) {
                *slot = data.clone();
            }
        }
        None => all.push(data.clone()),
    }
    Ok(templates::write(&all))
}

/// File `text` without its template at `index` (found by `id` first); `None`: nothing left in
/// it (the file can go).
pub fn removed(
    text: &str,
    (index, id): (usize, Option<&str>),
) -> Result<Option<String>, FormatError> {
    let mut all = templates::read(text)?;
    if let Some(found) = at(&all, (Some(index), id)) {
        all.remove(found);
    }
    Ok((!all.is_empty()).then(|| templates::write(&all)))
}

/// Where a template is in a file: by its id if one there has it, else at `index` (if the file
/// still has that many).
fn at(all: &[TemplateData], (index, id): (Option<usize>, Option<&str>)) -> Option<usize> {
    if let Some(id) = id
        && let Some(found) = all.iter().position(|t| t.id.as_deref() == Some(id))
    {
        return Some(found);
    }
    index.filter(|i| *i < all.len())
}

/// The file a new template goes in: its first language's (`html.toml`), else `all.toml`.
pub fn file_for(data: &TemplateData) -> String {
    let language = data.languages.first().map_or("all", String::as_str);
    let name: String = language
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    format!("{name}.{EXTENSION}")
}

/// The templates' files' extension.
pub const EXTENSION: &str = "toml";

/// An abbreviation of `data` another template of `scope` already has in one of its languages
/// (`except`: itself): two would answer the same Tab.
pub fn taken<'a>(
    listed: &[Entry],
    (scope, except): (Scope, Option<&EntryKey>),
    data: &'a TemplateData,
) -> Option<&'a str> {
    let clashes = |abbreviation: &String| {
        listed.iter().any(|e| {
            e.key.scope == scope
                && Some(&e.key) != except
                && shares_language(data, &e.data)
                && e.data.abbreviations.contains(abbreviation)
        })
    };
    data.abbreviations.iter().find(|a| clashes(a)).map(String::as_str)
}

/// Whether `one` and `other` are offered in a language together (one offered in every
/// language shares them all).
pub(crate) fn shares_language(one: &TemplateData, other: &TemplateData) -> bool {
    one.languages.is_empty()
        || other.languages.is_empty()
        || one.languages.iter().any(|l| other.languages.contains(l))
}

/// Whether `one` and `other` would answer the same Tab: a language together and an
/// abbreviation both have.
pub(crate) fn clash(one: &TemplateData, other: &TemplateData) -> bool {
    shares_language(one, other) && one.abbreviations.iter().any(|a| other.abbreviations.contains(a))
}
