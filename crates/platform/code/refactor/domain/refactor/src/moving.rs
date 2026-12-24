//! Moving a file or a folder to another folder, and the classes in it to the namespace of
//! where they go (PHP's PSR-4): the moved files' `namespace` declarations, the `use`
//! statements and fully qualified names pointing at them everywhere, the imports a file
//! now needs (a file of the old namespace that used a class without importing it, the
//! moved class using its old neighbours), and — unsure — strings naming them.
//!
//! Namespaces are written with their language's separator ([`NameSeparator`]: `\` in PHP's
//! `App\Models\User`). What a language's files declare and use comes through the
//! [`NamespaceRules`] port; the project's types through [`Types`].
//! The project is scanned once ([`scan_for_move`], on a background thread); the plan for a
//! namespace ([`plan_move`]) is then quick to make again as the namespace is typed.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use code_intelligence::FileSymbols;

pub use refactor_model::moving::{
    Block, ClassFile, FileScan, Import, ImportGroup, MoveContext, MoveFacts, MoveTarget, NameRef,
    NameSeparator, NamespaceRoots, NamespaceRules, ScannedFile, Types,
};

use crate::application::Sources;
use crate::{Certainty, FilePlan, FileRename, Occurrence, Plan, line_of};

/// `from` can be moved: an entry inside the project at `root` (not the root itself).
pub fn movable(root: &Path, from: &Path) -> bool {
    from.starts_with(root) && from != root
}

/// Moving `from` into folder `into` changes something: not into its own folder, not into
/// itself.
pub fn moves_somewhere(from: &Path, into: &Path) -> bool {
    from.parent() != Some(into) && !into.starts_with(from)
}

/// The classes in `from` (a file, or every file under a folder) named after their file,
/// among the indexed `files` with `extensions` — sorted by path.
pub fn classes_in<'a>(
    files: impl IntoIterator<Item = (&'a Path, &'a FileSymbols)>,
    (from, is_dir, extensions): (&Path, bool, &[&str]),
) -> Vec<ClassFile> {
    let mut classes: Vec<ClassFile> = files
        .into_iter()
        .filter(|(path, _)| {
            (if is_dir { path.starts_with(from) } else { *path == from })
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
        })
        .filter_map(|(path, file)| {
            let stem = path.file_stem()?.to_str()?;
            let class = file.symbols.iter().find(|s| s.kind.is_type() && s.name == stem.into())?;
            let subdirs = path
                .parent()?
                .strip_prefix(from)
                .ok()
                .map(|rel| {
                    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect()
                })
                .unwrap_or_default();
            Some(ClassFile { fqn: class.fqn.to_string(), path: path.to_path_buf(), subdirs })
        })
        .collect();
    classes.sort_by(|a, b| a.path.cmp(&b.path));
    classes
}

/// The project's files that may use the moved classes (they name one of them), and the
/// moved ones. Nothing without classes.
pub fn scan_for_move(
    target: &MoveTarget,
    (sources, rules, cancelled): (&dyn Sources, &dyn NamespaceRules, &dyn Fn() -> bool),
) -> MoveFacts {
    let mut facts = MoveFacts::default();
    if target.classes.is_empty() {
        return facts;
    }
    let sep = rules.separator();
    let shorts: Vec<&str> = target.classes.iter().map(|c| sep.short_name(&c.fqn)).collect();
    // Many classes (a big folder): every file is scanned, not searched name by name.
    let filter = shorts.len() <= 32;
    for path in sources.candidates() {
        if cancelled() {
            break;
        }
        let moved = path.starts_with(&target.from);
        let Some(text) = sources.read(&path) else { continue };
        if !moved && filter && !shorts.iter().any(|s| text.contains(s)) {
            continue;
        }
        let scan = rules.scan(&text);
        facts.files.push(ScannedFile { path, text, scan });
    }
    facts
}

/// The old names of the moved classes and their new ones (case-insensitive, like PHP).
struct Moves(HashMap<String, String>);

impl Moves {
    fn get(&self, fqn: &str) -> Option<&String> {
        self.0.get(&fqn.to_ascii_lowercase())
    }
}

/// What `name` refers to with `imports` (alias, class) in namespace `ns`.
fn resolve(
    name: &NameRef,
    (imports, ns, sep): (&[(String, String)], &str, NameSeparator),
) -> String {
    if name.fully_qualified {
        return name.name.clone();
    }
    let (first, rest) = match name.name.split_once(sep.0) {
        Some((first, rest)) => (first, Some(rest)),
        None => (name.name.as_str(), None),
    };
    if let Some((_, fqn)) = imports.iter().find(|(alias, _)| alias.eq_ignore_ascii_case(first)) {
        return match rest {
            Some(rest) => sep.join(fqn, rest),
            None => fqn.clone(),
        };
    }
    sep.join(ns, &name.name)
}

/// The plan moving `target` to `destination`, its classes into namespace `ns`.
pub fn plan_move(
    context: &MoveContext,
    facts: &MoveFacts,
    (ns, destination): (&str, &Path),
) -> Plan {
    let target = &context.target;
    let mut plan = Plan::default();
    plan.renames.push(FileRename {
        from: target.from.clone(),
        to: destination.to_path_buf(),
        chosen: true,
    });
    let Some(rules) = &context.rules else { return plan };
    let moves = target.moves(ns);
    let new_ns: HashMap<&Path, String> = target
        .classes
        .iter()
        .filter_map(|c| {
            let (_, new) = moves.iter().find(|(old, _)| *old == c.fqn)?;
            Some((c.path.as_path(), target.separator.namespace_of(new).to_owned()))
        })
        .collect();
    let moves =
        Moves(moves.into_iter().map(|(old, new)| (old.to_ascii_lowercase(), new)).collect());
    if moves.0.is_empty() {
        return plan;
    }
    for file in &facts.files {
        let moved_to = new_ns.get(file.path.as_path()).map(String::as_str);
        let occurrences =
            plan_file((file, &moves, moved_to), (rules.as_ref(), context.types.as_ref()));
        if !occurrences.is_empty() {
            plan.files.push(FilePlan { path: file.path.clone(), occurrences });
        }
    }
    plan
}

/// A change: `range` of the text becomes `text`.
fn occurrence(
    (text, range): (&str, Range<usize>),
    (replacement, certain): (String, bool),
) -> Occurrence {
    let certainty = if certain { Certainty::Certain } else { Certainty::Uncertain };
    let (line, line_text, in_line) = line_of(text, &range);
    Occurrence {
        original: text[range.clone()].to_owned(),
        range,
        replacement,
        certainty,
        chosen: certain,
        line,
        line_text,
        in_line,
    }
}

/// An insertion at `at` (shown as the inserted lines alone).
fn insertion(text: &str, at: usize, inserted: String) -> Occurrence {
    let (line, _, _) = line_of(text, &(at..at));
    Occurrence {
        range: at..at,
        original: String::new(),
        replacement: inserted,
        certainty: Certainty::Certain,
        chosen: true,
        line,
        line_text: String::new(),
        in_line: 0..0,
    }
}

/// The changes in one file; `moved_to`: the file's class moves to this namespace.
fn plan_file(
    (file, moves, moved_to): (&ScannedFile, &Moves, Option<&str>),
    (rules, types): (&dyn NamespaceRules, &dyn Types),
) -> Vec<Occurrence> {
    let text = file.text.as_str();
    let sep = rules.separator();
    let mut out = Vec::new();
    // Insertions by place (several at one place make one edit).
    let mut inserts: Vec<(usize, String)> = Vec::new();
    let mut insert = |at: usize, s: String| match inserts.iter_mut().find(|(a, _)| *a == at) {
        Some((_, existing)) => existing.push_str(&s),
        None => inserts.push((at, s)),
    };
    let single = file.scan.blocks.len() == 1;
    for block in &file.scan.blocks {
        let old_ns = block.namespace.as_str();
        let new_ns = moved_to.filter(|_| single).unwrap_or(old_ns);
        let ns_changed = !new_ns.eq_ignore_ascii_case(old_ns);
        // The namespace declaration.
        if ns_changed {
            match (&block.name_range, &block.statement) {
                (Some(range), _) if !new_ns.is_empty() => {
                    out.push(occurrence((text, range.clone()), (new_ns.to_owned(), true)));
                }
                (_, Some(statement)) => {
                    out.push(occurrence((text, statement.clone()), (String::new(), true)))
                }
                _ => insert(block.declare_at, format!("\n\n{}", rules.namespace_statement(new_ns))),
            }
        }
        // The imports of moved classes.
        let old_imports: Vec<(String, String)> =
            block.imports.iter().map(|i| (i.alias.clone(), i.fqn.clone())).collect();
        let mut new_imports: Vec<(String, String)> = block
            .imports
            .iter()
            .map(|i| (i.alias.clone(), moves.get(&i.fqn).cloned().unwrap_or_else(|| i.fqn.clone())))
            .collect();
        let mut added: Vec<String> = Vec::new();
        for import in block.imports.iter().filter(|i| i.group.is_none()) {
            if let Some(new) = moves.get(&import.fqn) {
                out.push(occurrence((text, import.range.clone()), (new.clone(), true)));
            }
        }
        // A grouped import loses its moved items; they're imported on their own.
        split_groups(block, (text, moves, rules), (&mut out, &mut added));
        // The names used.
        let scope = Scope { old_ns, new_ns, ns_changed, old_imports: &old_imports };
        let renaming = Renaming { block, text, moves, rules, types, scope };
        renamed_names(&renaming, &mut new_imports, (&mut out, &mut added));
        if !added.is_empty() {
            let sep = if block.imports.is_empty() { "\n\n" } else { "\n" };
            let lines: Vec<String> = added.iter().map(|fqn| rules.import_statement(fqn)).collect();
            insert(block.import_at, format!("{sep}{}", lines.join("\n")));
        }
    }
    // Strings naming a moved class (`'App\Models\User'`, `"App\\Models\\User"`): unsure.
    out.extend(string_mentions(file, moves, sep));
    out.extend(inserts.into_iter().map(|(at, s)| insertion(text, at, s)));
    out.sort_by_key(|o| (o.range.start, o.range.end));
    out
}

/// A grouped import losing its moved items (they're imported on their own, an alias kept as
/// written).
fn split_groups(
    block: &Block,
    (text, moves, rules): (&str, &Moves, &dyn NamespaceRules),
    (out, added): (&mut Vec<Occurrence>, &mut Vec<String>),
) {
    let sep = rules.separator();
    for (g, group) in block.groups.iter().enumerate() {
        let items: Vec<&Import> = block.imports.iter().filter(|i| i.group == Some(g)).collect();
        if !items.iter().any(|i| moves.get(&i.fqn).is_some()) {
            continue;
        }
        let kept: Vec<&str> = items
            .iter()
            .filter(|i| moves.get(&i.fqn).is_none())
            .map(|i| &text[i.item.clone()])
            .collect();
        let replacement = match (items.first(), items.last()) {
            (Some(first), Some(last)) if !kept.is_empty() => format!(
                "{}{}{}",
                &text[group.statement.start..first.item.start],
                kept.join(", "),
                &text[last.item.end..group.statement.end]
            ),
            _ => String::new(),
        };
        out.push(occurrence((text, group.statement.clone()), (replacement, true)));
        for item in items.iter().filter(|i| moves.get(&i.fqn).is_some()) {
            let new = moves.get(&item.fqn).cloned().unwrap_or_default();
            if item.alias.eq_ignore_ascii_case(sep.short_name(&new)) {
                added.push(new);
            } else {
                // Aliased: kept as written.
                added.push(rules.aliased(&new, &item.alias));
            }
        }
    }
}

/// A block's names renamed: the block, its file's text, the moves, the language's rules, the
/// types known, what its names resolve through.
struct Renaming<'a> {
    block: &'a Block,
    text: &'a str,
    moves: &'a Moves,
    rules: &'a dyn NamespaceRules,
    types: &'a dyn Types,
    scope: Scope<'a>,
}

/// What a block's names resolve through: its namespace before and after, and its imports
/// before.
#[derive(Clone, Copy)]
struct Scope<'a> {
    old_ns: &'a str,
    new_ns: &'a str,
    ns_changed: bool,
    old_imports: &'a [(String, String)],
}

/// The names a block uses that now resolve elsewhere: imported (once) where they can stay
/// as written, else written whole.
fn renamed_names(
    r: &Renaming<'_>,
    new_imports: &mut Vec<(String, String)>,
    (out, added): (&mut Vec<Occurrence>, &mut Vec<String>),
) {
    let Renaming { block, text, moves, rules, types, .. } = *r;
    let sep = rules.separator();
    let Scope { old_ns, new_ns, ns_changed, old_imports } = r.scope;
    for name in &block.names {
        let old = resolve(name, (old_imports, old_ns, sep));
        let wanted = match moves.get(&old) {
            Some(new) => new.clone(),
            // Not moved: it only matters if the namespace around it changed and it
            // resolved through it.
            None if ns_changed && (types.is_type(&old) || rules.builtin_type(&old)) => old,
            None => continue,
        };
        let now = resolve(name, (new_imports, new_ns, sep));
        if now.eq_ignore_ascii_case(&wanted) {
            continue;
        }
        let unqualified = !name.fully_qualified && !name.name.contains(sep.0);
        let alias = name.name.as_str();
        let taken = new_imports.iter().any(|(a, _)| a.eq_ignore_ascii_case(alias))
            || block.declared.iter().any(|d| d.eq_ignore_ascii_case(alias));
        if unqualified && !taken && sep.short_name(&wanted).eq_ignore_ascii_case(alias) {
            // Imported (once): the name stays as written.
            new_imports.push((alias.to_owned(), wanted.clone()));
            added.push(wanted);
        } else {
            out.push(occurrence((text, name.range.clone()), (format!("{}{wanted}", sep.0), true)));
        }
    }
}

/// Strings naming a moved class (`'App\Models\User'`, `"App\\Models\\User"`): their
/// changes, unsure.
fn string_mentions(file: &ScannedFile, moves: &Moves, sep: NameSeparator) -> Vec<Occurrence> {
    let text = file.text.as_str();
    let mut out = Vec::new();
    for range in &file.scan.strings {
        let s = &text[range.clone()];
        if !s.contains(sep.0) {
            continue;
        }
        let bare = s.trim_start_matches(sep.0);
        let single = sep.0.to_string();
        let double = single.repeat(2);
        let doubled = bare.contains(&double);
        let fqn = if doubled { bare.replace(&double, &single) } else { bare.to_owned() };
        if let Some(new) = moves.get(&fqn) {
            let lead = &s[..s.len() - bare.len()];
            let new = if doubled { new.replace(&single, &double) } else { new.clone() };
            out.push(occurrence((text, range.clone()), (format!("{lead}{new}"), false)));
        }
    }
    out
}

#[cfg(test)]
#[path = "../tests/unit/moving.rs"]
mod tests;
