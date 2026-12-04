//! The transitions: a tween moves toward its target and settles there, retargets from where
//! it is (no jump), asks for frames only while it moves; an appearance is whole before it
//! ever opened, starts from nothing when it does.

use std::time::Duration;

use super::*;

/// Long enough that a test's own time doesn't end it.
const LONG: Duration = Duration::from_secs(60);
/// A transition over almost at once, and a wait well past it.
const QUICK: Duration = Duration::from_millis(1);
const PAST: Duration = Duration::from_millis(20);

#[test]
fn a_tween_moves_toward_its_target_and_settles() {
    let mut t = Tween::new(0.0, LONG);
    assert!(!t.animating(), "at rest: no frames");
    assert!(t.retarget(1.0));
    assert!(!t.retarget(1.0), "the same target: nothing new");
    assert!(t.animating());
    assert!(t.value() < 0.1, "barely started");
    assert_eq!(t.target(), 1.0);
    t.set(0.5);
    assert_eq!(t.value(), 0.5, "set: no transition");
    assert!(!t.animating());
    let clock = crate::time::TestClock::stopped();
    let mut quick = Tween::new(0.0, QUICK);
    quick.retarget(1.0);
    clock.advance(PAST);
    assert_eq!(quick.value(), 1.0, "its time past: there");
    assert!(!quick.animating());
}

/// Turned back halfway, it starts from where it is, not from either end.
#[test]
fn a_tween_retargets_from_where_it_is() {
    let mut t = Tween::new(0.0, LONG);
    t.set(0.4);
    t.retarget(1.0);
    let at = t.value();
    t.retarget(0.0);
    assert!((t.value() - at).abs() < 0.01, "no jump");
}

#[test]
fn an_appearance_is_whole_until_it_opens() {
    let mut a = Appear::default();
    assert_eq!(a.value(), 1.0);
    assert!(!a.animating());
    a.start(LONG);
    assert!(a.value() < 0.1);
    assert!(a.animating());
    let clock = crate::time::TestClock::stopped();
    a.start(QUICK);
    clock.advance(PAST);
    assert_eq!(a.value(), 1.0);
    assert!(!a.animating());
}

/// Attention: fades in, pulses (dips and comes back), then holds still with no frames;
/// let go, it fades out from where it was and is gone, asking for frames only meanwhile.
#[test]
fn attention_fades_in_pulses_holds_and_fades_out() {
    let look = AttentionLook::default();
    let start = std::time::Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut a = Attention::new(look, start);
    assert_eq!(a.value(start), 0.0, "from nothing");
    assert!(a.animating(start));
    let faded_in = look.fade.as_millis() as u64;
    assert!((a.value(at(faded_in)) - 1.0).abs() < 1e-3, "whole once faded in");
    let half = faded_in + look.period.as_millis() as u64 / 2;
    assert!((a.value(at(half)) - look.low).abs() < 1e-3, "a pulse dips to its low");
    let still = faded_in + look.period.as_millis() as u64 * u64::from(look.pulses);
    assert_eq!(a.value(at(still + 1)), 1.0, "then whole");
    assert!(!a.animating(at(still + 1)), "holding still: no frames");
    assert!(!a.released() && !a.gone(at(still + 1)));
    a.release(at(still + 10));
    a.release(at(still + 500));
    assert!(a.animating(at(still + 20)), "fading out");
    assert!(a.value(at(still + 20)) < 1.0);
    let out = still + 10 + faded_in;
    assert!(a.gone(at(out)) && !a.animating(at(out)));
    assert_eq!(a.value(at(out)), 0.0);
}

/// Every curve starts at 0 and ends at 1; the smooth ones stay within, the lively ones pass
/// the end a little on the way.
#[test]
fn the_curves_go_from_start_to_end() {
    let all = [
        Ease::Linear,
        Ease::InQuad,
        Ease::OutQuad,
        Ease::InOutQuad,
        Ease::InCubic,
        Ease::OutCubic,
        Ease::InOutCubic,
        Ease::OutQuart,
        Ease::InOutQuart,
        Ease::OutExpo,
        Ease::InOutSine,
        Ease::OutBack,
        Ease::OutElastic,
        Ease::OutBounce,
    ];
    for ease in all {
        assert!(ease.at(0.0).abs() < 1e-3, "{ease:?} starts at 0");
        assert!((ease.at(1.0) - 1.0).abs() < 1e-3, "{ease:?} ends at 1");
    }
    assert!(Ease::OutBack.at(0.7) > 1.0, "overshoots");
    assert!(Ease::OutCubic.at(0.5) > 0.5 && Ease::InCubic.at(0.5) < 0.5);
    assert!((Ease::InOutCubic.at(0.5) - 0.5).abs() < 1e-3, "symmetric");
    assert_eq!(lerp(10.0, 20.0, 0.25), 12.5);
    assert_eq!((smoothstep(0.0, 1.0, -1.0), smoothstep(0.0, 1.0, 2.0)), (0.0, 1.0));
    assert!((smoothstep(0.0, 1.0, 0.5) - 0.5).abs() < 1e-3);
}

/// A motion: still before it starts and during its delay, moving along its curve, resting at
/// its end; repeated, there and back, or forever (never resting); frames asked only while it
/// moves.
#[test]
fn a_motion_moves_as_described() {
    let now = std::time::Instant::now();
    let ms = |n: u64| now + Duration::from_millis(n);
    let m = Motion::from(0.0).to(100.0).over(Duration::from_millis(100)).ease(Ease::Linear);
    assert_eq!(m.value(now), 0.0, "not started");
    assert!(!m.animating(now));
    let m = m.delay(Duration::from_millis(50)).start(now);
    assert_eq!(m.value(ms(40)), 0.0, "waiting its delay");
    assert!(m.animating(ms(40)));
    assert_eq!(m.next_frame(ms(10)), Some(ms(50)), "a frame when the delay ends");
    assert!((m.value(ms(100)) - 50.0).abs() < 0.5);
    assert_eq!(m.value(ms(500)), 100.0);
    assert!(m.done(ms(151)) && m.next_frame(ms(151)).is_none());
    let pulse = Motion::from(0.0)
        .to(1.0)
        .over(Duration::from_millis(100))
        .ease(Ease::Linear)
        .yoyo()
        .repeat(2)
        .start(now);
    assert!((pulse.value(ms(150)) - 0.5).abs() < 0.01, "on its way back");
    assert_eq!(pulse.value(ms(300)), 0.0, "back where it began");
    let forever = Motion::from(0.0).to(1.0).forever().start(now);
    assert!(forever.animating(ms(3_600_000)), "never rests");
    let still = Motion::from(5.0).to(5.0).start(now);
    assert!(!still.animating(now), "to itself: no frames");
    let looked = Motion::from(0.0).to(1.0).like(look::APPEAR).start(now);
    assert!(looked.animating(now + look::APPEAR.time / 2));
    assert!(!looked.animating(now + look::APPEAR.time));
}

/// A fade shows when touched, holds, then goes; touched again it holds again; held (the
/// pointer on it) it stays; frames only while it fades.
#[test]
fn a_fade_shows_holds_and_goes() {
    let now = std::time::Instant::now();
    let ms = |n: u64| now + Duration::from_millis(n);
    let mut f = Fade::new(
        Duration::from_millis(100),
        Duration::from_millis(500),
        Duration::from_millis(100),
    );
    assert_eq!(f.value(now, false), 0.0);
    assert!(!f.animating(now, false));
    f.touch(now);
    assert!(f.animating(ms(50), false), "fading in");
    assert_eq!(f.value(ms(300), false), 1.0);
    assert!(!f.animating(ms(300), false), "holding: no frames");
    assert_eq!(f.next_frame(ms(300), false), Some(ms(500)), "the hold's end");
    assert!(f.value(ms(550), false) < 1.0, "fading out");
    assert_eq!(f.value(ms(550), true), 1.0, "held: it stays");
    f.touch(ms(560));
    assert!(f.value(ms(800), false) > 0.9, "touched again: holds again");
    assert_eq!(f.value(ms(2000), false), 0.0, "gone");
    assert!(f.next_frame(ms(2000), false).is_none());
}

/// A spring follows its target smoothly, never past it, and settles there; the target moved
/// midway, it goes on from where it is.
#[test]
fn a_spring_follows_without_passing() {
    let now = std::time::Instant::now();
    let ms = |n: u64| now + Duration::from_millis(n);
    let mut s = Spring::new(0.0);
    assert!(!s.animating());
    s.to(100.0, now);
    assert!(s.animating());
    let mut last = 0.0;
    for step in 1..=60 {
        let v = s.value(ms(step * 16));
        assert!(v >= last - 1e-3 && v <= 100.0 + 1e-3, "{v} after {last}");
        last = v;
    }
    assert!((last - 100.0).abs() < 1.0, "almost there: {last}");
    s.to(50.0, ms(1000));
    let v = s.value(ms(1016));
    assert!(v > 50.0 && v <= 100.0, "on its way back from where it was: {v}");
    let settled = s.value(ms(5000));
    assert_eq!(settled, 50.0);
    assert!(!s.animating());
}

/// A time of zero is instant everywhere: at the end at once, no frames asked.
#[test]
fn a_zero_time_is_instant() {
    let now = std::time::Instant::now();
    let m = Motion::from(0.0).to(1.0).like(look::INSTANT).start(now);
    assert_eq!(m.value(now), 1.0);
    assert!(!m.animating(now) && m.next_frame(now).is_none());
    let mut t = Tween::new(0.0, Duration::ZERO);
    t.retarget(1.0);
    assert_eq!(t.value(), 1.0);
    assert!(!t.animating());
    let mut a = Appear::default();
    a.start(Duration::ZERO);
    assert_eq!(a.value(), 1.0);
    assert!(!a.animating());
    let mut f = Fade::new(Duration::ZERO, Duration::from_millis(100), Duration::ZERO);
    f.touch(now);
    assert_eq!(f.value(now, false), 1.0, "shown at once");
    assert!(!f.animating(now, false));
    assert_eq!(f.value(now + Duration::from_millis(100), false), 0.0, "gone at once");
    assert!(!f.animating(now + Duration::from_millis(100), false));
}

/// A list's rows appear one after another: the first at once, the next a moment later, the
/// rows past the first few with the last of them; whole before any list, at rest no frames.
#[test]
fn a_lists_rows_appear_one_after_another() {
    let now = std::time::Instant::now();
    let mut s = Stagger::default();
    assert_eq!(s.value(3, now), 1.0, "no list yet: whole");
    s.start(now);
    let soon = now + Duration::from_millis(40);
    assert!(s.value(0, soon) > s.value(1, soon) && s.value(1, soon) > s.value(2, soon));
    assert_eq!(s.value(100, soon), s.value(12, soon), "the rest with the last");
    assert!(s.animating(soon));
    let later = now + Duration::from_secs(1);
    assert_eq!(s.value(100, later), 1.0);
    assert!(!s.animating(later));
}

/// Motion off (this thread only, as a test may): every movement at its end at once, no frames.
#[test]
fn with_motion_off_everything_is_there_at_once() {
    still_on_this_thread(true);
    let now = std::time::Instant::now();
    let m = Motion::from(0.0).to(1.0).like(look::ARRIVE).delay(Duration::from_secs(1)).start(now);
    assert_eq!(m.value(now), 1.0);
    assert!(!m.animating(now));
    let mut s = Stagger::default();
    s.start(now);
    assert_eq!(s.value(5, now), 1.0);
    let mut f = Fade::new(
        Duration::from_millis(100),
        Duration::from_millis(100),
        Duration::from_millis(100),
    );
    f.touch(now);
    assert_eq!(f.value(now, false), 1.0);
    let a = Attention::new(AttentionLook::default(), now);
    assert_eq!(a.value(now), 1.0);
    assert!(!a.animating(now));
    let mut spring = Spring::new(0.0);
    spring.to(10.0, now);
    assert_eq!(spring.value(now), 10.0);
    assert!(!spring.animating());
    still_on_this_thread(false);
    assert!(Motion::from(0.0).to(1.0).start(now).animating(now), "on again");
}
