//! Completion in the editor: its list updated as one types (the language's, a server's, a framework's items), the parameters' hint, an item accepted.

use super::*;

impl Workbench {
    /// Recomputes the suggestions for the cursor position (hides them if there are none).
    pub fn update_completion(&mut self, text: &mut TextSystem) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let head = tab.doc.selections().primary().head;
        self.completion.assist = None;
        // Nobody to suggest anything here (a log, a plain text): the list closes, the
        // document's text isn't taken (after an edit, a whole copy of it: 10 ms a key in a
        // 60 MB file, plan 107).
        if !self.completion_answerable(head) {
            self.completion.popup.close();
            return false;
        }
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let source = tab.text();
        // A module's help with the document first (a console's, from its source's schema),
        // then the project's frameworks (e.g. a template name in `render('…')`): their own
        // suggestions, or ones that join the language's. The assists' generation read
        // before asking: what they start in the background may end before the list is
        // made, and its end must still make the list again.
        let generation = self.assists_generation();
        let assisted = self.assist_completion(&source, head);
        if assisted.is_some() {
            self.completion.assist = Some(generation);
        }
        let framework = code_intelligence::template::join_suggestions(
            assisted,
            self.framework_completion(&source, head),
        );
        if let Some(own) = framework.as_ref().filter(|f| !f.merge) {
            let (items, replace) = (own.items.clone(), own.replace.clone());
            return self.show_listed(text, items, (&source, replace));
        }
        // A language server's suggestions (the file's own language): alone, or joined with
        // the built-in engine's below.
        let (served_items, late, waiting) =
            match self.ask_served(text, (&source, head), framework.as_ref()) {
                Served::Shown(shown) => return shown,
                Served::Open => return self.completion.popup.is_open(),
                Served::Joined { items, late, waiting } => (items, late, waiting),
            };
        // A language without an engine, its server silent here (no schema for this file):
        // what a framework knows of it is all there is.
        let Some(intel) = self.intelligence() else {
            return self.show_without_engine(text, (&source, head), (served_items, framework));
        };
        // The context is cheap; the document's symbols are re-extracted only if needed.
        match intel.context(&source, head).kind {
            // No code context: a comment, a string, or a language that names none (Markdown,
            // `.http`): what a server or a framework offers, and the templates (a language
            // without contexts has its templates anywhere).
            code_intelligence::ContextKind::None => {
                return self.show_without_engine(text, (&source, head), (served_items, framework));
            }
            code_intelligence::ContextKind::Vocabulary(_) => {}
            _ => self.refresh_symbols(),
        }
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let head = tab.doc.selections().primary().head;
        let path = Self::index_path(tab);
        let Ok(index) = self.data.symbols.read() else { return false };
        let (context, mut items) = self.with_project(|project| {
            code_intelligence::complete((intel.as_ref(), &index, project), (&path, &source), head)
        });
        drop(index);
        code_intelligence::template::add_to_language(&mut items, &context.replace, framework);
        if let Some(served) = served_items {
            items = match late {
                true => code_intelligence::servers::merge_completions(items, served),
                false => code_intelligence::servers::merge_completions(served, items),
            };
        }
        let shown = self.show_listed(text, items, (&source, context.replace));
        if waiting && self.completion.popup.is_open() {
            self.built_in_list_shown();
        }
        shown
    }

    /// A language server's suggestions at `head`, when the file's language uses one: shown
    /// alone (its list, the frameworks' joined: nothing else knows the place), the list open
    /// kept while it's waited for (within its grace), or what joins the built-in engine's —
    /// its items, whether they came after the engine's were shown, whether it's still waited
    /// for (the engine's shown meanwhile).
    fn ask_served(
        &mut self,
        text: &mut TextSystem,
        (source, head): (&str, usize),
        framework: Option<&code_intelligence::FrameworkCompletion>,
    ) -> Served {
        let served = self.served_at(head);
        let mut items_kept = None;
        // The server's list came after the built-in engine's was shown for the word: it
        // joins it after (nothing moves under the cursor, the selection stays).
        let mut late = false;
        // The server's list is waited for: the built-in engine's is shown meanwhile.
        let mut waiting = false;
        if served.uses_server() {
            use super::code::servers::Suggested;
            match self.served_completion(source, head) {
                // Nothing from it (a class from the project's CSS in HTML's `class="…"`): the
                // built-in engine's, as for a hover or a declaration.
                Some(Suggested::Items { items, replace, late: false })
                    if served == code_intelligence::servers::Engine::Server
                        && !items.is_empty() =>
                {
                    // What no server knows joins its list: the project's names from other
                    // languages (a stylesheet's classes in a script's `classList.add('…')`)
                    // through the built-in engine, the frameworks' (React's hooks, htmx's
                    // attributes) — or all the built-in engine's suggestions, where its
                    // language keeps them (PHP's: the union).
                    if self.served_kept().completion || self.built_in_joins_server(source, head) {
                        items_kept = Some(items);
                    } else {
                        let items = Self::with_framework_items(items, framework);
                        return Served::Shown(self.show_listed(text, items, (source, replace)));
                    }
                }
                Some(Suggested::Items { items, late: came_late, .. }) => {
                    items_kept = Some(items);
                    late = came_late;
                }
                // Asked: the list comes with the answer (the one shown stays meanwhile) —
                // within its grace; past it, the built-in engine's.
                Some(Suggested::Waiting { overdue: false })
                    if served == code_intelligence::servers::Engine::Server =>
                {
                    return Served::Open;
                }
                Some(Suggested::Waiting { .. }) => waiting = true,
                None => {}
            }
        }
        Served::Joined { items: items_kept, late, waiting }
    }

    /// What's shown where the built-in engine has nothing (no intelligence for the language,
    /// or no code context there): the server's suggestions alone (the frameworks' joined),
    /// else what a framework knows, else nothing.
    fn show_without_engine(
        &mut self,
        text: &mut TextSystem,
        (source, head): (&str, usize),
        (served, framework): (
            Option<Vec<code_intelligence::CompletionItem>>,
            Option<code_intelligence::FrameworkCompletion>,
        ),
    ) -> bool {
        if let Some(served) = served.filter(|s| !s.is_empty()) {
            let replace =
                served.iter().find_map(|i| i.replace.clone()).map_or(head..head, |r| r.start..head);
            let items = Self::with_framework_items(served, framework.as_ref());
            return self.show_listed(text, items, (source, replace));
        }
        match framework {
            Some(f) => self.show_listed(text, f.items, (source, f.replace)),
            None => self.show_listed(text, Vec::new(), (source, head..head)),
        }
    }

    /// Whether the built-in engine's suggestions at `head` join a server's: there, they are
    /// the project's names of other languages (a CSS class, id or variable), which no
    /// server of this language knows.
    pub(super) fn built_in_joins_server(&self, source: &str, head: usize) -> bool {
        self.intelligence().is_some_and(|intel| {
            matches!(intel.context(source, head).kind, code_intelligence::ContextKind::Symbols(_))
        })
    }

    /// A server's suggestions with the frameworks' that join a list (`merge`), after them,
    /// each replacing its own range.
    pub(super) fn with_framework_items(
        served: Vec<code_intelligence::CompletionItem>,
        framework: Option<&code_intelligence::FrameworkCompletion>,
    ) -> Vec<code_intelligence::CompletionItem> {
        let Some(f) = framework.filter(|f| f.merge) else { return served };
        let own = f
            .items
            .iter()
            .cloned()
            .map(|item| code_intelligence::CompletionItem {
                replace: item.replace.clone().or_else(|| Some(f.replace.clone())),
                ..item
            })
            .collect();
        code_intelligence::servers::merge_completions(served, own)
    }

    /// Shows `items` with what the modules' sources add where the cursor is (a language's
    /// templates starting with what's typed), each replacing what was typed of it.
    fn show_listed(
        &mut self,
        text: &mut TextSystem,
        items: Vec<code_intelligence::CompletionItem>,
        (source, replace): (&str, std::ops::Range<usize>),
    ) -> bool {
        let added = self.source_items();
        let items = code_intelligence::servers::merge_completions(items, added);
        self.show_completion(text, items, (source, replace))
    }

    /// The modules' suggestions where the cursor is (from their memory: nothing read).
    fn source_items(&self) -> Vec<code_intelligence::CompletionItem> {
        if self.support.completion_sources.is_empty() {
            return Vec::new();
        }
        let Some(place) = self.cursor_place() else { return Vec::new() };
        let at = self.expand_at(&place);
        let head = place.head;
        self.support
            .completion_sources
            .iter()
            .flat_map(|source| source.items(&at))
            .map(|s| code_intelligence::CompletionItem {
                replace: Some(head.saturating_sub(s.replace)..head),
                ..s.item
            })
            .collect()
    }

    /// `items` listed at the cursor, replacing `replace` when one is chosen (what's typed isn't
    /// their filter: a text to surround).
    pub(in crate::workbench) fn list_at_cursor(
        &mut self,
        text: &mut TextSystem,
        items: Vec<code_intelligence::CompletionItem>,
        replace: std::ops::Range<usize>,
    ) -> bool {
        let caret = self.caret_rect(text).unwrap_or_default();
        let viewport = Rect::new((0.0, 0.0), (self.size.width as f32, self.size.height as f32));
        self.completion.popup.set_extension(&self.completed_extension());
        self.completion.popup.show((items, String::new()), (caret, viewport, self.scale));
        self.completion.replace = self.completion.popup.is_open().then_some(replace);
        self.completion.popup.is_open()
    }

    /// The extension of the file completed in (its language's name for a text not saved):
    /// what colors a template's preview.
    fn completed_extension(&self) -> String {
        let Some(tab) = self.tabs.get(self.active) else { return String::new() };
        match tab.doc.path().and_then(|p| p.extension()) {
            Some(extension) => extension.to_string_lossy().into_owned(),
            None => tab.syntax.language().as_str().to_owned(),
        }
    }

    pub(in crate::workbench) fn show_completion(
        &mut self,
        text: &mut TextSystem,
        items: Vec<code_intelligence::CompletionItem>,
        (source, replace): (&str, std::ops::Range<usize>),
    ) -> bool {
        let prefix = source.get(replace.clone()).unwrap_or_default().to_owned();
        let caret = self.caret_rect(text).unwrap_or_default();
        let viewport = Rect::new((0.0, 0.0), (self.size.width as f32, self.size.height as f32));
        self.completion.popup.set_extension(&self.completed_extension());
        self.completion.popup.show((items, prefix), (caret, viewport, self.scale));
        self.completion.replace = self.completion.popup.is_open().then_some(replace);
        true
    }

    /// Parameter help: on `trigger` (`(` / `,` typed, a suggestion with parentheses
    /// accepted) the enclosing call's signature is looked up; while it's shown, the argument
    /// being typed follows the cursor, and leaving the call hides it. Cheap when hidden.
    pub(in crate::workbench) fn update_param_hint(&mut self, trigger: bool) -> bool {
        if !trigger && !self.cards.param_hint.is_open() {
            return false;
        }
        let Some(tab) = self.tabs.get(self.active).filter(|t| t.editor_visible()) else {
            return self.cards.param_hint.hide();
        };
        let selection = tab.doc.selections().primary();
        if tab.doc.selections().len() != 1 || !selection.is_empty() {
            return self.cards.param_hint.hide();
        }
        let head = selection.head;
        let buffer = tab.doc.buffer();
        // Only the text just before the cursor is scanned for the call.
        let start = buffer.line_start(buffer.line_of(head.saturating_sub(4096)));
        let before = buffer.slice(start..head);
        let name_chars = self.intelligence().map_or("", |i| i.word_chars());
        let dashes = self.dash_comments();
        let Some(call) =
            code_intelligence::enclosing_call_in(&before, before.len(), (name_chars, dashes))
        else {
            return self.cards.param_hint.hide();
        };
        let open = start + call.open;
        if self.cards.param_hint.open_at() == Some(open)
            && let Some(card) = self.cards.param_hint.card()
        {
            let active =
                code_intelligence::active_parameter(&card.code, &card.params, call.argument);
            return self.cards.param_hint.set_active(active);
        }
        if !trigger {
            return self.cards.param_hint.hide();
        }
        // A language server's signature (asked: shown with its answer; nothing to say: the
        // built-in engine's).
        let served = match self.served_at(head).uses_server() {
            true => self.served_signature(head),
            false => None,
        };
        let card = match served {
            Some(None) => return false,
            Some(Some(Some(help))) => Some(ui_workbench::ParamHintCard {
                code: help.code,
                params: help.params,
                active: help.active,
            }),
            Some(Some(None)) | None => self.param_hint_card(head),
        };
        match card {
            Some(card) => {
                self.cards.param_hint.show(open, card);
                true
            }
            None => self.cards.param_hint.hide(),
        }
    }

    /// The active file's language has `--` line comments (SQL): a call's search skips them.
    pub(super) fn dash_comments(&self) -> bool {
        self.intelligence()
            .and_then(|i| i.code_style())
            .is_some_and(|style| style.comments.contains(&"--"))
    }

    pub(super) fn param_hint_card(&self, head: usize) -> Option<ui_workbench::ParamHintCard> {
        let tab = self.tabs.get(self.active)?;
        let source = tab.text();
        let name_chars = self.intelligence().map_or("", |i| i.word_chars());
        let call =
            code_intelligence::enclosing_call_in(&source, head, (name_chars, self.dash_comments()));
        // A module's, for the documents it knows (a console's function, from its source).
        if let Some(call) = &call
            && let Some(code) = self.assist_signature(&source, call.name.end)
            && let Some(params) = code_intelligence::parameters(&code)
        {
            let active = code_intelligence::active_parameter(&code, &params, call.argument);
            return Some(ui_workbench::ParamHintCard { code, params, active });
        }
        // A framework's function (e.g. React's `useState`).
        if let Some(call) = &call
            && let Some(info) = self.framework_hover(&source, call.name.end - 1)
            && let Some(params) = code_intelligence::parameters(&info.code)
        {
            let active = code_intelligence::active_parameter(&info.code, &params, call.argument);
            return Some(ui_workbench::ParamHintCard { code: info.code, params, active });
        }
        let intel = self.intelligence_at(head)?;
        let path = Self::index_path(tab);
        // A function the language itself provides (SQL's, by the file's dialect).
        if let Some(call) = &call
            && let Some(code) = intel.call_signature(&path, &source[call.name.clone()])
            && let Some(params) = code_intelligence::parameters(&code)
        {
            let active = code_intelligence::active_parameter(&code, &params, call.argument);
            return Some(ui_workbench::ParamHintCard { code, params, active });
        }
        // The index may be busy (being written): no help rather than waiting.
        let index = self.data.symbols.try_read().ok()?;
        let help = self.with_project(|project| {
            code_intelligence::signature_help(
                (intel.as_ref(), &index, project),
                (&path, &source),
                head,
            )
        })?;
        Some(ui_workbench::ParamHintCard {
            code: help.code,
            params: help.params,
            active: help.active,
        })
    }

    /// The word typed is already the suggestion chosen, whole (`foreach` typed, the keyword
    /// `foreach` chosen, given as a word, a word and a space or a snippet of its own): a
    /// template of that name is what Tab means then. A suggestion bringing an import or
    /// other edits isn't passed over.
    pub(in crate::workbench) fn completion_is_typed(&self) -> bool {
        let (Some(item), Some(range)) =
            (self.completion.popup.selected(), &self.completion.replace)
        else {
            return false;
        };
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let range = match &item.replace {
            Some(own) if own.start <= range.end => own.start..range.end,
            _ => range.clone(),
        };
        let buffer = tab.doc.buffer();
        if item.import.is_some() || !item.edits.is_empty() || range.end > buffer.len() {
            return false;
        }
        let typed = buffer.slice(range);
        !typed.is_empty() && (*typed == *item.label || *typed == *item.insert.trim_end())
    }

    /// Inserts the selected suggestion in place of the prefix.
    pub(in crate::workbench) fn accept_completion(&mut self, text: &mut TextSystem) -> bool {
        let (Some(item), Some(range)) =
            (self.completion.popup.selected().cloned(), self.completion.replace.take())
        else {
            self.completion.popup.close();
            return false;
        };
        self.completion.popup.close();
        let intel = self.intelligence();
        // A server's suggestion replaces its own range (from where it says, to the cursor).
        let range = match &item.replace {
            Some(own) if own.start <= range.end => own.start..range.end,
            _ => range,
        };
        let start = range.start;
        // A choice's option at a place written several times goes into every copy.
        let copies = self.choice_copies(&range);
        let changed = self.edit(text, |doc| {
            let head = doc.selections().primary().head;
            match copies {
                Some(copies) => doc.set_selections(copies),
                None => {
                    commands::click(doc, (range.start, false, false));
                    commands::click(doc, (head.max(range.start), true, false));
                }
            }
            commands::insert_text(doc, &item.insert);
            for _ in 0..item.cursor_back {
                commands::move_cursors(doc, Motion::Left, false);
            }
            // The import of the chosen type (e.g. `use App\Models\User;`), above; the cursor
            // stays in place (selections move along with the text).
            if let (Some(fqn), Some(intel)) = (&item.import, &intel)
                && let Some((at, statement)) = intel.import_edit(&doc.buffer().text(), fqn)
            {
                let edit = document::Edit::new(at..at, statement);
                doc.apply(
                    document::Transaction::new(vec![edit]),
                    None,
                    document::EditKind::Command,
                );
            }
            // What a server's suggestion adds before it (an import).
            let before: Vec<document::Edit> = item
                .edits
                .iter()
                .filter(|(r, _)| r.end <= start)
                .map(|(r, t)| document::Edit::new(r.clone(), t.clone()))
                .collect();
            if !before.is_empty() {
                doc.apply(document::Transaction::new(before), None, document::EditKind::Command);
            }
        });
        // A snippet's places: Tab goes through them (the imports above moved its start: it's
        // found back from the cursor, as far into it as `cursor_back` left it).
        if changed
            && !item.places.places.is_empty()
            && let Some(tab) = self.tabs.get(self.active)
        {
            let into = item.insert.chars().count().saturating_sub(item.cursor_back);
            let cursor = item.insert.char_indices().nth(into).map_or(item.insert.len(), |(i, _)| i);
            let start = tab.doc.selections().primary().head.saturating_sub(cursor);
            self.begin_tab_stops(text, (&item.places, (start, item.insert.len())));
        }
        if changed && (item.resolve.is_some() || item.replace.is_some()) {
            self.after_served_accept(&item, start);
        }
        // A function with parentheses: its parameters right away.
        if changed && item.cursor_back > 0 {
            self.update_param_hint(true);
        }
        changed
    }

    #[cfg(feature = "snapshot")]
    /// The cursor at the end of line `line` (1-based; the last one by default), for
    /// snapshots.
    pub fn place_cursor_at_line_end(&mut self, text: &mut TextSystem, line: Option<usize>) {
        self.edit(text, |doc| {
            let buffer = doc.buffer();
            let last = buffer.line_count().saturating_sub(1);
            let line = line.map_or(last, |l| l.saturating_sub(1).min(last));
            let end = buffer.line_end(line);
            commands::click(doc, (end, false, false));
        });
    }

    /// Whether anything could suggest at `head` in the active document: its language's
    /// engine, a language server, a module's assist for it, a framework of the project (in
    /// a file of some language: in plain text, a log, none suggests anything). Only what's
    /// already in memory is read.
    pub(in crate::workbench) fn completion_answerable(&self, head: usize) -> bool {
        let assisted = || {
            let Some(tab) = self.tabs.get(self.active) else { return false };
            let own = tab.syntax.language().clone();
            self.language_at(head).is_some_and(|language| {
                self.support.assists.iter().any(|a| a.asked_for(language.as_str(), own.as_str()))
            })
        };
        let framed = || {
            self.language_at(head).is_some_and(|l| l != LanguageId::PLAIN_TEXT)
                && !self.data.frameworks.active().is_empty()
        };
        self.intelligence().is_some()
            || framed()
            || self.served_at(head).uses_server()
            || assisted()
    }

    #[cfg(feature = "snapshot")]
    /// Selects the first occurrence of `needle` (diagnostics / snapshots).
    pub fn select_first(&mut self, text: &mut TextSystem, needle: &str) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let Some(start) = tab.doc.buffer().find(needle, 0) else { return false };
        let end = start + needle.len();
        self.edit(text, |doc| {
            commands::click(doc, (start, false, false));
            commands::click(doc, (end, true, false));
        })
    }
}

/// What a language server's suggestions came to.
enum Served {
    /// Shown alone (whether the list is open).
    Shown(bool),
    /// Waited for within its grace: the list open stays.
    Open,
    /// Joining the built-in engine's: its items (none, or not asked), whether they came after
    /// the engine's were shown, whether it's still waited for.
    Joined { items: Option<Vec<code_intelligence::CompletionItem>>, late: bool, waiting: bool },
}
