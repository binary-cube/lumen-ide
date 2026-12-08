use super::*;

use crate::memory;

#[test]
fn the_block_switches_what_the_templates_do() {
    let s = memory::settings();
    let state = Arc::new(State::default());
    let block = TemplateSettings(Arc::clone(&state));
    let scope = SettingsScope {
        settings: &s,
        project: None,
        project_data: None,
        wake: None,
        language: None,
    };
    let rows = block.block(scope).rows;
    assert!(matches!(rows[0], SettingsRow::Toggle { key: "on_tab", on: true, .. }));
    assert!(matches!(rows[3], SettingsRow::Actions { .. }));
    assert_eq!(block.command(OPEN), Some(crate::MANAGE));
    assert!(block.command_leaves(OPEN), "the settings close for the window");
    block.choose(scope, "on_tab", 0);
    block.choose(scope, "built_in", 0);
    assert!(!s.get(&ON_TAB));
    let switches = state.switches();
    assert!(!switches.on_tab && switches.in_completion && !switches.built_in);
}
