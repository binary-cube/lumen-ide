use super::*;

/// The engines that can show the page: the app's own ("downloaded first" while it isn't here),
/// the system's; none here, no row.
#[test]
fn the_engines_here_are_offered() {
    let both = WebEngines { own: false, own_downloadable: true, system: true };
    let arguments: Vec<String> = rows(both).into_iter().map(|r| r.argument).collect();
    assert_eq!(arguments, [HERE_OWN, HERE_SYSTEM]);
    let labels: Vec<String> = rows(both).into_iter().map(|r| r.label).collect();
    assert_eq!(labels[0], i18n::t("html_preview.here_own_download"));
    assert!(rows(WebEngines::default()).is_empty());
}
