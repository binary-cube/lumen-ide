use super::*;
use reactive::Store;
use theming::studio::StudioTheme;

const PLAIN: &str =
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../themes/default-dark.toml"));

fn opened() -> Store<ThemeEdit> {
    let theme = StudioTheme::plain("default-dark", "Dark", PLAIN);
    let input = StudioInput { themes: vec![theme], current: "default-dark".into() };
    let mut store = Store::new(ThemeEdit::default());
    store.send(EditMessage::Open(input));
    store.send(EditMessage::Base(0));
    store.drain();
    store
}

/// Started from a theme: the draft is that theme as read, the thumbnails read once.
#[test]
fn a_start_reads_the_theme_into_the_draft() {
    let store = opened();
    let edit = store.model();
    assert!(edit.draft.get().is_some());
    assert_eq!(edit.draft.get(), edit.base_draft.get());
    assert_eq!(edit.thumbs.get().len(), 1);
    assert_eq!(edit.template(), Some(PLAIN));
}

/// A change goes to the draft only; a discard brings back the starting theme; opened again,
/// it keeps what it holds.
#[test]
fn a_change_and_its_discard() {
    let mut store = opened();
    let red = kernel::Rgba::rgb(0xff0000);
    store.send(EditMessage::Edit(Box::new(move |draft, _| draft.set("accent", red))));
    store.drain();
    let edit = store.model();
    assert_eq!(edit.draft.get().as_ref().and_then(|d| d.get("accent")), Some(red));
    assert_ne!(edit.draft.get(), edit.base_draft.get());

    let other = StudioInput { themes: Vec::new(), current: String::new() };
    store.send(EditMessage::Open(other));
    store.send(EditMessage::Discard);
    store.drain();
    let edit = store.model();
    assert_eq!(edit.input.get().as_ref().map(|i| i.themes.len()), Some(1), "kept");
    assert_eq!(edit.draft.get(), edit.base_draft.get());
}

/// The decorations handed over are forgotten when another theme is the start.
#[test]
fn another_start_forgets_the_decorations_given() {
    let mut store = opened();
    store.send(EditMessage::DecorationsGiven);
    store.send(EditMessage::Global(true));
    store.drain();
    assert!(*store.model().decorations_given.get());
    store.send(EditMessage::Base(0));
    store.drain();
    assert!(!*store.model().decorations_given.get());
    assert!(*store.model().global.get());
}
