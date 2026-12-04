//! A text processed step by step ([`Text`]): a fluent interface over the small changes code
//! makes to strings again and again (on one line, without control characters, at most so many
//! characters, a slug, a case), so a rule reads as what it does —
//! `Text::of(title).without_controls().one_line().limit(100)` — and each step is written once.
//!
//! Each step takes the text and gives it back changed (`self -> Self`): nothing is shared, a
//! chain is a value. The menu's text transforms (`crate::transforms`) are made of these steps.

use std::fmt;

/// A text being processed: [`Text::of`], then its steps, then [`Text::into_string`] (or
/// `String::from`, `as_str`, `to_string`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Text(String);

impl Text {
    /// `text`, to be processed.
    pub fn of(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Upper case (Unicode's rules: `ß` → `SS`).
    #[must_use]
    pub fn upper(self) -> Self {
        Self(self.0.to_uppercase())
    }

    /// Lower case.
    #[must_use]
    pub fn lower(self) -> Self {
        Self(self.0.to_lowercase())
    }

    /// The ends' whitespace taken off.
    #[must_use]
    pub fn trim(self) -> Self {
        let trimmed = self.0.trim();
        if trimmed.len() == self.0.len() { self } else { Self(trimmed.to_owned()) }
    }

    /// On one line: each run of whitespace (newlines and tabs too) one space, the ends trimmed.
    #[must_use]
    pub fn one_line(self) -> Self {
        match crate::text::one_line(&self.0) {
            std::borrow::Cow::Borrowed(same) if same.len() == self.0.len() => self,
            changed => Self(changed.into_owned()),
        }
    }

    /// The control characters (newlines, tabs, escapes) left out: nothing in it may break a
    /// line or a terminal. After [`Self::one_line`] when the words must stay apart (a tab or a
    /// newline is a control character too).
    #[must_use]
    pub fn without_controls(self) -> Self {
        if !self.0.chars().any(char::is_control) {
            return self;
        }
        Self(self.0.chars().filter(|c| !c.is_control()).collect())
    }

    /// The control characters and the invisible ones that could disguise what's shown (bidi
    /// overrides and isolates, zero-width marks, soft hyphens) left out: for a name another
    /// program chose.
    #[must_use]
    pub fn without_invisible(self) -> Self {
        if !self.0.chars().any(invisible) {
            return self;
        }
        Self(self.0.chars().filter(|c| !invisible(*c)).collect())
    }

    /// At most `max` characters (never a character cut in two), the rest left out.
    #[must_use]
    pub fn limit(self, max: usize) -> Self {
        match self.0.char_indices().nth(max) {
            Some((end, _)) => Self(self.0[..end].to_owned()),
            None => self,
        }
    }

    /// At most `max` characters, `…` saying some were left out (it counts in `max`), the cut
    /// end's spaces trimmed.
    #[must_use]
    pub fn limit_marked(self, max: usize) -> Self {
        if self.0.chars().count() <= max {
            return self;
        }
        let cut = Self(self.0).limit(max.saturating_sub(1));
        Self(format!("{}…", cut.0.trim_end()))
    }

    /// At most `max` characters, cut in the middle (its start and its end, a file's extension,
    /// kept).
    #[must_use]
    pub fn limit_middle(self, max: usize) -> Self {
        match crate::text::shorten_middle(&self.0, max) {
            std::borrow::Cow::Borrowed(_) => self,
            std::borrow::Cow::Owned(cut) => Self(cut),
        }
    }

    /// Its words (letters and digits; everything else separates them), lower case, joined by
    /// `separator`: `My Shop!` → `my-shop`.
    #[must_use]
    pub fn slug(self, separator: &str) -> Self {
        Self(self.words().map(|w| w.to_lowercase()).collect::<Vec<_>>().join(separator))
    }

    /// Its words, each starting upper case, joined: `user-card` → `UserCard`.
    #[must_use]
    pub fn pascal(self) -> Self {
        Self(self.words().map(capitalized).collect())
    }

    /// Its words joined by `_`, lower case: `userCard` stays one word, `user card` →
    /// `user_card`.
    #[must_use]
    pub fn snake(self) -> Self {
        self.slug("_")
    }

    /// Every `from` replaced by `to`.
    #[must_use]
    pub fn replace(self, from: &str, to: &str) -> Self {
        if !self.0.contains(from) {
            return self;
        }
        Self(self.0.replace(from, to))
    }

    /// `step` applied only when `wanted` (a chain that changes with a setting).
    #[must_use]
    pub fn when(self, wanted: bool, step: impl FnOnce(Self) -> Self) -> Self {
        if wanted { step(self) } else { self }
    }

    /// `fallback` when it's empty (a name that must be something).
    #[must_use]
    pub fn or(self, fallback: &str) -> Self {
        if self.0.is_empty() { Self(fallback.to_owned()) } else { self }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn into_string(self) -> String {
        self.0
    }

    /// Its words: runs of letters and digits.
    fn words(&self) -> impl Iterator<Item = &str> {
        self.0.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
    }
}

/// A character not seen, or that changes how what follows is seen.
fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{FEFF}')
        || ('\u{200B}'..='\u{200F}').contains(&c)
        || ('\u{202A}'..='\u{202E}').contains(&c)
        || ('\u{2060}'..='\u{2069}').contains(&c)
}

/// `word` with its first letter upper case.
fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

impl From<Text> for String {
    fn from(text: Text) -> Self {
        text.0
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
#[path = "../tests/unit/string.rs"]
mod tests;
