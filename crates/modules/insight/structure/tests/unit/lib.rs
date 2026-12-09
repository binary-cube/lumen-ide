use super::*;

#[test]
fn header_runs_cover_the_text() {
    let red = Rgba::rgb(0xff0000);
    let r = runs("function stop()", &[(0..8, red), (9..13, red)]);
    let joined: String = r.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(joined, "function stop()");
    assert_eq!(r[0], ("function".to_owned(), Some(red)));
    assert_eq!(r[1].1, None);
}

#[test]
fn header_wraps_after_a_space_keeping_colors() {
    let red = Rgba::rgb(0xff0000);
    let runs = vec![("function".to_owned(), Some(red)), (" stop(int $speed)".to_owned(), None)];
    let lines = wrap(&runs, 16);
    let text: Vec<String> =
        lines.iter().map(|line| line.iter().map(|(s, _)| s.as_str()).collect()).collect();
    assert_eq!(text, ["function ", "stop(int $speed)"]);
    assert_eq!(lines[0][0], ("function".to_owned(), Some(red)));
}

/// A panel of `rows` outline rows painted `w` × `h` at scale 1.
/// Draws it with `rows` rows; what its parts wished while drawn (the frames they ask for
/// themselves).
pub(crate) fn painted(
    panel: &mut StructurePanel,
    rows: usize,
    w: f32,
    h: f32,
) -> render_api::FrameWish {
    panel.nodes = (0..rows)
        .map(|i| Node {
            label: format!("item{i}"),
            glyph: "m",
            depth: 0,
            offset: i,
            symbol: i,
            active: false,
            private: false,
            note: None,
        })
        .collect();
    panel.outline_generation += 1;
    let (palette, icons) = (ui_components::Palette::dark(), icons::Icons::builtin());
    let (mut text, mut scene) = (TextSystem::new(), Scene::default());
    panel.paint(ViewerPaint {
        bounds: Rect::new((0.0, 0.0), (w, h)),
        scale: 1.0,
        text: &mut text,
        scene: &mut scene,
        palette: &palette,
        icons: &icons,
        focused: true,
        waker: None,
    });
    scene.frame_wish()
}

/// How far in from the panel's right edge its scrollbar's lane is pressed.
const LANE_INSET: f32 = 4.0;

/// How long the shared scrollbar stays after it's let go, fading included (its hold, 600 ms,
/// and its fade, 200 ms): past that it's gone and asks for nothing.
const SHOWN_AFTER: std::time::Duration = std::time::Duration::from_millis(800);

/// Its scrollbar, shown once scrolled: its thumb pressed, dragged and let go scrolls the
/// outline; painted again, its fade wants a frame.
#[test]
fn the_outline_scrolls_by_its_thumb() {
    let mut panel = StructurePanel::default();
    let (w, h) = (300.0, 400.0);
    painted(&mut panel, 300, w, h);
    // Hidden at rest: a scroll shows it.
    assert!(panel.scroll(1.0));
    painted(&mut panel, 300, w, h);
    let thumb = Point::new(w - LANE_INSET, 20.0);
    panel.hover(thumb);
    assert_eq!(panel.click(thumb), None, "the thumb takes the press");
    assert!(panel.drag(Point::new(thumb.x, thumb.y + 60.0)));
    assert!(panel.scroll > 0.0, "the outline scrolled");
    let let_go = std::time::Instant::now();
    assert!(panel.release(), "the thumb let go");
    // The pointer leaves the bar (on it, the bar stays shown and asks for nothing).
    panel.hover(Point::new(w / 2.0, h / 2.0));
    let wish = painted(&mut panel, 300, w, h);
    // Asked in time (a loaded machine may take longer to paint, the bar gone by then).
    if let_go.elapsed() < SHOWN_AFTER / 2 {
        assert!(wish.due().is_some(), "its bar asks to fade out after a while");
    }
}

/// The panel scrolls as one page: its rows move exactly as much as its sections above them,
/// before and after those leave the view (the rows' own offset is the panel's past them).
#[test]
fn the_outline_scrolls_with_the_sections_above_it() {
    let mut panel = StructurePanel::default();
    let (w, h) = (300.0, 400.0);
    painted(&mut panel, 300, w, h);
    let row_y = |panel: &StructurePanel| {
        let drawn = panel.outline.0.list().drawn().iter();
        let mut found = drawn.into_iter().filter(|(_, n)| *n == 5).map(|(r, _)| r.min_y());
        found.next().expect("row 5 shown")
    };
    let start = row_y(&panel);
    assert!(panel.outline_at > 0.0, "the sections above the rows");
    // Within the sections: the rows' area moves.
    assert!(panel.scroll(30.0));
    painted(&mut panel, 300, w, h);
    assert_eq!(row_y(&panel), start - 30.0);
    // Past them: the rows scroll inside their area, as far.
    assert!(panel.scroll(200.0));
    painted(&mut panel, 300, w, h);
    assert_eq!(row_y(&panel), start - 230.0);
    assert!(panel.outline.0.list().offset() > 0.0, "the rows' own offset");
    // To the end: the last row at the bottom, never past it.
    panel.scroll(1.0e6);
    painted(&mut panel, 300, w, h);
    let last = panel.outline.0.list().drawn().iter().find(|(_, n)| *n == 299).map(|(r, _)| *r);
    let last = last.expect("the last row shown");
    assert!((last.max_y() - h).abs() <= 1.5, "at the bottom: {last:?}");
}
