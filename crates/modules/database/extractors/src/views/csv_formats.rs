//! "Configure CSV Formats…": the separated formats edited in a modal of the module's own
//! (`view-csv-formats`: closed only by ×, Esc or its buttons) — the formats listed on the
//! left (added, removed, restored to the defaults), the chosen one's name, separator (`,`
//! `;` `|` tab or any other), quote (`"`, `'` or none), header, the text `NULL` is written
//! as and the line ending on the right, with a preview of what it writes. OK saves them in
//! the settings ([`crate::settings::CSV_FORMATS`]) and hands them to the catalog; every grid's
//! "CSV ▾" popover and menus list them at once. [`FormatsEditor`] is the modal's model (pure).

mod painting;
mod process_wide;
mod typing;
use process_wide::GIVEN_FORMATS;
mod modal;
use kernel::sync::Locked;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use command_model::CommandId;
use extractors::{Cell, Column, CsvFormat, Delimited, Input, Kind, LineEnd, Options, extract};
use i18n::t;
use kernel::{Point, Rect};
use ui_components::control::{Control, Controls, Press};
use ui_components::ds::{self, ChoiceSpec, Ctx};
use ui_components::{
    KeyReach, Viewer, ViewerAction, ViewerCursor, ViewerKey, ViewerKind, ViewerPaint,
    ViewerProvider,
};
use ui_kit::{TextInput, TextInputStyle, draw_text};
use workbench_model::{CommandHandler, WorkbenchHost};

/// The modal's virtual extension (its view's kind).
pub const EXTENSION: &str = "view-csv-formats";

/// Run when the formats are given (internal).
pub const GIVEN: CommandId = CommandId("extractors.csv_formats_given");

/// The separators offered as pills (any other is typed).
pub const SEPARATORS: [&str; 4] = [",", ";", "|", "\t"];

/// The formats being edited, and the one shown (see the module's doc).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatsEditor {
    pub formats: Vec<CsvFormat>,
    pub selected: usize,
}

impl FormatsEditor {
    pub fn new(formats: Vec<CsvFormat>) -> Self {
        let formats = if formats.is_empty() { CsvFormat::defaults() } else { formats };
        Self { formats, selected: 0 }
    }

    pub fn current(&self) -> &CsvFormat {
        &self.formats[self.selected.min(self.formats.len() - 1)]
    }

    fn current_mut(&mut self) -> &mut CsvFormat {
        let at = self.selected.min(self.formats.len() - 1);
        &mut self.formats[at]
    }

    pub fn select(&mut self, at: usize) {
        if at < self.formats.len() {
            self.selected = at;
        }
    }

    /// A new format like the one shown (a new identity, a name of its own), shown.
    pub fn add(&mut self) {
        let mut format = self.current().clone();
        format.id = format!("csv-{:032x}", kernel::id::new_uuid());
        let base = t("extract.new_format");
        let mut n = 1;
        format.name = loop {
            let name = if n == 1 { base.clone() } else { format!("{base} {n}") };
            if !self.formats.iter().any(|f| f.name == name) {
                break name;
            }
            n += 1;
        };
        self.formats.push(format);
        self.selected = self.formats.len() - 1;
    }

    /// The format shown removed (never the last one).
    pub fn remove(&mut self) -> bool {
        if self.formats.len() <= 1 {
            return false;
        }
        self.formats.remove(self.selected.min(self.formats.len() - 1));
        self.selected = self.selected.min(self.formats.len() - 1);
        true
    }

    /// Back to the defaults.
    pub fn reset(&mut self) {
        self.formats = CsvFormat::defaults();
        self.selected = 0;
    }

    pub fn set_name(&mut self, name: &str) {
        self.current_mut().name = name.to_owned();
    }

    pub fn set_separator(&mut self, separator: &str) {
        self.current_mut().separator = separator.to_owned();
    }

    pub fn set_quote(&mut self, quote: Option<char>) {
        self.current_mut().quote = quote;
    }

    pub fn set_header(&mut self, header: bool) {
        self.current_mut().header = header;
    }

    pub fn set_null(&mut self, text: &str) {
        self.current_mut().null_text = text.to_owned();
    }

    pub fn set_line_end(&mut self, end: LineEnd) {
        self.current_mut().line_end = end;
    }

    /// Why the formats can't be saved (the first one that can't be used, and why), if not.
    pub fn problem(&self) -> Option<String> {
        for format in &self.formats {
            let name = if format.name.trim().is_empty() { "…" } else { format.name.as_str() };
            if format.name.trim().is_empty() {
                return Some(t("extract.format_no_name"));
            }
            if format.separator.is_empty() || format.separator.contains(['\n', '\r']) {
                return Some(i18n::tr!("extract.format_no_separator", name = name));
            }
            if !format.is_valid() {
                return Some(i18n::tr!("extract.format_quote_in_separator", name = name));
            }
            if self.formats.iter().filter(|f| f.name.trim() == format.name.trim()).count() > 1 {
                return Some(i18n::tr!("extract.format_same_name", name = name));
            }
        }
        None
    }

    /// What the format shown writes for a few sample rows.
    pub fn preview(&self) -> String {
        let columns = vec![
            Column::new("id", Kind::Integer),
            Column::new("name", Kind::Text),
            Column::new("note", Kind::Text),
        ];
        let rows = vec![
            vec![Cell::Int(1), Cell::Text("Ana"), Cell::Text("a, \"b\"")],
            vec![Cell::Int(2), Cell::Text("Ion"), Cell::Null],
        ];
        let format = self.current().clone();
        if !format.is_valid() && !format.name.trim().is_empty() {
            return String::new();
        }
        extract((&Delimited(format), Options::default()), Input::new("t", columns), &rows)
            .replace('\t', "→")
            .replace("\r\n", "␍\n")
    }
}

/// What the modal is opened with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatsRequest {
    /// A question's id: the formats are taken only for the question they were given to.
    pub id: u64,
    pub formats: Vec<CsvFormat>,
}

// process-wide: ids unique within the process.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// The modal opened on the formats offered now.
pub fn ask(host: &mut dyn WorkbenchHost) -> bool {
    let request = FormatsRequest {
        id: NEXT.fetch_add(1, Ordering::Relaxed),
        formats: extractors::catalog().csv_formats(),
    };
    host.open_modal(&t("extract.configure_title"), EXTENSION, &request)
}

/// [`GIVEN`]'s handler: the formats saved and offered.
#[derive(Debug, Default)]
pub struct GivenCommand;

impl CommandHandler for GivenCommand {
    fn run(&self, host: &mut dyn WorkbenchHost) -> bool {
        let Some(formats) = GIVEN_FORMATS.locked().take() else {
            return false;
        };
        give(host, formats)
    }
}

/// `formats` offered from now on, saved in the settings.
pub fn give(host: &mut dyn WorkbenchHost, formats: Vec<CsvFormat>) -> bool {
    if let Some(settings) = host.user_settings() {
        crate::settings::save_formats(settings, &formats);
    }
    let defaults = formats == CsvFormat::defaults();
    extractors::catalog().set_csv_formats((!defaults).then_some(formats));
    true
}

/// The modal's provider (its virtual extension).
#[derive(Debug, Default)]
pub struct FormatsProvider;

impl ViewerProvider for FormatsProvider {
    fn id(&self) -> &'static str {
        EXTENSION
    }

    fn kind(&self, path: &Path) -> Option<ViewerKind> {
        (path.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
            .then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(FormatsView::default()))
    }
}

/// The text field having the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Separator,
    Null,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Format(usize),
    Add,
    Remove,
    Separator(usize),
    Quote(u8),
    Header,
    LineEnd(bool),
    Reset,
    Ok,
    Cancel,
}

/// The modal's view.
#[derive(Debug, Default)]
pub struct FormatsView {
    editor: Option<FormatsEditor>,
    name: TextInput,
    separator: TextInput,
    null: TextInput,
    /// Where each field was drawn last, in [`FIELDS`]' order.
    fields: [Rect; 3],
    hits: Vec<(Rect, Hit)>,
    hover: Option<Hit>,
    action: Option<ViewerAction>,
    done: bool,
    /// Its parts' state of use (see [`Self::with_controls`]): the field with the focus has
    /// the keys.
    controls: Controls,
}

/// The fields in their places among the modal's parts.
const FIELDS: [Field; 3] = [Field::Name, Field::Separator, Field::Null];

/// The modal's content (logical pixels).
const HEIGHT: f32 = 470.0;
/// The chosen format's row: its fill's alpha of the accent.
const FORMAT_CHOSEN: f32 = 0.14;

impl FormatsView {
    pub fn editor(&self) -> Option<&FormatsEditor> {
        self.editor.as_ref()
    }

    /// The fields show the format chosen.
    fn load_fields(&mut self) {
        let Some(editor) = &self.editor else { return };
        let format = editor.current();
        self.name = TextInput::new(&format.name);
        let custom = if SEPARATORS.contains(&format.separator.as_str()) {
            String::new()
        } else {
            format.separator.clone()
        };
        self.separator = TextInput::new(&custom);
        self.null = TextInput::new(&format.null_text);
    }

    /// What a field holds, written into the format shown.
    fn store_field(&mut self, field: Field) {
        let Some(editor) = &mut self.editor else { return };
        match field {
            Field::Name => editor.set_name(self.name.text()),
            Field::Separator => {
                if !self.separator.text().is_empty() {
                    editor.set_separator(self.separator.text());
                }
            }
            Field::Null => editor.set_null(self.null.text()),
        }
    }

    /// The formats given (when they can be): the window closes, they're saved.
    pub fn give(&mut self) -> bool {
        if let Some(field) = self.field() {
            self.store_field(field);
        }
        let Some(editor) = &self.editor else { return false };
        if editor.problem().is_some() {
            return false;
        }
        *GIVEN_FORMATS.locked() = Some(editor.formats.clone());
        self.done = true;
        self.action = Some(ViewerAction::RunCommand(GIVEN.0.to_owned()));
        true
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// The field having the keys.
    fn field(&self) -> Option<Field> {
        FIELDS.get(self.controls.focused()?).copied()
    }

    /// Field `to` given the keys (`None`: none has them).
    fn focus_field(&mut self, to: Option<Field>) {
        let at = to.and_then(|f| FIELDS.iter().position(|x| *x == f));
        self.with_controls(|c, parts| c.focus(parts, at));
    }

    /// Its parts (the name's, the separator's and `NULL`'s fields), with their state of use;
    /// what a field changed is written into the format shown.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut edited = [false; 3];
        let [name_edited, separator_edited, null_edited] = &mut edited;
        let [name_area, separator_area, null_area] = self.fields;
        let mut name = FormatField {
            input: &mut self.name,
            area: name_area,
            tabs: false,
            edited: name_edited,
        };
        let mut separator = FormatField {
            input: &mut self.separator,
            area: separator_area,
            tabs: true,
            edited: separator_edited,
        };
        let mut null = FormatField {
            input: &mut self.null,
            area: null_area,
            tabs: false,
            edited: null_edited,
        };
        let mut parts: [&mut dyn Control; 3] = [&mut name, &mut separator, &mut null];
        let answer = f(&mut self.controls, &mut parts);
        for (field, edited) in FIELDS.into_iter().zip(edited) {
            if edited {
                self.store_field(field);
            }
        }
        answer
    }

    /// A press on `hit` (a field that had the keys lets go of them).
    fn press(&mut self, hit: Hit) {
        if let Some(field) = self.field() {
            self.store_field(field);
            self.focus_field(None);
        }
        let Some(editor) = &mut self.editor else { return };
        match hit {
            Hit::Format(at) => {
                editor.select(at);
                self.load_fields();
            }
            Hit::Add => {
                editor.add();
                self.load_fields();
                self.focus_field(Some(Field::Name));
                self.name.select_all();
            }
            Hit::Remove => {
                editor.remove();
                self.load_fields();
            }
            Hit::Separator(at) => {
                editor.set_separator(SEPARATORS[at]);
                self.separator.set_text("");
            }
            Hit::Quote(0) => editor.set_quote(Some('"')),
            Hit::Quote(1) => editor.set_quote(Some('\'')),
            Hit::Quote(_) => editor.set_quote(None),
            Hit::Header => {
                let on = editor.current().header;
                editor.set_header(!on);
            }
            Hit::LineEnd(crlf) => {
                editor.set_line_end(if crlf { LineEnd::CrLf } else { LineEnd::Lf })
            }
            Hit::Reset => {
                editor.reset();
                self.load_fields();
            }
            Hit::Ok => {
                self.give();
            }
            Hit::Cancel => self.action = Some(ViewerAction::Close),
        }
    }
}

impl Viewer for FormatsView {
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
        if let Some(request) = data.downcast_ref::<FormatsRequest>() {
            self.editor = Some(FormatsEditor::new(request.formats.clone()));
            self.load_fields();
        }
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx)
    }

    /// A field (its caret put, a drag selecting: it has the keys), else the modal's own;
    /// the field that had the keys before writes what it held.
    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        let before = self.field();
        let pressed = self.with_controls(|c, parts| c.press(parts, p, 1)).is_some();
        if let Some(field) = before.filter(|f| Some(*f) != self.field()) {
            self.store_field(field);
        }
        if !pressed && let Some(hit) = self.hit(p) {
            self.press(hit);
        }
        self.action.take()
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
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

    fn command(&mut self, id: &str) -> bool {
        match id {
            "go" => self.give(),
            // The edit commands every field runs, on the field with the keys.
            id if ui_kit::is_edit_command(id) => {
                self.with_controls(|c, parts| c.command(parts, id)).is_some()
            }
            "add" => {
                self.press(Hit::Add);
                true
            }
            id if id.starts_with("select:") => {
                let at = id["select:".len()..].parse().unwrap_or(0);
                self.press(Hit::Format(at));
                true
            }
            _ => false,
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

/// A format's text field as a form's control: a press puts the caret, a drag selects; with
/// the focus it takes the text (no control characters, but a tab where `tabs`), its editing
/// keys and Select All. Tab is its own (unused: the fields aren't stepped through).
struct FormatField<'a> {
    input: &'a mut TextInput,
    area: Rect,
    /// A tab can be typed in it (a separator).
    tabs: bool,
    /// Set when its text changed.
    edited: &'a mut bool,
}

impl Control for FormatField<'_> {
    fn area(&self) -> Option<Rect> {
        Some(self.area)
    }

    fn press(&mut self, p: Point, _clicks: u32) -> Press {
        self.input.click(p.x);
        Press::Held
    }

    fn drag(&mut self, p: Point) -> bool {
        self.input.extend_to(p.x);
        true
    }

    fn cursor(&self, _p: Point) -> Option<ViewerCursor> {
        Some(ViewerCursor::Text)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn keeps_tab(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let KeyReach { word, extend } = reach;
        match key {
            ViewerKey::Left => self.input.move_left(word, extend),
            ViewerKey::Right => self.input.move_right(word, extend),
            ViewerKey::Home => self.input.home(extend),
            ViewerKey::End => self.input.end(extend),
            ViewerKey::Backspace => self.input.backspace(word),
            ViewerKey::Delete => self.input.delete(),
            _ => return false,
        }
        *self.edited = true;
        true
    }

    fn text(&mut self, typed: &str) -> bool {
        let tabs = self.tabs;
        let typed: String =
            typed.chars().filter(|c| !c.is_control() || (*c == '\t' && tabs)).collect();
        self.input.insert(&typed);
        *self.edited = true;
        true
    }

    /// The edit commands every field runs (`TextInput::edit_command`).
    fn command(&mut self, id: &str) -> bool {
        let Some(done) = self.input.edit_command(id) else { return false };
        *self.edited |= done.changed;
        done.used
    }
}

mod capabilities;
#[cfg(test)]
#[path = "../../tests/unit/views/csv_formats.rs"]
mod tests;
