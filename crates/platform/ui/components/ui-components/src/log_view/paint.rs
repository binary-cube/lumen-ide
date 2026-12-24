//! The log drawn: its buttons and its rows (wrapped or not, scrolled, with the selection).

use super::*;
use crate::ds::Pen;

impl LogView {
    pub(super) fn paint_buttons(&mut self, pen: &mut Pen<'_, '_>) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let b = self.bounds;
        let strip = Rect::new((b.min_x(), b.min_y()), (px(STRIP), b.size.height));
        pen.layer.quad(Quad::filled(
            Rect::new((strip.max_x(), b.min_y()), (ds.line(), b.size.height)),
            p.border,
        ));
        self.buttons.clear();
        let size = px(BUTTON);
        let x = (strip.min_x() + (strip.size.width - size) / 2.0).round();
        let mut y = b.min_y() + px(TOP);
        for button in Button::ALL {
            let r = Rect::new((x, y), (size, size));
            let on = match button {
                Button::Wrap => self.wrap,
                Button::Follow => self.follow,
                _ => false,
            };
            let hovered = self.hover == Some(Hit::Button(button));
            let spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .icon(button.icon())
                .rest_tone(ds::Tone::Neutral)
                .toggle(on)
                .hovered(hovered);
            ds::button(pen, r, spec);
            self.buttons.push((r, button));
            y += size + px(4.0);
            // Copy and clear apart from the toggles.
            if button == Button::Follow {
                ds::Divider::across((x + px(5.0), x + size - px(5.0)), y).paint((pen.layer, ds));
                y += px(5.0);
            }
        }
    }

    pub(super) fn paint_rows(
        &mut self,
        (layer, text): (&mut Layer, &mut TextSystem),
        font: &Font,
        ds: &Ctx<'_>,
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let area = self.text_area;
        let h = self.row_height;
        let top = area.min_y() + px(TOP) - self.scroll;
        let metrics = text.metrics(font);
        let x0 = area.min_x() + px(INSET) - self.hscroll;
        let range = TreeList::new(h, self.layout.rows.len())
            .visible((self.scroll - px(TOP)).max(0.0), area.size.height);
        let lines = self.log.lock();
        let selected = self.selection.map(|(a, b)| a.min(b)..=a.max(b));
        let hover_link = match self.hover {
            Some(Hit::Line(line, true)) => Some(line),
            _ => None,
        };
        // Made once per frame, not per row.
        let prefix_font = font.clone().with_weight(Font::SEMIBOLD);
        let mut time_label = String::new();
        for i in range {
            let row = self.layout.rows[i];
            let Some(entry) =
                row.line.checked_sub(lines.dropped).and_then(|n| lines.entries.get(n as usize))
            else {
                continue;
            };
            let y = top + i as f32 * h;
            if selected.as_ref().is_some_and(|s| s.contains(&row.line)) {
                layer.quad(Quad::filled(
                    Rect::new((area.min_x(), y), (area.size.width, h)),
                    p.selection,
                ));
            }
            let baseline = ui_kit::centered_baseline(y, h, &metrics);
            if row.first && !entry.time.is_empty() {
                let at = (x0, baseline);
                paint_time((layer, text), (&entry.time, &mut time_label), (font, at, p));
            }
            let body_x = x0 + entry.indent() as f32 * self.advance;
            // The prefix's part of the row.
            let prefix_end = entry.text_start.saturating_sub(1);
            if row.start < prefix_end {
                let piece = &entry.body[row.start..row.end.min(prefix_end)];
                let shaped = text.shape_line(piece, &prefix_font);
                draw_text(layer, (&shaped, (body_x, baseline), p.text_muted));
            }
            // The text's part.
            let from = row.start.max(entry.text_start);
            if from >= row.end {
                continue;
            }
            let x = body_x + entry.body[row.start..from].chars().count() as f32 * self.advance;
            let color = kind_color(entry.kind, p);
            match entry.code {
                Some(extension) => {
                    let source = &entry.body[entry.text_start..];
                    let span = (from - entry.text_start)..(row.end - entry.text_start);
                    self.code_runs.paint(
                        (layer, text),
                        (source, extension, (lines.epoch, row.line), p),
                        CodeAt { span, x, baseline, font, advance: self.advance },
                    );
                }
                None => {
                    let piece = &entry.body[from..row.end];
                    let shaped = text.shape_line(piece, font);
                    draw_text(layer, (&shaped, (x, baseline), color));
                    if hover_link == Some(row.line) {
                        let under = Rect::new(
                            (x, baseline + px(2.0)),
                            (piece.chars().count() as f32 * self.advance, ds.line()),
                        );
                        layer.quad(Quad::filled(under, color));
                    }
                }
            }
        }
    }
}

impl LogView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        self.bounds = b;
        self.scale = ctx.scale;
        let font = Font::new(p.code_font.clone(), px(p.code_font_size - 0.5));
        self.advance = text_advance(ctx.text, &font);
        self.row_height = (font.size * 1.6).round().max(1.0);
        let strip = px(STRIP) + ds.line();
        self.text_area = Rect::new(
            (b.min_x() + strip, b.min_y()),
            ((b.size.width - strip).max(0.0), b.size.height),
        );
        let base = ctx.scene.push_layer(Some(b));
        base.quad(Quad::filled(b, p.editor_background));
        self.paint_buttons(&mut Pen { layer: base, text: ctx.text, icons: ctx.icons, ds: &ds });
        // The rows: brought up to the lines (only the new ones laid out).
        let room = self.text_area.size.width - 2.0 * px(INSET);
        let cols = (room / self.advance.max(1.0)).floor().max(1.0) as usize;
        {
            let lines = self.log.lock();
            self.layout.update(&lines, self.wrap, cols);
            self.seen = lines.generation;
            if let Some((a, b)) = self.selection
                && a.min(b) < lines.dropped
            {
                self.selection = None;
            }
        }
        if self.follow {
            self.scroll = self.max_scroll();
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
        self.hscroll = self.hscroll.clamp(0.0, self.max_hscroll());
        if self.layout.rows.is_empty() {
            let area = Rect::new(
                (self.text_area.min_x(), self.text_area.min_y()),
                (self.text_area.size.width, (self.text_area.size.height * 0.8).max(0.0)),
            );
            ds::empty_state(
                &mut Pen { layer: base, text: ctx.text, icons: ctx.icons, ds: &ds },
                area,
                (&i18n::t("log.empty"), None),
            );
            return;
        }
        let layer = ctx.scene.push_layer(Some(self.text_area));
        self.paint_rows((layer, ctx.text), &font, &ds);
        let content = self.content_height();
        self.bar.paint(ctx.scene, (p, ctx.scale), (self.text_area, content, self.scroll));
    }
}

/// Where a row's piece of code is drawn: its byte span in the code, its start, its baseline,
/// the font and the width of one character.
struct CodeAt<'a> {
    span: std::ops::Range<usize>,
    x: f32,
    baseline: f32,
    font: &'a Font,
    advance: f32,
}

impl super::CodeRuns {
    /// A row's piece of a line of code, in its colors: the line's runs made once for it (kept
    /// by its `key`, its log's epoch and its number, and the palette), drawn where they meet
    /// the row's span (a newline inside a token is past this row).
    fn paint(
        &mut self,
        (layer, text): (&mut Layer, &mut TextSystem),
        (source, extension, key, p): (&str, &str, (u64, u64), &Palette),
        CodeAt { span, x, baseline, font, advance }: CodeAt<'_>,
    ) {
        let key = Some(key);
        if self.key != key || self.palette.as_ref() != Some(p) {
            self.runs.clear();
            self.runs.extend(
                crate::code_tokens::runs(source, extension, p)
                    .into_iter()
                    .map(|(piece, color)| (piece.len(), color)),
            );
            self.key = key;
            self.palette = Some(p.clone());
        }
        let mut at = 0;
        let mut cx = x;
        for &(len, color) in &self.runs {
            let (s, e) = (at, at + len);
            at = e;
            let (s, e) = (s.max(span.start), e.min(span.end));
            if s >= e {
                continue;
            }
            let part = source[s..e].split('\n').next().unwrap_or("");
            let shaped = text.shape_line(part, font);
            draw_text(layer, (&shaped, (cx, baseline), color));
            cx += part.chars().count() as f32 * advance;
        }
    }
}

/// A line's time, `[…]` before its first row, muted (written into `label`, kept across rows,
/// so no text is made per row).
fn paint_time(
    (layer, text): (&mut Layer, &mut TextSystem),
    (time, label): (&str, &mut String),
    (font, at, p): (&Font, (f32, f32), &Palette),
) {
    label.clear();
    label.push('[');
    label.push_str(time);
    label.push(']');
    let shaped = text.shape_line(label, font);
    draw_text(layer, (&shaped, at, p.text_muted.with_alpha(0.8)));
}
