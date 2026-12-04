//! A date range picker any view can open in a popover (the Git log's Date filter; later the
//! grids' date filters): presets on the left (Today, Yesterday, Last 7 / 30 days, This /
//! Last month, This year, and Any time when the caller wants it), on the right the From → To
//! fields (typed in the locale's format, red until they're a day) over two months side by
//! side (one when narrow) — today ringed, the range filled with the accent (its ends solid,
//! between them tinted), the end under the mouse previewed, the days the caller disallows
//! dimmed (the future, for commits) — and a footer saying what to pick, with Cancel and
//! Apply. Keys: ← → ↑ ↓ move the day, Page Up / Down the month, Space / ↵ pick, ↵ applies a
//! whole range, Esc cancels.
//!
//! Dates are calendar days ([`Date`]): the caller says which is today (its local day) and
//! turns the range into moments itself. The month and weekday names, the first day of the
//! week and the date format come from the locales (`time.*`).

mod input;
mod paint;
use kernel::{Point, Rect, Rgba};
use render_api::Quad;
use text_layout::Font;
use ui_kit::{TextInput, draw_text};

use crate::ViewerKey;
use crate::ds::{self, radius};
use crate::tools::panel::KeyReach;

/// A calendar day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    /// `None` when it isn't a day of the calendar (the 30th of February).
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month))
            .then_some(Self { year, month, day })
    }

    /// Days since 1970-01-01 (negative before).
    pub fn days(self) -> i64 {
        let (y, m) = (i64::from(self.year), i64::from(self.month));
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// The day `days` after 1970-01-01.
    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self { year, month, day }
    }

    /// `n` days later (earlier when negative).
    pub fn add_days(self, n: i64) -> Self {
        Self::from_days(self.days() + n)
    }

    /// The weekday: 0 Monday … 6 Sunday.
    pub fn weekday(self) -> u32 {
        // 1970-01-01 was a Thursday (3).
        (self.days() + 3).rem_euclid(7) as u32
    }

    /// The first day of its month.
    pub fn first_of_month(self) -> Self {
        Self { day: 1, ..self }
    }

    /// The same day `n` months later (earlier when negative), cut to the month's end.
    pub fn add_months(self, n: i32) -> Self {
        let index = self.year * 12 + self.month as i32 - 1 + n;
        let (year, month) = (index.div_euclid(12), index.rem_euclid(12) as u32 + 1);
        Self { year, month, day: self.day.min(days_in_month(year, month)) }
    }
}

pub fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// The days a month's grid shows: six weeks from the week holding its first day (`week
/// start`: 0 Monday, 6 Sunday), the days of the months around it included.
pub fn month_grid(year: i32, month: u32, week_start: u32) -> [Date; 42] {
    let first = Date { year, month, day: 1 };
    let back = (first.weekday() + 7 - week_start) % 7;
    let start = first.add_days(-i64::from(back));
    std::array::from_fn(|i| start.add_days(i as i64))
}

/// What the locale says of dates: its names, its first weekday, its format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateLocale {
    pub months: Vec<String>,
    pub months_short: Vec<String>,
    /// Monday first.
    pub weekdays: Vec<String>,
    /// 0 Monday … 6 Sunday.
    pub week_start: u32,
    /// `dd.mm.yyyy`, `yyyy-mm-dd`, `mm/dd/yyyy`…
    pub format: String,
}

impl DateLocale {
    /// The current language's (`time.months`, `time.weekdays_short`, `time.week_start`,
    /// `time.date_format`).
    pub fn current() -> Self {
        let list = |key: &str| i18n::t(key).split(',').map(|s| s.trim().to_owned()).collect();
        Self {
            months: list("time.months"),
            months_short: list("time.months_short"),
            weekdays: list("time.weekdays_short"),
            week_start: i18n::t("time.week_start").trim().parse().unwrap_or(0),
            format: i18n::t("time.date_format"),
        }
    }

    /// `date` in the locale's format.
    pub fn format(&self, date: Date) -> String {
        self.format
            .replace("yyyy", &format!("{:04}", date.year))
            .replace("mm", &format!("{:02}", date.month))
            .replace("dd", &format!("{:02}", date.day))
    }

    /// A date typed in the locale's format (its separators any of `. / -` and spaces, its
    /// day and month with one digit or two).
    pub fn parse(&self, typed: &str) -> Option<Date> {
        let order: Vec<char> = self
            .format
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter_map(|part| part.chars().next())
            .collect();
        let numbers: Vec<&str> =
            typed.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).collect();
        if numbers.len() != 3 || order.len() != 3 {
            return None;
        }
        let (mut year, mut month, mut day) = (None, None, None);
        for (kind, number) in order.iter().zip(&numbers) {
            match kind {
                'y' if number.len() == 4 => year = number.parse().ok(),
                'm' if number.len() <= 2 => month = number.parse().ok(),
                'd' if number.len() <= 2 => day = number.parse().ok(),
                _ => return None,
            }
        }
        Date::new(year?, month?, day?)
    }

    /// A range told shortly: `16 – 31 Oct`, `28 Sep – 3 Oct`, `30 Dec 2025 – 2 Jan 2026`
    /// (the year when it isn't `today`'s).
    pub fn range(&self, (from, to): (Date, Date), today: Date) -> String {
        let month =
            |d: Date| self.months_short.get(d.month as usize - 1).cloned().unwrap_or_default();
        let year =
            |d: Date| if d.year == today.year { String::new() } else { format!(" {}", d.year) };
        if from == to {
            return format!("{} {}{}", from.day, month(from), year(from));
        }
        if (from.year, from.month) == (to.year, to.month) {
            return format!("{} – {} {}{}", from.day, to.day, month(to), year(to));
        }
        if from.year == to.year {
            return format!("{} {} – {} {}{}", from.day, month(from), to.day, month(to), year(to));
        }
        format!("{} {} {} – {} {} {}", from.day, month(from), from.year, to.day, month(to), to.year)
    }
}

/// A preset: its name and its days (`None`: any time).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub label: String,
    pub range: Option<(Date, Date)>,
}

/// The standard presets for `today`: Any time first when `any_time`, then Today,
/// Yesterday, the last 7 and 30 days, this month, last month, this year.
pub fn standard_presets(today: Date, any_time: bool) -> Vec<Preset> {
    let p = |key: &str, range| Preset { label: i18n::t(key), range };
    let month = today.first_of_month();
    let last_month = month.add_months(-1);
    let mut out = Vec::new();
    if any_time {
        out.push(p("time.picker_any", None));
    }
    out.extend([
        p("time.picker_today", Some((today, today))),
        p("time.picker_yesterday", Some((today.add_days(-1), today.add_days(-1)))),
        p("time.picker_last_7", Some((today.add_days(-6), today))),
        p("time.picker_last_30", Some((today.add_days(-29), today))),
        p("time.picker_this_month", Some((month, today))),
        p("time.picker_last_month", Some((last_month, month.add_days(-1)))),
        p("time.picker_this_year", Some((Date { year: today.year, month: 1, day: 1 }, today))),
    ]);
    out
}

/// What the picker was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerEvent {
    /// Preset `i` chosen (applied at once).
    Preset(usize),
    /// A range chosen and applied.
    Apply(Date, Date),
    Cancel,
}

/// Its parts that take a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Preset(usize),
    Day(Date),
    Prev,
    Next,
    From,
    To,
    Cancel,
    Apply,
    Inside,
}

/// Which field has the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerField {
    From,
    To,
}

/// Sizes, logical pixels.
const PRESETS_W: f32 = 168.0;
const CELL: f32 = 32.0;
const PAD: f32 = 14.0;
const FIELDS_H: f32 = 32.0;
const HEADER_H: f32 = 30.0;
const WEEKDAYS_H: f32 = 22.0;
const FOOTER_H: f32 = 52.0;
const MONTH_GAP: f32 = 20.0;

pub struct DateRangePicker {
    pub locale: DateLocale,
    pub today: Date,
    /// The last day that may be picked (commits: today); `None`: any.
    pub max: Option<Date>,
    pub presets: Vec<Preset>,
    /// The preset in force (checked).
    pub preset: Option<usize>,
    /// The range picked (its first day, and its last once picked).
    pub start: Option<Date>,
    pub end: Option<Date>,
    /// The first month shown.
    pub month: Date,
    /// The day the keys are on.
    pub cursor: Date,
    pub from: TextInput,
    pub to: TextInput,
    pub field: Option<PickerField>,
    hover: Option<Part>,
    hits: Vec<(Rect, Part)>,
    rect: Rect,
    /// Two months shown (else one: narrow).
    pub two: bool,
    /// The texts it draws, kept for what they say (written again only when that changes).
    texts: PickerTexts,
}

/// What the picker writes as it's drawn, kept: the fields' hint (the format in upper case,
/// under the format's hash), a month's title, and the footer's words (under the messages'
/// generation and the range).
#[derive(Debug, Default)]
struct PickerTexts {
    hint: Option<(u64, String)>,
    title: String,
    footer: Option<(FooterKey, [String; 3])>,
}

/// What the footer says depends on: the messages, the range, today.
type FooterKey = (u64, Option<Date>, Option<Date>, Date);

impl std::fmt::Debug for DateRangePicker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DateRangePicker")
            .field("start", &self.start)
            .field("end", &self.end)
            .finish_non_exhaustive()
    }
}

impl DateRangePicker {
    /// For `today` (the caller's local day), with `presets`; `range`: what's chosen now.
    pub fn new(today: Date, presets: Vec<Preset>, range: Option<(Date, Date)>) -> Self {
        let locale = DateLocale::current();
        let mut picker = Self {
            today,
            max: None,
            preset: None,
            start: None,
            end: None,
            month: today.first_of_month().add_months(-1),
            cursor: today,
            from: TextInput::default(),
            to: TextInput::default(),
            field: None,
            hover: None,
            hits: Vec::new(),
            rect: Rect::default(),
            two: true,
            texts: PickerTexts::default(),
            presets,
            locale,
        };
        if let Some((from, to)) = range {
            picker.set_range(from, to);
            picker.month = to.first_of_month().add_months(-1);
            picker.cursor = to;
        }
        picker
    }

    /// The range shown and typed (in order).
    fn set_range(&mut self, a: Date, b: Date) {
        let (from, to) = if a <= b { (a, b) } else { (b, a) };
        self.start = Some(from);
        self.end = Some(to);
        self.from.set_text(&self.locale.format(from));
        self.to.set_text(&self.locale.format(to));
        self.preset = self.presets.iter().position(|p| p.range == Some((from, to)));
    }

    /// The range picked whole.
    pub fn range(&self) -> Option<(Date, Date)> {
        Some((self.start?, self.end?))
    }

    fn allowed(&self, day: Date) -> bool {
        self.max.is_none_or(|m| day <= m)
    }

    /// Day `day` picked: the first one, then the last (one before the first: they swap).
    pub fn pick(&mut self, day: Date) {
        if !self.allowed(day) {
            return;
        }
        self.cursor = day;
        match (self.start, self.end) {
            (Some(start), None) => self.set_range(start, day),
            _ => {
                self.start = Some(day);
                self.end = None;
                self.from.set_text(&self.locale.format(day));
                self.to.set_text("");
                self.preset = None;
            }
        }
    }

    /// The months shown (one or two) keep `day` in view.
    fn show(&mut self, day: Date) {
        let shown = if self.two { 2 } else { 1 };
        let first = self.month;
        let last = first.add_months(shown - 1);
        if day < first {
            self.month = day.first_of_month();
        } else if day.first_of_month() > last {
            self.month = day.first_of_month().add_months(1 - shown);
        }
    }

    /// The fields' text read (typed): valid days become the range's ends.
    fn read_fields(&mut self) {
        let from = self.locale.parse(self.from.text());
        let to = self.locale.parse(self.to.text());
        match (from, to) {
            (Some(a), Some(b)) => {
                let (from_text, to_text) = (self.from.text().to_owned(), self.to.text().to_owned());
                self.set_range(a, b);
                // What's typed stays as typed.
                self.from.set_text(&from_text);
                self.to.set_text(&to_text);
                self.show(b);
            }
            (Some(a), None) => {
                self.start = Some(a);
                self.end = None;
                self.show(a);
            }
            _ => {}
        }
    }

    fn bad(&self, field: PickerField) -> bool {
        let input = if field == PickerField::From { &self.from } else { &self.to };
        let typed = input.text().trim();
        !typed.is_empty() && self.locale.parse(typed).is_none_or(|d| !self.allowed(d))
    }

    /// Apply can be pressed: a whole range, its fields days.
    pub fn can_apply(&self) -> bool {
        self.range().is_some() && !self.bad(PickerField::From) && !self.bad(PickerField::To)
    }
}

/// What a press or a key on an open date picker said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeAnswer {
    /// Pressed outside it (its owner closes it).
    Outside,
    /// A preset, a range applied, or cancelled.
    Chose(PickerEvent),
}

/// An open date picker as a form's control: hit anywhere (a press outside it is told, its
/// owner closes it), its fields take the keys and the text; what it said is written to
/// `answer`.
pub struct RangePart<'a> {
    pub picker: &'a mut DateRangePicker,
    pub answer: &'a mut Option<RangeAnswer>,
}

impl std::fmt::Debug for RangePart<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RangePart").finish_non_exhaustive()
    }
}

impl crate::control::Control for RangePart<'_> {
    fn hit(&self, _p: Point) -> bool {
        true
    }

    fn press(&mut self, p: Point, _clicks: u32) -> crate::control::Press {
        *self.answer = match self.picker.press(p) {
            None => Some(RangeAnswer::Outside),
            Some(event) => event.map(RangeAnswer::Chose),
        };
        crate::control::Press::Took
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        self.picker.hover(p.unwrap_or(crate::control::NOWHERE))
    }

    /// A hand over what takes a press in it, the arrow elsewhere (never what's under it).
    fn cursor(&self, p: Point) -> Option<crate::ViewerCursor> {
        let over = self.picker.hits.iter().any(|(r, _)| r.contains(p));
        Some(if over { crate::ViewerCursor::Pointer } else { crate::ViewerCursor::Arrow })
    }

    fn focusable(&self) -> bool {
        true
    }

    fn keeps_tab(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if let Some(event) = self.picker.key(key, reach) {
            *self.answer = Some(RangeAnswer::Chose(event));
        }
        true
    }

    fn text(&mut self, typed: &str) -> bool {
        self.picker.text_input(typed)
    }

    fn selected_text(&self) -> Option<String> {
        self.picker.selected_text()
    }

    fn command(&mut self, id: &str) -> bool {
        self.picker.command(id)
    }
}

/// A day of the month as written (`1`…`31`), from a table: no text made for each cell of a
/// month drawn every frame.
fn day_label(day: u32) -> &'static str {
    const DAYS: [&str; 32] = [
        "", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
        "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
    ];
    DAYS.get(day as usize).copied().unwrap_or("")
}

#[cfg(test)]
#[path = "../tests/unit/date_range.rs"]
mod tests;
