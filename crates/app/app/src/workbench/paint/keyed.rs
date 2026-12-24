//! The one card whose content has the keyboard, outlined (the shared area ring): found in one
//! place from where the focus is ([`Workbench::keyed_card`]), drawn once per frame after
//! every area and under what floats over them. A new area of the window says its card here
//! (the match has no catch-all: one left out doesn't build); a module's panel needs nothing,
//! its dock's card is found as every other's.

use super::*;

/// The card having the keyboard and the part of it shown (a dock still opening shows part).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::workbench) struct KeyedCard {
    pub card: Rect,
    pub shown: Option<Rect>,
}

impl Workbench {
    /// The card whose content has the keyboard now; `None` while a window over everything
    /// takes the keys (a modal, a field over the editor) or the area isn't shown.
    pub(in crate::workbench) fn keyed_card(&self) -> Option<KeyedCard> {
        if self.keyboard_in_overlay() {
            return None;
        }
        match self.focus.owner {
            // The editor, or its find bar (in the editor's card).
            Focus::Editor | Focus::Find => Some(KeyedCard { card: self.card, shown: None }),
            Focus::Panel => {
                let card = self.tools.bottom_bounds;
                self.tool_window_shown().then(|| KeyedCard {
                    card,
                    shown: self.tools.reveal.clip(tools::reveal::Side::Bottom, card),
                })
            }
            Focus::Side(dock) => {
                let side = self.tools.side_on(dock)?;
                let shown =
                    reveal_side(dock).and_then(|from| self.tools.reveal.clip(from, side.bounds));
                Some(KeyedCard { card: side.bounds, shown })
            }
        }
    }

    /// The card having the keyboard outlined, finely, in the theme's accent (the shared area
    /// ring), over its border; only its part shown while its dock opens.
    pub(super) fn paint_keyed_card(&self, scene: &mut Scene) {
        let Some(KeyedCard { card, shown }) = self.keyed_card() else { return };
        let ds = ui_workbench::ds::Ctx::new(&self.palette, self.scale);
        let radius = (CARD_RADIUS * self.scale).round();
        let layer = scene.push_layer(shown);
        ui_workbench::ds::FocusRing::AREA.paint((layer, &ds), card, radius);
    }
}

/// The side a dock's panel opens from (its reveal's); `None`: a dock with no panel (the top
/// bar's commands). Every dock named: a new one says how it opens.
pub(super) fn reveal_side(dock: ui_workbench::Dock) -> Option<tools::reveal::Side> {
    match dock {
        ui_workbench::Dock::Left => Some(tools::reveal::Side::Left),
        ui_workbench::Dock::Bottom => Some(tools::reveal::Side::Bottom),
        ui_workbench::Dock::Right => Some(tools::reveal::Side::Right),
        ui_workbench::Dock::Top => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/paint/keyed.rs"]
mod tests;
