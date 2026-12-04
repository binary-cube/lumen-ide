use super::*;

/// Pages by their extension, in any case.
#[test]
fn pages_are_known_by_their_extension() {
    assert!(is_page(Path::new("/site/index.HTML")) && is_page(Path::new("a.xhtml")));
    assert!(!is_page(Path::new("/site/style.css")) && !is_page(Path::new("html")));
}

/// A page is its folder and its name as an address, the characters past the plain ones
/// escaped (a space, a non-ASCII letter's bytes).
#[test]
fn a_page_is_its_folder_and_its_escaped_name() {
    let page = page_of(Path::new("/site/my page é.html"), None).expect("a page");
    assert_eq!(page.root, PathBuf::from("/site"));
    assert_eq!(page.entry, "my%20page%20%C3%A9.html");
}

/// Scripts run until turned off; the engine is the default one.
#[test]
fn a_page_s_choices_start_as_a_browser_s() {
    assert_eq!(Choices::default(), Choices { engine: EngineChoice::Default, scripts: true });
}

/// In a project, a page is served from the project (what it links above its folder found),
/// its entry its path in it; outside, from its own folder.
#[test]
fn a_page_in_a_project_is_served_from_the_project() {
    let page = page_of(Path::new("/proj/site/pages/about us.html"), Some(Path::new("/proj")))
        .expect("a page");
    assert_eq!(page.root, PathBuf::from("/proj"));
    assert_eq!(page.entry, "site/pages/about%20us.html");
    let outside =
        page_of(Path::new("/elsewhere/a.html"), Some(Path::new("/proj"))).expect("a page");
    assert_eq!((outside.root, outside.entry), (PathBuf::from("/elsewhere"), "a.html".to_owned()));
}
