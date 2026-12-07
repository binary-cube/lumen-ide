//! The list's rows as the shared tree draws them and moves through them: a missing
//! favorite's (its star to take it off, its title muted, "no longer exists"), a folder's (its
//! icon, its name, how many sessions it holds), a session's (a dot before it while unread, its
//! agent's icon, its title, muted when done, its row tinted by its color label; on its
//! right its age or, under the mouse, its "⋮", its star, its pin, what its terminal holds)
//! and "Show more…" after the last. The rows and the folders' folds stay the panel's (it
//! lists them as searched and folded): the tree shows them, scrolls them, drags a session
//! into a folder, takes their keys.

use agents::AgentSession;
use contracts::sleep::SleepState;
use kernel::Rgba;
use ui_components::ds;
use ui_components::list_view::{Decoration, ListLook, ListSource, Row as ListRow, RowLook};
use ui_components::list_view::{Lead, RowIcon};
use ui_components::tree_view::{TreeSource, TreeView};

use super::keys::RowId;
use super::{Row, Star};
use crate::favorites::{Favorite, Mark};
use crate::folders::Folder;

/// A row's height (logical pixels).
pub(super) const ROW: f32 = 30.0;
/// A row's fill tinted by its color label (alpha).
const LABEL_TINT: f32 = 0.18;
/// A missing favorite's star at rest (alpha of the muted text).
const GONE_STAR: f32 = 0.5;

/// Where each of a session's decorations is, from the right: its age (or "⋮"), its star,
/// its pin, its terminal's memory (or moon), its program's dot.
pub(super) const AGE: usize = 0;
pub(super) const STAR: usize = 1;
pub(super) const PIN: usize = 2;
pub(super) const HELD: usize = 3;
pub(super) const RUNNING: usize = 4;

/// The rows' tree: the row chosen and the keys, hovered, scrolled, a session dragged.
#[derive(Debug)]
pub(super) struct SessionTree(pub(super) TreeView<RowId>);

impl Default for SessionTree {
    fn default() -> Self {
        Self(TreeView::new(look()))
    }
}

/// How the rows look: a little taller than a files tree's, their scrollbar hidden at rest.
fn look() -> ListLook {
    ListLook { row_height: ROW, bar_hides: true, ..ListLook::default() }
}

/// Where the mouse is among the rows: the row under it, and whether it's on its star or
/// its "⋮".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Pointer {
    pub(super) row: Option<RowId>,
    pub(super) star: Option<Star>,
    pub(super) more: bool,
}

/// What only a paint gives the rows: what they're drawn with, the texts said, each row's
/// age and what its terminal holds, the memories as written.
#[derive(Clone, Copy, Default)]
pub(super) struct Painted<'a> {
    pub(super) look: Option<RowLook<'a>>,
    /// "Show more…", "no longer exists".
    pub(super) texts: (&'a str, &'a str),
    pub(super) ages: &'a [String],
    /// What the terminals of the rows in view hold: the first's place, then each one's.
    pub(super) held: (usize, &'a [Option<SleepState>]),
    pub(super) memories: &'a [(u64, String)],
}

/// The tree's source: the rows listed and what they're made of.
pub(super) struct SessionRows<'a> {
    pub(super) rows: &'a [Row],
    pub(super) generation: u64,
    pub(super) sessions: &'a [AgentSession],
    pub(super) folders: &'a [Folder],
    pub(super) counts: &'a [usize],
    pub(super) missing: &'a [Favorite],
    pub(super) marked: &'a [Option<Mark>],
    pub(super) favorite: &'a [bool],
    /// The agents' icons, by their ids.
    pub(super) icons: &'a [(&'static str, &'static str)],
    /// Something searched for: every folder shows open.
    pub(super) searched: bool,
    pub(super) pointer: &'a Pointer,
    pub(super) painted: Painted<'a>,
}

/// The tree's source over a panel's rows, its fields borrowed one by one (the tree beside
/// them taken mutably): `source!(self)` for the keys and the mouse, `source!(self, painted)`
/// while painting.
macro_rules! source {
    ($panel:expr) => {
        $crate::panel::rows::source!($panel, $crate::panel::rows::Painted::default())
    };
    ($panel:expr, $painted:expr) => {
        $crate::panel::rows::SessionRows {
            rows: &$panel.rows,
            generation: $panel.rows_generation,
            sessions: &$panel.sessions,
            folders: &$panel.folders,
            counts: &$panel.folder_counts,
            missing: &$panel.missing,
            marked: &$panel.marked,
            favorite: &$panel.favorite,
            icons: &$panel.icons,
            searched: !$panel.query.text().trim().is_empty(),
            pointer: &$panel.pointer,
            painted: $painted,
        }
    };
}
pub(super) use source;

impl SessionRows<'_> {
    /// Session `i`'s row.
    fn session(&self, (n, i): (usize, usize)) -> ListRow<'_> {
        let Some(session) = self.sessions.get(i) else { return ListRow::new("") };
        let mark = self.marked.get(i).and_then(Option::as_ref);
        let done = mark.is_some_and(|m| m.done);
        let mut row = ListRow::new(&session.title).muted(done).dimmed(done);
        let Some(look) = self.painted.look else { return row };
        let p = look.palette;
        let icon = self.icons.iter().find(|(id, _)| *id == session.agent).map(|(_, i)| *i);
        row = row.icon(icon.map_or(RowIcon::None, |icon| look.icon(icon, p.text_muted)));
        if mark.is_some_and(|m| m.unread) {
            row = row.lead(Some(Lead::Dot(p.accent)));
        }
        let tint = mark.and_then(|m| m.label).map(|l| Rgba::rgb(l.rgb()).with_alpha(LABEL_TINT));
        row = row.tint(tint);
        let pointer = self.pointer;
        let hovered = matches!(&pointer.row,
            Some(RowId::Session(a, id)) if *a == session.agent && *id == session.id);
        let star_lit = pointer.star == Some(Star::Session(i));
        let favorite = self.favorite.get(i).copied().unwrap_or(false);
        let mut decorations = [Decoration::Empty; 5];
        decorations[AGE] = match (hovered, self.painted.ages.get(n)) {
            (true, _) => {
                let lit = pointer.more;
                Decoration::Ghost { icon: "more-vertical", on: false, hovered: lit, shown: true }
            }
            (false, Some(age)) => Decoration::Text(age),
            (false, None) => Decoration::Empty,
        };
        decorations[STAR] = Decoration::Ghost {
            icon: crate::FAVORITE_ICON,
            on: favorite || star_lit,
            hovered: star_lit,
            shown: favorite || star_lit || hovered,
        };
        if mark.is_some_and(|m| m.pinned) {
            decorations[PIN] =
                Decoration::Icon { id: look.icons.id_or_file("pin"), color: p.text_muted };
        }
        let (from, held) = self.painted.held;
        let state = n.checked_sub(from).and_then(|k| held.get(k)).copied().flatten();
        if let Some(state) = state {
            decorations[HELD] = self.held(state, look);
            if state.running && !state.asleep {
                decorations[RUNNING] = Decoration::Dot(ds::Tone::Success.color(p));
            }
        }
        row.decorations(&decorations[..])
    }

    /// What a session's terminal holds: a moon while it sleeps, else its memory once
    /// measured.
    fn held(&self, state: SleepState, look: RowLook<'_>) -> Decoration<'_> {
        if state.asleep {
            let id = look.icons.id_or_file(super::paint::ASLEEP_ICON);
            return Decoration::Icon { id, color: look.palette.text_muted };
        }
        let memory = state.memory.and_then(|m| {
            self.painted.memories.iter().find(|(v, _)| *v == m).map(|(_, s)| s.as_str())
        });
        memory.map_or(Decoration::Empty, Decoration::Text)
    }
}

impl ListSource for SessionRows<'_> {
    type Key = RowId;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, n: usize) -> RowId {
        match self.rows.get(n) {
            Some(Row::Session { i, .. }) => {
                self.sessions.get(*i).map_or(RowId::More, |s| RowId::Session(s.agent, s.id.clone()))
            }
            Some(Row::Folder(f)) => {
                self.folders.get(*f).map_or(RowId::More, |f| RowId::Folder(f.id.clone()))
            }
            Some(Row::Missing(m)) => self
                .missing
                .get(*m)
                .map_or(RowId::More, |m| RowId::Missing(m.agent.clone(), m.id.clone())),
            Some(Row::More) | None => RowId::More,
        }
    }

    fn row(&self, n: usize) -> ListRow<'_> {
        match self.rows.get(n) {
            Some(Row::Session { i, .. }) => self.session((n, *i)),
            Some(Row::Folder(f)) => {
                let Some(folder) = self.folders.get(*f) else { return ListRow::new("") };
                let count = self.counts.get(*f).copied().unwrap_or(0);
                let row = ListRow::new(&folder.name).decorations(&[Decoration::Count(count)][..]);
                let Some(look) = self.painted.look else { return row };
                row.icon(RowIcon::Folder { name: "folder", color: look.palette.text_muted })
            }
            Some(Row::Missing(m)) => {
                let Some(gone) = self.missing.get(*m) else { return ListRow::new("") };
                let row = ListRow::new(&gone.title).muted(true);
                let Some(look) = self.painted.look else { return row };
                let p = look.palette;
                let lit = self.pointer.star == Some(Star::Missing(*m));
                let color = if lit { p.accent } else { p.text_muted.with_alpha(GONE_STAR) };
                let note = Decoration::Tinted { text: self.painted.texts.1, color: p.warning };
                row.icon(look.icon(crate::FAVORITE_ICON, color)).decorations(&[note][..])
            }
            Some(Row::More) => ListRow::new(self.painted.texts.0).muted(true),
            None => ListRow::new(""),
        }
    }
}

impl TreeSource for SessionRows<'_> {
    fn depth(&self, n: usize) -> usize {
        usize::from(matches!(self.rows.get(n), Some(Row::Session { nested: true, .. })))
    }

    fn is_folder(&self, n: usize) -> bool {
        matches!(self.rows.get(n), Some(Row::Folder(_)))
    }

    /// The panel keeps the folds (it lists a closed folder's sessions out).
    fn open(&self, n: usize) -> Option<bool> {
        match self.rows.get(n)? {
            Row::Folder(f) => Some(self.folders.get(*f)?.open || self.searched),
            _ => None,
        }
    }
}
