//! The "Search in Project" panel (⌘⇧F): a search field and the results (file, line,
//! code snippet), over the app. The index does the search; the panel only displays (its
//! view, `search_view`, does the rest).

use i18n::{t, tr};
use icons::{IconId, Icons};
use kernel::{Point, Rect, Rgba};
use render_api::{Layer, Scene};
use text_layout::{Font, FontMetrics, TextSystem};
use text_search::Hit;
use ui_components::control::Control;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;
use ui_components::picker::Picker;
use ui_components::search_field::SearchField;
use ui_components::{ViewerCursor, ViewerKey};
use ui_kit::{KeyHint, TextInput, centered_baseline, draw_icon, draw_text};
use workspace::FileMatch;

use ui_components::ds::{self, Ctx, Elevation, radius, space};
use ui_components::{Painter, Palette};

use crate::semantic::SearchMode;

mod field_paint;
mod fields;
/// A file's icon and its color, by its name.
type FileIconOf<'a> = &'a dyn Fn(&str) -> (IconId, Rgba);

mod list;
mod results;

/// The search's options: case (`Cc`), whole words (`W`), a regular expression (`.*`). Any
/// of them on: every occurrence is found (`exact`), not the index's best.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub case: bool,
    pub word: bool,
    pub regex: bool,
}

impl SearchOptions {
    pub fn exact(&self) -> bool {
        self.case || self.word || self.regex
    }
}

/// One of [`SearchOptions`], as its button in the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchOption {
    Case,
    Word,
    Regex,
}

impl SearchOption {
    /// The buttons, left to right, with their labels.
    const ALL: [(Self, &'static str); 3] =
        [(Self::Case, "Cc"), (Self::Word, "W"), (Self::Regex, ".*")];

    /// Its tooltip's key.
    pub fn tooltip_key(self) -> &'static str {
        match self {
            Self::Case => "search.option_case",
            Self::Word => "search.option_word",
            Self::Regex => "search.option_regex",
        }
    }
}

pub use indexing_domain::exact::ExactState;

/// The panel (logical pixels): its width at most, the room it leaves on both sides together,
/// the field's row, the footer, a row opened under the field (replace, the scope), how far
/// it comes down from while it appears.
const PANEL_W: f32 = 720.0;
const PANEL_MARGINS: f32 = 48.0;
const FIELD_ROW_H: f32 = 60.0;
const FOOTER_H: f32 = 42.0;
const OPTION_ROW_H: f32 = 50.0;
const APPEAR_DROP: f32 = 10.0;

/// What the user can do in the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectSearchAction {
    Open(usize),
    /// A file whose name matches: opened.
    OpenNamed(usize),
    /// A matching folder: shown in the project tree.
    OpenFolder(usize),
    /// A recent search: it is put into the field.
    Recent(usize),
    /// A recent search's ×: it's forgotten; the header's "Clear all": every one.
    ForgetRecent(usize),
    ClearRecent,
    /// Downloads the model for semantic search.
    EnableSemantic,
    /// The folder's button: its row shown (or hidden, when no folder is set).
    ToggleScope,
    /// A click in the search's field or the folder's: the keyboard goes there.
    FocusQuery,
    FocusScope,
    FocusMask,
    /// A folder suggested for the one typed: it's taken.
    Suggestion(usize),
    /// One of the search's options turned on or off.
    Toggle(SearchOption),
    /// The replacement's button: its row shown or hidden; a click in its field; every
    /// occurrence found replaced.
    ToggleReplace,
    FocusReplace,
    ReplaceAll,
    Close,
}

#[derive(Debug, Default)]
pub struct ProjectSearch {
    open: bool,
    /// What's searched: the app's search field (its × empties it).
    pub input: SearchField,
    /// The folder searched in, relative to the project (empty: all of it).
    pub scope: TextInput,
    /// The files searched, as a mask (`*.php, !*.min.js`; empty: all of them), beside the
    /// folder; the keyboard in it; where its field was drawn.
    pub mask: TextInput,
    in_mask: bool,
    mask_field: Rect,
    /// The folder's row shows (its button pressed, or a folder given).
    scope_open: bool,
    /// The keyboard is in the folder's field (else in the search's).
    in_scope: bool,
    /// The folders the one typed goes on to, and their list: the shared one, a popover
    /// under the folder's field (over the results, the header as tall as ever); the last
    /// place of the mouse, for the wheel over it.
    suggestions: Vec<String>,
    suggestion_list: Picker,
    pointer: Point,
    /// Where the folder's button and the two fields were drawn.
    scope_button: Rect,
    scope_hover: bool,
    hover_replace: bool,
    hover_replace_all: bool,
    query_field: Rect,
    scope_field: Rect,
    /// What replaces what's found, whether its row shows, the keyboard in it; its button in
    /// the field, its field and its Replace All (whether there's something to replace).
    pub replace: TextInput,
    replace_open: bool,
    in_replace: bool,
    replace_button: Rect,
    replace_field: Rect,
    replace_all: Rect,
    can_replace: bool,
    /// The search's options, their buttons in the field (and the one under the mouse).
    pub options: SearchOptions,
    option_buttons: Vec<(Rect, SearchOption)>,
    option_hover: Option<SearchOption>,
    /// What's typed isn't a pattern (a regular expression's mistake): why.
    error: Option<String>,
    /// An exact search's state (`None`: the index's search).
    exact: Option<ExactState>,
    results: Vec<Hit>,
    /// The files whose name matches (first: what's searched is often a file), then the
    /// folders whose name does — each in its own section, above what the files hold.
    named: Vec<FileMatch>,
    folders: Vec<FileMatch>,
    /// In the list: the files by name, the folders, then what the files hold (or the
    /// recent searches).
    /// The named files are a file name's pattern's list: they scroll (none fixed).
    listing: bool,
    /// The row chosen (its place among the actions, see [`Self::action`]), and whether the
    /// keys just moved it (scrolled into view at the next paint).
    selected: usize,
    revealing: bool,
    /// The lists' generation: bumped whenever one changes (the list's lines made again).
    listed: u64,
    /// The list's lines, the shared list drawing them (chosen, scrolled, its scrollbar) and
    /// where it was drawn.
    lines: results::Lines,
    list: results::ResultList,
    list_area: Rect,
    viewport: Rect,
    scale: f32,
    panel: Rect,
    enable: Rect,
    /// The `esc` key in the field (clickable: closes).
    esc: Rect,
    esc_hover: bool,
    hover: Option<usize>,
    /// Recent searches (those after which a result was opened), newest first.
    recent: Vec<String>,
    /// The recent search whose × is under the mouse; "Clear all" in their header and the
    /// mouse on it.
    forget_hover: Option<usize>,
    clear_all: Rect,
    clear_hover: bool,
    /// The panel's appearance (fade and a slight slide), as in settings.
    appear: Option<ui_components::anim::Tween>,
}

const VISIBLE: usize = 7;
/// The scrolled rows shown when files or folders by name take the top of the list.
const VISIBLE_UNDER_FOLDERS: usize = 4;
/// The files a file name's pattern lists shown at once (one line each: as many as fit in
/// the results' height, under their header).
const LISTED_VISIBLE: usize = 9;
const RECENT: usize = 6;
/// The folders suggested for the one typed, at most: every one a project's folder has
/// (their list scrolls), bounded so a folder of thousands doesn't fill it.
pub const SUGGESTIONS: usize = 300;

/// A result's representative line for `query`: the first line containing a word
/// from the query (otherwise the first non-empty one). Returns (0-based line in the file,
/// its text).
pub fn focus_line<'a>(hit: &'a Hit, query: &str) -> (u32, &'a str) {
    let words: Vec<String> =
        query.split_whitespace().filter(|w| w.len() > 1).map(str::to_lowercase).collect();
    let lines = || hit.preview.lines().enumerate();
    let found = lines()
        .find(|(_, l)| {
            let l = l.to_lowercase();
            words.iter().any(|w| l.contains(w.as_str()))
        })
        .or_else(|| lines().find(|(_, l)| !l.trim().is_empty()));
    match found {
        Some((i, l)) => (hit.start_line + i as u32, l.trim()),
        None => (hit.start_line, ""),
    }
}

impl ProjectSearch {
    pub fn open(&mut self) {
        if !self.open {
            let mut appear =
                ui_components::anim::Tween::new(0.0, ui_components::anim::look::APPEAR.time);
            appear.retarget(1.0);
            self.appear = Some(appear);
        }
        self.open = true;
        self.input.input.select_all();
        self.chose_first();
    }

    /// The lists changed: their lines made again, the first row chosen, from the top.
    fn relisted(&mut self) {
        self.listed += 1;
        self.chose_first();
    }

    /// The first row chosen, the list from its top.
    fn chose_first(&mut self) {
        self.selected = 0;
        self.list.0.scroll_to(0.0);
    }

    pub fn set_results(&mut self, results: Vec<Hit>) {
        // Only a list coming from nothing (results refined as one types never flicker).
        if self.results.is_empty() && !results.is_empty() {
            self.list.0.appear_rows(kernel::time::now());
        }
        self.results = results;
        self.relisted();
    }

    /// The files and the folders whose name matches (a few, over the text's results).
    pub fn set_named(&mut self, files: Vec<FileMatch>, folders: Vec<FileMatch>) {
        self.named = files;
        self.folders = folders;
        self.listing = false;
        self.relisted();
    }

    /// The files a file name's pattern found (`*.png`: maybe hundreds): the rows that
    /// scroll, the window as tall as ever.
    pub fn set_listed(&mut self, files: Vec<FileMatch>) {
        self.named = files;
        self.folders.clear();
        self.results.clear();
        self.listing = true;
        self.relisted();
    }

    pub fn folder(&self, index: usize) -> Option<&FileMatch> {
        self.folders.get(index)
    }

    pub fn named(&self, index: usize) -> Option<&FileMatch> {
        self.named.get(index)
    }

    /// The rows by name, above the scrolled ones (always shown).
    fn fixed(&self) -> usize {
        if self.listing { self.folders.len() } else { self.named.len() + self.folders.len() }
    }

    pub fn result(&self, index: usize) -> Option<&Hit> {
        self.results.get(index)
    }

    /// The first of the scrolled rows shown (a test's view of the scrolling).
    #[cfg(test)]
    pub(crate) fn first_row(&self) -> usize {
        (self.list.0.offset() / self.scrolled_row()).round() as usize
    }

    /// A scrolled row's height (physical pixels): a file's with what it holds, two lines;
    /// a recent search's or a listed file's, one.
    fn scrolled_row(&self) -> f32 {
        let row = if self.showing_recent() || self.listing || self.results.is_empty() {
            results::ROW
        } else {
            results::TWO_LINES
        };
        (row * self.scale.max(1.0)).round()
    }

    pub fn recent(&self, index: usize) -> Option<&str> {
        self.recent.get(index).map(String::as_str)
    }

    /// The recent searches (newest first).
    pub(crate) fn recent_searches(&self) -> &[String] {
        &self.recent
    }

    pub(crate) fn set_recent_searches(&mut self, recent: Vec<String>) {
        self.recent = recent;
        self.selected = self.selected.min(self.recent.len().saturating_sub(1));
        self.listed += 1;
    }

    /// Keeps the current search among the recent ones (after a result was opened).
    pub fn remember(&mut self) {
        let query = self.input.text().trim().to_owned();
        if query.is_empty() {
            return;
        }
        self.recent.retain(|q| *q != query);
        self.recent.insert(0, query);
        self.recent.truncate(RECENT);
        self.listed += 1;
    }

    /// Recent search `index` forgotten (the selection kept in the list).
    pub fn forget_recent(&mut self, index: usize) {
        if index >= self.recent.len() {
            return;
        }
        self.recent.remove(index);
        self.selected = self.selected.min(self.recent.len().saturating_sub(1));
        self.listed += 1;
        self.forget_hover = None;
    }

    /// Every recent search forgotten.
    pub fn clear_recent(&mut self) {
        self.recent.clear();
        self.relisted();
        self.forget_hover = None;
        self.clear_hover = false;
    }

    /// The panel appearing (its list's rows ask for their own frames while they appear).
    pub fn moving(&self) -> bool {
        self.open && self.appear.is_some_and(|a| a.animating())
    }

    pub fn showing_recent(&self) -> bool {
        self.input.text().trim().is_empty()
    }

    fn count(&self) -> usize {
        if self.showing_recent() {
            self.recent.len()
        } else if self.listing {
            self.named.len()
        } else {
            self.fixed() + self.results.len()
        }
    }

    /// How many file rows fit (fewer when folders are listed above them).
    fn file_rows(&self) -> usize {
        if self.fixed() == 0 { VISIBLE } else { VISIBLE_UNDER_FOLDERS }
    }

    /// The rows that scroll: the recent searches or the files (the folders stay put).
    fn scrolled(&self) -> (usize, usize) {
        if self.showing_recent() {
            (self.recent.len(), VISIBLE)
        } else if self.listing {
            (self.named.len(), LISTED_VISIBLE)
        } else {
            (self.results.len(), self.file_rows())
        }
    }

    /// What Enter / a click on list index `index` does.
    pub fn action(&self, index: usize) -> Option<ProjectSearchAction> {
        if self.showing_recent() {
            return (index < self.recent.len()).then_some(ProjectSearchAction::Recent(index));
        }
        if self.listing {
            return (index < self.named.len()).then_some(ProjectSearchAction::OpenNamed(index));
        }
        let (named, fixed) = (self.named.len(), self.fixed());
        if index < named {
            Some(ProjectSearchAction::OpenNamed(index))
        } else if index < fixed {
            Some(ProjectSearchAction::OpenFolder(index - named))
        } else {
            (index - fixed < self.results.len()).then_some(ProjectSearchAction::Open(index - fixed))
        }
    }

    /// The whole name of one cut short under `p` (its tooltip): its path.
    pub fn tip_at(&self, p: Point) -> Option<(Rect, String)> {
        let (n, at) = self.list.0.cut_at(p)?;
        let index = self.lines.index_at(n)?;
        let path = match self.action(index)? {
            ProjectSearchAction::Open(i) => self.results.get(i)?.path.clone(),
            ProjectSearchAction::OpenNamed(i) => self.named.get(i)?.path.clone(),
            ProjectSearchAction::OpenFolder(i) => self.folders.get(i)?.path.clone(),
            _ => return None,
        };
        Some((at, path))
    }

    /// The row (its place among the actions) under `p`, as drawn last.
    fn row_at(&self, p: Point) -> Option<usize> {
        if !self.list_area.contains(p) || self.list.0.on_bar(p) {
            return None;
        }
        let (_, n) = self.list.0.drawn().iter().find(|(r, _)| r.contains(p))?;
        self.lines.index_at(*n)
    }

    /// The recent search whose × is under `p`.
    fn forget_at(&self, p: Point) -> Option<usize> {
        if !self.showing_recent() {
            return None;
        }
        let (n, k, _) = self.list.0.decoration_at(p)?;
        let i = self.lines.index_at(n).filter(|_| k == results::FORGET)?;
        (self.selected == i || self.hover == Some(i)).then_some(i)
    }

    /// The action of the selected row.
    pub fn selected_action(&self) -> Option<ProjectSearchAction> {
        self.action(self.selected)
    }

    pub fn move_selection(&mut self, delta: isize) {
        let count = self.count();
        if count == 0 {
            return;
        }
        self.selected = ui_kit::step_index(self.selected, delta, count);
        // Into view at the next paint (the rows by name above it are always shown).
        self.revealing = true;
    }

    pub fn set_viewport(&mut self, viewport: Rect, scale: f32) {
        self.viewport = viewport;
        self.scale = scale;
    }

    pub fn hit(&self, p: Point) -> Option<ProjectSearchAction> {
        // Outside the panel: nothing (it closes only with esc).
        if !self.open || !self.panel.contains(p) {
            return None;
        }
        if self.esc.contains(p) {
            return Some(ProjectSearchAction::Close);
        }
        if self.scope_button.contains(p) {
            return Some(ProjectSearchAction::ToggleScope);
        }
        if let Some((_, option)) = self.option_at(p) {
            return Some(ProjectSearchAction::Toggle(option));
        }
        if self.replace_button.contains(p) {
            return Some(ProjectSearchAction::ToggleReplace);
        }
        if self.replace_open && self.replace_all.contains(p) && self.can_replace {
            return Some(ProjectSearchAction::ReplaceAll);
        }
        if self.replace_open && self.replace_field.contains(p) {
            return Some(ProjectSearchAction::FocusReplace);
        }
        if self.scope_open && self.mask_field.contains(p) {
            return Some(ProjectSearchAction::FocusMask);
        }
        if self.scope_open && self.scope_field.contains(p) {
            return Some(ProjectSearchAction::FocusScope);
        }
        if self.query_field.contains(p) {
            return Some(ProjectSearchAction::FocusQuery);
        }
        if self.enable.contains(p) {
            return Some(ProjectSearchAction::EnableSemantic);
        }
        if self.showing_recent() {
            if self.clear_all.contains(p) {
                return Some(ProjectSearchAction::ClearRecent);
            }
            if let Some(i) = self.forget_at(p) {
                return Some(ProjectSearchAction::ForgetRecent(i));
            }
        }
        self.action(self.row_at(p)?)
    }

    pub fn hover(&mut self, p: Point) -> bool {
        let hover = self.row_at(p);
        let esc = self.esc.contains(p);
        let scope = self.scope_button.contains(p);
        let option = self.option_at(p).map(|(_, o)| o);
        let replace = self.replace_button.contains(p);
        let replace_all = self.replace_open && self.replace_all.contains(p);
        let forget = self.forget_at(p);
        let clear = self.clear_all.contains(p);
        // The search's × lit under the mouse.
        let field = Control::hover(&mut self.input, Some(p));
        let changed = field
            || forget != self.forget_hover
            || clear != self.clear_hover
            || hover != self.hover
            || esc != self.esc_hover
            || scope != self.scope_hover
            || option != self.option_hover
            || replace != self.hover_replace
            || replace_all != self.hover_replace_all;
        self.forget_hover = forget;
        self.clear_hover = clear;
        self.hover_replace = replace;
        self.hover_replace_all = replace_all;
        self.option_hover = option;
        self.hover = hover;
        self.esc_hover = esc;
        self.scope_hover = scope;
        changed
    }

    /// The mouse is on the `esc` key, the folder's button or an option's (clickable).
    pub fn over_esc(&self, p: Point) -> bool {
        self.esc.contains(p)
            || self.scope_button.contains(p)
            || self.replace_button.contains(p)
            || self.option_at(p).is_some()
            || (self.can_replace && self.replace_all.contains(p))
    }

    /// A press on the list's scrollbar: its thumb taken, or the list moved there. `true` if
    /// on it.
    pub fn press_bar(&mut self, p: Point) -> bool {
        self.open && self.list.0.press_bar(p)
    }

    /// The scrollbar's thumb dragged to `p`. `true` if it was being dragged.
    pub fn drag_bar(&mut self, p: Point) -> bool {
        self.list.0.drag_bar(p).is_some()
    }

    /// The mouse released: the thumb let go. `true` if it was held.
    pub fn release_bar(&mut self) -> bool {
        self.list.0.release_bar()
    }

    /// `p` is on the list's scrollbar (the tests find its thumb).
    #[cfg(test)]
    pub fn on_bar(&self, p: Point) -> bool {
        self.list.0.on_bar(p)
    }

    /// The mouse at `p` over the list (its row lit, its scrollbar widening): `true` if it
    /// changed.
    pub fn hover_bar(&mut self, p: Point) -> bool {
        self.list.0.hover(p)
    }

    /// The scrolled rows moved by `rows` of them.
    pub fn scroll(&mut self, rows: isize) {
        self.list.0.scroll(rows as f32 * self.scrolled_row());
    }

    pub fn paint(
        &mut self,
        mode: &SearchMode,
        file_icon: &dyn Fn(&str) -> (IconId, Rgba),
        painter: Painter<'_>,
    ) {
        let Painter { text, scene, palette, icons } = painter;
        self.list_area = Rect::default();
        self.clear_all = Rect::default();
        self.option_buttons.clear();
        self.enable = Rect::default();
        if !self.open {
            return;
        }
        // Appearing: its own frames, asked while it's drawn.
        if self.moving() {
            scene.want_frame(kernel::time::now(), "search-panel");
        }
        let f = self.layout(palette, icons);
        let p = f.panel;

        let layer = scene.push_layer(None);
        ds::backdrop(layer, &f.ctx, self.viewport);
        ds::surface((layer, &f.ctx), p, (Elevation::High, radius::XL));

        self.paint_field(text, scene, &f);
        if self.replace_open {
            self.paint_replace(text, scene, &f);
        }
        if self.scope_open {
            self.paint_scope(text, scene, &f);
        }
        let layer = scene.push_layer(Some(p));
        let head = f.head_h();
        ds::Divider::across((p.min_x(), p.max_x()), p.min_y() + head).paint((layer, &f.ctx));

        // The list: recent searches (empty field) or the results; otherwise an empty state.
        let list = Rect::new(
            (p.min_x(), p.min_y() + head + f.ctx.line()),
            (p.size.width, f.list_h - f.ctx.line()),
        );
        let fonts = Fonts::new(text, &f.ctx);
        if f.count + f.folders == 0 {
            let searching = self.exact.is_some_and(|e| !e.done);
            let (title, detail) = if let Some(error) = &self.error {
                (t("search.bad_pattern"), error.clone())
            } else if f.recent {
                (t("search.empty_title"), t("search.empty_detail"))
            } else if searching {
                (t("search.searching"), String::new())
            } else {
                (t("search.no_results"), t("search.no_results_detail"))
            };
            ds::empty_state(
                &mut Pen { layer, text, icons, ds: &f.ctx },
                list,
                (&title, Some(&detail)),
            );
        } else {
            self.paint_list((text, scene), (&f, &fonts), (list, file_icon));
        }
        self.paint_footer(mode, (text, scene), (&f, &fonts));
        // Last: the folders suggested, over everything.
        self.paint_suggestions(text, scene, &f);
    }

    /// The panel's measures this frame (and its place, kept for the clicks).
    fn layout<'a>(&mut self, palette: &'a Palette, icons: &'a Icons) -> Frame<'a> {
        let shown = self.appear.map_or(1.0, |a| a.value());
        let ctx = Ctx::new(palette, self.scale).with_opacity(shown);
        let px = |v: f32| ctx.px(v);
        let v = self.viewport;
        let width = px(PANEL_W).min(v.size.width - px(PANEL_MARGINS));
        let field_h = px(FIELD_ROW_H);
        let footer_h = px(FOOTER_H);
        let recent = self.showing_recent();
        // A file listed by its name: a row of one line, as the recent searches'.
        let row_h = if recent || self.listing { px(results::ROW) } else { px(results::TWO_LINES) };
        let folder_h = px(results::ROW);
        let header_h = px(results::TITLE);
        // The scrolled rows (recent searches or files) and the fixed folder rows above them.
        let (count, visible) = self.scrolled();
        let rows = count.min(visible);
        let (named, folders) =
            if recent || self.listing { (0, 0) } else { (self.named.len(), self.folders.len()) };
        // A header over each section shown (the scrolled rows' only under another one).
        let headers = if recent || self.listing {
            1
        } else {
            let fixed = usize::from(named > 0) + usize::from(folders > 0);
            fixed + usize::from(fixed > 0 && rows > 0)
        };
        let folders = named + folders;
        // The list as tall whatever it shows (empty, the recent searches, a few results,
        // a file pattern's files): the results' height, so the window never jumps as one
        // types — taller only when folders over the results need it.
        let full = VISIBLE as f32 * px(results::TWO_LINES) + px(space::SM) * 2.0;
        let list_h = if rows + folders == 0 {
            full
        } else {
            let needed = rows as f32 * row_h
                + folders as f32 * folder_h
                + headers as f32 * header_h
                + px(space::SM) * 2.0;
            needed.max(full)
        };
        let scope_h = if self.scope_open { px(OPTION_ROW_H) } else { 0.0 };
        let replace_h = if self.replace_open { px(OPTION_ROW_H) } else { 0.0 };
        let height = field_h + replace_h + scope_h + list_h + footer_h;
        self.panel = Rect::new(
            (
                (v.min_x() + (v.size.width - width) / 2.0).round(),
                (v.min_y() + v.size.height * 0.14 + (1.0 - shown) * px(APPEAR_DROP)).round(),
            ),
            (width, height),
        );
        Frame {
            ctx,
            icons,
            panel: self.panel,
            field_h,
            replace_h,
            scope_h,
            footer_h,
            list_h,
            header_h,
            recent,
            count,
            folders,
        }
    }
}

/// The panel's measures this frame, computed once and shared by its parts.
#[derive(Clone, Copy)]
struct Frame<'a> {
    ctx: Ctx<'a>,
    icons: &'a Icons,
    panel: Rect,
    field_h: f32,
    /// The replacement's row and the folder's (0: hidden).
    replace_h: f32,
    scope_h: f32,
    footer_h: f32,
    list_h: f32,
    header_h: f32,
    /// The field is empty: the recent searches are listed.
    recent: bool,
    /// The scrolled rows, and the fixed rows by name above them (files and folders).
    count: usize,
    folders: usize,
}

/// The list's fonts and their metrics.
struct Fonts {
    small: Font,
    small_metrics: FontMetrics,
}

impl Frame<'_> {
    /// What's above the list: the field, the replacement's row and the folder's.
    fn head_h(&self) -> f32 {
        self.field_h + self.replace_h + self.scope_h
    }
}

impl Fonts {
    fn new(text: &mut TextSystem, ctx: &Ctx<'_>) -> Self {
        let small = ctx.ui_font(type_scale::SECONDARY);
        let small_metrics = text.metrics(&small);
        Self { small, small_metrics }
    }
}
