use super::*;

fn browser(id: &str, name: &str, default: bool) -> Browser {
    Browser { id: id.into(), name: name.into(), program: Program::Command(id.into()), default }
}

/// The default first, then by name ignoring case; an id found twice is kept once.
#[test]
fn the_default_comes_first_then_by_name() {
    let shown = ordered(vec![
        browser("zeta", "zeta", false),
        browser("alpha", "Alpha", false),
        browser("main", "Main", true),
        browser("alpha", "Alpha again", false),
        browser("beta", "beta", false),
    ]);
    let names: Vec<&str> = shown.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Main", "Alpha", "beta", "zeta"]);
}
