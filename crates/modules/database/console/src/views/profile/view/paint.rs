//! The profile's parts painted: its bar, summary, panel, tables and menus.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{ButtonKind, ButtonSpec, button_size};

/// The height of the bar's controls: the switcher, the buttons, the filter (logical pixels).
const BAR_CONTROL_H: f32 = button_size::MEDIUM;

/// How lit a severity's pill is under the mouse (one filtering by it: all of it).
const SEVERITY_HOVER: f32 = 0.5;

/// A panel's count beside its title: its fill's alpha of the text and the room on each side.
const COUNT_FILL: f32 = 0.08;
const COUNT_PAD: f32 = 6.0;

/// A severity's tone: its pill tinted in it.
fn severity_tone(level: Level) -> Tone {
    match level {
        Level::Info => Tone::Accent,
        Level::Warning => Tone::Warning,
        Level::Critical => Tone::Danger,
    }
}

/// A figure's chip (the summary's, the comparison's): its height, the room on each side,
/// its fill's alpha of its tint (logical pixels).
pub(super) const FIGURE_H: f32 = 22.0;
pub(super) const FIGURE_PAD: f32 = 6.0;
pub(super) const FIGURE_FILL: f32 = 0.05;
/// The summary over the plan (logical pixels): its inset, between severities and between
/// figures; its ground (of the text's color).
const SUMMARY_PAD: f32 = 10.0;
const SEVERITY_GAP: f32 = 6.0;
const FIGURE_GAP: f32 = 6.0;
const SUMMARY_FILL: f32 = 0.018;
/// A row and the panel's heads (logical pixels): an icon, its place, the text's start and the
/// room it leaves, a row's end; a head's text room, its button's room and place, its count's
/// start; a tables' note and its icon; the heads' ground (of the text's color).
const ROW_ICON: f32 = 13.0;
const ROW_ICON_X: f32 = 10.0;
const ROW_TEXT_X: f32 = 32.0;
const ROW_TEXT_ROOM: f32 = 40.0;
const ROW_END: f32 = 10.0;
const HEAD_TEXT_ROOM: f32 = 44.0;
const HEAD_BUTTON_ROOM: f32 = 26.0;
const HEAD_BUTTON_X: f32 = 30.0;
const HEAD_COUNT_X: f32 = 40.0;
const TABLES_NOTE_H: f32 = 30.0;
const NOTE_ICON: f32 = 12.0;
const HEAD_FILL: f32 = 0.025;
/// The panel (logical pixels): its least width, the findings' height when there are none and
/// at least; in a drawer, its shadow's width (its ink of the shadow's color).
const PANEL_LEAST_W: f32 = 80.0;
const NO_FINDINGS_H: f32 = 110.0;
const FINDINGS_LEAST: f32 = 60.0;
const DRAWER_SHADOW_W: f32 = 10.0;
const DRAWER_SHADOW: f32 = 0.12;

impl ProfileView {
    /// A severity's button in the summary (its count, its color): on, as lit as it gets;
    /// under the mouse, part way.
    fn severity_button<'a>(
        &self,
        l: Level,
        text: &'a str,
        p: &ui_components::Palette,
    ) -> ButtonSpec<'a> {
        let on = self.read.model().severity == Some(l);
        let hovered = self.hover == Some(Hit::Severity(l));
        let lit = if on {
            1.0
        } else if hovered {
            SEVERITY_HOVER
        } else {
            0.0
        };
        ButtonSpec::new(ButtonKind::Soft)
            .icon(l.icon())
            .label(text)
            .round()
            .tinted()
            .tone(severity_tone(l))
            .tone_color(l.color(p))
            .hover_amount(lit)
    }

    pub(super) fn paint_summary(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        area: Rect,
        report: &ProfileReport,
    ) {
        let p = ctx.palette;
        let ds = Ctx::new(p, ctx.scale);
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(area));
        layer.quad(Quad::filled(area, p.editor_background));
        layer.quad(Quad::filled(area, p.text.with_alpha(SUMMARY_FILL)));
        ds::Divider::across((area.min_x(), area.max_x()), area.max_y() - ds.line())
            .paint((layer, &ds));
        let mid = (area.min_y() + area.size.height / 2.0).round();
        let label_font = ds.ui_font(type_scale::LABEL);
        let value_font = ds.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
        // The severities on the right, first (they always show).
        let findings = shown_of(report, self.read.model().shown.get());
        let counts = summary::counts(&findings);
        let mut right = area.max_x() - px(SUMMARY_PAD);
        for (l, n) in counts.iter().rev() {
            let text = summary::count_text(*l, *n);
            let spec = self.severity_button(*l, &text, p);
            let h = px(button_size::SMALL);
            let w = ds::button_width((ctx.text, &ds), &spec, h);
            let r = Rect::new(((right - w).round(), (mid - h / 2.0).round()), (w, h));
            ds::button(&mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, r, spec);
            self.hits.push((r, Hit::Severity(*l), Some(i18n::t("profile.view.severity_tip"))));
            right = r.min_x() - px(SEVERITY_GAP);
        }
        if counts.is_empty() && report.profile.depth.runs() {
            let text = i18n::t("profile.view.no_problems");
            let shaped = ctx.text.shape_line(&text, &label_font);
            let x = right - shaped.width;
            draw_text(
                layer,
                (
                    &shaped,
                    (x.round(), ds::optical_baseline(area.min_y(), area.size.height, &label_font)),
                    p.vcs_added,
                ),
            );
            right = x - px(SUMMARY_PAD);
        }
        // The figures, from the left, as many as fit.
        let mut x = area.min_x() + px(SUMMARY_PAD);
        for (i, pill) in summary::pills(report).into_iter().enumerate() {
            let tint = if pill.warn { p.warning } else { p.text };
            let badge = ds::Badge::new(&pill.value)
                .font(&value_font)
                .lead(&pill.label)
                .lead_font(&label_font)
                .color(tint)
                .fill(tint.with_alpha(FIGURE_FILL))
                .icon(ctx.icons, pill.icon)
                .icon_color(if pill.warn { p.warning } else { p.text_muted })
                .size(ds::BadgeSize::Custom(FIGURE_H))
                .pad(FIGURE_PAD)
                .radius(radius::SM);
            if x + badge.width(ctx.text, &ds) > right - px(space::SM) {
                break;
            }
            let r = badge.paint(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                x.round(),
                mid,
            );
            self.hits.push((r, Hit::Pill(i), Some(format!("{}: {}", pill.label, pill.tip))));
            x = r.max_x() + px(FIGURE_GAP);
        }
    }

    pub(super) fn paint_compact(&mut self, ctx: &mut ViewerPaint<'_>, area: Rect) {
        let p = ctx.palette;
        let ds = Ctx::new(p, ctx.scale);
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(area));
        layer.quad(Quad::filled(area, p.editor_background));
        ds::Divider::across((area.min_x(), area.max_x()), area.max_y() - ds.line())
            .paint((layer, &ds));
        let font = ds.ui_font(type_scale::SECONDARY);
        let Some(report) = self.report().cloned() else { return };
        let findings = shown_of(&report, self.read.model().shown.get());
        let listed = self.listed();
        let mut y = area.min_y() + px(space::XS);
        for &i in listed.iter().take(4) {
            let Some(f) = findings.get(i) else { continue };
            let row = Rect::new((area.min_x(), y), (area.size.width, px(layout::COMPACT_ROW)));
            ds::RowHighlight::new(
                self.selected_finding == Some(i),
                self.hover == Some(Hit::Compact(i)),
            )
            .selected_fill(p.tree_selection)
            .hover(ds::HoverFill::Tree)
            .radius(0.0)
            .paint(layer, &ds, row);
            let l = figures::level(f.severity);
            let color = if f.is_problem() { l.color(p) } else { p.heat(f.impact as f32) };
            let icon = if f.is_problem() { l.icon() } else { "flame" };
            if let Some(id) = ctx.icons.id(icon) {
                let s = px(ROW_ICON);
                draw_icon(
                    (layer, ctx.icons),
                    (
                        id,
                        Rect::new(
                            (
                                (row.min_x() + px(ROW_ICON_X)).round(),
                                (row.min_y() + (row.size.height - s) / 2.0).round(),
                            ),
                            (s, s),
                        ),
                        color,
                    ),
                );
            }
            let share = figures::share(f.impact);
            let share_shaped = ctx.text.shape_line(&share, &font);
            let title = analysis::texts(f).title;
            let room = row.size.width - px(ROW_TEXT_ROOM) - share_shaped.width - px(space::LG);
            let title = ds::ellipsize(ctx.text, (&title, &font), room);
            let shaped = ctx.text.shape_line(&title, &font);
            let base = ds::optical_baseline(row.min_y(), row.size.height, &font);
            draw_text(layer, (&shaped, ((row.min_x() + px(ROW_TEXT_X)).round(), base), p.text));
            draw_text(
                layer,
                (
                    &share_shaped,
                    ((row.max_x() - px(ROW_END) - share_shaped.width).round(), base),
                    p.text_muted,
                ),
            );
            self.hits.push((row, Hit::Compact(i), Some(analysis::texts(f).why)));
            y += px(layout::COMPACT_ROW);
        }
    }

    pub(super) fn paint_panel(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        area: Rect,
        report: &Arc<ProfileReport>,
    ) {
        let p = ctx.palette;
        let ds = Ctx::new(p, ctx.scale);
        paint_panel_ground((ctx.scene.push_layer(Some(area)), &ds), area, self.laid.drawer);
        let findings = shown_of(report, self.read.model().shown.get());
        let listed: Vec<usize> = self.listed();
        let list: Vec<&Finding> = listed.iter().filter_map(|&i| findings.get(i).copied()).collect();
        let selected = self.selected_finding.and_then(|s| listed.iter().position(|&l| l == s));
        // The two parts' heights: the findings as tall as they need, at most 58 %.
        let [f_head, f_area, d_head, d_area] =
            self.panel_parts((ctx.text, &ds), area, (&list, report));
        // The heads.
        let node = self.selected_node();
        let problems = findings.iter().filter(|f| f.is_problem()).count();
        let details_title = details_title(report, node);
        for (r, title, icon, count, close) in [
            (
                f_head,
                i18n::t("profile.view.findings"),
                "lightbulb",
                Some(problems),
                self.laid.drawer,
            ),
            (d_head, details_title, "info", None, false),
        ] {
            let layer = ctx.scene.push_layer(Some(r));
            let mut pen = Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
            self.paint_panel_head(&mut pen, (r, area.min_y()), (&title, icon, count, close));
        }
        let can_insert = self.runner().and_then(Runner::file).is_some();
        let ignored = report.findings.len().saturating_sub(self.read.model().shown.get().len());
        self.findings.paint(ListPaint {
            area: f_area,
            scale: ctx.scale,
            text: ctx.text,
            scene: ctx.scene,
            palette: p,
            icons: ctx.icons,
            report,
            findings: &list,
            generation: self.read.model().shown_generation
                + self.read.model().severity.map_or(0, |l| l as u64 * 1000),
            selected,
            ignored,
            can_insert,
        });
        let key = (node, self.read.model().shown_generation);
        if self.details_for != Some(key) {
            self.sections = details::sections(report, node, &findings);
            self.details_for = Some(key);
            self.details.scroll = 0.0;
        }
        let sections = std::mem::take(&mut self.sections);
        let painter = ui_components::Painter {
            text: ctx.text,
            scene: ctx.scene,
            palette: p,
            icons: ctx.icons,
        };
        self.details.paint(painter, (ctx.scale, d_area), &sections);
        self.sections = sections;
    }

    /// The panel's parts in `area`: the findings' head and list (as tall as they need, at
    /// most 58 %), the details' head and room. Kept as the view's areas.
    fn panel_parts(
        &mut self,
        (text, ds): (&mut text_layout::TextSystem, &Ctx<'_>),
        area: Rect,
        (list, report): (&[&Finding], &Arc<ProfileReport>),
    ) -> [Rect; 4] {
        let px = |v: f32| ds.px(v);
        let head = px(PANEL_HEAD);
        let width = (area.size.width - px(space::XL)).max(px(PANEL_LEAST_W));
        let cards_h = self
            .findings
            .cards(
                (text, ds),
                (
                    width,
                    self.read.model().shown_generation
                        + self.read.model().severity.map_or(0, |l| l as u64 * 1000),
                ),
                (list, report),
            )
            .height;
        let wanted = if list.is_empty() { px(NO_FINDINGS_H) } else { cards_h + px(space::XL) };
        let usable = (area.size.height - head * 2.0).max(0.0);
        let findings_h = wanted.min((usable * 0.58).round()).max(px(FINDINGS_LEAST).min(usable));
        let f_head = Rect::new((area.min_x(), area.min_y()), (area.size.width, head));
        let f_area = Rect::new((area.min_x(), f_head.max_y()), (area.size.width, findings_h));
        let d_head = Rect::new((area.min_x(), f_area.max_y()), (area.size.width, head));
        let d_area = Rect::new(
            (area.min_x(), d_head.max_y()),
            (area.size.width, (area.max_y() - d_head.max_y()).max(0.0)),
        );
        self.findings_area = f_area;
        self.details_area = d_area;
        self.panel_heads = [f_head, d_head];
        [f_head, f_area, d_head, d_area]
    }

    /// A head of the panel `r` (below `top`, a line above it too): its icon, its title, a
    /// count, the drawer's ×.
    fn paint_panel_head(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (r, top): (Rect, f32),
        (title, icon, count, close): (&str, &str, Option<usize>, bool),
    ) {
        let p = pen.ds.palette;
        let px = |v: f32| pen.ds.px(v);
        let head_font = pen.ds.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
        pen.layer.quad(Quad::filled(r, p.text.with_alpha(HEAD_FILL)));
        ds::Divider::across((r.min_x(), r.max_x()), r.max_y() - pen.ds.line())
            .paint((pen.layer, pen.ds));
        if r.min_y() > top {
            ds::Divider::across((r.min_x(), r.max_x()), r.min_y()).paint((pen.layer, pen.ds));
        }
        let mid = r.min_y() + r.size.height / 2.0;
        if let Some(id) = pen.icons.id(icon) {
            let s = px(ROW_ICON);
            draw_icon(
                (pen.layer, pen.icons),
                (
                    id,
                    Rect::new(
                        ((r.min_x() + px(space::MD)).round(), (mid - s / 2.0).round()),
                        (s, s),
                    ),
                    p.text_muted,
                ),
            );
        }
        let mut room = r.size.width - px(HEAD_TEXT_ROOM);
        if close {
            room -= px(HEAD_BUTTON_ROOM);
        }
        let shown = ds::ellipsize(pen.text, (title, &head_font), room);
        let shaped = pen.text.shape_line(&shown, &head_font);
        let base = ds::optical_baseline(r.min_y(), r.size.height, &head_font);
        draw_text(pen.layer, (&shaped, ((r.min_x() + px(ROW_TEXT_X)).round(), base), p.text));
        if let Some(n) = count.filter(|n| *n > 0) {
            let text = n.to_string();
            ds::Badge::new(&text)
                .fill_alpha(COUNT_FILL)
                .size(ds::BadgeSize::Small)
                .pad(COUNT_PAD)
                .paint(pen, r.min_x() + px(HEAD_COUNT_X) + shaped.width, mid);
        }
        if close {
            let cr = ds::square_button(
                pen.ds,
                (r.max_x() - px(HEAD_BUTTON_X), mid),
                button_size::COMPACT,
            );
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon("x")
                .hovered(self.hover == Some(Hit::DrawerClose));
            ds::button(pen, cr, spec);
            self.hits.push((cr, Hit::DrawerClose, Some(i18n::t("profile.view.drawer_close"))));
        }
    }

    /// The tables' view in `area`: its table, and under it what's said of the statistics
    /// (being read, or not to be had).
    pub(super) fn paint_tables(
        &mut self,
        ctx: &mut ViewerPaint<'_>,
        area: Rect,
        report: &Arc<ProfileReport>,
    ) {
        self.ask_stats();
        self.rebuild_tables(report, area.size.width / ctx.scale.max(0.01) - 12.0);
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let px = |v: f32| ds.px(v);
        let note = self.tables_note();
        let note_h = if note.is_some() { px(TABLES_NOTE_H).round() } else { 0.0 };
        let table_area = Rect::new(
            (area.min_x(), area.min_y()),
            (area.size.width, (area.size.height - note_h).max(0.0)),
        );
        self.tables.paint(TablePaint {
            bounds: table_area,
            scale: ctx.scale,
            text: ctx.text,
            scene: ctx.scene,
            palette: ctx.palette,
            icons: ctx.icons,
        });
        if let Some(note) = note {
            let p = ctx.palette;
            let r = Rect::new((area.min_x(), table_area.max_y()), (area.size.width, note_h));
            let layer = ctx.scene.push_layer(Some(r));
            layer.quad(Quad::filled(r, p.editor_background));
            layer.quad(Quad::filled(r, p.text.with_alpha(HEAD_FILL)));
            ds::Divider::across((r.min_x(), r.max_x()), r.min_y()).paint((layer, &ds));
            let font = ds.ui_font(type_scale::LABEL);
            if let Some(id) = ctx.icons.id("info") {
                let s = px(NOTE_ICON);
                draw_icon(
                    (layer, ctx.icons),
                    (
                        id,
                        Rect::new(
                            (
                                (r.min_x() + px(space::MD)).round(),
                                (r.min_y() + (r.size.height - s) / 2.0).round(),
                            ),
                            (s, s),
                        ),
                        p.text_muted,
                    ),
                );
            }
            let shown = ds::ellipsize(ctx.text, (&note, &font), r.size.width - px(HEAD_TEXT_ROOM));
            let shaped = ctx.text.shape_line(&shown, &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (
                        (r.min_x() + px(ROW_TEXT_X)).round(),
                        ds::optical_baseline(r.min_y(), r.size.height, &font),
                    ),
                    p.text_muted,
                ),
            );
            self.hits.push((r, Hit::TablesNote, Some(note)));
        }
    }
}

/// Of `report`'s findings, those at `shown`.
pub(super) fn shown_of<'a>(report: &'a ProfileReport, shown: &[usize]) -> Vec<&'a Finding> {
    shown.iter().filter_map(|&i| report.findings.get(i)).collect()
}

mod bar;

/// The panel's ground; in a drawer over the tree, a shadow along its left and a line.
fn paint_panel_ground((layer, ds): (&mut render_api::Layer, &Ctx<'_>), area: Rect, drawer: bool) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    if drawer {
        // Over the tree: a shadow along its left.
        let shadow = Rect::new(
            (area.min_x() - px(DRAWER_SHADOW_W), area.min_y()),
            (px(DRAWER_SHADOW_W), area.size.height),
        );
        layer.quad(Quad::filled(shadow, p.shadow.with_alpha(DRAWER_SHADOW)));
    }
    layer.quad(Quad::filled(area, p.editor_background));
    if drawer {
        ds::Divider::down(area.min_x(), (area.min_y(), area.max_y())).paint((layer, ds));
    }
}

/// The details' title: the step chosen's, else the statement's.
fn details_title(report: &ProfileReport, node: Option<NodeId>) -> String {
    match node.and_then(|n| report.profile.get(n)) {
        Some(n) => format!(
            "{} · {}",
            i18n::t("profile.view.details_title"),
            database::profile::export::head(n)
        ),
        None => format!(
            "{} · {}",
            i18n::t("profile.view.details_title"),
            i18n::t("profile.view.details_statement")
        ),
    }
}
