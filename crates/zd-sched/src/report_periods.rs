//! The periods a report is by (decision 0138): its own, apart from the scenario's reporting periods, as a report goes to
//! people who read months, quarters and years. A year starts in January or July, and is named by the year it ends in.

use chrono::{Datelike, Duration, NaiveDate};

use crate::calendar::Timeline;
use crate::periods::{Grain, PeriodEdges, ReportingRow, period_edges, usual_row};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The months a report by months then quarters has before its quarters start.
const MONTHS_FIRST: usize = 12;

/// What a report is by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReportBy {
    Months,
    Quarters,
    Years,
    /// Months for the first year, on to the end of the quarter the twelfth is in so that no quarter is a short one, then quarters.
    #[default]
    MonthsThenQuarters,
    /// The scenario's shifts for as far as it's reported by them, then months to the end.
    Shifts,
    Days,
    Weeks,
}

impl ReportBy {
    pub const ALL: [ReportBy; 7] = [ReportBy::Months, ReportBy::Quarters, ReportBy::Years, ReportBy::MonthsThenQuarters, ReportBy::Shifts, ReportBy::Days, ReportBy::Weeks];

    /// The shift, day or week a report starts by, where it does.
    pub fn short(self) -> Option<Grain> {
        match self {
            ReportBy::Shifts => Some(Grain::Shift),
            ReportBy::Days => Some(Grain::Day),
            ReportBy::Weeks => Some(Grain::Week),
            _ => None,
        }
    }

    /// As a report's row says it.
    pub fn words(self) -> &'static str {
        match self {
            ReportBy::Months => "months",
            ReportBy::Quarters => "quarters",
            ReportBy::Years => "years",
            ReportBy::MonthsThenQuarters => "months then quarters",
            ReportBy::Shifts => "shifts then months",
            ReportBy::Days => "days then months",
            ReportBy::Weeks => "weeks then months",
        }
    }

    /// Read from a planner's words, any case, one or many; empty is the usual.
    pub fn read(words: &str) -> Option<ReportBy> {
        let w = words.trim().to_lowercase();
        Some(match w.as_str() {
            "" => ReportBy::default(),
            // Before 0154 a scenario's reporting periods were one list, and a report could be by it.
            "month" | "reporting" | "reporting periods" => ReportBy::Months,
            "quarter" => ReportBy::Quarters,
            "year" => ReportBy::Years,
            "shift" | "shifts" => ReportBy::Shifts,
            "day" | "days" => ReportBy::Days,
            "week" | "weeks" => ReportBy::Weeks,
            w => return ReportBy::ALL.into_iter().find(|b| b.words() == w),
        })
    }
}

/// The month a report's year starts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YearStart {
    January,
    #[default]
    July,
}

impl YearStart {
    pub fn words(self) -> &'static str {
        match self {
            YearStart::January => "January",
            YearStart::July => "July",
        }
    }

    /// Read from a planner's words, any case, `Jul` for July; empty is the usual.
    pub fn read(words: &str) -> Option<YearStart> {
        match words.trim().to_lowercase().as_str() {
            "" => Some(YearStart::default()),
            "january" | "jan" => Some(YearStart::January),
            "july" | "jul" => Some(YearStart::July),
            _ => None,
        }
    }

    /// The first day of the year a day is in.
    fn first_of(self, d: NaiveDate) -> NaiveDate {
        match self {
            YearStart::January => first(d.year(), 1),
            YearStart::July => first(if d.month() >= 7 { d.year() } else { d.year() - 1 }, 7),
        }
    }

    /// The name of the year a day is in: `2028`, or `FY28` for July 2027 to June 2028.
    pub fn year(self, d: NaiveDate) -> String {
        match self {
            YearStart::January => d.year().to_string(),
            YearStart::July => format!("FY{:02}", (self.first_of(d).year() + 1).rem_euclid(100)),
        }
    }

    /// `Q1 FY28` for July to September 2027, `Q3 2027` where years start in January.
    fn quarter(self, d: NaiveDate) -> String {
        let into = match self {
            YearStart::January => d.month0(),
            YearStart::July => (d.month0() + 6) % 12,
        };
        format!("Q{} {}", into / 3 + 1, self.year(d))
    }
}

fn first(year: i32, month: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, 1).expect("the first of a month")
}

fn months_on(d: NaiveDate, n: u32) -> NaiveDate {
    d.checked_add_months(chrono::Months::new(n)).expect("a date in range")
}

/// Whether a quarter starts on a day: January, April, July or October, whichever month the year starts in.
fn starts_a_quarter(d: NaiveDate) -> bool {
    d.day() == 1 && d.month0().is_multiple_of(3)
}

/// The periods a report cuts a schedule into, from its start to its end `end` clock hours in, whole periods but for the first,
/// which starts when the schedule does. `reporting` is the scenario's
/// own, for how long its shifts, days or weeks are and how far they run.
pub fn report_edges(by: ReportBy, year: YearStart, reporting: &[ReportingRow], line: &Timeline, end: f64) -> PeriodEdges {
    if let Some(grain) = by.short() {
        let row = reporting.iter().find(|r| r.grain == grain).copied().unwrap_or_else(|| usual_row(grain));
        return period_edges(&[row, usual_row(Grain::Month)], line, end);
    }
    let mut out = PeriodEdges::default();
    let mut from = line.start;
    while out.edges.is_empty() || line.hours_at(from) < end {
        let month = first(from.year(), from.month());
        let months = by == ReportBy::MonthsThenQuarters && (out.edges.len() < MONTHS_FIRST || !starts_a_quarter(from));
        let (next, label) = match by {
            ReportBy::Months => (months_on(month, 1), month_name(from)),
            _ if months => (months_on(month, 1), month_name(from)),
            ReportBy::Years => (months_on(year.first_of(from), 12), year.year(from)),
            _ => (months_on(month, 3 - from.month0() % 3), year.quarter(from)),
        };
        out.edges.push(line.hours_at(from));
        out.ends.push(line.hours_at(next));
        out.labels.push(label);
        out.from.push(from.to_string());
        out.to.push((next - Duration::days(1)).to_string());
        from = next;
    }
    out
}

/// `Jul 27`.
fn month_name(d: NaiveDate) -> String {
    format!("{} {:02}", MONTHS[d.month0() as usize], d.year().rem_euclid(100))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::tests::day;

    fn cut(by: ReportBy, year: YearStart, start: NaiveDate, days: f64) -> PeriodEdges {
        report_edges(by, year, &[], &Timeline { start }, days * 24.0)
    }

    #[test]
    fn a_july_year_is_named_by_the_year_it_ends_in_and_its_first_quarter_is_july_to_september() {
        // 30 January 2027 to 17 October 2028.
        let days = (day(2028, 10, 17) - day(2027, 1, 30)).num_days() as f64;
        let y = cut(ReportBy::Years, YearStart::July, day(2027, 1, 30), days);
        assert_eq!(y.labels, ["FY27", "FY28", "FY29"]);
        assert_eq!(y.from, ["2027-01-30", "2027-07-01", "2028-07-01"]);
        assert_eq!(y.to, ["2027-06-30", "2028-06-30", "2029-06-30"]);
        assert_eq!(y.edges, [0.0, 152.0 * 24.0, (152.0 + 366.0) * 24.0], "152 days to 1 July, then a year with 29 February in it");
        let j = cut(ReportBy::Years, YearStart::January, day(2027, 1, 30), days);
        assert_eq!((j.labels, j.to), (vec!["2027".to_string(), "2028".into()], vec!["2027-12-31".to_string(), "2028-12-31".into()]));
        let q = cut(ReportBy::Quarters, YearStart::July, day(2027, 1, 30), days);
        assert_eq!(q.labels, ["Q3 FY27", "Q4 FY27", "Q1 FY28", "Q2 FY28", "Q3 FY28", "Q4 FY28", "Q1 FY29", "Q2 FY29"]);
        assert_eq!(cut(ReportBy::Quarters, YearStart::January, day(2027, 1, 30), days).labels[..3], ["Q1 2027", "Q2 2027", "Q3 2027"]);
        assert_eq!(YearStart::July.year(day(2099, 12, 1)), "FY00");
    }

    #[test]
    fn months_run_on_to_the_end_of_a_quarter_so_no_quarter_after_them_is_a_short_one() {
        let of = |start: NaiveDate| cut(ReportBy::MonthsThenQuarters, YearStart::January, start, 800.0);
        let jan = of(day(2027, 1, 1));
        assert_eq!((jan.labels[11].as_str(), jan.labels[12].as_str(), jan.from[12].as_str()), ("Dec 27", "Q1 2028", "2028-01-01"), "twelve months, then quarters");
        // Twelve months from 10 February end with January, a month into a quarter: February and March stay months.
        let feb = of(day(2027, 2, 10));
        assert_eq!(feb.labels[11..15], ["Jan 28", "Feb 28", "Mar 28", "Q2 2028"]);
        for p in [&jan, &feb] {
            assert!(p.ends.iter().zip(&p.edges[1..]).all(|(a, b)| a == b), "each starts where the last ended");
        }
    }

    #[test]
    fn a_schedule_done_as_a_period_ends_has_none_after_it() {
        assert_eq!(cut(ReportBy::Months, YearStart::July, day(2027, 1, 1), 31.0).labels, ["Jan 27"]);
        assert_eq!(cut(ReportBy::Months, YearStart::July, day(2027, 1, 1), 31.1).labels, ["Jan 27", "Feb 27"]);
        assert_eq!(cut(ReportBy::Months, YearStart::July, day(2027, 1, 1), 0.0).labels, ["Jan 27"]);
    }

    #[test]
    fn a_report_by_days_has_as_many_as_the_scenario_then_months_to_the_end() {
        use crate::periods::Until;
        let line = Timeline { start: day(2027, 1, 30) };
        let of = |reporting: &[ReportingRow]| report_edges(ReportBy::Days, YearStart::July, reporting, &line, 90.0 * 24.0);
        // Four days to 3 February, then the rest of February, March and April.
        let four = of(&[ReportingRow { to: Some(Until::Date(day(2027, 2, 3))), ..usual_row(Grain::Day) }]);
        assert_eq!(four.labels, ["2027-01-30", "2027-01-31", "2027-02-01", "2027-02-02", "2027-02", "2027-03", "2027-04"]);
        assert_eq!(four.from[4], "2027-02-03");
        // One with no days of its own has the usual: six months of them, more than this run.
        assert_eq!(of(&[]).labels.len(), 90);
        assert_eq!((ReportBy::read("reporting periods"), ReportBy::read("Days")), (Some(ReportBy::Months), Some(ReportBy::Days)));
    }

    #[test]
    fn what_a_report_is_by_reads_back_as_it_s_written() {
        for by in ReportBy::ALL {
            assert_eq!(ReportBy::read(&by.words().to_uppercase()), Some(by));
        }
        assert_eq!((ReportBy::read(""), ReportBy::read("fortnight"), YearStart::read("Jul"), YearStart::read("June")), (Some(ReportBy::MonthsThenQuarters), None, Some(YearStart::July), None));
    }
}
