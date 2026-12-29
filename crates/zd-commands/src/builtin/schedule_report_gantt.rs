//! What a report says over a run's dates (decision 0138, RP5): each unit's strips one after another, and the days its pictures of
//! the pit are taken at. Both are read off the run's own tasks.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use zd_sched::{Timeline, YearStart};

use super::schedule_results::RunRead;

/// The most bars a report draws. A run whose units change strip more often is drawn by the level above.
const MOST_BARS: usize = 2_000;
/// The most pictures before the finish's own.
const MOST_PICTURES: usize = 5;
/// The months from one picture to the next: the first of these that needs no more than that.
const APART: [i32; 9] = [1, 3, 6, 12, 24, 60, 120, 240, 480];

/// Each unit's work, a bar for as long as it stays in one place.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportGantt {
    /// The level a bar's place is at, after those above it.
    pub levels: Vec<String>,
    /// What was dug, a process and its unit each, in the order of a bar's `done`.
    pub processes: Vec<(String, String)>,
    pub units: Vec<GanttUnit>,
    /// The level it would have been drawn by, where its units change place there too often to draw.
    pub instead_of: Option<String>,
}

impl ReportGantt {
    /// The names its bars are at on the first of its levels, in the order they're first dug.
    pub fn places(&self) -> Vec<String> {
        let mut bars: Vec<&GanttBar> = self.units.iter().flat_map(|u| &u.bars).collect();
        bars.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut met = std::collections::HashSet::new();
        bars.into_iter().map(|b| &b.place[0]).filter(|p| met.insert(p.as_str())).cloned().collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GanttUnit {
    pub name: String,
    pub bars: Vec<GanttBar>,
    /// The deadheads it walked (0141), in order: a bar stops at one.
    pub walks: Vec<GanttWalk>,
}

/// A unit walking from one place to another, digging nothing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GanttWalk {
    /// Clock hours from the run's first day, and those as a date and time.
    pub start: f64,
    pub finish: f64,
    pub from: String,
    pub to: String,
    /// Its operating hours.
    pub hours: f64,
}

/// A unit's tasks one after another in one place, from the first's start to the last's finish.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GanttBar {
    /// A name for each of the levels.
    pub place: Vec<String>,
    /// Clock hours from the run's first day, and those as a date and time.
    pub start: f64,
    pub finish: f64,
    pub from: String,
    pub to: String,
    pub tasks: usize,
    /// Hours worked.
    pub hours: f64,
    pub done: Vec<f64>,
}

/// When a picture of the pit is taken, and how much of it has been dug by then.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PictureAt {
    /// Clock hours from the run's first day: the end of `day`, or the finish.
    pub hour: f64,
    pub day: String,
    /// Blocks with every task of the run in them finished, of those it digs.
    pub dug: usize,
    pub of: usize,
    /// What they're counted by: `Block`, or the table's last level.
    pub by: String,
}

/// Each leaf's place at a level, counted from 0, and each place's names.
fn places(leaves: &[Vec<String>], level: usize) -> (Vec<usize>, Vec<&[String]>) {
    let (mut at, mut names): (HashMap<&[String], usize>, _) = (HashMap::new(), Vec::new());
    let of = leaves.iter().map(|words| {
        let place = &words[..=level];
        *at.entry(place).or_insert_with(|| {
            names.push(place);
            names.len() - 1
        })
    });
    (of.collect(), names)
}

/// Drawn by the level called a strip, else the second. Why not, where its units change place too often at any level.
pub(super) fn gantt_of(run: &RunRead<'_>, line: &Timeline) -> Result<ReportGantt, String> {
    gantt_within(run, line, MOST_BARS)
}

fn gantt_within(run: &RunRead<'_>, line: &Timeline, most: usize) -> Result<ReportGantt, String> {
    let t = &run.tasks;
    let mut by_unit: Vec<Vec<usize>> = vec![Vec::new(); run.units.len()];
    for (k, u) in t.unit.iter().enumerate() {
        by_unit[*u as usize].push(k);
    }
    for tasks in &mut by_unit {
        tasks.sort_by(|a, b| t.start[*a].total_cmp(&t.start[*b]).then(a.cmp(b)));
    }
    let last = run.levels.len().checked_sub(1).ok_or("its table has no levels")?;
    let first = run.levels.iter().position(|l| l.trim().eq_ignore_ascii_case("strip")).unwrap_or(1.min(last));
    let when = |hour: f64| line.at(hour).format("%Y-%m-%d %H:%M").to_string();
    let walks_of = |unit: &str| run.deadheads.iter().filter(|d| d.unit == unit).map(|d| GanttWalk { start: d.start, finish: d.finish, from: when(d.start), to: when(d.finish), hours: d.hours }).collect::<Vec<_>>();
    let walks: Vec<Vec<GanttWalk>> = run.units.iter().map(|u| walks_of(u)).collect();
    // How many deadheads its unit had walked before a task.
    let after = |k: usize| walks[t.unit[k] as usize].iter().filter(|w| w.finish <= t.start[k] + 1e-9).count();
    for level in (0..=first).rev() {
        let (of, names) = places(&run.leaves, level);
        let place = |k: usize| of[t.leaf[k] as usize];
        let runs: Vec<Vec<&[usize]>> = by_unit.iter().map(|tasks| tasks.chunk_by(|a, b| place(*a) == place(*b) && after(*a) == after(*b)).collect()).collect();
        if runs.iter().map(Vec::len).sum::<usize>() > most {
            continue;
        }
        let bar = |tasks: &[usize]| {
            let (start, finish) = tasks.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &k| (a.min(t.start[k]), b.max(t.finish[k])));
            let mut done = vec![0.0; run.processes.len()];
            tasks.iter().for_each(|&k| done[t.process[k] as usize] += t.done[k]);
            GanttBar { place: names[place(tasks[0])].to_vec(), start, finish, from: when(start), to: when(finish), tasks: t.count(tasks.iter().copied()), hours: tasks.iter().map(|&k| run.hours[k]).sum(), done }
        };
        return Ok(ReportGantt {
            levels: run.levels[..=level].to_vec(),
            processes: run.processes.iter().map(|p| (p.name.clone(), p.unit.clone())).collect(),
            units: run.units.iter().zip(runs).zip(walks.clone()).map(|((name, runs), walks)| GanttUnit { name: name.clone(), bars: runs.into_iter().map(bar).collect(), walks }).collect(),
            instead_of: (level < first).then(|| run.levels[first].clone()),
        });
    }
    Err(format!("its units change {} more than {} times, too many to draw", run.levels[0].to_lowercase(), super::trim_in_plan::thousands(most as f64, 0)))
}

/// The days a report's pictures are taken at: the end of a month, a quarter, a half or more, few enough to look at, then its
/// finish.
fn picture_days(line: &Timeline, end: f64, year: YearStart) -> Vec<(f64, NaiveDate)> {
    let opens = match year {
        YearStart::January => 0,
        YearStart::July => 6,
    };
    // Months counted from year 0, so one a year starts on is a whole number of years from any other.
    let first = line.start.year() * 12 + line.start.month0() as i32 + 1;
    let day = |month: i32| NaiveDate::from_ymd_opt(month.div_euclid(12), month.rem_euclid(12) as u32 + 1, 1).expect("a month's first day");
    let ends = |apart: i32| -> Vec<(f64, NaiveDate)> { (first..).filter(|m| (m - opens).rem_euclid(apart) == 0).map(|m| (line.hours_at(day(m)), day(m) - chrono::Duration::days(1))).take_while(|(h, _)| *h < end).take(MOST_PICTURES + 1).collect() };
    let mut out = APART.iter().map(|a| ends(*a)).find(|e| e.len() <= MOST_PICTURES).unwrap_or_default();
    // A moment before midnight is still the day it finishes on.
    out.push((end, line.at((end - 1e-3).max(0.0)).date()));
    out
}

pub(super) fn pictures_of(run: &RunRead<'_>, line: &Timeline, year: YearStart) -> Vec<PictureAt> {
    let Some(last) = run.levels.len().checked_sub(1) else { return Vec::new() };
    let level = run.levels.iter().position(|l| l.trim().eq_ignore_ascii_case("block")).unwrap_or(last);
    let (of, names) = places(&run.leaves, level);
    let mut finished = vec![f64::NEG_INFINITY; names.len()];
    for (leaf, finish) in run.tasks.leaf.iter().zip(&run.tasks.finish) {
        let f = &mut finished[of[*leaf as usize]];
        *f = f.max(*finish);
    }
    finished.retain(|f| f.is_finite());
    finished.sort_by(f64::total_cmp);
    let by = run.levels[level].clone();
    picture_days(line, run.end_hour, year).into_iter().map(|(hour, day)| PictureAt { hour, day: day.to_string(), dug: finished.partition_point(|f| *f <= hour + 1e-6), of: finished.len(), by: by.clone() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(start: &str, end: f64, year: YearStart) -> Vec<String> {
        picture_days(&Timeline { start: start.parse().unwrap() }, end, year).into_iter().map(|(_, d)| d.to_string()).collect()
    }

    /// By hand: twenty months is halves, five weeks is months, thirty years is every ten, and a run that ends on a period's end
    /// has one picture of it.
    #[test]
    fn a_report_has_a_few_pictures_however_long_the_run() {
        assert_eq!(days("2027-01-01", 626.0 * 24.0 - 1.0, YearStart::January), ["2027-06-30", "2027-12-31", "2028-06-30", "2028-09-17"]);
        assert_eq!(days("2027-06-16", 1_200.0, YearStart::July), ["2027-06-30", "2027-07-31", "2027-08-04"]);
        assert_eq!(days("2027-06-16", 360.0, YearStart::July), ["2027-06-30"]);
        let life = days("2027-01-01", 30.0 * 365.25 * 24.0, YearStart::July);
        assert!(life.len() <= MOST_PICTURES + 1 && life[..life.len() - 1].iter().all(|d| d.ends_with("-06-30")), "{life:?}");
    }
}
