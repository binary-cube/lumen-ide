//! The Change Signature preview (a tab): the parameters as a table — name, type, default,
//! and for a new one the value the existing calls pass — moved with ↑ ↓, removed with ✕,
//! added with "+"; the new signature above, and every call as it will read below (found on
//! a background thread, rewritten as the table is edited).

use crate::application::finding::{Finding, FindingMessage};
use i18n::t;
use kernel::{Point, Rect};
use reactive::{Seen, Store};
use refactor::signature::{Calls, NewParam, Param, SignatureContext, find_calls, render_params};
use refactor::{NameStyle, Plan, valid_name};
use render_api::Quad;
use text_layout::Font;
use ui_components::control::{Control, Controls};
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Tone, button_size, radius, space};
use ui_components::tools::panel::KeyReach;
use ui_components::{Viewer, ViewerAction, ViewerKey, ViewerPaint};
use ui_kit::{TextInput, TextInputStyle, draw_text};

use crate::application::plan_shown::{PlanChoice, PlanMessage, PlanShown};
use crate::views::page::{MIN_LIST, PageScroll};
use crate::views::param_fields::{NAME, ParamFields, ParamRow, VALUE};
use crate::views::plan_list::{Places, PlanList};
use ui_components::ds::Pen;

use crate::views::page::HEAD_MID;

/// The signature's line (of the text's color).
const SIGNATURE_FILL: f32 = 0.035;
/// The parameters' table (logical pixels): a row's buttons, a row and its field, the column
/// headings' line and their nudge right, the room after the rows; a field's caret.
const BUTTONS_W: f32 = 96.0;
const PARAM_ROW_H: f32 = 36.0;
const PARAM_FIELD_H: f32 = 30.0;
const HEADINGS_H: f32 = 24.0;
const HEADING_NUDGE: f32 = 2.0;
const TABLE_END: f32 = 6.0;
const CARET_W: f32 = 1.5;

/// The extension of the view's virtual tab.
pub const EXTENSION: &str = "view-signature";

/// What the view is opened with.
#[derive(Debug, Clone)]
pub struct SignatureData {
    pub context: SignatureContext,
}

/// The fields' place among the controls (see [`SignatureView::with_controls`]).
const FIELDS: usize = 2;

/// How far apart a parameter's ↑ ↓ ✕ start (logical pixels): a button and a gap.
const ROW_BUTTON_STEP: f32 = 32.0;

/// What a click hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Up(usize),
    Down(usize),
    Remove(usize),
    Add,
    Apply,
    Close,
}

#[derive(Default)]
pub struct SignatureView {
    context: Option<SignatureContext>,
    rows: Vec<ParamRow>,
    /// The field with the keyboard (row, column).
    focus: (usize, usize),
    /// Each field drawn last, with its (row, column).
    field_areas: Vec<(Rect, (usize, usize))>,
    /// A key or a text reached a field: the parameter and the calls follow it.
    typed: bool,
    calls: Option<Calls>,
    /// The search on its worker (`None` once done: cancelled by a newer one).
    finding: Store<Finding<Calls>>,
    seen: Seen,
    /// The plan shown and what's chosen in it (its model).
    shown: reactive::Store<PlanShown>,
    /// What its list chose last, for the model.
    chosen: Option<PlanChoice>,
    list: PlanList,
    page: PageScroll,
    /// Its controls' state of use (see [`SignatureView::with_controls`]).
    controls: Controls,
    /// What a press on the places decided, taken by the click.
    clicked: Option<ViewerAction>,
    action: Option<ViewerAction>,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
}

impl std::fmt::Debug for SignatureView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignatureView").field("params", &self.new_params()).finish_non_exhaustive()
    }
}

impl SignatureView {
    /// The new signature's parameters, as edited.
    pub fn new_params(&self) -> Vec<NewParam> {
        self.rows.iter().map(|r| r.new.clone()).collect()
    }

    /// The parameters are valid: names that are identifiers, none twice.
    pub fn valid(&self) -> bool {
        let names: Vec<&str> = self.rows.iter().map(|r| r.new.param().name.as_str()).collect();
        names.iter().all(|n| valid_name(n, NameStyle::CODE))
            && names.iter().enumerate().all(|(i, n)| !names[..i].contains(n))
    }

    /// Something changed (the order, a name, a type, a default, a parameter added / removed).
    pub fn changed(&self) -> bool {
        let Some(context) = &self.context else { return false };
        let old = &context.target.old;
        self.rows.len() != old.len()
            || self.rows.iter().enumerate().any(|(i, r)| match &r.new {
                NewParam::Kept { from, param } => *from != i || param != &old[*from],
                NewParam::Added { .. } => true,
            })
    }

    pub fn can_apply(&self) -> bool {
        self.valid()
            && self.changed()
            && self.shown.model().plan.get().as_ref().is_some_and(|p| p.chosen().0 > 0)
    }

    pub fn plan(&self) -> Option<&Plan> {
        self.shown.model().plan.get().as_ref()
    }

    /// Sets the calls found (from the background search, or directly in tests).
    pub fn set_calls(&mut self, calls: Calls) {
        self.calls = Some(calls);
        self.rebuild();
    }

    /// The plan again, for the table as it is now; the user's checkboxes are kept.
    fn rebuild(&mut self) {
        let (Some(context), Some(calls)) = (&self.context, &self.calls) else { return };
        let new = self.new_params();
        let before = self.shown.model().plan.get().clone();
        let chosen = |f: usize, c: usize| -> Option<bool> {
            let (path, list) = calls.files.get(f)?;
            let start = list.get(c)?.inside.start;
            before.as_ref()?.files.iter().find(|p| p.path == *path).and_then(|p| {
                p.occurrences.iter().find(|o| o.range.start == start).map(|o| o.chosen)
            })
        };
        let plan = calls.plan((&context.target, &new), (context.syntax.as_ref(), &chosen));
        self.shown.send(PlanMessage::Show(Some(Box::new(plan))));
        self.shown.drain();
    }

    /// A key or a text reached a field: its parameter and the calls follow it.
    fn edited(&mut self) {
        if !std::mem::take(&mut self.typed) {
            return;
        }
        if let Some(row) = self.rows.get_mut(self.focus.0) {
            row.sync();
        }
        self.rebuild();
    }

    fn field(&mut self) -> Option<&mut TextInput> {
        crate::views::param_fields::field(&mut self.rows, self.focus)
    }

    /// Types `text` into the focused field.
    pub fn type_text(&mut self, text: &str) {
        self.with_controls(|c, parts| c.text(parts, text));
        self.edited();
    }

    /// Focuses a field (`col` 3, the calls' value, only for a new parameter).
    #[cfg(test)]
    fn focus_field(&mut self, row: usize, col: usize) {
        crate::views::param_fields::focus_field(&mut self.rows, &mut self.focus, (row, col));
    }

    /// Moves a parameter by `delta` places.
    pub fn move_row(&mut self, row: usize, delta: isize) {
        let to = row as isize + delta;
        if to < 0 || to as usize >= self.rows.len() {
            return;
        }
        self.rows.swap(row, to as usize);
        self.focus = (to as usize, self.focus.1);
        self.rebuild();
    }

    pub fn remove_row(&mut self, row: usize) {
        if row < self.rows.len() {
            self.rows.remove(row);
            self.focus = (row.min(self.rows.len().saturating_sub(1)), NAME);
            self.rebuild();
        }
    }

    /// Adds a parameter at the end (before a variadic one); the calls get its value.
    pub fn add_row(&mut self) {
        let at = match self.rows.last() {
            Some(last) if last.new.param().variadic => self.rows.len() - 1,
            _ => self.rows.len(),
        };
        let name = (1..)
            .map(|i| format!("param{i}"))
            .find(|n| self.rows.iter().all(|r| r.new.param().name != *n));
        let param = Param { name: name.unwrap_or_default(), ..Param::default() };
        self.rows.insert(at, ParamRow::new(NewParam::Added { param, value: String::new() }));
        self.focus = (at, NAME);
        if let Some(field) = self.field() {
            field.select_all();
        }
        self.rebuild();
    }

    pub fn apply(&self) -> Option<ViewerAction> {
        if !self.can_apply() {
            return None;
        }
        Some(ViewerAction::ApplyRefactoring(self.shown.model().plan.get().clone()?))
    }

    fn search(&mut self) {
        let Some(context) = self.context.clone() else { return };
        let job = Box::new(move |stopped: &dyn Fn() -> bool| {
            Some(find_calls(
                &context.target,
                (context.syntax.as_ref(), context.sources.as_ref()),
                (context.resolver.as_ref(), &stopped),
            ))
        });
        self.finding.send(FindingMessage::Find("refactor-signature", job));
        self.finding.drain();
    }

    /// The new signature, on one line: `name($a, int $b = 2)`.
    fn signature_line(&self) -> String {
        let Some(context) = &self.context else { return String::new() };
        let params = render_params(&self.new_params(), "", context.syntax.as_ref());
        format!("{}({params})", context.target.name)
    }

    /// Its controls (the page's scrollbar, the places, the table's fields), the topmost
    /// first. The fields are the page's only ones with keys: they have the focus from
    /// `set_data` on.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut places = Places {
            list: &mut self.list,
            plan: self.shown.model().plan.get().as_ref(),
            clicked: &mut self.clicked,
            chosen: &mut self.chosen,
        };
        let mut fields = ParamFields {
            rows: &mut self.rows,
            focus: &mut self.focus,
            areas: &self.field_areas,
            edited: &mut self.typed,
        };
        let mut parts: [&mut dyn Control; 3] = [&mut self.page, &mut places, &mut fields];
        f(&mut self.controls, &mut parts)
    }
}

impl Viewer for SignatureView {
    fn text_editing(&self) -> Option<&dyn ui_components::TextEditing> {
        Some(self)
    }

    fn text_editing_mut(&mut self) -> Option<&mut dyn ui_components::TextEditing> {
        Some(self)
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        // The keys' part from the first data on: a press beside it leaves it the focus.
        if self.controls.focused().is_none() {
            self.controls = Controls::sticky();
            self.with_controls(|c, parts| c.focus(parts, Some(FIELDS)));
        }
        let Some(data) = data.downcast_ref::<SignatureData>() else { return };
        let old = &data.context.target.old;
        self.rows = old
            .iter()
            .enumerate()
            .map(|(from, param)| ParamRow::new(NewParam::Kept { from, param: param.clone() }))
            .collect();
        self.context = Some(data.context.clone());
        self.calls = None;
        self.shown.send(PlanMessage::Show(None));
        self.shown.drain();
        self.focus = (0, NAME);
        self.search();
    }

    fn poll(&mut self) -> bool {
        self.finding.drain();
        // Still searching: nothing new to draw (its "searching" stays as it is).
        if !self.seen.changed(self.finding.model().found.stamp()) {
            return false;
        }
        if let Some(found) = self.finding.model().found.get().clone() {
            self.set_calls(found);
        }
        true
    }

    fn command(&mut self, id: &str) -> bool {
        self.with_controls(|c, parts| c.command(parts, id)).is_some()
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Nothing under the keys.
        if !self.page.contains(p) {
            return None;
        }
        // The page's scrollbar, a place, a field.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            if let Some(choice) = self.chosen.take() {
                self.shown.send(PlanMessage::Choose(choice));
                self.shown.drain();
            }
            return self.clicked.take();
        }
        let hit = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)?;
        match hit {
            Hit::Up(row) => self.move_row(row, -1),
            Hit::Down(row) => self.move_row(row, 1),
            Hit::Remove(row) => self.remove_row(row),
            Hit::Add => self.add_row(),
            Hit::Apply => return self.apply(),
            Hit::Close => return Some(ViewerAction::Close),
        }
        None
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h);
        let changed = hover != self.hover;
        self.hover = hover;
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | changed
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        self.page.scroll(&mut self.list, dy)
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }
}

impl SignatureView {
    /// The header at `y`: the title, the function, `esc`.
    fn paint_header(&mut self, pen: Pen<'_, '_>, page: &Page<'_>, y: f32) {
        let Pen { layer, text, icons, ds } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let x0 = page.x0;
        let title_font = ds.ui_font(type_scale::DISPLAY_SM).with_weight(Font::SEMIBOLD);
        let title = text.shape_line(&t("refactor.signature_title"), &title_font);
        draw_text(layer, (&title, (x0, y + title_font.size), p.text));
        let name = self.context.as_ref().map_or(String::new(), |c| c.target.name.clone());
        let bx = x0 + title.width + px(space::MD);
        ds::Badge::new(&name).tone(Tone::Accent).paint(
            &mut Pen { layer, text, icons, ds },
            bx,
            y + px(HEAD_MID),
        );
        let hovered = self.hover == Some(Hit::Close);
        let cap = ds::keycap(
            &mut Pen { layer, text, icons, ds },
            ("esc", hovered),
            (x0 + page.width, y + px(HEAD_MID)),
        );
        self.hits.push((cap, Hit::Close));
    }

    /// The new signature at `y`, and the button that applies it.
    fn paint_signature(&mut self, pen: Pen<'_, '_>, page: &Page<'_>, y: f32) {
        let Pen { layer, text, icons, ds } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Page { x0, width, ref code, .. } = *page;
        let button_w = ds::primary_width(text, ds, &[&t("refactor.apply")]);
        let line = Rect::new((x0, y), (width - button_w - px(space::MD), px(ds::BUTTON_H)));
        layer.quad(
            Quad::filled(line, p.text.with_alpha(SIGNATURE_FILL))
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.border),
        );
        let signature =
            ds::ellipsize(text, (&self.signature_line(), code), line.size.width - px(space::XL));
        let shaped = text.shape_line(&signature, code);
        draw_text(
            layer,
            (
                &shaped,
                (x0 + px(space::MD), ds::optical_baseline(y, line.size.height, code)),
                p.text,
            ),
        );
        let button = Rect::new((line.max_x() + px(space::MD), y), (button_w, px(ds::BUTTON_H)));
        let hovered = self.hover == Some(Hit::Apply);
        ds::primary_button(
            &mut Pen { layer, text, icons, ds },
            (button, &t("refactor.apply")),
            (self.can_apply(), hovered),
        );
        self.hits.push((button, Hit::Apply));
    }

    /// The table from `y`: the columns' titles, then a row per parameter, then "+ Add
    /// parameter". Returns where it ends.
    fn paint_params(&mut self, pen: Pen<'_, '_>, page: &Page<'_>, mut y: f32) -> f32 {
        let Pen { layer, text, icons, ds } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Page { x0, ref small, .. } = *page;
        let buttons_w = px(BUTTONS_W);
        let gap = px(space::SM);
        let cols_w = page.width - buttons_w;
        let widths = [0.28, 0.24, 0.24, 0.24].map(|f: f32| (cols_w * f - gap).floor());
        let labels = [
            t("refactor.param_name"),
            t("refactor.param_type"),
            t("refactor.param_default"),
            t("refactor.param_value"),
        ];
        let mut table = Table {
            x0,
            cols_w,
            gap,
            widths,
            top: y,
            row_h: px(PARAM_ROW_H),
            field_h: px(PARAM_FIELD_H),
        };
        for (c, label) in labels.iter().enumerate() {
            let shaped = text.shape_line(label, small);
            draw_text(
                layer,
                (&shaped, (table.col_x(c) + px(HEADING_NUDGE), y + small.size), p.text_muted),
            );
        }
        y += px(HEADINGS_H);
        table.top = y;
        let names: Vec<String> = self.rows.iter().map(|r| r.new.param().name.clone()).collect();
        for i in 0..self.rows.len() {
            self.paint_param_row(Pen { layer, text, icons, ds }, (page, &table), (&names, i));
        }
        y += self.rows.len() as f32 * table.row_h + px(TABLE_END);
        // + Add parameter
        let add_label = t("refactor.param_add");
        let add = ButtonSpec::new(ButtonKind::Ghost)
            .icon("plus")
            .label(&add_label)
            .tone(Tone::Accent)
            .hovered(self.hover == Some(Hit::Add));
        let add_h = px(button_size::MEDIUM);
        let add_w = ds::button_width((text, ds), &add, add_h);
        let add_rect = Rect::new((x0, y), (add_w, add_h));
        ds::button(&mut Pen { layer, text, icons: page.icons, ds }, add_rect, add);
        self.hits.push((add_rect, Hit::Add));
        y + px(PARAM_ROW_H)
    }

    /// Parameter `i`'s row: its fields (an existing one's value a dash: the calls keep their
    /// argument), then ↑ ↓ ✕.
    fn paint_param_row(
        &mut self,
        pen: Pen<'_, '_>,
        (page, table): (&Page<'_>, &Table),
        (names, i): (&[String], usize),
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (small, field_h) = (&page.small, table.field_h);
        let style = |focused_border| TextInputStyle {
            font: page.code.clone(),
            background: p.input_background,
            border: p.input_border,
            border_focused: focused_border,
            text: p.text,
            placeholder: p.text_muted,
            selection: p.selection,
            caret: p.caret,
            radius: px(radius::SM),
            border_width: ds.line(),
            padding: px(space::SM),
            caret_width: px(CARET_W).max(1.0),
            lead: 0.0,
            trail: 0.0,
        };
        let row = &self.rows[i];
        let top = table.top + i as f32 * table.row_h;
        let fy = top + (table.row_h - field_h) / 2.0;
        let name = &names[i];
        let bad = !valid_name(name, NameStyle::CODE) || names[..i].contains(name);
        for (c, &w) in table.widths.iter().enumerate() {
            let field = Rect::new((table.col_x(c), fy), (w, field_h));
            if c == VALUE && !row.is_added() {
                // An existing parameter: the calls keep their argument.
                let dash = text.shape_line("—", small);
                draw_text(
                    layer,
                    (
                        &dash,
                        (field.min_x() + px(space::SM), ds::optical_baseline(fy, field_h, small)),
                        p.text_muted,
                    ),
                );
                continue;
            }
            let focused = self.focus == (i, c);
            let border = if c == NAME && bad { p.danger } else { p.accent };
            let placeholder =
                if c == VALUE { t("refactor.param_value_hint") } else { String::new() };
            row.fields[c].paint((layer, text), (field, focused), (&placeholder, &style(border)));
            self.field_areas.push((field, (i, c)));
        }
        self.paint_row_buttons(Pen { layer, text, icons, ds }, (page, table), (i, fy));
    }

    /// Parameter `i`'s ↑ ↓ ✕ (the moves it can't make dimmed), at `fy`.
    fn paint_row_buttons(
        &mut self,
        pen: Pen<'_, '_>,
        (page, table): (&Page<'_>, &Table),
        (i, fy): (usize, f32),
    ) {
        let Pen { layer, text, ds, .. } = pen;
        let px = |v: f32| ds.px(v);
        let bx0 = table.x0 + table.cols_w;
        for (k, (icon, hit)) in
            [("arrow-up", Hit::Up(i)), ("arrow-down", Hit::Down(i)), ("x", Hit::Remove(i))]
                .into_iter()
                .enumerate()
        {
            let r = Rect::new(
                (bx0 + k as f32 * px(ROW_BUTTON_STEP), fy),
                (px(button_size::LARGE), table.field_h),
            );
            let disabled = matches!(hit, Hit::Up(0))
                || matches!(hit, Hit::Down(d) if d + 1 == self.rows.len());
            let hovered = self.hover == Some(hit);
            let mut spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon(icon)
                .rest_tone(Tone::Neutral)
                .enabled(!disabled)
                .hovered(hovered);
            if matches!(hit, Hit::Remove(_)) {
                spec = spec.hover_content_tone(Tone::Danger);
            }
            ds::button(&mut Pen { layer, text, icons: page.icons, ds }, r, spec);
            if !disabled {
                self.hits.push((r, hit));
            }
        }
    }
}

/// The page's column, the fonts and the icons its parts share.
struct Page<'a> {
    x0: f32,
    width: f32,
    small: Font,
    code: Font,
    icons: &'a icons::Icons,
}

/// The parameters' table: its columns (left edge, the fields' width, their widths and the
/// gap between them), where its rows start, their height and their fields'.
struct Table {
    x0: f32,
    cols_w: f32,
    gap: f32,
    widths: [f32; 4],
    top: f32,
    row_h: f32,
    field_h: f32,
}

impl Table {
    /// Where column `c` starts.
    fn col_x(&self, c: usize) -> f32 {
        self.x0 + self.widths[..c].iter().map(|w| w + self.gap).sum::<f32>()
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/signature_view.rs"]
mod tests;
