//! Templates given to others and taken from them: the chosen ones written as one file of the
//! format ([`exported`]); a file brought in read against a place ([`incoming`]: what it
//! holds, which of them answer an abbreviation the place already has), then the place's files
//! made again with them ([`imported`]), each clash settled the way the user chose
//! ([`Clash`]): theirs kept, replaced by the new one, or both (the new one's abbreviation
//! numbered).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use code_intelligence::templates::{self, FormatError, TemplateData};

use crate::editing::{EXTENSION, Entry, clash, file_for};
use crate::template::Scope;

/// The most templates a file brought in gives: the rest is left out (a file is hostile).
pub const MAX_IMPORTED: usize = 1000;

/// What a file brought in holds, against a place's templates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Incoming {
    /// Its templates that can be used (the broken ones left out, see `broken`).
    pub templates: Vec<TemplateData>,
    /// Those of `templates` (their indices) answering an abbreviation the place already has.
    pub clashing: Vec<usize>,
    /// Its templates left out: broken, or past [`MAX_IMPORTED`].
    pub left_out: usize,
}

/// What a template brought in does when the place already answers its abbreviation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clash {
    /// The place's stays; the new one isn't added.
    Keep,
    /// The place's ones it clashes with go; the new one takes their abbreviation.
    Replace,
    /// Both stay: the new one's clashing abbreviations are numbered (`log` → `log2`).
    Both,
}

/// A place as it is: its files (name, text), those it has that can't be read (never written
/// over), and the templates as listed (every place's: the ids in use are looked for in all).
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub scope: Scope,
    pub files: &'a [(String, String)],
    pub unreadable: &'a [String],
    pub listed: &'a [Entry],
}

/// The chosen templates written as one file of the format (their ids kept: the same template
/// brought in twice is known).
pub fn exported<'a>(chosen: impl IntoIterator<Item = &'a TemplateData>) -> String {
    let chosen: Vec<TemplateData> = chosen.into_iter().cloned().collect();
    templates::write(&chosen)
}

/// File `text` read against `place`: its usable templates and which of them clash.
pub fn incoming(text: &str, place: Place<'_>) -> Result<Incoming, FormatError> {
    let read = templates::read(text)?;
    let total = read.len();
    let usable: Vec<TemplateData> =
        read.into_iter().filter(|t| t.problem().is_none()).take(MAX_IMPORTED).collect();
    let left_out = total - usable.len();
    let clashing = (0..usable.len())
        .filter(|&i| {
            place.listed.iter().any(|e| e.key.scope == place.scope && clash(&usable[i], &e.data))
        })
        .collect();
    Ok(Incoming { templates: usable, clashing, left_out })
}

/// `place`'s files after `incoming` came in, each clash settled by `settle`: the files that
/// changed with their new text (`None`: nothing left in it, it goes). A template brought in
/// keeps its id unless one in use has it; `fresh` gives a new one.
pub fn imported(
    place: Place<'_>,
    (incoming, settle): (Incoming, Clash),
    fresh: &mut dyn FnMut() -> String,
) -> Vec<(String, Option<String>)> {
    let mut contents: BTreeMap<String, Vec<TemplateData>> = BTreeMap::new();
    let mut unreadable: HashSet<String> = place.unreadable.iter().cloned().collect();
    for (file, text) in place.files {
        match templates::read(text) {
            Ok(read) => {
                contents.insert(file.clone(), read);
            }
            Err(_) => {
                unreadable.insert(file.clone());
            }
        }
    }
    let own: Vec<&Entry> = place.listed.iter().filter(|e| e.key.scope == place.scope).collect();
    let mut ids: HashSet<String> = place.listed.iter().filter_map(|e| e.data.id.clone()).collect();
    let mut names: HashSet<String> =
        own.iter().flat_map(|e| e.data.abbreviations.iter().cloned()).collect();
    let mut changed = BTreeSet::new();
    let mut gone: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut added = Vec::new();
    for (i, mut template) in incoming.templates.into_iter().enumerate() {
        if incoming.clashing.contains(&i) {
            match settle {
                Clash::Keep => continue,
                Clash::Replace => {
                    for e in own.iter().filter(|e| clash(&template, &e.data)) {
                        gone.entry(e.key.file.clone()).or_default().insert(e.key.index);
                    }
                }
                Clash::Both => {
                    for name in &mut template.abbreviations {
                        if names.contains(name.as_str()) {
                            *name = numbered(name, &names);
                        }
                    }
                }
            }
        }
        if template.id.as_ref().is_none_or(|id| ids.contains(id)) {
            template.id = Some(fresh());
        }
        ids.extend(template.id.clone());
        names.extend(template.abbreviations.iter().cloned());
        added.push(template);
    }
    for (file, indices) in gone {
        let Some(all) = contents.get_mut(&file) else { continue };
        for index in indices.into_iter().rev() {
            if index < all.len() {
                all.remove(index);
                changed.insert(file.clone());
            }
        }
    }
    for template in added {
        let file = free_name(file_for(&template), &unreadable);
        contents.entry(file.clone()).or_default().push(template);
        changed.insert(file);
    }
    changed
        .into_iter()
        .map(|file| {
            let all = contents.get(&file).map(Vec::as_slice).unwrap_or_default();
            let text = (!all.is_empty()).then(|| templates::write(all));
            (file, text)
        })
        .collect()
}

/// `name` with the first number after it no name in `taken` has (`log` → `log2`).
fn numbered(name: &str, taken: &HashSet<String>) -> String {
    (2..)
        .map(|n| format!("{name}{n}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or_else(|| name.to_owned())
}

/// File `name`, or one numbered after it when that one can't be read (its text would be
/// lost): `php.toml` → `php-2.toml`.
fn free_name(name: String, unreadable: &HashSet<String>) -> String {
    if !unreadable.contains(&name) {
        return name;
    }
    let stem = name.strip_suffix(&format!(".{EXTENSION}")).unwrap_or(&name).to_owned();
    (2..)
        .map(|n| format!("{stem}-{n}.{EXTENSION}"))
        .find(|candidate| !unreadable.contains(candidate))
        .unwrap_or(name)
}

#[cfg(test)]
#[path = "../tests/unit/exchange.rs"]
mod tests;
