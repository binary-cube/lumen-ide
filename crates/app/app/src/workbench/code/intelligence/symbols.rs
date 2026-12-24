//! The symbol index: the active document's symbols refreshed in the background, the project's index started, polled and measured.

use super::*;

impl Workbench {
    /// Requests re-extracting the active document's symbols (on the symbol thread), if it
    /// changed since the last extraction. The result goes into the index, and
    /// `poll_symbols` marks the version.
    pub(in crate::workbench) fn refresh_symbols(&mut self) {
        let level = self.tab_level();
        let ready = self.index_ready();
        let Some(tab) = self.tabs.get(self.active) else { return };
        let version = tab.doc.version();
        if tab.symbols_version == Some(version)
            && tab.diagnostics.checked_level == level
            && tab.diagnostics.checked_ready == ready
        {
            return;
        }
        let language = tab.syntax.language();
        let Some(intel) = self.support.intelligence.iter().find(|i| i.language() == *language)
        else {
            return;
        };
        if self.data.symbol_worker.is_none() {
            let wake: Arc<dyn Fn() + Send + Sync> = match &self.from_app.waker {
                Some(w) => Arc::clone(&w.0),
                None => Arc::new(|| {}),
            };
            self.data.symbol_worker = editor_services::symbols::SymbolWorker::start(wake);
        }
        let Some(worker) = &mut self.data.symbol_worker else {
            self.refresh_symbols_now();
            return;
        };
        worker.request(editor_services::symbols::Job {
            dependencies_left_out: self.data.marks.get().excludes_dependencies(),
            doc: tab.doc.id(),
            version,
            path: Self::index_path(tab),
            text: tab.doc.buffer().snapshot(),
            intel: Arc::clone(intel),
            index: Arc::clone(&self.data.symbols),
            level,
            index_ready: ready,
        });
    }

    /// The project's index is built and not indexing: what's checked against it (an
    /// unknown class) can be said.
    pub(in crate::workbench) fn index_ready(&self) -> bool {
        self.data.indexer.as_ref().is_some_and(|i| !i.is_busy())
    }

    /// Re-extracts the active document's symbols now, on the UI thread (for explicitly
    /// requested actions, e.g. "go to definition" right after an edit).
    pub(in crate::workbench) fn refresh_symbols_now(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        if tab.symbols_version == Some(tab.doc.version()) {
            return;
        }
        let language = tab.syntax.language();
        let Some(intel) = self.support.intelligence.iter().find(|i| i.language() == *language)
        else {
            return;
        };
        // Extracted first: the index is locked only to put the result in, so its readers
        // (other threads) never wait for a parse.
        let mut symbols = intel.extract(&tab.text());
        symbols.language = intel.language().to_string().into();
        // The index may be read right now by a thread (the canvas graph, usages): the UI doesn't
        // wait for it — extraction is retried on the next refresh.
        let Ok(mut index) = self.data.symbols.try_write() else { return };
        index.set_file(&Self::index_path(tab), symbols);
        drop(index);
        let version = tab.doc.version();
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.symbols_version = Some(version);
        }
    }

    /// The versions with symbols extracted on the symbol thread. `true` if anything changed.
    pub fn poll_symbols(&mut self) -> bool {
        let Some(worker) = &self.data.symbol_worker else { return false };
        let mut changed = false;
        for analysis in worker.finished() {
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.doc.id() == analysis.doc) {
                tab.symbols_version = Some(analysis.version);
                if tab.diagnostics.level_issues != analysis.issues
                    || tab.diagnostics.checked_level != analysis.level
                    || tab.diagnostics.deprecated != analysis.deprecated
                    || tab.diagnostics.unused != analysis.unused
                    || tab.diagnostics.requirements != analysis.requirements
                    || tab.diagnostics.problems != analysis.problems
                {
                    tab.diagnostics.requirements = analysis.requirements;
                    tab.diagnostics.problems = analysis.problems;
                    tab.diagnostics.level_issues = analysis.issues;
                    tab.diagnostics.deprecated = analysis.deprecated;
                    tab.diagnostics.unused = analysis.unused;
                    tab.diagnostics.issues_generation += 1;
                }
                tab.diagnostics.checked_level = analysis.level;
                tab.diagnostics.checked_ready = analysis.index_ready;
                changed = true;
            }
        }
        changed
    }

    /// Opens the project's index (the indexing module's): it loads `<project dir>/index`, reindexes
    /// what changed and keeps up to date from the project's events by itself.
    pub(in crate::workbench) fn start_symbol_index(&mut self, root: PathBuf) {
        self.data.indexer = None;
        let Some(provider) = self.support.index_providers.first() else { return };
        let wake: Arc<dyn Fn() + Send + Sync> = match &self.from_app.waker {
            Some(w) => Arc::clone(&w.0),
            None => Arc::new(|| {}),
        };
        // Into the handle others may hold already.
        let read = workspace::marks::ProjectMarks::read(&root, &*self.ports.disk);
        self.data.marks.replace((*read.get()).clone());
        let context = workbench_model::IndexContext {
            id: self.data.id,
            root: &root,
            events: &self.data.events,
            wake,
            intelligence: self.support.intelligence.clone(),
            marks: self.data.marks.clone(),
        };
        match provider.open(context) {
            Ok(index) => {
                self.data.symbols = index.symbols();
                self.data.indexer = Some(index);
                // A new index counts its builds from none (what was announced stays).
                self.data.indexing_seen.1 = 0;
                for tab in &mut self.tabs {
                    tab.symbols_version = None;
                }
            }
            Err(e) => tracing::warn!(error = %e, "the index didn't open"),
        }
    }

    /// The open project's symbol index (a measurement empties it to see what it held).
    #[cfg(test)]
    pub(crate) fn symbol_index(
        &self,
    ) -> Option<std::sync::Arc<std::sync::RwLock<code_intelligence::SymbolIndex>>> {
        self.data.indexer.as_ref().map(|i| i.symbols())
    }

    /// Indexing is in progress (for the status bar).
    pub fn indexing(&self) -> bool {
        self.data.indexer.as_ref().is_some_and(|i| i.is_busy())
    }

    /// `true` if the indexing state changed since the last call (the status bar).
    pub fn poll_indexer(&mut self) -> bool {
        // The model the index finds by meaning with, taken or given back (turned on / off,
        // let go while unused): an open search finds with it now.
        if self.data.indexer.as_ref().is_some_and(|i| i.sync_model()) {
            self.modal_view_command("refresh");
        }
        let busy = self.indexing();
        let builds = self.data.indexer.as_ref().map_or(0, |i| i.builds_finished());
        let (was_busy, seen) = self.data.indexing_seen;
        self.data.indexing_seen = (busy, builds);
        // A build ended since the last look (even one that started after it), or it stopped
        // being busy without one (the semantic vectors).
        let ended = builds != seen || (was_busy && !busy);
        let index = workspace::events::IndexKind::Symbols;
        let events = self.data.events.clone();
        if ended {
            if !was_busy {
                // Started and ended between two looks: announced both, in order.
                events.publish(&workspace::events::IndexingStarted { index });
            }
            // Built from the disk: the open tabs' declarations come from their text again
            // (unsaved changes count).
            for tab in all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
                tab.symbols_version = None;
            }
            events.publish(&workspace::events::IndexingFinished { index });
            self.measure_index_memory();
        }
        if busy && (ended || !was_busy) {
            events.publish(&workspace::events::IndexingStarted { index });
        }
        // Files reindexed one by one (a save, another program's change, a rename): said on
        // the project's bus, where the open documents' checks follow it.
        let updated = self.data.indexer.as_ref().map(|i| i.take_updated()).unwrap_or_default();
        if !updated.is_empty() {
            events.publish(&workspace::events::IndexUpdated { index, paths: updated });
        }
        self.recheck_after_index_updates();
        ended || busy != was_busy
    }

    /// What the symbol index takes per folder, measured in the background and said on the
    /// project's bus.
    pub(super) fn measure_index_memory(&self) {
        const DEPTH: usize = 3;
        let Some(index) = self.data.indexer.as_ref().map(|i| i.symbols()) else { return };
        let Some(root) = self.project.as_ref().map(|p| p.root_path().to_path_buf()) else {
            return;
        };
        let events = self.data.events.clone();
        kernel::work::run("index-memory", move || {
            let symbols = index.read().map(|index| index.clone());
            let Ok(symbols) = symbols else { return };
            let folders = std::sync::Arc::new(symbols.memory_by_folder(&root, DEPTH));
            events.publish(&workspace::events::IndexMemoryMeasured { folders });
        });
    }

    /// The open documents whose language checks them against the project (PHP's unknown
    /// methods, argument counts) checked again on the symbols' thread when other files'
    /// declarations changed (`IndexUpdated`, heard on the project's bus): each document
    /// once, however many files changed; a document's own reindex (its save) doesn't count.
    pub(super) fn recheck_after_index_updates(&mut self) {
        let changed = self.data.index_updates.take();
        if changed.is_empty() || !self.index_ready() {
            return;
        }
        let mut jobs = Vec::new();
        for tab in all_tabs(&self.tabs, &self.editors.groups) {
            let path = Self::index_path(tab);
            if changed.iter().all(|c| *c == path)
                || jobs.iter().any(|j: &editor_services::symbols::Job| j.doc == tab.doc.id())
            {
                continue;
            }
            let language = tab.syntax.language();
            let Some(intel) = self
                .support
                .intelligence
                .iter()
                .find(|i| i.language() == *language && i.checks_project())
            else {
                continue;
            };
            jobs.push(editor_services::symbols::Job {
                dependencies_left_out: self.data.marks.get().excludes_dependencies(),
                doc: tab.doc.id(),
                version: tab.doc.version(),
                path,
                text: tab.doc.buffer().snapshot(),
                intel: Arc::clone(intel),
                index: Arc::clone(&self.data.symbols),
                level: tab.diagnostics.checked_level.clone(),
                index_ready: true,
            });
        }
        if jobs.is_empty() {
            return;
        }
        let Some(worker) = self.symbol_worker() else { return };
        for job in jobs {
            worker.recheck(job);
        }
    }

    /// The symbols' thread (started on the first request).
    pub(super) fn symbol_worker(&mut self) -> Option<&mut editor_services::symbols::SymbolWorker> {
        if self.data.symbol_worker.is_none() {
            let wake: Arc<dyn Fn() + Send + Sync> = match &self.from_app.waker {
                Some(w) => Arc::clone(&w.0),
                None => Arc::new(|| {}),
            };
            self.data.symbol_worker = editor_services::symbols::SymbolWorker::start(wake);
        }
        self.data.symbol_worker.as_mut()
    }

    /// Re-extracts the active document's symbols after each finished parse (not on every
    /// keystroke): the breadcrumb and the structure panel use them.
    pub(in crate::workbench) fn refresh_symbols_after_parse(&mut self) {
        let level = self.tab_level();
        let ready = self.index_ready();
        let Some(tab) = self.tabs.get(self.active) else { return };
        let version = tab.doc.version();
        if tab.symbols_version == Some(version)
            && tab.diagnostics.checked_level == level
            && tab.diagnostics.checked_ready == ready
        {
            return;
        }
        let parsed = tab.syntax.snapshot().is_some_and(|s| s.version() == version)
            || !self.support.syntax.grammars().contains(tab.syntax.language());
        if parsed {
            self.refresh_symbols();
        }
    }
}
