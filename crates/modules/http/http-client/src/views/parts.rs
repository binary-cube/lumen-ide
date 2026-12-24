//! What the views' parts share here: the keys given to the first part that takes them.

use ui_components::control::{Control, Controls};

/// The room inside the client's views from their edges (logical pixels): a bar's text, a
/// tab's content, a footer's.
pub(crate) const PAD: f32 = 14.0;
/// A table's cell (a header, a variable; logical pixels): its inset in its row, between the
/// name's cell and the value's.
pub(crate) const CELL_INSET: f32 = 1.0;
pub(crate) const CELL_GAP: f32 = 6.0;

/// The keys to the first part that takes them (a list open over a field, a name being typed
/// over a table), else to none.
pub(crate) fn keys_to_first(controls: &mut Controls, parts: &mut [&mut dyn Control]) {
    let first = parts.iter().position(|c| c.focusable());
    controls.focus(parts, first);
}
