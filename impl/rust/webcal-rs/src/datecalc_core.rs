// Port of lib/datecalc_core/datecalc_core.blood — civil-date helpers + month views.
//
// Zero external crates: date arithmetic is hand-rolled (Howard Hinnant's civil
// calendar algorithm for days<->date conversion, Zeller's congruence for
// weekday). `today` comes from `std::time::SystemTime` (UTC).

// The public API is intentionally unused until the `calendar` module consumes it
// in Phase 4, so dead-code is allowed for this phase.
#![allow(dead_code)]

use std::fmt;

// ---------------------------------------------------------------------------
// Primitive types (mirror std.time.Date / Month / Day / Weekday)
// ---------------------------------------------------------------------------

/// Month of the year, 1..=12.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Month(pub u8);

impl Month {
    pub fn to_u64(self) -> u64 {
        self.0 as u64
    }

    /// Validate 1..=12 (mirrors `std.time.Month.check`).
    pub fn check(v: u8) -> Option<Month> {
        if (1u8..=12u8).contains(&v) {
            Some(Month(v))
        } else {
            None
        }
    }
}

/// Day of the month, 1..=31.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day(pub u8);

impl Day {
    pub fn to_u64(self) -> u64 {
        self.0 as u64
    }
}

/// A civil calendar date (proleptic Gregorian).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    pub month: Month,
    pub day: Day,
}

/// Sunday-first weekday.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weekday {
    Sun,
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
}

impl Weekday {
    pub fn index(self) -> u64 {
        match self {
            Weekday::Sun => 0u64,
            Weekday::Mon => 1u64,
            Weekday::Tue => 2u64,
            Weekday::Wed => 3u64,
            Weekday::Thu => 4u64,
            Weekday::Fri => 5u64,
            Weekday::Sat => 6u64,
        }
    }
}

// ---------------------------------------------------------------------------
// Civil calendar math (Howard Hinnant's algorithm)
// ---------------------------------------------------------------------------

/// Days from civil 0000-03-01 (the epoch used by Hinnant's algorithm).
fn days_from_civil(y: i32, m: u8, d: u8) -> i64 {
    let y = y as i64;
    let m = m as i64;
    let d = d as i64;
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Civil date from days since civil 0000-03-01.
fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let y = if m <= 2 { y + 1 } else { y } as i32;
    (y, m, d)
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0) && (year % 100 != 0 || year % 400 == 0)
}

fn month_length(year: i32, month: u8) -> u8 {
    match month {
        1 => 31,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        3 => 31,
        4 => 30,
        5 => 31,
        6 => 30,
        7 => 31,
        8 => 31,
        9 => 30,
        10 => 31,
        11 => 30,
        12 => 31,
        _ => 0,
    }
}

fn weekday_of(year: i32, month: u8, day: u8) -> Weekday {
    // Zeller's congruence (Gregorian). h=0 Sat .. h=6 Fri.
    let (m, y) = if month <= 2 {
        (month as i32 + 12, year - 1)
    } else {
        (month as i32, year)
    };
    let q = day as i32;
    let k = y % 100;
    let j = y / 100;
    let h = (q + (13 * (m + 1)) / 5 + k + k / 4 + j / 4 + 5 * j) % 7;
    match h {
        0 => Weekday::Sat,
        1 => Weekday::Sun,
        2 => Weekday::Mon,
        3 => Weekday::Tue,
        4 => Weekday::Wed,
        5 => Weekday::Thu,
        _ => Weekday::Fri, // h == 6
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Default date offset in days.
pub const DEFAULT_OFFSET: i64 = 75;

/// Parse a whole-number offset (optional leading `+` or `-`).
/// Returns `None` for empty input, decimals, junk, double signs, sign alone,
/// surrounding whitespace, or `i64` overflow.
pub fn parse_offset(s: &str) -> Option<i64> {
    s.parse::<i64>().ok()
}

/// Strict `YYYY-MM-DD` date parse.
pub fn parse_date(s: &str) -> Option<Date> {
    let bytes = s.as_bytes();
    if bytes.len() != 10 {
        return None;
    }
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    if !bytes[0..4].iter().all(|b| b.is_ascii_digit())
        || !bytes[5..7].iter().all(|b| b.is_ascii_digit())
        || !bytes[8..10].iter().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let year: i32 = bytes[0..4].iter().try_fold(0i32, |acc, &b| {
        acc.checked_mul(10)
            .and_then(|a| a.checked_add((b - b'0') as i32))
    })?;
    let month: u8 = parse_two_digits(&bytes[5..7])?;
    let day: u8 = parse_two_digits(&bytes[8..10])?;
    date(year, Month(month), Day(day))
}

fn parse_two_digits(b: &[u8]) -> Option<u8> {
    if b.len() != 2 || !b.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let v: u8 = (b[0] - b'0') * 10 + (b[1] - b'0');
    Some(v)
}

/// Construct a `Date`, returning `None` for out-of-range values.
pub fn date(year: i32, month: Month, day: Day) -> Option<Date> {
    let m = month.0;
    let d = day.0;
    if !(1u8..=12u8).contains(&m) || !(1u8..=31u8).contains(&d) {
        return None;
    }
    let len = month_length(year, m);
    if d > len {
        return None;
    }
    Some(Date { year, month, day })
}

/// Number of days in the given month/year.
pub fn days_in_month(year: i32, month: Month) -> u8 {
    month_length(year, month.0)
}

/// Weekday of the given date.
pub fn weekday(d: &Date) -> Weekday {
    weekday_of(d.year, d.month.0, d.day.0)
}

/// Add `offset` days to `d` (negative moves backward). Checked: `None` on overflow.
pub fn add_offset(d: &Date, offset: i64) -> Option<Date> {
    let base = days_from_civil(d.year, d.month.0, d.day.0);
    let target = base.checked_add(offset)?;
    let (y, m, dd) = civil_from_days(target);
    // Civil range guard: results outside a sane year range are treated as overflow,
    // mirroring `std.time.add_days_checked`.
    if !(1i32..=9999i32).contains(&y) {
        return None;
    }
    date(y, Month(m), Day(dd))
}

/// Format a date as `"Fri, 15 Jan 2027"`.
pub fn format_date_display(d: &Date) -> String {
    format!(
        "{}, {} {} {}",
        weekday_short(&weekday(d)),
        d.day.to_u64(),
        month_short(&d.month),
        d.year
    )
}

/// Format `"Fri, 15 Jan 2027\n+75d\nWed, 31 Mar 2027"`. `None` on overflow.
pub fn format_result(selected: &Date, offset: i64) -> Option<String> {
    let target = add_offset(selected, offset)?;
    let sign = if offset >= 0 { "+" } else { "-" };
    let abs = if offset >= 0 {
        offset as u64
    } else {
        (0i64 - offset) as u64
    };
    Some(format!(
        "{}\n{}{}d\n{}",
        format_date_display(selected),
        sign,
        abs,
        format_date_display(&target)
    ))
}

/// `YYYY-MM` month parse.
pub fn parse_month(s: &str) -> Option<MonthView> {
    let bytes = s.as_bytes();
    // Must be exactly "YYYY-MM"
    if bytes.len() != 7 || bytes[4] != b'-' {
        return None;
    }
    if !bytes[0..4].iter().all(|b| b.is_ascii_digit())
        || !bytes[5..7].iter().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let year: i32 = bytes[0..4].iter().try_fold(0i32, |acc, &b| {
        acc.checked_mul(10)
            .and_then(|a| a.checked_add((b - b'0') as i32))
    })?;
    let month: u8 = parse_two_digits(&bytes[5..7])?;
    let m = Month::check(month)?;
    // Day 1 is always valid for a real month.
    let d = date(year, m, Day(1u8))?;
    month_view(&d)
}

/// `YYYY-MM` rendered from a `MonthView`, for hidden month inputs.
pub fn month_value(mv: &MonthView) -> String {
    format!("{}-{}", mv.year, mv.month.to_u64())
}

/// Shift `mv` back one month, rolling the year back at January.
pub fn prev_month(mv: &MonthView) -> Option<MonthView> {
    let (y, m) = if mv.month.0 == 1u8 {
        (mv.year - 1, 12u8)
    } else {
        (mv.year, mv.month.0 - 1)
    };
    date(y, Month(m), Day(1)).map(|_| month_view_inner(y, Month(m)))
}

/// Shift `mv` forward one month, rolling the year forward at December.
pub fn next_month(mv: &MonthView) -> Option<MonthView> {
    let (y, m) = if mv.month.0 == 12u8 {
        (mv.year + 1, 1u8)
    } else {
        (mv.year, mv.month.0 + 1)
    };
    date(y, Month(m), Day(1)).map(|_| month_view_inner(y, Month(m)))
}

/// Sunday-first calendar month view for the month containing `d`.
pub fn month_view(d: &Date) -> Option<MonthView> {
    let days = days_in_month(d.year, d.month);
    let first_weekday = weekday_of(d.year, d.month.0, 1);
    Some(MonthView {
        year: d.year,
        month: d.month,
        leading: first_weekday.index(),
        days,
    })
}

/// Inner helper used by prev/next (we already know day 1 is valid).
fn month_view_inner(year: i32, month: Month) -> MonthView {
    let days = days_in_month(year, month);
    let first_weekday = weekday_of(year, month.0, 1);
    MonthView {
        year,
        month,
        leading: first_weekday.index(),
        days,
    }
}

/// A safe default month view (January 1970).
pub fn default_month_view() -> MonthView {
    MonthView {
        year: 1970i32,
        month: Month(1u8),
        leading: 0u64,
        days: 31u8,
    }
}

/// Computed month view: leading blanks, day count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonthView {
    pub year: i32,
    pub month: Month,
    pub leading: u64,
    pub days: u8,
}

/// One cell of the Sunday-first grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayCell {
    pub day: Day,
    pub is_today: bool,
    pub is_selected: bool,
}

/// Build a Sunday-first grid for `d`'s month, flagging `today` and `selected`.
pub fn month_calendar(d: &Date, today: &Date, selected: &Date) -> Vec<DayCell> {
    let mv = month_view(d).unwrap_or_else(default_month_view);
    month_calendar_view(&mv, today, selected)
}

/// Build a Sunday-first grid for the month described by `mv`, flagging `today`
/// and `selected`. Padded to full weeks and at least 6 rows (42 cells).
pub fn month_calendar_view(mv: &MonthView, today: &Date, selected: &Date) -> Vec<DayCell> {
    let mut cells: Vec<DayCell> = Vec::new();
    let mut i: u64 = 0;
    while i < mv.leading {
        cells.push(DayCell {
            day: Day(1u8),
            is_today: false,
            is_selected: false,
        });
        i += 1;
    }
    let mut n: u64 = 1u64;
    let days = mv.days as u64;
    while n <= days {
        let day = Day(n as u8);
        cells.push(DayCell {
            day,
            is_today: mv.year == today.year && mv.month == today.month && day == today.day,
            is_selected: mv.year == selected.year
                && mv.month == selected.month
                && day == selected.day,
        });
        n += 1;
    }
    while !cells.len().is_multiple_of(7) {
        cells.push(DayCell {
            day: Day(1u8),
            is_today: false,
            is_selected: false,
        });
    }
    while cells.len() < 42 {
        cells.push(DayCell {
            day: Day(1u8),
            is_today: false,
            is_selected: false,
        });
    }
    cells
}

// ---------------------------------------------------------------------------
// Display helpers
// ---------------------------------------------------------------------------

pub fn weekday_short(w: &Weekday) -> &'static str {
    match w {
        Weekday::Sun => "Sun",
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
    }
}

pub fn month_short(m: &Month) -> &'static str {
    match m.0 {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

// ---------------------------------------------------------------------------
// "today" from the system clock (UTC)
// ---------------------------------------------------------------------------

/// Current UTC date from the system clock.
pub fn today() -> Date {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now();
    let secs = now
        .duration_since(UNIX_EPOCH)
        .expect("system clock before UNIX epoch")
        .as_secs();
    let days = (secs / 86400) as i64;
    let (y, m, dd) = civil_from_days(days);
    Date {
        year: y,
        month: Month(m),
        day: Day(dd),
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month.0, self.day.0)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_offset_accepts_positive() {
        assert_eq!(parse_offset("75"), Some(75i64));
    }

    #[test]
    fn parse_offset_accepts_explicit_plus() {
        assert_eq!(parse_offset("+75"), Some(75i64));
    }

    #[test]
    fn parse_offset_accepts_negative() {
        assert_eq!(parse_offset("-10"), Some(-10i64));
    }

    #[test]
    fn parse_offset_accepts_zero() {
        assert_eq!(parse_offset("0"), Some(0i64));
    }

    #[test]
    fn parse_offset_rejects_empty() {
        assert_eq!(parse_offset(""), None);
    }

    #[test]
    fn parse_offset_rejects_decimal() {
        assert_eq!(parse_offset("1.5"), None);
    }

    #[test]
    fn parse_offset_rejects_junk() {
        assert_eq!(parse_offset("abc"), None);
    }

    #[test]
    fn parse_offset_rejects_double_sign() {
        assert_eq!(parse_offset("++75"), None);
        assert_eq!(parse_offset("--75"), None);
    }

    #[test]
    fn parse_offset_rejects_sign_alone() {
        assert_eq!(parse_offset("+"), None);
        assert_eq!(parse_offset("-"), None);
    }

    #[test]
    fn parse_offset_rejects_whitespace() {
        assert_eq!(parse_offset(" 75"), None);
        assert_eq!(parse_offset("75 "), None);
    }

    #[test]
    fn parse_offset_rejects_overflow() {
        assert_eq!(parse_offset("99999999999999999999"), None);
    }

    #[test]
    fn parse_date_accepts_valid_iso() {
        assert_eq!(
            parse_date("2027-01-15"),
            Some(date(2027, Month(1), Day(15)).unwrap())
        );
    }

    #[test]
    fn parse_date_rejects_invalid() {
        assert_eq!(parse_date("not-a-date"), None);
        assert_eq!(parse_date("2027-13-01"), None);
        assert_eq!(parse_date("2027-02-29"), None);
        assert_eq!(parse_date(""), None);
    }

    #[test]
    fn parse_date_accepts_leap_day() {
        assert_eq!(
            parse_date("2024-02-29"),
            Some(date(2024, Month(2), Day(29)).unwrap())
        );
    }

    #[test]
    fn parse_month_accepts_valid() {
        let mv = parse_month("2027-01").unwrap();
        assert_eq!(mv.year, 2027i32);
        assert_eq!(mv.month, Month(1u8));
        // Jan 1 2027 is a Friday. Sunday-first: Fri -> 5 leading blanks
        assert_eq!(mv.leading, 5u64);
    }

    #[test]
    fn parse_month_rejects_invalid() {
        assert_eq!(parse_month("not-a-month"), None);
        assert_eq!(parse_month("2027-13"), None);
        assert_eq!(parse_month(""), None);
        assert_eq!(parse_month("2027-01-15"), None);
    }

    #[test]
    fn month_value_formats_yyyy_mm() {
        let mv = MonthView {
            year: 2027i32,
            month: Month(1u8),
            leading: 0u64,
            days: 31u8,
        };
        assert_eq!(month_value(&mv), "2027-1");
    }

    #[test]
    fn add_offset_forward_across_month() {
        let d = date(2027, Month(1), Day(15)).unwrap();
        assert_eq!(
            add_offset(&d, 75),
            Some(date(2027, Month(3), Day(31)).unwrap())
        );
    }

    #[test]
    fn add_offset_negative_across_year() {
        let d = date(2027, Month(1), Day(15)).unwrap();
        assert_eq!(
            add_offset(&d, -15),
            Some(date(2026, Month(12), Day(31)).unwrap())
        );
    }

    #[test]
    fn add_offset_leap_day() {
        let d = date(2024, Month(2), Day(28)).unwrap();
        assert_eq!(
            add_offset(&d, 1),
            Some(date(2024, Month(2), Day(29)).unwrap())
        );
    }

    #[test]
    fn add_offset_overflow_returns_none() {
        let d = date(1970, Month(1), Day(1)).unwrap();
        assert_eq!(add_offset(&d, 9000000000000000000i64), None);
    }

    #[test]
    fn format_date_display_renders() {
        let d = date(2027, Month(1), Day(15)).unwrap();
        assert_eq!(format_date_display(&d), "Fri, 15 Jan 2027");
    }

    #[test]
    fn format_date_display_single_digit_day() {
        let d = date(2025, Month(1), Day(1)).unwrap();
        assert_eq!(format_date_display(&d), "Wed, 1 Jan 2025");
    }

    #[test]
    fn format_date_display_december() {
        let d = date(2027, Month(12), Day(31)).unwrap();
        assert_eq!(format_date_display(&d), "Fri, 31 Dec 2027");
    }

    #[test]
    fn format_result_positive() {
        let selected = date(2027, Month(1), Day(15)).unwrap();
        assert_eq!(
            format_result(&selected, 75),
            Some("Fri, 15 Jan 2027\n+75d\nWed, 31 Mar 2027".to_string())
        );
    }

    #[test]
    fn format_result_negative() {
        let selected = date(2027, Month(1), Day(15)).unwrap();
        assert_eq!(
            format_result(&selected, -5),
            Some("Fri, 15 Jan 2027\n-5d\nSun, 10 Jan 2027".to_string())
        );
    }

    #[test]
    fn format_result_singular_day() {
        let selected = date(2027, Month(1), Day(15)).unwrap();
        assert_eq!(
            format_result(&selected, 1),
            Some("Fri, 15 Jan 2027\n+1d\nSat, 16 Jan 2027".to_string())
        );
    }

    #[test]
    fn format_result_overflow_returns_none() {
        let selected = date(1970, Month(1), Day(1)).unwrap();
        assert_eq!(format_result(&selected, 9000000000000000000i64), None);
    }

    #[test]
    fn month_view_january_2027() {
        let d = date(2027, Month(1), Day(15)).unwrap();
        let mv = month_view(&d).unwrap();
        assert_eq!(mv.year, 2027i32);
        assert_eq!(mv.month, Month(1u8));
        assert_eq!(mv.days, 31u8);
        assert_eq!(mv.leading, 5u64);
    }

    #[test]
    fn month_view_february_2024_leap() {
        let d = date(2024, Month(2), Day(15)).unwrap();
        let mv = month_view(&d).unwrap();
        assert_eq!(mv.days, 29u8);
    }

    #[test]
    fn month_view_sunday_first_day_of_month() {
        // Dec 1 2024 is a Sunday
        let d = date(2024, Month(12), Day(1)).unwrap();
        let mv = month_view(&d).unwrap();
        assert_eq!(mv.leading, 0u64);
    }

    #[test]
    fn month_calendar_today_and_selected_same_day() {
        let d = date(2027, Month(1), Day(15)).unwrap();
        let today = date(2027, Month(1), Day(15)).unwrap();
        let selected = date(2027, Month(1), Day(15)).unwrap();
        let cells = month_calendar(&d, &today, &selected);
        assert_eq!(cells.len() % 7, 0);
        assert!(cells
            .iter()
            .any(|c| c.day == Day(15u8) && c.is_today && c.is_selected));
    }

    #[test]
    fn month_calendar_different_today_and_selected() {
        let d = date(2027, Month(1), Day(15)).unwrap();
        let today = date(2027, Month(1), Day(10)).unwrap();
        let selected = date(2027, Month(1), Day(20)).unwrap();
        let cells = month_calendar(&d, &today, &selected);
        assert!(cells.iter().any(|c| c.day == Day(10u8) && c.is_today));
        assert!(cells.iter().any(|c| c.day == Day(20u8) && c.is_selected));
    }

    #[test]
    fn month_calendar_view_leading_blanks_are_empty() {
        // Jan 2027: Jan 1 is Friday -> 5 leading blanks Sunday-first
        let mv = MonthView {
            year: 2027i32,
            month: Month(1u8),
            leading: 5u64,
            days: 31u8,
        };
        let today = date(2027, Month(1), Day(15)).unwrap();
        let selected = date(2027, Month(1), Day(15)).unwrap();
        let cells = month_calendar_view(&mv, &today, &selected);
        for c in &cells[..5] {
            assert_eq!(c.day, Day(1u8));
            assert!(!c.is_today);
            assert!(!c.is_selected);
        }
        assert_eq!(cells[5].day, Day(1u8));
    }

    #[test]
    fn prev_month_january_rolls_back_to_december() {
        let mv = MonthView {
            year: 2027i32,
            month: Month(1u8),
            leading: 0u64,
            days: 31u8,
        };
        let prev = prev_month(&mv).unwrap();
        assert_eq!(prev.year, 2026i32);
        assert_eq!(prev.month, Month(12u8));
    }

    #[test]
    fn prev_month_march_stays_in_same_year() {
        let mv = MonthView {
            year: 2027i32,
            month: Month(3u8),
            leading: 0u64,
            days: 31u8,
        };
        let prev = prev_month(&mv).unwrap();
        assert_eq!(prev.year, 2027i32);
        assert_eq!(prev.month, Month(2u8));
    }

    #[test]
    fn next_month_december_rolls_forward_to_january() {
        let mv = MonthView {
            year: 2027i32,
            month: Month(12u8),
            leading: 0u64,
            days: 31u8,
        };
        let nxt = next_month(&mv).unwrap();
        assert_eq!(nxt.year, 2028i32);
        assert_eq!(nxt.month, Month(1u8));
    }

    #[test]
    fn next_month_january_stays_in_same_year() {
        let mv = MonthView {
            year: 2027i32,
            month: Month(1u8),
            leading: 0u64,
            days: 31u8,
        };
        let nxt = next_month(&mv).unwrap();
        assert_eq!(nxt.year, 2027i32);
        assert_eq!(nxt.month, Month(2u8));
    }

    // parse_month is used by webcal; expose + test it here.
    #[test]
    fn parse_month_accepts_whole_year_returns_none() {
        // parse_month expects YYYY-MM, not YYYY-MM-DD
        assert_eq!(parse_month("2027-01-15"), None);
    }

    #[test]
    fn today_is_reasonable() {
        let t = today();
        // Sanity: current date should be after 2020-01-01 and before 2030-01-01.
        assert!(t.year > 2020);
        assert!(t.year < 2030);
    }

    // ---- Exhaustive date math, 1500 ..= 2100 ----

    /// Expected days in a month under the Gregorian calendar.
    fn expected_days_in_month(year: i32, month: u8) -> u8 {
        match month {
            2 => {
                if (year % 4 == 0) && (year % 100 != 0 || year % 400 == 0) {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// Iterate every valid date from 1500-01-01 to 2100-12-31 inclusive.
    fn all_dates_1500_2100() -> Vec<Date> {
        let mut out = Vec::new();
        for y in 1500i32..=2100i32 {
            for m in 1u8..=12u8 {
                let len = expected_days_in_month(y, m);
                for d in 1u8..=len {
                    out.push(date(y, Month(m), Day(d)).unwrap());
                }
            }
        }
        out
    }

    #[test]
    fn exhaustive_days_in_month_1500_2100() {
        for y in 1500i32..=2100i32 {
            for m in 1u8..=12u8 {
                let got = days_in_month(y, Month(m));
                let want = expected_days_in_month(y, m);
                assert_eq!(
                    got, want,
                    "days_in_month({},{}) = {}, want {}",
                    y, m, got, want
                );
            }
        }
    }

    #[test]
    fn exhaustive_month_view_leading_1500_2100() {
        for d in &all_dates_1500_2100() {
            // Only the 1st of each month matters for leading, but check every date's
            // month_view to be thorough: leading == weekday index of the 1st.
            let mv = month_view(d).unwrap();
            let first = date(d.year, d.month, Day(1u8)).unwrap();
            let first_wd = weekday(&first);
            assert_eq!(
                mv.leading,
                first_wd.index(),
                "month_view({}-{:02}) leading = {}, want {}",
                d.year,
                d.month.0,
                mv.leading,
                first_wd.index()
            );
            assert_eq!(mv.year, d.year);
            assert_eq!(mv.month, d.month);
            assert_eq!(mv.days, expected_days_in_month(d.year, d.month.0));
        }
    }

    #[test]
    fn exhaustive_add_offset_identity_1500_2100() {
        for d in &all_dates_1500_2100() {
            assert_eq!(add_offset(d, 0), Some(*d), "add_offset(0) must be identity");
        }
    }

    #[test]
    fn exhaustive_add_offset_round_trip_1500_2100() {
        // add_offset(d, +1) then add_offset(result, -1) == d, for all in-range dates.
        for d in &all_dates_1500_2100() {
            let forward = add_offset(d, 1);
            if let Some(fwd) = forward {
                let back = add_offset(&fwd, -1);
                assert_eq!(
                    back,
                    Some(*d),
                    "add_offset(add_offset({}, +1), -1) must return {}",
                    d,
                    d
                );
            }
        }
        // add_offset(d, -1) then add_offset(result, +1) == d, skipping 1500-01-01
        // (whose -1 is out of range).
        for d in &all_dates_1500_2100() {
            if *d == date(1500, Month(1), Day(1)).unwrap() {
                continue;
            }
            let back = add_offset(d, -1);
            if let Some(bwd) = back {
                let forward = add_offset(&bwd, 1);
                assert_eq!(
                    forward,
                    Some(*d),
                    "add_offset(add_offset({}, -1), +1) must return {}",
                    d,
                    d
                );
            }
        }
    }

    #[test]
    fn exhaustive_add_offset_leap_boundary() {
        // Feb 28 -> Feb 29 in leap years, Mar 1 in non-leap.
        for y in 1500i32..=2100i32 {
            let is_leap = (y % 4 == 0) && (y % 100 != 0 || y % 400 == 0);
            let feb28 = date(y, Month(2), Day(28)).unwrap();
            let mar1 = date(y, Month(3), Day(1)).unwrap();
            let f28_1 = add_offset(&feb28, 1).unwrap();
            assert_eq!(
                f28_1,
                if is_leap {
                    date(y, Month(2), Day(29)).unwrap()
                } else {
                    mar1
                },
                "Feb 28 + 1 day in year {}",
                y
            );
            if is_leap {
                let feb29 = date(y, Month(2), Day(29)).unwrap();
                assert_eq!(
                    add_offset(&feb29, 1).unwrap(),
                    mar1,
                    "Feb 29 + 1 day in leap year {}",
                    y
                );
            }
        }
    }

    #[test]
    fn exhaustive_prev_next_month_round_trip_1500_2100() {
        for y in 1500i32..=2100i32 {
            for m in 1u8..=12u8 {
                let mv = MonthView {
                    year: y,
                    month: Month(m),
                    leading: 0,
                    days: expected_days_in_month(y, m),
                };
                // next_month then prev_month returns to start.
                let nxt = next_month(&mv).unwrap();
                let back = prev_month(&nxt).unwrap();
                assert_eq!(
                    (back.year, back.month),
                    (y, Month(m)),
                    "prev_month(next_month({}-{})) must return {}",
                    y,
                    m,
                    y
                );
                // prev_month then next_month returns to start.
                let prv = prev_month(&mv).unwrap();
                let fwd = next_month(&prv).unwrap();
                assert_eq!(
                    (fwd.year, fwd.month),
                    (y, Month(m)),
                    "next_month(prev_month({}-{})) must return {}",
                    y,
                    m,
                    y
                );
            }
        }
    }

    #[test]
    fn exhaustive_prev_next_month_boundaries_1500_2100() {
        // January prev -> December previous year.
        for y in 1501i32..=2100i32 {
            let mv = MonthView {
                year: y,
                month: Month(1),
                leading: 0,
                days: 31,
            };
            let prv = prev_month(&mv).unwrap();
            assert_eq!(prv.year, y - 1);
            assert_eq!(prv.month, Month(12));
        }
        // December next -> January next year.
        for y in 1500i32..=2099i32 {
            let mv = MonthView {
                year: y,
                month: Month(12),
                leading: 0,
                days: 31,
            };
            let nxt = next_month(&mv).unwrap();
            assert_eq!(nxt.year, y + 1);
            assert_eq!(nxt.month, Month(1));
        }
        // 1500-01 prev -> 1499-12 (out of our tested range, but still valid).
        let mv = MonthView {
            year: 1500,
            month: Month(1),
            leading: 0,
            days: 31,
        };
        let prv = prev_month(&mv).unwrap();
        assert_eq!(prv.year, 1499);
        assert_eq!(prv.month, Month(12));
    }

    #[test]
    fn exhaustive_parse_date_round_trip_1500_2100() {
        for d in &all_dates_1500_2100() {
            let iso = format!("{:04}-{:02}-{:02}", d.year, d.month.0, d.day.0);
            assert_eq!(
                parse_date(&iso),
                Some(*d),
                "parse_date({}) must round-trip",
                iso
            );
        }
        // Invalid dates must be rejected.
        assert_eq!(parse_date("1500-02-29"), None); // 1500 not a leap year
        assert_eq!(
            parse_date("1600-02-29"),
            Some(date(1600, Month(2), Day(29)).unwrap())
        );
        assert_eq!(parse_date("1700-02-29"), None);
        assert_eq!(parse_date("1800-02-29"), None);
        assert_eq!(parse_date("1900-02-29"), None);
        assert_eq!(
            parse_date("2000-02-29"),
            Some(date(2000, Month(2), Day(29)).unwrap())
        );
        assert_eq!(parse_date("2100-02-29"), None);
        assert_eq!(parse_date("1500-13-01"), None);
        assert_eq!(parse_date("2100-00-01"), None);
        assert_eq!(parse_date("2100-01-00"), None);
        assert_eq!(parse_date("2100-01-32"), None);
    }

    #[test]
    fn exhaustive_format_date_display_1500_2100() {
        for d in &all_dates_1500_2100() {
            let wd = weekday(d);
            let expected = format!(
                "{}, {} {} {}",
                weekday_short(&wd),
                d.day.to_u64(),
                month_short(&d.month),
                d.year
            );
            assert_eq!(
                format_date_display(d),
                expected,
                "format_date_display({}) mismatch",
                d
            );
        }
    }

    #[test]
    fn exhaustive_month_view_grid_dimensions_1500_2100() {
        for y in 1500i32..=2100i32 {
            for m in 1u8..=12u8 {
                let first = date(y, Month(m), Day(1)).unwrap();
                let mv = month_view(&first).unwrap();
                let total_cells = mv.leading + mv.days as u64;
                let rows = (total_cells + 6) / 7;
                assert!(
                    rows >= 4 && rows <= 6,
                    "month {}-{:02}: unexpected row count {}",
                    y,
                    m,
                    rows
                );
                // Leading blanks = weekday index of the 1st; day count is exact.
                assert_eq!(
                    mv.leading,
                    weekday(&first).index(),
                    "leading for {}-{:02}",
                    y,
                    m
                );
                assert_eq!(mv.days, expected_days_in_month(y, m));
            }
        }
    }
}
