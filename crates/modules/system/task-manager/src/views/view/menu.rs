//! The view's popovers, under what opened them: the toolbar's "…" (what didn't fit), the
//! interval (how often it looks, how far back its graphs go), "Sort by…" (the lists) and
//! the columns' chooser (each column checked when shown; one left for want of room says
//! so, one kept says so; "By priority" forgets the choices). A press outside or Esc closes
//! one; a column chosen keeps the chooser open (several are chosen in a row).

use kernel::Rect;
use text_layout::Font;
use ui_components::columns::Choice;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, Elevation, radius};
use ui_kit::draw_text;

use super::toolbar::groupings;
use super::{Hit, MenuAction, Popover, TaskManager, column_of};
use crate::model::{Column, Grouping};
use crate::settings::{HISTORIES, INTERVALS};
use crate::views::layout::{ColumnId, PageLayout, Tool, present};

/// The room kept after a menu row's label, before its note (logical pixels).
const LABEL_END: f32 = 10.0;
/// The popover (logical pixels): its least width, its inset above and below, a row's room
/// besides its label and note, a row and a heading, between groups, a row's text start, a
/// note's inset from the row's end.
const POPOVER_LEAST_W: f32 = 200.0;
const POPOVER_PAD: f32 = 6.0;
const ROW_ROOM: f32 = 56.0;
const ROW_H: f32 = 30.0;
const HEADING_H: f32 = 26.0;
const GROUP_GAP: f32 = 6.0;
const ROW_TEXT_X: f32 = 14.0;
const NOTE_RIGHT: f32 = 10.0;

/// The sorting columns offered by "Sort by…".
const SORTS: [Column; 7] = [
    Column::Name,
    Column::Cpu,
    Column::Memory,
    Column::Net,
    Column::Disk,
    Column::Gpu,
    Column::Threads,
];

impl TaskManager {
    /// The open popover's rows (into its reused list).
    pub(super) fn menu_rows(&mut self, popover: Popover, page: &PageLayout) {
        let mut rows = std::mem::take(&mut self.menu);
        rows.clear();
        let timing = |rows: &mut Vec<MenuAction>| {
            rows.push(MenuAction::Heading(0));
            rows.extend(INTERVALS.map(MenuAction::Interval));
            rows.push(MenuAction::Heading(1));
            rows.extend(HISTORIES.map(MenuAction::History));
        };
        match popover {
            Popover::More => {
                for tool in &page.tools.collapsed {
                    match tool {
                        Tool::Scope => {
                            rows.extend([MenuAction::Scope(false), MenuAction::Scope(true)])
                        }
                        Tool::Grouping => rows
                            .extend(groupings(self.all).iter().map(|g| MenuAction::Grouping(*g))),
                        Tool::Pause => rows.push(MenuAction::Pause),
                        Tool::Interval => timing(&mut rows),
                        Tool::Filter | Tool::Sort => {}
                    }
                }
            }
            Popover::Interval => timing(&mut rows),
            Popover::Sort => {
                rows.push(MenuAction::Heading(2));
                let gpu = self.frame().gpu.is_some();
                rows.extend(
                    SORTS
                        .iter()
                        .filter(|c| gpu || **c != Column::Gpu)
                        .map(|c| MenuAction::Sort(*c)),
                );
            }
            Popover::Columns => {
                rows.push(MenuAction::Heading(3));
                let spec = self.spec(page.bounds, 1.0);
                rows.extend(
                    present(&spec, page.class)
                        .filter(|c| *c != ColumnId::Name)
                        .map(MenuAction::Column),
                );
                rows.push(MenuAction::ResetColumns);
            }
        }
        self.menu = rows;
    }

    /// A row's label, whether it's checked (`None`: not a choice) and its note.
    fn menu_label(
        &self,
        action: MenuAction,
        page: &PageLayout,
    ) -> (&str, Option<bool>, Option<&str>) {
        let labels = &self.texts.labels;
        let preferences = self.preferences;
        match action {
            MenuAction::Heading(i) => (&labels.headings[i], None, None),
            MenuAction::Scope(all) => {
                (&labels.scope[usize::from(all)], Some(self.all == all), None)
            }
            MenuAction::Grouping(g) => {
                let i = match g {
                    Grouping::Kind => 0,
                    Grouping::Project => 1,
                    Grouping::List => 2,
                };
                (&labels.grouping[i], Some(self.state().grouping.on(self.frame()) == g), None)
            }
            MenuAction::Pause => {
                (if self.paused() { &labels.resume } else { &labels.pause }, None, None)
            }
            MenuAction::Interval(s) => {
                let i = INTERVALS.iter().position(|v| *v == s).unwrap_or(0);
                (&labels.intervals[i], Some(preferences.interval == s), None)
            }
            MenuAction::History(s) => {
                let i = HISTORIES.iter().position(|v| *v == s).unwrap_or(0);
                (&labels.histories[i], Some(preferences.history == s), None)
            }
            MenuAction::Sort(c) => {
                (labels.column(column_of(c)), Some(self.state().sort.0 == c), None)
            }
            MenuAction::Column(c) => {
                let choice = self.choices[c.index()];
                let dropped = page.columns.dropped.contains(&c);
                let shown = choice != Choice::Hidden && !dropped;
                let note = if choice == Choice::Pinned {
                    Some(labels.pinned.as_str())
                } else if dropped {
                    Some(labels.no_room.as_str())
                } else {
                    None
                };
                (labels.column(c), Some(shown), note)
            }
            MenuAction::ResetColumns => (&labels.columns_reset, None, None),
        }
    }

    /// The open menu's size: as wide as its widest row (its note after it), as tall as its
    /// rows and headings (`row_h`, `heading_h`).
    fn popover_size(
        &self,
        text: &mut text_layout::TextSystem,
        (page, ds): (&PageLayout, &ds::Ctx<'_>),
        ((font, heading_font, note_font), (row_h, heading_h)): ((&Font, &Font, &Font), (f32, f32)),
    ) -> (f32, f32) {
        let px = |v: f32| ds.px(v);
        let mut width = px(POPOVER_LEAST_W);
        let mut height = px(POPOVER_PAD * 2.0);
        for &action in &self.menu {
            let (label, _, note) = self.menu_label(action, page);
            let heading = matches!(action, MenuAction::Heading(_));
            let f = if heading { heading_font } else { font };
            let note_w = note.map_or(0.0, |n| text.shape_line(n, note_font).width + px(space::MD));
            width = width.max(text.shape_line(label, f).width + note_w + px(ROW_ROOM));
            height += if heading { heading_h } else { row_h };
        }
        (width, height)
    }

    pub(super) fn paint_popover(&mut self, pen: &mut ScenePen<'_, '_>, page: &PageLayout) {
        let (icons, ds) = (pen.icons, pen.ds);
        let Some((popover, anchor)) = self.popover else { return };
        let anchor = popover_anchor((popover, anchor), page);
        self.menu_rows(popover, page);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        let heading_font = ds.ui_font(type_scale::SMALL).with_weight(Font::SEMIBOLD);
        let note_font = ds.ui_font(type_scale::SMALL);
        let (row_h, heading_h) = (px(ROW_H), px(HEADING_H));
        let (width, height) = self.popover_size(
            pen.text,
            (page, ds),
            ((&font, &heading_font, &note_font), (row_h, heading_h)),
        );
        let bounds = page.bounds;
        let width = width.min(bounds.size.width - px(space::LG));
        let gap = px(GROUP_GAP);
        let x = (anchor.max_x() - width).clamp(
            bounds.min_x() + px(space::SM),
            (bounds.max_x() - width - px(space::SM)).max(bounds.min_x()),
        );
        let below = anchor.max_y() + gap;
        let height = height.min(bounds.max_y() - below - px(space::SM)).max(row_h);
        let rect = Rect::new((x.round(), below.round()), (width.round(), height.round()));
        let layer = pen.scene.push_layer(None);
        ds::surface((layer, ds), rect, (Elevation::Medium, radius::MD));
        self.hits.push((rect, Hit::PopoverArea));
        let layer = pen.scene.push_layer(Some(rect));
        let mut y = rect.min_y() + px(POPOVER_PAD);
        for i in 0..self.menu.len() {
            let action = self.menu[i];
            if let MenuAction::Heading(_) = action {
                let (label, ..) = self.menu_label(action, page);
                let base = ds::optical_baseline(
                    y + px(space::XS),
                    heading_h - px(space::XS),
                    &heading_font,
                );
                draw_text(
                    layer,
                    (
                        &pen.text.shape_line(label, &heading_font),
                        (rect.min_x() + px(ROW_TEXT_X), base),
                        p.text_muted,
                    ),
                );
                y += heading_h;
                continue;
            }
            let row = Rect::new(
                (rect.min_x() + px(space::XS), y),
                (rect.size.width - px(space::SM), row_h),
            );
            let hit = Hit::Menu(action);
            self.hits.push((row, hit));
            let (label, checked, note) = self.menu_label(action, page);
            let note_w =
                note.map_or(0.0, |n| pen.text.shape_line(n, &note_font).width + px(LABEL_END));
            let spec = ds::CheckRowSpec::new(label, checked == Some(true), self.hover == Some(hit))
                .active(self.menu_at == Some(i))
                .untinted()
                .plain_label()
                .radius(radius::SM)
                .hover_fill(p.hover_background)
                .trailing(LABEL_END + note_w / ds.scale);
            ds::check_row(&mut Pen { layer, text: pen.text, icons, ds }, row, spec);
            if let Some(note) = note {
                let nb = ds::optical_baseline(row.min_y(), row_h, &note_font);
                super::table::right_text(
                    (layer, pen.text),
                    (note, &note_font, p.text_muted),
                    (row.max_x() - px(NOTE_RIGHT), nb),
                );
            }
            y += row_h;
        }
    }
}

/// What the menu hangs under: the button it was opened from, else its bar's place (the
/// columns' chooser for its menu, the toolbar for the others).
fn popover_anchor((popover, anchor): (Popover, Rect), page: &PageLayout) -> Rect {
    if anchor.size.width > 0.0 {
        return anchor;
    }
    match popover {
        Popover::Columns => page.chooser.unwrap_or(page.toolbar),
        _ => page.toolbar,
    }
}
