//! Tab handing the abbreviation to the modules' expanders: what one answers is checked before
//! it's put.

use super::*;

/// An expander answering what it was made with, whatever is typed.
#[derive(Debug)]
struct Answering(code_intelligence::Expansion);

impl code_intelligence::Expander for Answering {
    fn languages(&self) -> &[&'static str] {
        &[]
    }
    fn applies(&self, _language: &str) -> bool {
        true
    }
    fn expand(
        &self,
        _at: &code_intelligence::ExpandAt<'_>,
    ) -> Option<code_intelligence::Expansion> {
        Some(self.0.clone())
    }
    fn priority(&self) -> i32 {
        i32::MAX
    }
}

/// The workbench with `expansion` answered first on Tab, `written` open at its end.
fn answering(expansion: code_intelligence::Expansion, written: &str) -> (Workbench, TextSystem) {
    let scratch = kernel::Scratch::new("expanding-checked");
    let dir = crate::workbench::canonical(&scratch);
    let file = dir.join("notes.txt");
    std::fs::write(&file, written).unwrap();
    let mut support = crate::modules::load(&extensions::ModuleSelection::default()).0;
    support.expanders.insert(0, Arc::new(Answering(expansion)));
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut render_api::Scene::default());
    let end = written.len();
    wb.edit(&mut text, |doc| commands::click(doc, (end, false, false)));
    (wb, text)
}

/// An answer replacing past the line's start (the lines above) or inside a character is
/// refused: the text stays; a cursor past the text or inside a character goes to its end.
#[test]
fn an_expander_s_answer_is_checked_before_it_s_put() {
    let wrong = code_intelligence::Expansion {
        replace: 12,
        text: "x".into(),
        ..code_intelligence::Expansion::default()
    };
    let (mut wb, mut text) = answering(wrong, "first line\nab");
    assert!(!wb.expand_abbreviation(&mut text), "past the line's start: refused");
    assert_eq!(&*wb.tabs[wb.active].text(), "first line\nab", "the lines above kept");
    let split = code_intelligence::Expansion {
        replace: 1,
        text: "x".into(),
        ..code_intelligence::Expansion::default()
    };
    let (mut wb, mut text) = answering(split, "aé");
    assert!(!wb.expand_abbreviation(&mut text), "inside `é`: refused");
    let cursor = code_intelligence::Expansion {
        replace: 2,
        text: "ñx".into(),
        cursor: 1,
        ..code_intelligence::Expansion::default()
    };
    let (mut wb, mut text) = answering(cursor, "ab");
    assert!(wb.expand_abbreviation(&mut text), "put");
    assert_eq!(&*wb.tabs[wb.active].text(), "ñx");
    let head = wb.tabs[wb.active].doc.selections().primary().head;
    assert_eq!(head, "ñx".len(), "a cursor inside `ñ` goes to the end");
}
