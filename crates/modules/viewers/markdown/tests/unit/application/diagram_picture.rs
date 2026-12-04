use super::*;
use kernel::work::AtOnce;
use reactive::Store;

/// Two files asked to be written go one after the other, each said; none is lost.
#[test]
fn writes_go_one_at_a_time_each_said() {
    let dir = std::env::temp_dir().join(format!("md-picture-{:032x}", kernel::id::new_uuid()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut store = Store::run_by(DiagramPicture::default(), Arc::new(AtOnce));
    store.send(PictureMessage::Write(dir.join("a.svg"), b"<svg/>".to_vec()));
    store.send(PictureMessage::Write(dir.join("b.svg"), b"<svg/>".to_vec()));
    for _ in 0..6 {
        store.drain();
    }
    assert!(!store.model().waiting());
    assert_eq!(store.model().take_notes().len(), 2);
    assert!(dir.join("a.svg").exists() && dir.join("b.svg").exists());
    kernel::scratch::remove_all(&dir);
}

/// An older picture's answer is let go.
#[test]
fn an_older_picture_is_let_go() {
    let mut store =
        Store::run_by(DiagramPicture::default(), Arc::new(kernel::work::Manual::default()));
    store.send(PictureMessage::Made(1, Export::CopyPng, None));
    store.drain();
    assert!(store.model().made.get().is_none(), "none was asked");
}
