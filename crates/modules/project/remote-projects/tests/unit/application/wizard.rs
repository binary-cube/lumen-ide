//! The wizard as a model: the form checked, a protocol's port followed, the tree's
//! exclusions decided by the folder above, a folder chosen naming the project.

use super::*;

use reactive::Store;

fn form(texts: &[(Field, &str)]) -> Form {
    Form::new(texts.iter().map(|(f, t)| (*f, (*t).to_owned())))
}

/// The form is checked before anything connects: the server, the port, the user.
#[test]
fn the_form_is_checked_first() {
    let wizard = Wizard::default();
    let missing = wizard.connection(&Form::default(), "/").unwrap_err();
    assert_eq!(missing.field, Some(Field::Host));
    let bad = form(&[(Field::Host, "example.com"), (Field::Port, "x"), (Field::User, "ana")]);
    assert_eq!(wizard.connection(&bad, "/").unwrap_err().field, Some(Field::Port));
    let good = form(&[(Field::Host, "example.com"), (Field::User, "ana"), (Field::Secret, "s3")]);
    let (saved, secret) = wizard.connection(&good, "/www").unwrap();
    assert_eq!((saved.connection.port, saved.connection.root.as_str()), (22, "/www"));
    assert_eq!(secret.as_ref().map(Secret::expose), Some("s3"));
}

/// A protocol chosen: its port follows unless one was typed; FTP signs in with a password.
#[test]
fn a_protocol_s_port_follows_unless_typed() {
    let mut store = Store::new(Wizard::default());
    store.send(WizardMessage::Auth(AuthKind::Agent));
    store.send(WizardMessage::Protocol { index: 1, port: "22".into() });
    store.drain();
    assert_eq!(store.model().fills.get().as_slice(), [(Field::Port, "21".to_owned())]);
    assert_eq!(store.model().choices.get().auth, AuthKind::Password);
    let fills = store.model().fills.stamp();
    store.send(WizardMessage::Protocol { index: 0, port: "2200".into() });
    store.drain();
    assert_eq!(store.model().fills.stamp(), fills, "a typed port stays");
}

/// The tree's checkboxes: a folder left out takes what's inside with it, and decides for it.
#[test]
fn a_folder_left_out_decides_for_what_s_inside() {
    let mut store = Store::new(Wizard::default());
    let node = |path: &str, is_dir, depth| Node {
        path: path.into(),
        is_dir,
        depth,
        expanded: false,
        loaded: false,
    };
    let tree = vec![node("vendor", true, 0), node("vendor/lib", true, 1)];
    store.send(WizardMessage::Seed(Box::new(move |w, wr| w.tree.set(wr, tree))));
    store.send(WizardMessage::Toggle(1));
    store.send(WizardMessage::Toggle(0));
    store.drain();
    let excluded: Vec<&str> = store.model().excluded.get().iter().map(String::as_str).collect();
    assert_eq!(excluded, ["vendor"], "the one inside went with it");
    store.send(WizardMessage::Toggle(1));
    store.drain();
    assert!(store.model().is_excluded("vendor/lib"), "decided by the folder above");
}

/// A folder chosen names the project (its local folder and its connection follow) unless
/// they were typed.
#[test]
fn a_chosen_folder_names_the_project() {
    let mut store = Store::new(Wizard::default());
    store.send(WizardMessage::Seed(Box::new(|w, wr| {
        w.step.set(wr, Step::Folder);
        w.current.set(wr, "/www/shop".into());
    })));
    store.send(WizardMessage::Choose);
    store.drain();
    let model = store.model();
    assert_eq!((*model.step.get(), model.root.get().as_str()), (Step::Contents, "/www/shop"));
    let named: Vec<(Field, &str)> = model
        .fills
        .get()
        .iter()
        .map(|(f, t)| (*f, t.as_str()))
        .filter(|(f, _)| *f != Field::Local)
        .collect();
    assert_eq!(named, [(Field::Name, "shop"), (Field::Label, "shop")]);
}
