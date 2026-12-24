//! Refactoring bounded context: a refactoring is a **plan** — the places it changes in the
//! project's files (each with its line, how sure it is, and whether it's chosen) and the
//! files it renames — shown before anything is written, then **applied** as text edits.
//!
//! Nothing here knows a language: what a symbol is and where it's used come through the
//! ports of [`application`] (the app answers them with each language's own rules).

pub mod application;
pub mod applying;
pub mod events;
pub mod moving;
pub mod signature;

pub use refactor_model::{
    Certainty, EditError, FileEdit, FilePlan, FileRename, NameStyle, Occurrence, Plan, TextEdit,
    apply_edits, find_word, line_of, valid_name,
};

/// What a language server asks to change (a fix, a formatting, its own edit) as a plan,
/// every place chosen: applied like any refactoring — open files edited (one undo step
/// each), closed ones written, files renamed — and undone at once.
pub fn plan_of(change: &code_intelligence::servers::WorkspaceChange) -> Plan {
    Plan {
        files: change
            .files
            .iter()
            .filter(|f| !f.edits.is_empty())
            .map(|f| FilePlan {
                path: f.path.clone(),
                occurrences: f
                    .edits
                    .iter()
                    .map(|e| Occurrence {
                        range: e.range.clone(),
                        original: e.original.clone(),
                        replacement: e.text.clone(),
                        certainty: Certainty::Certain,
                        chosen: true,
                        line: e.line,
                        line_text: String::new(),
                        in_line: 0..0,
                    })
                    .collect(),
            })
            .collect(),
        renames: change
            .renames
            .iter()
            .map(|(from, to)| FileRename { from: from.clone(), to: to.clone(), chosen: true })
            .collect(),
    }
}
