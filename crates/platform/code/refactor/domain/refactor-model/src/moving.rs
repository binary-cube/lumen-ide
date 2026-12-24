//! What a move needs: what is moved and where, a language's namespaces (how it scans a file,
//! writes its imports, which folder holds which namespace), and the project's ports.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::application::Sources;

/// A class (or interface, trait, enum) name as written in code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameRef {
    pub range: Range<usize>,
    /// As written, without a leading `\` (`Models\User`).
    pub name: String,
    /// Written with a leading `\`.
    pub fully_qualified: bool,
}

/// An imported class (`use App\Models\User as Member;`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    /// `App\Models\User`.
    pub fqn: String,
    /// The name it's known by in the file (`User`, or its alias).
    pub alias: String,
    /// The bytes of the imported name (in a group, the item's part: `User` in
    /// `use App\Models\{User, Post};`).
    pub range: Range<usize>,
    /// The whole item, alias included (`User as Member`).
    pub item: Range<usize>,
    /// The group statement it belongs to (an index into [`Block::groups`]).
    pub group: Option<usize>,
}

/// A grouped import statement (`use App\Models\{User, Post};`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportGroup {
    /// The whole statement.
    pub statement: Range<usize>,
}

/// A namespace's part of a file (most files have one).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    /// `App\Models` (empty: the global namespace).
    pub namespace: String,
    /// The namespace's name in its declaration (`None`: not declared).
    pub name_range: Option<Range<usize>>,
    /// The whole declaration (`namespace App\Models;`).
    pub statement: Option<Range<usize>>,
    /// Where a declaration goes when there's none (after `<?php`, after `declare(…);`).
    pub declare_at: usize,
    pub imports: Vec<Import>,
    pub groups: Vec<ImportGroup>,
    /// Where a new import goes: after the last one, else after the declaration.
    pub import_at: usize,
    /// The class names used (not declared, not imported).
    pub names: Vec<NameRef>,
    /// The types declared here (their short names).
    pub declared: Vec<String>,
}

/// What a file declares and uses, as far as namespaces go.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileScan {
    pub blocks: Vec<Block>,
    /// The contents of the string literals.
    pub strings: Vec<Range<usize>>,
}

/// A language's namespaces (PHP), contributed by its module.
pub trait NamespaceRules: Send + Sync {
    /// The files that can use classes (`php`).
    fn extensions(&self) -> &'static [&'static str];
    /// What separates a qualified name's parts (`\`).
    fn separator(&self) -> NameSeparator;
    fn scan(&self, text: &str) -> FileScan;
    /// `use App\Models\User;` (`fqn` may carry an alias: [`Self::aliased`]).
    fn import_statement(&self, fqn: &str) -> String;
    /// An import's name with its alias (`App\Models\User as Member`).
    fn aliased(&self, fqn: &str, alias: &str) -> String;
    /// `namespace App\Models;`
    fn namespace_statement(&self, namespace: &str) -> String;
    /// The language's own type (`Exception`, `DateTime`).
    fn builtin_type(&self, fqn: &str) -> bool;
    /// The project's (namespace prefix, folder) pairs — PSR-4 from `composer.json`;
    /// `read` reads a project file.
    fn roots(&self, root: &Path, read: &dyn Fn(&Path) -> Option<String>) -> NamespaceRoots;
}

impl std::fmt::Debug for dyn NamespaceRules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NamespaceRules").field("extensions", &self.extensions()).finish()
    }
}

/// Whether a class exists in the project (the index).
pub trait Types {
    fn is_type(&self, fqn: &str) -> bool;
}

/// What separates a qualified name's parts, by its language (`\` in PHP); a leading one
/// writes a name fully qualified, and strings may write it doubled (escaped).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NameSeparator(pub char);

impl NameSeparator {
    /// `ns\name` (`name` alone in the global namespace).
    pub fn join(self, ns: &str, name: &str) -> String {
        if ns.is_empty() { name.to_owned() } else { format!("{ns}{}{name}", self.0) }
    }

    /// The namespace of `fqn` (`App\Models` of `App\Models\User`).
    pub fn namespace_of(self, fqn: &str) -> &str {
        fqn.rsplit_once(self.0).map_or("", |(ns, _)| ns)
    }

    /// The short name of `fqn` (`User`).
    pub fn short_name(self, fqn: &str) -> &str {
        fqn.rsplit_once(self.0).map_or(fqn, |(_, name)| name)
    }

    /// `name` without the separators around it (`\App\` → `App`).
    pub fn trim(self, name: &str) -> &str {
        name.trim_matches(self.0)
    }

    /// A namespace as typed is valid: names separated by it (or empty: the global one).
    pub fn valid_namespace(self, ns: &str) -> bool {
        ns.is_empty()
            || ns.split(self.0).all(|part| crate::valid_name(part, crate::NameStyle::CODE))
    }
}

/// Which folder holds which namespace (PSR-4: `"App\\": "app/"`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NamespaceRoots {
    pub separator: NameSeparator,
    /// (prefix without a trailing separator, absolute folder).
    roots: Vec<(String, PathBuf)>,
}

impl NamespaceRoots {
    pub fn new(
        separator: NameSeparator,
        roots: impl IntoIterator<Item = (String, PathBuf)>,
    ) -> Self {
        let roots = roots
            .into_iter()
            .map(|(prefix, dir)| (separator.trim(&prefix).to_owned(), dir))
            .collect();
        Self { separator, roots }
    }

    pub fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    /// The namespace of the files in `dir` (the deepest root containing it); `None` outside
    /// every root or under a folder that can't be a namespace's name (`my-dir`).
    pub fn namespace_of(&self, dir: &Path) -> Option<String> {
        let (prefix, rest) = self
            .roots
            .iter()
            .filter_map(|(prefix, root)| Some((prefix, dir.strip_prefix(root).ok()?)))
            .min_by_key(|(_, rest)| rest.components().count())?;
        let mut ns = prefix.clone();
        for part in rest.components() {
            let part = part.as_os_str().to_str()?;
            if !crate::valid_name(part, crate::NameStyle::CODE) {
                return None;
            }
            ns = self.separator.join(&ns, part);
        }
        Some(ns)
    }

    /// The folder of namespace `ns` (by the longest root prefix it starts with).
    pub fn dir_of(&self, ns: &str) -> Option<PathBuf> {
        let sep = self.separator.0;
        let (prefix, root) = self
            .roots
            .iter()
            .filter(|(prefix, _)| {
                prefix.is_empty()
                    || ns.eq_ignore_ascii_case(prefix)
                    || ns.get(..prefix.len() + 1).is_some_and(|start| {
                        start[..prefix.len()].eq_ignore_ascii_case(prefix) && start.ends_with(sep)
                    })
            })
            .max_by_key(|(prefix, _)| prefix.len())?;
        let rest = ns.get(prefix.len()..).unwrap_or("").trim_start_matches(sep);
        Some(rest.split(sep).filter(|p| !p.is_empty()).fold(root.clone(), |dir, p| dir.join(p)))
    }
}

/// A class moved with its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassFile {
    pub fqn: String,
    /// The file (absolute, before the move).
    pub path: PathBuf,
    /// The folders between the moved folder and the file (none for a moved file).
    pub subdirs: Vec<String>,
}

/// What is moved, and where to by default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveTarget {
    /// The file or folder moved.
    pub from: PathBuf,
    pub is_dir: bool,
    /// The folder it goes into (dropped on, or its own for "Move…").
    pub into: PathBuf,
    /// The classes in it named after their file, whose namespace follows the move.
    pub classes: Vec<ClassFile>,
    /// The namespace of the moved file / folder now (`None`: its classes don't follow the
    /// folders).
    pub namespace: Option<String>,
    /// The namespace where it goes (by the roots).
    pub suggested: Option<String>,
    pub separator: NameSeparator,
}

impl MoveTarget {
    pub fn new(
        (from, is_dir): (PathBuf, bool),
        (into, classes): (PathBuf, Vec<ClassFile>),
        roots: &NamespaceRoots,
    ) -> Self {
        let sep = roots.separator;
        let namespace = if is_dir {
            roots.namespace_of(&from).or_else(|| {
                // The folders a class is under, taken off its namespace.
                classes.iter().find_map(|c| {
                    let mut ns = sep.namespace_of(&c.fqn);
                    for dir in c.subdirs.iter().rev() {
                        let (rest, last) = ns.rsplit_once(sep.0).unwrap_or(("", ns));
                        if !last.eq_ignore_ascii_case(dir) {
                            return None;
                        }
                        ns = rest;
                    }
                    Some(ns.to_owned())
                })
            })
        } else {
            classes.first().map(|c| sep.namespace_of(&c.fqn).to_owned())
        };
        let suggested = if classes.is_empty() {
            None
        } else if is_dir {
            from.file_name().and_then(|name| roots.namespace_of(&into.join(name)))
        } else {
            roots.namespace_of(&into)
        };
        Self { from, is_dir, into, classes, namespace, suggested, separator: sep }
    }

    /// The name of the moved file / folder.
    pub fn name(&self) -> &std::ffi::OsStr {
        self.from.file_name().unwrap_or_default()
    }

    /// The namespace shown first: where it goes, or where it is.
    pub fn initial_namespace(&self) -> String {
        self.suggested.clone().or_else(|| self.namespace.clone()).unwrap_or_default()
    }

    /// Where the moved entry ends up in namespace `ns`: its folder by the roots, else the
    /// folder it's moved into.
    pub fn destination(&self, ns: &str, roots: &NamespaceRoots) -> PathBuf {
        match roots.dir_of(ns).filter(|_| !self.classes.is_empty()) {
            Some(dir) if self.is_dir => dir,
            Some(dir) => dir.join(self.name()),
            None => self.into.join(self.name()),
        }
    }

    /// Each moved class's new name in namespace `ns` (those that change).
    pub fn moves(&self, ns: &str) -> Vec<(String, String)> {
        let sep = self.separator;
        self.classes
            .iter()
            .filter_map(|class| {
                let base =
                    |root: &str| class.subdirs.iter().fold(root.to_owned(), |n, d| sep.join(&n, d));
                // A class not where its folders say stays in its namespace.
                if let Some(old) = &self.namespace
                    && !base(old).eq_ignore_ascii_case(sep.namespace_of(&class.fqn))
                {
                    return None;
                }
                let new = sep.join(&base(ns), sep.short_name(&class.fqn));
                (new != class.fqn).then(|| (class.fqn.clone(), new))
            })
            .collect()
    }
}

/// The files a move changes: scanned once, planned again for each namespace typed.
#[derive(Debug, Default, Clone)]
pub struct MoveFacts {
    pub files: Vec<ScannedFile>,
}

#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub path: PathBuf,
    pub text: String,
    pub scan: FileScan,
}

/// Everything a move needs, snapshots for a background thread.
#[derive(Clone)]
pub struct MoveContext {
    pub target: MoveTarget,
    pub roots: NamespaceRoots,
    /// The project's root (a typed folder is relative to it).
    pub root: PathBuf,
    pub sources: Arc<dyn Sources + Send + Sync>,
    /// `None`: no language's namespaces apply (a plain move).
    pub rules: Option<Arc<dyn NamespaceRules>>,
    pub types: Arc<dyn Types + Send + Sync>,
}

impl std::fmt::Debug for MoveContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MoveContext").field("target", &self.target).finish_non_exhaustive()
    }
}
