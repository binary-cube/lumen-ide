//! Language intelligence in the editor: completion, go to definition, the symbol index.

mod completion;
mod definitions;
mod symbols;
use super::super::*;

impl Workbench {
    /// The language at the cursor (in PHP: the HTML outside `<?php`, the CSS in `<style>`…).
    pub(in crate::workbench) fn language_at_cursor(&self) -> Option<LanguageId> {
        let tab = self.tabs.get(self.active)?;
        let head = tab.doc.selections().primary().head;
        Some(
            tab.syntax
                .snapshot()
                .map_or_else(|| tab.syntax.language().clone(), |s| s.language_at(head).clone()),
        )
    }

    /// After a typed character, the text the language inserts (`</div>`, the cursor left
    /// before it; `php` and a new line after `<?`, the cursor after it): asked of the
    /// language at the cursor, then of the file's own. Its own undo step; one that may be
    /// taken back by the next character is remembered ([`Self::retract_typed`]).
    pub(in crate::workbench) fn auto_close(&mut self, text: &mut TextSystem, typed: char) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let head = tab.doc.selections().primary().head;
        let own = tab.syntax.language().clone();
        let at_cursor = self.intelligence();
        let of_file = self.support.intelligence.iter().find(|i| i.language() == own).cloned();
        let asked = at_cursor.iter().chain(
            of_file
                .iter()
                .filter(|f| at_cursor.as_ref().is_none_or(|c| c.language() != f.language())),
        );
        let mut snapshot = None;
        let mut insert = None;
        for intel in asked {
            if !intel.on_type_triggers().contains(&typed) {
                continue;
            }
            let text = snapshot.get_or_insert_with(|| tab.text());
            insert = intel.on_type(text, head, typed);
            if insert.is_some() {
                break;
            }
        }
        let Some(insert) = insert else { return };
        let back = insert.text[insert.cursor.min(insert.text.len())..].chars().count();
        self.edit(text, |doc| {
            commands::insert_text(doc, &insert.text);
            for _ in 0..back {
                commands::move_cursors(doc, Motion::Left, false);
            }
        });
        if !insert.retract_on.is_empty()
            && let Some(tab) = self.tabs.get(self.active)
        {
            let head = tab.doc.selections().primary().head;
            self.editor_input.typed_insert =
                Some((tab.doc.id(), tab.doc.version(), head, insert.retract_on));
        }
    }

    /// `typed` takes back the text the language just inserted (`=` after `<?php`'s
    /// completion: `<?=`), when nothing was done since: undone, before `typed` goes in.
    pub(in crate::workbench) fn retract_typed(&mut self, text: &mut TextSystem, typed: char) {
        let Some((doc, version, head, retract_on)) = self.editor_input.typed_insert.take() else {
            return;
        };
        let Some(tab) = self.tabs.get(self.active) else { return };
        let untouched = tab.doc.id() == doc
            && tab.doc.version() == version
            && tab.doc.selections().primary().head == head;
        if untouched && retract_on.contains(&typed) {
            self.edit(text, |doc| {
                doc.undo();
            });
        }
    }

    /// The intelligence of the language at the cursor (in PHP: PHP, not the surrounding HTML).
    pub(in crate::workbench) fn intelligence(&self) -> Option<Arc<dyn LanguageIntelligence>> {
        let head = self.tabs.get(self.active)?.doc.selections().primary().head;
        self.intelligence_at(head)
    }

    /// The intelligence of the language at `offset` in the active document.
    pub(in crate::workbench) fn intelligence_at(
        &self,
        head: usize,
    ) -> Option<Arc<dyn LanguageIntelligence>> {
        let tab = self.tabs.get(self.active)?;
        let language = tab
            .syntax
            .snapshot()
            .map_or_else(|| tab.syntax.language().clone(), |s| s.language_at(head).clone());
        self.support.intelligence.iter().find(|i| i.language() == language).cloned()
    }

    /// The path under which the active document appears in the index (unsaved documents have
    /// one too).
    pub(in crate::workbench) fn index_path(tab: &Tab) -> PathBuf {
        tab.doc
            .path()
            .map_or_else(|| PathBuf::from(format!("untitled:{}", tab.doc.id())), Path::to_path_buf)
    }

    /// The language level the active file is checked against (its own exception, or the
    /// project's), if its language has levels.
    pub(in crate::workbench) fn tab_level(&self) -> Option<String> {
        let tab = self.tabs.get(self.active)?;
        let language = tab.syntax.language();
        let project = crate::levels::LanguageLevels::get(&self.data.levels.chosen, language)?;
        let file = self.active_relative_path();
        let level = file
            .as_deref()
            .and_then(|f| self.data.levels.file_level(f, language))
            .unwrap_or(project);
        Some(level.to_owned())
    }

    /// The type (class, interface, trait, enum) at the cursor: the one named there (`new
    /// Foo`, `Foo::`, a type hint), otherwise the one containing it. Its FQN.
    pub(in crate::workbench) fn type_at_cursor(&mut self) -> Option<String> {
        self.refresh_symbols_now();
        let naming = self.intelligence().map(|i| i.naming()).unwrap_or_default();
        let separator = naming.namespace_separator;
        let tab = self.tabs.get(self.active)?;
        let head = tab.doc.selections().primary().head;
        let text = tab.text();
        let index = self.data.symbols.read().ok()?;
        let file = index.file(&Self::index_path(tab))?;
        // The name under the cursor, qualified (`\App\Foo`, `Models\User`) if it is.
        if let Some(range) = code_intelligence::rename::name_at((&text, head), ("", naming.sigil)) {
            let start = text
                .get(..range.start)?
                .char_indices()
                .rev()
                .take_while(|(_, c)| c.is_alphanumeric() || *c == '_' || Some(*c) == separator)
                .last()
                .map_or(range.start, |(i, _)| i);
            let fqn = file.resolve_class(text.get(start..range.end)?, head, &naming);
            if let Some((_, ty)) = index.type_by_fqn(&fqn) {
                return Some(ty.fqn.to_string());
            }
        }
        (code_intelligence::scope_at(file, head)
            .into_iter()
            .rev()
            .map(|i| &file.symbols[i])
            .find(|s| s.kind.is_type())
            .map(|s| s.fqn.clone()))
        .map(String::from)
    }

    /// Project access for intelligence: the root, the file contents (open ones from the
    /// editor, with unsaved changes) and directory listing.
    pub(in crate::workbench) fn with_project<R>(
        &self,
        f: impl FnOnce(&code_intelligence::Project<'_>) -> R,
    ) -> R {
        let open = |path: &Path| {
            let tab = self.tabs.iter().find(|t| t.doc.path() == Some(path))?;
            Some(tab.text_copy())
        };
        let root = self.project.as_ref().map(FileTree::root_path);
        // The project's levels, with the active file's exceptions (e.g. a script on PHP 7.4).
        let levels = self.data.levels.for_file(self.active_relative_path().as_deref());
        let kept = Some(&*self.data.disk_reads);
        editor_services::project_disk::with_project_kept(
            (root, &levels, &self.support.intelligence),
            (&open, kept),
            f,
        )
    }

    // ─── Breadcrumb and side panel ───
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/code/intelligence.rs"]
mod tests;
