use super::*;

/// A browser's mark by a word of its id or its name; one we have no mark for: none.
#[test]
fn a_browser_s_mark_is_found_by_its_words() {
    assert_eq!(icon_for("com.google.Chrome", "Google Chrome"), Some("browser-chrome"));
    assert_eq!(icon_for("org.mozilla.firefox", "Firefox"), Some("browser-firefox"));
    assert_eq!(icon_for("company.thebrowser.Browser", "Arc"), Some("browser-arc"));
    assert_eq!(icon_for("FIREFOX.EXE", "Mozilla Firefox"), Some("browser-firefox"));
    assert_eq!(icon_for("vivaldi-stable.desktop", "Vivaldi"), Some("browser-vivaldi"));
    assert_eq!(icon_for("com.example.search", "Research Tool"), None, "a word, not a part");
    assert_eq!(icon_for("MSEdgeHTM", "Some Browser"), None);
}
