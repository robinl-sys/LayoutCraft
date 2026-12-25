//! Weekly availability calendars for Level 4 resource analysis (docs/79-simulation.md, docs/100-simulation-calendars.md).
//!
//! A calendar is a repeating weekly pattern in simulated minutes: minute 0 is Monday 00:00, a day has 1440 minutes and a week 10080.
//! Text is a list of clauses separated by `;`; each clause has days and time ranges, for example `Mo-Fr 08:00-17:00` or
//! `Mo-Fr 08:00-12:00,13:00-17:00; Sa 09:00-12:00`. A day list has day names or ranges (`Mo`, `Mo-Fr`, `Fr-Mo` wraps around the week);
//! a time range is `HH:MM-HH:MM` within one day, the start included and the end excluded, with `24:00` allowed as an end. There is no
//! start date, holiday or monthly pattern in this version.

/// Minutes in one day.
pub const MINUTES_PER_DAY: u32 = 1440;
/// Minutes in one week.
pub const MINUTES_PER_WEEK: u32 = 10080;

/// The open periods of an always-available resource (24/7), the whole week.
pub(crate) const FULL_WEEK: [(u32, u32); 1] = [(0, MINUTES_PER_WEEK)];

/// A repeating weekly availability calendar, with its open intervals in minutes from Monday 00:00.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calendar {
    text: String,
    intervals: Vec<(u32, u32)>,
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

impl Calendar {
    /// Parses a weekly availability text, keeping the text for display and the sorted open intervals of the week.
    pub fn parse(text: &str) -> Result<Self, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err("the calendar is empty; write days and times like Mo-Fr 08:00-17:00".to_string());
        }
        let mut intervals: Vec<(u32, u32)> = Vec::new();
        for clause in trimmed.split(';').map(str::trim).filter(|clause| !clause.is_empty()) {
            let mut parts = clause.split_whitespace();
            let days_text = parts.next().ok_or_else(|| format!("the calendar clause \"{clause}\" has no days"))?;
            let times_text = clause[days_text.len()..].trim();
            if times_text.is_empty() {
                return Err(format!("the calendar clause \"{clause}\" has no time ranges"));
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
            let mut ranges: Vec<(u32, u32)> = Vec::new();
            for range_text in times_text.split(',').map(str::trim).filter(|range| !range.is_empty()) {
                let (start_text, end_text) = range_text
                    .split_once('-')
                    .ok_or_else(|| format!("the time range \"{range_text}\" is not HH:MM-HH:MM"))?;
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
            for day in &days {
                for &(start, end) in &ranges {
                    intervals.push((day * MINUTES_PER_DAY + start, day * MINUTES_PER_DAY + end));
                }
            }
        }
        if intervals.is_empty() {
            return Err("the calendar has no open time".to_string());
        }
        intervals.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::new();
        for (start, end) in intervals {
            match merged.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => merged.push((start, end)),
            }
        }
        if merged.is_empty() {
            return Err("the calendar has no open time".to_string());
        }
        Ok(Self { text: trimmed.to_string(), intervals: merged })
    }

    /// The trimmed text the calendar was parsed from.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sorted, non-overlapping open intervals of one week, in minutes from Monday 00:00 (start included, end excluded).
    pub fn intervals(&self) -> &[(u32, u32)] {
        &self.intervals
    }

    /// Whether the calendar is open at a simulated time, in minutes from Monday 00:00.
    pub fn is_open_at(&self, minute: f64) -> bool {
        is_open_in(&self.intervals, minute)
    }

    /// The earliest time at or after `minute` at which the calendar is open; None for an empty calendar.
    pub fn next_open_from(&self, minute: f64) -> Option<f64> {
        next_open_in(&self.intervals, minute)
    }

    /// Open minutes between `start` and `end` (the two times in simulated minutes).
    pub fn open_minutes_between(&self, start: f64, end: f64) -> f64 {
        open_minutes_between_in(&self.intervals, start, end)
    }

    /// The time at which `work` open minutes starting at `start` are finished, skipping closed periods; None for an empty calendar.
    pub fn advance_open_minutes(&self, start: f64, work: f64) -> Option<f64> {
        advance_open_minutes_in(&self.intervals, start, work)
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
    out.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::new();
    for (start, end) in out {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

pub(crate) fn is_open_in(intervals: &[(u32, u32)], minute: f64) -> bool {
    let position = minute.rem_euclid(MINUTES_PER_WEEK as f64);
    intervals.iter().any(|&(start, end)| position >= start as f64 && position < end as f64)
}

pub(crate) fn next_open_in(intervals: &[(u32, u32)], minute: f64) -> Option<f64> {
    if intervals.is_empty() {
        return None;
    }
    let week_start = minute - minute.rem_euclid(MINUTES_PER_WEEK as f64);
    let position = minute - week_start;
    for &(start, end) in intervals {
        if position >= start as f64 && position < end as f64 {
            return Some(minute);
        }
        if position < start as f64 {
            return Some(week_start + start as f64);
        }
    }
    Some(week_start + MINUTES_PER_WEEK as f64 + intervals[0].0 as f64)
}

pub(crate) fn open_minutes_between_in(intervals: &[(u32, u32)], start: f64, end: f64) -> f64 {
    if intervals.is_empty() || end <= start {
        return 0.0;
    }
    let mut total = 0.0;
    let mut time = start;
    while time < end {
        let week_start = (time / MINUTES_PER_WEEK as f64).floor() * MINUTES_PER_WEEK as f64;
        let position = time - week_start;
        if let Some(&(_, interval_end)) = intervals.iter().find(|&&(s, e)| position >= s as f64 && position < e as f64) {
            let segment_end = (week_start + interval_end as f64).min(end);
            total += (segment_end - time).max(0.0);
            time = segment_end;
        } else if let Some(&(next_start, _)) = intervals.iter().find(|&&(s, _)| s as f64 > position) {
            time = week_start + next_start as f64;
        } else {
            time = week_start + MINUTES_PER_WEEK as f64 + intervals[0].0 as f64;
        }
        if time <= start && end > start {
            // Progress is always forward; this guards a pathological floating value.
            break;
        }
    }
    total
}

pub(crate) fn advance_open_minutes_in(intervals: &[(u32, u32)], start: f64, work: f64) -> Option<f64> {
    if intervals.is_empty() {
        return None;
    }
    if work <= 0.0 {
        return Some(start);
    }
    let mut remaining = work;
    let mut time = start;
    loop {
        let week_start = (time / MINUTES_PER_WEEK as f64).floor() * MINUTES_PER_WEEK as f64;
        let position = time - week_start;
        if let Some(&(_, interval_end)) = intervals.iter().find(|&&(s, e)| position >= s as f64 && position < e as f64) {
            let available = interval_end as f64 - position;
            if remaining <= available {
                return Some(time + remaining);
            }
            remaining -= available;
            time = week_start + interval_end as f64;
        } else if let Some(&(next_start, _)) = intervals.iter().find(|&&(s, _)| s as f64 > position) {
            time = week_start + next_start as f64;
        } else {
            time = week_start + MINUTES_PER_WEEK as f64 + intervals[0].0 as f64;
        }
    }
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
        ] {
            assert!(Calendar::parse(bad).is_err(), "\"{bad}\" should be refused");
        }
    }
}
