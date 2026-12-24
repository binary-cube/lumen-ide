//! What the text shows besides itself: the highlights of the symbol under the cursor, the marks (problems, changes, search hits), a problem's preview, the editor's popups.

use super::*;

impl Workbench {
    /// Syntax colors: computed for the visible area plus one more screen height up and
    /// down, reused until the text, the parse or the theme changes, or until the visible
    /// area leaves the computed one.
    pub(super) fn sync_highlight(&mut self) {
        let tab = &mut self.tabs[self.active];
        self.highlighting.colors.clear();
        let Some(snapshot) = tab.syntax.snapshot() else { return };
        let visible = tab.view.visible_bytes(&tab.doc, &tab.folds);
        // Rows too long to highlight whole (a minified file): only their drawn parts.
        let windows = tab.view.long_line_windows(&tab.doc, &tab.folds);
        let (version, parses, theme) =
            (tab.doc.version(), tab.syntax.parses(), self.theming.generation);
        let valid = |k: &HighlightKey| {
            (k.version, k.parses, k.theme) == (version, parses, theme)
                && match &windows {
                    Some(windows) => k.windows.as_ref() == Some(windows),
                    None => {
                        k.windows.is_none()
                            && k.range.start <= visible.start
                            && visible.end <= k.range.end
                    }
                }
        };
        if tab.highlight.get_if(valid).is_none() {
            let len = tab.doc.buffer().len();
            let text_snapshot = tab.doc.buffer().snapshot();
            let range = match &windows {
                Some(windows) => {
                    self.highlighting.highlighter.highlight_ranges(
                        (snapshot, &text_snapshot),
                        windows,
                        &mut self.highlighting.spans,
                    );
                    visible.clone()
                }
                None => {
                    let margin = visible.end - visible.start;
                    let range =
                        visible.start.saturating_sub(margin)..(visible.end + margin).min(len);
                    self.highlighting.highlighter.highlight(
                        (snapshot, &text_snapshot),
                        range.clone(),
                        &mut self.highlighting.spans,
                    );
                    range
                }
            };
            let mut spans = Vec::with_capacity(self.highlighting.spans.len());
            for span in &self.highlighting.spans {
                let color =
                    *self.highlighting.scope_colors.entry(span.scope).or_insert_with(|| {
                        scope_color(&self.support, self.theming.resolved.as_ref(), span.scope)
                    });
                if let Some(style) = color {
                    spans.push(style.span(span.range.clone()));
                }
            }
            tab.highlight.set(HighlightKey { version, parses, theme, range, windows }, spans);
        }
        // Only what touches the visible area, in the same order (the order decides which color
        // wins on overlap).
        self.highlighting.colors.extend(
            tab.highlight
                .value()
                .into_iter()
                .flatten()
                .filter(|s| s.range.start < visible.end && s.range.end > visible.start)
                .cloned(),
        );
    }

    /// What the active tab's marks are made from: its parse, its issues and the files', the
    /// project's diagnostics, and the choices (the grammar's doubts asked, a server alone, the
    /// deprecated kept, a server used). The marks are made again only when it changes.
    fn marks_key(&self, choices: MarksChoices) -> (u64, u64, u64) {
        let MarksChoices { hints, alone, deprecated, served } = choices;
        let tab = &self.tabs[self.active];
        (
            tab.syntax.parses(),
            tab.diagnostics.issues_generation + (self.data.generations.files() << 32),
            self.data.diagnostics.generation() * 16
                + u64::from(hints)
                + 2 * u64::from(alone)
                + 4 * u64::from(deprecated)
                + 8 * u64::from(served),
        )
    }

    /// Syntax errors, recomputed only on a new snapshot.
    /// Plus the features newer than the chosen language level ("requires PHP 8.0") and
    /// the requirements the project's manifest misses (looked up only then).
    pub(super) fn sync_marks(&mut self) {
        let tab = &self.tabs[self.active];
        // Its bar asks for the grammar's doubts too (a console's setting).
        let hints = tab.toolbar.as_ref().is_some_and(|t| t.bar.grammar_hints());
        // Where its language's server alone answers, it reports the syntax errors itself:
        // the built-in engine's aren't shown twice (unless it reports none: HTML's). The
        // built-in engine's analyses (deprecated, unused, newer than the level, missing from
        // the manifest) stay, except where a server's diagnostic marks the same place.
        let (engine, kept) = self.active_engine();
        let alone = self.server_alone();
        let served = engine.uses_server();
        let choices = MarksChoices { hints, alone, deprecated: kept.deprecated, served };
        let errors_key = self.marks_key(choices);
        if tab.syntax.snapshot().is_none() || tab.diagnostics.errors_version == Some(errors_key) {
            return;
        }
        let missing = self.missing_requirements();
        let (checked, by_server) = self.project_marks(served);
        let own = |range: &std::ops::Range<usize>| !by_server.meets(range);
        let tab = &mut self.tabs[self.active];
        let Some(snapshot) = tab.syntax.snapshot() else { return };
        tab.diagnostics.errors = if alone { Vec::new() } else { snapshot.errors() };
        let quiet = if hints { snapshot.quiet_errors() } else { Vec::new() };
        let mark = |range: &std::ops::Range<usize>, (message, code), warning| Mark {
            range: range.clone(),
            message,
            code,
            warning,
            weak: false,
            struck: false,
        };
        let marks: Vec<Mark> = tab
            .diagnostics
            .errors
            .iter()
            .filter(|e| own(&e.range))
            .map(|e| mark(&e.range, error_message(&tab.doc, e), false))
            .chain(
                tab.diagnostics
                    .level_issues
                    .iter()
                    .filter(|i| own(&i.range))
                    .map(|i| mark(&i.range, level_message(i), i.is_warning())),
            )
            .chain(
                tab.diagnostics
                    .deprecated
                    .iter()
                    .filter(|d| kept.deprecated || own(&d.range))
                    .map(|d| Mark { struck: true, ..mark(&d.range, deprecated_message(d), true) }),
            )
            .chain(missing.iter().filter(|(r, _)| own(&r.range)).map(|(r, manifest)| {
                let message = tr!("requirement.missing", manifest = *manifest);
                mark(&r.range, (message, Some(r.name.clone())), true)
            }))
            .chain(
                tab.diagnostics
                    .problems
                    .iter()
                    .filter(|p| own(&p.range))
                    .map(|p| mark(&p.range, problem_message(p), true)),
            )
            .chain(
                tab.diagnostics
                    .unused
                    .iter()
                    .filter(|u| own(&u.range))
                    .map(|u| Mark { weak: true, ..mark(&u.range, unused_message(u), true) }),
            )
            .chain(checked)
            .chain(quiet.iter().map(|e| {
                let (message, code) = error_message(&tab.doc, e);
                let message = format!("{} · {message}", i18n::t("error.doubt"));
                Mark { weak: true, ..mark(&e.range, (message, code), true) }
            }))
            .collect();
        tab.diagnostics.set_marks(marks, errors_key);
        tab.marks_generation += 1;
    }

    /// The active tab's marks the project's modules found (its checkers'), and where the
    /// servers' own diagnostics are (`served`: the built-in engine's there aren't shown).
    fn project_marks(&self, served: bool) -> (Vec<Mark>, code::diagnostics::Covered) {
        let root = self.project.as_ref().map(|p| p.root_path().to_path_buf());
        let tab = &self.tabs[self.active];
        let relative =
            tab.doc.path().zip(root.as_deref()).and_then(|(p, r)| p.strip_prefix(r).ok());
        let language = tab.syntax.language().clone();
        let intelligence = self.support.intelligence.iter().find(|i| i.language() == language);
        let word_chars = intelligence.map_or("", |i| i.word_chars());
        let checked: Vec<Mark> = relative
            .map(|file| {
                self.data
                    .diagnostics
                    .of(file)
                    .filter_map(|p| code::diagnostics::mark_of(p, tab.doc.buffer(), word_chars))
                    .collect()
            })
            .unwrap_or_default();
        let by_server = match relative.filter(|_| served) {
            Some(file) => code::diagnostics::Covered::new(
                self.data
                    .diagnostics
                    .of_sources(file, code_intelligence::servers::is_server_source)
                    .filter_map(|p| code::diagnostics::mark_of(p, tab.doc.buffer(), word_chars))
                    .map(|m| m.range),
            ),
            None => code::diagnostics::Covered::default(),
        };
        (checked, by_server)
    }

    /// The preview of an error's area (mouse on its marker on the scroll strip).
    pub(super) fn paint_error_preview(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let tab = &mut self.tabs[self.active];
        let Some(offset) = tab.view.hovered_error() else { return };
        let Some(i) = tab.diagnostics.marks.iter().position(|m| m.range.start == offset) else {
            return;
        };
        let error = tab.diagnostics.marks[i].range.clone();
        let buffer = tab.doc.buffer();
        let line = buffer.line_of(error.start.min(buffer.len()));
        let from = buffer.line_start(line.saturating_sub(2));
        let to = buffer.line_end((line + 2).min(buffer.line_count().saturating_sub(1)));
        let mut colors = Vec::new();
        if let Some(snapshot) = tab.syntax.snapshot() {
            let text_snapshot = tab.doc.buffer().snapshot();
            self.highlighting.highlighter.highlight(
                (snapshot, &text_snapshot),
                from..to,
                &mut self.highlighting.spans,
            );
            for span in &self.highlighting.spans {
                let color =
                    *self.highlighting.scope_colors.entry(span.scope).or_insert_with(|| {
                        scope_color(&self.support, self.theming.resolved.as_ref(), span.scope)
                    });
                if let Some(style) = color {
                    colors.push(style.span(span.range.clone()));
                }
            }
        }
        let (message, code) = tab
            .diagnostics
            .marks
            .get(i)
            .map(|m| (m.message.clone(), m.code.clone()))
            .unwrap_or_default();
        let title = tr!("error.line", line = line + 1);
        let spec = ui_workbench::ErrorPreviewSpec {
            error,
            message: &message,
            code: code.as_deref(),
            line_label: &title,
            colors: &colors,
        };
        let painter = Painter { text, scene, palette: &self.palette, icons: &self.look.icons };
        tab.view.paint_error_preview(&tab.doc, spec, painter);
    }

    /// Over the focused group's visible editor: the tooltip of the error under the mouse,
    /// the parameter hint, the code hover and the link's badge.
    pub(super) fn paint_editor_popups(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let palette = &self.palette;
        let tab = &mut self.tabs[self.active];
        // The tooltip of the error under the mouse (on its underline).
        if let Some((i, at)) = self.tips.error
            && let Some(mark) = tab.diagnostics.marks.get(i)
        {
            let tip = ui_workbench::ErrorTip {
                message: &mark.message,
                code: mark.code.as_deref(),
                warning: mark.warning,
                weak: mark.weak,
            };
            let ds = ui_workbench::ds::Ctx::new(palette, self.scale);
            let mut pen =
                ui_workbench::ds::ScenePen { scene, text, icons: &self.look.icons, ds: &ds };
            tab.view.paint_error_tooltip(&mut pen, at, tip);
        }
        if self.cards.param_hint.is_open() {
            let caret = tab.view.caret_rect((&tab.doc, &tab.folds), (text, palette));
            let bounds = tab.view.bounds();
            self.cards.param_hint.paint((caret, bounds, self.scale), (text, scene, palette));
        }
        let ds = ui_workbench::ds::Ctx::new(palette, self.scale);
        let mut pen = ui_workbench::ds::ScenePen { scene, text, icons: &self.look.icons, ds: &ds };
        self.tips.code.paint(&mut pen, tab.view.bounds());
        if let Some(label) = self
            .links
            .shown
            .as_ref()
            .filter(|l| l.tab == self.active)
            .filter(|_| !self.tips.code.is_shown())
            .and_then(|l| l.label.as_deref())
        {
            let key =
                i18n::t(if cfg!(target_os = "macos") { "link.click" } else { "link.click_other" });
            tab.view.paint_link_badge((&key, label), (text, scene, palette));
        }
    }
}

/// What the active tab's marks depend on beyond its parse and the diagnostics.
#[derive(Clone, Copy)]
struct MarksChoices {
    /// Its bar asks for the grammar's doubts too (a console's setting).
    hints: bool,
    /// Its language's server alone answers (it reports the syntax errors itself).
    alone: bool,
    /// The built-in engine's deprecated marks kept beside a server's.
    deprecated: bool,
    /// A server is used for the file.
    served: bool,
}
