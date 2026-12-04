//! The table's columns chosen, resized, fitted and saved, and the timing and preferences followed.

use super::*;

impl TaskManager {
    /// The columns' choices and the detail's share, as the user left them.
    pub fn choices(&self) -> [Choice; COLUMNS.len()] {
        self.choices
    }

    /// Column `column` chosen in the chooser: shown → hidden; hidden or left for want of
    /// room → kept (it pushes others out); kept → hidden. Saved.
    pub fn choose_column(&mut self, column: ColumnId) {
        let i = column.index();
        let dropped = self.layouts.last().is_some_and(|l| l.columns.dropped.contains(&column));
        self.choices[i] = match self.choices[i] {
            Choice::Auto if dropped => Choice::Pinned,
            Choice::Auto | Choice::Pinned => Choice::Hidden,
            Choice::Hidden => Choice::Pinned,
        };
        self.save();
    }

    /// Every column as its priority says again, at its spec's width.
    pub fn reset_columns(&mut self) {
        self.choices = [Choice::Auto; COLUMNS.len()];
        self.widths = [0.0; COLUMNS.len()];
        self.save();
    }

    /// The widths the columns were dragged to (logical pixels, 0: as their specs say).
    pub fn column_widths(&self) -> [f32; COLUMNS.len()] {
        self.widths
    }

    /// Column `column`'s edge pressed at `x` (physical pixels): a drag resizes it.
    pub(in crate::views::view) fn begin_resize(&mut self, column: ColumnId, x: f32) {
        let width = self.layouts.last().and_then(|l| l.columns.get(column)).map(|(_, w)| w);
        self.resizing = width.map(|w| (column, x, w));
    }

    /// The held edge dragged to `x` (physical pixels): the column's width follows, between
    /// its least and what the others leave it. `true` if it changed.
    pub(in crate::views::view) fn resize_to(&mut self, x: f32) -> bool {
        let Some((column, from, width)) = self.resizing else { return false };
        let Some(page) = self.layouts.last() else { return false };
        let Some(w) = page.columns.dragged(column, width, x - from) else { return false };
        let scale = self.layouts.scale().max(0.1);
        let logical = (w / scale).round();
        let before = self.widths[column.index()];
        self.widths[column.index()] = logical;
        before != logical
    }

    /// The held edge let go: the widths saved. `true` if one was held.
    pub(in crate::views::view) fn end_resize(&mut self) -> bool {
        if self.resizing.take().is_none() {
            return false;
        }
        self.save();
        true
    }

    /// Column `column` fitted to its content (`content`: its widest content, physical
    /// pixels at `scale`; `None`: back to its spec's width). Saved.
    pub(in crate::views::view) fn fit_column(
        &mut self,
        column: ColumnId,
        content: Option<f32>,
        scale: f32,
    ) {
        let scale = scale.max(0.1);
        let width = content.map_or(0.0, |w| (w / scale).ceil().max(column.min_width()));
        self.widths[column.index()] = width.min(*crate::settings::WIDTH_RANGE.end());
        self.save();
    }

    /// The preferences handed to the app to save (through the module's command).
    pub(super) fn save(&mut self) {
        let mut preferences = preferences();
        preferences.choices = self.choices;
        preferences.widths = self.widths;
        preferences.ratio = self.ratio_right;
        set_preferences(preferences);
        self.preferences = preferences;
        self.action = Some(ui_components::ViewerAction::RunCommand(crate::SAVE.0.to_owned()));
    }

    /// How often it looks / how far back: the hubs follow at once, saved.
    pub(super) fn set_timing(&mut self, interval: Option<i64>, history: Option<i64>) {
        let mut preferences = preferences();
        if let Some(interval) = interval {
            preferences.interval = interval;
        }
        if let Some(history) = history {
            preferences.history = history;
        }
        let secs = |s: i64| std::time::Duration::from_secs(s.max(1) as u64);
        crate::collector::configure(secs(preferences.interval), secs(preferences.history));
        set_preferences(preferences);
        self.preferences = preferences;
        self.action = Some(ui_components::ViewerAction::RunCommand(crate::SAVE.0.to_owned()));
    }

    /// The settings' preferences followed when they changed elsewhere.
    pub(super) fn follow_preferences(&mut self) {
        let now = preferences();
        if now != self.preferences {
            self.choices = now.choices;
            // A drag under way keeps its own widths.
            if self.resizing.is_none() {
                self.widths = now.widths;
            }
            self.ratio_right = now.ratio;
            self.preferences = now;
        }
    }
}
