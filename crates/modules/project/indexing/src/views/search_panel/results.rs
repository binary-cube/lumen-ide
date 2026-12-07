//! The panel's list as the shared list shows it: its lines (the sections' titles and the
//! rows under them) made once, when what's listed or what's typed changes (never per frame),
//! and the list's source over them (an adapter: the rows read where the panel keeps them).
//!
//! Its sections: the recent searches (an empty field); or a file name's pattern's files; or
//! the files and folders whose name matches, fixed at the top, then what the files hold,
//! scrolling under them. A file's row with what it holds: its name, the line found as a
//! badge, its folder, the line's code under it.

use i18n::t;
use icons::IconId;
use kernel::Rgba;
use text_search::Hit;
use ui_components::ds::Tone;
use ui_components::list_view::{
    Decoration, Decorations, LabelCut, ListLook, ListSource, ListView, Row, RowIcon,
};
use workspace::FileMatch;

/// A row's height: a name's, a recent search's (one line); a file's with what it holds (two
/// lines); a section's title (logical pixels).
pub(super) const ROW: f32 = 38.0;
pub(super) const TWO_LINES: f32 = 56.0;
pub(super) const TITLE: f32 = 28.0;

/// The recent search's ×: its only decoration.
pub(super) const FORGET: usize = 0;

/// How the panel's list looks: rows of their own heights (one line or two), its titles 28.
pub(super) fn look() -> ListLook {
    ListLook { row_height: ROW, header_height: TITLE, own_heights: true, ..ListLook::default() }
}

/// A line of the list: a section's title, or a row (its place among the panel's actions,
/// see `ProjectSearch::action`).
#[derive(Debug, Clone)]
pub(super) enum Line {
    Title(String),
    Row(usize),
}

/// What a file's row with what it holds shows beside its name: the line found, and that
/// line's code.
#[derive(Debug, Clone)]
pub(super) struct Found {
    line: String,
    code: String,
}

/// The list's lines, made when what they're made of changes.
#[derive(Debug, Default)]
pub(super) struct Lines {
    pub(super) lines: Vec<Line>,
    /// The lines that stay at the top (titles and rows by name) while the rest scrolls.
    pub(super) pinned: usize,
    /// The files' lines found, in the results' order.
    found: Vec<Found>,
    generation: u64,
    /// What they were made for: the panel's listing, its lists' lengths (so a list changed
    /// without a new listing is never read past its end) and the query typed.
    made_for: Option<(u64, [usize; 4], String)>,
}

/// What the lines are made of: the panel's lists, what's shown, the query.
pub(super) struct Listed<'a> {
    pub(super) recent: &'a [String],
    pub(super) named: &'a [FileMatch],
    pub(super) folders: &'a [FileMatch],
    pub(super) results: &'a [Hit],
    /// The recent searches show (an empty field), a file name's pattern's files.
    pub(super) showing: (bool, bool),
    pub(super) query: &'a str,
    /// The panel's listing's generation (bumped by every change of its lists).
    pub(super) generation: u64,
}

impl Lines {
    /// The lines of `listed`, made again only when it changed.
    pub(super) fn follow(&mut self, listed: &Listed<'_>) {
        let lens =
            [listed.recent.len(), listed.named.len(), listed.folders.len(), listed.results.len()];
        if self
            .made_for
            .as_ref()
            .is_some_and(|(g, l, q)| *g == listed.generation && *l == lens && q == listed.query)
        {
            return;
        }
        let made_for = (listed.generation, lens, listed.query.to_owned());
        self.made_for = Some(made_for);
        self.generation += 1;
        self.lines.clear();
        self.found.clear();
        let (recent, listing) = listed.showing;
        let title = |key: &str| Line::Title(t(key));
        if recent {
            self.lines.push(title("search.recent"));
            self.pinned = 1;
            self.lines.extend((0..listed.recent.len()).map(Line::Row));
            return;
        }
        if listing {
            self.lines.push(title("search.files"));
            self.pinned = 1;
            self.lines.extend((0..listed.named.len()).map(Line::Row));
            return;
        }
        // The files by name, then the folders: a section each, when it has rows.
        let (named, folders) = (listed.named.len(), listed.folders.len());
        let fixed = named + folders;
        for (from, to, key) in [(0, named, "search.files"), (named, fixed, "search.folders")] {
            if to > from {
                self.lines.push(title(key));
                self.lines.extend((from..to).map(Line::Row));
            }
        }
        if fixed > 0 && !listed.results.is_empty() {
            self.lines.push(title("search.content"));
        }
        self.pinned = self.lines.len();
        self.lines.extend((0..listed.results.len()).map(|i| Line::Row(fixed + i)));
        self.found = listed
            .results
            .iter()
            .map(|hit| {
                let (line, code) = super::focus_line(hit, listed.query);
                Found { line: (line + 1).to_string(), code: code.to_owned() }
            })
            .collect();
    }

    /// The line of the panel's action `index`.
    pub(super) fn line_of(&self, index: usize) -> Option<usize> {
        self.lines.iter().position(|l| matches!(l, Line::Row(i) if *i == index))
    }

    /// The panel's action of line `n` (none on a title).
    pub(super) fn index_at(&self, n: usize) -> Option<usize> {
        match self.lines.get(n)? {
            Line::Row(i) => Some(*i),
            Line::Title(_) => None,
        }
    }
}

/// What the rows are drawn with: a file's icon by its name, the magnifier's and the folder's
/// icons, the accent (only while painting: outside it, rows have no icons).
#[derive(Clone, Copy)]
pub(super) struct Drawn<'a> {
    pub(super) file_icon: &'a dyn Fn(&str) -> (IconId, Rgba),
    pub(super) search: Option<IconId>,
    pub(super) folder: Option<IconId>,
    pub(super) accent: Rgba,
    pub(super) muted: Rgba,
}

/// The list's source: the panel's lists through its lines, the recent search showing its ×
/// (chosen or under the mouse) and whether the mouse is on it.
pub(super) struct Results<'a> {
    pub(super) lines: &'a Lines,
    pub(super) listed: Listed<'a>,
    pub(super) drawn: Option<Drawn<'a>>,
    pub(super) forget: (Option<usize>, Option<usize>, bool),
}

impl Results<'_> {
    /// A file or a folder by its name: its icon, its name (the letters matched in the
    /// accent, cut in its middle), its folder.
    fn named<'r>(&self, item: &'r FileMatch, folder: bool) -> Row<'r> {
        let icon = match (self.drawn, folder) {
            (Some(d), true) => {
                d.folder.map_or(RowIcon::None, |id| RowIcon::Icon { id, color: d.accent })
            }
            (Some(d), false) => {
                let (id, color) = (d.file_icon)(item.name());
                RowIcon::Icon { id, color }
            }
            (None, _) => RowIcon::None,
        };
        let dir = item.dir();
        let row =
            Row::new(item.name()).icon(icon).found(&item.name_positions).cut(LabelCut::FileName);
        if dir.is_empty() { row } else { row.detail(dir) }
    }

    /// A file with what it holds: its name, the line found, its folder; the line's code
    /// under them.
    fn result(&self, i: usize) -> Row<'_> {
        let hit = &self.listed.results[i];
        let found = &self.lines.found[i];
        let name = hit.path.rsplit('/').next().unwrap_or(&hit.path);
        let dir = hit.path.rsplit_once('/').map_or("", |(d, _)| d);
        let icon = self.drawn.map_or(RowIcon::None, |d| {
            let (id, color) = (d.file_icon)(name);
            RowIcon::Icon { id, color }
        });
        let line = Decoration::Badge { text: &found.line, tone: Tone::Accent };
        let row = Row::new(name).icon(icon).cut(LabelCut::FileName);
        let row = if dir.is_empty() { row } else { row.detail(dir) };
        row.tags(Decorations::of(&[line]))
            .tags_first(true)
            .subtitle(Some(&found.code))
            .subtitle_code(true)
            .height(Some(TWO_LINES))
    }

    /// A recent search: the magnifier, the query, its × (on the row chosen or under the
    /// mouse).
    fn recent(&self, i: usize) -> Row<'_> {
        let icon = self.drawn.and_then(|d| d.search.map(|id| (id, d.muted)));
        let icon = icon.map_or(RowIcon::None, |(id, color)| RowIcon::Icon { id, color });
        let (chosen, hovered, on_it) = self.forget;
        let shown = chosen == Some(i) || hovered == Some(i);
        let forget = Decoration::Ghost { icon: "x", on: false, hovered: shown && on_it, shown };
        Row::new(&self.listed.recent[i]).icon(icon).decorations(Decorations::of(&[forget]))
    }
}

impl ListSource for Results<'_> {
    type Key = usize;

    fn generation(&self) -> u64 {
        self.lines.generation
    }

    fn len(&self) -> usize {
        self.lines.lines.len()
    }

    fn key(&self, i: usize) -> usize {
        i
    }

    fn pinned(&self) -> usize {
        self.lines.pinned
    }

    fn row(&self, n: usize) -> Row<'_> {
        let index = match &self.lines.lines[n] {
            Line::Title(text) => return Row::new(text).header(),
            Line::Row(i) => *i,
        };
        let l = &self.listed;
        let (recent, listing) = l.showing;
        let (named, fixed) = (l.named.len(), l.named.len() + l.folders.len());
        match index {
            i if recent => self.recent(i),
            i if listing || i < named => self.named(&l.named[i], false),
            i if i < fixed => self.named(&l.folders[i - named], true),
            i => self.result(i - fixed),
        }
    }
}

/// The panel's list, made with its look (a panel made by `Default` has it from the start).
#[derive(Debug)]
pub(super) struct ResultList(pub(super) ListView<usize>);

impl Default for ResultList {
    fn default() -> Self {
        Self(ListView::new(look()))
    }
}
