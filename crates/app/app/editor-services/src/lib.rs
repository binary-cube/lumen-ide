//! The editor's work under the window, apart from the app so that a change here doesn't
//! rebuild it, and tested on its own: the active document's symbols extracted in the
//! background ([`symbols`]), the project's frameworks ([`frameworks`]), the hints and lenses beside the code ([`insight`]), the project as the
//! code intelligence reads it from the disk ([`project_disk`]), the project's queries
//! ([`queries`]) and the refactor domain's ports ([`refactor_ports`]). What the window holds
//! (its tabs, its documents) comes in through their ports; nothing here draws.

pub mod frameworks;
pub mod insight;
pub mod project_disk;
pub mod queries;
pub mod refactor_ports;
pub mod refactoring;
pub mod served;
pub mod signature;
pub mod symbols;
