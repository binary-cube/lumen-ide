//! What a Task Manager view lists from, on the state's framework (plan 104t): the look shown
//! (the hub's last, or the tests' made-up one), what the view chose (sorting, filter, folded
//! groups, grouping, opened parts) and whether it's paused (a look coming then waits, the last
//! one). The list itself is made from the two stamps by the view (`reactive::Derived`): once
//! per look or change, never while drawing, never per frame.

use std::sync::Arc;

use reactive::{Model, Tracked, Write};

use crate::collector::{Frame, Tick};
use crate::model::{Column, GroupKey, Grouping, ViewState};

/// A look as shown: its frame and its number (0: none yet).
#[derive(Debug, Clone, Default)]
pub struct Look {
    pub frame: Arc<Frame>,
    pub number: u64,
}

/// A view's list, before it's laid out.
#[derive(Debug, Default)]
pub struct Listing {
    /// The look shown.
    pub look: Tracked<Look>,
    /// What the view chose.
    pub state: Tracked<ViewState>,
    /// Paused: what's shown stays.
    pub paused: Tracked<bool>,
    /// The last look that came while paused (shown when resumed).
    waiting: Option<Tick>,
}

/// What reaches a view's list.
#[derive(Debug)]
pub enum ListingMessage {
    /// A new look (kept aside while paused).
    Look(Tick),
    /// Paused or resumed (resumed: the look kept aside shown).
    Pause(bool),
    /// Sorted by `column`: the other way round if it already is (else the largest first,
    /// the name A to Z).
    Sort(Column),
    /// Found by this filter.
    Filter(String),
    /// A group folded or opened.
    Fold(GroupKey),
    /// A part's programs listed under it, or not.
    Expand(String),
    /// Grouped so.
    Group(Grouping),
    /// Its whole choice at once (a made-up Task Manager's scenario).
    State(ViewState),
}

impl Listing {
    /// A view's list, with what it chose first.
    pub fn new(state: ViewState) -> Self {
        Self { state: Tracked::new(state), ..Self::default() }
    }

    /// A look waits while paused.
    pub fn waiting(&self) -> Option<&Tick> {
        self.waiting.as_ref()
    }

    fn show(&mut self, tick: Tick, write: &mut Write) {
        self.look.set(write, Look { frame: tick.now, number: tick.generation });
    }
}

impl Model for Listing {
    type Message = ListingMessage;
    const NAME: &'static str = "task-manager-listing";

    fn apply(&mut self, message: ListingMessage, write: &mut Write) {
        match message {
            ListingMessage::Look(tick) if *self.paused.get() => self.waiting = Some(tick),
            ListingMessage::Look(tick) => self.show(tick, write),
            ListingMessage::Pause(paused) => {
                self.paused.set_if_changed(write, paused);
                if !paused && let Some(tick) = self.waiting.take() {
                    self.show(tick, write);
                }
            }
            ListingMessage::Sort(column) => self.state.update(write, |s| {
                s.sort = if s.sort.0 == column {
                    (column, !s.sort.1)
                } else {
                    // Names A to Z; numbers, the largest first.
                    (column, column != Column::Name)
                };
            }),
            ListingMessage::Filter(filter) => {
                if self.state.get().filter != filter {
                    self.state.update(write, |s| s.filter = filter);
                }
            }
            ListingMessage::Fold(key) => self.state.update(write, |s| {
                if !s.folded.remove(&key) {
                    s.folded.insert(key);
                }
            }),
            ListingMessage::Expand(key) => self.state.update(write, |s| {
                if !s.expanded.remove(&key) {
                    s.expanded.insert(key);
                }
            }),
            ListingMessage::Group(grouping) => {
                if self.state.get().grouping != grouping {
                    self.state.update(write, |s| s.grouping = grouping);
                }
            }
            ListingMessage::State(state) => self.state.set_if_changed(write, state),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/listing.rs"]
mod tests;
