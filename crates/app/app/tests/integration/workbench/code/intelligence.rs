//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// The built-in engine's answers to the engines' comparison (`tools/lsp-compare/run.sh`):
/// the probes prepared by it (`EDITOR_PROBES`, JSON) asked of the app as the editor asks
/// them, PHP on the built-in engine whatever the settings say; the answers and how long
/// each took go to `EDITOR_PROBE_ANSWERS`. Ignored, and nothing done without them.
#[test]
#[ignore = "the engines' comparison: run by tools/lsp-compare/run.sh"]
fn the_comparisons_probes_answered_by_the_built_in_engine() {
    let (Some(probes), Some(out)) =
        (std::env::var_os("EDITOR_PROBES"), std::env::var_os("EDITOR_PROBE_ANSWERS"))
    else {
        return;
    };
    let probes: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(probes).unwrap()).unwrap();
    let mut chosen = language_servers::settings::config();
    chosen.engines = vec![(
        "php".into(),
        language_servers::settings::Choice {
            engine: code_intelligence::servers::Engine::BuiltIn,
            server: None,
        },
    )];
    let _pinned = language_servers::settings::pin(chosen);
    let mut text = TextSystem::new();
    let mut answers = serde_json::Map::new();
    let mut projects = serde_json::Map::new();
    for (name, root) in probes["projects"].as_object().unwrap() {
        let root = crate::workbench::canonical(&PathBuf::from(root.as_str().unwrap()));
        let (mut wb, took) = probed_project(&root);
        projects.insert(name.clone(), serde_json::json!({ "index_seconds": took }));
        for probe in probes["probes"].as_array().unwrap() {
            if probe["project"].as_str() == Some(name.as_str()) {
                let id = probe["id"].as_str().unwrap().to_owned();
                answers.insert(id, probe_answer(&mut wb, &mut text, &root, probe));
            }
        }
    }
    let written = serde_json::json!({ "engine": "ours", "projects": projects, "answers": answers });
    std::fs::write(out, serde_json::to_string_pretty(&written).unwrap()).unwrap();
}
