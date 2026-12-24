//! The editor drawn: the request on the left (its method, URL and Send, its tabs and what
//! the chosen one holds), its latest response on the right; each part's area kept for the
//! clicks ([`Hit`]).

use i18n::t;
use kernel::{Rect, Rgba};
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{
    self, ButtonKind, ButtonSpec, Check, Ctx, DropdownSpec, Tone, button_size,
};
use ui_components::tab_strip::{self, UnderlineTab};
use ui_components::{MultilineSpec, Viewer, ViewerPaint};
use ui_kit::{TextInputStyle, draw_text};

use super::form::{AuthKind, BodyKind, Row, Table};
use super::{Area, Focus, Hit, RequestEditor, Tab};
use crate::views::response_view::Part;

mod whole;

const TOP: f32 = 48.0;
/// The form's tabs: the room each side of a label (logical pixels) while they fit, closer
/// together when they don't, then smaller; the gap between them while they fit.
const TAB_PAD: f32 = 10.0;
const TAB_PAD_CLOSE: f32 = 6.0;
const TAB_PAD_SMALL: f32 = 5.0;
const TAB_GAP: f32 = 4.0;
/// Its tabs' row: as high as the response's status row beside it (one line across).
const TABS: f32 = crate::views::response_view::STATUS;
const ROW: f32 = 34.0;
const PAD: f32 = 14.0;
/// The request's share of the width, at first.
const DEFAULT_SHARE: f32 = 0.56;
/// The room kept for the URL field's × on its right (logical pixels).
const CLEAR_ROOM: f32 = 30.0;
/// The method's field (logical pixels).
const METHOD_W: f32 = 104.0;
/// The least the method's field narrows to in a narrow request (logical pixels): its
/// longest names cut short.
const METHOD_LEAST: f32 = 76.0;
/// The least the URL field keeps before Send shows its icon alone (logical pixels).
const URL_LEAST: f32 = 120.0;
/// The room between the top row's parts: the method, the URL, Send (logical pixels).
const TOP_GAP: f32 = 8.0;

/// A field without a frame (a table's cell, between the table's lines): typed in, its
/// caret shows it.
fn cell_style(ds: &Ctx<'_>, font: Font) -> TextInputStyle {
    let mut style = ds::field_style(ds, font, false);
    style.background = Rgba::TRANSPARENT;
    style.border = Rgba::TRANSPARENT;
    style.border_focused = Rgba::TRANSPARENT;
    style
}

/// The buttons drawn by their icons alone, with their labels (their tooltips).
type Tips = Vec<(Rect, String)>;

/// A button of a table's actions row: its label, its icon, what it does, whether it goes at
/// the row's end.
struct Action {
    label: String,
    icon: &'static str,
    hit: Hit,
    end: bool,
}

/// What every table offers: a row added, all of them deleted.
fn table_actions(table: Table) -> [Action; 2] {
    [
        Action { label: t("http.add_row"), icon: "plus", hit: Hit::Add(table), end: false },
        Action {
            label: t("http.delete_all"),
            icon: "trash",
            hit: Hit::DeleteAll(table),
            end: false,
        },
    ]
}

/// A table's actions on a row at the top of `content`, the shared row of buttons: labeled
/// while they fit, by their icons otherwise (their labels then their tooltips). The row.
fn actions_row(
    ((layer, text, icons), ds): ((&mut Layer, &mut TextSystem, &icons::Icons), &Ctx<'_>),
    ((content, hover), actions): ((Rect, Option<Hit>), &[Action]),
    (hits, tips): (&mut Vec<(Rect, Hit)>, &mut Tips),
) -> Rect {
    let row = Rect::new(
        (content.min_x(), content.min_y()),
        (content.size.width, ds.px(ds::TOOLBAR_BUTTON_H)),
    );
    let buttons: Vec<ds::RowButton<'_>> = actions
        .iter()
        .map(|a| {
            let spec = ButtonSpec::new(ButtonKind::Toolbar)
                .label(&a.label)
                .icon(a.icon)
                .hovered(hover == Some(a.hit));
            if a.end { ds::RowButton::end(spec) } else { ds::RowButton::start(spec) }
        })
        .collect();
    let placed = ds::button_row(&mut Pen { layer, text, icons, ds }, row, &buttons);
    for (action, placed) in actions.iter().zip(placed) {
        hits.push((placed.rect, action.hit));
        if let Some(tip) = placed.tip {
            tips.push((placed.rect, tip.to_owned()));
        }
    }
    row
}

/// How far past a row's checkbox its remove button's center is (logical pixels): 12 apart,
/// then half its 16-pixel icon.
const TRASH_CENTER: f32 = 20.0;

/// Where each part drawn answers a click.
type Hits<'a> = &'a mut Vec<(Rect, Hit)>;

/// A multipart field's kind (file or text) as a button from `(x, y)` on its row: its room.
fn paint_part_kind(
    pen: &mut Pen<'_, '_>,
    (file, hovered): (bool, bool),
    (x, y): (f32, f32),
) -> Rect {
    let px = |v: f32| pen.ds.px(v);
    let label = t(if file { "http.part_file" } else { "http.part_text" });
    let shaped = pen.text.shape_line(&label, &pen.ds.ui_font(type_scale::SECONDARY));
    let r = Rect::new((x, y + px(6.0)), (shaped.width + px(14.0), px(ROW) - px(space::MD)));
    let spec =
        ButtonSpec::new(ButtonKind::Soft).label(&label).rest_tone(Tone::Neutral).hovered(hovered);
    ds::button(pen, r, spec);
    r
}

/// A table's rows: the name, the value, on / off, remove (a multipart field: file or text).
fn paint_rows(
    ((layer, text, icons), ds): ((&mut Layer, &mut TextSystem, &icons::Icons), &Ctx<'_>),
    (area, table, rows): (Rect, Table, &mut [Row]),
    ((focus, hover), hits): ((Option<Focus>, Option<Hit>), Hits<'_>),
) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let font = ds.code_font(-0.5);
    let style = cell_style(ds, font);
    let row_h = px(ROW);
    let tail = px(if table == Table::Multipart { 112.0 } else { 64.0 });
    let name_w = ((area.size.width - tail) * 0.42).round();
    for (i, row) in rows.iter().enumerate() {
        let y = area.min_y() + i as f32 * row_h;
        if y + row_h > area.max_y() {
            break;
        }
        let name_r = Rect::new((area.min_x(), y + px(1.0)), (name_w, row_h - px(2.0)));
        let value_r = Rect::new(
            (name_r.max_x() + px(6.0), y + px(1.0)),
            ((area.size.width - tail - name_w - px(6.0)).max(0.0), row_h - px(2.0)),
        );
        let dim = !row.enabled;
        let mut s = style.clone();
        if dim {
            s.text = p.text_muted.with_alpha(0.6);
        }
        row.name.paint(
            (layer, text),
            (name_r, focus == Some(Focus::Cell(table, i, false))),
            (&t("http.cell_name"), &s),
        );
        row.value.paint(
            (layer, text),
            (value_r, focus == Some(Focus::Cell(table, i, true))),
            (&t("http.cell_value"), &s),
        );
        hits.push((name_r, Hit::Field(Focus::Cell(table, i, false))));
        hits.push((value_r, Hit::Field(Focus::Cell(table, i, true))));
        // The cell typed in: its ×.
        for (value, r, input) in [(false, name_r, &row.name), (true, value_r, &row.value)] {
            let cell = Focus::Cell(table, i, value);
            if focus == Some(cell) && !input.text().is_empty() {
                let x = ds::clear_button(
                    (layer, icons, ds),
                    (r.max_x() - px(14.0), r.min_y() + r.size.height / 2.0),
                    hover == Some(Hit::Clear(cell)),
                );
                hits.push((x, Hit::Clear(cell)));
            }
        }
        let mid = y + row_h / 2.0;
        let mut x = value_r.max_x() + px(10.0);
        if table == Table::Multipart {
            let pen = &mut Pen { layer, text, icons, ds };
            let r = paint_part_kind(pen, (row.file, hover == Some(Hit::FileToggle(i))), (x, y));
            hits.push((r, Hit::FileToggle(i)));
            x = r.max_x() + px(space::SM);
        }
        let check = ds::checkbox(
            &mut Pen { layer, text, icons, ds },
            (x, mid),
            (if row.enabled { Check::On } else { Check::Off }, true),
        );
        hits.push((check, Hit::Check(table, i)));
        let trash = ds::square_button(
            ds,
            (check.max_x() + px(TRASH_CENTER) - px(button_size::SMALL) / 2.0, mid),
            button_size::SMALL,
        );
        let lit = hover == Some(Hit::Remove(table, i));
        // Removing it: in the danger color under the mouse.
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("trash")
            .rest_tone(Tone::Neutral)
            .hover_content_tone(Tone::Danger)
            .hovered(lit);
        ds::button(&mut Pen { layer, text, icons, ds }, trash, spec);
        hits.push((trash, Hit::Remove(table, i)));
        ds::Divider::across((area.min_x(), area.max_x()), y + row_h).paint((layer, ds));
    }
}
