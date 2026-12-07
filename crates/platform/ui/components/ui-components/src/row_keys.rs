//! Moving through rows with the keys, as every list and tree does: ↑ ↓, Home / End, Page Up /
//! Down, → opening a folder (or going into it), ← closing it (or going up to its parent), ↵
//! opening the row, and letters jumping to the row whose name starts with them. A strategy
//! over any rows ([`Rows`]: how many, their depth, which are folders and open, their names):
//! it says the step ([`Step`]); the area does it (selects, opens, reads a folder). What an
//! area keeps for its keys is one [`Cursor`] (the row chosen, whether it has the keyboard,
//! the keyboard handed on after ↵, the chosen row's highlight), and [`scrolled_to`] shows a
//! row; the letters typed a moment ago are a [`TypeAhead`].

use std::time::{Duration, Instant};

use crate::viewer::ViewerKey;

/// What the keys need to know of the rows shown, top to bottom.
pub trait Rows {
    fn len(&self) -> usize;
    /// How deep row `i` is (0 for a list's rows, a tree's top level).
    fn depth(&self, i: usize) -> usize;
    /// Row `i` is a folder (something that opens), and whether it's open; `None`: a leaf.
    fn folder(&self, i: usize) -> Option<bool>;
    /// Row `i`'s name, for the letters typed.
    fn name(&self, i: usize) -> &str;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Row `i` can be chosen (`false`: a title between rows, passed over by the keys).
    fn selectable(&self, _i: usize) -> bool {
        true
    }
}

/// The nearest row that can be chosen from `from` going down (`down`) or up, `from` itself
/// included; `None`: none that way.
fn landing(rows: &dyn Rows, from: usize, down: bool) -> Option<usize> {
    let len = rows.len();
    if down {
        (from..len).find(|&j| rows.selectable(j))
    } else {
        (0..=from.min(len.checked_sub(1)?)).rev().find(|&j| rows.selectable(j))
    }
}

/// A plain list of `n` rows (none deeper, none opening, no names to type): what a list
/// without a tree gives the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct List(pub usize);

impl Rows for List {
    fn len(&self) -> usize {
        self.0
    }

    fn depth(&self, _: usize) -> usize {
        0
    }

    fn folder(&self, _: usize) -> Option<bool> {
        None
    }

    fn name(&self, _: usize) -> &str {
        ""
    }
}

/// What a key does on the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Row `i` chosen (and scrolled to).
    Select(usize),
    /// Folder `i` opened.
    Unfold(usize),
    /// Folder `i` closed.
    Fold(usize),
    /// Row `i` opened (↵): a file into the editor, a folder opened or closed — the area's
    /// meaning.
    Open(usize),
}

/// Where the keys start from: the row chosen now (`None`: none) and how many rows a page holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At {
    pub current: Option<usize>,
    pub page: usize,
}

/// The step `key` takes on `rows` from `at` (`None`: nothing to do, the key left to others).
pub fn step(key: ViewerKey, at: At, rows: &dyn Rows) -> Option<Step> {
    let len = rows.len();
    if len == 0 {
        return None;
    }
    let last = len - 1;
    let Some(i) = at.current.filter(|i| *i < len) else {
        // Nothing chosen: a key that moves chooses the first row (End the last).
        return match key {
            ViewerKey::End => landing(rows, last, false).map(Step::Select),
            ViewerKey::Up
            | ViewerKey::Down
            | ViewerKey::Home
            | ViewerKey::PageUp
            | ViewerKey::PageDown
            | ViewerKey::Right => landing(rows, 0, true).map(Step::Select),
            _ => None,
        };
    };
    let page = at.page.max(1);
    // The row reached, passing over the titles: on the way first, else back towards `i`.
    let to = |j: Option<usize>| j.filter(|&j| j != i).map(Step::Select);
    let paged = |j: usize, down: bool| {
        landing(rows, j, down).filter(|&k| (k > i) == down).or_else(|| landing(rows, j, !down))
    };
    match key {
        ViewerKey::Up => to(i.checked_sub(1).and_then(|j| landing(rows, j, false))),
        ViewerKey::Down => to(landing(rows, (i + 1).min(last), true)),
        ViewerKey::Home => to(landing(rows, 0, true)),
        ViewerKey::End => to(landing(rows, last, false)),
        ViewerKey::PageUp => to(paged(i.saturating_sub(page), false)),
        ViewerKey::PageDown => to(paged(i.saturating_add(page).min(last), true)),
        ViewerKey::Right => match rows.folder(i) {
            Some(false) => Some(Step::Unfold(i)),
            // Open: into its first child, if it has one shown.
            Some(true) if i < last && rows.depth(i + 1) > rows.depth(i) => {
                Some(Step::Select(i + 1))
            }
            _ => None,
        },
        ViewerKey::Left => match rows.folder(i) {
            Some(true) => Some(Step::Fold(i)),
            _ => parent(rows, i).filter(|&j| rows.selectable(j)).map(Step::Select),
        },
        ViewerKey::Enter => Some(Step::Open(i)),
        _ => None,
    }
}

/// Tab (or ⇧Tab) in an area with a field above its rows: the keys go from one to the other.
/// `Some(to_field)` — whether the field takes them now; `None`: not Tab.
pub fn tab_between(key: ViewerKey, field_has_keys: bool) -> Option<bool> {
    (key == ViewerKey::Tab).then_some(!field_has_keys)
}

/// `key` is one that moves through rows (not ↵): an area with the keys takes it even where it
/// has nothing to do (↓ on the last row), so it never reaches what's behind the area.
pub fn is_row_key(key: ViewerKey) -> bool {
    matches!(
        key,
        ViewerKey::Up
            | ViewerKey::Down
            | ViewerKey::Home
            | ViewerKey::End
            | ViewerKey::PageUp
            | ViewerKey::PageDown
            | ViewerKey::Left
            | ViewerKey::Right
    )
}

/// The row holding row `i` (the nearest above it, less deep); `None` at the top level.
fn parent(rows: &dyn Rows, i: usize) -> Option<usize> {
    let depth = rows.depth(i);
    (depth > 0).then(|| (0..i).rev().find(|j| rows.depth(*j) < depth)).flatten()
}

/// How long the letters typed are kept together (a pause starts a new name).
pub const TYPE_AHEAD_PAUSE: Duration = Duration::from_millis(900);

/// The letters typed on the rows a moment ago: they jump to the next row whose name starts
/// with them (case aside); the same letter again goes on to the next such row.
#[derive(Debug, Clone, Default)]
pub struct TypeAhead {
    typed: String,
    at: Option<Instant>,
}

impl TypeAhead {
    /// `text` typed at `now` from row `current`: the row to choose (`None`: none matches).
    pub fn typed(
        &mut self,
        text: &str,
        (current, now): (Option<usize>, Instant),
        rows: &dyn Rows,
    ) -> Option<usize> {
        if text.chars().any(char::is_control) {
            return None;
        }
        // A pause starts a new name; a name never starts with a space.
        let fresh = self.at.is_none_or(|at| now.saturating_duration_since(at) > TYPE_AHEAD_PAUSE);
        if fresh {
            self.typed.clear();
        }
        if self.typed.is_empty() && text.trim().is_empty() {
            return None;
        }
        self.at = Some(now);
        self.typed.push_str(&text.to_lowercase());
        let len = rows.len();
        if len == 0 {
            return None;
        }
        // One letter repeated: the next row starting with it; else the name as typed, from the
        // current row (it may still match).
        let mut letters = self.typed.chars();
        let first = letters.next()?;
        let repeated = letters.all(|c| c == first);
        let (wanted, from) = match (repeated, current) {
            (true, Some(i)) => (first.to_string(), i + 1),
            (_, Some(i)) => (self.typed.clone(), i),
            (_, None) => (self.typed.clone(), 0),
        };
        (0..len)
            .map(|k| (from + k) % len)
            .find(|j| rows.selectable(*j) && rows.name(*j).to_lowercase().starts_with(&wanted))
    }

    /// What was typed is let go (the keyboard went elsewhere, a row clicked).
    pub fn reset(&mut self) {
        self.typed.clear();
        self.at = None;
    }
}

/// What an area keeps for its keys: the row chosen (by a key of the area's: its place, a
/// path), whether its rows have the keyboard (clicked into; given up when it goes elsewhere),
/// and whether the keyboard goes on after the row opened (a file into the editor, a session
/// into its terminal).
#[derive(Debug, Clone)]
pub struct Cursor<K> {
    chosen: Option<K>,
    keyed: bool,
    hand_over: bool,
}

impl<K> Default for Cursor<K> {
    fn default() -> Self {
        Self { chosen: None, keyed: false, hand_over: false }
    }
}

impl<K: PartialEq> Cursor<K> {
    /// The row chosen, if any.
    pub fn chosen(&self) -> Option<&K> {
        self.chosen.as_ref()
    }

    /// A row clicked: chosen, its area having the keys.
    pub fn click(&mut self, row: K) {
        self.chosen = Some(row);
        self.keyed = true;
    }

    /// No row chosen any more (the one it was is gone).
    pub fn forget(&mut self) {
        self.chosen = None;
    }

    /// A row chosen by the keys.
    pub fn choose(&mut self, row: K) {
        self.chosen = Some(row);
    }

    /// The keys given to its rows without a click (Tab from its field, a key reaching them:
    /// the app sends keys only to what has the keyboard).
    pub fn take_keys(&mut self) {
        self.keyed = true;
    }

    /// Whether its area has the keyboard, as the app says it at each paint
    /// (`ViewerPaint::focused`): the one word that's always right, however the keyboard came
    /// or went (a click on its header, a tab opened and the keyboard back).
    pub fn follow_focus(&mut self, focused: bool) {
        self.keyed = focused;
    }

    /// Its rows have the keyboard.
    pub fn keyed(&self) -> bool {
        self.keyed
    }

    /// The keyboard went elsewhere: its rows take no key (the row stays chosen, in grey).
    pub fn focus_lost(&mut self) {
        self.keyed = false;
    }

    /// A row opened from the keys: the keyboard goes on to what it opened.
    pub fn hand_over(&mut self) {
        self.hand_over = true;
    }

    /// The row opened gave nothing the keyboard (more rows read, nothing there to open): its
    /// area keeps it, whatever [`Self::hand_over`] said.
    pub fn keep_keys(&mut self) {
        self.hand_over = false;
    }

    /// After its action, whether its area keeps the keyboard (its `keeps_keyboard`): not once
    /// after [`Self::hand_over`].
    pub fn keeps_keyboard(&mut self) -> bool {
        !std::mem::take(&mut self.hand_over)
    }

    /// Row `row`'s highlight when it's the one chosen: the accent while the area has the
    /// keys, grey otherwise; `None` for any other row.
    pub fn highlight(&self, row: &K) -> Option<crate::ds::RowHighlight> {
        self.highlight_where(|k| k == row)
    }

    /// The highlight of the row whose key `is` says, if it's the one chosen: compared
    /// without making the row's key.
    pub fn highlight_where(&self, is: impl Fn(&K) -> bool) -> Option<crate::ds::RowHighlight> {
        self.chosen
            .as_ref()
            .is_some_and(is)
            .then(|| crate::ds::RowHighlight::new(true, false).inactive(!self.keyed))
    }
}

/// The scroll that shows a row whole, moving as little as it can: the row at `top`, `height`
/// tall (both from the content's top), in a view `view` tall scrolled by `scroll`, at most
/// `max`.
pub fn scrolled_to((top, height): (f32, f32), (scroll, view, max): (f32, f32, f32)) -> f32 {
    let scroll = if top < scroll {
        top
    } else if top + height > scroll + view {
        top + height - view
    } else {
        scroll
    };
    scroll.clamp(0.0, max.max(0.0))
}

#[cfg(test)]
#[path = "../tests/unit/row_keys.rs"]
mod tests;
