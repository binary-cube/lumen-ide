use std::path::Path;
use std::sync::Arc;

use super::*;
use crate::{Capabilities, DbError, Driver, Kind, Language, Secret, Session, Target};

#[derive(Debug)]
struct Nothing;

impl Driver for Nothing {
    fn kind(&self) -> Kind {
        Kind::Relational
    }

    fn language(&self) -> Language {
        Language::Sql
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities { file_based: true, ..Capabilities::default() }
    }

    fn connect(&self, _: &Target, _: &Secret) -> Result<Box<dyn Session>, DbError> {
        Err(DbError::Connect("no".into()))
    }
}

fn factory(id: &'static str, name: &'static str) -> DriverFactory {
    DriverFactory::new((id, name, Kind::Relational), (None, || Arc::new(Nothing)))
}

fn starts_with_magic(head: &[u8]) -> bool {
    head.starts_with(b"MAGIC")
}

#[test]
fn drivers_are_found_by_their_id_and_replaced_by_a_new_one() {
    let drivers = Drivers::new(
        vec![factory("test-registry", "First"), factory("test-registry", "Second")],
        Vec::new(),
        Vec::new(),
    );
    let found = drivers.find("test-registry").unwrap();
    assert_eq!(found.name, "Second");
    assert_eq!(drivers.all().iter().filter(|f| f.id == "test-registry").count(), 1);
    assert!((found.create)().capabilities().file_based, "created when asked");
    assert!(drivers.find("test-missing").is_none());
}

#[test]
fn a_file_is_known_by_its_extension_then_by_its_first_bytes() {
    let drivers = Drivers::default().with_files(DataFiles::new(
        ("test-files", &["magic", "mg"]),
        (5, starts_with_magic),
        false,
    ));
    let path = Path::new("/data/Base.MG");
    let mut asked = None;
    let found = drivers.for_file(path, |n| {
        asked = Some(n);
        Some(b"MAGIC and more".to_vec())
    });
    assert_eq!(found.map(|f| f.driver), Some("test-files".into()));
    assert_eq!(asked, Some(5), "only the first bytes are read");
    assert!(drivers.for_file(path, |_| Some(b"other".to_vec())).is_none(), "the bytes decide");
    assert!(drivers.for_file(path, |_| None).is_none(), "unreadable");
    let mut read = false;
    assert!(
        drivers
            .for_file(Path::new("/data/notes.txt"), |_| {
                read = true;
                None
            })
            .is_none()
    );
    assert!(!read, "another extension: nothing is read");
}

#[test]
fn a_target_says_whether_it_is_read_only() {
    let mut target = Target::default();
    assert!(!target.read_only());
    target.options.insert(Target::READ_ONLY.into(), "true".into());
    assert!(target.read_only());
    target.options.insert("create".into(), "off".into());
    assert_eq!(target.flag("create"), Some(false));
    target.options.insert("create".into(), "maybe".into());
    assert_eq!(target.flag("create"), None);
}

/// A source found at run time: asked when the drivers are, never taking a module's driver's
/// place.
#[test]
fn a_source_s_drivers_join_the_modules_but_never_replace_them() {
    struct Discovered;
    impl DriverSource for Discovered {
        fn found(&self) -> Found {
            let mut found = factory("test-discovered", "Found");
            found.external = true;
            let mut clash = factory("test-own", "Theirs");
            clash.external = true;
            Found {
                factories: vec![found, clash],
                files: vec![DataFiles::starting_with(
                    ("test-discovered".into(), vec!["DUCK".into()]),
                    b"DK".to_vec(),
                    false,
                )],
            }
        }
    }
    let drivers =
        Drivers::new(vec![factory("test-own", "Ours")], Vec::new(), vec![Arc::new(Discovered)]);
    let found = drivers.find("test-discovered").expect("found by the source");
    assert!(found.external);
    assert_eq!(drivers.find("test-own").map(|f| f.name), Some("Ours".into()), "the module's kept");
    assert_eq!(drivers.all().len(), 2);
    let files = drivers.for_file(Path::new("/data/x.duck"), |n| Some(b"DK and more"[..n].to_vec()));
    assert_eq!(files.map(|f| f.driver), Some("test-discovered".into()), "any case, by prefix");
    assert!(drivers.for_file(Path::new("/data/x.duck"), |_| Some(b"no".to_vec())).is_none());
}
