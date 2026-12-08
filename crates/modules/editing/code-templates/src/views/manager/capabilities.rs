//! What the manager does beyond what every view does: under the mouse, its selection, its
//! costs, the text typed into its fields.

use kernel::Point;
use ui_components::{KeyReach, ViewerCursor, ViewerKey};

use super::*;

impl ui_components::Pointing for ManagerView {
    /// A part's (a field's text cursor), else a hand on what a click acts on.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p).or_else(|| {
            (self.hits_at(p).is_some() || self.bar.at(p).is_some()).then_some(ViewerCursor::Pointer)
        })
    }

    /// What a button of the body's bar writes, "+" and "Import…", and a part's own (a name
    /// cut short).
    fn tooltip_at(&self, p: Point) -> Option<ui_components::tooltip::Tip> {
        let said = |key: &str| {
            let r = self.hits.iter().find(|(r, _)| r.contains(p)).map(|(r, _)| *r)?;
            Some(ui_components::tooltip::Tip::new(r, i18n::t(key)))
        };
        let header = match self.hits_at(p) {
            Some(Hit::New) => said("code_templates.new"),
            Some(Hit::Import) => said("code_templates.import"),
            _ => None,
        };
        header
            .or_else(|| self.bar.tooltip_at(p, &self.bar_items))
            .or_else(|| self.controls.tooltip_at(p))
    }
}

impl ui_components::Selecting for ManagerView {
    /// ⌘C: what's selected in the field with the keys.
    fn selected_text(&self) -> Option<String> {
        let parts: [&dyn Control; 3] = [&self.search, &self.abbreviations, &self.description];
        let body: &dyn Control = &self.body;
        self.controls.selected_text_with(|i| match i {
            SEARCH..=DESCRIPTION => parts.get(i - SEARCH).copied(),
            BODY => Some(body),
            _ => None,
        })
    }
}

impl ui_components::Upkeep for ManagerView {
    fn is_loading(&self) -> bool {
        self.store.running() > 0
    }

    /// A separator lighting up under the mouse, a language's rows sliding as it folds, a
    /// list of choices (the languages, the places) appearing.
    fn is_animating(&self) -> bool {
        self.edges.iter().any(Splitter::is_animating)
            || self.list.is_animating()
            || self.languages.is_animating()
            || self.places.is_animating()
    }

    /// The next frame a list of choices asks for (its scrollbar fading).
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        [self.languages.next_frame(), self.places.next_frame()].into_iter().flatten().min()
    }
}

impl ui_components::TextEditing for ManagerView {
    /// Always: a part has the keys, else the rows do (as the project's tree: the tab focused,
    /// the arrows and letters go through its rows without a click first).
    fn wants_text(&self) -> bool {
        true
    }

    fn text_input(&mut self, typed: &str) -> bool {
        self.rows_by_default();
        let part = self.with_controls(|c, parts| c.text(parts, typed));
        self.after_part(part);
        part.is_some()
    }

    /// To the part with the keys; Esc on an empty search hands them to the rows.
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // An import's question: ↵ keeps both, Esc lets it go.
        if self.asking().is_some() {
            match key {
                ViewerKey::Enter => {
                    self.settle(Some(code_templates_domain::Clash::Both));
                    return true;
                }
                ViewerKey::Escape => {
                    self.settle(None);
                    return true;
                }
                _ => {}
            }
        }
        self.rows_by_default();
        // ↓ or ↵ in the search: on to the rows (what's found, gone through with the keys).
        if self.controls.focused() == Some(SEARCH)
            && matches!(key, ViewerKey::Down | ViewerKey::Enter)
        {
            self.keys_to_rows();
            return true;
        }
        let leaves = key == ViewerKey::Escape
            && self.controls.focused() == Some(SEARCH)
            && self.search.text().is_empty();
        let part = self.with_controls(|c, parts| {
            let used = c.key(parts, key, reach);
            if leaves {
                c.focus(parts, Some(ROWS));
            }
            used
        });
        self.after_part(part);
        part.is_some()
    }

    fn paste(&mut self, text: &str) -> bool {
        let part = self.with_controls(|c, parts| c.paste(parts, text));
        self.after_part(part);
        part.is_some()
    }
}
