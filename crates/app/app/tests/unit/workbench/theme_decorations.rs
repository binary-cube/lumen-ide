//! The theme's decorations in the window: nothing made for a theme without them; for the
//! Christmas theme a layer right above the window's background, behind every card; frames
//! asked only while the window is shown, focused and in use (none once idle, hidden,
//! unfocused or still); a frame of only them redrawing their layer and nothing else; let
//! go when the theme changes.

use std::time::{Duration, Instant};

use super::*;

fn theme(id: &str) -> ResolvedTheme {
    let mut registry = theming::ThemeRegistry::default();
    for theme in crate::themes::loaded_themes() {
        registry.register(theme);
    }
    registry.resolve(&theming::ThemeId::parse(id)).unwrap()
}

fn window(theme_id: &str) -> (Workbench, TextSystem, Scene) {
    let (support, _) = crate::modules::load(&extensions::ModuleSelection::default());
    let mut wb = Workbench::new(Arc::new(support), Ports::local());
    wb.forget_projects();
    wb.resize(PhysicalSize::new(2400, 1400), 2.0);
    wb.set_theme(theme(theme_id));
    wb.set_decorations_window(true, true, false);
    let mut text = TextSystem::new();
    let mut scene = Scene::default();
    wb.paint(&mut text, &mut scene);
    (wb, text, scene)
}

#[test]
fn a_theme_without_decorations_makes_nothing_and_asks_no_frame() {
    let (wb, _, _) = window("default-dark");
    assert!(!wb.decorations_drawn());
    assert_eq!(wb.decorations_deadline(Instant::now()), None);
    assert_eq!(wb.decorations_memory(), (0, 0));
}

#[test]
fn the_christmas_theme_draws_behind_the_cards() {
    let (wb, _, scene) = window("christmas-dark");
    assert!(wb.decorations_drawn());
    let index = wb.chrome.decorations.layer.unwrap();
    let layer = &scene.layers()[index];
    assert!(!layer.images.is_empty(), "the garland drawn");
    // Before the editor's card: covered by it.
    let card =
        scene.layers().iter().position(|l| l.quads.iter().any(|q| q.bounds == wb.card)).unwrap();
    assert!(index < card, "behind the editor's card");
    // Nothing of it wholly under a card (not drawn there).
    for image in &layer.images {
        assert!(!ui_workbench::decorations::hidden(&image.bounds, &wb.chrome.decorations.covered));
    }
    assert!(wb.decorations_memory().0 > 0);
}

#[test]
fn frames_are_asked_only_while_the_window_is_in_use() {
    let (mut wb, _, _) = window("christmas-dark");
    let now = Instant::now();
    wb.decorations_input(now);
    let next = wb.decorations_deadline(now).expect("moving while in use");
    // At the pace set (the user's setting, read by the module: 10–30 frames a second).
    let fps = wb.chrome.decorations.fps;
    assert!((1..=ui_workbench::decorations::MAX_FPS).contains(&fps));
    assert_eq!(next - now, Duration::from_secs(1) / fps, "at most {fps} frames a second");
    // Unfocused, hidden, still (static, reduced motion, saving power): none.
    for (focused, visible, still) in
        [(false, true, false), (true, false, false), (true, true, true)]
    {
        wb.set_decorations_window(focused, visible, still);
        assert_eq!(wb.decorations_deadline(now), None, "{focused} {visible} {still}");
    }
    wb.set_decorations_window(true, true, false);
    // No input for a while: no more frames (a still frame, 0 CPU) — until input comes (after
    // the pause set; none when they never stop).
    let Some(pause) = wb.chrome.decorations.idle else { return };
    let idle = now + pause + Duration::from_secs(1);
    assert_eq!(wb.decorations_deadline(idle), None, "idle: no redraw requested");
    wb.decorations_input(idle);
    assert!(wb.decorations_deadline(idle).is_some());
}

#[test]
fn a_frame_of_only_the_decorations_redraws_their_layer_alone() {
    let (mut wb, _, mut scene) = window("christmas-dark");
    let index = wb.chrome.decorations.layer.unwrap();
    let others: Vec<(usize, usize, usize)> =
        scene.layers().iter().map(|l| (l.quads.len(), l.images.len(), l.glyphs.len())).collect();
    std::thread::sleep(Duration::from_millis(80));
    assert!(wb.repaint_decorations(&mut scene));
    for (i, l) in scene.layers().iter().enumerate() {
        if i != index {
            assert_eq!((l.quads.len(), l.images.len(), l.glyphs.len()), others[i], "layer {i}");
        }
    }
    assert!(!scene.layers()[index].images.is_empty());
}

#[test]
fn another_theme_lets_them_go() {
    let (mut wb, mut text, mut scene) = window("christmas-light");
    assert!(wb.decorations_drawn());
    wb.set_theme(theme("default-light"));
    wb.paint(&mut text, &mut scene);
    assert!(!wb.decorations_drawn());
    assert_eq!(wb.decorations_memory(), (0, 0), "nothing kept");
    assert!(!wb.repaint_decorations(&mut scene));
}

/// The tests needing a module of their own (plan 109).
#[path = "../../integration/workbench/theme_decorations.rs"]
mod integration;
