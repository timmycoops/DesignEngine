//! What a scenario costs (decision 0139, DH5): its Costs table's rates against its last run. The run's output already says
//! the hours, the truck hours, the ground and the cubes tipped, so a rate changed shows at once and nothing is run again. The
//! Costs page, a case and the report all read it from here, so they say the same.

use serde::Serialize;
use zd_core::{Body, ObjectId, Project, Schedule, Table};
use zd_sched::costs::{ALL_COAL, ALL_WASTE, CostLine, CostNames, CostPart, CostTasks, Costed, Per, cost_tasks, costs_from_table, measure};
use zd_sched::dumps::{DUMP_ROW, LOOSE};
use zd_sched::periods::PeriodKind;
use zd_sched::trucks::{FLEET, HOURS, LOAD_COLUMN};
use zd_sched::Timeline;

use super::schedule_case_rows::cells;
use super::schedule_cases::{CaseFigures, CaseSeries, coal_and_waste};
use super::schedule_dumps::{block_rows, fill_numbers, filled_of, grouped};
use super::schedule_held::SetupCache;
use super::schedule_path_tasks::changed_since;
use super::schedule_results::{RunRead, numbers, output_of, run_read, words};
use super::schedule_setup::{checked_as_is, part_of};

/// The Costs page of a scenario, beyond its table.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CostsPageView {
    /// Its costs in the table's order; none where it has no table, or one that can't be read.
    pub lines: Vec<CostLineView>,
    /// Why the table can't be read.
    pub refused: Option<String>,
    /// What to know of the figures: a cost with no rate yet, a row that fits nothing in the run.
    pub said: Vec<String>,
    pub run: Option<CostsRunView>,
    /// What has changed since the run, none where it's as it ran or hasn't been run.
    pub stale: Option<String>,
}

/// A cost and what it came to over the run.
#[derive(Debug, Clone, Serialize)]
pub struct CostLineView {
    pub name: String,
    /// `haul`, `dump`, `load` or `other`.
    pub part: &'static str,
    pub total: f64,
    pub rows: Vec<CostRowView>,
}

/// A row of the table: how many of what it's per it was the rate of.
#[derive(Debug, Clone, Serialize)]
pub struct CostRowView {
    /// Its row in the table, from 1.
    pub row: usize,
    pub per: &'static str,
    pub rate: Option<f64>,
    pub quantity: f64,
    pub cost: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostsRunView {
    pub start: String,
    pub end: String,
    pub total: f64,
    /// The waste dug, BCM, the coal, t, and the waste that went in trucks.
    pub waste: f64,
    pub coal: f64,
    pub trucked: f64,
    /// By month, quarter and year.
    pub periods: Vec<CostPeriodsView>,
    /// Where its waste was tipped, the dumps told apart; none for a run with no dumps.
    pub dumps: Vec<CostDumpView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostPeriodsView {
    pub what: &'static str,
    pub labels: Vec<String>,
    /// $: `[line][period]`.
    pub cost: Vec<Vec<f64>>,
    pub waste: Vec<f64>,
    pub coal: Vec<f64>,
    pub trucked: Vec<f64>,
    /// What hauling the waste that went in trucks cost.
    pub hauled: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CostDumpView {
    pub dump: String,
    pub bcm: f64,
    /// Minutes a truck cycle, each load counted alike; none where none of it went in trucks.
    pub minutes: Option<f64>,
    /// What hauling it cost.
    pub haul: f64,
}

/// A run costed: its costs, what each task and row came to, and the amounts they're set against.
pub(super) struct Costing {
    pub lines: Vec<CostLine>,
    costed: Costed,
    /// Each task's waste in BCM, its coal in tonnes, the waste of it that went in trucks and what hauling that cost.
    waste: Vec<f64>,
    coal: Vec<f64>,
    trucked: Vec<f64>,
    hauled: Vec<f64>,
}

/// A run's costs cut into periods.
pub(super) struct CostCut {
    pub cost: Vec<Vec<f64>>,
    pub waste: Vec<f64>,
    pub coal: Vec<f64>,
    pub trucked: Vec<f64>,
    pub hauled: Vec<f64>,
}

/// A part's table with its calculated columns and its cells' formulas worked out; none where the scenario has none.
fn worked(project: &Project, s: &Schedule, part: &str) -> Result<Option<Table>, String> {
    let Some(Body::Table(t)) = part_of(s, part).and_then(|id| project.object(id)).map(|o| &o.body) else { return Ok(None) };
    Ok(Some(crate::setup_numbers::worked(t, part, project)?.unwrap_or_else(|| (**t).clone())))
}

/// A scenario's costs as its table has them; none where it has none.
pub(super) fn costs_of(project: &Project, s: &Schedule) -> Result<Vec<CostLine>, String> {
    worked(project, s, "costs")?.map_or_else(|| Ok(Vec::new()), |t| costs_from_table(&t))
}

impl Costing {
    /// Refused where the table can't be read; none where there are no costs in it.
    pub fn of(project: &Project, s: &Schedule, run: &RunRead<'_>) -> Result<Option<Costing>, String> {
        let lines = costs_of(project, s)?;
        let Body::Table(log) = &run.output.body else { return Ok(None) };
        if lines.is_empty() {
            return Ok(None);
        }
        let classes = worked(project, s, "equipment").ok().flatten().map(|t| cells(&t, &["unit", "class"])).unwrap_or_default();
        let class = |unit: &str| classes.iter().find(|c| c[0].eq_ignore_ascii_case(unit)).map(|c| c[1].clone()).unwrap_or_default();
        let units: Vec<(String, String)> = run.units.iter().map(|u| (u.clone(), class(u))).collect();
        let processes: Vec<(String, String)> = run.processes.iter().map(|p| (p.name.clone(), p.unit.clone())).collect();
        let (coal, waste) = coal_and_waste(project, s, processes.iter().map(|(n, u)| (n.as_str(), u.as_str())));
        let at = |names: &[String]| (0..processes.len()).filter(|&p| names.contains(&processes[p].0)).collect::<Vec<_>>();
        let (coal, waste) = (at(&coal), at(&waste));
        let mut fleets: Vec<String> = Vec::new();
        let fleet: Vec<Option<usize>> = words(log, FLEET)
            .into_iter()
            .map(|f| {
                (!f.is_empty()).then(|| {
                    fleets.iter().position(|x| *x == f).unwrap_or_else(|| {
                        fleets.push(f);
                        fleets.len() - 1
                    })
                })
            })
            .collect();
        let (truck_hours, tipped) = (numbers(log, HOURS), numbers(log, LOOSE));
        let t = &run.tasks;
        let names = CostNames { units: &units, processes: &processes, waste: &waste, coal: &coal, fleets: &fleets, levels: &run.levels, leaves: &run.leaves };
        let costed = cost_tasks(&lines, &names, &CostTasks { unit: &t.unit, process: &t.process, leaf: &t.leaf, done: &t.done, hours: &run.hours, fleet: &fleet, truck_hours: &truck_hours, tipped: &tipped })?;

        let dug = |of: &[usize], is: Per| -> Vec<f64> {
            let one: Vec<f64> = (0..processes.len()).map(|p| measure(&processes[p].1).filter(|(per, _)| *per == is && of.contains(&p)).map_or(0.0, |(_, x)| x)).collect();
            t.process.iter().zip(&t.done).map(|(p, done)| done * one[*p as usize]).collect()
        };
        let (waste, coal) = (dug(&waste, Per::Bcm), dug(&coal, Per::Tonne));
        let trucked: Vec<f64> = waste.iter().zip(&fleet).map(|(x, f)| if f.is_some() { *x } else { 0.0 }).collect();
        let mut hauled = vec![0.0; trucked.len()];
        for (_, each) in lines.iter().zip(&costed.each).filter(|(l, _)| l.part == CostPart::Haul) {
            hauled.iter_mut().zip(each).zip(&trucked).filter(|(_, x)| **x > 0.0).for_each(|((h, c), _)| *h += c);
        }
        Ok(Some(Costing { lines, costed, waste, coal, trucked, hauled }))
    }

    /// Whether any cost has a rate.
    pub fn priced(&self) -> bool {
        self.lines.iter().any(|l| l.rows.iter().any(|r| r.rate.is_some()))
    }

    /// What each task came to.
    pub fn by_task(&self) -> Vec<f64> {
        let mut out = vec![0.0; self.waste.len()];
        self.costed.each.iter().for_each(|c| out.iter_mut().zip(c).for_each(|(o, x)| *o += x));
        out
    }

    /// Each task's waste in BCM.
    pub fn waste(&self) -> &[f64] {
        &self.waste
    }

    /// Each task's coal in tonnes.
    pub fn coal(&self) -> &[f64] {
        &self.coal
    }

    /// What every task came to.
    pub fn total(&self) -> f64 {
        self.costed.rows.iter().map(|r| r.cost).sum()
    }

    /// A cost with no rate where it counts, then rows that fit nothing in the run.
    pub fn said(&self) -> Vec<String> {
        let rows = || self.lines.iter().flat_map(|l| l.rows.iter().map(move |r| (l, r))).zip(&self.costed.rows);
        let no_rate = rows().filter(|((_, r), c)| r.rate.is_none() && c.quantity > 0.0).map(|((l, r), c)| format!("{} has no rate yet for {} {}{} (costs row {})", l.name, zd_sched::amount(c.quantity), r.per.words(), if r.per.words().ends_with("hour") { "s" } else { "" }, r.row));
        let nothing = rows().filter(|(_, c)| c.quantity == 0.0).map(|((l, r), _)| format!("nothing in the run is costed by {} (costs row {})", l.name, r.row));
        no_rate.chain(nothing).collect()
    }

    pub fn cut(&self, run: &RunRead<'_>, edges: &[f64]) -> CostCut {
        let mut amounts = self.costed.each.clone();
        amounts.extend([&self.waste, &self.coal, &self.trucked, &self.hauled].map(Clone::clone));
        let mut cost = zd_sched::cut_amounts(run.spans(), &amounts, edges, &run.clocks);
        let mut last = || cost.pop().expect("a set each");
        let (hauled, trucked, coal, waste) = (last(), last(), last(), last());
        CostCut { cost, waste, coal, trucked, hauled }
    }

    fn views(&self) -> Vec<CostLineView> {
        let mut rows = self.costed.rows.iter();
        self.lines
            .iter()
            .map(|l| {
                let rows: Vec<CostRowView> = l.rows.iter().zip(rows.by_ref()).map(|(r, c)| CostRowView { row: r.row, per: r.per.words(), rate: r.rate, quantity: c.quantity, cost: c.cost }).collect();
                CostLineView { name: l.name.clone(), part: l.part.word(), total: rows.iter().map(|r| r.cost).sum(), rows }
            })
            .collect()
    }

    /// What went to each dump: its BCM, its average cycle and what hauling it cost.
    fn by_dump(&self, project: &Project, run: &RunRead<'_>, name: &str) -> Vec<CostDumpView> {
        let (Some((_, filled)), Body::Table(log)) = (filled_of(project, name), &run.output.body) else { return Vec::new() };
        let rows = block_rows(filled);
        let (groups, group) = grouped(&rows, &fill_numbers(filled, "Tipped"));
        let (to, hours, cycle) = (numbers(log, DUMP_ROW), numbers(log, HOURS), numbers(log, "Cycle time"));
        // The BCM, the haul's cost, the truck hours and the loads.
        let mut sums = vec![[0.0; 4]; groups.len()];
        for (r, to) in to.iter().enumerate() {
            let Some(g) = (*to as usize).checked_sub(1).and_then(|b| group.get(b)) else { continue };
            let s = &mut sums[*g as usize];
            (s[0], s[1]) = (s[0] + self.waste[r], s[1] + self.hauled[r]);
            if cycle[r] > 0.0 {
                (s[2], s[3]) = (s[2] + hours[r], s[3] + 60.0 * hours[r] / cycle[r]);
            }
        }
        groups.into_iter().zip(sums).filter(|(_, s)| s[0] > 0.0).map(|(dump, [bcm, haul, hours, loads])| CostDumpView { dump, bcm, minutes: (loads > 0.0).then_some(60.0 * hours / loads), haul }).collect()
    }
}

/// What a scenario's Costs page shows, whether or not its check passes. Refused where a part it needs isn't picked.
pub fn schedule_costs_page(held: &SetupCache, project: &Project, id: ObjectId) -> Result<CostsPageView, String> {
    let (o, table_object, _, checked) = checked_as_is(held, project, id, None)?;
    let Body::Schedule(s) = &o.body else { unreachable!("read above") };
    let unread = |refused: String| CostsPageView { refused: Some(refused), ..CostsPageView::default() };
    let lines = match costs_of(project, s) {
        Ok(lines) => lines,
        Err(e) => return Ok(unread(e)),
    };
    let stale = checked.check.prepared.as_ref().and_then(|ready| {
        let units: Vec<String> = ready.fleet.units.iter().map(|u| u.name.clone()).collect();
        let (x, _) = output_of(project, &o.name).filter(|_| !units.is_empty())?;
        changed_since(project, o, x, table_object, &ready.reach, &units, 0)
    });
    let not_costed = |lines: Vec<CostLine>| {
        let rows = |l: &CostLine| l.rows.iter().map(|r| CostRowView { row: r.row, per: r.per.words(), rate: r.rate, quantity: 0.0, cost: 0.0 }).collect();
        lines.iter().map(|l| CostLineView { name: l.name.clone(), part: l.part.word(), total: 0.0, rows: rows(l) }).collect()
    };
    let Some(run) = run_read(Some(held), project, id)? else { return Ok(CostsPageView { lines: not_costed(lines), ..CostsPageView::default() }) };
    let costing = match Costing::of(project, s, &run) {
        Ok(Some(c)) => c,
        Ok(None) => return Ok(CostsPageView { stale, ..CostsPageView::default() }),
        Err(e) => return Ok(unread(e)),
    };
    let views = costing.views();
    let Some(start) = run.first else { return Ok(CostsPageView { lines: views, stale, ..CostsPageView::default() }) };
    let line = Timeline { start };
    let periods = [("month", PeriodKind::Month), ("quarter", PeriodKind::Quarter), ("year", PeriodKind::Year)].map(|(what, kind)| {
        let p = zd_sched::kind_edges(kind, &line, run.end_hour);
        let CostCut { cost, waste, coal, trucked, hauled } = costing.cut(&run, &p.edges);
        CostPeriodsView { what, labels: p.labels, cost, waste, coal, trucked, hauled }
    });
    let sum = |v: &[f64]| v.iter().sum::<f64>();
    let ran = CostsRunView { start: start.to_string(), end: run.end.clone(), total: views.iter().map(|l| l.total).sum(), waste: sum(&costing.waste), coal: sum(&costing.coal), trucked: sum(&costing.trucked), periods: periods.into(), dumps: costing.by_dump(project, &run, &o.name) };
    Ok(CostsPageView { said: costing.said(), lines: views, refused: None, run: Some(ran), stale })
}

/// What a case's run cost by month, a line a cost with a rate: read from the project as the case would leave it, as the scenario's own is.
pub(super) fn add_costs(project: &Project, id: ObjectId, figures: &mut CaseFigures) -> Result<(), String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let Some(run) = run_read(None, project, id)? else { return Ok(()) };
    let (Some(costing), Some(start)) = (Costing::of(project, s, &run)?.filter(Costing::priced), run.first) else { return Ok(()) };
    let p = zd_sched::kind_edges(PeriodKind::Month, &Timeline { start }, run.end_hour);
    let priced = |l: &CostLine| l.rows.iter().any(|r| r.rate.is_some());
    let cost = costing.cut(&run, &p.edges).cost;
    figures.costs = costing.lines.iter().zip(cost).filter(|(l, _)| priced(l)).map(|(l, months)| CaseSeries { name: l.name.clone(), unit: "$".into(), months: months.into_iter().map(Some).collect() }).collect();
    Ok(())
}

/// What a new Costs table starts with: a line for each thing the setup has that costs money, its rate left for the planner. No rate
/// is made up, as the split would be too.
pub(crate) fn first_costs(project: &Project, s: &Schedule) -> Vec<Vec<String>> {
    let part = |p: &str, columns: &[&str]| worked(project, s, p).ok().flatten().map(|t| cells(&t, columns)).unwrap_or_default();
    let processes = part("processes", &["process", "field", LOAD_COLUMN]);
    let fields = s.table.and_then(|t| project.object(t)).and_then(|o| if let Body::Table(t) = &o.body { Some(t) } else { None });
    let unit = |field: &str| fields.and_then(|t| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(field)).map(|c| c.unit.clone()).or_else(|| t.calculated.iter().find(|c| c.name.eq_ignore_ascii_case(field)).map(|c| c.unit.clone()))).unwrap_or_default();
    let units: Vec<String> = processes.iter().map(|p| unit(&p[1])).collect();
    let (_, waste) = coal_and_waste(project, s, processes.iter().zip(&units).map(|(p, u)| (p[0].as_str(), u.as_str())));
    let trucks = !part("trucks", &["fleet"]).is_empty();
    let loads = |what: &str| trucks && processes.iter().any(|p| p[2].eq_ignore_ascii_case(what));

    let mut out: Vec<Vec<String>> = Vec::new();
    let mut cost = |name: &str, per: Per, who: &str, process: &str, part: &str| out.push([name, per.words(), who, process, "", "", part].map(String::from).to_vec());
    for (what, all) in [("waste", ALL_WASTE), ("coal", ALL_COAL)] {
        if loads(what) {
            cost(&format!("Truck haul, {what}"), Per::TruckHour, "", all, "haul");
        }
    }
    // A class once, a unit with none by its own name: loading where it fills trucks.
    let rates = part("rates", &["unit", "process"]);
    let mut said: Vec<String> = Vec::new();
    for unit in part("equipment", &["unit", "class", "truck fleet"]) {
        let who = if unit[1].is_empty() { &unit[0] } else { &unit[1] };
        if who.is_empty() || said.iter().any(|w| w.eq_ignore_ascii_case(who)) {
            continue;
        }
        said.push(who.clone());
        let does = |p: &str| rates.iter().any(|r| r[1].eq_ignore_ascii_case(p) && unit[..2].iter().any(|w| !w.is_empty() && w.eq_ignore_ascii_case(&r[0])));
        let fills = trucks && !["none", "no"].iter().any(|w| unit[2].eq_ignore_ascii_case(w)) && processes.iter().any(|p| ["waste", "coal"].iter().any(|w| p[2].eq_ignore_ascii_case(w)) && does(&p[0]));
        cost(who, Per::UnitHour, who, "", if fills { "load" } else { "other" });
    }
    if !waste.is_empty() {
        cost("Drill and blast", Per::Bcm, "", ALL_WASTE, "other");
    }
    if s.dumps.is_some() {
        cost("Dozers on the dump", Per::Tipped, "", "", "dump");
    }
    out
}
