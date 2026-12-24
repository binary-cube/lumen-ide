//! The profile's bar: the modes, comparing, the filter, the tools, the export, the drawer,
//! the badges on the right and the statement between them — what doesn't fit dropped first.

use super::*;

/// The profile's bar, as drawn and as its widths are counted (logical pixels): between its
/// parts, between its tools, a tool's icon trimmed, the drawer's button's room besides its
/// icon, a badge's room besides its label, the filter's width (and narrowed), the statement
/// shown only with this much room.
const BAR_GAP: f32 = 6.0;
const TOOL_GAP: f32 = 2.0;
const ICON_TRIM: f32 = 2.0;
const DRAWER_EXTRA: f32 = 22.0;
const BADGE_ROOM: f32 = 14.0;
const FILTER_W: f32 = 190.0;
const FILTER_NARROW_W: f32 = 130.0;
const STATEMENT_LEAST: f32 = 120.0;

/// The badges shown, their widths, and whether the profile ran (their tips say it).
type ShownBadges<'a> = (&'a [(String, Tone, Hit)], &'a [f32], bool);

impl ProfileView {
    /// The modes as segments from `x` (a mode not available here disabled), each its tip.
    fn paint_mode_segments(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x, mid): (f32, f32),
        labels: &[&str],
    ) {
        let selected = ProfileMode::ALL.iter().position(|m| *m == self.mode).unwrap_or(0);
        let hovered = match self.hover {
            Some(Hit::Mode(i)) => Some(i),
            _ => None,
        };
        let disabled: Vec<usize> = ProfileMode::ALL
            .iter()
            .enumerate()
            .filter(|(_, m)| !m.available())
            .map(|(i, _)| i)
            .collect();
        let spec = ds::SegmentedSpec { right: 0.0, mid, labels, selected, hovered };
        let look = ds::SegmentedLook {
            height: BAR_CONTROL_H,
            place: ds::SegmentPlace::Left(x),
            disabled: &disabled,
            icons: &[],
            ground: None,
        };
        let hits = &mut self.hits;
        ds::segmented_styled(pen, (spec, look), |i, seg| {
            let tip = ProfileMode::ALL.get(i).map(|m| m.label());
            hits.push((seg, Hit::Mode(i), tip));
        });
    }

    /// The filter: its field where there's room (its caret only while the view has the
    /// keyboard), else an icon alone (the field isn't there to be pressed).
    fn paint_filter(&mut self, pen: &mut Pen<'_, '_>, (fr, field): (Rect, bool), focused: bool) {
        if field {
            let placeholder = i18n::t("profile.view.filter");
            self.filter.paint(pen, (fr, self.typing && focused), &placeholder);
        } else {
            self.filter.forget();
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon("search")
                .hovered(self.hover == Some(Hit::Filter));
            ds::button(pen, fr, spec);
        }
        self.hits.push((fr, Hit::Filter, Some(i18n::t("profile.view.filter_tip"))));
    }

    /// The statement in its room on the bar (when there's enough), one line, its whole text as
    /// the tip.
    fn paint_statement(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (sx, room, bar): (f32, f32, Rect),
        statement: &str,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let p = ds.palette;
        if room <= px(STATEMENT_LEAST) {
            return;
        }
        let code = ds.code_font(-1.5);
        let one = kernel::text::one_line(statement).into_owned();
        let shown = ds::ellipsize(pen.text, (&one, &code), room);
        let metrics = pen.text.metrics(&code);
        ui_components::code_tokens::draw_code(
            pen.layer,
            pen.text,
            ui_components::CodeLine {
                source: &shown,
                extension: "sql",
                font: &code,
                x: sx,
                baseline: ui_kit::centered_baseline(bar.min_y(), bar.size.height, &metrics),
                palette: p,
                max_x: sx + room,
            },
        );
        let tip = format!("{}\n{}", i18n::t("console.plan_statement_tip"), statement);
        self.hits.push((
            Rect::new((sx, bar.min_y()), (room, bar.size.height)),
            Hit::Statement,
            Some(tip),
        ));
    }

    /// A soft button of the bar opening a menu (▾): its icon, its label if any.
    fn menu_button<'a>(&self, icon: &'a str, label: Option<&'a str>, hit: Hit) -> ButtonSpec<'a> {
        let spec = ButtonSpec::new(ButtonKind::Soft)
            .icon(icon)
            .menu(true)
            .hovered(self.hover == Some(hit));
        match label {
            Some(label) => spec.label(label),
            None => spec,
        }
    }

    /// A button of the bar, with its tip.
    fn bar_button(
        &mut self,
        pen: &mut Pen<'_, '_>,
        r: Rect,
        (spec, hit, tip): (ButtonSpec<'_>, Hit, String),
    ) -> Rect {
        ds::button(pen, r, spec);
        self.hits.push((r, hit, Some(tip)));
        r
    }

    /// The bar's badges, from `right` leftwards, never over what's on the left (`left_end`),
    /// each with its tip (`analyze`: the profile ran). Gives where they end.
    fn paint_badges(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (badges, widths, analyze): ShownBadges<'_>,
        (mut right, left_end, mid): (f32, f32, f32),
    ) -> f32 {
        let px = |v: f32| pen.ds.px(v);
        for ((label, tone, hit), w) in badges.iter().zip(widths) {
            if right - w < left_end + px(space::XS) {
                break;
            }
            let r = ds::Badge::new(label).tone(*tone).paint_right(pen, right, mid);
            self.hits.push((r, hit.clone(), Some(badge_tip(hit, analyze))));
            right = r.min_x() - px(BAR_GAP);
        }
        right
    }

    pub(in super::super) fn paint_bar(&mut self, ctx: &mut ViewerPaint<'_>, bar: Rect) {
        let p = ctx.palette;
        let ds = Ctx::new(p, ctx.scale);
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(bar));
        layer.quad(Quad::filled(bar, p.editor_background));
        ds::Divider::across((bar.min_x(), bar.max_x()), bar.max_y() - ds.line())
            .paint((layer, &ds));
        // Pressed only where it's drawn this time.
        self.filter.forget();
        let Some(set) = self.read.model().set.get().clone() else { return };
        let report = set.report.clone();
        let mid = (bar.min_y() + bar.size.height / 2.0).round();
        let h = px(BAR_CONTROL_H);
        let mut x = bar.min_x() + px(space::SM);
        let right = bar.max_x() - px(space::SM);
        // The right: the engine, ANALYZE / EXPLAIN, rolled back.
        let badges = bar_badges(&set);
        // What the left needs; what's dropped when the room is short.
        let small = ds.ui_font(type_scale::LABEL);
        let badge_w = |text: &mut text_layout::TextSystem, l: &str| {
            text.shape_line(l, &small).width + px(BADGE_ROOM) + px(BAR_GAP)
        };
        let mode_labels: Vec<String> = ProfileMode::ALL.iter().map(|m| m.label()).collect();
        let mode_refs: Vec<&str> = mode_labels.iter().map(String::as_str).collect();
        let mode_label = self.mode.label();
        let mode_spec = self.menu_button(self.mode.icon(), Some(&mode_label), Hit::ModeMenu);
        let switcher_w = if self.laid.switcher_menu {
            ds::button_width((ctx.text, &ds), &mode_spec, h)
        } else {
            ds::segmented_width(ctx.text, &ds, &mode_refs)
        };
        let export_label = i18n::t("profile.view.export");
        let export_spec = self.menu_button("download", Some(&export_label), Hit::Export);
        let export_w = ds::button_width((ctx.text, &ds), &export_spec, h);
        let icon_w = px(button_size::LARGE);
        // Compare ▾ (an icon alone when the switcher is a menu), on while compared.
        let compare_label = i18n::t("profile.compare.button");
        let label = (!self.laid.switcher_menu).then_some(compare_label.as_str());
        let compare_spec =
            self.menu_button("compare", label, Hit::Compare).on(self.compare.is_some());
        let compare_w = ds::button_width((ctx.text, &ds), &compare_spec, h);
        let services = matches!(self.source(), Source::Services(_));
        let drawer = !self.laid.mode_wide;
        let widths = BarWidths {
            switcher: switcher_w,
            compare: compare_w,
            export: export_w,
            icon: icon_w,
            drawer,
        };
        let fixed = widths.fixed(&ds);
        let badge_ws: Vec<f32> = badges.iter().map(|(l, ..)| badge_w(ctx.text, l)).collect();
        let tools = (2 + usize::from(services)) as f32 * icon_w;
        let room = bar.size.width - px(space::LG);
        let BarFit { filter_w, show_badges, more, tools } =
            fit_bar((fixed, tools, icon_w), &badge_ws, (room, (px(FILTER_W), px(FILTER_NARROW_W))));
        // The badges, from the right, never over what's on the left.
        let left_end = bar.min_x() + widths.left(&ds, (filter_w, tools));
        let mut pen = Pen { layer: &mut *layer, text: &mut *ctx.text, icons: ctx.icons, ds: &ds };
        let shown = (&badges[..show_badges], &badge_ws[..show_badges], set.analyze);
        let right = self.paint_badges(&mut pen, shown, (right, left_end, mid));
        let at = |x: f32, w: f32| Rect::new((x, mid - h / 2.0), (w, h));
        // The switcher.
        if self.laid.switcher_menu {
            let tip = i18n::t("profile.view.mode_tip");
            let r = self.bar_button(&mut pen, at(x, switcher_w), (mode_spec, Hit::ModeMenu, tip));
            x = r.max_x() + px(space::SM);
        } else {
            self.paint_mode_segments(&mut pen, (x, mid), &mode_refs);
            x += switcher_w + px(space::SM);
        }
        // Compare ▾.
        let tip = i18n::t("profile.compare.button_tip");
        let r = self.bar_button(&mut pen, at(x, compare_w), (compare_spec, Hit::Compare, tip));
        x = r.max_x() + px(BAR_GAP);
        // The filter.
        let fr = at(x, filter_w);
        self.paint_filter(&mut pen, (fr, filter_w > icon_w), ctx.focused);
        x = fr.max_x() + px(BAR_GAP);
        // The tools.
        for (hit, icon, tip) in bar_tools(more, services) {
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon(icon)
                .hovered(self.hover.as_ref() == Some(&hit));
            let r = self.bar_button(&mut pen, at(x, icon_w - px(ICON_TRIM)), (spec, hit, tip));
            x = r.max_x() + px(TOOL_GAP);
        }
        // Export ▾.
        let tip = i18n::t("profile.view.export_tip");
        let er = at(x + px(space::XS), export_w);
        x = self.bar_button(&mut pen, er, (export_spec, Hit::Export, tip)).max_x() + px(BAR_GAP);
        // The panel's drawer.
        if drawer {
            let count =
                report.as_ref().map_or(0, |r| r.findings.iter().filter(|f| f.is_problem()).count());
            let count = count.to_string();
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon("lightbulb")
                .label(&count)
                .on(self.drawer_open)
                .hovered(self.hover == Some(Hit::Drawer));
            let tip = i18n::t("profile.view.drawer_tip");
            let r = self.bar_button(
                &mut pen,
                at(x, icon_w + px(DRAWER_EXTRA)),
                (spec, Hit::Drawer, tip),
            );
            x = r.max_x() + px(BAR_GAP);
        }
        // The statement, between them.
        let room = right - px(space::SM) - (x + px(BAR_GAP));
        self.paint_statement(&mut pen, (x + px(BAR_GAP), room, bar), &set.statement);
    }
}

/// The bar's badges, from the right: rolled back, analyzed or estimated, the engine.
fn bar_badges(set: &PlanSet) -> Vec<(String, Tone, Hit)> {
    let mut badges: Vec<(String, Tone, Hit)> = Vec::new();
    if set.rolled_back {
        badges.push((i18n::t("console.plan_rolled_back"), Tone::Warning, Hit::RolledBack));
    }
    let depth =
        i18n::t(if set.analyze { "console.plan_analyzed" } else { "console.plan_estimated" });
    badges.push((depth, if set.analyze { Tone::Accent } else { Tone::Neutral }, Hit::Depth));
    if let Some(r) = &set.report {
        let e = &r.profile.engine;
        let mut engine = if e.name.is_empty() { e.driver.clone() } else { e.name.clone() };
        if let Some(v) = &e.version {
            engine = format!("{engine} {v}");
        }
        if !engine.trim().is_empty() {
            badges.push((engine, Tone::Neutral, Hit::Engine));
        }
    }
    badges
}

/// What a bar's badge says under the mouse.
fn badge_tip(hit: &Hit, analyze: bool) -> String {
    match hit {
        Hit::Depth if analyze => i18n::t("console.plan_analyzed_tip"),
        Hit::Depth => i18n::t("console.plan_estimated_tip"),
        Hit::RolledBack => i18n::t("console.plan_rolled_back_tip"),
        _ => i18n::t("profile.view.engine_tip"),
    }
}

/// The bar's tools: an "…" alone when they don't fit, else expanding and collapsing all, and
/// opening in a tab (from the Services window).
fn bar_tools(more: bool, services: bool) -> Vec<(Hit, &'static str, String)> {
    if more {
        vec![(Hit::More, "more-horizontal", i18n::t("console.tip_more"))]
    } else {
        let mut v = vec![
            (Hit::ExpandAll, "chevrons-expand", i18n::t("console.plan_expand_all")),
            (Hit::CollapseAll, "chevrons-collapse", i18n::t("console.plan_collapse_all")),
        ];
        if services {
            v.push((Hit::OpenInTab, "arrow-up-right", i18n::t("profile.view.open_in_tab")));
        }
        v
    }
}

/// What the profile's bar shows in its room ([`fit_bar`]).
struct BarFit {
    /// The filter's width (an icon's when there's no room for its field).
    filter_w: f32,
    /// How many badges from the right.
    show_badges: usize,
    /// The tools folded under "…".
    more: bool,
    /// The tools' width.
    tools: f32,
}

/// What fits in the bar's `room`, given what's always there (`fixed`), the tools and an
/// icon's width, the badges' widths: first the filter narrows (from `wide` to `narrow`), then
/// the badges go from the left (one always stays), then the tools fold under "…", then the
/// filter becomes an icon.
fn fit_bar(
    (fixed, mut tools, icon_w): (f32, f32, f32),
    badge_ws: &[f32],
    (room, (wide, narrow)): (f32, (f32, f32)),
) -> BarFit {
    let mut filter_w = wide;
    let shown = |n: usize| badge_ws.iter().take(n).sum::<f32>();
    let mut show_badges = badge_ws.len();
    let mut more = false;
    if fixed + tools + filter_w + shown(show_badges) > room {
        filter_w = narrow;
    }
    while show_badges > 1 && fixed + tools + filter_w + shown(show_badges) > room {
        show_badges -= 1;
    }
    if fixed + tools + filter_w + shown(show_badges) > room {
        more = true;
        tools = icon_w;
    }
    if fixed + tools + filter_w > room {
        filter_w = icon_w;
    }
    BarFit { filter_w, show_badges, more, tools }
}

/// The widths of what the profile's bar always shows on its left.
struct BarWidths {
    switcher: f32,
    compare: f32,
    export: f32,
    /// An icon button's.
    icon: f32,
    /// The panel's drawer is there (the view isn't wide).
    drawer: bool,
}

impl BarWidths {
    /// What's always there, with its gaps (the filter and the tools apart).
    fn fixed(&self, ds: &Ctx) -> f32 {
        let px = |v: f32| ds.px(v);
        self.switcher
            + self.compare
            + px(BAR_GAP)
            + self.export
            + px(space::LG)
            + if self.drawer { self.icon + px(space::XL) } else { 0.0 }
    }

    /// Where the left ends, from the bar's start (the filter's and the tools' widths given).
    fn left(&self, ds: &Ctx, (filter, tools): (f32, f32)) -> f32 {
        let px = |v: f32| ds.px(v);
        px(space::SM)
            + self.switcher
            + px(space::SM)
            + self.compare
            + px(BAR_GAP)
            + filter
            + px(BAR_GAP)
            + tools
            + px(space::XS)
            + self.export
            + px(BAR_GAP)
            + if self.drawer { self.icon + px(DRAWER_EXTRA + BAR_GAP) } else { 0.0 }
    }
}
