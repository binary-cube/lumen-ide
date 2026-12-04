//! The projects' list as a tree: its groups named and their rows pushed.

use super::*;

/// A group's name as shown: the recent group's is the UI's.
pub(super) fn group_name(name: &str) -> String {
    if name.is_empty() { i18n::t("home.recent_group") } else { name.to_owned() }
}

/// The groups in `parent`, each followed (unless collapsed) by its subgroups and its
/// projects (`shown`: those listed), at `depth`.
pub(super) fn push_tree(
    items: &mut Vec<Item>,
    (model, shown): (&RecentProjects, &HashMap<&Path, &RecentProject>),
    (parent, depth): (Option<GroupId>, usize),
) {
    // Bounded: a repaired list has no cycles, but a deep one stops somewhere.
    if depth > 32 {
        return;
    }
    for group in model.children(parent) {
        let count = shown.keys().filter(|p| model.is_within(model.group_of(p), group.id)).count();
        items.push(Item::Group {
            id: group.id,
            name: group_name(&group.name),
            depth,
            collapsed: group.collapsed,
            count,
        });
        if group.collapsed {
            continue;
        }
        push_tree(items, (model, shown), (Some(group.id), depth + 1));
        for path in model.projects_in(group.id) {
            if let Some(project) = shown.get(path.as_path()) {
                items.push(Item::Project {
                    project: (*project).clone(),
                    current: false,
                    depth: depth + 1,
                    group: Some(group.id),
                    place: None,
                });
            }
        }
    }
}
