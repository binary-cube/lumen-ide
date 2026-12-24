//! The parts' table: grouped (the groups fold, their totals on their header), virtualized
//! (only the rows in view are drawn: they're all as tall), its columns as the layout fitted
//! them under their headers (a click sorts; an edge between two is dragged to resize the
//! column on its left, double-clicked to fit it; the "⋯" at the end chooses them), a part's
//! programs under it once opened, the operations with their progress — or, on a narrow
//! page, a list of two-line or one-line rows. Its empty states: gathering (the first look),
//! nothing matching the filter (with "Clear the filter"), paused (a band with "Resume").

mod paint;

use kernel::{Rect, Rgba};
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_components::charts::spark::{Samples, Style, sparkline};
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Tone, radius};
use ui_components::tree;
use ui_kit::draw_text;
use workbench_model::Outcome;
use workbench_model::resources::{
    APP, INDEXING, LANGUAGE_SERVERS, MODULES, PROGRAMS, SERVICES, TERMINALS,
};

use super::{Focus, Hit, Popover, TaskManager, column_of, summary};
use crate::collector::{Line, Metric};
use crate::model::format::kind_icon;
use crate::model::{Column, Item, OperationRow, PartTexts, ProcessTexts, ViewModel};
use crate::views::layout::{ColumnId, ListMode, PageLayout};

/// The icon of a part's group.
pub(super) fn group_icon(group: &str) -> &'static str {
    match group {
        g if g == APP => "app-window",
        g if g == INDEXING => "index",
        g if g == TERMINALS => "terminal",
        g if g == PROGRAMS => "console",
        g if g == SERVICES => "database",
        g if g == LANGUAGE_SERVERS => "server",
        g if g == MODULES => "modules",
        _ => "cpu",
    }
}

/// The room kept at a row's right end (its scrollbar's) by what's written there.
const EDGE: f32 = 16.0;
/// A row's highlight: the chosen one's accent and edge, the hovered one's text (alphas).
const ROW_SELECTED: f32 = 0.12;
const ROW_EDGE: f32 = 0.55;
const ROW_HOVER: f32 = 0.05;
/// The cells' fine bars: their track (the text's alpha), their corners (logical pixels).
const TRACK_ALPHA: f32 = 0.07;
const BAR_RADIUS: f32 = 1.0;
/// A part's CPU bar and a process's (fainter, without a track): the fill's alpha.
const PART_CPU_ALPHA: f32 = 0.7;
const PROCESS_CPU_ALPHA: f32 = 0.45;
/// An operation's bar while it runs, and once it's settled: the fill's alpha.
const RUNNING_ALPHA: f32 = 0.9;
const SETTLED_ALPHA: f32 = 0.45;

/// How near a column's edge the mouse resizes it (logical pixels, each side).
pub(super) const GRIP: f32 = 4.0;
/// The room besides its name a part's row and a process's take (logical pixels); a row's
/// ground inset in it; a cell with nothing to say (of the muted color).
const PART_TEXT_ROOM: f32 = 40.0;
const PROCESS_TEXT_ROOM: f32 = 36.0;
const ROW_INSET: f32 = 1.0;
const NONE_INK: f32 = 0.6;

/// A row's place and what it may draw over.
struct RowArea {
    rect: Rect,
    /// The rows' visible area (a row's clicks stop at its edges).
    clip: Rect,
    item: usize,
}

impl TaskManager {
    /// The width `column` needs for its content as the rows draw it (physical pixels;
    /// `None`: one with no text to fit, back to its spec's width): the names from their
    /// place in the row, the numbers' widest (already measured), the projects' names.
    pub(super) fn content_width(
        &self,
        (text, ds): (&mut TextSystem, &Ctx<'_>),
        model: &ViewModel,
        column: ColumnId,
    ) -> Option<f32> {
        let px = |v: f32| ds.px(v);
        let widest = match column {
            ColumnId::Name => {
                // From the column's left (the rows' inset): a part's chevron and icon, a
                // program's guide.
                let (part, program) = (ds.ui_font(type_scale::FIELD), ds.code_font(-1.5));
                model
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Part { index, .. } => {
                            let name = &model.frame.lines[*index].name;
                            Some(px(PART_TEXT_ROOM) + text.shape_line(name, &part).width)
                        }
                        Item::Process { texts, .. } => Some(
                            px(PROCESS_TEXT_ROOM) + text.shape_line(&texts.name, &program).width,
                        ),
                        Item::Group { .. } | Item::Operation(_) => None,
                    })
                    .fold(0.0_f32, f32::max)
            }
            ColumnId::Project => {
                let small = ds.ui_font(type_scale::SECONDARY);
                let dash = text.shape_line("—", &small).width;
                model
                    .frame
                    .projects
                    .iter()
                    .map(|pr| text.shape_line(&pr.name, &small).width)
                    .fold(dash, f32::max)
            }
            c if c.numeric() => {
                let w = self.texts.widths[c.index()];
                if w > 0.0 { w + px(space::MD) } else { 0.0 }
            }
            _ => 0.0,
        };
        (widest > 0.0).then(|| (widest + px(space::XS)).ceil())
    }

    /// A row's hit, only its part inside the rows' area.
    fn push_row_hit(&mut self, area: &RowArea, hit: Hit) {
        if let Some(r) = area.rect.intersect(&area.clip) {
            self.hits.push((r, hit));
        }
    }

    /// A row lit: selected (the accent, its edge), under the mouse, or the keys' (its edge
    /// their ring: one outline).
    fn row_background(&self, (layer, ds): (&mut Layer, &Ctx<'_>), area: &RowArea, selected: bool) {
        let p = ds.palette;
        let r = inset(area.rect, ds.px(ROW_INSET));
        let hovered = self.hover == Some(Hit::Row(area.item));
        let lit = ds::RowHighlight::new(selected, hovered)
            .radius(radius::SM)
            .selected_alpha(ROW_SELECTED)
            .hover(ds::HoverFill::Faint(ROW_HOVER));
        let lit = if selected { lit.outline(p.accent.with_alpha(ROW_EDGE)) } else { lit };
        let lit = lit.keyed(self.takes_keys(area.item));
        lit.paint(layer, ds, r);
    }

    /// The keys are on row `item` this frame: it draws their ring as its own edge (a line, as
    /// a row's: `RowHighlight::keyed`), told so no ring is drawn around it too. Every kind of
    /// row asks here — a part's, a program's, an operation's, a group's header.
    pub(super) fn takes_keys(&self, item: usize) -> bool {
        let keyed = self.ringed_row == Some(item);
        if keyed {
            self.keys_ring.shown();
        }
        keyed
    }
}

/// A part's row as drawn.
struct PartRow<'a> {
    line: &'a Line,
    texts: &'a PartTexts,
    others: &'a str,
    /// The busiest part's CPU (the cells' bars are its share).
    highest: f32,
    trend: Option<Samples<'a>>,
    generation: u64,
    slots: usize,
    /// Its place among the rows in view (its trend's plot).
    slot: usize,
}

/// A CPU cell's fine bar: `share` of the busiest, at least a line wide.
fn cpu_bar(share: f32, p: &ui_components::Palette) -> ds::ProgressBar<'static> {
    ds::ProgressBar::of(share)
        .color(summary::color(p, Metric::Cpu))
        .min_fill(1.0)
        .radius(BAR_RADIUS)
}

fn inset(r: Rect, by: f32) -> Rect {
    Rect::new((r.min_x(), r.min_y() + by), (r.size.width, (r.size.height - 2.0 * by).max(0.0)))
}

/// `value` ending at `right`.
pub(super) fn right_text(
    (layer, text): (&mut Layer, &mut TextSystem),
    (value, font, color): (&str, &Font, Rgba),
    (right, base): (f32, f32),
) {
    let shaped = text.shape_line(value, font);
    draw_text(layer, (&shaped, ((right - shaped.width).round(), base), color));
}

/// A number's cell (a dash when not known; hot ones in the warning color).
fn cell(
    pen: &mut Pen<'_, '_>,
    (value, font, p, hot): (Option<&str>, &Font, &ui_components::Palette, bool),
    (right, base): (f32, f32),
) {
    let color = match value {
        None => p.text_muted.with_alpha(NONE_INK),
        Some(_) if hot => p.warning,
        Some(_) => p.text,
    };
    right_text((pen.layer, pen.text), (value.unwrap_or("—"), font, color), (right, base));
}

/// A bar's quiet icon button (the shared ghost one): muted at rest, lit under the mouse,
/// in the accent while on.
pub(super) fn quiet_icon(icon: &str) -> ButtonSpec<'_> {
    ButtonSpec::new(ButtonKind::Ghost).icon(icon).rest_tone(Tone::Neutral)
}
