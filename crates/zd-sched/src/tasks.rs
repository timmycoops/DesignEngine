//! Tasks and the rules that link them (decision 0100: "a task is a process on a leaf"; dependencies decisions 2, 3, 5
//! and 8; D1).
//!
//! A task is a process on a leaf of the table wherever the leaf holds that process's quantity above zero, or, for a
//! process done by blast unit, on every leaf of a blast unit at once, its quantities summed. The table's levels set the
//! structure as Ready for a schedule reads it: the block level is the one just above the seam level (the last level where
//! there's none), the strip level the one above that, the levels below the block down the stack.
//!
//! The dependencies table's rules link the tasks ([`crate::deps`]); with no table a schedule has three:
//!
//! 1. **The process order on a leaf**: a task waits for the leaf's tasks of the next lower order (drill, charge, blast,
//!    dig; waste before coal).
//! 2. **Down the stack**: a leaf's first tasks wait for the last tasks of the leaf above it in its block (the seam above
//!    dug before the one below starts).
//! 3. **Along the strip, digging only**: a digging process on a leaf waits for the same process on the leaf before it
//!    along its strip, the same place in the stack, blocks in the table's order (by the block level's positions, else
//!    natural order, B2 before B10).
//!
//! Every link carries the rule that made it and that rule's lag, so a task's why names it. The order every free unit
//! chooses in is the table's (pit, strip, block, then down the stack, then the process order).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use chrono::NaiveDate;
use zd_core::{Basis, ColumnValues, Table, TableLevel};

use crate::before::{Gaps, Ground, Seats, Tie, Word, matched, sorted, tied, word_of};
use crate::deps::{Lag, Order, Rule, RuleKind, default_rules};
use crate::groups::Groups;
use crate::names::{Levels, NameRow, Names, Stand};
use crate::params::Params;
use crate::ramps::{Asked, Ramps, Rolls, Side, StripGround};
use crate::sets::{RuleSet, SetRow, Sets};
use crate::inputs::Process;
use crate::release::{ReleaseLogic, release_logic};

/// What a task waits for: another task, by the rule that linked them, and how long after it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wait {
    pub on: usize,
    /// The rule, its place in the plan's rules.
    pub rule: usize,
    pub lag: Lag,
    /// The row (from 0) of the rule's lag parameter the lag was read from, for the waiting task's leaf (0122).
    pub given: Option<u32>,
}

/// A process on a leaf, or on the leaves of a blast unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    /// The leaf (a blast unit's first): its row in the table.
    pub row: usize,
    /// Each leaf it's on and its quantity there, in the table's order.
    pub parts: Vec<(usize, f64)>,
    /// The process, its place in the processes list.
    pub process: usize,
    /// Its quantity, in the process field's unit.
    pub quantity: f64,
    /// Its place in the order free units choose in, from 0.
    pub rank: usize,
    /// What it waits for.
    pub waits_on: Vec<Wait>,
}

/// The tasks of a table and what read them.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// The table's levels, top down, and each with its positions as the table keeps them.
    pub levels: Vec<String>,
    pub level_defs: Vec<TableLevel>,
    /// The strip and block levels, by place in `levels`.
    pub strip: usize,
    pub block: usize,
    /// Each leaf's word at each level, a row a leaf.
    pub words: Vec<Vec<String>>,
    /// The processes in the order read, with each one's field unit and the table's total of it.
    pub processes: Vec<Process>,
    pub units: Vec<String>,
    pub bases: Vec<Option<Basis>>,
    pub totals: Vec<f64>,
    pub tasks: Vec<Task>,
    /// The rules read, switched off ones too, and how many links each made (tasks held, for a hold; blast units, for
    /// the blast unit rule).
    pub rules: Vec<Rule>,
    pub links: Vec<usize>,
    /// The gaps each rule filled (0134): blocks without the seam it names, strips without the group.
    pub gaps: Vec<Gaps>,
    /// Rules whose `at` names nothing in the table, by their place: they link nothing, and the check says so.
    pub nowhere: Vec<usize>,
    /// What each `before` ties to what: the links are made from these, and again where a rule is left out to try.
    pub ties: Vec<Tie>,
    /// The rolling ramps (0142): what they leave standing, and what stays there. A piece that stays has no task.
    pub ramps: Ramps,
    /// The shared names, and what of their order the table goes against, in words.
    pub names: Names,
    pub names_against: Vec<String>,
    /// Which links are needed and the step each task is released on, before any equipment (0134). A run waits by the
    /// needed links alone.
    pub release: Arc<ReleaseLogic>,
    /// Each task's hold: no start before this day, by this rule, and the row of its date parameter it was read from.
    pub held: Vec<Option<(NaiveDate, usize)>>,
    pub held_given: Vec<Option<u32>>,
    /// The schedule's groupings (0122), a word a leaf each, the rules read as levels.
    pub groups: Groups,
    /// The parameter tables the setup read (0122, D2b), to name the rows a lag or a date came from.
    pub params: Params,
}

impl Plan {
    /// A task's leaf in words, a blast unit's words joined at each level where they differ: `1 › B1+B2 › U`.
    pub fn leaf_words(&self, t: usize) -> String {
        (0..self.levels.len()).map(|k| self.level_word(t, k)).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" › ")
    }

    /// A task's group in a grouping (0122), its leaves' groups each once, joined by `+`, as [`Plan::level_word`].
    pub fn group_word(&self, t: usize, g: usize) -> String {
        let words = &self.groups.list[g].words;
        let mut said: Vec<&str> = Vec::new();
        for &(r, _) in &self.tasks[t].parts {
            let w = words[r].as_str();
            if !said.contains(&w) {
                said.push(w);
            }
        }
        said.join("+")
    }

    /// A task's word at a level: its leaves' words, each once, joined by `+`.
    pub fn level_word(&self, t: usize, k: usize) -> String {
        let mut said: Vec<&str> = Vec::new();
        for &(r, _) in &self.tasks[t].parts {
            let w = self.words[r][k].as_str();
            if !said.contains(&w) {
                said.push(w);
            }
        }
        said.join("+")
    }

    /// A task in words: `Waste dig on 1 › B2 › U`.
    pub fn task_words(&self, t: usize) -> String {
        format!("{} on {}", self.processes[self.tasks[t].process].name, self.leaf_words(t))
    }

    /// Where a task's lag on a wait came from, for its why: `Area settings row 2, Area: South`; none for a typed lag.
    pub fn lag_from(&self, w: &Wait) -> Option<String> {
        let p = self.rules[w.rule].lag_param.as_ref()?;
        Some(self.params.row_said(&p.table, w.given? as usize))
    }

    /// Where a task's hold date came from, for its why; none for a typed date.
    pub fn hold_from(&self, t: usize) -> Option<String> {
        let (_, rule) = self.held[t]?;
        let p = self.rules[rule].until_param.as_ref()?;
        Some(self.params.row_said(&p.table, self.held_given[t]? as usize))
    }

    /// All the links the rules made.
    pub fn links_total(&self) -> usize {
        self.rules.iter().zip(&self.links).filter(|(r, _)| !matches!(r.kind, RuleKind::Hold | RuleKind::BlastUnit)).map(|(_, n)| n).sum()
    }

    /// How many links each rule made: `31 links: 10 process order, 5 down the stack, 16 along the strip`, with tasks
    /// held, blast units and rules switched off said after.
    pub fn links_said(&self) -> String {
        let mut each = Vec::new();
        for (rule, &n) in self.rules.iter().zip(&self.links) {
            each.push(match (rule.on, rule.kind) {
                (false, _) => format!("{} off", rule.name),
                (true, RuleKind::Hold) => format!("{n} task{} held ({})", if n == 1 { "" } else { "s" }, rule.name),
                (true, RuleKind::BlastUnit) => format!("{n} blast unit{}", if n == 1 { "" } else { "s" }),
                (true, _) => format!("{n} {}", rule.name),
            });
        }
        format!("{} links: {}", self.links_total(), each.join(", "))
    }

    /// What the rules came to read together (0134), a sentence each, to follow [`Plan::links_said`]: how many links are
    /// needed where some are covered, and the blocks a rule filled a gap on. Empty where there's nothing to say.
    pub fn needed_said(&self) -> String {
        let mut said = String::new();
        if self.release.kept < self.release.made {
            said.push_str(&format!(" {} of them needed: the rest are covered by those.", self.release.kept));
        }
        for rule in self.nowhere.iter().map(|&i| &self.rules[i]) {
            said.push_str(&format!(" {} is at {}, which no leaf has, so it links nothing.", rule.name, rule.at));
        }
        for (i, (rule, gaps)) in self.rules.iter().zip(&self.gaps).enumerate().filter(|(_, (r, _))| r.on) {
            let blocks = |n: usize| format!("{n} block{}", if n == 1 { "" } else { "s" });
            if rule.kind == RuleKind::AcrossStrips && gaps.up > 0 {
                said.push_str(&format!(" {} without {} on {}: the next one up stands for it.", blocks(gaps.up), rule.at, rule.name));
            } else if gaps.up > 0 {
                said.push_str(&format!(" {} without what {} finishes: the next one up stands for it.", blocks(gaps.up), rule.name));
            }
            if gaps.down > 0 {
                said.push_str(&format!(" {} without what waits on {}: the next one down waits for it.", blocks(gaps.down), rule.name));
            }
            if gaps.groups > 0 {
                said.push_str(&format!(" {} time{} a strip hadn't the group on {}: the nearest stands for it.", gaps.groups, if gaps.groups == 1 { "" } else { "s" }, rule.name));
            }
            if gaps.loops > 0 {
                let (s, they) = if gaps.loops == 1 { ("", "it") } else { ("s", "they") };
                said.push_str(&format!(" {} left {} link{s} out, as {they} would loop with the other rules, which come first.", rule.name, crate::setup::amount(gaps.loops as f64)));
            }
            if gaps.bare > 0 {
                said.push_str(&format!(" {} can't keep {} piece{} level with no bench on {}.", rule.name, crate::setup::amount(gaps.bare as f64), if gaps.bare == 1 { "" } else { "s" }, if gaps.bare == 1 { "it" } else { "them" }));
            }
            if gaps.unplaced > 0 {
                said.push_str(&format!(" {} with no shared name, so {} can't tell what's above or below there and passes them over.", blocks(gaps.unplaced), rule.name));
            }
            if rule.kind == RuleKind::Before && self.links[i] == 0 {
                said.push_str(&format!(" {} links nothing: neither place has another to go with.", rule.name));
            }
        }
        said
    }
}

/// Whether a plan was refused by its dependencies, not its table or processes.
pub fn refused_by_dependencies(said: &str) -> bool {
    said.starts_with("dependencies")
}

/// The shared names and the sets a scenario's dependencies read (0134), as their tables have them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Naming {
    pub names: Vec<NameRow>,
    pub sets: Vec<SetRow>,
    /// Where the leaves' solids are, for a rolling ramp at a grade (0142): none where no line has asked or none has one.
    pub ground: Option<Arc<StripGround>>,
}

/// The strip and block levels as Ready for a schedule reads them: the two just above the seam, whichever level the table
/// says that is.
pub fn strip_and_block(table: &Table) -> Result<(usize, usize), String> {
    let levels = table.level_names();
    if levels.is_empty() {
        return Err("the table has no levels: name a strip level and a block level at least".into());
    }
    let block = match table.seam_level() {
        Some(s) => s.checked_sub(1),
        None => Some(levels.len() - 1),
    };
    match block.filter(|&b| b >= 1) {
        Some(b) => Ok((b - 1, b)),
        None => Err(format!("the table needs a strip level and a block level above the seam: it has {}", levels.join(" › "))),
    }
}

/// The tasks a table's leaves make for these processes, linked by the three rules a schedule has with no dependencies
/// table.
pub fn plan_tasks(table: &Table, processes: &[Process]) -> Result<Plan, String> {
    plan_tasks_with(table, processes, &default_rules())
}

/// A rule's place in words for what it refuses: `dependencies row 3`. Everything the rules refuse starts `dependencies`.
fn rule_said(rule: &Rule) -> String {
    match rule.row {
        Some(r) => format!("dependencies row {r}"),
        None => format!("dependencies, {}", rule.name),
    }
}

/// A field's values as words, a number as it reads.
fn field_words(table: &Table, name: &str, rule: &Rule, what: &str) -> Result<Vec<String>, String> {
    let c = table
        .column(name)
        .or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(name)))
        .ok_or_else(|| format!("{}: the {what} field {name} isn't in the table", rule_said(rule)))?;
    Ok(match &c.values {
        ColumnValues::Text(v) => v.iter().map(|w| w.clone().unwrap_or_default().trim().to_string()).collect(),
        ColumnValues::Number(v) => v.iter().map(|x| x.map(|x| x.to_string()).unwrap_or_default()).collect(),
    })
}

/// The leaves a filter keeps, a level's shared names among its words, a name the table hasn't refused.
fn fitting(l: &Levels<'_>, when: &BTreeMap<String, String>, rule: &Rule, what: &str) -> Result<Vec<bool>, String> {
    let has = |k: &str| l.table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(k));
    if let Some(key) = when.keys().find(|k| !k.eq_ignore_ascii_case("range") && !has(k)) {
        return Err(format!("{}: {what} names {key}, which the table hasn't", rule_said(rule)));
    }
    Ok(l.keeps(when))
}

/// The set a rule is of; none for one in no set, which is for every pit.
fn set_of<'s>(rule: &Rule, sets: &'s Sets) -> Result<Option<&'s RuleSet>, String> {
    if rule.set.is_empty() {
        return Ok(None);
    }
    let of = sets.named(&rule.set).ok_or_else(|| {
        let have: Vec<&str> = sets.list.iter().map(|s| s.name.as_str()).collect();
        format!("{}: there's no set {}{}", rule_said(rule), rule.set, if have.is_empty() { ": the scenario has none".to_string() } else { format!(": they are {}", have.join(", ")) })
    })?;
    Ok(Some(of))
}

/// The processes a rule links: those it names, else those its default keeps.
fn processes_of(rule: &Rule, processes: &[Process], default: impl Fn(&Process) -> bool) -> Result<Vec<bool>, String> {
    processes_named(rule, &rule.processes, processes, default)
}

fn processes_named(rule: &Rule, named: &[String], processes: &[Process], default: impl Fn(&Process) -> bool) -> Result<Vec<bool>, String> {
    if named.is_empty() {
        return Ok(processes.iter().map(default).collect());
    }
    let mut keep = vec![false; processes.len()];
    for name in named {
        let p = processes.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or_else(|| {
            format!("{}: processes names {name}, which isn't one of {}", rule_said(rule), processes.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))
        })?;
        keep[p] = true;
    }
    Ok(keep)
}

/// A line along the strip: the strip, the place in the stack, the process and the words of what it's kept within.
type LineKey<'a> = (&'a [usize], &'a [usize], usize, String);

/// A pit's strips in the order, each with its groups along it and their leaves.
type StripsInOrder = BTreeMap<usize, BTreeMap<usize, Vec<usize>>>;

/// A blast unit's key: the strip, the blast group (or the block) and the blast horizon (or the place in the stack). A
/// leaf outside the rule's `where` is a unit of its own.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum UnitKey {
    /// The last says it's on a ramp's ground: a unit half on one is split there (0142).
    Unit(Vec<usize>, String, String, bool),
    Leaf(usize),
}

/// The tasks a table's leaves make for these processes, linked by the rules switched on.
pub fn plan_tasks_with(table: &Table, processes: &[Process], rules: &[Rule]) -> Result<Plan, String> {
    plan_tasks_grouped(table, processes, rules, &Groups::default())
}

/// A leaf's words in what a rule keeps within (levels, fields or groupings), joined: the key that keeps its links inside.
pub(crate) fn within_words(table: &Table, levels: &[String], by_level: &[Vec<String>], rule: &Rule) -> Result<Vec<String>, String> {
    let mut each: Vec<Vec<String>> = Vec::new();
    for name in &rule.within {
        match levels.iter().position(|l| l.eq_ignore_ascii_case(name)) {
            Some(k) => each.push(by_level[k].clone()),
            None => each.push(field_words(table, name, rule, "within")?),
        }
    }
    Ok((0..table.rows()).map(|r| each.iter().map(|w| w[r].as_str()).collect::<Vec<_>>().join("\u{1}")).collect())
}

/// The tasks a table's leaves make for these processes, linked by the rules switched on, the groupings read as fields of
/// the table (0122).
pub fn plan_tasks_grouped(table: &Table, processes: &[Process], rules: &[Rule], groups: &Groups) -> Result<Plan, String> {
    plan_tasks_setup(table, processes, rules, groups, &Params::default())
}

/// The tasks linked as [`plan_tasks_grouped`] links them, a lag or a hold date naming a parameter's column read for each
/// waiting or held task's leaf (0122, D2b); a leaf no row gives a value for is refused, named.
pub fn plan_tasks_setup(table: &Table, processes: &[Process], rules: &[Rule], groups: &Groups, params: &Params) -> Result<Plan, String> {
    plan_tasks_named(table, processes, rules, groups, params, &Naming::default())
}

/// The tasks linked as [`plan_tasks_setup`] links them, the rules reading the scenario's shared names as words of the
/// table's levels, and each rule of a set linking only the pits that use it (0134).
pub fn plan_tasks_named(table: &Table, processes: &[Process], rules: &[Rule], groups: &Groups, params: &Params, naming: &Naming) -> Result<Plan, String> {
    match plan_or_loop(table, processes, rules, groups, params, naming)? {
        (plan, None) => Ok(plan),
        (plan, Some(cycle)) => Err(loop_said(&plan, &cycle)),
    }
}

/// A loop in the links: tasks each waiting for the next, the last for the first, as (task, the wait it's held by).
type Cycle = Vec<(usize, Wait)>;

/// The rules that make a loop and the blocks in it, with the tasks they link (0134, decision 14): what's shown of rules
/// a run refuses.
#[derive(Debug, Clone)]
pub struct Looped {
    pub plan: std::sync::Arc<Plan>,
    /// The rules in it, their places among the plan's.
    pub rules: Vec<usize>,
    /// Its tasks, each waiting for the next.
    pub tasks: Vec<usize>,
}

/// As [`plan_tasks_named`], a loop's rules and blocks beside what it says where that's why it's refused.
pub(crate) fn plan_tasks_checked(table: &Table, processes: &[Process], rules: &[Rule], groups: &Groups, params: &Params, naming: &Naming) -> Result<Plan, (String, Option<Looped>)> {
    match plan_or_loop(table, processes, rules, groups, params, naming).map_err(|e| (e, None))? {
        (plan, None) => Ok(plan),
        (plan, Some(cycle)) => {
            let said = loop_said(&plan, &cycle);
            let mut rules: Vec<usize> = cycle.iter().map(|(_, w)| w.rule).collect();
            rules.sort_unstable();
            rules.dedup();
            Err((said, Some(Looped { plan: std::sync::Arc::new(plan), rules, tasks: cycle.iter().map(|c| c.0).collect() })))
        }
    }
}

/// Each leaf's words and their places in each level's order.
pub(crate) struct Placed {
    /// Each leaf's word at each level, a row a leaf.
    pub words: Vec<Vec<String>>,
    /// Each level's words in the table's order, so a leaf's place on each level is a number.
    pub place: Vec<BTreeMap<String, usize>>,
    pub at: Vec<Vec<usize>>,
}

impl Placed {
    pub fn of(table: &Table, levels: &[String]) -> Placed {
        let by_level = table.level_words();
        let words: Vec<Vec<String>> = (0..table.rows()).map(|r| by_level.iter().map(|l| l[r].clone()).collect()).collect();
        let place: Vec<BTreeMap<String, usize>> = levels
            .iter()
            .zip(by_level)
            .map(|(level, mut w)| {
                w.sort_by(|a, b| table.level_order(level, a, b));
                w.dedup();
                w.into_iter().enumerate().map(|(i, w)| (w, i)).collect()
            })
            .collect();
        let at = words.iter().map(|w| w.iter().enumerate().map(|(k, w)| place[k][w]).collect()).collect();
        Placed { words, place, at }
    }
}

/// A rolling ramp's line ready to work out: the leaves of its pits, those it keeps and the order its strips are dug in.
pub(crate) fn asked_ramp<'r>(lv: &Levels<'_>, rules: &'r [Rule], i: usize, sets: &Sets, within: Vec<String>) -> Result<Asked<'r>, String> {
    let rule = &rules[i];
    // With no seam level the last one is the block (0111), so benches named Bench would be read as the ramp's blocks.
    if lv.levels[lv.block].eq_ignore_ascii_case("bench") {
        return Err(format!("{}: {}: the table's {} is read as its blocks and its {} as its strips. Rename the level {} to Horizon, so it's read down the stack", rule_said(rule), rule.name, lv.levels[lv.block], lv.levels[lv.strip], lv.levels[lv.block]));
    }
    let set = set_of(rule, sets)?;
    let in_set = |mut keep: Vec<bool>| {
        if let Some(s) = set {
            keep.iter_mut().zip(&s.leaves).for_each(|(k, l)| *k &= l);
        }
        keep
    };
    let keep = in_set(fitting(lv, &rule.when, rule, "where")?);
    // The strips after the last one kept are the pit's own, so its pits are by all its words but the strips'.
    let pits: BTreeMap<String, String> = rule.when.iter().filter(|(k, _)| lv.level(k) != Some(lv.strip) && !k.eq_ignore_ascii_case("range")).map(|(k, v)| (k.clone(), v.clone())).collect();
    if let Some(k) = pits.keys().find(|k| lv.level(k).is_some_and(|k| k > lv.strip)) {
        return Err(format!("{}: {}: a rolling ramp is for whole strips, so where names pits and strips, not a {k}", rule_said(rule), rule.name));
    }
    let pits = in_set(lv.keeps(&pits));
    // The strips go in its own order, else the one the strips of its pits are dug in.
    let order = std::iter::once(rule)
        .chain(rules.iter().filter(|r| r.on && r.kind == RuleKind::AcrossStrips && (r.set.is_empty() || r.set.eq_ignore_ascii_case(&rule.set))))
        .map(|r| &r.order)
        .find(|o| **o != Order::Forward)
        .unwrap_or(&Order::Forward);
    Ok(Asked { rule: i, name: &rule.name, way: rule.down.as_ref(), side: Side::Pit, pits, keep, within, order })
}

/// What the rolling ramps switched on leave standing, and what waits for what (0142), worked out before any task is made.
#[allow(clippy::too_many_arguments)]
fn roll_ramps(lv: &Levels<'_>, rules: &[Rule], sets: &Sets, within: &dyn Fn(&Rule) -> Result<Vec<String>, String>, processes: &[Process], quantities: &[Vec<Option<f64>>], order_rows: &[usize], ground: Option<&StripGround>) -> Result<(Ramps, Vec<Rolls>), String> {
    let mut asked: Vec<Asked<'_>> = Vec::new();
    for (i, rule) in rules.iter().enumerate().filter(|(_, r)| r.on && r.kind == RuleKind::RollingRamp) {
        asked.push(asked_ramp(lv, rules, i, sets, within(rule)?)?);
    }
    if asked.is_empty() {
        return Ok((Ramps::default(), Vec::new()));
    }
    let has = |r: usize, digs: bool| processes.iter().zip(quantities).any(|(p, q)| (p.digs || !digs) && q[r].is_some_and(|q| q > 0.0));
    let digs: Vec<bool> = (0..lv.at.len()).map(|r| has(r, true)).collect();
    let (mut ramps, rolls) = crate::ramps::work_out(lv, &asked, &digs, order_rows, ground).map_err(|(i, e)| format!("{}: {}: {e}", rule_said(&rules[i]), rules[i].name))?;
    ramps.amounts = (0..digs.len()).filter(|&r| ramps.held[r]).flat_map(|r| quantities.iter().enumerate().filter_map(move |(p, q)| Some((r as u32, p as u32, q[r].filter(|q| *q > 0.0)?)))).collect();
    ramps.left = (0..processes.len()).map(|p| (p, (0..digs.len()).filter(|&r| ramps.stays[r]).filter_map(|r| quantities[p][r]).sum())).filter(|x: &(usize, f64)| x.1 > 0.0).collect();
    Ok((ramps, rolls))
}

fn plan_or_loop(table: &Table, processes: &[Process], rules: &[Rule], groups: &Groups, params: &Params, naming: &Naming) -> Result<(Plan, Option<Cycle>), String> {
    let grouped;
    let table = if groups.list.is_empty() {
        table
    } else {
        grouped = groups.on(table);
        &grouped
    };
    let levels = table.level_names();
    let (strip, block) = strip_and_block(table)?;
    let rows = table.rows();
    let by_level = table.level_words();
    let Placed { words, place, at } = Placed::of(table, &levels);
    let lv = Levels::new(table, &levels, (strip, block), &words, &place, &at).with_names(&naming.names)?;
    let sets = Sets::work_out(&naming.sets, &lv)?;

    // The processes in their order, ties as listed.
    let mut by_order: Vec<usize> = (0..processes.len()).collect();
    by_order.sort_by(|&a, &b| processes[a].order.total_cmp(&processes[b].order).then(a.cmp(&b)));
    let order_of = |p: usize| processes[p].order;

    // Each process's quantities.
    let mut quantities = Vec::with_capacity(processes.len());
    let mut units = Vec::with_capacity(processes.len());
    let mut totals = Vec::with_capacity(processes.len());
    let mut bases = Vec::with_capacity(processes.len());
    for p in processes {
        let c = table
            .columns
            .iter()
            .find(|c| c.name == p.field)
            .or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&p.field)))
            .ok_or_else(|| format!("the table has no field {} for {}", p.field, p.name))?;
        let ColumnValues::Number(v) = &c.values else {
            return Err(format!("{} for {} is words, not a quantity", c.name, p.name));
        };
        if let Some(r) = v.iter().position(|x| x.is_some_and(|x| x < 0.0 || !x.is_finite())) {
            return Err(format!("{} is {} on {}: a quantity can't be below zero", c.name, v[r].unwrap_or(f64::NAN), words[r].join(" › ")));
        }
        totals.push(v.iter().flatten().sum());
        units.push(c.unit.clone());
        bases.push(c.basis);
        quantities.push(v.clone());
    }

    let mut order_rows: Vec<usize> = (0..rows).collect();
    order_rows.sort_by(|&a, &b| at[a].cmp(&at[b]).then(a.cmp(&b)));
    let within_of = |rule: &Rule| within_words(table, &levels, &by_level, rule);

    // The blast unit each leaf is in, for the processes done by blast unit.
    let on: Vec<&Rule> = rules.iter().filter(|r| r.on).collect();
    let blast: Vec<(&Rule, Option<&RuleSet>)> = on.iter().copied().filter(|r| r.kind == RuleKind::BlastUnit).map(|r| Ok((r, set_of(r, &sets)?))).collect::<Result<_, String>>()?;
    // One a pit: those of two sets are never for the same one.
    let twice = blast.iter().enumerate().any(|(i, (_, a))| blast[..i].iter().any(|(_, b)| a.is_none() || b.is_none() || a.map(|s| &s.name) == b.map(|s| &s.name)));
    if twice {
        return Err(format!("dependencies: only one blast unit rule may be on for a pit, and {} are", blast.iter().map(|(r, _)| rule_said(r)).collect::<Vec<_>>().join(" and ")));
    }
    let by_unit: Vec<&str> = processes.iter().filter(|p| p.by_blast_unit).map(|p| p.name.as_str()).collect();
    if !by_unit.is_empty() && blast.is_empty() {
        return Err(format!("dependencies: {} {} done by blast unit, but no blast unit rule is on", by_unit.join(", "), if by_unit.len() == 1 { "is" } else { "are" }));
    }
    let (mut ramps, rolls) = roll_ramps(&lv, rules, &sets, &within_of, processes, &quantities, &order_rows, naming.ground.as_deref())?;
    let mut unit_of: Vec<UnitKey> = (0..rows).map(UnitKey::Leaf).collect();
    for (rule, set) in &blast {
        let keep = fitting(&lv, &rule.when, rule, "where")?;
        let group = if rule.group.is_empty() { None } else { Some(field_words(table, &rule.group, rule, "blast group")?) };
        let horizon = if rule.horizon.is_empty() { None } else { Some(field_words(table, &rule.horizon, rule, "blast horizon")?) };
        for r in (0..rows).filter(|&r| keep[r] && set.is_none_or(|s| s.leaves[r])) {
            let g = group.as_ref().map(|g| g[r].clone()).filter(|g| !g.is_empty()).unwrap_or_else(|| format!("\u{0}{}", at[r][block]));
            let h = horizon.as_ref().map(|h| h[r].clone()).filter(|h| !h.is_empty()).unwrap_or_else(|| format!("\u{0}{:?}", &at[r][block + 1..]));
            unit_of[r] = UnitKey::Unit(at[r][..=strip].to_vec(), g, h, ramps.holds(r));
        }
    }

    if ramps.any() && !by_unit.is_empty() {
        let mut sides: HashMap<(&[usize], &str, &str), [bool; 2]> = HashMap::new();
        for r in (0..rows).filter(|&r| !ramps.keeps(r) && processes.iter().zip(&quantities).any(|(p, q)| p.by_blast_unit && q[r].is_some_and(|q| q > 0.0))) {
            if let UnitKey::Unit(on, g, h, held) = &unit_of[r] {
                sides.entry((on, g, h)).or_default()[usize::from(*held)] = true;
            }
        }
        ramps.blasts = sides.values().filter(|s| s[0] && s[1]).count();
    }

    // A task for each leaf (or blast unit) and process with a quantity, in the order units choose in.
    let mut tasks: Vec<Task> = Vec::new();
    let mut of_leaf: Vec<Vec<usize>> = vec![Vec::new(); rows];
    let mut unit_tasks: HashMap<(usize, &UnitKey), usize> = HashMap::new();
    // Ground under the last ramps stays, so it has none.
    for &r in order_rows.iter().filter(|&&r| !ramps.keeps(r)) {
        for &p in &by_order {
            let Some(q) = quantities[p][r].filter(|q| *q > 0.0) else { continue };
            if processes[p].by_blast_unit {
                if let Some(&t) = unit_tasks.get(&(p, &unit_of[r])) {
                    tasks[t].parts.push((r, q));
                    tasks[t].quantity += q;
                    of_leaf[r].push(t);
                    continue;
                }
                unit_tasks.insert((p, &unit_of[r]), tasks.len());
            }
            of_leaf[r].push(tasks.len());
            tasks.push(Task { row: r, parts: vec![(r, q)], process: p, quantity: q, rank: tasks.len(), waits_on: Vec::new() });
        }
    }

    let mut waits: Vec<Vec<Wait>> = vec![Vec::new(); tasks.len()];
    let mut held: Vec<Option<(NaiveDate, usize)>> = vec![None; tasks.len()];
    let mut held_given: Vec<Option<u32>> = vec![None; tasks.len()];
    let leaf_said = |r: usize| words[r].iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ");
    let mut links = vec![0usize; rules.len()];
    let mut gaps = vec![Gaps::default(); rules.len()];
    let mut ties: Vec<Tie> = Vec::new();
    let mut nowhere = Vec::new();
    // What blocks level would have wait: how deep, the task, the one it waits for and the rule; and each task's depth.
    let mut level_wants: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut down = vec![0usize; tasks.len()];
    // The tasks on a leaf of the processes kept, and the lowest and highest in the process order among some.
    let kept = |r: usize, keep: &[bool], tasks: &[Task]| -> Vec<usize> { of_leaf[r].iter().copied().filter(|&t| keep[tasks[t].process]).collect() };
    let ends = |some: &[usize], tasks: &[Task], last: bool| -> Vec<usize> {
        let pick = |x: f64, y: f64| if last { x.max(y) } else { x.min(y) };
        let Some(edge) = some.iter().map(|&t| order_of(tasks[t].process)).reduce(pick) else { return Vec::new() };
        some.iter().copied().filter(|&t| order_of(tasks[t].process) == edge).collect()
    };
    let words_at = |r: usize, k: usize| words[r][k].as_str();

    // The first leaf a lag parameter gave nothing for, said once the rules are read.
    let mut refused_lag: Option<String> = None;
    for (i, rule) in rules.iter().enumerate() {
        if !rule.on {
            continue;
        }
        // A lag from a parameter, read for each leaf; why a leaf has none is said only for a leaf a link waits on.
        let lag_read = match &rule.lag_param {
            None => None,
            Some(p) => Some(params.read(table, p).map_err(|e| format!("{}: lag: {e}", rule_said(rule)))?),
        };
        let lag_at = |r: usize| -> Result<(Lag, u32), String> {
            let read = lag_read.as_ref().expect("read where there's a lag parameter");
            let (x, row) = read.number(r, || leaf_said(r)).map_err(|e| format!("{}: lag: {e}", rule_said(rule)))?;
            Lag::of_column(x, &read.unit, &read.param.column).map(|lag| (lag, row as u32)).map_err(|e| format!("{}: lag: {}: {e}", rule_said(rule), params.row_said(&read.param.table, row)))
        };
        let row_of: Vec<usize> = tasks.iter().map(|t| t.row).collect();
        let mut link = |t: usize, u: usize| {
            if t == u || refused_lag.is_some() {
                return;
            }
            let (lag, given) = match &lag_read {
                None => (rule.lag, None),
                Some(_) => match lag_at(row_of[t]) {
                    Ok((lag, row)) => (lag, Some(row)),
                    Err(e) => {
                        refused_lag.get_or_insert(e);
                        return;
                    }
                },
            };
            waits[t].push(Wait { on: u, rule: i, lag, given });
        };
        let set = set_of(rule, &sets)?;
        let of_set = |mut keep: Vec<bool>| {
            if let Some(s) = set {
                keep.iter_mut().zip(&s.leaves).for_each(|(k, l)| *k &= l);
            }
            keep
        };
        let keep = of_set(fitting(&lv, &rule.when, rule, "where")?);
        match rule.kind {
            RuleKind::BlastUnit => {
                let mut seen = std::collections::HashSet::new();
                for t in &tasks {
                    if (t.parts.len() > 1 || processes[t.process].by_blast_unit) && set.is_none_or(|s| s.leaves[t.row]) {
                        seen.insert(&unit_of[t.row]);
                    }
                }
                links[i] = seen.len();
            }
            // 1. A leaf's task waits for its tasks of the next lower order.
            RuleKind::ProcessOrder => {
                let procs = processes_of(rule, processes, |_| true)?;
                for r in (0..rows).filter(|&r| keep[r]) {
                    let leaf = kept(r, &procs, &tasks);
                    for &t in &leaf {
                        let mine = order_of(tasks[t].process);
                        let lower: Vec<usize> = leaf.iter().copied().filter(|&u| order_of(tasks[u].process) < mine).collect();
                        for u in ends(&lower, &tasks, true) {
                            link(t, u);
                        }
                    }
                }
            }
            // 2. Leaves of one block in their order, each with tasks waiting for the one above that has some, tasks the
            // two share left out.
            RuleKind::DownTheStack => {
                let procs = processes_of(rule, processes, |_| true)?;
                let mut blocks: BTreeMap<&[usize], Vec<usize>> = BTreeMap::new();
                for &r in &order_rows {
                    if !kept(r, &procs, &tasks).is_empty() {
                        blocks.entry(&at[r][..=block]).or_default().push(r);
                    }
                }
                for stack in blocks.values() {
                    for w in stack.windows(2) {
                        if !keep[w[1]] {
                            continue;
                        }
                        let (above, below) = (kept(w[0], &procs, &tasks), kept(w[1], &procs, &tasks));
                        let above_own: Vec<usize> = above.iter().copied().filter(|t| !below.contains(t)).collect();
                        let below_own: Vec<usize> = below.iter().copied().filter(|t| !above.contains(t)).collect();
                        for &t in &ends(&below_own, &tasks, false) {
                            for &u in &ends(&above_own, &tasks, true) {
                                link(t, u);
                            }
                        }
                    }
                }
            }
            // 3. Along the strip: per strip, place in the stack and process, groups in the order, blocks in each.
            RuleKind::AlongTheStrip => {
                let procs = processes_of(rule, processes, |p| p.digs)?;
                let group = if rule.group.is_empty() { None } else { Some(field_words(table, &rule.group, rule, "group")?) };
                let set_order = groups.named(&rule.group).map(|g| &g.order);
                let within = within_words(table, &levels, &by_level, rule)?;
                let blocks = place[block].len();
                let mut lines: BTreeMap<LineKey, Vec<usize>> = BTreeMap::new();
                if ramps.any() {
                    gaps[i].ramp = order_rows.iter().filter(|&&r| keep[r] && ramps.holds(r) && !kept(r, &procs, &tasks).is_empty()).count();
                }
                for &r in order_rows.iter().filter(|&&r| keep[r] && !ramps.holds(r)) {
                    for t in kept(r, &procs, &tasks) {
                        let line = lines.entry((&at[r][..=strip], &at[r][block + 1..], tasks[t].process, within[r].clone())).or_default();
                        if !line.contains(&t) {
                            line.push(t);
                        }
                    }
                }
                for line in lines.values() {
                    // Each task's group and block rank, from its first leaf.
                    let group_of = |t: usize| group.as_ref().map(|g| g[tasks[t].row].clone()).filter(|g| !g.is_empty()).unwrap_or_else(|| words_at(tasks[t].row, block).to_string());
                    let block_rank = |t: usize| rule.order.rank(words_at(tasks[t].row, block), at[tasks[t].row][block], blocks);
                    // A group's place: a grouping's order where its row gives one (those first), else its first block.
                    let mut groups: Vec<(usize, String, Vec<usize>)> = Vec::new();
                    let mut ordered: Vec<Option<f64>> = Vec::new();
                    for &t in line {
                        let g = group_of(t);
                        match groups.iter_mut().find(|x| x.1 == g) {
                            Some(x) => {
                                x.0 = x.0.min(block_rank(t));
                                x.2.push(t);
                            }
                            None => {
                                groups.push((block_rank(t), g, vec![t]));
                                ordered.push(set_order.and_then(|o| o[tasks[t].row]));
                            }
                        }
                    }
                    if let Order::List(list) = &rule.order {
                        for g in groups.iter_mut() {
                            if let Some(k) = list.iter().position(|w| w.eq_ignore_ascii_case(&g.1)) {
                                g.0 = k;
                            }
                        }
                    }
                    let mut by: Vec<usize> = (0..groups.len()).collect();
                    by.sort_by(|&a, &b| match (ordered[a], ordered[b]) {
                        (Some(x), Some(y)) => x.total_cmp(&y).then(groups[a].0.cmp(&groups[b].0)),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => groups[a].0.cmp(&groups[b].0),
                    });
                    let mut groups: Vec<(usize, String, Vec<usize>)> = by.into_iter().map(|i| std::mem::take(&mut groups[i])).collect();
                    for g in groups.iter_mut() {
                        g.2.sort_by_key(|&t| (block_rank(t), tasks[t].rank));
                    }
                    if rule.any_within {
                        for w in groups.windows(2) {
                            for &t in &w[1].2 {
                                for &u in &w[0].2 {
                                    link(t, u);
                                }
                            }
                        }
                    } else {
                        let flat: Vec<usize> = groups.iter().flat_map(|g| g.2.iter().copied()).collect();
                        for w in flat.windows(2) {
                            link(w[1], w[0]);
                        }
                    }
                }
            }
            // Each bench of a block waits for the blocks beside it to be near enough level: linked last, as the other rules
            // come first where the two would go round.
            RuleKind::BlocksLevel => {
                let procs = processes_of(rule, processes, |p| p.digs)?;
                let (benches, named) = rule.level_within().map_err(|e| format!("{}: within {e}", rule_said(rule)))?;
                let is = |l: &str| l.eq_ignore_ascii_case(&named) || [format!("{l}es"), format!("{l}s")].iter().any(|x| x.eq_ignore_ascii_case(&named));
                let bench = (block + 1..levels.len()).find(|&k| is(&levels[k])).ok_or_else(|| {
                    let below = levels[block + 1..].iter().map(|l| format!("1 {l}")).collect::<Vec<_>>().join(" or ");
                    format!("{}: the table has no level {named} under {}: {}", rule_said(rule), levels[block], if below.is_empty() { "it needs benches".into() } else { format!("say within {below}") })
                })?;
                // A strip's own ground and its ramp's apart, as they're dug apart.
                type Stacks = BTreeMap<usize, Vec<crate::level::Piece>>;
                let mut strips: BTreeMap<(&[usize], bool), Stacks> = BTreeMap::new();
                for &r in order_rows.iter().filter(|&&r| set.is_none_or(|s| s.leaves[r])) {
                    if kept(r, &procs, &tasks).is_empty() {
                        continue;
                    }
                    let stack = strips.entry((&at[r][..=strip], ramps.holds(r))).or_default().entry(at[r][block]).or_default();
                    let above = stack.last().map_or(0, |x| x.1);
                    let bare = words_at(r, bench).is_empty();
                    let deep = if bare { above } else { above.max(at[r][bench]) };
                    gaps[i].bare += usize::from(bare && keep[r]);
                    stack.push((r, deep));
                    of_leaf[r].iter().for_each(|&t| down[t] = down[t].max(deep));
                }
                for blocks in strips.values() {
                    let stacks: Vec<&Vec<crate::level::Piece>> = blocks.values().collect();
                    for pair in stacks.windows(2) {
                        for (own, beside) in [(pair[0], pair[1]), (pair[1], pair[0])] {
                            for ((r, deep), u) in crate::level::waits_beside(own, beside, benches) {
                                if !keep[r] || words_at(r, bench).is_empty() {
                                    continue;
                                }
                                let last = ends(&kept(u, &procs, &tasks), &tasks, true);
                                for t in kept(r, &procs, &tasks) {
                                    level_wants.extend(last.iter().filter(|&&u| u != t).map(|&u| (deep, t, u, i)));
                                }
                            }
                        }
                    }
                }
            }
            // Each block's top leaf waits for the same group on the strip before, dug to the horizon `at`. A block without
            // that horizon is dug to the next one up it has, and its blocks' own tops wait whichever they are; a strip
            // without the group uses the nearest it has (0134).
            RuleKind::AcrossStrips => {
                let procs = processes_of(rule, processes, |p| p.digs)?;
                let words = if rule.group.is_empty() { vec![String::new(); rows] } else { field_words(table, &rule.group, rule, "group")? };
                let within = within_words(table, &levels, &by_level, rule)?;
                let with_tasks: Vec<usize> = order_rows.iter().copied().filter(|&r| !kept(r, &procs, &tasks).is_empty() && set.is_none_or(|s| s.leaves[r])).collect();
                // Per pit and what it's kept within, the strips in the order, each with its groups along it.
                let mut pits: HashMap<(&[usize], &str), usize> = HashMap::new();
                let pit: Vec<usize> = (0..rows)
                    .map(|r| {
                        let next = pits.len();
                        *pits.entry((&at[r][..strip], within[r].as_str())).or_insert(next)
                    })
                    .collect();
                let seats = Seats::new(&lv, &words, groups.named(&rule.group), &pit, &with_tasks).0;
                let mut by_pit: BTreeMap<usize, StripsInOrder> = BTreeMap::new();
                for &r in &with_tasks {
                    let s = rule.order.rank(words_at(r, strip), at[r][strip], place[strip].len());
                    by_pit.entry(pit[r]).or_default().entry(s).or_default().entry(seats[r]).or_default().push(r);
                }
                // The horizon named, a shared name or the table's own word. None named is the bottom.
                let named = (block + 1..levels.len()).find_map(|k| lv.horizon(k, &rule.at));
                if named.is_none() && !rule.at.is_empty() {
                    nowhere.push(i);
                }
                if ramps.any() {
                    gaps[i].ramp = with_tasks.iter().filter(|&&r| ramps.holds(r)).count();
                }
                let mut filled: HashSet<&[usize]> = HashSet::new();
                let mut unplaced: HashSet<&[usize]> = HashSet::new();
                for strips in by_pit.values() {
                    let strips: Vec<&BTreeMap<usize, Vec<usize>>> = strips.values().collect();
                    for w in strips.windows(2) {
                        let (pairs, nearest) = matched(&w[0].keys().copied().collect::<Vec<_>>(), &w[1].keys().copied().collect::<Vec<_>>());
                        gaps[i].groups += nearest;
                        for (g, on) in pairs {
                            // The tasks that finish each block down to the horizon.
                            let mut holding: Vec<usize> = Vec::new();
                            for before in on.iter().map(|g| &w[0][g]) {
                                for leaves in before.chunk_by(|&a, &b| at[a][..=block] == at[b][..=block]) {
                                    let mut lowest = match &named {
                                        Some(h) => {
                                            let found = lv.stand_in(h, leaves, Stand::Up);
                                            if found.filled {
                                                filled.insert(&at[leaves[0]][..=block]);
                                            }
                                            if found.unplaced {
                                                unplaced.insert(&at[leaves[0]][..=block]);
                                            }
                                            found.leaves
                                        }
                                        None if rule.at.is_empty() => {
                                            let deepest = &at[*leaves.last().expect("a block's leaves")][block + 1..];
                                            leaves.iter().copied().filter(|&r| &at[r][block + 1..] == deepest).collect()
                                        }
                                        None => Vec::new(),
                                    };
                                    // On a ramp, the lowest dug with the strip stands for it.
                                    if lowest.iter().any(|&r| ramps.holds(r)) {
                                        let dug: Vec<usize> = leaves.iter().copied().filter(|&r| !ramps.holds(r)).collect();
                                        lowest = match (&named, dug.last()) {
                                            (_, None) => Vec::new(),
                                            (Some(h), _) => lv.stand_in(h, &dug, Stand::Up).leaves,
                                            (None, Some(&last)) => dug.iter().copied().filter(|&r| at[r][block + 1..] == at[last][block + 1..]).collect(),
                                        };
                                    }
                                    holding.extend(lowest.iter().flat_map(|&r| ends(&kept(r, &procs, &tasks), &tasks, true)));
                                }
                            }
                            for leaves in w[1][&g].chunk_by(|&a, &b| at[a][..=block] == at[b][..=block]) {
                                let Some(&first) = leaves.iter().find(|&&r| !ramps.holds(r)) else { continue };
                                let top = &at[first][block + 1..];
                                for &r in leaves.iter().filter(|&&r| keep[r] && !ramps.holds(r) && &at[r][block + 1..] == top) {
                                    for t in ends(&kept(r, &procs, &tasks), &tasks, false) {
                                        holding.iter().for_each(|&u| link(t, u));
                                    }
                                }
                            }
                        }
                    }
                }
                (gaps[i].up, gaps[i].unplaced) = (filled.len(), unplaced.len());
            }
            // Everything in the first place finished before anything in the second starts: tied here, and linked once
            // every other rule is, as those hold most of a place's tasks behind a few.
            RuleKind::Before => {
                let either = |own: &[String]| if own.is_empty() { rule.processes.clone() } else { own.to_vec() };
                let first = processes_named(rule, &either(&rule.from_processes), processes, |p| p.digs)?;
                let second = processes_named(rule, &either(&rule.to_processes), processes, |_| true)?;
                let has = |procs: &[bool]| (0..rows).map(|r| of_leaf[r].iter().any(|&t| procs[tasks[t].process])).collect::<Vec<bool>>();
                let (any, mut from, mut to) = (has(&vec![true; processes.len()]), has(&first), has(&second));
                // Counted from strip to strip, it leaves ramp ground to the ramp.
                let counted = rule.to.iter().any(|(k, w)| lv.level(k) == Some(strip) && matches!(word_of(w), Word::Count(_)));
                let out = counted && ramps.any();
                let within = within_words(table, &levels, &by_level, rule)?;
                let pairs_of = |from: &[bool], to: &[bool]| {
                    let ground = Ground { l: &lv, groups, sets: &sets, set, order_rows: &order_rows, within: &within, any: &any, from, to };
                    ground.pairs(rule).map_err(|e| format!("{}: {e}", rule_said(rule)))
                };
                let (mut pairs, filled) = pairs_of(&from, &to)?;
                gaps[i] = filled;
                if out {
                    let ramp: HashSet<usize> = pairs.iter().flat_map(|(a, b)| a.iter().chain(b)).copied().filter(|&r| ramps.holds(r)).collect();
                    gaps[i].ramp = ramp.len();
                    if !ramp.is_empty() {
                        (0..rows).filter(|&r| ramps.holds(r)).for_each(|r| (from[r], to[r]) = (false, false));
                        pairs = pairs_of(&from, &to)?.0;
                    }
                }
                for (from, to) in pairs {
                    let all = |leaves: &[usize], procs: &[bool]| leaves.iter().flat_map(|&r| kept(r, procs, &tasks)).map(|t| t as u32).collect::<BTreeSet<u32>>();
                    let (mut from, mut to) = (all(&from, &first), all(&to, &second));
                    // A blast unit over both places can wait for neither; any other task in both would wait for itself.
                    let both: Vec<u32> = from.intersection(&to).copied().collect();
                    for t in both {
                        if tasks[t as usize].parts.len() == 1 {
                            let on = &tasks[t as usize];
                            return Err(format!("{}: {} on {} is in both places, so it would wait for itself", rule_said(rule), processes[on.process].name, leaf_said(on.row)));
                        }
                        from.remove(&t);
                        to.remove(&t);
                    }
                    let to: Vec<u32> = to.into_iter().collect();
                    let lags = match &lag_read {
                        None => Vec::new(),
                        Some(_) => to
                            .iter()
                            .map(|&t| match lag_at(tasks[t as usize].row)? {
                                (Lag::Share(_), _) => Err(format!("{}: lag: a before waits until the first place is finished, so its lag is days or h, not a share", rule_said(rule))),
                                (lag, row) => Ok((lag, Some(row))),
                            })
                            .collect::<Result<_, _>>()?,
                    };
                    if !from.is_empty() && !to.is_empty() {
                        ties.push(Tie { rule: i, from: from.into_iter().collect(), to, lags });
                    }
                }
            }
            // Everything on a strip's ramp ground waits for what the next strip digs down to there.
            RuleKind::RollingRamp => {
                let digs = processes_of(rule, processes, |p| p.digs)?;
                let all = vec![true; processes.len()];
                let of = |leaves: &[usize], procs: &[bool]| leaves.iter().flat_map(|&r| kept(r, procs, &tasks)).map(|t| t as u32).collect::<BTreeSet<u32>>().into_iter().collect::<Vec<u32>>();
                for w in rolls.iter().filter(|w| w.rule == i) {
                    let (from, to) = (of(&w.from, &digs), of(&w.to, &all));
                    let lags = match &lag_read {
                        None => Vec::new(),
                        Some(_) => to
                            .iter()
                            .map(|&t| match lag_at(tasks[t as usize].row)? {
                                (Lag::Share(_), _) => Err(format!("{}: lag: ramp ground waits until the next strip is dug, so its lag is days or h, not a share", rule_said(rule))),
                                (lag, row) => Ok((lag, Some(row))),
                            })
                            .collect::<Result<_, _>>()?,
                    };
                    if !from.is_empty() && !to.is_empty() {
                        ties.push(Tie { rule: i, from, to, lags });
                    }
                }
            }
            // Tasks on the leaves kept start no sooner than the day.
            RuleKind::Hold => {
                let procs = processes_of(rule, processes, |_| true)?;
                let dates = match &rule.until_param {
                    None => None,
                    Some(p) => Some(params.read(table, p).map_err(|e| format!("{}: until: {e}", rule_said(rule)))?),
                };
                for r in (0..rows).filter(|&r| keep[r]) {
                    let (until, given) = match &dates {
                        None => (rule.until.expect("a hold is read with its date or a parameter"), None),
                        Some(read) => {
                            let (word, row) = read.word(r, || leaf_said(r)).map_err(|e| format!("{}: until: {e}", rule_said(rule)))?;
                            let day = crate::inputs::date(&word, &params.row_said(&read.param.table, row)).map_err(|e| format!("{}: until: {e}", rule_said(rule)))?;
                            (day, Some(row as u32))
                        }
                    };
                    for t in kept(r, &procs, &tasks) {
                        if held[t].is_none_or(|(d, _)| until > d) {
                            held[t] = Some((until, i));
                            held_given[t] = given;
                        }
                    }
                }
                links[i] = held.iter().filter(|h| h.is_some_and(|(_, k)| k == i)).count();
            }
            // The first tasks on the leaves `to` keeps wait for the last on the leaves `from` keeps.
            RuleKind::Link => {
                let procs = processes_of(rule, processes, |_| true)?;
                let from = of_set(fitting(&lv, &rule.from, rule, "from")?);
                let to = of_set(fitting(&lv, &rule.to, rule, "to")?);
                let holding: Vec<usize> = (0..rows).filter(|&r| from[r]).flat_map(|r| ends(&kept(r, &procs, &tasks), &tasks, true)).collect();
                if holding.is_empty() {
                    return Err(format!("{}: from keeps no leaf with a task", rule_said(rule)));
                }
                let waiting: Vec<usize> = (0..rows).filter(|&r| to[r]).flat_map(|r| ends(&kept(r, &procs, &tasks), &tasks, false)).collect();
                if waiting.is_empty() {
                    return Err(format!("{}: to keeps no leaf with a task", rule_said(rule)));
                }
                for &t in &waiting {
                    for &u in &holding {
                        link(t, u);
                    }
                }
            }
        }
    }

    // Each link once a rule, counted by the rule that made it.
    if let Some(e) = refused_lag {
        return Err(e);
    }
    let tied = tied(&ties, rules, &[], tasks.len(), &|t| waits[t].as_slice(), &|i| rule_said(&rules[i]))?;
    tied.into_iter().for_each(|(t, w)| waits[t].push(w));
    level_wants.sort_unstable();
    level_wants.dedup();
    let wants: Vec<(usize, usize)> = level_wants.iter().map(|w| (w.1, w.2)).collect();
    // Where the other rules go round by themselves, that's what is said.
    if let Some(kept) = (!wants.is_empty()).then(|| crate::level::without_loops(&waits, &down, &wants)).flatten() {
        for (&(_, t, u, i), kept) in level_wants.iter().zip(kept) {
            if kept {
                waits[t].push(Wait { on: u, rule: i, lag: Lag::None, given: None });
            } else {
                gaps[i].loops += 1;
            }
        }
    }
    for (t, w) in waits.into_iter().enumerate() {
        let mut w = w;
        sorted(&mut w);
        for x in &w {
            links[x.rule] += 1;
        }
        tasks[t].waits_on = w;
    }
    let names_against = lv.out_of_order(&order_rows);
    let names = lv.names;
    let level_defs = levels.iter().map(|l| table.levels.iter().find(|d| d.name.eq_ignore_ascii_case(l)).cloned().unwrap_or_else(|| TableLevel::new(l))).collect();
    let release = release_logic(&tasks, rules.len(), &[]).map(Arc::new);
    let looped = release.is_none();
    let release = release.unwrap_or_default();
    let plan = Plan { levels, level_defs, strip, block, words, processes: processes.to_vec(), units, bases, totals, tasks, rules: rules.to_vec(), links, gaps, nowhere, ties, ramps, names, names_against, release, held, held_given, groups: groups.clone(), params: params.clone() };
    let cycle = looped.then(|| find_loop(&plan)).flatten();
    Ok((plan, cycle))
}

/// A loop in the links, if any.
fn find_loop(plan: &Plan) -> Option<Cycle> {
    let n = plan.tasks.len();
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut waiting: Vec<usize> = plan.tasks.iter().map(|t| t.waits_on.len()).collect();
    for (t, task) in plan.tasks.iter().enumerate() {
        for w in &task.waits_on {
            after[w.on].push(t);
        }
    }
    let mut free: Vec<usize> = (0..n).filter(|&t| waiting[t] == 0).collect();
    let mut freed = vec![false; n];
    while let Some(t) = free.pop() {
        freed[t] = true;
        for &s in &after[t] {
            waiting[s] -= 1;
            if waiting[s] == 0 {
                free.push(s);
            }
        }
    }
    // Every task left waits for another left: follow them until one comes round again.
    let start = (0..n).find(|&t| !freed[t])?;
    let mut path: Vec<(usize, Wait)> = Vec::new();
    let mut seen: HashMap<usize, usize> = HashMap::new();
    let mut t = start;
    loop {
        if let Some(&k) = seen.get(&t) {
            return Some(path.split_off(k));
        }
        let w = *plan.tasks[t].waits_on.iter().find(|w| !freed[w.on]).expect("a task left waits for one left");
        seen.insert(t, path.len());
        path.push((t, w));
        t = w.on;
    }
}

/// A loop in words, the rules named: `Coal dig on 1 › B1 › U waits for Waste dig on 1 › B1 › L (link), which waits for …`.
fn loop_said(plan: &Plan, cycle: &[(usize, Wait)]) -> String {
    const SHOWN: usize = 6;
    let mut said: Vec<String> = cycle.iter().take(SHOWN).map(|(t, w)| format!("{} waits for {} ({})", plan.task_words(*t), plan.task_words(w.on), plan.rules[w.rule].name)).collect();
    if cycle.len() > SHOWN {
        said.push(format!("and {} more", cycle.len() - SHOWN));
    }
    let mut rules: Vec<&str> = cycle.iter().map(|(_, w)| plan.rules[w.rule].name.as_str()).collect();
    rules.sort_unstable();
    rules.dedup();
    format!("dependencies make a loop, so none of its tasks could start: {}. Switch off or change one of {}.", said.join("; "), rules.join(", "))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use zd_core::TableColumn;

    /// One strip of `blocks` blocks, seams U over L, each leaf 10,000 BCM of waste and 5,000 t of coal.
    pub(crate) fn strip_table(strips: usize, blocks: usize) -> Table {
        let mut s = Vec::new();
        let mut b = Vec::new();
        let mut seam = Vec::new();
        for i in 1..=strips {
            for j in 1..=blocks {
                for k in ["U", "L"] {
                    s.push(Some(i.to_string()));
                    b.push(Some(format!("B{j}")));
                    seam.push(Some(k.to_string()));
                }
            }
        }
        let n = s.len();
        let mut t = Table {
            columns: vec![
                TableColumn::text("Strip", s),
                TableColumn::text("Block", b),
                TableColumn::text("Seam", seam),
                TableColumn::number("Scheduled\\Waste\\volume", "m³", vec![Some(10_000.0); n]),
                TableColumn::number("Scheduled\\Coal\\tonnes", "t", vec![Some(5_000.0); n]),
            ],
            ..Table::default()
        };
        t.levels = vec![zd_core::TableLevel::new("Strip"), zd_core::TableLevel::new("Block"), zd_core::TableLevel::fixed("Seam", &["U", "L"])];
        t
    }

    pub(crate) fn dig_processes() -> Vec<Process> {
        vec![
            Process::new("Waste dig", "Scheduled\\Waste\\volume", 1.0, true),
            Process::new("Coal dig", "Scheduled\\Coal\\tonnes", 2.0, true),
        ]
    }

    pub(crate) fn waits(plan: &Plan, t: usize) -> Vec<String> {
        plan.tasks[t].waits_on.iter().map(|w| plan.task_words(w.on)).collect()
    }

    pub(crate) fn find(plan: &Plan, words: &str) -> usize {
        (0..plan.tasks.len()).find(|&t| plan.task_words(t) == words).unwrap_or_else(|| panic!("no task {words}"))
    }

    #[test]
    fn the_three_orders_link_a_strip_of_blocks_and_seams() {
        let plan = plan_tasks(&strip_table(1, 5), &dig_processes()).unwrap();
        assert_eq!((plan.strip, plan.block), (0, 1));
        assert_eq!(plan.tasks.len(), 20, "5 blocks × 2 seams × waste and coal");
        // Seam L sorts after U by its Fixed list, not by name.
        assert_eq!(plan.task_words(0), "Waste dig on 1 › B1 › U");
        assert_eq!(plan.task_words(3), "Coal dig on 1 › B1 › L");
        assert_eq!(waits(&plan, find(&plan, "Coal dig on 1 › B2 › U")), vec!["Coal dig on 1 › B1 › U", "Waste dig on 1 › B2 › U"]);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 1 › B2 › L")), vec!["Waste dig on 1 › B1 › L", "Coal dig on 1 › B2 › U"]);
        assert!(waits(&plan, find(&plan, "Waste dig on 1 › B1 › U")).is_empty());
        // 10 leaves each coal after waste; 5 blocks each L after U; 2 seams × 2 processes × 4 steps along.
        assert_eq!(plan.links, vec![10, 5, 16]);
        assert_eq!(plan.links_said(), "31 links: 10 process order, 5 down the stack, 16 along the strip");
        assert_eq!(plan.totals, vec![100_000.0, 50_000.0]);
        // Every link names its rule.
        let t = find(&plan, "Waste dig on 1 › B2 › L");
        let named: Vec<&str> = plan.tasks[t].waits_on.iter().map(|w| plan.rules[w.rule].name.as_str()).collect();
        assert_eq!(named, ["along the strip", "down the stack"]);
    }

    #[test]
    fn a_leaf_without_a_quantity_has_no_task_and_the_orders_close_over_it() {
        let mut t = strip_table(1, 3);
        // No U coal and no U waste on B2: its L waits on the block before along the strip, and nothing above it.
        if let ColumnValues::Number(v) = &mut t.columns[3].values {
            v[2] = None;
        }
        if let ColumnValues::Number(v) = &mut t.columns[4].values {
            v[2] = Some(0.0);
        }
        let plan = plan_tasks(&t, &dig_processes()).unwrap();
        assert_eq!(plan.tasks.len(), 10);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 1 › B2 › L")), vec!["Waste dig on 1 › B1 › L"]);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 1 › B3 › U")), vec!["Waste dig on 1 › B1 › U"], "along the strip past the empty leaf");
    }

    #[test]
    fn a_table_without_a_strip_and_block_or_a_field_is_refused() {
        let mut t = strip_table(1, 2);
        t.levels = vec![zd_core::TableLevel::new("Block"), zd_core::TableLevel::new("Seam")];
        assert!(plan_tasks(&t, &dig_processes()).unwrap_err().contains("needs a strip level and a block level"));
        let mut p = dig_processes();
        p[1].field = "ROM\\Coal\\tonnes".into();
        assert_eq!(plan_tasks(&strip_table(1, 2), &p).unwrap_err(), "the table has no field ROM\\Coal\\tonnes for Coal dig");
    }
}
