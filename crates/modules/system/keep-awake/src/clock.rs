//! The wall clock, as the keep-awake span reads it: the moment now (UNIX seconds, and the
//! local time of day, for hours like `22:00`), a span's hours set on the local clock (on a
//! day the clock changes too), and a moment told as the local hour it is.

use chrono::{Local, TimeZone, Timelike};

use power::{DayTime, Length, Now, Span};

/// How far from the moment counted the clock's hour may be found (seconds): a change of the
/// clock moves it by an hour at most, a day away is another day's.
const MOST_MOVED: i64 = 2 * 60 * 60;

/// The span `length` makes when turned on `now`, its hours as the local clock reads them:
/// across a change of the clock (summer time), `07:00` stays `07:00`.
pub fn span(length: Length, now: Now) -> Span {
    let span = length.span(now);
    let Length::Between { from, to } = length else { return span };
    Span {
        starts: span.starts.map(|at| on_clock(at, from)),
        ends: span.ends.map(|at| on_clock(at, to)),
    }
}

/// The moment nearest `at` when the local clock says `hour`; `at` itself if there's none
/// within [`MOST_MOVED`] (an hour the clock's change skips).
fn on_clock(at: i64, hour: DayTime) -> i64 {
    let Some(local) = Local.timestamp_opt(at, 0).single() else { return at };
    let date = local.date_naive();
    [date.pred_opt(), Some(date), date.succ_opt()]
        .into_iter()
        .flatten()
        .filter_map(|day| day.and_hms_opt(u32::from(hour.hour()), u32::from(hour.minute()), 0))
        .filter_map(|moment| Local.from_local_datetime(&moment).earliest())
        .map(|moment| moment.timestamp())
        .filter(|moment| moment.abs_diff(at) <= MOST_MOVED.unsigned_abs())
        .min_by_key(|moment| moment.abs_diff(at))
        .unwrap_or(at)
}

/// The moment now, by the system's clock and time zone.
pub fn now() -> Now {
    let local = Local::now();
    Now { unix: local.timestamp(), of_day: i64::from(local.num_seconds_from_midnight()) }
}

/// UNIX second `at` as a moment of the local clock (`None` if the system can't say).
pub fn at(at: i64) -> Option<Now> {
    let local = Local.timestamp_opt(at, 0).single()?;
    Some(Now { unix: at, of_day: i64::from(local.num_seconds_from_midnight()) })
}

/// The UNIX second now, without the time zone (cheap: what a look at each frame asks).
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// UNIX second `at` as the local hour it is (`06:00`); `None` if the system can't say.
pub fn hour_of(at: i64) -> Option<DayTime> {
    let local = Local.timestamp_opt(at, 0).single()?;
    DayTime::new(u16::try_from(local.hour()).ok()?, u16::try_from(local.minute()).ok()?)
}

#[cfg(test)]
#[path = "../tests/unit/clock.rs"]
mod tests;
