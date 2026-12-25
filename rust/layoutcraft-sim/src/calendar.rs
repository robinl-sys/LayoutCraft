//! Availability calendars for Level 4 resource analysis (docs/79-simulation.md, docs/100-simulation-calendars.md,
//! docs/101-simulation-calendar-recurrence.md).
//!
//! A calendar is availability text with clauses separated by `;`:
//!
//! - weekly day clauses: `Mo-Fr 08:00-17:00`, `Mo-Fr 08:00-12:00,13:00-17:00; Sa 09:00-12:00` (day names or wrapping day ranges);
//! - `Daily 08:00-17:00`: every day;
//! - `Monthly 1,15 09:00-17:00` or `Monthly 1-5 09:00-12:00`: days of a month;
//! - `Yearly 12-25 00:00-24:00` or `Yearly 01-01,12-25 09:00-17:00`: month and day every year;
//! - `Holidays 2026-12-25, 2026-12-26` or `Closed 12-25`: whole days closed (a full date once, or a month-day every year).
//!
//! A time range is `HH:MM-HH:MM` within one day, start included and end excluded, with `24:00` allowed as an end. The weekly rules are
//! written in local weekday/time-of-day and mapped to simulated minutes through a simulation start date and time: minute 0 is the start,
//! which is Monday 2024-01-01 00:00 by default. There is no monthly/yearly recurrence end date, time zone or daylight saving in this version.

/// Minutes in one day.
pub const MINUTES_PER_DAY: u32 = 1440;
/// Minutes in one week.
pub const MINUTES_PER_WEEK: u32 = 10080;

/// The calendar date and time at simulated minute 0. The default is Monday 2024-01-01 00:00.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimulationStart {
    /// Days since 1970-01-01.
    days: i64,
    /// Minutes after local midnight, 0 to 1439.
    minute_of_day: u32,
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 for a Gregorian date (Howard Hinnant's civil calendar algorithm).
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = (year - era * 400) as i64;
    let month = month as i64;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era as i64 * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    (if month <= 2 { year + 1 } else { year } as i32, month, day)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CivilDate {
    /// Days since 1970-01-01.
    days: i64,
}

impl CivilDate {
    fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if !(1900..=9999).contains(&year) || month == 0 || month > 12 || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(Self { days: days_from_civil(year, month, day) })
    }

    fn parts(self) -> (i32, u8, u8) {
        civil_from_days(self.days)
    }

    /// Monday is 0, Sunday is 6.
    fn weekday(self) -> u8 {
        (self.days + 3).rem_euclid(7) as u8
    }

    fn next_day(self) -> Self {
        Self { days: self.days + 1 }
    }
}

fn parse_clock(text: &str) -> Result<u32, String> {
    let text = text.trim();
    let (hours, minutes) = text.split_once(':').ok_or_else(|| format!("the time \"{text}\" is not HH:MM"))?;
    let hours: u32 = hours.trim().parse().map_err(|_| format!("the time \"{text}\" is not HH:MM"))?;
    let minutes: u32 = minutes.trim().parse().map_err(|_| format!("the time \"{text}\" is not HH:MM"))?;
    if minutes > 59 || hours > 23 {
        return Err(format!("the time \"{text}\" is not a time of day (00:00 to 23:59)"));
    }
    Ok(hours * 60 + minutes)
}

fn parse_full_date(text: &str) -> Result<CivilDate, String> {
    let text = text.trim();
    let mut parts = text.split('-');
    let year_text = parts.next().ok_or_else(|| format!("the date \"{text}\" is not YYYY-MM-DD"))?;
    let month_text = parts.next().ok_or_else(|| format!("the date \"{text}\" is not YYYY-MM-DD"))?;
    let day_text = parts.next().ok_or_else(|| format!("the date \"{text}\" is not YYYY-MM-DD"))?;
    if parts.next().is_some() || year_text.len() != 4 {
        return Err(format!("the date \"{text}\" is not YYYY-MM-DD"));
    }
    let year: i32 = year_text.parse().map_err(|_| format!("the date \"{text}\" is not YYYY-MM-DD"))?;
    let month: u8 = month_text.parse().map_err(|_| format!("the date \"{text}\" is not YYYY-MM-DD"))?;
    let day: u8 = day_text.parse().map_err(|_| format!("the date \"{text}\" is not YYYY-MM-DD"))?;
    CivilDate::new(year, month, day).ok_or_else(|| format!("the date \"{text}\" is not a real calendar date"))
}

fn parse_month_day(text: &str) -> Result<(u8, u8), String> {
    let text = text.trim();
    let (month_text, day_text) = text.split_once('-').ok_or_else(|| format!("the month and day \"{text}\" is not MM-DD"))?;
    let month: u8 = month_text.parse().map_err(|_| format!("the month and day \"{text}\" is not MM-DD"))?;
    let day: u8 = day_text.parse().map_err(|_| format!("the month and day \"{text}\" is not MM-DD"))?;
    if month == 0 || month > 12 || day == 0 || day > days_in_month(2024, month) {
        return Err(format!("the month and day \"{text}\" is not a real date"));
    }
    Ok((month, day))
}

impl SimulationStart {
    /// The default start: Monday 2024-01-01 00:00.
    pub fn default_start() -> Self {
        Self { days: days_from_civil(2024, 1, 1), minute_of_day: 0 }
    }

    /// Parses `YYYY-MM-DD HH:MM`, `YYYY-MM-DDTHH:MM` or `YYYY-MM-DD` (midnight).
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("the start date is empty; write YYYY-MM-DD HH:MM".to_string());
        }
        let (date_text, clock_text) = if let Some((date, clock)) = text.split_once('T') {
            (date, Some(clock))
        } else if let Some((date, clock)) = text.split_once(' ') {
            (date, Some(clock))
        } else {
            (text, None)
        };
        let date = parse_full_date(date_text)?;
        let minute_of_day = match clock_text {
            Some(clock) => parse_clock(clock)?,
            None => 0,
        };
        Ok(Self { days: date.days, minute_of_day })
    }

    /// The local date and minute-of-day at a simulated time.
    pub(crate) fn date_time_at(self, minute: f64) -> (CivilDate, f64) {
        let total = self.days as f64 * 1440.0 + self.minute_of_day as f64 + minute;
        let absolute_day = (total / 1440.0).floor() as i64;
        let time_of_day = total - absolute_day as f64 * 1440.0;
        (CivilDate { days: absolute_day }, time_of_day)
    }

    /// The simulated minute at which a local date starts (local 00:00).
    pub(crate) fn date_start_minute(self, date: CivilDate) -> f64 {
        (date.days - self.days) as f64 * 1440.0 - self.minute_of_day as f64
    }
}

impl Default for SimulationStart {
    fn default() -> Self {
        Self::default_start()
    }
}

fn parse_day(text: &str) -> Result<u32, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "mo" | "mon" | "monday" => Ok(0),
        "tu" | "tue" | "tuesday" => Ok(1),
        "we" | "wed" | "wednesday" => Ok(2),
        "th" | "thu" | "thur" | "thurs" | "thursday" => Ok(3),
        "fr" | "fri" | "friday" => Ok(4),
        "sa" | "sat" | "saturday" => Ok(5),
        "su" | "sun" | "sunday" => Ok(6),
        _ => Err(format!("the day \"{}\" is not a weekday (use Mo, Tu, We, Th, Fr, Sa or Su)", text.trim())),
    }
}

fn parse_time(text: &str) -> Result<u32, String> {
    let text = text.trim();
    let (hours, minutes) = text.split_once(':').ok_or_else(|| format!("the time \"{text}\" is not HH:MM"))?;
    let hours: u32 = hours.trim().parse().map_err(|_| format!("the time \"{text}\" is not HH:MM"))?;
    let minutes: u32 = minutes.trim().parse().map_err(|_| format!("the time \"{text}\" is not HH:MM"))?;
    if minutes > 59 {
        return Err(format!("the time \"{text}\" has minutes above 59"));
    }
    if hours == 24 && minutes == 0 {
        return Ok(MINUTES_PER_DAY);
    }
    if hours > 23 {
        return Err(format!("the time \"{text}\" is not a time of day (00:00 to 24:00)"));
    }
    Ok(hours * 60 + minutes)
}

fn parse_ranges(text: &str) -> Result<Vec<(u32, u32)>, String> {
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for range_text in text.split(',').map(str::trim).filter(|range| !range.is_empty()) {
        let (start_text, end_text) = range_text.split_once('-').ok_or_else(|| format!("the time range \"{range_text}\" is not HH:MM-HH:MM"))?;
        let start = parse_time(start_text)?;
        let end = parse_time(end_text)?;
        if start >= MINUTES_PER_DAY {
            return Err(format!("the time range \"{range_text}\" must start before 24:00"));
        }
        if end <= start {
            return Err(format!("the time range \"{range_text}\" must end after it starts"));
        }
        ranges.push((start, end));
    }
    if ranges.is_empty() {
        return Err("the calendar clause has no time ranges".to_string());
    }
    ranges.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::new();
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    Ok(merged)
}

fn merge_ranges(mut ranges: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    ranges.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::new();
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MonthlyRule {
    days: Vec<u8>,
    ranges: Vec<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct YearlyRule {
    month: u8,
    day: u8,
    ranges: Vec<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ClosedDay {
    /// None closes this month-day every year; Some closes one date.
    year: Option<i32>,
    month: u8,
    day: u8,
}

/// Availability calendar with weekly, daily, monthly and yearly open rules and closed days.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calendar {
    text: String,
    weekly: Vec<(u32, u32)>,
    monthly: Vec<MonthlyRule>,
    yearly: Vec<YearlyRule>,
    closed: Vec<ClosedDay>,
}

fn add_day_ranges(weekly: &mut Vec<(u32, u32)>, days: &[u32], ranges: &[(u32, u32)]) {
    for day in days {
        for &(start, end) in ranges {
            weekly.push((day * MINUTES_PER_DAY + start, day * MINUTES_PER_DAY + end));
        }
    }
}

fn parse_days_and_ranges(text: &str, weekly: &mut Vec<(u32, u32)>) -> Result<(), String> {
    let mut parts = text.split_whitespace();
    let days_text = parts.next().ok_or_else(|| format!("the calendar clause \"{text}\" has no days"))?;
    let times_text = text[days_text.len()..].trim();
    if times_text.is_empty() {
        return Err(format!("the calendar clause \"{text}\" has no time ranges"));
    }
    let mut days: Vec<u32> = Vec::new();
    for day_text in days_text.split(',').map(str::trim).filter(|day| !day.is_empty()) {
        if let Some((start_text, end_text)) = day_text.split_once('-') {
            let start = parse_day(start_text)?;
            let end = parse_day(end_text)?;
            let mut day = start;
            loop {
                days.push(day);
                if day == end {
                    break;
                }
                day = (day + 1) % 7;
            }
        } else {
            days.push(parse_day(day_text)?);
        }
    }
    let ranges = parse_ranges(times_text)?;
    add_day_ranges(weekly, &days, &ranges);
    Ok(())
}

impl Calendar {
    /// Parses availability text into open rules and closed days, keeping the trimmed text for display.
    pub fn parse(text: &str) -> Result<Self, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err("the calendar is empty; write days and times like Mo-Fr 08:00-17:00".to_string());
        }
        let mut weekly: Vec<(u32, u32)> = Vec::new();
        let mut monthly: Vec<MonthlyRule> = Vec::new();
        let mut yearly: Vec<YearlyRule> = Vec::new();
        let mut closed: Vec<ClosedDay> = Vec::new();
        for clause in trimmed.split(';').map(str::trim).filter(|clause| !clause.is_empty()) {
            let first = clause.split_whitespace().next().ok_or_else(|| format!("the calendar clause \"{clause}\" is empty"))?;
            let rest = clause[first.len()..].trim();
            match first.to_ascii_lowercase().as_str() {
                "daily" => {
                    if rest.is_empty() {
                        return Err("the Daily clause has no time ranges".to_string());
                    }
                    let ranges = parse_ranges(rest)?;
                    add_day_ranges(&mut weekly, &[0, 1, 2, 3, 4, 5, 6], &ranges);
                }
                "weekly" => parse_days_and_ranges(rest, &mut weekly)?,
                "monthly" => {
                    let mut parts = rest.split_whitespace();
                    let days_text = parts.next().ok_or_else(|| "the Monthly clause has no day numbers".to_string())?;
                    let times_text = rest[days_text.len()..].trim();
                    if times_text.is_empty() {
                        return Err("the Monthly clause has no time ranges".to_string());
                    }
                    let mut days: Vec<u8> = Vec::new();
                    for item in days_text.split(',').map(str::trim).filter(|item| !item.is_empty()) {
                        if let Some((start_text, end_text)) = item.split_once('-') {
                            let start: u8 = start_text.parse().map_err(|_| format!("the monthly day \"{start_text}\" is not 1 to 31"))?;
                            let end: u8 = end_text.parse().map_err(|_| format!("the monthly day \"{end_text}\" is not 1 to 31"))?;
                            if start == 0 || end > 31 || start > end {
                                return Err(format!("the monthly day range \"{item}\" is not within 1 to 31"));
                            }
                            for day in start..=end {
                                if !days.contains(&day) {
                                    days.push(day);
                                }
                            }
                        } else {
                            let day: u8 = item.parse().map_err(|_| format!("the monthly day \"{item}\" is not 1 to 31"))?;
                            if day == 0 || day > 31 {
                                return Err(format!("the monthly day \"{item}\" is not 1 to 31"));
                            }
                            if !days.contains(&day) {
                                days.push(day);
                            }
                        }
                    }
                    let ranges = parse_ranges(times_text)?;
                    monthly.push(MonthlyRule { days, ranges });
                }
                "yearly" => {
                    let mut parts = rest.split_whitespace();
                    let dates_text = parts.next().ok_or_else(|| "the Yearly clause has no month and day".to_string())?;
                    let times_text = rest[dates_text.len()..].trim();
                    if times_text.is_empty() {
                        return Err("the Yearly clause has no time ranges".to_string());
                    }
                    let ranges = parse_ranges(times_text)?;
                    for item in dates_text.split(',').map(str::trim).filter(|item| !item.is_empty()) {
                        let (month, day) = parse_month_day(item)?;
                        yearly.push(YearlyRule { month, day, ranges: ranges.clone() });
                    }
                }
                "holidays" | "holiday" | "closed" => {
                    if rest.is_empty() {
                        return Err("the Holidays clause has no dates".to_string());
                    }
                    for item in rest.split(',').map(str::trim).filter(|item| !item.is_empty()) {
                        if item.matches('-').count() == 2 {
                            let date = parse_full_date(item)?;
                            let (year, month, day) = date.parts();
                            closed.push(ClosedDay { year: Some(year), month, day });
                        } else {
                            let (month, day) = parse_month_day(item)?;
                            closed.push(ClosedDay { year: None, month, day });
                        }
                    }
                }
                _ => parse_days_and_ranges(clause, &mut weekly)?,
            }
        }
        if weekly.is_empty() && monthly.is_empty() && yearly.is_empty() {
            return Err("the calendar has no open time".to_string());
        }
        Ok(Self { text: trimmed.to_string(), weekly: merge_ranges(weekly), monthly, yearly, closed })
    }

    /// The trimmed text the calendar was parsed from.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Weekly open intervals of one week in local minutes from Monday 00:00 (start included, end excluded).
    pub fn intervals(&self) -> &[(u32, u32)] {
        &self.weekly
    }

    /// The open intervals of one local calendar date, in minutes of that day (start included, end excluded).
    pub fn intervals_on_date(&self, year: i32, month: u8, day: u8) -> Vec<(u32, u32)> {
        match CivilDate::new(year, month, day) {
            Some(date) => self.intervals_on(date),
            None => Vec::new(),
        }
    }

    fn intervals_on(&self, date: CivilDate) -> Vec<(u32, u32)> {
        let (year, month, day) = date.parts();
        if self.closed.iter().any(|item| item.month == month && item.day == day && item.year.map_or(true, |closed_year| closed_year == year)) {
            return Vec::new();
        }
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        let weekday = date.weekday() as u32;
        let day_start = weekday * MINUTES_PER_DAY;
        let day_end = day_start + MINUTES_PER_DAY;
        for &(start, end) in &self.weekly {
            let start = start.max(day_start);
            let end = end.min(day_end);
            if start < end {
                ranges.push((start - day_start, end - day_start));
            }
        }
        for rule in &self.monthly {
            if rule.days.contains(&day) {
                ranges.extend(rule.ranges.iter().copied());
            }
        }
        for rule in &self.yearly {
            if rule.month == month && rule.day == day {
                ranges.extend(rule.ranges.iter().copied());
            }
        }
        merge_ranges(ranges)
    }

    /// Whether the calendar is open at a simulated time with the default start (Monday 2024-01-01 00:00).
    pub fn is_open_at(&self, minute: f64) -> bool {
        self.is_open_at_from(SimulationStart::default(), minute)
    }

    /// Whether the calendar is open at a simulated time from a start date and time.
    pub fn is_open_at_from(&self, start: SimulationStart, minute: f64) -> bool {
        let (date, time_of_day) = start.date_time_at(minute);
        self.intervals_on(date).iter().any(|&(open_start, open_end)| time_of_day >= open_start as f64 && time_of_day < open_end as f64)
    }

    /// The earliest time at or after `minute` at which the calendar is open, with the default start.
    pub fn next_open_from(&self, minute: f64) -> Option<f64> {
        next_open_for_calendar(self, SimulationStart::default(), minute)
    }

    /// The earliest time at or after `minute` at which the calendar is open, from a start date and time.
    pub fn next_open_from_start(&self, start: SimulationStart, minute: f64) -> Option<f64> {
        next_open_for_calendar(self, start, minute)
    }

    /// Open minutes between `begin` and `end` with the default start (Monday 2024-01-01 00:00).
    pub fn open_minutes_between(&self, begin: f64, end: f64) -> f64 {
        open_minutes_between_for_holdings(&[Some(self)], SimulationStart::default(), begin, end)
    }

    /// Open minutes between `begin` and `end` from a start date and time.
    pub fn open_minutes_between_from(&self, start: SimulationStart, begin: f64, end: f64) -> f64 {
        open_minutes_between_for_holdings(&[Some(self)], start, begin, end)
    }

    /// The time at which `work` open minutes starting at `begin` finish, with the default start.
    pub fn advance_open_minutes(&self, begin: f64, work: f64) -> Option<f64> {
        advance_open_for_holdings(&[Some(self)], SimulationStart::default(), begin, work)
    }

    /// The time at which `work` open minutes starting at `begin` finish, from a start date and time.
    pub fn advance_open_minutes_from(&self, start: SimulationStart, begin: f64, work: f64) -> Option<f64> {
        advance_open_for_holdings(&[Some(self)], start, begin, work)
    }
}

pub(crate) fn intersect_intervals(left: &[(u32, u32)], right: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for &(left_start, left_end) in left {
        for &(right_start, right_end) in right {
            let start = left_start.max(right_start);
            let end = left_end.min(right_end);
            if start < end {
                out.push((start, end));
            }
        }
    }
    merge_ranges(out)
}

fn common_intervals_on(calendars: &[Option<&Calendar>], date: CivilDate) -> Vec<(u32, u32)> {
    let mut common: Vec<(u32, u32)> = vec![(0, MINUTES_PER_DAY)];
    for calendar in calendars.iter().flatten() {
        common = intersect_intervals(&common, &calendar.intervals_on(date));
        if common.is_empty() {
            break;
        }
    }
    common
}

pub(crate) fn next_open_for_calendar(calendar: &Calendar, start: SimulationStart, minute: f64) -> Option<f64> {
    let (mut date, time_of_day) = start.date_time_at(minute);
    let intervals = calendar.intervals_on(date);
    if intervals.iter().any(|&(open_start, open_end)| time_of_day >= open_start as f64 && time_of_day < open_end as f64) {
        return Some(minute);
    }
    if let Some(&(open_start, _)) = intervals.iter().find(|&&(open_start, _)| open_start as f64 > time_of_day) {
        return Some(start.date_start_minute(date) + open_start as f64);
    }
    for _ in 0..800 {
        date = date.next_day();
        let intervals = calendar.intervals_on(date);
        if let Some(&(open_start, _)) = intervals.first() {
            return Some(start.date_start_minute(date) + open_start as f64);
        }
    }
    None
}

pub(crate) fn advance_open_for_holdings(calendars: &[Option<&Calendar>], start: SimulationStart, begin: f64, work: f64) -> Option<f64> {
    if work <= 0.0 {
        return Some(begin);
    }
    if calendars.iter().all(|calendar| calendar.is_none()) {
        return Some(begin + work);
    }
    let (mut date, _) = start.date_time_at(begin);
    let mut time_of_day = start.date_time_at(begin).1;
    let mut remaining = work;
    for _ in 0..400_000 {
        for &(open_start, open_end) in &common_intervals_on(calendars, date) {
            let from = time_of_day.max(open_start as f64);
            if from >= open_end as f64 {
                continue;
            }
            let available = open_end as f64 - from;
            if remaining <= available {
                return Some(start.date_start_minute(date) + from + remaining);
            }
            remaining -= available;
            time_of_day = open_end as f64;
        }
        date = date.next_day();
        time_of_day = 0.0;
    }
    None
}

pub(crate) fn open_minutes_between_for_holdings(calendars: &[Option<&Calendar>], start: SimulationStart, begin: f64, end: f64) -> f64 {
    if end <= begin {
        return 0.0;
    }
    if calendars.iter().all(|calendar| calendar.is_none()) {
        return end - begin;
    }
    let (begin_date, begin_time) = start.date_time_at(begin);
    let (end_date, end_time) = start.date_time_at(end);
    let mut total = 0.0;
    let mut date = begin_date;
    loop {
        if date > end_date {
            break;
        }
        let day_start = if date == begin_date { begin_time } else { 0.0 };
        let day_end = if date == end_date { end_time } else { MINUTES_PER_DAY as f64 };
        if day_end > day_start {
            for &(open_start, open_end) in &common_intervals_on(calendars, date) {
                let from = day_start.max(open_start as f64);
                let to = day_end.min(open_end as f64);
                if to > from {
                    total += to - from;
                }
            }
        }
        if date == end_date {
            break;
        }
        date = date.next_day();
    }
    total
}

/// Whether the intersection of the calendars has any open minute within `days` from `start`.
pub(crate) fn calendars_overlap_within(calendars: &[&Calendar], start: SimulationStart, days: u32) -> bool {
    if calendars.is_empty() {
        return true;
    }
    let (mut date, _) = start.date_time_at(0.0);
    for _ in 0..days {
        let options: Vec<Option<&Calendar>> = calendars.iter().map(|calendar| Some(*calendar)).collect();
        if !common_intervals_on(&options, date).is_empty() {
            return true;
        }
        date = date.next_day();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weekday_business_calendar_opens_and_closes_at_day_and_time_boundaries() {
        let calendar = Calendar::parse("Mo-Fr 08:00-17:00").unwrap();
        assert_eq!(calendar.text(), "Mo-Fr 08:00-17:00");
        assert_eq!(calendar.intervals().len(), 5);
        assert!(!calendar.is_open_at(0.0), "Monday 00:00 is closed");
        assert!(!calendar.is_open_at(479.0));
        assert!(calendar.is_open_at(480.0), "Monday 08:00 is open");
        assert!(calendar.is_open_at(1019.0));
        assert!(!calendar.is_open_at(1020.0), "Monday 17:00 is closed (end excluded)");
        assert!(!calendar.is_open_at(5.0 * MINUTES_PER_DAY as f64), "Saturday is closed");
        assert_eq!(calendar.next_open_from(0.0), Some(480.0));
        assert_eq!(calendar.next_open_from(480.0), Some(480.0));
        assert_eq!(calendar.next_open_from(1020.0), Some(1920.0), "Monday 17:00 waits for Tuesday 08:00");
        assert_eq!(calendar.next_open_from(4.0 * 1440.0 + 1020.0), Some((MINUTES_PER_WEEK + 480) as f64), "Friday 17:00 waits for Monday");
        assert_eq!(calendar.open_minutes_between(0.0, 480.0), 0.0);
        assert_eq!(calendar.open_minutes_between(0.0, 1020.0), 540.0, "one 9-hour working day");
        assert_eq!(calendar.open_minutes_between(0.0, MINUTES_PER_WEEK as f64), 2700.0, "five 9-hour days");
        assert_eq!(calendar.advance_open_minutes(480.0, 600.0), Some(1980.0), "Monday 08:00 plus 10 hours is Tuesday 09:00");
        assert_eq!(calendar.advance_open_minutes(4.0 * 1440.0 + 960.0, 600.0), Some((MINUTES_PER_WEEK + 1020) as f64), "Friday 16:00 plus 10 hours ends Monday 17:00");
    }

    #[test]
    fn multiple_ranges_days_and_merged_overlaps_are_read() {
        let calendar = Calendar::parse("Mo-Fr 08:00-12:00,13:00-17:00; Sa 09:00-12:00").unwrap();
        assert!(calendar.is_open_at(480.0));
        assert!(!calendar.is_open_at(720.0), "the lunch break is closed");
        assert!(calendar.is_open_at(780.0));
        assert!(calendar.is_open_at(5.0 * 1440.0 + 540.0), "Saturday 09:00 is open");
        assert_eq!(calendar.open_minutes_between(480.0, 1020.0), 480.0, "two 4-hour ranges with a closed lunch break");
        let merged = Calendar::parse("Mo 08:00-12:00,11:00-13:00").unwrap();
        assert_eq!(merged.intervals(), &[(480, 780)]);
        let wrapped = Calendar::parse("Fr-Mo 08:00-09:00").unwrap();
        assert_eq!(wrapped.intervals().len(), 4);
        assert!(wrapped.is_open_at(6.0 * 1440.0 + 480.0), "Sunday is included by the wrapping day range");
        let full = Calendar::parse("Mo-Su 00:00-24:00").unwrap();
        assert_eq!(full.open_minutes_between(0.0, 1440.0), 1440.0);
    }

    #[test]
    fn daily_monthly_yearly_and_holiday_clauses_use_the_start_date() {
        let daily = Calendar::parse("Daily 09:00-12:00").unwrap();
        assert_eq!(daily.open_minutes_between(0.0, 3.0 * 1440.0), 540.0, "3 hours every day for 3 days");
        let monthly = Calendar::parse("Monthly 1,15 09:00-17:00").unwrap();
        // Default start Monday 2024-01-01 00:00; the 1st and 15th are open for 8 hours each.
        assert!(monthly.is_open_at(9.0 * 60.0), "2024-01-01 09:00");
        assert!(!monthly.is_open_at(2.0 * 1440.0 + 9.0 * 60.0), "2024-01-03 is not a monthly day");
        assert_eq!(monthly.open_minutes_between(0.0, 31.0 * 1440.0), 960.0, "two 8-hour days in January");
        let yearly = Calendar::parse("Yearly 01-01,12-25 00:00-24:00").unwrap();
        assert!(yearly.is_open_at(0.0), "2024-01-01 is open all day");
        assert!(!yearly.is_open_at(1440.0), "2024-01-02 is closed");
        let holidays = Calendar::parse("Mo-Fr 08:00-17:00; Holidays 2024-01-01, 12-25").unwrap();
        assert!(!holidays.is_open_at(480.0), "Monday 2024-01-01 is a holiday");
        assert_eq!(holidays.next_open_from(0.0), Some(1440.0 + 480.0), "the next open is Tuesday 08:00");
        let start = SimulationStart::parse("2024-01-02 10:00").unwrap();
        assert!(holidays.is_open_at_from(start, 0.0), "Tuesday 2024-01-02 10:00 is open");
        assert!(!holidays.is_open_at_from(start, 14.0 * 60.0), "Wednesday 00:00 is closed");
        assert!(holidays.is_open_at_from(start, 23.0 * 60.0), "Wednesday 09:00 is open");
        assert_eq!(SimulationStart::parse("2024-01-01 00:00").unwrap(), SimulationStart::default());
        assert!(SimulationStart::parse("2024-02-30 00:00").is_err());
        assert!(SimulationStart::parse("2024-01-01 24:00").is_err());
    }

    #[test]
    fn bad_calendar_text_is_a_plain_error() {
        for bad in [
            "",
            "   ",
            "Mo-Fr",
            "Xx 08:00-17:00",
            "Mo-Fr 8-17",
            "Mo-Fr 08:00",
            "Mo-Fr 17:00-08:00",
            "Mo-Fr 08:00-08:00",
            "Mo-Fr 24:00-25:00",
            "Mo-Fr 08:60-17:00",
            "Mo-Fr 08:00-24:30",
            "Monthly 0 08:00-17:00",
            "Monthly 32 08:00-17:00",
            "Monthly 5-1 08:00-17:00",
            "Yearly 13-01 08:00-17:00",
            "Yearly 02-30 08:00-17:00",
            "Holidays 2024-02-30",
            "Holidays 12-32",
            "Holidays",
            "Daily",
        ] {
            assert!(Calendar::parse(bad).is_err(), "\"{bad}\" should be refused");
        }
    }
}
