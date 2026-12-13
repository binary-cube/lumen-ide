//! The folder's entries as the shared list shows them: each one's texts made once, when the
//! folder shown changes (never per frame), and the list's source over them (an adapter: the
//! rows read where they are kept). Each row: its slice's color before its icon, its name,
//! on hover its button to the project's tree, a bar of its part of the biggest, its size and
//! its share of the folder.

use i18n::tr;
use icons::IconId;
use kernel::Rgba;
use ui_components::Palette;
use ui_components::list_view::{
    Decoration, Decorations, Lead, ListLook, ListSource, ListView, Row, RowIcon,
};

use folder_sizes_domain::Node;

/// A row's height (logical pixels): roomier than a tree's, the bar beside the texts.
const ROW_HEIGHT: f32 = 34.0;

/// The bar's share of the list's width, and the narrowest and widest it gets (logical
/// pixels): the names keep the rest.
const BAR_SHARE: f32 = 0.32;
const BAR_LEAST: f32 = 60.0;
const BAR_MOST: f32 = 320.0;

/// The room an entry's name keeps at least (logical pixels): in a narrow list the
/// decorations that would take it go, the bar first, the size and the share last.
const NAME_LEAST: f32 = 120.0;

/// The decorations, the first the rightmost: the share, the size, the bar, the button to the
/// project's tree.
pub(super) const LOCATE: usize = 3;

/// An entry's texts.
#[derive(Debug, Clone)]
struct Entry {
    /// Its name, or what several summed as one hold ("12 more folders").
    name: String,
    size: String,
    /// Its share of the folder ("68.3%").
    share: String,
    /// Its part of the biggest entry (0–1): its bar.
    part: f32,
    dir: bool,
    /// Several summed as one: no place of their own.
    other: bool,
    /// A folder listed apart: gone into by a click.
    enterable: bool,
}

/// The entries' texts, made when the folder shown changes, and their generation.
#[derive(Debug, Default)]
pub(super) struct Listed {
    entries: Vec<Entry>,
    generation: u64,
}

impl Listed {
    /// The entries of `node`, biggest first (as measured).
    pub(super) fn take(&mut self, node: Option<&Node>) {
        let (children, total) = node.map_or((&[][..], 0), |n| (&n.children[..], n.size));
        let biggest = children.first().map_or(1, |c| c.size).max(1);
        self.entries = children
            .iter()
            .map(|c| Entry {
                name: name(c),
                size: i18n::bytes(c.size),
                share: share(c.size, total),
                part: c.size as f32 / biggest as f32,
                dir: c.dir,
                other: c.other,
                enterable: c.dir && !c.other && !c.children.is_empty(),
            })
            .collect();
        self.generation += 1;
    }

    /// Entry `i` has a place of its own (not several summed as one).
    pub(super) fn has_place(&self, i: usize) -> bool {
        self.entries.get(i).is_some_and(|e| !e.other)
    }

    /// Entry `i` is gone into or opened by a click.
    pub(super) fn answers(&self, i: usize) -> bool {
        self.entries.get(i).is_some_and(|e| !e.other && (e.enterable || !e.dir))
    }
}

/// An entry's name: its own, or how many are summed in it.
fn name(node: &Node) -> String {
    if !node.other {
        return node.name.clone();
    }
    let count = node.name.parse::<u64>().unwrap_or(0);
    if node.dir {
        tr!("sizes.other_folders", count = count)
    } else {
        tr!("sizes.other_files", count = count)
    }
}

/// `size`'s share of `total`, as the user's locale writes it ("68,3%").
fn share(size: u64, total: u64) -> String {
    let share = if total > 0 { size as f64 * 100.0 / total as f64 } else { 0.0 };
    i18n::decimal(format!("{share:.1}%"))
}

/// What the rows are drawn with: the slices' colors (as the ring draws them, the rest's
/// last), the theme's muted text and hover, the file's icon, the bar's width (logical pixels). Kept by the view
/// and made again only when the theme or the width changes, so a row is whole outside a
/// paint too.
#[derive(Debug, Clone)]
pub(super) struct Colors {
    pub(super) slices: [Rgba; super::SLICES + 1],
    pub(super) muted: Rgba,
    /// The fill of a row lit from the ring (as the mouse lights one).
    pub(super) lit: Rgba,
    pub(super) file: Option<IconId>,
    /// The list's width it was made for, and the bar's width fitted to it (logical pixels).
    pub(super) width: f32,
    pub(super) bar: f32,
}

impl Colors {
    /// The colors of `palette` (the ring's look made from it), the bar fitted to `width`.
    pub(super) fn of(palette: &Palette, (file, width): (Option<IconId>, f32)) -> Self {
        let ds = ui_components::ds::Ctx::new(palette, 1.0);
        let look = ui_components::charts::ChartLook::new(&ds, palette.editor_background);
        Self {
            slices: super::slice_colors(&look, palette.text_muted),
            muted: palette.text_muted,
            lit: palette.tree_hover,
            file,
            width,
            bar: (width * BAR_SHARE).clamp(BAR_LEAST, BAR_MOST),
        }
    }
}

impl Default for Colors {
    fn default() -> Self {
        Self::of(&Palette::dark(), (None, 0.0))
    }
}

/// The list's source: the entries, how they're drawn, the row under the mouse (its button
/// shown, lit while the mouse is on it) and the one lit from the ring.
pub(super) struct Entries<'a> {
    pub(super) listed: &'a Listed,
    pub(super) colors: &'a Colors,
    pub(super) hovered: Option<usize>,
    pub(super) on_locate: bool,
    pub(super) lit: Option<usize>,
}

impl ListSource for Entries<'_> {
    type Key = usize;

    fn generation(&self) -> u64 {
        self.listed.generation
    }

    fn len(&self) -> usize {
        self.listed.entries.len()
    }

    fn key(&self, i: usize) -> usize {
        i
    }

    fn row(&self, i: usize) -> Row<'_> {
        let e = &self.listed.entries[i];
        let c = self.colors;
        let color = c.slices[i.min(super::SLICES)];
        let icon = match (e.dir, c.file) {
            (true, _) => RowIcon::Folder { name: "folder", color: c.muted },
            (false, Some(id)) => RowIcon::Icon { id, color: c.muted },
            (false, None) => RowIcon::None,
        };
        let hovered = self.hovered == Some(i);
        let locate = Decoration::Ghost {
            icon: "crosshair",
            on: true,
            hovered: hovered && self.on_locate,
            shown: hovered && !e.other,
        };
        let bar = Decoration::Bar { share: e.part, color, width: c.bar };
        let share = Decoration::Tinted { text: &e.share, color: c.muted };
        let mut row = Row::new(&e.name)
            .icon(icon)
            .lead(Some(Lead::Swatch(color)))
            .decorations(Decorations::of(&[share, Decoration::Text(&e.size), bar, locate]));
        if !e.enterable {
            row = row.color(Some(c.muted));
        }
        // Its slice lit in the ring: lit as the mouse lights a row.
        if self.lit == Some(i) && !hovered {
            row = row.tint(Some(c.lit));
        }
        row
    }
}

/// The entries' list, made with its look (a view made by `Default` has it from the start).
#[derive(Debug)]
pub(super) struct EntryList(pub(super) ListView<usize>);

impl Default for EntryList {
    fn default() -> Self {
        Self(ListView::new(ListLook {
            row_height: ROW_HEIGHT,
            label_room: Some(NAME_LEAST),
            ..ListLook::default()
        }))
    }
}
