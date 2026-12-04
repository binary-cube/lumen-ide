//! A module's use cases: the disk, a process or the views named there are refused; a comment
//! naming them, or a view naming them, is not.

use super::*;

fn source(path: &str, text: &str) -> Source {
    Source { path: path.into(), text: text.into() }
}

#[test]
fn a_use_case_names_no_disk_and_no_view() {
    let sources = [
        source(
            "modules/a/b/src/application/x.rs",
            "use crate::views::list;\nlet t = std::fs::read(p);",
        ),
        source("modules/a/b/src/application/y.rs", "// std::fs is the infra's\nfn ok() {}"),
        source("modules/a/b/src/views/list.rs", "let t = std::fs::read(p);"),
    ];
    let found = violations(&sources);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("modules/a/b/src/application/x.rs:1:"));
    assert!(found[1].contains("std::fs"));
}
