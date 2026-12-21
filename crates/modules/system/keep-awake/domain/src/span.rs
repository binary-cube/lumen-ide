//! For how long it's kept awake once turned on ([`Length`]): non-stop, a few minutes or hours
//! from now, or between two hours of the day (the next time they come, or now if within
//! them) — and the moments that makes ([`Span`]), after which it turns itself off and the
//! computer sleeps as its own settings say. Moments are seconds of the wall clock (UNIX
//! time), so a computer put to sleep meanwhile (its lid closed) still ends on time. Pure:
//! the time now is given.

/// Seconds in a day.
const DAY: i64 = 24 * 60 * 60;

/// An hour of the day, to the minute (`22:00`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DayTime {
    /// Minutes since midnight (0..1440).
    minutes: u16,
}

impl DayTime {
    /// At `hour`:`minute`, if it's an hour of the day.
    pub fn new(hour: u16, minute: u16) -> Option<Self> {
        (hour < 24 && minute < 60).then_some(Self { minutes: hour * 60 + minute })
    }

    /// Read from `22:00` (or `7:30`, spaces around it let go).
    pub fn parse(text: &str) -> Option<Self> {
        let (hour, minute) = text.trim().split_once(':')?;
        let digits =
            |s: &str| !s.is_empty() && s.len() <= 2 && s.bytes().all(|b| b.is_ascii_digit());
        if !digits(hour) || !digits(minute) || minute.len() != 2 {
            return None;
        }
        Self::new(hour.parse().ok()?, minute.parse().ok()?)
    }

    /// Its hour (0..24).
    pub fn hour(self) -> u16 {
        self.minutes / 60
    }

    /// Its minute (0..60).
    pub fn minute(self) -> u16 {
        self.minutes % 60
    }

    /// Seconds since midnight.
    fn seconds(self) -> i64 {
        i64::from(self.minutes) * 60
    }
}

impl std::fmt::Display for DayTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.minutes / 60, self.minutes % 60)
    }
}

/// For how long it's kept awake once turned on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    /// Until it's turned off.
    NonStop,
    /// For these minutes from when it's turned on.
    Minutes(u32),
    /// Between two hours of the day: from `from` to `to` (past midnight if `to` comes
    /// first), the next time they come.
    Between { from: DayTime, to: DayTime },
}

/// The moment it's turned on, as the wall clock says: its UNIX second, and the seconds since
/// midnight there (the local time).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub unix: i64,
    pub of_day: i64,
}

impl Length {
    /// The moments it makes when turned on `now`. Between two hours, counted in seconds of a
    /// day: on a day the clock changes (summer time) they may be an hour off the hours as the
    /// clock reads them, which whoever knows the time zone sets right.
    pub fn span(self, now: Now) -> Span {
        match self {
            Self::NonStop => Span::default(),
            Self::Minutes(minutes) => {
                Span { starts: None, ends: Some(now.unix.saturating_add(i64::from(minutes) * 60)) }
            }
            Self::Between { from, to } => {
                let of_day = now.of_day.rem_euclid(DAY);
                // The same two hours: the whole day.
                let long = match (to.seconds() - from.seconds()).rem_euclid(DAY) {
                    0 => DAY,
                    long => long,
                };
                let since_from = (of_day - from.seconds()).rem_euclid(DAY);
                if since_from < long {
                    // Within them now: from now until `to`.
                    Span { starts: None, ends: Some(now.unix.saturating_add(long - since_from)) }
                } else {
                    let starts = now.unix.saturating_add(DAY - since_from);
                    Span { starts: Some(starts), ends: Some(starts.saturating_add(long)) }
                }
            }
        }
    }
}

/// When it holds: from `starts` (now if `None`) until `ends` (for ever if `None`), UNIX
/// seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub starts: Option<i64>,
    pub ends: Option<i64>,
}

/// Where a [`Span`] is at a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Not yet: it waits for its start (nothing held).
    Waiting,
    /// Under way.
    Running,
    /// Its time is up: it turns itself off.
    Over,
}

impl Span {
    /// It ends by itself (or starts later): something must watch the clock.
    pub fn is_timed(self) -> bool {
        self.starts.is_some() || self.ends.is_some()
    }

    /// Where it is at UNIX second `now`.
    pub fn phase(self, now: i64) -> Phase {
        if self.ends.is_some_and(|ends| now >= ends) {
            Phase::Over
        } else if self.starts.is_some_and(|starts| now < starts) {
            Phase::Waiting
        } else {
            Phase::Running
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/span.rs"]
mod tests;
