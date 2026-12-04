//! A refactoring's plan as its page shows it: a place left out and chosen again, a file's
//! places chosen together, every place at once, the replacement following the name.

use std::path::PathBuf;

use reactive::Store;
use refactor::{Certainty, FilePlan, Occurrence};

use super::*;

/// A plan of one file with `count` places, all chosen.
fn plan_of(count: u32) -> Plan {
    let occurrence = |line: u32| Occurrence {
        range: 0..4,
        original: "send".into(),
        replacement: "post".into(),
        certainty: Certainty::Certain,
        chosen: true,
        line,
        line_text: "send();".into(),
        in_line: 0..4,
    };
    Plan {
        files: vec![FilePlan {
            path: PathBuf::from("/p/a.php"),
            occurrences: (0..count).map(occurrence).collect(),
        }],
        renames: Vec::new(),
    }
}

fn shown(count: u32) -> Store<PlanShown> {
    let mut store = Store::new(PlanShown::default());
    store.send(PlanMessage::Show(Some(Box::new(plan_of(count)))));
    store.drain();
    store
}

fn chosen(store: &Store<PlanShown>) -> usize {
    store.model().plan.get().as_ref().map_or(0, |p| p.chosen().0)
}

#[test]
fn a_place_is_left_out_and_chosen_again() {
    let mut store = shown(3);
    store.send(PlanMessage::Choose(PlanChoice::Toggle(Row::Place(0, 1))));
    store.drain();
    assert_eq!(chosen(&store), 2);
    store.send(PlanMessage::Choose(PlanChoice::Toggle(Row::Place(0, 1))));
    store.drain();
    assert_eq!(chosen(&store), 3);
}

#[test]
fn a_file_and_every_place_are_chosen_together() {
    let mut store = shown(3);
    // All of the file's chosen: its row leaves them all out.
    store.send(PlanMessage::Choose(PlanChoice::Toggle(Row::File(0))));
    store.drain();
    assert_eq!(chosen(&store), 0);
    // "Every place": all chosen again.
    store.send(PlanMessage::Choose(PlanChoice::All));
    store.drain();
    assert_eq!(chosen(&store), 3);
    store.send(PlanMessage::Choose(PlanChoice::All));
    store.drain();
    assert_eq!(chosen(&store), 0, "all chosen: every place left out");
}

#[test]
fn the_replacement_follows_the_name_and_nothing_is_chosen_without_a_plan() {
    let mut store = shown(2);
    store.send(PlanMessage::Replace("deliver".into()));
    store.drain();
    let plan = store.model().plan.get().clone().unwrap();
    assert!(plan.files[0].occurrences.iter().all(|o| o.replacement == "deliver"));
    let mut empty = Store::new(PlanShown::default());
    empty.send(PlanMessage::Choose(PlanChoice::All));
    empty.drain();
    assert!(empty.model().plan.get().is_none());
}
