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
            + px(8.0)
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
        use ui_kit::{draw_icon, draw_text};
        let p = palette;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.area = area;
        self.hits.clear();
        self.content = Self::height_of(sections, scale);
        self.scroll = self.scroll.clamp(0.0, (self.content - area.size.height).max(0.0));
        let layer = scene.push_layer(Some(area));
        let head = ds.ui_font(-1.5).with_weight(text_layout::Font::SEMIBOLD);
        let font = ds.ui_font(-1.0);
        let code = ds.code_font(-1.5);
        let pad = px(12.0);
        let (x0, x1) = (area.min_x() + pad, area.max_x() - pad);
        let label_w = ((x1 - x0) * 0.42).round();
        let mut y = area.min_y() - self.scroll;
        let mut index = 0usize;
        for section in sections {
            if y + px(HEAD_H) >= area.min_y() && y <= area.max_y() {
                let title = section.title.to_uppercase();
                let shaped = text.shape_line(&title, &head);
                draw_text(
                    layer,
                    (
                        &shaped,
                        (
                            x0.round(),
                            ds::optical_baseline(y + px(6.0), px(HEAD_H) - px(6.0), &head),
                        ),
                        p.text_muted,
                    ),
                );
                ds::divider(
                    (layer, &ds),
                    ((x0 + shaped.width + px(8.0)).round(), x1),
                    (y + px(HEAD_H) / 2.0 + px(3.0)).round(),
                );
            }
            y += px(HEAD_H);
            for line in &section.lines {
                let row = Rect::new((area.min_x(), y.round()), (area.size.width, px(ROW_H)));
                let visible = row.max_y() >= area.min_y() && row.min_y() <= area.max_y();
                let base = ds::optical_baseline(row.min_y(), row.size.height, &font);
                match line {
                    Line::Value { label, value, tip, code: is_code } => {
                        if visible {
                            let lit = Rect::new(
                                (x0 - px(6.0), row.min_y()),
                                (x1 - x0 + px(12.0), row.size.height),
                            );
                            ds::RowHighlight::new(
                                false,
                                self.hover == Some(index) && !value.is_empty(),
                            )
                            .hover(ds::HoverFill::Faint(LINE_HOVER))
                            .radius(LINE_RADIUS)
                            .paint(layer, &ds, lit);
                            let shown = ds::ellipsize(text, (label, &font), label_w - px(8.0));
                            let shaped = text.shape_line(&shown, &font);
                            draw_text(layer, (&shaped, (x0.round(), base), p.text_muted));
                            let vx = x0 + label_w;
                            if *is_code {
                                let one = kernel::text::one_line(value).into_owned();
                                let metrics = text.metrics(&code);
                                ui_components::code_tokens::draw_code(
                                    layer,
                                    text,
                                    ui_components::CodeLine {
                                        source: &one,
                                        extension: "sql",
                                        font: &code,
                                        x: vx,
                                        baseline: ui_kit::centered_baseline(
                                            row.min_y(),
                                            row.size.height,
                                            &metrics,
                                        ),
                                        palette: p,
                                        max_x: x1,
                                    },
                                );
                            } else {
                                let shown = ds::ellipsize(text, (value, &font), x1 - vx);
                                let shaped = text.shape_line(&shown, &font);
                                draw_text(layer, (&shaped, (vx.round(), base), p.text));
                            }
                        }
                        let full = if value.is_empty() { label.clone() } else { value.clone() };
                        let tip = tip
                            .clone()
                            .or_else(|| (full.chars().count() > 28).then(|| full.clone()));
                        self.hits.push((row, DetailHit::Value(full), tip));
                    }
                    Line::Compare { label, estimated, actual, head: is_head } => {
                        if visible {
                            let f = if *is_head { &head } else { &font };
                            let col = (x1 - x0 - label_w) / 2.0;
                            let color = if *is_head { p.text_muted } else { p.text };
                            let shaped = text.shape_line(label, f);
                            draw_text(layer, (&shaped, (x0.round(), base), p.text_muted));
                            for (i, v) in [estimated, actual].into_iter().enumerate() {
                                let shown = ds::ellipsize(text, (v, f), col - px(6.0));
                                let shaped = text.shape_line(&shown, f);
                                let right = x0 + label_w + col * (i as f32 + 1.0);
                                draw_text(
                                    layer,
                                    (
                                        &shaped,
                                        ((right - shaped.width).round(), base),
                                        if i == 1 && !*is_head { p.text } else { color },
                                    ),
                                );
                            }
                        }
                        self.hits.push((
                            row,
                            DetailHit::Value(format!("{label}\t{estimated}\t{actual}")),
                            None,
                        ));
                    }
                    Line::Problem { level: l, title, finding } => {
                        if visible {
                            let lit = Rect::new(
                                (x0 - px(6.0), row.min_y()),
                                (x1 - x0 + px(12.0), row.size.height),
                            );
                            let tint = l.color(p).with_alpha(PROBLEM_HOVER);
                            ds::RowHighlight::new(false, self.hover == Some(index))
                                .hover(ds::HoverFill::Color(tint))
                                .radius(LINE_RADIUS)
                                .paint(layer, &ds, lit);
                            if let Some(id) = icons.id(l.icon()) {
                                let s = px(13.0);
                                draw_icon(
                                    (layer, icons),
                                    (
                                        id,
                                        Rect::new(
                                            (
                                                x0.round(),
                                                (row.min_y() + (row.size.height - s) / 2.0).round(),
                                            ),
                                            (s, s),
                                        ),
                                        l.color(p),
                                    ),
                                );
                            }
                            let shown = ds::ellipsize(text, (title, &font), x1 - x0 - px(20.0));
                            let shaped = text.shape_line(&shown, &font);
                            draw_text(layer, (&shaped, ((x0 + px(20.0)).round(), base), p.text));
                        }
                        self.hits.push((row, DetailHit::Problem(*finding), None));
                    }
                }
                index += 1;
                y += px(ROW_H);
            }
        }
        self.bar.paint(scene, (p, scale), (area, self.content, self.scroll));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/profile/details.rs"]
mod tests;
