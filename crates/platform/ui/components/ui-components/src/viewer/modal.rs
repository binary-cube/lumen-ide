//! A modal's footer buttons and the status it shows beside them.

use super::*;

/// A button a modal view puts in its window's footer, right of the keys (the window draws
/// it, as every modal's): a click on it comes back to the view as [`Viewer::command`] `id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalButton {
    pub id: &'static str,
    pub label: String,
    /// The main one: in the accent, with `↵` (the view's Enter does it).
    pub main: bool,
    /// What can't be undone (discarding changes): in the danger color.
    pub danger: bool,
    pub enabled: bool,
    /// A `|` between it and the buttons on its right: a group of its own (Test Connection
    /// apart from Cancel / Apply / OK).
    pub separated: bool,
    /// The keys are on it (the view moves them with ⇥ / ← →; ↵ presses it): ringed.
    pub focused: bool,
    /// A main one pressed only by a click: no `↵` on it, the view's Enter doesn't press it
    /// (what the user must choose to do: a push).
    pub keyless: bool,
}

impl ModalButton {
    pub fn main(id: &'static str, label: impl Into<String>, enabled: bool) -> Self {
        Self {
            id,
            label: label.into(),
            main: true,
            danger: false,
            enabled,
            separated: false,
            focused: false,
            keyless: false,
        }
    }

    pub fn other(id: &'static str, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            main: false,
            danger: false,
            enabled: true,
            separated: false,
            focused: false,
            keyless: false,
        }
    }

    pub fn danger(id: &'static str, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            main: false,
            danger: true,
            enabled: true,
            separated: false,
            focused: false,
            keyless: false,
        }
    }

    /// The same, enabled or not.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The same with the keys on it, or not (see [`Self::focused`]).
    #[must_use]
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// The same in the danger color (a main one keeps its `↵`): what only takes away.
    #[must_use]
    pub fn dangerous(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// The same, pressed only by a click (see [`Self::keyless`]).
    #[must_use]
    pub fn keyless(mut self) -> Self {
        self.keyless = true;
        self
    }

    /// The same, apart from the buttons on its right (see [`Self::separated`]).
    #[must_use]
    pub fn separated(mut self) -> Self {
        self.separated = true;
        self
    }
}

/// What a modal's footer says on its left instead of its keys (cut to its room, whole in
/// its tooltip).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalStatus {
    /// Something running (a spinner beside it).
    Busy(String),
    /// A question or a warning before the main button ("1327 items change").
    Warning(String),
    /// Something that went well ("Connected to PostgreSQL 16 in 42 ms"): a check beside it.
    Done(String),
    /// Something that failed: in the danger color, an alert beside it.
    Failed(String),
    /// A plain note, muted ("Test cancelled").
    Note(String),
}
