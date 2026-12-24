//! The toolbar: the scope (this project / every project), the grouping, the filter (a
//! field — with how many it finds and its × —, or a magnifier opening it over the bar on a
//! narrow page), then on the right "Sort by…" (the lists), pause / resume and the interval
//! ("1 s · 1 min ▾"); what doesn't fit is in its "…" (the layout's `overflow`). Under it, the
//! status line: how many threads, how often, how far back.

use kernel::Rect;
use render_api::Quad;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, SegmentedSpec, button_size};
use ui_kit::draw_text;

use super::table::quiet_icon;
use super::{Focus, Hit, Popover, TaskManager};
use crate::model::Grouping;
use crate::views::layout::{PageLayout, Tool};

/// The room on the filter's right kept for its × (logical pixels): its count stops before it.
const CLEAR_ROOM: f32 = 26.0;

/// How far from the filter's right edge its own × (closing it empty) is centered (logical
/// pixels).
const CLOSE_INSET: f32 = 15.0;
/// A tool's field, the status's start, the filter's text nudged from its middle (logical
/// pixels).
const FIELD_H: f32 = 32.0;
const STATUS_X: f32 = 2.0;
const FILTER_NUDGE: f32 = 2.0;

/// The groupings offered, in their order (by project only in every project's view).
pub(super) fn groupings(all: bool) -> &'static [Grouping] {
    if all {
        &[Grouping::Kind, Grouping::Project, Grouping::List]
    } else {
        &[Grouping::Kind, Grouping::List]
    }
}

impl TaskManager {
    pub(super) fn paint_toolbar(&mut self, pen: &mut ScenePen<'_, '_>, page: &PageLayout) {
        let (icons, ds) = (pen.icons, pen.ds);
        let bar = page.toolbar;
        let mid = (bar.min_y() + bar.size.height / 2.0).round();
        let layer = pen.scene.push_layer(Some(page.bounds));
        for &(tool, x, w) in &page.tools.placed {
            let rect = Rect::new((x, bar.min_y()), (w, bar.size.height));
            let tool_pen = &mut Pen { layer, text: pen.text, icons, ds };
            self.paint_tool(tool_pen, page, (tool, rect, mid));
        }
        if let Some((x, w)) = page.tools.more {
            let rect = Rect::new((x, bar.min_y()), (w, bar.size.height));
            self.paint_more(&mut Pen { layer, text: pen.text, icons, ds }, (rect, mid));
        }
        // A narrow page's filter, opened over the bar.
        if page.filter_icon && self.filter_open {
            self.paint_filter_over(pen, page, mid);
        }
        if let Some(status) = page.status {
            self.paint_status(pen, status);
        }
    }

    /// One of the bar's tools at `rect` (its middle at `mid`): a choice, the filter (a field,
    /// or its icon on a narrow page), pause, the interval's or the sort's pill.
    fn paint_tool(
        &mut self,
        pen: &mut Pen<'_, '_>,
        page: &PageLayout,
        (tool, rect, mid): (Tool, Rect, f32),
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        match tool {
            Tool::Scope | Tool::Grouping => self.paint_choice(pen, (tool, rect, mid)),
            Tool::Filter if page.filter_icon => {
                let hit = Hit::FilterIcon;
                let on = !self.filter.text().is_empty();
                let drawn = ds::square_button(ds, (rect.min_x(), mid), button_size::LARGE);
                let spec = quiet_icon("search").hovered(self.hover == Some(hit)).toggle(on);
                ds::button(pen, drawn, spec);
                self.hits.push((rect, hit));
                self.stops.push((drawn, Focus::Tool(tool)));
            }
            Tool::Filter => {
                let field =
                    Rect::new((rect.min_x(), mid - px(space::LG)), (rect.size.width, px(FIELD_H)));
                self.paint_filter(pen, field);
                self.stops.push((field, Focus::Tool(tool)));
            }
            Tool::Pause => {
                let icon = if self.paused() { "play" } else { "pause" };
                let drawn = ds::square_button(ds, (rect.min_x(), mid), button_size::LARGE);
                let spec =
                    quiet_icon(icon).hovered(self.hover == Some(Hit::Pause)).toggle(self.paused());
                ds::button(pen, drawn, spec);
                self.hits.push((rect, Hit::Pause));
                self.stops.push((drawn, Focus::Tool(tool)));
            }
            Tool::Interval | Tool::Sort => {
                let popover = if tool == Tool::Sort { Popover::Sort } else { Popover::Interval };
                let pill = self.paint_pill(pen, (rect, mid), popover);
                self.stops.push((pill, Focus::Tool(tool)));
            }
        }
    }

    /// A choice in segments: this project or all of them (`Scope`), or how the rows are
    /// grouped (`Grouping`, its options as the scope offers them).
    fn paint_choice(&mut self, pen: &mut Pen<'_, '_>, (tool, rect, mid): (Tool, Rect, f32)) {
        let offered = groupings(self.all);
        let g = &self.texts.labels.grouping;
        let scope: [&str; 2] = [&self.texts.labels.scope[0], &self.texts.labels.scope[1]];
        let (all, two): ([&str; 3], [&str; 2]) = ([&g[0], &g[1], &g[2]], [&g[0], &g[2]]);
        let (labels, selected, hovered): (&[&str], usize, Option<usize>) = if tool == Tool::Scope {
            let hovered = match self.hover {
                Some(Hit::Scope(all)) => Some(usize::from(all)),
                _ => None,
            };
            (&scope, usize::from(self.all), hovered)
        } else {
            let current = self.state().grouping.on(self.frame());
            let hovered = match self.hover {
                Some(Hit::Grouping(g)) => offered.iter().position(|o| *o == g),
                _ => None,
            };
            let labels: &[&str] = if self.all { &all } else { &two };
            (labels, offered.iter().position(|g| *g == current).unwrap_or(0), hovered)
        };
        let spec = SegmentedSpec { right: rect.max_x(), mid, labels, selected, hovered };
        let hits = &mut self.hits;
        let mut area: Option<Rect> = None;
        ds::segmented_with(pen, spec, |i, r| {
            area = Some(area.map_or(r, |a| a.union(&r)));
            let hit =
                if tool == Tool::Scope { Hit::Scope(i == 1) } else { Hit::Grouping(offered[i]) };
            hits.push((r, hit));
        });
        self.stops.push((area.unwrap_or(rect), Focus::Tool(tool)));
    }

    /// "…": the tools that didn't fit, in its menu.
    fn paint_more(&mut self, pen: &mut Pen<'_, '_>, (rect, mid): (Rect, f32)) {
        let hit = Hit::Open(Popover::More);
        let open = self.popover.is_some_and(|(p, _)| p == Popover::More);
        let drawn = ds::square_button(pen.ds, (rect.min_x(), mid), button_size::LARGE);
        let spec = quiet_icon("more-horizontal").hovered(self.hover == Some(hit)).on(open);
        ds::button(pen, drawn, spec);
        self.hits.push((rect, hit));
        self.stops.push((drawn, Focus::More));
    }

    /// A narrow page's filter, opened over the whole bar.
    fn paint_filter_over(&mut self, pen: &mut ScenePen<'_, '_>, page: &PageLayout, mid: f32) {
        let (icons, ds) = (pen.icons, pen.ds);
        let px = |v: f32| ds.px(v);
        let bar = page.toolbar;
        let cover = Rect::new((bar.min_x(), bar.min_y()), (bar.size.width, bar.size.height));
        let layer = pen.scene.push_layer(Some(page.bounds));
        layer.quad(Quad::filled(cover, ds.palette.editor_background));
        let field =
            Rect::new((cover.min_x(), mid - px(space::LG)), (cover.size.width, px(FIELD_H)));
        self.hits.push((cover, Hit::PopoverArea));
        self.paint_filter(&mut Pen { layer, text: pen.text, icons, ds }, field);
    }

    /// The status line (the threads, how often it measures, how far back it keeps).
    fn paint_status(&self, pen: &mut ScenePen<'_, '_>, status: Rect) {
        let ds = pen.ds;
        let layer = pen.scene.push_layer(Some(status));
        let font = ds.ui_font(type_scale::LABEL);
        let base = ds::optical_baseline(status.min_y(), status.size.height, &font);
        let x = status.min_x() + ds.px(STATUS_X);
        ds::draw_ellipsized(
            (layer, pen.text),
            (&self.texts.status, &font, ds.palette.text_muted),
            ((x, base), status.size.width),
        );
    }

    /// The filter field: the app's search field (the magnifier, what's typed or its hint,
    /// × once there is text, the caret while it has the keys), how many it finds left of
    /// its ×, and a narrow page's own × closing it while it's open empty.
    fn paint_filter(&mut self, pen: &mut Pen<'_, '_>, field: Rect) {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let typed = !self.filter.text().is_empty();
        let focused = self.focused && self.filter_has_keys();
        // Focused, the field shows it (its lit border, its caret): no ring around it too.
        if focused {
            self.keys_ring.shown();
        }
        self.filter.paint(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            (field, focused),
            &self.texts.labels.filter,
        );
        self.hits.push((field, Hit::Filter));
        let mid = field.min_y() + field.size.height / 2.0;
        if typed {
            let small = ds.ui_font(type_scale::LABEL);
            let count_w = pen.text.shape_line(&self.texts.matches, &small).width + px(space::SM);
            let base = ds::optical_baseline(field.min_y(), field.size.height, &small);
            let cx = field.max_x() - px(CLEAR_ROOM) - count_w;
            // Its background under the count (the typed text stops before it).
            pen.layer.quad(Quad::filled(
                Rect::new(
                    (cx - px(FILTER_NUDGE), field.min_y() + px(space::XS)),
                    (count_w, field.size.height - px(space::SM)),
                ),
                p.search_field_background,
            ));
            draw_text(
                pen.layer,
                (
                    &pen.text.shape_line(&self.texts.matches, &small),
                    (cx + px(FILTER_NUDGE), base),
                    p.text_muted,
                ),
            );
        } else if self.filter_open {
            let hovered = self.hover == Some(Hit::FilterClear);
            let r = ds::clear_button(
                (pen.layer, pen.icons, ds),
                (field.max_x() - px(CLOSE_INSET), mid),
                hovered,
            );
            self.hits.push((r, Hit::FilterClear));
            self.filter_close = Some(r);
        }
    }

    /// A pill opening a popover ("1 s · 1 min ▾", "CPU ▾").
    fn paint_pill(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (rect, mid): (Rect, f32),
        popover: Popover,
    ) -> Rect {
        let ds = pen.ds;
        let ds = &ds;
        let hit = Hit::Open(popover);
        let open = self.popover.is_some_and(|(o, _)| o == popover);
        let h = ds.px(button_size::LARGE);
        let pill = Rect::new((rect.min_x(), mid - h / 2.0), (rect.size.width, h));
        let label = match popover {
            Popover::Sort => &self.texts.sort_pill,
            _ => &self.texts.interval_pill,
        };
        let spec = ButtonSpec::new(ButtonKind::Soft)
            .label(label)
            .hovered(self.hover == Some(hit))
            .on(open);
        ds::button(&mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds }, pill, spec);
        self.hits.push((pill, hit));
        pill
    }
}
