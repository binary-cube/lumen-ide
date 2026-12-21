use super::*;

/// Between two hours, the span starts and ends when the local clock says them, whatever
/// the day (a year of days, so a change of the clock is among them where the zone has one).
#[test]
fn the_hours_are_the_clocks_every_day() {
    let (from, to) = (DayTime::new(22, 0).unwrap(), DayTime::new(7, 30).unwrap());
    let length = Length::Between { from, to };
    let first = now().unix;
    for day in 0..366 {
        let Some(moment) = at(first + day * 24 * 60 * 60) else { continue };
        let made = span(length, moment);
        assert_eq!(made.ends.and_then(hour_of), Some(to), "day {day}");
        if let Some(starts) = made.starts {
            assert_eq!(hour_of(starts), Some(from), "day {day}");
        }
    }
}

/// An hour nowhere near: the moment counted stays.
#[test]
fn an_hour_not_found_leaves_the_moment() {
    let moment = now().unix;
    let far = hour_of(moment + 6 * 60 * 60).unwrap();
    assert_eq!(on_clock(moment, far), moment);
}
