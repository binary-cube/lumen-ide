//! The Push… dialog's view: its form drawn, what's clicked and typed.

use std::sync::Arc;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use i18n::{t, tr};
use kernel::{Point, Rect};
use render_api::Layer;
use text_layout::TextSystem;
use ui_components::control::{Control, Controls, OneClick, Thumb};
use ui_components::ds::{self, Check, Ctx};
use ui_components::picker::{Picker, PickerEvent, PickerItem};
use ui_components::{
    KeyReach, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerPaint, WithHost,
};
use ui_kit::draw_text;
use version_control::Repository;
use version_control::application::SyncOp;

use super::parts::NameFields;
use super::{PushForm, PushRequest};
use crate::views::parts::{Tune, Tuned};

/// The rows' height and how many are shown before the table scrolls (logical pixels, rows).
const ROW_H: f32 = 34.0;
/// The room between the columns' line and the first row (logical pixels).
const TABLE_TOP: f32 = 6.0;
use crate::views::dialog_field::{DIALOG_PAD, DIALOG_STEP, DIALOG_TOP, NOTE_H};

/// The remote's row (logical pixels): its height, its label's column, its field, the room it
/// takes.
const REMOTE_ROW_H: f32 = 32.0;
const REMOTE_LABEL_W: f32 = 130.0;
const REMOTE_FIELD_W: f32 = 150.0;
const REMOTE_ROOM: f32 = 44.0;
/// The branches' table (logical pixels): its headings' line, a name's field inset in its cell
/// and below its row's top, a tick's column.
const HEADINGS_H: f32 = 24.0;
const NAME_FIELD_INSET: f32 = 6.0;
const NAME_FIELD_TOP: f32 = 3.0;
const TICK_W: f32 = 52.0;
/// An option's checkbox row (logical pixels), its label after it.
const BOX_ROW_H: f32 = 28.0;
const BOX_GAP: f32 = 6.0;

pub(super) const ROWS_SHOWN: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hit {
    Remote,
    Push(usize),
    Name(usize),
    Track(usize),
    All,
    Tags,
    Force,
}

/// The footer's buttons (their commands).
const GO: &str = "push-go";
const CANCEL: &str = "push-cancel";

#[derive(Default)]
pub struct PushDialog {
    repo: Option<Arc<dyn Repository>>,
    form: Option<PushForm>,
    picker: Picker,
    remote_field: Rect,
    /// The row typed in.
    typing: Option<usize>,
    /// The first row shown.
    first: usize,
    /// The wheel's movement not yet a whole row; a row's height (physical pixels).
    wheel: f32,
    row_h: f32,
    /// A force push asked for once: the next "go" sends it.
    confirming: bool,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    done: bool,
    /// Where the mouse was last (the wheel goes to the part there).
    pointer: Point,
    /// The table's scrollbar (more branches than shown): the app's, a row at a time.
    bar: ui_components::EdgeScrollbar,
    /// Where it goes: along the table, in the margin right of it; and how many rows.
    bar_area: Option<(Rect, usize)>,
    /// Its parts' state of use (see [`PushDialog::with_controls`]).
    controls: Controls,
}

/// The places of its parts in [`PushDialog::with_controls`].
const REMOTES: usize = 0;
const NAMES: usize = 2;

impl std::fmt::Debug for PushDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PushDialog").field("done", &self.done).finish_non_exhaustive()
    }
}

impl PushDialog {
    /// The rows scrolled to `offset` (the scrollbar's, a row being `row_h`): the nearest
    /// row first, within the ends. `true` if they moved.
    fn scroll_to(&mut self, offset: f32) -> bool {
        let Some(form) = &self.form else { return false };
        let last = form.lines.len().saturating_sub(ROWS_SHOWN);
        let first =
            if self.row_h > 0.0 { (offset / self.row_h).round().max(0.0) as usize } else { 0 };
        let first = first.min(last);
        let moved = first != self.first;
        self.first = first;
        moved
    }

    /// Its parts used as controls, the topmost first, with their state of use: the remotes'
    /// list (over everything while open, a press on it a single click), the table's scrollbar
    /// (its offset in rows: where the thumb goes, the nearest row comes first), the rows'
    /// names to type ([`NameFields`]).
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let shown = self.row_h * self.first as f32;
        let mut offset = shown;
        let tune = Tune { keeps_wheel: true, ..Tune::default() };
        let mut remotes = Tuned { part: &mut self.picker, tune };
        let mut remotes = OneClick(&mut remotes);
        let mut table = Thumb { bar: &mut self.bar, offset: &mut offset };
        let lines = self.form.as_mut().map_or(&mut [][..], |f| &mut f.lines[..]);
        let mut names = NameFields {
            lines,
            hits: &self.hits,
            typing: &mut self.typing,
            first: &mut self.first,
            confirming: &mut self.confirming,
        };
        let mut parts: [&mut dyn Control; 3] = [&mut remotes, &mut table, &mut names];
        let answer = f(&mut self.controls, &mut parts);
        if offset != shown {
            self.scroll_to(offset);
        }
        answer
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        // On the table's scrollbar: no row under it.
        if self.bar.contains(p) {
            return None;
        }
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The push sent (a force push only the second time): the dialog closes, the status bar
    /// tells how it went.
    fn give(&mut self) {
        let Some(form) = &self.form else { return };
        if form.problem().is_some() {
            return;
        }
        if form.force && !self.confirming {
            self.confirming = true;
            return;
        }
        let plan = form.plan();
        let Some(repo) = self.repo.clone() else { return };
        self.action = Some(ViewerAction::WithHost(WithHost::once(move |host| {
            crate::sync::start(host, (repo, SyncOp::Push), move |repo| repo.push_plan(&plan));
        })));
        self.done = true;
    }

    fn open_remotes(&mut self) {
        let Some(form) = &self.form else { return };
        let items = form
            .remotes
            .iter()
            .map(|r| PickerItem { label: r.name.as_str().into(), ..PickerItem::default() })
            .collect();
        self.picker.open(items, Some(form.remote));
    }

    fn picked(&mut self, event: Option<PickerEvent>) {
        if let (Some(PickerEvent::Chosen(at)), Some(form)) = (event, self.form.as_mut()) {
            form.choose_remote(at);
            self.confirming = false;
        }
    }

    /// What a press on `hit` does to the form (a name's field is a part of its own:
    /// [`NameFields`]). The remotes' list opened has the keys.
    fn apply(&mut self, hit: Hit) {
        let Some(form) = self.form.as_mut() else { return };
        match hit {
            Hit::Remote => {
                self.open_remotes();
                self.with_controls(|c, parts| c.focus(parts, Some(REMOTES)));
            }
            Hit::Push(i) => form.lines[i].push = !form.lines[i].push,
            Hit::Track(i) => form.lines[i].track = !form.lines[i].track,
            Hit::Name(_) => {}
            Hit::All => form.toggle_all(),
            Hit::Tags => form.tags = !form.tags,
            Hit::Force => form.force = !form.force,
        }
        self.confirming = false;
    }

    /// The remote's row from `y`: its label, its list, where it leads. Where the table starts.
    fn paint_remote_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        form: &PushForm,
        ((left, right), y): ((f32, f32), f32),
    ) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let (font, small) = (ds.ui_font(type_scale::FIELD), ds.ui_font(type_scale::SECONDARY));
        let label = |layer: &mut Layer,
                     text: &mut TextSystem,
                     value: &str,
                     x: f32,
                     y: f32,
                     h: f32,
                     color| {
            let shaped = text.shape_line(value, &font);
            draw_text(layer, (&shaped, (x, ds::optical_baseline(y, h, &font)), color));
        };
        label(
            &mut *pen.layer,
            &mut *pen.text,
            &t("git.push_to_repository"),
            left,
            y,
            px(REMOTE_ROW_H),
            p.text,
        );
        let field =
            Rect::new((left + px(REMOTE_LABEL_W), y), (px(REMOTE_FIELD_W), px(REMOTE_ROW_H)));
        let spec = ds::DropdownSpec {
            value: form.remote_name(),
            open: self.picker.is_open(),
            hovered: self.hover == Some(Hit::Remote),
            enabled: true,
            note: None,
            placeholder: None,
        };
        ds::dropdown(pen, field, spec);
        self.remote_field = field;
        self.hits.push((field, Hit::Remote));
        let url = form.remotes.get(form.remote).map_or("", |r| r.url.as_str());
        let url_x = field.max_x() + px(space::MD);
        let shown = ds::ellipsize(pen.text, (url, &small), (right - url_x).max(0.0));
        let shaped = pen.text.shape_line(&shown, &small);
        draw_text(
            pen.layer,
            (&shaped, (url_x, ds::optical_baseline(y, px(REMOTE_ROW_H), &small)), p.text_muted),
        );
        y + px(REMOTE_ROOM)
    }

    /// The branches' table from `y`: its heads, a line, then the rows in view (a tick, the
    /// local branch, its name there — red when Git would refuse it —, a tick). Its rows'
    /// rectangle.
    fn paint_branch_table(
        &mut self,
        pen: &mut Pen<'_, '_>,
        form: &mut PushForm,
        (cols, mut y, focused): (PushColumns, f32, bool),
    ) -> f32 {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let font = ds.ui_font(type_scale::FIELD);
        let small = ds.ui_font(type_scale::SECONDARY);
        let PushColumns { left, right, push_w, track_w, name_w, local_x, name_x, track_x } = cols;
        let width = right - left;
        let heads = [
            (t("git.push_col_push"), left),
            (t("git.push_col_local"), local_x),
            (t("git.push_col_remote"), name_x),
            (t("git.push_col_track"), track_x),
        ];
        for (head, x) in &heads {
            let shaped = pen.text.shape_line(head, &small);
            draw_text(
                pen.layer,
                (&shaped, (*x, ds::optical_baseline(y, px(HEADINGS_H), &small)), p.text_muted),
            );
        }
        y += px(HEADINGS_H);
        ds::Divider::across((left, left + width), y).paint((&mut *pen.layer, ds));
        // The rows a little below the line (a field never touches it).
        y += px(TABLE_TOP);
        let table = Rect::new((left, y), (width, self.row_h * ROWS_SHOWN as f32));
        let last = form.lines.len().saturating_sub(ROWS_SHOWN);
        self.first = self.first.min(last);
        let first = self.first;
        let count = form.lines.len();
        let style = ds::field_style(ds, ds.code_font(-1.0), false);
        let bad = ds::field_style(ds, ds.code_font(-1.0), true);
        for (i, line) in form.lines.iter_mut().enumerate().skip(first).take(ROWS_SHOWN) {
            let row_y = y + self.row_h * (i - first) as f32;
            let mid = row_y + self.row_h / 2.0;
            let state = |on: bool| if on { Check::On } else { Check::Off };
            ds::checkbox(&mut pen.lend(), (left + px(space::XS), mid), (state(line.push), true));
            self.hits.push((Rect::new((left, row_y), (push_w, self.row_h)), Hit::Push(i)));
            let shown =
                ds::ellipsize(pen.text, (&line.local, &font), name_w - px(NAME_FIELD_INSET));
            let shaped = pen.text.shape_line(&shown, &font);
            draw_text(
                pen.layer,
                (&shaped, (local_x, ds::optical_baseline(row_y, self.row_h, &font)), p.text),
            );
            let field = Rect::new(
                (name_x, row_y + px(NAME_FIELD_TOP)),
                (name_w, self.row_h - px(NAME_FIELD_TOP * 2.0)),
            );
            let invalid = line.push
                && version_control::check_ref_name(line.remote_name.text().trim()).is_err();
            let active = focused && self.typing == Some(i);
            line.remote_name.paint(
                (&mut *pen.layer, &mut *pen.text),
                (field, active),
                ("", if invalid { &bad } else { &style }),
            );
            self.hits.push((field, Hit::Name(i)));
            ds::checkbox(
                &mut pen.lend(),
                (track_x + px(space::XS), mid),
                (state(line.track), true),
            );
            self.hits.push((Rect::new((track_x, row_y), (track_w, self.row_h)), Hit::Track(i)));
        }
        // How far it's scrolled, when they don't all fit: the app's scrollbar, in the margin
        // right of the table (painted over everything, after).
        self.bar_area = (count > ROWS_SHOWN).then(|| {
            let lane =
                Rect::new((left, table.min_y()), (right + px(space::LG) - left, table.size.height));
            (lane, count)
        });
        table.max_y()
    }

    /// The boxes under the table at `y`: every branch, every tag, force.
    fn paint_boxes(&mut self, pen: &mut Pen<'_, '_>, form: &PushForm, (left, y): (f32, f32)) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let font = ds.ui_font(type_scale::FIELD);
        let mut x = left;
        let boxes = [
            (t("git.push_select_all"), form.all_state(), Hit::All),
            (t("git.push_all_tags"), if form.tags { Check::On } else { Check::Off }, Hit::Tags),
            (t("git.push_force"), if form.force { Check::On } else { Check::Off }, Hit::Force),
        ];
        for (name, state, hit) in boxes {
            let r = ds::checkbox(&mut pen.lend(), (x, y + px(BOX_ROW_H / 2.0)), (state, true));
            let shaped = pen.text.shape_line(&name, &font);
            let end = r.max_x() + px(BOX_GAP) + shaped.width;
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (r.max_x() + px(BOX_GAP), ds::optical_baseline(y, px(BOX_ROW_H), &font)),
                    p.text,
                ),
            );
            self.hits.push((Rect::new((x, y), (end - x, px(BOX_ROW_H))), hit));
            x = end + px(space::XL);
        }
    }

    fn paint_body(&mut self, pen: &mut Pen<'_, '_>, b: Rect, focused: bool) {
        let Pen { layer, text, icons, ds } = pen.lend();
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let pad = px(DIALOG_PAD);
        let (left, right) = (b.min_x() + pad, b.max_x() - pad);
        self.row_h = px(ROW_H);
        self.hits.clear();
        let Some(mut form) = self.form.take() else { return };
        // The remote and where it leads.
        let small = ds.ui_font(type_scale::SECONDARY);
        let mut y = b.min_y() + px(DIALOG_TOP);
        y = self.paint_remote_row(&mut Pen { layer, text, icons, ds }, &form, ((left, right), y));
        // The table: a tick, the local branch, its name there, a tick.
        let width = right - left;
        let cols = PushColumns::new(ds, (left, right));
        y = self.paint_branch_table(
            &mut Pen { layer, text, icons, ds },
            &mut form,
            (cols, y, focused),
        );
        y += px(space::SM);
        // The boxes under the table.
        let force_warning = form.force;
        self.paint_boxes(&mut Pen { layer, text, icons, ds }, &form, (left, y));
        y += px(DIALOG_STEP);
        // What stands in the way, or what a force push means.
        let problem = form.problem();
        let remote = form.remote_name().to_owned();
        let note = match (&problem, force_warning) {
            (Some(why), _) => Some((why.clone(), p.danger)),
            (None, true) => {
                Some((tr!("git.push_force_warning", remote = remote.as_str()), p.danger))
            }
            _ => None,
        };
        if let Some((note, color)) = note {
            let shown = ds::ellipsize(text, (&note, &small), width);
            let shaped = text.shape_line(&shown, &small);
            draw_text(layer, (&shaped, (left, ds::optical_baseline(y, px(NOTE_H), &small)), color));
        }
        self.form = Some(form);
    }
}

impl Viewer for PushDialog {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn modal(&self) -> Option<&dyn ui_components::ModalView> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(request) = data.downcast_ref::<PushRequest>() else { return };
        self.repo = Some(Arc::clone(&request.repo));
        let form = PushForm::new(request);
        // The branch pushed (the current one) in sight, about the middle of the rows.
        if let Some(at) = form.lines.iter().position(|l| l.push) {
            self.first = at.saturating_sub(ROWS_SHOWN / 2);
        }
        self.form = Some(form);
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn press(&mut self, p: Point, clicks: u32) -> Option<ViewerAction> {
        // The remotes' list, the table's scrollbar (its thumb: a drag follows, or the rows
        // moved there), a row's name (the caret put). A press on nothing keeps the focus.
        let missed = self.hit(p).is_none();
        let pressed = self.with_controls(|c, parts| {
            if missed && !parts.iter().any(|part| part.hit(p)) {
                return None;
            }
            c.press(parts, p, clicks)
        });
        if pressed.is_some() {
            let event = self.picker.take_event();
            self.picked(event);
            return None;
        }
        if let Some(hit) = self.hit(p) {
            self.apply(hit);
        }
        self.action.take()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        self.press(p, 1)
    }

    fn drag(&mut self, p: Point) -> bool {
        let first = self.first;
        let dragged = self.with_controls(|c, parts| c.drag(parts, p));
        dragged.is_some_and(|(_, moved)| moved || self.first != first)
    }

    fn hover(&mut self, p: Point) -> bool {
        self.pointer = p;
        let parts = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        // A part under the mouse (the remotes' list open has it over everything): the
        // form's own hover stays as it was.
        if self.controls.hovered().is_some() {
            return parts;
        }
        let hover = self.hit(p);
        let changed = hover != self.hover || parts;
        self.hover = hover;
        changed
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        // The remotes' list open takes the wheel (it's over everything).
        let pointer = self.pointer;
        if self.with_controls(|c, parts| c.scroll(parts, pointer, (dx, dy))).is_some() {
            return true;
        }
        let Some(form) = &self.form else { return false };
        self.wheel += dy;
        let rows = (self.wheel / self.row_h.max(1.0)).trunc();
        self.wheel -= rows * self.row_h;
        let last = form.lines.len().saturating_sub(ROWS_SHOWN) as f32;
        let first = (self.first as f32 + rows).clamp(0.0, last) as usize;
        let moved = first != self.first;
        self.first = first;
        moved
    }

    fn command(&mut self, id: &str) -> bool {
        match id {
            GO => {
                self.give();
                return true;
            }
            CANCEL => {
                self.action = Some(ViewerAction::Close);
                return true;
            }
            _ => {}
        }
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }

    fn in_tab_mut(&mut self) -> Option<&mut dyn ui_components::InTab> {
        Some(self)
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn selecting(&self) -> Option<&dyn ui_components::Selecting> {
        Some(self)
    }

    fn selecting_mut(&mut self) -> Option<&mut dyn ui_components::Selecting> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../../tests/unit/views/push_dialog/view.rs"]
mod tests;

/// The branches' table's columns between `left` and `right`: a tick, the local branch, its
/// name there, a tick.
#[derive(Clone, Copy)]
struct PushColumns {
    left: f32,
    right: f32,
    push_w: f32,
    track_w: f32,
    name_w: f32,
    local_x: f32,
    name_x: f32,
    track_x: f32,
}

impl PushColumns {
    /// The columns fitted to the width.
    fn new(ds: &Ctx<'_>, (left, right): (f32, f32)) -> Self {
        let px = |v: f32| ds.px(v);
        let (push_w, track_w) = (px(TICK_W), px(TICK_W));
        let name_w = ((right - left - push_w - track_w) / 2.0 - px(space::SM)).floor();
        let local_x = left + push_w;
        let name_x = local_x + name_w + px(space::SM);
        Self { left, right, push_w, track_w, name_w, local_x, name_x, track_x: right - track_w }
    }
}
