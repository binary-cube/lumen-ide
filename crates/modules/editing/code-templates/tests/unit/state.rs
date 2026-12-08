use super::*;

const PACK: TemplatePack = TemplatePack {
    module: "lang.sample",
    toml: "[[template]]\nabbreviations = [\"hi\"]\ndescription = \"Hi\"\nlanguages = [\"sample\"]\nbody = \"hello\"\n",
};

#[test]
fn the_built_in_templates_are_read_at_first_use_and_let_go_when_idle() {
    let state = State::default();
    state.use_packs(&[PACK]);
    assert!(!state.loaded(), "nothing read before it's needed");
    assert_eq!(state.built_in().len(), 1);
    assert_eq!(state.built_in_listed().len(), 1);
    assert!(state.loaded());
    assert!(!state.release_idle(Duration::from_secs(3600)), "used just now: kept");
    assert!(state.release_idle(Duration::ZERO));
    assert!(!state.loaded());
    assert_eq!(state.built_in().len(), 1, "read again when needed");
}
