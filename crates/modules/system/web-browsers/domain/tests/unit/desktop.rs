use super::*;

const BROWSER: &str = "\
[Desktop Entry]
Version=1.0
Type=Application
Name=Web Browser
Name[ro]=Navigator
Exec=/usr/bin/web-browser %U
MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;

[Desktop Action new-window]
Name=New Window
Exec=/usr/bin/web-browser --new-window
";

/// A browser's entry: its name (not a translation), its command (not an action's), what it
/// opens; it's a browser.
#[test]
fn a_browser_s_entry_is_read() {
    let entry = parse(BROWSER).expect("an entry");
    assert_eq!(entry.name, "Web Browser");
    assert_eq!(entry.exec, "/usr/bin/web-browser %U");
    assert!(entry.mime.contains(&"x-scheme-handler/https".to_owned()));
    assert!(entry.is_browser());
}

/// Not browsers: one that opens no web link, one hidden, one that isn't an application, a
/// file with no entry at all.
#[test]
fn what_isn_t_a_browser_is_left_out() {
    let viewer = BROWSER.replace("x-scheme-handler/http;x-scheme-handler/https;", "");
    assert!(!parse(&viewer).expect("an entry").is_browser());
    let hidden = BROWSER.replace("Type=Application", "Type=Application\nNoDisplay=true");
    assert!(!parse(&hidden).expect("an entry").is_browser());
    let link = BROWSER.replace("Type=Application", "Type=Link");
    assert!(!parse(&link).expect("an entry").is_browser());
    let filed = |under: &str| {
        let text = BROWSER.replace("Version=1.0", &format!("Categories={under}"));
        parse(&text).expect("an entry").is_browser()
    };
    assert!(filed("Network;WebBrowser;"));
    assert!(!filed("System;TerminalEmulator;"), "a terminal taking links");
    assert_eq!(parse("[Something Else]\nName=x"), None);
}

/// The default browser from a `mimeapps.list`: https's first, else http's; other groups and
/// schemes ignored.
#[test]
fn the_default_is_read_from_the_list() {
    let list = "\
[Added Associations]
x-scheme-handler/https=other.desktop;

[Default Applications]
text/html=viewer.desktop
x-scheme-handler/http=old.desktop
x-scheme-handler/https=web-browser.desktop;second.desktop;
";
    assert_eq!(default_browser(list).as_deref(), Some("web-browser.desktop"));
    let http_only = "[Default Applications]\nx-scheme-handler/http=old.desktop\n";
    assert_eq!(default_browser(http_only).as_deref(), Some("old.desktop"));
    assert_eq!(default_browser("[Default Applications]\ntext/html=viewer.desktop\n"), None);
}

/// An icon's files: the one named, else by its name in the applications' theme, then in the old
/// folder; a name that would leave the folders gives none.
#[test]
fn an_icon_s_files_are_listed_the_best_first() {
    let files = |icon: &str| DesktopEntry { icon: icon.into(), ..Default::default() }.icon_files();
    assert_eq!(files("/opt/browser/icon.png"), ["/opt/browser/icon.png"]);
    let named = files("web-browser");
    assert_eq!(named[0], "icons/hicolor/128x128/apps/web-browser.png");
    assert!(named.contains(&"icons/hicolor/scalable/apps/web-browser.svg".to_owned()));
    assert_eq!(named.last().map(String::as_str), Some("pixmaps/web-browser.svg"));
    assert_eq!(files("web-browser.png"), named, "its extension aside");
    assert!(files("").is_empty() && files("../../secret").is_empty());
}
