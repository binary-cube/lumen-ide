use super::*;

#[test]
fn it_activates() {
    let mut registry = extensions::ModuleRegistry::default();
    registry.register(Box::new(NotesModule));
    let (_, reports) = registry.activate(&Default::default());
    assert_eq!(reports[0].state, extensions::ModuleState::Active);
    assert_eq!(reports[0].id.as_str(), "project.notes");
}
