//! A list of rows, every list alike (plan 116). Its rows come from a source its owner keeps
//! ([`ListSource`]: nothing copied); only those in view are laid out and drawn, each from the
//! standard parts ([`Row`]: an icon, a label — strong or muted —, a muted detail after it,
//! decorations on its right in columns aligned across the rows); the row chosen and the keys'
//! (`row_keys::Cursor`, `RowHighlight::keyed`), the one under the mouse; the keys
//! (`row_keys`), letters jumping to a name, the scroll and its bar; titles between the rows
//! (passed over by the keys), rows pinned at its top (they don't scroll), the current item in
//! the accent; a row dragged onto another or between two ([`drag`]), a label edited or a new
//! row named in its place ([`edit`]), several rows chosen ([`select`]), a folder sliding open
//! or shut (`tree::Unfold`), what a filter matched in the accent. A
//! tree is a list with depths and folds ([`crate::tree_view::TreeView`], built on this one):
//! what the rows shown are is a [`Shape`], the list's own or the tree's ([`source`]).

use std::hash::Hash;
use std::time::Duration;

/// A row icon's id, named by whoever builds a row.
pub use icons::IconId;
use kernel::{Point, Rect};

use crate::ViewerKey;
use crate::row_keys::{self, At, Cursor, Step, TypeAhead};
use crate::scrollbar::EdgeScrollbar;
use crate::viewer::PressMods;

mod appear;
mod bar;
mod drag;
mod edit;
mod ghost;
mod guide;
mod heights;
pub(crate) mod matched;
mod paint;
mod rest;
mod row;
mod select;
mod source;

pub use drag::{DropInto, Released};
pub use edit::{EditKey, NewItem};
pub(crate) use ghost::Ghost;
pub(crate) use guide::ActiveGuide;
pub use rest::{REST_AFTER, Resting};
pub use row::{
    Decoration, Decorations, LabelCut, Lead, MOST_DECORATIONS, Row, RowIcon, RowKind, RowLook,
};
pub(crate) use source::{Flat, Keyed};
pub use source::{ListSource, Shape, keys_disagree};

/// How its rows are laid out (logical pixels) and what they show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListLook {
    pub row_height: f32,
    /// A level's indentation (a tree's); narrower when the levels shown wouldn't leave a
    /// name room (see [`MOST_INDENT`]).
    pub indent: f32,
    /// The chosen row's edge in the accent while the list has the keys
    /// (`RowHighlight::keyed`), never while its label is edited (its field shows the keys).
    /// Off by default, for every list (a filter above the rows too: the chosen row's fill is
    /// accent while the rows have the keys, grey while the field has them); an owner that
    /// wants the edge turns it on.
    pub keys_edge: bool,
    /// The guides of the chosen row's folder drawn stronger (a tree's).
    pub active_guide: bool,
    /// A row dragged may go between two rows, before or after one (its owner keeps the
    /// order), a line showing where; off, only into a folder.
    pub reorder: bool,
    /// A closed folder held under a drag opens by itself after this long ([`SPRING_OPEN`]
    /// the usual); `None`: it doesn't.
    pub spring_open: Option<Duration>,
    /// A row chosen from the keys and left there this long ([`REST_AFTER`] the usual) is
    /// told to its owner (`take_rested`: a file browsed shown); `None`: it isn't.
    pub rest_after: Option<Duration>,
    /// Several rows chosen at once (⌘ / Ctrl+click, ⇧+click); off, one.
    pub multi: bool,
    /// A click on a folder's row chooses it, only its chevron folds it (→ / ← too); off, a
    /// click anywhere on it folds it.
    pub fold_by_chevron: bool,
    /// A title's height (`RowKind::Header`; logical pixels): 28 in every list, whatever its
    /// rows' (their tops summed once for the rows shown when they differ).
    pub header_height: f32,
    /// The details of rows next to each other at one level start in one column, after the
    /// widest of their labels (a table's columns and their types, as in a table); off, each
    /// right after its label.
    pub aligned_details: bool,
    /// The label's room a row's decorations leave at least (logical pixels): one that would
    /// take more isn't shown, nor those after it; `None`: they're always shown, the label cut.
    pub label_room: Option<f32>,
    /// Its scrollbar shown only while it scrolls or the mouse is near it; off, always.
    pub bar_hides: bool,
    /// The field naming a row fitted to it: smaller corners, less room before its text.
    pub snug_field: bool,
    /// The room on each side between the list's edge and a row's highlight (logical pixels):
    /// `ROW_INSET` in every list, less where the rows reach their card's edges (the commit's
    /// files).
    pub row_inset: f32,
    /// Every row a faint card at rest, its fill the text's at this alpha (a list of separate
    /// entries: a file's versions); `None`: rows show nothing at rest.
    pub rest_fill: Option<f32>,
    /// The room between two rows' highlights (logical pixels: separate cards); `None`: a
    /// hairline above and below each.
    pub row_gap: Option<f32>,
    /// Room kept for a chevron and an icon before each label (a tree's, a list of files);
    /// off, a list of plain rows starts its labels at the row's padding.
    pub icon_room: bool,
    /// The details' column at least this far from the labels' start (logical pixels), with
    /// `aligned_details`: a list whose labels are short (ages) keeps its details apart.
    pub detail_from: Option<f32>,
    /// Its scrollbar beside the rows, in a lane this wide on their right (logical pixels:
    /// rows as cards, the bar in the margin around them; the owner leaves that room);
    /// `None`: over the rows' right edge.
    pub bar_beside: Option<f32>,
    /// Rows may say their own height (`Row::height`: rows of several kinds, one on two
    /// lines): their tops are summed once per generation of the rows shown. Off, every row
    /// is `row_height` (titles `header_height`) and nothing is walked.
    pub own_heights: bool,
    /// How its titles look and answer (`RowKind::Header`).
    pub headers: HeaderLook,
    /// No scrollbar of its own: its owner scrolls a larger whole the rows are part of (a
    /// panel's sections above them) and draws one bar for it, giving the rows their offset
    /// (`scroll_to`).
    pub bar_by_owner: bool,
}

/// How a list's titles (`RowKind::Header`) look and answer: by default a small semibold
/// label, centered, its chevron shown only while it's folded, never chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeaderLook {
    /// Its font, below the UI's (points).
    pub font: f32,
    /// The room before its text (logical pixels).
    pub pad: f32,
    /// The room above its text (logical pixels): the text centered below it, its highlight
    /// starting halfway into it — a title with room above it parting two sections.
    pub text_top: f32,
    /// A title that folds shows its chevron open too (down), not only folded (right).
    pub chevron_always: bool,
    /// A title that folds is chosen by the keys and a click (↵, ← → and a click fold it),
    /// lit as a row is.
    pub chosen: bool,
}

/// A title's font below the UI's (points), and the room before its text (logical pixels).
const HEADER_FONT: f32 = -1.5;
const HEADER_PAD: f32 = 14.0;

impl Default for HeaderLook {
    fn default() -> Self {
        Self {
            font: HEADER_FONT,
            pad: HEADER_PAD,
            text_top: 0.0,
            chevron_always: false,
            chosen: false,
        }
    }
}

impl Default for ListLook {
    /// The project tree's: 28 high, 16 a level, no edge on the chosen row, the chosen row's
    /// guide stronger; dropped only into folders, none opening by itself, one row chosen.
    fn default() -> Self {
        Self {
            row_height: ROW_HEIGHT,
            indent: INDENT,
            keys_edge: false,
            active_guide: true,
            reorder: false,
            spring_open: None,
            rest_after: None,
            multi: false,
            fold_by_chevron: false,
            header_height: HEADER_HEIGHT,
            aligned_details: false,
            label_room: None,
            bar_hides: false,
            snug_field: false,
            row_inset: crate::tree::ROW_INSET,
            rest_fill: None,
            row_gap: None,
            icon_room: true,
            detail_from: None,
            bar_beside: None,
            own_heights: false,
            headers: HeaderLook::default(),
            bar_by_owner: false,
        }
    }
}

/// A title's height in every list (logical pixels).
pub const HEADER_HEIGHT: f32 = 28.0;

/// A row's height (logical pixels): every list's, and a roomier one for rows with badges
/// on them (a source's PROD, a branch's arrows).
pub const ROW_HEIGHT: f32 = 28.0;
pub const ROOMY_ROW_HEIGHT: f32 = 30.0;

/// A level's indentation (logical pixels): a files tree's, and a narrower one for trees of
/// short names (branches, a repository's places).
pub const INDENT: f32 = 16.0;
pub const NARROW_INDENT: f32 = 14.0;

/// How long a closed folder is held under a drag before it opens by itself: long enough
/// that one passed over on the way doesn't.
pub const SPRING_OPEN: Duration = Duration::from_millis(600);

/// The share of the width the indentation may take at most: deeper levels come closer
/// together so the names stay readable.
pub const MOST_INDENT: f32 = 0.5;

/// What a press, a drag or a key did to a row: chosen (the keys moved to it), opened (a
/// click, ↵), folded or unfolded (a tree's), dropped somewhere, renamed (the name typed: its
/// owner checks it), a new one named in its place ([`NewItem`]: its owner checks the name and
/// makes it).
#[derive(Debug, Clone, PartialEq)]
pub enum ListEvent<K> {
    Chosen(K),
    Opened(K),
    Toggled(K),
    /// A row's checkbox clicked (`Row::check`): its owner ticks it or not, nothing chosen.
    Checked(K),
    Dropped {
        from: K,
        into: DropInto<K>,
    },
    Renamed {
        key: K,
        name: String,
    },
    Created {
        under: Option<K>,
        name: String,
        folder: bool,
    },
}

/// A list's state (see the module's doc): the source stays its owner's.
#[derive(Debug)]
pub struct ListView<K> {
    look: ListLook,
    cursor: Cursor<K>,
    ahead: TypeAhead,
    scroll: f32,
    content_h: f32,
    bar: EdgeScrollbar,
    /// The row under the mouse (its place among those shown).
    hovered: Option<usize>,
    /// Where something dragged would go (lit).
    drop_target: Option<K>,
    /// The row whose label is edited or the new one named, and its field (drawn in the
    /// label's place).
    editing: Option<edit::Edited<K>>,
    field: Option<ui_kit::TextInput>,
    /// The name kept when the edit was left by a press elsewhere, a drag or the keyboard
    /// going elsewhere, for its owner to apply ([`Self::take_left_edit`]).
    left_edit: Option<ListEvent<K>>,
    /// The rows chosen besides the keys' one.
    select: select::Selection<K>,
    /// The row pressed (a click once released, a drag if it moves first), where, with what.
    pressed: Option<(K, Point, PressMods)>,
    dragging: Option<drag::Dragging<K>>,
    resting: rest::Resting<K>,
    /// How fast a drag near an edge scrolls the rows (physical pixels a second), and the
    /// last frame it scrolled at.
    edge_speed: f32,
    last_step: Option<std::time::Instant>,
    /// A folder sliding open or shut (a tree's).
    unfold: Option<crate::tree::Unfold>,
    /// The rows a closing folder held, drawn while they slide back under it.
    ghosts: Vec<ghost::Ghost<K>>,
    /// What a filter matches (lowercase), drawn in the accent in the labels.
    marked: String,
    /// Where it was drawn last, and the part of it that scrolls (below the pinned rows).
    bounds: Rect,
    scrolled: Rect,
    /// How many rows were pinned at its top.
    pinned: usize,
    scale: f32,
    /// The guide drawn stronger, found once for the rows shown and the row chosen.
    active: Option<ActiveGuide>,
    /// Where the row chosen is among those shown, for the rows shown (their stamp) and the
    /// row chosen it was found for.
    found: Option<(u64, K, Option<usize>)>,
    /// The rows drawn last: where, which (their place among those shown).
    drawn: Vec<(Rect, usize)>,
    /// The rows' icons drawn last: where, which row (its place among those shown).
    icons_drawn: Vec<(Rect, usize)>,
    /// The rows' decorations drawn last: where, which row (its place among those shown),
    /// which of its decorations (its tags after them: `MOST_DECORATIONS` + the tag's).
    decorations_drawn: Vec<(Rect, usize, usize)>,
    /// The column each row's detail starts at, from its label (`ListLook::aligned_details`),
    /// for the rows in view from the first (its place among those shown).
    details: paint::Details,
    /// The labels cut short to fit, drawn last: where, which row (their whole text in a
    /// tooltip).
    cut_drawn: Vec<(Rect, usize)>,
    /// The icons after the labels drawn last (`Row::after`): where, which row.
    afters_drawn: Vec<(Rect, usize)>,
    /// The rows' checkboxes drawn last (`Row::check`, a little room around): where, which row.
    checks_drawn: Vec<(Rect, usize)>,
    /// The edited row's label place, drawn last.
    editing_at: Option<Rect>,
    /// The name typed is refused (its field's edge in the danger color).
    edit_error: Option<String>,
    /// Where the rows start, when titles are another height than rows.
    tops: heights::Tops,
    /// Where the rows' parts were laid out last (a chevron's place for a click).
    layout: Option<crate::tree::EntryLayout>,
    /// A new row begun: scrolled into view at the next paint.
    revealing_new: bool,
    /// The row shown `n`th to scroll into view at the next paint, once the rows it shows are
    /// laid out (a row chosen as they were listed anew).
    pub(crate) revealing_row: Option<usize>,
    /// Its opacity and its rows' appearing (its owner's: see `set_opacity`, `appear_rows`).
    appear: appear::Appear,
    /// The rows shown when it was drawn last (`Shape::stamp`): a place drawn then names a
    /// row only while they're the same (listed anew, a place may be past the rows' end).
    drawn_stamp: Option<u64>,
}

impl<K: Clone + Eq + Hash> Default for ListView<K> {
    fn default() -> Self {
        Self::new(ListLook::default())
    }
}

impl<K: Clone + Eq + Hash> ListView<K> {
    pub fn new(look: ListLook) -> Self {
        Self {
            look,
            cursor: Cursor::default(),
            ahead: TypeAhead::default(),
            scroll: 0.0,
            content_h: 0.0,
            bar: if look.bar_hides {
                EdgeScrollbar::auto_hiding()
            } else {
                EdgeScrollbar::default()
            },
            hovered: None,
            drop_target: None,
            editing: None,
            field: None,
            left_edit: None,
            select: select::Selection::default(),
            pressed: None,
            dragging: None,
            resting: rest::Resting::default(),
            edge_speed: 0.0,
            last_step: None,
            unfold: None,
            ghosts: Vec::new(),
            marked: String::new(),
            bounds: Rect::default(),
            scrolled: Rect::default(),
            pinned: 0,
            scale: 1.0,
            active: None,
            found: None,
            drawn: Vec::new(),
            icons_drawn: Vec::new(),
            decorations_drawn: Vec::new(),
            details: paint::Details::default(),
            cut_drawn: Vec::new(),
            afters_drawn: Vec::new(),
            checks_drawn: Vec::new(),
            editing_at: None,
            edit_error: None,
            tops: heights::Tops::default(),
            layout: None,
            revealing_new: false,
            revealing_row: None,
            appear: appear::Appear::default(),
            drawn_stamp: None,
        }
    }

    /// The row shown `n`th scrolled into view at the next paint, once the rows are laid out
    /// (an owner moving the choice itself, its rows maybe listed anew).
    pub fn reveal_later(&mut self, n: usize) {
        self.revealing_row = Some(n);
    }

    /// The row chosen (by a click or the keys).
    pub fn chosen(&self) -> Option<&K> {
        self.cursor.chosen()
    }

    /// Row `key` chosen from elsewhere (a new entry made, a file shown), alone.
    pub fn choose(&mut self, key: K) {
        self.only(key.clone());
        self.cursor.choose(key);
    }

    /// Row `key` (the chosen one) gets the keys' edge: only when its owner asked for it
    /// ([`ListLook::keys_edge`]), while the list has the keys, and never under a field being
    /// edited (it shows the keys itself).
    pub(crate) fn edged(&self, is: &dyn Fn(&K) -> bool) -> bool {
        self.look.keys_edge && self.cursor.keyed() && !self.renaming(is)
    }

    /// How its rows are laid out and what they show.
    pub fn look(&self) -> &ListLook {
        &self.look
    }

    /// The keys' place: the row chosen, whether its area has the keys.
    pub fn cursor(&self) -> &Cursor<K> {
        &self.cursor
    }

    /// The keys' place, as the owner tells it (its `focus_lost`, its paint's `focused`).
    pub fn cursor_mut(&mut self) -> &mut Cursor<K> {
        &mut self.cursor
    }

    /// How far it's scrolled (physical pixels).
    pub fn offset(&self) -> f32 {
        self.scroll
    }

    /// Scrolled to `offset` (kept within its ends at the next paint).
    pub fn scroll_to(&mut self, offset: f32) {
        self.scroll = offset.max(0.0);
    }

    /// The letters typed a moment ago let go (the keyboard went elsewhere).
    pub fn focus_lost(&mut self) {
        self.cursor.focus_lost();
        self.ahead.reset();
        self.leave_edit();
    }

    /// The folder a row dragged now would go into, lit (`None`: none, or the top level).
    pub fn drop_target(&self) -> Option<&K> {
        self.drop_target.as_ref()
    }

    /// A folder sliding open or shut, as its tree found it.
    pub(crate) fn set_unfold(
        &mut self,
        (unfold, ghosts): (Option<crate::tree::Unfold>, Vec<ghost::Ghost<K>>),
    ) {
        self.unfold = unfold;
        // Only a closing folder's rows slide back under it.
        self.ghosts = if unfold.is_some_and(|u| u.closing()) { ghosts } else { Vec::new() };
    }

    /// What a filter matched in the labels, drawn in the accent (`""`: nothing).
    pub(crate) fn set_marked(&mut self, query: &str) {
        if self.marked != query {
            self.marked.clear();
            self.marked.push_str(query);
        }
    }

    /// Where the edited row's field was drawn last.
    pub fn editing_at(&self) -> Option<Rect> {
        self.editing_at
    }

    /// The rows drawn last: where, and their place among those shown (only those in view).
    pub fn drawn(&self) -> &[(Rect, usize)] {
        &self.drawn
    }

    /// The row whose icon is under `p` (its place among those shown) and where the icon is
    /// (a tooltip's anchor), as drawn last.
    pub fn icon_at(&self, p: Point) -> Option<(usize, Rect)> {
        if self.bar.contains(p) {
            return None;
        }
        self.icons_drawn.iter().find(|(r, _)| r.contains(p)).map(|&(r, n)| (n, r))
    }

    /// The decoration under `p` (a count, a badge, a text: its tooltip's anchor), as drawn
    /// last: its row's place among those shown, which of its decorations (a tag, `Row::tags`:
    /// `MOST_DECORATIONS` + which of them), where.
    pub fn decoration_at(&self, p: Point) -> Option<(usize, usize, Rect)> {
        let found = self.decorations_drawn.iter().find(|(r, ..)| r.contains(p));
        found.map(|&(r, n, k)| (n, k, r))
    }

    /// The rows' decorations drawn last, in the rows' order: where, which row (its place
    /// among those shown), which of its decorations.
    pub fn decorations_drawn(&self) -> &[(Rect, usize, usize)] {
        &self.decorations_drawn
    }

    /// The rows' icons drawn last: where, and their row's place among those shown.
    pub fn icons_drawn(&self) -> &[(Rect, usize)] {
        &self.icons_drawn
    }

    /// The row whose label was cut short under `p` (its place among those shown) and where
    /// the label shows, as drawn last: its whole text in a tooltip.
    pub fn cut_at(&self, p: Point) -> Option<(usize, Rect)> {
        self.cut_drawn.iter().find(|(r, _)| r.contains(p)).map(|(r, n)| (*n, *r))
    }

    /// The rows' checkboxes drawn last (`Row::check`): where, which row (its place among
    /// those shown).
    pub fn checks_drawn(&self) -> &[(Rect, usize)] {
        &self.checks_drawn
    }

    /// The checkbox under `p` (`Row::check`): its row (its place among those shown) and
    /// where, as drawn last.
    pub fn check_at(&self, p: Point) -> Option<(usize, Rect)> {
        self.checks_drawn.iter().find(|(r, _)| r.contains(p)).map(|(r, n)| (*n, *r))
    }

    /// The row whose icon after its label (`Row::after`) is under `p`, and where it is.
    pub fn after_at(&self, p: Point) -> Option<(usize, Rect)> {
        self.afters_drawn.iter().find(|(r, _)| r.contains(p)).map(|(r, n)| (*n, *r))
    }

    /// Where something dragged from elsewhere would go (a file from another window): lit as
    /// a row dragged here would. `true` if it changed.
    pub fn set_drop_target(&mut self, key: Option<K>) -> bool {
        let changed = self.drop_target != key;
        self.drop_target = key;
        changed
    }

    /// Where it was drawn last.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// How many rows of a closing folder can show while they slide (the rows its height
    /// holds, as drawn last).
    pub(crate) fn ghost_room(&self) -> usize {
        let row_h = self.row_h();
        if row_h <= 0.0 {
            return 0;
        }
        (self.scrolled.size.height / row_h).ceil() as usize + 1
    }

    /// The rows a closing folder held, drawn while they slide back under it.
    #[cfg(test)]
    pub(crate) fn ghosts(&self) -> &[ghost::Ghost<K>] {
        &self.ghosts
    }

    /// The row's height (physical pixels).
    fn row_h(&self) -> f32 {
        (self.look.row_height * self.scale).round()
    }

    /// How many rows a page holds.
    fn page(&self) -> usize {
        if let Some(rows) = self.rows_within(self.scroll, self.scrolled.size.height) {
            return rows.max(1);
        }
        let row_h = self.row_h();
        if row_h > 0.0 { ((self.scrolled.size.height / row_h) as usize).max(1) } else { 1 }
    }

    /// How far it can scroll.
    fn most(&self) -> f32 {
        (self.content_h - self.scrolled.size.height).max(0.0)
    }

    /// The row shown under `p` (its place among those shown), as drawn last.
    pub(crate) fn shown_at(&self, p: Point) -> Option<usize> {
        if self.bar.contains(p) {
            return None;
        }
        self.drawn.iter().find(|(r, _)| r.contains(p)).map(|(_, n)| *n)
    }

    /// The row shown under `p` as drawn last, only while `shape`'s rows are still those it
    /// drew (rows listed anew between a paint and the mouse: nothing there until painted).
    pub(crate) fn shown_in(&self, p: Point, shape: &dyn Shape) -> Option<usize> {
        let same = self.drawn_stamp == Some(shape.stamp());
        self.shown_at(p).filter(|n| same && *n < shape.len())
    }

    /// The row the keys are on, among those shown: looked for again only when the rows shown
    /// or the row chosen changed (a walk over them all, never per frame).
    pub(crate) fn current<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (source, shape): (&S, &dyn Shape),
    ) -> Option<usize> {
        let chosen = self.cursor.chosen()?;
        if let Some((stamp, key, n)) = &self.found
            && *stamp == shape.stamp()
            && key == chosen
        {
            return *n;
        }
        let n = (0..shape.len()).find(|&n| source.is_key(shape.source(n), chosen));
        self.found = Some((shape.stamp(), chosen.clone(), n));
        n
    }

    /// The row shown `n`th scrolled into view, just enough (a pinned one always is), as the
    /// list was drawn last (a row its owner moved to by its own keys).
    pub fn reveal(&mut self, n: usize) {
        let Some(n) = n.checked_sub(self.pinned) else { return };
        let top = self.top_of(n + self.pinned) - self.top_of(self.pinned);
        let view = (self.scroll, self.scrolled.size.height, self.most());
        self.scroll = row_keys::scrolled_to((top, self.height_of(n + self.pinned)), view);
    }

    /// A key on the rows: what it did (`None`: nothing — at an end, a key it doesn't move by).
    pub(crate) fn key_in<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        key: ViewerKey,
        (source, shape): (&S, &dyn Shape),
    ) -> Option<ListEvent<K>> {
        // A key reaching it: it has the keyboard.
        self.cursor.take_keys();
        let keyed = Keyed { source, shape, titles: self.look.headers.chosen };
        let at = At { current: self.current((source, shape)), page: self.page() };
        let step = row_keys::step(key, at, &keyed)?;
        let (Step::Select(n) | Step::Unfold(n) | Step::Fold(n) | Step::Open(n)) = step;
        let row = source.key(shape.source(n));
        Some(match step {
            Step::Select(_) => {
                self.only(row.clone());
                self.cursor.choose(row.clone());
                self.resting.chose(row.clone(), self.look.rest_after);
                self.reveal(n);
                ListEvent::Chosen(row)
            }
            Step::Unfold(_) | Step::Fold(_) => ListEvent::Toggled(row),
            Step::Open(_) if shape.folder(n).is_some() => ListEvent::Toggled(row),
            Step::Open(_) => {
                // What it opened takes the keyboard.
                self.cursor.hand_over();
                self.resting.forget();
                ListEvent::Opened(row)
            }
        })
    }

    /// Letters typed on the rows: the next row whose name starts with them chosen.
    pub(crate) fn typed_in<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        text: &str,
        (source, shape): (&S, &dyn Shape),
    ) -> Option<ListEvent<K>> {
        self.cursor.take_keys();
        let current = self.current((source, shape));
        let keyed = Keyed { source, shape, titles: self.look.headers.chosen };
        let n = self.ahead.typed(text, (current, kernel::time::now()), &keyed)?;
        let row = source.key(shape.source(n));
        self.only(row.clone());
        self.cursor.choose(row.clone());
        self.resting.chose(row.clone(), self.look.rest_after);
        self.reveal(n);
        Some(ListEvent::Chosen(row))
    }

    /// After its action, whether it keeps the keyboard (not once a row opened from the keys).
    pub fn keeps_keyboard(&mut self) -> bool {
        self.cursor.keeps_keyboard()
    }

    /// The wheel: scrolled by `dy` (physical pixels). `true` if it moved.
    pub fn scroll(&mut self, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy).clamp(0.0, self.most());
        self.scroll != before
    }

    /// The mouse at `p`: the row under it lit. `true`: a redraw.
    pub fn hover(&mut self, p: Point) -> bool {
        let bar = self.bar.hover(p);
        let at = self.shown_at(p);
        (std::mem::replace(&mut self.hovered, at) != at) | bar
    }

    /// The mouse left it.
    pub fn hover_out(&mut self) -> bool {
        self.hovered.take().is_some()
    }

    /// A flat list drawn in `bounds`: every row of `source`.
    pub fn paint<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        pen: &mut crate::ds::ScenePen<'_, '_>,
        (bounds, source): (Rect, &S),
    ) {
        self.paint_in(pen, (bounds, source, &Flat::of(source)));
    }

    /// A flat list's row under `p`, as drawn last.
    pub fn key_at<S: ListSource<Key = K> + ?Sized>(&self, p: Point, source: &S) -> Option<K> {
        self.shown_in(p, &Flat::of(source)).map(|n| source.key(n))
    }

    /// The guide drawn stronger for `shape`'s rows: the chosen row's folder's — its level and
    /// the rows it holds — found again only when the rows or the choice changed.
    pub(crate) fn active_guide<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (source, shape): (&S, &dyn Shape),
    ) -> Option<ActiveGuide> {
        if !self.look.active_guide {
            return None;
        }
        let c = self.current((source, shape))?;
        let found_for = (shape.stamp(), c);
        if let Some(active) = self.active.filter(|a| a.found_for == found_for) {
            return Some(active);
        }
        // Its folder: the nearest row above it, less deep; the guide under the folder's
        // rows is its level's (the top level's rows have none).
        let depth = shape.depth(c);
        let level = depth.checked_sub(1).filter(|l| *l > 0)?;
        let folder = (0..c).rev().find(|&j| shape.depth(j) < depth)?;
        let end = (c + 1..shape.len()).find(|&j| shape.depth(j) < depth).unwrap_or(shape.len());
        let active = ActiveGuide { found_for, level, rows: (folder + 1, end) };
        self.active = Some(active);
        Some(active)
    }

    /// A press on a flat list (see [`Self::press_in`]).
    pub fn press<S: ListSource<Key = K> + ?Sized>(&mut self, p: Point, source: &S) -> bool {
        self.press_with((p, PressMods::default()), source)
    }

    /// A press on a flat list with modifiers held (⌘ / ⇧: see `ListLook::multi`).
    pub fn press_with<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (p, mods): (Point, PressMods),
        source: &S,
    ) -> bool {
        self.press_in((p, mods), (source, &Flat::of(source)))
    }

    /// The mouse held and moved on a flat list (see [`Self::drag_in`]).
    pub fn drag<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        p: Point,
        source: &S,
        accepts: &dyn Fn(&K, &DropInto<K>) -> bool,
    ) -> bool {
        self.drag_in(p, (source, &Flat::of(source)), accepts)
    }

    /// The mouse released on a flat list.
    pub fn release<S: ListSource<Key = K> + ?Sized>(&mut self, source: &S) -> Released<K> {
        self.release_in((source, &Flat::of(source)))
    }

    /// A click on a flat list's row: chosen and opened.
    pub fn click<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        p: Point,
        source: &S,
    ) -> Option<ListEvent<K>> {
        self.click_with((p, PressMods::default()), source)
    }

    /// A click on a flat list with modifiers held (⌘ / ⇧ choose more rows:
    /// [`ListLook::multi`]), for an owner routing its presses itself.
    pub fn click_with<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (p, mods): (Point, PressMods),
        source: &S,
    ) -> Option<ListEvent<K>> {
        self.click_in((p, mods), (source, &Flat::of(source)))
    }

    /// A key on a flat list's rows (see [`Self::key_in`]).
    pub fn key<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        key: ViewerKey,
        source: &S,
    ) -> Option<ListEvent<K>> {
        self.key_in(key, (source, &Flat::of(source)))
    }

    /// Letters typed on a flat list's rows.
    pub fn typed<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        text: &str,
        source: &S,
    ) -> Option<ListEvent<K>> {
        self.typed_in(text, (source, &Flat::of(source)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/list_view.rs"]
mod tests;
