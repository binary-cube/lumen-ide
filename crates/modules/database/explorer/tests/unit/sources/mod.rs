//! Testing a connection in the background (connected, refused, cancelled), Apply through
//! the catalog with the passwords kept by policy — the project's vault encrypted at rest,
//! nothing of them in the sources' file — and the modal asking before changes are lost.

use std::sync::Arc;

use database::{
    Capabilities, DbError, Kind, Language, Node, Outcome, RowSink, Scope, Session, Target,
};
use kernel::{EventBus, ProjectId, SecretStore};

use super::*;
use crate::credentials::{MemoryStore, SourceVaults};
use crate::fake::Manual;
use std::sync::Mutex;

/// A server that takes one password, and lists two schemas.
struct Server;

struct Open;

impl Session for Open {
    fn server(&self) -> String {
        "PostgreSQL 16.4".into()
    }

    fn children(&mut self, path: &[String]) -> Result<Vec<Node>, DbError> {
        let node = |name: &str| Node {
            kind: "schema",
            name: name.into(),
            detail: String::new(),
            path: vec![name.into()],
            expandable: true,
        };
        Ok(if path.is_empty() { vec![node("public"), node("billing")] } else { Vec::new() })
    }

    fn execute(
        &mut self,
        _q: &str,
        _s: &mut dyn RowSink,
        _c: &database::Cancel,
    ) -> Result<Outcome, DbError> {
        Ok(Outcome::default())
    }
}

impl Driver for Server {
    fn kind(&self) -> Kind {
        Kind::Relational
    }

    fn language(&self) -> Language {
        Language::Sql
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities { schemas: true, ..Capabilities::default() }
    }

    fn connect(&self, target: &Target, secret: &Secret) -> Result<Box<dyn Session>, DbError> {
        if target.host == "down" {
            return Err(DbError::Connect("timed out".into()));
        }
        if secret.expose() != "right" {
            return Err(DbError::Auth("password authentication failed".into()));
        }
        Ok(Box::new(Open))
    }
}

pub(crate) fn source(host: &str) -> DataSource {
    let mut source = DataSource::new("shop", "server", Scope::Project);
    source.target.host = host.into();
    source
}

/// A test of `host` asked of `tester` on `manual`'s runtime, its password `typed`.
fn start(tester: &mut Tester, manual: &Manual, (host, typed): (&str, Option<&str>)) {
    let request = TestRequest {
        driver: Arc::new(Server),
        source: source(host),
        typed: typed.map(Secret::new),
        credentials: Arc::new(Credentials::default()),
    };
    tester.start(&manual.runtime(), request, Arc::new(|| {}));
}

/// The jobs run, what they said taken in.
fn settle(tester: &mut Tester, manual: &Manual) {
    manual.run_all();
    tester.poll();
}

#[test]
fn a_test_connects_in_the_background() {
    let manual = Manual::new();
    let mut tester = Tester::default();
    start(&mut tester, &manual, ("db", Some("right")));
    assert_eq!(tester.probe(), Probe::Running, "nothing on this thread");
    settle(&mut tester, &manual);
    match tester.probe() {
        Probe::Connected { server, schemas, .. } => {
            assert_eq!(server, "PostgreSQL 16.4");
            assert_eq!(schemas, ["public", "billing"]);
        }
        other => panic!("{other:?}"),
    }
    start(&mut tester, &manual, ("db", Some("wrong")));
    settle(&mut tester, &manual);
    assert!(
        matches!(tester.probe(), Probe::Failed(why) if why.contains("password authentication failed"))
    );
    start(&mut tester, &manual, ("down", Some("right")));
    settle(&mut tester, &manual);
    assert!(matches!(tester.probe(), Probe::Failed(why) if why.contains("timed out")));
    // Cancelled: its outcome, when it comes, is forgotten.
    start(&mut tester, &manual, ("db", Some("right")));
    tester.cancel();
    settle(&mut tester, &manual);
    assert_eq!(tester.probe(), Probe::Cancelled);
}

#[test]
fn a_test_uses_the_password_as_kept_when_none_is_typed() {
    let manual = Manual::new();
    let mut tester = Tester::default();
    let credentials = Arc::new(Credentials::default());
    let shop = source("db");
    credentials.set(&shop, &Secret::new("right")).unwrap();
    let request = TestRequest { driver: Arc::new(Server), source: shop, typed: None, credentials };
    tester.start(&manual.runtime(), request, Arc::new(|| {}));
    settle(&mut tester, &manual);
    assert!(matches!(tester.probe(), Probe::Connected { .. }));
}

/// A project made for a test: its sessions on a runtime run by hand, its folder, the
/// keychain its passwords go to.
pub(crate) struct Project {
    pub(crate) manual: Manual,
    pub(crate) sessions: Arc<Sessions>,
    pub(crate) dir: std::path::PathBuf,
    pub(crate) keys: Arc<MemoryStore>,
}

pub(crate) fn project(name: &str) -> Project {
    let dir = std::env::temp_dir().join(format!("sources-{name}-{}", std::process::id()));
    kernel::scratch::remove_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let manual = Manual::new();
    let sessions =
        Sessions::new((ProjectId::new(), &dir), (EventBus::new(), manual.runtime()), None);
    sessions.set_load_drivers(database::Drivers::default().with(database::DriverFactory::new(
        ("server", "Server", Kind::Relational),
        (Some(1), || Arc::new(Server)),
    )));
    sessions
        .set_drivers(Arc::new(|id| (id == "server").then(|| Arc::new(Server) as Arc<dyn Driver>)));
    // The real file of sources (in the temp folder), memory for the keychain.
    sessions
        .catalog()
        .set_store(Arc::new(storage::TomlDataSources::at(Some(&dir), Some(dir.join("config")))));
    let keys = Arc::new(MemoryStore::default());
    let vault =
        SourceVaults { dir: dir.join("vaults"), keys: Arc::clone(&keys) as Arc<dyn SecretStore> };
    sessions.set_credentials(Arc::new(Credentials::new(
        Arc::new(vault),
        Arc::new(MemoryStore::default()),
    )));
    sessions.catalog().ensure_loaded();
    manual.run_all();
    Project { manual, sessions, dir, keys }
}

fn read_all(dir: &Path) -> String {
    let mut out = String::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.push_str(&read_all(&path));
        } else if let Ok(text) = std::fs::read_to_string(&path) {
            out.push_str(&text);
        }
    }
    out
}

#[test]
fn apply_keeps_the_password_encrypted_and_out_of_the_sources_file() {
    let p = project("apply");
    let mut editor = Editor::new(
        vec![info(&database::Drivers::default(), ("server", "Server"), &Server)],
        &[],
        &[],
    );
    editor.add("server");
    let host = Field::Spec("host".into());
    editor.input_mut(&host).unwrap().insert("db.example.com");
    editor.edited(&host);
    editor.input_mut(&Field::Password).unwrap().insert("Sup3r-Secret!");
    editor.edited(&Field::Password);
    let plan = editor.plan();
    let done: Arc<Mutex<Option<Result<(), String>>>> = Arc::default();
    let slot = Arc::clone(&done);
    apply(&p.sessions, &plan, Arc::new(move |r| *slot.lock().unwrap() = Some(r))).unwrap();
    assert_eq!(p.sessions.catalog().all().len(), 1, "in the catalog now");
    p.manual.run_all();
    assert_eq!(*done.lock().unwrap(), Some(Ok(())));
    let added = p.sessions.catalog().all().remove(0);
    assert_eq!(
        p.sessions.credentials().get(&added).as_ref().map(Secret::expose),
        Some("Sup3r-Secret!")
    );
    let written = read_all(&p.dir);
    assert!(written.contains("db.example.com"), "the source is written");
    assert!(!written.contains("Sup3r"), "never the password, anywhere in the project");
    assert_eq!(p.keys.len(), 1, "the vault's key in the keychain");
    // Removed: its vault goes too.
    let mut editor = Editor::new(
        vec![info(&database::Drivers::default(), ("server", "Server"), &Server)],
        std::slice::from_ref(&added),
        &[],
    );
    editor.remove();
    apply(&p.sessions, &editor.plan(), Arc::new(|_| {})).unwrap();
    p.manual.run_all();
    assert!(p.sessions.catalog().all().is_empty());
    assert_eq!(p.sessions.credentials().get(&added), None);
    assert!(p.keys.is_empty());
    kernel::scratch::remove_all(&p.dir);
}
