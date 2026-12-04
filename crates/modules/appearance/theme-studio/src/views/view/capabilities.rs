//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Selecting for Studio {
    /// ⌘C: what's selected in the search while it has the keys.
    fn selected_text(&self) -> Option<String> {
        let query: &dyn Control = &self.query;
        self.controls.selected_text_with(|i| (i == QUERY).then_some(query))
    }
}

impl ui_components::Placed for Studio {
    /// In the background, the preview's effects stand still (back in front, they move on).
    fn set_window_focused(&mut self, focused: bool) {
        self.window_away = !focused;
    }
}

impl ui_components::Upkeep for Studio {
    /// A part fading (the scrollbar): a frame when it next changes.
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }

    /// Its effects move (the preview's, a gallery thumbnail under the mouse): frames come at
    /// a loader's pace (20 a second) while they do, none once the user is idle or chose
    /// still.
    fn is_loading(&self) -> bool {
        self.animating()
    }

    /// What it holds besides its draft: the effects' painters (their art leaves for the GPU).
    fn purge(&mut self) {
        self.live = None;
        self.gallery_painters.clear();
    }
}

impl ui_components::InTab for Studio {
    /// Split into another group: the other one starts from the same themes (a draft of its
    /// own).
    fn mirror_data(&self) -> Option<Box<dyn std::any::Any>> {
        self.input().clone().map(|i| Box::new(i) as Box<dyn std::any::Any>)
    }
}

impl ui_components::TextEditing for Studio {
    fn wants_text(&self) -> bool {
        self.editing_name() || self.editing_query() || self.picker.is_open()
    }

    fn text_input(&mut self, typed: &str) -> bool {
        let took = self.with_controls(|c, parts| c.text(parts, typed));
        self.follow_keys();
        took.is_some()
    }

    fn edit_key(&mut self, key: ViewerKey) -> bool {
        self.edit_key_with(key, KeyReach::default())
    }

    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        // Tab isn't the studio's (no part moves on with it).
        if key == ViewerKey::Tab {
            return false;
        }
        // The part with the keys: the picker, a field, the slider pressed last.
        if let Some(part) = self.with_controls(|c, parts| c.key(parts, key, reach)) {
            if part == SLIDERS {
                return self.follow_slider();
            }
            self.follow_keys();
            return true;
        }
        if key != ViewerKey::Escape {
            return false;
        }
        if self.gallery_open {
            self.close_gallery();
            return true;
        }
        // The slider pressed last lets go of the keys.
        if self.focused_part() == Some(SLIDERS) {
            self.focus_part(None);
            return true;
        }
        false
    }
}
