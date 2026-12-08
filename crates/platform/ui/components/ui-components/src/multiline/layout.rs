//! Laying the field's text out: its visual lines (wrapped at words to its width) and where
//! each character sits on them; code's tabs measured as spaces.

use std::ops::Range;

use text_layout::{Font, TextSystem};

use super::{MultilineField, TAB_SPACES};

impl MultilineField {
    fn layout_key(&self, width: f32) -> (u64, u32) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.text.hash(&mut h);
        (h.finish(), width.to_bits())
    }

    /// Lays the text out at `width` (wrapped at words; a word longer than a line cut): its
    /// visual lines and where each character sits. Only when the text or the width changed.
    pub(super) fn layout(&mut self, text: &mut TextSystem, font: &Font, width: f32) {
        let key = self.layout_key(width);
        if self.laid_out == Some(key) {
            return;
        }
        self.laid_out = Some(key);
        self.lines.clear();
        self.stops.clear();
        let full = self.text.clone();
        let mut start = 0;
        let code = self.code.is_some();
        for paragraph in full.split('\n') {
            let end = start + paragraph.len();
            let shown = if code { untabbed(paragraph) } else { paragraph.to_owned() };
            let shaped = text.shape_line(&shown, font);
            let x_at = |i: usize| {
                let at = i - start;
                let widened = if code { tabs_before(paragraph, at) * (TAB_SPACES - 1) } else { 0 };
                shaped.x_at(at + widened)
            };
            let mut line_start = start;
            let mut last_space: Option<usize> = None;
            let bounds: Vec<usize> = paragraph
                .char_indices()
                .map(|(i, _)| start + i)
                .chain(std::iter::once(end))
                .collect();
            let mut k = 0;
            while k < bounds.len() {
                let at = bounds[k];
                let over = x_at(at) - x_at(line_start) > width && at > line_start;
                if over {
                    // Break after the last space on the line, or before this character.
                    let cut = match last_space {
                        Some(s) if s > line_start => s,
                        // A word longer than the line: cut before this character (a
                        // character wider than the line: alone on its line).
                        _ if bounds[k - 1] > line_start => bounds[k - 1],
                        _ => at,
                    };
                    self.push_line(line_start..cut, &bounds, &x_at);
                    line_start = cut;
                    last_space = None;
                    k = bounds.iter().position(|&b| b >= cut).unwrap_or(k);
                    continue;
                }
                if at < end && full[at..].starts_with(' ') {
                    last_space = Some(at + 1);
                }
                k += 1;
            }
            self.push_line(line_start..end, &bounds, &x_at);
            start = end + 1;
        }
    }

    fn push_line(&mut self, range: Range<usize>, bounds: &[usize], x_at: &dyn Fn(usize) -> f32) {
        let x0 = x_at(range.start);
        let stops = bounds
            .iter()
            .filter(|&&b| b >= range.start && b <= range.end)
            .map(|&b| (b, x_at(b) - x0))
            .collect();
        self.lines.push(range);
        self.stops.push(stops);
    }
}

/// A line of code with its tabs as spaces.
pub(super) fn untabbed(line: &str) -> String {
    line.replace('\t', &" ".repeat(TAB_SPACES))
}

/// How many tabs `line` has before byte `at`.
fn tabs_before(line: &str, at: usize) -> usize {
    line.get(..at).map_or(0, |before| before.matches('\t').count())
}
