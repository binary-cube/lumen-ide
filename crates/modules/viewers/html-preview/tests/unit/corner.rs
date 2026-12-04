use super::*;
use contracts::browsers::BrowserChoice;
use workbench_model::WebEngines;

/// The engines (the app's own, downloaded first while it isn't here; the system's), then each
/// browser, the default marked, no generic row doubling it. Without an engine: the browsers.
#[test]
fn the_eye_offers_what_can_show_the_page() {
    let browsers = Some(vec![
        BrowserChoice { id: "one".into(), name: "One".into(), default: true, icon: None },
        BrowserChoice { id: "two".into(), name: "Two".into(), default: false, icon: None },
    ]);
    let facts = Facts {
        engines: WebEngines { own: false, own_downloadable: false, system: true },
        browsers,
    };
    let arguments: Vec<String> = rows(&facts).into_iter().map(|r| r.argument).collect();
    assert_eq!(
        arguments,
        [HERE_SYSTEM.to_owned(), format!("{BROWSER}one"), format!("{BROWSER}two")]
    );
    let none = Facts { engines: WebEngines::default(), browsers: None };
    let arguments: Vec<String> = rows(&none).into_iter().map(|r| r.argument).collect();
    assert_eq!(arguments, [BROWSER.to_owned()], "no engine, none known: the default browser");
}
