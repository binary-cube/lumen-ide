//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for MarkdownViewer {
    fn status(&self) -> Option<String> {
        // Counted once per text (the status bar asks at each frame).
        let words = match self.words.get() {
            Some((version, words)) if version == self.version => words,
            _ => {
                let words = self.source.split_whitespace().count();
                self.words.set(Some((self.version, words)));
                words
            }
        };
        Some(i18n::tr!("markdown.words", count = words))
    }
}

impl ui_components::Pointing for MarkdownViewer {
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.press_at(p, clicks, mods)
    }

    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        if !self.bounds.contains(p) {
            return None;
        }
        if let Some(cursor) = self.controls.cursor_at(p) {
            return Some(cursor);
        }
        let local = self.local(p);
        if self.hit_at(local).is_some() {
            return None;
        }
        let layout = self.layout.as_ref()?;
        let shift = |b: usize| self.code_shift(b);
        let over = layout.runs.iter().any(|r| {
            r.shaped.is_some() && {
                let x = local.x + r.scroll.map_or(0.0, shift);
                r.rect.contains(Point::new(x, local.y))
            }
        });
        over.then_some(ui_components::ViewerCursor::Text)
    }
}

impl ui_components::Selecting for MarkdownViewer {
    fn selected_text(&self) -> Option<String> {
        let (a, b) = self.selected()?;
        let text = select::text(&self.layout.as_ref()?.runs, a, b);
        (!text.is_empty()).then_some(text)
    }

    fn select_all(&mut self) -> bool {
        let Some(layout) = &self.layout else { return false };
        self.selection = Some(Selection { anchor: 0, focus: select::total(&layout.runs) });
        true
    }

    fn clear_selection(&mut self) -> bool {
        self.selection.take().is_some()
    }
}

impl ui_components::Upkeep for MarkdownViewer {
    /// Its content still being made (the window's first frame waits for it).
    fn working(&self) -> bool {
        self.loading()
    }

    /// Its source and its images.
    fn memory(&self) -> ui_components::ViewMemory {
        let (ram, gpu) = self.drawn.memory();
        let ram = ram + self.layout_model.model().memory();
        // The selectable text: each run's place and text.
        let runs = self.layout.as_ref().map_or(0, |l| {
            l.runs
                .iter()
                .map(|r| std::mem::size_of_val(r) + r.text.capacity() + r.copy.capacity())
                .sum::<usize>()
        });
        ui_components::ViewMemory { ram: ram + (self.source.capacity() + runs) as u64, gpu }
    }

    fn purge(&mut self) {
        // The layout holds the images too: it goes as well (rebuilt on the next paint). A
        // build on its way is let go, with the caches it took.
        self.drawn.clear();
        self.tell_layout(crate::application::layout_build::LayoutMessage::Purge);
        self.layout = None;
    }
}

impl ui_components::FileView for MarkdownViewer {
    fn set_source(&mut self, source: &str) {
        if source != self.source {
            self.source = source.to_owned();
            self.version += 1;
        }
    }

    fn moved(&mut self, path: &Path) {
        self.path = path.to_path_buf();
        self.dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    }
}

/// Beside its Markdown text: it takes Select All and Copy once clicked, and follows the text's
/// scroll (Settings: sync scrolling).
impl ui_components::BesideText for MarkdownViewer {
    fn selects_in_split(&self) -> bool {
        true
    }

    fn source_line_at_top(&self) -> Option<f32> {
        if !settings::sync_scroll() {
            return None;
        }
        if let Some(line) = self.sync_to {
            return Some(line);
        }
        Some(self.layout.as_ref()?.lines.line_at(self.scroll))
    }

    fn scroll_to_source(&mut self, line: f32) -> bool {
        if !settings::sync_scroll() {
            return false;
        }
        match &self.layout {
            Some(l) if l.version == self.version => {
                let before = self.scroll;
                self.scroll = l.lines.y_of(line).clamp(0.0, self.max_scroll());
                (self.scroll - before).abs() > 0.5
            }
            // Not laid out yet (or for an older text): there once it is.
            _ => {
                self.sync_to = Some(line);
                true
            }
        }
    }

    fn reveal_source_line(&mut self, line: f32) -> bool {
        if !settings::sync_scroll() {
            return false;
        }
        let Some(l) = self.layout.as_ref().filter(|l| l.version == self.version) else {
            return false;
        };
        let y = l.lines.y_of(line);
        let h = self.bounds.size.height;
        if y >= self.scroll && y <= self.scroll + h * 0.9 {
            return false;
        }
        self.scroll = (y - h / 3.0).clamp(0.0, self.max_scroll());
        true
    }
}

impl MarkdownViewer {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames {
            moving: self.moving(),
            loading: self.loading(),
            ..ui_components::Frames::default()
        }
    }

    /// It moves now (the display's pace).
    fn moving(&self) -> bool {
        self.edge_speed().is_some()
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.layout_model.model().loading()
            || self.drawn.loading()
            || self.export.as_ref().is_some_and(view::DiagramView::waiting)
    }
}
