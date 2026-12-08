use std::sync::{Arc, Mutex};

use super::*;

fn problem(file: &str, line: usize) -> FileProblem {
    FileProblem { file: file.into(), line, message: "wrong".into() }
}

fn folders() -> Folders {
    Folders {
        global: Some("/config/templates".into()),
        project: Some("/site/.data/templates".into()),
    }
}

#[test]
fn a_broken_file_s_errors_are_on_its_lines_where_it_is() {
    let problems =
        [(Scope::Project, problem("php.toml", 3)), (Scope::Global, problem("all.toml", 0))];
    let found = found(&problems, (&folders(), Path::new("/site")));
    let project = &found[Path::new(".data/templates/php.toml")];
    assert_eq!(project[0].line, 2, "0-based");
    let global = &found[Path::new("/config/templates/all.toml")];
    assert_eq!(global[0].line, 0, "the whole file: its first line");
}

#[test]
fn errors_are_told_once_per_reading_and_cleared_when_mended() {
    let events = EventBus::default();
    let heard: Arc<Mutex<Vec<(DiagnosticsScope, usize)>>> = Arc::default();
    let into = Arc::clone(&heard);
    let _heard = events.subscribe(move |e: &DiagnosticsFound| {
        into.lock().unwrap().push((e.scope.clone(), e.diagnostics.len()));
    });
    let mut reporter = Reporter::new((Path::new("/site"), &events), folders());
    let broken = [(Scope::Project, problem("php.toml", 3))];
    reporter.report((1, &broken));
    reporter.report((1, &broken));
    let file = DiagnosticsScope::File(".data/templates/php.toml".into());
    assert_eq!(*heard.lock().unwrap(), [(file.clone(), 1)], "once");
    reporter.report((2, &[]));
    assert_eq!(heard.lock().unwrap().last(), Some(&(file, 0)), "cleared");
}
