//! Whether each of a case's dataflows is up to date, and why not (the Build Plan's "Reserves case plan", decision 6,
//! workstream 2, `docs/decisions/0105-reserves-cases.md`). Read from the run log, never kept: each dataflow's last run on
//! the table that wasn't undone, what that run read against what's there now, and the runs of the dataflows above it.
//! Nothing runs by itself (rule 4): a dataflow out of date is said, with why, and the person runs it, or every one out
//! of date in order.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;
use zd_core::{Body, ObjectId, RunId, TableSetup};

use crate::{CommandError, LogEntry};

/// One of a case's dataflows as it stands: its name, whether it's the reserves dataflow, its range, its last run and
/// when, and whether it's up to date, with each reason it isn't.
#[derive(Debug, Clone, Serialize)]
pub struct DataflowState {
    pub dataflow: ObjectId,
    pub name: String,
    pub reserves: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub range: BTreeMap<String, String>,
    pub run: Option<RunId>,
    /// When its last run started, in UTC words.
    pub ran: Option<String>,
    pub up_to_date: bool,
    pub why: Vec<String>,
    /// The settings tables it reads, by name, in the order read.
    pub tables: Vec<String>,
}

/// A case, a reserves table, and each of its dataflows in run order.
#[derive(Debug, Clone, Serialize)]
pub struct CaseState {
    pub table: ObjectId,
    pub name: String,
    pub dataflows: Vec<DataflowState>,
}

impl CaseState {
    /// The dataflows out of date, in run order.
    pub fn out_of_date(&self) -> Vec<ObjectId> {
        self.dataflows.iter().filter(|d| !d.up_to_date).map(|d| d.dataflow).collect()
    }
}

/// The runs the log has undone and not redone since.
pub(crate) fn undone(log: &[LogEntry]) -> HashSet<RunId> {
    let mut out = HashSet::new();
    for e in log {
        match e {
            LogEntry::Undo { run, .. } => {
                out.insert(*run);
            }
            LogEntry::Redo { run, .. } => {
                out.remove(run);
            }
            _ => {}
        }
    }
    out
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Each of a case's dataflows, up to date or why not (decision 6): the reserves dataflow first, then its row dataflows
/// in order. A dataflow is out of date where it has never run on the table; where something its last run read has
/// changed or gone since (a block, its settings tables, its scripts, the dataflow itself); where the case's setup has
/// changed what it runs on since (its blocks, its range or tables); where a dataflow above it ran after it; and where one
/// above it is out of date, so its numbers are from what that one will change.
pub fn case_state(project: &zd_core::Project, log: &[LogEntry], table: ObjectId) -> Result<CaseState, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let Body::Table(_) = &object.body else { return Err(CommandError::WrongKind { id: table, expected: zd_core::ObjectKind::Table, found: object.kind() }) };
    let setup = super::setup_of(project, table)?;
    let undone = undone(log);
    let name_of = |id: ObjectId| crate::gone::name_now_or_last(project, log, id, "a dataflow since deleted");
    // A dataflow's settings tables: those the setup lists for it, else its own.
    let tables_of = |flow: ObjectId, listed: &Option<Vec<ObjectId>>| -> Vec<String> {
        let ids = listed.clone().unwrap_or_else(|| match project.object(flow).map(|o| &o.body) {
            Some(Body::Dataflow(d)) => d.parameters.clone(),
            _ => Vec::new(),
        });
        ids.iter().map(|&id| crate::gone::name_now_or_last(project, log, id, "a table since deleted")).collect()
    };
    let mut out: Vec<DataflowState> = Vec::with_capacity(1 + setup.row_dataflows.len());
    // A table's own copies, each to its original: its runs before it owned them read the originals (0112).
    let copies = zd_core::recipe::copied_from(project, table);

    // The reserves dataflow: the run that last wrote the table.
    let record = super::reserves_run::table_run(log, object).filter(|r| !undone.contains(&r.run));
    let mut why = Vec::new();
    match record {
        None => why.push("it hasn't run on this table".to_string()),
        Some(r) => {
            let changed = super::changed_since(project, log, table)?;
            if changed.blocks > 0 {
                why.push(format!("{} block{} changed", changed.blocks, plural(changed.blocks)));
            }
            why.extend(changed.others.iter().map(|o| format!("{o} changed")));
            if changed.gone > 0 {
                why.push(format!("{} of what it read {} gone", changed.gone, if changed.gone == 1 { "is" } else { "are" }));
            }
            if let Ok(p) = serde_json::from_value::<super::RunReservesParams>(r.params.clone()) {
                if setup.input.is_none() {
                    let ran: HashSet<ObjectId> = p.blocks.iter().copied().collect();
                    let ranges = match &object.body {
                        Body::Table(t) => zd_core::Ranges::of(t),
                        _ => zd_core::Ranges::none(),
                    };
                    let picked: HashSet<ObjectId> = setup.blocks.resolve_in(project.objects(), &ranges).into_iter().collect();
                    let added = picked.iter().filter(|id| !ran.contains(id)).count();
                    if added > 0 {
                        why.push(format!("{added} block{} added to what the setup picks", plural(added)));
                    }
                    // A layer taken out or a filter narrowed in the setup (Case setup and unit plan, decision 2): blocks
                    // it ran on still there but no longer picked. One deleted is said as gone above.
                    let dropped = ran.iter().filter(|id| !picked.contains(id) && project.object(**id).is_some()).count();
                    if dropped > 0 {
                        why.push(format!("{dropped} block{} no longer picked by the setup", plural(dropped)));
                    }
                }
                // Its row steps as they ran (decision 0115, 5c-2): the same dataflows and tables, and ranges holding the
                // same rows (0113: words made a range as the project opened hold what the words did).
                let rows_of = |w: &BTreeMap<String, String>| match &object.body {
                    Body::Table(t) => zd_core::leaves::rows_fitting(t, w),
                    _ => Vec::new(),
                };
                let same_rows = |then: &[zd_core::RowDataflow], now: &[zd_core::RowDataflow]| {
                    then.len() == now.len()
                        && then.iter().zip(now).all(|(a, b)| a.dataflow == b.dataflow && a.tables == b.tables && (a.range == b.range || rows_of(&a.range) == rows_of(&b.range)))
                };
                // Its own list of parameters, but for ones put on since that give nothing new (0157).
                let same_tables = |setup: &TableSetup| {
                    p.tables == setup.tables
                        || setup.tables.as_ref().is_some_and(|now| {
                            let listed = match project.object(setup.dataflow).map(|o| &o.body) {
                                Some(Body::Dataflow(d)) => d.parameters.as_slice(),
                                _ => &[],
                            };
                            super::parameters_new::same_list(project, p.tables.as_deref().unwrap_or(listed), now)
                        })
                };
                let same = |setup: &TableSetup| {
                    p.dataflow == setup.dataflow
                        && p.model == setup.model
                        && p.stack == setup.stack
                        && p.parameters == setup.parameters
                        && p.add_ons == setup.add_ons
                        && p.sources == setup.sources
                        && same_tables(setup)
                        && p.input == setup.input
                };
                // A run before the table owned its recipe read the originals: the setup with its own copies put back to
                // what they were copied from is the same setup (0112).
                let mut before_copies = setup.clone();
                zd_core::recipe::repoint_setup(&mut before_copies, &copies);
                // A parameter split since into parts (0157), each put back to the one it came of: the same setup.
                let mut before_split = setup.clone();
                let whole = |l: &mut Option<Vec<ObjectId>>| *l = l.take().map(|l| super::parameters_split::unsplit(project, &l));
                whole(&mut before_split.tables);
                before_split.row_dataflows.iter_mut().for_each(|r| whole(&mut r.tables));
                let mut before_both = before_split.clone();
                zd_core::recipe::repoint_setup(&mut before_both, &copies);
                // A run made before row steps ran with it (0115, 5c-2) didn't run them: the first Run does.
                let before_row_steps = !setup.row_dataflows.is_empty() && r.params.get("row_dataflows").is_none();
                if before_row_steps {
                    why.push("its row steps run with it now: it runs once to take them in".to_string());
                } else if !(same(&setup) && same_rows(&p.row_dataflows, &setup.row_dataflows)) && !(same(&before_copies) && same_rows(&p.row_dataflows, &before_copies.row_dataflows)) && !(same(&before_split) && same_rows(&p.row_dataflows, &before_split.row_dataflows)) && !(same(&before_both) && same_rows(&p.row_dataflows, &before_both.row_dataflows)) {
                    why.push("its setup changed since it ran".to_string());
                }
            }
        }
    }
    out.push(DataflowState {
        dataflow: setup.dataflow,
        name: name_of(setup.dataflow),
        reserves: true,
        range: BTreeMap::new(),
        run: record.map(|r| r.run),
        ran: record.map(|r| super::reserves_run::utc_words(r.started_unix_ms)),
        up_to_date: why.is_empty(),
        why,
        tables: tables_of(setup.dataflow, &setup.tables),
    });

    // Its row steps (decision 0115, 5c-2): its row dataflows run in the table's one Run, after final, so each is as up to
    // date as the table, a change to one (its dataflow, its tables, its range) putting the whole table out of date.
    let table_state = out[0].clone();
    for listed in &setup.row_dataflows {
        out.push(DataflowState {
            dataflow: listed.dataflow,
            name: name_of(listed.dataflow),
            reserves: false,
            range: match &object.body {
                Body::Table(t) => zd_core::ranges::to_names(&t.ranges, &listed.range),
                _ => listed.range.clone(),
            },
            run: table_state.run,
            ran: table_state.ran.clone(),
            up_to_date: table_state.up_to_date,
            why: if table_state.up_to_date { Vec::new() } else { vec![format!("it runs with {}, which is out of date", object.name)] },
            tables: tables_of(listed.dataflow, &listed.tables),
        });
    }
    Ok(CaseState { table, name: object.name.clone(), dataflows: out })
}

/// A case's headline figures (Reserves case plan, decision 13): its in situ coal and ROM coal in tonnes, its ROM waste in
/// BCM and its strip ratio (ROM waste BCM per ROM coal tonne), each its table's own summary column added up over every
/// row by its rule; none where the table hasn't it. `base` marks the case the others are set against.
#[derive(Debug, Clone, Serialize)]
pub struct CaseHeadline {
    pub table: ObjectId,
    pub name: String,
    pub base: bool,
    pub insitu_coal: Option<f64>,
    pub rom_coal: Option<f64>,
    pub rom_waste: Option<f64>,
    pub strip_ratio: Option<f64>,
}

/// Every reserves table's headline figures, in the project's order. Base is the first whose name ends in Base (case
/// aside), else the first.
pub fn case_headlines(project: &zd_core::Project) -> Vec<CaseHeadline> {
    let mut out: Vec<CaseHeadline> = project
        .objects()
        .filter_map(|o| match &o.body {
            Body::Table(t) if t.has_setup() || t.column(r"Summary\Ratios\rom_coal").is_some() => {
                let rows: Vec<usize> = (0..t.rows()).collect();
                let total = |n: &str| crate::reserves_view::add_up_column(t, &format!(r"Summary\Ratios\{n}"), &rows);
                Some(CaseHeadline { table: o.id, name: o.name.clone(), base: false, insitu_coal: total("insitu_coal"), rom_coal: total("rom_coal"), rom_waste: total("rom_waste"), strip_ratio: total("strip_ratio") })
            }
            _ => None,
        })
        .collect();
    let base = out.iter().position(|c| c.name.to_lowercase().ends_with("base")).unwrap_or(0);
    if let Some(c) = out.get_mut(base) {
        c.base = true;
    }
    out
}
