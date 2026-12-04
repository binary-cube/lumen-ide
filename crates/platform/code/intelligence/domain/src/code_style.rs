//! How code is colored where there's no parser (code shown outside the editor: the canvas,
//! a comparison, a hover card): each language's words to color as keywords, its sigil and
//! its line comments, registered by each language's module as it activates, looked up by a file's
//! extension. A file of a language that registered nothing is colored plainly (strings,
//! numbers, calls).

use kernel::sync::RwLocked;
use std::sync::RwLock;

/// A language's coloring of code shown without a parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodeStyle {
    /// Its files' extensions.
    pub extensions: &'static [&'static str],
    /// Its keywords and built-in types (lowercase).
    pub keywords: &'static [&'static str],
    /// What variables are written after (`$` in PHP).
    pub sigil: Option<char>,
    /// What starts a comment line (`//`, `#`, `/*`, `*`).
    pub comments: &'static [&'static str],
}

impl CodeStyle {
    /// `word` is one of its keywords (whatever its case).
    pub fn is_keyword(&self, word: &str) -> bool {
        self.keywords.iter().any(|k| k.eq_ignore_ascii_case(word))
    }
}

// process-wide: how each language's code is drawn without a parser, the same for every window
// (each language's module registers its own as it activates, forgets it when turned off).
static STYLES: RwLock<Vec<(&'static str, CodeStyle)>> = RwLock::new(Vec::new());

/// Registers a style (a test's: under no module).
pub fn register(style: CodeStyle) {
    register_by("", style);
}

/// Registers module `owner`'s style for its language (one of the same extensions replaced),
/// as it activates.
pub fn register_by(owner: &'static str, style: CodeStyle) {
    let mut styles = STYLES.write_locked();
    styles.retain(|(_, s)| s.extensions != style.extensions);
    styles.push((owner, style));
}

/// The modules whose styles are registered now (a test's: `""`).
pub fn owners() -> Vec<&'static str> {
    STYLES.read_locked().iter().map(|(owner, _)| *owner).collect()
}

/// Module `owner`'s styles let go (it's turned off).
pub fn forget(owner: &'static str) {
    STYLES.write_locked().retain(|(o, _)| *o != owner);
}

/// The style of the files with `extension` (plain if no language registered one).
pub fn for_extension(extension: &str) -> CodeStyle {
    let styles = STYLES.read_locked();
    styles
        .iter()
        .find(|(_, s)| s.extensions.iter().any(|e| e.eq_ignore_ascii_case(extension)))
        .map(|(_, s)| *s)
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "../tests/unit/code_style.rs"]
mod tests;
