//! What the views' painting methods share: the drawing tools and the content's column.

pub(crate) use ui_components::ds::Pen;

/// The content's column: where it starts and how wide it is.
#[derive(Clone, Copy)]
pub(crate) struct Column {
    pub x0: f32,
    pub width: f32,
}
