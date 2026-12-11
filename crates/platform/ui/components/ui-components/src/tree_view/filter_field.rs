//! A tree's own filter field ([`TreeView::with_filter`]): the app's search field above the
//! rows, filtering them as it's typed in. The keys go between it and the rows as in every area
//! with a field over its rows — Tab from one to the other, letters typed on the rows go into
//! it or jump to a name ([`Letters`]), Esc empties it and gives the keys back to the rows, a
//! key the field doesn't use (↑ ↓ ↵) goes on to the rows; its editing commands (⌘A, ⌘X, ⌘Z,
//! paste) are its own while it has the keys. While it has them the rows' chosen one is grey;
//! an owner wanting the chosen row edged too turns on `ListLook::keys_edge`. A row's name
//! being typed takes the keys from it (one caret only: the name's), and a press on the field
//! leaves that name as ↵ would (`ListView::leave_edit`).

use std::hash::Hash;

use kernel::{Point, Rect};

use super::{TreeSource, TreeView};
use crate::ViewerKey;
use crate::control::{Control, Controls};
use crate::ds::{self, Pen, ScenePen};
use crate::search_field::SearchField;
use crate::tools::panel::KeyReach;
use crate::viewer::ViewerCursor;

/// The field's height, and the room around it (logical pixels).
const FIELD_H: f32 = 30.0;
const FIELD_INSET: f32 = 8.0;
/// The field's place among the parts (it's the only one).
const FIELD: usize = 0;

/// What letters typed on the rows do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Letters {
    /// Jump to the next row whose name starts with them.
    #[default]
    Jump,
    /// Go into the filter (it takes the keys), filtering the rows.
    Filter,
}

/// A tree's filter field: its texts (shown while it's empty, when nothing matches) and what
/// letters typed on the rows do.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Filter {
    pub placeholder: String,
    pub nothing: String,
    pub letters: Letters,
    /// The owner filters the rows itself, by more than their names (labels, a search of
    /// what they hold): the tree keeps its field and says what it holds
    /// ([`TreeView::filter`]), shows every row its source gives (a source filtering says its
    /// folders open, `TreeSource::open`) and lights no letters of its own (the rows' `found`
    /// do). Off: the tree keeps the rows whose names hold the text.
    pub by_owner: bool,
}

/// The field, its state of use, what it was made with.
#[derive(Debug)]
pub(crate) struct FilterField {
    field: SearchField,
    controls: Controls,
    filter: Filter,
}

impl FilterField {
    pub(crate) fn new(filter: Filter) -> Self {
        Self { field: SearchField::new(), controls: Controls::default(), filter }
    }

    /// Its owner filters the rows ([`Filter::by_owner`]).
    pub(crate) fn by_owner(&self) -> bool {
        self.filter.by_owner
    }

    /// The field has the keys (else the rows).
    fn typing(&self) -> bool {
        self.controls.focused() == Some(FIELD)
    }

    /// The keys given to the field (`true`) or back to the rows.
    fn set_typing(&mut self, typing: bool) {
        let mut parts: [&mut dyn Control; 1] = [&mut self.field];
        self.controls.focus(&mut parts, typing.then_some(FIELD));
    }

    /// `f` with the parts (the field) and their state of use.
    fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut parts: [&mut dyn Control; 1] = [&mut self.field];
        f(&mut self.controls, &mut parts)
    }
}

impl<K: Clone + Eq + Hash> TreeView<K> {
    /// With its own filter field above the rows (see the module's doc and [`Filter`]).
    #[must_use]
    pub fn with_filter(mut self, filter: Filter) -> Self {
        self.field = Some(FilterField::new(filter));
        self
    }

    /// Its field has the keys (else the rows, or a row's name being typed).
    pub fn typing(&self) -> bool {
        self.field.as_ref().is_some_and(FilterField::typing) && !self.list.is_editing()
    }

    /// The keys taken from the field (a row's name is typed now).
    pub(crate) fn leave_field(&mut self) {
        if let Some(filter) = self.field.as_mut().filter(|f| f.typing()) {
            filter.set_typing(false);
        }
    }

    /// Whether its area has the keyboard, as the app says it at each paint: its rows' while
    /// its field doesn't have them.
    pub fn follow_focus(&mut self, focused: bool) {
        if self.list.is_editing() {
            self.leave_field();
        }
        self.focused = focused;
        let typing = self.typing();
        self.list.cursor_mut().follow_focus(focused && !typing);
    }

    /// The field drawn at the top of `bounds` (`focused`: the area has the keyboard); the
    /// place left for the rows.
    pub(crate) fn paint_field(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (bounds, focused): (Rect, bool),
    ) -> Rect {
        let Some(filter) = self.field.as_mut() else { return bounds };
        let ctx = pen.ds;
        let inset = ctx.px(FIELD_INSET);
        let height = ctx.px(FIELD_H);
        let at = Rect::new(
            (bounds.min_x() + inset, bounds.min_y() + inset),
            ((bounds.size.width - 2.0 * inset).max(0.0), height),
        );
        let typing = filter.typing() && focused && !self.list.is_editing();
        let ScenePen { scene, text, icons, .. } = pen.lend();
        let layer = scene.push_layer(Some(bounds));
        filter.field.paint(
            &mut Pen { layer, text, icons, ds: ctx },
            (at, typing),
            &filter.filter.placeholder,
        );
        let top = at.max_y() + inset / 2.0;
        Rect::new((bounds.min_x(), top), (bounds.size.width, (bounds.max_y() - top).max(0.0)))
    }

    /// Nothing matches the filter: said where the rows would be.
    pub(crate) fn paint_nothing(&self, pen: &mut ScenePen<'_, '_>, rows: Rect) {
        let Some(filter) = self.field.as_ref() else { return };
        if self.filter.is_empty() || !self.shown.is_empty() {
            return;
        }
        let ctx = pen.ds;
        let ScenePen { scene, text, icons, .. } = pen.lend();
        let layer = scene.push_layer(Some(rows));
        ds::empty_state(
            &mut Pen { layer, text, icons, ds: ctx },
            rows,
            (&filter.filter.nothing, None),
        );
    }

    /// A press on the field (its caret put, or emptied by its ×): it has the keys. `false`:
    /// not on it (the rows take the keys back).
    pub(crate) fn press_field(&mut self, p: Point, clicks: u32) -> bool {
        let Some(filter) = self.field.as_mut() else { return false };
        if filter.with_controls(|c, parts| c.press(parts, p, clicks)).is_none() {
            filter.set_typing(false);
            return false;
        }
        // A row's name being typed is left as ↵ would leave it.
        self.list.leave_edit();
        self.list.cursor_mut().focus_lost();
        self.follow_field();
        true
    }

    /// The field's drag (its text selected). `None`: not the field's.
    pub(crate) fn drag_field(&mut self, p: Point) -> Option<bool> {
        let filter = self.field.as_mut()?;
        filter.with_controls(|c, parts| c.drag(parts, p)).map(|(_, moved)| moved)
    }

    /// The field's release. `None`: not the field's.
    pub(crate) fn release_field(&mut self) -> Option<bool> {
        let filter = self.field.as_mut()?;
        filter.with_controls(|c, parts| c.release(parts)).map(|(_, changed)| changed)
    }

    /// The mouse over the field (its × lit). `true`: a redraw.
    pub(crate) fn hover_field(&mut self, p: Option<Point>) -> bool {
        let Some(filter) = self.field.as_mut() else { return false };
        filter.with_controls(|c, parts| c.hover(parts, p))
    }

    /// The pointer over the field (the text's, a hand on ×).
    pub fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.field.as_ref().and_then(|f| f.controls.cursor_at(p))
    }

    /// Text typed while the field has the keys. `false`: not its.
    pub fn text_input(&mut self, text: &str) -> bool {
        if self.list.is_editing() {
            return false;
        }
        let Some(filter) = self.field.as_mut().filter(|f| f.typing()) else { return false };
        let taken = filter.with_controls(|c, parts| c.text(parts, text)).is_some();
        self.follow_field();
        taken
    }

    /// Letters typed on the rows: into the field (it takes the keys), what was in it
    /// replaced ([`Letters::Filter`]); else the next row whose name starts with them.
    pub fn text_on_rows<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        text: &str,
        source: &S,
    ) -> bool {
        if text.chars().all(char::is_control) {
            return false;
        }
        let Some(filter) = self.field.as_mut().filter(|f| f.filter.letters == Letters::Filter)
        else {
            return self.typed(text, source).is_some();
        };
        filter.set_typing(true);
        filter.field.input.select_all();
        self.list.cursor_mut().focus_lost();
        self.text_input(text)
    }

    /// A key for the field (see the module's doc): `true` if it took it; `false` — the rows'
    /// (`TreeView::key`).
    pub fn field_key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if self.list.is_editing() {
            return false;
        }
        let Some(filter) = self.field.as_mut() else { return false };
        if let Some(to_field) = crate::row_keys::tab_between(key, filter.typing()) {
            filter.set_typing(to_field);
            if to_field {
                self.list.cursor_mut().focus_lost();
            } else {
                self.list.cursor_mut().take_keys();
            }
            return true;
        }
        if !filter.typing() {
            return false;
        }
        if key == ViewerKey::Escape {
            filter.field.set_text("");
            filter.set_typing(false);
            self.list.cursor_mut().take_keys();
            self.set_filter("");
            return true;
        }
        if filter.with_controls(|c, parts| c.key(parts, key, reach)).is_some() {
            self.follow_field();
            return true;
        }
        // ↑ ↓ ↵…: the rows take the keys and the key.
        filter.set_typing(false);
        self.list.cursor_mut().take_keys();
        false
    }

    /// An editing command (⌘A, ⌘X, ⌘Z, paste) while the field has the keys. `false`: not
    /// its.
    pub fn field_command(&mut self, id: &str) -> bool {
        if self.list.is_editing() {
            return false;
        }
        let Some(filter) = self.field.as_mut().filter(|f| f.typing()) else { return false };
        if !ui_kit::is_edit_command(id) {
            return false;
        }
        let used = filter.with_controls(|c, parts| c.command(parts, id)).is_some();
        self.follow_field();
        used
    }

    /// The field's text set by its owner (a label clicked put in the search), the rows
    /// filtered by it, from the top.
    pub fn set_field_text(&mut self, text: &str) {
        if let Some(filter) = self.field.as_mut() {
            filter.field.set_text(text);
            filter.field.take_edited();
            filter.field.take_cleared();
        }
        self.set_filter(text);
        self.list.scroll_to(0.0);
    }

    /// What's selected in the field while it has the keys (for copy).
    pub fn selected_text(&self) -> Option<String> {
        let filter = self.field.as_ref().filter(|f| f.typing() && !self.list.is_editing())?;
        Control::selected_text(&filter.field)
    }

    /// The rows filtered by what the field holds now (from the top when it changed).
    fn follow_field(&mut self) {
        let Some(filter) = self.field.as_mut() else { return };
        filter.field.take_cleared();
        if !filter.field.take_edited() {
            return;
        }
        let text = filter.field.text().to_owned();
        self.set_filter(&text);
        self.list.scroll_to(0.0);
    }
}
