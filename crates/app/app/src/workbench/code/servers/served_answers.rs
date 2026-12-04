//! A language server's other answers in the editor: hover, the signature, the highlights, a definition jumped to.

use super::*;

impl Workbench {
    /// The server's hover card for the word at `word` (its start): its answer when it came
    /// (`Some(Some(None))`: nothing to say, or nothing yet past its grace), else asked or
    /// waited for (`Some(None)`). `None`: no server answers here.
    pub(in crate::workbench) fn served_hover(
        &mut self,
        word: usize,
    ) -> Option<Option<Option<HoverInfo>>> {
        let doc = self.server_place(word).map(|(_, _, a)| a.doc)?;
        if let Some((d, at, answer)) = &self.data.served.hover_answer
            && *d == doc
            && *at == word
        {
            return Some(Some(answer.clone()));
        }
        if self.data.served.hover.as_ref().is_some_and(|(d, at, _)| *d == doc && *at == word) {
            // Past its grace: nothing from it yet, the built-in engine's card (the server's
            // answer is kept for the word when it comes). Its grace let go here too: the
            // card shown and no frame asked for it are one fact, whichever looked at the
            // clock first (this or the frame's `after_grace`).
            if self.served_hover_waiting() {
                return Some(None);
            }
            self.data.served.hover_grace = None;
            return Some(Some(None));
        }
        let reply = self.ask_server(word, |s, at| s.hover(at))?;
        self.data.served.hover = Some((doc, word, reply));
        self.data.served.hover_grace = Some(kernel::time::now() + SERVER_GRACE);
        Some(None)
    }

    /// The server's signature at `head`: its answer when it came for there (`Some(Some(_))`,
    /// `None` inside: nothing to say, or nothing yet past its grace), else asked or waited
    /// for (`Some(None)`). `None`: no server answers here.
    pub(in crate::workbench) fn served_signature(
        &mut self,
        head: usize,
    ) -> Option<Option<Option<SignatureHelp>>> {
        let doc = self.server_place(head).map(|(_, _, a)| a.doc)?;
        if let Some((d, at, answer)) = self.data.served.signature_answer.take()
            && d == doc
            && at == head
        {
            return Some(Some(answer));
        }
        let served = &self.data.served;
        if served.signature.as_ref().is_some_and(|(d, at, _)| *d == doc && *at == head) {
            // Past its grace: nothing from it yet, the built-in engine's parameters.
            let waiting = served.signature_grace.is_some_and(|at| kernel::time::now() < at);
            return Some((!waiting).then_some(None));
        }
        let reply = self.ask_server(head, |s, at| s.signature_help(at))?;
        self.data.served.signature = Some((doc, head, reply));
        self.data.served.signature_grace = Some(kernel::time::now() + SERVER_GRACE);
        Some(None)
    }

    /// The occurrences of the symbol at the cursor, as the server sees them (asked once per
    /// version and word; shown while the cursor rests in one of them, nothing selected).
    pub(in crate::workbench) fn sync_served_highlights(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let selection = tab.doc.selections().primary();
        if !selection.is_empty() || tab.doc.selections().len() != 1 {
            return;
        }
        let head = selection.head;
        // Only where a server answers (nothing copied otherwise).
        if self.served_at(head) == Engine::BuiltIn {
            return;
        }
        let Some((_, _, announced)) = self.server_place(head) else { return };
        let Some(tab) = self.tabs.get(self.active) else { return };
        let source = tab.text();
        let start = self.word_start(&source, head);
        let end = head
            + source[head..]
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
                .unwrap_or(source.len() - head);
        if start == end {
            return;
        }
        let key = (announced.doc, announced.version, start);
        let answered = self
            .data
            .served
            .highlights_answer
            .as_ref()
            .filter(|(k, _)| *k == key)
            .map(|(_, r)| r.clone());
        match answered {
            Some(ranges) => {
                let tab = &mut self.tabs[self.active];
                let shown = if ranges.len() >= 2
                    && ranges.iter().any(|r| r.start <= head && head <= r.end)
                {
                    ranges
                } else {
                    Vec::new()
                };
                if tab.occurrences != shown {
                    tab.occurrences = shown;
                    tab.marks_generation += 1;
                }
            }
            None => {
                if self.data.served.highlights.as_ref().is_none_or(|(k, _)| *k != key)
                    && let Some(reply) = self.ask_server(head, |s, at| s.highlights(at))
                {
                    self.data.served.highlights = Some((key, reply));
                }
            }
        }
    }

    /// "Go to Declaration" asked of the server: `true` if it's asked (the jump comes with
    /// its answer).
    pub(in crate::workbench) fn ask_served_definition(&mut self, head: usize) -> bool {
        let Some(doc) = self.server_place(head).map(|(_, _, a)| a.doc) else { return false };
        match self.ask_server(head, |s, at| s.definition(at)) {
            Some(reply) => {
                self.data.served.definition = Some((doc, head, reply));
                self.data.served.definition_grace = Some(kernel::time::now() + DEFINITION_GRACE);
                true
            }
            None => false,
        }
    }

    /// The server's declaration: jumped to (none: the built-in engine's, as before).
    pub(super) fn jump_to_served(
        &mut self,
        text: &mut TextSystem,
        (doc, at): (DocumentId, usize),
        locations: Vec<ServedLocation>,
    ) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let here = tab.doc.path().map(Path::to_path_buf);
        if self.server_place(at).map(|(_, _, a)| a.doc) != Some(doc) {
            return;
        }
        let Some(target) = locations.into_iter().next() else {
            self.goto_built_in_definition(text, at);
            return;
        };
        if here.as_deref() != Some(target.path.as_path())
            && let Err(e) = self.open_file(&target.path)
        {
            tracing::warn!(path = %target.path.display(), error = %e, "can't open");
            return;
        }
        let offset = target.range.start;
        self.move_focus(Focus::Editor);
        self.jump(text, |doc| commands::click(doc, (offset.min(doc.buffer().len()), false, false)));
    }
}
