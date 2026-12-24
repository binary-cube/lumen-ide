//! Drawing the structure's modal: its form (fields, boxes, lists to choose from), then
//! what will run (the statements, or a CSV file's changes in words), what's lost (ticked
//! to confirm) and what SQLite rewrites, the footer's buttons, and the open list over all.

mod create;
mod form;
use database::danger::{AlterColumnLoss, Danger, DropKind};
use database::sql::WriteKind;
use database::sqlite::ObjectKind;
use i18n::{t, tr};
use kernel::{Rect, Rgba};
use render_api::Quad;
use text_layout::{Font, TextSystem};
use ui_components::ViewerPaint;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Check, Ctx, Tone, button_size, radius};
use ui_kit::{TextInputStyle, draw_text};

use super::{Choice, Hit, Popup, SchemaView, Tick};
use crate::schema::form::{Kind, Text};

pub(super) use ui_components::ds::Pen;

/// A field's height, a labeled group's (its label over its field, and the gap after).
const FIELD_H: f32 = 34.0;
const GROUP_H: f32 = 66.0;
/// A new table's column row, a list row.
const ROW_H: f32 = 36.0;
const LIST_H: f32 = 32.0;
const TITLE_H: f32 = 30.0;
/// The room under the strips (the window's footer follows).
const BOTTOM_PAD: f32 = 12.0;
/// The row confirming what's lost.
const CONFIRM_H: f32 = 30.0;
const PAD: f32 = 24.0;
/// The column being edited: its row's accent alpha.
const COLUMN_CHOSEN: f32 = 0.06;
/// An index's column under the mouse: the text's alpha over it.
const INDEX_HOVER: f32 = 0.04;
/// A column's place in the index: its badge's accent alpha and the room beside its number.
const PLACE_FILL: f32 = 0.16;
const PLACE_PAD: f32 = 3.0;
/// A field's caret; a field below its label; a label's line (logical pixels).
const CARET_W: f32 = 1.5;
const FIELD_TOP: f32 = 22.0;
const LABEL_H: f32 = 18.0;
/// The modal's lines and strips (logical pixels): a line (a strip's, the preview's), a
/// strip's text below its top, its icon (nudged right) and the room it takes; a checkbox's
/// label after it; a strip's ground (of its tone).
const LINE_H: f32 = 22.0;
const STRIP_TOP: f32 = 6.0;
const STRIP_ICON: f32 = 14.0;
const STRIP_ICON_NUDGE: f32 = 1.0;
const STRIP_ICON_ROOM: f32 = 26.0;
const CHECK_GAP: f32 = 10.0;
const STRIP_FILL: f32 = 0.10;
/// What runs (logical pixels): its label's line and the room it takes, its card's least
/// height.
const RUNS_LABEL_H: f32 = 20.0;
const RUNS_LABEL_ROOM: f32 = 24.0;
const RUNS_CARD_LEAST: f32 = 40.0;
/// The preview (logical pixels): its text's inset across, a character's width as wrapped, its
/// chrome besides its lines; the form's least height; the confirmation's text room.
const PREVIEW_PAD_X: f32 = 14.0;
const CHAR_W: f32 = 8.0;
const PREVIEW_CHROME: f32 = 38.0;
const FORM_LEAST: f32 = 44.0;
const CONFIRM_TEXT_ROOM: f32 = 40.0;

/// The NN / PK / AI / UQ columns' names spelled out (their headers' and boxes' tooltips).
const TICK_TIPS: [&str; 4] =
    ["schema.tip_not_null", "schema.tip_primary", "schema.tip_auto", "schema.tip_unique"];

/// SQL's words drawn in the accent color.
const KEYWORDS: [&str; 44] = [
    "CREATE",
    "TABLE",
    "INDEX",
    "UNIQUE",
    "ON",
    "ALTER",
    "RENAME",
    "TO",
    "COLUMN",
    "ADD",
    "DROP",
    "VIEW",
    "TRIGGER",
    "INSERT",
    "INTO",
    "SELECT",
    "FROM",
    "WHERE",
    "PRIMARY",
    "KEY",
    "FOREIGN",
    "REFERENCES",
    "NOT",
    "NULL",
    "DEFAULT",
    "CHECK",
    "BEGIN",
    "IMMEDIATE",
    "COMMIT",
    "PRAGMA",
    "AUTOINCREMENT",
    "WITHOUT",
    "ROWID",
    "CONSTRAINT",
    "DELETE",
    "UPDATE",
    "CASCADE",
    "SET",
    "RESTRICT",
    "NO",
    "ACTION",
    "COLLATE",
    "ASC",
    "DESC",
];

fn object_kind(kind: ObjectKind) -> String {
    t(match kind {
        ObjectKind::Index => "schema.object_index",
        ObjectKind::Trigger => "schema.object_trigger",
        ObjectKind::View => "schema.object_view",
    })
}

fn drop_kind(kind: DropKind) -> String {
    t(match kind {
        DropKind::Table => "schema.object_table",
        DropKind::View => "schema.object_view",
        DropKind::Index => "schema.object_index",
        DropKind::Schema => "schema.object_schema",
        DropKind::Database => "schema.object_database",
        DropKind::Function => "schema.object_function",
        DropKind::Procedure => "schema.object_procedure",
        DropKind::Trigger => "schema.object_trigger",
        DropKind::Sequence => "schema.object_sequence",
        DropKind::Type => "schema.object_type",
        DropKind::Other => "schema.object_other",
    })
}

/// What's lost, in words.
pub fn danger_text(danger: &Danger) -> String {
    let rows = |n: &Option<u64>| match n {
        Some(n) => tr!("schema.rows", count = *n),
        None => t("schema.rows_unknown"),
    };
    match danger {
        Danger::DropTable { table, rows: n } => {
            tr!("schema.lose_table", table = table.to_string(), rows = rows(n))
        }
        Danger::DropColumn { column, rows: n, .. } => {
            tr!("schema.lose_column", column = column.as_str(), rows = rows(n))
        }
        Danger::AlterColumn { column, loss, .. } => tr!(
            match loss {
                AlterColumnLoss::Conversion => "schema.lose_conversion",
                AlterColumnLoss::Resize => "schema.lose_resize",
                AlterColumnLoss::NotNull => "schema.lose_not_null",
            },
            column = column.as_str()
        ),
        Danger::MassDelete { rows, .. } => tr!("schema.lose_rows", count = *rows),
        Danger::LostObject { kind, name, .. } => {
            tr!("schema.lose_object", kind = object_kind(*kind), name = name.as_str())
        }
        Danger::DropIndex { name, .. } => tr!("schema.lose_index", name = name.as_str()),
        Danger::UnfilteredWrite { kind, table } => tr!(
            match kind {
                WriteKind::Delete => "schema.lose_unfiltered_delete",
                _ => "schema.lose_unfiltered_update",
            },
            table = table.to_string()
        ),
        Danger::DropObject { kind, name, cascade } => tr!(
            if *cascade { "schema.lose_drop_cascade" } else { "schema.lose_drop" },
            kind = drop_kind(*kind),
            name = name.as_str()
        ),
        Danger::Truncate { table } => tr!("schema.lose_truncate", table = table.to_string()),
        Danger::AlterDrop { table, column } => {
            tr!("schema.lose_drop_column", table = table.to_string(), column = column.as_str())
        }
    }
}

impl SchemaView {
    fn style(&self, ds: &Ctx<'_>, small: bool) -> TextInputStyle {
        let p = ds.palette;
        TextInputStyle {
            font: ds.ui_font(if small { -0.5 } else { 0.0 }),
            background: p.input_background,
            border: p.input_border,
            border_focused: p.accent,
            text: p.text,
            placeholder: p.text_muted,
            selection: p.selection,
            caret: p.caret,
            radius: ds.px(radius::MD),
            border_width: ds.line(),
            padding: ds.px(if small { 9.0 } else { 12.0 }),
            caret_width: ds.px(CARET_W).max(1.0),
            lead: 0.0,
            trail: 0.0,
        }
    }

    /// The form's height for what it holds (logical pixels).
    fn form_extent(&self) -> f32 {
        let Some(form) = &self.form else { return 0.0 };
        match &form.kind {
            Kind::CreateTable => {
                GROUP_H
                    + TITLE_H
                    + 26.0
                    + form.columns.len() as f32 * ROW_H
                    + 12.0
                    + GROUP_H
                    + TITLE_H
                    + form.keys.len() as f32 * (ROW_H + 8.0)
                    + 36.0
            }
            Kind::AddColumn | Kind::AlterColumn(_) if form.texts().len() > 1 => 3.0 * GROUP_H,
            Kind::CreateIndex => {
                let lists = form.own_columns().len().div_ceil(2).max(1);
                GROUP_H + TITLE_H + lists as f32 * LIST_H + 14.0 + GROUP_H
            }
            Kind::AddForeignKey => 3.0 * GROUP_H,
            k if k.drops() => 44.0,
            _ => GROUP_H,
        }
    }

    pub(super) fn paint_modal(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.anchors.clear();
        self.bounds = b;
        if self.form.is_none() {
            return;
        }
        let x0 = b.min_x() + px(PAD);
        let width = b.size.width - 2.0 * px(PAD);

        // From the bottom up (the footer, its buttons, is the window's): the strips
        // (failure, what's lost and its confirmation, rewrites), what runs, and the form gets
        // the rest from the top.
        let bottom = b.max_y() - px(BOTTOM_PAD);
        let dangers = self.dangers();
        let rewritten = match self.plan() {
            Some(Ok(Some(plan))) => plan.rewritten.clone(),
            _ => Vec::new(),
        };
        let line_h = px(LINE_H);
        let strip =
            |lines: usize| if lines == 0 { 0.0 } else { px(space::MD) + lines as f32 * line_h };
        let failed_h = if self.failed_text().is_some() { strip(1) } else { 0.0 };
        let danger_h = strip(dangers.len());
        let confirm_h = if dangers.is_empty() { 0.0 } else { px(CONFIRM_H) };
        let info_h = strip(usize::from(!rewritten.is_empty()));
        let strips_h: f32 = [failed_h, danger_h, confirm_h, info_h]
            .iter()
            .filter(|h| **h > 0.0)
            .map(|h| h + px(space::SM))
            .sum();
        let top = b.min_y() + px(space::MD);
        // What runs gets the room its lines need (a few at least, at most half), the form
        // the rest; a form taller than that scrolls.
        let avail = bottom - strips_h - top;
        let form_h = self.form_height((avail, width, line_h), &ds);
        let form_area = Rect::new((b.min_x(), top), (b.size.width, form_h));
        self.form_area = form_area;

        // The form, scrolled within its area.
        self.paint_form_area((scene, text, icons, &ds), (form_area, x0, width));

        // What runs.
        let card_bottom = bottom - strips_h - px(space::XS);
        let card =
            self.paint_runs((scene, text, &ds), (b, x0, width), (form_area.max_y(), card_bottom));

        // The strips.
        let y = card.max_y() + px(space::SM);
        let layer = scene.push_layer(Some(b));
        let mut pen = Pen { layer, text, icons, ds: &ds };
        let heights =
            StripHeights { failed: failed_h, danger: danger_h, confirm: confirm_h, info: info_h };
        self.paint_strips(&mut pen, (x0, width, y), (&dangers, &rewritten, heights));

        // The open list, over everything (the shared picker): a choice's, or the
        // suggestions completing a field.
        match self.popup.and_then(|popup| self.anchors.get(&popup).copied()) {
            Some(anchor) => {
                let search = t("datasources.find_option");
                self.picker.paint(
                    &mut ScenePen { scene, text, icons, ds: &ds },
                    (anchor, b),
                    &search,
                );
            }
            None => self.picker.close(),
        }
    }

    /// What runs, under the form (from `form_bottom`): its title (SQL or the changes), then
    /// its card down to `card_bottom`. The card's place.
    fn paint_runs(
        &mut self,
        (scene, text, ds): (&mut render_api::Scene, &mut TextSystem, &Ctx<'_>),
        (b, x0, width): (Rect, f32, f32),
        (form_bottom, card_bottom): (f32, f32),
    ) -> Rect {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let mut y = form_bottom + px(space::SM);
        let layer = scene.push_layer(Some(b));
        ds::Divider::across((b.min_x(), b.max_x()), y - px(space::XS)).card().paint((layer, ds));
        let sql = self.form.as_ref().is_some_and(|f| f.ctx.sql());
        let label = if sql { t("schema.preview_sql") } else { t("schema.preview_changes") };
        let small = ds.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
        let shaped = text.shape_line(&label.to_uppercase(), &small);
        draw_text(
            layer,
            (
                &shaped,
                (x0, ds::optical_baseline(y + px(space::XS), px(RUNS_LABEL_H), &small)),
                p.text_muted,
            ),
        );
        y += px(RUNS_LABEL_ROOM);
        let card = Rect::new((x0, y), (width, (card_bottom - y).max(px(RUNS_CARD_LEAST))));
        self.preview_area = card;
        self.paint_preview((scene, text, ds), card, sql);
        card
    }

    /// The form's height: whole when it fits beside a few lines of what runs (what runs
    /// scrolls), else sharing the room with it; a form taller than that scrolls.
    fn form_height(&self, (avail, width, line_h): (f32, f32, f32), ds: &Ctx<'_>) -> f32 {
        let px = |v: f32| ds.px(v);
        // Wrapped at about 8 logical pixels a character.
        let per_line = ((width - px(PREVIEW_PAD_X * 2.0)) / px(CHAR_W)).max(20.0);
        let lines: f32 = self
            .preview_lines()
            .0
            .iter()
            .map(|l| (l.chars().count() as f32 / per_line).ceil().max(1.0))
            .sum();
        let lines = lines.clamp(2.0, 8.0);
        let preview_need = px(PREVIEW_CHROME) + lines * line_h + px(space::LG);
        let extent = px(self.form_extent());
        let preview_min = px(PREVIEW_CHROME) + 2.0 * line_h + px(space::LG);
        // A form that fits beside a few lines of what runs is shown whole (what runs
        // scrolls); a larger one shares the room.
        if extent <= avail - preview_min {
            extent
        } else {
            extent.min((avail - preview_need).max(avail * 0.5))
        }
        .max(px(FORM_LEAST))
    }

    /// The form in `form_area`, scrolled within it: its hits and anchors kept inside it, its
    /// scrollbar.
    fn paint_form_area(
        &mut self,
        (scene, text, icons, ds): (
            &mut render_api::Scene,
            &mut TextSystem,
            &icons::Icons,
            &Ctx<'_>,
        ),
        (form_area, x0, width): (Rect, f32, f32),
    ) {
        let (top, form_h) = (form_area.min_y(), form_area.size.height);
        let before = self.hits.len();
        {
            let layer = scene.push_layer(Some(form_area));
            let mut pen = Pen { layer, text, icons, ds };
            let mut y = top - self.form_scroll.round();
            self.paint_form(&mut pen, (x0, width), &mut y);
            let used = y + self.form_scroll.round() - top;
            self.form_max = (used - form_h).max(0.0);
            self.form_scroll = self.form_scroll.min(self.form_max);
        }
        for (r, _) in &mut self.hits[before..] {
            *r = r.intersect(&form_area).unwrap_or_default();
        }
        for r in self.anchors.values_mut() {
            *r = Rect::new(
                (r.min_x(), r.min_y().max(form_area.min_y())),
                (r.size.width, r.size.height),
            );
        }
        self.form_bar.paint(
            scene,
            (ds.palette, ds.scale),
            (form_area, self.form_max + form_h, self.form_scroll.round()),
        );
    }

    /// The strips under what runs: a failure, what's lost (and its confirmation before it can
    /// run), the objects rewritten.
    fn paint_strips(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width, mut y): (f32, f32, f32),
        (dangers, rewritten, heights): (&[Danger], &[database::sqlite::Rewritten], StripHeights),
    ) {
        let p = pen.ds.palette;
        let px = |v: f32| pen.ds.px(v);
        let StripHeights { failed: failed_h, danger: danger_h, confirm: confirm_h, info: info_h } =
            heights;
        if let Some(failed) = self.failed_text() {
            let r = Rect::new((x0, y), (width, failed_h));
            self.strip(pen, (r, p.danger, "alert"), (&[failed], false));
            y = r.max_y() + px(space::SM);
        }
        if !dangers.is_empty() {
            let r = Rect::new((x0, y), (width, danger_h));
            let lines: Vec<String> = dangers.iter().map(danger_text).collect();
            self.strip(pen, (r, p.danger, "alert"), (&lines, false));
            y = r.max_y() + px(space::SM);
            // What's lost, confirmed before it can run.
            let r = Rect::new((x0, y), (width, confirm_h));
            self.paint_confirm(pen, r);
            y = r.max_y() + px(space::SM);
        }
        if !rewritten.is_empty() {
            let r = Rect::new((x0, y), (width, info_h));
            let names: Vec<String> =
                rewritten.iter().map(|o| format!("{} {}", object_kind(o.kind), o.name)).collect();
            let line = tr!("schema.rewritten", objects = names.join(", "));
            self.strip(pen, (r, p.accent, "refresh"), (&[line], false));
        }
    }

    /// A strip of lines with an icon (the last one a box to tick when `confirm`).
    fn strip(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (r, tone, icon): (Rect, Rgba, &str),
        (lines, confirm): (&[String], bool),
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        pen.layer.quad(Quad::filled(r, tone.with_alpha(STRIP_FILL)).rounded(px(radius::MD)));
        let font = ds.ui_font(type_scale::FIELD);
        let line_h = px(LINE_H);
        let mut y = r.min_y() + px(STRIP_TOP);
        for (i, line) in lines.iter().enumerate() {
            let last = confirm && i + 1 == lines.len();
            let mid = y + line_h / 2.0;
            let mut x = r.min_x() + px(space::MD);
            if last {
                let state = if *self.work.model().confirmed.get() { Check::On } else { Check::Off };
                let check = ds::checkbox(
                    &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                    (x, mid),
                    (state, true),
                );
                self.hits.push((
                    Rect::new((r.min_x(), y), (r.size.width, line_h)),
                    Hit::Tick(Tick::Confirm),
                ));
                x = check.max_x() + px(CHECK_GAP);
            } else if let Some(id) = pen.icons.id(if i == 0 { icon } else { "minus" }) {
                let s = px(STRIP_ICON);
                let at = Rect::new((x + px(STRIP_ICON_NUDGE), (mid - s / 2.0).round()), (s, s));
                ui_kit::draw_icon((pen.layer, pen.icons), (id, at, tone));
                x += px(STRIP_ICON_ROOM);
            }
            let room = r.max_x() - px(space::MD) - x;
            let shown = ds::ellipsize(pen.text, (line, &font), room.max(0.0));
            let shaped = pen.text.shape_line(&shown, &font);
            let color = if last { ds.palette.text } else { tone.mix(ds.palette.text, 0.25) };
            draw_text(pen.layer, (&shaped, (x, ds::optical_baseline(y, line_h, &font)), color));
            y += line_h;
        }
    }

    /// What the preview shows: the statements that will run, the changes in words (a
    /// source without SQL), or why nothing can run yet (`true`: drawn muted).
    fn preview_lines(&self) -> (Vec<String>, bool) {
        match (self.changes(), self.plan()) {
            (Err(why), _) => (vec![why], true),
            (Ok(_), None) => (vec![t("schema.planning")], true),
            (Ok(_), Some(Err(e))) => {
                (vec![tr!("schema.plan_failed", why = crate::grid_source::message(e))], true)
            }
            (Ok(_), Some(Ok(Some(plan)))) => (plan.script.statements(), false),
            (Ok(changes), Some(Ok(None))) => (crate::schema::summary(&changes), false),
        }
    }

    /// The statements that will run (keywords lit), or the changes in words, or why
    /// nothing can run yet.
    fn paint_preview(
        &mut self,
        (scene, text, ds): (&mut render_api::Scene, &mut TextSystem, &Ctx<'_>),
        card: Rect,
        sql: bool,
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(card));
        layer.quad(
            Quad::filled(card, p.editor_background)
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.border),
        );
        let inner = Rect::new(
            (card.min_x() + px(PREVIEW_PAD_X), card.min_y() + px(space::SM)),
            (card.size.width - px(PREVIEW_PAD_X * 2.0), card.size.height - px(space::LG)),
        );
        let (lines, muted) = self.preview_lines();
        let line_h = px(LINE_H);
        let font = if sql && !muted { ds.code_font(-1.0) } else { ds.ui_font(type_scale::FIELD) };
        let metrics = text.metrics(&font);
        let space = text.shape_line(" ", &font).width;
        let indent = 2.0 * space;
        // Each line's words, colored (SQL's keywords lit, its strings as strings), then
        // wrapped at the card's width (a long `CREATE TABLE` goes on, indented).
        let string = p.syntax.as_ref().map_or(p.text, |s| s.string);
        let mut rows: Vec<Vec<(f32, std::sync::Arc<text_layout::ShapedLine>, Rgba)>> = Vec::new();
        for line in &lines {
            let look = match (muted, sql) {
                (true, _) => LineLook::Note,
                (false, false) => LineLook::Change,
                (false, true) => LineLook::Sql,
            };
            let words = colored_words(line, look, (p, string));
            let mut row = Vec::new();
            let mut x = 0.0;
            for (word, color) in words {
                let shaped = text.shape_line(&word, &font);
                if !row.is_empty() && x + space + shaped.width > inner.size.width {
                    rows.push(std::mem::take(&mut row));
                    x = indent;
                } else if !row.is_empty() {
                    x += space;
                }
                let w = shaped.width;
                row.push((x, shaped, color));
                x += w;
            }
            rows.push(row);
        }
        let content = rows.len() as f32 * line_h;
        self.preview_max = (content - inner.size.height).max(0.0);
        self.preview_scroll = self.preview_scroll.clamp(0.0, self.preview_max);
        let code = scene.push_layer(Some(inner));
        for (i, row) in rows.iter().enumerate() {
            let top = inner.min_y() + i as f32 * line_h - self.preview_scroll;
            if top + line_h < inner.min_y() || top > inner.max_y() {
                continue;
            }
            let base = ui_kit::centered_baseline(top, line_h, &metrics);
            for (x, shaped, color) in row {
                draw_text(code, (shaped, (inner.min_x() + x, base), *color));
            }
        }
        self.preview_bar.paint(
            scene,
            (p, ds.scale),
            (card, content + px(space::LG), self.preview_scroll),
        );
    }

    /// The box confirming what's lost (in `r`).
    fn paint_confirm(&mut self, pen: &mut Pen<'_, '_>, r: Rect) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let mid = r.min_y() + r.size.height / 2.0;
        let font = ds.ui_font(type_scale::FIELD);
        let label = ds::ellipsize(
            pen.text,
            (&t("schema.confirm"), &font),
            r.size.width - px(CONFIRM_TEXT_ROOM),
        );
        let state = if *self.work.model().confirmed.get() { Check::On } else { Check::Off };
        let check = ds::checkbox(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            (r.min_x(), mid),
            (state, true),
        );
        let shaped = pen.text.shape_line(&label, &font);
        let lx = check.max_x() + px(CHECK_GAP);
        let base = ds::optical_baseline(r.min_y(), r.size.height, &font);
        draw_text(pen.layer, (&shaped, (lx, base), ds.palette.danger));
        let hit = Rect::new(
            (r.min_x() - px(space::XS), r.min_y()),
            (lx + shaped.width - r.min_x() + px(space::SM), r.size.height),
        );
        self.hits.push((hit, Hit::Tick(Tick::Confirm)));
    }
}

/// The strips' heights under what runs (none: 0).
#[derive(Clone, Copy)]
struct StripHeights {
    failed: f32,
    danger: f32,
    confirm: f32,
    info: f32,
}

/// A preview line's words, each its color: what runs as SQL (its keywords lit, its strings
/// as strings), a change as a point, a note muted.
fn colored_words(
    line: &str,
    look: LineLook,
    (p, string): (&ui_components::Palette, Rgba),
) -> Vec<(String, Rgba)> {
    let muted = look == LineLook::Note;
    let mut words: Vec<(String, Rgba)> = Vec::new();
    if look != LineLook::Sql {
        let shown = if muted { line.to_owned() } else { format!("• {line}") };
        let color = if muted { p.text_muted } else { p.text };
        words.extend(shown.split(' ').map(|w| (w.to_owned(), color)));
    } else {
        let mut quoted = false;
        for word in line.split(' ') {
            let bare = word.trim_matches(|c: char| !c.is_ascii_alphabetic());
            let in_string = quoted || word.starts_with('\'');
            if word.starts_with('\'') {
                quoted = !(word.len() > 1 && word.trim_end_matches([',', ')']).ends_with('\''));
            } else if quoted && word.trim_end_matches([',', ')', ';']).ends_with('\'') {
                quoted = false;
            }
            let color = if in_string {
                string
            } else if KEYWORDS.contains(&bare) && bare == word.trim_matches(['(', ')', ',']) {
                p.accent
            } else if word.starts_with('"') {
                p.text
            } else {
                p.text.mix(p.text_muted, 0.3)
            };
            words.push((word.to_owned(), color));
        }
    }
    words
}

/// How a preview line is shown: a note (muted), a change (a point before it), SQL.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineLook {
    Note,
    Change,
    Sql,
}
