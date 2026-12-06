//! Operating hours and dates. A schedule runs in operating hours from its start (the first calendar row's date at
//! midnight); the calendar says how many hours each day holds, and a [`Clock`] turns an hour into a date and time, a
//! day's hours spread evenly over its 24 (half a 20-hour day done is noon). A day of no hours is passed over.

use chrono::{Duration, NaiveDate, NaiveDateTime};

/// Operating hours a day, each from its date until the next row's.
#[derive(Debug, Clone, PartialEq)]
pub struct Calendar {
    rows: Vec<(NaiveDate, f64)>,
}

impl Calendar {
    /// Rows in date order, hours from 0 to 24.
    pub fn new(rows: Vec<(NaiveDate, f64)>) -> Result<Calendar, String> {
        if rows.is_empty() {
            return Err("the calendar has no rows: its first row is the schedule's start".into());
        }
        for w in rows.windows(2) {
            if w[1].0 <= w[0].0 {
                return Err(format!("the calendar's {} isn't after {}", w[1].0, w[0].0));
            }
        }
        if let Some((d, h)) = rows.iter().find(|(_, h)| !(0.0..=24.0).contains(h)) {
            return Err(format!("the calendar from {d} has {h} hours a day, not 0 to 24"));
        }
        Ok(Calendar { rows })
    }

    /// The schedule's first day.
    pub fn start(&self) -> NaiveDate {
        self.rows[0].0
    }

    /// The hours on a day.
    pub fn hours_on(&self, day: NaiveDate) -> f64 {
        let at = self.rows.partition_point(|(d, _)| *d <= day);
        if at == 0 { 0.0 } else { self.rows[at - 1].1 }
    }

    /// The days from the start to the day `hours` are worked, each day's hours, as a [`Clock`]; refused when the
    /// calendar ends with no hours before then.
    pub fn clock(&self, hours: f64) -> Result<Clock, String> {
        let (last_from, last_hours) = *self.rows.last().expect("a calendar has a row");
        let mut clock = Clock { start: self.start(), cum: Vec::new(), hours: Vec::new() };
        let mut day = self.start();
        let mut total = 0.0;
        loop {
            let h = self.hours_on(day);
            clock.cum.push(total);
            clock.hours.push(h);
            total += h;
            if total >= hours && h > 0.0 {
                break;
            }
            if day >= last_from && last_hours <= 0.0 {
                return Err(format!("the calendar ends from {last_from} with no hours, {:.1} hours short of the work", hours - total));
            }
            day = day.succ_opt().ok_or("the calendar runs past the last date")?;
        }
        Ok(clock)
    }
}

/// Days from a start with the operating hours at the start of each and on each.
#[derive(Debug, Clone, PartialEq)]
pub struct Clock {
    start: NaiveDate,
    cum: Vec<f64>,
    hours: Vec<f64>,
}

impl Clock {
    /// The date and time `h` operating hours from the start: the last day starting at or before it, the hours into it
    /// spread over the day. Past the last day it's the last day's end.
    pub fn at(&self, h: f64) -> NaiveDateTime {
        let i = self.cum.partition_point(|c| *c <= h).max(1) - 1;
        let into = if self.hours[i] > 0.0 { ((h - self.cum[i]) / self.hours[i]).clamp(0.0, 1.0) } else { 0.0 };
        let midnight = (self.start + Duration::days(i as i64)).and_hms_opt(0, 0, 0).expect("midnight");
        midnight + Duration::milliseconds((into * 86_400_000.0).round() as i64)
    }

    /// The operating hours from the start to a day's midnight: 0 before the start, the clock's whole past its end.
    pub fn hours_at(&self, day: NaiveDate) -> f64 {
        let i = (day - self.start).num_days();
        if i <= 0 {
            0.0
        } else if (i as usize) < self.cum.len() {
            self.cum[i as usize]
        } else {
            self.end_hours()
        }
    }

    /// The hours to the end of the last day.
    pub fn end_hours(&self) -> f64 {
        self.cum.last().copied().unwrap_or(0.0) + self.hours.last().copied().unwrap_or(0.0)
    }

    pub fn start(&self) -> NaiveDate {
        self.start
    }

    /// The last day.
    pub fn last_day(&self) -> NaiveDate {
        self.start + Duration::days(self.cum.len().saturating_sub(1) as i64)
    }
}

/// A date and time as a planner reads it, to the minute: `2027-01-30 14:30`.
pub fn when(t: NaiveDateTime) -> String {
    t.format("%Y-%m-%d %H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn hours_turn_into_dates_with_a_day_s_hours_spread_over_it() {
        let cal = Calendar::new(vec![(day(2027, 1, 30), 17.5), (day(2027, 2, 2), 0.0), (day(2027, 2, 3), 20.0)]).unwrap();
        let clock = cal.clock(100.0).unwrap();
        assert_eq!(when(clock.at(0.0)), "2027-01-30 00:00");
        assert_eq!(when(clock.at(8.75)), "2027-01-30 12:00", "half a 17.5-hour day is noon");
        assert_eq!(when(clock.at(35.0)), "2027-02-01 00:00");
        // Feb 2 has no hours: the 52.5th hour ends Feb 1, and the next hour is on Feb 3.
        assert_eq!(when(clock.at(62.5)), "2027-02-03 12:00");
        assert_eq!(clock.hours_at(day(2027, 2, 1)), 35.0);
        assert_eq!(clock.hours_at(day(2027, 2, 3)), 52.5);
        assert_eq!(clock.hours_at(day(2026, 12, 1)), 0.0);
        assert_eq!(clock.last_day(), day(2027, 2, 5), "52.5 + 20 + 20 + 20 reaches 100 on Feb 5");
    }

    #[test]
    fn a_calendar_that_ends_with_no_hours_is_refused_when_the_work_runs_past_it() {
        let cal = Calendar::new(vec![(day(2027, 1, 1), 10.0), (day(2027, 1, 3), 0.0)]).unwrap();
        assert!(cal.clock(20.0).is_ok());
        assert!(cal.clock(25.0).unwrap_err().contains("5.0 hours short"));
        assert!(Calendar::new(vec![(day(2027, 1, 1), 25.0)]).unwrap_err().contains("not 0 to 24"));
    }
}
