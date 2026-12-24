//! How the parameters' view is drawn.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The room on the view's left and right (points).
const PAD: f32 = 20.0;

impl ParamsView {
    /// How the parameters' view is drawn: the source, its statements, the list of values,
    /// what keeps them back, the buttons.
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        self.hits.clear();
        let Some(request) = self.request.clone() else { return };
        let y = Self::paint_source(ctx.lend(), &request);
        let y = self.paint_statements(ctx.lend(), (&request, y));
        let (columns, y) = Self::paint_list_head(ctx.lend(), y);
        let (area, content) = self.paint_rows(ctx.lend(), (&request, &columns, y));
        self.bar.paint(ctx.scene, (ctx.palette, ctx.scale), (area, content, self.scroll));
        self.paint_note(ctx.lend(), area);
        self.paint_buttons(ctx, &request);
    }

    /// The source: its color, its name, its production label; how many values at the right.
    /// Where the statements start.
    fn paint_source(ctx: ViewerPaint<'_>, request: &ParamsRequest) -> f32 {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let pad = px(PAD);
        let layer = scene.push_layer(Some(b));
        let mut y = b.min_y() + px(6.0);
        let font = ds.ui_font(type_scale::BODY).with_weight(text_layout::Font::SEMIBOLD);
        let mid = y + px(14.0);
        let mut x = b.min_x() + pad;
        let color = request.color.and_then(|c| ui_components::tag_colors::named(&c.name(), p));
        if let Some(icon) = icons.id("database") {
            let s = px(16.0);
            let r = Rect::new((x.round(), (mid - s / 2.0).round()), (s, s));
            draw_icon((layer, icons), (icon, r, color.unwrap_or(p.text_muted)));
            x += s + px(space::SM);
        }
        let shaped = text.shape_line(&request.source, &font);
        draw_text(
            layer,
            (&shaped, (x.round(), ds::optical_baseline(mid - px(10.0), px(20.0), &font)), p.text),
        );
        x += shaped.width + px(10.0);
        if request.production {
            let label = t("console.production");
            ds::Badge::new(&label).tone(ds::Tone::Danger).paint(
                &mut Pen { layer, text, icons, ds: &ds },
                x,
                mid,
            );
        }
        // How many, at the right.
        let count = i18n::tr!("console.params_count", count = request.entries.len());
        let small = ds.ui_font(type_scale::SECONDARY);
        let shaped = text.shape_line(&count, &small);
        draw_text(
            layer,
            (
                &shaped,
                (
                    (b.max_x() - pad - shaped.width).round(),
                    ds::optical_baseline(mid - px(10.0), px(20.0), &small),
                ),
                p.text_muted,
            ),
        );
        y += px(SOURCE_H - 6.0);
        y
    }

    /// The statements in their box, the focused parameter's places lit. Where the list starts.
    fn paint_statements(&self, ctx: ViewerPaint<'_>, (request, y): (&ParamsRequest, f32)) -> f32 {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let pad = px(PAD);
        let layer = scene.push_layer(Some(b));
        let card = Rect::new(
            (b.min_x() + pad, y),
            (b.size.width - 2.0 * pad, px(code_box_height(request))),
        );
        layer.quad(
            Quad::filled(card, p.editor_background)
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.border),
        );
        let code_font = ds.code_font(-1.0);
        let row_h = px(CODE_ROW);
        let inner = Rect::new(
            (card.min_x() + px(14.0), card.min_y() + px(10.0)),
            (card.size.width - px(28.0), card.size.height - px(20.0)),
        );
        let lines = code_lines(request);
        let focus = self.focus();
        let focused_name = focus.and_then(|i| request.entries.get(i)).map(|e| e.name.clone());
        let metrics = text.metrics(&code_font);
        {
            let code = scene.push_layer(Some(inner));
            // The first line with the focused parameter in view (the box shows a few).
            let first_lit = focused_name.as_ref().and_then(|name| first_lit(request, &lines, name));
            let visible = *CODE_LINES.end();
            let from = first_lit.map_or(0, |l| l.saturating_sub(visible.saturating_sub(1)));
            for (k, (line, at)) in lines.iter().enumerate().skip(from).take(visible) {
                let top = inner.min_y() + (k - from) as f32 * row_h;
                let baseline = ui_kit::centered_baseline(top, row_h, &metrics);
                // The places of the parameter being edited, under the text.
                if let (Some(name), Some((s, start))) = (&focused_name, at) {
                    for (ps, r, n) in &request.places {
                        let end = start + line.len();
                        if ps != s || n != name || r.start < *start || r.start > end {
                            continue;
                        }
                        let (a, z) = (r.start - start, (r.end - start).min(line.len()));
                        let x0 = text.shape_line(&line[..a], &code_font).width;
                        let x1 = text.shape_line(&line[..z], &code_font).width;
                        let lit = Rect::new(
                            ((inner.min_x() + x0 - px(2.0)).round(), top + px(2.0)),
                            ((x1 - x0 + px(space::XS)).round(), row_h - px(space::XS)),
                        );
                        code.quad(
                            Quad::filled(lit, p.accent.with_alpha(0.18))
                                .rounded(px(4.0))
                                .bordered(ds.line(), p.accent.with_alpha(0.55)),
                        );
                    }
                }
                code_tokens::draw_code(
                    code,
                    text,
                    CodeLine {
                        source: line,
                        extension: "sql",
                        font: &code_font,
                        x: inner.min_x(),
                        baseline,
                        palette: p,
                        max_x: inner.max_x(),
                    },
                );
            }
        }
        card.max_y() + px(14.0)
    }

    /// The list's header, and where its columns are. Where the rows start.
    fn paint_list_head(ctx: ViewerPaint<'_>, mut y: f32) -> (Columns, f32) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let pad = px(PAD);
        let layer = scene.push_layer(Some(b));
        let name_w = px(150.0);
        let kinds: Vec<String> = ValueKind::ALL.iter().map(|k| k.label()).collect();
        let kind_labels: Vec<&str> = kinds.iter().map(String::as_str).collect();
        let kinds_w = ds::segmented_width(text, &ds, &kind_labels);
        let remember_w = px(96.0);
        let left = b.min_x() + pad;
        let right = b.max_x() - pad;
        let value_x = left + name_w;
        let kinds_x = right - remember_w - px(space::MD) - kinds_w;
        let value_w = (kinds_x - px(space::MD) - value_x).max(px(80.0));
        let head = ds.ui_font(type_scale::LABEL).with_weight(text_layout::Font::SEMIBOLD);
        for (label, hx) in [
            (t("console.params_name"), left),
            (t("console.params_value"), value_x),
            (t("console.params_kind"), kinds_x),
            (t("console.params_remember"), right - remember_w + px(space::XS)),
        ] {
            let shaped = text.shape_line(&label, &head);
            draw_text(
                layer,
                (&shaped, (hx.round(), ds::optical_baseline(y, px(HEAD_H), &head)), p.text_muted),
            );
        }
        y += px(HEAD_H);
        ds::Divider::across((left, right), y - ds.line()).paint((layer, &ds));
        let columns =
            Columns { left, right, name_w, value_x, value_w, kinds_x, kinds_w, remember_w, kinds };
        (columns, y)
    }

    /// The rows (a few, then they scroll), the focused one kept in view. Their area and the
    /// height of them all.
    fn paint_rows(
        &mut self,
        ctx: ViewerPaint<'_>,
        (request, columns, y): (&ParamsRequest, &Columns, f32),
    ) -> (Rect, f32) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let Columns { left, right, name_w, value_x, value_w, .. } = *columns;
        let (entries, focus) = (self.entries(), self.focus());
        let shown = request.entries.len().clamp(1, ROWS);
        let area = Rect::new((b.min_x(), y), (b.size.width, shown as f32 * px(ROW_H)));
        self.rows_area = area;
        // Only the rows drawn now can be pressed.
        self.fields.iter_mut().for_each(|r| *r = Rect::default());
        let content = request.entries.len() as f32 * px(ROW_H);
        self.max_scroll = (content - area.size.height).max(0.0);
        self.keep_in_view((focus, px(ROW_H)), area);
        let problem = self.problem();
        {
            let rows = scene.push_layer(Some(area));
            let name_font = ds.code_font(-0.5).with_weight(text_layout::Font::SEMIBOLD);
            for (i, entry) in entries.iter().enumerate() {
                let top = area.min_y() + i as f32 * px(ROW_H) - self.scroll;
                if top + px(ROW_H) < area.min_y() || top > area.max_y() {
                    continue;
                }
                let mid = (top + px(ROW_H) / 2.0).round();
                let lit = Rect::new(
                    (left - px(space::SM), top + px(3.0)),
                    (right - left + px(space::LG), px(ROW_H - 6.0)),
                );
                ds::RowHighlight::new(focus == Some(i), false)
                    .selected_alpha(FOCUS_FILL)
                    .paint(rows, &ds, lit);
                // Its name as written, and how many places use it.
                let shown_name = ds::ellipsize(text, (&entry.label, &name_font), name_w - px(44.0));
                let shaped = text.shape_line(&shown_name, &name_font);
                let base = ds::optical_baseline(top, px(ROW_H), &name_font);
                draw_text(rows, (&shaped, (left.round(), base), p.accent));
                if entry.uses > 1 {
                    let uses = format!("×{}", entry.uses);
                    let small = ds.ui_font(type_scale::LABEL);
                    let us = text.shape_line(&uses, &small);
                    draw_text(
                        rows,
                        (
                            &us,
                            (
                                (left + shaped.width + px(6.0)).round(),
                                ds::optical_baseline(top, px(ROW_H), &small),
                            ),
                            p.text_muted,
                        ),
                    );
                }
                // Its value.
                let field = Rect::new((value_x, mid - px(17.0)), (value_w, px(34.0)));
                let null = entry.kind == ValueKind::Null;
                let wrong = (self.tried || !entry.text.is_empty())
                    && problem.as_ref().is_some_and(|(at, _)| *at == i);
                let style = Self::style(&ds, !null, wrong);
                let focused = focus == Some(i) && !null;
                let placeholder =
                    if null { "NULL".to_owned() } else { t("console.params_placeholder") };
                if let Some(input) = self.inputs.get(i) {
                    if null {
                        TextInput::new("").paint(
                            (rows, text),
                            (field, false),
                            (&placeholder, &style),
                        );
                    } else {
                        input.paint((rows, text), (field, focused), (&placeholder, &style));
                    }
                }
                if let Some(at) = self.fields.get_mut(i) {
                    *at = field;
                }
                let pen = &mut Pen { layer: rows, text, icons, ds: &ds };
                self.paint_row_choices(pen, columns, (i, entry, top));
            }
        }
        (area, content)
    }

    /// The focused row kept in view (rows `row_h` high, shown in `area`), the scroll within
    /// its bounds.
    fn keep_in_view(&mut self, (focus, row_h): (Option<usize>, f32), area: Rect) {
        if let Some(i) = focus {
            let top = i as f32 * row_h;
            if top < self.scroll {
                self.scroll = top;
            } else if top + row_h > self.scroll + area.size.height {
                self.scroll = top + row_h - area.size.height;
            }
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
    }

    /// A row's kind (the segments) and whether it's remembered for the next runs.
    fn paint_row_choices(
        &mut self,
        pen: &mut Pen<'_, '_>,
        columns: &Columns,
        (i, entry, top): (usize, &ParamEntry, f32),
    ) {
        let px = |v: f32| pen.ds.px(v);
        let Columns { right, kinds_x, kinds_w, remember_w, .. } = *columns;
        let kind_labels: Vec<&str> = columns.kinds.iter().map(String::as_str).collect();
        let mid = (top + px(ROW_H) / 2.0).round();
        // Its kind.
        let selected =
            ValueKind::ALL.iter().position(|k| *k == entry.effective_kind()).unwrap_or(0);
        let hovered = match self.hover {
            Some(Hit::Kind(h, k)) if h == i => ValueKind::ALL.iter().position(|x| *x == k),
            _ => None,
        };
        let segs = ds::segmented(
            &mut pen.lend(),
            ds::SegmentedSpec {
                right: kinds_x + kinds_w,
                mid,
                labels: &kind_labels,
                selected,
                hovered,
            },
        );
        for (seg, kind) in segs.into_iter().zip(ValueKind::ALL) {
            self.hits.push((seg, Hit::Kind(i, kind)));
        }
        // Remembered for the next runs.
        let cx = right - remember_w + px(30.0);
        let state = if entry.remember { ds::Check::On } else { ds::Check::Off };
        let check = ds::checkbox(&mut pen.lend(), (cx, mid), (state, true));
        self.hits.push((
            Rect::new(
                (check.min_x() - px(space::SM), top),
                (check.size.width + px(space::LG), px(ROW_H)),
            ),
            Hit::Remember(i),
        ));
    }

    /// What keeps the values back, under the list (once tried, or as typed); else the note.
    fn paint_note(&self, ctx: ViewerPaint<'_>, area: Rect) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let pad = px(PAD);
        let (left, right) = (b.min_x() + pad, b.max_x() - pad);
        let problem = self.problem();
        let layer = scene.push_layer(Some(b));
        let note_y = area.max_y() + px(6.0);
        let entries_now = self.entries();
        let said = problem
            .as_ref()
            .filter(|(i, _)| self.tried || entries_now.get(*i).is_some_and(|e| !e.text.is_empty()));
        let small = ds.ui_font(type_scale::SECONDARY);
        match said {
            Some((i, why)) => {
                let label = entries_now.get(*i).map(|e| e.label.clone()).unwrap_or_default();
                let why = match why {
                    Problem::NotANumber => {
                        i18n::tr!("console.params_not_a_number", name = label.as_str())
                    }
                    Problem::EmptyExpression => {
                        i18n::tr!("console.params_empty_expression", name = label.as_str())
                    }
                };
                if let Some(icon) = icons.id("circle-alert") {
                    let s = px(13.0);
                    let r =
                        Rect::new((left.round(), (note_y + px(10.0) - s / 2.0).round()), (s, s));
                    draw_icon((layer, icons), (icon, r, p.danger));
                }
                let shaped = text.shape_line(&why, &small);
                draw_text(
                    layer,
                    (
                        &shaped,
                        ((left + px(20.0)).round(), ds::optical_baseline(note_y, px(20.0), &small)),
                        p.danger,
                    ),
                );
            }
            None => {
                let note = t("console.params_note");
                let shown = ds::ellipsize(text, (&note, &small), right - left);
                let shaped = text.shape_line(&shown, &small);
                draw_text(
                    layer,
                    (
                        &shaped,
                        (left.round(), ds::optical_baseline(note_y, px(20.0), &small)),
                        p.text_muted,
                    ),
                );
            }
        }
    }

    /// The buttons, right to left: the main one, Cancel.
    fn paint_buttons(&mut self, ctx: ViewerPaint<'_>, request: &ParamsRequest) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let pad = px(PAD);
        let problem = self.problem();
        let layer = scene.push_layer(Some(b));
        let bh = px(ds::BUTTON_H);
        let by = b.max_y() - px(FOOTER_H) + (px(FOOTER_H) - bh) / 2.0;
        let go = request.go_label();
        let w = ds::primary_width(text, &ds, &[&go]);
        let g = Rect::new((b.max_x() - pad - w, by), (w, bh));
        ds::primary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (g, &go),
            (problem.is_none(), self.hover == Some(Hit::Go)),
        );
        self.hits.push((g, Hit::Go));
        let cancel = t("console.confirm_cancel");
        let cw = ds::primary_width(text, &ds, &[&cancel]);
        let c = Rect::new((g.min_x() - px(10.0) - cw, by), (cw, bh));
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (c, &cancel),
            (true, self.hover == Some(Hit::Cancel)),
        );
        self.hits.push((c, Hit::Cancel));
    }
}

/// The first of `lines` holding a place of parameter `name`.
fn first_lit(
    request: &ParamsRequest,
    lines: &[(&str, Option<(usize, usize)>)],
    name: &database::sql::ParamName,
) -> Option<usize> {
    lines.iter().position(|(line, at)| {
        at.is_some_and(|(s, start)| {
            request.places.iter().any(|(ps, r, n)| {
                *ps == s && n == name && r.start >= start && r.start < start + line.len().max(1)
            })
        })
    })
}

/// Where the list's columns are (its header drawn).
#[derive(Debug)]
struct Columns {
    left: f32,
    right: f32,
    name_w: f32,
    value_x: f32,
    value_w: f32,
    kinds_x: f32,
    kinds_w: f32,
    remember_w: f32,
    /// The kinds' labels, as the segments show them.
    kinds: Vec<String>,
}
