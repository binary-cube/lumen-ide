//! A language server's completion in the editor: its list shown beside the built-in one or alone, its triggers, what an accepted item adds.

use super::*;

impl Workbench {
    /// A server's suggestions at the cursor: ranked from what it gave for this word, or asked
    /// and waited for. `None`: no server answers here.
    pub(in crate::workbench) fn served_completion(
        &mut self,
        source: &str,
        head: usize,
    ) -> Option<Suggested> {
        let doc = self.tabs.get(self.active)?.doc.id();
        let version = self.tabs.get(self.active)?.doc.version();
        let start = self.word_start(source, head);
        let announced = self.server_place(head).map(|(_, _, a)| a.doc);
        let cached = self.data.served.completion_cache.as_ref().filter(|c| {
            Some(c.doc) == announced
                && c.start == start
                && (!c.incomplete || self.data.served.completion.is_none())
                && c.retry.is_none_or(|asked| asked == version)
        });
        if let Some(cache) = cached {
            let prefix = source.get(start..head).unwrap_or_default();
            let items = code_intelligence::servers::rank(&cache.items, prefix);
            // An incomplete list is asked again as more is typed (shown meanwhile).
            let late = cache.late;
            if cache.incomplete
                && self.data.served.completion.is_none()
                && let Some(reply) = self.ask_server(head, |s, at| s.complete(at))
            {
                // Its list is shown meanwhile: no grace to wait for.
                let served = &mut self.data.served;
                served.completion = Some((announced.unwrap_or(doc), start, reply));
                served.completion_version = version;
                served.completion_grace = None;
            }
            return Some(Suggested::Items { items, replace: start..head, late });
        }
        // Asked already for this word: waiting.
        let served = &self.data.served;
        if served.completion.as_ref().is_some_and(|(d, s, _)| Some(*d) == announced && *s == start)
        {
            let overdue = served.completion_grace.is_none_or(|at| at <= kernel::time::now());
            return Some(Suggested::Waiting { overdue });
        }
        let reply = self.ask_server(head, |s, at| s.complete(at))?;
        let served = &mut self.data.served;
        served.completion = Some((announced.unwrap_or(doc), start, reply));
        served.completion_version = version;
        served.completion_shown = false;
        // A server that let the last grace pass isn't waited for again until it answers.
        served.completion_grace =
            (!served.completion_slow).then(|| kernel::time::now() + SERVER_GRACE);
        Some(Suggested::Waiting { overdue: served.completion_slow })
    }

    /// The built-in engine's list was shown while a server's was waited for: the server's
    /// joins it after when it comes.
    pub(in crate::workbench) fn built_in_list_shown(&mut self) {
        if self.data.served.completion.is_some() {
            self.data.served.completion_shown = true;
        }
    }

    /// The list was dismissed (Esc, a character that ends the word, the word erased): the
    /// server's pending question is dropped (cancelled) and its list forgotten, so an answer
    /// coming later doesn't open it again.
    pub(in crate::workbench) fn dismiss_served_completion(&mut self) {
        let served = &mut self.data.served;
        served.completion = None;
        served.completion_cache = None;
        served.completion_due = false;
        served.completion_grace = None;
        served.completion_shown = false;
    }

    /// Whether suggestions belong at `head` after an erase: a word is being typed there, or
    /// it follows a character after which the language or its server suggests (`.`, `->`).
    pub(in crate::workbench) fn suggests_after_erase(&self, source: &str, head: usize) -> bool {
        let head = source.floor_char_boundary(head.min(source.len()));
        if self.word_start(source, head) < head {
            return true;
        }
        let Some(before) = source[..head].chars().next_back() else { return false };
        let triggers = self.intelligence().map_or("", |i| i.completion_triggers());
        triggers.contains(before)
            || self.served_triggers(head).contains(before)
            || self.assist_triggers(head).contains(before)
    }

    /// The characters after which the active document's server suggests.
    pub(in crate::workbench) fn served_triggers(&self, head: usize) -> String {
        let Some(servers) = self.servers() else { return String::new() };
        match self.server_place(head) {
            Some((project, _, a)) if servers.served(project, &a.language) != Engine::BuiltIn => {
                servers.completion_triggers(project, &a.language)
            }
            _ => String::new(),
        }
    }

    /// A server's suggestion accepted: its own range replaced (to the cursor), what it adds
    /// elsewhere (an import) inserted, or worked out by the server and inserted when it comes.
    pub(in crate::workbench) fn after_served_accept(
        &mut self,
        item: &CompletionItem,
        inserted_at: usize,
    ) {
        if item.resolve.is_some() && item.edits.is_empty() {
            let reply = self.ask_server(inserted_at, |s, at| s.resolve(at, item));
            if let (Some(reply), Some(tab)) = (reply, self.tabs.get(self.active)) {
                self.data.served.resolve = Some((tab.doc.id(), tab.doc.version(), reply));
            }
        }
        self.data.served.completion_cache = None;
    }

    /// A resolved suggestion's imports, inserted if the document didn't change since it
    /// was accepted (they're about that text).
    pub(super) fn add_resolved_edits(
        &mut self,
        text: &mut TextSystem,
        (doc, version): (DocumentId, u64),
        item: &CompletionItem,
    ) {
        if item.edits.is_empty() {
            return;
        }
        let Some(tab) = self.tabs.get(self.active) else { return };
        if tab.doc.id() != doc || tab.doc.version() != version {
            return;
        }
        let edits: Vec<document::Edit> =
            item.edits.iter().map(|(r, t)| document::Edit::new(r.clone(), t.clone())).collect();
        self.edit(text, |doc| {
            doc.apply(document::Transaction::new(edits), None, document::EditKind::Command);
        });
    }
}
