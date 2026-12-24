//! Templates given to others and taken from them, as the manager's model does it: a file
//! brought in read against its place on the worker (which of its templates answer an
//! abbreviation the place has: the user is asked then), the place's files made again with them;
//! the chosen ones written to a file of the user's. Done through the store's port.

use kernel::Failure;
use std::path::{Path, PathBuf};

use code_intelligence::templates::TemplateData;
use code_templates_domain::{
    Clash, Incoming, Place, Scope, TemplateFile, TemplateStore, exported, imported, incoming,
};

use super::editing::read_listed;

/// Where giving or taking templates is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exchange {
    /// A file brought in, read: some of its templates answer an abbreviation `scope` has;
    /// what to do with them is asked.
    Asking { scope: Scope, incoming: Incoming },
    /// Templates brought in: how many were added, how many were left out (broken, or kept
    /// back because the place's own were kept).
    Imported { added: usize, left_out: usize },
    /// Templates written to a file: how many.
    Exported(usize),
    /// It couldn't be done: why.
    Failed(Failure),
}

/// File `path` read against `scope`'s templates.
pub(super) fn read_in(
    store: &dyn TemplateStore,
    (path, scope): (&Path, Scope),
) -> Result<Incoming, Failure> {
    let text = store.read_given(path)?;
    let (listed, _) = read_listed(store);
    let place = Place { scope, files: &[], listed: &listed, unreadable: &[] };
    incoming(&text, place).map_err(super::editing::invalid)
}

/// `incoming` put in `scope`, each clash settled by `settle`: how many were added and left
/// out.
pub(super) fn bring_in(
    store: &dyn TemplateStore,
    (scope, incoming, settle): (Scope, Incoming, Clash),
    fresh: &mut dyn FnMut() -> String,
) -> Result<Exchange, Failure> {
    let (files, unread) = store.files(scope);
    let unreadable: Vec<String> = unread.into_iter().map(|p| p.file).collect();
    let (listed, _) = read_listed(store);
    let place = Place { scope, files: &files, listed: &listed, unreadable: &unreadable };
    let kept_back = match settle {
        Clash::Keep => incoming.clashing.len(),
        Clash::Replace | Clash::Both => 0,
    };
    let left_out = incoming.left_out + kept_back;
    let added = incoming.templates.len() - kept_back;
    for (file, text) in imported(place, (incoming, settle), fresh) {
        match text {
            Some(text) => store.write(scope, TemplateFile { name: &file, text: &text })?,
            None => store.remove(scope, &file)?,
        }
    }
    Ok(Exchange::Imported { added, left_out })
}

/// `chosen` written to `path`.
pub(super) fn send_out(
    store: &dyn TemplateStore,
    (chosen, path): (&[TemplateData], &PathBuf),
) -> Result<Exchange, Failure> {
    store.write_given(path, &exported(chosen))?;
    Ok(Exchange::Exported(chosen.len()))
}
