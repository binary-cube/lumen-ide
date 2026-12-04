//! The colors written in code: their formats and literals, and who finds them.

use super::*;

/// How a color is written in code (preserved when editing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorFormat {
    /// `#rgb`, `#rrggbb`, `#rrggbbaa`.
    Hex,
    /// `rgb(…)` / `rgba(…)`.
    Rgb,
    /// `hsl(…)` / `hsla(…)`.
    Hsl,
    /// A CSS name (`red`): becomes hex when edited.
    Named,
}

/// A color written in code: where it is (bytes, relative to the text), its value and form.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorLiteral {
    pub range: std::ops::Range<usize>,
    pub color: kernel::Rgba,
    pub format: ColorFormat,
}

/// Colors in code (the swatch in the gutter and the color picker), contributed by a module.
pub trait ColorProvider: Send + Sync + Debug {
    /// The colors on a line, in language `language` (from the start of each).
    fn find(&self, language: &str, line: &str) -> Vec<ColorLiteral>;
    /// A color typed by hand (e.g. in the picker's field).
    fn parse(&self, text: &str) -> Option<ColorLiteral>;
    /// The color's text in the requested form (`Named` → hex).
    fn format(&self, color: kernel::Rgba, format: ColorFormat) -> String;
}
