//! The window's rows: each contributor's group, then its nodes under their parents (in
//! their order), folded or not, filtered by what's typed (a node shown when it or one of
//! its children matches, with its parents; everything open while filtering).

use std::collections::{HashMap, HashSet};

use ui_components::{ServiceId, ServiceNode, ServiceState};
use ui_kit::ListFilter;

/// A row's identity: a contributor's group, or one of its nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Group(&'static str),
    Node(&'static str, ServiceId),
}

impl Key {
    /// The contributor it's of.
    pub fn provider(&self) -> &'static str {
        match self {
            Self::Group(p) | Self::Node(p, _) => p,
        }
    }

    pub fn node(&self) -> Option<ServiceId> {
        match self {
            Self::Node(_, id) => Some(*id),
            Self::Group(_) => None,
        }
    }
}

/// A row as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub key: Key,
    pub depth: u8,
    pub icon: &'static str,
    pub label: String,
    pub detail: String,
    pub state: ServiceState,
    pub color: Option<String>,
    pub expandable: bool,
    pub expanded: bool,
}

/// A contributor's group, as the rows are made from it.
#[derive(Debug, Clone, Copy)]
pub struct Group<'a> {
    pub provider: &'static str,
    pub icon: &'static str,
    pub title: &'a str,
    pub nodes: &'a [ServiceNode],
}

/// The rows of `groups` (a group without nodes isn't shown), `collapsed` folded unless
/// `filter` has something typed.
pub fn rows(groups: &[Group<'_>], collapsed: &HashSet<Key>, filter: &ListFilter) -> Vec<Row> {
    let mut out = Vec::new();
    for group in groups.iter().filter(|g| !g.nodes.is_empty()) {
        let children = children_of(group);
        let filtering = !filter.is_empty();
        let Some(shown) = shown_nodes(group, &children, filter) else { continue };
        let key = Key::Group(group.provider);
        let open = filtering || !collapsed.contains(&key);
        out.push(Row {
            key,
            depth: 0,
            icon: group.icon,
            label: group.title.to_owned(),
            detail: String::new(),
            state: ServiceState::Idle,
            color: None,
            expandable: true,
            expanded: open,
        });
        if open {
            push_nodes(&mut out, (group, &children, &shown), (collapsed, filtering));
        }
    }
    out
}

/// Each node's children, by their parent, in their order (a node whose parent is unknown is
/// at the top: `None`).
type Children = HashMap<Option<ServiceId>, Vec<usize>>;

/// The group's nodes' children.
fn children_of(group: &Group<'_>) -> Children {
    let known: HashSet<ServiceId> = group.nodes.iter().map(|n| n.id).collect();
    let mut children: Children = HashMap::new();
    for (i, node) in group.nodes.iter().enumerate() {
        let parent = node.parent.filter(|p| known.contains(p) && *p != node.id);
        children.entry(parent).or_default().push(i);
    }
    children
}

/// The group's nodes shown: all of them unless `filter` has something typed, then the ones
/// matching or with a match below (all when the group's own title matches). None: nothing
/// in it matches.
fn shown_nodes(group: &Group<'_>, children: &Children, filter: &ListFilter) -> Option<Vec<bool>> {
    fn mark(
        (i, depth): (usize, usize),
        (nodes, children): (&[ServiceNode], &Children),
        (filter, shown): (&ListFilter, &mut [bool]),
    ) -> bool {
        let node = &nodes[i];
        let mut any = filter.matches_any([node.name.as_str(), node.detail.as_str()]);
        // A cycle can't recurse forever: a tree is never deeper than its nodes.
        if depth < nodes.len() {
            for &c in children.get(&Some(node.id)).map_or(&[][..], Vec::as_slice) {
                any |= mark((c, depth + 1), (nodes, children), (filter, shown));
            }
        }
        shown[i] = any;
        any
    }
    let filtering = !filter.is_empty();
    let whole = filtering && filter.matches(group.title);
    let mut shown = vec![!filtering || whole; group.nodes.len()];
    if filtering && !whole {
        for &i in children.get(&None).map_or(&[][..], Vec::as_slice) {
            mark((i, 0), (group.nodes, children), (filter, &mut shown));
        }
        if !shown.iter().any(|s| *s) {
            return None;
        }
    }
    Some(shown)
}

/// The group's nodes shown, as rows under its own, each under its parent; a folded one's
/// children left out (`collapsed`, unless `filtering`).
fn push_nodes(
    out: &mut Vec<Row>,
    (group, children, shown): (&Group<'_>, &Children, &[bool]),
    (collapsed, filtering): (&HashSet<Key>, bool),
) {
    let mut stack: Vec<(usize, u8)> =
        children.get(&None).map_or(&[][..], Vec::as_slice).iter().rev().map(|&i| (i, 1)).collect();
    let mut seen = HashSet::new();
    while let Some((i, depth)) = stack.pop() {
        let node = &group.nodes[i];
        if !shown[i] || !seen.insert(node.id) {
            continue;
        }
        let key = Key::Node(group.provider, node.id);
        let kids = children.get(&Some(node.id)).map_or(&[][..], Vec::as_slice);
        let expandable = kids.iter().any(|&c| shown[c]);
        let expanded = expandable && (filtering || !collapsed.contains(&key));
        out.push(Row {
            key,
            depth,
            icon: node.icon,
            label: node.name.clone(),
            detail: node.detail.clone(),
            state: node.state,
            color: node.color.clone(),
            expandable,
            expanded,
        });
        if expanded {
            stack.extend(kids.iter().rev().map(|&c| (c, depth.saturating_add(1))));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/views/tree.rs"]
mod tests;
