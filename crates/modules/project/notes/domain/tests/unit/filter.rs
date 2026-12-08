use super::*;
use crate::note::NoteMeta;
use crate::notebook::{Change, Label, Place};

fn notebook() -> Notebook {
    let mut nb = Notebook::default();
    nb.apply(Change::PutLabel(Label {
        id: LabelId::of(1),
        name: "Bug".into(),
        color: "red".into(),
    }))
    .unwrap();
    nb.apply(Change::PutLabel(Label {
        id: LabelId::of(2),
        name: "idea".into(),
        color: "blue".into(),
    }))
    .unwrap();
    for n in 1..=3 {
        nb.apply(Change::AddNote { id: NoteId::of(n), at: Place::Into(None) }).unwrap();
    }
    nb.apply(Change::Pin { id: NoteId::of(3), pinned: true }).unwrap();
    nb
}

fn note(n: u128, title: &str, labels: &[u128], color: Option<&str>) -> Note {
    let mut meta = NoteMeta::new(title, 0);
    meta.labels = labels.iter().map(|l| LabelId::of(*l)).collect();
    meta.color = color.map(str::to_owned);
    Note {
        id: NoteId::of(n),
        meta,
        pages: Vec::new(),
        excerpt: format!("text of {title}"),
        attachments: Vec::new(),
    }
}

#[test]
fn the_short_syntax_is_read() {
    let q = parse("Login #Bug color:Red is:pinned crash");
    assert_eq!(q.words, vec!["login", "crash"]);
    assert_eq!(q.labels, vec!["bug"]);
    assert_eq!(q.colors, vec!["red"]);
    assert!(q.pinned);
}

#[test]
fn every_specification_must_hold() {
    let nb = notebook();
    let login = note(1, "Login crash", &[1], Some("red"));
    let ideas = note(2, "Ideas", &[2], None);
    let pinned = note(3, "Plan", &[], Some("red"));
    let f = Filter::of(&parse("crash"), (&[], &[], false), &nb);
    assert!(f.holds(&login, &nb) && !f.holds(&ideas, &nb));
    let f = Filter::of(&parse("#bug"), (&[], &[], false), &nb);
    assert!(f.holds(&login, &nb) && !f.holds(&ideas, &nb));
    let f = Filter::of(&parse("bug"), (&[], &[], false), &nb);
    assert!(f.holds(&login, &nb), "a label's name is searched too");
    let f = Filter::of(&Query::default(), (&[], &["red".into()], true), &nb);
    assert!(f.holds(&pinned, &nb) && !f.holds(&login, &nb));
    let f = Filter::of(&parse("#nobody"), (&[], &[], false), &nb);
    assert!(!f.holds(&login, &nb) && !f.holds(&ideas, &nb));
    let mut f = Filter::of(&parse("deep"), (&[], &[], false), &nb);
    f.found_in_text.insert(NoteId::of(2));
    assert!(f.holds(&ideas, &nb), "found in its text");
}

#[test]
fn the_letters_found_are_lit() {
    assert_eq!(found_in("Login Crash", &["cra".into()]), vec![6, 7, 8]);
    assert_eq!(found_in("ȘȘ", &["ș".into()]), vec![0, 2]);
    assert!(found_in("abc", &[]).is_empty());
}
