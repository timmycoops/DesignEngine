//! Rolling ramps as options (decision 0142, RR3): a ramp moved to another first block by a case's change, the first blocks
//! one could start at, and what a run's ramps came to: when each strip's stands, what's waiting in it, and what's left under
//! the last one.

use serde::Serialize;
use zd_core::{Body, ColumnValues, ObjectId, Project, Table, TableColumn, TableIn};
use zd_sched::{Down, Dug, Plan, RampBlocks, RuleKind};

use super::schedule_case_picks::{CasePlace, schedule_case_places};
use super::schedule_case_rows::{How, cells};
use super::schedule_cases::{CaseKind, CaseRun, CaseSeries};
use super::schedule_held::SetupCache;
use super::schedule_named::part_words;
use super::schedule_results::{numbers, words};
use super::schedule_setup::setup_parts;

/// A ramp's own name, its rule's without what kind of rule it is.
pub(super) fn ramp_name(rule: &str) -> &str {
    rule.strip_prefix(RuleKind::RollingRamp.words()).map_or(rule, str::trim_start)
}

// ---- A ramp moved -----------------------------------------------------------------------------------------------------

/// A ramp's way down as a change makes it: moved by whole blocks along its own pits, moved to start at another of them, the
/// rest of its line as it's written; or another way down altogether.
pub(super) fn moved_ramp(blocks: impl Fn() -> Result<std::sync::Arc<RampBlocks>, String>, cell: &str, how: &How, to: &str) -> Result<String, String> {
    match how {
        // Said whole, it needs nothing of the blocks: the check says where it doesn't fit.
        How::To if Down::read(to).is_ok() => Ok(to.to_string()),
        How::To => {
            let of = blocks()?;
            let down = Down::read(cell)?;
            match of.starting_at(&down, to, false) {
                Some(moved) => moved.map(|d| d.to_string()),
                // Words that start as a way down does are one that doesn't read; any others are a block it hasn't.
                None if ["block", "from"].iter().any(|w| to.to_lowercase().starts_with(w)) => Err(Down::read(to).expect_err("read above")),
                None => Err(format!("{} has no {} {to}. In order they are {}", of.name, of.level.to_lowercase(), few(&of.blocks))),
            }
        }
        How::By(by) if by.fract() == 0.0 && by.abs() < 1e6 => {
            let of = blocks()?;
            of.moved(&Down::read(cell)?, *by as i64).map(|d| d.to_string())
        }
        How::By(by) => Err(format!("a ramp moves by whole blocks, not {by}")),
        How::Percent(_) => Err("a ramp moves by blocks, not by a per cent".into()),
        How::AddLike => Err("add like is for equipment: another unit like one there is".into()),
    }
}

fn few(words: &[String]) -> String {
    format!("{}{}", words.iter().take(12).cloned().collect::<Vec<_>>().join(", "), if words.len() > 12 { format!(" and {} more", words.len() - 12) } else { String::new() })
}

/// The ramps moved, in words: `Dependencies: ramp West goes down blocks B3 to B5, not blocks B1 to B3`.
pub(super) fn ramps_said<'a>(what: &str, names: impl Iterator<Item = &'a str>, cells: &[(String, String)]) -> String {
    let each: Vec<String> = names
        .zip(cells)
        .map(|(n, (was, is))| {
            // One called Ramp 1 is said once.
            let ramp = if n.get(..4).is_some_and(|w| w.eq_ignore_ascii_case("ramp")) { n.to_string() } else { format!("ramp {n}") };
            if was == is { format!("{ramp} goes down {is}, as it did") } else { format!("{ramp} goes down {is}, not {was}") }
        })
        .collect();
    format!("{what}: {}", each.join("; "))
}

// ---- Where one could start --------------------------------------------------------------------------------------------

/// A rolling ramp of a scenario's dependencies.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RampRowView {
    /// Its row, from 0.
    pub row: usize,
    pub name: String,
    pub down: String,
    pub on: bool,
}

/// A first block a ramp could have, and what a change to it says.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RampStartView {
    pub block: String,
    pub other_way: bool,
    /// What the change's `to` is: the block, or the whole way down for one going the other way.
    pub to: String,
    /// Its way down; empty where its shape goes past the blocks there are.
    pub down: String,
    /// Whether the scenario's own starts there, going that way.
    pub own: bool,
    pub refused: Option<String>,
    pub pieces: usize,
    /// How steep, %, and its tallest step, m; none where the solids don't say.
    pub grade: Option<f64>,
    pub step: Option<f64>,
}

/// A scenario's ramps, and every first block one of them could have.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RampOptionsView {
    pub ramps: Vec<RampRowView>,
    /// The one asked about, by its place in `ramps`; none where there are none.
    pub ramp: Option<usize>,
    /// The rows a change to it is made to, as `where` says them.
    #[serde(rename = "where")]
    pub place: String,
    /// The table's word for a block.
    pub level: String,
    pub starts: Vec<RampStartView>,
    /// Why none can be tried.
    pub refused: Option<String>,
}

/// The rolling ramps of a scenario and where one could start (`row` from 0; the first ramp switched on where none is given), each
/// tried on its own from the reserves and their solids: nothing is run or written.
pub fn schedule_ramp_options(held: &SetupCache, project: &Project, id: ObjectId, row: Option<usize>) -> Result<RampOptionsView, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let parts = setup_parts(project, &o.name, s)?;
    let Some(t) = parts.part("dependencies") else { return Ok(RampOptionsView::default()) };
    let worked = crate::table_calc::with_worked_out(t, &|_| true, project).map_err(|e| format!("{}: {e}", part_words("dependencies")))?.0;
    let t = worked.as_ref().unwrap_or(t);
    let is = |w: &str, word: &str| w.eq_ignore_ascii_case(word);
    let ramps: Vec<RampRowView> = cells(t, &["rule", "ramp", "down", "on"])
        .into_iter()
        .enumerate()
        .filter(|(_, c)| is(&c[0], RuleKind::RollingRamp.words()))
        .map(|(row, c)| RampRowView { row, name: c[1].clone(), down: c[2].clone(), on: !["no", "false", "0", "off"].iter().any(|w| is(&c[3], w)) })
        .collect();
    let ramp = match row {
        Some(row) => Some(ramps.iter().position(|r| r.row == row).ok_or_else(|| format!("dependencies row {} isn't a rolling ramp", row + 1))?),
        None => ramps.iter().position(|r| r.on).or(if ramps.is_empty() { None } else { Some(0) }),
    };
    let Some(k) = ramp else { return Ok(RampOptionsView::default()) };
    let row = ramps[k].row;
    let place = schedule_case_places(held, project, id, "dependencies", row)?.into_iter().next().map(|p: CasePlace| p.place).unwrap_or_default();
    let mut out = RampOptionsView { ramps, ramp, place, ..RampOptionsView::default() };
    match held.ramp_starts(project, &parts, &held.params(project), project, row + 1) {
        Err(e) => out.refused = Some(e),
        Ok((of, starts)) => {
            let own = of.down.to_string();
            out.level = of.level;
            out.starts = starts
                .into_iter()
                .map(|s| {
                    let down = s.down.map(|d| d.to_string()).unwrap_or_default();
                    RampStartView { own: !s.other_way && down == own, to: if s.other_way { down.clone() } else { s.block.clone() }, block: s.block, other_way: s.other_way, down, refused: s.refused, pieces: s.pieces, grade: s.grade.map(|g| g * 100.0), step: s.step }
                })
                .collect();
            // A mistake in the line itself is every block's: said once, not on each.
            if let Some(why) = out.starts.first().and_then(|s| s.refused.clone())
                && out.starts.iter().all(|s| s.refused.as_ref() == Some(&why))
            {
                (out.starts, out.refused) = (Vec::new(), Some(why));
            }
        }
    }
    Ok(out)
}

// ---- What a run's ramps came to ---------------------------------------------------------------------------------------

/// A process with something in a ramp, and its unit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RampProcess {
    pub name: String,
    pub unit: String,
}

/// One strip's ramp in a run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StripRampFigures {
    pub ramp: String,
    /// The strip, with its pit: `Pit 1 › S3`.
    pub strip: String,
    pub pieces: usize,
    /// When digging starts on the strip and when the last of its ramp is dug, in clock hours: none where it isn't in this run.
    pub from: Option<f64>,
    pub until: Option<f64>,
    /// Whether some of it stays for good.
    pub stays: bool,
    /// What's in the part of it that's dug once the next strip is, and what stays for good: an amount a process.
    pub holds: Vec<f64>,
    pub left: Vec<f64>,
}

/// How steep a ramp is, from its solids.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RampSteepness {
    pub ramp: String,
    /// %, and the strip that's on.
    pub grade: Option<f64>,
    pub on: String,
    /// Its tallest step, m.
    pub step: Option<f64>,
}

/// What a run's rolling ramps came to.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RampFigures {
    pub processes: Vec<RampProcess>,
    /// Strip by strip in the order they're dug.
    pub strips: Vec<StripRampFigures>,
    pub ramps: Vec<RampSteepness>,
    /// What's standing in ramps at each period's end, that the next strip lets go: a series a process.
    pub waiting: Vec<CaseSeries>,
    /// Pieces dug with no way out for trucks.
    pub no_way_out: usize,
}

/// The ramps of a plan by when each piece is dug; `ends` are the clock hours its periods end at. None for a plan with no ramp.
pub(super) fn ramp_figures(plan: &Plan, dug: &[Dug], ends: &[f64]) -> Option<RampFigures> {
    if !plan.ramps.any() {
        return None;
    }
    let strips = plan.ramps.by_strip(dug);
    let mut some = vec![false; plan.processes.len()];
    plan.ramps.amounts.iter().for_each(|a| some[a.1 as usize] = true);
    let shown: Vec<usize> = (0..some.len()).filter(|&p| some[p]).collect();
    let at = |p: u32| shown.iter().position(|&s| s == p as usize).expect("it has some");
    let mut waiting = vec![vec![0.0; ends.len()]; shown.len()];
    let figures = strips
        .iter()
        .map(|s| {
            let (mut holds, mut left) = (vec![0.0; shown.len()], vec![0.0; shown.len()]);
            for &leaf in &s.ground {
                let stays = plan.ramps.keeps(leaf as usize);
                let until = dug[leaf as usize].map_or(f64::INFINITY, |d| d[0]);
                for &(_, p, amount) in plan.ramps.amounts_in(leaf) {
                    (if stays { &mut left } else { &mut holds })[at(p)] += amount;
                    if let Some(from) = s.from.filter(|_| !stays) {
                        // Standing at a period's end: its strip started by then, and it not.
                        waiting[at(p)].iter_mut().zip(ends).filter(|(_, e)| from < **e && until >= **e).for_each(|(w, _)| *w += amount);
                    }
                }
            }
            let words = &plan.words[s.ground[0] as usize][..=plan.strip];
            StripRampFigures { ramp: ramp_name(&plan.ramps.lines[s.line].name).into(), strip: words.iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › "), pieces: s.ground.len(), from: s.from, until: s.until, stays: s.stays, holds, left }
        })
        .collect();
    let processes: Vec<RampProcess> = shown.iter().map(|&p| RampProcess { name: plan.processes[p].name.clone(), unit: plan.units[p].clone() }).collect();
    let steepness = |l: &zd_sched::RampLine| RampSteepness { ramp: ramp_name(&l.name).into(), grade: l.grade.as_ref().map(|g| g.0 * 100.0), on: l.grade.as_ref().map(|g| g.1.clone()).unwrap_or_default(), step: l.step };
    Some(RampFigures {
        waiting: processes.iter().zip(waiting).map(|(p, w)| CaseSeries { name: p.name.clone(), unit: p.unit.clone(), months: w.into_iter().map(Some).collect() }).collect(),
        processes,
        strips: figures,
        ramps: plan.ramps.lines.iter().map(steepness).collect(),
        no_way_out: zd_sched::no_way_out(&plan.ramps, dug).len(),
    })
}

/// When each piece is dug by a run's own tasks, in clock hours.
pub(super) fn dug_by(plan: &Plan, events: &[zd_sched::Event]) -> Vec<Dug> {
    let mut times: Vec<Option<[f64; 2]>> = vec![None; plan.tasks.len()];
    for e in events {
        times[e.task] = Some(times[e.task].map_or([e.start, e.finish], |t| [t[0].min(e.start), t[1].max(e.finish)]));
    }
    plan.dug(|t| times[t])
}

impl RampFigures {
    /// The most of some processes standing in ramps at a period's end.
    pub(super) fn most_waiting(&self, of: &[String]) -> f64 {
        let of: Vec<&CaseSeries> = self.waiting.iter().filter(|s| of.contains(&s.name)).collect();
        (0..of.iter().map(|s| s.months.len()).max().unwrap_or(0)).map(|k| of.iter().filter_map(|s| s.months.get(k).copied().flatten()).sum()).fold(0.0, f64::max)
    }

    /// How much of some processes stays for good.
    pub(super) fn left_of(&self, of: &[String]) -> f64 {
        self.processes.iter().enumerate().filter(|(_, p)| of.contains(&p.name)).map(|(k, _)| self.strips.iter().map(|s| s.left[k]).sum::<f64>()).sum()
    }
}

// ---- Kept with the cases' runs ----------------------------------------------------------------------------------------

/// Which of a scenario's tables holds its cases' ramps, a row a strip a run.
pub const CASE_RAMPS_TABLE: &str = "case ramps";
const HOLDS: &str = "Waiting\\";
const LEFT: &str = "Left\\";
/// What a ramp in a strip is kept by, words then numbers.
const RAMP_WORDS: [&str; 5] = ["Kind", "Name", "Ramp", "Strip", "Steepest on"];
const RAMP_NUMBERS: [(&str, &str); 6] = [("Pieces", ""), ("From hour", "h"), ("Until hour", "h"), ("Stays", ""), ("Steepest", "%"), ("Tallest step", "m")];

/// Every run's ramps as a table, a row a strip of each; a ramp that leaves nothing standing has a row with no strip.
pub(super) fn ramps_table(runs: &[CaseRun]) -> Table {
    let mut rows: Vec<(&CaseRun, &RampFigures, &RampSteepness, Option<&StripRampFigures>)> = Vec::new();
    for r in runs {
        let Some(f) = r.figures.as_ref().and_then(|f| f.ramps.as_ref()) else { continue };
        let steep = |name: &str| f.ramps.iter().find(|x| x.ramp == name);
        rows.extend(f.strips.iter().filter_map(|s| Some((r, f, steep(&s.ramp)?, Some(s)))));
        rows.extend(f.ramps.iter().filter(|x| !f.strips.iter().any(|s| s.ramp == x.ramp)).map(|x| (r, f, x, None)));
    }
    let words: [Vec<String>; 5] = [
        rows.iter().map(|(r, ..)| r.kind.word().into()).collect(),
        rows.iter().map(|(r, ..)| r.name.clone()).collect(),
        rows.iter().map(|(_, _, x, _)| x.ramp.clone()).collect(),
        rows.iter().map(|(.., s)| s.map(|s| s.strip.clone()).unwrap_or_default()).collect(),
        rows.iter().map(|(_, _, x, _)| x.on.clone()).collect(),
    ];
    let of = |get: &dyn Fn(&StripRampFigures) -> Option<f64>| rows.iter().map(|(.., s)| s.and_then(get)).collect::<Vec<_>>();
    let given: [Vec<Option<f64>>; 6] = [
        of(&|s| Some(s.pieces as f64)),
        of(&|s| s.from),
        of(&|s| s.until),
        of(&|s| Some(f64::from(u8::from(s.stays)))),
        rows.iter().map(|(_, _, x, _)| x.grade).collect(),
        rows.iter().map(|(_, _, x, _)| x.step).collect(),
    ];
    let mut columns: Vec<TableColumn> = RAMP_WORDS.iter().zip(words).map(|(n, w)| TableColumn::text(n, w.into_iter().map(|w| Some(w).filter(|w| !w.is_empty())).collect())).collect();
    columns.extend(RAMP_NUMBERS.iter().zip(given).map(|((n, unit), v)| TableColumn::number(n, unit, v)));
    let mut processes: Vec<&RampProcess> = Vec::new();
    for p in rows.iter().flat_map(|r| &r.1.processes) {
        if !processes.iter().any(|x| x.name == p.name) {
            processes.push(p);
        }
    }
    for (prefix, amounts) in [(HOLDS, (|s| &s.holds) as fn(&StripRampFigures) -> &Vec<f64>), (LEFT, |s| &s.left)] {
        for p in &processes {
            let values = rows.iter().map(|(_, f, _, s)| s.and_then(|s| Some(amounts(s)[f.processes.iter().position(|x| x.name == p.name)?]))).collect();
            columns.push(TableColumn::number(&format!("{prefix}{}", p.name), &p.unit, values));
        }
    }
    Table { columns, inputs: vec![TableIn::ByHand], ..Table::default() }
}

/// A run's ramps as they were kept, but what's standing by month and how many have no way out, which its other tables hold.
pub(super) fn kept_ramps(t: &Table, kind: CaseKind, name: &str) -> RampFigures {
    let [kinds, names, ramps, strips, on] = RAMP_WORDS.map(|c| words(t, c));
    let some = |c: &str| t.column(c).and_then(|c| if let ColumnValues::Number(v) = &c.values { Some(v.clone()) } else { None }).unwrap_or_else(|| vec![None; t.rows()]);
    let [_, from, until, _, grade, step] = RAMP_NUMBERS.map(|(c, _)| some(c));
    let (pieces, stays) = (numbers(t, RAMP_NUMBERS[0].0), numbers(t, RAMP_NUMBERS[3].0));
    let mine: Vec<usize> = (0..t.rows()).filter(|&r| kinds[r] == kind.word() && names[r] == name).collect();
    // Those with something in this run, which another's rows may have added.
    let has = |c: &&TableColumn| matches!(&c.values, ColumnValues::Number(v) if mine.iter().any(|&r| v[r].is_some()));
    let processes: Vec<RampProcess> = t.columns.iter().filter(has).filter_map(|c| Some(RampProcess { name: c.name.strip_prefix(HOLDS)?.into(), unit: c.unit.clone() })).collect();
    let amounts = |prefix: &str| -> Vec<Vec<f64>> { processes.iter().map(|p| numbers(t, &format!("{prefix}{}", p.name))).collect() };
    let (holds, left) = (amounts(HOLDS), amounts(LEFT));
    let mut out = RampFigures { processes, ..RampFigures::default() };
    for r in mine {
        if !out.ramps.iter().any(|x| x.ramp == ramps[r]) {
            out.ramps.push(RampSteepness { ramp: ramps[r].clone(), grade: grade[r], on: on[r].clone(), step: step[r] });
        }
        if !strips[r].is_empty() {
            let of = |v: &[Vec<f64>]| v.iter().map(|p| p[r]).collect();
            out.strips.push(StripRampFigures { ramp: ramps[r].clone(), strip: strips[r].clone(), pieces: pieces[r] as usize, from: from[r], until: until[r], stays: stays[r] > 0.0, holds: of(&holds), left: of(&left) });
        }
    }
    out
}
