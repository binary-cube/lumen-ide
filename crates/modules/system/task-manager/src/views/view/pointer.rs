//! The view under the mouse and drawn: a click on a row or a hit, the menus, the detail's splitter dragged, the table drawn with its theme, the demo for the snapshots.

use super::*;
use ui_components::Painter;
use ui_components::ds::ScenePen;

impl TaskManager {
    /// What a click on `hit` does.
    pub(super) fn click_hit(&mut self, hit: Hit) {
        if !matches!(hit, Hit::Menu(_) | Hit::PopoverArea) {
            self.popover = None;
        }
        match hit {
            Hit::Scope(all) => self.set_all(all),
            Hit::Grouping(grouping) => self.set_grouping(grouping),
            Hit::Filter => {}
            Hit::FilterIcon => self.filter_open = true,
            Hit::FilterClear => {
                self.clear_filter();
                self.filter_open = false;
            }
            Hit::Pause => self.set_paused(!self.paused()),
            Hit::Open(popover) => {
                self.open_popover(popover);
                // Opened by the mouse: no row is the keys' yet.
                self.menu_at = None;
            }
            Hit::Card(card) | Hit::CardValue(card) | Hit::CardChart(card) => {
                let column = card.column();
                if self.state().sort.0 != column {
                    self.sort_by(column);
                }
            }
            Hit::Header(column) => {
                if let Some(column) = sort_column(column) {
                    self.sort_by(column);
                }
            }
            Hit::Group(key) => self.toggle_group(key),
            Hit::Row(i) => self.click_row(i),
            Hit::Expand(i) => {
                let model = self.model();
                if let Some(Item::Part { index, .. }) = model.items.get(i) {
                    let key = model.frame.lines[*index].key.clone();
                    self.toggle_expanded(&key);
                }
            }
            Hit::ClearFilter => self.clear_filter(),
            Hit::Resume => self.set_paused(false),
            Hit::CloseDetail | Hit::Back => self.close_detail(),
            Hit::DetailChart(_) | Hit::PopoverArea | Hit::Edge(_) => {}
            Hit::Menu(action) => self.run_menu(action),
            Hit::Action(action) => {
                if let Some(key) = self.selected.clone() {
                    self.request(&key, action);
                }
            }
        }
    }

    /// A row clicked: a part selected (its detail opened), a program's part, an
    /// operation's part.
    pub(super) fn click_row(&mut self, i: usize) {
        let model = self.model();
        let row = keys::row_ref(&model, i);
        let key = match model.items.get(i) {
            Some(Item::Part { index, .. }) => model.frame.lines[*index].key.clone(),
            Some(Item::Process { part, .. }) => model.frame.lines[*part].key.clone(),
            Some(Item::Operation(operation)) => operation.owner.clone(),
            Some(Item::Group { key, .. }) => return self.toggle_group(*key),
            None => return,
        };
        self.select(&key);
        if self.selected.is_some() {
            self.set_cursor(row);
        }
    }

    /// A popover's row chosen.
    pub(super) fn run_menu(&mut self, action: MenuAction) {
        match action {
            MenuAction::Heading(_) => return,
            MenuAction::Scope(all) => self.set_all(all),
            MenuAction::Grouping(grouping) => self.set_grouping(grouping),
            MenuAction::Pause => self.set_paused(!self.paused()),
            MenuAction::Interval(secs) => self.set_timing(Some(secs), None),
            MenuAction::History(secs) => self.set_timing(None, Some(secs)),
            MenuAction::Sort(column) => self.sort_by(column),
            // The chooser stays open: several columns are chosen in a row.
            MenuAction::Column(column) => return self.choose_column(column),
            MenuAction::ResetColumns => return self.reset_columns(),
        }
        self.popover = None;
    }

    pub(super) fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The layout's spec for `bounds` at `scale` now.
    pub(super) fn spec(&self, bounds: Rect, scale: f32) -> LayoutSpec {
        let sorted = column_of(self.state().sort.0);
        LayoutSpec {
            bounds,
            scale,
            has_gpu: self.frame().gpu.is_some() || self.frame().lines.is_empty(),
            detail_open: self.detail_open(),
            scope_all: self.all,
            grouping: self.state().grouping.on(self.frame()),
            choices: self.choices,
            widths: self.widths,
            sorted_by: Some(sorted),
            text_widths: self.texts.widths,
            tools: self.texts.tools,
            ratio_right: self.ratio_right,
            ratio_below: self.ratio_below,
        }
    }

    /// The project's sizes: the detail's shares as last dragged in the project.
    pub(in crate::views::view) fn take_sizes(&mut self, sizes: &workbench_model::LayoutSizes) {
        if let Some(ratio) = sizes.get(DETAIL_RIGHT) {
            self.ratio_right = ratio.clamp(0.15, 0.6);
        }
        if let Some(ratio) = sizes.get(DETAIL_BELOW) {
            self.ratio_below = ratio.clamp(0.2, 0.8);
        }
        self.sizes = Some(sizes.clone());
    }

    /// The separator let go: the share kept in the project (and, on the right, in the
    /// settings: the share of a project where it was never dragged).
    pub(in crate::views::view) fn keep_detail_share(&mut self) {
        let (key, ratio) = match self.splitter.orientation() {
            Orientation::Vertical => (DETAIL_RIGHT, self.ratio_right),
            Orientation::Horizontal => (DETAIL_BELOW, self.ratio_below),
        };
        if let Some(sizes) = &self.sizes {
            sizes.set(key, (ratio * 1000.0).round() / 1000.0);
        }
        if self.splitter.orientation() == Orientation::Vertical {
            self.save();
        }
    }

    /// The detail's separator dragged to `center` (physical pixels on its axis): the
    /// share follows (the ratio, not the pixels, is kept).
    pub(super) fn drag_splitter(&mut self, center: f32) {
        let Some(page) = self.layouts.last() else { return };
        let (Some(table), Some(detail)) = (page.table, page.detail) else { return };
        match self.splitter.orientation() {
            Orientation::Vertical => {
                let total = detail.max_x() - table.min_x();
                if total > 0.0 {
                    self.ratio_right = ((detail.max_x() - center) / total).clamp(0.15, 0.6);
                }
            }
            Orientation::Horizontal => {
                let total = detail.max_y() - table.min_y();
                if total > 0.0 {
                    self.ratio_below = ((detail.max_y() - center) / total).clamp(0.2, 0.8);
                }
            }
        }
    }

    /// Everything drawn in `scene` (the view's paint without the app's context: the
    /// tests' and the snapshots' way in).
    pub fn draw(&mut self, painter: Painter<'_>, bounds: Rect, scale: f32) {
        let Painter { text, scene, palette, icons } = painter;
        self.follow_preferences();
        let palette = self.themed(palette);
        let palette = &*palette;
        let ds = Ctx::new(palette, scale);
        let model = self.model();
        self.refresh_texts(text, &ds, &model);
        if let Some(column) = self.fit_pending.take() {
            let content = self.content_width((text, &ds), &model, column);
            self.fit_column(column, content, scale);
        }
        let spec = self.spec(bounds, scale);
        let page = self.layouts.get(&spec);
        self.hits.clear();
        self.filter_close = None;
        self.cut.clear();
        self.stops.clear();
        self.cursor_rect = None;
        self.keys_ring.begin();
        let layer = scene.push_layer(Some(bounds));
        layer.quad(render_api::Quad::filled(bounds, palette.editor_background));
        self.paint_toolbar(&mut ScenePen { scene, text, icons, ds: &ds }, &page);
        self.paint_summary(&mut ScenePen { scene, text, icons, ds: &ds }, &page);
        if page.table.is_some() {
            self.paint_table(&mut ScenePen { scene, text, icons, ds: &ds }, &page, &model);
        }
        if let Some(detail) = page.detail.filter(|_| self.detail_open()) {
            self.paint_detail(&mut ScenePen { scene, text, icons, ds: &ds }, &page, detail);
        }
        // The separator over both (its handle reaches over each).
        match page.splitter.filter(|_| self.detail_open()) {
            Some((strip, orientation)) => {
                if self.splitter.orientation() != orientation {
                    self.splitter =
                        Splitter::new(SplitterStyle::from_palette(palette), orientation);
                } else {
                    self.splitter.set_style(SplitterStyle::from_palette(palette));
                }
                self.splitter.set_bounds(strip, scale);
                self.splitter.paint(scene);
            }
            None => self.splitter.set_bounds(Rect::default(), scale),
        }
        // The keys' place, after a key (not after a click), while it has them; a part that
        // showed it itself (a row's edge, a field's border) needs none around it.
        if self.shows_ring()
            && let Some(rect) = self.ring_rect()
        {
            let layer = scene.push_layer(Some(bounds));
            self.keys_ring.paint((layer, &ds), rect, ds.px(ui_components::ds::radius::SM));
        }
        self.paint_popover(&mut ScenePen { scene, text, icons, ds: &ds }, &page);
    }

    /// `palette` as the view draws it: its muted text moved toward the text just enough to
    /// read at 4.5:1 on a card (made once a theme; nothing copied otherwise).
    pub(super) fn themed(
        &mut self,
        palette: &ui_components::Palette,
    ) -> Arc<ui_components::Palette> {
        let key = theme_key(palette);
        if let Some((cached, themed)) = &self.themed
            && *cached == key
        {
            return Arc::clone(themed);
        }
        let mut themed = palette.clone();
        let card = palette.editor_background.mix(palette.text, 0.03);
        themed.text_muted =
            ui_components::severity::readable(palette.text_muted, (palette.text, card), 4.5);
        let themed = Arc::new(themed);
        self.themed = Some((key, Arc::clone(&themed)));
        themed
    }

    /// The focus ring is drawn: it has the keys and a key (not a click) moved them.
    pub(super) fn shows_ring(&self) -> bool {
        self.focused && self.ring
    }

    /// The splitter (the tests check its handle is drawn on top).
    pub fn splitter(&self) -> &Splitter {
        &self.splitter
    }

    /// The clickable areas drawn last (the tests').
    pub fn hit_areas(&self) -> impl Iterator<Item = (Rect, String)> + '_ {
        self.hits.iter().map(|(r, h)| (*r, format!("{h:?}")))
    }

    /// The open popover.
    pub fn popover(&self) -> Option<Popover> {
        self.popover.map(|(p, _)| p)
    }

    /// The history's values for `metric` of the whole app (or `part`), in two slices, with
    /// its generation and capacity; `None` without a history.
    pub(super) fn with_history<R>(&self, f: impl FnOnce(&History) -> R) -> Option<R> {
        let history = self.history.as_ref()?;
        Some(f(history))
    }

    /// The made-up Task Manager `scenario` shown (the snapshots' and the tests'): its parts,
    /// history and state, its clock stopped, nothing measured.
    #[cfg(any(test, feature = "snapshot"))]
    pub fn use_demo(&mut self, scenario: &str) {
        let now = kernel::time::now();
        let all = scenario == "all";
        self.subscription = None;
        self.clock = Some(now);
        self.all = all;
        let mut state = self.state().clone();
        state.grouping = grouping(all);
        let frame = if scenario == "servers" {
            crate::demo::frame_with_servers(now)
        } else {
            crate::demo::frame(all, now)
        };
        self.history = Some(crate::demo::history(&frame, 60, now));
        self.take_frame(frame);
        let key =
            |name: &str| self.frame().lines.iter().find(|l| l.name == name).map(|l| l.key.clone());
        match scenario {
            "wide" | "split" | "page" | "all" => {
                if let Some(key) = key(&i18n::t("tasks.terminal")) {
                    state.expanded.insert(key.clone());
                    self.tell(ListingMessage::State(state.clone()));
                    self.select(&key);
                }
                // In a split: the row selected, the table kept (the page has its own case).
                if scenario == "split" || scenario == "all" {
                    self.close_detail();
                }
            }
            // The project's language servers: vtsls selected, its programs and its figures
            // shown; the app's parts folded, so they're in view.
            "servers" => {
                state.folded.insert(GroupKey::Operations);
                use workbench_model::resources::{APP, INDEXING, PROGRAMS, SERVICES, TERMINALS};
                for group in [APP, INDEXING, TERMINALS, PROGRAMS, SERVICES] {
                    state.folded.insert(GroupKey::Kind(group));
                }
                if let Some(key) = key("vtsls") {
                    state.expanded.insert(key.clone());
                    self.tell(ListingMessage::State(state.clone()));
                    self.select(&key);
                }
            }
            "columns" => self.popover = Some((Popover::Columns, Rect::default())),
            // Stopping a formatter, asked first: the dialog over the tab.
            "stop" => {
                if let Some(key) = key(&i18n::t("tasks.quality")) {
                    self.select(&key);
                    let stop = self.frame().line(&key).and_then(|l| l.actions.first().copied());
                    if let Some(stop) = stop {
                        self.request(&key, stop);
                    }
                }
            }
            // A row's right-click menu (the snapshot right-clicks the terminal's row): the
            // operations and the app's parts folded, so it's in view.
            "menu" => {
                state.folded.insert(GroupKey::Operations);
                state.folded.insert(GroupKey::Kind(workbench_model::resources::APP));
            }
            _ => {}
        }
        self.tell(ListingMessage::State(state));
    }
}
