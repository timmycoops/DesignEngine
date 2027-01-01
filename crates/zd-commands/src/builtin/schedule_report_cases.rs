//! A scenario's cases as its report has them (decision 0138, RP5): each against the scenario as it is, by the figures the Cases
//! page judges them by. Nothing is run, and a figure from before a change is given with what changed.

use serde::Serialize;
use zd_core::{ObjectId, Project};

use super::schedule_cases::{CaseMeasures, CaseRunView, EARLY_MONTHS, cases_as_run};
use super::schedule_held::SetupCache;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportCases {
    /// The scenario as it is, then its cases in their table's order.
    pub rows: Vec<ReportCase>,
    /// What its coal and waste are in; none where it has no such process.
    pub coal: Option<String>,
    pub waste: Option<String>,
    /// The scheduled table's own measures (0156) and their units: where there are any, no strip ratio of the app's is given.
    pub own: Vec<(String, String)>,
    /// How many months its tonnes and BCM are of.
    pub months: usize,
    pub blended: bool,
    pub priced: bool,
    /// Whether any has a rolling ramp.
    pub ramped: bool,
    /// What the scenario has had changed since they were run.
    pub changed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReportCase {
    pub name: String,
    /// What each of its changes did, a line each; none is the scenario as it is.
    pub said: Vec<String>,
    /// The day it starts, when it ends, and that in clock hours from the day's midnight; none where it wasn't run.
    pub start: Option<String>,
    pub finish: Option<String>,
    pub finish_hour: Option<f64>,
    pub measures: Option<CaseMeasures>,
    /// Tasks it leaves undone, and the scenario as it is doesn't.
    pub more_undone: i64,
    /// Why it has no figures, or they aren't of its changes as they are now.
    pub note: Option<String>,
}

/// Why not, where there's no case with a run.
pub(super) fn cases_of(held: &SetupCache, project: &Project, id: ObjectId) -> Result<ReportCases, String> {
    let v = cases_as_run(held, project, id)?;
    if v.cases.is_empty() {
        return Err("the scenario has none".into());
    }
    let base = v.base.as_ref().and_then(|b| b.run.figures.as_ref()).ok_or("none has been run")?;
    let undone = base.undone as i64;
    let unit = |of: &[String]| base.done.iter().find(|p| of.contains(&p.name)).map(|p| p.unit.clone());
    let row = |name: &str, run: Option<&CaseRunView>| {
        let figures = run.and_then(|r| r.run.figures.as_ref());
        ReportCase {
            name: name.into(),
            said: run.map(|r| r.run.said.clone()).unwrap_or_default(),
            start: figures.map(|f| f.start.clone()),
            finish: figures.map(|f| f.finish.clone()),
            finish_hour: figures.map(|f| f.finish_hour),
            measures: run.and_then(|r| r.measures.clone()),
            more_undone: figures.map_or(0, |f| f.undone as i64 - undone),
            note: match run {
                None => Some("not run yet".into()),
                Some(r) if r.run.refused.is_some() => r.run.refused.clone(),
                Some(r) if r.changed => Some(r.used_changed.as_ref().map_or_else(|| "its changes aren't as they were when it was run".into(), |w| format!("{w} has changed since it was run"))),
                Some(_) => None,
            },
        }
    };
    let rows = std::iter::once(row(&v.name, v.base.as_ref())).chain(v.cases.iter().map(|c| row(&c.name, c.run.as_ref()))).collect();
    let own = base.measures.iter().map(|m| (m.name.clone(), m.unit.clone())).collect();
    Ok(ReportCases { rows, own, coal: unit(&v.coal), waste: unit(&v.waste), months: base.months.len().min(EARLY_MONTHS), blended: v.blended, priced: v.priced, ramped: v.ramped, changed: v.changed.clone() })
}
