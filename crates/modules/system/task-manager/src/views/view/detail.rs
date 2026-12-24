//! A part's detail: its header (its group's icon, its name, whose it is and for which
//! project, its group and its state; × to close — or, as a page, "‹ Back"), a note when the
//! part is gone (its last values stay), its figures now / on average / at most, its charts
//! over the history (two by two on a wide panel), its threads with their CPU, the programs
//! it started and its operations. Scrolled when taller than its room.

use std::sync::Arc;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use kernel::Rect;
use render_api::Quad;
use text_layout::{Font, TextSystem};
use ui_components::charts::{ChartLook, ChartMotion, ChartParts, Update, ValueFormat};
use ui_components::ds::Pen;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Tone, radius};
use ui_kit::draw_text;

use super::actions::{kind_icon, kind_index};
use super::table::{group_icon, quiet_icon, right_text};
use super::{Focus, Hit, TaskManager, summary};
use crate::collector::Line;
use crate::collector::Metric;
use crate::views::layout::{DetailLayout, DetailPlace, PageLayout};
use workbench_model::ActionTarget;

/// A stat's dot in its metric's color (logical pixels).
const STAT_DOT: f32 = 6.0;

/// The room kept on the right of the detail's scrolled content for its scrollbar (logical
/// pixels): the bar's width and a gap before it.
const SCROLL_LANE: f32 = 14.0;

impl TaskManager {
    /// "‹ Back" on a page, from `(x0, y)`. Where the header starts.
    fn paint_back(&mut self, pen: &mut Pen<'_, '_>, (x0, y): (f32, f32)) -> f32 {
        let px = |v: f32| pen.ds.px(v);
        let font = pen.ds.ui_font(type_scale::FIELD);
        let w = pen.text.shape_line(&self.texts.labels.back, &font).width + px(30.0);
        let back = Rect::new((x0 - px(6.0), y), (w, px(28.0)));
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("chevron-left")
            .label(&self.texts.labels.back)
            .tone(Tone::Accent)
            .hovered(self.hover == Some(Hit::Back));
        ds::button(pen, back, spec);
        self.hits.push((back, Hit::Back));
        back.max_y() + px(space::SM)
    }

    /// The header: the part's group icon, its name, × (not on a page). Where the next line
    /// starts, and where the name starts (the lines under it line up with it).
    fn paint_detail_head(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (rect, x0, y): (Rect, f32, f32),
        (name, group, as_page): (&str, &str, bool),
    ) -> (f32, f32) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let pad = x0 - rect.min_x();
        let inner = (rect.size.width - 2.0 * pad).max(0.0);
        let icon = px(18.0);
        if let Some(id) = pen.icons.id(group_icon(group)) {
            ui_kit::draw_icon(
                (pen.layer, pen.icons),
                (id, Rect::new((x0, y + px(3.0)), (icon, icon)), p.text_muted),
            );
        }
        let size = px(ds::button_size::LARGE);
        let close = Rect::new((rect.max_x() - pad - size + px(6.0), y - px(2.0)), (size, size));
        let title_font = ds.ui_font(type_scale::HEADING_MD).with_weight(Font::SEMIBOLD);
        let name_x = x0 + icon + px(10.0);
        let name_room =
            if as_page { x0 + inner - name_x } else { close.min_x() - px(6.0) - name_x };
        let base = ds::optical_baseline(y, px(24.0), &title_font);
        ds::draw_ellipsized(
            (pen.layer, pen.text),
            (name, &title_font, p.text),
            ((name_x, base), name_room.max(0.0)),
        );
        if !as_page {
            let spec = quiet_icon("x").hovered(self.hover == Some(Hit::CloseDetail));
            ds::button(pen, close, spec);
            self.hits.push((close, Hit::CloseDetail));
        }
        (y + px(28.0), name_x)
    }

    /// Whose the part is, for which project; its group and its state (gone, paused, running)
    /// as badges after it. Where the next line starts.
    fn paint_owner(
        &self,
        pen: &mut Pen<'_, '_>,
        (name_x, right, y): (f32, f32, f32),
        gone: bool,
    ) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let small = ds.ui_font(type_scale::SECONDARY);
        let owner_base = ds::optical_baseline(y, px(20.0), &small);
        let (owner_w, _) = ds::draw_ellipsized(
            (pen.layer, pen.text),
            (&self.texts.detail.owner, &small, p.text_muted),
            ((name_x, owner_base), (right - name_x - px(150.0)).max(px(60.0))),
        );
        let mid = y + px(10.0);
        let state = if gone {
            (&self.texts.labels.gone_state, Tone::Danger)
        } else if self.paused() {
            (&self.texts.labels.paused_state, Tone::Warning)
        } else {
            (&self.texts.labels.running, Tone::Accent)
        };
        let mut bx = name_x + owner_w + px(10.0);
        for (label, tone) in [(&self.texts.detail.group, Tone::Neutral), (state.0, state.1)] {
            let r = ds::Badge::new(label).tone(tone).paint(pen, bx, mid);
            bx = r.max_x() + px(6.0);
        }
        y + px(30.0)
    }

    /// What can be done to the part itself (stopping, closing, releasing): its buttons in rows
    /// from `name_x` to `right`, the one losing work in the danger color. Where they end.
    fn paint_part_actions(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (name_x, right, mut y): (f32, f32, f32),
        line: &Line,
    ) -> f32 {
        let px = |v: f32| pen.ds.px(v);
        if line.actions_on(ActionTarget::Part).next().is_none() {
            return y;
        }
        let mut bx = name_x;
        for action in line.actions_on(ActionTarget::Part) {
            let label = &self.texts.labels.actions[kind_index(action.kind)];
            let w = ds::primary_width(pen.text, pen.ds, &[label]);
            // What doesn't fit goes on the next row.
            if bx + w > right && bx > name_x {
                bx = name_x;
                y += px(40.0);
            }
            let r = Rect::new((bx, y), (w.min(right - bx), px(30.0)));
            let hovered = self.hover == Some(Hit::Action(*action));
            if action.confirm {
                ds::danger_button(pen, (r, label), (true, hovered));
            } else {
                ds::secondary_button(pen, (r, label), (true, hovered));
            }
            self.hits.push((r, Hit::Action(*action)));
            bx = r.max_x() + px(space::SM);
        }
        y + px(40.0)
    }

    /// The part is gone (its last row kept): a band saying so. Where the next line starts.
    fn paint_gone(&self, pen: &mut Pen<'_, '_>, (x0, inner, y): (f32, f32, f32)) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let small = ds.ui_font(type_scale::SECONDARY);
        let banner = Rect::new((x0, y), (inner, px(30.0)));
        ds::danger_band((&mut *pen.layer, ds), banner, radius::SM);
        if let Some(id) = pen.icons.id("alert") {
            let s = px(14.0);
            let at =
                (banner.min_x() + px(space::SM), banner.min_y() + (banner.size.height - s) / 2.0);
            ui_kit::draw_icon((pen.layer, pen.icons), (id, Rect::new(at, (s, s)), p.danger));
        }
        let b = ds::optical_baseline(banner.min_y(), banner.size.height, &small);
        ds::draw_ellipsized(
            (pen.layer, pen.text),
            (&self.texts.labels.gone, &small, p.text),
            ((banner.min_x() + px(28.0), b), inner - px(36.0)),
        );
        banner.max_y() + px(10.0)
    }

    pub(super) fn paint_detail(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        page: &PageLayout,
        rect: Rect,
    ) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        let Some(key) = self.selected.as_deref() else { return };
        // The part's row now, or its last one (gone): borrowed from shared copies, nothing
        // cloned.
        let frame = Arc::clone(self.frame());
        let last = self.last_selected.clone();
        let (line, gone) = match frame.line(key) {
            Some(line) => (line, false),
            None => match last.as_deref().filter(|l| l.key == key) {
                Some(line) => (line, true),
                None => return,
            },
        };
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let as_page = page.place == DetailPlace::Page;
        let layout = page.detail_layout.unwrap_or(DetailLayout {
            chart_columns: 1,
            stat_columns: 1,
            chart_height: px(96.0),
        });
        self.stops.push((rect, Focus::Detail));
        let layer = scene.push_layer(Some(rect));
        layer.quad(
            Quad::filled(rect, p.text.with_alpha(0.025))
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.card_border),
        );
        let pad = px(14.0);
        let x0 = rect.min_x() + pad;
        let inner = (rect.size.width - 2.0 * pad).max(0.0);
        let mut y = rect.min_y() + px(10.0);
        let head_pen = &mut Pen { layer, text, icons, ds };
        if as_page {
            y = self.paint_back(head_pen, (x0, y));
        }
        let name_x;
        (y, name_x) =
            self.paint_detail_head(head_pen, (rect, x0, y), (&line.name, line.group, as_page));
        y = self.paint_owner(head_pen, (name_x, x0 + inner, y), gone);
        y = self.paint_part_actions(head_pen, (name_x, x0 + inner, y), line);
        if gone {
            y = self.paint_gone(head_pen, (x0, inner, y));
        }
        ds::Divider::across((x0, x0 + inner), y).paint((layer, ds));
        y += px(8.0);

        // The rest scrolls.
        let body =
            Rect::new((rect.min_x(), y), (rect.size.width, (rect.max_y() - y - px(6.0)).max(0.0)));
        let content_top = body.min_y() - self.detail_scroll.round();
        let pen = &mut Pen { layer: scene.push_layer(Some(body)), text, icons, ds };
        let mut y = content_top + px(space::XS);
        // What scrolls leaves its scrollbar a lane of its own on the right, always (the
        // layout doesn't move when the bar shows).
        let inner = (inner - px(SCROLL_LANE)).max(0.0);
        y = self.paint_facts(pen, (x0, inner, y), line);
        y = self.paint_stats(pen, (x0, inner, y), layout.stat_columns);
        y = self.paint_charts(pen, (x0, inner, y), (&layout, body));
        y = self.paint_threads(pen, (x0, inner, y));
        y = self.paint_programs(pen, (x0, inner, y), (line, body));
        y = self.paint_part_operations(pen, (x0, inner, y), (line, body));
        let content = y - content_top + px(space::SM);
        self.detail_max = (content - body.size.height).max(0.0);
        self.detail_scroll = self.detail_scroll.clamp(0.0, self.detail_max);
        self.detail_bar.paint(scene, (p, ds.scale), (body, content, self.detail_scroll.round()));
    }

    /// A figure's "avg 1.2% · max 4.0%" from `(sx, sb)`, its labels muted.
    fn paint_pieces(
        &self,
        pen: &mut Pen<'_, '_>,
        (stat, small): (&crate::views::view::texts::Stat, &Font),
        (mut sx, sb): (f32, f32),
    ) {
        let (p, px) = (pen.ds.palette, |v: f32| pen.ds.px(v));
        let pieces = [(&self.texts.labels.avg, &stat.avg), (&self.texts.labels.max, &stat.max)];
        for (label, value) in pieces {
            let lw = pen.text.shape_line(label, small).width;
            draw_text(pen.layer, (&pen.text.shape_line(label, small), (sx, sb), p.text_muted));
            let vw = pen.text.shape_line(value, small).width;
            draw_text(
                pen.layer,
                (&pen.text.shape_line(value, small), (sx + lw + px(space::XS), sb), p.text),
            );
            sx += lw + vw + px(14.0);
        }
    }

    /// The figures: each metric's now, on average, at most.
    fn paint_stats(
        &self,
        pen: &mut Pen<'_, '_>,
        (x0, inner, y): (f32, f32, f32),
        columns: usize,
    ) -> f32 {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let stats = &self.texts.detail.stats;
        if stats.is_empty() {
            return y;
        }
        let gap = px(10.0);
        let w = ((inner - gap * (columns - 1) as f32) / columns as f32).floor();
        let h = px(58.0);
        let label_font = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
        let value_font = ds.ui_font(type_scale::HEADING_SM).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(type_scale::LABEL);
        let pieces_width = |text: &mut TextSystem, stat: &crate::views::view::texts::Stat| -> f32 {
            [(&self.texts.labels.avg, &stat.avg), (&self.texts.labels.max, &stat.max)]
                .iter()
                .map(|(l, v)| {
                    text.shape_line(l, &small).width + text.shape_line(v, &small).width + px(14.0)
                })
                .sum()
        };
        // "avg · max" beside every value, or under every one: the same in each figure.
        let inline = stats.iter().all(|stat| {
            let value = pen.text.shape_line(&stat.now, &value_font).width;
            px(10.0) + value + px(10.0) + pieces_width(pen.text, stat) <= w - px(10.0)
        });
        for (i, stat) in stats.iter().enumerate() {
            let (row, col) = (i / columns, i % columns);
            let r = Rect::new((x0 + col as f32 * (w + gap), y + row as f32 * (h + gap)), (w, h));
            pen.layer.quad(
                Quad::filled(r, p.text.with_alpha(0.03))
                    .rounded(px(radius::SM))
                    .bordered(ds.line(), p.card_border),
            );
            let ix = r.min_x() + px(10.0);
            let room = r.size.width - px(20.0);
            if let Some(metric) = stat.metric {
                let half = px(STAT_DOT) / 2.0;
                let center = kernel::Point::new(ix + half, r.min_y() + px(space::MD) + half);
                ds::dot((&mut *pen.layer, ds), (center, STAT_DOT), summary::color(p, metric));
            }
            ds::draw_ellipsized(
                (pen.layer, pen.text),
                (&stat.label, &label_font, p.text_muted),
                (
                    (
                        ix + px(space::MD),
                        ds::optical_baseline(r.min_y() + px(6.0), px(16.0), &label_font),
                    ),
                    room - px(space::MD),
                ),
            );
            let vb = ds::optical_baseline(r.min_y() + px(22.0), px(22.0), &value_font);
            let (vw, _) = ds::draw_ellipsized(
                (pen.layer, pen.text),
                (&stat.now, &value_font, p.text),
                ((ix, vb), room),
            );
            // "avg 1.2% · max 4.0%" beside the value when there's room, else under it.
            let at = if inline {
                (ix + vw + px(10.0), vb)
            } else {
                (ix, ds::optical_baseline(r.min_y() + px(42.0), px(14.0), &small))
            };
            self.paint_pieces(pen, (stat, &small), at);
        }
        let rows = stats.len().div_ceil(columns);
        y + rows as f32 * (h + gap) + px(6.0)
    }

    /// The charts the part reports, in order (CPU, memory, GPU, I/O: network and disk
    /// together), and how many.
    fn reported_charts(&self) -> (Charts, usize) {
        let reported = |m: Metric| self.reports(m);
        let mut charts: Charts = [None; 4];
        let mut count = 0;
        for chart in [
            (Metric::Cpu, None),
            (Metric::Memory, None),
            (Metric::Gpu, None),
            (Metric::Net, Some(Metric::Disk)),
        ] {
            if reported(chart.0) || chart.1.is_some_and(reported) {
                charts[count] = Some(chart);
                count += 1;
            }
        }
        (charts, count)
    }

    /// The charts over the history: CPU, memory, GPU and I/O (network and disk), the ones
    /// the part reports.
    fn paint_charts(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, inner, y): (f32, f32, f32),
        (layout, clip): (&DetailLayout, Rect),
    ) -> f32 {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (charts, count) = self.reported_charts();
        if count == 0 {
            self.plots.detail_charts.iter_mut().for_each(ui_components::charts::Chart::forget);
            return y;
        }
        let columns = layout.chart_columns.min(count);
        let gap = px(14.0);
        let w = ((inner - gap * (columns - 1) as f32) / columns as f32).floor();
        let title_h = px(20.0);
        let h = layout.chart_height + title_h;
        self.update_detail_plots();
        let title_font = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
        for (i, chart) in charts.iter().flatten().enumerate() {
            let (row, col) = (i / columns, i % columns);
            let r = Rect::new((x0 + col as f32 * (w + gap), y + row as f32 * (h + gap)), (w, h));
            let (first, second) = *chart;
            let label = match first {
                Metric::Net => &self.texts.labels.cards[3],
                m => &self.texts.labels.cards[m as usize],
            };
            let base = ds::optical_baseline(r.min_y(), title_h - px(space::XS), &title_font);
            draw_text(
                pen.layer,
                (&pen.text.shape_line(label, &title_font), (r.min_x(), base), p.text_muted),
            );
            // What it draws: the metrics the part reports (I/O: network, disk or both).
            let drawn = self.drawn((first, second));
            let drawn = drawn.metrics();
            let lead = drawn.first().copied().unwrap_or(first);
            let now = self
                .texts
                .detail
                .stats
                .iter()
                .find(|s| s.metric == Some(lead))
                .map_or("", |s| s.now.as_str());
            right_text(
                (pen.layer, pen.text),
                (now, &ds.ui_font(type_scale::LABEL), p.text),
                (r.max_x(), base),
            );
            let scale = |m: Metric| self.texts.detail.scales[m as usize];
            let max = drawn.iter().map(|m| scale(*m)).fold(scale(lead), f32::max);
            let area =
                Rect::new((r.min_x(), r.min_y() + title_h), (r.size.width, layout.chart_height));
            let mut colors = [p.accent; 2];
            for (color, m) in colors.iter_mut().zip(drawn) {
                *color = summary::color(p, *m);
            }
            let look = chart_look(ds, &colors[..drawn.len()]);
            let chart = &mut self.plots.detail_charts[first as usize];
            chart.set_y_range(Some((0.0, f64::from(max))));
            chart.paint(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                &look,
                area,
            );
            let plotted = chart.geometry().plot;
            // Its reading only where it's in view (the rest is scrolled out).
            if let Some(visible) = plotted.intersect(&clip) {
                self.hits.push((visible, Hit::DetailChart(first)));
            }
        }
        // The charts not shown for this part let go of their drawing (they don't move unseen).
        for (i, chart) in self.plots.detail_charts.iter_mut().enumerate() {
            if !charts.iter().flatten().any(|(first, _)| *first as usize == i) {
                chart.forget();
            }
        }
        let rows = count.div_ceil(columns);
        y + rows as f32 * (h + gap) + px(space::XS)
    }

    /// The selected part reports `metric` (its figure is in the detail).
    fn reports(&self, metric: Metric) -> bool {
        self.texts.detail.stats.iter().any(|s| s.metric == Some(metric))
    }

    /// What a chart draws, in order: its metric and its second (I/O: network and disk), only
    /// those the part reports — one place for its series, colors, legend and scale.
    fn drawn(&self, (first, second): (Metric, Option<Metric>)) -> Drawn {
        let mut drawn = Drawn { metrics: [first; 2], len: 0 };
        for m in [Some(first), second].into_iter().flatten().filter(|m| self.reports(*m)) {
            drawn.metrics[drawn.len] = m;
            drawn.len += 1;
        }
        drawn
    }

    /// The detail's charts' data (the selected part's history), made again only for a new
    /// history or another part (their layout follows their size on their own).
    fn update_detail_plots(&mut self) {
        let Some(history) = self.history.clone() else { return };
        let Some(key) = self.selected.as_deref() else { return };
        let history = history.as_ref();
        let generation = history.generation().wrapping_mul(1_000_003) ^ self.selection_epoch;
        if self.plots.detail_seen == Some(generation) {
            return;
        }
        self.plots.detail_seen = Some(generation);
        let trace = history.part(key);
        let step = super::preferences().interval.max(1) as f64;
        for (first, second) in DETAIL_CHARTS {
            let values = |m: Metric| {
                trace
                    .map_or_else(Vec::new, |t| t.get(m).iter().map(f64::from).collect::<Vec<f64>>())
            };
            // Each series named as the detail's figures name its metric.
            let name = |m: Metric| {
                self.texts
                    .detail
                    .stats
                    .iter()
                    .find(|s| s.metric == Some(m))
                    .map_or_else(String::new, |s| s.label.clone())
            };
            // Only what the part reports: a metric it doesn't would be a nameless line of zeros.
            let drawn = self.drawn((first, second));
            let series: Vec<_> = drawn.metrics().iter().map(|&m| (name(m), values(m))).collect();
            // Its moments: as many as its first drawn series holds.
            let n = series.first().map_or(0, |(_, v)| v.len());
            // The newest at the right: its moments counted back from now.
            let times: Vec<f64> = (0..n).map(|i| (i as f64 - (n as f64 - 1.0)) * step).collect();
            let labels = times
                .iter()
                .map(|&t| {
                    if t >= 0.0 {
                        i18n::t("tasks.chart_moment_now")
                    } else {
                        i18n::tr!("tasks.chart_moment_ago", seconds = (-t) as u64)
                    }
                })
                .collect();
            let data = charts_model::Prepared::over_time(
                (charts_model::ChartKind::Area, labels),
                (times, series),
            );
            let chart = &mut self.plots.detail_charts[first as usize];
            chart.set_format(Some(ValueFormat(Arc::new(move |s, v| {
                let metric = drawn.metrics().get(s).copied().unwrap_or(first);
                super::texts::value(metric, v as f32)
            }))));
            chart.set_data(Some(Arc::new(data)), generation);
        }
    }

    /// What only the part's reporter knows (a language server's state, its latency, its
    /// last error): label on the left, value on the right, one per row.
    fn paint_facts(
        &self,
        pen: &mut Pen<'_, '_>,
        (x0, inner, y): (f32, f32, f32),
        line: &Line,
    ) -> f32 {
        let ds = pen.ds;
        let ds = &ds;
        if line.facts.is_empty() {
            return y;
        }
        let p = ds.palette;
        let row = ds.px(22.0);
        let font = ds.ui_font(type_scale::SECONDARY);
        let mut y = y;
        for (label, value) in &line.facts {
            let base = ds::optical_baseline(y, row, &font);
            let label_w = pen.text.shape_line(label, &font).width;
            draw_text(pen.layer, (&pen.text.shape_line(label, &font), (x0, base), p.text_muted));
            let room = (inner - label_w - ds.px(space::LG)).max(0.0);
            let shown = ds::ellipsize(pen.text, (value, &font), room);
            right_text((pen.layer, pen.text), (&shown, &font, p.text), (x0 + inner, base));
            y += row;
        }
        ds::Divider::across((x0, x0 + inner), y + ds.px(space::XS)).paint((pen.layer, ds));
        y + ds.px(space::MD)
    }

    /// A section's title; returns the y under it.
    fn section(&self, pen: &mut Pen<'_, '_>, (x0, y): (f32, f32), title: &str) -> f32 {
        let ds = pen.ds;
        let ds = &ds;
        let font = ds.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
        let base = ds::optical_baseline(y, ds.px(22.0), &font);
        draw_text(pen.layer, (&pen.text.shape_line(title, &font), (x0, base), ds.palette.text));
        y + ds.px(space::XL)
    }

    /// Its threads, with their CPU.
    fn paint_threads(&self, pen: &mut Pen<'_, '_>, (x0, inner, y): (f32, f32, f32)) -> f32 {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let mut y = self.section(pen, (x0, y), &self.texts.labels.threads);
        let mono = ds.code_font(-1.5);
        let row = px(22.0);
        if self.texts.detail.threads.is_empty() {
            let small = ds.ui_font(type_scale::LABEL);
            draw_text(
                pen.layer,
                (
                    &pen.text.shape_line(&self.texts.labels.no_threads, &small),
                    (x0, ds::optical_baseline(y, row, &small)),
                    p.text_muted,
                ),
            );
            return y + row + px(space::SM);
        }
        for (name, cpu) in &self.texts.detail.threads {
            let base = ds::optical_baseline(y, row, &mono);
            let cw = pen.text.shape_line(cpu, &mono).width;
            // A thread the system named nothing: said so, muted (not a blank row).
            let (name, color) = match name.trim() {
                "" => (self.texts.labels.thread_unnamed.as_str(), p.text_muted),
                named => (named, p.text),
            };
            ds::draw_ellipsized(
                (pen.layer, pen.text),
                (name, &mono, color),
                ((x0, base), (inner - cw - px(space::MD)).max(0.0)),
            );
            right_text((pen.layer, pen.text), (cpu, &mono, p.text_muted), (x0 + inner, base));
            y += row;
        }
        y + px(space::SM)
    }

    /// The programs it started: id and name, CPU, memory — and, where its owner offers it,
    /// a button stopping one (or closing its session).
    fn paint_programs(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, inner, y): (f32, f32, f32),
        (line, clip): (&Line, Rect),
    ) -> f32 {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let texts = std::mem::take(&mut self.texts.detail.programs);
        if texts.is_empty() {
            return y;
        }
        let mut y = self.section(pen, (x0, y), &self.texts.labels.programs);
        let mono = ds.code_font(-1.5);
        let row = px(26.0);
        let acts = line
            .processes
            .iter()
            .any(|pr| line.actions_on(ActionTarget::Process(pr.pid)).next().is_some());
        let end = if acts { x0 + inner - px(34.0) } else { x0 + inner };
        for (program, process) in texts.iter().zip(&line.processes) {
            let base = ds::optical_baseline(y, row, &mono);
            if let Some(action) = line.actions_on(ActionTarget::Process(process.pid)).next() {
                let r = Rect::new((x0 + inner - px(28.0), y), (px(28.0), row));
                let hit = Hit::Action(*action);
                let spec = quiet_icon(kind_icon(action.kind)).hovered(self.hover == Some(hit));
                ds::button(
                    &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                    r,
                    spec,
                );
                if let Some(visible) = r.intersect(&clip) {
                    self.hits.push((visible, hit));
                }
            }
            let (x0, inner) = (x0, end - x0);
            right_text(
                (pen.layer, pen.text),
                (&program.memory, &mono, p.text_muted),
                (x0 + inner, base),
            );
            right_text(
                (pen.layer, pen.text),
                (&program.cpu, &mono, p.text),
                (x0 + inner - px(90.0), base),
            );
            ds::draw_ellipsized(
                (pen.layer, pen.text),
                (&program.name, &mono, p.text),
                ((x0, base), (inner - px(160.0)).max(0.0)),
            );
            y += row;
        }
        self.texts.detail.programs = texts;
        y + px(space::SM)
    }

    /// Its operations (running, and the last ended), with their progress — and "Stop" on
    /// those its owner can stop.
    fn paint_part_operations(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, inner, y): (f32, f32, f32),
        (line, clip): (&Line, Rect),
    ) -> f32 {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let model = self.last_model();
        let key = line.key.as_str();
        let mut operations = model.operations().filter(|o| o.owner == key).peekable();
        if operations.peek().is_none() {
            return y;
        }
        let mut y = self.section(pen, (x0, y), &self.texts.labels.operations);
        let font = ds.ui_font(type_scale::SECONDARY);
        let small = ds.ui_font(type_scale::LABEL);
        for operation in operations {
            let a = &operation.activity;
            let base = ds::optical_baseline(y, px(20.0), &font);
            let stop = line.actions_on(ActionTarget::Activity(a.id)).next().filter(|_| a.running());
            let inner = match stop {
                Some(action) => {
                    let size = px(ds::button_size::LARGE);
                    let r = Rect::new((x0 + inner - size, y - px(space::XS)), (size, size));
                    let hit = Hit::Action(*action);
                    let spec = quiet_icon(kind_icon(action.kind)).hovered(self.hover == Some(hit));
                    ds::button(
                        &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                        r,
                        spec,
                    );
                    if let Some(visible) = r.intersect(&clip) {
                        self.hits.push((visible, hit));
                    }
                    inner - px(36.0)
                }
                None => inner,
            };
            let sw = pen.text.shape_line(&operation.status, &small).width;
            right_text(
                (pen.layer, pen.text),
                (&operation.status, &small, p.text_muted),
                (x0 + inner, base),
            );
            ds::draw_ellipsized(
                (pen.layer, pen.text),
                (&a.subject, &font, p.text),
                ((x0, base), (inner - sw - px(space::MD)).max(0.0)),
            );
            let fraction = match (&a.ended, a.total) {
                (Some(_), _) => 1.0,
                (None, Some(total)) if total > 0 => a.done as f32 / total as f32,
                _ => 0.0,
            };
            let bar = Rect::new((x0, y + px(space::XL)), (inner, px(3.0)));
            ds::ProgressBar::of(fraction).paint_bar(pen.layer, ds, bar);
            y += px(36.0);
        }
        y + px(space::XS)
    }
}

/// The detail's charts: a metric each, the network's with the disk's.
const DETAIL_CHARTS: [(Metric, Option<Metric>); 4] = [
    (Metric::Cpu, None),
    (Metric::Memory, None),
    (Metric::Gpu, None),
    (Metric::Net, Some(Metric::Disk)),
];

impl TaskManager {
    /// The detail charts' masks rasterized meanwhile (their lines and areas): `true` to draw
    /// again.
    pub(super) fn poll_detail_charts(&mut self) -> bool {
        let mut changed = false;
        for chart in &mut self.plots.detail_charts {
            changed |= chart.poll();
        }
        changed
    }
}

/// What a chart draws (see `TaskManager::drawn`): at most two metrics, in order, held
/// without allocating (it's asked at every paint).
#[derive(Debug, Clone, Copy)]
struct Drawn {
    metrics: [Metric; 2],
    len: usize,
}

impl Drawn {
    fn metrics(&self) -> &[Metric] {
        &self.metrics[..self.len]
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/views/view/detail.rs"]
mod tests;

/// A detail chart's look: its series' `colors`, the values' axis and grid, a legend for two,
/// the hover; a live history slides every second, so no transition between its looks.
fn chart_look(ds: &ui_components::ds::Ctx<'_>, colors: &[kernel::Rgba]) -> ChartLook {
    ChartLook::new(ds, ds.palette.editor_background)
        .colors(colors)
        .parts(ChartParts {
            x_axis: false,
            y_axis: true,
            grid: true,
            legend: colors.len() > 1,
            hover: true,
            zoom: false,
        })
        .motion(ChartMotion { update: Update::None, ..ChartMotion::default() })
}

/// The detail's charts in their order, each its metric and the one drawn with it (I/O:
/// network, then disk); `None` past those the part reports.
type Charts = [Option<(Metric, Option<Metric>)>; 4];
