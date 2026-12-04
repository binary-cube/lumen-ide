use super::*;

/// The page goes where the mark says, once; other field codes are dropped; `%%` is a `%`.
#[test]
fn the_page_goes_in_the_mark_s_place() {
    let words = for_page("/usr/bin/web-browser %c %U --flag", "/p/a b.html");
    assert_eq!(
        words.as_deref(),
        Some(&["/usr/bin/web-browser".into(), "/p/a b.html".into(), "--flag".into()][..])
    );
    let windows = for_page("\"C:\\Program Files\\Web\\web.exe\" -- \"%1\"", "C:\\p\\a.html");
    assert_eq!(
        windows.as_deref(),
        Some(&["C:\\Program Files\\Web\\web.exe".into(), "--".into(), "C:\\p\\a.html".into()][..])
    );
    let percent = for_page("tool --rate=50%% %u", "x.html").expect("words");
    assert_eq!(percent[1], "--rate=50%");
}

/// No mark: the page goes last; no program: nothing to run.
#[test]
fn without_a_mark_the_page_goes_last() {
    assert_eq!(for_page("web", "a.html"), Some(vec!["web".into(), "a.html".into()]));
    assert_eq!(for_page("   ", "a.html"), None);
}

/// Words split at spaces outside quotes; an empty quoted word kept; escaped quotes inside.
#[test]
fn words_are_split_as_the_system_splits_them() {
    assert_eq!(split(r#"a "b c" "" d"#), ["a", "b c", "", "d"]);
    assert_eq!(split(r#""say \"hi\"" x"#), [r#"say "hi""#, "x"]);
    assert_eq!(program_of("\"C:\\A B\\x.exe\" %1").as_deref(), Some("C:\\A B\\x.exe"));
}

/// A mark inside a word gets the page in its place.
#[test]
fn a_mark_inside_a_word_is_replaced() {
    let words = for_page("\"C:\\b.exe\" --app-url=%1", "C:\\p.html").expect("words");
    assert_eq!(words, ["C:\\b.exe", "--app-url=C:\\p.html"]);
}
