use super::*;

/// A save, an engine or the scripts changed make the page again (another id, loading); the
/// same engine again, or typing, don't.
#[test]
fn the_page_is_made_again_when_it_must() {
    let mut preview = Preview::new(Path::new("/site/index.html"), Choices::default());
    let first = preview.id();
    preview.told(true);
    preview.set_unsaved(true);
    assert_eq!((preview.id(), preview.state()), (first, PageState::Shown), "typing: the same");
    preview.set_unsaved(false);
    assert_ne!(preview.id(), first, "saved: made again");
    assert_eq!(preview.state(), PageState::Loading);
    let saved = preview.id();
    preview.choose_engine(EngineChoice::Default);
    assert_eq!(preview.id(), saved, "the same engine: nothing");
    preview.choose_engine(EngineChoice::System);
    preview.toggle_scripts();
    assert!(!preview.choices().scripts);
    assert_ne!(preview.id(), saved);
}

/// The engine shown: the one chosen, else the app's own while it's there, else the system's.
#[test]
fn the_default_engine_is_the_app_s_own_while_it_s_there() {
    let preview = Preview::new(Path::new("/a.html"), Choices::default());
    let own = WebEngines { own: true, own_downloadable: false, system: true };
    let without = WebEngines { own: false, own_downloadable: false, system: true };
    assert_eq!(preview.engine_shown(own), EngineChoice::Own);
    assert_eq!(preview.engine_shown(without), EngineChoice::System);
    let chosen =
        Preview::new(Path::new("/a.html"), Choices { engine: EngineChoice::System, scripts: true });
    assert_eq!(chosen.engine_shown(own), EngineChoice::System);
}
