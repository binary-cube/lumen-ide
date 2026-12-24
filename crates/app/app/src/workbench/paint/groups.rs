//! An editor group drawn: its header (the tabs), its text or its view with the find bar, the empty state and its files when nothing is open.

use super::*;

impl Workbench {
    /// Paints the current editor group (the tabs, the breadcrumb, the editor or the viewer).
    /// `focused`: the group being typed in (the cursor and the find bar are active).
    pub(in crate::workbench) fn paint_group(
        &mut self,
        text: &mut TextSystem,
        scene: &mut Scene,
        focused: bool,
    ) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.seen = kernel::time::now();
        }
        if self.tabs.is_empty() {
            return;
        }
        self.paint_group_header(text, scene);
        self.paint_phases.mark("editor.tabs");

        // A modal / an overlay's field has the keyboard: no caret blinks behind it.
        let editor_focused =
            focused && self.focus.owner == Focus::Editor && !self.keyboard_in_overlay();
        let (editor_visible, bulb) = self.sync_group(focused);
        // What the modules mark beside its lines (the changed lines, the blame).
        let decorated = self.decorations_of(self.tabs[self.active].doc.id());
        self.paint_phases.mark("editor.decorated");
        let pointer = self.pointer_offset();
        // A large file being read or saved: said over its text until it's done.
        let busy = self.tab_busy(self.active).map(i18n::t);
        let palette = &self.palette;
        let tab = &mut self.tabs[self.active];
        tab.sync_tab_stops();
        // What the modules hide (a `.env` file's secrets), but under the pointer or a caret.
        tab.sync_concealed(&self.support, pointer);
        self.paint_phases.mark("editor.concealed");
        // The colors on the visible lines (recomputed only on new text / scrolling).
        let visible = tab.view.visible_bytes(&tab.doc, &tab.folds);
        let key = (tab.doc.id(), tab.doc.version(), visible.clone());
        let support = &self.support;
        let swatches =
            self.memos.swatches.get_or_update(key, || find_swatches(support, tab, &visible));
        self.paint_phases.mark("editor.swatches");
        // Different fields of the tab: the matches are borrowed without copying.
        let current = tab.find.current_index();
        let matches: &[std::ops::Range<usize>] =
            if tab.find_open { tab.find.matches(&tab.doc) } else { &[] };
        let current = current.and_then(|i| matches.get(i));
        // A module's bar's marks (a console's statements) and the lines it highlights.
        let highlight = tab.toolbar.as_ref().and_then(|t| t.highlight_lines(&tab.doc));
        let current_statement = tab.toolbar.as_ref().and_then(|t| t.current_lines(&tab.doc));
        let focus = tab.toolbar.as_ref().and_then(|t| t.focus_of(&tab.doc, palette));
        let statements: &[ui_workbench::StatementLines] = match tab.toolbar.as_mut() {
            Some(toolbar) => toolbar.statement_lines(&tab.doc),
            None => &[],
        };
        let link = self
            .links
            .shown
            .as_ref()
            .filter(|l| focused && l.tab == self.active && l.label.is_some())
            .map(|l| &l.range);
        let decorations = Decorations {
            occurrences: &tab.occurrences,
            places: tab.tab_stops.as_ref().map_or(&[], |s| s.others.as_slice()),
            link,
            errors: &tab.diagnostics.error_ranges,
            deprecated: &tab.diagnostics.struck_ranges,
            warnings: &tab.diagnostics.warning_ranges,
            unused: &tab.diagnostics.unused_ranges,
            colors: &self.highlighting.colors,
            matches,
            current_match: current,
            folds: &tab.folds,
            swatches: &swatches.lines,
            vcs: decorated.as_ref().map_or(&[], |d| d.marks.as_slice()),
            marks_generation: tab.marks_generation,
            annotations: decorated
                .as_ref()
                .and_then(|d| d.annotations.as_deref())
                .map_or(&[], Vec::as_slice),
            statements,
            highlight,
            current: current_statement,
            focus,
            bulb,
            lenses: &tab.insight.lines,
            concealed: &tab.concealed.hidden,
        };
        tab.view.set_scrollbar_style(ScrollbarStyle::from_palette(palette));
        if editor_visible {
            // Split with the view having the keys: the text's caret rests.
            let caret = editor_focused && tab.viewer.as_ref().is_none_or(|v| !v.has_keys());
            let ds = ui_workbench::ds::Ctx::new(palette, self.scale);
            let mut pen =
                ui_workbench::ds::ScenePen { scene, text, icons: &self.look.icons, ds: &ds };
            tab.view.paint((&tab.doc, decorations, caret), &mut pen);
            if let Some(busy) = &busy {
                let pill =
                    ui_workbench::ds::InfoPill::new(busy).tone(ui_workbench::ds::PillTone::Plain);
                let area = tab.view.bounds();
                ui_workbench::ds::info_pill(&mut pen.layer(Some(area)), area, &pill);
            }
            self.paint_phases.mark("editor.text");
            self.paint_error_preview(text, scene);
            if focused {
                self.paint_editor_popups(text, scene);
            }
        }
        // A tab's view has the keyboard only while its group is the current one and the
        // editor has it (a window over the editor still leaves it its keys' target).
        let view_focused = focused && self.focus.owner == Focus::Editor;
        self.paint_viewer_and_find(text, scene, (editor_focused, view_focused));
        self.paint_phases.mark("editor.viewer");
        self.saw_preview_scroll();
        self.paint_toolbar(text, scene);
        self.paint_phases.mark("editor.toolbar");
    }

    /// What the group's text shows brought up to date before it's drawn: its bounds (the
    /// find bar may open or close between two layouts), the split's halves scrolled together,
    /// the occurrences, a language server's highlights and its bulb (`focused`), the insight,
    /// the find's highlight (a large document's search on a worker), the marks, the bar's
    /// editor. Whether the text is shown, and the bulb.
    fn sync_group(&mut self, focused: bool) -> (bool, Option<ui_workbench::Bulb>) {
        let tab = &mut self.tabs[self.active];
        // The find bar may open / close between two layouts.
        tab.sync_bounds(self.editor_frame.area, self.scale);
        // Split: the halves scrolled together (before either is painted).
        self.sync_preview_scroll();
        self.paint_phases.mark("editor.bounds");
        let words = self.word_sink();
        let tab = &mut self.tabs[self.active];
        let editor_visible = tab.editor_visible();
        tab.sync_occurrences(&self.support, &words);
        self.paint_phases.mark("editor.occurrences");
        // A language server's occurrences of the symbol at the cursor (nothing selected).
        if focused {
            self.sync_served_highlights();
            self.sync_bulb();
        }
        let bulb = if focused { self.bulb() } else { None };
        self.paint_phases.mark("editor.served");
        self.sync_insight();
        self.paint_phases.mark("editor.insight");
        self.sync_highlight();
        // A large document's new query: its whole search on a worker, not here.
        self.start_find_search();
        self.paint_phases.mark("editor.highlight");
        self.sync_marks();
        self.paint_phases.mark("editor.marks");
        self.sync_toolbar_editor();
        self.paint_phases.mark("editor.toolbar_sync");
        (editor_visible, bulb)
    }

    /// The group's tab bar and its breadcrumb.
    pub(super) fn paint_group_header(&mut self, text: &mut TextSystem, scene: &mut Scene) {
        let palette = &self.palette;
        let titles: Vec<String> = self.tabs.iter().map(Tab::title).collect();
        // A bar's mark after the title (a console's open transaction).
        let badges: Vec<Option<(String, Rgba)>> = self
            .tabs
            .iter()
            .map(|t| t.toolbar.as_ref().and_then(|b| b.bar.tab_badge(palette)))
            .collect();
        let names: Vec<String> = self.tabs.iter().map(Tab::icon_name).collect();
        let (support, icons, theme) = (&self.support, &self.look.icons, self.theming.generation);
        let file_icons = &mut self.look.file_icons;
        let root = self.project.as_ref().map(|p| p.root_path());
        // Tabs drawing the eye: those faded out, or of tabs gone, let go first.
        let now = kernel::time::now();
        let (open, groups) = (&self.tabs, &self.editors.groups);
        self.tab_strip.tints.purge(now, |id| {
            open.iter().any(|t| t.id == id)
                || groups.iter().any(|g| g.tabs.iter().any(|t| t.id == id))
        });
        let tints = &self.tab_strip.tints;
        let tabs: Vec<TabTitle<'_>> = self
            .tabs
            .iter()
            .zip(titles.iter().zip(&names).zip(&badges))
            .map(|(t, ((title, name), badge))| TabTitle {
                title,
                dirty: t.is_dirty(),
                pinned: t.pinned,
                provisional: t.keeping == tab::keeping::Keeping::Provisional && !t.is_dirty(),
                icon: Some(tab_icon(
                    file_icons.get(support, (icons, palette, theme), name),
                    t,
                    (icons, palette),
                )),
                accent: t
                    .viewer
                    .as_ref()
                    .and_then(|v| v.viewer.accent(palette))
                    .or_else(|| t.toolbar.as_ref().and_then(|b| b.bar.accent(palette))),
                badge: badge.as_ref().map(|(b, c)| (b.as_str(), *c)),
                locked: t.locked(),
                outside: t.doc.path().is_some_and(|path| outside_project(path, root)),
                tint: tints
                    .of(t.id, now)
                    .map(|(tone, amount)| (tab::tints::tone_color(palette, tone), amount)),
            })
            .collect();
        let navigation = self.navigation();
        let painter = Painter { text, scene, palette, icons: &self.look.icons };
        self.tab_strip.bar.paint((&tabs, self.active), navigation, painter);
        self.crumbs();
        let crumbs = self.crumbs.laid.value().map_or(&[][..], |(c, _)| c.as_slice());
        self.crumbs.bar.paint(
            crumbs,
            Painter { text, scene, palette: &self.palette, icons: &self.look.icons },
        );
    }

    /// The tab's viewer (when it has one) and its find bar.
    pub(super) fn paint_viewer_and_find(
        &mut self,
        text: &mut TextSystem,
        scene: &mut Scene,
        (editor_focused, view_focused): (bool, bool),
    ) {
        self.paint_file_corner(text, scene);
        // A preview's bar shows the file's corner buttons too, after its own (the browsers).
        let mut file_hits = match &self.tabs[self.active].viewer {
            Some(v) if v.kind == ui_workbench::ViewerKind::Preview => self.file_corner_hits(),
            _ => Vec::new(),
        };
        let extra = Self::corner_buttons(&file_hits);
        let corner_area = self.corner_area();
        let palette = &self.palette;
        let tab = &mut self.tabs[self.active];
        if let Some(v) = &mut tab.viewer {
            // Split: the bar in the text's own area (under the find bar when it's open).
            let text_area = tab.view.bounds();
            let rects = paint_viewer(
                (v, &tab.doc, &extra),
                ((corner_area, text_area), (self.scale, view_focused)),
                (
                    Painter { text, scene, palette, icons: &self.look.icons },
                    self.from_app.waker.as_ref().map(|w| Arc::clone(&w.0)),
                ),
            );
            for (hit, rect) in file_hits.iter_mut().zip(rects) {
                hit.rect = rect;
            }
            tab.corner = file_hits;
        }
        if tab.find_open {
            let counter = tab.find.counter(&tab.doc);
            let error = tab.find.error().is_some();
            let query = tab.find.query.clone();
            let find_area = tab.find_area(self.editor_frame.area, self.scale);
            let spec = ui_workbench::FindBarSpec {
                bounds: find_area,
                options: &query,
                counter,
                error,
                focused: !editor_focused,
                scale: self.scale,
            };
            tab.find_bar.paint(spec, Painter { text, scene, palette, icons: &self.look.icons });
        }
    }

    /// The empty screen: the projects (history) and the actions, with a filter and keys.
    pub(in crate::workbench) fn paint_empty_state(
        &mut self,
        text: &mut TextSystem,
        scene: &mut Scene,
    ) {
        // Read again only when the list changed (not on every frame: on a first launch it
        // stays empty).
        let generation = crate::recent::generation();
        if self.home.recent_generation != Some(generation) {
            self.home.recent = self.recent_projects();
            self.home.recent_generation = Some(generation);
        }
        self.sync_home_sessions();
        self.sync_home_folds();
        let current = self.current_project();
        let query = self.home.picker.query.text().trim().to_owned();
        let key = self.project.as_ref().map(|_| {
            let files = self.data.indexer.as_ref().and_then(|i| i.peek_files());
            let index = files.map_or(0, |f| Arc::as_ptr(&f) as usize);
            (
                query.clone(),
                self.data.id,
                self.data.generations.files(),
                self.data.recent_files.len(),
                self.data.recent_files.last().cloned(),
                index,
                (self.theming.generation, self.look.icons.file_set(), self.look.icons.look()),
            )
        });
        if self.home.files.as_ref().map(|(made, _)| made) != key.as_ref() {
            let files = self.make_home_files(&query);
            self.home.files = key.map(|key| (key, files));
        }
        let files = self.home.files.as_ref().and_then(|(_, files)| files.as_ref());
        if files.is_some_and(|(_, searching)| *searching) {
            self.ensure_index();
        }
        let files = self.home.files.as_ref().and_then(|(_, files)| files.as_ref());
        let name = current.as_ref().map(|c| c.name.clone()).unwrap_or_default();
        let content = match files {
            Some((files, searching)) => {
                ui_workbench::HomeContent::Project { name: &name, files, searching: *searching }
            }
            None => ui_workbench::HomeContent::Projects,
        };
        self.home.picker.focused = self.focus.owner == Focus::Editor;
        self.home.picker.paint_home(
            (self.editor_frame.area, self.scale),
            (content, current.as_ref(), &self.home.recent),
            Painter { text, scene, palette: &self.palette, icons: &self.look.icons },
        );
    }

    /// The empty screen's files: with a project open, its recent files or, with a filter,
    /// the ones found (`true`).
    pub(super) fn make_home_files(&mut self, query: &str) -> Option<HomeFiles> {
        // The search (folders, then files) runs before the rows are built.
        let found = if self.project.is_some() && !query.is_empty() {
            self.search_paths(query, 4, 10)
        } else {
            PathResults::default()
        };
        let root = self.project.as_ref()?.root_path().to_path_buf();
        let theme = self.theming.generation;
        let (support, icons, palette) = (&self.support, &self.look.icons, &self.palette);
        let disk = &*self.ports.disk;
        let file_icons = &mut self.look.file_icons;
        let mut entry = |path: PathBuf| {
            let name =
                path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let detail = path
                .parent()
                .and_then(|d| d.strip_prefix(&root).ok())
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            let icon = Some(file_icons.get(support, (icons, palette, theme), &name));
            ui_workbench::HomeFile { name, detail, path, icon }
        };
        if query.is_empty() {
            let files: Vec<_> = self
                .data
                .recent_files
                .iter()
                .rev()
                .filter(|p| disk.kind(p).is_some())
                .take(8)
                .cloned()
                .map(&mut entry)
                .collect();
            return Some((files, false));
        }
        // The same search as everywhere: the folders first, then the files.
        let folder_icon = icons.id("folder").map(|id| (id, palette.accent));
        let mut rows = Vec::new();
        for m in found.folders {
            let mut row = entry(root.join(&m.path));
            row.icon = folder_icon;
            rows.push(row);
        }
        rows.extend(found.files.into_iter().map(|m| entry(root.join(&m.path))));
        Some((rows, true))
    }
}
