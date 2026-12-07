//! The list's scrollbar as its owner reaches it: under the mouse, held, pressed (its thumb
//! taken or the track jumped to), dragged, let go.

use std::hash::Hash;

use kernel::Point;

use super::ListView;

impl<K: Clone + Eq + Hash> ListView<K> {
    /// Its scrollbar is under `p`.
    pub fn on_bar(&self, p: Point) -> bool {
        self.bar.contains(p)
    }

    /// Its scrollbar's thumb is held (its cursor stays the bar's wherever the mouse goes).
    pub fn holds_bar(&self) -> bool {
        self.bar.is_dragging()
    }

    /// A press on its scrollbar: `true` if the bar took it.
    pub fn press_bar(&mut self, p: Point) -> bool {
        match self.bar.press(p) {
            Some(offset) => {
                self.scroll = offset;
                true
            }
            None => false,
        }
    }

    /// Its scrollbar held: dragged to `p`. `None`: the bar isn't held.
    pub fn drag_bar(&mut self, p: Point) -> Option<bool> {
        if !self.bar.is_dragging() {
            return None;
        }
        let offset = self.bar.drag(p)?;
        Some(std::mem::replace(&mut self.scroll, offset) != offset)
    }

    /// The mouse released: `true` if its scrollbar was held.
    pub fn release_bar(&mut self) -> bool {
        self.bar.release()
    }
}
