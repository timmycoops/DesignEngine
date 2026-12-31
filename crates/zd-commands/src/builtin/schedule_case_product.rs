//! What a case's coal makes (decision 0137, CL4): its run blended by the scenario's own blend, with the case's changes to the
//! products, prices, plant and piles made in their tables. The project is given to it as if the case had been typed in and
//! run, so what it makes is what the scenario's Blend page would show, by the answer that page counts.
//!
//! A blend is by the scenario's reporting periods and a case's figures are by month, so a period longer than a month is
//! spread evenly over its own: as the blend has it, its coal is washed evenly through it.

use chrono::NaiveDate;
use serde::Serialize;
use zd_core::{Body, ObjectId, Project, Schedule};
use zd_sched::kind_edges;
use zd_sched::periods::PeriodKind;
use zd_sched::plant_run::total_of;

use super::schedule_blend::{own_marks, worked};
use super::schedule_blend_price::goods;
use super::schedule_blend_try::counted;
use super::schedule_cases::{CaseFigures, CaseSeries};

/// What a run's coal makes, by the case's months.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CaseProduct {
    /// Which answer is counted: `plan` what the plant can run, `plant` the best of the table's own, or `ideal`.
    pub answer: String,
    /// Tonnes of each product.
    pub made: Vec<CaseSeries>,
    /// What they sell for less what washing costs, $; empty where the scenario has no prices.
    pub worth: Vec<Option<f64>>,
    /// Tonnes short of the least wanted, every product and period together.
    pub short: f64,
}

/// Whether a scenario's cases are blended: it has coal to feed and products to make, and its blend isn't off.
pub(super) fn is_blended(project: &Project, s: &Schedule) -> bool {
    let rows = |id: Option<ObjectId>| id.and_then(|id| project.object(id)).is_some_and(|o| matches!(&o.body, Body::Table(t) if t.rows() > 0));
    s.blend != "off" && rows(s.feed) && rows(s.products)
}

/// What a scenario's cases read for their product, a line each as [`super::schedule_cases`] keeps them.
pub(super) fn product_marks(project: &Project, s: &Schedule, by: &str) -> Vec<String> {
    let mut lines: Vec<String> = own_marks(project, s, by).into_iter().map(|(o, m)| format!("{}\t{m}", o.id)).collect();
    lines.push(format!("blended\tby {by}, made by {}", if s.made_by.is_empty() { "rank" } else { &s.made_by }));
    lines
}

/// The coal of a run blended and put on its months, more of them where the plant runs on past the pit. `project` has the
/// run as the scenario's own.
pub(super) fn add_product(project: &Project, id: ObjectId, by: &str, figures: &mut CaseFigures) -> Result<(), String> {
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let mut w = worked(project, o, s, by)?;
    let goods = goods(project, s, &mut w.coal, &w.rows, w.plant.as_ref(), w.first, None)?;
    let (periods, answer) = counted(&w, &goods.chosen())?;
    let edges = &w.coal.periods;
    let each: Vec<_> = periods.iter().map(|(p, blend, sources)| (edges.edges[*p], edges.ends[*p], total_of(w.rows.len(), std::iter::once((blend, sources.as_slice(), goods.by_period[*p].as_slice()))))).collect();

    // The months there are, and those after them something is still made in.
    let made_until = each.iter().filter(|(_, _, t)| t.made.iter().any(|x| *x > 0.0)).map(|e| e.1).fold(0.0, f64::max);
    let line = &w.coal.line;
    let day = |from: &str| from.parse::<NaiveDate>().map(|d| (d - line.start).num_days() as f64 * 24.0).map_err(|e| format!("{from}: {e}"));
    let last = figures.from.last().map(|f| day(f)).transpose()?.unwrap_or(0.0);
    let months = kind_edges(PeriodKind::Month, line, made_until.max(last + 1.0));
    for (label, from) in months.labels.iter().zip(&months.from).skip(figures.months.len()) {
        figures.months.push(label.clone());
        figures.from.push(from.clone());
        figures.done.iter_mut().chain(&mut figures.fields).chain(&mut figures.costs).for_each(|s| s.months.push(None));
        figures.waiting.push(0.0);
        // Nothing is still standing that the next strip would let go.
        figures.ramps.iter_mut().flat_map(|r| &mut r.waiting).for_each(|s| s.months.push(Some(0.0)));
    }

    let mut made = vec![vec![0.0; months.edges.len()]; w.rows.len()];
    let mut worth = vec![0.0; months.edges.len()];
    let mut short = 0.0;
    for (from, to, total) in &each {
        for (k, (a, b)) in months.edges.iter().zip(&months.ends).enumerate() {
            let share = (b.min(*to) - a.max(*from)).max(0.0) / (to - from);
            made.iter_mut().zip(&total.made).for_each(|(m, t)| m[k] += t * share);
            worth[k] += total.worth * share;
        }
        short += total.all_short();
    }
    let some = |v: Vec<f64>| v.into_iter().map(Some).collect::<Vec<_>>();
    figures.product = Some(CaseProduct {
        answer: answer.into(),
        made: w.rows.iter().zip(made).map(|(r, m)| CaseSeries { name: r.name.clone(), unit: "t".into(), months: some(m) }).collect(),
        worth: if goods.valued { some(worth) } else { Vec::new() },
        short,
    });
    Ok(())
}
