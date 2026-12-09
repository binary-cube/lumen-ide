//! What's before the cursor, for those who expand it or suggest from it (the modules'
//! expanders and completion sources): the line up to the cursor, its indentation, the language
//! there, the project and the file; and Tab expanding it, by the first expander (by priority)
//! that answers, its places then gone through; or a chosen text surrounded by a template
//! picked from the completion list.

use super::super::*;

/// Where the cursor is, owned (an [`code_intelligence::ExpandAt`] borrows it).
#[derive(Debug, Clone)]
pub(in crate::workbench) struct CursorPlace {
    pub(in crate::workbench) head: usize,
    line_before: String,
    indent: String,
    unit: String,
    language: String,
    file: Option<std::path::PathBuf>,
    line: usize,
    /// The text chosen, to be surrounded (none: a bare cursor).
    selection: Option<String>,
    /// Where in its language the cursor is, found when a template asks.
    context: CursorContext,
}

/// Where in its language the cursor is, asked of the language when first needed (a scan of
/// its text before the cursor), then kept. The text is a snapshot (no copy): it's read only
/// if a template asks where the cursor is, never at each Tab in a huge file.
#[derive(Debug, Clone)]
pub(in crate::workbench) struct CursorContext {
    text: document::TextSnapshot,
    /// The language's part of the text (an embedded style sheet's), the cursor in it.
    region: std::ops::Range<usize>,
    head: usize,
    intelligence: Option<Arc<dyn LanguageIntelligence>>,
    found: std::cell::OnceCell<Option<&'static str>>,
}

impl code_intelligence::ContextOf for CursorContext {
    fn context(&self) -> Option<&'static str> {
        *self.found.get_or_init(|| {
            let intelligence = self.intelligence.as_ref()?;
            let within = self.head.checked_sub(self.region.start)?;
            let text = self.text.slice(self.region.clone());
            intelligence.template_context(&text, within)
        })
    }
}

impl CursorPlace {
    /// The line's text up to the cursor.
    pub(in crate::workbench) fn line_before(&self) -> &str {
        &self.line_before
    }
}

impl Workbench {
    /// Where the active tab's single cursor is (none: several cursors, or a selection).
    pub(in crate::workbench) fn cursor_place(&self) -> Option<CursorPlace> {
        let tab = self.tabs.get(self.active)?;
        let selection = tab.doc.selections().primary();
        if tab.doc.selections().len() != 1 || !selection.is_empty() {
            return None;
        }
        self.place_at(selection.head, None)
    }

    /// The active tab's single selection, to be surrounded: its place taken where it starts.
    fn chosen_place(&self) -> Option<(CursorPlace, std::ops::Range<usize>)> {
        let tab = self.tabs.get(self.active)?;
        let selection = tab.doc.selections().primary();
        if tab.doc.selections().len() != 1 || selection.is_empty() {
            return None;
        }
        let range = selection.range();
        let chosen = tab.doc.buffer().slice(range.clone());
        Some((self.place_at(range.start, Some(chosen))?, range))
    }

    fn place_at(&self, head: usize, selection: Option<String>) -> Option<CursorPlace> {
        let tab = self.tabs.get(self.active)?;
        let doc = &tab.doc;
        let buffer = doc.buffer();
        let line = buffer.line_of(head);
        let line_start = buffer.line_start(line);
        let line_before = buffer.slice(line_start..head);
        // The language at the start of the line's text: what was just typed may not be in the
        // last parse yet (e.g. HTML inside PHP, where PHP would show up at the cursor).
        let at = line_start + (line_before.len() - line_before.trim_start().len());
        let language = tab
            .syntax
            .snapshot()
            .map_or_else(|| tab.syntax.language().clone(), |s| s.language_at(at.min(head)).clone());
        let indent: String = line_before.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let text = buffer.snapshot();
        let region = tab
            .syntax
            .snapshot()
            .and_then(|s| s.region_at(at.min(head)))
            .filter(|r| r.end <= text.len())
            .unwrap_or(0..text.len());
        let intelligence =
            self.support.intelligence.iter().find(|i| i.language() == language).cloned();
        let context =
            CursorContext { text, region, head, intelligence, found: std::cell::OnceCell::new() };
        Some(CursorPlace {
            head,
            line_before,
            indent,
            unit: doc.indent().unit(),
            language: language.as_str().to_owned(),
            file: doc.path().map(std::path::Path::to_path_buf),
            line: line + 1,
            selection,
            context,
        })
    }

    /// `place` as the modules are told it.
    pub(in crate::workbench) fn expand_at<'a>(
        &'a self,
        place: &'a CursorPlace,
    ) -> code_intelligence::ExpandAt<'a> {
        code_intelligence::ExpandAt {
            line_before: &place.line_before,
            indent: &place.indent,
            unit: &place.unit,
            language: &place.language,
            project: self.project.as_ref().map(|_| self.data.id),
            root: self.project.as_ref().map(|p| p.root_path()),
            file: place.file.as_deref(),
            line: place.line,
            selection: place.selection.as_deref(),
            clipboard: Some(code_intelligence::ClipboardAt(self)),
            context: Some(code_intelligence::ContextAt(&place.context)),
        }
    }

    /// The chosen text surrounded by a template: the list of those that surround it (their
    /// body names the selection) shown at it, the one picked put in its place. `false`:
    /// nothing chosen, or no template surrounds.
    pub fn surround_with_template(&mut self, text: &mut TextSystem) -> bool {
        let Some((place, range)) = self.chosen_place() else { return false };
        let at = self.expand_at(&place);
        let items: Vec<code_intelligence::CompletionItem> = self
            .support
            .completion_sources
            .iter()
            .flat_map(|source| source.items(&at))
            .map(|s| code_intelligence::CompletionItem { replace: Some(range.clone()), ..s.item })
            .collect();
        if items.is_empty() {
            return false;
        }
        // Chosen forward: the list replaces from its start to the cursor.
        self.edit(text, |doc| {
            commands::click(doc, (range.start, false, false));
            commands::click(doc, (range.end, true, false));
        });
        self.list_at_cursor(text, items, range)
    }

    /// Expands the abbreviation before the cursor (a template, Emmet…), if an expander of the
    /// language at the cursor sees one there. `true` if it expanded.
    pub(in crate::workbench) fn expand_abbreviation(&mut self, text: &mut TextSystem) -> bool {
        let Some(place) = self.cursor_place() else { return false };
        let at = self.expand_at(&place);
        // A chain of responsibility: the first of the language's expanders (by priority) that
        // sees something to expand takes the Tab.
        let Some(expansion) = self
            .support
            .expanders
            .iter()
            .filter(|e| e.applies(at.language))
            .find_map(|e| e.expand(&at))
        else {
            return false;
        };
        let head = place.head;
        // What another module answered is checked: a `replace` past the line's start or
        // inside a character puts nothing, a cursor past the text or inside a character goes
        // to its end.
        let line = place.line_before();
        if expansion.replace > line.len() || !line.is_char_boundary(line.len() - expansion.replace)
        {
            return false;
        }
        let start = head - expansion.replace;
        let within = Some(expansion.cursor)
            .filter(|c| expansion.text.is_char_boundary(*c))
            .unwrap_or(expansion.text.len());
        let cursor = start + within;
        let edited = self.edit(text, |doc| {
            commands::click(doc, (start, false, false));
            commands::click(doc, (head, true, false));
            commands::insert_text(doc, &expansion.text);
            commands::click(doc, (cursor, false, false));
        });
        if edited {
            self.begin_tab_stops(text, (&expansion.places, (start, expansion.text.len())));
        }
        edited
    }
}

impl code_intelligence::Clipboard for Workbench {
    fn text(&self) -> Option<String> {
        workbench_model::SystemHost::clipboard_text(self)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/editor/expanding.rs"]
mod tests;
