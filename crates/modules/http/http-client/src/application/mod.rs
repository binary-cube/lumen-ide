//! What the views read, kept apart from how they draw it (plan 104): a project's runs
//! ([`run_list`]), a folder's environment files ([`env_files`]), a file laid out as a graph
//! ([`layout`]), a run's response as a tab shows it ([`response`]), a request's block in its file
//! ([`request_file`]), the runs as the views read them ([`runs_shown`], asked through
//! [`runs_query`]), on the state's framework.

pub mod bar_file;
pub mod env_files;
pub mod layout;
pub mod request_file;
pub mod request_listing;
pub mod response;
pub mod run_list;
pub mod runs_query;
pub mod runs_shown;

pub use run_list::{RunList, RunMessage};
