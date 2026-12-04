//! What the analysis finds besides errors: a language level not met, what's unused or deprecated, the level detected.

use super::*;

/// A language feature used in the text that is newer than the chosen level (e.g. `match`
/// with PHP 7.4): shown as an error, with "requires PHP 8.0". Also what the level removed
/// (`removed_*`: an error) or deprecated (`deprecated_*`: a warning).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelIssue {
    pub range: std::ops::Range<usize>,
    /// What it is: a feature id (`match`, `return_type`…) whose label the app translates,
    /// `function` with the function's name in `name`, or a `removed_*` / `deprecated_*` id
    /// with its own message.
    pub feature: &'static str,
    pub name: Option<String>,
    /// The first level that supports it.
    pub since: &'static str,
    /// What it's written as, shown as code next to the message (`match`, `??`,
    /// `str_contains()`), if anything.
    pub code: Option<String>,
}

impl LevelIssue {
    /// Still works at the level, but deprecated by it: a warning, not an error.
    pub fn is_warning(&self) -> bool {
        self.feature.starts_with("deprecated_")
    }
}

/// Something the text needs the project to declare (e.g. PHP's `ext-http` in
/// `composer.json`, for `new http\Env\Request`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub range: std::ops::Range<usize>,
    /// As written in the manifest (`ext-http`).
    pub name: String,
}

/// Something declared but never used in the text (an import, a private member): shown
/// dimmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unused {
    pub range: std::ops::Range<usize>,
    /// What it is (`import`, `method`, `property`), translated by the app.
    pub kind: &'static str,
    pub name: String,
}

/// A deprecated name used in the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deprecated {
    pub range: std::ops::Range<usize>,
    /// What it is (`element`, `attribute`, `property`, `api`), translated by the app.
    pub kind: &'static str,
    /// As shown in the message (`<center>`, `clip`, `document.write`).
    pub name: String,
}

/// A detected language level and where it comes from (for the UI: "composer.json", "php 8.3.6").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedLevel {
    pub level: String,
    pub source: String,
}
