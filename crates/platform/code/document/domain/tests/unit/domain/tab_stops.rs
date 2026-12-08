use super::*;
use crate::commands;

/// A document holding `text`, the snippet's places in it, the cursor in the first.
fn session(text: &str, places: &[&[Range<usize>]], end: usize) -> (Document, TabStops) {
    let mut doc = Document::new(text);
    let places = places
        .iter()
        .map(|ranges| Place { ranges: ranges.to_vec(), choices: Vec::new() })
        .collect();
    let stops = TabStops::new(places, end, &doc).expect("places");
    doc.set_selections(stops.selections());
    (doc, stops)
}

/// A place's one range (as `ranges` lists it).
fn one(range: Range<usize>) -> Vec<Range<usize>> {
    std::iter::once(range).collect()
}

fn typed(doc: &mut Document, text: &str) {
    commands::insert_text(doc, text);
}

fn chosen(doc: &Document) -> Vec<Range<usize>> {
    doc.selections().iter().map(Selection::range).collect()
}

#[test]
fn tab_goes_through_the_places_then_ends_at_the_end() {
    // `<html lang="en"><title></title>|`
    let text = "<html lang=\"en\"><title></title>";
    let (mut doc, mut stops) = session(text, &[&one(12..14), &one(23..23)], text.len());
    assert_eq!(chosen(&doc), one(12..14), "the first place's text chosen");
    assert!(stops.advance());
    doc.set_selections(stops.selections());
    assert_eq!(chosen(&doc), one(23..23));
    stops.back();
    assert_eq!(stops.current().ranges, one(12..14));
    assert!(stops.advance());
    assert!(!stops.advance(), "the end: over");
    assert_eq!(stops.selections().primary().range(), text.len()..text.len());
}

#[test]
fn what_s_typed_in_a_place_moves_the_others() {
    let text = "a(, );";
    let (mut doc, mut stops) = session(text, &[&one(2..2), &one(4..4)], 5);
    typed(&mut doc, "first");
    assert!(stops.follow(&doc));
    assert_eq!(stops.current().ranges, one(2..7), "it grew");
    assert!(stops.advance());
    assert_eq!(stops.current().ranges, one(9..9), "moved after it");
    doc.set_selections(stops.selections());
    typed(&mut doc, "x");
    assert!(stops.follow(&doc));
    assert_eq!(&*doc.buffer().slice(0..doc.buffer().len()), "a(first, x);");
    assert!(!stops.advance());
    assert_eq!(stops.current().ranges, one(11..11), "the end followed too");
}

#[test]
fn the_same_place_twice_is_written_in_both() {
    // `<div></div>`, the tag's name chosen in both.
    let (mut doc, mut stops) = session("<div></div>", &[&[1..4, 7..10]], 5);
    assert_eq!(chosen(&doc), [1..4, 7..10]);
    typed(&mut doc, "section");
    assert!(stops.follow(&doc));
    assert_eq!(&*doc.buffer().slice(0..doc.buffer().len()), "<section></section>");
    assert_eq!(stops.current().ranges, [1..8, 11..18]);
}

#[test]
fn an_edit_elsewhere_ends_it() {
    let (mut doc, mut stops) = session("x = ;\ny", &[&one(4..4)], 4);
    commands::click(&mut doc, (7, false, false));
    typed(&mut doc, "z");
    assert!(!stops.follow(&doc), "written past the snippet");
}

#[test]
fn nothing_to_go_through_is_no_session() {
    let doc = Document::new("plain");
    assert!(TabStops::new(Vec::new(), 5, &doc).is_none());
    let empty = vec![Place { ranges: Vec::new(), choices: Vec::new() }];
    assert!(TabStops::new(empty, 5, &doc).is_none());
}

#[test]
fn a_place_inside_another_grows_it() {
    // `${1:new ${2:Thing}()}`: typing in 2 makes 1 longer.
    let (mut doc, mut stops) = session("new Thing()", &[&one(0..11), &one(4..9)], 11);
    assert!(stops.advance());
    doc.set_selections(stops.selections());
    typed(&mut doc, "Car");
    assert!(stops.follow(&doc));
    stops.back();
    assert_eq!(stops.current().ranges, one(0..9));
}

/// A line added above the snippet (the import a suggestion brings once resolved): the places
/// move down with the text, the session goes on.
#[test]
fn an_edit_wholly_before_the_snippet_moves_it() {
    let text = "\nnew Foo(a, b);";
    let (mut doc, mut stops) = session(text, &[&one(9..10), &one(12..13)], 14);
    let selections = doc.selections().clone();
    commands::click(&mut doc, (0, false, false));
    typed(&mut doc, "use App\\Foo;\n");
    doc.set_selections(selections);
    assert!(stops.follow(&doc), "still going");
    assert_eq!(stops.current().ranges, one(22..23), "moved by what came above");
    assert!(stops.advance());
    assert_eq!(stops.current().ranges, one(25..26));
}
