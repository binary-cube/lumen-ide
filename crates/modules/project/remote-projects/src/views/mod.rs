//! The module's components and their parts: what they draw from their models.

pub(crate) mod changed_view;
pub(crate) mod connect_view;
pub(crate) mod log_view;
pub(crate) mod paint;
pub(crate) mod pending_view;
pub(crate) mod properties_view;
pub(crate) mod review_view;
pub(crate) mod upload_bar;

/// `relative` paths of project `project`'s local copy, as the files other modules' menus act
/// on (plan 108); none while there's no session (nothing to name them by).
pub(crate) fn local_targets<'a>(
    project: Option<kernel::ProjectId>,
    relative: impl Iterator<Item = &'a String>,
) -> Vec<workbench_model::Target> {
    let Some(session) = project.and_then(crate::session::session) else { return Vec::new() };
    let local = &session.saved.local;
    relative.map(|r| workbench_model::Target::new(local.join(r), false)).collect()
}
