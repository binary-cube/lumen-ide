//! A template as it would be put: its text (the variables already filled in), colored by its
//! language's words (`code_tokens`, nothing parsed), its places outlined as the editor outlines
//! them while Tab goes through, and, when asked, their order on the margin. Drawn by the
//! completion list's card and by the templates' manager; it keeps nothing.

use code_intelligence::Places;
use kernel::Rect;
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_kit::{centered_baseline, draw_text};

use crate::code_tokens::{CodeLine, draw_code};
use crate::palette::Palette;

/// A tab, as drawn.
const TAB: &str = "    ";
/// A line's least height (logical pixels).
const LINE_MIN: f32 = 16.0;
/// The margin holding the places' order (logical pixels).
const MARGIN: f32 = 22.0;
/// A place's fill and edge (the accent's alpha), as the editor draws one.
const PLACE_FILL: f32 = 0.12;
const PLACE_EDGE: f32 = 0.55;

/// What's previewed: the text, its places (bytes in it), its file's extension (its language
/// colors it), the most lines shown (a longer text ends in "…"), and whether the places'
/// order is written on the margin.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    pub text: &'a str,
    pub places: &'a Places,
    pub extension: &'a str,
    pub most_lines: usize,
    pub numbered: bool,
}

/// How it's drawn: the palette, the scale, the opacity (a card appearing).
pub type Look<'a> = (&'a Palette, f32, f32);

/// The code font at `scale`.
fn font(palette: &Palette, scale: f32) -> Font {
    Font::new(palette.code_font.clone(), (palette.code_font_size * scale).round())
}

/// A line's height.
fn line_height(text: &mut TextSystem, (font, scale): (&Font, f32)) -> f32 {
    let metrics = text.metrics(font);
    (metrics.ascent + metrics.descent).ceil().max((LINE_MIN * scale).round())
}

/// The size its text takes (physical pixels): its widest line, its lines' heights, the
/// margin when numbered.
pub fn size(text: &mut TextSystem, (palette, scale): (&Palette, f32), shown: &Shown) -> (f32, f32) {
    let font = font(palette, scale);
    let lines = lines(shown);
    let widest = lines
        .iter()
        .map(|(_, line)| text.shape_line(&untabbed(line), &font).width)
        .fold(0.0_f32, f32::max);
    let margin = if shown.numbered { (MARGIN * scale).round() } else { 0.0 };
    (widest + margin, lines.len() as f32 * line_height(text, (&font, scale)))
}

/// Its text drawn from `rect`'s top left, clipped to it.
pub fn paint(layer: &mut Layer, text: &mut TextSystem, (look, shown, rect): (Look, &Shown, Rect)) {
    let (palette, scale, opacity) = look;
    let px = |v: f32| (v * scale).round();
    let font = font(palette, scale);
    let metrics = text.metrics(&font);
    let line_h = line_height(text, (&font, scale));
    let margin = if shown.numbered { px(MARGIN) } else { 0.0 };
    let left = rect.min_x() + margin;
    let width_of =
        |text: &mut TextSystem, part: &str| text.shape_line(&untabbed(part), &font).width;
    for (row, (start, line)) in lines(shown).iter().enumerate() {
        let top = rect.min_y() + row as f32 * line_h;
        if top > rect.max_y() {
            break;
        }
        let end = start + line.len();
        let mut numbers: Vec<String> = Vec::new();
        for (n, place) in shown.places.places.iter().enumerate() {
            for range in &place.ranges {
                if range.start > end || range.end < *start {
                    continue;
                }
                if range.start >= *start && !numbers.contains(&(n + 1).to_string()) {
                    numbers.push((n + 1).to_string());
                }
                let (from, to) = (range.start.max(*start) - start, range.end.min(end) - start);
                let (Some(before), Some(through)) = (line.get(..from), line.get(..to)) else {
                    continue;
                };
                let x0 = left + width_of(text, before);
                let x1 = (left + width_of(text, through)).max(x0 + px(2.0));
                let bounds = Rect::new((x0.round(), top), ((x1 - x0).round(), line_h));
                layer.quad(Quad {
                    corner_radius: px(2.0),
                    border_width: scale.round().max(1.0),
                    border_color: palette.accent.with_alpha(PLACE_EDGE * opacity),
                    ..Quad::filled(bounds, palette.accent.with_alpha(PLACE_FILL * opacity))
                });
            }
        }
        let baseline = centered_baseline(top, line_h, &metrics);
        if shown.numbered && !numbers.is_empty() {
            let small = Font::new(palette.ui_font.clone(), px(palette.ui_font_size - 2.0));
            let shaped = text.shape_line(&numbers.join(","), &small);
            let color = palette.accent.with_alpha(opacity);
            draw_text(layer, (&shaped, (rect.min_x(), baseline), color));
        }
        let source = untabbed(line);
        let spec = CodeLine {
            source: &source,
            extension: shown.extension,
            font: &font,
            x: left,
            baseline,
            palette,
            max_x: rect.max_x(),
        };
        draw_code(layer, text, spec);
    }
}

/// The lines shown (each with where it starts in the text), the last one "…" when there
/// are more.
fn lines(shown: &Shown) -> Vec<(usize, String)> {
    let mut lines: Vec<(usize, String)> = Vec::new();
    let mut start = 0;
    for line in shown.text.split('\n') {
        if lines.len() == shown.most_lines.max(1) {
            if let Some(last) = lines.last_mut() {
                last.1 = "…".to_owned();
            }
            break;
        }
        lines.push((start, line.trim_end_matches('\r').to_owned()));
        start += line.len() + 1;
    }
    lines
}

/// A line with its tabs drawn as spaces.
fn untabbed(line: &str) -> String {
    line.replace('\t', TAB)
}

#[cfg(test)]
#[path = "../tests/unit/template_preview.rs"]
mod tests;
