use super::*;

const HOUR: i64 = 3600;

fn at(hour: u16, minute: u16) -> DayTime {
    DayTime::new(hour, minute).unwrap()
}

/// A moment at `of_day` seconds past midnight, on a day starting at UNIX second 1 000 000.
fn now(of_day: i64) -> Now {
    Now { unix: 1_000_000 + of_day, of_day }
}

/// Hours are read as written (`22:00`, `7:30`), anything else refused; shown with two digits.
#[test]
fn hours_of_the_day_are_read_and_shown() {
    assert_eq!(DayTime::parse("22:00"), Some(at(22, 0)));
    assert_eq!(DayTime::parse(" 7:30 "), Some(at(7, 30)));
    for wrong in ["24:00", "12:60", "12", "12:5", "ab:cd", "", ":30", "-1:00", "123:00"] {
        assert_eq!(DayTime::parse(wrong), None, "{wrong}");
    }
    assert_eq!(at(7, 5).to_string(), "07:05");
}

/// Non-stop never ends; minutes end that long after it's turned on.
#[test]
fn non_stop_never_ends_and_minutes_end_after_them() {
    let span = Length::NonStop.span(now(0));
    assert!(!span.is_timed());
    assert_eq!(span.phase(i64::MAX), Phase::Running);
    let span = Length::Minutes(30).span(now(0));
    assert_eq!(span, Span { starts: None, ends: Some(1_000_000 + 1800) });
    assert_eq!(span.phase(1_000_000 + 1799), Phase::Running);
    assert_eq!(span.phase(1_000_000 + 1800), Phase::Over);
}

/// Between two hours: from now if within them, else from the next time the first comes;
/// past midnight when the second comes first.
#[test]
fn between_hours_starts_at_their_next_time() {
    let night = Length::Between { from: at(22, 0), to: at(6, 0) };
    // 23:00: within, until 06:00 tomorrow.
    let span = night.span(now(23 * HOUR));
    assert_eq!(span, Span { starts: None, ends: Some(1_000_000 + 30 * HOUR) });
    // 03:00: within, until 06:00 the same day.
    assert_eq!(night.span(now(3 * HOUR)).ends, Some(1_000_000 + 6 * HOUR));
    // 12:00: waits until 22:00, then 8 hours.
    let span = night.span(now(12 * HOUR));
    assert_eq!(span.starts, Some(1_000_000 + 22 * HOUR));
    assert_eq!(span.ends, Some(1_000_000 + 30 * HOUR));
    assert_eq!(span.phase(1_000_000 + 13 * HOUR), Phase::Waiting);
    assert_eq!(span.phase(1_000_000 + 22 * HOUR), Phase::Running);
    assert_eq!(span.phase(1_000_000 + 30 * HOUR), Phase::Over);
    // Working hours, asked in the evening: tomorrow's.
    let day = Length::Between { from: at(9, 0), to: at(18, 0) };
    let span = day.span(now(19 * HOUR));
    assert_eq!(span.starts, Some(1_000_000 + 33 * HOUR));
    assert_eq!(span.ends, Some(1_000_000 + 42 * HOUR));
    // The same two hours: a whole day from now.
    let whole = Length::Between { from: at(8, 0), to: at(8, 0) }.span(now(8 * HOUR));
    assert_eq!(whole.ends, Some(1_000_000 + 32 * HOUR));
}
