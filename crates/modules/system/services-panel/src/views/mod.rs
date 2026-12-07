//! The module's components and their parts: what they draw from their models.

pub(crate) mod paint;
pub mod panel;
pub(crate) mod rows;
#[cfg(any(test, feature = "snapshot"))]
pub mod sample;
pub mod tree;
