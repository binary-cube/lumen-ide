use super::*;

/// Each of the three is told to the scene under the part's name; nothing wanted, nothing told.
#[test]
fn what_a_part_wants_is_told_to_the_scene() {
    let clock = kernel::time::TestClock::stopped();
    let now = kernel::time::now();
    let mut scene = Scene::default();
    Frames::default().ask(&mut scene, "quiet");
    assert_eq!(scene.frame_wish().due(), None);
    let later = now + std::time::Duration::from_millis(300);
    Frames { moving: true, at: Some(later), loading: true }.ask(&mut scene, "view");
    let wish = scene.frame_wish();
    assert_eq!(wish.wished().collect::<Vec<_>>(), [("view", now)], "the soonest: now");
    assert!(wish.loading());
    drop(clock);
}

/// A spinner and a progress sweeping by the clock ask for a loader's pace while drawn; a
/// progress with a known end asks nothing.
#[test]
fn a_spinner_and_a_sweep_ask_for_a_loader_s_pace() {
    let palette = crate::Palette::dark();
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let mut scene = Scene::default();
    let layer = scene.push_layer(None);
    crate::ds::loader_spinner((layer, &ctx), (0.0, 10.0), &crate::ds::Loader::default());
    assert_eq!(scene.frame_wish().loaders().collect::<Vec<_>>(), ["spinner"]);
    let mut scene = Scene::default();
    let layer = scene.push_layer(None);
    let track = kernel::Rect::new((0.0, 0.0), (100.0, 4.0));
    crate::ds::ProgressBar::unknown().paint_bar(layer, &ctx, track);
    assert_eq!(scene.frame_wish().loaders().collect::<Vec<_>>(), ["progress"], "sweeping");
    let mut scene = Scene::default();
    let layer = scene.push_layer(None);
    crate::ds::ProgressBar::of(0.5).paint_bar(layer, &ctx, track);
    assert!(!scene.frame_wish().loading(), "a known end: no frames");
}
