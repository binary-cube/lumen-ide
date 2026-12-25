//! The projects sharing a window: laid out four at most, scrolled past that; a click, a
//! drag along them or away from them each say what was asked.

use super::*;

fn rail(count: u64) -> ProjectRail {
    let projects = (0..count)
        .map(|i| ProjectWindow {
            window: 10 + i,
            name: format!("project {i}"),
            current: i == 0,
            ..Default::default()
        })
        .collect();
    let mut rail = ProjectRail::default();
    rail.set(projects, "Open a project".into());
    rail.lay(strip(), 1.0);
    rail
}

fn strip() -> Rect {
    Rect::new((0.0, 40.0), (44.0, 800.0))
}

fn middle(rail: &ProjectRail, i: usize) -> Point {
    rail.squares[i].0.center()
}

#[test]
fn it_takes_room_only_while_it_has_projects() {
    let mut empty = ProjectRail::default();
    assert_eq!(empty.lay(strip(), 1.0), 0.0);
    assert!(!empty.is_shown() && !empty.press(Point::new(20.0, 60.0)));
    let (two, four, nine) = (rail(2), rail(4), rail(9));
    assert!(two.bounds().size.height < four.bounds().size.height);
    assert_eq!(four.bounds(), nine.bounds(), "past four they scroll");
    assert!(!four.scroll.overflows() && nine.scroll.overflows());
}

#[test]
fn a_short_window_shows_fewer() {
    let mut rail = rail(4);
    let height = rail.lay(Rect::new((0.0, 40.0), (44.0, 160.0)), 1.0);
    assert!(height <= 160.0, "{height}");
    assert!(rail.scroll.overflows());
}

#[test]
fn a_click_chooses_and_the_plus_adds() {
    let mut rail = rail(3);
    assert!(rail.press(middle(&rail, 1)));
    assert_eq!(rail.release(), Some(RailEvent::Chosen(11)));
    assert_eq!(rail.release(), None, "once");
    assert!(rail.add_at(rail.add.center()));
    assert!(rail.press(rail.add.center()) && !rail.held());
}

#[test]
fn a_drag_places_it_or_takes_it_out() {
    let mut rail = rail(3);
    let (first, last) = (middle(&rail, 0), middle(&rail, 2));
    rail.press(first);
    assert_eq!(rail.drag(Point::new(first.x + 1.0, first.y)), Some(false), "a click's tremble");
    assert_eq!(rail.drag(last), Some(true));
    assert_eq!(rail.release(), Some(RailEvent::Placed { window: 10, place: 2 }));
    // Back over its own place, or just beside the rail: nothing.
    for at in [first, Point::new(strip().max_x() + 10.0, first.y)] {
        rail.press(first);
        rail.drag(last);
        rail.drag(at);
        assert_eq!(rail.release(), None);
    }
    let far = Point::new(500.0, 300.0);
    rail.press(first);
    rail.drag(far);
    assert_eq!(rail.release(), Some(RailEvent::Out { window: 10, at: far }));
    rail.press(first);
    assert!(rail.cancel() && rail.release().is_none());
}

#[test]
fn the_wheel_scrolls_it_and_the_shown_one_is_kept_in_view() {
    let mut rail = rail(9);
    let over = Point::new(20.0, rail.view.min_y() + 5.0);
    assert_eq!(rail.wheel(Point::new(300.0, 300.0), 40.0), None);
    assert_eq!(rail.wheel(over, 40.0), Some(true));
    assert!(rail.scroll.offset() > 0.0);
    // The last one shown: scrolled to it.
    let mut projects = rail.projects.clone();
    projects.iter_mut().for_each(|p| p.current = p.window == 18);
    rail.set(projects, String::new());
    rail.lay(strip(), 1.0);
    let square = rail.squares[8].0;
    assert!(rail.view.min_y() <= square.min_y() && square.max_y() <= rail.view.max_y());
    // A square scrolled away isn't there to click.
    assert!(rail.project_at(rail.squares[0].0.center()).is_none());
}

#[test]
fn its_tooltip_names_the_project() {
    let rail = rail(2);
    assert!(rail.tip_at(middle(&rail, 1)).unwrap().label.starts_with("project 1"));
    assert_eq!(rail.tip_at(rail.add.center()).unwrap().label, "Open a project");
}
