//! `schedule.blend` (decision 0135, CB1): what products the coal of a scenario's run makes each period, at the most its
//! washability allows. It reads the run's output and changes nothing in it: the Feed table says which processes dig the
//! coal, the reserves table's own fraction sets or the Washability table how it washes, the Products table what each
//! product must be. A source is the coal of one seam (or whatever Feed keeps apart) in one period.
//!
//! It writes four tables the scenario owns: `blend products`, a row a product a period; `blend specs`, a row a spec of
//! each, what it came to and what easing it is worth; `blend coal`, a row a source a period and where its coal went; and
//! `blend fractions`, the same a density fraction (CB2).
//!
//! With a Plant table it works out the campaign plan too (CB3): what the plant can run at its standard densities, beside the
//! ideal in the first three (their `Plan` columns), and `blend campaigns`, a row a campaign in the order they run. The coal
//! of a period is washed evenly through it, so a campaign's dates are the plant's, not when its coal was dug. With a feed rate
//! on that table the plan is what its hours, its piles and the trains allow, one period after another (CB4,
//! `schedule_blend_run.rs`), and the evenly washed one stays beside it, for what the campaign rules alone cost.
//!
//! Where the table scheduled has a plant on its steps ("Plant step plan", PL3; `schedule_blend_plant.rs`) the plan is worked
//! from that plant's own yields, and the best they allow with no campaigns is written beside the perfect cut (the `Plant`
//! columns). Coal the plant gives no yield is not placed, in the perfect cut either, so the two are of the same coal.
//!
//! With prices and a feed rate, `blend worth` has the plan by price and the same by rank, whichever was kept
//! (`schedule_blend_price.rs`).
//!
//! They keep a mark of what they were worked from, so [`schedule_blend_state`] can say what has changed since.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::leaves::rows_fitting;
use zd_core::{AttrValue, Attributes, Body, Change, ColumnValues, FieldRule, Object, ObjectId, ObjectKind, Project, Schedule, Table, TableColumn, TableLevel, WeightBy};
use zd_sched::blend::{Blend, Fraction, Left, Limit, Made, Product, SAME_CUT, Source, Water, ideal};
use zd_sched::blend_highs::Highs;
use zd_sched::blend_inputs::{Bypass, Curve, Feed, Moisture, PlantRows, ProductRows, Washability, approximate, feed_from_table, mix, plant_from_table, products_from_table, washability_from_table};
use zd_sched::campaign::{AtDensities, Dug, Plan, Wash, at_the_plant, campaign_plans};
use zd_sched::periods::{PeriodEdges, PeriodKind, TaskSpans, a_month_at_the_least, each_share};
use zd_sched::paths::Mark;
use zd_sched::plant_run::{Beside, Heap, Held, Ran};
use zd_sched::{Timeline, amount};

use super::plant::set_at;
use super::schedule_blend_plant::{ASH, Asked, PlantYields, no_yield_said, plant_numbers, plant_yields};
use super::schedule_blend_price::{BY_PRICE, Goods, WORTH_TABLE, goods, money, worth_said, worth_written};
use super::schedule_blend_run::{BALANCE_TABLE, PILES_TABLE, PLANT_RUN_TABLE, RUN_ON, Rated, ran, rated, run_said, run_written, water_added};
use super::schedule::{SCHEDULE_ATTRIBUTE, SCHEDULE_TABLE_ATTRIBUTE, SCHEDULES_LAYER};
use super::schedule_results::{ScheduleResultsView, first_day, numbers, output_of, reporting_rows, result_tables, schedule_results, unit_clocks, words};
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// Which of a schedule's tables each table of a blend is, and the end of its name.
pub const BLEND_TABLES: [&str; 4] = ["blend products", "blend specs", "blend coal", "blend fractions"];
/// The table of the campaign plan's campaigns, written where the scenario has a plant.
pub const CAMPAIGNS_TABLE: &str = "blend campaigns";
/// The tables of what its hours, piles and trains allow, written where its plant has a feed rate.
pub const RUN_TABLES: [&str; 3] = [PLANT_RUN_TABLE, PILES_TABLE, BALANCE_TABLE];
/// What washing costs with each period's coal washed evenly through it, beside its products' `With its campaigns value`.
pub(super) const EVEN_WASH_COST: &str = "With its campaigns wash cost";
/// The attribute on each keeping what it was worked from: a line a thing read, its id and its mark.
const BLEND_READ_ATTRIBUTE: &str = "blend read";
/// The attribute on each keeping the periods it was blended by.
const BLEND_BY_ATTRIBUTE: &str = "blend by";

pub struct BlendSchedule;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlendScheduleParams {
    pub schedule: ObjectId,
    /// `reporting` (the scenario's reporting periods, those shorter than a month as months), `month`, `quarter` or `year`.
    #[serde(default = "by_reporting")]
    pub by: String,
}

fn by_reporting() -> String {
    "reporting".into()
}

/// A table of a scenario's part, its calculated columns worked out.
pub(super) fn part_table(project: &Project, id: Option<ObjectId>) -> Result<Option<Table>, String> {
    let Some(o) = id.and_then(|id| project.object(id)) else { return Ok(None) };
    let Body::Table(t) = &o.body else { return Err(format!("{} isn't a table", o.name)) };
    let (worked, said) = crate::table_calc::with_worked_out(t, &|_| true, project).map_err(|e| format!("{}: {e}", o.name))?;
    if !said.is_empty() {
        return Err(format!("{}: {}", o.name, said.join("; ")));
    }
    Ok(Some(worked.unwrap_or_else(|| (**t).clone())))
}

/// Coal of one source in one period, added up from what was dug.
#[derive(Debug, Clone, Default)]
pub(super) struct Fed {
    /// Tonnes of coal, without its stone, on each curve.
    pub(super) coal: BTreeMap<usize, f64>,
    pub(super) stone: f64,
    /// Everything fed, stone and all.
    pub(super) tonnes: f64,
    /// What of it the table's plant gives no yield: on no curve, and never placed.
    pub(super) no_yield: f64,
    on_default: f64,
    /// The reserves' own value of each quality times its tonnes, and the tonnes that have one.
    raw: Vec<(f64, f64)>,
    /// The reserves' own clean coal, where Feed names its field.
    clean: Option<f64>,
}

impl Fed {
    pub(super) fn heap(&self) -> Heap {
        Heap { coal: self.coal.clone(), stone: self.stone }
    }
}

/// A source: which row of Feed it's from, its words, and whether it may be sold past the plant.
pub(super) struct Apart {
    feed: usize,
    pub(super) name: String,
    /// Its name before two of one name were told apart.
    pub(super) own: String,
    bypass: bool,
    /// Its feed group, by its place in the coal's.
    pub(super) group: usize,
    /// Its first row of the table, which orders the sources as the table does.
    first: usize,
}

/// Everything the blend is worked from.
pub(super) struct Coal {
    /// The qualities blended: those the specs name, then those every curve used has.
    pub(super) qualities: Vec<String>,
    curves: Vec<Curve>,
    pub(super) sources: Vec<Apart>,
    /// The feed groups the plant washes together, by name.
    pub(super) groups: Vec<String>,
    pub(super) line: Timeline,
    /// What each source has in each period.
    pub(super) fed: BTreeMap<(usize, usize), Fed>,
    /// The run's periods, and past them more for a plant to run on in.
    pub(super) periods: PeriodEdges,
    /// The table's own plant, where it has one the blend can use; every curve is then a row's own, stone and all.
    pub(super) plant: Option<PlantYields>,
    pub(super) said: Vec<String>,
}

fn column<'a>(t: &'a Table, name: &str) -> Option<&'a TableColumn> {
    t.columns.iter().find(|c| c.name == name).or_else(|| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)))
}

fn number_field<'a>(t: &'a Table, name: &str) -> Option<&'a Vec<Option<f64>>> {
    match &column(t, name)?.values {
        ColumnValues::Number(v) => Some(v),
        ColumnValues::Text(_) => None,
    }
}

pub(super) fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Each row's curve, a table's own fraction set before the Washability table's: the place of each in the curves found,
/// and how many of them are the Washability table's.
struct Curves {
    list: Vec<Curve>,
    of_row: Vec<Option<usize>>,
    from_table: usize,
}

/// The curves of the rows dug (`dug`), each quality in `qualities`' order. A fraction set named `first` is read before the
/// table's others.
fn curves_of(table: &Table, wash: &Washability, dug: &[bool], qualities: &[String], first: Option<&str>) -> Result<Curves, String> {
    let at: Vec<Option<usize>> = qualities.iter().map(|q| wash.qualities.iter().position(|w| same(w, q))).collect();
    let list: Vec<Curve> = wash.curves.iter().map(|c| Curve { fractions: c.curve.fractions.iter().map(|(to, m, v)| (*to, *m, at.iter().map(|k| k.and_then(|k| v[k])).collect())).collect() }).collect();
    let mut out = Curves { from_table: list.len(), list, of_row: vec![None; table.rows()] };
    // A block's own washability first (0111), where it holds any tonnes.
    let mut sets: Vec<_> = table.fraction_sets.iter().collect();
    sets.sort_by_key(|s| Some(s.name.as_str()) != first);
    for set in sets {
        let labels = set.fractions();
        let get = |label: &str, what: &str| number_field(table, &format!("{}\\{label}\\{what}", set.name));
        let tonnes: Vec<Option<&Vec<Option<f64>>>> = labels.iter().map(|l| get(l, "tonnes")).collect();
        let values: Vec<Vec<Option<&Vec<Option<f64>>>>> = labels.iter().map(|l| qualities.iter().map(|q| set.qualities.iter().find(|s| same(s, q)).and_then(|s| get(l, s))).collect()).collect();
        for r in (0..table.rows()).filter(|r| dug[*r]) {
            let t: Vec<f64> = tonnes.iter().map(|c| c.and_then(|c| c[r]).unwrap_or(0.0)).collect();
            let sum: f64 = t.iter().sum();
            if out.of_row[r].is_some() || sum <= 0.0 {
                continue;
            }
            if t.iter().any(|x| *x < 0.0) {
                return Err(format!("{}'s {} has a fraction under 0 t", leaf_words(table, r), set.name));
            }
            let fractions = t.iter().enumerate().map(|(k, x)| (set.cuts.get(k).copied(), x / sum, values[k].iter().map(|c| c.and_then(|c| c[r])).collect())).collect();
            out.of_row[r] = Some(out.list.len());
            out.list.push(Curve { fractions });
        }
    }
    for (k, c) in wash.curves.iter().enumerate() {
        if let Some(name) = c.when.keys().find(|n| !same(n, "range") && column(table, n).is_none()) {
            return Err(format!("washability row {}: {name} isn't a level, field or grouping of the table", c.row));
        }
        let fits = if c.when.is_empty() { (0..table.rows()).collect() } else { rows_fitting(table, &c.when) };
        for r in fits {
            out.of_row[r].get_or_insert(k);
        }
    }
    Ok(out)
}

fn leaf_words(t: &Table, r: usize) -> String {
    zd_core::leaves::levels(t).iter().map(|l| column(t, l).map(|c| words(t, &c.name).swap_remove(r)).unwrap_or_default()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" › ")
}

/// The scheduled table worked out, with the run's groupings (0122) as columns of words beside its levels.
fn table_with_groupings(project: &Project, s: &Schedule, log: &Table, results: &ScheduleResultsView) -> Result<(Table, Vec<Option<usize>>), String> {
    let mut t = part_table(project, s.table)?.ok_or("no table is scheduled, so its coal can't be read")?;
    let leaf_row = super::schedule_fields::leaf_rows(&t, &results.levels, &results.leaves);
    let place = |name: &str| log.columns.iter().position(|c| c.name == name);
    let from = place("Process").map_or(0, |k| k + 1);
    let to = log.columns.iter().position(|c| c.name.starts_with("Done\\")).unwrap_or(from);
    for c in &log.columns[from..to.max(from)] {
        let name = zd_sched::periods::level_said(&c.name);
        if column(&t, name).is_some() {
            continue;
        }
        let said = words(log, &c.name);
        let mut cells = vec![None; t.rows()];
        for (task, w) in said.into_iter().enumerate().filter(|(_, w)| !w.is_empty()) {
            if let Some(r) = leaf_row[results.tasks.leaf[task] as usize] {
                cells[r] = Some(w);
            }
        }
        t.columns.push(TableColumn::text(name, cells));
    }
    Ok((t, leaf_row))
}

/// A scenario's own tables a blend is worked from, read.
struct Given<'a> {
    feeds: &'a [Feed],
    products: &'a [ProductRows],
    wash: &'a Washability,
    plant: Option<&'a PlantRows>,
}

/// The coal of a scenario's run, by source and period, with the curve each part of it is on.
fn coal_dug(project: &Project, schedule: &Object, s: &Schedule, by: &str, given: &Given<'_>) -> Result<Coal, String> {
    let &Given { feeds, products, wash, plant } = given;
    let name = &schedule.name;
    let results = schedule_results(project, schedule.id)?.ok_or_else(|| format!("{name} hasn't been run, so there's no coal to blend: run it first"))?;
    let (output, log) = output_of(project, name).ok_or_else(|| format!("{name} hasn't been run"))?;
    let (table, leaf_row) = table_with_groupings(project, s, log, &results)?;
    let table_name = s.table.and_then(|id| project.object(id)).map(|o| o.name.clone()).unwrap_or_default();
    let tasks = &results.tasks;
    let row_of = |t: usize| leaf_row[tasks.leaf[t] as usize];
    let mut said = Vec::new();
    if let (Some((_, ran)), Some(now)) = (super::schedule_setup::ran_on(&output.attributes), s.table.and_then(|id| project.object(id)))
        && !now.reads_as_at(ran)
    {
        said.push(format!("{table_name} has changed since {name} ran: its coal is read as it is now. Run {name} again to match them."));
    }

    // Which process each feed is, its tasks, and the rows they dug.
    let mut process_of = Vec::new();
    let mut dug = vec![false; table.rows()];
    for f in feeds {
        let p = results.processes.iter().position(|p| same(&p.name, &f.process)).ok_or_else(|| {
            format!("feed row {}: this run has no process {} ({})", f.row, f.process, results.processes.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))
        })?;
        process_of.push(p);
        let mine: Vec<usize> = (0..tasks.leaf.len()).filter(|t| tasks.process[*t] as usize == p).collect();
        let lost = mine.iter().filter(|t| row_of(**t).is_none()).count();
        if lost > 0 {
            return Err(format!("{lost} task{} of {} found no row of {table_name} by its words, so their coal can't be blended", if lost == 1 { "" } else { "s" }, f.process));
        }
        mine.iter().filter_map(|t| row_of(*t)).for_each(|r| dug[r] = true);
    }

    let (mut plant, about) = plant_yields(project, &Asked { table: &table, called: &table_name, dug: &dug, feeds, products, plant })?;
    said.extend(about);
    // The rows blended: all that's dug, or with a plant those it gives a yield.
    let blends: Vec<bool> = (0..table.rows()).map(|r| dug[r] && plant.as_ref().is_none_or(|p| p.washes(r))).collect();

    // The qualities: those the specs name, then the rest the curves give.
    let mut qualities: Vec<String> = Vec::new();
    let in_sets = table.fraction_sets.iter().flat_map(|f| f.qualities.iter());
    let needed = products.iter().flat_map(|p| p.specs.iter().map(|(q, _)| q));
    for q in needed.clone().chain(&wash.qualities).chain(in_sets) {
        if !qualities.iter().any(|x| same(x, q)) {
            qualities.push(q.clone());
        }
    }
    if let Some(p) = &plant {
        let others: Vec<String> = qualities.iter().filter(|q| !same(q, ASH)).cloned().collect();
        if !others.is_empty() {
            said.push(format!("{} left out: {} gives a yield and an ash alone", others.join(", "), p.name));
        }
        qualities.retain(|q| same(q, ASH));
    }
    let curves = curves_of(&table, wash, &dug, &qualities, plant.as_ref().and_then(|p| p.set()))?;
    if let Some(r) = (0..table.rows()).find(|r| blends[*r] && curves.of_row[*r].is_none()) {
        let n = (0..table.rows()).filter(|r| blends[*r] && curves.of_row[*r].is_none()).count();
        return Err(format!("{n} block{} of coal {} no washability, first {}: give it a curve, or add one for everything as a default", if n == 1 { "" } else { "s" }, if n == 1 { "has" } else { "have" }, leaf_words(&table, r)));
    }

    // A quality some coal has no value of can't be blended: refused where a spec needs it, else left out.
    let used: std::collections::BTreeSet<usize> = (0..table.rows()).filter(|r| blends[*r]).filter_map(|r| curves.of_row[r]).collect();
    let mut keep = vec![true; qualities.len()];
    for (q, quality) in qualities.iter().enumerate() {
        let short = used.iter().find(|c| curves.list[**c].fractions.iter().any(|f| f.1 > 0.0 && f.2[q].is_none()));
        let stoned = feeds.iter().find(|f| plant.is_none() && f.stone.is_some() && !f.stone_qualities.keys().any(|k| same(k, quality)));
        if short.is_none() && stoned.is_none() {
            continue;
        }
        if let Some(p) = products.iter().find(|p| p.specs.iter().any(|(x, _)| same(x, quality))) {
            return Err(match (short, stoned) {
                (Some(&c), _) => {
                    let whose = if c < curves.from_table { format!("the washability curve from row {}", wash.curves[c].row) } else { format!("the washability of {}", leaf_words(&table, (0..table.rows()).find(|r| curves.of_row[*r] == Some(c)).unwrap_or(0))) };
                    format!("{} has a spec on {quality}, and {whose} doesn't give it for every fraction", p.name)
                }
                (_, Some(f)) => format!("{} has a spec on {quality}, and feed row {} doesn't say the stone's: add {quality}: to its stone qualities", p.name, f.row),
                _ => unreachable!("one of them is short"),
            });
        }
        if plant.is_some() {
            return Err(format!("some of the coal's washability doesn't give {quality} for every fraction, so what a perfect cut makes of it can't be put beside the plant's"));
        }
        keep[q] = false;
    }
    let mut list = curves.list;
    list.iter_mut().flat_map(|c| &mut c.fractions).for_each(|f| f.2 = f.2.iter().zip(&keep).filter(|(_, k)| **k).map(|(v, _)| *v).collect());
    let qualities: Vec<String> = qualities.into_iter().zip(&keep).filter(|(_, k)| **k).map(|(q, _)| q).collect();
    let own = plant.as_mut().map(|p| p.own_curves(&mut list, &curves.of_row));

    // The periods, a month at the shortest.
    let line = Timeline { start: first_day(log).ok_or_else(|| format!("{name}'s output has no dates"))? };
    // The run's own are the first of them, the same however far they go on.
    let until = results.end_hour + RUN_ON;
    let periods = match by {
        "reporting" => {
            let (rows, why) = reporting_rows(project, schedule.id);
            said.extend(why.map(|w| format!("{w}: the usual reporting periods are used")));
            zd_sched::period_edges(&a_month_at_the_least(&rows), &line, until)
        }
        w => {
            let kind = [("month", PeriodKind::Month), ("quarter", PeriodKind::Quarter), ("year", PeriodKind::Year)].into_iter().find(|(k, _)| *k == w).ok_or_else(|| format!("blend by {w:?}: reporting, month, quarter or year"))?.1;
            zd_sched::kind_edges(kind, &line, until)
        }
    };
    let clocks = unit_clocks(project, schedule.id, output, &results.units);
    let hours = numbers(log, "Hours");
    // Coal kept waiting for trucks is fed as it was dug (0136).
    let trucks = super::schedule_results::KeptTrucks::of(output, log);
    let spans = TaskSpans { unit: &tasks.unit, process: &tasks.process, leaf: &tasks.leaf, start: &tasks.start, finish: &tasks.finish, done: &tasks.done, hours: &hours, trucks: trucks.as_ref().map(super::schedule_results::KeptTrucks::tasks) };

    let mut sources: Vec<Apart> = Vec::new();
    let mut groups: Vec<String> = Vec::new();
    let mut found: HashMap<(usize, String, bool, usize), usize> = HashMap::new();
    let mut fed: BTreeMap<(usize, usize), Fed> = BTreeMap::new();
    // The rows whose coal the plant gives no yield.
    let mut without: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    for (k, f) in feeds.iter().enumerate() {
        let at = format!("feed row {}", f.row);
        let field = |n: &str| number_field(&table, n).ok_or_else(|| format!("{at}: {table_name} has no field of numbers {n}"));
        let digs = &results.processes[process_of[k]].field;
        let quantity = field(digs)?;
        let tonnes = field(f.tonnes.as_ref().unwrap_or(digs))?;
        // A plant's yields have the stone in them.
        let stone = f.stone.as_ref().filter(|_| plant.is_none()).map(|n| field(n)).transpose()?;
        let clean = f.clean.as_ref().map(|n| field(n)).transpose()?;
        let stone_of = |r: usize| stone.and_then(|v| v[r]).unwrap_or(0.0);
        let mut raw: Vec<Option<&Vec<Option<f64>>>> = vec![None; qualities.len()];
        for (q, n) in f.raw.iter().filter(|(q, _)| plant.is_none() || same(q, ASH)) {
            let i = qualities.iter().position(|x| same(x, q)).ok_or_else(|| format!("{at}: raw names {q}, which not every curve gives"))?;
            raw[i] = Some(field(n)?);
        }
        let apart = if f.source.is_empty() { zd_core::leaves::levels(&table).pop().into_iter().collect() } else { f.source.clone() };
        let words_by = |names: &[String], what: &str| -> Result<Vec<Vec<String>>, String> { names.iter().map(|n| column(&table, n).map(|c| words(&table, &c.name)).ok_or_else(|| format!("{at}: {what} names {n}, which isn't a level, field or grouping of {table_name}"))).collect() };
        let together = if f.group.is_empty() { None } else { Some(words_by(&f.group, "feed group")?) };
        let apart = words_by(&apart, "source")?;
        let joined = |list: &[Vec<String>], r: usize| list.iter().map(|w| w[r].as_str()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        // The sources washed together by name: any of the table's, dug in this run or not, so a word mistyped is said.
        if !f.together.is_empty() {
            let every: std::collections::BTreeSet<String> = (0..table.rows()).map(|r| joined(&apart, r).to_lowercase()).collect();
            if let Some(w) = f.together.iter().flatten().find(|w| !every.contains(&w.to_lowercase())) {
                return Err(format!("{at}: feed group names {w}, and no coal of {table_name} is kept apart as that"));
            }
        }
        let named = |n: &str| f.together.iter().find(|l| l.iter().any(|w| same(w, n))).map_or_else(|| n.to_string(), |l| l.join(" + "));
        let mut passes = vec![f.bypass == Bypass::All; table.rows()];
        if let Bypass::Where(when) = &f.bypass {
            if let Some(n) = when.keys().find(|n| !same(n, "range") && column(&table, n).is_none()) {
                return Err(format!("{at}: bypass names {n}, which isn't a level, field or grouping of {table_name}"));
            }
            rows_fitting(&table, when).into_iter().for_each(|r| passes[r] = true);
        }
        let mut of_row: Vec<Option<usize>> = vec![None; table.rows()];
        for t in (0..tasks.leaf.len()).filter(|t| tasks.process[*t] as usize == process_of[k]) {
            let r = row_of(t).expect("found above");
            if of_row[r].is_some() {
                continue;
            }
            let (all, dirt) = (tonnes[r].unwrap_or(0.0), stone_of(r));
            if !(all >= 0.0 && dirt >= 0.0 && dirt <= all * (1.0 + 1e-9)) {
                return Err(format!("{at}: {} has {} t of stone in {} t", leaf_words(&table, r), amount(dirt), amount(all)));
            }
            let n = joined(&apart, r);
            let g = together.as_ref().map_or_else(|| named(&n), |t| joined(t, r));
            let group = groups.iter().position(|x| *x == g).unwrap_or_else(|| {
                groups.push(g);
                groups.len() - 1
            });
            let s = *found.entry((k, n.clone(), passes[r], group)).or_insert_with(|| {
                sources.push(Apart { feed: k, own: n.clone(), name: n, bypass: passes[r], group, first: r });
                sources.len() - 1
            });
            sources[s].first = sources[s].first.min(r);
            of_row[r] = Some(s);
        }
        let mine = |t: usize| tasks.process[t] as usize == process_of[k];
        each_share(spans, &periods.edges, &clocks, mine, |t, period, part| {
            let r = row_of(t).expect("found above");
            // The part of its block's coal a task dug, and of that the part in this period.
            let share = quantity[r].filter(|q| *q > 0.0).map_or(0.0, |q| tasks.done[t] / q) * part;
            let (all, dirt) = (tonnes[r].unwrap_or(0.0) * share, stone_of(r) * share);
            if all <= 0.0 {
                return;
            }
            let e = fed.entry((period, of_row[r].expect("set above"))).or_insert_with(|| Fed { raw: vec![(0.0, 0.0); qualities.len()], ..Fed::default() });
            e.tonnes += all;
            if blends[r] {
                let curve = curves.of_row[r].expect("checked above");
                let its = own.as_ref().map_or(curve, |own| own[r].expect("on a curve, so on its own"));
                *e.coal.entry(its).or_default() += (all - dirt).max(0.0);
                e.stone += dirt;
                if curve < curves.from_table && wash.curves[curve].when.is_empty() {
                    e.on_default += all;
                }
            } else {
                e.no_yield += all;
                without.insert(r);
            }
            if let Some(c) = clean {
                *e.clean.get_or_insert(0.0) += c[r].unwrap_or(0.0) * share;
            }
            for (sum, v) in e.raw.iter_mut().zip(&raw) {
                if let Some(x) = v.and_then(|v| v[r]) {
                    sum.0 += x * all;
                    sum.1 += all;
                }
            }
        });
    }
    // Two sources of one name (from two feeds, in two feed groups, or part of one may go past the plant) say which they are.
    let twice: Vec<(bool, bool)> = sources.iter().map(|a| (sources.iter().filter(|b| b.name == a.name).count() > 1, sources.iter().any(|b| b.name == a.name && b.group != a.group))).collect();
    for (a, (_, apart)) in sources.iter_mut().zip(twice).filter(|(_, t)| t.0) {
        let group = if apart { format!(", {}", groups[a.group]) } else { String::new() };
        a.name = format!("{} ({}{group}{})", a.name, feeds[a.feed].process, if a.bypass { ", may bypass" } else { "" });
    }
    if fed.is_empty() {
        return Err(format!("{name}'s run dug no tonnes of coal to blend"));
    }
    if let (Some(p), Some(first)) = (&plant, without.first()) {
        let sum = |f: fn(&Fed) -> f64| fed.values().map(f).sum::<f64>();
        let (none, all) = (sum(|f| f.no_yield), sum(|f| f.tonnes));
        if none >= all * (1.0 - 1e-9) {
            return Err(format!("{} gives none of the coal dug a yield, first {}: What it makes on {table_name} says why", p.name, leaf_words(&table, *first)));
        }
        said.push(no_yield_said(&p.name, none, all, without.len(), &leaf_words(&table, *first)));
    }
    Ok(Coal { qualities, curves: list, sources, groups, line, fed, periods, plant, said })
}

/// One period blended: which source each of its rows is, the coal and the answer.
pub(super) struct Month {
    pub(super) period: usize,
    /// The sources dug in it, and with a feed rate those on a pile.
    pub(super) of: Vec<usize>,
    /// Each as dug in it: none of its tonnes where it's only on a pile.
    pub(super) sources: Vec<Source>,
    pub(super) blend: Blend,
    /// The best the table's own plant makes of it, with no campaigns, where it has one.
    pub(super) best: Option<AtDensities>,
    cuts_lost: usize,
    /// What the plant can run of it, where the scenario has one.
    pub(super) plan: Option<Plan>,
    /// With a feed rate, the plan its hours and piles allow is `plan`, and this one is a period's coal washed evenly
    /// through it, by the campaign rules alone.
    even: Option<Plan>,
    pub(super) ran: Option<Ran>,
}

impl Month {
    fn dug(&self) -> bool {
        self.sources.iter().any(|s| s.tonnes > 0.0)
    }

    /// Room made for sources on a pile and not dug in it: `of` has every one of its own, in the same order.
    fn with(mut self, of: Vec<usize>, sources: &[Source]) -> Month {
        let at: Vec<usize> = self.of.iter().map(|s| of.iter().position(|x| x == s).expect("dug, so on the pile")).collect();
        let spread = |b: &mut Blend| {
            b.products.iter_mut().flat_map(|p| &mut p.parts).for_each(|a| a.source = at[a.source]);
            let mut left = vec![Left { rejects: 0.0, not_placed: 0.0 }; of.len()];
            at.iter().zip(&b.sources).for_each(|(k, l)| left[*k] = *l);
            b.sources = left;
        };
        spread(&mut self.blend);
        if let Some(b) = &mut self.best {
            spread(&mut b.blend);
            b.washed.iter_mut().for_each(|w| w.0 = at[w.0]);
        }
        self.even.iter_mut().for_each(|p| spread(&mut p.blend));
        let mut dug: Vec<Source> = sources.iter().map(|s| Source { tonnes: 0.0, ..s.clone() }).collect();
        at.iter().zip(self.sources).for_each(|(k, s)| dug[*k] = s);
        Month { of, sources: dug, ..self }
    }

    fn holding(self, ran: Ran) -> Month {
        Month { ran: Some(ran), ..self }
    }

    /// Its plan with its coal washed evenly through it; none where none was dug.
    fn evenly(&self) -> Option<&Plan> {
        self.even.as_ref().or(self.plan.as_ref().filter(|_| self.ran.is_none()))
    }
}

/// How a source's coal is mixed into what's blended, and the order sources are taken in.
pub(super) struct Mixer<'a> {
    coal: &'a Coal,
    rows: &'a [ProductRows],
    /// The stone's qualities, a feed each.
    stone: Vec<Vec<f64>>,
    pub(super) order: Vec<usize>,
    water: Water,
    wash_cost: f64,
}

impl<'a> Mixer<'a> {
    pub(super) fn new(coal: &'a Coal, feeds: &[Feed], rows: &'a [ProductRows], plant: Option<&PlantRows>) -> Self {
        let stone = feeds.iter().map(|f| coal.qualities.iter().map(|q| f.stone_qualities.iter().find(|(k, _)| same(k, q)).map_or(0.0, |(_, x)| *x)).collect()).collect();
        let mut order: Vec<usize> = (0..coal.sources.len()).collect();
        order.sort_by_key(|s| (coal.sources[*s].first, coal.sources[*s].feed, coal.sources[*s].bypass));
        Mixer { coal, rows, stone, order, water: plant.and_then(|p| p.moisture).map_or_else(Water::default, |m| m.water()), wash_cost: plant.map_or(0.0, |p| p.wash_cost) }
    }

    /// A source's coal as it's blended, and whether some of its curves' cuts were lost to mixing them.
    fn source(&self, s: usize, coal_of: &BTreeMap<usize, f64>, dirt: f64, tonnes: f64) -> (Source, bool) {
        let coal = self.coal;
        let a = &coal.sources[s];
        let curves: Vec<(f64, &Curve)> = coal_of.iter().map(|(c, t)| (*t, &coal.curves[*c])).collect();
        let (mut fractions, lost) = mix(&curves, Some((dirt, self.stone[a.feed].as_slice())), coal.qualities.len());
        if fractions.is_empty() {
            // All of it coal the plant gives no yield: a source of none.
            fractions.push(Fraction { to: None, mass: 1.0, qualities: vec![0.0; coal.qualities.len()] });
        }
        // A plant's yields have its losses in them, and a perfect cut has none.
        let own = coal.plant.as_ref();
        let efficiency = self.rows.iter().map(|p| if own.is_some() { 1.0 } else { p.efficiency }).collect();
        (Source { name: a.name.clone(), tonnes, fractions, bypass: a.bypass, efficiency, water: self.water, plant: own.map(|p| p.makes(coal_of.iter())), wash_cost: self.wash_cost }, lost > 0)
    }

    pub(super) fn on_pile(&self, s: usize, h: &Heap) -> Source {
        self.source(s, &h.coal, h.stone, h.tonnes()).0
    }

    /// The sources dug in a period, which each is, and how many lost some of their curves' cuts.
    pub(super) fn dug_in(&self, period: usize) -> (Vec<usize>, Vec<Source>, usize) {
        let (mut of, mut sources, mut cuts_lost) = (Vec::new(), Vec::new(), 0);
        for &s in &self.order {
            let Some(fed) = self.coal.fed.get(&(period, s)) else { continue };
            let (its, lost) = self.source(s, &fed.coal, fed.stone, fed.tonnes - fed.no_yield);
            cuts_lost += usize::from(lost);
            of.push(s);
            sources.push(its);
        }
        (of, sources, cuts_lost)
    }

    /// The same as the plant's campaigns are planned from.
    pub(super) fn to_plan(&self, period: usize, of: &[usize], sources: Vec<Source>) -> Dug {
        let edges = &self.coal.periods;
        Dug { sources, group: of.iter().map(|s| self.coal.sources[*s].group).collect(), days: (edges.ends[period] - edges.edges[period]) / 24.0, limits: None }
    }
}

/// Every period's blend, and a plan by price beside the same by rank. Periods are solved side by side, a thread each up to the machine's: each is its own programme.
fn blended(coal: &Coal, feeds: &[Feed], rows: &[ProductRows], goods: &Goods, plant: Option<&PlantRows>, rated: Option<&Rated>) -> Result<(Vec<Month>, Option<Beside>), String> {
    let products = goods.chosen();
    let mixer = Mixer::new(coal, feeds, rows, plant);
    let empty = |period: usize| Month { period, of: Vec::new(), sources: Vec::new(), blend: Blend { products: Vec::new(), sources: Vec::new() }, best: None, cuts_lost: 0, plan: None, even: None, ran: None };
    let one = |period: usize| -> Result<Option<Month>, String> {
        let (of, sources, cuts_lost) = mixer.dug_in(period);
        let mut m = Month { of, sources, cuts_lost, ..empty(period) };
        if m.sources.is_empty() {
            return Ok(None);
        }
        let said = |e: String| format!("{}: {e}", coal.periods.labels[period]);
        m.blend = ideal(&m.sources, &products[period], &Highs).map_err(said)?;
        let two = plant.is_some_and(|p| p.plant.two);
        m.best = coal.plant.as_ref().map(|p| at_the_plant(&m.sources, &products[period], &p.densities, two, &Highs)).transpose().map_err(said)?;
        Ok(Some(m))
    };
    let mut months: Vec<Month> = zd_sched::side_by_side(coal.fed.keys().next_back().map_or(0, |k| k.0 + 1), one).into_iter().filter_map(Result::transpose).collect::<Result<_, _>>()?;
    let Some(plant) = plant else { return Ok((months, None)) };
    let dug: Vec<Dug> = months.iter().map(|m| mixer.to_plan(m.period, &m.of, m.sources.clone())).collect();
    let of_dug: Vec<Vec<Product>> = months.iter().map(|m| products[m.period].clone()).collect();
    let even = || campaign_plans(&dug, &of_dug, &plant.plant, &Highs).map_err(|(n, e)| format!("{}: {e}", coal.periods.labels[months[n].period]));
    let Some(rated) = rated else {
        let plans = even()?;
        months.iter_mut().zip(plans).for_each(|(m, p)| m.plan = Some(p));
        return Ok((months, None));
    };
    // The two side by side: the run goes a period after another, so it's the longer.
    let (evens, runs) = std::thread::scope(|scope| {
        let evens = scope.spawn(even);
        let runs = ran(coal, &mixer.order, &[&products], plant, rated, &|s, h| mixer.on_pile(s, h));
        (evens.join().expect("a plan's thread"), runs)
    });
    months.iter_mut().zip(evens?).for_each(|(m, p)| m.even = Some(p));
    let mut dug: BTreeMap<usize, Month> = months.into_iter().map(|m| (m.period, m)).collect();
    let nothing = || rows.iter().map(|_| Made { tonnes: 0.0, qualities: vec![None; coal.qualities.len()], parts: Vec::new(), specs: Vec::new(), unmet: Vec::new(), cut_adds: 0.0, open: true }).collect();
    let runs = runs?.swap_remove(0);
    let months = runs
        .ran
        .into_iter()
        .map(|r| {
            let none = || Blend { products: nothing(), sources: Vec::new() };
            let m = dug.remove(&r.period).unwrap_or_else(|| Month { blend: none(), best: coal.plant.as_ref().map(|_| AtDensities { blend: none(), washed: Vec::new() }), ..empty(r.period) });
            Month { plan: Some(r.plan.clone()), ran: None, ..m }.with(r.of.iter().map(|k| mixer.order[*k]).collect(), &r.sources).holding(r)
        })
        .collect();
    Ok((months, runs.beside))
}

/// A spec in words: `ash at most 10`.
fn spec_words((quality, limit): &(String, Limit)) -> String {
    match limit {
        Limit::AtLeast(x) => format!("{quality} at least {x}"),
        Limit::AtMost(x) => format!("{quality} at most {x}"),
    }
}

/// A highest cut in words: `highest cut 1.6`.
fn cut_words(cut: f64) -> String {
    format!("highest cut {cut}")
}

/// What band of density each fraction is, lightest first: `under 1.4`, `1.4 to 1.6`, `over 1.6`, then `stone` where the
/// last is dilution; the whole of a curve with no cuts is `all of it`.
fn bands(s: &Source, stone: bool) -> Vec<String> {
    let mut from: Option<f64> = None;
    let last = s.fractions.len() - 1;
    let band = |(k, f): (usize, &zd_sched::blend::Fraction)| match (f.to, from) {
        _ if stone && k == last => "stone".to_string(),
        (Some(to), None) => {
            from = Some(to);
            format!("under {to}")
        }
        (Some(to), Some(at)) => {
            from = Some(to);
            format!("{at} to {to}")
        }
        (None, Some(at)) => format!("over {at}"),
        (None, None) => "all of it".into(),
    };
    s.fractions.iter().enumerate().map(band).collect()
}

/// Where a highest cut, or a plant's density, isn't one of the cuts the coal is washed at: the lighter one it's read as, or none under it.
fn cut_read_as(cut: f64, months: &[Month]) -> Option<Option<f64>> {
    let cuts = || months.iter().flat_map(|m| &m.sources).flat_map(|s| &s.fractions).filter_map(|f| f.to);
    if cuts().any(|c| (c - cut).abs() <= SAME_CUT) {
        return None;
    }
    Some(cuts().filter(|c| *c < cut).reduce(f64::max))
}

/// Why a product each of whose specs some coal meets wasn't made.
const NONE_LEFT: &str = "none made: the coal went to products before it, or meets its specs one at a time and not together";
/// A spec holds a product back where easing it by one unit is worth this part of the product, at the least: of its tonnes, or by
/// price of what they'd sell for at the dearest (`Goods::a_tonne`).
const HOLDS: f64 = 1e-6;

pub(super) fn some(w: String) -> Option<String> {
    Some(w).filter(|w| !w.is_empty())
}

pub(super) fn table_of(columns: Vec<TableColumn>, levels: usize) -> Result<Table, String> {
    let levels = columns.iter().take(levels).map(|c| TableLevel::new(&c.name)).collect();
    let mut t = Table { columns, ..Table::default() };
    t.start_levels(levels);
    t.check()?;
    Ok(t)
}

/// What held a product back, its specs, its highest cut or what sells, or why none was made; `none` says the last, and `all` that no spec did.
fn why_so(m: &zd_sched::blend::Made, p: &ProductRows, product: &Product, a_tonne: f64, none: impl Fn() -> String, all: &str) -> String {
    if m.tonnes <= 0.0 {
        return none();
    }
    let mut held: Vec<String> = m.specs.iter().filter(|s| s.worth > m.tonnes * a_tonne * HOLDS).map(|s| spec_words(&p.specs[s.spec])).collect();
    held.extend(p.highest_cut.filter(|_| m.cut_adds > 0.0).map(cut_words));
    held.extend(product.most_tonnes.filter(|t| m.tonnes >= t * (1.0 - HOLDS)).map(|t| format!("the most that sells, {} t", amount(t))));
    if held.is_empty() { all.into() } else { format!("held back by {}", held.join(", ")) }
}

/// No spec holds a product back.
const ALL_THERE_WAS: &str = "all the coal there was for it";
/// The same by price, where there may be more coal for it that's worth more in another product, or less than washing it.
const ALL_THAT_PAYS: &str = "all that pays";
/// Why one wasn't made by price.
const NONE_PAYS: &str = "none made: it doesn't pay, or its coal meets its specs one at a time and not together";

/// The words for a product no spec holds back, and for one whose every spec some coal meets and none was made of.
fn unheld(by_price: bool) -> (&'static str, &'static str) {
    if by_price { (ALL_THAT_PAYS, NONE_PAYS) } else { (ALL_THERE_WAS, NONE_LEFT) }
}

/// The same in the plant's run, where its hours or the trains may be what stops it.
fn all_run(ran: Option<&Ran>, all: &'static str) -> &'static str {
    match ran.map(|r| r.held) {
        Some(Held::Hours) => "the plant ran every hour it had",
        Some(Held::Trains) => "product piles full, waiting for trains",
        Some(Held::Kept) => "coal kept for later, when it's worth more",
        _ => all,
    }
}

/// Why the campaign plan makes none of a product.
fn none_planned(m: &zd_sched::blend::Made, p: &ProductRows, plan: &Plan, ran: Option<&Ran>, left: &str) -> String {
    let unmet: Vec<String> = m.unmet.iter().map(|s| spec_words(&p.specs[*s])).collect();
    if ran.is_some_and(|r| r.of.is_empty()) {
        "none made: no coal waiting".into()
    } else if ran.is_some_and(|r| r.hours <= 0.0) {
        "none made: the plant had no hours".into()
    } else if !m.open && !plan.too_little.is_empty() {
        "none made: no feed group has a shortest campaign's coal that floats at the plant's densities for it".into()
    } else if !m.open {
        "none made: nothing floats at the plant's densities for it".into()
    } else if !unmet.is_empty() {
        format!("none made: no campaign meets {}", unmet.join(", "))
    } else {
        left.into()
    }
}

/// Why the plant makes none of a product at the best of its densities.
fn none_at_plant(n: &Month, m: &Made, p: &ProductRows, left: &str) -> String {
    let unmet: Vec<String> = m.unmet.iter().map(|s| spec_words(&p.specs[*s])).collect();
    if !n.dug() {
        "none made: no coal dug that the plant gives a yield".into()
    } else if !m.open {
        format!("none made: the plant makes nothing at its densities{}", p.highest_cut.map(|c| format!(" for its {}", cut_words(c))).unwrap_or_default())
    } else if !unmet.is_empty() {
        format!("none made: at none of its densities does the plant meet {}", unmet.join(", "))
    } else {
        left.into()
    }
}

/// What `blend coal`'s columns of the coal the plant washes at a density start with.
pub(super) const PLANT_WASHED_AT: &str = "Plant washed at ";
/// Tonnes under which a density wasn't used: a solver's rounding.
const NOTHING_AT: f64 = 0.5;

/// `blend products`, `blend specs`, `blend coal` and `blend fractions`, in that order.
fn written(coal: &Coal, rows: &[ProductRows], months: &[Month], goods: &Goods) -> Result<[Table; 4], String> {
    // What easing a limit adds is money where products are made by price, and tonnes where they're made by rank.
    let unit = |by_price: bool| if by_price { "$" } else { "t" };
    let ((all, left), (plan_all, plan_left)) = (unheld(goods.by_price), unheld(goods.plan_by_price()));
    let (a_tonne, plan_a_tonne) = (goods.a_tonne(goods.by_price), goods.a_tonne(goods.plan_by_price()));
    let of = |m: &Month| &goods.by_period[m.period];
    let of_period = |list: &[String]| -> Vec<Option<String>> { months.iter().flat_map(|m| std::iter::repeat_n(some(list[m.period].clone()), rows.len())).collect() };
    let edges = &coal.periods;
    let by_mass = || FieldRule::WeightedBy(WeightBy::field("Tonnes"));

    let made = || months.iter().flat_map(|m| m.blend.products.iter().zip(rows));
    let mut products = vec![
        TableColumn::text("Period", of_period(&edges.labels)),
        TableColumn::text("Product", made().map(|(_, p)| some(p.name.clone())).collect()),
        TableColumn::text("From", of_period(&edges.from)),
        TableColumn::text("To", of_period(&edges.to)),
        TableColumn::number("Rank", "", made().map(|(_, p)| Some(f64::from(p.rank))).collect()),
        TableColumn::adding("Tonnes", "t", FieldRule::AddsUp, made().map(|(m, _)| Some(m.tonnes)).collect()),
    ];
    for (q, name) in coal.qualities.iter().enumerate() {
        products.push(TableColumn::adding(name, "", by_mass(), made().map(|(m, _)| m.qualities[q]).collect()));
    }
    // The densest coal washed into it, and what its highest cut costs its rank.
    let densest = || months.iter().flat_map(|m| m.blend.products.iter().map(|p| p.densest(&m.sources).flatten()));
    products.push(TableColumn::number("Highest cut", "", made().map(|(_, p)| p.highest_cut).collect()));
    products.push(TableColumn::number("Densest cut used", "", densest().collect()));
    products.push(TableColumn::adding("Highest cut costs", unit(goods.by_price), FieldRule::AddsUp, made().map(|(m, _)| Some(m.cut_adds)).collect()));
    for (name, on, get) in [("Least tonnes", rows.iter().any(|p| p.least.is_some()), (|p| p.least_tonnes) as fn(&Product) -> Option<f64>), ("Most tonnes", rows.iter().any(|p| p.most.is_some()), |p| p.most_tonnes)] {
        if on {
            products.push(TableColumn::adding(name, "t", FieldRule::AddsUp, months.iter().flat_map(|m| of(m).iter().map(get)).collect()));
        }
    }
    products.push(TableColumn::text("Why", months.iter().flat_map(|n| n.blend.products.iter().zip(rows).zip(of(n)).map(move |((m, p), x)| Some(why_so(m, p, x, a_tonne, || if n.dug() { none_made(m, p, left) } else { "none made: no coal dug".into() }, all)))).collect()));
    // What each sells for as it's made, its price moved by its quality.
    let value = |name: &str, blend: &dyn Fn(&Month) -> Option<Vec<f64>>| TableColumn::adding(name, "$", FieldRule::AddsUp, months.iter().flat_map(|m| blend(m).map_or_else(|| vec![Some(0.0); rows.len()], |v| v.into_iter().map(Some).collect())).collect());
    if goods.valued {
        products.push(TableColumn::number("Price", "$/t", months.iter().flat_map(|m| of(m).iter().map(|p| p.price.as_ref().map(|p| p.tonne))).collect()));
        products.push(value("Value", &|m| Some(m.blend.sells_for(of(m)))));
    }
    if coal.plant.is_some() {
        let best = || months.iter().filter_map(|m| m.best.as_ref()).flat_map(|b| b.blend.products.iter().zip(rows));
        products.push(TableColumn::adding("Plant tonnes", "t", FieldRule::AddsUp, best().map(|(m, _)| Some(m.tonnes)).collect()));
        for (q, name) in coal.qualities.iter().enumerate() {
            products.push(TableColumn::adding(&format!("Plant {name}"), "", FieldRule::WeightedBy(WeightBy::field("Plant tonnes")), best().map(|(m, _)| m.qualities[q]).collect()));
        }
        let densest = |m: &Month, p: &Made| p.parts.iter().flat_map(|a| a.washed.iter().zip(m.sources[a.source].plant.iter().flatten())).filter(|(t, _)| **t > NOTHING_AT).map(|(_, s)| s.density).reduce(f64::max);
        products.push(TableColumn::number("Plant densest cut used", "", months.iter().flat_map(|m| m.best.iter().flat_map(move |b| b.blend.products.iter().map(move |p| densest(m, p)))).collect()));
        products.push(TableColumn::text("Plant why", months.iter().flat_map(|n| n.best.iter().flat_map(move |b| b.blend.products.iter().zip(rows).zip(of(n)).map(move |((m, p), x)| Some(why_so(m, p, x, a_tonne, || none_at_plant(n, m, p, left), all))))).collect()));
        if goods.valued {
            products.push(value("Plant value", &|m| m.best.as_ref().map(|b| b.blend.sells_for(of(m)))));
        }
    }
    let planned = months.iter().all(|m| m.plan.is_some());
    if planned {
        let plans = || months.iter().filter_map(|m| m.plan.as_ref()).flat_map(|plan| rows.iter().enumerate().map(move |(k, p)| (plan, k, p, &plan.blend.products[k])));
        // By its densities, then its campaign rules too, both with every period's coal washed evenly through it.
        let evenly = |f: &dyn Fn(&Plan, usize) -> f64| months.iter().flat_map(|m| (0..rows.len()).map(move |k| (m, k))).map(|(m, k)| Some(m.evenly().map_or(0.0, |p| f(p, k)))).collect();
        products.push(TableColumn::adding("At plant densities", "t", FieldRule::AddsUp, evenly(&|p, k| p.at_densities[k])));
        if months.iter().any(|m| m.ran.is_some()) {
            products.push(TableColumn::adding("With its campaigns", "t", FieldRule::AddsUp, evenly(&|p, k| p.blend.products[k].tonnes)));
        }
        products.push(TableColumn::adding("Plan tonnes", "t", FieldRule::AddsUp, plans().map(|(.., m)| Some(m.tonnes)).collect()));
        for (q, name) in coal.qualities.iter().enumerate() {
            products.push(TableColumn::adding(&format!("Plan {name}"), "", FieldRule::WeightedBy(WeightBy::field("Plan tonnes")), plans().map(|(.., m)| m.qualities[q]).collect()));
        }
        products.push(TableColumn::text("Plan why", months.iter().flat_map(|n| n.plan.iter().flat_map(move |plan| plan.blend.products.iter().zip(rows).zip(of(n)).map(move |((m, p), x)| Some(why_so(m, p, x, plan_a_tonne, || none_planned(m, p, plan, n.ran.as_ref(), plan_left), all_run(n.ran.as_ref(), plan_all)))))).collect()));
        if goods.valued {
            if months.iter().any(|m| m.ran.is_some()) {
                products.push(value("With its campaigns value", &|m| m.evenly().map(|p| p.blend.sells_for(of(m)))));
            }
            products.push(value("Plan value", &|m| m.plan.as_ref().map(|p| p.blend.sells_for(of(m)))));
        }
    }

    type Of<'a> = (usize, &'a ProductRows, usize, &'a zd_sched::blend::Made);
    let plan_specs: Vec<Of<'_>> = months.iter().filter_map(|m| m.plan.as_ref().map(|p| (m.period, p))).flat_map(|(period, plan)| plan.blend.products.iter().zip(rows).flat_map(move |(made, p)| (0..p.specs.len()).map(move |s| (period, p, s, made)))).collect();
    let specs: Vec<Of<'_>> = months.iter().flat_map(|m| m.blend.products.iter().zip(rows).flat_map(move |(made, p)| (0..p.specs.len()).map(move |s| (m.period, p, s, made)))).collect();
    let met = |s: usize, m: &zd_sched::blend::Made| m.specs.iter().find(|x| x.spec == s).cloned();
    let limit = |p: &ProductRows, s: usize, least: bool| match p.specs[s].1 {
        Limit::AtLeast(x) if least => Some(x),
        Limit::AtMost(x) if !least => Some(x),
        _ => None,
    };
    let easing = |list: &[Of<'_>], a_tonne: f64| -> Vec<Option<f64>> { list.iter().map(|x| met(x.2, x.3).map(|m| if m.worth > x.3.tonnes * a_tonne * HOLDS { m.worth } else { 0.0 })).collect() };
    let came_to = |list: &[Of<'_>]| -> Vec<Option<f64>> { list.iter().map(|x| met(x.2, x.3).map(|m| m.value)).collect() };
    let mut specs = vec![
        TableColumn::text("Period", specs.iter().map(|x| Some(edges.labels[x.0].clone())).collect()),
        TableColumn::text("Product", specs.iter().map(|x| Some(x.1.name.clone())).collect()),
        TableColumn::text("Quality", specs.iter().map(|x| Some(x.1.specs[x.2].0.clone())).collect()),
        TableColumn::number("At least", "", specs.iter().map(|x| limit(x.1, x.2, true)).collect()),
        TableColumn::number("At most", "", specs.iter().map(|x| limit(x.1, x.2, false)).collect()),
        TableColumn::number("Came to", "", came_to(&specs)),
        TableColumn::number("Worth of easing by one", unit(goods.by_price), easing(&specs, a_tonne)),
        TableColumn::text(
            "Said",
            specs
                .iter()
                .map(|x| {
                    let what = match met(x.2, x.3) {
                        Some(m) if m.worth > x.3.tonnes * a_tonne * HOLDS => "holds it back",
                        Some(_) => "met",
                        None if x.3.unmet.contains(&x.2) => "no coal meets it",
                        None => "none made",
                    };
                    Some(if approximate(&x.1.specs[x.2].0) { format!("{what}; approximate, averaged by mass") } else { what.to_string() })
                })
                .collect(),
        ),
    ];

    if coal.plant.is_some() {
        let best: Vec<Of<'_>> = months.iter().filter_map(|m| m.best.as_ref().map(|b| (m.period, &b.blend))).flat_map(|(period, b)| b.products.iter().zip(rows).flat_map(move |(made, p)| (0..p.specs.len()).map(move |s| (period, p, s, made)))).collect();
        specs.push(TableColumn::number("Plant came to", "", came_to(&best)));
        specs.push(TableColumn::number("Plant worth of easing by one", unit(goods.by_price), easing(&best, a_tonne)));
    }
    if planned {
        specs.push(TableColumn::number("Plan came to", "", came_to(&plan_specs)));
        specs.push(TableColumn::number("Plan worth of easing by one", unit(goods.plan_by_price()), easing(&plan_specs, plan_a_tonne)));
    }

    let coal_rows: Vec<(&Month, usize)> = months.iter().flat_map(|m| (0..m.sources.len()).map(move |k| (m, k))).collect();
    let fed = |m: &Month, k: usize| &coal.fed[&(m.period, m.of[k])];
    let adds = |name: &str, f: &dyn Fn(&Month, usize) -> f64| TableColumn::adding(name, "t", FieldRule::AddsUp, coal_rows.iter().map(|(m, k)| Some(f(m, *k))).collect());
    let mut sources = vec![
        TableColumn::text("Period", coal_rows.iter().map(|(m, _)| Some(edges.labels[m.period].clone())).collect()),
        TableColumn::text("Source", coal_rows.iter().map(|(m, k)| some(m.sources[*k].name.clone())).collect()),
        adds("Tonnes", &|m, k| m.sources[k].tonnes + fed(m, k).no_yield),
        adds("Stone", &|m, k| fed(m, k).stone),
        adds("On a default curve", &|m, k| fed(m, k).on_default),
    ];
    for (q, name) in coal.qualities.iter().enumerate() {
        sources.push(TableColumn::adding(&format!("Raw {name}"), "", by_mass(), coal_rows.iter().map(|(m, k)| (m.sources[*k].tonnes > 0.0 || fed(m, *k).no_yield <= 0.0).then(|| m.sources[*k].raw(q))).collect()));
        if coal.fed.values().any(|f| f.raw[q].1 > 0.0) {
            sources.push(TableColumn::adding(&format!("Reserves {name}"), "", by_mass(), coal_rows.iter().map(|(m, k)| reserves_of(fed(m, *k), q)).collect()));
        }
    }
    if coal.plant.is_some() {
        sources.push(adds("No plant yield", &|m, k| fed(m, k).no_yield));
    }
    let into = |b: &Blend, p: usize, k: usize| b.products[p].parts.iter().filter(|a| a.source == k).map(|a| a.washed.iter().sum::<f64>() + a.bypassed).fold(0.0, |x, y| x + y);
    for (p, row) in rows.iter().enumerate() {
        sources.push(adds(&format!("Into {}", row.name), &|m, k| into(&m.blend, p, k)));
    }
    sources.push(adds("Rejects", &|m, k| m.blend.sources[k].rejects));
    sources.push(adds("Not placed", &|m, k| m.blend.sources[k].not_placed + fed(m, k).no_yield));
    // What washing it costs, where products are valued.
    let costs = |name: &str, washed: &dyn Fn(&Month) -> Vec<f64>| TableColumn::adding(name, "$", FieldRule::AddsUp, months.iter().flat_map(washed).map(|t| Some(t * goods.wash_cost)).collect());
    if goods.valued {
        sources.push(costs("Wash cost", &|m| m.blend.washed(&m.sources)));
    }
    let wet = months.iter().flat_map(|m| &m.sources).any(|s| s.water != Water::default());
    if wet {
        sources.push(adds("Water added", &|m, k| water_added(&m.blend, &m.sources, k)));
    }
    if coal.fed.values().any(|f| f.clean.is_some()) {
        sources.push(TableColumn::adding("Reserves clean coal", "t", FieldRule::AddsUp, coal_rows.iter().map(|(m, k)| fed(m, *k).clean).collect()));
    }
    if coal.plant.is_some() {
        fn at(m: &Month) -> &AtDensities {
            m.best.as_ref().expect("worked out for every period with a plant")
        }
        fn best(m: &Month) -> &Blend {
            &at(m).blend
        }
        for (p, row) in rows.iter().enumerate() {
            sources.push(adds(&format!("Plant into {}", row.name), &|m, k| into(best(m), p, k)));
        }
        sources.push(adds("Plant rejects", &|m, k| best(m).sources[k].rejects));
        if goods.valued {
            sources.push(costs("Plant wash cost", &|m| best(m).washed(&m.sources)));
        }
        sources.push(adds("Plant not placed", &|m, k| best(m).sources[k].not_placed + fed(m, k).no_yield));
        if wet {
            sources.push(adds("Plant water added", &|m, k| water_added(best(m), &m.sources, k)));
        }
        // The coal it washes at each density, or at two where the sinks are washed again.
        let mut washes: Vec<Wash> = Vec::new();
        for (_, w, _) in months.iter().flat_map(|m| &at(m).washed) {
            if !washes.contains(w) {
                washes.push(*w);
            }
        }
        washes.sort_by(|a, b| a.first.total_cmp(&b.first).then(a.second.unwrap_or(0.0).total_cmp(&b.second.unwrap_or(0.0))));
        for w in washes {
            let words = w.second.map_or_else(|| set_at(w.first), |d| format!("{} then {}", set_at(w.first), set_at(d)));
            sources.push(adds(&format!("{PLANT_WASHED_AT}{words}"), &|m, k| at(m).washed.iter().filter(|x| x.0 == k && x.1 == w).map(|x| x.2).fold(0.0, |a, b| a + b)));
        }
    }
    if planned {
        fn of(m: &Month) -> &Blend {
            &m.plan.as_ref().expect("planned").blend
        }
        sources.push(TableColumn::text("Feed group", coal_rows.iter().map(|(m, k)| some(coal.groups[coal.sources[m.of[*k]].group].clone())).collect()));
        for (p, row) in rows.iter().enumerate() {
            sources.push(adds(&format!("Plan into {}", row.name), &|m, k| into(of(m), p, k)));
        }
        sources.push(adds("Plan rejects", &|m, k| of(m).sources[k].rejects));
        if goods.valued {
            if months.iter().any(|m| m.ran.is_some()) {
                sources.push(costs(EVEN_WASH_COST, &|m| m.evenly().map_or_else(|| vec![0.0; m.sources.len()], |p| p.blend.washed(&m.sources))));
            }
            sources.push(costs("Plan wash cost", &|m| of(m).washed(m.ran.as_ref().map_or(&m.sources, |r| &r.sources))));
        }
        if months.iter().any(|m| m.ran.is_some()) {
            // What a pile has waits for the next period, so only what's there at the end isn't placed.
            let last = months.last().map(|m| m.period);
            let run = |m: &Month, f: fn(&Ran) -> &Vec<f64>, k: usize| m.ran.as_ref().map_or(0.0, |r| f(r)[k]);
            sources.push(adds("Plan not placed", &|m, k| if Some(m.period) == last { run(m, |r| &r.end, k) } else { 0.0 } + fed(m, k).no_yield));
            if wet {
                sources.push(adds("Plan water added", &|m, k| m.ran.as_ref().map_or(0.0, |r| water_added(of(m), &r.sources, k))));
            }
            for (name, f) in [("On its pile at the start", (|r| &r.start) as fn(&Ran) -> &Vec<f64>), ("On its pile at the end", |r| &r.end)] {
                sources.push(TableColumn::number(name, "t", coal_rows.iter().map(|(m, k)| Some(run(m, f, *k))).collect()));
            }
        } else {
            sources.push(adds("Plan not placed", &|m, k| of(m).sources[k].not_placed + fed(m, k).no_yield));
            if wet {
                sources.push(adds("Plan water added", &|m, k| water_added(of(m), &m.sources, k)));
            }
        }
    }
    Ok([table_of(products, 2)?, table_of(specs, 3)?, table_of(sources, 2)?, fractions_written(coal, rows, months)?])
}

/// `blend campaigns`: a row a campaign, in the order they run, with what it washed and what it made.
fn campaigns_written(coal: &Coal, rows: &[ProductRows], months: &[Month]) -> Result<Table, String> {
    let at: Vec<(&Month, usize, &zd_sched::campaign::Campaign)> = months.iter().filter_map(|m| m.plan.as_ref().map(|p| (m, p))).flat_map(|(m, p)| p.campaigns.iter().enumerate().map(move |(n, c)| (m, n, c))).collect();
    let text = |name: &str, f: &dyn Fn(&Month, usize, &zd_sched::campaign::Campaign) -> String| TableColumn::text(name, at.iter().map(|(m, n, c)| some(f(m, *n, c))).collect());
    let number = |name: &str, unit: &str, f: &dyn Fn(&zd_sched::campaign::Campaign) -> Option<f64>| TableColumn::number(name, unit, at.iter().map(|(.., c)| f(c)).collect());
    let adds = |name: &str, unit: &str, f: &dyn Fn(&zd_sched::campaign::Campaign) -> Option<f64>| TableColumn::adding(name, unit, FieldRule::AddsUp, at.iter().map(|(.., c)| f(c)).collect());
    // To the nearest minute: `when` drops the part of one, and a solver's midnight may be a hair under.
    let when = |m: &Month, day: f64| zd_sched::calendar::when(coal.line.at(((coal.periods.edges[m.period] + day * 24.0) * 60.0).round() / 60.0));
    let mut out = vec![
        text("Period", &|m, _, _| coal.periods.labels[m.period].clone()),
        text("Campaign", &|_, n, _| (n + 1).to_string()),
        text("Feed group", &|_, _, c| coal.groups[c.group].clone()),
        number("Density", "", &|c| Some(c.wash.first)),
        number("Second density", "", &|c| c.wash.second),
        text("Into", &|_, _, c| rows[c.lots[0].product].name.clone()),
        text("Second into", &|_, _, c| c.lots.get(1).map(|l| rows[l.product].name.clone()).unwrap_or_default()),
        text("From", &|m, _, c| when(m, c.starts)),
        text("To", &|m, _, c| when(m, c.starts + c.days)),
        number("Start day", "d", &|c| Some(c.starts)),
        adds("Days", "d", &|c| Some(c.days)),
        adds("Fed", "t", &|c| Some(c.fed)),
        adds("Made", "t", &|c| Some(c.lots[0].tonnes)),
        adds("Second made", "t", &|c| c.lots.get(1).map(|l| l.tonnes)),
    ];
    for (l, made) in [(0, "Made"), (1, "Second made")] {
        for (q, name) in coal.qualities.iter().enumerate() {
            let by = FieldRule::WeightedBy(WeightBy::field(made));
            out.push(TableColumn::adding(&format!("{made} {name}"), "", by, at.iter().map(|(.., c)| c.lots.get(l).map(|x| x.qualities[q])).collect()));
        }
    }
    table_of(out, 2)
}

/// What the best of the table's own plant came to in words: each product beside a perfect cut of the same coal, and where the
/// coal went.
fn best_said(coal: &Coal, rows: &[ProductRows], months: &[Month]) -> Vec<String> {
    let Some(plant) = &coal.plant else { return Vec::new() };
    let of: Vec<(&Month, &Blend)> = months.iter().filter_map(|m| m.best.as_ref().map(|b| (m, &b.blend))).collect();
    let sum = |f: &dyn Fn(&Month, &Blend) -> f64| of.iter().map(|(m, b)| f(m, b)).fold(0.0, |a, b| a + b);
    let mut out = Vec::new();
    for (k, row) in rows.iter().enumerate() {
        let (made, perfect) = (sum(&|_, b| b.products[k].tonnes), sum(&|m, _| m.blend.products[k].tonnes));
        let mean = |q: usize| sum(&|_, b| b.products[k].qualities[q].unwrap_or(0.0) * b.products[k].tonnes) / made;
        let at: Vec<String> = coal.qualities.iter().enumerate().filter(|_| made > 0.0).map(|(q, name)| format!("{name} {:.2}", mean(q))).collect();
        let at = if at.is_empty() { String::new() } else { format!(" at {}", at.join(", ")) };
        out.push(format!("{} by {}: {} t{at}, {}", row.name, plant.words(), amount(made), if (perfect - made).abs() <= 0.5 { "the same as a perfect cut".into() } else { format!("{} t {} than a perfect cut", amount((perfect - made).abs()), if made < perfect { "less" } else { "more" }) }));
    }
    let rejects = sum(&|_, b| b.sources.iter().map(|l| l.rejects).sum());
    let left = sum(&|_, b| b.sources.iter().map(|l| l.not_placed).sum()) + coal.fed.values().map(|f| f.no_yield).sum::<f64>();
    out.push(format!("{}: {} t rejects and {} t not placed", plant.name, amount(rejects), amount(left)));
    out
}

/// What the campaign plan came to in words: each product beside the ideal, what the densities and the rules cost, and what
/// the plant couldn't wash.
fn plan_said(coal: &Coal, rows: &[ProductRows], months: &[Month], given: &PlantRows) -> Vec<String> {
    let plant = &given.plant;
    let plans: Vec<(&Month, &Plan)> = months.iter().filter_map(|m| m.plan.as_ref().map(|p| (m, p))).collect();
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let campaigns: usize = plans.iter().map(|p| p.1.campaigns.len()).sum();
    let changes: usize = plans.iter().map(|p| p.1.changes).sum();
    let densities: Vec<String> = plant.densities.iter().map(f64::to_string).collect();
    let mut out = vec![format!(
        "the campaign plan, at {}{}: {campaigns} campaign{}, {changes} density change{}{}{}",
        densities.join(", "),
        if plant.two { ", two products a wash" } else { "" },
        s(campaigns),
        s(changes),
        if plant.shortest > 0.0 { format!(", none under {} day{}", plant.shortest, if plant.shortest == 1.0 { "" } else { "s" }) } else { String::new() },
        if given.rate.is_some() { "" } else { "; a period's coal is washed evenly through it" }
    )];
    for (k, row) in rows.iter().enumerate() {
        let sum = |f: &dyn Fn(&Month, &Plan) -> f64| plans.iter().map(|(m, p)| f(m, p)).fold(0.0, |a, b| a + b);
        let evenly = |f: &dyn Fn(&Plan) -> f64| sum(&|m, _| m.evenly().map_or(0.0, f));
        let (ideal, at, rules, plan) = (sum(&|m, _| m.blend.products[k].tonnes), evenly(&|p| p.at_densities[k]), evenly(&|p| p.blend.products[k].tonnes), sum(&|_, p| p.blend.products[k].tonnes));
        // Under half a tonne is the solver's.
        let apart = |more: f64, less: f64| if more - less > 0.5 { format!("{} t less", amount(more - less)) } else if less - more > 0.5 { format!("{} t more", amount(less - more)) } else { "no change".into() };
        out.push(format!("{} in the plan: {} t, against {} t; the plant's densities {}, its campaign rules {}{}", row.name, amount(plan), amount(ideal), apart(ideal, at), apart(at, rules), if given.rate.is_some() { format!(", its hours, piles and trains {}", apart(rules, plan)) } else { String::new() }));
    }
    for d in plant.densities.iter().filter(|_| coal.plant.is_none()) {
        match cut_read_as(*d, months) {
            Some(Some(to)) => out.push(format!("the plant's {d} is read as {to}, as no coal is cut at {d}")),
            Some(None) => out.push(format!("nothing floats at the plant's {d}: it's under every cut")),
            None => {}
        }
    }
    let mut short: BTreeMap<usize, (usize, f64)> = BTreeMap::new();
    for (m, p) in &plans {
        for g in &p.too_little {
            let e = short.entry(*g).or_default();
            e.0 += 1;
            e.1 += (0..m.sources.len()).filter(|k| coal.sources[m.of[*k]].group == *g).map(|k| p.blend.sources[k].not_placed).sum::<f64>();
        }
    }
    let short: Vec<_> = short.into_iter().filter(|(_, (_, t))| *t > 0.5).collect();
    if !short.is_empty() {
        let list: Vec<String> = short.iter().take(6).map(|(g, (n, t))| format!("{} in {n} period{}, {} t", coal.groups[*g], s(*n), amount(*t))).collect();
        let more = if short.len() > 6 { format!(" and {} more", short.len() - 6) } else { String::new() };
        out.push(format!("too little coal for the shortest campaign, so not washed: {}{more}. Put it in a feed group with other coal to wash it", list.join("; ")));
    }
    out
}

/// What the fractions table and the page call coal the table's plant gives no yield.
const NO_YIELD: &str = "no plant yield";

/// Each source of a month with some of that coal, as a row past its fractions.
fn no_yield_rows<'a>(coal: &'a Coal, m: &'a Month) -> impl Iterator<Item = (&'a Month, usize, usize)> {
    (0..m.sources.len()).filter(|k| coal.fed[&(m.period, m.of[*k])].no_yield > 0.0).map(move |k| (m, k, m.sources[k].fractions.len()))
}

/// `blend fractions`: a row a density fraction of each source in each period, its tonnes adding up to the source's.
fn fractions_written(coal: &Coal, rows: &[ProductRows], months: &[Month]) -> Result<Table, String> {
    // What was dug: a source only on a pile has none.
    // Coal the table's plant gives no yield is a row of its own past the source's fractions, none of it placed.
    let without = |m: &Month, k: usize| coal.fed[&(m.period, m.of[k])].no_yield;
    let none_of = |m| no_yield_rows(coal, m);
    let at: Vec<(&Month, usize, usize)> = months.iter().flat_map(|m| m.sources.iter().enumerate().filter(|(_, s)| s.tonnes > 0.0).flat_map(move |(k, s)| (0..s.fractions.len()).map(move |f| (m, k, f))).chain(none_of(m))).collect();
    let names: Vec<String> = months.iter().flat_map(|m| m.sources.iter().enumerate().filter(|(_, s)| s.tonnes > 0.0).flat_map(move |(k, s)| bands(s, coal.fed[&(m.period, m.of[k])].stone > 0.0)).chain(none_of(m).map(|_| NO_YIELD.to_string()))).collect();
    let part = |m: &Month, k: usize, f: usize| m.sources[k].fractions.get(f).map_or((without(m, k), 0.0), |x| (m.sources[k].tonnes * x.mass, x.mass));
    let into = |m: &Month, k: usize, f: usize, p: usize| m.blend.products[p].parts.iter().filter(|a| a.source == k).map(|a| a.washed.get(f).unwrap_or(&0.0) + a.bypassed * part(m, k, f).1).fold(0.0, |x, y| x + y);
    let adds = |name: &str, get: &dyn Fn(&Month, usize, usize) -> f64| TableColumn::adding(name, "t", FieldRule::AddsUp, at.iter().map(|(m, k, f)| Some(get(m, *k, *f))).collect());
    let left = |m: &Month, k: usize, f: usize| if f < m.sources[k].fractions.len() { m.blend.sources[k].not_placed * part(m, k, f).1 } else { without(m, k) };
    let mut out = vec![
        TableColumn::text("Period", at.iter().map(|(m, ..)| Some(coal.periods.labels[m.period].clone())).collect()),
        TableColumn::text("Source", at.iter().map(|(m, k, _)| some(m.sources[*k].name.clone())).collect()),
        TableColumn::text("Fraction", names.into_iter().map(Some).collect()),
        TableColumn::number("Floats at", "", at.iter().map(|(m, k, f)| m.sources[*k].fractions.get(*f)?.to).collect()),
        adds("Tonnes", &|m, k, f| part(m, k, f).0),
    ];
    for (q, name) in coal.qualities.iter().enumerate() {
        out.push(TableColumn::adding(name, "", FieldRule::WeightedBy(WeightBy::field("Tonnes")), at.iter().map(|(m, k, f)| Some(m.sources[*k].fractions.get(*f)?.qualities[q])).collect()));
    }
    for (p, row) in rows.iter().enumerate() {
        out.push(adds(&format!("Into {}", row.name), &|m, k, f| into(m, k, f, p)));
    }
    // What's washed and not in a product: the plant's losses with it, at the rejects' own moisture.
    let taken = |m: &Month, k: usize, f: usize| m.blend.products.iter().flat_map(|p| &p.parts).filter(|a| a.source == k).map(|a| a.washed.get(f).unwrap_or(&0.0) / m.sources[k].water.product + a.bypassed * part(m, k, f).1).sum::<f64>();
    out.push(adds("Rejects", &|m, k, f| (part(m, k, f).0 - left(m, k, f) - taken(m, k, f)) * m.sources[k].water.rejects));
    out.push(adds("Not placed", &left));
    table_of(out, 3)
}

/// Why none of a product was made.
fn none_made(m: &zd_sched::blend::Made, p: &ProductRows, left: &str) -> String {
    let unmet: Vec<String> = m.unmet.iter().map(|s| spec_words(&p.specs[*s])).collect();
    match p.highest_cut {
        Some(cut) if !m.open => format!("none made: no coal floats at its {}", cut_words(cut)),
        Some(cut) if !unmet.is_empty() => format!("none made: no coal cut at {cut} or lighter meets {}", unmet.join(", ")),
        _ if !unmet.is_empty() => format!("none made: no coal meets {}", unmet.join(", ")),
        _ => left.into(),
    }
}

/// The reserves' own value of a quality over a source's tonnes; none unless all of them have one, or none was dug.
fn reserves_of(f: &Fed, q: usize) -> Option<f64> {
    let (sum, tonnes) = f.raw[q];
    (tonnes > 0.0 && tonnes >= f.tonnes * (1.0 - 1e-9)).then_some(sum / tonnes)
}

/// What a blend came to in words.
fn said(name: &str, coal: &Coal, wash: &Washability, rows: &[ProductRows], months: &[Month], goods: &Goods, ms: f64) -> Vec<String> {
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let fed: f64 = coal.fed.values().map(|f| f.tonnes).sum();
    let mut out = vec![format!(
        "{name}: {} t of coal from {} source{} blended over {} period{}, {} ({ms:.0} ms)",
        amount(fed),
        coal.sources.len(),
        s(coal.sources.len()),
        months.iter().filter(|m| m.dug()).count(),
        s(months.iter().filter(|m| m.dug()).count()),
        match (goods.by_price, coal.plant.is_some()) {
            (true, true) => "cut perfectly, the most money it allows at the specs",
            (true, false) => "the most money it allows at the specs, so no plant makes more",
            (false, true) => "cut perfectly, the most it allows at the specs",
            (false, false) => "the most it allows at the specs, so no plant makes more",
        }
    )];
    let mut sold = 0.0;
    for (p, row) in rows.iter().enumerate() {
        let made: Vec<_> = months.iter().map(|m| (m.period, &m.blend.products[p])).collect();
        let tonnes = made.iter().map(|m| m.1.tonnes).fold(0.0, |a, b| a + b);
        sold += tonnes;
        let mut line = format!("{}: {} t", row.name, amount(tonnes));
        if tonnes > 0.0 {
            let mean = |q: usize| made.iter().map(|(_, m)| m.qualities[q].unwrap_or(0.0) * m.tonnes).sum::<f64>() / tonnes;
            let q: Vec<String> = coal.qualities.iter().enumerate().map(|(k, q)| format!("{q} {:.2}", mean(k))).collect();
            line.push_str(&format!(" at {}", q.join(", ")));
        } else if made.iter().all(|(_, m)| m.unmet.is_empty()) {
            line.push_str(&format!("; {}", unheld(goods.by_price).1));
        }
        for (k, spec) in row.specs.iter().enumerate() {
            let held = made.iter().filter(|(_, m)| m.specs.iter().any(|x| x.spec == k && x.worth > m.tonnes * goods.a_tonne(goods.by_price) * HOLDS)).count();
            let unmet: Vec<usize> = made.iter().filter(|(_, m)| m.unmet.contains(&k)).map(|m| m.0).collect();
            if held > 0 {
                line.push_str(&format!("; held back by {} in {held} period{}", spec_words(spec), s(held)));
            }
            if let Some(first) = unmet.first() {
                line.push_str(&format!("; none made in {} period{}, as no coal meets {}, first {}", unmet.len(), s(unmet.len()), spec_words(spec), coal.periods.labels[*first]));
            }
        }
        if let Some(cut) = row.highest_cut {
            let held: Vec<f64> = made.iter().map(|(_, m)| m.cut_adds).filter(|a| *a > 0.0).collect();
            if !held.is_empty() {
                line.push_str(&format!("; held back by its {} in {} period{}, {} more with none", cut_words(cut), held.len(), s(held.len()), if goods.by_price { money(held.iter().sum()) } else { format!("{} t", amount(held.iter().sum())) }));
            }
            match cut_read_as(cut, months) {
                Some(Some(to)) => line.push_str(&format!("; {} is read as {to}, as no coal is cut at {cut}", cut_words(cut))),
                Some(None) => line.push_str(&format!("; {} is under every cut, so nothing washes into it", cut_words(cut))),
                None => {}
            }
        }
        out.push(line);
    }
    let left = |f: fn(&zd_sched::blend::Left) -> f64| months.iter().flat_map(|m| &m.blend.sources).map(f).fold(0.0, |a, b| a + b);
    let (rejects, over) = (left(|l| l.rejects), left(|l| l.not_placed) + coal.fed.values().map(|f| f.no_yield).sum::<f64>());
    let water = months.iter().flat_map(|m| (0..m.sources.len()).map(|k| water_added(&m.blend, &m.sources, k))).fold(0.0, |a, b| a + b);
    let with = if water.abs() > 0.05 { format!(" and {} t of water the plant adds", amount(water)) } else { String::new() };
    let out_by = sold + rejects + over - fed - water;
    let adds = if out_by.abs() <= fed * 1e-9 { format!("adding up to the coal fed{with}") } else { format!("{} t from the coal fed{with}", amount(out_by)) };
    out.push(format!("{} t in products, {} t rejects, {} t not placed, {adds}", amount(sold), amount(rejects), amount(over)));
    let on_default: f64 = coal.fed.values().map(|f| f.on_default).sum();
    if on_default > 0.0 {
        out.push(format!("{} t of it ({:.0} %) is on a default washability curve, not one of its own", amount(on_default), on_default / fed * 100.0));
    }
    // The curves' raw qualities against the reserves', over all of it and where they're furthest apart.
    for (q, quality) in coal.qualities.iter().enumerate() {
        let both: Vec<(f64, f64, f64, String)> = months
            .iter()
            .flat_map(|m| m.sources.iter().enumerate().filter_map(|(k, src)| reserves_of(&coal.fed[&(m.period, m.of[k])], q).filter(|_| src.tonnes > 0.0).map(|r| (src.tonnes, src.raw(q), r, format!("{} in {}", src.name, coal.periods.labels[m.period])))))
            .collect();
        let tonnes: f64 = both.iter().map(|b| b.0).sum();
        let Some(worst) = both.iter().max_by(|a, b| (a.1 - a.2).abs().total_cmp(&(b.1 - b.2).abs())) else { continue };
        let mean = |f: fn(&(f64, f64, f64, String)) -> f64| both.iter().map(|b| b.0 * f(b)).sum::<f64>() / tonnes;
        out.push(format!("raw {quality}: {:.2} by the curves, {:.2} in the reserves; furthest apart {:.2} and {:.2}, {}", mean(|b| b.1), mean(|b| b.2), worst.1, worst.2, worst.3));
    }
    let lost: usize = months.iter().map(|m| m.cuts_lost).sum();
    if lost > 0 {
        out.push(format!("{lost} source{} in a period mixed curves cut at different densities, and {} washed only at those they share", s(lost), if lost == 1 { "is" } else { "are" }));
    }
    out.extend(wash.curves.iter().filter_map(|c| c.added_to.map(|x| format!("the washability curve from row {} adds up to {x:.2} %: spread to 100 %", c.row))));
    let rough: Vec<&str> = coal.qualities.iter().filter(|q| approximate(q)).map(String::as_str).collect();
    if !rough.is_empty() {
        out.push(format!("{} averaged by mass, which is approximate", rough.join(", ")));
    }
    out
}

/// A mark of what a table holds: its columns' names and values, and its formulas. A rename leaves it as it was.
fn table_mark(t: &Table) -> String {
    let mut mark = Mark::default();
    for c in &t.columns {
        mark.word(&c.name);
        match &c.values {
            ColumnValues::Number(v) => v.iter().for_each(|x| mark.add(x.map_or(u64::MAX, f64::to_bits))),
            ColumnValues::Text(v) => v.iter().for_each(|w| mark.word(w.as_deref().unwrap_or(""))),
        }
    }
    t.calculated.iter().for_each(|c| mark.word(&c.script));
    mark.hex()
}

/// What a blend reads, a mark of what each says: the run, the table scheduled and the blender's own tables.
fn read_marks<'a>(project: &'a Project, schedule: &'a Object, s: &Schedule, by: &str) -> Vec<(&'a Object, String)> {
    let mut out = Vec::new();
    let output = output_of(project, &schedule.name).map(|(o, _)| o);
    out.extend(output.into_iter().chain(s.table.and_then(|id| project.object(id)).map(|o| &**o)).filter_map(|o| if let Body::Table(t) = &o.body { Some((o, table_mark(t))) } else { None }));
    out.extend(own_marks(project, s, by));
    // Which way its products are made is on the scenario itself.
    out.extend((s.made_by == BY_PRICE).then(|| (schedule, BY_PRICE.to_string())));
    out
}

/// The same of the blender's own tables and what else they read, but not the run or the table scheduled.
pub(super) fn own_marks<'a>(project: &'a Project, s: &Schedule, by: &str) -> Vec<(&'a Object, String)> {
    let mut out: Vec<(&Object, String)> = Vec::new();
    let periods = s.periods.filter(|_| by == "reporting");
    // The plant's hours and piles, read only where it has a rate.
    let rate = part_table(project, s.plant).ok().flatten().is_some_and(|t| plant_from_table(&t).is_ok_and(|p| p.rate.is_some()));
    let [stockpiles, calendars, downtime] = [s.stockpiles, s.calendars, s.downtime].map(|id| id.filter(|_| rate));
    for id in [s.feed, s.products, s.prices, s.plant, s.washability, periods, stockpiles, calendars, downtime].into_iter().flatten() {
        let Some(o) = project.object(id) else { continue };
        if let Body::Table(t) = &o.body {
            // Worked out, so a parameter its calculated columns read is part of what it says.
            let worked = part_table(project, Some(id)).ok().flatten();
            out.push((&**o, table_mark(worked.as_ref().unwrap_or(t))));
        }
    }
    out.extend(s.table.into_iter().flat_map(|id| plant_numbers(project, id)));
    out
}

/// Whether a scenario has been blended, and what has changed since; `changed` none while it's as it was.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BlendState {
    pub blended: bool,
    /// The periods it was blended by.
    pub by: String,
    pub changed: Option<String>,
    /// Whether the app blends it again as it's run or an input changes (empty), only when asked (`by hand`), or not at
    /// all (`off`).
    pub mode: String,
}

/// The tables a scenario's blend wrote, by which each is.
pub fn blend_tables(project: &Project, id: ObjectId) -> Vec<(&'static str, &Table)> {
    BLEND_TABLES.into_iter().filter_map(|what| Some((what, blend_table(project, id, what)?))).collect()
}

/// One of them, or the campaign plan's campaigns.
pub fn blend_table<'a>(project: &'a Project, id: ObjectId, what: &str) -> Option<&'a Table> {
    let written = result_tables(project.objects(), &project.object(id)?.name);
    match &project.object(written.iter().find(|r| r.what == what)?.id)?.body {
        Body::Table(t) => Some(t),
        _ => None,
    }
}

/// The periods a scenario was last blended by, else its reporting periods.
pub(super) fn blended_by(project: &Project, id: ObjectId) -> String {
    let written = project.object(id).and_then(|o| result_tables(project.objects(), &o.name).into_iter().find(|r| r.what == BLEND_TABLES[0]));
    match written.and_then(|r| project.object(r.id)).and_then(|t| t.attributes.get(BLEND_BY_ATTRIBUTE)) {
        Some(AttrValue::Text(by)) if !by.is_empty() => by.clone(),
        _ => by_reporting(),
    }
}

pub fn schedule_blend_state(project: &Project, id: ObjectId) -> Result<BlendState, String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let text = |a: &Attributes, key: &str| match a.get(key) {
        Some(AttrValue::Text(t)) => t.clone(),
        _ => String::new(),
    };
    let Some(t) = result_tables(project.objects(), &o.name).into_iter().find(|r| r.what == BLEND_TABLES[0]).and_then(|r| project.object(r.id)) else { return Ok(BlendState { mode: s.blend.clone(), ..BlendState::default() }) };
    let (kept, by) = (text(&t.attributes, BLEND_READ_ATTRIBUTE), text(&t.attributes, BLEND_BY_ATTRIBUTE));
    let was: HashMap<&str, &str> = kept.lines().filter_map(|l| l.split_once('\t')).collect();
    let now = read_marks(project, o, s, &by);
    let output = output_of(project, &o.name).map(|(o, _)| o.id);
    let changed = match now.iter().find(|(x, m)| was.get(x.id.to_string().as_str()) != Some(&m.as_str())) {
        Some((x, _)) if Some(x.id) == output => Some(format!("{} has been run since", o.name)),
        Some((x, _)) if x.id == id => Some("its products are made by price now".into()),
        Some((x, _)) => Some(format!("{} has changed since", x.name)),
        None if s.made_by != BY_PRICE && was.contains_key(id.to_string().as_str()) => Some("its products are made by rank now".into()),
        None if now.len() != was.len() => Some(format!("what {} reads has changed since", o.name)),
        // One written before there was a table a fraction hasn't all of what's shown.
        None => {
            let has = |what: &str, column: &str| blend_table(project, id, what).is_some_and(|t| t.column(column).is_some());
            let older = blend_tables(project, id).len() < BLEND_TABLES.len() || has(BLEND_TABLES[0], "With its campaigns value") && !has(BLEND_TABLES[2], EVEN_WASH_COST);
            older.then(|| "it was blended by an older build".to_string())
        }
    };
    Ok(BlendState { blended: true, by, changed, mode: s.blend.clone() })
}

/// Everything a scenario's blend is worked from, read.
pub(super) struct Worked {
    pub(super) feeds: Vec<Feed>,
    pub(super) rows: Vec<ProductRows>,
    wash: Washability,
    pub(super) plant: Option<PlantRows>,
    pub(super) coal: Coal,
    /// The plant's hours, piles and trains, where it has a feed rate.
    pub(super) run: Option<Rated>,
    /// The first period anything is made in.
    pub(super) first: usize,
}

pub(super) fn worked(project: &Project, o: &Object, s: &Schedule, by: &str) -> Result<Worked, String> {
    let needs = |id: Option<ObjectId>, what: &str| part_table(project, id).and_then(|t| t.ok_or_else(|| format!("it has no {what} table yet")));
    let feeds = feed_from_table(&needs(s.feed, "feed")?)?;
    let rows = products_from_table(&needs(s.products, "products")?)?;
    // Without one, the reserves table's own fraction sets are all there is.
    let wash = part_table(project, s.washability)?.map_or_else(|| Ok(Washability::default()), |t| washability_from_table(&t))?;
    let plant = part_table(project, s.plant)?.map(|t| plant_from_table(&t)).transpose()?;
    let coal = coal_dug(project, o, s, by, &Given { feeds: &feeds, products: &rows, wash: &wash, plant: plant.as_ref() })?;
    let run = plant.as_ref().map(|p| rated(project, s, p, &coal, &rows)).transpose()?.flatten();
    // On from the first coal dug, or from the start where there's something on a pile.
    let first = if run.as_ref().is_some_and(Rated::has_stock) { 0 } else { coal.fed.keys().next().map_or(0, |k| k.0) };
    Ok(Worked { feeds, rows, wash, plant, coal, run, first })
}

impl Command for BlendSchedule {
    type Params = BlendScheduleParams;
    const NAME: &'static str = "schedule.blend";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Blend the coal a scenario's run dug into its products, by rank or by price as the scenario says, a period at a time: the most its washability allows at the specs, what each spec holds back, and where every tonne went; and with a plant, the campaigns it can run beside it; where the table has a plant step, the best its own yields allow as well; the run is only read",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The scenario, run, with its feed, products and washability tables")],
            params: vec![Field::new("by", FieldType::Text, "reporting (its reporting periods, a month at the shortest), month, quarter or year")],
            outputs: vec![
                Field::object("products", ObjectKind::Table, "A row a product a period: its tonnes, its qualities, what held it back and, with prices, what it sells for"),
                Field::object("specs", ObjectKind::Table, "A row a spec of each: what it came to and the tonnes, or by price the money, easing it by one adds"),
                Field::object("coal", ObjectKind::Table, "A row a source a period: into each product, rejects and not placed"),
                Field::object("fractions", ObjectKind::Table, "The same a row a density fraction of each source"),
                Field::object("campaigns", ObjectKind::Table, "With a plant: a row a campaign, its feed group, density, days and what it made"),
                Field::object("plant", ObjectKind::Table, "With a feed rate: a row a period, the plant's hours, what they allow, what it washed and what held it back"),
                Field::object("piles", ObjectKind::Table, "With a feed rate: a row a ROM or product pile a period, what went on, came off and is left"),
                Field::object("balance", ObjectKind::Table, "With a feed rate: every tonne in and out a period, its solids and its water"),
                Field::object("worth", ObjectKind::Table, "By price with a feed rate: the plan by price and the same by rank, each product's tonnes and what it sells for, and what washing costs"),
            ],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let started = std::time::Instant::now();
        let o = inputs.object(p.schedule)?;
        let Body::Schedule(s) = &o.body else { return Err(CommandError::WrongKind { id: p.schedule, expected: ObjectKind::Schedule, found: o.kind() }) };
        let project = inputs.project();
        let by = p.by.trim().to_lowercase();
        let invalid = |e: String| CommandError::Invalid(format!("{}: {e}", o.name));
        let Worked { feeds, rows, wash, plant, mut coal, run, first } = worked(project, o, s, &by).map_err(invalid)?;
        let mut goods = goods(project, s, &mut coal, &rows, plant.as_ref(), first, None).map_err(invalid)?;
        let (months, beside) = blended(&coal, &feeds, &rows, &goods, plant.as_ref(), run.as_ref()).map_err(invalid)?;
        goods.beside = beside;
        // A source on a pile and not dug in a period has a row in it, of nothing dug.
        let none = Fed { raw: vec![(0.0, 0.0); coal.qualities.len()], ..Fed::default() };
        for m in &months {
            for s in &m.of {
                coal.fed.entry((m.period, *s)).or_insert_with(|| none.clone());
            }
        }
        let moisture: Option<Moisture> = plant.as_ref().and_then(|p| p.moisture);
        let mut tables: Vec<(&str, Table)> = BLEND_TABLES.into_iter().zip(written(&coal, &rows, &months, &goods).map_err(invalid)?).collect();
        if plant.is_some() {
            tables.push((CAMPAIGNS_TABLE, campaigns_written(&coal, &rows, &months).map_err(invalid)?));
        }
        if let Some(w) = &run {
            tables.extend(run_written(&coal, &rows, &months, w, moisture).map_err(invalid)?);
        }
        if let Some(b) = &goods.beside {
            tables.push((WORTH_TABLE, worth_written(&rows, b).map_err(invalid)?));
        }
        let read = read_marks(project, o, s, &by).into_iter().map(|(o, m)| format!("{}\t{m}", o.id)).collect::<Vec<_>>().join("\n");

        let earlier = result_tables(inputs.objects(), &o.name);
        let layer = if s.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { s.layer.clone() };
        // With its plant or its rate taken off, or made by rank again, what the blend before wrote for them goes.
        let over = |what: &str| what == CAMPAIGNS_TABLE && plant.is_none() || RUN_TABLES.contains(&what) && run.is_none() || what == WORTH_TABLE && goods.beside.is_none();
        let gone = earlier.iter().filter(|r| over(&r.what)).filter_map(|r| project.object(r.id)).map(|o| Change::Delete { id: o.id, base: o.revision });
        let mut changes: Vec<Change> = gone.collect();
        let kept = tables
            .into_iter()
            .map(|(what, t)| {
                let text = |w: &str| AttrValue::Text(w.to_string());
                let attributes: Attributes = [(SCHEDULE_ATTRIBUTE, text(&o.name)), (SCHEDULE_TABLE_ATTRIBUTE, text(what)), (BLEND_READ_ATTRIBUTE, text(&read)), (BLEND_BY_ATTRIBUTE, text(&by))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
                let attributes = super::schedule_setup::owned_by(o.id, attributes);
                let body = Body::Table(Arc::new(t));
                match earlier.iter().find(|r| r.what == what).and_then(|r| project.object(r.id)) {
                    Some(e) => Change::Revise { id: e.id, base: e.revision, name: None, layer: None, attributes: Some(attributes), body: Some(body) },
                    None => Change::Create { name: format!("{} {what}", o.name), layer: layer.clone(), attributes, body },
                }
            });
        changes.extend(kept);
        let mut outcome = Outcome::new(changes);
        let mut lines = said(&o.name, &coal, &wash, &rows, &months, &goods, started.elapsed().as_secs_f64() * 1e3);
        lines.extend(best_said(&coal, &rows, &months));
        lines.extend(plant.iter().flat_map(|p| plan_said(&coal, &rows, &months, p)));
        lines.extend(run.iter().flat_map(|w| run_said(&coal, &rows, &months, w, moisture)));
        lines.extend(worth_said(&coal, &rows, &months, &goods));
        lines.extend(coal.said.iter().cloned());
        outcome.said(lines);
        Ok(outcome)
    }
}
