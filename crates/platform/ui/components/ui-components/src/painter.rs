//! What a screen part paints with — the text system, the scene, the theme's colors and the
//! icons — handed as one, instead of four arguments repeated by every `paint`. The pieces of a
//! view draw with [`crate::ds::Pen`] (one layer) or [`crate::ds::ScenePen`] (layers of their own).

use icons::Icons;
use render_api::Scene;
use text_layout::TextSystem;

use crate::Palette;

/// The tools to paint with (a frame's).
pub struct Painter<'a> {
    pub text: &'a mut TextSystem,
    pub scene: &'a mut Scene,
    pub palette: &'a Palette,
    pub icons: &'a Icons,
}

impl std::fmt::Debug for Painter<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painter").finish_non_exhaustive()
    }
}
