use super::*;
use kernel::work::AtOnce;
use reactive::Store;
use std::path::Path;

/// A disk that decodes a 2 × 1 image and writes nothing (or fails, as told).
#[derive(Debug, Default)]
struct Fake {
    unsupported: bool,
}

impl ImageDisk for Fake {
    fn decode(&self, _: &Path, (side, _): (u32, bool)) -> std::io::Result<Decoded> {
        Ok(Decoded {
            width: side.min(2),
            height: 1,
            pixels: vec![0; 8],
            original: (2, 1),
            format: "PNG",
        })
    }

    fn save(&self, _: &Path, _: Transform) -> std::io::Result<u64> {
        if self.unsupported {
            return Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "frames"));
        }
        Ok(42)
    }

    fn size(&self, _: &Path) -> u64 {
        8
    }
}

fn store(disk: Fake) -> Store<ImageFile> {
    let file = ImageFile::new(Arc::new(disk), "/p/a.png".into(), false);
    Store::run_by(file, Arc::new(AtOnce))
}

fn settle(store: &mut Store<ImageFile>) {
    for _ in 0..4 {
        store.drain();
    }
}

/// A decode asked comes back once, for its side; taken, it's gone.
#[test]
fn a_decode_is_handed_over_once() {
    let mut store = store(Fake::default());
    store.send(ImageMessage::Decode(2));
    settle(&mut store);
    assert_eq!(store.model().decoding, None);
    let handoff = store.model().decoded.get().as_ref().unwrap();
    let (side, decoded) = handoff.take().unwrap();
    assert_eq!((side, decoded.map(|d| d.width)), (2, Ok(2)));
    assert!(handoff.take().is_none(), "taken once");
}

/// An answer for an older decode is let go.
#[test]
fn an_older_decode_is_let_go() {
    let mut store = store(Fake::default());
    store.send(ImageMessage::Forget);
    store.drain();
    let before = store.model().decoded.stamp();
    store.send(ImageMessage::Decoded(0, (4, Err("old".into()))));
    store.drain();
    assert_eq!(store.model().decoded.stamp(), before);
}

/// A save written: its end said (the new size), its wait over, what was decoded let go.
#[test]
fn a_save_ends_its_wait() {
    let mut store = store(Fake::default());
    store.send(ImageMessage::Save(Transform::default()));
    store.drain();
    let done = store.model().saving.as_ref().map(|(_, done)| Arc::clone(done));
    settle(&mut store);
    assert!(store.model().saving.is_none());
    assert_eq!(store.model().saved.get().as_ref().map(|(_, r)| r.clone()), Some(Ok(42)));
    if let Some(done) = done {
        done.wait(Duration::from_millis(1));
    }
}

/// A format that can't hold one turned image: said as such.
#[test]
fn a_save_the_format_refuses_is_said() {
    let mut store = store(Fake { unsupported: true });
    store.send(ImageMessage::Save(Transform::default()));
    settle(&mut store);
    let failure = store.model().saved.get().as_ref().and_then(|(_, r)| r.clone().err());
    assert!(failure.is_some_and(|f| f.unsupported));
}
