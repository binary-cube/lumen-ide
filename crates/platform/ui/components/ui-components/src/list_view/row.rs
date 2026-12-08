//! What a row shows, as its source gives it (a DTO borrowed from the source, asked only for
//! the rows in view): its label, icon, detail, tone, kind, a color mark, a flag, an icon after
//! its label, and the decorations on its right — held in the row itself, so a source makes them as it's asked
//! and keeps nothing for them.

use kernel::Rgba;

use super::IconId;
use crate::ds::Tone;

/// What a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowKind {
    /// A row to choose and open (a folder is one too: a section that folds is a strong one).
    #[default]
    Item,
    /// A title between rows (REMOTES): never chosen, passed over by the keys, no highlight;
    /// it holds the top-level rows under it, up to the next (a row dropped on it or beside
    /// them goes into it: `DropInto::Folder` with its key).
    Header,
    /// A line saying something about the rows around it (nothing in a section): muted, never
    /// chosen, passed over by the keys.
    Note,
}

/// A row's icon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RowIcon<'a> {
    None,
    /// An icon of the set, in its color.
    Icon {
        id: IconId,
        color: Rgba,
    },
    /// A folder's: the icon set's for `name` (open or closed as the tree says), in `color`
    /// unless the set draws its own.
    Folder {
        name: &'a str,
        color: Rgba,
    },
    /// A sign on its badge (`ds::sign_badge`: a changed file's state), in the icon's place.
    Sign(crate::ds::Sign),
    /// A letter standing for its kind (`ƒ` a function, `C` a class), in the code font,
    /// centered in the icon's place: a file's declarations.
    Glyph {
        text: &'a str,
        color: Rgba,
    },
    /// A short word in its icon's place, in its color (a request's method: `GET`, `DELETE`),
    /// in the small code font, bold; its room at least a column's, so the labels after the
    /// short ones line up.
    Word {
        text: &'a str,
        color: Rgba,
    },
    /// A name's avatar (`ds::Avatar`: its initials, solid), `size` logical pixels, a sign on
    /// its corner: a project's.
    Avatar {
        name: &'a str,
        color: Rgba,
        size: f32,
        mark: Option<crate::ds::AvatarMark>,
    },
}

/// A mark before a row's icon, in a color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lead {
    /// A small dot (a session not read yet).
    Dot(Rgba),
    /// A small rounded square: the color of what it stands for elsewhere (a chart's slice,
    /// the list its legend).
    Swatch(Rgba),
}

/// What a row shows on its right, in a column of its own aligned across the rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decoration<'a> {
    /// A pill in a tone (PROD in the danger color).
    Badge { text: &'a str, tone: Tone },
    /// A pill in a color of its own (a label the user colored: a note's `bug` in red).
    Colored { text: &'a str, color: Rgba },
    /// A number, muted (what a folder holds).
    Count(usize),
    /// A short text, muted.
    Text(&'a str),
    /// A short text in a color of its own (`↗1` to push in the accent).
    Tinted { text: &'a str, color: Rgba },
    /// A sign on its badge (`ds::sign_badge`: a changed file's state).
    Sign(crate::ds::Sign),
    /// An action on the row, as a soft button (Revert): found by its owner with
    /// `ListView::decoration_at`, lit while `hovered`. A row shows it while it's chosen or
    /// under the mouse; the others keep its column `Empty`.
    Button { text: &'a str, tone: Tone, hovered: bool },
    /// An icon in a color (a service that failed: the danger's alert), found with
    /// `ListView::decoration_at` for its tooltip.
    Icon { id: IconId, color: Rgba },
    /// An icon's button, transparent (`ds::ButtonKind::Ghost`): muted at rest, in the accent
    /// while `on` (a favorite's star, or one under the mouse), its hover fill while `hovered`; found by its owner with
    /// `ListView::decoration_at`. Not `shown`: its room kept, nothing drawn (a star shown
    /// only on a favorite or the row under the mouse: the titles don't move).
    Ghost { icon: &'a str, on: bool, hovered: bool, shown: bool },
    /// A small dot in a color (a terminal's program running: the theme's "all good").
    Dot(Rgba),
    /// A bar filled by `share` (0–1) in `color` over a faint track, `width` logical pixels
    /// (its owner fits it to the list): an entry's part of the biggest.
    Bar { share: f32, color: Rgba, width: f32 },
    /// A spinner turning by the clock (a service running); its owner says it's loading, so
    /// frames come at the loader's pace.
    Busy,
    /// Nothing: its column kept, so the next ones line up with the rows that have one (PROD
    /// in one column, whether a row has a count or not).
    Empty,
}

/// Where a label too long for its room is cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LabelCut {
    /// At its end (`A long tit…`).
    #[default]
    End,
    /// A file's name, in its middle, its extension kept (`long_na…me.php`).
    FileName,
    /// A path: its folders first, its file's name kept (`src/…/Shop.php`).
    Path,
    /// At its start, its end kept (`…/Service/Chat`: folders folded onto one row).
    Start,
}

/// What a source draws its rows' icons and colors with, known only while the list paints
/// (elsewhere — the keys, the mouse — a row needs none): the icon set and the palette.
#[derive(Clone, Copy)]
pub struct RowLook<'a> {
    pub icons: &'a icons::Icons,
    pub palette: &'a crate::Palette,
}

impl std::fmt::Debug for RowLook<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RowLook").finish_non_exhaustive()
    }
}

impl RowLook<'_> {
    /// Icon `name` of the set (the plain file's if it lacks it) in `color`.
    pub fn icon(&self, name: &str, color: Rgba) -> RowIcon<'static> {
        RowIcon::Icon { id: self.icons.id_or_file(name), color }
    }

    /// Icon `name` in the accent (`accent`: the current item's) or muted.
    pub fn icon_toned(&self, name: &str, accent: bool) -> RowIcon<'static> {
        let p = self.palette;
        self.icon(name, if accent { p.accent } else { p.text_muted })
    }

    /// A changed file's state's sign (`None`: the icon set lacks it).
    pub fn change(&self, state: crate::changed_files::ChangeState) -> Option<crate::ds::Sign> {
        crate::ds::Sign::of_change(state, (self.icons, self.palette))
    }
}

/// The most decorations a row shows (a column kept for each).
pub const MOST_DECORATIONS: usize = 5;

/// A row's decorations, held in the row itself (a source makes them as it's asked for a row,
/// nothing kept for them): the first the rightmost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decorations<'a> {
    held: [Option<Decoration<'a>>; MOST_DECORATIONS],
}

impl<'a> Decorations<'a> {
    pub const NONE: Self = Self { held: [None; MOST_DECORATIONS] };

    /// The first [`MOST_DECORATIONS`] of `all`.
    pub fn of(all: &[Decoration<'a>]) -> Self {
        let mut held = [None; MOST_DECORATIONS];
        for (slot, d) in held.iter_mut().zip(all) {
            *slot = Some(*d);
        }
        Self { held }
    }

    /// Each, the rightmost first.
    pub fn iter(&self) -> impl Iterator<Item = &Decoration<'a>> {
        self.held.iter().flatten()
    }
}

impl<'a> From<&[Decoration<'a>]> for Decorations<'a> {
    fn from(all: &[Decoration<'a>]) -> Self {
        Self::of(all)
    }
}

impl<'a, const N: usize> From<&[Decoration<'a>; N]> for Decorations<'a> {
    fn from(all: &[Decoration<'a>; N]) -> Self {
        Self::of(all)
    }
}

/// What a row shows (asked only for the rows in view).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row<'a> {
    pub label: &'a str,
    pub icon: RowIcon<'a>,
    /// A muted text after the label, on its line (`PostgreSQL · every project`).
    pub detail: Option<&'a str>,
    /// Its label bold.
    pub strong: bool,
    /// Its label muted.
    pub muted: bool,
    /// The current item (the branch checked out, the file open): its label in the accent,
    /// apart from the row chosen.
    pub current: bool,
    pub kind: RowKind,
    /// A colored mark down its start (the color it was given).
    pub mark: Option<Rgba>,
    /// A dot after its label in this color (changes not saved yet).
    pub flag: Option<Rgba>,
    /// Its label in this color (an error's, a row less important than its folder's), over
    /// `current` and `muted`.
    pub color: Option<Rgba>,
    /// What's in force now besides the row chosen (the branches a log shows): its fill
    /// the accent's, faint.
    pub lit: bool,
    /// Its fill at rest in a color of its own (a color label it was given), under the
    /// highlight of the row chosen.
    pub tint: Option<Rgba>,
    /// A dot on its icon's bottom right corner in this color (a state: a link open, one
    /// that failed), ringed in what's under it.
    pub icon_dot: Option<Rgba>,
    /// A mark before its icon (a session not read yet, a chart's slice it stands for).
    pub lead: Option<Lead>,
    /// A checkbox before its icon, ticked or not (a file to commit); a click on it is
    /// `ListEvent::Checked`, never a choice.
    pub check: Option<bool>,
    /// Its checkbox drawn off limits (decided by a folder above it: what the folder says
    /// holds); a click on it is still `ListEvent::Checked`, its owner weighing it.
    pub check_locked: bool,
    /// Its icon at half its alpha (what isn't there yet: a remote file not brought).
    pub dimmed: bool,
    /// Where its label is cut when it doesn't fit (see [`LabelCut`]).
    pub cut: LabelCut,
    /// The bytes of its label where each character found by a search starts (a fuzzy search's
    /// letters), drawn in the accent while the label isn't cut; empty: what the tree's own
    /// filter matched, if any.
    pub found: &'a [usize],
    /// Its label struck through (a file deleted).
    pub struck: bool,
    /// Its detail in this color (a failure's note in the warning's), muted otherwise.
    pub detail_color: Option<Rgba>,
    /// A small icon right after its label, in its color (where a copy stands: a cloud, a
    /// conflict); its place is told for a tooltip (`ListView::after_at`).
    pub after: Option<(IconId, Rgba)>,
    /// Its label's alpha while it isn't chosen (a row quieter than its folder's); chosen, it's
    /// whole.
    pub quiet: Option<f32>,
    /// On its right, one column each (the first the rightmost's left neighbour…): see
    /// [`Decoration`].
    pub decorations: Decorations<'a>,
    /// Badges right after its detail (or its label), left to right: what a row is (a version
    /// kept on a save, the one matching the file), read with its text rather than lined up.
    pub tags: Decorations<'a>,
    /// Its own height (logical pixels; `ListLook::own_heights`): a project on two lines among
    /// one-line actions. `None`: the list's (`row_height`, a title's `header_height`). The
    /// same for a row while its source's generation holds (the tops are summed once for it).
    pub height: Option<f32>,
    /// A second line under the label, small and muted (a project's path, a session's
    /// windows); the label then sits above the row's middle, its detail and tags with it.
    /// A row with one is as high as two lines need (`Row::height`).
    pub subtitle: Option<&'a str>,
    /// Its label in the code font (a declaration's signature); off, the UI's.
    pub code: bool,
    /// Its subtitle in the code font (a line of code found), small; off, the UI's.
    pub subtitle_code: bool,
    /// Its tags right after its label, its detail after them (a file's name, the line
    /// found in it, then its folder); off, after its detail.
    pub tags_first: bool,
}

impl<'a> Row<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: RowIcon::None,
            detail: None,
            strong: false,
            muted: false,
            current: false,
            kind: RowKind::Item,
            mark: None,
            flag: None,
            color: None,
            icon_dot: None,
            lead: None,
            lit: false,
            tint: None,
            check: None,
            check_locked: false,
            dimmed: false,
            cut: LabelCut::End,
            found: &[],
            struck: false,
            detail_color: None,
            after: None,
            quiet: None,
            decorations: Decorations::NONE,
            tags: Decorations::NONE,
            height: None,
            subtitle: None,
            subtitle_code: false,
            tags_first: false,
            code: false,
        }
    }

    /// Its label in the code font.
    #[must_use]
    pub fn code(mut self, code: bool) -> Self {
        self.code = code;
        self
    }

    /// A line saying something (see [`RowKind::Note`]).
    #[must_use]
    pub fn note(mut self) -> Self {
        self.kind = RowKind::Note;
        self
    }

    #[must_use]
    pub fn mark(mut self, mark: Option<Rgba>) -> Self {
        self.mark = mark;
        self
    }

    #[must_use]
    pub fn flag(mut self, flag: Option<Rgba>) -> Self {
        self.flag = flag;
        self
    }

    #[must_use]
    pub fn color(mut self, color: Option<Rgba>) -> Self {
        self.color = color;
        self
    }

    #[must_use]
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    #[must_use]
    pub fn tint(mut self, tint: Option<Rgba>) -> Self {
        self.tint = tint;
        self
    }

    #[must_use]
    pub fn icon_dot(mut self, dot: Option<Rgba>) -> Self {
        self.icon_dot = dot;
        self
    }

    #[must_use]
    pub fn lead(mut self, lead: Option<Lead>) -> Self {
        self.lead = lead;
        self
    }

    #[must_use]
    pub fn check(mut self, check: Option<bool>) -> Self {
        self.check = check;
        self
    }

    #[must_use]
    pub fn check_locked(mut self, locked: bool) -> Self {
        self.check_locked = locked;
        self
    }

    #[must_use]
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// Its label a file's name: cut in its middle ([`LabelCut::FileName`]).
    #[must_use]
    pub fn file_name(mut self, file_name: bool) -> Self {
        self.cut = if file_name { LabelCut::FileName } else { LabelCut::End };
        self
    }

    #[must_use]
    pub fn cut(mut self, cut: LabelCut) -> Self {
        self.cut = cut;
        self
    }

    #[must_use]
    pub fn found(mut self, found: &'a [usize]) -> Self {
        self.found = found;
        self
    }

    #[must_use]
    pub fn struck(mut self, struck: bool) -> Self {
        self.struck = struck;
        self
    }

    #[must_use]
    pub fn detail_color(mut self, color: Option<Rgba>) -> Self {
        self.detail_color = color;
        self
    }

    #[must_use]
    pub fn after(mut self, after: Option<(IconId, Rgba)>) -> Self {
        self.after = after;
        self
    }

    #[must_use]
    pub fn quiet(mut self, alpha: Option<f32>) -> Self {
        self.quiet = alpha;
        self
    }

    /// A title between rows (see [`RowKind::Header`]).
    #[must_use]
    pub fn header(mut self) -> Self {
        self.kind = RowKind::Header;
        self
    }

    #[must_use]
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: RowIcon<'a>) -> Self {
        self.icon = icon;
        self
    }

    #[must_use]
    pub fn detail(mut self, detail: &'a str) -> Self {
        self.detail = Some(detail);
        self
    }

    #[must_use]
    pub fn strong(mut self, strong: bool) -> Self {
        self.strong = strong;
        self
    }

    #[must_use]
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    #[must_use]
    pub fn decorations(mut self, decorations: impl Into<Decorations<'a>>) -> Self {
        self.decorations = decorations.into();
        self
    }

    /// A second line under its label (see [`Row::subtitle`]).
    pub fn subtitle(mut self, subtitle: Option<&'a str>) -> Self {
        self.subtitle = subtitle;
        self
    }

    #[must_use]
    pub fn subtitle_code(mut self, code: bool) -> Self {
        self.subtitle_code = code;
        self
    }

    #[must_use]
    pub fn tags_first(mut self, first: bool) -> Self {
        self.tags_first = first;
        self
    }

    /// Its own height, in logical pixels (see [`Row::height`]).
    pub fn height(mut self, height: Option<f32>) -> Self {
        self.height = height;
        self
    }

    /// Its badges after the detail, left to right (see [`Row::tags`]).
    pub fn tags(mut self, tags: impl Into<Decorations<'a>>) -> Self {
        self.tags = tags.into();
        self
    }
}
