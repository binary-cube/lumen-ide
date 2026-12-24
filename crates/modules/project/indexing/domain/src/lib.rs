//! The `indexing` module's domain: a project search's rules and its data, over the project's
//! queries (the host's port, `workbench_model::ProjectQueries`): what a search is asked and
//! finds ([`search`]), every occurrence found and replaced ([`exact`]), what's typed read as a
//! pattern ([`patterns`]). Pure: the files are read through the port.

pub mod disk;
pub mod exact;
pub mod patterns;
pub mod search;

#[cfg(any(test, feature = "fakes"))]
pub mod fakes;
