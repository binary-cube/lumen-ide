//! The language servers in the editor (the language servers module's port): the project's
//! documents announced on its bus as they open, change and close — the module follows them —
//! and the questions only a server answers well asked of it, never waited for: each
//! [`Reply`] is looked at when the module wakes the app ([`Workbench::poll_servers`]), its
//! answer used at the next frame. A language whose engine is the server's alone gets the
//! server's answers; with both engines, both; while no server of it is ready (starting,
//! stopped, crashed), and for code embedded in another language, the built-in engine's.

mod served_answers;
mod served_completion;
use std::time::Instant;

use code_intelligence::servers::{Engine, Kept, LanguageServers, Reply, ServedLocation, ServerAt};
use code_intelligence::{CompletionItem, HoverInfo, SignatureHelp};
use document::events::{DocumentChanged, DocumentClosed, DocumentOpened};
pub(in crate::workbench) use editor_services::served::{
    Announced, DEFINITION_GRACE, SERVER_GRACE, Suggested,
};

use super::super::*;

/// An announcement published once the tabs were looked at.
type Publish = Box<dyn FnOnce(&kernel::EventBus)>;

impl Workbench {
    /// The language servers' port (the module's), if it's there.
    pub(in crate::workbench) fn servers(&self) -> Option<Arc<dyn LanguageServers>> {
        self.support.servers.first().cloned()
    }

    /// Where a question about the active document at `offset` is asked: its project, the
    /// document announced for its file, its path and language — when the language there is
    /// the file's own (embedded code is the built-in engine's).
    fn server_place(&self, offset: usize) -> Option<(kernel::ProjectId, PathBuf, Announced)> {
        self.project.as_ref()?;
        let tab = self.tabs.get(self.active)?;
        let path = tab.doc.path()?;
        let announced = self.data.served.announced.get(path)?;
        let language = tab.syntax.language();
        if language.as_str() != announced.language {
            return None;
        }
        let at = tab
            .syntax
            .snapshot()
            .map_or_else(|| language.clone(), |s| s.language_at(offset).clone());
        (at == *language).then(|| (self.data.id, path.to_path_buf(), announced.clone()))
    }

    /// What answers the active document at `offset` now.
    pub(in crate::workbench) fn served_at(&self, offset: usize) -> Engine {
        let Some(servers) = self.servers() else { return Engine::BuiltIn };
        match self.server_place(offset) {
            Some((project, _, announced)) => servers.served(project, &announced.language),
            None => Engine::BuiltIn,
        }
    }

    /// A language server answers `feature` for `language`'s files in this project now: names
    /// resolved and renamed
    /// ([`code_intelligence::LanguageFeature::NAMES`]) once one of its servers is ready, so
    /// a language without a built-in engine of its own (one served only) offers them too.
    pub(in crate::workbench) fn server_provides(
        &self,
        language: &str,
        feature: code_intelligence::LanguageFeature,
    ) -> bool {
        self.project.is_some()
            && code_intelligence::LanguageFeature::NAMES.contains(&feature)
            && self.servers().is_some_and(|s| s.served(self.data.id, language).uses_server())
    }

    /// Asks the active document's server at `offset` (`None`: no server answers there).
    pub(in crate::workbench) fn ask_server<T>(
        &self,
        offset: usize,
        ask: impl FnOnce(&dyn LanguageServers, &ServerAt<'_>) -> Option<T>,
    ) -> Option<T> {
        let servers = self.servers()?;
        let (project, path, announced) = self.server_place(offset)?;
        if servers.served(project, &announced.language) == Engine::BuiltIn {
            return None;
        }
        let at = ServerAt {
            project,
            document: announced.doc,
            path: &path,
            language: &announced.language,
            version: announced.version,
            offset,
        };
        ask(servers.as_ref(), &at)
    }

    /// The project's files open in tabs announced on its bus: opened, changed (a new
    /// version), closed. Cheap when nothing changed (a version compared per tab).
    pub(in crate::workbench) fn announce_documents(&mut self) {
        if self.project.is_none() || self.support.servers.is_empty() {
            return;
        }
        let root = self.project.as_ref().map(|p| p.root_path().to_path_buf()).unwrap_or_default();
        let mut seen: Vec<PathBuf> = Vec::new();
        let mut events: Vec<Publish> = Vec::new();
        for tab in all_tabs(&self.tabs, &self.editors.groups) {
            let Some(path) = tab.doc.path() else { continue };
            if is_virtual(path)
                || !path.starts_with(&root)
                || !tab.holds_text()
                || seen.iter().any(|p| p == path)
            {
                continue;
            }
            seen.push(path.to_path_buf());
            let now = Announced {
                doc: tab.doc.id(),
                language: tab.syntax.language().to_string(),
                version: tab.doc.version(),
            };
            let before = self.data.served.announced.get(path);
            if before == Some(&now) {
                continue;
            }
            let text = tab.doc.buffer().snapshot();
            let path = path.to_path_buf();
            match before {
                Some(old) if old.doc == now.doc && old.language == now.language => {
                    let e = DocumentChanged {
                        document: now.doc,
                        path: path.clone(),
                        version: now.version,
                        text,
                    };
                    events.push(Box::new(move |bus| bus.publish(&e)));
                }
                old => {
                    if let Some(old) = old {
                        let e = DocumentClosed { document: old.doc, path: path.clone() };
                        events.push(Box::new(move |bus| bus.publish(&e)));
                    }
                    let e = DocumentOpened {
                        document: now.doc,
                        path: path.clone(),
                        language: now.language.clone(),
                        version: now.version,
                        text,
                    };
                    events.push(Box::new(move |bus| bus.publish(&e)));
                }
            }
            self.data.served.announced.insert(path, now);
        }
        let gone: Vec<(PathBuf, DocumentId)> = self
            .data
            .served
            .announced
            .iter()
            .filter(|(p, _)| !seen.contains(p))
            .map(|(p, a)| (p.clone(), a.doc))
            .collect();
        for (path, doc) in gone {
            self.data.served.announced.remove(&path);
            let e = DocumentClosed { document: doc, path };
            events.push(Box::new(move |bus| bus.publish(&e)));
        }
        let bus = self.data.events.clone();
        for publish in events {
            publish(&bus);
        }
    }

    /// The servers' answers come: kept for the next frame. `true` if one came (a redraw).
    pub fn poll_servers(&mut self) -> bool {
        let came = self.data.served.poll();
        if came.links {
            // The link under the mouse is looked for again with them.
            self.links.shown = None;
        }
        let mut changed = came.changed;
        changed |= self.poll_navigation();
        changed |= self.poll_actions();
        changed
    }

    /// The active document's declarations as its server sees them (plan 46d), for the
    /// Structure panel — only where the built-in engine has none: its language has no
    /// structure of ours, or ours found nothing in it. The last answer is kept per document
    /// and used until the next version's comes; one question at a time, its answer read by
    /// `poll_servers` (nothing waited for here).
    pub(in crate::workbench) fn served_outline(
        &mut self,
    ) -> Option<Arc<code_intelligence::FileSymbols>> {
        let tab = self.tabs.get(self.active)?;
        let (doc, version) = (tab.doc.id(), tab.doc.version());
        let language = tab.syntax.language().as_str().to_owned();
        let ours_known =
            self.support.intelligence.iter().any(|i| i.language().as_str() == language);
        if ours_known {
            // Ours extracted for this version and empty: nothing of ours to show.
            if tab.symbols_version != Some(version) {
                return self.kept_outline(doc);
            }
            let path = Self::index_path(tab);
            let ours = self
                .data
                .symbols
                .try_read()
                .ok()?
                .file(&path)
                .is_some_and(|f| !f.symbols.is_empty());
            if ours {
                return None;
            }
        }
        let kept = self.kept_outline(doc);
        let answered = matches!(&self.data.served.outline_answer, Some((d, v, _)) if *d == doc && *v == version);
        let asking =
            matches!(&self.data.served.outline, Some((d, v, ..)) if *d == doc && *v == version);
        if !answered
            && !asking
            && self.served_at(0).uses_server()
            && let Some(reply) = self.ask_server(0, |s, at| s.symbols(at))
        {
            self.data.served.outline = Some((doc, version, language, reply));
        }
        kept
    }

    /// A document's declarations are being asked of its server (the snapshots wait).
    #[cfg(feature = "snapshot")]
    pub fn outline_asked(&self) -> bool {
        self.data.served.outline.is_some()
    }

    /// The server's last declarations of document `doc` (any version).
    fn kept_outline(&self, doc: DocumentId) -> Option<Arc<code_intelligence::FileSymbols>> {
        match &self.data.served.outline_answer {
            Some((d, _, file)) if *d == doc && !file.symbols.is_empty() => Some(Arc::clone(file)),
            _ => None,
        }
    }

    /// When a question asked of a server is next looked at without its answer (its grace
    /// ends: the built-in engine's answer is shown then). One redraw is scheduled for it.
    pub fn served_deadline(&self) -> Option<Instant> {
        let pending = [
            self.data.served.deadline(),
            self.navigation_deadline(),
            self.actions_deadline(),
            self.insight_deadline(),
        ];
        pending.into_iter().flatten().min()
    }

    /// A hover card is waited for from a server, within its grace.
    pub(in crate::workbench) fn served_hover_waiting(&self) -> bool {
        self.data.served.hover_waiting()
    }

    /// The questions whose grace ended without an answer: the built-in engine's answer
    /// meanwhile — the list, the signature at the same place, the declaration it knows.
    fn after_grace(&mut self, text: &mut TextSystem) {
        let now = kernel::time::now();
        // Nothing due (most frames): nothing looked at.
        if self.served_deadline().is_none_or(|at| at > now) {
            return;
        }
        self.navigation_after_grace(text);
        let over = |grace: &mut Option<Instant>| grace.take_if(|at| *at <= now).is_some();
        // A card's grace over: the built-in engine's card is made by this frame's hover
        // (no grace left to schedule frames for).
        over(&mut self.data.served.hover_grace);
        // The word's start from its line up to the cursor (a word never spans lines): the
        // whole text never copied for it.
        let here = self.tabs.get(self.active).map(|t| {
            let head = t.doc.selections().primary().head;
            let buffer = t.doc.buffer();
            let line_start = buffer.line_start(buffer.line_of(head));
            let before = buffer.slice(line_start..head);
            (t.doc.id(), head, line_start + self.word_start(&before, before.len()))
        });
        let served = &mut self.data.served;
        if served.completion.is_some() && over(&mut served.completion_grace) {
            served.completion_slow = true;
            let waited = served.completion.as_ref().map(|(d, s, _)| (*d, *s));
            if here.map(|(d, _, start)| (d, start)) == waited && self.focus.owner == Focus::Editor {
                self.update_completion(text);
            }
        }
        let served = &mut self.data.served;
        if served.signature.is_some() && over(&mut served.signature_grace) {
            let waited = served.signature.as_ref().map(|(d, at, _)| (*d, *at));
            if here.map(|(d, head, _)| (d, head)) == waited {
                self.update_param_hint(true);
            }
        }
        let served = &mut self.data.served;
        if served.definition.is_some() && over(&mut served.definition_grace) {
            let Some((doc, at)) = served.definition.as_ref().map(|(d, at, _)| (*d, *at)) else {
                return;
            };
            if here.map(|(d, ..)| d) != Some(doc) {
                return;
            }
            // Where the built-in engine knows, it's jumped to (the server's answer dropped:
            // never a second jump); otherwise the server's is still waited for.
            self.refresh_symbols_now();
            if self.definition_at(at).is_some() {
                self.data.served.definition = None;
                self.goto_built_in_definition(text, at);
            }
        }
    }

    /// What came from the servers, used now (it needs the text system: a list shown, a
    /// jump, an import inserted).
    pub(in crate::workbench) fn use_server_answers(&mut self, text: &mut TextSystem) {
        self.after_grace(text);
        if std::mem::take(&mut self.data.served.completion_due) {
            let open = self.completion.popup.is_open();
            let waited = self.data.served.completion_cache.is_some();
            if (open || waited) && self.focus.owner == Focus::Editor {
                self.update_completion(text);
            }
        }
        if std::mem::take(&mut self.data.served.signature_due) {
            // Asked when `(` or `,` was typed: shown now.
            self.update_param_hint(true);
        }
        if let Some((doc, version, item)) = self.data.served.resolved.take() {
            self.add_resolved_edits(text, (doc, version), &item);
        }
        if let Some((doc, at, locations)) = self.data.served.definition_answer.take() {
            self.jump_to_served(text, (doc, at), locations);
        }
        self.use_navigation_answer(text);
    }

    // ─── Completion ───

    /// The start of the word being typed before `head` (letters, digits, `_` and the
    /// language's own word characters).
    fn word_start(&self, source: &str, head: usize) -> usize {
        let extra = self.intelligence_at(head).map_or_else(
            || {
                let tab = self.tabs.get(self.active);
                tab.and_then(|t| self.support.languages.get(t.syntax.language()))
                    .map_or("", |l| l.word_chars)
            },
            |i| i.word_chars(),
        );
        let head = source.floor_char_boundary(head.min(source.len()));
        source[..head]
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_alphanumeric() || *c == '_' || extra.contains(*c))
            .last()
            .map_or(head, |(i, _)| i)
    }

    // ─── Hover, signature, highlights, definition ───

    /// The places a rename at `head` changes, as the server says (on a background thread:
    /// the rename's preview waits for them there). `None`: no server answers here.
    pub(in crate::workbench) fn served_rename_places(
        &self,
        head: usize,
    ) -> Option<Reply<Result<Vec<ServedLocation>, String>>> {
        self.ask_server(head, |s, at| s.rename_places(at))
    }

    /// The usages of the symbol at `head` of the active document its server knows (its
    /// declaration included), where it answers references.
    pub(in crate::workbench) fn served_references(
        &self,
        head: usize,
    ) -> Option<Reply<Vec<ServedLocation>>> {
        self.ask_server(head, |s, at| s.references(at))
    }

    /// The languages the server answering the active document at `head` answers (its own
    /// included; just its own when no server answers there).
    pub(in crate::workbench) fn served_languages(&self, head: usize) -> Vec<String> {
        match (self.servers(), self.server_place(head)) {
            (Some(servers), Some((project, _, a))) => servers.languages_with(project, &a.language),
            (_, place) => place.map(|(_, _, a)| a.language).into_iter().collect(),
        }
    }

    /// The active document's language's engine now, and what the built-in engine keeps
    /// answering there (nothing where no server answers: it answers everything).
    pub(in crate::workbench) fn active_engine(&self) -> (Engine, Kept) {
        let none = (Engine::BuiltIn, Kept::default());
        let Some(tab) = self.tabs.get(self.active) else { return none };
        let Some(servers) = self.servers() else { return none };
        let Some(path) = tab.doc.path() else { return none };
        let Some(announced) = self.data.served.announced.get(path) else { return none };
        if self.project.is_none() {
            return none;
        }
        match servers.served(self.data.id, &announced.language) {
            Engine::BuiltIn => none,
            engine => (engine, servers.kept(self.data.id, &announced.language)),
        }
    }

    /// What the built-in engine keeps answering for the active document where its server
    /// answers (its description says: HTML's has no diagnostics, CSS's no deprecations…).
    pub(in crate::workbench) fn served_kept(&self) -> Kept {
        self.active_engine().1
    }

    /// The built-in engine's own syntax errors aren't shown where the server alone answers
    /// (it reports its own: they'd be twice) — unless it reports none (HTML's). Its analyses
    /// stay, but where a server's diagnostic marks the same place.
    pub(in crate::workbench) fn server_alone(&self) -> bool {
        let (engine, kept) = self.active_engine();
        engine == Engine::Server && !kept.diagnostics
    }
}

#[cfg(feature = "snapshot")]
impl Workbench {
    /// A language server answers the active document at its cursor (the snapshots wait
    /// for it).
    pub fn served_at_cursor(&self) -> bool {
        let head = self.tabs.get(self.active).map_or(0, |t| t.doc.selections().primary().head);
        self.served_at(head) != Engine::BuiltIn
    }

    /// How many marks the active document has (errors, warnings).
    pub fn mark_count(&self) -> usize {
        self.tabs.get(self.active).map_or(0, |t| t.diagnostics.marks.len())
    }

    /// The completion list is shown.
    pub fn completion_open(&self) -> bool {
        self.completion.popup.is_open()
    }

    /// The open project's root.
    pub fn project_root_path(&self) -> Option<PathBuf> {
        self.project.as_ref().map(|p| p.root_path().to_path_buf())
    }
}

#[cfg(test)]
#[path = "../../../tests/integration/workbench/code/servers.rs"]
pub(in crate::workbench) mod tests;
