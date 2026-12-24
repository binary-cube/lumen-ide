//! The note's bar drawn: its title (a button opening the note's menu),
//! its labels as pills (a button opening their menu), its page's dropdown, then the row of
//! tools; a line under it all.

use kernel::{Point, Rect};
use ui_components::button_row::ButtonRow;
use ui_components::ds::space;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Pen};
use ui_components::editor_toolbar::ToolbarPaint;
use ui_components::tag_colors;

use super::{NoteBar, Rects, Tool};

/// The parts' height, the room at the bar's ends and between parts (logical pixels).
const PART_H: f32 = 26.0;
const EDGE: f32 = 10.0;
const GAP: f32 = 6.0;
/// The widest the title's and the page's buttons grow (logical pixels): past it, their
/// text is cut.
const TITLE_MAX: f32 = 260.0;
/// The labels shown on the bar at most (the rest in their menu).
const BAR_LABELS: usize = 3;

impl NoteBar {
    /// The part (note, labels, pages) at `p`, as drawn last.
    pub(super) fn part_at(&self, p: Point) -> Option<u8> {
        let Rects { note, labels, pages } = self.rects;
        [note, labels, pages].iter().position(|r| r.is_some_and(|r| r.contains(p))).map(|i| i as u8)
    }

    fn hovered_on(&self, r: Rect) -> bool {
        self.hovered.is_some_and(|p| r.contains(p))
    }

    pub(super) fn paint_bar(&mut self, ctx: ToolbarPaint<'_>) {
        let ToolbarPaint { bounds: b, scale, text, scene, palette: p, icons } = ctx;
        let ds = Ctx::new(p, scale);
        let layer = scene.push_layer(Some(b));
        ds::Divider::across((b.min_x(), b.max_x()), b.max_y() - ds.line()).paint((layer, &ds));
        let mid = (b.min_y() + b.size.height / 2.0).round();
        let h = ds.px(PART_H);
        let mut pen = Pen { layer, text, icons, ds: &ds };
        let mut x = b.min_x() + ds.px(EDGE);
        // The note: its title.
        let title = self.title_text();
        let spec = ButtonSpec::new(ButtonKind::Ghost).icon("note").label(&title).menu(true);
        let label = ds::fit_label((pen.text, &ds), &spec, (h, ds.px(TITLE_MAX)));
        let spec = spec.label(&label);
        let w = ds::button_width((pen.text, &ds), &spec, h).min(ds.px(TITLE_MAX));
        let r = Rect::new((x.round(), (mid - h / 2.0).round()), (w, h));
        let hovered = self.hovered_on(r);
        ds::button(&mut pen, r, spec.hovered(hovered));
        self.rects.note = Some(r);
        x = r.max_x() + ds.px(GAP);
        x = self.paint_labels(&mut pen, (x, mid));
        // The page's dropdown.
        let stem = self.page.strip_suffix(".md").unwrap_or(&self.page).to_owned();
        let spec = ButtonSpec::new(ButtonKind::Toolbar).icon("file-text").label(&stem).menu(true);
        let label = ds::fit_label((pen.text, &ds), &spec, (h, ds.px(TITLE_MAX)));
        let spec = spec.label(&label);
        let w = ds::button_width((pen.text, &ds), &spec, h).min(ds.px(TITLE_MAX));
        let r = Rect::new((x.round(), (mid - h / 2.0).round()), (w, h));
        let hovered = self.hovered_on(r);
        ds::button(&mut pen, r, spec.hovered(hovered));
        self.rects.pages = Some(r);
        x = r.max_x() + ds.px(GAP * 2.0);
        // The tools, on the right when there's room, else after the page.
        let end = b.max_x() - ds.px(EDGE);
        let width = ButtonRow::width(&self.tools, &ds);
        let start = (end - width).max(x);
        let lit = self.lit.clone();
        let on = move |t: Tool| matches!(t, Tool::Format(f) if lit.contains(&f));
        self.row.paint(&mut pen, (start, mid, end), (&self.tools, &on));
    }

    /// The note's labels as pills from `x` (none: a tag's button), the part kept as one
    /// button: where they ended.
    fn paint_labels(&mut self, pen: &mut Pen<'_, '_>, (x, mid): (f32, f32)) -> f32 {
        let ds = pen.ds;
        let p = ds.palette;
        let names: Vec<(String, String)> = self.live.notes.read(|s| {
            let nb = s.model().notebook.get();
            self.shown
                .as_ref()
                .map(|n| {
                    n.meta
                        .labels
                        .iter()
                        .filter_map(|l| nb.label(*l))
                        .map(|l| (l.name.clone(), l.color.clone()))
                        .collect()
                })
                .unwrap_or_default()
        });
        let h = ds.px(PART_H);
        if names.is_empty() {
            let r = ds::square_button(ds, (x, mid), ds::button_size::MEDIUM);
            let hovered = self.hovered_on(r);
            ds::button(pen, r, ButtonSpec::new(ButtonKind::Ghost).icon("tag").hovered(hovered));
            self.rects.labels = Some(r);
            return r.max_x() + ds.px(GAP);
        }
        let start = x;
        let mut x = x + ds.px(space::XS);
        for (name, color) in names.iter().take(BAR_LABELS) {
            let color = tag_colors::named(color, p).unwrap_or(p.text_muted);
            let badge = ds::Badge::new(name).color(color);
            let w = badge.width(pen.text, ds);
            badge.paint_right(pen, x + w, mid);
            x += w + ds.px(space::XS);
        }
        let more = names.len().saturating_sub(BAR_LABELS);
        if more > 0 {
            let label = format!("+{more}");
            let badge = ds::Badge::new(&label);
            let w = badge.width(pen.text, ds);
            badge.paint_right(pen, x + w, mid);
            x += w + ds.px(space::XS);
        }
        let r = Rect::new((start.round(), (mid - h / 2.0).round()), (x - start, h));
        self.rects.labels = Some(r);
        x + ds.px(GAP)
    }
}
