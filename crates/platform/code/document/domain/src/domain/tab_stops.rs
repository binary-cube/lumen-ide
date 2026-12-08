//! A snippet's places in a document, while Tab goes through them (a state: the place the
//! cursor is in, the session over when it reaches the last or something is edited elsewhere).
//!
//! Each place may show in several ranges (the same number written twice: they're all chosen,
//! so what's typed goes into every one). The ranges follow the document's edits as its
//! selections do, by the changes since the version they were last seen at; an edit outside
//! the current place's ranges ends the session (the user went on writing elsewhere); one
//! wholly before the snippet only moves it.

use std::ops::Range;

use super::document::Document;
use super::edit::TextChange;
use super::selection::{Selection, Selections};

/// A place: its ranges in the document (the first is where the cursor goes) and its
/// options when it's a choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub ranges: Vec<Range<usize>>,
    pub choices: Vec<String>,
}

/// The places of a snippet just inserted, in the order Tab goes, the cursor in one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStops {
    /// In Tab's order; the last is where the cursor stays at the end.
    places: Vec<Place>,
    current: usize,
    /// The document's version the ranges were last brought to.
    version: u64,
}

impl TabStops {
    /// The places (in order) of a snippet in `doc` as it is now, and where the cursor stays
    /// at the end (`end`); the cursor in the first. `None`: no place to go through.
    pub fn new(places: Vec<Place>, end: usize, doc: &Document) -> Option<Self> {
        let places: Vec<Place> = places.into_iter().filter(|p| !p.ranges.is_empty()).collect();
        if places.is_empty() {
            return None;
        }
        let mut all = places;
        all.push(Place { ranges: std::iter::once(end..end).collect(), choices: Vec::new() });
        Some(Self { places: all, current: 0, version: doc.version() })
    }

    /// The place the cursor is in.
    pub fn current(&self) -> &Place {
        &self.places[self.current]
    }

    /// Every place but the end, with whether it's the current one (for drawing them).
    pub fn shown(&self) -> impl Iterator<Item = (&Place, bool)> {
        let last = self.places.len() - 1;
        self.places[..last].iter().enumerate().map(move |(i, p)| (p, i == self.current))
    }

    /// The current place's ranges, chosen: every one of them gets what's typed.
    pub fn selections(&self) -> Selections {
        let place = self.current();
        let items = place.ranges.iter().map(|r| Selection::new(r.start, r.end)).collect();
        Selections::new(items, 0)
    }

    /// The cursor goes to the next place; `false`: it reached the end (the session's over,
    /// the cursor where [`Self::selections`] says).
    pub fn advance(&mut self) -> bool {
        self.current = (self.current + 1).min(self.places.len() - 1);
        self.current + 1 < self.places.len()
    }

    /// The cursor goes back to the place before (stays in the first).
    pub fn back(&mut self) {
        self.current = self.current.saturating_sub(1);
    }

    /// The ranges brought to `doc`'s edits since they were last seen. `false`: the session's
    /// over (an edit outside the current place, or the edits are too old to follow).
    pub fn follow(&mut self, doc: &Document) -> bool {
        if doc.version() == self.version {
            return true;
        }
        let Some(changes) = doc.changes_since(self.version) else { return false };
        self.version = doc.version();
        changes.iter().all(|change| self.apply(change))
    }

    /// One change: inside the current place's ranges, or wholly before the snippet (an import
    /// a suggestion adds above it), every range moved by it.
    fn apply(&mut self, change: &TextChange) -> bool {
        let inside = self.places[self.current]
            .ranges
            .iter()
            .any(|r| r.start <= change.start && change.old_end <= r.end);
        let first = self.places.iter().flat_map(|p| &p.ranges).map(|r| r.start).min();
        let before = first.is_some_and(|first| change.old_end < first);
        if !inside && !before {
            return false;
        }
        let current = self.current;
        for (i, place) in self.places.iter_mut().enumerate() {
            for range in &mut place.ranges {
                *range = moved(range, change, i == current);
            }
        }
        true
    }
}

/// `range` after `change`: its own place's grows with what's typed in it (at its edges too);
/// another's keeps before the change or moves after it, an empty one at the change going
/// after what's typed.
fn moved(range: &Range<usize>, change: &TextChange, own: bool) -> Range<usize> {
    let shift = |at: usize| (at + change.new_end).saturating_sub(change.old_end);
    let containing = range.start <= change.start && change.old_end <= range.end;
    if own && containing {
        return range.start..shift(range.end);
    }
    let start = if range.start < change.start {
        range.start
    } else if range.start >= change.old_end {
        shift(range.start)
    } else {
        change.new_end
    };
    let inserted_at_end = range.end == change.start && change.old_end == change.start;
    let end = if range.end < change.start || (inserted_at_end && range.start < change.start) {
        range.end
    } else if range.end >= change.old_end {
        shift(range.end)
    } else {
        change.new_end
    };
    start..end.max(start)
}

#[cfg(test)]
#[path = "../../tests/unit/domain/tab_stops.rs"]
mod tests;
