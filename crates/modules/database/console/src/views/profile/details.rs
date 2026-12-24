//! What the profile's details say ([`sections`]): of the step chosen — its operation, its
//! object, its conditions (as SQL, one a line, with their kind), estimated against real (rows,
//! loops, times per loop and in all, cost, width), its I/O, its memory and disk, its workers
//! (a row each), its output (`VERBOSE`), what's specific to its engine (each extra by group,
//! its label, value and unit) and its problems; with none chosen, the statement's own
//! (the engine, planning, execution, JIT, triggers, settings, counters, its extras and the
//! notes). Only the sections with something in them; each value with its raw form in a
//! tooltip, and copied as it's shown.

mod lines;
use database::profile::derive::ProfileReport;
use database::profile::extra::{Extra, ExtraValue, Unit};
use database::profile::node::{Io, NodeId, ObjectKind, Storage};
use database::profile::rules::Finding;
use database::profile::{ProfileDepth, Quantity};
pub(crate) use lines::*;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::profile::analysis;
use crate::profile::figures::{self, level};
use crate::profile::tree::op_kind_text;
use ui_components::Level;

/// Where a press on the details falls.
#[derive(Debug, Clone, PartialEq)]
pub enum DetailHit {
    /// A value (copied when clicked).
    Value(String),
    /// A problem of the step: its finding.
    Problem(usize),
}

/// The details' list: its sections drawn, scrolled, their values' tooltips.
#[derive(Debug, Default)]
pub struct DetailsList {
    pub scroll: f32,
    bar: ui_components::EdgeScrollbar,
    hits: Vec<(kernel::Rect, DetailHit, Option<String>)>,
    pub hover: Option<usize>,
    area: kernel::Rect,
    content: f32,
}

/// Sizes (logical pixels).
const HEAD_H: f32 = 28.0;
const ROW_H: f32 = 22.0;
/// A line under the mouse: the text's alpha over a value's, its severity's over a problem's,
/// and its corners (logical pixels).
const LINE_HOVER: f32 = 0.05;
const PROBLEM_HOVER: f32 = 0.08;
const LINE_RADIUS: f32 = 4.0;
/// The details (logical pixels): a lit row's lead before its text, a compared cell's end, a
/// problem's icon and its text's start, a section's head (its text below the top, its count
/// nudged down).
const LIT_LEAD: f32 = 6.0;
const CELL_END: f32 = 6.0;
const PROBLEM_ICON: f32 = 13.0;
const PROBLEM_TEXT_X: f32 = 20.0;
const HEAD_TOP: f32 = 6.0;
const HEAD_COUNT_NUDGE: f32 = 3.0;

impl DetailsList {
    pub fn hit(&self, p: kernel::Point) -> Option<DetailHit> {
        if !self.area.contains(p) {
            return None;
        }
        self.hits.iter().find(|(r, ..)| r.contains(p)).map(|(_, h, _)| h.clone())
    }

    pub fn tooltip_at(&self, p: kernel::Point) -> Option<ui_components::Tip> {
        if !self.area.contains(p) {
            return None;
        }
        let (r, _, tip) = self.hits.iter().find(|(r, ..)| r.contains(p))?;
        Some(ui_components::Tip::new(*r, tip.clone()?))
    }

    /// The mouse at `p`: the row under it lit (its scrollbar is the view's control).
    pub fn hover(&mut self, p: kernel::Point) -> bool {
        let at = if self.area.contains(p) {
            self.hits.iter().position(|(r, ..)| r.contains(p))
        } else {
            None
        };
        let changed = at != self.hover;
        self.hover = at;
        changed
    }

    /// Its scrollbar and the offset it moves, as a control of the view's.
    pub fn thumb(&mut self) -> ui_components::control::Thumb<'_> {
        ui_components::control::Thumb { bar: &mut self.bar, offset: &mut self.scroll }
    }

    pub fn scroll_by(&mut self, dy: f32) -> bool {
        let before = self.scroll;
        let max = (self.content - self.area.size.height).max(0.0);
        self.scroll = (self.scroll + dy).clamp(0.0, max);
        self.scroll != before
    }

    /// How tall `sections` are drawn (physical pixels).
    pub fn height_of(sections: &[Section], scale: f32) -> f32 {
        let px = |v: f32| (v * scale).round();
        sections.iter().map(|s| px(HEAD_H) + px(ROW_H) * s.lines.len() as f32).sum::<f32>()
            + px(space::SM)
    }

    pub fn paint(
        &mut self,
        painter: ui_components::Painter<'_>,
        (scale, area): (f32, kernel::Rect),
        sections: &[Section],
    ) {
        let ui_components::Painter { text, scene, palette, icons } = painter;
        use kernel::Rect;
        use ui_components::ds::{self, Ctx};

        let p = palette;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.area = area;
        self.hits.clear();
        self.content = Self::height_of(sections, scale);
        self.scroll = self.scroll.clamp(0.0, (self.content - area.size.height).max(0.0));
        let layer = scene.push_layer(Some(area));
        let pad = px(space::MD);
        let (x0, x1) = (area.min_x() + pad, area.max_x() - pad);
        let label_w = ((x1 - x0) * 0.42).round();
        let mut y = area.min_y() - self.scroll;
        let mut index = 0usize;
        for section in sections {
            if y + px(HEAD_H) >= area.min_y() && y <= area.max_y() {
                paint_section_head((layer, text, &ds), &section.title, (x0, x1, y));
            }
            y += px(HEAD_H);
            for line in &section.lines {
                let row = Rect::new((area.min_x(), y.round()), (area.size.width, px(ROW_H)));
                let visible = row.max_y() >= area.min_y() && row.min_y() <= area.max_y();
                let mut pen = ds::Pen { layer, text, icons, ds: &ds };
                self.paint_line(&mut pen, (line, row, visible, index), (x0, x1, label_w));
                index += 1;
                y += px(ROW_H);
            }
        }
        self.bar.paint(scene, (p, scale), (area, self.content, self.scroll));
    }

    /// A line of the details in `row` (drawn only while `visible`): a value (SQL colored), an
    /// estimate beside what ran, a problem; each kept as a hit (its full text, its tooltip).
    fn paint_line(
        &mut self,
        pen: &mut ui_components::ds::Pen<'_, '_>,
        (line, row, visible, index): (&Line, kernel::Rect, bool, usize),
        (x0, x1, label_w): (f32, f32, f32),
    ) {
        use ui_components::ds;
        let font = pen.ds.ui_font(type_scale::SECONDARY);
        let base = ds::optical_baseline(row.min_y(), row.size.height, &font);
        match line {
            Line::Value { label, value, tip, code: is_code } => {
                if visible {
                    paint_value(
                        pen,
                        (row, (base, label_w, self.hover == Some(index)), (x0, x1)),
                        (label, value, *is_code),
                    );
                }
                let full = if value.is_empty() { label.clone() } else { value.clone() };
                let tip = tip.clone().or_else(|| (full.chars().count() > 28).then(|| full.clone()));
                self.hits.push((row, DetailHit::Value(full), tip));
            }
            Line::Compare { label, estimated, actual, head: is_head } => {
                if visible {
                    paint_compare(
                        pen,
                        (base, label_w, (x0, x1)),
                        (label, (estimated, actual), *is_head),
                    );
                }
                self.hits.push((
                    row,
                    DetailHit::Value(format!("{label}\t{estimated}\t{actual}")),
                    None,
                ));
            }
            Line::Problem { level: l, title, finding } => {
                if visible {
                    let hovered = self.hover == Some(index);
                    paint_problem(pen, (row, (base, hovered), (x0, x1)), (*l, title));
                }
                self.hits.push((row, DetailHit::Problem(*finding), None));
            }
        }
    }
}

/// A value's line: its label muted, its value (SQL colored), lit under the mouse.
fn paint_value(
    pen: &mut ui_components::ds::Pen<'_, '_>,
    (row, (base, label_w, hovered), (x0, x1)): (kernel::Rect, (f32, f32, bool), (f32, f32)),
    (label, value, is_code): (&str, &str, bool),
) {
    use kernel::Rect;
    use ui_components::ds;
    use ui_kit::draw_text;
    let p = pen.ds.palette;
    let px = |v: f32| pen.ds.px(v);
    let font = pen.ds.ui_font(type_scale::SECONDARY);
    let code = pen.ds.code_font(-1.5);
    let lit =
        Rect::new((x0 - px(LIT_LEAD), row.min_y()), (x1 - x0 + px(space::MD), row.size.height));
    ds::RowHighlight::new(false, hovered && !value.is_empty())
        .hover(ds::HoverFill::Faint(LINE_HOVER))
        .radius(LINE_RADIUS)
        .paint(pen.layer, pen.ds, lit);
    let shown = ds::ellipsize(pen.text, (label, &font), label_w - px(space::SM));
    let shaped = pen.text.shape_line(&shown, &font);
    draw_text(pen.layer, (&shaped, (x0.round(), base), p.text_muted));
    let vx = x0 + label_w;
    if is_code {
        let one = kernel::text::one_line(value).into_owned();
        let metrics = pen.text.metrics(&code);
        ui_components::code_tokens::draw_code(
            pen.layer,
            pen.text,
            ui_components::CodeLine {
                source: &one,
                extension: "sql",
                font: &code,
                x: vx,
                baseline: ui_kit::centered_baseline(row.min_y(), row.size.height, &metrics),
                palette: p,
                max_x: x1,
            },
        );
    } else {
        let shown = ds::ellipsize(pen.text, (value, &font), x1 - vx);
        let shaped = pen.text.shape_line(&shown, &font);
        draw_text(pen.layer, (&shaped, (vx.round(), base), p.text));
    }
}

/// An estimate beside what ran: its label, the two values right-aligned in their columns
/// (a head's muted, in capitals' font).
fn paint_compare(
    pen: &mut ui_components::ds::Pen<'_, '_>,
    (base, label_w, (x0, x1)): (f32, f32, (f32, f32)),
    (label, (estimated, actual), is_head): (&str, (&String, &String), bool),
) {
    use ui_components::ds;
    use ui_kit::draw_text;
    let p = pen.ds.palette;
    let px = |v: f32| pen.ds.px(v);
    let font = pen.ds.ui_font(type_scale::SECONDARY);
    let head = pen.ds.ui_font(type_scale::LABEL).with_weight(text_layout::Font::SEMIBOLD);
    let f = if is_head { &head } else { &font };
    let col = (x1 - x0 - label_w) / 2.0;
    let color = if is_head { p.text_muted } else { p.text };
    let shaped = pen.text.shape_line(label, f);
    draw_text(pen.layer, (&shaped, (x0.round(), base), p.text_muted));
    for (i, v) in [estimated, actual].into_iter().enumerate() {
        let shown = ds::ellipsize(pen.text, (v, f), col - px(CELL_END));
        let shaped = pen.text.shape_line(&shown, f);
        let right = x0 + label_w + col * (i as f32 + 1.0);
        draw_text(
            pen.layer,
            (
                &shaped,
                ((right - shaped.width).round(), base),
                if i == 1 && !is_head { p.text } else { color },
            ),
        );
    }
}

/// A problem's line: its severity's icon, its title, lit in its color under the mouse.
fn paint_problem(
    pen: &mut ui_components::ds::Pen<'_, '_>,
    (row, (base, hovered), (x0, x1)): (kernel::Rect, (f32, bool), (f32, f32)),
    (l, title): (Level, &str),
) {
    use kernel::Rect;
    use ui_components::ds;
    use ui_kit::{draw_icon, draw_text};
    let p = pen.ds.palette;
    let px = |v: f32| pen.ds.px(v);
    let font = pen.ds.ui_font(type_scale::SECONDARY);
    let lit =
        Rect::new((x0 - px(LIT_LEAD), row.min_y()), (x1 - x0 + px(space::MD), row.size.height));
    let tint = l.color(p).with_alpha(PROBLEM_HOVER);
    ds::RowHighlight::new(false, hovered)
        .hover(ds::HoverFill::Color(tint))
        .radius(LINE_RADIUS)
        .paint(pen.layer, pen.ds, lit);
    if let Some(id) = pen.icons.id(l.icon()) {
        let s = px(PROBLEM_ICON);
        draw_icon(
            (pen.layer, pen.icons),
            (
                id,
                Rect::new(
                    (x0.round(), (row.min_y() + (row.size.height - s) / 2.0).round()),
                    (s, s),
                ),
                l.color(p),
            ),
        );
    }
    let shown = ds::ellipsize(pen.text, (title, &font), x1 - x0 - px(PROBLEM_TEXT_X));
    let shaped = pen.text.shape_line(&shown, &font);
    draw_text(pen.layer, (&shaped, ((x0 + px(PROBLEM_TEXT_X)).round(), base), p.text));
}

/// A section's head at `y`: its title in capitals, a line after it to the right.
fn paint_section_head(
    (layer, text, ds): (
        &mut render_api::Layer,
        &mut text_layout::TextSystem,
        &ui_components::ds::Ctx<'_>,
    ),
    title: &str,
    (x0, x1, y): (f32, f32, f32),
) {
    use ui_components::ds;
    use ui_kit::draw_text;
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let head = ds.ui_font(type_scale::LABEL).with_weight(text_layout::Font::SEMIBOLD);
    let title = title.to_uppercase();
    let shaped = text.shape_line(&title, &head);
    draw_text(
        layer,
        (
            &shaped,
            (x0.round(), ds::optical_baseline(y + px(HEAD_TOP), px(HEAD_H) - px(HEAD_TOP), &head)),
            p.text_muted,
        ),
    );
    ds::Divider::across(
        ((x0 + shaped.width + px(space::SM)).round(), x1),
        (y + px(HEAD_H) / 2.0 + px(HEAD_COUNT_NUDGE)).round(),
    )
    .paint((layer, ds));
}

#[cfg(test)]
#[path = "../../../tests/unit/views/profile/details.rs"]
mod tests;
