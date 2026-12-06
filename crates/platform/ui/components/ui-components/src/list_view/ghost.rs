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
    icon: Pictured,
    look: Look,
    decorations: Vec<Decorated>,
}

/// A row's icon, owned.
#[derive(Debug, Clone)]
enum Pictured {
    None,
    Icon { id: IconId, color: Rgba },
    Folder { name: String, color: Rgba },
    Sign(crate::ds::Sign),
}

/// A decoration, owned.
#[derive(Debug, Clone)]
enum Decorated {
    Badge { text: String, tone: Tone },
    Count(usize),
    Text(String),
    Tinted { text: String, color: Rgba },
    Sign(crate::ds::Sign),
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
    check: Option<bool>,
    dimmed: bool,
    cut: LabelCut,
    struck: bool,
    detail_color: Option<Rgba>,
    after: Option<(IconId, Rgba)>,
    quiet: Option<f32>,
}

impl<K> Ghost<K> {
    /// Row `row` (`key`, at `depth`, folded as `folder` says), kept.
    pub(crate) fn of(key: K, row: &Row<'_>, (depth, folder): (usize, Option<bool>)) -> Self {
        let icon = match row.icon {
            RowIcon::None => Pictured::None,
            RowIcon::Icon { id, color } => Pictured::Icon { id, color },
            RowIcon::Folder { name, color } => Pictured::Folder { name: name.to_owned(), color },
            RowIcon::Sign(sign) => Pictured::Sign(sign),
        };
        let decorations = row
            .decorations
            .iter()
            .map(|d| match *d {
                Decoration::Badge { text, tone } => Decorated::Badge { text: text.into(), tone },
                Decoration::Count(n) => Decorated::Count(n),
                Decoration::Text(text) => Decorated::Text(text.into()),
                Decoration::Tinted { text, color } => {
                    Decorated::Tinted { text: text.into(), color }
                }
                Decoration::Sign(sign) => Decorated::Sign(sign),
                Decoration::Empty => Decorated::Empty,
            })
            .collect();
        let look = Look {
            strong: row.strong,
            muted: row.muted,
            current: row.current,
            kind: row.kind,
            mark: row.mark,
            flag: row.flag,
            color: row.color,
            icon_dot: row.icon_dot,
            check: row.check,
            dimmed: row.dimmed,
            cut: row.cut,
            struck: row.struck,
            detail_color: row.detail_color,
            after: row.after,
            quiet: row.quiet,
        };
        Self {
            key,
            depth,
            folder,
            label: row.label.to_owned(),
            detail: row.detail.map(str::to_owned),
            icon,
            look,
            decorations,
        }
    }

    /// The row as it was.
    pub(crate) fn row(&self) -> Row<'_> {
        let icon = match &self.icon {
            Pictured::None => RowIcon::None,
            Pictured::Icon { id, color } => RowIcon::Icon { id: *id, color: *color },
            Pictured::Folder { name, color } => RowIcon::Folder { name, color: *color },
            Pictured::Sign(sign) => RowIcon::Sign(*sign),
        };
        let mut held = [Decoration::Count(0); MOST_DECORATIONS];
        for (slot, d) in held.iter_mut().zip(&self.decorations) {
            *slot = match d {
                Decorated::Badge { text, tone } => Decoration::Badge { text, tone: *tone },
                Decorated::Count(n) => Decoration::Count(*n),
                Decorated::Text(text) => Decoration::Text(text),
                Decorated::Tinted { text, color } => Decoration::Tinted { text, color: *color },
                Decorated::Sign(sign) => Decoration::Sign(*sign),
                Decorated::Empty => Decoration::Empty,
            };
        }
        let count = self.decorations.len().min(MOST_DECORATIONS);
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
            .check(look.check)
            .dimmed(look.dimmed)
            .cut(look.cut)
            .struck(look.struck)
            .detail_color(look.detail_color)
            .after(look.after)
            .quiet(look.quiet)
            .decorations(Decorations::of(&held[..count]));
        row.kind = look.kind;
        row.detail = self.detail.as_deref();
        row
    }
}
