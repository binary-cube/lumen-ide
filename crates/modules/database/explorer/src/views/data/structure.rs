//! The structure of the shown table: its columns (type, nullability, default, key, what
//! else they are), its indexes and its foreign keys — each a small table of its own, under
//! a title with how many and, where the driver can, a button adding one; a row's
//! right-click menu changes or drops it (the structure's modal, [`crate::schema`]).

use database::{FkAction, Structure};
use kernel::Rect;
use render_api::Quad;
use text_layout::Font;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Tone, button_size};
use ui_kit::draw_text;

use super::{DataView, Hit};

/// The focused row: its fill's alpha of the accent.
const FOCUS_FILL: f32 = 0.14;
/// The structure (logical pixels): above it, its room on both sides together and its least
/// width; a section's title's room and its baseline, the room it takes besides its rows, its
/// "add" button nudged up; a focused row's mark; a key's icon and the room after it; a
/// section's card and its head (of the text's color).
const STRUCTURE_TOP: f32 = 20.0;
const STRUCTURE_MARGINS: f32 = 48.0;
const STRUCTURE_LEAST: f32 = 200.0;
const SECTION_TITLE_ROOM: f32 = 32.0;
const TITLE_BASE: f32 = 18.0;
const SECTION_CHROME: f32 = 56.0;
const ADD_UP: f32 = 2.0;
const FOCUS_MARK_W: f32 = 3.0;
const KEY_ICON: f32 = 12.0;
const KEY_ICON_GAP: f32 = 6.0;
const CARD_FILL: f32 = 0.015;
const HEAD_FILL: f32 = 0.025;

/// A section of the structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Columns,
    Indexes,
    Keys,
}

/// What a section's title button adds.
fn add_label(part: Part) -> String {
    i18n::t(match part {
        Part::Columns => "schema.add_column",
        Part::Indexes => "schema.add_index",
        Part::Keys => "schema.add_key",
    })
}

/// A section of the structure: its title and its table.
struct Section {
    title: String,
    heads: Vec<String>,
    /// Each column's share of the width.
    shares: Vec<f32>,
    rows: Vec<Vec<Cell>>,
    empty: String,
    /// The row pointed at (lit).
    focus: Option<usize>,
}

/// A cell: its text, and how it's drawn.
#[derive(Debug, Clone)]
pub(crate) struct Cell {
    pub text: String,
    pub mono: bool,
    pub muted: bool,
    pub key: bool,
}

impl Cell {
    fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), mono: false, muted: false, key: false }
    }

    fn mono(text: impl Into<String>) -> Self {
        Self { mono: true, ..Self::plain(text) }
    }

    fn muted(text: impl Into<String>) -> Self {
        Self { muted: true, ..Self::plain(text) }
    }
}

fn action(a: FkAction) -> String {
    a.sql().to_owned()
}

/// What a column is besides its type (its key's place, auto-increment, generated,
/// collation), as the structure lists it.
pub(crate) fn column_notes(structure: &Structure, column: &database::ColumnInfo) -> String {
    let mut notes = Vec::new();
    if column.in_key {
        let key = structure.primary_key();
        if key.len() > 1 {
            let at = key.iter().position(|k| *k == column.name).map_or(0, |i| i + 1);
            notes.push(i18n::tr!("database.col_key_part", place = at));
        } else {
            notes.push(i18n::t("database.col_primary"));
        }
    }
    if column.auto_increment {
        notes.push(i18n::t("database.col_auto"));
    }
    if let Some(g) = &column.generated {
        notes.push(i18n::tr!(
            if g.stored { "database.col_stored" } else { "database.col_virtual" },
            expression = g.expression.as_str()
        ));
    }
    if let Some(c) = &column.collation {
        notes.push(format!("COLLATE {c}"));
    }
    notes.join(" · ")
}

fn sections(structure: &Structure, focus: Option<&str>) -> Vec<Section> {
    vec![column_section(structure, focus), index_section(structure), key_section(structure)]
}

/// The columns: name, type, null, default, notes (the one asked for lit).
fn column_section(structure: &Structure, focus: Option<&str>) -> Section {
    let t = i18n::t;
    Section {
        title: i18n::tr!("database.columns", count = structure.columns.len()),
        heads: vec![
            t("database.col_name"),
            t("database.col_type"),
            t("database.col_null"),
            t("database.col_default"),
            t("database.col_notes"),
        ],
        shares: vec![0.22, 0.18, 0.1, 0.18, 0.32],
        rows: structure
            .columns
            .iter()
            .map(|c| {
                vec![
                    Cell { key: c.in_key, ..Cell::plain(c.name.clone()) },
                    Cell::mono(c.declared_type.clone()),
                    Cell::muted(if c.nullable { t("database.yes") } else { t("database.no") }),
                    Cell::mono(c.default.clone().unwrap_or_default()),
                    Cell::muted(column_notes(structure, c)),
                ]
            })
            .collect(),
        empty: t("database.none"),
        focus: focus.and_then(|f| {
            let columns = &structure.columns;
            columns
                .iter()
                .position(|c| c.name == f)
                .or_else(|| columns.iter().position(|c| c.name.eq_ignore_ascii_case(f)))
        }),
    }
}

/// The indexes: name, columns, unique.
fn index_section(structure: &Structure) -> Section {
    let t = i18n::t;
    Section {
        title: i18n::tr!("database.indexes", count = structure.indexes.len()),
        heads: vec![
            t("database.col_name"),
            t("database.index_columns"),
            t("database.index_unique"),
        ],
        shares: vec![0.35, 0.45, 0.2],
        rows: structure
            .indexes
            .iter()
            .map(|i| {
                let mut name = i.name.clone();
                if i.implicit {
                    name.push_str(&format!(" ({})", t("database.index_implicit")));
                }
                vec![
                    Cell::plain(name),
                    Cell::mono(i.columns.join(", ")),
                    Cell::muted(if i.unique { t("database.yes") } else { t("database.no") }),
                ]
            })
            .collect(),
        empty: t("database.none"),
        focus: None,
    }
}

/// The foreign keys: name, columns, references, actions.
fn key_section(structure: &Structure) -> Section {
    let t = i18n::t;
    Section {
        title: i18n::tr!("database.foreign_keys", count = structure.foreign_keys.len()),
        heads: vec![
            t("database.col_name"),
            t("database.fk_columns"),
            t("database.fk_references"),
            t("database.fk_actions"),
        ],
        shares: vec![0.2, 0.2, 0.3, 0.3],
        rows: structure
            .foreign_keys
            .iter()
            .map(|f| {
                vec![
                    Cell::plain(f.name.clone().unwrap_or_else(|| "—".to_owned())),
                    Cell::mono(f.columns.join(", ")),
                    Cell::mono(format!("{} ({})", f.table, f.references.join(", "))),
                    Cell::muted(i18n::tr!(
                        "database.fk_on",
                        update = action(f.on_update),
                        delete = action(f.on_delete)
                    )),
                ]
            })
            .collect(),
        empty: t("database.none"),
        focus: None,
    }
}

impl DataView {
    pub(super) fn paint_structure(&mut self, pen: &mut ScenePen<'_, '_>, area: Rect) {
        let (icons, ds) = (pen.icons, pen.ds);
        let px = |v: f32| ds.px(v);
        let layer = pen.scene.push_layer(Some(area));
        let structure = self.grid.as_ref().and_then(|g| g.source().structure().cloned());
        let Some(structure) = structure else {
            let label = i18n::t("grid.loading");
            let loader = ds::Loader::with_text(&label);
            let w = loader.width(pen.text, ds);
            ds::loader(
                &mut Pen { layer, text: pen.text, icons, ds },
                (area.min_x() + (area.size.width - w) / 2.0, area.min_y() + area.size.height / 2.0),
                &loader,
            );
            return;
        };
        let sections = sections(&structure, self.structure_focus.as_deref());
        let can = self.schema_changes();
        let view = self.table().is_some_and(|t| t.kind == database::TableKind::View);
        let adds = [
            (Part::Columns, can.columns),
            (Part::Indexes, can.indexes),
            (Part::Keys, can.foreign_keys),
        ];
        let row_h = px(SECTION_ROW_H);
        let content: f32 = sections
            .iter()
            .map(|s| {
                px(SECTION_CHROME) + row_h * (s.rows.len().max(1) as f32 + 1.0) + px(space::LG)
            })
            .sum::<f32>()
            + px(space::XL);
        // The column pointed at, brought into view once (its row centered when it can be).
        if std::mem::take(&mut self.structure_reveal)
            && let Some(row) = sections.first().and_then(|s| s.focus)
        {
            let top = px(STRUCTURE_TOP) + px(SECTION_TITLE_ROOM) + row_h * (row as f32 + 1.0);
            self.structure_scroll = top - (area.size.height - row_h) / 2.0;
        }
        self.structure_scroll =
            self.structure_scroll.clamp(0.0, (content - area.size.height).max(0.0));
        let mut y = area.min_y() + px(STRUCTURE_TOP) - self.structure_scroll;
        let x = area.min_x() + px(space::XL);
        let width = (area.size.width - px(STRUCTURE_MARGINS)).max(px(STRUCTURE_LEAST));
        for (section, (part, can)) in sections.iter().zip(adds) {
            let add = (can && !view).then(|| add_label(part));
            let hovered = self.hover == Some(Hit::Add(part));
            let painted = paint_section(
                &mut Pen { layer, text: pen.text, icons, ds },
                (section, add.as_deref().map(|label| (label, hovered))),
                (x, y, width),
            );
            y = painted.bottom;
            if let Some(r) = painted.add {
                self.hits.push((r, Hit::Add(part)));
                if painted.compact {
                    self.tips.push((r, add_label(part)));
                }
            }
            for r in painted.keys {
                if r.intersect(&area).is_some() {
                    self.tips.push((r, i18n::t("database.tip_primary_key")));
                }
            }
            for (i, r) in painted.rows.into_iter().enumerate() {
                if let Some(r) = r.intersect(&area) {
                    self.hits.push((r, Hit::Row(part, i)));
                }
            }
        }
        let scroll = self.structure_scroll;
        self.structure_bar.paint(pen.scene, (ds.palette, ds.scale), (area, content, scroll));
    }
}

/// Where a section was drawn: its end, its rows, its title's button (only its icon), the
/// keys' marks.
struct Painted {
    bottom: f32,
    rows: Vec<Rect>,
    add: Option<Rect>,
    compact: bool,
    keys: Vec<Rect>,
}

/// A section at (`x`, `y`), `width` wide; `add`: its title's button (its label, hovered).
fn paint_section(
    pen: &mut Pen<'_, '_>,
    (section, add): (&Section, Option<(&str, bool)>),
    (x, mut y, width): (f32, f32, f32),
) -> Painted {
    let ds = pen.ds;
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let (add_rect, compact) = paint_section_title(pen, (section, add), (x, y, width));
    y += px(SECTION_TITLE_ROOM);
    let mut row_rects = Vec::new();
    let row_h = px(SECTION_ROW_H);
    let rows = section.rows.len().max(1);
    let card = Rect::new((x, y), (width, row_h * (rows as f32 + 1.0)));
    pen.layer.quad(
        Quad::filled(card, p.text.with_alpha(CARD_FILL))
            .rounded(px(ds::radius::MD))
            .bordered(ds.line(), p.border),
    );
    let head = Rect::new((x, y), (width, row_h));
    pen.layer.quad(Quad::filled(
        Rect::new((x + ds.line(), y + ds.line()), (width - 2.0 * ds.line(), row_h - ds.line())),
        p.text.with_alpha(HEAD_FILL),
    ));
    let head_font = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
    let cell_font = ds.ui_font(type_scale::FIELD);
    let mut edges = vec![x];
    let mut acc = x;
    for share in &section.shares {
        acc += width * share;
        edges.push(acc);
    }
    for (i, h) in section.heads.iter().enumerate() {
        let room = edges[i + 1] - edges[i] - px(space::XL);
        let line = ds::ellipsize(pen.text, (&h.to_uppercase(), &head_font), room.max(0.0));
        let shaped = pen.text.shape_line(&line, &head_font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (edges[i] + px(space::MD), ds::optical_baseline(head.min_y(), row_h, &head_font)),
                p.text_muted,
            ),
        );
    }
    y += row_h;
    if section.rows.is_empty() {
        ds::Divider::across((x, x + width), y).paint((pen.layer, ds));
        let shaped = pen.text.shape_line(&section.empty, &cell_font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (x + px(space::MD), ds::optical_baseline(y, row_h, &cell_font)),
                p.text_muted,
            ),
        );
        y += row_h;
    }
    let mut keys = Vec::new();
    for (r, row) in section.rows.iter().enumerate() {
        row_rects.push(Rect::new((x, y), (width, row_h)));
        if section.focus == Some(r) {
            let lit = Rect::new((x + ds.line(), y), (width - 2.0 * ds.line(), row_h));
            ds::RowHighlight::new(true, false)
                .selected_alpha(FOCUS_FILL)
                .radius(0.0)
                .paint(pen.layer, ds, lit);
            pen.layer.quad(Quad::filled(
                Rect::new((x + ds.line(), y), (px(FOCUS_MARK_W), row_h)),
                p.accent,
            ));
        }
        paint_section_row(pen, (row, &edges, &mut keys), (x, y, width));
        y += row_h;
    }
    Painted { bottom: y + px(space::XL), rows: row_rects, add: add_rect, compact, keys }
}

/// A section's title, and its title's button on the right (`+ Column`; only `+` when the
/// title wouldn't fit beside it, its label then in its tooltip): the button's place, and
/// whether it's only `+`.
fn paint_section_title(
    pen: &mut Pen<'_, '_>,
    (section, add): (&Section, Option<(&str, bool)>),
    (x, y, width): (f32, f32, f32),
) -> (Option<Rect>, bool) {
    let ds = pen.ds;
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let title_font = ds.ui_font(type_scale::HEADING_XS).with_weight(Font::SEMIBOLD);
    let mut add_rect = None;
    let mut compact = false;
    let mut title_room = width;
    if let Some((label, hovered)) = add {
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("plus")
            .label(label)
            .tone(Tone::Accent)
            .hovered(hovered);
        let h = px(button_size::MEDIUM);
        let full = ds::button_width((pen.text, ds), &spec, h);
        let title_w = pen.text.shape_line(&section.title, &title_font).width;
        compact = title_w + px(space::MD) + full > width;
        let (w, spec) =
            if compact { (h, ButtonSpec { label: None, ..spec }) } else { (full, spec) };
        let r = Rect::new(((x + width - w).round(), (y - px(ADD_UP)).round()), (w, h));
        ds::button(pen, r, spec);
        title_room = r.min_x() - x - px(space::MD);
        add_rect = Some(r);
    }
    let title = ds::ellipsize(pen.text, (&section.title, &title_font), title_room.max(0.0));
    let shaped = pen.text.shape_line(&title, &title_font);
    draw_text(pen.layer, (&shaped, (x, (y + px(TITLE_BASE)).round()), p.text));
    (add_rect, compact)
}

/// A row's cells at `y` across the `edges` (a key's mark before its name, kept in `keys`).
fn paint_section_row(
    pen: &mut Pen<'_, '_>,
    (row, edges, keys): (&[Cell], &[f32], &mut Vec<Rect>),
    (x, y, width): (f32, f32, f32),
) {
    let (icons, ds) = (pen.icons, pen.ds);
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let row_h = px(SECTION_ROW_H);
    let cell_font = ds.ui_font(type_scale::FIELD);
    let mono = ds.code_font(-1.5);
    ds::Divider::across((x, x + width), y).paint((pen.layer, ds));
    for (i, cell) in row.iter().enumerate() {
        let mut cx = edges[i] + px(space::MD);
        let mut room = edges[i + 1] - edges[i] - px(space::XL);
        if cell.key
            && let Some(id) = icons.id("key")
        {
            let s = px(KEY_ICON);
            let mark = Rect::new((cx, (y + (row_h - s) / 2.0).round()), (s, s));
            ui_kit::draw_icon((pen.layer, icons), (id, mark, p.warning));
            keys.push(mark);
            cx += s + px(KEY_ICON_GAP);
            room -= s + px(KEY_ICON_GAP);
        }
        let font = if cell.mono { &mono } else { &cell_font };
        let line = ds::ellipsize(pen.text, (&cell.text, font), room.max(0.0));
        let shaped = pen.text.shape_line(&line, font);
        let color = if cell.muted { p.text_muted } else { p.text };
        draw_text(pen.layer, (&shaped, (cx, ds::optical_baseline(y, row_h, font)), color));
    }
}

/// A section's row, and its head's (logical pixels).
const SECTION_ROW_H: f32 = 30.0;
