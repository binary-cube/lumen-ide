//! The step's lists as parts of the view (steps 2 and 3): where their rows go in the step
//! (it scrolls them with the rest), drawn by the shared list and tree, their clicks and keys
//! made into the wizard's messages, the chosen row kept in view as the keys move it.

use super::rows::{LISTING_ROW, ListingRows, RowColors, TREE_ROW, TreeRows};
use super::*;
use ui_components::list_view::ListEvent;

/// Where the step's list is: its rows' whole rect as laid out in the step (scrolled), the
/// part of it shown (in the step's body), and the body.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct ListPlace {
    pub(super) rows: Rect,
    pub(super) shown: Rect,
    pub(super) body: Rect,
}

/// The listing's source, from the view's fields (so its list can be borrowed beside it).
fn listing<'a>(model: &'a Wizard, colors: &'a RowColors) -> ListingRows<'a> {
    let generation = model.listing.stamp().get();
    ListingRows { entries: model.listing.get(), generation, colors }
}

/// The tree's source: its rows change with the tree and with what's left out.
fn tree<'a>(model: &'a Wizard, colors: &'a RowColors) -> TreeRows<'a> {
    let generation =
        model.tree.stamp().get().wrapping_mul(1 << 32).wrapping_add(model.excluded.stamp().get());
    TreeRows { model, generation, colors }
}

impl ConnectView {
    /// The step's list (2, 3) has room for `count` rows from `top`, `x0` wide `width`: the
    /// rows' height, laid out (drawn after the step, see [`Self::paint_list`]).
    pub(super) fn place_list(&mut self, (x0, top, width): (f32, f32, f32), count: usize) -> f32 {
        let row = if self.step() == Step::Folder { LISTING_ROW } else { TREE_ROW };
        let pitch = (row * self.scale).round();
        let height = count as f32 * pitch;
        self.list_place.rows = Rect::new((x0, top), (width, height));
        height
    }

    /// The step's list drawn where it was placed, in the part of the body it shows in, the
    /// rows above the body scrolled away.
    pub(super) fn paint_list(&mut self, pen: &mut ui_components::ds::ScenePen<'_, '_>, body: Rect) {
        let p = pen.ds.palette;
        // Made again only when what they hold changed (a few colors, two icons compared).
        let colors = RowColors::of(p, (pen.icons.id("file"), pen.icons.id("chevron-right")));
        if colors != self.colors {
            self.colors = colors;
        }
        let place = &mut self.list_place;
        place.body = body;
        place.shown = place.rows.intersect(&body).unwrap_or_default();
        let (rows, shown) = (place.rows, place.shown);
        let offset = (shown.min_y() - rows.min_y()).max(0.0);
        if shown.size.height <= 0.0 {
            return;
        }
        let focused = self.on_list && self.has_keys;
        let Self { lists, wizard, colors, .. } = self;
        let model = wizard.model();
        match *model.step.get() {
            Step::Folder => {
                lists.listing.cursor_mut().follow_focus(focused);
                lists.listing.scroll_to(offset);
                lists.listing.paint(pen, (shown, &listing(model, colors)));
            }
            Step::Contents => {
                lists.tree.list_mut().cursor_mut().follow_focus(focused);
                lists.tree.list_mut().scroll_to(offset);
                lists.tree.paint(pen, (shown, &tree(model, colors)));
            }
            Step::Connection => {}
        }
    }

    /// The step's list is under `p` (the part of it shown).
    pub(super) fn on_rows(&self, p: Point) -> bool {
        // The folders suggested open over the rows: theirs, not the rows'.
        let suggested = matches!(self.hit(p), Some(Hit::Suggestion(_)));
        self.step() != Step::Connection && self.list_place.shown.contains(p) && !suggested
    }

    /// A click on the step's rows at `p` does something: a folder of the listing goes into it
    /// (a file is only chosen), every row of the tree ticks or folds.
    pub(super) fn rows_act_at(&self, p: Point) -> bool {
        let model = self.wizard.model();
        match *model.step.get() {
            Step::Folder => self
                .lists
                .listing
                .key_at(p, &listing(model, &self.colors))
                .is_some_and(|path| self.is_folder_entry(&path)),
            _ => true,
        }
    }

    /// A click on the step's list: the keys on it; a folder of the listing gone into, the
    /// tree's checkbox (or a file's row) ticked, its folder opened or closed.
    pub(super) fn click_rows(&mut self, p: Point) {
        self.on_list = true;
        let Self { lists, wizard, colors, .. } = self;
        let model = wizard.model();
        let event = match *model.step.get() {
            Step::Folder => lists.listing.click(p, &listing(model, colors)),
            Step::Contents => lists.tree.click(p, &tree(model, colors)),
            Step::Connection => None,
        };
        self.list_event(event);
    }

    /// The mouse at `p`: the row under it lit (none when it's off the list).
    pub(super) fn hover_rows(&mut self, p: Point) -> bool {
        let (on, step) = (self.on_rows(p), self.step());
        let lists = &mut self.lists;
        match (step, on) {
            (Step::Folder, true) => lists.listing.hover(p),
            (Step::Contents, true) => lists.tree.hover(p),
            _ => lists.listing.hover_out() | lists.tree.hover_out(),
        }
    }

    /// What a row asked, as the wizard's message.
    fn list_event(&mut self, event: Option<ListEvent<String>>) {
        match (self.step(), event) {
            (Step::Folder, Some(ListEvent::Opened(path))) => self.enter(&path),
            (Step::Contents, Some(ListEvent::Toggled(path))) => {
                if let Some(i) = self.node_index(&path) {
                    self.expand(i);
                }
            }
            // Its checkbox, or a file's row.
            (Step::Contents, Some(ListEvent::Checked(path) | ListEvent::Opened(path))) => {
                if let Some(i) = self.node_index(&path) {
                    self.toggle(i);
                }
            }
            (_, Some(ListEvent::Chosen(_))) => self.keep_chosen_in_view(),
            _ => {}
        }
    }

    /// The tree's row of `path`.
    fn node_index(&self, path: &str) -> Option<usize> {
        self.tree().iter().position(|n| n.path == path)
    }

    /// The listing's folder at `path` gone into (a file isn't).
    fn enter(&mut self, path: &str) {
        if let Some(entry) = self.listing().iter().find(|e| e.path == path && e.is_dir) {
            let dir = join(self.current(), entry.path.rsplit('/').next().unwrap_or(""));
            self.go(dir);
        }
    }

    /// The row chosen: the listing's entry or the tree's node.
    fn chosen_row(&self) -> Option<&String> {
        match self.step() {
            Step::Folder => self.lists.listing.chosen(),
            _ => self.lists.tree.list().chosen(),
        }
    }

    /// The chosen row brought into the step's view (the step scrolls, not the list).
    fn keep_chosen_in_view(&mut self) {
        let Some(key) = self.chosen_row().cloned() else { return };
        let n = match self.step() {
            Step::Folder => self.listing().iter().position(|e| e.path == key),
            _ => self.node_index(&key),
        };
        let Some(n) = n else { return };
        let ListPlace { rows, body, .. } = self.list_place;
        let row = if self.step() == Step::Folder { LISTING_ROW } else { TREE_ROW };
        let pitch = (row * self.scale).round();
        let top = rows.min_y() + n as f32 * pitch;
        let below = top + pitch - body.max_y();
        let above = body.min_y() - top;
        if above > 0.0 {
            self.scroll = (self.scroll - above).max(0.0);
        } else if below > 0.0 {
            // Not clamped here: rows listed since the last paint may reach past its end; the
            // next paint holds it to the step's height.
            self.scroll += below;
        }
    }

    /// A key while the step's list has them: ↑ ↓ (Home, End, pages) move; in the listing
    /// → / ↵ go into a folder (↵ elsewhere chooses this folder), ← / ⌫ back up; in the tree
    /// → / ← open and close, space ticks, ↵ connects (saves); Tab back to the fields, Esc
    /// stops or closes.
    pub(super) fn list_key(&mut self, key: ViewerKey) -> bool {
        let step = self.step();
        match key {
            ViewerKey::Tab => {
                self.on_list = false;
                self.focus(if step == Step::Folder { Field::Path } else { Field::Name });
            }
            ViewerKey::Escape if self.busy() => self.stop(),
            ViewerKey::Escape => self.action = Some(ViewerAction::Close),
            ViewerKey::Right | ViewerKey::Enter if step == Step::Folder => {
                match self.chosen_row().cloned().filter(|k| self.is_folder_entry(k)) {
                    Some(path) => self.enter(&path),
                    None if key == ViewerKey::Enter => self.choose(),
                    None => {}
                }
            }
            ViewerKey::Left | ViewerKey::Backspace if step == Step::Folder => {
                let up = parent(self.current());
                self.go(up);
            }
            ViewerKey::Enter if self.editing() => self.save(),
            ViewerKey::Enter => self.connect(),
            _ => {
                let Self { lists, wizard, colors, .. } = self;
                let model = wizard.model();
                let event = match step {
                    Step::Folder => lists.listing.key(key, &listing(model, colors)),
                    _ => lists.tree.key(key, &tree(model, colors)),
                };
                let taken = event.is_some();
                self.list_event(event);
                return taken || ui_components::row_keys::is_row_key(key);
            }
        }
        true
    }

    /// The listing's entry at `path` is a folder.
    fn is_folder_entry(&self, path: &str) -> bool {
        self.listing().iter().any(|e| e.path == path && e.is_dir)
    }

    /// Space on the tree: the chosen row ticked or not.
    pub(super) fn tick_chosen(&mut self) {
        let Some(i) = self.chosen_row().cloned().and_then(|k| self.node_index(&k)) else { return };
        self.toggle(i);
    }
}

/// The tree's source as it is now (tests).
#[cfg(test)]
pub(super) fn tree_rows(view: &ConnectView) -> TreeRows<'_> {
    tree(view.model(), &view.colors)
}
