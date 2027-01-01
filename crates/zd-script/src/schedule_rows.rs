//! What a scenario's last run did on this row (the Build Plan's "Table calculations plan", TC3,
//! `docs/decisions/0152-the-schedule-on-any-row.md`): `schedule("LOM", process="Coal dig").finish()` in a calculated
//! column's formula. The run is read where it stands and never copied, so a column can't be left behind by it. Which of
//! its tasks are on which row is worked out once for the table, by the levels both have; here they're picked by process
//! and read: the earliest start, the latest finish, the diggers, and what was done.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use allocative::Allocative;
use starlark::any::ProvidesStaticType;
use starlark::environment::{GlobalsBuilder, MethodsBuilder};
use starlark::eval::Evaluator;
use starlark::values::list::UnpackList;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, NoSerialize, StarlarkValue, Value};
use starlark::{StarlarkPagablePanic, starlark_simple_value};
use starlark_derive::{starlark_module, starlark_value};

use crate::ScriptValue;
use crate::handles::{Event, Log, note, to_starlark};
use crate::lookups::lookups_of;
use crate::other_rows::Here;

/// A row on none of the run's places: blank on every level they share.
pub const NO_PLACE: u32 = u32::MAX;

/// A place with more tasks than this keeps what was found there, since many rows may ask it: a table with only a seam
/// column has every task of a seam on each of its rows.
const KEPT_OVER: usize = 16;

/// A task of a run: a row of its output. Hours are clock hours from the run's first midnight, but for `hours`, worked.
#[derive(Debug, Clone)]
pub struct RunTask {
    pub process: u32,
    pub unit: u32,
    pub start: f64,
    pub finish: f64,
    pub start_words: String,
    pub finish_words: String,
    pub done: f64,
    pub hours: f64,
}

/// What was found at a place, by the processes asked for.
type Kept = HashMap<(u32, u32, Vec<u32>), Arc<Found>>;

/// A row's part that the run never dug.
pub const NOT_DUG: u32 = u32::MAX;

/// Rows split into the parts dug in each period (decision 0153): what was done on one is its period's share of each task,
/// and its dates and diggers are still the whole row's.
#[derive(Debug)]
pub struct RunParts {
    /// The table's row each part is of.
    pub of: Arc<Vec<u32>>,
    /// The period each was dug in, or [`NOT_DUG`].
    pub period: Arc<Vec<u32>>,
    pub shares: TaskShares,
}

/// How much of each task is in a part.
#[derive(Debug)]
pub enum TaskShares {
    /// The run the rows were split by: each task's share in each period it ran in.
    Split(Arc<SplitTasks>),
    /// Another run: each part has its own share of its row, so what was done still adds back to the whole.
    OfRow(Arc<Vec<f64>>),
}

/// Each task's share in each period it ran in, adding to 1.
#[derive(Debug, Default)]
pub struct SplitTasks {
    /// Where each task's shares start in `shares`, and where the last's end.
    pub from: Vec<u32>,
    pub shares: Vec<(u32, f64)>,
}

impl SplitTasks {
    pub fn of(&self, task: u32) -> &[(u32, f64)] {
        &self.shares[self.from[task as usize] as usize..self.from[task as usize + 1] as usize]
    }

    /// A task's share in one period; none of it where it didn't run then.
    pub fn share(&self, task: u32, period: u32) -> f64 {
        self.of(task).iter().find(|(k, _)| *k == period).map_or(0.0, |(_, s)| *s)
    }
}

/// A scenario's last run as the rows of one table read it.
#[derive(Debug)]
pub struct ScheduleRun {
    scenario: String,
    /// Which run it is, from 1; none where it hasn't been run.
    run: Option<u32>,
    processes: Vec<String>,
    measures: Vec<String>,
    units: Vec<String>,
    tasks: Vec<RunTask>,
    /// Each row's place.
    place_of: Vec<u32>,
    /// The tasks on each place, from `from[place]` to `from[place + 1]`.
    from: Vec<u32>,
    on: Vec<u32>,
    /// How many of the table's rows each task is on; none where part of it is on no row of the table.
    spread: Vec<Option<u32>>,
    /// Where its rows are the parts of a table's rows.
    parts: Option<RunParts>,
    found: Mutex<Kept>,
}

/// A place asked about: how many of the rows asked for are there, and their shares of their own rows added up.
type Asked = (u32, u32, f64);

/// What a run did, as its output has it.
#[derive(Debug, Default)]
pub struct RunTasks {
    pub processes: Vec<String>,
    /// What each process's amount is in, `t` or `BCM`; "" where it doesn't say.
    pub measures: Vec<String>,
    pub units: Vec<String>,
    pub tasks: Vec<RunTask>,
}

impl ScheduleRun {
    /// A scenario that hasn't been run: every row reads as nothing dug, with no dates.
    pub fn not_run(scenario: &str) -> ScheduleRun {
        ScheduleRun { scenario: scenario.into(), run: None, processes: Vec::new(), measures: Vec::new(), units: Vec::new(), tasks: Vec::new(), place_of: Vec::new(), from: Vec::new(), on: Vec::new(), spread: Vec::new(), parts: None, found: Mutex::default() }
    }

    /// A run on a table whose rows are at `place_of`, among `places`; `on` says which places each task is on, once each,
    /// and `elsewhere` the tasks with a part on no row of the table.
    pub fn new(scenario: &str, run: u32, did: RunTasks, place_of: Vec<u32>, places: usize, on: &[(u32, u32)], elsewhere: &[bool]) -> ScheduleRun {
        // How many rows are at each place.
        let mut rows_at = vec![0u32; places];
        place_of.iter().filter(|p| **p != NO_PLACE).for_each(|&p| rows_at[p as usize] += 1);
        let mut from = vec![0u32; places + 1];
        on.iter().for_each(|&(p, _)| from[p as usize + 1] += 1);
        (0..places).for_each(|p| from[p + 1] += from[p]);
        let (mut next, mut tasks) = (from.clone(), vec![0u32; on.len()]);
        let mut spread: Vec<Option<u32>> = elsewhere.iter().map(|e| (!e).then_some(0)).collect();
        for &(p, t) in on {
            tasks[next[p as usize] as usize] = t;
            next[p as usize] += 1;
            if let Some(n) = &mut spread[t as usize] {
                *n += rows_at[p as usize];
            }
        }
        ScheduleRun { scenario: scenario.into(), run: Some(run), processes: did.processes, measures: did.measures, units: did.units, tasks: did.tasks, place_of, from, on: tasks, spread, parts: None, found: Mutex::default() }
    }

    /// The same run on the parts of its table's rows.
    pub fn on_parts(mut self, parts: RunParts) -> ScheduleRun {
        if self.run.is_some() {
            self.place_of = parts.of.iter().map(|&r| self.place_of[r as usize]).collect();
        }
        ScheduleRun { parts: Some(parts), found: Mutex::default(), ..self }
    }

    fn tasks_at(&self, place: u32) -> &[u32] {
        &self.on[self.from[place as usize] as usize..self.from[place as usize + 1] as usize]
    }

    /// The processes asked for, by their places in the run: every one where none is named.
    fn asked(&self, names: &[String]) -> Result<Vec<u32>, String> {
        let at = |name: &String| {
            self.processes.iter().position(|p| p.trim().eq_ignore_ascii_case(name.trim())).map(|k| k as u32).ok_or_else(|| {
                let near = crate::check::did_you_mean(name, self.processes.iter().map(String::as_str));
                let hint = if near.is_empty() { format!(" (it has {})", self.processes.join(", ")) } else { near };
                format!("{}'s last run has no process {name}{hint}", self.scenario)
            })
        };
        names.iter().map(at).collect()
    }

    /// Two of the processes asked for (every one where none is named) measured in different units.
    fn mixed(&self, asked: &[u32]) -> Option<(String, String)> {
        let every: Vec<u32> = (0..self.measures.len() as u32).collect();
        let of = |p: u32| self.measures.get(p as usize).map_or("", String::as_str);
        let (first, rest) = if asked.is_empty() { &every[..] } else { asked }.split_first()?;
        let other = rest.iter().find(|p| !of(**p).eq_ignore_ascii_case(of(*first)))?;
        let said = |p: u32| format!("{}'s {}", self.processes[p as usize], if of(p).is_empty() { "amount" } else { of(p) });
        Some((said(*first), said(*other)))
    }

    /// What was done on a row, or on a group's rows, each task once however many of its rows are there.
    fn on_rows(&self, here: &Here, processes: Vec<u32>) -> Arc<Found> {
        let place = |r: u32| self.place_of.get(r as usize).copied().filter(|p| *p != NO_PLACE);
        let period = |r: u32| self.parts.as_ref().map_or(NOT_DUG, |p| p.period[r as usize]);
        let of_row = |r: u32| match self.parts.as_ref().map(|p| &p.shares) {
            Some(TaskShares::OfRow(s)) => s[r as usize],
            _ => 1.0,
        };
        match here {
            Here::Row(r) => match place(*r) {
                None => Arc::default(),
                Some(p) if self.tasks_at(p).len() <= KEPT_OVER => Arc::new(self.add_up(&[(p, 1, of_row(*r))], period(*r), &processes)),
                Some(p) => {
                    let key = (p, period(*r), processes);
                    let kept = self.found.lock().expect("what was found").get(&key).cloned();
                    let whole = kept.unwrap_or_else(|| {
                        let f = Arc::new(self.add_up(&[(p, 1, 1.0)], key.1, &key.2));
                        self.found.lock().expect("what was found").insert(key, f.clone());
                        f
                    });
                    let s = of_row(*r);
                    if s == 1.0 { whole } else { Arc::new(Found { done: whole.done * s, hours: whole.hours * s, ..(*whole).clone() }) }
                }
            },
            Here::Group(rows) => {
                let mut all: Vec<(u32, f64)> = rows.iter().filter_map(|&r| place(r).map(|p| (p, of_row(r)))).collect();
                all.sort_unstable_by_key(|a| a.0);
                let mut places: Vec<Asked> = Vec::new();
                for (p, s) in all {
                    match places.last_mut() {
                        Some((q, n, t)) if *q == p => (*n, *t) = (*n + 1, *t + s),
                        _ => places.push((p, 1, s)),
                    }
                }
                // A group of parts is all in one period.
                Arc::new(self.add_up(&places, rows.first().map_or(NOT_DUG, |&r| period(r)), &processes))
            }
        }
    }

    /// The tasks on these places, each with how many of the rows asked for are there; of parts, what was done in `period`.
    fn add_up(&self, places: &[Asked], period: u32, processes: &[u32]) -> Found {
        let wanted = |t: &u32| processes.is_empty() || processes.contains(&self.tasks[*t as usize].process);
        // Each task once, with how many of the rows asked for it's on.
        let mut on: Vec<Asked> = places.iter().flat_map(|&(p, n, s)| self.tasks_at(p).iter().filter(|t| wanted(t)).map(move |&t| (t, n, s))).collect();
        if places.len() > 1 {
            on.sort_unstable_by_key(|o| (o.0, o.1));
            on.dedup_by(|b, a| {
                let same = a.0 == b.0;
                if same {
                    (a.1, a.2) = (a.1 + b.1, a.2 + b.2);
                }
                same
            });
        }
        let task = |t: u32| &self.tasks[t as usize];
        let mut out = Found { on_a_place: !places.is_empty(), tasks: on.len(), ..Default::default() };
        let mut first = on.iter().map(|o| o.0).collect::<Vec<_>>();
        first.sort_by(|&a, &b| task(a).start.total_cmp(&task(b).start).then(a.cmp(&b)));
        out.start = first.first().copied();
        out.finish = first.iter().copied().max_by(|&a, &b| task(a).finish.total_cmp(&task(b).finish));
        for &t in &first {
            if !out.units.contains(&task(t).unit) {
                out.units.push(task(t).unit);
            }
        }
        let share = |t: u32, n: u32, s: f64| match self.parts.as_ref().map(|p| &p.shares) {
            None => 1.0,
            Some(TaskShares::Split(split)) => split.share(t, period),
            Some(TaskShares::OfRow(_)) => s / f64::from(n),
        };
        for &(t, n, s) in &on {
            let share = share(t, n, s);
            (out.done, out.hours) = (out.done + task(t).done * share, out.hours + task(t).hours * share);
            if self.spread[t as usize] != Some(n) {
                out.part = true;
            }
        }
        out
    }
}

/// What a run did on the rows asked for.
#[derive(Debug, Default, Clone)]
struct Found {
    /// Whether the rows are anywhere the run could have been: false where they're blank on every level.
    on_a_place: bool,
    tasks: usize,
    /// The task that started first, and the one that finished last.
    start: Option<u32>,
    finish: Option<u32>,
    /// The diggers, by who started first.
    units: Vec<u32>,
    done: f64,
    hours: f64,
    /// Whether a task here is on other rows too (a blast over several blocks, a block whose rows are finer than the
    /// schedule's), so what it did isn't these rows' alone.
    part: bool,
}

/// What `schedule(…)` gives: what a run did here, to be read.
#[derive(Debug, ProvidesStaticType, NoSerialize, StarlarkPagablePanic, Allocative)]
pub(crate) struct Dug {
    #[allocative(skip)]
    run: Arc<ScheduleRun>,
    #[allocative(skip)]
    found: Arc<Found>,
    /// Two processes asked for that are measured in different units, as words: what they did doesn't add up.
    mixed: Option<(String, String)>,
    /// What was asked for, in words, kept only where it's shown.
    words: String,
    #[allocative(skip)]
    log: Option<Log>,
}
starlark_simple_value!(Dug);

impl fmt::Display for Dug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.found.tasks {
            _ if self.run.run.is_none() => write!(f, "not run yet"),
            0 => write!(f, "nothing done here"),
            1 => write!(f, "1 task"),
            n => write!(f, "{n} tasks"),
        }
    }
}

#[starlark_value(type = "schedule")]
impl<'v> StarlarkValue<'v> for Dug {
    fn get_methods() -> Option<&'static starlark::environment::Methods> {
        starlark::methods_static!(DUG_METHODS = dug_methods);
        Some(DUG_METHODS.methods())
    }
}

impl Dug {
    /// What was read, shown where the formula is traced.
    fn give<'v>(&self, what: &str, value: ScriptValue, heap: Heap<'v>) -> Value<'v> {
        if self.log.is_some() {
            note(&self.log, Event::Read { what: format!("{} ({self}): {what}", self.words), value: value.clone() });
        }
        to_starlark(&value, heap)
    }

    fn task(&self, t: Option<u32>, words: impl Fn(&RunTask) -> &String) -> ScriptValue {
        t.map(|t| words(&self.run.tasks[t as usize])).filter(|w| !w.is_empty()).map_or(ScriptValue::None, |w| ScriptValue::Text(w.clone()))
    }

    /// An amount that's these rows' alone: none where a task here is on other rows too, which the trace says.
    fn amount<'v>(&self, what: &str, x: f64, heap: Heap<'v>) -> Value<'v> {
        if self.found.part {
            return self.give(&format!("{what}, none as a task here is on other rows too, so its {what} isn't these rows' alone"), ScriptValue::None, heap);
        }
        let known = self.run.run.is_some() && self.found.on_a_place;
        self.give(what, if known { ScriptValue::Number(x) } else { ScriptValue::None }, heap)
    }
}

/// What's read of a run here. Where nothing was done there are no dates and no digger, and the amounts are 0.
#[starlark_module]
fn dug_methods(builder: &mut MethodsBuilder) {
    /// When the first of it started: `2027-02-05 20:34`.
    fn start<'v>(this: &Dug, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(this.give("start", this.task(this.found.start, |t| &t.start_words), heap))
    }

    /// When the last of it finished.
    fn finish<'v>(this: &Dug, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(this.give("finish", this.task(this.found.finish, |t| &t.finish_words), heap))
    }

    /// The digger or other unit that did it; several, by who started first: `EX1, EX2`.
    fn unit<'v>(this: &Dug, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let units: Vec<&str> = this.found.units.iter().map(|&u| this.run.units[u as usize].as_str()).collect();
        let value = if units.is_empty() { ScriptValue::None } else { ScriptValue::Text(units.join(", ")) };
        Ok(this.give("unit", value, heap))
    }

    /// How much of its process was done, in the process's own unit.
    fn done<'v>(this: &Dug, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        if let Some((a, b)) = &this.mixed {
            anyhow::bail!("done adds {a} to {b}: name the processes that go together, process=\"…\"");
        }
        Ok(this.amount("done", this.found.done, heap))
    }

    /// The hours worked on it.
    fn hours<'v>(this: &Dug, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(this.amount("hours", this.found.hours, heap))
    }
}

#[starlark_module]
pub(crate) fn schedule_globals(builder: &mut GlobalsBuilder) {
    /// What a scenario's last run did on this row: `schedule("LOM", process="Coal dig").finish()`. `process=` one process
    /// or a list of them, every one where it's left out.
    fn schedule<'v>(
        #[starlark(require = pos)] scenario: &str,
        #[starlark(require = named, default = NoneOr::None)] process: NoneOr<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Dug> {
        use starlark::values::UnpackValue;
        let run = lookups_of(eval).ok_or_else(|| anyhow::anyhow!("schedule reads a scenario's last run from a calculated column's formula"))?;
        let here = run.rows.borrow();
        let Some((_, here)) = here.as_ref() else {
            anyhow::bail!("schedule reads a scenario's last run from a calculated column's formula: this one isn't worked out on a table's rows");
        };
        let named = |same: &dyn Fn(&str) -> bool| run.lookups.schedules.iter().find(|(n, _)| same(n));
        let Some((_, read)) = named(&|n| n == scenario).or_else(|| named(&|n| n.eq_ignore_ascii_case(scenario))) else {
            anyhow::bail!("the formula didn't say it reads {scenario}'s last run: name the scenario in quotes, schedule(\"{scenario}\"), not built up as it runs");
        };
        let processes = match process {
            NoneOr::None => Vec::new(),
            NoneOr::Other(v) => match (v.unpack_str(), UnpackList::<String>::unpack_value(v)) {
                (Some(w), _) => vec![w.to_string()],
                (None, Ok(Some(l))) if !l.items.is_empty() => l.items,
                _ => anyhow::bail!("process= names a process, or a list of them, in quotes, not {}", v.to_repr()),
            },
        };
        let words = match (&run.log, read.run) {
            (None, _) => String::new(),
            (Some(_), which) => format!("{}{}{}", read.scenario, which.map_or(String::new(), |n| format!(" run {n}")), if processes.is_empty() { String::new() } else { format!(", {}", processes.join(" and ")) }),
        };
        // Not run yet, it has no processes to know a name by.
        let asked = if read.run.is_none() { Vec::new() } else { read.asked(&processes).map_err(anyhow::Error::msg)? };
        let mixed = read.mixed(&asked);
        let found = if read.run.is_none() { Arc::default() } else { read.on_rows(here, asked) };
        Ok(Dug { run: read.clone(), found, mixed, words, log: run.log.clone() })
    }
}
