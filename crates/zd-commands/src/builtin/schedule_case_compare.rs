//! Any two of a scenario's cases set side by side (decision 0137, CL3): a bridge from one to the other, each change added in
//! turn; each change on its own and taken back out, as what one is worth depends on the others; both by month; and when each
//! leaf is dug in either. Every figure is a run of the setup as it's set now, side by side, and nothing is written.

use std::collections::HashMap;
use std::time::Instant;

use serde::Serialize;
use zd_core::{Body, ObjectId, Project};
use zd_sched::side_by_side;

use super::schedule_case_made::changes_of;
use super::schedule_case_rows::CaseChange;
use super::schedule_cases::{CaseKind, CaseRun, CaseRunView, MOST_CASE_RUNS, Ran, Tried, coal_and_waste, measures};
use super::schedule_fields::leaf_rows;
use super::schedule_held::SetupCache;
use super::schedule_named::part_key;

/// A change one case has and the other hasn't: its rows, and the runs that say what it's worth by itself.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseDifference {
    /// What it's called; empty where its row has no name.
    pub name: String,
    /// Whether it's the first case's, so going to the second takes it out.
    pub off: bool,
    pub changes: Vec<CaseChange>,
    /// What each row of it does to the setup.
    pub said: Vec<String>,
    /// The first case with it made (or taken out) alone, and the second with it taken back out (or put back): places in `runs`.
    pub alone: usize,
    pub out: usize,
}

/// A step of the bridge: the differences made in it, and the runs either side. More than one where a run between them
/// can't be made, as a rate for a unit another change adds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseStep {
    pub differences: Vec<usize>,
    pub from: usize,
    pub to: usize,
}

/// Two cases side by side. Measures are against the first: `runs[0]`, and `runs[1]` is the second.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CasesCompared {
    /// The two cases, empty for the scenario as it is.
    pub from: String,
    pub to: String,
    pub runs: Vec<CaseRunView>,
    pub differences: Vec<CaseDifference>,
    pub bridge: Vec<CaseStep>,
    pub coal: Vec<String>,
    pub waste: Vec<String>,
    /// When each leaf of the scheduled table is dug out in each, a leaf a row: hours from the first's first day. None where
    /// it isn't, or has nothing to dig.
    pub dug: [Vec<Option<f64>>; 2],
    /// How many leaves each digs that the scenario's table hasn't, where a case digs from another (CL5): they're in no row of
    /// `dug`, and on no block of the pit.
    pub elsewhere: [usize; 2],
    /// Whether their coal is blended but wasn't here, as it wasn't asked for.
    pub to_blend: bool,
    pub ms: f64,
}

/// What a change does, its part and column read as the setup reads them: `Rates` is `rates`, and no `how` is `to`.
fn does(c: &CaseChange) -> String {
    let part = part_key(&c.part).map_or_else(|| c.part.trim().to_lowercase(), String::from);
    let how = c.how.trim().to_lowercase();
    [part.as_str(), c.place.trim(), &c.column.trim().to_lowercase(), if how.is_empty() { "to" } else { &how }, c.to.trim()].join("\t")
}

/// A case's changes as a planner counts them: rows of one name are one change, a row with none is its own.
fn as_changes(rows: &[CaseChange]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for (r, c) in rows.iter().enumerate() {
        let name = c.change.trim().to_lowercase();
        match at.get(&name).copied().filter(|_| !name.is_empty()) {
            Some(k) => out[k].push(r),
            None => {
                at.insert(name, out.len());
                out.push(vec![r]);
            }
        }
    }
    out
}

/// Which changes of two cases are the same ones in the same order: a pair of places each, the most there are.
fn in_both(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let mut most = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            most[i][j] = if a[i] == b[j] { most[i + 1][j + 1] + 1 } else { most[i + 1][j].max(most[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if most[i + 1][j] >= most[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// A case's rows with only some of its changes, in the order the case has them.
fn with_only(rows: &[CaseChange], changes: &[Vec<usize>], keep: impl Fn(usize) -> bool) -> Vec<CaseChange> {
    let mut kept: Vec<usize> = changes.iter().enumerate().filter(|(k, _)| keep(*k)).flat_map(|(_, r)| r.iter().copied()).collect();
    kept.sort_unstable();
    kept.into_iter().map(|r| rows[r].clone()).collect()
}

/// When each leaf's digging ends in a run, in hours from its first day; none with a dig on it left undone.
fn dug_out(ran: &Ran, leaves: usize) -> Vec<Option<f64>> {
    let plan = &ran.ready.plan;
    let any = plan.processes.iter().any(|p| p.digs);
    let digs = |task: usize| !any || plan.processes[plan.tasks[task].process].digs;
    let mut out: Vec<Option<f64>> = vec![None; leaves];
    for e in ran.done.events.iter().filter(|e| digs(e.task)) {
        for &(row, _) in &plan.tasks[e.task].parts {
            out[row] = Some(out[row].map_or(e.finish, |x| x.max(e.finish)));
        }
    }
    for &task in ran.done.undone.iter().filter(|t| digs(**t)) {
        plan.tasks[task].parts.iter().for_each(|&(row, _)| out[row] = None);
    }
    out
}

/// When each leaf is dug, in hours, and how many leaves were dug that the scenario's table hasn't.
type Dug = (Vec<Option<f64>>, usize);

/// The same on the leaves of the scenario's own table, matched by their words at each level where the run dug from another;
/// and how many it dug that the scenario's table hasn't.
fn dug_on(tried: &Tried, ran: &Ran) -> Dug {
    let Some((_, table)) = &ran.table else { return (dug_out(ran, tried.parts.table.rows()), 0) };
    let plan = &ran.ready.plan;
    let theirs = dug_out(ran, table.rows());
    let (mut out, mut elsewhere) = (vec![None; tried.parts.table.rows()], 0);
    for (at, dug) in leaf_rows(&tried.parts.table, &plan.levels, &plan.words).into_iter().zip(theirs) {
        match at {
            Some(row) => out[row] = dug,
            None => elsewhere += usize::from(dug.is_some()),
        }
    }
    (out, elsewhere)
}

/// The sets of changes to run, each once.
#[derive(Default)]
struct Sets {
    changes: Vec<Vec<CaseChange>>,
    at: HashMap<Vec<String>, usize>,
}

impl Sets {
    fn place(&mut self, changes: Vec<CaseChange>) -> usize {
        let mark: Vec<String> = changes.iter().map(does).collect();
        *self.at.entry(mark).or_insert_with(|| {
            self.changes.push(changes);
            self.changes.len() - 1
        })
    }
}

/// Two of a scenario's cases side by side, by name; an empty name is the scenario as it is. Without `product` their coal isn't
/// blended, for a page to show their schedules while it is: a blend can take far longer than the run it's of.
pub fn schedule_compare_cases(held: &SetupCache, project: &Project, id: ObjectId, from: &str, to: &str, product: bool) -> Result<CasesCompared, String> {
    let started = Instant::now();
    let (a, b) = (changes_of(project, id, from)?, changes_of(project, id, to)?);
    let mut tried = Tried::new(held, project, id)?;
    let to_blend = !product && tried.blend_by.is_some();
    if to_blend {
        tried.blend_by = None;
    }
    let Body::Schedule(s) = &tried.schedule.body else { unreachable!("read above") };
    let (in_a, in_b) = (as_changes(&a), as_changes(&b));
    let marks = |rows: &[CaseChange], changes: &[Vec<usize>]| changes.iter().map(|r| r.iter().map(|&r| does(&rows[r])).collect::<Vec<_>>().join("\n")).collect::<Vec<_>>();
    let mut both = in_both(&marks(&a, &in_a), &marks(&b, &in_b));
    // The rows both have must be made in one order, or the bridge would step where nothing changed: rows of changes that
    // run through each other might not be, and then every change is taken out and put back.
    let common = |rows: &[CaseChange], changes: &[Vec<usize>], keep: &dyn Fn(usize) -> bool| with_only(rows, changes, keep).iter().map(does).collect::<Vec<_>>();
    if common(&a, &in_a, &|k| both.iter().any(|p| p.0 == k)) != common(&b, &in_b, &|k| both.iter().any(|p| p.1 == k)) {
        both.clear();
    }

    let mut sets = Sets::default();
    let start = sets.place(a.clone());
    let end = sets.place(b.clone());
    let mut differences: Vec<CaseDifference> = Vec::new();
    let mut path: Vec<usize> = Vec::new();
    // The first's own come out last first, as a later one may hang on an earlier; then the second's go in, in its order.
    let gone: Vec<usize> = (0..in_a.len()).rev().filter(|k| !both.iter().any(|p| p.0 == *k)).collect();
    let new: Vec<usize> = (0..in_b.len()).filter(|k| !both.iter().any(|p| p.1 == *k)).collect();
    let rows = |all: &[CaseChange], of: &[usize]| of.iter().map(|&r| all[r].clone()).collect::<Vec<_>>();
    let and = |all: &[CaseChange], more: &[CaseChange]| all.iter().chain(more).cloned().collect::<Vec<_>>();
    for (n, &k) in gone.iter().enumerate() {
        let changes = rows(&a, &in_a[k]);
        path.push(sets.place(with_only(&a, &in_a, |x| !gone[..=n].contains(&x))));
        let (alone, out) = (sets.place(with_only(&a, &in_a, |x| x != k)), sets.place(and(&b, &changes)));
        differences.push(CaseDifference { name: changes[0].change.trim().into(), off: true, changes, said: Vec::new(), alone, out });
    }
    for (n, &k) in new.iter().enumerate() {
        let changes = rows(&b, &in_b[k]);
        path.push(sets.place(with_only(&b, &in_b, |x| !new[n + 1..].contains(&x))));
        let (alone, out) = (sets.place(and(&a, &changes)), sets.place(with_only(&b, &in_b, |x| x != k)));
        differences.push(CaseDifference { name: changes[0].change.trim().into(), off: false, changes, said: Vec::new(), alone, out });
    }
    if sets.changes.len() > MOST_CASE_RUNS {
        return Err(format!("{}: comparing these two takes {} runs, more than {MOST_CASE_RUNS}", tried.schedule.name, sets.changes.len()));
    }

    let kind = |changes: &[CaseChange]| if changes.is_empty() { CaseKind::Base } else { CaseKind::Case };
    let ran: Vec<(CaseRun, Option<Dug>)> = side_by_side(sets.changes.len(), |i| {
        let changes = &sets.changes[i];
        let (run, dug) = tried.case_and(kind(changes), "", changes, |ran| (i == start || i == end).then(|| dug_on(&tried, ran)));
        (run, dug.flatten())
    });
    for (k, name) in [(start, from), (end, to)] {
        if let Some(e) = &ran[k].0.refused {
            let what = if name.trim().is_empty() { String::new() } else { format!(", {}", name.trim()) };
            return Err(format!("{}{what}: {e}", tried.schedule.name));
        }
    }
    let first = ran[start].0.figures.clone().expect("refused above");
    let last = ran[end].0.figures.as_ref().expect("refused above");
    let dug = [start, end].map(|k| ran[k].1.clone().expect("asked for"));
    let elsewhere = [dug[0].1, dug[1].1];
    let dug = dug.map(|d| d.0);
    let day = |w: &str| w.parse::<chrono::NaiveDate>().ok();
    let ahead = day(&last.start).zip(day(&first.start)).map_or(0.0, |(b, a)| (b - a).num_days() as f64 * 24.0);
    let dug = [dug[0].clone(), dug[1].iter().map(|h| h.map(|h| h + ahead)).collect()];

    // What each row does, as the case it's in says it.
    let said: Vec<Vec<String>> = {
        let of = |rows: &[CaseChange], run: usize| rows.iter().map(does).zip(ran[run].0.said.iter().cloned()).collect::<Vec<_>>();
        let (in_first, in_last) = (of(&a, start), of(&b, end));
        differences.iter().map(|d| d.changes.iter().filter_map(|c| (if d.off { &in_first } else { &in_last }).iter().find(|(m, _)| *m == does(c)).map(|(_, s)| s.clone())).collect()).collect()
    };
    differences.iter_mut().zip(said).for_each(|(d, s)| d.said = s);

    // A step whose run can't be made is made together with the next, so the bridge always lands on the second case.
    let mut bridge: Vec<CaseStep> = Vec::new();
    let (mut at, mut waiting) = (start, Vec::new());
    for (k, &to) in path.iter().enumerate() {
        waiting.push(k);
        if ran[to].0.figures.is_some() {
            bridge.push(CaseStep { differences: std::mem::take(&mut waiting), from: at, to });
            at = to;
        }
    }

    let (coal, waste) = coal_and_waste(project, s, first.processes_done());
    let runs = ran.into_iter().map(|(run, _)| CaseRunView { measures: run.figures.as_ref().map(|f| measures(f, &first, &coal, &waste)), changed: false, used_changed: None, run }).collect();
    Ok(CasesCompared { from: from.trim().into(), to: to.trim().into(), runs, differences, bridge, coal, waste, dug, elsewhere, to_blend, ms: started.elapsed().as_secs_f64() * 1e3 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_two_cases_share_is_found_in_order() {
        let of = |w: &str| w.chars().map(String::from).collect::<Vec<_>>();
        assert_eq!(in_both(&of("abc"), &of("xbcy")), [(1, 1), (2, 2)]);
        assert_eq!(in_both(&of("ab"), &of("ba")).len(), 1, "the other order is another case: one is kept, one moved");
        assert!(in_both(&of(""), &of("ab")).is_empty());
    }

    #[test]
    fn rows_of_one_name_are_one_change() {
        let row = |change: &str, to: &str| CaseChange { change: change.into(), to: to.into(), ..CaseChange::default() };
        let rows = [row("EX4", "1"), row("", "2"), row("ex4", "3"), row("", "4")];
        assert_eq!(as_changes(&rows), [vec![0, 2], vec![1], vec![3]]);
        assert_eq!(with_only(&rows, &as_changes(&rows), |k| k != 1).iter().map(|c| c.to.as_str()).collect::<Vec<_>>(), ["1", "3", "4"], "in the case's order");
    }
}
