use super::*;

fn browser(id: &str, default: bool) -> Shown {
    let browser = browsers::Browser {
        id: id.into(),
        name: id.to_uppercase(),
        program: browsers::Program::Command(id.into()),
        default,
    };
    Shown { icon: browsers::icons::icon_for(id, id), browser }
}

/// While the browsers aren't known: the system's default alone. Known, with the default among
/// them: each once, the default marked, no row doubling it.
#[test]
fn the_default_is_offered_once() {
    let page = "/p/a.html";
    let unknown = rows_for(&[], page);
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].argument, format!("{APART}{page}"));
    let known = rows_for(&[browser("one", true), browser("two", false)], page);
    let ids: Vec<&str> =
        known.iter().map(|r| r.argument.split(APART).next().unwrap_or("")).collect();
    assert_eq!(ids, ["one", "two"], "no generic row beside the marked default");
    assert_eq!(known[0].label, i18n::tr!("web_browsers.is_default", name = "ONE"));
}

/// Only pages get rows (by their extension, any case).
#[test]
fn only_pages_are_offered() {
    assert!(is_page(Path::new("/p/a.HTML")) && is_page(Path::new("x.xhtml")));
    assert!(!is_page(Path::new("/p/a.md")));
}

/// A browser we have a mark for shows it; one we don't, none (the list's globe).
#[test]
fn a_known_browser_shows_its_mark() {
    let rows = rows_for(&[browser("chrome", true), browser("unknown", false)], "/p/a.html");
    let icons: Vec<Option<&str>> = rows.iter().map(|r| r.icon).collect();
    assert_eq!(icons, [Some("browser-chrome"), None]);
}
