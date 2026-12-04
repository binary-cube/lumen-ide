//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for ResultView {
    fn actions_view(&self) -> Option<&'static str> {
        Some(crate::edit::VIEW)
    }

    fn status(&self) -> Option<String> {
        let source = self.grid.source();
        let title = source.result()?.title.clone();
        Some(match source.total().known() {
            Some(n) => i18n::tr!("database.status", table = title, count = n),
            None => title,
        })
    }
}

impl ui_components::Pointing for ResultView {
    fn pointer_down(&mut self, p: Point, clicks: u32, mods: PressMods) -> Option<ViewerAction> {
        match self.hit(p) {
            Some(Hit::Commit) => {
                self.runner.finish_transaction(true);
                return None;
            }
            Some(Hit::Rollback) => {
                self.runner.finish_transaction(false);
                return None;
            }
            Some(Hit::Export) => {
                // Every row to a file, in the project's data extractor (its format otherwise by
                // the name's extension); the formats one by one in its menu (right click), as in
                // the grid's.
                self.ask_export(ExportFormat::chosen(self.grid.project()));
                return self.action.take();
            }
            Some(Hit::Pane(i)) => {
                if let Some(panes) = &mut self.panes {
                    panes.host.toggle(i);
                }
                return None;
            }
            Some(_) => return None,
            None => {}
        }
        if let Some(panes) = &mut self.panes
            && panes.host.over(p)
        {
            panes.host.press(p, clicks);
            return None;
        }
        // The grid (⇧ / ⌘ extend its choice).
        self.with_controls(|c, parts| c.press_with(parts, (p, clicks, mods)));
        self.take_grid_action();
        self.action.take()
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        if let Some((r, hit)) = self.hits.iter().rev().find(|(r, _)| r.contains(p)) {
            let label = match hit {
                Hit::Commit => i18n::t("console.tip_commit"),
                Hit::Rollback => i18n::t("console.tip_rollback"),
                Hit::Export => i18n::t("console.tip_export"),
                Hit::Time => {
                    let view = self.grid.source().result()?;
                    i18n::tr!(
                        "console.tip_time",
                        total = millis(view.execution + view.fetching),
                        exec = millis(view.execution),
                        fetch = millis(view.fetching)
                    )
                }
                Hit::Note => self.note()?.1,
                Hit::Pane(i) => return self.panes.as_ref()?.host.button_tip(*i, *r),
            };
            return Some(Tip::new(*r, label));
        }
        if let Some(panes) = self.panes.as_ref().filter(|panes| panes.host.over(p)) {
            return panes.host.tooltip(p);
        }
        self.controls.tooltip_at(p)
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        if matches!(self.hit(p), Some(Hit::Commit | Hit::Rollback | Hit::Export | Hit::Pane(_))) {
            return Some(ViewerCursor::Pointer);
        }
        if let Some(panes) = self.panes.as_ref().filter(|panes| panes.host.over(p)) {
            return panes.host.cursor(p);
        }
        self.controls.cursor_at(p)
    }
}

impl ui_components::Selecting for ResultView {
    fn select_all(&mut self) -> bool {
        self.grid.select_all()
    }

    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| self.part(i))
    }
}

impl ui_components::Upkeep for ResultView {
    fn memory(&self) -> ViewMemory {
        // The rows are the runner's (counted there).
        ViewMemory::default()
    }

    fn is_loading(&self) -> bool {
        self.grid.is_loading()
            || self.panes.as_ref().is_some_and(crate::views::result_panes::Panes::busy)
    }

    fn working(&self) -> bool {
        self.is_loading() || self.exporting()
    }

    /// A pane under the grid moves (a chart's transition): frames while it does.
    fn is_animating(&self) -> bool {
        self.panes.as_ref().is_some_and(|panes| panes.host.animating())
    }

    fn purge(&mut self) {
        self.grid.refresh();
    }
}

impl ui_components::TextEditing for ResultView {
    fn wants_text(&self) -> bool {
        self.pane_captures() || self.grid.wants_text()
    }

    fn text_input(&mut self, text: &str) -> bool {
        if self.pane_captures() {
            return self.panes.as_mut().is_some_and(|panes| panes.host.text(text));
        }
        self.with_controls(|c, parts| c.text(parts, text)).is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if self.pane_captures() {
            return self.panes.as_mut().is_some_and(|panes| panes.host.key(key, reach));
        }
        let used = self.with_controls(|c, parts| c.key(parts, key, reach)).is_some();
        self.take_grid_action();
        used
    }
}
