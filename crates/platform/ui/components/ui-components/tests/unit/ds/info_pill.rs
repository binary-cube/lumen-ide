use super::*;
use crate::palette::Palette;
use text_layout::TextSystem;

/// The pill drawn at either edge of its area, centered along it, `margin` away; an empty
/// one draws nothing.
#[test]
fn the_pill_stands_where_it_is_asked() {
    let icons = &icons::Icons::builtin();
    let palette = Palette::dark();
    let ctx = Ctx::new(&palette, 2.0);
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let layer = scene.push_layer(None);
    let area = Rect::new((100.0, 50.0), (1000.0, 600.0));
    let mut pen = Pen { layer, text: &mut text, icons, ds: &ctx };
    let bottom = info_pill(&mut pen, area, &InfoPill::new("640 × 480"));
    assert!((bottom.center().x - area.center().x).abs() <= 1.0, "centered: {bottom:?}");
    assert_eq!(bottom.max_y(), area.max_y() - ctx.px(14.0), "its margin from the bottom");
    let top = info_pill(&mut pen, area, &InfoPill::new("640 × 480").at(PillEdge::Top).margin(4.0));
    assert_eq!(top.min_y(), area.min_y() + ctx.px(4.0));
    assert_eq!(top.size, bottom.size);
    assert_eq!(info_pill(&mut pen, area, &InfoPill::new("")), Rect::default());
}

/// A passing note shows, asks for the frame where it changes, and once its time is over the
/// pill tells its own text again (no frame asked then); one that stays stays, a failure in
/// the danger color, until cleared.
#[test]
fn a_passing_note_goes_and_a_failure_stays() {
    let now = kernel::time::now();
    let mut note = PassingNote::default().holding(Duration::from_millis(500));
    note.pass("Saved", now);
    let pill = InfoPill::new("640 × 480").noted(&note, now);
    assert_eq!((pill.text, pill.tone), ("Saved", PillTone::Muted));
    assert!(note.animating(now), "appearing: frames at the animations' pace");
    assert_eq!(note.next_frame(now), Some(now + Duration::from_millis(500)), "its hold's end");
    let holding = now + Duration::from_millis(300);
    assert!(!note.animating(holding), "holding: no frames");
    let fading = now + Duration::from_millis(550);
    if !kernel::anim::still() {
        assert!(note.animating(fading), "fading out");
        assert_eq!(
            note.next_frame(fading),
            Some(now + Duration::from_millis(500) + look::FADE.time),
            "its fade's end"
        );
    }
    let later = now + Duration::from_secs(5);
    assert_eq!(InfoPill::new("640 × 480").noted(&note, later).text, "640 × 480", "gone");
    assert!(note.next_frame(later).is_none() && !note.animating(later), "no frame once gone");

    note.fail("Can't save");
    let pill = InfoPill::new("640 × 480").noted(&note, later);
    assert_eq!((pill.text, pill.tone, pill.strength), ("Can't save", PillTone::Danger, 1.0));
    assert!(note.next_frame(later).is_none(), "a failure asks for no frame");
    note.clear();
    assert!(note.at(later).is_none() && !note.is_failure());
    assert_eq!(InfoPill::new("x").strength(3.0).strength, 1.0, "clamped");
}

/// Drawn with its motion: the first text as it is; a new one glides from the old width (the
/// new text appearing), and says it moves meanwhile; a new scale is taken at once.
#[test]
fn the_pill_glides_to_a_new_text_s_width() {
    let icons = &icons::Icons::builtin();
    let palette = Palette::dark();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let layer = scene.push_layer(None);
    let area = Rect::new((0.0, 0.0), (2000.0, 800.0));
    let ctx = Ctx::new(&palette, 2.0);
    let mut motion = PillMotion::default();
    let mut pen = Pen { layer, text: &mut text, icons, ds: &ctx };
    let short = info_pill_moving(&mut pen, (area, &InfoPill::new("Saved")), &mut motion);
    assert!(!motion.animating(), "the first text as it is");
    let wide = "640 × 480  ·  PNG  ·  12 KB";
    let target = info_pill(&mut pen, area, &InfoPill::new(wide)).size.width;
    let first = info_pill_moving(&mut pen, (area, &InfoPill::new(wide)), &mut motion);
    if !kernel::anim::still() {
        assert!(motion.animating(), "gliding to the new width");
        assert!(first.size.width < target, "from the old width: {first:?}");
        assert!((first.size.width - short.size.width).abs() <= 2.0, "{first:?} {short:?}");
    }
    // Another scale: no glide from the old pixels.
    let bigger = Ctx::new(&palette, 3.0);
    let mut pen = Pen { layer: pen.layer, text: pen.text, icons, ds: &bigger };
    let at_three = info_pill(&mut pen, area, &InfoPill::new(wide)).size.width;
    let now = info_pill_moving(&mut pen, (area, &InfoPill::new(wide)), &mut motion);
    assert_eq!(now.size.width, at_three, "taken at once");
    assert!(!motion.animating());
}

/// Gliding to a new text, it asks for its own frames while it's drawn (whoever holds it).
#[test]
fn the_pill_asks_for_its_frames_while_it_glides() {
    if kernel::anim::still() {
        return;
    }
    let icons = &icons::Icons::builtin();
    let palette = Palette::dark();
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let area = Rect::new((0.0, 0.0), (2000.0, 800.0));
    let ctx = Ctx::new(&palette, 2.0);
    let mut motion = PillMotion::default();
    let mut drawn = |scene: &mut render_api::Scene, said: &str| {
        scene.reset(kernel::Rgba::TRANSPARENT);
        let layer = scene.push_layer(None);
        let mut pen = Pen { layer, text: &mut text, icons, ds: &ctx };
        info_pill_moving(&mut pen, (area, &InfoPill::new(said)), &mut motion);
        scene.frame_wish()
    };
    assert_eq!(drawn(&mut scene, "Saved").due(), None, "the first text as it is: nothing");
    let gliding = drawn(&mut scene, "640 × 480  ·  PNG  ·  12 KB");
    assert_eq!(gliding.wished().map(|(by, _)| by).collect::<Vec<_>>(), ["info-pill"]);
}
