//! Calendars, downtime and each unit's clock (decision 0120, decision 5).
//!
//! A schedule runs in clock hours from its start (its first day at midnight). A calendar gives each day's rostered hours,
//! availability and utilisation; downtime takes hours off a calendar, a class or a unit; a unit works only between the
//! day it arrives and the day it leaves, both in. A unit's operating hours on a day are (rostered − downtime) ×
//! availability × utilisation × count (the unit's own, times its calendar's that day), spread evenly over the day's 24
//! hours, so a task's finish is when its unit has worked the
//! task's operating hours from its start. A [`Timeline`] turns a clock hour into a date and time.

use chrono::{Duration, NaiveDate, NaiveDateTime};

/// A calendar's row: from its date to the next row's.
#[derive(Debug, Clone, PartialEq)]
pub struct CalendarRow {
    pub from: NaiveDate,
    /// Rostered hours a day, 0 to 24.
    pub hours: f64,
    /// Availability and utilisation as fractions, 0 to 1.
    pub availability: f64,
    pub utilisation: f64,
    /// A factor on the hours of each unit on the calendar from this date, 0 or more: 2 works a unit as two machines
    /// would, 0.5 half as long, 0 not at all.
    pub count: f64,
}

/// A named calendar: its rows in date order, the last holding on.
#[derive(Debug, Clone, PartialEq)]
pub struct Calendar {
    pub name: String,
    rows: Vec<CalendarRow>,
}

impl Calendar {
    /// Rows in date order, hours from 0 to 24, availability and utilisation from 0 to 1.
    pub fn new(name: &str, rows: Vec<CalendarRow>) -> Result<Calendar, String> {
        let called = if name.is_empty() { "the calendar".to_string() } else { format!("the calendar {name}") };
        if rows.is_empty() {
            return Err(format!("{called} has no rows"));
        }
        for w in rows.windows(2) {
            if w[1].from <= w[0].from {
                return Err(format!("{called}: {} isn't after {}", w[1].from, w[0].from));
            }
        }
        for r in &rows {
            if !(0.0..=24.0).contains(&r.hours) {
                return Err(format!("{called} from {} has {} hours a day, not 0 to 24", r.from, r.hours));
            }
            if !(0.0..=1.0).contains(&r.availability) || !(0.0..=1.0).contains(&r.utilisation) {
                return Err(format!("{called} from {}: availability and utilisation are 0 to 100 %", r.from));
            }
            if !(r.count.is_finite() && r.count >= 0.0) {
                return Err(format!("{called} from {}: count is {}, 0 or more", r.from, r.count));
            }
        }
        Ok(Calendar { name: name.to_string(), rows })
    }

    /// Its first day.
    pub fn start(&self) -> NaiveDate {
        self.rows[0].from
    }

    pub fn rows(&self) -> &[CalendarRow] {
        &self.rows
    }

    /// The row a day falls under; none before the first.
    pub fn row_on(&self, day: NaiveDate) -> Option<&CalendarRow> {
        let at = self.rows.partition_point(|r| r.from <= day);
        (at > 0).then(|| &self.rows[at - 1])
    }

    fn last_from(&self) -> NaiveDate {
        self.rows.last().expect("a calendar has a row").from
    }
}

/// Time lost: to a calendar, a class or a unit by name, from and to a day (both in), some hours a day or the whole day.
#[derive(Debug, Clone, PartialEq)]
pub struct Downtime {
    pub who: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Hours lost a day; none is the whole day.
    pub hours: Option<f64>,
    pub reason: String,
}

/// A unit's hours on a day, or added over days: rostered while it's on site, lost to downtime, available and operating.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DayHours {
    pub rostered: f64,
    pub lost: f64,
    pub available: f64,
    pub operating: f64,
}

impl DayHours {
    fn scaled(self, k: f64) -> DayHours {
        DayHours { rostered: self.rostered * k, lost: self.lost * k, available: self.available * k, operating: self.operating * k }
    }

    fn add(&mut self, o: DayHours) {
        self.rostered += o.rostered;
        self.lost += o.lost;
        self.available += o.available;
        self.operating += o.operating;
    }
}

/// A unit's clock: operating hours against clock hours from the schedule's start.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitClock {
    /// Each day from the start to the day after which nothing changes, worked out; every day after is as the last.
    days: Vec<DayHours>,
    /// Operating hours at each day's start.
    cum: Vec<f64>,
}

impl UnitClock {
    /// A unit's clock from the schedule's first day: its calendar, the downtime that's its own (of its calendar, class
    /// or name: the caller picks), the days it arrives and leaves, and its own count, a factor on its hours as its
    /// calendar's count is (each day's hours are machine hours: rostered, lost, available and operating all times both).
    pub fn new(start: NaiveDate, calendar: &Calendar, downtime: &[&Downtime], arrives: Option<NaiveDate>, leaves: Option<NaiveDate>, count: f64) -> UnitClock {
        UnitClock::over(start, calendar, downtime, arrives, leaves, None, |_| count)
    }

    /// A clock whose count changes by date, as a truck fleet's does (0136): each count from its day on, in date order,
    /// and none before the first.
    pub fn counted(start: NaiveDate, calendar: &Calendar, downtime: &[&Downtime], counts: &[(NaiveDate, f64)]) -> UnitClock {
        UnitClock::over(start, calendar, downtime, None, None, counts.last().map(|c| c.0), |day| {
            let at = counts.partition_point(|c| c.0 <= day);
            if at > 0 { counts[at - 1].1 } else { 0.0 }
        })
    }

    fn over(start: NaiveDate, calendar: &Calendar, downtime: &[&Downtime], arrives: Option<NaiveDate>, leaves: Option<NaiveDate>, changes: Option<NaiveDate>, count: impl Fn(NaiveDate) -> f64) -> UnitClock {
        // Past the last of these nothing changes, so each day after is as the last worked out.
        let mut settled = calendar.last_from();
        if let Some(c) = changes {
            settled = settled.max(c);
        }
        for d in downtime {
            settled = settled.max(d.to + Duration::days(1));
        }
        if let Some(a) = arrives {
            settled = settled.max(a);
        }
        if let Some(l) = leaves {
            settled = settled.max(l + Duration::days(1));
        }
        let n = (settled - start).num_days().max(0) as usize + 1;
        let mut days = Vec::with_capacity(n);
        let mut cum = Vec::with_capacity(n);
        let mut total = 0.0;
        for i in 0..n {
            let day = start + Duration::days(i as i64);
            let on_site = arrives.is_none_or(|a| day >= a) && leaves.is_none_or(|l| day <= l);
            let h = match calendar.row_on(day) {
                Some(r) if on_site => {
                    let lost: f64 = downtime.iter().filter(|d| d.from <= day && day <= d.to).map(|d| d.hours.unwrap_or(r.hours)).sum::<f64>().min(r.hours);
                    let available = (r.hours - lost) * r.availability;
                    DayHours { rostered: r.hours, lost, available, operating: available * r.utilisation }.scaled(r.count * count(day))
                }
                _ => DayHours::default(),
            };
            cum.push(total);
            total += h.operating;
            days.push(h);
        }
        UnitClock { days, cum }
    }

    /// Its operating hours a day as runs, `(first day, days, operating hours each)`, the last run going on for ever: what
    /// a run keeps with its output (decision 0130, S3), so the output is cut into periods later exactly as the run's
    /// clock counted, whatever the calendars say by then.
    pub fn operating_runs(&self) -> Vec<(usize, usize, f64)> {
        let mut runs: Vec<(usize, usize, f64)> = Vec::new();
        for (d, h) in self.days.iter().enumerate() {
            match runs.last_mut() {
                Some(run) if run.2 == h.operating => run.1 += 1,
                _ => runs.push((d, 1, h.operating)),
            }
        }
        runs
    }

    /// The clock of `n` machines on the hours of this one.
    pub(crate) fn times(&self, n: f64) -> UnitClock {
        let days: Vec<DayHours> = self.days.iter().map(|d| d.scaled(n)).collect();
        let mut total = 0.0;
        let mut cum = Vec::with_capacity(days.len());
        for d in &days {
            cum.push(total);
            total += d.operating;
        }
        UnitClock { days, cum }
    }

    /// A clock from its operating runs, as [`UnitClock::operating_runs`] gave them: its operating hours to any time are
    /// the first clock's, to the last bit (the days are added in the same order). Only operating hours are kept.
    pub fn from_operating_runs(runs: &[(usize, usize, f64)]) -> UnitClock {
        let mut days = Vec::new();
        for &(_, n, operating) in runs {
            days.extend(std::iter::repeat_n(DayHours { operating, ..DayHours::default() }, n));
        }
        if days.is_empty() {
            days.push(DayHours::default());
        }
        let mut cum = Vec::with_capacity(days.len());
        let mut total = 0.0;
        for h in &days {
            cum.push(total);
            total += h.operating;
        }
        UnitClock { days, cum }
    }

    fn day(&self, d: usize) -> DayHours {
        self.days.get(d).copied().unwrap_or_else(|| *self.days.last().expect("a clock has a day"))
    }

    fn end(&self) -> f64 {
        self.cum.last().copied().unwrap_or(0.0) + self.days.last().map_or(0.0, |d| d.operating)
    }

    /// Its operating hours a clock hour at `t`: its day's, spread over the 24.
    pub fn an_hour_at(&self, t: f64) -> f64 {
        self.day((t.max(0.0) / 24.0).floor() as usize).operating / 24.0
    }

    /// For each day worked out, the clock hour its operating hours next change at; none where they never do again, as on
    /// every day past the last.
    pub(crate) fn changes(&self) -> Vec<Option<f64>> {
        let mut out = vec![None; self.days.len()];
        for d in (0..self.days.len().saturating_sub(1)).rev() {
            out[d] = if self.days[d + 1].operating == self.days[d].operating { out[d + 1] } else { Some(24.0 * (d + 1) as f64) };
        }
        out
    }

    /// Operating hours from the start to clock hour `t`.
    pub fn op_at(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        let d = (t / 24.0).floor() as usize;
        if d < self.days.len() {
            self.cum[d] + self.days[d].operating * (t - 24.0 * d as f64) / 24.0
        } else {
            self.end() + self.day(d).operating * (t / 24.0 - self.days.len() as f64)
        }
    }

    /// The clock hour at which `work` operating hours from `t` are done, to a billionth of an hour so that times the
    /// hand works out as equal stay equal; none when the unit's hours run out first (it leaves, or its calendar ends
    /// with no hours).
    pub fn time_after(&self, t: f64, work: f64) -> Option<f64> {
        self.time_after_exact(t, work).map(|x| ((x * 1e9).round() / 1e9).max(t))
    }

    fn time_after_exact(&self, t: f64, work: f64) -> Option<f64> {
        if work <= 0.0 {
            return Some(t);
        }
        let target = self.op_at(t) + work;
        let end = self.end();
        if target <= end + 1e-9 {
            // The first day whose end reaches the work: the days' ends rise, so a binary search finds it.
            let (mut lo, mut hi) = (0usize, self.days.len());
            while lo < hi {
                let mid = (lo + hi) / 2;
                if self.cum[mid] + self.days[mid].operating < target - 1e-12 { lo = mid + 1 } else { hi = mid }
            }
            let d = (lo..self.days.len()).find(|&d| self.days[d].operating > 0.0)?;
            let into = ((target - self.cum[d]) / self.days[d].operating).clamp(0.0, 1.0);
            return Some((24.0 * (d as f64 + into)).max(t));
        }
        let each = self.day(self.days.len()).operating;
        (each > 0.0).then(|| (24.0 * (self.days.len() as f64 + (target - end) / each)).max(t))
    }

    /// The first clock hour from `t` with operating hours: `t` itself on a working day; none if the unit never works
    /// again.
    pub fn next_working(&self, t: f64) -> Option<f64> {
        let d = (t.max(0.0) / 24.0).floor() as usize;
        if self.day(d).operating > 0.0 {
            return Some(t.max(0.0));
        }
        if let Some(n) = (d + 1..self.days.len()).find(|&n| self.days[n].operating > 0.0) {
            return Some(24.0 * n as f64);
        }
        (self.day(self.days.len()).operating > 0.0).then(|| 24.0 * self.days.len().max(d + 1) as f64)
    }

    /// The unit's hours from the start to clock hour `t`: rostered, lost, available and operating, a part day pro rata.
    pub fn hours_to(&self, t: f64) -> DayHours {
        let mut sum = DayHours::default();
        let t = t.max(0.0);
        let whole = (t / 24.0).floor() as usize;
        for d in 0..whole {
            sum.add(self.day(d));
        }
        sum.add(self.day(whole).scaled(t / 24.0 - whole as f64));
        sum
    }
}

/// The units' clocks as words, kept with a run's output (decision 0130, S3): a line a unit, its name, a tab, then its
/// operating runs as `days*hours` apart by spaces (`EX1\t1*0 400*17.5`), each number written so it reads back exactly.
pub fn clocks_words(names: &[String], clocks: &[UnitClock]) -> String {
    names
        .iter()
        .zip(clocks)
        .map(|(name, c)| {
            let runs: Vec<String> = c.operating_runs().iter().map(|(_, n, h)| format!("{n}*{h}")).collect();
            format!("{name}\t{}", runs.join(" "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The units' clocks back from [`clocks_words`], each with its name; a line that doesn't read is passed over.
pub fn clocks_from_words(words: &str) -> Vec<(String, UnitClock)> {
    words
        .lines()
        .filter_map(|line| {
            let (name, runs) = line.split_once('\t')?;
            let runs: Option<Vec<(usize, usize, f64)>> = runs
                .split_whitespace()
                .map(|r| {
                    let (n, h) = r.split_once('*')?;
                    Some((0, n.parse().ok()?, h.parse().ok()?))
                })
                .collect();
            Some((name.to_string(), UnitClock::from_operating_runs(&runs?)))
        })
        .collect()
}

/// Clock hours from a schedule's first day at midnight as dates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timeline {
    pub start: NaiveDate,
}

impl Timeline {
    /// The date and time `t` clock hours from the start, to the millisecond.
    pub fn at(&self, t: f64) -> NaiveDateTime {
        self.start.and_hms_opt(0, 0, 0).expect("midnight") + Duration::milliseconds((t * 3_600_000.0).round() as i64)
    }

    /// The clock hours from the start to a day's midnight; 0 before the start.
    pub fn hours_at(&self, day: NaiveDate) -> f64 {
        24.0 * (day - self.start).num_days().max(0) as f64
    }
}

/// A date and time as a planner reads it, to the minute: `2027-01-30 14:30`.
pub fn when(t: NaiveDateTime) -> String {
    t.format("%Y-%m-%d %H:%M").to_string()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    pub(crate) fn row(from: NaiveDate, hours: f64) -> CalendarRow {
        CalendarRow { from, hours, availability: 1.0, utilisation: 1.0, count: 1.0 }
    }

    #[test]
    fn a_day_s_hours_are_spread_over_it_and_a_day_of_none_passed_over() {
        let cal = Calendar::new("Fleet", vec![row(day(2027, 1, 30), 17.5), row(day(2027, 2, 2), 0.0), row(day(2027, 2, 3), 20.0)]).unwrap();
        let clock = UnitClock::new(day(2027, 1, 30), &cal, &[], None, None, 1.0);
        let line = Timeline { start: day(2027, 1, 30) };
        assert_eq!(clock.time_after(0.0, 8.75), Some(12.0), "half a 17.5-hour day is noon");
        assert_eq!(when(line.at(clock.time_after(0.0, 35.0).unwrap())), "2027-02-01 00:00");
        // Feb 2 has no hours: the 52.5th hour ends Feb 1, and the next ten are the first half of Feb 3.
        assert_eq!(when(line.at(clock.time_after(0.0, 62.5).unwrap())), "2027-02-03 12:00");
        assert_eq!(clock.op_at(line.hours_at(day(2027, 2, 3))), 52.5);
        assert_eq!(clock.next_working(80.0), Some(96.0), "Feb 2 (hours 72 to 96) has none");
        assert_eq!(clock.time_after(10.0, 0.0), Some(10.0));
        // Past the last row every day is 20 hours: 100 operating hours is 52.5 + 47.5, two days and 9 h into Feb 5.
        assert_eq!(when(line.at(clock.time_after(0.0, 100.0).unwrap())), "2027-02-05 09:00");
    }

    /// 22 hours a day at 90 % availability and 80 % utilisation, 15.84 operating hours. The unit arrives on 2 January and
    /// leaves after 5 January; 3 January is lost whole and 4 January loses 6 hours: 15.84 + 0 + 11.52 + 15.84 = 43.2.
    #[test]
    fn downtime_availability_and_utilisation_take_hours_off_in_that_order() {
        let cal = Calendar::new("Fleet", vec![CalendarRow { from: day(2027, 1, 1), hours: 22.0, availability: 0.9, utilisation: 0.8, count: 1.0 }]).unwrap();
        let shut = Downtime { who: "Fleet".into(), from: day(2027, 1, 3), to: day(2027, 1, 3), hours: None, reason: "Shutdown".into() };
        let wet = Downtime { who: "EX1".into(), from: day(2027, 1, 4), to: day(2027, 1, 4), hours: Some(6.0), reason: "Wet".into() };
        let clock = UnitClock::new(day(2027, 1, 1), &cal, &[&shut, &wet], Some(day(2027, 1, 2)), Some(day(2027, 1, 5)), 1.0);
        assert!((clock.op_at(120.0) - 43.2).abs() < 1e-9);
        assert!((clock.time_after(0.0, 43.2).unwrap() - 120.0).abs() < 1e-9, "the work ends as 5 January does");
        assert_eq!(clock.time_after(0.0, 43.3), None, "it leaves before more is done");
        assert_eq!(clock.next_working(0.0), Some(24.0), "it arrives on 2 January");
        let h = clock.hours_to(24.0 * 10.0);
        assert!((h.rostered - 88.0).abs() < 1e-9 && (h.lost - 28.0).abs() < 1e-9);
        assert!((h.available - 54.0).abs() < 1e-9 && (h.operating - 43.2).abs() < 1e-9);
    }

    /// 24 hours a day, the calendar counting 1, then 2 from 2 January, 0.5 from 3 January and none from 4 January:
    /// 24 + 48 + 12 = 84 operating hours, and none after. A unit counted 1.5 on it has half as many again, 126; its
    /// rostered hours are machine hours too.
    #[test]
    fn a_count_is_a_factor_on_a_unit_s_hours() {
        let counted = |from, count| CalendarRow { count, ..row(from, 24.0) };
        let cal = Calendar::new("Dig", vec![counted(day(2027, 1, 1), 1.0), counted(day(2027, 1, 2), 2.0), counted(day(2027, 1, 3), 0.5), counted(day(2027, 1, 4), 0.0)]).unwrap();
        let one = UnitClock::new(day(2027, 1, 1), &cal, &[], None, None, 1.0);
        let more = UnitClock::new(day(2027, 1, 1), &cal, &[], None, None, 1.5);
        assert_eq!((one.op_at(24.0 * 10.0), more.op_at(24.0 * 10.0)), (84.0, 126.0));
        assert_eq!(one.time_after(0.0, 48.0), Some(36.0), "24 h the first day, then 48 h a day: 24 more by noon");
        assert_eq!(one.time_after(0.0, 84.1), None, "nothing works from 4 January");
        assert_eq!(more.hours_to(24.0 * 10.0).rostered, 126.0);
        let bad = Calendar::new("Dig", vec![counted(day(2027, 1, 1), -1.0)]).unwrap_err();
        assert_eq!(bad, "the calendar Dig from 2027-01-01: count is -1, 0 or more");
    }

    #[test]
    fn a_calendar_that_ends_with_no_hours_ends_the_unit_s_work() {
        let cal = Calendar::new("", vec![row(day(2027, 1, 1), 10.0), row(day(2027, 1, 3), 0.0)]).unwrap();
        let clock = UnitClock::new(day(2027, 1, 1), &cal, &[], None, None, 1.0);
        assert_eq!(clock.time_after(0.0, 20.0), Some(48.0));
        assert_eq!(clock.time_after(0.0, 25.0), None);
        assert_eq!(clock.next_working(50.0), None);
        assert!(Calendar::new("", vec![row(day(2027, 1, 1), 25.0)]).unwrap_err().contains("not 0 to 24"));
    }

    /// A clock kept as words reads back with the same operating hours to any time, to the last bit: 17.5 h a day from
    /// 1 January, a shutdown 2-4 January and wet days losing 5 h on 5-6 January, then on for ever.
    #[test]
    fn a_clock_kept_as_words_reads_back_exactly() {
        let cal = Calendar::new("", vec![row(day(2027, 1, 1), 17.5)]).unwrap();
        let shut = Downtime { who: String::new(), from: day(2027, 1, 2), to: day(2027, 1, 4), hours: None, reason: "shut".into() };
        let wet = Downtime { who: String::new(), from: day(2027, 1, 5), to: day(2027, 1, 6), hours: Some(5.0), reason: "wet".into() };
        let clock = UnitClock::new(day(2027, 1, 1), &cal, &[&shut, &wet], None, None, 1.3);
        let words = clocks_words(&["EX 1".to_string()], std::slice::from_ref(&clock));
        assert_eq!(words.lines().count(), 1);
        let back = clocks_from_words(&words);
        assert_eq!(back[0].0, "EX 1");
        for k in 0..2_000 {
            let t = k as f64 * 0.37;
            assert_eq!(back[0].1.op_at(t).to_bits(), clock.op_at(t).to_bits(), "at {t} h");
        }
        assert_eq!(clock.operating_runs().len(), 4, "a day, the shutdown, the wet days, then on for ever");
    }
}
