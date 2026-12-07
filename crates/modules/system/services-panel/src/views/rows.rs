//! The window's rows as the shared tree draws them and moves through them: each contributor's
//! group (its icon muted, its name strong and muted), its nodes (their icon in the accent or
//! the node's color, a mark of it down the row's start, the top ones strong, their detail
//! after the name) and their state on the right (a spinner while running, an alert when
//! failed, a badge for an open transaction). The rows and their folds stay the panel's (it
//! lists them as filtered and folded): the tree only shows them.

use ui_components::ServiceState;
use ui_components::ds::Tone;
use ui_components::list_view::{Decoration, ListLook, ListSource, Row as ListRow, RowLook};
use ui_components::tree_view::{TreeSource, TreeView};

use crate::views::tree::{Key, Row};

/// The tree: its row chosen, hovered, scrolled; its keys and its folds sliding.
#[derive(Debug)]
pub(crate) struct ServiceTree(pub(crate) TreeView<Key>);

impl Default for ServiceTree {
    fn default() -> Self {
        Self(TreeView::new(look()))
    }
}

/// How the rows look: a files tree's, a node folded only by its chevron (a click chooses
/// it, a double click activates it).
pub(crate) fn look() -> ListLook {
    ListLook { fold_by_chevron: true, ..ListLook::default() }
}

/// The tree's source: the rows listed, what they were listed for, and what they're drawn
/// with (only while painting: the keys and the mouse need no icon).
pub(crate) struct ServiceRows<'a> {
    pub(crate) rows: &'a [Row],
    pub(crate) generation: u64,
    pub(crate) look: Option<RowLook<'a>>,
    /// An open transaction's badge, in the interface's language.
    pub(crate) tx: &'a str,
}

impl ListSource for ServiceRows<'_> {
    type Key = Key;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, i: usize) -> Key {
        self.rows.get(i).map_or(Key::Group(""), |r| r.key)
    }

    fn row(&self, i: usize) -> ListRow<'_> {
        let Some(row) = self.rows.get(i) else { return ListRow::new("") };
        let group = matches!(row.key, Key::Group(_));
        let mut shown = ListRow::new(&row.label).strong(group || row.depth == 1).muted(group);
        if !row.detail.is_empty() {
            shown.detail = Some(&row.detail);
        }
        let Some(look) = self.look else { return shown };
        let p = look.palette;
        // A node's color: its icon in it, and a mark down the row's start.
        let mark = row.color.as_deref().and_then(|c| ui_components::tag_colors::named(c, p));
        let color = mark.unwrap_or(if group { p.text_muted } else { p.accent });
        let state = match row.state {
            ServiceState::Running => Decoration::Busy,
            ServiceState::Error => {
                Decoration::Icon { id: look.icons.id_or_file("circle-alert"), color: p.danger }
            }
            ServiceState::TxOpen => Decoration::Badge { text: self.tx, tone: Tone::Accent },
            ServiceState::Idle => Decoration::Empty,
        };
        shown.icon(look.icon(row.icon, color)).mark(mark).decorations(&[state][..])
    }
}

impl TreeSource for ServiceRows<'_> {
    fn depth(&self, i: usize) -> usize {
        self.rows.get(i).map_or(0, |r| usize::from(r.depth))
    }

    fn is_folder(&self, i: usize) -> bool {
        self.rows.get(i).is_some_and(|r| r.expandable)
    }

    /// The panel keeps the folds (it lists the rows of open nodes only).
    fn open(&self, i: usize) -> Option<bool> {
        self.rows.get(i).map(|r| r.expanded)
    }
}
