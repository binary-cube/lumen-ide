//! Dragging in the list, as the shared tree drags (a row pressed, moved, dropped into a
//! folder or between two rows; the list scrolled at its edges): what may go where, and the
//! move a drop is.
//!
//! - a project goes into a group (anywhere on its row; the history's title or a top-level
//!   row: the recent group), or between two projects of a group (never placed in the recent group:
//!   it's kept by opening);
//! - a group goes into another (its middle), before or after it (its top or bottom quarter),
//!   or the top (the history's title); never onto itself, into its subgroups or the recent
//!   group.

use super::rows::Key;
use super::*;

/// What a drop decides from: the items, the groups and where each row's item is.
pub(super) struct Dropping<'a> {
    pub(super) items: &'a [Item],
    pub(super) groups: &'a [Group],
    pub(super) listed: &'a rows::Listed,
}

impl Dropping<'_> {
    /// The item of the row of `key`.
    fn item(&self, key: &Key) -> Option<&Item> {
        self.items.get(self.listed.index_of(key)?)
    }

    /// `from` dropped `into` is a move.
    pub(super) fn accepts(&self, from: &Key, into: &DropInto<Key>) -> bool {
        self.action(from, into).is_some()
    }

    /// The move `from` dropped `into` is (`None`: it can't go there).
    pub(super) fn action(&self, from: &Key, into: &DropInto<Key>) -> Option<PickerAction> {
        match from {
            Key::Project(path) => self.project_to(path, into),
            Key::Group(id) => self.group_to(*id, into),
            _ => None,
        }
    }

    /// Where project `path` dropped `into` goes.
    fn project_to(&self, path: &Path, into: &DropInto<Key>) -> Option<PickerAction> {
        let moved = |into: GroupId, place: Place| {
            Some(PickerAction::MoveProject { path: path.to_path_buf(), into, place })
        };
        match into {
            DropInto::Folder(Key::Group(g)) => moved(*g, Place::Anywhere),
            DropInto::Folder(Key::Title(Section::Projects)) | DropInto::Top => {
                moved(RECENT, Place::Anywhere)
            }
            // A group's or the history title's edge: into it all the same (a project has no
            // place among groups).
            DropInto::Before(Key::Group(g)) | DropInto::After(Key::Group(g)) => {
                moved(*g, Place::Anywhere)
            }
            DropInto::Before(Key::Title(Section::Projects))
            | DropInto::After(Key::Title(Section::Projects)) => moved(RECENT, Place::Anywhere),
            DropInto::Before(over) | DropInto::After(over) => {
                let Some(Item::Project { project, group: Some(g), .. }) = self.item(over) else {
                    return None;
                };
                if *g == RECENT {
                    return moved(RECENT, Place::Anywhere);
                }
                if project.path == path {
                    return None;
                }
                let place = match into {
                    DropInto::Before(_) => Place::Before(project.path.clone()),
                    _ => self.next_project(over, path).map_or(Place::End, Place::Before),
                };
                moved(*g, place)
            }
            DropInto::Folder(_) => None,
        }
    }

    /// Where group `id` dropped `into` goes.
    fn group_to(&self, id: GroupId, into: &DropInto<Key>) -> Option<PickerAction> {
        let moved = |parent: Option<GroupId>, before: Option<GroupId>| {
            Some(PickerAction::MoveGroup { id, parent, before })
        };
        match into {
            // Never onto itself.
            DropInto::Folder(Key::Group(over))
            | DropInto::Before(Key::Group(over))
            | DropInto::After(Key::Group(over))
                if *over == id =>
            {
                None
            }
            DropInto::Folder(Key::Title(Section::Projects))
            | DropInto::Before(Key::Title(Section::Projects))
            | DropInto::After(Key::Title(Section::Projects))
            | DropInto::Top => moved(None, None),
            // The recent group takes no subgroups: after it.
            DropInto::Folder(Key::Group(RECENT)) => moved(None, self.next_sibling(RECENT, id)),
            DropInto::Folder(Key::Group(over)) if !self.within(*over, id) => {
                moved(Some(*over), None)
            }
            DropInto::Before(Key::Group(over)) if !self.within(*over, id) => {
                moved(self.parent_of(*over), Some(*over))
            }
            DropInto::After(Key::Group(over)) if !self.within(*over, id) => {
                moved(self.parent_of(*over), self.next_sibling(*over, id))
            }
            _ => None,
        }
    }

    /// Group `id`'s parent.
    fn parent_of(&self, id: GroupId) -> Option<GroupId> {
        self.groups.iter().find(|g| g.id == id).and_then(|g| g.parent)
    }

    /// The project shown after the row of `over` in its group (`skip`, the one dragged,
    /// isn't one).
    fn next_project(&self, over: &Key, skip: &Path) -> Option<PathBuf> {
        let i = self.listed.index_of(over)?;
        let Some(Item::Project { group, .. }) = self.items.get(i) else { return None };
        self.items[i + 1..]
            .iter()
            .map_while(|item| match item {
                Item::Project { project, group: g, .. } if g == group => Some(&project.path),
                _ => None,
            })
            .find(|p| p.as_path() != skip)
            .cloned()
    }

    /// The sibling after group `id` (`skip`, the one dragged, isn't one).
    fn next_sibling(&self, id: GroupId, skip: GroupId) -> Option<GroupId> {
        let parent = self.parent_of(id);
        let at = self.groups.iter().position(|g| g.id == id)?;
        self.groups[at + 1..].iter().find(|g| g.parent == parent && g.id != skip).map(|g| g.id)
    }

    /// `group` is `ancestor` or inside it.
    fn within(&self, group: GroupId, ancestor: GroupId) -> bool {
        let mut at = Some(group);
        for _ in 0..=self.groups.len() {
            match at {
                Some(g) if g == ancestor => return true,
                Some(g) => at = self.parent_of(g),
                None => return false,
            }
        }
        false
    }
}
