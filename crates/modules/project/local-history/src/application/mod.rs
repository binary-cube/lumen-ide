//! What the module's views read, kept apart from how they draw it (plan 104): each open
//! project's versions ([`versions`]), what a project's history holds ([`usage`]), on the
//! state's framework.

pub mod usage;
pub mod versions;

use std::sync::Arc;

use kernel::ProjectId;
use reactive::Shared;
use workbench_model::PerProject;

pub use versions::{Versions, VersionsMessage};

/// A project's versions, shared by its service and its views.
pub type ProjectVersions = Shared<Versions>;

// process-wide: each open project's versions, held weakly (gone with its service's
// subscriptions when the project closes).
static OPEN: PerProject<ProjectVersions> = PerProject::new();

/// Project `id`'s versions from now on (its service, as it attaches).
pub(crate) fn open(id: ProjectId, versions: &Arc<ProjectVersions>) {
    OPEN.insert(id, versions);
}

/// Project `id`'s versions, while it's open.
pub(crate) fn of(id: ProjectId) -> Option<Arc<ProjectVersions>> {
    OPEN.get(id)
}

/// Project `id` closed.
pub(crate) fn close(id: ProjectId) {
    OPEN.remove(id);
}
