//! How the structure panel's parts are drawn.

use crate::*;
use ui_components::ds::Pen;

impl StructurePanel {
    /// "File structure": the outline's rows in view (indented, the active one marked);
    /// returns the `y` below all of them and the active row's rect.
    pub(super) fn paint_outline(
        &mut self,
        pen: &mut Pen<'_, '_>,
        s: &Sheet<'_>,
        mut y: f32,
    ) -> (f32, Option<Rect>) {
        let Pen { layer, text, icons, .. } = pen.lend();
        let (ctx, p, x0, b) = (&s.ctx, s.ctx.palette, s.x0, self.bounds);
        let px = |v: f32| ctx.px(v);
        y += px(18.0);
        y = section(&mut Pen { layer, text, icons, ds: ctx }, (x0, y), &s.titles[3]);
        if self.nodes.is_empty() {
            y = muted_line(
                &mut Pen { layer, text, icons, ds: ctx },
                (x0, y),
                &t("structure.empty"),
            );
        }
        let code = &s.code;
        let row_h = px(26.0);
        let mut active = None;
        // Only the rows in view are drawn (big files have hundreds); their click targets are
        // collected on the side, so the nodes are read in place (no per-frame copies).
        let mut targets = Vec::new();
        self.labels.follow(self.outline_key, code);
        self.notes.follow(self.outline_key, &s.small);
        // The row lit: the one chosen while the panel has the keys, else the one at the cursor.
        let lit = self.lit_row();
        self.row_h = row_h;
        for (row, node) in self.nodes.iter().enumerate() {
            let r = Rect::new((x0 - px(4.0), y), (s.width + px(8.0), row_h));
            y += row_h + px(1.0);
            if r.max_y() < b.min_y() || r.min_y() > b.max_y() {
                if lit == Some(row) {
                    active = Some(r);
                }
                continue;
            }
            let hovered = self.hover == Some(self.targets.len() + targets.len());
            targets.push((r, ToolPanelAction::Reveal(node.offset)));
            ds::RowHighlight::new(lit == Some(row), hovered)
                .radius(ds::radius::SM)
                .paint(layer, ctx, r);
            if lit == Some(row) {
                active = Some(r);
            }
            let x = r.min_x() + px(10.0) + node.depth as f32 * px(16.0);
            let base = ds::optical_baseline(r.min_y(), row_h, code);
            let g = text.shape_line(node.glyph, code);
            let glyph_color = if node.active { p.accent } else { p.text_muted };
            draw_text(layer, (&g, (x, base), glyph_color));
            let lx = x + px(18.0);
            let room = r.max_x() - lx - px(6.0);
            let label = self.labels.get(text, (row, &node.label), (code, room));
            let shaped = text.shape_line(label, code);
            let color = if node.active {
                p.accent
            } else if node.private {
                p.text_muted
            } else {
                p.text
            };
            draw_text(layer, (&shaped, (lx, base), color));
            // Its note (`AsCommand('app:x')`), in what's left of the row.
            let nx = lx + shaped.width + px(8.0);
            let left = r.max_x() - nx - px(6.0);
            if let Some(note) = node.note.as_deref().filter(|_| left > px(24.0)) {
                let note = self.notes.get(text, (row, note), (&s.small, left));
                let shaped = text.shape_line(note, &s.small);
                let base = ds::optical_baseline(r.min_y(), row_h, &s.small);
                draw_text(layer, (&shaped, (nx, base), p.text_muted));
            }
        }
        self.targets.extend(targets);
        (y, active)
    }

    /// "At cursor": the declaration's header (wrapped, colored) and its meta line, or
    /// that there is none; returns the `y` below it.
    pub(super) fn paint_at_cursor(
        &mut self,
        pen: &mut Pen<'_, '_>,
        s: &Sheet<'_>,
        mut y: f32,
    ) -> f32 {
        let Pen { layer, text, icons, .. } = pen.lend();
        let (ctx, p, x0, width) = (&s.ctx, s.ctx.palette, s.x0, s.width);
        let px = |v: f32| ctx.px(v);
        y = section(&mut Pen { layer, text, icons, ds: ctx }, (x0, y), &s.titles[0]);
        let Some(at) = &self.at_cursor else {
            let shaped = text.shape_line(&t("structure.no_symbol"), &s.small);
            draw_text(
                layer,
                (&shaped, (x0, ds::optical_baseline(y, px(20.0), &s.small)), p.text_muted),
            );
            return y + px(20.0);
        };
        let start = y;
        let max = line_chars(text, &s.code, width);
        let lines =
            self.header_lines.get_or_update((self.header_generation, max), || wrap(&at.runs, max));
        let line_h = px(20.0);
        for line in lines {
            let mut x = x0;
            let base = ds::optical_baseline(y, line_h, &s.code);
            for (piece, color) in line {
                let shaped = text.shape_line(piece, &s.code);
                draw_text(layer, (&shaped, (x, base), color.unwrap_or(p.text)));
                x += shaped.width;
            }
            y += line_h;
        }
        let meta = ds::ellipsize(text, (&at.meta, &s.small), width);
        let shaped = text.shape_line(&meta, &s.small);
        y += px(2.0);
        draw_text(
            layer,
            (&shaped, (x0, ds::optical_baseline(y, px(18.0), &s.small)), p.text_muted),
        );
        y += px(18.0);
        let r = Rect::new((x0 - px(6.0), start - px(2.0)), (width + px(12.0), y - start + px(4.0)));
        let offset = at.offset;
        let hovered = self.target(r, ToolPanelAction::Reveal(offset));
        ds::RowHighlight::new(false, hovered)
            .radius(ds::radius::SM)
            .hover(ds::HoverFill::Faint(DECLARATION_HOVER))
            .paint(layer, ctx, r);
        y
    }

    /// "Problems": a card per problem (at most 6), its message and line; returns the `y`
    /// below them.
    pub(super) fn paint_problems(
        &mut self,
        pen: &mut Pen<'_, '_>,
        s: &Sheet<'_>,
        mut y: f32,
    ) -> f32 {
        let Pen { layer, text, icons, .. } = pen.lend();
        let (ctx, p, x0) = (&s.ctx, s.ctx.palette, s.x0);
        let px = |v: f32| ctx.px(v);
        y += px(18.0);
        y = section(&mut Pen { layer, text, icons, ds: ctx }, (x0, y), &s.titles[2]);
        // Lent while the cards draw (they need `&mut self`), then put back.
        let problems = std::mem::take(&mut self.problems);
        for problem in problems.iter().take(6) {
            let card = Rect::new((x0, y), (s.width, px(34.0)));
            let hovered = self.target(card, ToolPanelAction::Reveal(problem.range.start));
            let fill = if hovered { 0.13 } else { 0.08 };
            layer.quad(Quad::filled(card, p.danger.with_alpha(fill)).rounded(px(ds::radius::MD)));
            let line = text.shape_line(&format!(":{}", problem.line + 1), &s.code);
            let lx = card.max_x() - px(10.0) - line.width;
            draw_text(
                layer,
                (
                    &line,
                    (lx, ds::optical_baseline(card.min_y(), card.size.height, &s.code)),
                    p.danger.with_alpha(0.7),
                ),
            );
            // On one line: a message may carry a newline (code written over lines).
            let flat = kernel::text::one_line(&problem.message);
            let message = ds::ellipsize(text, (&flat, &s.body), lx - card.min_x() - px(20.0));
            let shaped = text.shape_line(&message, &s.body);
            draw_text(
                layer,
                (
                    &shaped,
                    (
                        card.min_x() + px(12.0),
                        ds::optical_baseline(card.min_y(), card.size.height, &s.body),
                    ),
                    p.danger,
                ),
            );
            y += card.size.height + px(6.0);
        }
        self.problems = problems;
        y
    }

    /// A usage's card: its file name, its folder and its line; returns the `y` below it.
    pub(super) fn paint_usage(
        &mut self,
        (layer, text): (&mut Layer, &mut TextSystem),
        (s, y): (&Sheet<'_>, f32),
        usage: &Usage,
    ) -> f32 {
        let (ctx, p) = (&s.ctx, s.ctx.palette);
        let px = |v: f32| ctx.px(v);
        let card = Rect::new((s.x0, y), (s.width, px(32.0)));
        let hovered =
            self.target(card, ToolPanelAction::Open { path: usage.path.clone(), line: usage.line });
        let fill = if hovered { 0.07 } else { 0.04 };
        layer.quad(Quad::filled(card, p.text.with_alpha(fill)).rounded(px(ds::radius::SM)));
        let line = text.shape_line(&format!(":{}", usage.line + 1), &s.code);
        let lx = card.max_x() - px(10.0) - line.width;
        draw_text(
            layer,
            (
                &line,
                (lx, ds::optical_baseline(card.min_y(), card.size.height, &s.code)),
                p.text_muted,
            ),
        );
        let name =
            usage.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dir = usage.path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        let room = lx - card.min_x() - px(20.0);
        let name = ds::ellipsize(text, (&name, &s.body), room);
        let shaped = text.shape_line(&name, &s.body);
        let base = ds::optical_baseline(card.min_y(), card.size.height, &s.body);
        draw_text(layer, (&shaped, (card.min_x() + px(10.0), base), p.text));
        let rest = room - shaped.width - px(8.0);
        if !dir.is_empty() && rest > px(30.0) {
            let dir = ds::ellipsize(text, (&dir, &s.small), rest);
            let d = text.shape_line(&dir, &s.small);
            let x = card.min_x() + px(10.0) + shaped.width + px(8.0);
            draw_text(layer, (&d, (x, base), p.text_muted.with_alpha(0.8)));
        }
        y + card.size.height + px(6.0)
    }
}
