use std::time::Duration;

use super::*;

fn names(wish: &FrameWish) -> Vec<&'static str> {
    wish.wished().map(|(by, _)| by).collect()
}

#[test]
fn many_wishes_in_a_frame_are_one_each_part_its_own() {
    let now = kernel::time::now();
    let later = now + Duration::from_millis(200);
    let mut wish = FrameWish::default();
    assert_eq!(wish.due(), None, "nothing wished");
    wish.want(later, "scrollbar");
    for _ in 0..10 {
        wish.want(now, "picker");
    }
    wish.want(now + Duration::from_millis(50), "tooltip");
    assert_eq!(wish.due(), Some(now), "the soonest of all");
    assert_eq!(names(&wish), ["scrollbar", "picker", "tooltip"], "each name once");
    let scrollbar = wish.wished().find(|(by, _)| *by == "scrollbar");
    assert_eq!(scrollbar, Some(("scrollbar", later)), "a part keeps its own, not the soonest");
}

#[test]
fn past_its_names_a_wish_keeps_its_frame() {
    const NAMES: [&str; WISHERS + 2] =
        ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r"];
    let now = kernel::time::now();
    let mut wish = FrameWish::default();
    for (i, by) in NAMES.iter().enumerate() {
        wish.want(now + Duration::from_millis(100 - i as u64), by);
    }
    assert_eq!(names(&wish).len(), WISHERS, "the names past the limit merged");
    let last = (NAMES.len() - 1) as u64;
    assert_eq!(wish.due(), Some(now + Duration::from_millis(100 - last)), "the frame kept");
}

#[test]
fn two_wishes_join_and_a_cleared_one_is_empty() {
    let now = kernel::time::now();
    let (mut main, mut floating) = (FrameWish::default(), FrameWish::default());
    main.want(now + Duration::from_millis(30), "list");
    floating.want(now, "picker");
    main.join(&floating);
    assert_eq!(main.due(), Some(now));
    assert_eq!(names(&main), ["list", "picker"]);
    main.join(&FrameWish::default());
    assert_eq!(main.due(), Some(now), "an empty one changes nothing");
    main.clear();
    assert_eq!((main.due(), names(&main).len()), (None, 0));
}

/// A loader's wish says its pace, not a time: it joins with a frame's of the same name, and
/// another scene's loaders are kept when joined.
#[test]
fn a_loader_s_wish_is_its_pace_and_joins() {
    let now = kernel::time::now();
    let mut wish = FrameWish::default();
    assert!(!wish.loading());
    wish.load("progress");
    wish.want(now, "progress");
    assert!(wish.loading());
    assert_eq!(names(&wish), ["progress"], "one name, a frame and a pace");
    let mut other = FrameWish::default();
    other.load("spinner");
    wish.join(&other);
    assert_eq!(wish.loaders().collect::<Vec<_>>(), ["progress", "spinner"]);
    wish.clear();
    assert!(!wish.loading(), "cleared");
}

/// A redraw only is told as one, joined as one, and becomes a wait once the same part wants
/// its frame too.
#[test]
fn a_redraw_only_keeps_its_kind() {
    let now = kernel::time::now();
    let mut wish = FrameWish::default();
    wish.redraw(now, "blink");
    wish.want(now, "fade");
    let kinds = |w: &FrameWish| w.told().map(|t| (t.by, t.redraw)).collect::<Vec<_>>();
    assert_eq!(kinds(&wish), [("blink", true), ("fade", false)]);
    let mut joined = FrameWish::default();
    joined.join(&wish);
    assert_eq!(kinds(&joined), [("blink", true), ("fade", false)], "joined of its kind");
    joined.want(now, "blink");
    assert_eq!(kinds(&joined)[0], ("blink", false), "wanted too: it waits");
}
