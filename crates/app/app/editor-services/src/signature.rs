//! What a Change Signature at the cursor changes, worked out from the symbol found there
//! and the index: the function or method whose calls change (a class's constructor, on the
//! class or its `new X`), how the calls look, and the declaration's parameter list as the
//! language's syntax reads it. The window finds the symbol and the declaration's text; this
//! only reads them.

use std::ops::Range;

use code_intelligence::rename::Subject;
use code_intelligence::{Location, Naming, SymbolIndex, SymbolKind};
use refactor::signature::{CallKind, Param, SignatureSyntax};

use crate::refactor_ports::Declared;

/// What the calls of a Change Signature name and look like: the name they use (a
/// constructor's: its class), the declaration changed, and what `new X` resolves to (the
/// class, for a constructor).
#[derive(Debug, Clone)]
pub struct Called {
    pub name: String,
    pub kind: CallKind,
    pub declared: Declared,
    pub resolved: Option<Declared>,
}

/// Why there's nothing to change: no function there, or a class without a constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotCalled {
    NoFunction,
    NoConstructor,
}

/// The declaration a Change Signature on `found` (of `kind`) changes.
pub fn called(
    (found, kind): (&Subject, SymbolKind),
    (index, naming): (&SymbolIndex, &Naming),
) -> Result<Called, NotCalled> {
    let declared = |path: &std::path::Path, s: &code_intelligence::Symbol, container| Declared {
        at: Location { path: path.to_path_buf(), offset: s.offset, line: s.line },
        kind: Some(s.kind),
        fqn: s.fqn.to_string(),
        container,
    };
    let plain = |kind| Called {
        name: found.name.clone(),
        kind,
        declared: found.declared.clone(),
        resolved: None,
    };
    match kind {
        SymbolKind::Function => Ok(plain(CallKind::Function)),
        SymbolKind::Method if naming.is_constructor(&found.name) => {
            let class = found.declared.container.as_deref().ok_or(NotCalled::NoFunction)?;
            let (path, s) = index.type_by_fqn(class).ok_or(NotCalled::NoFunction)?;
            Ok(Called {
                name: s.name.to_string(),
                kind: CallKind::Constructor,
                declared: found.declared.clone(),
                resolved: Some(declared(path, s, None)),
            })
        }
        SymbolKind::Method => Ok(plain(CallKind::Method)),
        k if k.is_type() => {
            let (path, s) = index
                .members_of(&found.declared.fqn)
                .into_iter()
                .find(|(_, s)| naming.is_constructor(&s.name))
                .ok_or(NotCalled::NoConstructor)?;
            Ok(Called {
                name: found.name.clone(),
                kind: CallKind::Constructor,
                declared: declared(path, s, s.container.clone()),
                resolved: Some(found.declared.clone()),
            })
        }
        _ => Err(NotCalled::NoFunction),
    }
}

/// The parameter list of the declaration at `offset` in `text`: its inside and each
/// parameter, read with the language's `syntax`. `None`: no list there.
pub fn declared_params(
    text: &str,
    offset: usize,
    syntax: &dyn SignatureSyntax,
) -> Option<(Range<usize>, Vec<Param>)> {
    let open = offset + text.get(offset..)?.find('(')?;
    let (params, items) = refactor::signature::split_list(text, open)?;
    let old = items.iter().map(|r| syntax.parse(&text[r.clone()])).collect();
    Some((params, old))
}

#[cfg(test)]
#[path = "../tests/unit/signature.rs"]
mod tests;
