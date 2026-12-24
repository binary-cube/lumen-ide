use super::*;
use document::{Selection, Selections};
use render_api::Scene;

/// A workbench with the modules and the syntax worker, `source` open as `name`, its
/// folding regions in.
fn opened(name: &str, source: &str) -> (Workbench, TextSystem, std::path::PathBuf) {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let support = Arc::new(support);
    let mut wb = Workbench::new(Arc::clone(&support), Ports::local());
    wb.forget_projects();
    wb.resize(kernel::PhysicalSize::new(1200, 800), 1.0);
    let worker =
        syntax_ts::SyntaxWorker::spawn(Arc::clone(&support.syntax), Arc::new(|| {})).unwrap();
    wb.set_worker(worker);
    let dir = std::env::temp_dir().join(format!("fold-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    std::fs::write(&file, source).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    let mut scene = Scene::default();
    kernel::eventually::surely("no folding regions", std::time::Duration::from_secs(10), || {
        if wb.tabs[wb.active].folds.fold_at(1).is_some() {
            return true;
        }
        wb.paint(&mut text, &mut scene);
        wb.poll_syntax();
        false
    });
    (wb, text, dir)
}

const PAGE: &str = "<div>\n  <div class=\"card\">\n    <p>x</p>\n  </div>\n</div>\n";

/// `PAGE` with its card (lines 1..=3) collapsed, `selection` set.
fn folded(selection: impl Fn(&document::TextBuffer) -> Selection) -> (Workbench, TextSystem) {
    let (mut wb, text, dir) = opened("page.html", PAGE);
    kernel::scratch::remove_all(&dir);
    let tab = &mut wb.tabs[wb.active];
    tab.toggle_fold(1);
    assert_eq!(tab.folds.folded_lines(), vec![(1, 3)]);
    let s = selection(tab.doc.buffer());
    tab.doc.set_selections(Selections::single(s));
    (wb, text)
}

#[test]
fn a_collapsed_region_selected_is_deleted_and_copied_whole() {
    // Its row's text selected up to the `⋯`: ⌫ takes the whole card, `</div>` included.
    let (mut wb, mut text) = folded(|b| Selection::new(b.line_start(1) + 2, b.line_end(1)));
    assert_eq!(wb.copy().as_deref(), Some("<div class=\"card\">\n    <p>x</p>\n  </div>"));
    let tab = &wb.tabs[wb.active];
    let b = tab.doc.buffer();
    let kept = Selection::new(b.line_start(1) + 2, b.line_end(1));
    assert_eq!(tab.doc.selections().primary(), kept, "copying changed no selection");
    wb.edit_key(&mut text, EditKey::Backspace { word: false });
    assert_eq!(wb.tabs[wb.active].doc.buffer().to_string(), "<div>\n  \n</div>\n");
    // The cursor on its row: the line commands take every line of it.
    let (mut wb, mut text) = folded(|b| Selection::cursor(b.line_start(1) + 4));
    assert_eq!(wb.copy().as_deref(), Some("  <div class=\"card\">\n    <p>x</p>\n  </div>\n"));
    wb.edit(&mut text, commands::delete_lines);
    assert_eq!(wb.tabs[wb.active].doc.buffer().to_string(), "<div>\n</div>\n");
    // Moving with ⇧ doesn't take it (it stays collapsed), as in any line.
    let (mut wb, mut text) = folded(|b| Selection::new(b.line_start(1), b.line_start(1) + 2));
    wb.edit_key(&mut text, EditKey::Move { motion: Motion::Right, extend: true });
    let tab = &wb.tabs[wb.active];
    assert_eq!(tab.doc.selections().primary().head, tab.doc.buffer().line_start(1) + 3);
    assert_eq!(tab.folds.folded_lines(), vec![(1, 3)], "still collapsed");
}

/// A view shown alone.
#[derive(Debug)]
struct Alone {
    reaches_bar: bool,
}

impl ui_workbench::Viewer for Alone {
    fn paint(&mut self, _: ui_workbench::ViewerPaint<'_>) {}
    fn reaches_bar(&self) -> bool {
        self.reaches_bar
    }
}

/// A view whose ground reaches the bar (a board's dots) is given the gap under the
/// breadcrumb; any other keeps it, as a text does.
#[test]
fn a_view_reaching_the_bar_takes_the_gap_under_it() {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let wb = Workbench::new(Arc::new(support), Ports::local());
    let area = Rect::new((0.0, 100.0), (800.0, 500.0));
    let top = |reaches_bar| {
        let doc = document::Document::new("");
        let mut tab = Tab::new((doc, LanguageId::PLAIN_TEXT), (wb.look.code_font.clone(), None));
        let kind = ("test", ui_workbench::ViewerKind::Replace);
        let view = Box::new(Alone { reaches_bar });
        tab.viewer = Some(TabViewer::new(view, kind, ViewMode::Preview));
        tab.sync_bounds(area, 2.0);
        tab.viewer.as_ref().map(|v| v.bounds.min_y()).unwrap()
    };
    assert_eq!(top(false), 100.0, "the gap kept");
    assert_eq!(top(true), 100.0 - EDITOR_GAP * 2.0, "the gap taken");
}

/// A session's empty place filled with the file read (a document of the same version put in
/// the tab): its text is the file's, not the empty one kept before.
#[test]
fn a_document_put_in_a_tab_s_place_gives_its_own_text() {
    let font = text_layout::FontFamily::Monospace;
    let mut tab = Tab::new((Document::new(""), LanguageId::PLAIN_TEXT), (font, None));
    assert_eq!(&*tab.text(), "");
    let whole = Document::new("<!DOCTYPE html>\n<html></html>\n");
    assert_eq!(whole.version(), tab.doc.version(), "both start their versions alike");
    tab.doc = whole;
    assert_eq!(&*tab.text(), "<!DOCTYPE html>\n<html></html>\n");
}
