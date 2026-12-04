//! Coloring of code rows outside the editor (canvas, diff): a small lexical tokenizer
//! (keywords, strings, variables, numbers, comments), with the theme's ANSI colors (adapts
//! to the light / dark theme), no parser. What's a keyword, a variable or a comment is its
//! language's ([`code_intelligence::code_style`], by the file's extension).

use crate::palette::Palette;
use kernel::Rgba;
use render_api::Layer;
use text_layout::{Font, TextSystem};
use ui_kit::draw_text;

/// `word` is a keyword (or a built-in type) of the language of files with `extension`.
pub fn is_keyword(extension: &str, word: &str) -> bool {
    code_intelligence::code_style::for_extension(extension).is_keyword(word)
}

/// What [`draw_code`] draws, and where.
#[derive(Debug, Clone, Copy)]
pub struct CodeLine<'a> {
    pub source: &'a str,
    /// The extension of the file it's from (its language colors it).
    pub extension: &'a str,
    pub font: &'a Font,
    pub x: f32,
    pub baseline: f32,
    pub palette: &'a Palette,
    pub max_x: f32,
}

/// Draws `source` from `x`, colored, clipped at `max_x`.
pub fn draw_code(layer: &mut Layer, text: &mut TextSystem, spec: CodeLine<'_>) {
    let CodeLine { source, extension, font, x, baseline, palette, max_x } = spec;
    let style = code_intelligence::code_style::for_extension(extension);
    let mut x = x;
    for (token, color) in tokens(source, palette, &style) {
        if x >= max_x {
            break;
        }
        let shaped = text.shape_line(token, font);
        draw_text(layer, (&shaped, (x, baseline), color));
        x += shaped.width;
    }
}

/// Draws only bytes `part` of `source` from `x` (a wrapped line's row), colored as the
/// whole line is (a string broken across rows keeps its color), clipped at `max_x`. A line
/// drawn in many parts gives its [`runs`] once to [`draw_runs_part`] instead: this one
/// colors the whole line for its part.
pub fn draw_code_part(
    (layer, text): (&mut Layer, &mut TextSystem),
    spec: CodeLine<'_>,
    part: std::ops::Range<usize>,
) {
    let runs = run_ranges(spec.source, spec.extension, spec.palette);
    draw_runs_part((layer, text), spec, (&runs, part));
}

/// Draws only bytes `part` of `spec.source` from `x`, its pieces and colors `runs` (the
/// line's [`run_ranges`], made once for all its parts, or kept), clipped at `max_x`. The
/// first piece of the part is found by halving: a part far along a long line costs what it
/// draws.
pub fn draw_runs_part(
    (layer, text): (&mut Layer, &mut TextSystem),
    spec: CodeLine<'_>,
    (runs, part): (&[(std::ops::Range<usize>, Rgba)], std::ops::Range<usize>),
) {
    let CodeLine { source, font, x, baseline, max_x, .. } = spec;
    let first = runs.partition_point(|(piece, _)| piece.end <= part.start);
    let mut x = x;
    for (piece, color) in &runs[first..] {
        let (start, color) = (piece.start, *color);
        if start >= part.end || x >= max_x {
            break;
        }
        let (from, to) = (start.max(part.start), piece.end.min(part.end));
        if from >= to {
            continue;
        }
        let Some(shown) = source.get(from..to) else { continue };
        let shaped = text.shape_line(shown, font);
        draw_text(layer, (&shaped, (x, baseline), color));
        x += shaped.width;
    }
}

/// Draws `source` as [`draw_code`] does, but a line too long for `max_x` ends in "…" (in the
/// color of the piece it cuts) instead of a glyph cut in half: for one-line listings.
pub fn draw_code_fitted(layer: &mut Layer, text: &mut TextSystem, spec: CodeLine<'_>) {
    let CodeLine { source, extension, font, x, baseline, palette, max_x } = spec;
    let style = code_intelligence::code_style::for_extension(extension);
    // Measured only until it's known not to fit: a long line's rest is never shaped.
    let mut pieces = Vec::new();
    let mut total = 0.0;
    for (token, color) in tokens(source, palette, &style) {
        let shaped = text.shape_line(token, font);
        total += shaped.width;
        pieces.push((shaped, color));
        if x + total > max_x {
            break;
        }
    }
    let mut x = x;
    if x + total <= max_x {
        for (shaped, color) in &pieces {
            draw_text(layer, (shaped, (x, baseline), *color));
            x += shaped.width;
        }
        return;
    }
    let dots = text.shape_line("…", font);
    let limit = max_x - dots.width;
    for (shaped, color) in pieces {
        if x + shaped.width <= limit {
            draw_text(layer, (&shaped, (x, baseline), color));
            x += shaped.width;
            continue;
        }
        // The part of this piece that fits, then the dots.
        let mut cut = (*shaped).clone();
        cut.glyphs.retain(|g| x + g.x + g.advance <= limit);
        let end = cut.glyphs.last().map_or(0.0, |g| g.x + g.advance);
        cut.width = end;
        draw_text(layer, (&cut, (x, baseline), color));
        draw_text(layer, (&dots, (x + end, baseline), color));
        return;
    }
}

/// `source`'s pieces in order (covering it whole) with their colors, as [`draw_code`]
/// draws them: for a caller drawing a part of a line (a wrapped row) itself.
pub fn runs<'a>(source: &'a str, extension: &str, palette: &Palette) -> Vec<(&'a str, Rgba)> {
    tokens(source, palette, &code_intelligence::code_style::for_extension(extension)).collect()
}

/// [`runs`] as byte ranges of `source`: what a caller keeps for a line it draws again (a
/// long line, part by part, with [`draw_runs_part`]).
pub fn run_ranges(
    source: &str,
    extension: &str,
    palette: &Palette,
) -> Vec<(std::ops::Range<usize>, Rgba)> {
    let base = source.as_ptr() as usize;
    runs(source, extension, palette)
        .into_iter()
        .map(|(piece, color)| {
            let start = (piece.as_ptr() as usize).saturating_sub(base);
            (start..start + piece.len(), color)
        })
        .collect()
}

/// The colors a line's pieces take: the theme's syntax colors (the terminal's, before a
/// theme is applied).
#[derive(Debug, Clone, Copy)]
struct Colors {
    keyword: Rgba,
    string: Rgba,
    variable: Rgba,
    number: Rgba,
    comment: Rgba,
    call: Rgba,
    text: Rgba,
}

impl Colors {
    fn of(p: &Palette) -> Self {
        let ansi = &p.terminal_ansi;
        let (keyword, string, variable, number, comment, call) = match &p.syntax {
            Some(s) => (s.keyword, s.string, s.variable, s.number, s.comment, s.function),
            None => (ansi[5], ansi[2], ansi[1], ansi[4], p.text_muted, ansi[6]),
        };
        Self { keyword, string, variable, number, comment, call, text: p.code_text }
    }
}

/// `source`'s pieces in order (covering it whole) with their colors, made as they're asked
/// for: a caller drawing a long line's start stops there, the rest of it never read.
fn tokens<'a>(
    source: &'a str,
    p: &Palette,
    style: &code_intelligence::code_style::CodeStyle,
) -> Tokens<'a> {
    let whole_comment = style.comments.iter().any(|c| source.trim_start().starts_with(c));
    Tokens { source, at: 0, whole_comment, colors: Colors::of(p), style: *style }
}

/// The pieces of [`tokens`], one at a time.
struct Tokens<'a> {
    source: &'a str,
    /// Where the next piece starts.
    at: usize,
    /// The line is a comment: one piece, the whole of it.
    whole_comment: bool,
    colors: Colors,
    style: code_intelligence::code_style::CodeStyle,
}

impl<'a> Iterator for Tokens<'a> {
    type Item = (&'a str, Rgba);

    fn next(&mut self) -> Option<Self::Item> {
        let (source, style, colors) = (self.source, &self.style, self.colors);
        let bytes = source.as_bytes();
        let start = self.at;
        if start >= source.len() {
            return None;
        }
        if self.whole_comment {
            self.at = source.len();
            return Some((source, colors.comment));
        }
        let mut i = start;
        let c = bytes[i];
        let color;
        if c == b'\'' || c == b'"' || c == b'`' {
            i += 1;
            while i < source.len() && bytes[i] != c {
                i += if bytes[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(source.len());
            color = colors.string;
        } else if style.sigil.is_some_and(|s| source[i..].starts_with(s)) {
            i += style.sigil.map_or(1, char::len_utf8);
            while i < source.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            color = colors.variable;
        } else if c.is_ascii_digit() {
            while i < source.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.') {
                i += 1;
            }
            color = colors.number;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < source.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &source[start..i];
            color = if style.is_keyword(word) {
                colors.keyword
            } else if source[i..].starts_with('(') {
                colors.call
            } else {
                colors.text
            };
        } else if style.comments.first().is_some_and(|c| source[i..].starts_with(c)) {
            i = source.len();
            color = colors.comment;
        } else {
            // The rest (operators, spaces, non-ASCII characters): up to the next token.
            i += source[i..].chars().next().map_or(1, char::len_utf8);
            while i < source.len()
                && !matches!(bytes[i], b'\'' | b'"' | b'`' | b'$' | b'/')
                && !bytes[i].is_ascii_alphanumeric()
                && bytes[i] != b'_'
            {
                i += source[i..].chars().next().map_or(1, char::len_utf8);
            }
            color = colors.text;
        }
        self.at = i.min(source.len());
        Some((&source[start..self.at], color))
    }
}

#[cfg(test)]
#[path = "../tests/unit/code_tokens.rs"]
mod tests;
