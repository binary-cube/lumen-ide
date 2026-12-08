//! The rows a closing folder held, kept while they slide back under it: a source keeping its
//! folds lists them no more, and a folder at the end of a list has no rows after it to show
//! the slide. Copied once, at the fold, and only as many as the list's height shows; let go
//! when the slide ends.

use kernel::Rgba;

use super::{Decoration, Decorations, IconId, LabelCut, MOST_DECORATIONS, Row, RowIcon, RowKind};
use crate::ds::Tone;

/// A row gone, as it was drawn: its key, depth and fold, what it showed.
#[derive(Debug, Clone)]
pub(crate) struct Ghost<K> {
    pub(crate) key: K,
    pub(crate) depth: usize,
    pub(crate) folder: Option<bool>,
    label: String,
    detail: Option<String>,
    subtitle: Option<String>,
    /// Its subtitle in the code font, its tags before its detail.
    texts_look: (bool, bool),
    icon: Pictured,
    look: Look,
    decorations: Vec<Decorated>,
    tags: Vec<Decorated>,
}

/// A row's icon, owned.
#[derive(Debug, Clone)]
enum Pictured {
    None,
    Icon { id: IconId, color: Rgba },
    Folder { name: String, color: Rgba },
    Sign(crate::ds::Sign),
    Avatar { name: String, color: Rgba, size: f32, mark: Option<crate::ds::AvatarMark> },
    Glyph { text: String, color: Rgba },
    Word { text: String, color: Rgba },
}

/// A decoration, owned.
#[derive(Debug, Clone)]
enum Decorated {
    Badge { text: String, tone: Tone },
    Colored { text: String, color: Rgba },
    Count(usize),
    Text(String),
    Tinted { text: String, color: Rgba },
    Sign(crate::ds::Sign),
    Button { text: String, tone: Tone, hovered: bool },
    Icon { id: IconId, color: Rgba },
    Ghost { icon: String, on: bool, hovered: bool, shown: bool },
    Dot(Rgba),
    Bar { share: f32, color: Rgba, width: f32 },
    Busy,
    Empty,
}

/// What a row's label and marks look like.
#[derive(Debug, Clone, Copy)]
struct Look {
    strong: bool,
    muted: bool,
    current: bool,
    kind: RowKind,
    mark: Option<Rgba>,
    flag: Option<Rgba>,
    color: Option<Rgba>,
    icon_dot: Option<Rgba>,
    lead: Option<super::Lead>,
    tint: Option<Rgba>,
    check: Option<bool>,
    check_locked: bool,
    dimmed: bool,
    cut: LabelCut,
    struck: bool,
    detail_color: Option<Rgba>,
    after: Option<(IconId, Rgba)>,
    quiet: Option<f32>,
    height: Option<f32>,
    code: bool,
}

impl<K> Ghost<K> {
    /// Row `row` (`key`, at `depth`, folded as `folder` says), kept.
    pub(crate) fn of(key: K, row: &Row<'_>, (depth, folder): (usize, Option<bool>)) -> Self {
        let icon = match row.icon {
            RowIcon::None => Pictured::None,
            RowIcon::Icon { id, color } => Pictured::Icon { id, color },
            RowIcon::Folder { name, color } => Pictured::Folder { name: name.to_owned(), color },
            RowIcon::Sign(sign) => Pictured::Sign(sign),
            RowIcon::Avatar { name, color, size, mark } => {
                Pictured::Avatar { name: name.to_owned(), color, size, mark }
            }
            RowIcon::Glyph { text, color } => Pictured::Glyph { text: text.to_owned(), color },
            RowIcon::Word { text, color } => Pictured::Word { text: text.to_owned(), color },
        };
        let (decorations, tags) = (kept(&row.decorations), kept(&row.tags));
        let look = Look {
            strong: row.strong,
            muted: row.muted,
            current: row.current,
            kind: row.kind,
            mark: row.mark,
            flag: row.flag,
            color: row.color,
            icon_dot: row.icon_dot,
            lead: row.lead,
            tint: row.tint,
            check: row.check,
            check_locked: row.check_locked,
            dimmed: row.dimmed,
            cut: row.cut,
            struck: row.struck,
            detail_color: row.detail_color,
            after: row.after,
            quiet: row.quiet,
            height: row.height,
            code: row.code,
        };
        Self {
            key,
            depth,
            folder,
            label: row.label.to_owned(),
            detail: row.detail.map(str::to_owned),
            subtitle: row.subtitle.map(str::to_owned),
            texts_look: (row.subtitle_code, row.tags_first),
            icon,
            look,
            decorations,
            tags,
        }
    }

    /// The height its row said (`Row::height`).
    pub(crate) fn height(&self) -> Option<f32> {
        self.look.height
    }

    /// It was a title's (as high as the list's titles).
    pub(crate) fn is_header(&self) -> bool {
        self.look.kind == RowKind::Header
    }

    /// The row as it was.
    pub(crate) fn row(&self) -> Row<'_> {
        let icon = match &self.icon {
            Pictured::None => RowIcon::None,
            Pictured::Icon { id, color } => RowIcon::Icon { id: *id, color: *color },
            Pictured::Folder { name, color } => RowIcon::Folder { name, color: *color },
            Pictured::Sign(sign) => RowIcon::Sign(*sign),
            Pictured::Avatar { name, color, size, mark } => {
                RowIcon::Avatar { name, color: *color, size: *size, mark: *mark }
            }
            Pictured::Glyph { text, color } => RowIcon::Glyph { text, color: *color },
            Pictured::Word { text, color } => RowIcon::Word { text, color: *color },
        };
        let look = self.look;
        let mut row = Row::new(&self.label)
            .icon(icon)
            .strong(look.strong)
            .muted(look.muted)
            .current(look.current)
            .mark(look.mark)
            .flag(look.flag)
            .color(look.color)
            .icon_dot(look.icon_dot)
            .lead(look.lead)
            .tint(look.tint)
            .check(look.check)
            .check_locked(look.check_locked)
            .dimmed(look.dimmed)
            .cut(look.cut)
            .struck(look.struck)
            .detail_color(look.detail_color)
            .after(look.after)
            .quiet(look.quiet)
            .height(look.height)
            .code(look.code)
            .decorations(lent(&self.decorations))
            .tags(lent(&self.tags));
        row.kind = look.kind;
        row.detail = self.detail.as_deref();
        row.subtitle = self.subtitle.as_deref();
        (row.subtitle_code, row.tags_first) = self.texts_look;
        row
    }
}

/// A row's decorations kept, owning their texts.
fn kept(decorations: &Decorations<'_>) -> Vec<Decorated> {
    decorations
        .iter()
        .map(|d| match *d {
            Decoration::Badge { text, tone } => Decorated::Badge { text: text.into(), tone },
            Decoration::Colored { text, color } => Decorated::Colored { text: text.into(), color },
            Decoration::Count(n) => Decorated::Count(n),
            Decoration::Text(text) => Decorated::Text(text.into()),
            Decoration::Tinted { text, color } => Decorated::Tinted { text: text.into(), color },
            Decoration::Sign(sign) => Decorated::Sign(sign),
            Decoration::Button { text, tone, hovered } => {
                Decorated::Button { text: text.into(), tone, hovered }
            }
            Decoration::Icon { id, color } => Decorated::Icon { id, color },
            Decoration::Ghost { icon, on, hovered, shown } => {
                Decorated::Ghost { icon: icon.into(), on, hovered, shown }
            }
            Decoration::Dot(color) => Decorated::Dot(color),
            Decoration::Bar { share, color, width } => Decorated::Bar { share, color, width },
            Decoration::Busy => Decorated::Busy,
            Decoration::Empty => Decorated::Empty,
        })
        .collect()
}

/// Kept decorations lent to a row as it was.
fn lent(kept: &[Decorated]) -> Decorations<'_> {
    let mut held = [Decoration::Empty; MOST_DECORATIONS];
    for (slot, d) in held.iter_mut().zip(kept) {
        *slot = match d {
            Decorated::Badge { text, tone } => Decoration::Badge { text, tone: *tone },
            Decorated::Colored { text, color } => Decoration::Colored { text, color: *color },
            Decorated::Count(n) => Decoration::Count(*n),
            Decorated::Text(text) => Decoration::Text(text),
            Decorated::Tinted { text, color } => Decoration::Tinted { text, color: *color },
            Decorated::Sign(sign) => Decoration::Sign(*sign),
            Decorated::Button { text, tone, hovered } => {
                Decoration::Button { text, tone: *tone, hovered: *hovered }
            }
            Decorated::Icon { id, color } => Decoration::Icon { id: *id, color: *color },
            Decorated::Ghost { icon, on, hovered, shown } => {
                Decoration::Ghost { icon, on: *on, hovered: *hovered, shown: *shown }
            }
            Decorated::Dot(color) => Decoration::Dot(*color),
            Decorated::Bar { share, color, width } => {
                Decoration::Bar { share: *share, color: *color, width: *width }
            }
            Decorated::Busy => Decoration::Busy,
            Decorated::Empty => Decoration::Empty,
        };
    }
    Decorations::of(&held[..kept.len().min(MOST_DECORATIONS)])
}
