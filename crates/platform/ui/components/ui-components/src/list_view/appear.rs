//! A list drawn faded: as a whole at its owner's opacity (a panel appearing around it), and
//! its rows one after another when a new list comes (each from transparent, the next a little
//! later). What's drawn is faded once drawn ([`render_api::Scene::fade_since`]), so no part
//! of a row needs to know.

use std::time::Instant;

use crate::anim::Stagger;
use render_api::{Scene, SceneMark};

/// How a list shows: its opacity and its rows' appearing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Appear {
    opacity: f32,
    rows_in: Stagger,
}

impl Default for Appear {
    fn default() -> Self {
        Self { opacity: 1.0, rows_in: Stagger::default() }
    }
}

impl<K: Clone + Eq + std::hash::Hash> super::ListView<K> {
    /// The list drawn at `opacity` (0–1) of its colors: its owner's own appearing.
    pub fn set_opacity(&mut self, opacity: f32) {
        self.appear.opacity = opacity.clamp(0.0, 1.0);
    }

    /// The rows shown appear one after another from `now` (a new list).
    pub fn appear_rows(&mut self, now: Instant) {
        self.appear.rows_in.start(now);
    }

    /// Some row is still appearing at `now` (frames wanted while it is).
    pub fn rows_appearing(&self, now: Instant) -> bool {
        self.appear.rows_in.animating(now)
    }

    /// What was drawn since `mark` faded: each row shown by how far it appeared (counted
    /// from the top), then all of it by the list's opacity.
    pub(crate) fn fade(&self, scene: &mut Scene, mark: SceneMark) {
        let now = kernel::time::now();
        if self.appear.rows_in.animating(now) {
            // Its own frames while its rows appear, whoever holds it.
            scene.want_frame(now, "list-rows");
            // Each row's place from the top among those drawn: the rows above it (the pinned
            // ones are drawn last but come first), counted in place, nothing allocated.
            for (r, n) in &self.drawn {
                let k = self.drawn.iter().filter(|(_, m)| m < n).count();
                scene.fade_band(mark, (r.min_y(), r.max_y()), self.appear.rows_in.value(k, now));
            }
        }
        scene.fade_since(mark, self.appear.opacity);
    }
}
