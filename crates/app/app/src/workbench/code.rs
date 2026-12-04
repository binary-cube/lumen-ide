//! The code in the editor: what the modules and the language servers know of it (completion, hovers, links, navigation, refactorings, diagnostics, decorations, what's hidden), its syntax tree and what's made from it (indenting, smart selection), the project's frameworks and language levels.

pub(super) mod assists;
pub(super) mod concealed;
pub(super) mod context_actions;
pub(super) mod decorations;
pub(super) mod diagnostics;
pub(crate) mod frameworks;
pub(super) mod indenting;
pub(super) mod insight;
pub(super) mod intelligence;
pub(super) mod levels;
pub(super) mod links;
pub(super) mod navigation;
pub(super) mod refactorings;
pub(super) mod servers;
pub(super) mod smart_select;
pub(super) mod syntax;
