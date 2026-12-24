//! The details' columns (`ListLook::aligned_details`): each run of siblings has one, after the
//! widest of its labels. Worked out over every row shown, not only those in view, so a column
//! never moves while the list scrolls; made again only when the rows, the fonts or the scale
//! change.

use crate::ds::type_scale;
use std::hash::Hash;

use text_layout::{Font, TextSystem};

use super::{GAP, ListSource, ListView, ScenePen, Shape, parts};
use crate::ds;

/// A label estimated at least this share of its run's widest is measured for real: kerning
/// makes a label differ from its letters' widths by less.
const NEAR_WIDEST: f32 = 0.96;
/// The most labels of a run measured for real (thousands of names of one length).
const MOST_MEASURED: usize = 64;
/// The characters whose widths are kept by their code: ASCII's.
const ASCII: usize = 128;

/// The details' columns, kept under what they were worked out for.
#[derive(Debug, Default)]
pub(crate) struct Details {
    made_for: Option<MadeFor>,
    /// Each row shown's detail column, from its label; 0: none in its run.
    columns: Vec<f32>,
}

/// What the columns depend on: the rows shown (their stamp and count), the labels' fonts, the
/// scale.
#[derive(Debug, PartialEq)]
struct MadeFor {
    rows: (u64, usize),
    fonts: (Font, Font),
    scale: f32,
}

/// A run of siblings: its widest label, estimated then measured.
#[derive(Debug, Default, Clone, Copy)]
struct Run {
    estimated: f32,
    measured: f32,
    /// How many of its labels were measured.
    count: usize,
}

/// The letters' widths in one font: each measured once.
struct Letters {
    font: Font,
    widths: [Option<f32>; ASCII],
}

impl Letters {
    fn new(font: Font) -> Self {
        Self { font, widths: [None; ASCII] }
    }

    /// A label's width, from its letters' (kerning left out).
    fn estimate(&mut self, text: &mut TextSystem, label: &str) -> f32 {
        let mut buffer = [0_u8; 4];
        let mut width = 0.0;
        for c in label.chars() {
            let known = self.widths.get_mut(c as usize);
            if let Some(Some(w)) = known {
                width += *w;
                continue;
            }
            let w = text.shape_line(c.encode_utf8(&mut buffer), &self.font).width;
            if let Some(kept) = known {
                *kept = Some(w);
            }
            width += w;
        }
        width
    }
}

impl<K: Clone + Eq + Hash> ListView<K> {
    /// Where row `n`'s detail starts from its label, when details line up (`None`: right
    /// after it).
    pub(crate) fn detail_column(&self, n: usize) -> Option<f32> {
        self.details.columns.get(n).copied().filter(|c| *c > 0.0)
    }

    /// The details' columns for every row shown: a run is the rows at one level under the same
    /// row, an opened one's rows between them leaving it whole. Nothing is done while what
    /// they depend on is the same.
    pub(super) fn align_details<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (source, shape): (&S, &dyn Shape),
    ) {
        if !self.look.aligned_details {
            return;
        }
        let made_for = MadeFor {
            rows: (shape.stamp(), shape.len()),
            fonts: (pen.ds.ui_font(type_scale::BODY), pen.ds.code_font(parts::CODE_FONT)),
            scale: pen.ds.scale,
        };
        if self.details.made_for.as_ref() == Some(&made_for) {
            return;
        }
        // Never nearer than asked (the gap after the label counted in it).
        let least = self.look.detail_from.map_or(0.0, |f| pen.ds.px(f) - pen.ds.px(GAP));
        self.details.columns = worked_out((pen.text, pen.ds), (source, shape), least);
        self.details.made_for = Some(made_for);
    }
}

/// Each row's detail column, at least `least`. The widest label is found from its letters'
/// widths: only the few that may be it are shaped, whatever the list's length.
fn worked_out<S: ListSource + ?Sized>(
    (text, ds): (&mut TextSystem, &ds::Ctx<'_>),
    (source, shape): (&S, &dyn Shape),
    least: f32,
) -> Vec<f32> {
    let mut runs: Vec<Run> = Vec::new();
    // The runs still open, by level (the deepest last).
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut letters: Vec<Letters> = Vec::new();
    // Each row's run, and its label's estimated width (0: no detail, it counts for nothing).
    let mut rows: Vec<(usize, f32)> = Vec::with_capacity(shape.len());
    for n in 0..shape.len() {
        // The runs open at deeper levels end here; this level's goes on, or starts.
        let depth = shape.depth(n);
        while open.last().is_some_and(|(d, _)| *d > depth) {
            open.pop();
        }
        let run = match open.last() {
            Some((d, run)) if *d == depth => *run,
            _ => {
                runs.push(Run::default());
                open.push((depth, runs.len() - 1));
                runs.len() - 1
            }
        };
        let row = source.row(shape.source(n));
        let mut width = 0.0;
        if row.detail.is_some() {
            let font = parts::label_font(ds, &row);
            let of = letters.iter().position(|l| l.font == font).unwrap_or_else(|| {
                letters.push(Letters::new(font));
                letters.len() - 1
            });
            width = letters[of].estimate(text, row.label);
            runs[run].estimated = runs[run].estimated.max(width);
        }
        rows.push((run, width));
    }
    for (n, (run, width)) in rows.iter().enumerate() {
        let run = &mut runs[*run];
        let near = *width > 0.0 && *width >= run.estimated * NEAR_WIDEST;
        if near && run.count < MOST_MEASURED {
            let row = source.row(shape.source(n));
            let real = text.shape_line(row.label, &parts::label_font(ds, &row)).width;
            run.measured = run.measured.max(real);
            run.count += 1;
        }
    }
    rows.iter().map(|(run, _)| runs[*run].measured.max(least)).collect()
}
