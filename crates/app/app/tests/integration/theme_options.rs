//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// The Matrix theme's digital rain (plan 45): on by default; switched off in Settings →
/// Appearance, the choice is saved for Matrix only and wins over the theme's default every
/// time it's resolved, and another theme has no rain whatever Matrix's choice.
#[test]
fn matrix_s_rain_turned_off_stays_off() {
    use theming::decorations::LayerKind;
    let _turn = TURNS.locked();
    let settings = SettingsService::new(Arc::new(Memory::default()));
    let mut registry = theming::ThemeRegistry::default();
    for theme in crate::themes::loaded_themes() {
        registry.register(theme);
    }
    let matrix = theming::ThemeId::parse("matrix");
    let resolve =
        |id: &theming::ThemeId| registry.resolve_with(id, &saved(&settings, &id.0)).unwrap();
    assert!(resolve(&matrix).decorations().first(LayerKind::Matrix).is_some(), "on by default");
    set_active(&resolve(&matrix));
    let scope = SettingsScope {
        settings: &settings,
        project: None,
        project_data: None,
        wake: None,
        language: None,
    };
    let block = ThemeOptionSettings.block(scope);
    assert_eq!(block.rows.len(), 2, "the rain's switch and its density");
    ThemeOptionSettings.choose(scope, key("rain"), 0);
    assert_eq!(saved(&settings, "matrix"), vec![("rain".to_owned(), "false".to_owned())]);
    assert!(resolve(&matrix).decorations().first(LayerKind::Matrix).is_none(), "kept off");
    let other = theming::ThemeId::parse("default-dark");
    assert!(resolve(&other).decorations().is_empty());
    // Back on: the theme's own again.
    ThemeOptionSettings.choose(scope, key("rain"), 1);
    assert!(resolve(&matrix).decorations().first(LayerKind::Matrix).is_some());
}
