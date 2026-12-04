//! The properties as a model: the edits made from what was read, a change only once
//! something differs, a recursive one counted then asked, nothing changing while it's asked.

use super::*;

use reactive::Store;
use remote::properties::{Access, Class, Mode};

fn read(paths: &[(&str, bool, u32)]) -> Store<PropertiesEdit> {
    let www = Principal::named("www-data", Some(33));
    let props = paths
        .iter()
        .map(|(path, is_dir, mode)| Properties {
            path: (*path).to_owned(),
            is_dir: *is_dir,
            size: 10,
            modified: 1,
            mode: Some(Mode::new(*mode)),
            owner: Some(www.clone()),
            group: Some(www.clone()),
        })
        .collect();
    let loaded = Loaded { props, accounts: Accounts::default(), caps: Capabilities::default() };
    let mut store = Store::new(PropertiesEdit::default());
    store.send(PropertiesMessage::Read(Ok(loaded)));
    store.drain();
    store
}

/// Nothing changed: nothing to apply; a box toggled, or the octal typed, is the change.
#[test]
fn a_change_is_only_what_differs() {
    let mut store = read(&[("a.php", false, 0o644)]);
    assert!(store.model().change().is_none());
    store.send(PropertiesMessage::Choose(
        Choice::Group,
        Some(Principal::named("www-data", Some(33))),
    ));
    store.drain();
    assert!(store.model().change().is_none(), "the group it already has");
    store.send(PropertiesMessage::Toggle(Bit::Access(Class::Group, Access::Write)));
    store.drain();
    let change = store.model().change().unwrap();
    assert_eq!(change.mode.and_then(|m| m.octal()).as_deref(), Some("0664"));
    store.send(PropertiesMessage::Octal("0600".into()));
    store.drain();
    assert_eq!(store.model().edit.get().and_then(|e| e.octal()).as_deref(), Some("0600"));
    assert!(PropertiesEdit::octal_invalid("78") && !PropertiesEdit::octal_invalid("0755"));
}

/// Recursively: with the folders counted already, OK asks first; meanwhile the boxes stay;
/// Back returns to the edits.
#[test]
fn a_recursive_change_is_asked_first() {
    let mut store = read(&[("app", true, 0o755)]);
    let measured = Measured { bytes: 0, files: 10, folders: 2 };
    store
        .send(PropertiesMessage::Seed(Box::new(move |m, w| m.measured.set(w, Some(Ok(measured))))));
    store.send(PropertiesMessage::Recursive);
    store.send(PropertiesMessage::Ok);
    store.drain();
    assert_eq!(*store.model().phase.get(), Phase::Confirm(13));
    let before = *store.model().edit.get();
    store.send(PropertiesMessage::Toggle(Bit::Access(Class::Owner, Access::Read)));
    store.drain();
    assert_eq!(*store.model().edit.get(), before, "nothing changes while it's asked");
    store.send(PropertiesMessage::Back);
    store.drain();
    assert_eq!(*store.model().phase.get(), Phase::Editing);
}
