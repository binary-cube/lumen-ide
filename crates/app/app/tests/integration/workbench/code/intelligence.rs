//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// The built-in engine's answers to the engines' comparison (`tools/lsp-compare/run.sh`):
/// the probes prepared by it (`EDITOR_PROBES`, JSON) asked of the app as the editor asks
/// them, PHP on the built-in engine whatever the settings say; the answers and how long
/// each took go to `EDITOR_PROBE_ANSWERS`. Ignored, and nothing done without them.
#[test]
#[ignore = "the engines' comparison: run by tools/lsp-compare/run.sh"]
fn the_comparisons_probes_answered_by_the_built_in_engine() {
    let (Some(probes), Some(out)) =
        (std::env::var_os("EDITOR_PROBES"), std::env::var_os("EDITOR_PROBE_ANSWERS"))
    else {
        return;
    };
    let probes: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(probes).unwrap()).unwrap();
    let mut chosen = language_servers::settings::config();
    chosen.engines = vec![(
        "php".into(),
        language_servers::settings::Choice {
            engine: code_intelligence::servers::Engine::BuiltIn,
            server: None,
        },
    )];
    let _pinned = language_servers::settings::pin(chosen);
    let mut text = TextSystem::new();
    let mut answers = serde_json::Map::new();
    let mut projects = serde_json::Map::new();
    for (name, root) in probes["projects"].as_object().unwrap() {
        let root = crate::workbench::canonical(&PathBuf::from(root.as_str().unwrap()));
        let (mut wb, took) = probed_project(&root);
        projects.insert(name.clone(), serde_json::json!({ "index_seconds": took }));
        for probe in probes["probes"].as_array().unwrap() {
            if probe["project"].as_str() == Some(name.as_str()) {
                let id = probe["id"].as_str().unwrap().to_owned();
                answers.insert(id, probe_answer(&mut wb, &mut text, &root, probe));
            }
        }
    }
    let written = serde_json::json!({ "engine": "ours", "projects": projects, "answers": answers });
    std::fs::write(out, serde_json::to_string_pretty(&written).unwrap()).unwrap();
}

/// HTML's page text: a tag's name typed alone on a line offers the element, accepted whole
/// (its closing tag after the cursor).
#[test]
fn a_tag_typed_in_an_html_page_s_text_is_offered_whole() {
    let scratch = kernel::Scratch::new("html-text-tag");
    let dir = crate::workbench::canonical(&scratch);
    let page = dir.join("index.html");
    std::fs::write(&page, "<body>\n  \n</body>\n").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&page).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    let at = "<body>\n  ".len();
    wb.edit(&mut text, |doc| commands::click(doc, (at, false, false)));
    wb.type_text(&mut text, "u");
    wb.type_text(&mut text, "l");
    let labels: Vec<String> = wb.completion.popup.items().iter().map(|i| i.label.clone()).collect();
    assert!(labels.iter().any(|l| l == "ul"), "offered: {labels:?}");
    for _ in 0..labels.len() {
        if wb.completion.popup.selected().is_some_and(|i| i.label == "ul") {
            break;
        }
        wb.completion.popup.move_selection(1);
    }
    assert!(wb.accept_completion(&mut text));
    assert_eq!(&*wb.tabs[wb.active].text(), "<body>\n  <ul></ul>\n</body>\n");
    let head = wb.tabs[wb.active].doc.selections().primary().head;
    assert_eq!(head, at + "<ul>".len(), "between the tags");
}

/// An abbreviation expanded on Tab: Tab then goes through its empty places (what's typed in
/// one moves the others), Esc ends it.
#[test]
fn tab_goes_through_an_expansion_s_empty_places() {
    let scratch = kernel::Scratch::new("html-tab-stops");
    let dir = crate::workbench::canonical(&scratch);
    let page = dir.join("index.html");
    std::fs::write(&page, "\n").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&page).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    wb.edit(&mut text, |doc| commands::insert_text(doc, "a[href]+p"));
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }), "expanded");
    let head = |wb: &Workbench| wb.tabs[wb.active].doc.selections().primary().head;
    assert_eq!(head(&wb), "<a href=\"".len(), "in the link's address");
    wb.paint(&mut text, &mut Scene::default());
    let others = wb.tabs[wb.active].tab_stops.as_ref().map(|s| s.others.len());
    assert_eq!(others, Some(2), "the link's text and the paragraph drawn outlined");
    wb.edit(&mut text, |doc| commands::insert_text(doc, "/home"));
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    assert_eq!(head(&wb), "<a href=\"/home\">".len(), "the link's text, moved by what was typed");
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: true }));
    let selection = wb.tabs[wb.active].doc.selections().primary().range();
    assert_eq!(
        selection,
        "<a href=\"".len().."<a href=\"/home".len(),
        "back, what was typed chosen"
    );
    wb.edit_key(&mut text, EditKey::Escape);
    assert!(wb.tabs[wb.active].tab_stops.is_none(), "Esc ends it");
}

/// `doc` and Tab in an empty page: the whole document, the cursor on its language, Tab on to
/// the title (the file's name, chosen), Tab into the body, where it stays.
#[test]
fn doc_and_tab_write_the_whole_page() {
    let scratch = kernel::Scratch::new("html-doc-template");
    let dir = crate::workbench::canonical(&scratch);
    let page = dir.join("about.html");
    std::fs::write(&page, "").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&page).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    wb.edit(&mut text, |doc| commands::insert_text(doc, "doc"));
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }), "expanded");
    let written = wb.tabs[wb.active].text();
    assert!(written.starts_with("<!DOCTYPE html>\n<html lang=\"en\">"), "{written}");
    let unit = wb.tabs[wb.active].doc.indent().unit();
    assert!(written.contains(&format!("{unit}<title>about</title>")), "{written}");
    let chosen = |wb: &Workbench| {
        let tab = &wb.tabs[wb.active];
        let range = tab.doc.selections().primary().range();
        tab.text()[range].to_owned()
    };
    assert_eq!(chosen(&wb), "en", "the language chosen");
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    assert_eq!(chosen(&wb), "about", "the title: the file's name");
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    let tab = &wb.tabs[wb.active];
    let head = tab.doc.selections().primary().head;
    let buffer = tab.doc.buffer();
    let above = buffer.line_of(head) - 1;
    let before = buffer.slice(buffer.line_start(above)..buffer.line_end(above));
    assert_eq!(before.trim(), "<body>", "in the body");
    assert!(tab.tab_stops.is_none(), "the last place: over");
}

/// One abbreviation, two templates by where the cursor is: `fn` in a class's body is a
/// method, in a method's body a function (the language tells the place, the template asks it).
#[test]
fn a_template_follows_the_place_in_the_code() {
    let scratch = kernel::Scratch::new("templates-placed");
    let dir = crate::workbench::canonical(&scratch);
    let file = dir.join("Invoice.php");
    let code = "<?php\n\nclass Invoice\n{\n    \n    public function total(): int\n    {\n        \n    }\n}\n";
    std::fs::write(&file, code).unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    let mut put_at = |wb: &mut Workbench, line: usize| {
        let at = {
            let buffer = wb.tabs[wb.active].doc.buffer();
            buffer.line_end(line)
        };
        wb.edit(&mut text, |doc| {
            commands::click(doc, (at, false, false));
            commands::insert_text(doc, "fn");
        });
        assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }), "expanded");
        wb.edit_key(&mut text, EditKey::Escape);
        let buffer = wb.tabs[wb.active].doc.buffer();
        buffer.slice(buffer.line_start(line)..buffer.line_end(line))
    };
    let in_method = put_at(&mut wb, 7);
    assert_eq!(in_method.trim(), "function name(): void", "a function in a method");
    let in_class = put_at(&mut wb, 4);
    assert_eq!(in_class.trim(), "public function name(): void", "a method in the class");
}

/// A template of the project's own (its data folder's `templates/`), read in the background
/// when it opens: its abbreviation and Tab put it, over a built-in one with the same name.
#[test]
fn a_project_s_own_template_is_put_on_tab() {
    let scratch = kernel::Scratch::new("project-templates");
    let dir = crate::workbench::canonical(&scratch);
    let own = kernel::paths::project_data(&dir).join("templates");
    std::fs::create_dir_all(&own).unwrap();
    let mine = "[[template]]\nabbreviations = [\"doc\"]\nlanguages = [\"html\"]\nbody = \"<p>${1:ours}</p>$0\"";
    std::fs::write(own.join("html.toml"), mine).unwrap();
    let page = dir.join("index.html");
    std::fs::write(&page, "").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&page).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    let put = kernel::eventually::until(std::time::Duration::from_secs(10), || {
        wb.poll_viewers();
        wb.edit(&mut text, |doc| {
            commands::select_all(doc);
            commands::insert_text(doc, "doc");
        });
        wb.edit_key(&mut text, EditKey::Tab { shift: false });
        wb.tabs[wb.active].text().starts_with("<p>ours</p>")
    });
    assert!(put, "the project's: {}", wb.tabs[wb.active].text());
}

/// What's typed offers the templates starting with it in the completion list; the one chosen
/// is put with its places, gone through with Tab.
#[test]
fn a_template_is_offered_as_one_types() {
    let scratch = kernel::Scratch::new("templates-listed");
    let dir = crate::workbench::canonical(&scratch);
    let page = dir.join("contact.html");
    std::fs::write(&page, "").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&page).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    wb.type_text(&mut text, "do");
    wb.update_completion(&mut text);
    let offered: Vec<String> =
        wb.completion.popup.items().iter().map(|i| i.label.clone()).collect();
    assert!(offered.iter().any(|l| l == "doc"), "{offered:?}");
    let at = offered.iter().position(|l| l == "doc").unwrap();
    wb.completion.popup.move_selection(at as isize);
    assert!(wb.accept_completion(&mut text));
    let written = wb.tabs[wb.active].text();
    assert!(written.starts_with("<!DOCTYPE html>") && !written.contains("do<"), "{written}");
    let tab = &wb.tabs[wb.active];
    assert_eq!(&written[tab.doc.selections().primary().range()], "en", "its first place");
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    let tab = &wb.tabs[wb.active];
    assert_eq!(&written[tab.doc.selections().primary().range()], "contact", "then the title");
}

/// A text chosen and "Surround With Template…": the list holds the templates that surround it
/// (their body names the selection); the one picked puts the text inside it.
#[test]
fn a_chosen_text_is_surrounded_by_a_template() {
    let scratch = kernel::Scratch::new("templates-surround");
    let dir = crate::workbench::canonical(&scratch);
    let own = kernel::paths::project_data(&dir).join("templates");
    std::fs::create_dir_all(&own).unwrap();
    let mine = "[[template]]\nabbreviations = [\"strong\"]\nlanguages = [\"html\"]\nbody = \"<strong>$SELECTION</strong>$0\"";
    std::fs::write(own.join("html.toml"), mine).unwrap();
    let page = dir.join("index.html");
    std::fs::write(&page, "<p>very important</p>").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&page).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    // Chosen backwards: "important".
    wb.edit(&mut text, |doc| {
        commands::click(doc, (17, false, false));
        commands::click(doc, (8, true, false));
    });
    let listed = kernel::eventually::until(std::time::Duration::from_secs(10), || {
        wb.poll_viewers();
        wb.surround_with_template(&mut text)
    });
    assert!(listed, "the project's template, once read");
    let offered: Vec<&str> = wb.completion.popup.items().iter().map(|i| i.label.as_str()).collect();
    assert_eq!(offered, ["strong"], "only the templates that surround");
    assert!(wb.accept_completion(&mut text));
    assert_eq!(&*wb.tabs[wb.active].text(), "<p>very <strong>important</strong></p>");
}

/// Every method's template is put in a class as written in real code (a namespace, its uses,
/// a docblock, an attribute, a parent and interfaces), by each of its abbreviations.
#[test]
fn the_class_body_s_templates_are_put_in_a_real_class() {
    let scratch = kernel::Scratch::new("templates-class-body");
    let dir = crate::workbench::canonical(&scratch);
    let file = dir.join("Report.php");
    let code = "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Reports;\n\nuse App\\Contracts\\{Exportable, Named};\n\n/**\n * A report's {totals}.\n */\n#[Attribute(Attribute::TARGET_CLASS)]\nfinal class Report extends Base implements Exportable, Named\n{\n    private const KEY = '{';\n\n    \n}\n";
    std::fs::write(&file, code).unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    let line = 16;
    for (typed, wanted) in [
        ("pubf", "public function name"),
        ("prif", "private function name"),
        ("prof", "protected function name"),
        ("ctor", "public function __construct("),
        ("prop", "string $name;"),
    ] {
        let at = wb.tabs[wb.active].doc.buffer().line_end(line);
        wb.edit(&mut text, |doc| {
            commands::click(doc, (at, false, false));
            commands::insert_text(doc, typed);
        });
        assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }), "{typed} expanded");
        wb.edit_key(&mut text, EditKey::Escape);
        let buffer = wb.tabs[wb.active].doc.buffer();
        let put = buffer.slice(buffer.line_start(line)..buffer.line_end(line)).to_string();
        assert!(put.contains(wanted), "{typed}: {put}");
        wb.edit(&mut text, |doc| {
            let all = doc.buffer().len();
            doc.set_selections(document::Selections::single(document::Selection::new(0, all)));
            commands::insert_text(doc, code);
        });
    }
}

/// With the templates' module taken out, Tab does what it did without it: an abbreviation
/// stays as written and Tab goes on to the editor (nothing is put in its place).
#[test]
fn without_the_templates_module_tab_does_what_it_did() {
    let scratch = kernel::Scratch::new("templates-module-out");
    let dir = crate::workbench::canonical(&scratch);
    let file = dir.join("Report.php");
    let code = "<?php\n\nclass Report\n{\n    \n}\n";
    std::fs::write(&file, code).unwrap();
    let selection = extensions::ModuleSelection {
        disabled: vec!["editing.code-templates".into()],
        ..Default::default()
    };
    let (support, _) = crate::modules::load(&selection);
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    let line = 4;
    let at = wb.tabs[wb.active].doc.buffer().line_end(line);
    wb.edit(&mut text, |doc| {
        commands::click(doc, (at, false, false));
        commands::insert_text(doc, "pubf");
    });
    wb.edit_key(&mut text, EditKey::Tab { shift: false });
    let buffer = wb.tabs[wb.active].doc.buffer();
    let put = buffer.slice(buffer.line_start(line)..buffer.line_end(line));
    assert!(put.contains("pubf") && !put.contains("function"), "{put}");
}

/// A word typed that's both a suggestion and a template (the keyword `foreach`): Tab on the
/// list puts the template (the word typed is the suggestion's whole, as a word or the
/// server's snippet); a suggestion that adds to the word is still taken.
#[test]
fn tab_on_a_keyword_named_like_a_template_puts_the_template() {
    use code_intelligence::{CompletionItem, CompletionKind};
    let scratch = kernel::Scratch::new("templates-over-keyword");
    let dir = crate::workbench::canonical(&scratch);
    let file = dir.join("Loop.php");
    let code = "<?php\n\nclass A {\n    public function run(): void\n    {\n        \n    }\n}\n";
    std::fs::write(&file, code).unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.resize(PhysicalSize::new(1200, 800), 1.0);
    wb.open_project(&dir).unwrap();
    wb.open_file(&file).unwrap();
    let mut text = TextSystem::new();
    wb.paint(&mut text, &mut Scene::default());
    let line = 5;
    let typed = |wb: &mut Workbench, text: &mut TextSystem, word: &str| {
        let at = wb.tabs[wb.active].doc.buffer().line_end(line);
        wb.edit(text, |doc| {
            commands::click(doc, (at, false, false));
            commands::insert_text(doc, word);
        });
        at..at + word.len()
    };
    let show = |wb: &mut Workbench, (insert, range): (&str, std::ops::Range<usize>)| {
        let item = CompletionItem {
            label: insert.into(),
            kind: CompletionKind::Keyword,
            insert: insert.into(),
            ..CompletionItem::default()
        };
        let caret = Rect::new((0.0, 0.0), (1.0, 16.0));
        wb.completion.popup.show((vec![item], String::new()), (caret, caret, 1.0));
        wb.completion.replace = Some(range);
    };
    let range = typed(&mut wb, &mut text, "foreach");
    show(&mut wb, ("foreach", range));
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    let buffer = wb.tabs[wb.active].doc.buffer();
    let put = buffer.slice(buffer.line_start(line)..buffer.line_end(line));
    assert!(put.contains("foreach ($items as $item) {"), "the template: {put}");
    assert!(!wb.completion.popup.is_open(), "the list closed");
    let line_of = |wb: &Workbench| {
        let buffer = wb.tabs[wb.active].doc.buffer();
        buffer.slice(buffer.line_start(line)..buffer.line_end(line)).trim().to_owned()
    };
    // The keyword given as the server's own snippet (`foreach ()`, the cursor inside): the
    // template all the same, since the word typed is the suggestion's whole.
    wb.edit_key(&mut text, EditKey::Escape);
    wb.edit(&mut text, |doc| {
        let all = doc.buffer().len();
        doc.set_selections(document::Selections::single(document::Selection::new(0, all)));
        commands::insert_text(doc, code);
    });
    let range = typed(&mut wb, &mut text, "foreach");
    let item = CompletionItem {
        label: "foreach".into(),
        kind: CompletionKind::Keyword,
        insert: "foreach ()".into(),
        cursor_back: 1,
        ..CompletionItem::default()
    };
    let caret = Rect::new((0.0, 0.0), (1.0, 16.0));
    wb.completion.popup.show((vec![item], String::new()), (caret, caret, 1.0));
    wb.completion.replace = Some(range);
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    let buffer = wb.tabs[wb.active].doc.buffer();
    let put = buffer.slice(buffer.line_start(line)..buffer.line_end(line));
    assert!(put.contains("foreach ($items as $item) {"), "the template over a snippet: {put}");
    // No template of that name: the language's suggestion, as ever.
    wb.edit_key(&mut text, EditKey::Escape);
    wb.edit(&mut text, |doc| {
        let all = doc.buffer().len();
        doc.set_selections(document::Selections::single(document::Selection::new(0, all)));
        commands::insert_text(doc, code);
    });
    let range = typed(&mut wb, &mut text, "echo");
    show(&mut wb, ("echo", range));
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    assert_eq!(line_of(&wb), "echo", "the keyword kept, nothing else");
    assert!(!wb.completion.popup.is_open());
    // A suggestion adding to what's typed: taken.
    let range = typed(&mut wb, &mut text, " fore");
    show(&mut wb, ("foreach", range.start + 1..range.end));
    assert!(wb.edit_key(&mut text, EditKey::Tab { shift: false }));
    assert_eq!(line_of(&wb), "echo foreach", "the suggestion completed the word");
}

/// In a project with a framework, a plain text file (a log) has nobody to suggest anything:
/// typing in it never copies its text for the completion (60 MB a key in a large log), while
/// a PHP file of the same project still asks.
#[test]
fn a_framework_suggests_nothing_in_plain_text() {
    let scratch = kernel::Scratch::new("framework-plain-text");
    let dir = crate::workbench::canonical(&scratch);
    std::fs::write(dir.join("composer.json"), r#"{"require": {"laravel/framework": "^11.0"}}"#)
        .unwrap();
    let (notes, code) = (dir.join("notes.txt"), dir.join("web.php"));
    std::fs::write(&notes, "view('home') served\n").unwrap();
    std::fs::write(&code, "<?php\nview('home');\n").unwrap();
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.keep(scratch);
    wb.forget_projects();
    wb.open_project(&dir).unwrap();
    assert!(!wb.data.frameworks.active().is_empty(), "the project's framework is on");
    wb.open_file(&notes).unwrap();
    assert!(!wb.completion_answerable("view('h".len()), "nobody suggests in plain text");
    wb.open_file(&code).unwrap();
    assert!(wb.completion_answerable("<?php\nview('h".len()), "the framework still answers in PHP");
}
