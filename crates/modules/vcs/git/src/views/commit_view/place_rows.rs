//! The places' rows as the shared tree shows them (`ui_components::tree_view`): the screen's
//! rows ([`super::places::rows`], made again only when the references, a fold or the filter
//! change) read where they are; the texts they share (the sections' names, the workspace's,
//! each branch's commits to push) made with them, never per frame. A section is a title that
//! folds (its chevron on its right while folded); the screen keeps its folds, so a fold slides
//! as the tree's own do.

use ui_components::ds::Tone;
use ui_components::list_view::{
    Decoration, ListLook, ListSource, NARROW_INDENT, ROW_HEIGHT, Row, RowIcon, RowLook,
};
use ui_components::tree_view::{Preset, TreePreset, TreeSource, TreeView};
use version_control::RefKind;

use super::places::{Place, PlaceRow, SECTIONS, Work};

/// A row's identity: a section, a workspace place, a folder (its key), a reference (its
/// name), a stash (its name), a submodule (its path).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum PlaceKey {
    Section(&'static str),
    Work(Work),
    Folder(String),
    Ref(String),
    Stash(String),
    Submodule(String),
}

/// The texts the rows show beside their own, made when the rows are: each section's name in
/// capitals, the workspace's places, each row's commits to push (`2↑`; empty when none).
#[derive(Debug, Default)]
pub(super) struct PlaceTexts {
    sections: Vec<(&'static str, String)>,
    work: [String; 3],
    ahead: Vec<String>,
}

impl PlaceTexts {
    /// For `rows`.
    pub(super) fn of(rows: &[PlaceRow]) -> Self {
        let sections =
            SECTIONS.iter().map(|(key, _, name, _)| (*key, i18n::t(name).to_uppercase())).collect();
        let work =
            ["git.places_file_status", "git.places_history", "git.places_search"].map(i18n::t);
        let ahead = rows
            .iter()
            .map(|row| match row.place {
                Place::Ref { ahead, .. } if ahead > 0 => format!("{ahead}↑"),
                _ => String::new(),
            })
            .collect();
        Self { sections, work, ahead }
    }

    fn section(&self, key: &str) -> &str {
        self.sections.iter().find(|(k, _)| *k == key).map_or("", |(_, name)| name)
    }
}

/// The screen's places, as the shared tree reads them.
pub(super) struct PlaceNodes<'a> {
    pub(super) rows: &'a [PlaceRow],
    pub(super) texts: &'a PlaceTexts,
    pub(super) look: Option<RowLook<'a>>,
    pub(super) generation: u64,
}

impl PlaceNodes<'_> {
    /// Icon `name` in the accent or muted (none before painting).
    fn icon(&self, name: &str, accent: bool) -> RowIcon<'static> {
        self.look.map_or(RowIcon::None, |look| look.icon_toned(name, accent))
    }
}

impl ListSource for PlaceNodes<'_> {
    type Key = PlaceKey;

    fn generation(&self) -> u64 {
        self.generation
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn key(&self, i: usize) -> PlaceKey {
        match self.rows.get(i).map(|r| &r.place) {
            Some(Place::Section { key, .. }) => PlaceKey::Section(key),
            Some(Place::Work(work)) => PlaceKey::Work(*work),
            Some(Place::Folder { key, .. }) => PlaceKey::Folder(key.clone()),
            Some(Place::Ref { name, .. }) => PlaceKey::Ref(name.clone()),
            Some(Place::Stash(stash)) => PlaceKey::Stash(stash.name.clone()),
            Some(Place::Submodule(path)) => PlaceKey::Submodule(path.clone()),
            None => PlaceKey::Section(""),
        }
    }

    /// Compared in place: painting asks it of every row shown.
    fn is_key(&self, i: usize, key: &PlaceKey) -> bool {
        match (self.rows.get(i).map(|r| &r.place), key) {
            (Some(Place::Section { key: k, .. }), PlaceKey::Section(s)) => k == s,
            (Some(Place::Work(work)), PlaceKey::Work(w)) => work == w,
            (Some(Place::Folder { key: k, .. }), PlaceKey::Folder(f)) => k == f,
            (Some(Place::Ref { name, .. }), PlaceKey::Ref(r)) => name == r,
            (Some(Place::Stash(stash)), PlaceKey::Stash(s)) => stash.name == *s,
            (Some(Place::Submodule(path)), PlaceKey::Submodule(s)) => path == s,
            (None, PlaceKey::Section(s)) => s.is_empty(),
            _ => false,
        }
    }

    fn row(&self, i: usize) -> Row<'_> {
        let Some(row) = self.rows.get(i) else { return Row::new("") };
        match &row.place {
            Place::Section { key, .. } => {
                let glyph = SECTIONS.iter().find(|(k, ..)| k == key).map_or("folder", |s| s.3);
                Row::new(self.texts.section(key)).icon(self.icon(glyph, false)).header()
            }
            Place::Work(work) => {
                let (n, glyph) = match work {
                    Work::FileStatus => (0, "git-commit"),
                    Work::History => (1, "clock"),
                    Work::Search => (2, "search"),
                };
                let here = *work == Work::FileStatus;
                Row::new(&self.texts.work[n]).icon(self.icon(glyph, here)).lit(here)
            }
            Place::Folder { label, .. } => Row::new(label),
            Place::Ref { label, kind, current, .. } => {
                let glyph = if *kind == RefKind::Tag { "tag" } else { "git-branch" };
                let ahead = self.texts.ahead.get(i).filter(|a| !a.is_empty());
                let badge = ahead.map(|text| Decoration::Badge { text, tone: Tone::Neutral });
                Row::new(label)
                    .icon(self.icon(glyph, *current))
                    .strong(*current)
                    .decorations(badge.as_slice())
            }
            Place::Stash(stash) => Row::new(&stash.message).icon(self.icon("layers", false)),
            Place::Submodule(path) => Row::new(path).icon(self.icon("folder", false)),
        }
    }
}

impl TreeSource for PlaceNodes<'_> {
    fn depth(&self, i: usize) -> usize {
        self.rows.get(i).map_or(0, |r| r.depth)
    }

    fn is_folder(&self, i: usize) -> bool {
        self.open(i).is_some()
    }

    /// The screen keeps its folds.
    fn open(&self, i: usize) -> Option<bool> {
        match self.rows.get(i).map(|r| &r.place) {
            Some(Place::Section { expanded, .. } | Place::Folder { expanded, .. }) => {
                Some(*expanded)
            }
            _ => None,
        }
    }
}

/// How the places' tree is made: rows 28 high, 14 a level.
pub(super) struct PlaceLook;

impl TreePreset<PlaceKey> for PlaceLook {
    fn made() -> TreeView<PlaceKey> {
        TreeView::new(ListLook {
            row_height: ROW_HEIGHT,
            indent: NARROW_INDENT,
            ..ListLook::default()
        })
    }
}

/// The places' tree.
pub(super) type PlaceTree = Preset<PlaceKey, PlaceLook>;
