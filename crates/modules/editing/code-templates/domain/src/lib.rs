//! The code-templates module's domain, pure: a template as kept ([`Template`]: where it's from,
//! its data, its body read), the catalog that resolves an abbreviation in a language
//! ([`Catalog`]: the project's over the global ones over the built-in ones), a place's files read
//! into templates and what's wrong in them ([`read_scope`]), the expansion of what's before the
//! cursor ([`expand`]) and the completion list's suggestions ([`suggestions`]), written out with
//! the variables the caller gives (`snippet_syntax::Variables`), and the templates as the
//! manager edits them ([`entries`], [`replaced`], [`removed`], [`taken`]), and those given to
//! others and taken from them ([`exported`], [`incoming`], [`imported`]). The files are
//! behind a port ([`TemplateStore`]), the infra's; nothing here reads a disk.

mod catalog;
mod editing;
mod exchange;
mod expand;
mod ports;
mod template;

pub use catalog::{Catalog, Lookup, MAX_TEMPLATES};
pub use editing::{EXTENSION, Entry, EntryKey, entries, file_for, removed, replaced, taken};
pub use exchange::{Clash, Incoming, MAX_IMPORTED, Place, exported, imported, incoming};
pub use expand::{MAX_SUGGESTIONS, SELECTION, Where, abbreviation_before, expand, suggestions};
pub use ports::{TemplateFile, TemplateStore};
pub use template::{FileProblem, Scope, Template, read_scope};

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
