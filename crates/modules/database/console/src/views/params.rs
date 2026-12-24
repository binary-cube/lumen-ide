//! A run's parameters (`?`, `?1`, `$1`, `:name`, `@name`, `$name`), asked before anything is
//! sent: a modal of the module's own (`view-console-params`, `host.open_modal`: closed only
//! by its buttons, × or Esc — never by a click outside) listing each parameter with its value,
//! its kind (text, a number, `NULL`, or an expression written as typed) and "remember"; the
//! statements above them, the places of the parameter being edited lit. ↵ runs, Esc gives up.
//!
//! The values are written into the statement by the source's dialect
//! ([`database::console::bind_statements`]: a text quoted safely, a number as it is, an
//! expression raw), so what runs is exactly what the Output shows, on every engine; the map
//! kept with each statement takes an engine's error back to the user's own text. What's
//! remembered stays with the console's runner while the project is open — never on disk,
//! never in the history (the console keeps only the parameters' names).
//!
//! The command that asks leaves what to do with the values here ([`ask`]); the modal's main
//! button closes it and runs [`GIVEN`], whose handler does it with the host. Closed any other
//! way, nothing is done. The bar's `(p)` opens the same modal to edit the values kept
//! ([`Purpose::Edit`]: saved, nothing runs).

mod modal;
mod painting;
mod typing;
use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use database::SourceColor;
use database::Value;
use database::sql::{ParamName, ParamValue};

use i18n::t;
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::code_tokens::{self, CodeLine};
use ui_components::control::{Control, Controls, Press, Thumb};
use ui_components::ds::{self, Ctx, radius};
use ui_components::{
    EdgeScrollbar, KeyReach, Tip, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind,
    ViewerPaint, ViewerProvider,
};
use ui_kit::{TextInput, TextInputStyle, draw_icon, draw_text};
use workbench_model::WorkbenchHost;

use crate::views::field::KeyField;
use crate::views::source_line::{CODE_ROW, FOOTER_H};

use crate::views::field::{CARET_W, DISABLED_FILL, FIELD_PADDING};

/// The modal's virtual extension (its view's kind).
pub const EXTENSION: &str = "view-console-params";

/// How a value is written into the statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueKind {
    /// A string literal, quoted by the dialect.
    Text,
    /// A number, as typed (checked to be one).
    Number,
    /// `NULL` (no value typed).
    Null,
    /// Written as typed: an expression (`now()`, `ARRAY[1, 2]`).
    Raw,
}

impl ValueKind {
    pub const ALL: [ValueKind; 4] = [Self::Text, Self::Number, Self::Null, Self::Raw];

    pub fn label(self) -> String {
        t(match self {
            Self::Text => "console.param_text",
            Self::Number => "console.param_number",
            Self::Null => "console.param_null",
            Self::Raw => "console.param_raw",
        })
    }
}

/// A parameter's value kept for its console (while the project is open, in memory only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remembered {
    pub name: ParamName,
    pub kind: ValueKind,
    pub text: String,
}

/// Why a value can't be written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A number that isn't one.
    NotANumber,
    /// An expression left empty.
    EmptyExpression,
}

/// A parameter as the modal edits it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamEntry {
    pub name: ParamName,
    /// As written in the statement (`:status`, `$1`, `?`).
    pub label: String,
    pub uses: usize,
    pub kind: ValueKind,
    pub text: String,
    /// Its kind was chosen (else it follows the value: a number typed is a number).
    pub kind_chosen: bool,
    /// Kept for the console's next runs.
    pub remember: bool,
}

impl ParamEntry {
    /// A parameter asked for, with what its console kept (else empty text, remembered).
    pub fn new(asked: &database::console::AskedParam, kept: Option<&Remembered>) -> Self {
        Self {
            name: asked.name.clone(),
            label: asked.label.clone(),
            uses: asked.uses,
            kind: kept.map_or(ValueKind::Text, |k| k.kind),
            text: kept.map(|k| k.text.clone()).unwrap_or_default(),
            kind_chosen: kept.is_some(),
            remember: true,
        }
    }

    /// The kind the value is written as: the one chosen, else a number when it reads as one.
    pub fn effective_kind(&self) -> ValueKind {
        if self.kind_chosen || self.kind != ValueKind::Text {
            return self.kind;
        }
        if number(&self.text).is_some() { ValueKind::Number } else { ValueKind::Text }
    }

    /// Why its value can't be written in, if it can't.
    pub fn problem(&self) -> Option<Problem> {
        match self.effective_kind() {
            ValueKind::Number if number(&self.text).is_none() => Some(Problem::NotANumber),
            ValueKind::Raw if self.text.trim().is_empty() => Some(Problem::EmptyExpression),
            _ => None,
        }
    }

    /// The value written in (`None`: it has a problem).
    pub fn value(&self) -> Option<ParamValue> {
        if self.problem().is_some() {
            return None;
        }
        Some(match self.effective_kind() {
            ValueKind::Text => ParamValue::Literal(Value::Text(self.text.clone())),
            ValueKind::Number => match number(&self.text)? {
                Number::Int(i) => ParamValue::Literal(Value::Int(i)),
                Number::Float(f) => ParamValue::Literal(Value::Float(f)),
            },
            ValueKind::Null => ParamValue::Literal(Value::Null),
            ValueKind::Raw => ParamValue::Raw(self.text.trim().to_owned()),
        })
    }
}

/// The values of `entries`, by name (`None`: one has a problem).
pub fn values(entries: &[ParamEntry]) -> Option<HashMap<ParamName, ParamValue>> {
    entries.iter().map(|e| Some((e.name.clone(), e.value()?))).collect()
}

enum Number {
    Int(i64),
    Float(f64),
}

/// `text` as a number (an integer, else a decimal: `12`, `-3`, `2.5`, `1e3`).
fn number(text: &str) -> Option<Number> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(i) = t.parse::<i64>() {
        return Some(Number::Int(i));
    }
    t.parse::<f64>().ok().filter(|f| f.is_finite()).map(Number::Float)
}

/// What the parameters are asked for (the main button's word).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Run,
    Explain,
    /// The bar's `(p)`: the values kept edited, nothing run.
    Edit,
}

/// What the modal shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamsRequest {
    /// Set by [`ask`]: what its values do.
    pub then: kernel::Slot<OnValues>,
    pub purpose: Purpose,
    pub console: String,
    pub source: String,
    pub color: Option<SourceColor>,
    pub production: bool,
    /// The statements, as written.
    pub statements: Vec<String>,
    /// Where each parameter is written: the statement (its index), the bytes in it.
    pub places: Vec<(usize, Range<usize>, ParamName)>,
    pub entries: Vec<ParamEntry>,
}

impl ParamsRequest {
    pub fn new(purpose: Purpose, console: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            then: kernel::Slot::default(),
            purpose,
            console: console.into(),
            source: source.into(),
            color: None,
            production: false,
            statements: Vec::new(),
            places: Vec::new(),
            entries: Vec::new(),
        }
    }

    /// The main button's label.
    pub fn go_label(&self) -> String {
        t(match self.purpose {
            Purpose::Run => "console.params_run",
            Purpose::Explain => "console.params_explain",
            Purpose::Edit => "console.params_save",
        })
    }
}

/// What to do with the values given, with the host.
pub type OnValues = Box<dyn FnOnce(&mut dyn WorkbenchHost, Vec<ParamEntry>) + Send>;

/// Asks `request`'s values in the modal, `then` done with them. `false`: the host has no
/// modals (nothing is done).
pub fn ask(host: &mut dyn WorkbenchHost, mut request: ParamsRequest, then: OnValues) -> bool {
    request.then = kernel::Slot::holding(then);
    host.open_modal(&t("console.params_title"), EXTENSION, &request)
}

/// The modal's provider (its virtual extension).
#[derive(Debug, Default)]
pub struct ParamsProvider;

impl ViewerProvider for ParamsProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ParamsView::default()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Kind(usize, ValueKind),
    Remember(usize),
    Go,
    Cancel,
}

/// The modal's view.
#[derive(Default)]
pub struct ParamsView {
    request: Option<ParamsRequest>,
    inputs: Vec<TextInput>,
    /// Where each value's field was drawn last (empty: not drawn, scrolled out of view).
    fields: Vec<Rect>,
    /// Given: the window closes (and the values are used).
    done: bool,
    /// The main button was pressed with a problem left: it's shown.
    tried: bool,
    scroll: f32,
    max_scroll: f32,
    rows_area: Rect,
    bar: EdgeScrollbar,
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    /// Its parts' state of use (see [`Self::with_controls`]).
    controls: Controls,
    /// The row whose value has the keys (while the values have the focus).
    row: usize,
    /// Set when a field's text changed (the fields say it; nothing here follows it).
    edited: bool,
}

impl std::fmt::Debug for ParamsView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParamsView").field("request", &self.request).finish_non_exhaustive()
    }
}

/// The rows shown at most before the list scrolls.
pub const ROWS: usize = 6;
/// A parameter's row (logical pixels).
const ROW_H: f32 = 46.0;
/// The source's row, the header of the list (logical pixels).
const SOURCE_H: f32 = 42.0;
const HEAD_H: f32 = 26.0;
/// The focused parameter's row: its fill's alpha of the accent.
const FOCUS_FILL: f32 = 0.06;
/// The statements' box: its lines.
pub const CODE_LINES: std::ops::RangeInclusive<usize> = 1..=8;

impl ParamsView {
    /// The entries as edited (their texts from the fields).
    pub fn entries(&self) -> Vec<ParamEntry> {
        let Some(request) = &self.request else { return Vec::new() };
        request
            .entries
            .iter()
            .zip(&self.inputs)
            .map(|(e, input)| ParamEntry { text: input.text().to_owned(), ..e.clone() })
            .collect()
    }

    /// The value's row having the keys.
    pub fn focus(&self) -> Option<usize> {
        (self.controls.focused() == Some(VALUES)).then_some(self.row)
    }

    /// Row `i`'s value given the keys.
    fn focus_row(&mut self, i: usize) {
        self.row = i;
        self.with_controls(|c, parts| c.focus(parts, Some(VALUES)));
    }

    /// Tab (⇧Tab `back`): the next row's value given the keys, around the ends; the first
    /// (the last going back) when none has them.
    fn step_focus(&mut self, back: bool) {
        let n = self.inputs.len();
        if n == 0 {
            return;
        }
        let next = match (self.focus(), back) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(at), false) => (at + 1) % n,
            (Some(at), true) => (at + n - 1) % n,
        };
        self.focus_row(next);
    }

    /// Entry `i`'s value typed (as if by the keyboard: the field's text replaced).
    pub fn set_text(&mut self, i: usize, text: &str) {
        if let Some(input) = self.inputs.get_mut(i) {
            input.set_text(text);
        }
    }

    /// Entry `i`'s kind chosen.
    pub fn set_kind(&mut self, i: usize, kind: ValueKind) {
        if let Some(e) = self.request.as_mut().and_then(|r| r.entries.get_mut(i)) {
            e.kind = kind;
            e.kind_chosen = true;
        }
        if kind != ValueKind::Null {
            self.focus_row(i);
        }
    }

    pub fn toggle_remember(&mut self, i: usize) {
        if let Some(e) = self.request.as_mut().and_then(|r| r.entries.get_mut(i)) {
            e.remember = !e.remember;
        }
    }

    /// The first entry whose value can't be written in, and why.
    pub fn problem(&self) -> Option<(usize, Problem)> {
        self.entries().iter().enumerate().find_map(|(i, e)| e.problem().map(|p| (i, p)))
    }

    /// The values given (when they can all be written in): the window closes, they're used.
    pub fn give(&mut self) -> bool {
        if let Some((i, _)) = self.problem() {
            self.tried = true;
            self.focus_row(i);
            return false;
        }
        let Some(then) = self.request.as_ref().map(|r| r.then.clone()) else { return false };
        let entries = self.entries();
        self.done = true;
        self.action = Some(ViewerAction::WithHost(ui_components::WithHost::once(move |host| {
            if let Some(then) = then.take() {
                then(host, entries);
            }
        })));
        true
    }

    /// Closed without values (Cancel, Esc).
    pub fn cancel(&mut self) {
        // What the answer would have done goes now, not with the last copy of the question.
        if let Some(r) = &self.request {
            drop(r.then.take());
        }
        self.action = Some(ViewerAction::Close);
    }

    /// Its parts (the rows' scrollbar, then the values: one part, each row's field in it),
    /// with their state of use; a fixed list, nothing made for it at each event. The focus
    /// moves among the rows with Tab and ↑ ↓ (a `NULL` row's too: it takes no text) and
    /// stays where it was on a press beside them.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let entries = self.request.as_ref().map_or(&[][..], |r| &r.entries[..]);
        let mut values = Values {
            inputs: &mut self.inputs,
            fields: &self.fields,
            entries,
            row: &mut self.row,
            edited: &mut self.edited,
        };
        let mut rows = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut parts: [&mut dyn Control; 2] = [&mut rows, &mut values];
        f(&mut self.controls, &mut parts)
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The focused row takes a value (it isn't `NULL`).
    fn focused_value(&self) -> bool {
        let Some(i) = self.focus() else { return false };
        self.request
            .as_ref()
            .and_then(|r| r.entries.get(i))
            .is_some_and(|e| e.kind != ValueKind::Null)
    }

    fn press(&mut self, hit: Hit) {
        match hit {
            Hit::Kind(i, kind) => self.set_kind(i, kind),
            Hit::Remember(i) => self.toggle_remember(i),
            Hit::Go => {
                self.give();
            }
            Hit::Cancel => self.cancel(),
        }
    }

    fn style(ds: &Ctx<'_>, enabled: bool, wrong: bool) -> TextInputStyle {
        let p = ds.palette;
        TextInputStyle {
            font: ds.code_font(-0.5),
            background: if enabled { p.input_background } else { p.text.with_alpha(DISABLED_FILL) },
            border: if wrong { p.danger } else { p.input_border },
            border_focused: if wrong { p.danger } else { p.accent },
            text: if enabled { p.text } else { p.text_muted },
            placeholder: p.text_muted,
            selection: p.selection,
            caret: p.caret,
            radius: ds.px(radius::MD),
            border_width: ds.line(),
            padding: ds.px(FIELD_PADDING),
            caret_width: ds.px(CARET_W).max(1.0),
            lead: 0.0,
            trail: 0.0,
        }
    }
}

/// The statements' lines as the box shows them (an empty line between two statements),
/// each with its statement and where its text starts in it.
fn code_lines(request: &ParamsRequest) -> Vec<(&str, Option<(usize, usize)>)> {
    let mut out = Vec::new();
    for (i, s) in request.statements.iter().enumerate() {
        if i > 0 {
            out.push(("", None));
        }
        let mut at = 0;
        for line in s.split('\n') {
            out.push((line.trim_end_matches('\r'), Some((i, at))));
            at += line.len() + 1;
        }
    }
    out
}

/// The statements' box height (logical pixels): its lines within [`CODE_LINES`].
pub fn code_box_height(request: &ParamsRequest) -> f32 {
    let lines = code_lines(request).len().clamp(*CODE_LINES.start(), *CODE_LINES.end());
    lines as f32 * CODE_ROW + 20.0
}

/// The modal's content height (logical pixels), as [`ParamsView`]'s paint lays it out.
pub fn content_height(request: &ParamsRequest) -> f32 {
    let rows = request.entries.len().clamp(1, ROWS) as f32 * ROW_H;
    // The problem's line under the list, when there is one (room kept for it).
    SOURCE_H + code_box_height(request) + 14.0 + HEAD_H + rows + 30.0 + FOOTER_H
}

impl Viewer for ParamsView {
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
        if let Some(request) = data.downcast_ref::<ParamsRequest>() {
            self.inputs = request.entries.iter().map(|e| TextInput::new(&e.text)).collect();
            self.fields = vec![Rect::default(); request.entries.len()];
            // The first value to type: the first left empty, else the first.
            let first = request
                .entries
                .iter()
                .position(|e| e.text.is_empty() && e.kind != ValueKind::Null)
                .or((!request.entries.is_empty()).then_some(0));
            if let Some(input) = first.and_then(|i| self.inputs.get_mut(i)) {
                input.select_all();
            }
            self.request = Some(request.clone());
            if let Some(i) = first {
                self.focus_row(i);
            }
        }
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx)
    }

    /// The scrollbar's thumb or a value's field (its caret put, a drag selecting), else a
    /// button; beside them the focus stays where it was.
    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        let pressed = self.with_controls(|c, parts| {
            let kept = c.focused();
            let pressed = c.press(parts, p, 1);
            if pressed.is_none() {
                c.focus(parts, kept);
            }
            pressed
        });
        if pressed.is_some() {
            return None;
        }
        if let Some(hit) = self.hit(p) {
            self.press(hit);
        }
        self.action.take()
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some()
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        changed | self.with_controls(|c, parts| c.hover(parts, Some(p)))
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.max_scroll);
        before != self.scroll
    }

    fn command(&mut self, id: &str) -> bool {
        if let Some(rest) = id.strip_prefix("kind:") {
            // `kind:<row>:<text|number|null|raw>` (the tests', the snapshots').
            let Some((row, kind)) = rest.split_once(':') else { return false };
            let Ok(row) = row.parse::<usize>() else { return false };
            let kind = match kind {
                "text" => ValueKind::Text,
                "number" => ValueKind::Number,
                "null" => ValueKind::Null,
                "raw" => ValueKind::Raw,
                _ => return false,
            };
            self.set_kind(row, kind);
            return true;
        }
        if let Some(rest) = id.strip_prefix("value:") {
            let Some((row, value)) = rest.split_once(':') else { return false };
            let Ok(row) = row.parse::<usize>() else { return false };
            self.set_text(row, value);
            self.focus_row(row);
            return true;
        }
        if let Some(row) = id.strip_prefix("remember:").and_then(|r| r.parse::<usize>().ok()) {
            self.toggle_remember(row);
            return true;
        }
        match id {
            "go" => {
                self.give();
                true
            }
            // The focused value's edit commands (⌘A, ⌘Z, ⇧⌘Z, ⌘X).
            id => self.with_controls(|c, parts| c.command(parts, id)).is_some(),
        }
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

    fn modal_mut(&mut self) -> Option<&mut dyn ui_components::ModalView> {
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

/// The values' place among the modal's parts (after the rows' scrollbar).
const VALUES: usize = 1;

/// The parameters' values as one form's control: each row's field (a press there gives
/// its row the keys), the keys, the text and the edit commands to the row having them; a
/// `NULL` row takes the focus and no text.
struct Values<'a> {
    inputs: &'a mut [TextInput],
    /// Where each row's field was drawn last (empty: scrolled out of view).
    fields: &'a [Rect],
    entries: &'a [ParamEntry],
    /// The row having the keys.
    row: &'a mut usize,
    edited: &'a mut bool,
}

impl Values<'_> {
    /// The row whose field is at `p`.
    fn at(&self, p: Point) -> Option<usize> {
        self.fields.iter().position(|r| r.contains(p))
    }

    fn null(&self, i: usize) -> bool {
        self.entries.get(i).is_some_and(|e| e.kind == ValueKind::Null)
    }

    /// Row `i`'s field (`None`: a `NULL` row, or no such row).
    fn field(&mut self, i: usize) -> Option<KeyField<'_>> {
        if self.null(i) {
            return None;
        }
        Some(KeyField {
            input: self.inputs.get_mut(i)?,
            area: self.fields.get(i).copied().unwrap_or_default(),
            selects: true,
            edited: self.edited,
        })
    }
}

impl Control for Values<'_> {
    fn hit(&self, p: Point) -> bool {
        self.at(p).is_some()
    }

    fn press(&mut self, p: Point, clicks: u32) -> Press {
        let Some(i) = self.at(p) else { return Press::Ignored };
        *self.row = i;
        self.field(i).map_or(Press::Took, |mut f| f.press(p, clicks))
    }

    fn drag(&mut self, p: Point) -> bool {
        let row = *self.row;
        self.field(row).is_some_and(|mut f| f.drag(p))
    }

    fn cursor(&self, _p: Point) -> Option<ViewerCursor> {
        Some(ViewerCursor::Text)
    }

    fn focusable(&self) -> bool {
        !self.inputs.is_empty()
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let row = *self.row;
        self.field(row).is_some_and(|mut f| f.key(key, reach))
    }

    fn text(&mut self, typed: &str) -> bool {
        let row = *self.row;
        self.field(row).is_some_and(|mut f| f.text(typed))
    }

    fn command(&mut self, id: &str) -> bool {
        let row = *self.row;
        self.field(row).is_some_and(|mut f| f.command(id))
    }
}

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/params.rs"]
mod tests;
