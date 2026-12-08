//! A tree: a [`ListView`] over rows with depths that fold (plan 116). Its owner keeps the
//! nodes in order (pre-order, [`TreeSource`]: each one's depth and whether it holds others);
//! the tree keeps which folders are closed (by key) and the rows shown — worked out again only
//! when the source's generation or a fold changes, never per frame — and draws, moves and
//! folds them as every tree does: the chevrons, the indentation guides, → / ← opening,
//! closing, going in and up, a click on a folder folding it. Its owner hears what happened
//! ([`ListEvent`]): a row chosen, opened, folded, dropped, renamed. A fold slides the rows
//! (`tree::Unfold`); a filter ([`TreeView::set_filter`]) keeps the nodes whose names hold
//! its text and the folders on their way, open, the text found drawn in the accent. A closed
//! folder held under a drag opens by itself (`ListLook::spring_open`); a new node is named in
//! its place, its folder opened first ([`TreeView::begin_new`]).

use std::collections::HashSet;
use std::hash::Hash;

use kernel::{Point, Rect};

use crate::ViewerKey;
use crate::ds::ScenePen;
use crate::list_view::matched::matched;
use crate::list_view::{
    DropInto, Ghost, ListEvent, ListLook, ListSource, ListView, NewItem, Released, Shape,
};
use crate::tree::Unfold;
use crate::viewer::PressMods;

mod filter_field;
mod preset;

pub use filter_field::{Filter, Letters};
pub use preset::{Preset, TreePreset};

/// A tree's nodes in order, kept by its owner.
pub trait TreeSource: ListSource {
    /// Node `i`'s depth (the top level 0).
    fn depth(&self, i: usize) -> usize;
    /// Node `i` holds others (a folder: it folds, even empty).
    fn is_folder(&self, i: usize) -> bool;
    /// Folder `i` is open, when the source keeps its folds itself (it lists only the nodes
    /// of open folders, and folds one when told `ListEvent::Toggled`); `None`: the tree keeps
    /// them.
    fn open(&self, i: usize) -> Option<bool> {
        let _ = i;
        None
    }
}

/// The rows shown, as the list draws and moves through them.
struct Shown<'a, S: ?Sized> {
    source: &'a S,
    rows: &'a [usize],
    /// Each row's fold (open), worked out with the rows: nothing asked of the source per frame.
    open: &'a [bool],
    /// The source's generation and the folds the rows were worked out for.
    stamp: (u64, u64),
}

impl<S: TreeSource + ?Sized> Shape for Shown<'_, S> {
    fn stamp(&self) -> u64 {
        let (generation, folds) = self.stamp;
        generation.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ folds
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn source(&self, n: usize) -> usize {
        self.rows.get(n).copied().unwrap_or_default()
    }

    fn depth(&self, n: usize) -> usize {
        self.rows.get(n).map_or(0, |&i| self.source.depth(i))
    }

    fn folder(&self, n: usize) -> Option<bool> {
        let &i = self.rows.get(n)?;
        self.source.is_folder(i).then(|| self.open.get(n).copied().unwrap_or(true))
    }
}

/// A tree's state (see the module's doc): its nodes stay its owner's.
#[derive(Debug)]
pub struct TreeView<K> {
    list: ListView<K>,
    folded: HashSet<K>,
    /// The nodes shown (their places in the source), for the generation and the folds they
    /// were worked out for.
    shown: Vec<usize>,
    /// Each row shown's fold (open), worked out with them.
    open: Vec<bool>,
    built: Option<(u64, u64)>,
    /// Changes at every fold.
    folds: u64,
    /// A row to scroll into view at the next paint (once the folds opening its way apply).
    revealing: bool,
    /// The rows shown before the last change (a fold slides from them).
    before: Vec<usize>,
    /// What the names are filtered by (lowercase; empty: nothing).
    filter: String,
    /// The next change of the rows shown doesn't slide (a filter, a folder opened for a new
    /// node).
    sudden: bool,
    /// A filter's work, kept between filterings: the nodes kept, the folders above a node.
    kept: Vec<bool>,
    above: Vec<usize>,
    /// Its own filter field, if it has one ([`TreeView::with_filter`]).
    field: Option<filter_field::FilterField>,
    /// Its area has the keyboard (the app's word at its paint).
    focused: bool,
    /// A fold its source does itself (`TreeSource::open`): the folder, whether it was open,
    /// and the rows shown (their keys) before; the rows it lists next slide from these, once
    /// the folder is listed the other way (an owner may decline the fold).
    fold_from: Option<SourceFold<K>>,
    /// The rows the folder closing by its source held, kept to slide back under it.
    closing: Vec<Ghost<K>>,
}

impl<K: Clone + Eq + Hash> Default for TreeView<K> {
    fn default() -> Self {
        Self::new(ListLook::default())
    }
}

impl<K: Clone + Eq + Hash> TreeView<K> {
    pub fn new(look: ListLook) -> Self {
        Self {
            list: ListView::new(look),
            folded: HashSet::new(),
            shown: Vec::new(),
            open: Vec::new(),
            built: None,
            folds: 0,
            revealing: false,
            before: Vec::new(),
            filter: String::new(),
            sudden: false,
            kept: Vec::new(),
            above: Vec::new(),
            field: None,
            focused: false,
            fold_from: None,
            closing: Vec::new(),
        }
    }

    /// Its list (the chosen row, the keys' place, the scroll, a drop target, a row edited).
    pub fn list(&self) -> &ListView<K> {
        &self.list
    }

    pub fn list_mut(&mut self) -> &mut ListView<K> {
        &mut self.list
    }

    /// Folder `key` is closed.
    pub fn is_folded(&self, key: &K) -> bool {
        self.folded.contains(key)
    }

    /// Folder `key` closed (`true`) or opened.
    pub fn set_folded(&mut self, key: K, folded: bool) {
        let changed = if folded { self.folded.insert(key) } else { self.folded.remove(&key) };
        if changed {
            self.folds = self.folds.wrapping_add(1);
        }
    }

    /// Folder `key` opened if closed, closed if open.
    pub fn toggle(&mut self, key: K) {
        let folded = !self.folded.contains(&key);
        self.set_folded(key, folded);
    }

    /// Every folder opened (a new listing, another project).
    pub fn unfold_all(&mut self) {
        if !self.folded.is_empty() {
            self.folded.clear();
            self.folds = self.folds.wrapping_add(1);
        }
    }

    /// Every folder closed ("collapse all").
    pub fn fold_all<S: TreeSource<Key = K> + ?Sized>(&mut self, source: &S) {
        let before = self.folded.len();
        self.folded
            .extend((0..source.len()).filter(|&i| source.is_folder(i)).map(|i| source.key(i)));
        if self.folded.len() != before {
            self.folds = self.folds.wrapping_add(1);
        }
    }

    /// Node `key` shown ("show the current item"): the folders holding it opened, it chosen,
    /// and scrolled into view at the next paint. `false`: no such node.
    pub fn reveal<S: TreeSource<Key = K> + ?Sized>(&mut self, key: K, source: &S) -> bool {
        let Some(i) = (0..source.len()).find(|&i| source.is_key(i, &key)) else { return false };
        // Its folders: going up, each nearest row less deep than the last.
        let mut depth = source.depth(i);
        for j in (0..i).rev() {
            if depth == 0 {
                break;
            }
            if source.depth(j) < depth {
                depth = source.depth(j);
                self.set_folded(source.key(j), false);
            }
        }
        self.list.choose(key);
        self.revealing = true;
        true
    }

    /// The names filtered by `text` (case aside; `""`: shown as folded).
    pub fn set_filter(&mut self, text: &str) {
        let wanted = text.trim().to_lowercase();
        if wanted != self.filter {
            self.filter = wanted;
            self.sudden = true;
            self.folds = self.folds.wrapping_add(1);
            if !self.owner_filters() {
                self.list.set_marked(&self.filter);
            }
        }
    }

    /// Its owner filters the rows ([`Filter::by_owner`]): the tree keeps them all.
    fn owner_filters(&self) -> bool {
        self.field.as_ref().is_some_and(filter_field::FilterField::by_owner)
    }

    /// A new node named in its place (see [`NewItem`]): its folder opened first (at once, no
    /// slide), the field in an empty row under it.
    pub fn begin_new(&mut self, item: NewItem<K>) {
        if let Some(under) = item.under.clone()
            && self.folded.contains(&under)
        {
            self.set_folded(under, false);
            self.sudden = true;
        }
        self.list.begin_new(item);
    }

    /// The closed folder held under a drag long enough, opened (it slides).
    fn spring(&mut self) {
        if let Some(key) = self.list.spring_due(kernel::time::now()) {
            self.set_folded(key, false);
        }
    }

    /// What the names are filtered by (lowercase).
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// The nodes shown worked out again if the source, a fold or the filter changed since; a
    /// fold alone (the same nodes) slides.
    fn follow<S: TreeSource<Key = K> + ?Sized>(&mut self, source: &S) {
        let stamp = (source.generation(), self.folds);
        if self.built == Some(stamp) {
            return;
        }
        let relisted = self.built.is_none_or(|(g, _)| g != stamp.0);
        let folded_only = !relisted && !std::mem::take(&mut self.sudden);
        // A fold its source did: the rows before it, by key (their places moved).
        let fold_from = if relisted { self.fold_from.take() } else { None };
        // Relisted with the folder as it was: the owner declined the fold, nothing slides.
        let fold_from = fold_from.filter(|f| source_folded(source, f));
        if fold_from.is_none() && relisted {
            self.closing.clear();
        }
        self.built = Some(stamp);
        std::mem::swap(&mut self.shown, &mut self.before);
        self.shown.clear();
        if self.filter.is_empty() || self.owner_filters() {
            self.unfolded(source);
        } else {
            self.filtered(source);
        }
        self.lay_folds(source);
        let now = kernel::time::now();
        let closing = std::mem::take(&mut self.closing);
        let (unfold, ghosts) = match fold_from {
            Some(fold) => {
                let shown: Vec<K> = self.shown.iter().map(|&i| source.key(i)).collect();
                (Unfold::between(&fold.rows, &shown, now), closing)
            }
            None => {
                let unfold =
                    folded_only.then(|| Unfold::between(&self.before, &self.shown, now)).flatten();
                // The tree's own fold: the source still holds the rows that went.
                let gone =
                    unfold.filter(|u| u.closing()).map_or(0..0, |u| u.at()..u.at() + u.rows());
                let room = self.list.ghost_room();
                let ghosts = gone
                    .take(room)
                    .filter_map(|n| self.before.get(n))
                    .map(|&i| self.ghost(source, i))
                    .collect();
                (unfold, ghosts)
            }
        };
        self.list.set_unfold((unfold, ghosts));
    }

    /// Each row shown's fold: its source's, else the tree's (filtered: open, its matches are
    /// under it).
    fn lay_folds<S: TreeSource<Key = K> + ?Sized>(&mut self, source: &S) {
        let filtered = !self.filter.is_empty() && !self.owner_filters();
        let folded = &self.folded;
        let open = self.shown.iter().map(|&i| {
            source.is_folder(i)
                && source.open(i).unwrap_or_else(|| filtered || !folded.contains(&source.key(i)))
        });
        self.open.clear();
        self.open.extend(open);
    }

    /// Its list and the rows shown as the list reads them (worked out again first if the
    /// source, a fold or the filter changed).
    fn parts<'a, S: TreeSource<Key = K> + ?Sized>(
        &'a mut self,
        source: &'a S,
    ) -> (&'a mut ListView<K>, Shown<'a, S>) {
        self.follow(source);
        let stamp = (source.generation(), self.folds);
        let shape = Shown { source, rows: &self.shown, open: &self.open, stamp };
        (&mut self.list, shape)
    }

    /// The nodes whose folders are all open.
    fn unfolded<S: TreeSource<Key = K> + ?Sized>(&mut self, source: &S) {
        // Below a closed folder (deeper than it): left out.
        let mut hidden_below: Option<usize> = None;
        for i in 0..source.len() {
            let depth = source.depth(i);
            if let Some(below) = hidden_below {
                if depth > below {
                    continue;
                }
                hidden_below = None;
            }
            self.shown.push(i);
            // A source keeping its folds lists only what's open.
            if source.is_folder(i)
                && source.open(i).is_none()
                && self.folded.contains(&source.key(i))
            {
                hidden_below = Some(depth);
            }
        }
    }

    /// The nodes whose names hold the filter, and the folders on their way (open, whatever
    /// their folds).
    fn filtered<S: TreeSource<Key = K> + ?Sized>(&mut self, source: &S) {
        self.kept.clear();
        self.kept.resize(source.len(), false);
        self.above.clear();
        for i in 0..source.len() {
            let depth = source.depth(i);
            while self.above.last().is_some_and(|&j| source.depth(j) >= depth) {
                self.above.pop();
            }
            if matched(source.row(i).label, &self.filter).is_some() {
                self.kept[i] = true;
                // Its folders, up to one kept already (whose own folders are, then).
                for &j in self.above.iter().rev() {
                    if std::mem::replace(&mut self.kept[j], true) {
                        break;
                    }
                }
            }
            if source.is_folder(i) {
                self.above.push(i);
            }
        }
        self.shown.extend(self.kept.iter().enumerate().filter(|(_, k)| **k).map(|(i, _)| i));
    }

    /// The mouse at `p`: the row under it lit, its field's × too. `true`: a redraw.
    pub fn hover(&mut self, p: Point) -> bool {
        self.list.hover(p) | self.hover_field(Some(p))
    }

    /// The mouse left it.
    pub fn hover_out(&mut self) -> bool {
        self.list.hover_out() | self.hover_field(None)
    }

    /// It moves by itself now (a fold sliding, a drag scrolling at an edge).
    pub fn is_animating(&self) -> bool {
        self.list.is_animating()
    }

    /// The node chosen from the keys and rested on (see [`ListView::take_rested`]).
    pub fn take_rested(&mut self) -> Option<K> {
        self.list.take_rested()
    }

    /// When it next wants a frame (see [`ListView::next_frame`]).
    pub fn next_frame(&self) -> Option<std::time::Instant> {
        self.list.next_frame()
    }

    /// When it next needs a frame, moving or not (see [`ListView::frame_deadline`]).
    pub fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.list.frame_deadline()
    }

    /// A press at `p` (see [`ListView::press`]).
    pub fn press<S: TreeSource<Key = K> + ?Sized>(&mut self, p: Point, source: &S) -> bool {
        self.press_with((p, PressMods::default()), source)
    }

    /// A press at `p` with modifiers held (⌘ / ⇧: see `ListLook::multi`).
    pub fn press_with<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        (p, mods): (Point, PressMods),
        source: &S,
    ) -> bool {
        if self.press_field(p, 1) {
            return true;
        }
        let (list, shape) = self.parts(source);
        list.press_in((p, mods), (source, &shape))
    }

    /// The mouse held and moved (see [`ListView::drag`]).
    pub fn drag<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        p: Point,
        source: &S,
        accepts: &dyn Fn(&K, &DropInto<K>) -> bool,
    ) -> bool {
        if let Some(moved) = self.drag_field(p) {
            return moved;
        }
        self.spring();
        let (list, shape) = self.parts(source);
        list.drag_in(p, (source, &shape), accepts)
    }

    /// The mouse released: a drop, or a click's (a folder folded).
    pub fn release<S: TreeSource<Key = K> + ?Sized>(&mut self, source: &S) -> Released<K> {
        if let Some(changed) = self.release_field() {
            return Released { held: changed, event: None };
        }
        let (list, shape) = self.parts(source);
        let released = list.release_in((source, &shape));
        if let Some(event) = &released.event {
            self.fold_by_source(event, source);
            self.folded_by(event);
        }
        released
    }

    /// How many rows show (its folders' insides left out).
    pub fn shown_len<S: TreeSource<Key = K> + ?Sized>(&mut self, source: &S) -> usize {
        self.follow(source);
        self.shown.len()
    }

    /// Where node `key` is among the rows shown (`None`: in a closed folder, or no such
    /// node): an owner placing something by it (the row lit, scrolled to by its own offset).
    pub fn place<S: TreeSource<Key = K> + ?Sized>(&mut self, key: &K, source: &S) -> Option<usize> {
        self.follow(source);
        self.shown.iter().position(|&i| source.is_key(i, key))
    }

    /// Drawn in `bounds`.
    pub fn paint<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (bounds, source): (Rect, &S),
    ) {
        self.spring();
        self.follow(source);
        // Its field at the top, the rows below it.
        let rows = self.paint_field(pen, (bounds, self.focused));
        let revealing = std::mem::take(&mut self.revealing);
        let (list, shape) = self.parts(source);
        if revealing && let Some(n) = list.current((source, &shape)) {
            // Once laid out: the rows may have been listed anew since the last paint.
            list.revealing_row = Some(n);
        }
        list.paint_in(pen, (rows, source, &shape));
        self.paint_nothing(pen, rows);
    }

    /// The node under `p`, as drawn last: its place in its source (an owner looking up its
    /// own row without comparing keys).
    pub fn node_at<S: TreeSource<Key = K> + ?Sized>(&self, p: Point, source: &S) -> Option<usize> {
        // Listed anew or folded since it was drawn: nothing there until it's drawn again.
        let stamp = (source.generation(), self.folds);
        if self.built != Some(stamp) {
            return None;
        }
        let shape = Shown { source, rows: &self.shown, open: &self.open, stamp };
        let n = self.list.shown_in(p, &shape)?;
        self.shown.get(n).copied().filter(|&i| i < source.len())
    }

    /// The node under `p`, as drawn last.
    pub fn key_at<S: TreeSource<Key = K> + ?Sized>(&self, p: Point, source: &S) -> Option<K> {
        self.node_at(p, source).map(|i| source.key(i))
    }

    /// A click at `p`: the node chosen; a folder folded or opened, a leaf opened.
    pub fn click<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        p: Point,
        source: &S,
    ) -> Option<ListEvent<K>> {
        self.click_with((p, PressMods::default()), source)
    }

    /// A click at `p` with modifiers held (⌘ / ⇧ choose more rows: `ListLook::multi`), for an
    /// owner routing its presses itself.
    pub fn click_with<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        (p, mods): (Point, PressMods),
        source: &S,
    ) -> Option<ListEvent<K>> {
        let (list, shape) = self.parts(source);
        let event = list.click_in((p, mods), (source, &shape))?;
        self.fold_by_source(&event, source);
        self.folded_by(&event);
        Some(event)
    }

    /// A key on its rows: what it did (`None`: nothing; an area with the keys takes it all
    /// the same when `row_keys::is_row_key`).
    pub fn key<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        key: ViewerKey,
        source: &S,
    ) -> Option<ListEvent<K>> {
        let (list, shape) = self.parts(source);
        let event = list.key_in(key, (source, &shape))?;
        self.fold_by_source(&event, source);
        self.folded_by(&event);
        Some(event)
    }

    /// Letters typed on its rows: the next node whose name starts with them.
    pub fn typed<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        text: &str,
        source: &S,
    ) -> Option<ListEvent<K>> {
        let (list, shape) = self.parts(source);
        list.typed_in(text, (source, &shape))
    }

    /// Folder `key` is about to fold or open by its owner's own routing (a click it took
    /// itself), its source keeping the folds: the rows slide all the same once it lists them.
    pub fn folding<S: TreeSource<Key = K> + ?Sized>(&mut self, key: K, source: &S) {
        self.follow(source);
        self.fold_by_source(&ListEvent::Toggled(key), source);
    }

    /// A fold the event says, by a source keeping its folds (`TreeSource::open`): the rows'
    /// keys kept, to slide from once it lists them again (only then: a fold is rare, the
    /// rows' keys walked once for it).
    fn fold_by_source<S: TreeSource<Key = K> + ?Sized>(
        &mut self,
        event: &ListEvent<K>,
        source: &S,
    ) {
        let ListEvent::Toggled(key) = event else { return };
        let Some(at) = self.shown.iter().position(|&i| source.is_key(i, key)) else { return };
        let i = self.shown[at];
        let Some(open) = source.open(i) else { return };
        let rows = self.shown.iter().map(|&j| source.key(j)).collect();
        self.fold_from = Some(SourceFold { folder: key.clone(), open, rows });
        // Closing: the rows it holds, kept (the source lists them no more) to slide back.
        let depth = source.depth(i);
        self.closing = match open {
            true => {
                let inside = self.shown[at + 1..].iter().take_while(|&&j| source.depth(j) > depth);
                inside.take(self.list.ghost_room()).map(|&j| self.ghost(source, j)).collect()
            }
            false => Vec::new(),
        };
    }

    /// Node `i` as drawn now, kept (a row going away while it slides).
    fn ghost<S: TreeSource<Key = K> + ?Sized>(&self, source: &S, i: usize) -> Ghost<K> {
        let key = source.key(i);
        let folder = source
            .is_folder(i)
            .then(|| source.open(i).unwrap_or_else(|| !self.folded.contains(&key)));
        Ghost::of(key, &source.row(i), (source.depth(i), folder))
    }

    /// A fold the event says (a folder clicked, → / ←, ↵ on a folder): done here.
    fn folded_by(&mut self, event: &ListEvent<K>) {
        // Filtered, every folder shown stays open.
        if let ListEvent::Toggled(key) = event
            && self.filter.is_empty()
        {
            self.toggle(key.clone());
        }
    }
}

/// A fold its source does itself, waiting for the source to list it.
#[derive(Debug)]
struct SourceFold<K> {
    folder: K,
    /// Whether the folder was open before.
    open: bool,
    /// The rows shown before (their keys).
    rows: Vec<K>,
}

/// Whether the source now lists `fold`'s folder the other way (gone counts: it moved).
fn source_folded<K, S: TreeSource<Key = K> + ?Sized>(source: &S, fold: &SourceFold<K>) -> bool {
    let at = (0..source.len()).find(|&i| source.is_key(i, &fold.folder));
    at.and_then(|i| source.open(i)).is_none_or(|open| open != fold.open)
}

#[cfg(test)]
#[path = "../tests/unit/tree_view.rs"]
mod tests;
