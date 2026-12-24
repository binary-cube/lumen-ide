//! What the editor shows in the code beside the text, worked out lazily and in the
//! background, never per frame: the parameters' names at calls (inlay hints) for the
//! visible lines and a margin, and the usages / implementations after declarations (code
//! lenses). The file's language server first where it does them (its capability: vtsls,
//! clangd, intelephense…), its answer empty, an error or none: the built-in engine's.
//!
//! A frame only compares keys (the document, its version, the visible window, the index's
//! builds); the pacing, the jobs and the counting are [`editor_services::insight`]'s. Here
//! is what the window holds: each tab's hints and lenses, moved through the document's
//! changes while new ones are worked out.

use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use code_intelligence::inlay::InlayHint;
use editor_services::insight::{
    Answer, HintKey, HintsInput, Lens, LensAction, LensInput, LensKey, MARGIN, Runner, moved,
};
use ui_workbench::{Inlay, LineLens};

use super::super::*;

/// A tab's hints and lenses, with the versions they're about.
#[derive(Debug, Default)]
pub(in crate::workbench) struct TabInsight {
    hints: Arc<[Inlay]>,
    hints_version: u64,
    hints_for: Option<HintKey>,
    lenses: Vec<Lens>,
    lenses_version: u64,
    lenses_for: Option<LensKey>,
    /// The lenses as the view draws them (their lines), for `lines_version`.
    pub lines: Vec<LineLens>,
    lines_version: Option<u64>,
}

impl Workbench {
    /// Keeps the active tab's hints and lenses up to date (cheap per frame: keys
    /// compared). `true` if what's shown changed.
    pub(in crate::workbench) fn sync_insight(&mut self) -> bool {
        let mut changed = self.follow_edits();
        changed |= self.sync_hints();
        changed |= self.sync_lenses();
        changed
    }

    /// The hints and lenses moved through the edits since they were worked out.
    fn follow_edits(&mut self) -> bool {
        let Some(tab) = self.tabs.get_mut(self.active) else { return false };
        let version = tab.doc.version();
        let mut changed = false;
        let insight = &mut tab.insight;
        if insight.hints_version != version && !insight.hints.is_empty() {
            let hints = match tab.doc.changes_since(insight.hints_version) {
                Some(changes) => insight
                    .hints
                    .iter()
                    .filter_map(|h| {
                        Some(Inlay { offset: moved(&changes, h.offset)?, label: h.label.clone() })
                    })
                    .collect(),
                None => Vec::new(),
            };
            insight.hints = Arc::from(hints);
            changed = true;
        }
        insight.hints_version = version;
        if insight.lenses_version != version && !insight.lenses.is_empty() {
            let changes = tab.doc.changes_since(insight.lenses_version);
            insight.lenses = match changes {
                Some(changes) => std::mem::take(&mut insight.lenses)
                    .into_iter()
                    .filter_map(|l| Some(Lens { offset: moved(&changes, l.offset)?, ..l }))
                    .collect(),
                None => Vec::new(),
            };
            changed = true;
        }
        insight.lenses_version = version;
        if insight.lines_version != Some(version) || changed {
            let buffer = tab.doc.buffer();
            let mut lines: Vec<LineLens> = insight
                .lenses
                .iter()
                .map(|l| LineLens {
                    line: buffer.line_of(l.offset.min(buffer.len())) as u32,
                    parts: l.parts.iter().map(|(p, _)| p.clone()).collect(),
                })
                .collect();
            lines.dedup_by_key(|l| l.line);
            insight.lines = lines;
            insight.lines_version = Some(version);
        }
        tab.view.set_inlays(Arc::clone(&tab.insight.hints));
        changed
    }

    /// The hints' key now, if they're shown for the active tab.
    fn hint_key(&self) -> Option<HintKey> {
        let tab = self.tabs.get(self.active).filter(|t| t.editor_visible())?;
        let buffer = tab.doc.buffer();
        let visible = tab.view.visible_bytes(&tab.doc, &tab.folds);
        let first = buffer.line_of(visible.start);
        let last = buffer.line_of(visible.end);
        // Whole blocks of lines: a small scroll keeps the key.
        let from = first.saturating_sub(MARGIN) / MARGIN * MARGIN;
        let to = (last + MARGIN).div_ceil(MARGIN) * MARGIN;
        let served = self.served_at(tab.doc.selections().primary().head).uses_server();
        Some((tab.doc.id(), tab.doc.version(), from, to, served))
    }

    fn sync_hints(&mut self) -> bool {
        let enabled = crate::insight::hints();
        let Some(key) = self.hint_key().filter(|_| enabled) else {
            let tab = self.tabs.get_mut(self.active);
            if let Some(tab) = tab.filter(|t| !t.insight.hints.is_empty()) {
                tab.insight.hints = Arc::from(Vec::new());
                tab.insight.hints_for = None;
                tab.view.set_inlays(Arc::clone(&tab.insight.hints));
                return true;
            }
            return false;
        };
        let tab = &self.tabs[self.active];
        if tab.insight.hints_for == Some(key) {
            return false;
        }
        // Typed: after a pause; scrolled (the same version): at once.
        let typed = tab.insight.hints_for.is_some_and(|k| k.1 != key.1);
        if self.data.insight.hints_start(key, typed) {
            self.start_hints(key);
        }
        false
    }

    /// The hints for `key` asked of the server, else worked out by the built-in engine.
    fn start_hints(&mut self, key: HintKey) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let buffer = tab.doc.buffer();
        let last = key.3.min(buffer.line_count().saturating_sub(1));
        let range = buffer.line_start(key.2.min(last))..buffer.line_end(last);
        let head = tab.doc.selections().primary().head;
        if self.served_at(head).uses_server()
            && let Some(reply) = self.ask_server(head, |s, at| s.inlay_hints(at, range.clone()))
        {
            self.data.insight.hints_served(key, reply);
            return;
        }
        self.start_built_in_hints(key, range);
    }

    fn start_built_in_hints(&mut self, key: HintKey, range: Range<usize>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let language = tab.syntax.language().clone();
        let Some(intel) =
            self.support.intelligence.iter().find(|i| i.language() == language).cloned()
        else {
            // No engine of ours: nothing to show (and nothing asked again for this key).
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.insight.hints_for = Some(key);
            }
            return;
        };
        let path = Self::index_path(tab);
        let text = tab.text();
        let index = self.data.symbols.read().map(|i| i.clone()).unwrap_or_default();
        let input = HintsInput { intel, index, path, text, range };
        let wake = self.from_app.waker.as_ref().map(|w| Arc::clone(&w.0));
        let data = &mut self.data;
        let runner = Runner { pool: &data.jobs.modules, cancel: &data.jobs.cancel, wake };
        data.insight.run_hints(key, input, runner);
    }

    fn lens_key(&self) -> Option<LensKey> {
        let tab = self.tabs.get(self.active).filter(|t| t.editor_visible())?;
        let builds = self.data.indexer.as_ref().map_or(0, |i| i.builds_finished());
        let served = self.served_at(tab.doc.selections().primary().head).uses_server();
        Some((tab.doc.id(), tab.doc.version(), builds, self.data.generations.files(), served))
    }

    fn sync_lenses(&mut self) -> bool {
        let enabled = crate::insight::lenses();
        let Some(key) = self.lens_key().filter(|_| enabled) else {
            let tab = self.tabs.get_mut(self.active);
            if let Some(tab) = tab.filter(|t| !t.insight.lenses.is_empty()) {
                tab.insight.lenses.clear();
                tab.insight.lines.clear();
                tab.insight.lenses_for = None;
                return true;
            }
            return false;
        };
        let tab = &self.tabs[self.active];
        if tab.insight.lenses_for == Some(key) {
            return false;
        }
        // First shown at once; after an edit, a pause.
        let typed = tab.insight.lenses_for.is_some();
        if self.data.insight.lenses_start(key, typed) {
            self.start_lenses(key);
        }
        false
    }

    fn start_lenses(&mut self, key: LensKey) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let head = tab.doc.selections().primary().head;
        if self.served_at(head).uses_server()
            && let Some(reply) = self.ask_server(head, |s, at| s.code_lens(at))
        {
            self.data.insight.lenses_served(key, reply);
            return;
        }
        self.start_built_in_lenses(key);
    }

    fn start_built_in_lenses(&mut self, key: LensKey) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let language = tab.syntax.language().clone();
        let intel = self.support.intelligence.iter().find(|i| i.language() == language).cloned();
        // Only where types or functions are declared (and their usages can be found).
        let Some(intel) = intel
            .filter(|i| i.features().contains(&code_intelligence::LanguageFeature::Navigation))
        else {
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.insight.lenses_for = Some(key);
            }
            return;
        };
        let path = Self::index_path(tab);
        let text = tab.text();
        let root = self.project.as_ref().map(|p| p.root_path().to_path_buf());
        let queries = self.queries();
        let index = self.data.symbols.read().map(|i| i.clone()).unwrap_or_default();
        let input = LensInput { intel, index, path, text, root, queries, generation: key.3 };
        let wake = self.from_app.waker.as_ref().map(|w| Arc::clone(&w.0));
        let data = &mut self.data;
        let runner = Runner { pool: &data.jobs.modules, cancel: &data.jobs.cancel, wake };
        data.insight.run_lenses(key, input, runner);
    }

    /// The servers' answers and the jobs' results, kept. `true` if one came (a redraw).
    pub(in crate::workbench) fn poll_insight(&mut self) -> bool {
        let mut changed = false;
        for answer in self.data.insight.poll() {
            changed |= match answer {
                Answer::Hints(key, hints) => self.take_hints(key, hints),
                Answer::Lenses(key, lenses) => self.take_lenses(key, lenses),
                Answer::HintsFromEngine(key) => {
                    if let Some(range) = self.hint_range(key) {
                        self.start_built_in_hints(key, range);
                    }
                    false
                }
                Answer::LensesFromEngine(key) => {
                    if self.tabs.get(self.active).is_some_and(|t| t.doc.id() == key.0) {
                        self.start_built_in_lenses(key);
                    }
                    false
                }
            };
        }
        changed
    }

    /// The bytes of the active tab's lines `key` asks about, while it's that tab's.
    fn hint_range(&self, key: HintKey) -> Option<Range<usize>> {
        let tab = self.tabs.get(self.active).filter(|t| t.doc.id() == key.0)?;
        let buffer = tab.doc.buffer();
        let last = key.3.min(buffer.line_count().saturating_sub(1));
        Some(buffer.line_start(key.2.min(last))..buffer.line_end(last))
    }

    /// Hints worked out for `key`: shown in its tab (moved through the edits since).
    fn take_hints(&mut self, key: HintKey, mut hints: Vec<InlayHint>) -> bool {
        let Some(tab) =
            all_tabs_mut(&mut self.tabs, &mut self.editors.groups).find(|t| t.doc.id() == key.0)
        else {
            return false;
        };
        hints.sort_by_key(|h| h.offset);
        let inlays: Vec<Inlay> = match tab.doc.changes_since(key.1) {
            Some(changes) => hints
                .into_iter()
                .filter_map(|h| Some(Inlay { offset: moved(&changes, h.offset)?, label: h.label }))
                .collect(),
            None => Vec::new(),
        };
        tab.insight.hints = Arc::from(inlays);
        tab.insight.hints_version = tab.doc.version();
        tab.insight.hints_for = Some(key);
        tab.view.set_inlays(Arc::clone(&tab.insight.hints));
        true
    }

    /// Lenses worked out for `key`: shown in its tab (moved through the edits since).
    fn take_lenses(&mut self, key: LensKey, lenses: Vec<Lens>) -> bool {
        let Some(tab) =
            all_tabs_mut(&mut self.tabs, &mut self.editors.groups).find(|t| t.doc.id() == key.0)
        else {
            return false;
        };
        tab.insight.lenses = match tab.doc.changes_since(key.1) {
            Some(changes) => lenses
                .into_iter()
                .filter_map(|l| Some(Lens { offset: moved(&changes, l.offset)?, ..l }))
                .collect(),
            None => Vec::new(),
        };
        tab.insight.lenses.sort_by_key(|l| l.offset);
        tab.insight.lenses_version = tab.doc.version();
        tab.insight.lenses_for = Some(key);
        tab.insight.lines_version = None;
        true
    }

    /// When a pause ends and the hints or lenses are worked out.
    /// Only the editor in front's: a pause waited for by a tab no longer shown (another kind
    /// of tab in front) would be due for ever — a frame asked at every frame.
    pub(in crate::workbench) fn insight_deadline(&self) -> Option<Instant> {
        let shown = self.tabs.get(self.active).filter(|t| t.editor_visible()).map(|t| t.doc.id());
        self.data.insight.deadline(shown)
    }

    /// Nothing is waited for or worked out (snapshots wait for it).
    #[cfg(feature = "snapshot")]
    pub fn insight_settled(&self) -> bool {
        let tab = self.tabs.get(self.active);
        let done = tab.is_none_or(|t| {
            (t.insight.hints_for.is_some() || !crate::insight::hints() || !t.editor_visible())
                && (t.insight.lenses_for.is_some()
                    || !crate::insight::lenses()
                    || !t.editor_visible())
        });
        done && self.data.insight.idle()
    }

    /// A lens part clicked (`lens`: its index among the drawn ones): the cursor put on its
    /// declaration, its usages found or its implementations listed.
    pub(in crate::workbench) fn lens_clicked(
        &mut self,
        text: &mut TextSystem,
        lens: usize,
        part: usize,
    ) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let Some(line) = tab.insight.lines.get(lens).map(|l| l.line) else { return false };
        let buffer = tab.doc.buffer();
        let found = tab
            .insight
            .lenses
            .iter()
            .find(|l| buffer.line_of(l.offset.min(buffer.len())) as u32 == line)
            .and_then(|l| Some((l.offset, l.parts.get(part)?.1)));
        let Some((offset, action)) = found else { return false };
        self.move_focus(Focus::Editor);
        self.edit(text, |doc| {
            commands::click(doc, (offset.min(doc.buffer().len()) + 1, false, false))
        });
        match action {
            LensAction::Usages => self.run_command(workbench_model::FIND_USAGES).unwrap_or(false),
            LensAction::Implementations => self.go_to_related(text, Related::Implementations),
            LensAction::Nothing => false,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/integration/workbench/code/insight.rs"]
mod tests;
