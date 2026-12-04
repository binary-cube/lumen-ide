//! What a menu's row needs of what was chosen (plan 108), so a menu shows what acts on the
//! thing right-clicked and nothing else.
//!
//! - [`TargetKind`]: what a target is, by name. The app's own are in [`kinds`]; a module names
//!   its own (`data.table`, `vcs.commit`), in a contract when other modules ask for it, so the
//!   app only compares names and modules never know each other.
//! - [`Needs`]: a row's demand: a kind among some, facts it must have and must not, or an
//!   action of a whole domain (`"vcs"`), shown only where that domain is the subject.
//!
//! Everything is matched from what the context already holds: nothing is read when a menu
//! opens.

use crate::context::ActionContext;
use crate::menus::MenuPlace;

/// What a target is, by name (`"file"`, `"data.table"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TargetKind(pub &'static str);

/// The kinds every module knows: the app's.
pub mod kinds {
    use super::TargetKind;

    /// A file (in the tree, in a tab, in the editor).
    pub const FILE: TargetKind = TargetKind("file");
    /// A folder.
    pub const FOLDER: TargetKind = TargetKind("folder");
    /// The project's own folder.
    pub const ROOT: TargetKind = TargetKind("root");
    /// A module's view in a tab, with no file of its own (a listing, a log).
    pub const VIEW: TargetKind = TargetKind("view");
}

/// What a row needs of the menu's context to be shown there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needs {
    /// Every target is one of these, and there is one (empty: any, or none at all).
    pub kinds: &'static [TargetKind],
    /// Facts every target has, all of them.
    pub facts: &'static [&'static str],
    /// Facts no target has.
    pub not: &'static [&'static str],
    /// An action of the whole domain (`"vcs"`: Pull, Commit): shown only where the domain is
    /// the subject (its own button's menu, its views) or on the project's root, never on a
    /// file, a folder or another domain's view.
    pub global: Option<&'static str>,
    /// The places it's shown in (empty: any): a row about the editor's text (a blame, a line
    /// reverted) is the editor's only.
    pub places: &'static [MenuPlace],
    /// It acts on one thing only (a comparison, a history): with several chosen it isn't
    /// shown, rather than acting on the first alone.
    pub one: bool,
}

impl Needs {
    /// Shown wherever its command is enabled (what every row did before plan 108).
    pub const ANY: Self =
        Self { kinds: &[], facts: &[], not: &[], global: None, places: &[], one: false };

    /// Every target is one of `kinds` (and there is one).
    pub const fn kinds(kinds: &'static [TargetKind]) -> Self {
        Self { kinds, ..Self::ANY }
    }

    /// An action of the whole `domain`.
    pub const fn global(domain: &'static str) -> Self {
        Self { global: Some(domain), ..Self::ANY }
    }

    /// And every target has all of `facts`.
    pub const fn facts(self, facts: &'static [&'static str]) -> Self {
        Self { facts, ..self }
    }

    /// And no target has any of `facts`.
    pub const fn not(self, facts: &'static [&'static str]) -> Self {
        Self { not: facts, ..self }
    }

    /// And on one thing only.
    pub const fn one(self) -> Self {
        Self { one: true, ..self }
    }

    /// And only in `places`.
    pub const fn places(self, places: &'static [MenuPlace]) -> Self {
        Self { places, ..self }
    }

    /// Whether `context` gives what's needed.
    pub fn met_by(&self, context: &ActionContext) -> bool {
        if !self.places.is_empty() && !self.places.contains(&context.place) {
            return false;
        }
        if self.one && context.targets.len() > 1 {
            return false;
        }
        let targets = &context.targets;
        if let Some(domain) = self.global {
            let root = matches!(targets.as_slice(), [t] if t.kind == kinds::ROOT);
            return context.domain == Some(domain) || root;
        }
        if !self.kinds.is_empty()
            && (targets.is_empty() || !targets.iter().all(|t| self.kinds.contains(&t.kind)))
        {
            return false;
        }
        // Facts asked of no target at all: not met (nothing has them).
        let every_has = |fact: &&str| !targets.is_empty() && targets.iter().all(|t| t.has(fact));
        let any_has = |fact: &&str| targets.iter().any(|t| t.has(fact));
        self.facts.iter().all(every_has) && !self.not.iter().any(any_has)
    }
}

/// A kind of a module's own thing, declared by the module that shows it (plan 108), with an
/// example: the menus' matrix (the app's test) asks every module's menus for each declared
/// kind's example and keeps what they offer, so a row that would show on another's thing by
/// mistake is seen, naming no module.
#[derive(Debug, Clone)]
pub struct TargetKindSpec {
    pub kind: TargetKind,
    /// A target of the kind, as the module's view gives it (made from nothing: no disk).
    pub sample: fn() -> crate::Target,
}

#[cfg(test)]
#[path = "../tests/unit/needs.rs"]
mod tests;
