//! The selected file's changes: read in the background, painted hunk by hunk.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

pub(crate) use crate::application::diff::{DiffRow, FileDiff};

impl CommitView {
    /// The selected file's changes in `area`, hunk by hunk.
    pub(super) fn paint_diff(&mut self, pen: &mut ScenePen<'_, '_>, card: Rect) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        let px = |v: f32| ds.px(v);
        let p = ds.palette;
        let layer = scene.push_layer(Some(card));
        let title =
            self.selected().as_ref().map_or_else(|| t("git.changes_tab"), |(f, _)| f.clone());
        let area = paint_card(&mut Pen { layer, text, icons, ds }, card, (&title, px(space::MD)));
        // Above the card's rounded corners: no row reaches them.
        let area = Rect::new(
            (area.min_x(), area.min_y()),
            (area.size.width, (area.size.height - px(CARD_FOOT)).max(0.0)),
        );
        self.panes[DIFF] = area;
        // Its own handle on the changes (the model keeps them): the view is painted meanwhile.
        let Some(diff) = self.staging.model().diff.get().clone() else {
            ds::empty_state(
                &mut Pen { layer, text, icons, ds },
                area,
                (&t("git.select_file"), None),
            );
            return;
        };
        if diff.rows.is_empty() {
            ds::empty_state(&mut Pen { layer, text, icons, ds }, area, (&t("git.no_diff"), None));
            return;
        }
        let row_h = px(LINE_H);
        let code = ds.code_font(-1.0);
        let small = ds.ui_font(type_scale::LABEL);
        let number_w = px(NUMBER_W);
        let (mut widest, right_edge) = (0.0_f32, area.max_x() - px(GUTTER_PAD));
        // Lines wrapping: at the code's width (a column kept for the wrap's mark).
        let column = text.shape_line("0", &code).width;
        let code_from = area.min_x() + px(GUTTER_PAD) + 2.0 * number_w + px(CODE_GAP);
        let columns = if self.wrap {
            (((right_edge - code_from) / column.max(1.0)).floor() as usize).saturating_sub(1)
        } else {
            0
        };
        self.settle_wrap(&diff, (columns, row_h, area.size.height));
        let wrap = &self.code.wrap;
        let content = wrap.total(diff.rows.len()) as f32 * row_h;
        self.scrolls[DIFF] = self.scrolls[DIFF].min((content - area.size.height).max(0.0));
        let scroll = self.scrolls[DIFF];
        let (first, _) = wrap.at((scroll / row_h) as u32);
        let bottom = scroll + area.size.height;
        let count =
            (first..diff.rows.len()).take_while(|&r| wrap.first(r) as f32 * row_h < bottom).count()
                + 1;
        let rows = scene.push_layer(Some(area));
        let mut bands = Vec::new();
        for (at, row) in diff.rows.iter().enumerate().skip(first).take(count) {
            let y = area.min_y() + self.code.wrap.first(at) as f32 * row_h - scroll;
            let height = self.code.wrap.rows(at) as f32 * row_h;
            let band = Rect::new((area.min_x(), y), (area.size.width, height));
            match *row {
                DiffRow::Hunk(h) => self.paint_hunk_header(
                    &mut Pen { layer: rows, text, icons, ds },
                    (band, &small),
                    (&diff, h),
                ),
                DiffRow::Line(h, l) => {
                    let place = DiffPlace { area, row_h, number_w, right_edge, scroll };
                    let pen = &mut Pen { layer: rows, text, icons, ds };
                    let end =
                        self.paint_diff_line((pen, &mut bands), (&diff, (h, l), at), (band, place));
                    widest = widest.max(end);
                }
            }
        }
        self.diff_overflow = widest.max(0.0);
        self.diff_x = self.diff_x.min(self.diff_overflow);
        self.bars[DIFF].set_auto_hiding(true);
        self.bars[DIFF].paint(scene, (p, ds.scale), (area, content, scroll));
    }

    /// The diff's wrapping at `columns` (none: 0): the rows shown wrapped for real (a long
    /// diff at a new width: only these, `height` tall), the row at the top kept where it is
    /// unless the thumb is held.
    fn settle_wrap(&mut self, diff: &FileDiff, (columns, row_h, height): (usize, f32, f32)) {
        self.code.wrap.refresh(diff, columns);
        if self.code.wrap.on() {
            self.diff_x = 0.0;
            let top = (self.scrolls[DIFF] / row_h).floor().max(0.0) as u32;
            let screen = (height / row_h).ceil() as u32 + 1;
            let moved = self.code.wrap.settle_shown(diff, (top, screen));
            if moved != 0 && !self.bars[DIFF].is_dragging() {
                self.scrolls[DIFF] = (self.scrolls[DIFF] + moved as f32 * row_h).max(0.0).round();
            }
        }
    }

    /// Line `l` of hunk `h` (row `at` of the diff) in `band`: its tint (deeper when chosen,
    /// with the accent's edge; its numbers choosing it when lines can be staged one by one),
    /// its numbers, its sign, its selection, its code in its colors, wrapped. How far past
    /// the right edge it went.
    fn paint_diff_line(
        &mut self,
        (pen, bands): (&mut Pen<'_, '_>, &mut Vec<Rect>),
        (diff, (h, l), at): (&FileDiff, (usize, usize), usize),
        (band, place): (Rect, DiffPlace),
    ) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let DiffPlace { area, row_h, number_w, right_edge, scroll } = place;
        let code = ds.code_font(-1.0);
        let y = band.min_y();
        let line = &diff.hunks[h].lines[l];
        let (tint, sign) = match line.kind {
            LineKind::Context => (None, " "),
            LineKind::Added => (Some(p.vcs_added), "+"),
            LineKind::Removed => (Some(p.danger), "-"),
        };
        if let Some(tint) = tint {
            let chosen = self.lines.contains(&(h, l));
            pen.layer.quad(Quad::filled(band, tint.with_alpha(if chosen { 0.34 } else { 0.13 })));
            if chosen {
                let edge =
                    Rect::new((band.min_x(), band.min_y()), (px(CHANGE_EDGE_W), band.size.height));
                pen.layer.quad(Quad::filled(edge, p.accent));
            }
            if diff.partial {
                // The numbers choose the line; the code is for selecting text.
                let gutter = Rect::new(
                    (band.min_x(), band.min_y()),
                    (px(GUTTER_PAD) + 2.0 * number_w + px(CODE_GAP), band.size.height),
                );
                let visible = gutter.intersect(&area).unwrap_or_default();
                self.hits.push((visible, Hit::Line(h, l)));
            }
        }
        let baseline = ds::optical_baseline(y, row_h, &code);
        let mut x = area.min_x() + px(GUTTER_PAD);
        for number in [line.old, line.new] {
            if let Some(number) = number {
                let shaped = pen.text.shape_line(&number.to_string(), &code);
                let right = x + number_w - shaped.width - px(NUMBER_PAD);
                draw_text(pen.layer, (&shaped, (right, baseline), p.text_muted));
            }
            x += number_w;
        }
        let shaped = pen.text.shape_line(sign, &code);
        draw_text(pen.layer, (&shaped, (x, baseline), tint.unwrap_or(p.text_muted)));
        let clean = line.text.trim_end_matches(['\n', '\r']);
        let plain = [(0..clean.len(), None)];
        let pieces = diff.colors.get(h).and_then(|lines| lines.get(l));
        let pieces = pieces.filter(|c| !c.is_empty()).map_or(&plain[..], Vec::as_slice);
        let code_left = x + px(CODE_GAP);
        self.code.place(text_selection::CodeArea {
            area,
            left: code_left,
            row_h,
            column: pen.text.shape_line("0", &code).width,
            scroll,
            sideways: self.diff_x,
        });
        let width = clean_columns(line);
        self.code.bands((at, width), (code_left, right_edge), bands);
        for rect in bands.iter() {
            pen.layer.quad(Quad::filled(*rect, p.accent.with_alpha(FOUND_FILL)));
        }
        // Its rows (one, unless it wraps), each its columns' share of the pieces.
        let parts = self.code.wrap.parts(at, width);
        let lines = CodeLines { left: code_left, right: right_edge, baseline, row_h };
        let end = paint_code_pieces(pen, (clean, pieces, &parts), (lines, self.diff_x));
        end + self.diff_x - right_edge
    }

    /// Hunk `h`'s header in `band`: the lines it covers and what can be done with it.
    pub(super) fn paint_hunk_header(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (band, font): (Rect, &Font),
        (diff, h): (&FileDiff, usize),
    ) {
        let (icons, ds) = (pen.icons, pen.ds);
        let px = |v: f32| ds.px(v);
        let p = ds.palette;
        pen.layer.quad(Quad::filled(band, p.text.with_alpha(HUNK_FILL)));
        let (from, to) = diff.hunks[h].shown_lines();
        let title =
            tr!("git.hunk_title", number = (h + 1) as i64, from = from as i64, to = to as i64);
        let shaped = pen.text.shape_line(&title, font);
        let baseline = ds::optical_baseline(band.min_y(), band.size.height, font);
        draw_text(pen.layer, (&shaped, (band.min_x() + px(HUNK_PAD), baseline), p.text_muted));
        if !diff.partial {
            return;
        }
        let mut right = band.max_x() - px(HUNK_PAD);
        let size = px(HUNK_ICON);
        let mut link = |view: &mut Self, label: String, icon: &str, hit: Hit, color: Rgba| {
            let shaped = pen.text.shape_line(&label, font);
            right -= shaped.width;
            draw_text(pen.layer, (&shaped, (right, baseline), color));
            let icon_x = right - px(HUNK_ICON_GAP) - size;
            if let Some(id) = icons.id(icon) {
                let top = band.min_y() + (band.size.height - size) / 2.0;
                ui_kit::draw_icon(
                    (pen.layer, icons),
                    (id, Rect::new((icon_x, top), (size, size)), color),
                );
            }
            let width = shaped.width + size + px(HUNK_BUTTON_ROOM);
            view.hits.push((
                Rect::new((icon_x - px(space::XS), band.min_y()), (width, band.size.height)),
                hit,
            ));
            right = icon_x - px(HUNK_BUTTON_GAP);
        };
        let some = self.lines.iter().any(|(hunk, _)| *hunk == h);
        if !diff.staged {
            let label = if some { t("git.discard_lines") } else { t("git.discard_hunk") };
            link(self, label, "trash", Hit::DiscardHunk(h), p.danger);
        }
        let label = match (diff.staged, some) {
            (true, true) => t("git.unstage_lines"),
            (true, false) => t("git.unstage_hunk"),
            (false, true) => t("git.stage_lines"),
            (false, false) => t("git.stage_hunk"),
        };
        let icon = if diff.staged { "minus" } else { "plus" };
        link(self, label, icon, Hit::StageHunk(h), p.accent);
    }

    /// The patch of hunk `i`: its lines chosen, or all of it when none are.
    pub(super) fn hunk_patch(&self, i: usize, reverse: bool) -> Option<String> {
        let diff = self.diff()?;
        let hunk = diff.hunks.get(i)?;
        if !self.lines.iter().any(|(h, _)| *h == i) {
            return Some(hunk.patch(&diff.path));
        }
        Some(hunk.patch_lines(&diff.path, |l| self.lines.contains(&(i, l)), reverse))
    }

    /// A click on a changed line: chosen or not, ⇧ a run of its hunk from the last one clicked.
    pub(super) fn pick_line(&mut self, h: usize, l: usize) {
        let mods = std::mem::take(&mut self.mods);
        match self.line_anchor {
            Some((hunk, from)) if mods.shift && hunk == h => {
                let changed = |at: &usize| {
                    self.diff()
                        .as_ref()
                        .is_some_and(|d| d.hunks[h].lines[*at].kind != LineKind::Context)
                };
                let run: Vec<usize> = (from.min(l)..=from.max(l)).filter(changed).collect();
                self.lines.extend(run.into_iter().map(|at| (h, at)));
            }
            _ => {
                if !self.lines.remove(&(h, l)) {
                    self.lines.insert((h, l));
                }
                self.line_anchor = Some((h, l));
            }
        }
    }

    /// Hunk `i` moved to the other list.
    pub(super) fn toggle_hunk(&mut self, i: usize) {
        let Some(reverse) = self.diff().map(|diff| diff.staged) else { return };
        let Some(patch) = self.hunk_patch(i, reverse) else { return };
        self.act(move |repo| repo.apply_patch(&patch, PatchTarget::Staged, reverse));
    }
}

/// The columns `line` takes when shown.
/// The mark at a wrapped row's end (its line goes on below).
const WRAP_END: &str = "↩";
/// The diff (logical pixels): the room kept above the card's rounded bottom, a line, a line
/// number's column and its inset, the gutter's inset, between the gutter and the code, a
/// change's mark down its line.
const CARD_FOOT: f32 = 10.0;
const LINE_H: f32 = 20.0;
const NUMBER_W: f32 = 38.0;
const NUMBER_PAD: f32 = 6.0;
const GUTTER_PAD: f32 = 6.0;
const CODE_GAP: f32 = 14.0;
const CHANGE_EDGE_W: f32 = 3.0;
/// A hunk's header (logical pixels): its inset, a button's icon, the room after the icon and
/// around the button's label, between its buttons.
const HUNK_PAD: f32 = 10.0;
const HUNK_ICON: f32 = 13.0;
const HUNK_ICON_GAP: f32 = 5.0;
const HUNK_BUTTON_ROOM: f32 = 13.0;
const HUNK_BUTTON_GAP: f32 = 14.0;
/// A hunk header's ground (of the text's color), a search's match (of the accent), the wrap's
/// mark (of the muted color).
const HUNK_FILL: f32 = 0.05;
const FOUND_FILL: f32 = 0.3;
const WRAP_MARK_INK: f32 = 0.6;

fn clean_columns(line: &version_control::staging::DiffLine) -> usize {
    text_selection::columns(line.text.trim_end_matches(['\n', '\r']))
}

/// Where a diff's rows go: their area, their height, a number's column, the code's right
/// edge, the scroll.
#[derive(Clone, Copy)]
struct DiffPlace {
    area: Rect,
    row_h: f32,
    number_w: f32,
    right_edge: f32,
    scroll: f32,
}

/// Where a line's code is drawn: from `left` to `right`, its first row's baseline, a row's
/// height.
#[derive(Clone, Copy)]
struct CodeLines {
    left: f32,
    right: f32,
    baseline: f32,
    row_h: f32,
}

/// A line's code `clean` in its colored `pieces`, cut into its wrapped `parts` (each row its
/// columns' share; the wrap's mark where it goes on below), scrolled sideways by `sideways`.
/// Where its pen ended.
fn paint_code_pieces(
    pen: &mut Pen<'_, '_>,
    (clean, pieces, parts): (&str, &[crate::application::syntax::Piece], &[(usize, usize)]),
    (lines, sideways): (CodeLines, f32),
) -> f32 {
    let ds = pen.ds;
    let (p, px) = (ds.palette, |v: f32| ds.px(v));
    let code = ds.code_font(-1.0);
    let CodeLines { left: code_left, right: right_edge, baseline, row_h } = lines;
    let mut at = code_left - sideways;
    let mut column_at = 0;
    let mut part = 0;
    for (range, capture) in pieces {
        let Some(piece) = clean.get(range.clone()) else { continue };
        let drawn = piece.replace('\t', "    ");
        let color =
            capture.as_deref().and_then(|name| p.syntax.as_ref()?.capture(name)).unwrap_or(p.text);
        let mut rest = drawn.as_str();
        while !rest.is_empty() {
            let end = parts.get(part).map_or(usize::MAX, |(_, end)| *end);
            let room = end.saturating_sub(column_at);
            let cut = rest.char_indices().nth(room).map_or(rest.len(), |(i, _)| i);
            let (now, later) = rest.split_at(cut);
            if !now.is_empty() {
                let shaped = pen.text.shape_line(now, &code);
                let line_y = baseline + part as f32 * row_h;
                ui_kit::draw_text_within(
                    pen.layer,
                    (&shaped, (at, line_y)),
                    (color, (code_left, right_edge)),
                );
                at += shaped.width;
                column_at += now.chars().count();
            }
            rest = later;
            if !rest.is_empty() || (column_at >= end && part + 1 < parts.len()) {
                if part + 1 >= parts.len() {
                    break;
                }
                // The line goes on below: the wrap's mark, then the next row.
                let mark = pen.text.shape_line(WRAP_END, &code);
                let line_y = baseline + part as f32 * row_h;
                let faint = p.text_muted.with_alpha(WRAP_MARK_INK);
                draw_text(pen.layer, (&mark, (at + px(space::XS), line_y), faint));
                part += 1;
                at = code_left;
            }
        }
    }
    at
}
