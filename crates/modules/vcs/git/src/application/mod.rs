//! What the module's views and services read, kept apart from how they draw it (plan 104):
//! a project's working-tree changes ([`changes`]), a log's history ([`history`]), the commit's
//! staging ([`staging`]), a dialog's write ([`write`]) and a repository's references
//! ([`refs`]), on the state's framework.

pub mod changes;
pub mod decorations;
pub mod diff;
pub mod history;
pub mod refs;
pub mod staging;
pub mod syntax;
pub mod write;

pub use changes::{ChangeSet, ChangesMessage};
pub use history::{History, HistoryMessage};
