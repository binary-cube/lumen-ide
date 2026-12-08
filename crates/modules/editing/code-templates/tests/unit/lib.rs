use std::path::Path;

use code_intelligence::{ExpandAt, Expander};

use super::*;

#[test]
fn it_activates() {
    let mut registry = extensions::ModuleRegistry::default();
    registry.register(Box::new(CodeTemplatesModule::default()));
    let (_, reports) = registry.activate(&Default::default());
    assert_eq!(reports[0].state, extensions::ModuleState::Active);
    assert_eq!(reports[0].id.as_str(), "editing.code-templates");
}

const PACK: TemplatePack = TemplatePack {
    module: "lang.test",
    toml: "[[template]]\nabbreviations = [\"doc\", \"!\"]\nlanguages = [\"html\"]\nbody = '''\n<title>${1:$FILE_BASE}</title>\n<body>\n\t$0\n</body>'''",
};

fn at<'a>(line_before: &'a str, file: Option<&'a Path>) -> ExpandAt<'a> {
    ExpandAt {
        line_before,
        indent: "  ",
        unit: "    ",
        language: "html",
        file,
        ..ExpandAt::default()
    }
}

#[test]
fn the_load_s_packs_answer_tab_before_any_project_is_read() {
    let state = Arc::new(State::default());
    state.use_packs(&[PACK]);
    let expander = expander::TemplatesExpander(Arc::clone(&state));
    assert!(expander.applies("html") && expander.applies("anything"), "its templates decide");
    assert!(expander.priority() > 0, "before the abbreviations at the normal priority");
    let e = expander.expand(&at("  doc", Some(Path::new("/site/about.html")))).unwrap();
    assert_eq!(e.text, "<title>about</title>\n  <body>\n      \n  </body>");
    assert_eq!(e.replace, 3);
    assert_eq!(&e.text[e.places.places[0].ranges[0].clone()], "about");
    assert!(expander.expand(&at("plain", None)).is_none(), "not one: the next expander's");
    state.forget();
    assert!(expander.expand(&at("doc", None)).is_none(), "turned off: nothing kept");
}

/// A window without a project: the user's global templates answer Tab once read (in the
/// background; nothing waited for), the built-in ones meanwhile.
#[test]
fn the_global_templates_answer_in_a_window_without_a_project() {
    use kernel::sync::Locked;
    let state = Arc::new(State::default());
    let store = Arc::new(application::catalog::tests::FakeStore::default());
    store.global.locked().push(application::catalog::tests::file("lg", "mine($0)"));
    state.use_global_store(store);
    let expander = expander::TemplatesExpander(Arc::clone(&state));
    let put = kernel::eventually::until(std::time::Duration::from_secs(10), || {
        expander.expand(&at("lg", None)).is_some_and(|e| e.text == "mine()")
    });
    assert!(put, "the global one, without a project");
}
