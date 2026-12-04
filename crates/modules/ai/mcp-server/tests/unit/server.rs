use super::*;
use serde_json::json;

/// A path an agent gives: in the project (relative or absolute), never out of it.
#[test]
fn a_path_stays_in_the_project() {
    let root = Path::new("/work/p");
    assert_eq!(inside(root, "src/a.php"), Some(PathBuf::from("/work/p/src/a.php")));
    assert_eq!(inside(root, "/work/p/src/a.php"), Some(PathBuf::from("/work/p/src/a.php")));
    assert_eq!(inside(root, "../q/a.php"), None);
    assert_eq!(inside(root, "src/../../etc/passwd"), None);
    assert_eq!(inside(root, "/etc/passwd"), None);
    assert_eq!(inside(root, "/work/pp/a.php"), None, "another folder starting the same");
}

/// A call about a file goes to the window whose project holds it; a call about none, or
/// about a file of no open project, to the window worked in last (that one closed: the
/// first open).
#[test]
fn a_call_goes_to_its_project_s_window() {
    let (a, b) = (kernel::ProjectId::new(), kernel::ProjectId::new());
    let windows = [(a, PathBuf::from("/a")), (b, PathBuf::from("/b"))];
    let to = |path: Option<&str>, id, root: &str, focused| {
        for_window(path.map(Path::new), (id, Path::new(root)), (&windows, focused))
    };
    assert!(to(Some("/a/x.php"), a, "/a", Some(b)), "its own project's, focused or not");
    assert!(!to(Some("/b/x.php"), a, "/a", Some(a)));
    assert!(to(None, b, "/b", Some(b)) && !to(None, a, "/a", Some(b)), "to the focused one");
    assert!(to(Some("/c/x.php"), b, "/b", Some(b)) && !to(Some("/c/x.php"), a, "/a", Some(b)));
    let gone = kernel::ProjectId::new();
    assert!(to(None, a, "/a", Some(gone)) && !to(None, b, "/b", Some(gone)), "the first open");
    // Absolute as the system has them (a drive on Windows).
    let absolute = if cfg!(windows) { r"C:\a\x" } else { "/a/x" };
    assert_eq!(path_of(&json!({"path": absolute})), Some(PathBuf::from(absolute)));
    assert_eq!(path_of(&json!({"path": "rel"})), None);
}

/// The tools are the load's as it is when an agent asks, not as they were when the server
/// started (its settings are applied before the module is told what the load holds): one
/// told after the start is listed.
#[test]
fn the_tools_are_asked_at_each_message() {
    #[derive(Debug)]
    struct Echo;
    impl McpTool for Echo {
        fn name(&self) -> &'static str {
            "echo"
        }
        fn description(&self) -> &'static str {
            "says it back"
        }
        fn input_schema(&self) -> Value {
            json!({ "type": "object" })
        }
        fn kind(&self) -> mcp::ToolKind {
            mcp::ToolKind::Read
        }
        fn call(&self, _: &Value, _: &mut dyn workbench_model::WorkbenchHost, _: mcp::Reply) {}
    }
    let told: Arc<Mutex<Vec<Arc<dyn McpTool>>>> = Arc::default();
    let given = Arc::clone(&told);
    let answer = handler(Arc::new(move || given.lock().unwrap().clone()));
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let names = |reply: Option<Value>| -> Vec<String> {
        reply
            .and_then(|r| r["result"]["tools"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|t| t["name"].as_str().map(str::to_owned))
            .collect()
    };
    assert!(names(answer(&list)).is_empty(), "none told yet");
    told.lock().unwrap().push(Arc::new(Echo));
    assert_eq!(names(answer(&list)), vec!["echo".to_owned()], "told after the start: listed");
}
