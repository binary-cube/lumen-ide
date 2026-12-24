//! The modules and frameworks: when the modules' data loads, the list with each one's state, the
//! frameworks of the project.

use super::*;
use crate::ds::radius;
use crate::ds::space;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

impl SettingsView {
    /// The "Module" section: the project's frameworks (switches, with why each is on) and
    /// the modules that are always on.
    pub(super) fn paint_modules(&mut self, model: &SettingsModel, area: SectionArea<'_, '_>) {
        let SectionArea { layer, text, icons, ctx, x0, top, width } = area;
        let bottom =
            paint_module_summary(model, SectionArea { layer, text, icons, ctx, x0, top, width });
        let top = bottom + ctx.px(LIST_TOP);
        let small = ctx.ui_font(type_scale::SECONDARY);
        let small_m = text.metrics(&small);
        let mut rows = ModuleRows {
            layer,
            text,
            icons,
            ctx,
            x0,
            width,
            row_h: ctx.px(MODULE_ROW_H),
            strong: ctx.ui_font(type_scale::BODY).with_weight(text_layout::Font::SEMIBOLD),
            small,
            small_m,
        };
        let y = self.paint_module_loading(model, &mut rows, top);
        let y = self.paint_module_list(model, &mut rows, y);
        self.paint_framework_list(model, &mut rows, y + ctx.px(LIST_TOP));
    }

    /// How the modules' data loads (on demand / at startup), from `top`, with a note on
    /// what the choice means; returns the y below it.
    pub(super) fn paint_module_loading(
        &mut self,
        model: &SettingsModel,
        rows: &mut ModuleRows<'_, '_>,
        top: f32,
    ) -> f32 {
        let ctx = rows.ctx;
        let px = |v: f32| ctx.px(v);
        let (layer, text, x0) = (&mut *rows.layer, &mut *rows.text, rows.x0);
        let mut y = ds::section_title(
            &mut Pen { layer, text, icons: rows.icons, ds: ctx },
            (x0, top),
            (&i18n::t("settings.module_loading"), Some(&i18n::t("settings.module_loading_detail"))),
        );
        y += px(LOADING_TOP);
        let mid = y + px(space::LG);
        let mut x = x0;
        for (startup, key) in
            [(false, "settings.loading_on_demand"), (true, "settings.loading_startup")]
        {
            let action = SettingsAction::SetModulesAtStartup(startup);
            let hovered = self.hover.as_ref() == Some(&action);
            let selected = model.modules_at_startup == startup;
            let r = ds::choice(
                &mut Pen { layer, text, icons: rows.icons, ds: ctx },
                ds::ChoiceSpec { x, mid, label: &i18n::t(key), selected, hovered },
            );
            self.module_hits.push((r, action));
            x = r.max_x() + px(space::SM);
        }
        y += px(LOADING_STEP);
        let note = i18n::t(if model.modules_at_startup {
            "settings.loading_startup_note"
        } else {
            "settings.loading_on_demand_note"
        });
        let note = ds::ellipsize(text, (&note, &rows.small), rows.width);
        let shaped = text.shape_line(&note, &rows.small);
        draw_text(
            layer,
            (&shaped, (x0, (y + rows.small_m.ascent).round()), ctx.fade(ctx.palette.text_muted)),
        );
        y + px(LOADING_ROOM)
    }

    /// Every module: on / off (once applied: "Apply now", or the next start), its data at startup, its state; from
    /// `y`, returns the y below them.
    pub(super) fn paint_module_list(
        &mut self,
        model: &SettingsModel,
        rows: &mut ModuleRows<'_, '_>,
        y: f32,
    ) -> f32 {
        let ctx = rows.ctx;
        let px = |v: f32| ctx.px(v);
        let mut y = ds::section_title(
            &mut Pen { layer: rows.layer, text: rows.text, icons: rows.icons, ds: ctx },
            (rows.x0, y),
            (&i18n::t("settings.core_modules"), Some(&i18n::t("settings.core_modules_detail"))),
        );
        y += px(space::MD);
        let labels = (i18n::t("settings.module_at_startup"), i18n::t("settings.module_hidden"));
        // By group (the folders of modules), each under its caption as the pages' groups
        // are in the list on the left, in the order they come; the ones of no group last.
        let mut groups: Vec<&str> = Vec::new();
        for row in &model.modules {
            if !groups.contains(&row.group.as_str()) {
                groups.push(&row.group);
            }
        }
        groups.sort_by_key(|g| g.is_empty());
        for (i, group) in groups.iter().enumerate() {
            if !group.is_empty() {
                if i > 0 {
                    y += px(MODULE_GROUP_GAP);
                }
                let mut pen = ui_components::ds::Pen {
                    layer: rows.layer,
                    text: rows.text,
                    icons: rows.icons,
                    ds: ctx,
                };
                y = ui_components::form::nav_caption(
                    &mut pen,
                    (rows.x0, y, rows.width),
                    (group, false),
                );
                y += px(space::XS);
            }
            for row in model.modules.iter().filter(|r| r.group == *group) {
                let r = Rect::new((rows.x0, y), (rows.width, rows.row_h));
                self.paint_module_row(rows, (row, r), (&labels, model.modules_at_startup));
                y += rows.row_h + px(space::XS);
            }
        }
        y
    }

    /// A module's row `r`: its switch, name and description, "hidden" and "at startup" with
    /// their checkboxes (`labels`), and why it's in its state.
    pub(super) fn paint_module_row(
        &mut self,
        rows: &mut ModuleRows<'_, '_>,
        (row, r): (&ModuleRow, Rect),
        (labels, modules_at_startup): (&(String, String), bool),
    ) {
        let (at_startup, hidden_label) = (labels.0.as_str(), labels.1.as_str());
        let ctx = rows.ctx;
        let palette = ctx.palette;
        let px = |v: f32| ctx.px(v);
        let locked = row.enabled && !row.required_by.is_empty();
        let toggle = SettingsAction::ToggleModule(row.id.clone());
        let row_hovered = self.hover.as_ref() == Some(&toggle);
        row_hover((&mut *rows.layer, ctx), r, row_hovered);
        let mid = r.min_y() + r.size.height / 2.0;
        let switch = ds::switch(
            (&mut *rows.layer, ctx),
            (rows.x0 + px(space::MD), mid),
            (row.enabled, row_hovered),
        );
        // Its icon, then its name.
        let icon_size = px(ROW_ICON);
        let icon_x = switch.max_x() + px(SWITCH_GAP);
        if let Some(id) = rows.icons.id(row.icon).or_else(|| rows.icons.id("modules")) {
            let at = Rect::new((icon_x, (mid - icon_size / 2.0).round()), (icon_size, icon_size));
            let color = if row.enabled { palette.text } else { palette.text_muted };
            ui_kit::draw_icon((&mut *rows.layer, rows.icons), (id, at, ctx.fade(color)));
        }
        let tx = icon_x + icon_size + px(space::MD);
        // On the right: "at startup", then the state.
        let preload = SettingsAction::TogglePreload(row.id.clone());
        let can_preload = row.enabled && !modules_at_startup;
        let state = if modules_at_startup || row.preload { ds::Check::On } else { ds::Check::Off };
        let check_area = self.paint_check(
            rows,
            (at_startup, state, can_preload),
            (r, r.max_x() - px(space::MD), preload, |check| {
                r.max_x() - check.min_x() + px(CHECK_LEAD)
            }),
        );
        // Left of it: "hidden" (runs, shows nothing of its own); kept while it's off, so
        // turning it on again brings it back as it was.
        let hide = SettingsAction::ToggleModuleHidden(row.id.clone());
        let state = if row.hidden { ds::Check::On } else { ds::Check::Off };
        let hide_area = self.paint_check(
            rows,
            (hidden_label, state, row.enabled),
            (r, check_area.min_x() - px(space::LG), hide, |check| {
                (check_area.min_x() - px(space::XS) - (check.min_x() - px(CHECK_LEAD))).max(0.0)
            }),
        );
        // Why it's in its state: needed by others, changed and not applied yet, in memory.
        let badge_font = ctx.ui_font(type_scale::LABEL);
        let (status, tone) = module_status(row, locked);
        let mut right = hide_area.min_x() - px(PART_GAP);
        if !status.is_empty() {
            let status =
                ds::ellipsize_middle(&mut *rows.text, (&status, &badge_font), rows.width * 0.3);
            let badge = ds::Badge::new(&status).tone(tone).paint_right(
                &mut Pen {
                    layer: &mut *rows.layer,
                    text: &mut *rows.text,
                    icons: rows.icons,
                    ds: ctx,
                },
                right,
                mid,
            );
            right = badge.min_x() - px(PART_GAP);
        }
        paint_module_texts(rows, row, (tx, mid, right));
        // The switch (the row, but its checkbox); a module others need stays on.
        if locked {
            self.module_rows.push(r);
        } else {
            let area = Rect::new(
                (r.min_x(), r.min_y()),
                ((hide_area.min_x() - r.min_x()).max(0.0), r.size.height),
            );
            self.module_hits.push((area, toggle));
        }
    }

    /// A checkbox with its label ending at `label_end` on row `r`, lit under the mouse and
    /// clickable (as `action`) while it's `enabled`: its area, `width` of its checkbox.
    fn paint_check(
        &mut self,
        rows: &mut ModuleRows<'_, '_>,
        (label, state, enabled): (&str, ds::Check, bool),
        (r, label_end, action, width): (Rect, f32, SettingsAction, impl Fn(Rect) -> f32),
    ) -> Rect {
        let ctx = rows.ctx;
        let palette = ctx.palette;
        let px = |v: f32| ctx.px(v);
        let (layer, text, small) = (&mut *rows.layer, &mut *rows.text, &rows.small);
        let mid = r.min_y() + r.size.height / 2.0;
        let shaped = text.shape_line(label, small);
        let lx = label_end - shaped.width;
        let check = ds::checkbox(
            &mut Pen { layer, text, icons: rows.icons, ds: ctx },
            (lx - px(space::XL), mid),
            (state, enabled),
        );
        let label_color = if enabled { palette.text } else { palette.text_muted };
        draw_text(
            layer,
            (
                &shaped,
                (lx, ds::optical_baseline(r.min_y(), r.size.height, small)),
                ctx.fade(label_color),
            ),
        );
        let area = Rect::new(
            (check.min_x() - px(CHECK_LEAD), r.min_y() + px(space::SM)),
            (width(check), r.size.height - px(space::LG)),
        );
        if enabled {
            if self.hover.as_ref() == Some(&action) {
                ds::RowHighlight::new(false, true)
                    .hover(ds::HoverFill::Faint(CHECK_HOVER))
                    .radius(CHECK_RADIUS)
                    .paint(layer, ctx, area);
            }
            self.module_hits.push((area, action));
        }
        area
    }

    /// The project's frameworks, from `y` (switches, with why each is on).
    pub(super) fn paint_framework_list(
        &mut self,
        model: &SettingsModel,
        rows: &mut ModuleRows<'_, '_>,
        y: f32,
    ) {
        let ctx = rows.ctx;
        let px = |v: f32| ctx.px(v);
        let detail = match &model.project {
            Some(project) => {
                i18n::tr!("settings.frameworks_project", project = project.as_str())
            }
            None => i18n::t("settings.frameworks_no_project"),
        };
        let mut y = ds::section_title(
            &mut Pen { layer: rows.layer, text: rows.text, icons: rows.icons, ds: ctx },
            (rows.x0, y),
            (&i18n::t("settings.frameworks"), Some(&detail)),
        );
        y += px(FRAMEWORKS_GAP);
        let first = y;
        let enabled = model.project.is_some();
        for row in &model.frameworks {
            let r = Rect::new((rows.x0, y), (rows.width, rows.row_h));
            self.paint_framework_row(rows, (row, r), enabled);
            y += rows.row_h + px(space::XS);
        }
        if y > first {
            self.anchors.push(("frameworks", Rect::new((rows.x0, first), (rows.width, y - first))));
        }
    }

    /// A framework's row `r`: its switch (`enabled` with a project open), name, why it is
    /// on / off and its description.
    pub(super) fn paint_framework_row(
        &mut self,
        rows: &mut ModuleRows<'_, '_>,
        (row, r): (&FrameworkRow, Rect),
        enabled: bool,
    ) {
        let ctx = rows.ctx;
        let palette = ctx.palette;
        let px = |v: f32| ctx.px(v);
        let (layer, text, small) = (&mut *rows.layer, &mut *rows.text, &rows.small);
        let hovered = self.hover == Some(SettingsAction::ToggleFramework(row.id.clone()));
        row_hover((layer, ctx), r, hovered);
        let mid = r.min_y() + r.size.height / 2.0;
        let switch = ds::switch_enabled(
            (layer, ctx),
            (rows.x0 + px(space::MD), mid),
            ((row.on, hovered), enabled),
        );
        let tx = switch.max_x() + px(SWITCH_GAP);
        let name = text.shape_line(&row.name, &rows.strong);
        draw_text(layer, (&name, (tx, (mid - px(TEXT_LIFT)).round()), ctx.fade(palette.text)));
        // Why it is on / off: detected (from where) or chosen for this project.
        let (status, tone) = match (row.on, row.chosen, &row.detected) {
            (true, true, _) => (i18n::t("settings.framework_chosen"), ds::Tone::Accent),
            (true, false, Some(from)) => {
                (i18n::tr!("settings.framework_detected", source = from.as_str()), ds::Tone::Accent)
            }
            (false, true, _) => (i18n::t("settings.framework_off"), ds::Tone::Neutral),
            (false, false, Some(_)) => (i18n::t("settings.framework_excluded"), ds::Tone::Neutral),
            _ => (i18n::t("settings.framework_not_detected"), ds::Tone::Neutral),
        };
        // The badge first (at most half the row), then the description up to it: they
        // never overlap.
        let badge_font = ctx.ui_font(type_scale::LABEL);
        let status = ds::ellipsize_middle(text, (&status, &badge_font), rows.width * 0.45);
        let badge = ds::Badge::new(&status).tone(tone).paint_right(
            &mut Pen { layer, text, icons: rows.icons, ds: ctx },
            r.max_x() - px(space::MD),
            mid,
        );
        let room = (badge.min_x() - px(space::LG) - tx).max(0.0);
        let info = ds::ellipsize(text, (&row.description, small), room);
        let info = text.shape_line(&info, small);
        draw_text(
            layer,
            (
                &info,
                (tx, (mid + px(space::XS) + rows.small_m.ascent).round()),
                ctx.fade(palette.text_muted),
            ),
        );
        if enabled {
            self.framework_rows.push((r, row.id.clone()));
        } else {
            self.module_rows.push(r);
        }
    }
}

/// Where the "Module" section's rows are painted: the layer, the text, the drawing context,
/// the column (its left edge and width), the rows' height and their fonts (the names', the
/// details' and its metrics).
pub(super) struct ModuleRows<'a, 'c> {
    layer: &'a mut Layer,
    text: &'a mut TextSystem,
    icons: &'a Icons,
    ctx: &'a Ctx<'c>,
    x0: f32,
    width: f32,
    row_h: f32,
    strong: text_layout::Font,
    small: text_layout::Font,
    small_m: text_layout::FontMetrics,
}

/// What a module's row says of it beside its name: its author, version and date, those
/// known (`Binary Cube · 1.0.0 · 2026-11-20`).
pub(super) fn module_about(row: &ModuleRow) -> String {
    [row.author.as_str(), row.version.as_str(), row.updated.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The "Module" section's summary at `area.top`: how many modules there are, how many work
/// now, which frameworks. Returns where it ends.
pub(super) fn paint_module_summary(model: &SettingsModel, area: SectionArea<'_, '_>) -> f32 {
    let SectionArea { layer, text, icons: _, ctx, x0, top, width } = area;
    let palette = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let frameworks_on = model.frameworks.iter().filter(|f| f.on).count();
    let total = model.modules.len() + model.frameworks.len();
    let active = model.modules.iter().filter(|m| m.active).count() + frameworks_on;
    let stats = [
        (total, i18n::t("settings.modules_total")),
        (active, i18n::t("settings.modules_active")),
        (frameworks_on, i18n::t("settings.modules_frameworks_on")),
    ];
    let band = Rect::new((x0, top), (width, px(SUMMARY_H)));
    layer.quad(
        Quad::filled(band, ctx.fade(palette.text.with_alpha(SUMMARY_FILL)))
            .rounded(px(radius::LG))
            .bordered(ctx.line(), ctx.fade(palette.border.with_alpha(SUMMARY_EDGE))),
    );
    let number_font = ctx.ui_font(type_scale::DISPLAY_MD).with_weight(text_layout::Font::SEMIBOLD);
    let label_font = ctx.ui_font(type_scale::LABEL);
    let column = band.size.width / stats.len() as f32;
    for (i, (count, label)) in stats.iter().enumerate() {
        let cx = band.min_x() + column * i as f32 + px(SUMMARY_PAD);
        if i > 0 {
            ds::Divider::down(
                band.min_x() + column * i as f32,
                (band.min_y() + px(SUMMARY_RULE_INSET), band.max_y() - px(SUMMARY_RULE_INSET)),
            )
            .paint((layer, ctx));
        }
        let number = text.shape_line(&count.to_string(), &number_font);
        let color = if i == 1 { palette.accent } else { palette.text };
        draw_text(layer, (&number, (cx, band.min_y() + px(NUMBER_Y)), ctx.fade(color)));
        let label = text.shape_line(label, &label_font);
        draw_text(layer, (&label, (cx, band.min_y() + px(LABEL_Y)), ctx.fade(palette.text_muted)));
    }
    band.max_y()
}

/// A module's or a framework's row under the mouse: the text faint, the card's corners.
fn row_hover((layer, ctx): (&mut render_api::Layer, &ds::Ctx<'_>), r: Rect, hovered: bool) {
    ds::RowHighlight::new(false, hovered)
        .radius(ROW_RADIUS)
        .hover(ds::HoverFill::Faint(ROW_HOVER))
        .paint(layer, ctx, r);
}

/// A row's corners (logical pixels) and its hover's alpha of the text.
const ROW_RADIUS: f32 = 10.0;
const ROW_HOVER: f32 = 0.04;

/// A module's check (preload, hidden) under the mouse: its back (the text's alpha) and its
/// corners (logical pixels).
const CHECK_HOVER: f32 = 0.05;
const CHECK_RADIUS: f32 = 8.0;

/// The room above a group of modules but the first (logical pixels).
const MODULE_GROUP_GAP: f32 = 18.0;

/// The band's height (logical pixels), and the room the page leaves above itself for it.
const APPLY_BAND_H: f32 = 64.0;
pub(super) const APPLY_BAND_ROOM: f32 = APPLY_BAND_H + 8.0;
/// Its words and its button from the content's sides, as the page's (logical pixels).
const APPLY_BAND_PAD: f32 = 28.0;
/// Between its sign and its words, and between its words and its button (logical pixels).
const APPLY_BAND_GAP: f32 = 14.0;
/// Its title's and its detail's baselines from its middle (logical pixels).
const APPLY_BAND_TITLE_Y: f32 = -4.0;
const APPLY_BAND_DETAIL_Y: f32 = 14.0;
/// The modules' page (logical pixels): a list's start below what's above it, a module's row;
/// while they load (the first line's top, a line's step, the room kept); a row's icon, the
/// gap after its switch, a checkbox's lead, between its parts, its texts lifted over the
/// middle and the gap before the about; the frameworks below the modules.
const LIST_TOP: f32 = 28.0;
const MODULE_ROW_H: f32 = 56.0;
const LOADING_TOP: f32 = 10.0;
const LOADING_STEP: f32 = 40.0;
const LOADING_ROOM: f32 = 44.0;
const ROW_ICON: f32 = 18.0;
const SWITCH_GAP: f32 = 14.0;
const CHECK_LEAD: f32 = 6.0;
const PART_GAP: f32 = 10.0;
const TEXT_LIFT: f32 = 2.0;
const ABOUT_GAP: f32 = 10.0;
const FRAMEWORKS_GAP: f32 = 16.0;
/// The summary's band (logical pixels): its height, its inset, the rules' inset above and
/// below, a figure's number and its label below the top; its ground (of the text's color) and
/// its border (of the border's).
const SUMMARY_H: f32 = 62.0;
const SUMMARY_PAD: f32 = 20.0;
const SUMMARY_RULE_INSET: f32 = 14.0;
const NUMBER_Y: f32 = 30.0;
const LABEL_Y: f32 = 49.0;
const SUMMARY_FILL: f32 = 0.025;
const SUMMARY_EDGE: f32 = 0.6;

/// How many modules were changed and wait to be applied.
pub(super) fn pending_modules(model: &SettingsModel) -> usize {
    model.modules.iter().filter(|m| m.waits_to_apply()).count()
}

impl SettingsView {
    /// The band over the Modules page while changes wait (it stays as the page scrolls
    /// under it): how many, what applying does, and "Apply now" (the windows made again
    /// from a new load, each reopening its project; the app stays).
    pub(super) fn paint_apply_band(
        &mut self,
        model: &SettingsModel,
        pen: &mut ui_components::ds::ScenePen<'_, '_>,
    ) {
        let ui_components::ds::ScenePen { scene, text, icons, ds: ctx } = pen.lend();
        let pending = pending_modules(model);
        let px = |v: f32| ctx.px(v);
        let content = self.content;
        let pad = px(APPLY_BAND_PAD);
        // The whole width, at the top: the content's ground (what scrolls under it is
        // hidden), the accent's faint tone over it, a line under it.
        let band =
            Rect::new((content.min_x(), content.min_y()), (content.size.width, px(APPLY_BAND_H)));
        let layer = scene.push_layer(Some(content));
        layer.quad(Quad::filled(band, ctx.fade(ctx.palette.popup_background)));
        ds::tone_band((layer, ctx), band, (ds::Tone::Accent, 0.0));
        ds::Divider::across((band.min_x(), band.max_x()), band.max_y() - ctx.line())
            .paint((layer, ctx));
        let mid = band.min_y() + band.size.height / 2.0;
        let tile = ds::icon_tile((layer, icons, ctx), (band.min_x() + pad, mid), "modules");
        // The button on the right, the words between.
        let label = i18n::t("settings.modules_apply_now");
        let action = SettingsAction::ApplyModules;
        let spec = ds::ButtonSpec::new(ds::ButtonKind::Primary)
            .label(&label)
            .hovered(self.hover.as_ref() == Some(&action));
        let h = px(ds::button_size::SPACIOUS);
        let w = ds::button_width((text, ctx), &spec, h);
        let button = Rect::new((band.max_x() - pad - w, mid - h / 2.0), (w, h));
        ds::button(&mut Pen { layer, text, icons, ds: ctx }, button, spec);
        let x = tile.max_x() + px(APPLY_BAND_GAP);
        let room = (button.min_x() - px(APPLY_BAND_GAP) - x).max(0.0);
        let title_font = ctx.ui_font(type_scale::BODY).with_weight(text_layout::Font::SEMIBOLD);
        let title = i18n::tr!("settings.modules_pending", count = pending);
        let title = ds::ellipsize(text, (&title, &title_font), room);
        let shaped = text.shape_line(&title, &title_font);
        draw_text(
            layer,
            (&shaped, (x, (mid + px(APPLY_BAND_TITLE_Y)).round()), ctx.fade(ctx.palette.text)),
        );
        let detail_font = ctx.ui_font(type_scale::SECONDARY);
        let detail =
            ds::ellipsize(text, (&i18n::t("settings.modules_pending_detail"), &detail_font), room);
        let shaped = text.shape_line(&detail, &detail_font);
        draw_text(
            layer,
            (
                &shaped,
                (x, (mid + px(APPLY_BAND_DETAIL_Y)).round()),
                ctx.fade(ctx.palette.text_muted),
            ),
        );
        self.apply_band = Some((band, button));
    }
}

/// Why a module is in its state: needed by others, changed and not applied yet, in memory,
/// off (nothing said otherwise); the badge's tone.
fn module_status(row: &ModuleRow, locked: bool) -> (String, ds::Tone) {
    if locked {
        (
            i18n::tr!("settings.module_needed_by", modules = row.required_by.join(", ").as_str()),
            ds::Tone::Neutral,
        )
    } else if row.waits_to_apply() {
        (i18n::t("settings.module_not_applied"), ds::Tone::Accent)
    } else if row.loaded {
        (i18n::t("settings.module_in_memory"), ds::Tone::Accent)
    } else if !row.active {
        (i18n::t("settings.module_off"), ds::Tone::Neutral)
    } else {
        (String::new(), ds::Tone::Neutral)
    }
}

/// A module's name, then (muted, beside it) who made it, its version and when it last
/// changed, its description under them; all before `right`.
fn paint_module_texts(
    rows: &mut ModuleRows<'_, '_>,
    row: &ModuleRow,
    (tx, mid, right): (f32, f32, f32),
) {
    let ctx = rows.ctx;
    let palette = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let (layer, text, small, strong) =
        (&mut *rows.layer, &mut *rows.text, &rows.small, &rows.strong);
    let name = ds::ellipsize(text, (&row.name, strong), (right - tx).max(0.0));
    let name = text.shape_line(&name, strong);
    let name_color = if row.enabled { palette.text } else { palette.text_muted };
    draw_text(layer, (&name, (tx, (mid - px(TEXT_LIFT)).round()), ctx.fade(name_color)));
    // Beside its name, muted: who made it, its version, when it last changed.
    let about = module_about(row);
    let ax = tx + name.width + px(ABOUT_GAP);
    if !about.is_empty() && ax < right {
        let about = ds::ellipsize(text, (&about, small), (right - ax).max(0.0));
        let about = text.shape_line(&about, small);
        draw_text(
            layer,
            (&about, (ax, (mid - px(TEXT_LIFT)).round()), ctx.fade(palette.text_muted)),
        );
    }
    let info = ds::ellipsize(text, (&row.description, small), (right - tx).max(0.0));
    let info = text.shape_line(&info, small);
    draw_text(
        layer,
        (
            &info,
            (tx, (mid + px(space::XS) + rows.small_m.ascent).round()),
            ctx.fade(palette.text_muted),
        ),
    );
}
