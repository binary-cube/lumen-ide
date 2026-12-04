//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for TaskManager {
    /// A press in its tab: how many clicks in a row (a column's edge double-clicked fits it).
    fn pointer_down(
        &mut self,
        p: Point,
        clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        self.clicks = clicks;
        let action = self.click(p);
        self.clicks = 1;
        action
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        // A part's resize across (the separator beside the detail) wins; a resize up and
        // down (the one above a detail below) keeps the view's own cursor.
        let part = self.controls.cursor_at(p);
        if self.resizing.is_some() || part == Some(ViewerCursor::ResizeHorizontal) {
            return Some(ViewerCursor::ResizeHorizontal);
        }
        // A list's bar: its own cursor, never the rows' under it.
        if let Some(bar) = self.controls.bar_cursor(p) {
            return Some(bar);
        }
        match self.hit(p) {
            Some(Hit::Edge(_)) => Some(ViewerCursor::ResizeHorizontal),
            Some(Hit::Filter) => Control::cursor(&self.filter, p),
            Some(Hit::PopoverArea | Hit::CardChart(_) | Hit::DetailChart(_)) | None => None,
            Some(_) => Some(ViewerCursor::Pointer),
        }
    }

    fn tooltip_at(&self, p: Point) -> Option<Tip> {
        let (anchor, hit) = *self.hits.iter().rev().find(|(r, _)| r.contains(p))?;
        let labels = &self.texts.labels;
        let label = match hit {
            Hit::FilterIcon => labels.filter_open.clone(),
            Hit::FilterClear => labels.filter_clear.clone(),
            // The field's own ×, once there is text.
            Hit::Filter if self.on_filter_clear(p) => labels.filter_clear.clone(),
            Hit::Pause => {
                if self.paused() {
                    labels.resume.clone()
                } else {
                    labels.pause.clone()
                }
            }
            Hit::Open(Popover::More) => labels.more.clone(),
            Hit::Open(Popover::Interval) => self.texts.status.clone(),
            Hit::Open(Popover::Sort) => labels.headings[2].clone(),
            Hit::Open(Popover::Columns) => labels.columns_tip.clone(),
            Hit::Header(column) => labels.tips[column.index()].clone(),
            Hit::Card(card) | Hit::CardValue(card) => {
                let tip = &self.texts.cards[card as usize].tip;
                if tip.is_empty() { return None } else { tip.clone() }
            }
            Hit::CardChart(card) => {
                let metric = metrics(card)[0];
                self.reading_tip((self.plots.cards[metric as usize].plot(), metric), (anchor, p.x))?
            }
            Hit::DetailChart(metric) => {
                return self.plots.detail_charts[metric as usize].tooltip(p);
            }
            Hit::Row(item) => {
                let (_, row) = self.cut.iter().find(|(r, i)| *i == item && r.contains(p))?;
                Self::row_name(&self.last_model(), *row)?
            }
            Hit::CloseDetail => labels.close.clone(),
            Hit::Back => labels.back.clone(),
            Hit::Resume => labels.resume.clone(),
            Hit::Scope(_)
            | Hit::Grouping(_)
            | Hit::Filter
            | Hit::Group(_)
            | Hit::Expand(_)
            | Hit::ClearFilter
            | Hit::Menu(_)
            | Hit::Edge(_)
            | Hit::PopoverArea => return None,
            Hit::Action(action) => {
                labels.actions[super::super::actions::kind_index(action.kind)].clone()
            }
        };
        let anchor = match hit {
            Hit::CardChart(_) | Hit::DetailChart(_) => {
                kernel::Rect::new((p.x - 1.0, anchor.min_y()), (2.0, anchor.size.height))
            }
            _ => anchor,
        };
        Some(Tip::new(anchor, label))
    }
}

impl ui_components::Selecting for TaskManager {
    /// ⌘C: what's selected in the filter while it has the keys, else the keys' row
    /// (tab-separated).
    fn selected_text(&self) -> Option<String> {
        // Its part read as the field it lends (they select alike).
        let filter: &dyn Control = &self.filter;
        self.controls
            .selected_text_with(|i| (i == FILTER).then_some(filter))
            .or_else(|| self.row_text())
    }
}

impl ui_components::Placed for TaskManager {
    /// Hidden (another tab in its group, the window hidden): the hub pauses unless another
    /// view of it is shown, and lets go of the source (the window stops filling in its
    /// parts); shown again, both come back.
    fn set_shown(&mut self, shown: bool) {
        self.show(shown);
    }
}

impl ui_components::Upkeep for TaskManager {
    /// "Clear and Rebuild Caches": what it listed, wrote, laid out and aggregated goes
    /// (built again when next drawn); the measured history stays.
    fn purge(&mut self) {
        kernel::cache::Purge::purge(&mut self.built);
        self.texts = super::super::Texts::default();
        kernel::Purge::purge(&mut self.layouts);
        kernel::Purge::purge(&mut self.plots);
    }

    /// A part moving (the separator's handle easing, a chart appearing or lit), as of the
    /// last paint.
    fn is_animating(&self) -> bool {
        self.controls.is_animating() || self.plots.detail_charts.iter().any(|c| c.animating())
    }

    /// The first look not come yet: its loader turns.
    fn is_loading(&self) -> bool {
        self.subscription.is_some()
            && self.frame().lines.is_empty()
            && self.listing.model().look.get().number == 0
    }
}

impl ui_components::InTab for TaskManager {
    /// Its mirror in a split looks at the same window (the same hub).
    fn mirror_data(&self) -> Option<Box<dyn std::any::Any>> {
        let source = self.source.as_ref()?.upgrade()?;
        Some(Box::new(workbench_model::ResourceData(source)))
    }

    /// The status bar says it's paused (what's shown no longer moves).
    fn status(&self) -> Option<String> {
        self.paused().then(|| i18n::t("tasks.state_paused"))
    }
}

impl ui_components::TextEditing for TaskManager {
    /// Its filter has the keys: typed text goes there (elsewhere a typed character opens
    /// it — [`Viewer::key`] — and its actions' keys work).
    fn wants_text(&self) -> bool {
        self.filter_has_keys()
    }

    /// Typing goes into the filter: it gets the keys first (nothing to type: they stay).
    fn text_input(&mut self, text: &str) -> bool {
        if !types(text) {
            return false;
        }
        self.focus_filter();
        let typed = self.with_controls(|c, parts| c.text(parts, text)).is_some();
        self.filtered();
        typed
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.key(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        self.key(key, reach)
    }

    /// Pasted while the filter has the keys: into it, as typed (on one line).
    fn paste(&mut self, text: &str) -> bool {
        let pasted = self.with_controls(|c, parts| c.paste(parts, text)).is_some();
        self.filtered();
        pasted
    }
}
