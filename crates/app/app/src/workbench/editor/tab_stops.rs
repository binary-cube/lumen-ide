//! A snippet's places in the editor (an expansion's, a template's): Tab goes to the next,
//! ⇧Tab back, Esc or the last place ends it, and so does an edit or a cursor outside them.
//! The places follow the text through [`document::TabStops`]; the ones still to fill are
//! drawn outlined.

use std::ops::Range;

use super::super::*;

/// A tab's snippet session: its places, and the ranges drawn outlined (every place's but
/// the current one and the end, sorted), made again when the places move.
#[derive(Debug)]
pub(in crate::workbench) struct Session {
    stops: document::TabStops,
    pub(in crate::workbench) others: Vec<Range<usize>>,
}

impl Session {
    fn new(stops: document::TabStops) -> Self {
        let mut session = Self { stops, others: Vec::new() };
        session.outline();
        session
    }

    fn outline(&mut self) {
        self.others = self
            .stops
            .shown()
            .filter(|(_, current)| !current)
            .flat_map(|(place, _)| place.ranges.iter().cloned())
            .collect();
        self.others.sort_by_key(|r| (r.start, r.end));
    }

    /// The cursors are all in the current place's ranges (else the user went elsewhere).
    fn holds(&self, selections: &document::Selections) -> bool {
        let ranges = &self.stops.current().ranges;
        selections.iter().all(|s| {
            let r = s.range();
            ranges.iter().any(|p| p.start <= r.start && r.end <= p.end)
        })
    }
}

impl Tab {
    /// The session brought to the document's edits; let go when they left its places, or
    /// when the cursor went elsewhere (a click, the arrows): its outlines go with it.
    pub(in crate::workbench) fn sync_tab_stops(&mut self) {
        let Some(session) = self.tab_stops.as_mut() else { return };
        if session.stops.follow(&self.doc) && session.holds(self.doc.selections()) {
            session.outline();
        } else {
            self.tab_stops = None;
        }
    }
}

impl Workbench {
    /// The places of a text just inserted at `start` (`len` bytes long), gone through from
    /// the first.
    pub(in crate::workbench) fn begin_tab_stops(
        &mut self,
        text: &mut TextSystem,
        (places, (start, len)): (&code_intelligence::Places, (usize, usize)),
    ) {
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        let at = |r: &Range<usize>| start + r.start..start + r.end;
        let end = start + places.end.unwrap_or(len);
        let places = places
            .places
            .iter()
            .map(|p| document::Place {
                ranges: p.ranges.iter().map(at).collect(),
                choices: p.choices.clone(),
            })
            .collect();
        tab.tab_stops = document::TabStops::new(places, end, &tab.doc).map(Session::new);
        if let Some(session) = &tab.tab_stops {
            tab.doc.set_selections(session.stops.selections());
        }
        self.offer_choices(text);
    }

    /// The current place's ranges, every copy selected, when `range` is its first and it's a
    /// choice written in several places: an option chosen there goes into all of them.
    pub(in crate::workbench) fn choice_copies(
        &self,
        range: &Range<usize>,
    ) -> Option<document::Selections> {
        let session = self.tabs.get(self.active)?.tab_stops.as_ref()?;
        let place = session.stops.current();
        let mirrored = !place.choices.is_empty() && place.ranges.len() > 1;
        (mirrored && place.ranges.first() == Some(range)).then(|| session.stops.selections())
    }

    /// The current place's options, when it's a choice, in the completion list (accepted:
    /// written over the place's text, in every copy of it).
    fn offer_choices(&mut self, text: &mut TextSystem) {
        let Some(session) = self.tabs.get(self.active).and_then(|t| t.tab_stops.as_ref()) else {
            return;
        };
        let place = session.stops.current();
        let Some(range) = place.ranges.first().cloned() else { return };
        let items: Vec<code_intelligence::CompletionItem> = place
            .choices
            .iter()
            .map(|choice| {
                code_intelligence::CompletionItem::word(
                    choice,
                    code_intelligence::CompletionKind::Keyword,
                    None,
                )
            })
            .collect();
        if !items.is_empty() {
            self.show_completion(text, items, ("", range));
        }
    }

    /// Tab / ⇧Tab through the active tab's places, Esc ending them. `None`: no session (or
    /// the key isn't its), the key goes on.
    pub(in crate::workbench) fn tab_stop_key(
        &mut self,
        text: &mut TextSystem,
        key: EditKey,
    ) -> Option<bool> {
        let tab = self.tabs.get_mut(self.active)?;
        tab.sync_tab_stops();
        let session = tab.tab_stops.as_mut()?;
        let shift = match key {
            EditKey::Tab { shift } => shift,
            EditKey::Escape => {
                tab.tab_stops = None;
                return None;
            }
            _ => return None,
        };
        if !session.holds(tab.doc.selections()) {
            tab.tab_stops = None;
            return None;
        }
        let going = if shift {
            session.stops.back();
            true
        } else {
            session.stops.advance()
        };
        tab.doc.set_selections(session.stops.selections());
        if going {
            session.outline();
        } else {
            tab.tab_stops = None;
        }
        tab.view.reveal_cursor((&tab.doc, &tab.folds), (text, &self.palette));
        self.offer_choices(text);
        Some(true)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/editor/tab_stops.rs"]
mod tests;
