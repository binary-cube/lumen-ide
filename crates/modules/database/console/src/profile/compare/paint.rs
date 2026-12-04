//! The comparison drawn: its head (the two runs side by side) and the findings, each line with its change.

use super::*;
use ui_components::Painter;
use ui_components::ds::Pen;

impl CompareView {
    pub fn paint(&mut self, whole: Rect, scale: f32, painter: Painter<'_>) {
        let Painter { text, scene, palette: p, icons } = painter;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        // The findings beside when there's room for both.
        let panel_w = if whole.size.width >= px(WIDE) { px(PANEL_W).round() } else { 0.0 };
        let area = Rect::new(
            (whole.min_x(), whole.min_y()),
            (whole.size.width - panel_w, whole.size.height),
        );
        let panel = Rect::new(
            (area.max_x(), whole.min_y()),
            (panel_w, if panel_w > 0.0 { whole.size.height } else { 0.0 }),
        );
        let head = Rect::new(
            (area.min_x(), area.min_y()),
            (
                area.size.width,
                px(if panel_w > 0.0 { HEAD_H } else { HEAD_H + FINDINGS_LINE })
                    .min(area.size.height),
            ),
        );
        let body = Rect::new(
            (area.min_x(), head.max_y()),
            (area.size.width, (area.max_y() - head.max_y()).max(0.0)),
        );
        self.head = head;
        self.body = body;
        self.panel = panel;
        self.paint_head(head, &ds, (text, scene, icons));
        self.table.paint(TablePaint { bounds: body, scale, text, scene, palette: p, icons });
        if panel.size.width > 0.0 {
            self.paint_findings(panel, &ds, (text, scene, icons));
            let layer = scene.push_layer(Some(panel));
            ds::divider_vertical((layer, &ds), panel.min_x(), (panel.min_y(), panel.max_y()));
        }
    }

    pub(super) fn paint_head(
        &mut self,
        r: Rect,
        ds: &Ctx<'_>,
        (text, scene, icons): (&mut text_layout::TextSystem, &mut render_api::Scene, &icons::Icons),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(r));
        layer.quad(Quad::filled(r, p.editor_background));
        layer.quad(Quad::filled(r, p.text.with_alpha(0.018)));
        ds::divider((layer, ds), (r.min_x(), r.max_x()), r.max_y() - ds.line());
        let font = ds.ui_font(-1.0);
        let small = ds.ui_font(-1.5);
        let strong = ds.ui_font(-1.0).with_weight(Font::SEMIBOLD);
        // Line one: the two sides, the shape's badge, swap and close.
        let mid1 = (r.min_y() + px(19.0)).round();
        let mut x = r.min_x() + px(12.0);
        if let Some(id) = icons.id("compare") {
            let s = px(14.0);
            draw_icon(
                (layer, icons),
                (id, Rect::new((x.round(), (mid1 - s / 2.0).round()), (s, s)), p.text_muted),
            );
            x += s + px(8.0);
        }
        let title = i18n::t("profile.compare.title");
        let shaped = text.shape_line(&title, &strong);
        draw_text(
            layer,
            (
                &shaped,
                (x.round(), ds::optical_baseline(mid1 - px(11.0), px(22.0), &strong)),
                p.text,
            ),
        );
        x += shaped.width + px(12.0);
        for (i, side) in [&self.before, &self.after].into_iter().enumerate() {
            let word =
                i18n::t(if i == 0 { "profile.compare.before" } else { "profile.compare.after" });
            let chip = ds::Badge::new(&side.label)
                .font(&font)
                .lead(&word)
                .lead_font(&small)
                .color(p.text)
                .fill(p.text.with_alpha(if i == 0 { SIDE_FILL } else { SIDE_FILL_AFTER }))
                .border(p.border)
                .size(ds::BadgeSize::Custom(CHIP_H))
                .pad(CHIP_PAD)
                .radius(radius::SM)
                .paint(&mut Pen { layer, text, icons, ds }, x.round(), mid1);
            let own = (i == 1) == self.shown_after;
            let tip = if own {
                i18n::t("profile.compare.this_tip")
            } else {
                i18n::t("profile.compare.other_tip")
            };
            self.hits.push((chip, CHit::Info, Some(tip)));
            x = chip.max_x() + px(6.0);
            if i == 0 {
                if let Some(id) = icons.id("arrow-right") {
                    let s = px(12.0);
                    draw_icon(
                        (layer, icons),
                        (
                            id,
                            Rect::new((x.round(), (mid1 - s / 2.0).round()), (s, s)),
                            p.text_muted,
                        ),
                    );
                }
                x += px(18.0);
            }
        }
        // The right: close, swap, the shape.
        let mut right = r.max_x() - px(8.0);
        for (hit, icon, tip) in [
            (CHit::Close, "x", i18n::t("profile.compare.close")),
            (CHit::Swap, "rotate-ccw", i18n::t("profile.compare.swap")),
        ] {
            let b =
                ds::square_button(ds, (right - px(button_size::MEDIUM), mid1), button_size::MEDIUM);
            let spec =
                ButtonSpec::new(ButtonKind::Ghost).icon(icon).hovered(self.hover == Some(hit));
            ds::button(&mut Pen { layer, text, icons, ds }, b, spec);
            self.hits.push((b, hit, Some(tip)));
            right = b.min_x() - px(4.0);
        }
        let (shape, tone, tip) = if self.diff.shape_changed {
            let (_, changed, added, removed) = self.diff.counts();
            (
                i18n::t("profile.compare.shape_changed"),
                Tone::Warning,
                i18n::tr!(
                    "profile.compare.shape_tip",
                    changed = changed as i64,
                    added = added as i64,
                    removed = removed as i64
                ),
            )
        } else {
            (
                i18n::t("profile.compare.shape_same"),
                Tone::Neutral,
                i18n::t("profile.compare.shape_same_tip"),
            )
        };
        let bw = text.shape_line(&shape, &small).width + px(14.0);
        if right - bw > x + px(8.0) {
            let b = ds::badge(
                &mut Pen { layer, text, icons, ds },
                ds::BadgeSpec {
                    label: &shape,
                    x: right - px(4.0),
                    mid: mid1,
                    align_right: true,
                    tone,
                },
            );
            self.hits.push((b, CHit::Info, Some(tip)));
        }
        // Line two: the statement's time, then its other figures.
        let mid2 = (r.min_y() + px(52.0)).round();
        let mut x = r.min_x() + px(12.0);
        let time = self.diff.measure == Some(Measure::Time);
        let s = &self.diff.statement;
        let main = if time { s.time } else { s.cost };
        if let (Some(a), Some(b)) = (main.before, main.after) {
            let big = ds.ui_font(2.0).with_weight(Font::SEMIBOLD);
            let before = text.shape_line(&figure(a, time), &big);
            let base = ds::optical_baseline(mid2 - px(14.0), px(28.0), &big);
            draw_text(layer, (&before, (x.round(), base), p.text_muted));
            x += before.width + px(8.0);
            if let Some(id) = icons.id("arrow-right") {
                let sz = px(14.0);
                draw_icon(
                    (layer, icons),
                    (id, Rect::new((x.round(), (mid2 - sz / 2.0).round()), (sz, sz)), p.text_muted),
                );
            }
            x += px(22.0);
            let after = text.shape_line(&figure(b, time), &big);
            draw_text(layer, (&after, (x.round(), base), p.text));
            x += after.width + px(10.0);
            let trend = main.trend(true);
            let change = change_text(&main);
            let label = match trend {
                Trend::Better => i18n::tr!("profile.compare.faster", change = change.as_str()),
                Trend::Worse => i18n::tr!("profile.compare.slower", change = change.as_str()),
                Trend::Even => i18n::t("profile.compare.even"),
            };
            let label = if time {
                label
            } else {
                format!("{label} · {}", i18n::t("profile.compare.cost_word"))
            };
            let c = trend_ink(trend).map_or(p.text_muted, |i| i.color(p));
            let mut badge = ds::Badge::new(&label)
                .font(&strong)
                .color(c)
                .fill_alpha(TREND_FILL)
                .border(c.with_alpha(TREND_BORDER))
                .size(ds::BadgeSize::Custom(TREND_H))
                .pad(CHIP_PAD);
            if let Some(icon) = trend_icon(trend) {
                badge = badge.icon(icons, icon).icon_size(TREND_ICON);
            }
            let pill = badge.paint(&mut Pen { layer, text, icons, ds }, x.round(), mid2);
            self.hits.push((pill, CHit::Info, Some(delta_tip(&main, time))));
            x = pill.max_x() + px(14.0);
        }
        // The other figures, as many as fit.
        let mut figs: Vec<Figure> = Vec::new();
        if time {
            figs.push((i18n::t("profile.view.pill.planning"), s.planning, true, figures::ms));
        }
        figs.push((i18n::t("profile.view.pill.rows"), s.rows, false, figures::count));
        let blocks = |v: f64| figures::count(v);
        figs.push((i18n::t("profile.compare.read"), s.buffers_read, true, blocks));
        figs.push((i18n::t("profile.compare.hit"), s.buffers_hit, true, blocks));
        figs.push((i18n::t("profile.view.pill.temp"), s.temp, true, blocks));
        for (label, d, lower, write) in figs {
            let (Some(a), Some(b)) = (d.before, d.after) else { continue };
            if a == 0.0 && b == 0.0 {
                continue;
            }
            let trend = if lower { d.trend(true) } else { Trend::Even };
            let value = format!("{} → {}", write(a), write(b));
            let c = trend_ink(trend).map_or(p.text, |i| i.color(p));
            let mut badge = ds::Badge::new(&value)
                .font(&font)
                .lead(&label)
                .lead_font(&small)
                .color(c)
                .fill(p.text.with_alpha(FIGURE_FILL))
                .size(ds::BadgeSize::Custom(CHIP_H))
                .pad(CHIP_PAD)
                .radius(radius::SM);
            if let Some(icon) = trend_icon(trend) {
                badge = badge.icon(icons, icon).icon_size(FIGURE_ICON);
            }
            if x + badge.width(text, ds) > r.max_x() - px(10.0) {
                break;
            }
            let chip = badge.paint(&mut Pen { layer, text, icons, ds }, x.round(), mid2);
            self.hits.push((
                chip,
                CHit::Info,
                Some(format!("{label}: {value} ({})", change_text(&d))),
            ));
            x = chip.max_x() + px(6.0);
        }
        // Line three, when the findings aren't beside: each kind's count, its titles in the
        // tooltip.
        if r.size.height >= px(HEAD_H + FINDINGS_LINE) - 1.0 {
            self.paint_findings_line(r, ds, (text, layer, icons));
        }
    }

    /// The findings compared on one line of the head: resolved, new, still there.
    pub(super) fn paint_findings_line(
        &mut self,
        r: Rect,
        ds: &Ctx<'_>,
        (text, layer, icons): (&mut text_layout::TextSystem, &mut render_api::Layer, &icons::Icons),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let mid = (r.min_y() + px(HEAD_H + FINDINGS_LINE / 2.0 - 6.0)).round();
        let font = ds.ui_font(-1.0);
        let small = ds.ui_font(-1.5);
        let label = i18n::t("profile.compare.findings");
        let ls = text.shape_line(&label, &small);
        let mut x = r.min_x() + px(12.0);
        draw_text(
            layer,
            (
                &ls,
                (x.round(), ds::optical_baseline(mid - px(11.0), px(22.0), &small)),
                p.text_muted,
            ),
        );
        x += ls.width + px(10.0);
        let f = &self.diff.findings;
        let titles = |report: &ProfileReport, list: &[usize]| -> String {
            list.iter()
                .filter_map(|i| report.findings.get(*i))
                .map(|f| {
                    format!("{} · {}", analysis::severity(f.severity), analysis::texts(f).title)
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let kept: Vec<usize> = f.kept.iter().map(|(_, b)| *b).collect();
        let groups = [
            (
                "profile.compare.resolved",
                "check",
                f.resolved.len(),
                Some(Ink::Severity(Level::Info)),
                titles(&self.before.report, &f.resolved),
            ),
            (
                "profile.compare.new",
                "alert",
                f.new.len(),
                Some(Ink::Severity(Level::Warning)),
                titles(&self.after.report, &f.new),
            ),
            ("profile.compare.kept", "minus", kept.len(), None, titles(&self.after.report, &kept)),
        ];
        for (key, icon, count, ink, tip) in groups {
            let c = ink.map_or(p.text_muted, |i| i.color(p));
            let label = i18n::tr!(key, count = count as i64);
            let alpha = if count > 0 { GROUP_FILL } else { GROUP_FILL_NONE };
            let badge = ds::Badge::new(&label)
                .font(&font)
                .color(if count > 0 { c } else { p.text_muted })
                .fill(c.with_alpha(alpha))
                .icon(icons, icon)
                .icon_color(c)
                .size(ds::BadgeSize::Custom(CHIP_H))
                .pad(CHIP_PAD);
            if x + badge.width(text, ds) > r.max_x() - px(10.0) {
                break;
            }
            let chip = badge.paint(&mut Pen { layer, text, icons, ds }, x.round(), mid);
            let tip = if tip.is_empty() { i18n::t("profile.compare.none") } else { tip };
            self.hits.push((chip, CHit::Info, Some(tip)));
            x = chip.max_x() + px(6.0);
        }
    }

    pub(super) fn paint_findings(
        &mut self,
        area: Rect,
        ds: &Ctx<'_>,
        (text, scene, icons): (&mut text_layout::TextSystem, &mut render_api::Scene, &icons::Icons),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(area));
        layer.quad(Quad::filled(area, p.editor_background));
        let head = Rect::new(
            (area.min_x(), area.min_y()),
            (area.size.width, px(ui_components::tree_table::HEADER_H)),
        );
        layer.quad(Quad::filled(head, p.text.with_alpha(0.025)));
        ds::divider((layer, ds), (head.min_x(), head.max_x()), head.max_y() - ds.line());
        let head_font = ds.ui_font(-0.5).with_weight(Font::SEMIBOLD);
        let font = ds.ui_font(-1.0);
        let small = ds.ui_font(-1.5);
        if let Some(id) = icons.id("lightbulb") {
            let s = px(13.0);
            let mid = head.min_y() + head.size.height / 2.0;
            draw_icon(
                (layer, icons),
                (
                    id,
                    Rect::new(((head.min_x() + px(12.0)).round(), (mid - s / 2.0).round()), (s, s)),
                    p.text_muted,
                ),
            );
        }
        let title = i18n::t("profile.compare.findings");
        let shaped = text.shape_line(&title, &head_font);
        draw_text(
            layer,
            (
                &shaped,
                (
                    (head.min_x() + px(32.0)).round(),
                    ds::optical_baseline(head.min_y(), head.size.height, &head_font),
                ),
                p.text,
            ),
        );
        let f = &self.diff.findings;
        let before = Arc::clone(&self.before.report);
        let after = Arc::clone(&self.after.report);
        let sections: [Section<'_>; 3] = [
            (
                "profile.compare.resolved",
                "check",
                f.resolved
                    .iter()
                    .filter_map(|i| {
                        before.findings.get(*i).map(|x| (x, (!self.shown_after).then_some(*i)))
                    })
                    .collect(),
                Some(Ink::Severity(Level::Info)),
            ),
            (
                "profile.compare.new",
                "alert",
                f.new
                    .iter()
                    .filter_map(|i| {
                        after.findings.get(*i).map(|x| (x, self.shown_after.then_some(*i)))
                    })
                    .collect(),
                Some(Ink::Severity(Level::Warning)),
            ),
            (
                "profile.compare.kept",
                "minus",
                f.kept
                    .iter()
                    .filter_map(|(a, b)| {
                        let own = if self.shown_after { *b } else { *a };
                        after.findings.get(*b).map(|x| (x, Some(own)))
                    })
                    .collect(),
                None,
            ),
        ];
        let mut y = head.max_y() + px(6.0);
        let row_h = px(26.0);
        for (key, icon, list, ink) in sections {
            if y + row_h > area.max_y() {
                break;
            }
            let color = ink.map_or(p.text_muted, |i| i.color(p));
            let label = i18n::tr!(key, count = list.len() as i64);
            let ls = text.shape_line(&label, &small.clone().with_weight(Font::SEMIBOLD));
            if let Some(id) = icons.id(icon) {
                let s = px(12.0);
                draw_icon(
                    (layer, icons),
                    (
                        id,
                        Rect::new(
                            ((area.min_x() + px(12.0)).round(), (y + (row_h - s) / 2.0).round()),
                            (s, s),
                        ),
                        color,
                    ),
                );
            }
            draw_text(
                layer,
                (
                    &ls,
                    ((area.min_x() + px(30.0)).round(), ds::optical_baseline(y, row_h, &small)),
                    color,
                ),
            );
            y += row_h;
            if list.is_empty() {
                let none = text.shape_line(&i18n::t("profile.compare.none"), &small);
                draw_text(
                    layer,
                    (
                        &none,
                        (
                            (area.min_x() + px(30.0)).round(),
                            ds::optical_baseline(y - px(4.0), row_h, &small),
                        ),
                        p.text_muted,
                    ),
                );
                y += row_h - px(4.0);
            }
            for (finding, own) in list {
                if y + row_h > area.max_y() {
                    break;
                }
                let row =
                    Rect::new((area.min_x() + px(6.0), y), (area.size.width - px(12.0), row_h));
                let hovered = own.is_some_and(|i| self.hover == Some(CHit::Finding(i)));
                ds::RowHighlight::new(false, hovered)
                    .hover(ds::HoverFill::Tree)
                    .radius(radius::SM)
                    .paint(layer, ds, row);
                let l = level(finding.severity);
                if let Some(id) = icons.id(l.icon()) {
                    let s = px(12.0);
                    draw_icon(
                        (layer, icons),
                        (
                            id,
                            Rect::new(
                                ((row.min_x() + px(24.0)).round(), (y + (row_h - s) / 2.0).round()),
                                (s, s),
                            ),
                            l.color(p),
                        ),
                    );
                }
                let t = analysis::texts(finding);
                let room = row.size.width - px(52.0);
                let shown = ds::ellipsize(text, (&t.title, &font), room);
                let ts = text.shape_line(&shown, &font);
                let tc: Rgba = if ink.is_none() { p.text_muted } else { p.text };
                draw_text(
                    layer,
                    (
                        &ts,
                        ((row.min_x() + px(44.0)).round(), ds::optical_baseline(y, row_h, &font)),
                        tc,
                    ),
                );
                let tip =
                    format!("{} · {}\n{}", analysis::severity(finding.severity), t.title, t.why);
                let hit = own.map_or(CHit::Info, CHit::Finding);
                self.hits.push((row, hit, Some(tip)));
                y += row_h;
            }
            y += px(6.0);
        }
    }
}
