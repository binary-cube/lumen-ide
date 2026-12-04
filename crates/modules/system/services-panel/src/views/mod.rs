//! The module's components and their parts: what they draw from their models.

pub(crate) mod paint;
pub mod panel;
#[cfg(any(test, feature = "snapshot"))]
pub mod sample;
pub mod tree;
