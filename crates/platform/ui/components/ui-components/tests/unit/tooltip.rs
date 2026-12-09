use super::*;
use crate::Palette;
use crate::ds::{Ctx, ScenePen};
use render_api::Scene;
use text_layout::TextSystem;

/// `tips` painted over `window` at scale 1, with the built-in icons.
fn paint(
    tips: &mut Tooltips,
    (text, scene): (&mut TextSystem, &mut Scene),
    palette: &Palette,
    window: Rect,
) {
    let (icons, ds) = (icons::Icons::builtin(), Ctx::new(palette, 1.0));
    tips.paint(&mut ScenePen { scene, text, icons: &icons, ds: &ds }, window);
}

/// A tooltip shown says where it is (its pill and its arrow toward the element), what must
/// show over a page of the system's web engine; hidden, nowhere.
#[test]
fn a_shown_tooltip_says_where_it_is() {
    let (mut text, mut scene, palette) = (TextSystem::new(), Scene::default(), Palette::dark());
    let window = Rect::new((0.0, 0.0), (800.0, 600.0));
    let anchor = Rect::new((700.0, 100.0), (30.0, 30.0));
    let mut tips = Tooltips::default();
    assert!(tips.areas().is_empty());
    tips.set(Some(Tip::new(anchor, "Diagrams").with_delay(Duration::ZERO)));
    paint(&mut tips, (&mut text, &mut scene), &palette, window);
    let areas = tips.areas().to_vec();
    assert_eq!(areas.len(), 2, "{areas:?}");
    let (pill, arrow) = (areas[0].0, areas[1].0);
    assert!(pill.min_y() >= anchor.max_y() && window.contains(pill.center()));
    assert!(arrow.min_y() >= anchor.max_y() - 0.5 && arrow.max_y() <= pill.min_y() + 0.5);
    assert!((arrow.center().x - anchor.center().x).abs() <= 0.5, "under the element");
    tips.hide();
    assert!(tips.areas().is_empty());
}

/// A wide item (a field across the window): its tooltip by the mouse, where it was when it
/// appeared (it doesn't chase it after); a narrow one at its middle whatever the mouse.
#[test]
fn a_wide_item_s_tooltip_shows_by_the_mouse() {
    let (mut text, mut scene, palette) = (TextSystem::new(), Scene::default(), Palette::dark());
    let window = Rect::new((0.0, 0.0), (1600.0, 600.0));
    let field = Rect::new((20.0, 100.0), (1500.0, 30.0));
    let mut tips = Tooltips::default();
    tips.pointer(kernel::Point::new(300.0, 115.0));
    tips.set(Some(Tip::new(field, "SQL condition").with_delay(Duration::ZERO)));
    paint(&mut tips, (&mut text, &mut scene), &palette, window);
    // By the mouse, just left of its cursor (never under it).
    let arrow = tips.areas()[1].0;
    assert!(arrow.max_x() <= 300.0 && arrow.center().x >= 285.0, "by the mouse: {arrow:?}");
    // The mouse moves on over the same field: it stays where it showed.
    tips.pointer(kernel::Point::new(900.0, 115.0));
    paint(&mut tips, (&mut text, &mut scene), &palette, window);
    assert_eq!(tips.areas()[1].0, arrow);
    // A narrow item: at its middle.
    let button = Rect::new((700.0, 100.0), (30.0, 30.0));
    tips.set(None);
    tips.pointer(kernel::Point::new(702.0, 115.0));
    tips.set(Some(Tip::new(button, "Pause").with_delay(Duration::ZERO)));
    paint(&mut tips, (&mut text, &mut scene), &palette, window);
    let arrow = tips.areas()[1].0;
    assert!(arrow.min_x() >= button.min_x() && arrow.max_x() <= button.max_x(), "on it: {arrow:?}");
}

/// Hovered: it waits its delay (one frame asked, for then) and shows nothing before; once
/// shown, the next item's shows at once; the same item again changes nothing; leaving hides.
#[test]
fn a_tooltip_waits_then_moves_at_once() {
    let (mut text, mut scene, palette) = (TextSystem::new(), Scene::default(), Palette::dark());
    let window = Rect::new((0.0, 0.0), (800.0, 600.0));
    let (a, b) = (Rect::new((100.0, 100.0), (30.0, 30.0)), Rect::new((140.0, 100.0), (30.0, 30.0)));
    let mut tips = Tooltips::default();
    assert!(!tips.set(Some(Tip::new(a, "Run"))), "waiting: nothing to draw yet");
    assert!(tips.deadline().is_some(), "one frame asked, for when it shows");
    paint(&mut tips, (&mut text, &mut scene), &palette, window);
    assert!(tips.areas().is_empty(), "not before its delay");
    assert!(!tips.set(Some(Tip::new(a, "Run"))), "the same item: nothing new");
    tips.set(None);
    tips.set(Some(Tip::new(a, "Run").with_delay(Duration::ZERO)));
    paint(&mut tips, (&mut text, &mut scene), &palette, window);
    assert!(!tips.areas().is_empty(), "shown");
    assert!(tips.set(Some(Tip::new(b, "Stop"))), "another item: at once");
    assert!(tips.deadline().is_none(), "no wait");
    assert!(tips.set(None), "left: hidden");
    assert!(tips.areas().is_empty());
}

/// Drawn while it appears, a tooltip asks for its own frames; in place, none.
#[test]
fn a_tooltip_asks_for_its_own_frames_while_it_appears() {
    let clock = kernel::time::TestClock::stopped();
    let (mut text, mut scene, palette) = (TextSystem::new(), Scene::default(), Palette::dark());
    let window = Rect::new((0.0, 0.0), (800.0, 600.0));
    let mut tips = Tooltips::default();
    tips.set(Some(
        Tip::new(Rect::new((100.0, 100.0), (30.0, 30.0)), "Run").with_delay(Duration::ZERO),
    ));
    paint(&mut tips, (&mut text, &mut scene), &palette, window);
    let wish = scene.frame_wish();
    assert_eq!(wish.wished().collect::<Vec<_>>(), [("tooltip", clock.now())]);
    clock.advance(Duration::from_secs(2));
    scene.reset(kernel::Rgba::TRANSPARENT);
    paint(&mut tips, (&mut text, &mut scene), &palette, window);
    assert_eq!(scene.frame_wish().due(), None, "in place");
}
