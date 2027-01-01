//! Dates in a formula (the Build Plan's "Table calculations plan", TC1, `docs/decisions/0150-formulas-read-anything.md`):
//! words as a schedule writes them, `2027-05-20` or `2027-05-20 14:00`, so they sort and compare as they stand. What a
//! planner works out from two of them is here: the days between, a date so many days on, its month and its year.

use starlark::environment::GlobalsBuilder;
use starlark::values::Value;
use starlark::values::float::UnpackFloat;

const MINUTES_A_DAY: i64 = 1_440;

/// Days from 1 January 1970 to a date of the calendar, by the count of 400-year cycles (Hinnant's `days_from_civil`).
fn days_to(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y.rem_euclid(400);
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The year, month and day so many days from 1 January 1970: [`days_to`] the other way.
fn date_of(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let of_cycle = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * of_cycle + of_cycle / 4 - of_cycle / 100);
    let m = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    (of_cycle + era * 400 + i64::from(month <= 2), month, day)
}

/// A date's words as minutes from 1 January 1970, and whether they gave a time; none where they aren't a date.
pub(crate) fn minutes_of(words: &str) -> Option<(i64, bool)> {
    let words = words.trim();
    let (date, time) = match words.split_once([' ', 'T']) {
        Some((d, t)) => (d, Some(t)),
        None => (words, None),
    };
    let whole = |w: &str, digits: usize| (w.len() == digits && w.bytes().all(|b| b.is_ascii_digit())).then(|| w.parse::<i64>().ok()).flatten();
    let mut parts = date.split('-');
    let (y, m, d) = (whole(parts.next()?, 4)?, whole(parts.next()?, 2)?, whole(parts.next()?, 2)?);
    // Its own day back: 30 February isn't one.
    if parts.next().is_some() || !(1..=12).contains(&m) || d < 1 || date_of(days_to(y, m, d)) != (y, m, d) {
        return None;
    }
    let minutes = match time {
        None => 0,
        Some(t) => {
            let mut parts = t.trim().split(':');
            let (h, min) = (whole(parts.next()?, 2)?, whole(parts.next()?, 2)?);
            if !(0..24).contains(&h) || !(0..60).contains(&min) || parts.next().is_some_and(|s| whole(s, 2).is_none()) {
                return None;
            }
            h * 60 + min
        }
    };
    Some((days_to(y, m, d) * MINUTES_A_DAY + minutes, time.is_some()))
}

/// Minutes from 1 January 1970 as a date's words, with its time where asked.
fn words_of(minutes: i64, time: bool) -> String {
    let (y, m, d) = date_of(minutes.div_euclid(MINUTES_A_DAY));
    let of_day = minutes.rem_euclid(MINUTES_A_DAY);
    if time { format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", of_day / 60, of_day % 60) } else { format!("{y:04}-{m:02}-{d:02}") }
}

/// A formula's value as a date, or why it isn't one.
fn read(v: Value<'_>, what: &str) -> anyhow::Result<(i64, bool)> {
    if v.is_none() {
        anyhow::bail!("{what} has no date here (None)");
    }
    v.unpack_str().and_then(minutes_of).ok_or_else(|| anyhow::anyhow!("{what} reads a date like \"2027-01-30\" or \"2027-01-30 14:00\", not {}", v.to_repr()))
}

/// A date's words as they compare, whatever time they give, for `lookup(..., on=)`; none where they aren't a date.
pub(crate) fn read_on(v: Value<'_>) -> anyhow::Result<i64> {
    read(v, "on=").map(|(m, _)| m)
}

#[starlark::starlark_module]
pub(crate) fn date_globals(builder: &mut GlobalsBuilder) {
    /// The days from one date to another, part days where they give times; below 0 where the second is before the first.
    fn days<'v>(#[starlark(require = pos)] from: Value<'v>, #[starlark(require = pos)] to: Value<'v>) -> anyhow::Result<f64> {
        let ((a, _), (b, _)) = (read(from, "days")?, read(to, "days")?);
        Ok((b - a) as f64 / MINUTES_A_DAY as f64)
    }

    /// The date so many days on (before, for a number below 0), its time kept; part days give a time.
    fn add_days<'v>(#[starlark(require = pos)] date: Value<'v>, #[starlark(require = pos)] days: UnpackFloat) -> anyhow::Result<String> {
        let (at, timed) = read(date, "add_days")?;
        // A date four figures of year can write, either way.
        if !days.0.is_finite() || days.0.abs() > 3_000_000.0 {
            anyhow::bail!("add_days adds a number of days, not {}", days.0);
        }
        let on = at + (days.0 * MINUTES_A_DAY as f64).round() as i64;
        if !(0..=9_999).contains(&date_of(on.div_euclid(MINUTES_A_DAY)).0) {
            anyhow::bail!("add_days({}, {}) is outside the calendar's years", date.to_repr(), days.0);
        }
        Ok(words_of(on, timed || days.0.fract() != 0.0))
    }

    /// A date's month, `"2027-05"`: words that sort by date.
    fn month<'v>(#[starlark(require = pos)] date: Value<'v>) -> anyhow::Result<String> {
        Ok(words_of(read(date, "month")?.0, false)[..7].to_string())
    }

    /// A date's year, a number: 2027.
    fn year<'v>(#[starlark(require = pos)] date: Value<'v>) -> anyhow::Result<i32> {
        Ok(date_of(read(date, "year")?.0.div_euclid(MINUTES_A_DAY)).0 as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Known answers: 1 January 1970 is day 0, 1 March 2000 day 11,017, and every day of 1899 to 2101 comes back as
    /// itself, one on from the day before.
    #[test]
    fn every_day_of_two_centuries_comes_back_as_itself() {
        assert_eq!((days_to(1970, 1, 1), days_to(2000, 3, 1)), (0, 11_017));
        for d in days_to(1899, 1, 1)..=days_to(2101, 12, 31) {
            let (y, m, day) = date_of(d);
            assert_eq!(days_to(y, m, day), d);
        }
        assert_eq!(date_of(days_to(2028, 2, 28) + 1), (2028, 2, 29), "a leap year");
        assert_eq!(date_of(days_to(2100, 2, 28) + 1), (2100, 3, 1), "2100 isn't one");
    }

    #[test]
    fn only_dates_as_a_schedule_writes_them_are_dates() {
        assert_eq!(minutes_of("1970-01-02 01:30"), Some((1_440 + 90, true)));
        assert_eq!(minutes_of(" 1970-01-02 "), Some((1_440, false)));
        assert_eq!(minutes_of("1970-01-02T01:30:15"), Some((1_440 + 90, true)));
        for no in ["", "2027-02-30", "2027-13-01", "2027-1-5", "30/01/2027", "2027-01-30 25:00", "2027-01-30-1", "B1"] {
            assert_eq!(minutes_of(no), None, "{no}");
        }
    }
}
