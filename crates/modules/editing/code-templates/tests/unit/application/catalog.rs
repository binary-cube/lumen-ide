use std::sync::Mutex;

use code_templates_domain::{FileProblem, TemplateFile};
use kernel::sync::Locked;
use kernel::work::Manual;

use super::*;
use crate::state::ProjectTemplates;

/// Templates kept in memory, each place's files changed by the test.
#[derive(Default)]
pub(crate) struct FakeStore {
    pub(crate) global: Mutex<Vec<(String, String)>>,
    pub(crate) project: Mutex<Vec<(String, String)>>,
    /// The global files there that can't be read.
    pub(crate) unread: Mutex<Vec<FileProblem>>,
    /// The files given from elsewhere (imported from, exported to).
    pub(crate) given: Mutex<Vec<(std::path::PathBuf, String)>>,
}

impl TemplateStore for FakeStore {
    fn files(&self, scope: Scope) -> (Vec<(String, String)>, Vec<FileProblem>) {
        let files = match scope {
            Scope::Global => self.global.locked().clone(),
            Scope::Project => self.project.locked().clone(),
            Scope::BuiltIn => Vec::new(),
        };
        let unread = match scope {
            Scope::Global => self.unread.locked().clone(),
            _ => Vec::new(),
        };
        (files, unread)
    }

    fn write(
        &self,
        scope: Scope,
        TemplateFile { name: file, text }: TemplateFile<'_>,
    ) -> Result<(), kernel::Failure> {
        let mut files = self.place(scope)?.locked();
        files.retain(|(name, _)| name != file);
        files.push((file.to_owned(), text.to_owned()));
        files.sort();
        Ok(())
    }

    fn remove(&self, scope: Scope, file: &str) -> Result<(), kernel::Failure> {
        self.place(scope)?.locked().retain(|(name, _)| name != file);
        Ok(())
    }

    fn read_given(&self, path: &std::path::Path) -> Result<String, kernel::Failure> {
        let given = self.given.locked();
        let found = given.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone());
        found.ok_or_else(|| kernel::Failure::new(kernel::FailureKind::Missing))
    }

    fn write_given(&self, path: &std::path::Path, text: &str) -> Result<(), kernel::Failure> {
        let mut given = self.given.locked();
        given.retain(|(p, _)| p != path);
        given.push((path.to_path_buf(), text.to_owned()));
        Ok(())
    }
}

impl FakeStore {
    fn place(&self, scope: Scope) -> Result<&Mutex<Vec<(String, String)>>, kernel::Failure> {
        match scope {
            Scope::Global => Ok(&self.global),
            Scope::Project => Ok(&self.project),
            Scope::BuiltIn => Err(kernel::Failure::new(kernel::FailureKind::Denied)),
        }
    }
}

pub(crate) fn file(abbreviation: &str, body: &str) -> (String, String) {
    let text = format!("[[template]]\nabbreviations = [\"{abbreviation}\"]\nbody = \"{body}\"");
    (format!("{abbreviation}.toml"), text)
}

#[test]
fn a_project_s_templates_are_read_on_the_worker_and_again_when_stale() {
    let store = Arc::new(FakeStore::default());
    store.global.locked().push(file("log", "mine($0)"));
    store.project.locked().push(file("log", "ours($0)"));
    store.project.locked().push(("broken.toml".into(), "[[template".into()));
    let manual = Arc::new(Manual::new());
    let runner: Arc<dyn kernel::work::Runner> = manual.clone();
    let templates = ProjectTemplates::new(store.clone(), (Some(runner), None));
    templates.stale();
    templates.poll();
    assert!(templates.busy(), "asked, not read yet");
    assert!(templates.catalog().is_empty(), "nothing until it's read: Tab never waits");
    assert_eq!(manual.run_all(), 1);
    assert!(templates.poll(), "the reading came");
    assert!(!templates.busy());
    let catalog = templates.catalog();
    let log = catalog.resolve(&code_templates_domain::Lookup::of(&["php"]), "log").unwrap();
    assert_eq!(log.data.body, "ours($0)", "the project's over the global one");
    // Changed on disk: read again, the newest kept.
    store.project.locked().clear();
    templates.stale();
    templates.poll();
    manual.run_all();
    templates.poll();
    assert_eq!(
        templates
            .catalog()
            .resolve(&code_templates_domain::Lookup::of(&["php"]), "log")
            .unwrap()
            .data
            .body,
        "mine($0)"
    );
}

#[test]
fn a_reading_asked_twice_runs_once_more_not_twice() {
    let store = Arc::new(FakeStore::default());
    let manual = Arc::new(Manual::new());
    let runner: Arc<dyn kernel::work::Runner> = manual.clone();
    let templates = ProjectTemplates::new(store, (Some(runner), None));
    templates.stale();
    templates.stale();
    templates.poll();
    assert_eq!(manual.run_all(), 1, "one reading for both asks");
    templates.poll();
    assert!(!templates.busy());
}

#[test]
fn what_s_wrong_in_the_files_is_kept() {
    let store = FakeStore::default();
    store.project.locked().push(("broken.toml".into(), "[[template".into()));
    store.project.locked().push(file("ok", "fine"));
    let (catalog, problems) = read_all(&store);
    assert_eq!(catalog.len(), 1);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].1.file, "broken.toml");
}
