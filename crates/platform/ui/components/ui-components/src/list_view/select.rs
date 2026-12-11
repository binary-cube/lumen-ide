//! Rows chosen by a click, and several at once where its owner asks for it
//! (`ListLook::multi`): ⌘ / Ctrl+click adds a row to the ones chosen or takes it out, ⇧+click
//! chooses the run from the last row clicked (the anchor) to this one, in the order shown. The
//! row chosen last stays the keys' one (`row_keys::Cursor`); the others are kept by key (they
//! survive a listing, a sort, a fold) and drawn with the same fill. A plain click, a key moving
//! the choice or letters jumping to a name leave only one chosen.

use std::collections::HashSet;
use std::hash::Hash;

use kernel::Point;

use super::{ListEvent, ListSource, ListView, RowKind, Shape};
use crate::viewer::PressMods;

/// The rows chosen besides the keys' one, and where a ⇧+click's run starts.
#[derive(Debug)]
pub(crate) struct Selection<K> {
    pub(crate) also: HashSet<K>,
    anchor: Option<K>,
}

impl<K> Default for Selection<K> {
    fn default() -> Self {
        Self { also: HashSet::new(), anchor: None }
    }
}

impl<K: Clone + Eq + Hash> ListView<K> {
    /// A click on `p` with `mods` held: the row there chosen (with others, see the module's
    /// doc); a plain one opens it (a leaf) or folds it (a folder: the event says it, the tree
    /// folds it). `None`: no row there.
    pub(crate) fn click_in<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (p, mods): (Point, PressMods),
        (source, shape): (&S, &dyn Shape),
    ) -> Option<ListEvent<K>> {
        // A press elsewhere leaves an edit (the name kept, as ↵ would).
        self.leave_edit();
        let n = self.shown_in(p, shape)?;
        let kind = source.row(shape.source(n)).kind;
        let key = source.key(shape.source(n));
        // A title's action (a section's "New group") is its owner's, found with
        // `decoration_at`: the click neither folds nor chooses the title.
        if kind == RowKind::Header && self.decoration_at(p).is_some_and(|(at, ..)| at == n) {
            return None;
        }
        // A title that folds, chosen as a row is (`HeaderLook::chosen`): a click folds it.
        if kind == RowKind::Header && self.look.headers.chosen && shape.folder(n).is_some() {
            self.only(key.clone());
            self.cursor.click(key.clone());
            return Some(ListEvent::Toggled(key));
        }
        if kind != RowKind::Item {
            return None;
        }
        // Its checkbox: ticked by its owner, nothing chosen.
        if self.check_at(p).is_some_and(|(at, _)| at == n) {
            return Some(ListEvent::Checked(key));
        }
        if self.look.multi && mods.shift {
            self.choose_run(n, (source, shape));
            return Some(ListEvent::Chosen(key));
        }
        if self.look.multi && mods.primary {
            self.choose_also(key.clone());
            return Some(ListEvent::Chosen(key));
        }
        if shape.folder(n).is_some() && self.look.fold_by_chevron && !self.on_chevron(p, n, shape) {
            self.only(key.clone());
            self.cursor.click(key.clone());
            return Some(ListEvent::Chosen(key));
        }
        self.only(key.clone());
        self.cursor.click(key.clone());
        Some(match shape.folder(n) {
            Some(_) => ListEvent::Toggled(key),
            None => ListEvent::Opened(key),
        })
    }

    /// `p` is on the chevron of the row shown `n`th (a little room around it, the row's
    /// height), as laid out last.
    fn on_chevron(&self, p: Point, n: usize, shape: &dyn Shape) -> bool {
        let Some(layout) = self.layout else { return false };
        let room = layout.indent.min(4.0 * self.scale);
        let x = layout.x(self.bounds.min_x(), shape.depth(n));
        let chevron = layout.chevron_rect(x, 0.0);
        (chevron.min_x() - room..=chevron.max_x() + room).contains(&p.x)
    }

    /// Only `key` chosen from now on (the others let go), the start of a next run.
    pub(crate) fn only(&mut self, key: K) {
        self.select.also.clear();
        self.select.anchor = Some(key);
    }

    /// ⌘ / Ctrl+click on `key`: added to the rows chosen (the keys' one now), or taken out of
    /// them if it was one (the keys going to another chosen row; the last one stays).
    fn choose_also(&mut self, key: K) {
        let chosen = self.cursor.chosen().cloned();
        // A next run starts from it, taken out or added.
        self.select.anchor = Some(key.clone());
        if self.select.also.remove(&key) {
            return;
        }
        if chosen.as_ref() == Some(&key) {
            let Some(other) = self.select.also.iter().next().cloned() else { return };
            self.select.also.remove(&other);
            self.cursor.click(other);
            return;
        }
        if let Some(chosen) = chosen {
            self.select.also.insert(chosen);
        }
        self.cursor.click(key);
    }

    /// ⇧+click on the row shown `n`th: the rows from the anchor to it chosen (titles passed
    /// over), it the keys' one.
    fn choose_run<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        n: usize,
        (source, shape): (&S, &dyn Shape),
    ) {
        let key = source.key(shape.source(n));
        let anchor = self.select.anchor.clone().or_else(|| self.cursor.chosen().cloned());
        let from = anchor
            .and_then(|a| (0..shape.len()).find(|&j| source.is_key(shape.source(j), &a)))
            .unwrap_or(n);
        self.select.also.clear();
        for j in from.min(n)..=from.max(n) {
            let i = shape.source(j);
            if j != n && source.row(i).kind != RowKind::Header {
                self.select.also.insert(source.key(i));
            }
        }
        self.cursor.click(key);
    }

    /// Row `key` is among the rows chosen.
    pub fn is_selected(&self, key: &K) -> bool {
        self.cursor.chosen() == Some(key) || self.select.also.contains(key)
    }

    /// The rows chosen: the keys' one first, the others in no order (a row dragged among
    /// them drags them all, its owner moving what this gives).
    pub fn selection(&self) -> impl Iterator<Item = &K> {
        self.cursor.chosen().into_iter().chain(self.select.also.iter())
    }

    /// `keys` chosen besides the rows chosen already (⌘A over what's shown); with none
    /// chosen, the first becomes the keys' one.
    pub fn select_also(&mut self, keys: impl IntoIterator<Item = K>) {
        for key in keys {
            match self.cursor.chosen() {
                None => self.cursor.choose(key),
                Some(chosen) if *chosen == key => {}
                Some(_) => {
                    self.select.also.insert(key);
                }
            }
        }
    }

    /// Only the keys' row stays chosen (the others gone, deleted).
    pub fn clear_selection(&mut self) {
        self.select.also.clear();
    }
}
