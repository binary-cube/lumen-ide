//! The diagram painted: the cards in view and the edges between them, the controls in its
//! corner, the legend.

use super::card::{Look, paint_card, paint_folded};
use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The zoom's controls (logical pixels): their height, a button's side, the percent's room
/// besides its text, what else they take, their inset, the divider (its place, its inset
/// above and below), a button's inset in the bar.
const CONTROLS_H: f32 = 30.0;
const CONTROL_BUTTON: f32 = 28.0;
const PCT_ROOM: f32 = 14.0;
const CONTROLS_EXTRA: f32 = 10.0;
const CONTROLS_INSET: f32 = 3.0;
const DIVIDER_X: f32 = 2.0;
const DIVIDER_INSET: f32 = 7.0;
const BUTTON_INSET: f32 = 2.0;
/// The legend (logical pixels): a sample's width, the heat's ramp and its height, what else
/// it takes, kept clear of the controls, its height, above the bottom, its inset, between
/// items; the rows' bars (their step, their width), a hot line's thickness; its ground (of the
/// editor's).
const SAMPLE_W: f32 = 26.0;
const RAMP_W: f32 = 44.0;
const RAMP_H: f32 = 8.0;
const LEGEND_ROOM: f32 = 60.0;
const LEGEND_CLEARANCE: f32 = 40.0;
const LEGEND_H: f32 = 26.0;
const LEGEND_UP: f32 = 14.0;
const LEGEND_PAD: f32 = 10.0;
const LEGEND_GAP: f32 = 6.0;
const BAR_STEP: f32 = 9.0;
const BAR_W: f32 = 7.0;
const THICK_W: f32 = 2.5;
const LEGEND_GROUND: f32 = 0.92;
/// An edge not on the hot path (of the muted color).
const COLD_EDGE: f32 = 0.55;

impl GraphView {
    pub fn paint(&mut self, ctx: GraphPaint<'_, '_>) {
        let GraphPaint {
            area,
            scale,
            text,
            scene,
            palette: p,
            icons,
            report,
            findings,
            table,
            row_of,
            selected,
        } = ctx;
        let ds = Ctx::new(p, scale);
        self.area = area;
        self.view.bounds = area;
        self.view.scale = scale;
        self.controls.clear();
        self.tips.clear();
        self.worst = tree::worst_of(report, findings);
        self.lay_out(report, table, row_of);
        let base = scene.push_layer(Some(area));
        base.quad(Quad::filled(area, p.editor_background));
        let Some(laid) = self.laid().cloned() else { return };
        if laid.cards.is_empty() {
            ds::empty_state(
                &mut Pen { layer: base, text, icons, ds: &ds },
                area,
                (&i18n::t("console.plan_empty"), None),
            );
            return;
        }
        self.follow_selection(report, selected);
        let k = self.view.k();
        let zoom = self.view.zoom;
        // A dot grid: the canvas's surface, the same at any zoom.
        let origin = self.view.to_screen(Point::new(0.0, 0.0));
        diagram::dot_grid((base, p), (area, origin, self.view.scale));
        let view_rect = Rect::new(
            (
                self.view.to_diagram(Point::new(area.min_x(), area.min_y())).x,
                self.view.to_diagram(Point::new(area.min_x(), area.min_y())).y,
            ),
            (area.size.width / k, area.size.height / k),
        );
        // The edges first, under the cards: the thin ones, then the thick, the hot path last.
        let edges_layer = scene.push_layer(Some(area));
        self.paint_edges((edges_layer, p), (&laid, view_rect, k), (table, row_of));
        // The labels of the rows, on a pill so they read over the lines.
        if zoom >= 0.4 {
            let mut pen = Pen { layer: edges_layer, text, icons, ds: &ds };
            self.paint_edge_labels(&mut pen, (&laid, view_rect, k));
        }
        // The cards in view.
        let cards_layer = scene.push_layer(Some(area));
        let mut pen = Pen { layer: cards_layer, text, icons, ds: &ds };
        let shown = Shown { report, findings, selected, table, row_of };
        self.paint_cards(&mut pen, (&laid, view_rect, k), &shown);
        // The controls, floating in the corner: zoom, fit, center, the flow.
        let controls = scene.push_layer(Some(area));
        self.paint_controls(
            &mut Pen { layer: controls, text, icons, ds: &ds },
            area,
            selected.is_some(),
        );
        self.paint_legend(&mut Pen { layer: controls, text, icons, ds: &ds }, area);
    }

    /// Fitted once per profile and flow; the chosen step followed into view.
    fn follow_selection(&mut self, report: &ProfileReport, selected: Option<NodeId>) {
        if self.fitted != Some((report.profile.id, self.flow)) {
            let focus = selected.or_else(|| report.hot_path.last().copied());
            self.fit(focus);
            self.fitted = Some((report.profile.id, self.flow));
            self.last_selected = selected;
        } else if selected != self.last_selected {
            self.last_selected = selected;
            if let Some(r) = selected.and_then(|s| self.card_rect_of(s)) {
                let on = self.view.rect_to_screen(r);
                if !diagram::contains_rect(self.view.visible(), on) {
                    self.view.center_on(r);
                }
            }
        }
    }

    /// The edges in view (`view_rect`), dimmed where the filter leaves their step out.
    fn paint_edges(
        &self,
        (edges_layer, p): (&mut render_api::Layer, &Palette),
        (laid, view_rect, k): (&GraphLayout, Rect, f32),
        (table, row_of): (&TreeTable, &[usize]),
    ) {
        let mut order: Vec<usize> = (0..laid.edges.len()).collect();
        order.sort_by(|&a, &b| {
            (laid.info[a].hot, laid.info[a].width)
                .partial_cmp(&(laid.info[b].hot, laid.info[b].width))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for &i in &order {
            let e = &laid.edges[i];
            if e.bounds().intersect(&diagram::inflate(view_rect, 20.0)).is_none()
                && !rect_holds(view_rect, e.bounds())
            {
                continue;
            }
            let info = &laid.info[i];
            let dim = match laid.cards[e.kind.0].item {
                Item::Step(c) => !matches(table, row_of, c),
                Item::Folded { .. } => false,
            };
            let mut color = if info.hot { p.accent } else { p.text_muted.with_alpha(COLD_EDGE) };
            if dim {
                color = color.with_alpha(color.a * 0.35);
            }
            let style = EdgeStyle {
                color,
                dashed: matches!(laid.cards[e.kind.0].item, Item::Folded { .. }),
                head: Head::Arrow { hollow: None },
                width: info.width,
            };
            let points: Vec<Point> = e.points.iter().map(|&pt| self.view.to_screen(pt)).collect();
            diagram::edge(edges_layer, (&points, e.dir), (k, style));
        }
    }

    /// The labels of the rows on the edges in view, on a pill so they read over the lines.
    fn paint_edge_labels(
        &self,
        pen: &mut Pen<'_, '_>,
        (laid, view_rect, k): (&GraphLayout, Rect, f32),
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let label_font =
            Font::new(p.ui_font.clone(), ((p.ui_font_size - 2.5) * k).round().max(6.0));
        for info in &laid.info {
            let (Some(label), Some(at)) = (&info.label, info.label_at) else { continue };
            if at.intersect(&view_rect).is_none() {
                continue;
            }
            let r = self.view.rect_to_screen(at);
            let color = if info.hot { p.accent } else { p.text_muted };
            // Its sizes in the diagram's units, zoomed with it.
            let pill = ds::Badge::new(label)
                .color(color)
                .fill(p.editor_background)
                .border(color.with_alpha(EDGE_PILL_BORDER))
                .font(&label_font)
                .size(ds::BadgeSize::Custom(at.size.height))
                .pad(PILL_PAD)
                .zoom(k / ds.scale);
            let w = pill.width(pen.text, pen.ds);
            let left = r.min_x() + (r.size.width - w) / 2.0;
            pill.paint(pen, left, r.min_y() + r.size.height / 2.0);
        }
    }

    /// The cards in view: a folded group's, a step's (its worst finding, lit when chosen,
    /// dimmed where the filter leaves it out), each its tooltip.
    fn paint_cards(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (laid, view_rect, k): (&GraphLayout, Rect, f32),
        shown: &Shown<'_>,
    ) {
        let p = pen.ds.palette;
        let fonts = Fonts::new(p, k);
        for (ci, card) in laid.cards.iter().enumerate() {
            if card.rect.intersect(&view_rect).is_none() {
                continue;
            }
            let r = self.view.rect_to_screen(card.rect);
            let hovered = self.hover == Some(GraphHit::Card(ci));
            match card.item {
                Item::Folded { under, count } => {
                    paint_folded(pen, (&fonts, (r, k)), (((shown.report, under), count), hovered));
                    self.tips.push((r, i18n::t("profile.view.graph_open_folded")));
                }
                Item::Step(id) => {
                    let finding = self
                        .worst
                        .get(id.index())
                        .copied()
                        .flatten()
                        .and_then(|f| shown.findings.get(f).copied());
                    let look = Look {
                        selected: shown.selected == Some(id),
                        hovered,
                        hot: shown.report.on_hot_path(id),
                        dim: !matches(shown.table, shown.row_of, id),
                        hot_spot: hot_spot(shown.findings) == Some(id),
                    };
                    paint_card(pen, (&fonts, (r, k)), (((shown.report, id), finding), look));
                    self.tips.push((r, card_tip(shown.report, id, finding)));
                }
            }
        }
    }

    fn paint_controls(&mut self, pen: &mut Pen<'_, '_>, area: Rect, can_center: bool) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let h = px(CONTROLS_H);
        let font = ds.ui_font(type_scale::LABEL);
        let pct = format!("{} %", (self.view.zoom * 100.0).round() as i64);
        let pct_w = pen.text.shape_line("200 %", &font).width + px(PCT_ROOM);
        let b = px(CONTROL_BUTTON);
        let w = b * 5.0 + pct_w + px(space::XS) * 2.0 + px(CONTROLS_EXTRA);
        let r = Rect::new(
            (
                (area.max_x() - w - px(space::MD)).round(),
                (area.max_y() - h - px(space::MD)).round(),
            ),
            (w.round(), h),
        );
        if r.min_x() < area.min_x() + px(space::SM) || r.min_y() < area.min_y() + px(space::SM) {
            return;
        }
        ds::surface((pen.layer, ds), r, (ds::Elevation::Low, px(radius::MD)));
        let mut x = r.min_x() + px(CONTROLS_INSET);
        let flow_icon = match self.flow {
            Flow::Down => "arrow-down",
            Flow::Right => "arrow-right",
        };
        let flow_tip = match self.flow {
            Flow::Down => i18n::t("profile.view.graph_flow_right"),
            Flow::Right => i18n::t("profile.view.graph_flow_down"),
        };
        let items: [(GraphHit, Option<&str>, String); 6] = [
            (GraphHit::ZoomOut, Some("minus"), i18n::t("profile.view.graph_zoom_out")),
            (GraphHit::Zoom, None, i18n::t("profile.view.graph_zoom_reset")),
            (GraphHit::ZoomIn, Some("plus"), i18n::t("profile.view.graph_zoom_in")),
            (GraphHit::Fit, Some("maximize-2"), i18n::t("profile.view.graph_fit")),
            (GraphHit::Center, Some("crosshair"), i18n::t("profile.view.graph_center")),
            (GraphHit::Flow, Some(flow_icon), flow_tip),
        ];
        for (i, (hit, icon, tip)) in items.into_iter().enumerate() {
            if i == 3 {
                ds::Divider::down(
                    (x + px(DIVIDER_X)).round(),
                    (r.min_y() + px(DIVIDER_INSET), r.max_y() - px(DIVIDER_INSET)),
                )
                .paint((pen.layer, ds));
                x += px(space::XS);
            }
            let bw = if icon.is_none() { pct_w } else { b };
            let br = Rect::new((x, r.min_y() + px(BUTTON_INSET)), (bw, h - px(space::XS)));
            let enabled = hit != GraphHit::Center || can_center;
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .enabled(enabled)
                .hovered(self.hover == Some(hit));
            // The zoom's figure (a reset) reads as a label, muted; the rest are icons.
            let spec = match icon {
                Some(icon) => spec.icon(icon),
                None => spec.label(&pct).tone(Tone::Neutral),
            };
            ds::button(pen, br, spec);
            self.controls.push((br, hit, tip));
            x += bw;
        }
    }

    /// What the lines and colors mean, in the bottom left corner (when there's room).
    fn paint_legend(&mut self, pen: &mut Pen<'_, '_>, area: Rect) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::SMALL);
        let rows = pen.text.shape_line(&i18n::t("profile.view.graph_legend_rows"), &font);
        let hot = pen.text.shape_line(&i18n::t("profile.view.graph_legend_hot"), &font);
        let heat = pen.text.shape_line(&i18n::t("profile.view.graph_legend_heat"), &font);
        let sample = px(SAMPLE_W);
        let ramp = px(RAMP_W);
        let w = rows.width + hot.width + heat.width + sample * 2.0 + ramp + px(LEGEND_ROOM);
        let controls_w = self.controls.first().map_or(0.0, |(r, ..)| area.max_x() - r.min_x());
        if w + controls_w + px(LEGEND_CLEARANCE) > area.size.width {
            return;
        }
        let h = px(LEGEND_H);
        let r = Rect::new(
            ((area.min_x() + px(space::MD)).round(), (area.max_y() - h - px(LEGEND_UP)).round()),
            (w.round(), h),
        );
        pen.layer.quad(
            Quad::filled(r, p.editor_background.with_alpha(LEGEND_GROUND))
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.card_border),
        );
        let mid = (r.min_y() + h / 2.0).round();
        let base = ds::optical_baseline(r.min_y(), h, &font);
        let mut x = r.min_x() + px(LEGEND_PAD);
        // Thin to thick: the rows.
        for (i, t) in [1.0f32, 2.5, 4.5].iter().enumerate() {
            let tw = px(*t).max(1.0);
            pen.layer.quad(Quad::filled(
                Rect::new(
                    ((x + i as f32 * px(BAR_STEP)).round(), (mid - tw / 2.0).round()),
                    (px(BAR_W), tw.round().max(1.0)),
                ),
                p.text_muted,
            ));
        }
        x += sample + px(space::XS);
        draw_text(pen.layer, (&rows, (x.round(), base), p.text_muted));
        x += rows.width + px(space::MD);
        let tw = px(THICK_W).round();
        pen.layer.quad(Quad::filled(
            Rect::new((x.round(), (mid - tw / 2.0).round()), (sample, tw)),
            p.accent,
        ));
        x += sample + px(LEGEND_GAP);
        draw_text(pen.layer, (&hot, (x.round(), base), p.text_muted));
        x += hot.width + px(space::MD);
        let steps = 10;
        for i in 0..steps {
            let t = i as f32 / (steps - 1) as f32;
            let sw = ramp / steps as f32;
            pen.layer.quad(Quad::filled(
                Rect::new(
                    ((x + sw * i as f32).round(), mid - px(space::XS)),
                    (sw.ceil(), px(RAMP_H)),
                ),
                p.heat(t),
            ));
        }
        x += ramp + px(LEGEND_GAP);
        draw_text(pen.layer, (&heat, (x.round(), base), p.text_muted));
    }
}

/// What the cards are drawn from: the report, its findings, the step chosen, the filter's
/// table and each step's row in it.
struct Shown<'a> {
    report: &'a ProfileReport,
    findings: &'a [&'a Finding],
    selected: Option<NodeId>,
    table: &'a TreeTable,
    row_of: &'a [usize],
}

/// Step `id` passes the table's filter (no filter: every one).
fn matches(table: &TreeTable, row_of: &[usize], id: NodeId) -> bool {
    table.filter().is_empty() || row_of.get(id.index()).is_some_and(|&r| table.matches(r))
}
