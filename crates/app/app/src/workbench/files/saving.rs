//! A tab saved, by hand or on its own after a pause, and closed.

use super::*;

impl Workbench {
    /// Saves the tab to its path or to `path` (Save As).
    pub fn save_tab(&mut self, i: usize, path: Option<PathBuf>) -> io::Result<()> {
        // Saved elsewhere (Save As), or changed (an edit saved before the poll that keeps a
        // changed tab came): kept (plan 117).
        if path.is_some() || self.tabs.get(i).is_some_and(Tab::is_dirty) {
            self.keep_tab(i);
        }
        let tab = &mut self.tabs[i];
        // Images have no text: only their transformations (rotate, flip) are saved, by the
        // viewer; the empty document is never written over the file.
        if let Some(v) = tab.viewer.as_mut().filter(|v| v.kind == ui_workbench::ViewerKind::Replace)
        {
            v.viewer.save()?;
            // A view whose save is a file's text (a comparison's result): saved from that
            // file's tab, announced like any save.
            if let Some(ui_workbench::ViewerAction::SaveText { path, text }) =
                v.viewer.take_action()
            {
                return self.save_text(&path, &text);
            }
            return Ok(());
        }
        // A large file's start, shown while the rest is read, is never written: it would put
        // its first lines in the file's place.
        if tab.partial {
            return Err(io::Error::new(io::ErrorKind::ResourceBusy, i18n::t("files.busy_reading")));
        }
        // A large text (over its file) is written on the worker: seconds of writing for
        // gigabytes, the window never waiting for them. A save of it under way already
        // writes what it holds (locked meanwhile): nothing waits for it.
        if tab.doc.buffer().is_outside() && self.from_app.waker.is_some() {
            self.save_in_background_to(i, path);
            return Ok(());
        }
        // One save of a file at a time: an automatic one under way finishes first.
        if let Some(target) = path.clone().or_else(|| tab.doc.path().map(Path::to_path_buf)) {
            self.finish_saves_of(&target);
        }
        let tab = &mut self.tabs[i];
        // A new file (or one saved elsewhere) takes on the destination's `.editorconfig` rules.
        if let Some(target) = &path {
            let ruler = apply_editorconfig(&mut tab.doc, target, &*self.ports.disk);
            tab.view.set_ruler(ruler);
        }
        // The final newline: `.editorconfig`'s choice, else the setting (on by default).
        let cleanup = tab.doc.save_cleanup();
        tab.doc.set_save_cleanup(cleanup.or_final_newline(crate::final_newline::enabled()));
        // What's on disk is still the previous version (the local history keeps it).
        let disk = &*self.ports.disk;
        let is_file = |p: &&Path| disk.kind(p) == Some(NodeKind::File);
        if let Some(existing) = path.as_deref().or(tab.doc.path()).filter(is_file) {
            let event = document::events::FileWillSave { path: existing.to_path_buf() };
            self.data.events.publish(&event);
        }
        let encoding = tab.doc.encoding();
        let saved = save_document(&mut tab.doc, path, &*self.ports.disk);
        tab.doc.set_save_cleanup(cleanup);
        saved?;
        self.saved_tab(i, encoding);
        Ok(())
    }

    /// What follows a tab's save: its state on disk kept (to tell a later change), the bytes
    /// written counted (the Task Manager), the same file's copies in other groups following,
    /// the save announced (the indexer, git: the watcher reports it later anyway), and a text
    /// read in another encoding said to be written as UTF-8 now.
    fn saved_tab(&mut self, i: usize, encoding: document::Encoding) {
        let tab = &mut self.tabs[i];
        let reencoded = tab.doc.encoding() != encoding;
        tab.disk_changed = false;
        tab.seen_on_disk(&*self.ports.disk);
        tab.saved_text = Some(text_fingerprint(tab.doc.buffer().chunks()));
        tab.untitled = None;
        tracing::info!(path = ?tab.doc.path(), "file saved");
        if let Some((len, _)) = tab.doc.path().and_then(|p| self.ports.disk.stamp(p)) {
            self.data.disk.written(len);
        }
        // The same file in other groups (their copies follow this one).
        let source = &self.tabs[i].doc;
        let saved = (source.path().map(Path::to_path_buf), self.tabs[i].saved_text);
        let format = (source.encoding(), source.line_ending());
        if let (Some(path), Some(text)) = saved {
            self.saved_everywhere(&path, text, format);
        }
        if let Some(path) = self.tabs[i].doc.path() {
            let event = document::events::FileSaved { path: path.to_path_buf() };
            self.data.events.publish(&event);
        }
        if reencoded {
            let name = self.tabs[i].title();
            let message = i18n::tr!("files.saved_as_utf8", name = name, from = encoding.label());
            workbench_model::WorkbenchHost::notify(
                self,
                workbench_model::Notification::info(message),
            );
        }
    }

    /// Automatic saving: once typing has paused (`now`: at once — another tab, the window
    /// left), the changed files that already exist on disk are written. `true` if any was.
    pub fn autosave(&mut self, now: bool) -> bool {
        if !crate::autosave::enabled() {
            return false;
        }
        if !now && self.autosave_deadline().is_none_or(|at| kernel::time::now() < at) {
            return false;
        }
        self.edit_moments.last = None;
        // Every group's tabs, not only the current one's. A file open in several groups is
        // written once, from the current group (where typing happens: the others' copies
        // only follow it, and may not have caught up yet).
        let mut seen = std::collections::HashSet::new();
        let mut saved = self.autosave_group(&mut seen);
        let current = self.editors.current;
        for g in (0..self.editors.groups.len()).filter(|&g| g != current) {
            self.swap_group(g);
            saved |= self.autosave_group(&mut seen);
            self.swap_group(g);
        }
        saved
    }

    /// Autosaves the current group's changed files not in `seen` (their paths are added).
    /// `true` if any was written.
    pub(super) fn autosave_group(&mut self, seen: &mut std::collections::HashSet<PathBuf>) -> bool {
        let mut saved = false;
        for i in 0..self.tabs.len() {
            let tab = &self.tabs[i];
            let Some(path) = tab.doc.path() else { continue };
            if !seen.insert(path.to_path_buf()) {
                continue;
            }
            let due = tab.untitled.is_none() && tab.holds_text() && tab.doc.is_dirty();
            if !due {
                continue;
            }
            // Changed on disk meanwhile: only the user's own save writes over it (said in the
            // log: why a changed file wasn't saved).
            if tab.disk_changed {
                tracing::info!(?path, "autosave: not written, the file changed on disk meanwhile");
                continue;
            }
            // Changed on disk right now, not reported yet (or missed): looked at as the
            // watcher's report would be, never written over.
            if tab.changed_on_disk(&*self.ports.disk) {
                let path = path.to_path_buf();
                let (seen, now) = (tab.disk_stamp, self.ports.disk.stamp(&path));
                tracing::info!(
                    ?path,
                    ?seen,
                    ?now,
                    "autosave: not written, its stamp on disk differs"
                );
                self.reload_written(std::slice::from_ref(&path));
                continue;
            }
            // Written on the worker (the disk's sync is never the UI's wait).
            saved |= self.save_in_background(i);
        }
        saved
    }

    /// When the pause in typing will be long enough to save (a redraw is scheduled then).
    pub fn autosave_deadline(&self) -> Option<std::time::Instant> {
        if !crate::autosave::enabled() {
            return None;
        }
        self.edit_moments.last.map(|at| at + crate::autosave::IDLE)
    }

    /// Closes the tab without asking (the app handles confirming changes).
    pub fn close_tab(&mut self, i: usize) {
        let tab = self.tabs.remove(i);
        self.let_go_of_tab(tab);
        if self.active >= i && self.active > 0 {
            self.active -= 1;
        }
        self.move_focus(Focus::Editor);
        self.layout();
        self.drop_empty_group();
    }

    /// A tab closed: its path kept for "Reopen Closed Tab", then released
    /// ([`Self::release_tab`]).
    pub(in crate::workbench) fn let_go_of_tab(&mut self, tab: Tab) {
        // For "Reopen Closed Tab" (⌘⇧T).
        if let Some(path) = tab.doc.path().filter(|_| tab.untitled.is_none()) {
            self.data.closed.retain(|p| p != path);
            self.data.closed.push(path.to_path_buf());
            if self.data.closed.len() > 30 {
                self.data.closed.remove(0);
            }
        }
        self.release_tab(tab);
    }

    /// What a tab let go holds, released: the worker forgets its document (an unsaved one's
    /// symbols the index), its hint and its tint go. A provisional tab a file browsed took
    /// the place of goes this way only: browsing never fills "Reopen Closed Tab".
    pub(in crate::workbench) fn release_tab(&mut self, tab: Tab) {
        if let Some(worker) = &self.syntax_work.worker {
            worker.forget(tab.doc.id());
        }
        // An unsaved document's symbols have no reason to stay in the index.
        if tab.doc.path().is_none()
            && let Ok(mut index) = self.data.symbols.write()
        {
            index.remove_file(&Self::index_path(&tab));
        }
        // A hint about it, its tint: let go with it (nothing kept alive undrawn).
        self.let_go_of_orphan_hint();
        self.tint_tab_id(tab.id, None);
    }
}
