use snippet_syntax::Variables;

use super::*;

fn at<'a>(file: Option<&'a Path>, root: Option<&'a Path>) -> ExpandAt<'a> {
    ExpandAt { language: "html", unit: "\t", file, root, line: 7, ..ExpandAt::default() }
}

struct Copied;

impl code_intelligence::Clipboard for Copied {
    fn text(&self) -> Option<String> {
        Some("copied".to_owned())
    }
}

const NAMESPACE: TemplateVariable =
    TemplateVariable { name: "NAMESPACE", value: |at| at.file.map(|_| "App\\Models".to_owned()) };

#[test]
fn each_variable_is_found_from_where_the_template_is_put() {
    let (file, root) = (Path::new("/work/site/pages/about.html"), Path::new("/work/site"));
    let at = at(Some(file), Some(root));
    let resolver = Resolver { at: &at, contributed: &[NAMESPACE] };
    let value = |name| resolver.value(name);
    assert_eq!(value("FILE_NAME").as_deref(), Some("about.html"));
    assert_eq!(value("FILE_BASE").as_deref(), Some("about"));
    assert_eq!(value("DIRECTORY").as_deref(), Some("pages"));
    assert_eq!(value("RELATIVE_PATH").as_deref(), Some("pages/about.html"));
    assert_eq!(value("PROJECT_NAME").as_deref(), Some("site"));
    assert_eq!(value("LANGUAGE").as_deref(), Some("html"));
    assert_eq!(value("INDENT").as_deref(), Some("\t"));
    assert_eq!(value("LINE").as_deref(), Some("7"));
    assert_eq!(value("SELECTION"), None, "nothing chosen");
    assert_eq!(value("CLIPBOARD"), None, "no clipboard lent");
    assert_eq!(value("YEAR").map(|y| y.len()), Some(4));
    assert_eq!(value("DATE").map(|d| d.len()), Some(10));
    let uuid = value("UUID").unwrap();
    assert!(
        kernel::id::parse_uuid(&uuid).is_some() && value("UUID") != Some(uuid),
        "new each time"
    );
    assert_eq!(value("NAMESPACE").as_deref(), Some("App\\Models"), "a contributed one");
    assert_eq!(value("NOPE"), None);
}

#[test]
fn the_selection_and_the_clipboard_are_lent() {
    let copied = Copied;
    let at = ExpandAt {
        selection: Some("chosen"),
        clipboard: Some(code_intelligence::ClipboardAt(&copied)),
        ..ExpandAt::default()
    };
    let resolver = Resolver { at: &at, contributed: &[] };
    assert_eq!(resolver.value("SELECTION").as_deref(), Some("chosen"));
    assert_eq!(resolver.value("CLIPBOARD").as_deref(), Some("copied"));
}

#[test]
fn a_file_not_saved_has_no_file_values() {
    let at = at(None, None);
    let resolver = Resolver { at: &at, contributed: &[] };
    for name in ["FILE_NAME", "FILE_BASE", "DIRECTORY", "RELATIVE_PATH", "PROJECT_NAME"] {
        assert_eq!(resolver.value(name), None, "{name}");
    }
    assert!(built_in_names().any(|n| n == "UUID"));
}
