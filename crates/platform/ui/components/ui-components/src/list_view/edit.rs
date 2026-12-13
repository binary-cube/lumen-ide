//! A row's label edited in its place (a rename): the list keeps the field (`ui_kit::TextInput`,
//! the shared field's look) and draws it where the label was; while it's open the keys and
//! the text typed are its, ↵ gives the name typed ([`ListEvent::Renamed`]: the owner checks
//! it and does the rename), Esc gives it up. A press elsewhere, a drag or the keyboard going
//! elsewhere keep the name as ↵ would, for the owner to take ([`ListView::take_left_edit`]);
//! an empty one is given up. A new row is named the same way ([`ListView::begin_new`]): an empty row with
//! the field opens in its place — under its folder, the rows after it moved down by one —,
//! ↵ gives the name typed ([`ListEvent::Created`]: the owner checks it and makes it). A name
//! the owner refuses shows its field in the danger color and why in a tip under it, the
//! writing going on ([`ListView::set_edit_error`]).

use std::hash::Hash;

use ui_kit::TextInput;

use super::{ListEvent, ListSource, ListView, RowIcon, Shape};
use crate::ViewerKey;

/// A new row named in its place: under which folder (`None`: the top level, first after the
/// pinned rows), whether it's a folder, its icon, what its empty field says (`New file`).
#[derive(Debug, Clone, PartialEq)]
pub struct NewItem<K> {
    pub under: Option<K>,
    pub folder: bool,
    pub icon: RowIcon<'static>,
    pub hint: String,
}

/// What the field names: a row's label, or a new row (and where it goes among the rows
/// shown — its place and depth —, for the rows' stamp it was found for).
#[derive(Debug, Clone)]
pub(crate) enum Edited<K> {
    Label(K),
    New(NewItem<K>, Option<(u64, (usize, usize))>),
}

/// What a key did while a row's label is edited.
#[derive(Debug, Clone, PartialEq)]
pub enum EditKey<K> {
    /// Not the field's (nothing is edited, or a key it doesn't use).
    Ignored,
    /// The field took it (a caret moved, a letter deleted, Esc gave it up).
    Taken,
    /// ↵: the name typed, for its owner to check and apply.
    Done(ListEvent<K>),
}

impl<K: Clone + Eq + Hash> ListView<K> {
    /// Row `key`'s label edited from `text` (all of it selected: typing replaces it).
    pub fn begin_edit(&mut self, key: K, text: &str) {
        let mut field = TextInput::new(text);
        field.select_all();
        self.begin_edit_with(key, field);
    }

    /// Row `key`'s label edited in `field`, as its owner prepared it (a file's name with only
    /// its stem selected).
    pub fn begin_edit_with(&mut self, key: K, field: TextInput) {
        self.editing = Some(Edited::Label(key));
        self.field = Some(field);
        self.edit_error = None;
    }

    /// The name typed refused, and why (`Some`: its field in the danger color, the reason in a
    /// tip under it while it's so, the keys still the field's), or fine again (`None`).
    pub fn set_edit_error(&mut self, why: Option<String>) {
        self.edit_error = why;
    }

    /// Why the name typed was refused (`None`: it wasn't).
    pub fn edit_error(&self) -> Option<&str> {
        self.edit_error.as_deref()
    }

    /// A new row named in its place (see [`NewItem`]; a tree opens its folder first:
    /// `TreeView::begin_new`), scrolled into view at the next paint.
    pub fn begin_new(&mut self, item: NewItem<K>) {
        self.editing = Some(Edited::New(item, None));
        self.field = Some(TextInput::new(""));
        self.edit_error = None;
        self.revealing_new = true;
    }

    /// The new row being named, if one is.
    pub fn new_item(&self) -> Option<&NewItem<K>> {
        match &self.editing {
            Some(Edited::New(item, _)) => Some(item),
            _ => None,
        }
    }

    /// The label of the row whose key `is` says is being edited.
    pub(crate) fn renaming(&self, is: &dyn Fn(&K) -> bool) -> bool {
        matches!(&self.editing, Some(Edited::Label(k)) if is(k))
    }

    /// Where the new row goes among `shape`'s rows (its place and depth): after its folder,
    /// one deeper; first after the pinned rows at the top level, or when its folder isn't
    /// shown. Looked for again only when the rows shown change.
    pub(crate) fn new_slot<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (source, shape): (&S, &dyn Shape),
    ) -> Option<(usize, usize)> {
        let pinned = self.pinned;
        let Some(Edited::New(item, found)) = &mut self.editing else { return None };
        if let Some((stamp, slot)) = *found
            && stamp == shape.stamp()
        {
            return Some(slot);
        }
        let folder = item
            .under
            .as_ref()
            .and_then(|under| (0..shape.len()).find(|&n| source.is_key(shape.source(n), under)));
        let slot = folder.map_or((pinned, 0), |n| (n + 1, shape.depth(n) + 1));
        *found = Some((shape.stamp(), slot));
        Some(slot)
    }

    /// A label is being edited.
    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    /// The row whose label is edited.
    pub fn edited(&self) -> Option<&K> {
        match &self.editing {
            Some(Edited::Label(key)) => Some(key),
            _ => None,
        }
    }

    /// The edit given up (nothing renamed, nothing made).
    pub fn cancel_edit(&mut self) {
        self.editing = None;
        self.field = None;
        self.edit_error = None;
        self.revealing_new = false;
    }

    /// The edit finished as ↵ finishes it: the name typed (trimmed), the field closed.
    /// `None`: nothing was edited.
    pub fn finish_edit(&mut self) -> Option<ListEvent<K>> {
        let name = self.field.take()?.text().trim().to_owned();
        let edited = self.editing.take()?;
        self.edit_error = None;
        self.revealing_new = false;
        Some(match edited {
            Edited::Label(key) => ListEvent::Renamed { key, name },
            Edited::New(NewItem { under, folder, .. }, _) => {
                ListEvent::Created { under, name, folder }
            }
        })
    }

    /// The edit left by a press elsewhere, a drag or the keyboard going elsewhere: its name
    /// kept as ↵ would ([`Self::take_left_edit`]), an empty one given up.
    pub fn leave_edit(&mut self) {
        let kept = self.finish_edit().filter(|event| match event {
            ListEvent::Renamed { name, .. } | ListEvent::Created { name, .. } => !name.is_empty(),
            _ => false,
        });
        if kept.is_some() {
            self.left_edit = kept;
        }
    }

    /// The name kept when the edit was left ([`Self::leave_edit`]), for its owner to check
    /// and apply as it does ↵'s.
    pub fn take_left_edit(&mut self) -> Option<ListEvent<K>> {
        self.left_edit.take()
    }

    /// Text typed while editing (its first line: a name has one). `false`: nothing edited.
    pub fn edit_text(&mut self, text: &str) -> bool {
        let Some(field) = self.field.as_mut() else { return false };
        field.insert(text.lines().next().unwrap_or_default());
        true
    }

    /// A key while editing (see [`EditKey`]).
    pub fn edit_key(&mut self, key: ViewerKey) -> EditKey<K> {
        let Some(field) = self.field.as_mut() else { return EditKey::Ignored };
        match key {
            ViewerKey::Escape => self.cancel_edit(),
            ViewerKey::Enter => {
                return self.finish_edit().map_or(EditKey::Ignored, EditKey::Done);
            }
            ViewerKey::Backspace => field.backspace(false),
            ViewerKey::Delete => field.delete(),
            ViewerKey::Left => field.move_left(false, false),
            ViewerKey::Right => field.move_right(false, false),
            ViewerKey::Home => field.home(false),
            ViewerKey::End => field.end(false),
            _ => return EditKey::Ignored,
        }
        EditKey::Taken
    }

    /// The field being edited (its edit commands: ⌘A, copy, paste).
    pub fn field_mut(&mut self) -> Option<&mut TextInput> {
        self.field.as_mut()
    }

    /// The field being edited, read.
    pub fn field(&self) -> Option<&TextInput> {
        self.field.as_ref()
    }
}
