//! How wide the text is, for the horizontal scroll: the whole document's widest line (counted
//! once per text, tab width and folds; after an edit only the lines it changed), or a large
//! file's widest line among those shown so far (its text is never read whole).

use super::*;

impl EditorView {
    /// A large file's widest line in pixels (its text is never read whole): the widest of the
    /// lines shown so far, those shown now measured each frame (a few dozen), so the range
    /// grows as wider ones scroll in. `Some` only when it changed.
    pub(super) fn seen_width(
        &mut self,
        doc: &Document,
        (advance, line_height): (f32, f32),
    ) -> Option<f32> {
        let buffer = doc.buffer();
        let key = (doc.id(), doc.version(), buffer.len(), doc.tab_width(), 0);
        let same_font = self.width_advance == advance;
        self.width_advance = advance;
        let mut widest = match self.longest_line.value() {
            Some(widest) if self.longest_line.key() == Some(&key) => widest.clone(),
            _ => display::Widest::default(),
        };
        let before = widest.top().map(|(columns, _)| columns);
        let first = (self.scroll_y / line_height.max(1.0)).floor().max(0.0) as usize;
        let rows = (self.bounds.size.height / line_height.max(1.0)).ceil() as usize + 1;
        let mut text = String::new();
        for line in first..(first + rows).min(buffer.line_count()) {
            // A line read through a window: its characters counted (never read whole).
            let columns = if buffer.line_len(line) > SHOWN_LINE {
                buffer.char_count(buffer.line_start(line)..buffer.line_end(line))
            } else {
                buffer.write_line_upto(line, SHOWN_LINE, &mut text);
                display::longest_line_columns([text.as_str()].into_iter(), doc.tab_width(), &[])
            };
            widest.offer((columns, line as u32));
        }
        let after = widest.top().map(|(columns, _)| columns);
        let known = self.longest_line.key() == Some(&key);
        self.longest_line.set(key, widest);
        (!known || !same_font || before != after).then(|| after.unwrap_or(0) as f32 * advance)
    }

    /// The document's widest line in pixels (its columns, cached per text, tab width and
    /// folds, times the font's advance); `Some` only when it changed (the text, the tab width,
    /// the folds or the font), so the scroll is clamped then, not on every frame.
    pub(super) fn document_width(
        &mut self,
        doc: &Document,
        folds: &Folds,
        advance: f32,
    ) -> Option<f32> {
        let buffer = doc.buffer();
        let key = (doc.id(), doc.version(), buffer.len(), doc.tab_width(), folds.generation());
        let same_font = self.width_advance == advance;
        self.width_advance = advance;
        let known = self.longest_line.value().and_then(display::Widest::top);
        let columns = match known {
            Some((columns, _)) if self.longest_line.key() == Some(&key) => {
                if same_font {
                    return None;
                }
                columns
            }
            _ => {
                // After edits (the same document, tab width and folds): the changed lines
                // measured, the rest as it was — typing doesn't count the whole file.
                let edited = match (self.longest_line.key(), self.longest_line.value()) {
                    (Some(&(id, version, _, tab, generation)), Some(widest))
                        if (id, tab, generation)
                            == (doc.id(), doc.tab_width(), folds.generation()) =>
                    {
                        doc.changes_since(version).and_then(|changes| {
                            widest_after((buffer, &changes), (widest, tab, folds.hidden_ranges()))
                        })
                    }
                    _ => None,
                };
                let widest = edited.unwrap_or_else(|| {
                    #[cfg(test)]
                    {
                        self.width_scans += 1;
                    }
                    widest_line(buffer.chunks(), doc.tab_width(), folds.hidden_ranges())
                });
                let columns = widest.top().map_or(0, |(columns, _)| columns);
                self.longest_line.set(key, widest);
                columns
            }
        };
        Some(columns as f32 * advance)
    }
}
