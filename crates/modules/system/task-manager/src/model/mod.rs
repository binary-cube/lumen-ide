//! The Task Manager's view model: what a view lists for a look and its state
//! ([`view_model`]) and the texts written once for it ([`format`]), over the domain's groups
//! (re-exported here).

pub mod format;
pub mod view_model;

pub use format::{PartTexts, ProcessTexts, duration, percent, rate};
pub use task_manager_domain::model::*;
pub use view_model::{Column, Item, OperationRow, Selected, ViewModel, ViewState, selection};
