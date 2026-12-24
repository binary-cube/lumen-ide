//! The app's dialogs (instead of native ones): "Save changes?", "Where do you
//! open the project?" etc. A card centered over the window: the icon in a subtle
//! square, the title, the message (with `**highlights**`), and at the bottom, on a separate
//! footer, the buttons — the destructive action on the left, cancel and the primary action
//! on the right, each with its key (↵ / esc). Enter picks the primary button, Esc cancels,
//! ← / → / Tab move focus (the focus ring appears only during keyboard navigation).
//!
//! A dialog about many things (the files deleted) lists them under its message: their
//! common folder once, then each on its row (its folders muted, its name in the text
//! color), in a box that scrolls (the wheel, ↑ / ↓) past [`LIST_ROWS`] of them — only the
//! rows in sight are shaped. The card always fits the window: the list gives up height first,
//! so the buttons stay in sight.
//!
//! A dialog may have a checkbox (unchecked when it opens) for a riskier variant of its
//! action: checked, the dialog turns to danger, a warning shows below it and the primary
//! button takes its own label (e.g. "Delete from disk").
//!
//! The dialog is non-blocking: the answer (the button id) is picked up by the app, which
//! continues the action that requested it.

use ui_components::control::{Control, Controls, Press, Thumb};
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

use icons::Icons;
use kernel::{Point, Rect, Rgba};
use render_api::{Layer, Quad, Scene};
use text_layout::{Font, FontMetrics, TextSystem};
use ui_kit::{centered_baseline, draw_icon, draw_text};

use crate::anim::Appear;
use crate::ds::{self, Ctx, Elevation, Tone, radius};

mod painting;

/// The most entries a dialog's list shows at once (more scroll).
pub const LIST_ROWS: usize = 8;

/// The kind of a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// The recommended action (filled, accent color); Enter.
    Primary,
    Secondary,
    /// An action that loses something (e.g. "Nu salva").
    Destructive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogButton {
    pub id: &'static str,
    pub label: String,
    pub kind: ButtonKind,
}

/// What a dialog's list section is drawn from: the dialog, its entries' common folder,
/// where the section starts and how its rows are laid out, the card's geometry, the look.
struct ListSection<'a> {
    spec: &'a DialogSpec,
    folder: &'a str,
    y: f32,
    list: &'a ListLayout,
    geo: &'a Geometry,
    style: &'a Style<'a>,
    icons: &'a Icons,
}

impl DialogButton {
    pub fn new(id: &'static str, label: impl Into<String>, kind: ButtonKind) -> Self {
        Self { id, label: label.into(), kind }
    }
}

/// A dialog's checkbox: its label and, while checked, the warning shown and the primary
/// button's label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogCheck {
    pub label: String,
    pub warning: String,
    pub checked_label: String,
}

/// A dialog's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogSpec {
    pub tone: Tone,
    /// The icon name (from the app's set), e.g. `file-pen`, `folder-open`.
    pub icon: &'static str,
    pub title: String,
    /// The message; `**text**` is highlighted (e.g. the file name).
    pub message: String,
    /// The buttons, left to right (the primary one usually last).
    pub buttons: Vec<DialogButton>,
    /// The button chosen by Esc (a click outside does nothing).
    pub cancel: &'static str,
    /// A text field (optional): the initial value and what is selected on open.
    pub input: Option<(String, std::ops::Range<usize>)>,
    /// A checkbox (optional), unchecked on open.
    pub check: Option<DialogCheck>,
    /// The entries the dialog is about (paths, `/`-separated), listed under the message:
    /// their common folder once, then each on its row, in a box that scrolls past
    /// [`LIST_ROWS`] of them. Empty: no list.
    pub list: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Dialog {
    spec: Option<DialogSpec>,
    focus: usize,
    hover: Option<usize>,
    rects: Vec<Rect>,
    card: Rect,
    viewport: Rect,
    scale: f32,
    appear: Appear,
    /// Focus was moved from the keyboard (the focus ring is shown).
    keyboard: bool,
    /// The dialog's text field, if any.
    pub input: Option<ui_kit::TextInput>,
    checked: bool,
    /// The checkbox and its label (a click there toggles it).
    check_rect: Option<Rect>,
    /// The list's scroll (physical pixels from its top) and how far it goes, as last painted.
    list_scroll: f32,
    list_max: f32,
    /// A row of the list's height, as last painted (↑ / ↓ scroll by it).
    list_row: f32,
    list_bar: ui_components::EdgeScrollbar,
    /// Its parts' state of use (see [`Dialog::with_controls`]).
    controls: Controls,
    /// Where the list's box ends, as last painted (tests).
    #[cfg(test)]
    list_bottom: f32,
}

impl Dialog {
    pub fn is_open(&self) -> bool {
        self.spec.is_some()
    }

    pub fn open(&mut self, spec: DialogSpec) {
        self.focus = spec.buttons.iter().position(|b| b.kind == ButtonKind::Primary).unwrap_or(0);
        self.input = spec.input.as_ref().map(|(value, select)| {
            let mut input = ui_kit::TextInput::new(value);
            input.select(select.clone());
            input
        });
        self.spec = Some(spec);
        self.checked = false;
        self.check_rect = None;
        self.hover = None;
        self.keyboard = false;
        self.list_scroll = 0.0;
        self.list_max = 0.0;
        self.list_bar = ui_components::EdgeScrollbar::default();
        self.controls = Controls::default();
        self.appear.start(kernel::anim::look::APPEAR.time);
    }

    pub fn close(&mut self) {
        self.spec = None;
        self.rects.clear();
        self.check_rect = None;
    }

    /// The checkbox is checked.
    pub fn checked(&self) -> bool {
        self.checked
    }

    /// Toggles the checkbox (Space); `false` if there's none.
    pub fn toggle_check(&mut self) -> bool {
        if self.spec.as_ref().is_none_or(|s| s.check.is_none()) {
            return false;
        }
        self.checked = !self.checked;
        true
    }

    /// A click on the checkbox or its label toggles it.
    pub fn check_at(&mut self, p: Point) -> bool {
        self.check_rect.is_some_and(|r| r.contains(p)) && self.toggle_check()
    }

    /// The spec as shown: checked, in danger, its primary button with the checked label.
    fn shown(&self) -> Option<DialogSpec> {
        let mut spec = self.spec.clone()?;
        if self.checked
            && let Some(check) = &spec.check
        {
            let label = check.checked_label.clone();
            spec.tone = Tone::Danger;
            if let Some(b) = spec.buttons.iter_mut().find(|b| b.kind == ButtonKind::Primary) {
                b.label = label;
            }
        }
        Some(spec)
    }

    pub fn set_viewport(&mut self, viewport: Rect, scale: f32) {
        self.viewport = viewport;
        self.scale = scale;
    }

    /// Appearing (only while open: closed, it's gone at once and moves for nobody).
    pub fn moving(&self) -> bool {
        self.is_open() && self.appear.animating()
    }

    /// The button under `p` (its id) or cancel (click outside the card).
    pub fn hit(&self, p: Point) -> Option<&'static str> {
        // Outside the card: nothing (a dialog closes only with a button or Esc).
        let spec = self.spec.as_ref()?;
        let i = self.rects.iter().position(|r| r.contains(p))?;
        spec.buttons.get(i).map(|b| b.id)
    }

    pub fn hover(&mut self, p: Point) -> bool {
        let hover = self.rects.iter().position(|r| r.contains(p));
        let changed = hover != self.hover;
        self.hover = hover;
        let parts = self.with_controls(|c, parts| c.hover(parts, Some(p)));
        changed || parts
    }

    /// The wheel (physical pixels, positive = down): the list scrolls. `true` if it moved.
    pub fn scroll(&mut self, dy: f32) -> bool {
        let before = self.list_scroll;
        self.list_scroll = (self.list_scroll + dy).clamp(0.0, self.list_max);
        self.list_scroll != before
    }

    /// The card, as last painted.
    pub fn card(&self) -> Rect {
        self.card
    }

    /// How far its list is scrolled (physical pixels from its top).
    pub fn list_offset(&self) -> f32 {
        self.list_scroll
    }

    /// Its parts that take the mouse (its list's thumb), with their state of use: pressed,
    /// held, hovered alike (`ui_components::control`).
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut list = Thumb { bar: &mut self.list_bar, offset: &mut self.list_scroll };
        let mut parts: [&mut dyn Control; 1] = [&mut list];
        let answer = f(&mut self.controls, &mut parts);
        self.list_scroll = self.list_scroll.clamp(0.0, self.list_max);
        answer
    }

    /// A press on one of its parts that holds the mouse (its list's thumb, or its track:
    /// the list jumps there): `true` if one took it (a drag follows).
    pub fn press(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.press(parts, p, 1))
            .is_some_and(|(_, press)| press == Press::Held)
    }

    /// One of its parts holds the mouse.
    pub fn held(&self) -> bool {
        self.controls.held()
    }

    /// The part holding the mouse follows it to `p`: `true` if what it shows moved.
    pub fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some_and(|(_, moved)| moved)
    }

    /// The mouse released: `true` if a part held it.
    pub fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some()
    }

    /// ↑ / ↓: the list scrolls `rows` rows (negative: up). `true` if it moved.
    pub fn scroll_rows(&mut self, rows: f32) -> bool {
        self.scroll(rows * self.list_row)
    }

    /// A button or the checkbox is under the mouse (the cursor becomes a hand).
    pub fn over_button(&self, p: Point) -> bool {
        self.rects.iter().any(|r| r.contains(p)) || self.check_rect.is_some_and(|r| r.contains(p))
    }

    /// Enter: the focused button.
    pub fn confirm(&self) -> Option<&'static str> {
        self.spec.as_ref()?.buttons.get(self.focus).map(|b| b.id)
    }

    /// Esc.
    pub fn cancel(&self) -> Option<&'static str> {
        self.spec.as_ref().map(|s| s.cancel)
    }

    /// Moves focus between buttons (← / → / Tab).
    pub fn move_focus(&mut self, delta: isize) -> bool {
        let Some(spec) = &self.spec else { return false };
        if spec.buttons.is_empty() {
            return false;
        }
        self.focus = ui_kit::step_index(self.focus, delta, spec.buttons.len());
        self.keyboard = true;
        true
    }

    /// A button (`spec.buttons[i]` at `r`): the focus ring (keyboard navigation only), then
    /// the shared button with its key (↵ / esc).
    fn paint_button(
        &self,
        (spec, i, r): (&DialogSpec, usize, Rect),
        (style, icons): (&Style<'_>, &Icons),
        (text, layer): (&mut TextSystem, &mut Layer),
    ) {
        let ctx = &style.ctx;
        let px = |v: f32| ctx.px(v);
        if self.keyboard && i == self.focus {
            let ring = px(FOCUS_RING);
            let gap = px(FOCUS_GAP);
            let outer = Rect::new(
                (r.min_x() - ring - gap, r.min_y() - ring - gap),
                (r.size.width + 2.0 * (ring + gap), r.size.height + 2.0 * (ring + gap)),
            );
            layer.quad(
                Quad::filled(outer, Rgba::TRANSPARENT)
                    .rounded(px(radius::MD) + ring + gap)
                    .bordered(ring, ctx.fade(ctx.palette.accent.with_alpha(BUTTON_RING))),
            );
        }
        let button =
            button_spec(&spec.buttons[i], spec.cancel, self.checked).hovered(self.hover == Some(i));
        ds::button(&mut Pen { layer, text, icons, ds: ctx }, r, button);
    }
}

/// A focused button's ring, and the room between it and the button (logical pixels).
const FOCUS_RING: f32 = 2.0;
const FOCUS_GAP: f32 = 2.0;

/// The height of the dialog's buttons (logical pixels).
const BUTTON_H: f32 = 32.0;
/// The room between two buttons (logical pixels).
const BUTTON_GAP: f32 = 8.0;
/// The card's width when its buttons need no more (logical pixels).
const CARD_W: f32 = 420.0;
/// The footer's height with its buttons on one row (logical pixels).
const FOOTER_H: f32 = 58.0;

/// A dialog button as the shared button: the main one filled (in the danger color once the
/// checkbox asks for it) with ↵, the cancel one with esc, a destructive one a link in the
/// danger color.
fn button_spec<'a>(b: &'a DialogButton, cancel: &str, checked: bool) -> ds::ButtonSpec<'a> {
    let spec = match b.kind {
        ButtonKind::Primary if checked => ds::ButtonSpec::new(ds::ButtonKind::Danger).key("↵"),
        ButtonKind::Primary => ds::ButtonSpec::new(ds::ButtonKind::Primary).key("↵"),
        ButtonKind::Secondary => ds::ButtonSpec::new(ds::ButtonKind::Secondary),
        ButtonKind::Destructive => ds::ButtonSpec::new(ds::ButtonKind::Ghost)
            .tone(Tone::Danger)
            .hover_tint(Tone::Danger)
            .strong(),
    };
    let spec = if b.kind != ButtonKind::Primary && b.id == cancel { spec.key("esc") } else { spec };
    spec.label(&b.label)
}

/// The drawing context and the dialog's fonts with their metrics, measured once per paint.
struct Style<'p> {
    ctx: Ctx<'p>,
    title: Font,
    title_m: FontMetrics,
    body: Font,
    strong: Font,
    body_m: FontMetrics,
}

impl<'p> Style<'p> {
    fn new(ctx: Ctx<'p>, text: &mut TextSystem) -> Self {
        let title = ctx.ui_font(type_scale::HEADING_MD).with_weight(Font::SEMIBOLD);
        let title_m = text.metrics(&title);
        let body = ctx.ui_font(type_scale::BODY);
        let strong = body.clone().with_weight(Font::SEMIBOLD);
        let body_m = text.metrics(&body);
        Self { ctx, title, title_m, body, strong, body_m }
    }
}

/// The card's geometry, shared by the pieces of [`Dialog::paint`].
struct Geometry {
    card: Rect,
    pad: f32,
    icon_box: f32,
    /// The text column's left edge (from the card's) and its width.
    text_x: f32,
    max_text: f32,
    line_h: f32,
    footer_h: f32,
    /// The buttons one under another: side by side they don't fit the window.
    stacked: bool,
}

/// The message, with highlights, wrapped word by word (a `\n` starts a new row; two, an
/// A row of a dialog's message: its words, each with whether it's bold.
type MessageRow = Vec<(String, bool)>;

/// empty one between): rows of (text, highlighted).
fn wrap_message(
    (message, (body, strong)): (&str, (&Font, &Font)),
    (max_text, text): (f32, &mut TextSystem),
) -> Vec<MessageRow> {
    let mut rows: Vec<MessageRow> = vec![Vec::new()];
    let mut x = 0.0;
    for (i, part) in message.split("**").enumerate() {
        let bold = i % 2 == 1;
        let font = if bold { strong } else { body };
        for (line, words) in part.split('\n').enumerate() {
            if line > 0 {
                rows.push(Vec::new());
                x = 0.0;
            }
            wrap_words((words, font, max_text, text), ((&mut rows, &mut x), bold));
        }
    }
    rows
}

/// The title's rows within `max_text`: by words, a word wider than a row (a long file name)
/// broken between its characters.
fn wrap_title(
    (title, font): (&str, &Font),
    (max_text, text): (f32, &mut TextSystem),
) -> Vec<String> {
    let mut rows = vec![String::new()];
    for word in title.split_inclusive(' ') {
        let row = rows.last().cloned().unwrap_or_default();
        let joined = format!("{row}{word}");
        if text.shape_line(joined.trim_end(), font).width <= max_text {
            if let Some(last) = rows.last_mut() {
                *last = joined;
            }
            continue;
        }
        if !row.is_empty() {
            rows.push(String::new());
        }
        // The word alone: on its own row, or broken where it no longer fits.
        let mut pieces = break_word((word, font), (max_text, text)).into_iter();
        if let (Some(first), Some(last)) = (pieces.next(), rows.last_mut()) {
            *last = first;
        }
        rows.extend(pieces);
    }
    let mut rows: Vec<String> = rows.into_iter().map(|r| r.trim_end().to_owned()).collect();
    rows.retain(|r| !r.is_empty());
    if rows.is_empty() {
        rows.push(String::new());
    }
    rows
}

/// `words` wrapped onto `rows` (the last one `x` wide so far); a word wider than a row (a
/// long path) broken where it no longer fits — after a `/` when there's one.
fn wrap_words(
    (words, font, max_text, text): (&str, &Font, f32, &mut TextSystem),
    ((rows, x), bold): ((&mut Vec<MessageRow>, &mut f32), bool),
) {
    for word in words.split_inclusive(' ') {
        let w = text.shape_line(word.trim_end(), font).width;
        if w > max_text {
            let pieces = break_word((word.trim_start(), font), (max_text, text));
            for piece in pieces {
                if *x > 0.0 {
                    rows.push(Vec::new());
                }
                *x = text.shape_line(&piece, font).width;
                if let Some(row) = rows.last_mut() {
                    row.push((piece, bold));
                }
            }
            continue;
        }
        if *x > 0.0 && *x + w > max_text {
            rows.push(Vec::new());
            *x = 0.0;
        }
        let word = if *x == 0.0 { word.trim_start() } else { word };
        *x += text.shape_line(word, font).width;
        if let Some(row) = rows.last_mut() {
            row.push((word.to_owned(), bold));
        }
    }
}

/// `word` in pieces each within `max_text` (a word wider than a row: a long path, a file
/// name): shaped once, cut where the next character no longer fits — after a `/` when the
/// row is at least half full by then (a path's folders stay whole), else there.
fn break_word(
    (word, font): (&str, &Font),
    (max_text, text): (f32, &mut TextSystem),
) -> Vec<String> {
    let shaped = text.shape_line(word, font);
    let mut pieces = Vec::new();
    let (mut from, mut left) = (0, 0.0);
    for glyph in &shaped.glyphs {
        if glyph.start <= from || glyph.x + glyph.advance - left <= max_text {
            continue;
        }
        let slash = word[from..glyph.start]
            .rfind('/')
            .map(|i| from + i + 1)
            .filter(|&cut| cut < glyph.start && shaped.x_at(cut) - left >= max_text / 2.0);
        let mut cut = slash.unwrap_or(glyph.start);
        // Alone, a piece may be a little wider than inside its word (the letters' places are
        // rounded to pixels): its last character goes on the next row then.
        while text.shape_line(&word[from..cut], font).width > max_text {
            match word[from..cut].char_indices().next_back() {
                Some((last, _)) if last > 0 => cut = from + last,
                _ => break,
            }
        }
        pieces.push(word[from..cut].to_owned());
        (from, left) = (cut, shaped.x_at(cut));
    }
    if from < word.len() {
        pieces.push(word[from..].to_owned());
    }
    pieces
}

/// The list's heights: a row's, the space above it (and its folder's row), the box's.
struct ListLayout {
    rows: usize,
    row_h: f32,
    /// The box's padding at its top and bottom.
    inset: f32,
    /// The gap above the folder's row.
    gap: f32,
    /// Above the entries: the folder's row and its gap (none without a folder).
    above: f32,
    box_h: f32,
}

impl ListLayout {
    /// `entries` listed (at most [`LIST_ROWS`] in sight), with their folder's row or not.
    fn new((entries, folder): (usize, bool), (line_h, ctx): (f32, &Ctx<'_>)) -> Self {
        let (row_h, inset) = (ctx.px(LIST_ROW_H), ctx.px(ds::space::XS));
        let rows = entries.min(LIST_ROWS);
        let gap = ctx.px(ds::space::SM);
        let above = if entries == 0 || !folder { 0.0 } else { gap + line_h };
        let box_h = if rows == 0 { 0.0 } else { rows as f32 * row_h + 2.0 * inset };
        Self { rows, row_h, inset, gap, above, box_h }
    }

    /// Fitted to `room` for its box: rows given up while it doesn't fit, down to two.
    fn within(mut self, room: f32) -> Self {
        while self.rows > 2 && self.box_h > room {
            self.rows -= 1;
            self.box_h = self.rows as f32 * self.row_h + 2.0 * self.inset;
        }
        self
    }

    /// Its section's height, above the footer (nothing without entries).
    fn height(&self) -> f32 {
        if self.rows == 0 { 0.0 } else { self.above + self.box_h }
    }
}

/// The folder all `entries` are in (`src/Http/`, ending in `/`): shown once above them,
/// each row then only what's below it. Empty when they share none, or for one entry (shown
/// whole).
fn common_folder(entries: &[String]) -> &str {
    let [first, rest @ ..] = entries else { return "" };
    if rest.is_empty() {
        return "";
    }
    let folder_end = |upto: usize| first[..upto].rfind('/').map_or(0, |i| i + 1);
    let mut end = folder_end(first.len());
    for entry in rest {
        while end > 0
            && !(entry.len() > end && entry.as_bytes().starts_with(&first.as_bytes()[..end]))
        {
            end = folder_end(end - 1);
        }
    }
    &first[..end]
}

/// The icon in a rounded square, in the dialog's tone.
fn paint_icon(
    (spec, geo): (&DialogSpec, &Geometry),
    (icons, (layer, ctx)): (&Icons, (&mut Layer, &Ctx<'_>)),
) {
    let px = |v: f32| ctx.px(v);
    let (card, pad, icon_box) = (geo.card, geo.pad, geo.icon_box);
    let tone = spec.tone.color(ctx.palette);
    let ic = Rect::new((card.min_x() + pad, card.min_y() + pad), (icon_box, icon_box));
    layer.quad(Quad::filled(ic, ctx.fade(tone.with_alpha(ICON_FILL))).rounded(px(radius::MD)));
    if let Some(id) = icons.id(spec.icon) {
        let size = px(ICON);
        let r = Rect::new(
            (ic.min_x() + (icon_box - size) / 2.0, ic.min_y() + (icon_box - size) / 2.0),
            (size, size),
        );
        draw_icon((layer, icons), (id, r, ctx.fade(tone)));
    }
}

/// The title and the wrapped message (highlights in the text color); returns the y below
/// them.
fn paint_message(
    ((title, title_h), rows, geo): ((&[String], f32), &[MessageRow], &Geometry),
    (style, text, layer): (&Style<'_>, &mut TextSystem, &mut Layer),
) -> f32 {
    let ctx = &style.ctx;
    let palette = ctx.palette;
    let card = geo.card;
    let tm = style.title_m;
    let mut y = card.min_y() + geo.pad + tm.ascent;
    for (i, row) in title.iter().enumerate() {
        if i > 0 {
            y += title_h;
        }
        let shaped = text.shape_line(row, &style.title);
        draw_text(layer, (&shaped, (card.min_x() + geo.text_x, y.round()), ctx.fade(palette.text)));
    }
    y += tm.descent + ctx.px(MESSAGE_GAP);
    for row in rows {
        let mut x = card.min_x() + geo.text_x;
        for (word, bold) in row {
            let font = if *bold { &style.strong } else { &style.body };
            let shaped = text.shape_line(word, font);
            let color = if *bold { palette.text } else { palette.text_muted };
            draw_text(
                layer,
                (&shaped, (x.round(), (y + style.body_m.ascent).round()), ctx.fade(color)),
            );
            x += shaped.width;
        }
        y += geo.line_h;
    }
    y
}

/// Where the text field (e.g. for the new name) goes, below the message (`y`).
fn field_rect(y: f32, geo: &Geometry, ctx: &Ctx<'_>) -> Rect {
    let px = |v: f32| ctx.px(v);
    Rect::new(
        (geo.card.min_x() + geo.text_x, (y + px(FIELD_TOP)).round()),
        (geo.max_text, px(INPUT_H)),
    )
}

/// The field's border: the accent, a little faded (it always has the keys).
const FIELD_BORDER: f32 = 0.7;
/// A dialog's parts (logical pixels): a list's row, its icon, below the message, its field
/// (below the text, its height, its text's inset, its caret); the default button's ring (of
/// the accent), the icon's ground (of its tone), the footer's (of the text's color).
const LIST_ROW_H: f32 = 24.0;
const ICON: f32 = 19.0;
const MESSAGE_GAP: f32 = 6.0;
const FIELD_TOP: f32 = 10.0;
const INPUT_H: f32 = 36.0;
const FIELD_PADDING: f32 = 10.0;
const CARET_W: f32 = 1.5;
const BUTTON_RING: f32 = 0.55;
const ICON_FILL: f32 = 0.12;
const FOOTER_FILL: f32 = 0.025;

/// The text field (the shared input on the editor's background, its border in the accent),
/// on its own layer clipped to the `field` box.
fn paint_input(
    (input, field): (&mut ui_kit::TextInput, Rect),
    (style, text, scene): (&Style<'_>, &mut TextSystem, &mut Scene),
) {
    let ctx = &style.ctx;
    let px = |v: f32| ctx.px(v);
    let palette = ctx.palette;
    let border = ctx.fade(palette.accent.with_alpha(FIELD_BORDER));
    let style = ui_kit::TextInputStyle {
        font: style.body.clone(),
        background: ctx.fade(palette.editor_background),
        border,
        border_focused: border,
        text: ctx.fade(palette.text),
        placeholder: ctx.fade(palette.text_muted),
        selection: ctx.fade(palette.selection),
        caret: ctx.fade(palette.caret),
        radius: px(radius::SM + 1.0),
        border_width: ctx.line(),
        padding: px(FIELD_PADDING),
        caret_width: px(CARET_W).max(1.0),
        lead: 0.0,
        trail: 0.0,
    };
    let input_layer = scene.push_layer(Some(field));
    input.paint((input_layer, text), (field, true), ("", &style));
}

/// The footer: a subtle background and the separator; returns the layer the buttons
/// are drawn on.
fn paint_footer<'s>(geo: &Geometry, scene: &'s mut Scene, ctx: &Ctx<'_>) -> &'s mut Layer {
    let card = geo.card;
    let foot =
        Rect::new((card.min_x(), card.max_y() - geo.footer_h), (card.size.width, geo.footer_h));
    // The footer background follows the card's rounded corners: a rectangle the size of
    // the card, with the same radius, clipped to the footer area.
    let footer_layer = scene.push_layer(Some(foot));
    let inset = ctx.line();
    let shape = Rect::new(
        (card.min_x() + inset, card.min_y()),
        (card.size.width - 2.0 * inset, card.size.height - inset),
    );
    footer_layer.quad(
        Quad::filled(shape, ctx.fade(ctx.palette.text.with_alpha(FOOTER_FILL)))
            .rounded(ctx.px(radius::LG + 2.0) - inset),
    );
    let layer = scene.push_layer(Some(card));
    ds::Divider::across((foot.min_x(), foot.max_x()), foot.min_y()).paint((layer, ctx));
    layer
}

/// A button's label, key and width.
fn measure(
    (b, cancel): (&DialogButton, &str),
    (style, text): (&Style<'_>, &mut TextSystem),
) -> f32 {
    let ctx = &style.ctx;
    ds::button_width((text, ctx), &button_spec(b, cancel, false), ctx.px(BUTTON_H))
}

/// The buttons side by side: their widths and the room between them.
fn buttons_width(spec: &DialogSpec, (style, text): (&Style<'_>, &mut TextSystem)) -> f32 {
    let widths: f32 = spec.buttons.iter().map(|b| measure((b, spec.cancel), (style, text))).sum();
    widths + spec.buttons.len().saturating_sub(1) as f32 * style.ctx.px(BUTTON_GAP)
}

/// The footer's height: one row, or `count` buttons one under another.
fn footer_height(count: usize, stacked: bool, ctx: &Ctx<'_>) -> f32 {
    let one_row = ctx.px(FOOTER_H);
    if !stacked || count < 2 {
        return one_row;
    }
    let margin = one_row - ctx.px(BUTTON_H);
    count as f32 * ctx.px(BUTTON_H) + (count - 1) as f32 * ctx.px(BUTTON_GAP) + margin
}

/// The buttons' places in the footer, in the spec's order: destructive ones on the left,
/// the rest on the right (in the given order); stacked, each the footer's width, the main
/// one on top and the destructive ones last.
fn layout_buttons(
    (spec, geo): (&DialogSpec, &Geometry),
    (style, text): (&Style<'_>, &mut TextSystem),
) -> Vec<Rect> {
    let px = |v: f32| style.ctx.px(v);
    let (card, footer_h) = (geo.card, geo.footer_h);
    let button_h = px(BUTTON_H);
    if geo.stacked {
        let mut rects = vec![Rect::default(); spec.buttons.len()];
        let width = (card.size.width - 2.0 * geo.pad).max(0.0);
        let mut y = (card.max_y() - footer_h + (px(FOOTER_H) - button_h) / 2.0).round();
        let destructive = |i: &usize| spec.buttons[*i].kind == ButtonKind::Destructive;
        let kept = (0..spec.buttons.len()).rev().filter(|i| !destructive(i));
        for i in kept.chain((0..spec.buttons.len()).filter(destructive)) {
            rects[i] = Rect::new((card.min_x() + geo.pad, y), (width.round(), button_h));
            y += button_h + px(BUTTON_GAP);
        }
        return rects;
    }
    let top = (card.max_y() - footer_h + (footer_h - button_h) / 2.0).round();
    let mut rects = vec![Rect::default(); spec.buttons.len()];
    let mut left = card.min_x() + geo.pad;
    let mut right = card.max_x() - geo.pad;
    let order: Vec<usize> = (0..spec.buttons.len()).collect();
    for &i in order.iter().filter(|&&i| spec.buttons[i].kind == ButtonKind::Destructive) {
        let w = measure((&spec.buttons[i], spec.cancel), (style, text));
        rects[i] = Rect::new((left, top), (w.round(), button_h));
        left += w + px(BUTTON_GAP);
    }
    for &i in order.iter().rev().filter(|&&i| spec.buttons[i].kind != ButtonKind::Destructive) {
        let w = measure((&spec.buttons[i], spec.cancel), (style, text));
        rects[i] = Rect::new(((right - w).round(), top), (w.round(), button_h));
        right -= w + px(BUTTON_GAP);
    }
    rects
}

#[cfg(test)]
#[path = "../tests/unit/dialog.rs"]
mod tests;
