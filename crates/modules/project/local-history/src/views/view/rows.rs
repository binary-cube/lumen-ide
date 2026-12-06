//! The versions as the shared list shows them: each one's texts made once, when the list is
//! taken (its age made again when the minute changes, never per frame), and the list's source
//! over them (an adapter: the rows read where they are kept).

use history::{Revision, RevisionKind};
use i18n::t;
use ui_components::ds::Tone;
use ui_components::list_view::{Decoration, Decorations, ListLook, ListSource, ListView, Row};

/// A version's row: its height and the room between two of them (logical pixels: separate
/// cards), and every row's faint fill at rest (the text's alpha).
const ROW_HEIGHT: f32 = 40.0;
const ROW_GAP: f32 = 4.0;
const ROW_REST: f32 = 0.02;

/// The scrollbar's lane right of the rows, in the page's margin (logical pixels).
const BAR_LANE: f32 = 14.0;

/// The dates' column, from the ages' start (logical pixels).
const DATE_COLUMN: f32 = 150.0;

/// The seconds in a minute: the ages change no faster.
const MINUTE: i64 = 60;

/// How the versions' list looks: rows as cards, filling the page's width, its scrollbar
/// hidden at rest, the dates lined up in one column after the ages.
fn look() -> ListLook {
    ListLook {
        row_height: ROW_HEIGHT,
        row_inset: 0.0,
        row_gap: Some(ROW_GAP),
        rest_fill: Some(ROW_REST),
        aligned_details: true,
        detail_from: Some(DATE_COLUMN),
        icon_room: false,
        bar_beside: Some(BAR_LANE),
        bar_hides: true,
        ..ListLook::default()
    }
}

/// A version's texts.
#[derive(Debug, Clone)]
struct Texts {
    /// Its time, the list's key.
    at: u64,
    age: String,
    date: String,
    kind: String,
    size: String,
    /// It matches the file as it is now.
    current: bool,
}

/// The versions' texts, made when the list is taken, and their generation.
#[derive(Debug, Default)]
pub(super) struct Listed {
    rows: Vec<Texts>,
    generation: u64,
    /// The minute the ages were made in.
    aged: i64,
    /// "Current", "Revert": the shared labels, made once.
    labels: (String, String),
}

impl Listed {
    /// `revisions` listed, the one whose hash is `current` marked.
    pub(super) fn take(&mut self, revisions: &[Revision], current: Option<u64>) {
        let now = now_seconds();
        self.rows = revisions
            .iter()
            .map(|r| Texts {
                at: r.at,
                age: i18n::ago(now - (r.at / 1000) as i64),
                date: super::when(r.at),
                kind: match r.kind {
                    RevisionKind::Saved => t("history.saved"),
                    RevisionKind::BeforeSave => t("history.before_save"),
                },
                size: super::size(r.size),
                current: current == Some(r.hash),
            })
            .collect();
        self.aged = now / MINUTE;
        self.labels = (t("history.current"), t("history.revert"));
        self.generation += 1;
    }

    /// The ages made again when the minute changed since: `true` if they were.
    pub(super) fn age(&mut self) -> bool {
        let now = now_seconds();
        if now / MINUTE == self.aged {
            return false;
        }
        self.aged = now / MINUTE;
        for row in &mut self.rows {
            row.age = i18n::ago(now - (row.at / 1000) as i64);
        }
        self.generation += 1;
        true
    }

    /// The `i`th version's key (its time).
    pub(super) fn at(&self, i: usize) -> Option<u64> {
        self.rows.get(i).map(|r| r.at)
    }

    /// Where the version kept at `at` is listed.
    pub(super) fn index_of(&self, at: u64) -> Option<usize> {
        self.rows.iter().position(|r| r.at == at)
    }
}

/// The list's source: the versions, the row showing "Revert" (chosen or under the mouse) and
/// whether the mouse is on it.
pub(super) struct VersionRows<'a> {
    pub(super) listed: &'a Listed,
    pub(super) with_button: (Option<u64>, Option<u64>),
    pub(super) on_button: Option<u64>,
}

impl<'a> VersionRows<'a> {
    /// The versions of `listed`, "Revert" on the one `chosen` and the one under the mouse,
    /// lit while the mouse is on it (`under`).
    pub(super) fn of(listed: &'a Listed, chosen: Option<u64>, under: &super::Under) -> Self {
        Self { listed, with_button: (chosen, under.hovered), on_button: under.on_button }
    }
}

impl VersionRows<'_> {
    /// The version kept at `at` shows "Revert" (chosen or under the mouse).
    pub(super) fn shows_button(&self, at: u64) -> bool {
        let (chosen, hovered) = self.with_button;
        chosen == Some(at) || hovered == Some(at)
    }
}

impl ListSource for VersionRows<'_> {
    type Key = u64;

    fn generation(&self) -> u64 {
        self.listed.generation
    }

    fn len(&self) -> usize {
        self.listed.rows.len()
    }

    fn key(&self, i: usize) -> u64 {
        self.listed.rows[i].at
    }

    /// The age, its date in a column, then why it was kept and "current" on the one matching
    /// the file; on the right its size, "Revert" right of it while it shows (the size at the
    /// edge on the other rows, as a column of its own would leave a gap).
    fn row(&self, i: usize) -> Row<'_> {
        let row = &self.listed.rows[i];
        let (current, revert) = &self.listed.labels;
        let kind = Decoration::Badge { text: &row.kind, tone: Tone::Neutral };
        let current = Decoration::Badge { text: current, tone: Tone::Accent };
        let tags =
            if row.current { Decorations::of(&[kind, current]) } else { Decorations::of(&[kind]) };
        let size = Decoration::Text(&row.size);
        let decorations = if self.shows_button(row.at) {
            let hovered = self.on_button == Some(row.at);
            Decorations::of(&[
                Decoration::Button { text: revert, tone: Tone::Accent, hovered },
                size,
            ])
        } else {
            Decorations::of(&[size])
        };
        Row::new(&row.age).detail(&row.date).tags(tags).decorations(decorations)
    }
}

/// The decoration "Revert" is, on a row showing it: the first, the rightmost.
pub(super) const REVERT: usize = 0;

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The versions' list, made with its look (a view made by `Default` has it from the start).
#[derive(Debug)]
pub(super) struct VersionList(pub(super) ListView<u64>);

impl Default for VersionList {
    fn default() -> Self {
        Self(ListView::new(look()))
    }
}

impl std::ops::Deref for VersionList {
    type Target = ListView<u64>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for VersionList {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
