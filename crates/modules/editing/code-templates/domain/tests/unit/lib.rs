use code_intelligence::ExpandAt;

use super::*;

const BUILT_IN: &str = r#"
[[template]]
abbreviations = ["doc", "!"]
languages = ["html"]
body = '''
<html lang="${1:en}">
<title>${2:${FILE_BASE:Document}}</title>
<body>
	$0
</body>
</html>'''

[[template]]
abbreviations = ["log"]
body = "log($0)"
"#;

/// Variables from a table (the module's registry gives the real ones).
#[derive(Default)]
struct Values(Vec<(&'static str, &'static str)>);

impl snippet_syntax::Variables for Values {
    fn value(&self, name: &str) -> Option<String> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
    }
}

fn scope(scope: Scope, text: &str) -> Vec<Template> {
    let (templates, problems) = read_scope(scope, &[("t.toml".into(), text.into())]);
    assert!(problems.is_empty(), "{problems:?}");
    templates
}

fn at<'a>(line_before: &'a str, language: &'a str) -> ExpandAt<'a> {
    ExpandAt { line_before, indent: "", unit: "  ", language, ..ExpandAt::default() }
}

#[test]
fn the_document_is_written_out_with_its_places() {
    let built_in = Catalog::new(scope(Scope::BuiltIn, BUILT_IN));
    let values = Values(vec![("FILE_BASE", "index")]);
    let e = expand(&[&built_in], (Where::at(&at("doc", "html")), &values)).unwrap();
    assert_eq!(e.replace, 3);
    assert!(e.text.contains("<title>index</title>\n<body>\n  \n</body>"), "{}", e.text);
    assert_eq!(&e.text[e.places.places[0].ranges[0].clone()], "en");
    assert_eq!(&e.text[e.places.places[1].ranges[0].clone()], "index");
    assert_eq!(e.cursor, e.places.places[0].ranges[0].start);
    // `!` too; and with no file, the title's default.
    let e = expand(&[&built_in], (Where::at(&at("  !", "html")), &Values::default())).unwrap();
    assert!(e.text.contains("<title>Document</title>"), "{}", e.text);
    assert!(
        expand(&[&built_in], (Where::at(&at("doc", "css")), &Values::default())).is_none(),
        "html's"
    );
}

#[test]
fn nearer_places_hide_farther_ones() {
    let built_in = Catalog::new(scope(Scope::BuiltIn, BUILT_IN));
    let mine = "[[template]]\nabbreviations = [\"log\"]\nbody = \"mine($0)\"\n\
                [[template]]\nabbreviations = [\"log\"]\nlanguages = [\"php\"]\nbody = \"php($0)\"";
    let mut user = scope(Scope::Global, mine);
    let project =
        "[[template]]\nabbreviations = [\"log\"]\nlanguages = [\"js\"]\nbody = \"ours($0)\"";
    user.extend(scope(Scope::Project, project));
    let user = Catalog::new(user);
    let text = |language| {
        expand(&[&user, &built_in], (Where::at(&at("log", language)), &Values::default()))
            .unwrap()
            .text
    };
    assert_eq!(text("css"), "mine()", "the global one over the built-in one");
    assert_eq!(text("php"), "php()", "the one naming the language");
    assert_eq!(text("js"), "ours()", "the project's");
    assert_eq!(user.len(), 3);
}

#[test]
fn what_s_typed_offers_the_templates_starting_with_it() {
    let built_in = Catalog::new(scope(Scope::BuiltIn, BUILT_IN));
    let project = "[[template]]\nabbreviations = [\"lo\", \"log\"]\ndescription = \"Ours\"\nbody = \"ours($0)\"";
    let own = Catalog::new(scope(Scope::Project, project));
    let offered =
        suggestions(&[&own, &built_in], (Where::at(&at("  lo", "css")), &Values::default()));
    let labels: Vec<&str> = offered.iter().map(|o| o.item.label.as_str()).collect();
    assert_eq!(labels, ["lo", "log"], "the project's log hides the built-in one");
    assert_eq!(offered[1].item.insert, "ours()");
    assert_eq!(offered[1].item.cursor_back, 1, "the cursor in the parentheses");
    assert_eq!(offered[1].item.detail.as_deref(), Some("Ours"));
    assert_eq!(offered[1].replace, 2, "what was typed");
    let html = suggestions(&[&built_in], (Where::at(&at("d", "html")), &Values::default()));
    assert_eq!(html.len(), 1);
    assert_eq!(html[0].item.places.places.len(), 2, "its places, for Tab after it's put");
    assert!(
        suggestions(&[&built_in], (Where::at(&at("x d", "css")), &Values::default())).is_empty()
    );
}

#[test]
fn a_text_chosen_offers_the_templates_that_surround_it() {
    let pack = "[[template]]\nabbreviations = [\"log\"]\nbody = \"log($SELECTION$0)\"\n\n[[template]]\nabbreviations = [\"lo\"]\nbody = \"lo\"";
    let catalog = Catalog::new(scope(Scope::Project, pack));
    let at = ExpandAt { selection: Some("x"), ..at("", "css") };
    let values = Values(vec![("SELECTION", "a + b")]);
    let offered = suggestions(&[&catalog], (Where::at(&at), &values));
    let labels: Vec<&str> = offered.iter().map(|o| o.item.label.as_str()).collect();
    assert_eq!(labels, ["log"], "only those naming the selection, nothing typed needed");
    assert_eq!(offered[0].item.insert, "log(a + b)");
}

#[test]
fn the_abbreviation_is_a_word_of_its_own() {
    assert_eq!(abbreviation_before("doc"), Some("doc"));
    assert_eq!(abbreviation_before("  <p>link:css"), Some("link:css"));
    assert_eq!(abbreviation_before("x = !"), Some("!"));
    assert_eq!(abbreviation_before("a.doc"), Some("a.doc"), "the whole run");
    assert_eq!(abbreviation_before("café"), Some("café"));
    assert_eq!(abbreviation_before("say \"doc"), None, "after a quote");
    assert_eq!(abbreviation_before("doc "), None, "a space before the cursor");
}

#[test]
fn broken_files_and_templates_are_said_and_left_out() {
    let files = vec![
        ("broken.toml".to_owned(), "[[template]\n".to_owned()),
        ("mixed.toml".to_owned(), "[[template]]\nabbreviations = [\"ok\"]\nbody = \"fine\"\n\n[[template]]\nabbreviations = [\"bad\"]\nbody = \"${1:\"".to_owned()),
    ];
    let (templates, problems) = read_scope(Scope::Project, &files);
    assert_eq!(templates.len(), 1, "the good one kept");
    assert_eq!(templates[0].origin, "mixed.toml");
    assert_eq!(problems.len(), 2);
    assert_eq!((problems[0].file.as_str(), problems[0].line), ("broken.toml", 1));
    assert_eq!((problems[1].file.as_str(), problems[1].line), ("mixed.toml", 6));
}

#[test]
fn a_catalog_holds_at_most_its_limit() {
    let one = |i: usize| {
        let data = code_intelligence::templates::TemplateData {
            abbreviations: vec![format!("t{i}")],
            ..Default::default()
        };
        Template::new(data, (Scope::Project, "f")).unwrap()
    };
    assert_eq!(Catalog::new((0..MAX_TEMPLATES + 5).map(one)).len(), MAX_TEMPLATES);
}

#[test]
fn a_file_is_made_again_with_one_template_changed_added_or_taken_out() {
    use code_intelligence::templates::TemplateData;
    let text = "[[template]]\nid = \"a\"\nabbreviations = [\"one\"]\nbody = \"1\"\n\n[[template]]\nabbreviations = [\"two\"]\nbody = \"2\"\n";
    let (listed, problems) = entries(Scope::Global, &[("x.toml".into(), text.into())]);
    assert!(problems.is_empty());
    assert_eq!(listed[1].key, EntryKey { scope: Scope::Global, file: "x.toml".into(), index: 1 });
    let mut changed = listed[0].data.clone();
    changed.body = "uno".into();
    // Found by its id, wherever it moved.
    let again = replaced(text, (Some(1), &changed)).unwrap();
    let read = code_intelligence::templates::read(&again).unwrap();
    assert_eq!((read[0].body.as_str(), read[1].body.as_str()), ("uno", "2"));
    let copy = TemplateData { id: None, ..changed };
    let added = replaced(text, (None, &copy)).unwrap();
    assert_eq!(code_intelligence::templates::read(&added).unwrap().len(), 3);
    let left = removed(text, (1, None)).unwrap().unwrap();
    assert_eq!(code_intelligence::templates::read(&left).unwrap().len(), 1);
    assert_eq!(removed(&left, (0, Some("a"))).unwrap(), None, "nothing left: the file goes");
}

#[test]
fn a_broken_template_is_listed_to_be_mended() {
    let text = "[[template]]\nabbreviations = [\"x\"]\nbody = \"${1\"";
    let (listed, _) = entries(Scope::Project, &[("x.toml".into(), text.into())]);
    assert!(listed[0].problem.is_some() && listed[0].editable());
}

#[test]
fn an_abbreviation_taken_in_the_same_place_and_language_is_said() {
    let text =
        "[[template]]\nabbreviations = [\"log\"]\nlanguages = [\"javascript\"]\nbody = \"x\"";
    let (listed, _) = entries(Scope::Global, &[("js.toml".into(), text.into())]);
    let mut new = code_intelligence::templates::TemplateData {
        abbreviations: vec!["log".into()],
        languages: vec!["php".into()],
        ..Default::default()
    };
    assert_eq!(taken(&listed, (Scope::Global, None), &new), None, "another language");
    new.languages.clear();
    assert_eq!(taken(&listed, (Scope::Global, None), &new), Some("log"), "every language");
    assert_eq!(taken(&listed, (Scope::Project, None), &new), None, "another place");
    assert_eq!(taken(&listed, (Scope::Global, Some(&listed[0].key)), &new), None, "itself");
    assert_eq!(file_for(&new), "all.toml");
    new.languages = vec!["c++".into()];
    assert_eq!(file_for(&new), "c--.toml");
}

const PLACED: &str = r#"
[[template]]
abbreviations = ["fn"]
languages = ["php"]
body = "function $1() {}"

[[template]]
abbreviations = ["fn"]
languages = ["php"]
context = "class-body"
body = "public function $1() {}"

[[template]]
abbreviations = ["ctor"]
languages = ["php"]
context = "class-body"
body = "__construct()"

[[template]]
abbreviations = ["for"]
languages = ["javascript"]
body = "for (;;) {}"
"#;

/// The places PHP names, as its language would tell them.
const PLACES: &[&str] = &["top", "statement", "class-body", "expression"];

/// Where a place is told without a language: a fixed one.
struct Placed(Option<&'static str>);

impl code_intelligence::ContextOf for Placed {
    fn context(&self) -> Option<&'static str> {
        self.0
    }
}

#[test]
fn a_template_limited_to_a_place_is_offered_only_there() {
    let catalog = Catalog::new(scope(Scope::BuiltIn, PLACED));
    let in_class = Placed(Some("class-body"));
    let in_function = Placed(Some("statement"));
    let text = |placed: &Placed, typed| {
        let at =
            ExpandAt { context: Some(code_intelligence::ContextAt(placed)), ..at(typed, "php") };
        let place = Where { places: PLACES, ..Where::at(&at) };
        expand(&[&catalog], (place, &Values::default())).map(|e| e.text)
    };
    assert_eq!(text(&in_class, "fn").as_deref(), Some("public function () {}"));
    assert_eq!(text(&in_function, "fn").as_deref(), Some("function () {}"));
    assert_eq!(text(&in_class, "ctor").as_deref(), Some("__construct()"));
    assert_eq!(text(&in_function, "ctor"), None, "not in a function");
    let listed = |placed: &Placed| {
        let at = ExpandAt { context: Some(code_intelligence::ContextAt(placed)), ..at("", "php") };
        let at = ExpandAt { line_before: "c", ..at };
        suggestions(&[&catalog], (Where { places: PLACES, ..Where::at(&at) }, &Values::default()))
            .len()
    };
    assert_eq!((listed(&in_class), listed(&in_function)), (1, 0));
    // A language naming no places: those limited to one are for anywhere.
    let at =
        ExpandAt { context: Some(code_intelligence::ContextAt(&in_function)), ..at("ctor", "php") };
    assert!(expand(&[&catalog], (Where::at(&at), &Values::default())).is_some());
}

#[test]
fn a_language_takes_its_parents_templates() {
    let catalog = Catalog::new(scope(Scope::BuiltIn, PLACED));
    let typescript = at("for", "typescript");
    let taken = expand(
        &[&catalog],
        (Where { parents: &["javascript"], ..Where::at(&typescript) }, &Values::default()),
    );
    assert_eq!(taken.map(|e| e.text).as_deref(), Some("for (;;) {}"));
    assert!(expand(&[&catalog], (Where::at(&typescript), &Values::default())).is_none());
}

/// A selection too long to be written out whole in a template: the template isn't offered to
/// surround it (put, it would lose the selection's end).
#[test]
fn a_selection_too_long_to_surround_is_left_alone() {
    struct Huge(String);
    impl snippet_syntax::Variables for Huge {
        fn value(&self, name: &str) -> Option<String> {
            (name == "SELECTION").then(|| self.0.clone())
        }
    }
    let pack = "[[template]]\nabbreviations = [\"log\"]\nbody = \"log($SELECTION$0)\"";
    let catalog = Catalog::new(scope(Scope::Project, pack));
    let huge = Huge("x".repeat(snippet_syntax::MAX_RENDERED + 10));
    let chosen = ExpandAt { selection: Some("x"), ..at("", "css") };
    assert!(suggestions(&[&catalog], (Where::at(&chosen), &huge)).is_empty());
    let typed = at("log", "css");
    assert!(expand(&[&catalog], (Where::at(&typed), &huge)).is_none(), "nothing put");
    let small = Values(vec![("SELECTION", "a")]);
    assert_eq!(suggestions(&[&catalog], (Where::at(&chosen), &small)).len(), 1);
}

/// A member's name after `->` or a value after `=>` is no abbreviation (a method named like
/// a template stays as written); after a tag's `>` it is.
#[test]
fn a_name_after_an_arrow_is_not_an_abbreviation() {
    assert_eq!(abbreviation_before("$router->match"), None);
    assert_eq!(abbreviation_before("['a' =>match"), None);
    assert_eq!(abbreviation_before("<p>doc"), Some("doc"));
    assert_eq!(abbreviation_before("  match"), Some("match"));
}
