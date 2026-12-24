//! A suggestion carrying a snippet's places (a language server's): accepted, Tab goes
//! through them; the cursor going elsewhere ends it.

use super::*;
use code_intelligence::{CompletionItem, CompletionKind, ExpansionPlace, Places};

#[test]
fn a_suggestion_s_places_are_gone_through_with_tab() {
    let scratch = kernel::Scratch::new("tab-stops-suggestion");
    let dir = crate::workbench::canonical(&scratch);
    let file = dir.join("notes.txt");
    std::fs::write(&file, "\n").unwrap();
    let support = crate::modules::load(&extensions::ModuleSelection::default()).0;
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut render_api::Scene::default());
    // `log(${1:message}, ${2:level})$0`, as a server's snippet is written out.
    let place = |r: std::ops::Range<usize>| ExpansionPlace { ranges: vec![r], choices: Vec::new() };
    let item = CompletionItem {
        label: "log".into(),
        kind: CompletionKind::Snippet,
        insert: "log(message, level)".into(),
        cursor_back: "message, level)".len(),
        places: Places { places: vec![place(4..11), place(13..18)], end: Some(19) },
        ..CompletionItem::default()
    };
    let caret = Rect::new((0.0, 0.0), (1.0, 16.0));
    wb.completion.popup.show((vec![item], String::new()), (caret, caret, 1.0));
    wb.completion.replace = Some(0..0);
    assert!(wb.accept_completion(&mut text));
    let chosen = |wb: &Workbench| wb.tabs[wb.active].doc.selections().primary().range();
    assert_eq!(chosen(&wb), 4..11, "the first place's text chosen");
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    assert_eq!(chosen(&wb), 13..18);
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    assert_eq!(chosen(&wb), 19..19, "the end");
    assert!(wb.tabs[wb.active].tab_stops.is_none(), "over");
    // Again, then the cursor moved away: Tab indents as usual.
    let item = CompletionItem {
        label: "log".into(),
        insert: "log(a)".into(),
        cursor_back: 2,
        places: Places { places: vec![place(4..5)], end: None },
        ..CompletionItem::default()
    };
    wb.completion.popup.show((vec![item], String::new()), (caret, caret, 1.0));
    wb.completion.replace = Some(0..0);
    assert!(wb.accept_completion(&mut text));
    wb.edit(&mut text, |doc| commands::click(doc, (0, false, false)));
    wb.paint(&mut text, &mut render_api::Scene::default());
    assert!(wb.tabs[wb.active].tab_stops.is_none(), "left: ended, its outlines gone");
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }), "Tab indents");
}

#[test]
fn a_choice_s_options_are_offered_in_the_list() {
    let scratch = kernel::Scratch::new("tab-stops-choice");
    let dir = crate::workbench::canonical(&scratch);
    let file = dir.join("notes.txt");
    std::fs::write(&file, "\n").unwrap();
    let support = crate::modules::load(&extensions::ModuleSelection::default()).0;
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut render_api::Scene::default());
    // `${1|GET,POST|} ${2:url}`
    let choice = ExpansionPlace {
        ranges: std::iter::once(0..3).collect(),
        choices: vec!["GET".into(), "POST".into()],
    };
    let url = ExpansionPlace { ranges: std::iter::once(4..7).collect(), choices: Vec::new() };
    let item = CompletionItem {
        label: "request".into(),
        insert: "GET url".into(),
        cursor_back: "GET url".len(),
        places: Places { places: vec![choice, url], end: None },
        ..CompletionItem::default()
    };
    let caret = Rect::new((0.0, 0.0), (1.0, 16.0));
    wb.completion.popup.show((vec![item], String::new()), (caret, caret, 1.0));
    wb.completion.replace = Some(0..0);
    assert!(wb.accept_completion(&mut text));
    let offered: Vec<String> =
        wb.completion.popup.items().iter().map(|i| i.label.clone()).collect();
    assert_eq!(offered, ["GET", "POST"], "the choice's options");
    wb.completion.popup.move_selection(1);
    assert!(wb.edit_key(&mut text, EditKey::Enter { shift: false }), "chosen");
    assert_eq!(&*wb.tabs[wb.active].text(), "POST url\n");
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }), "on to the next");
    let chosen = wb.tabs[wb.active].doc.selections().primary().range();
    assert_eq!(chosen, 5..8, "the address, moved by the longer choice");
}

/// A choice written in several places: the option chosen goes into every copy.
#[test]
fn a_choice_written_twice_is_chosen_in_both() {
    let scratch = kernel::Scratch::new("tab-stops-choice-copies");
    let dir = crate::workbench::canonical(&scratch);
    let file = dir.join("notes.txt");
    std::fs::write(&file, "\n").unwrap();
    let support = crate::modules::load(&extensions::ModuleSelection::default()).0;
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut render_api::Scene::default());
    // `${1|get,set|}Value = ${1}`
    let choice = ExpansionPlace {
        ranges: [0..3, 11..14].into_iter().collect(),
        choices: vec!["get".into(), "set".into()],
    };
    let item = CompletionItem {
        label: "accessor".into(),
        insert: "getValue = get".into(),
        cursor_back: "getValue = get".len(),
        places: Places { places: vec![choice], end: None },
        ..CompletionItem::default()
    };
    let caret = Rect::new((0.0, 0.0), (1.0, 16.0));
    wb.completion.popup.show((vec![item], String::new()), (caret, caret, 1.0));
    wb.completion.replace = Some(0..0);
    assert!(wb.accept_completion(&mut text));
    wb.completion.popup.move_selection(1);
    assert!(wb.edit_key(&mut text, EditKey::Enter { shift: false }), "chosen");
    assert_eq!(&*wb.tabs[wb.active].text(), "setValue = set\n", "in both copies");
}
