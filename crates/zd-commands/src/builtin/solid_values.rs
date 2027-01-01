//! Each solid's value of anything it can be coloured by (decision 0140): the one reader the view, the tables, the charts
//! and the report take it from, so they never say two things of one solid. What's on the solid, a table's field on the row
//! it's on, a scenario's last run on what was dug or dumped of it, or its group. Nothing here changes anything.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use chrono::{Duration, NaiveDate};
use zd_core::leaves::is_waste;
use zd_core::table_model::{levels_above_seam, natural};
use zd_core::{AttrValue, Body, ColourBy, ColumnValues, MEASURES, Material, Object, ObjectId, Project, ReadAs, Rgb, RunField, Schedule, Table, attribute_ci, attribute_word, measure};
use zd_sched::Timeline;
use zd_sched::dumps::{DUMP_ROW, LOOSE, STOOD};
use zd_sched::periods::each_share;
use zd_sched::trucks::{CYCLE_BY, FLEET, HOURS, WAITED, WANTED};

use super::schedule::{NOWHERE_ROWS_ATTRIBUTE, rows_from_words};
use super::schedule_cases::coal_and_waste;
use super::schedule_costs::Costing;
use super::schedule_dumps::{block_rows, fill_numbers, filled_of};
use super::schedule_fields::leaf_rows;
use super::schedule_ground::hours_of;
use super::schedule_groups::schedule_groups;
use super::schedule_held::{Measured, SetupCache};
use super::schedule_report::schedule_run_state;
use super::schedule_results::{RunRead, numbers, reporting_rows, run_read, words};
use super::schedule_setup::ran_on;

/// A solid with no word, row or place.
pub const NONE: u32 = u32::MAX;

/// Whole numbers with no more different ones than this are names, not amounts: strips 1 to 8.
const MOST_NUMBER_WORDS: usize = 40;

/// More reporting periods than this aren't told apart by colour.
const MOST_PERIODS: usize = 60;

/// The legend a strip ratio left at a date is on, whatever the date.
pub(super) const RATIO_LEFT: &str = "Strip ratio left";

/// A number too large to be one: waste left over no coal.
const NO_COAL_LEFT: &str = "No coal left";

/// Every solid's value, in the solids' order.
#[derive(Debug, Clone)]
pub enum Values {
    /// Words in their order, and each solid's place among them ([`NONE`] for none). `along`, they run in order and take a
    /// ramp's colours (reporting periods). `own`, the colour a word has of its own (Dug).
    Words { words: Vec<String>, at: Vec<u32>, along: bool, own: Vec<Option<Rgb>> },
    /// NaN for none, and infinity for what [`SolidValues::endless`] says.
    Numbers(Vec<f64>),
    Days(Vec<Option<NaiveDate>>),
}

/// A field read for every solid.
#[derive(Debug, Clone)]
pub struct SolidValues {
    /// The legend it's shown by: the last part of a column's name.
    pub field: String,
    pub unit: String,
    pub values: Values,
    /// The tonnes beside the field, each solid's share of its row's by volume; NaN for none.
    pub tonnes: Option<Vec<f64>>,
    /// What a number is where it's infinite, a ratio over nothing: a row of its own beside the numbers' bands.
    pub endless: Option<&'static str>,
    /// What to know of it: a run that's old.
    pub said: Vec<String>,
}

impl SolidValues {
    fn new(field: &str, unit: &str, values: Values) -> SolidValues {
        SolidValues { field: field.to_string(), unit: unit.to_string(), values, tonnes: None, endless: None, said: Vec::new() }
    }

    /// Names as if a solid had each, in the order given.
    pub(super) fn of_names(field: &str, words: &[String]) -> SolidValues {
        let values = match Values::read(words, None) {
            Values::Words { .. } => Values::of_words(words, Some(words)),
            other => other,
        };
        SolidValues::new(field, "", values)
    }

    /// Its values read as words or as numbers, what's infinite as its word.
    pub(super) fn read_as(self, how: ReadAs) -> Values {
        match (how, self.endless, self.values) {
            (ReadAs::Words, Some(endless), Values::Numbers(v)) => Values::of_words(&v.iter().map(|x| if x.is_infinite() { endless.to_string() } else { number_word(*x) }).collect::<Vec<_>>(), None),
            (_, _, values) => values.read_as(how),
        }
    }
}

/// A number as an attribute's is written; blank for none.
fn number_word(x: f64) -> String {
    if x.is_finite() { attribute_word(&AttrValue::Number(x)) } else { String::new() }
}

impl Values {
    /// Words from each solid's own, blanks none, in natural order or, where `order` has them, in its.
    fn of_words<S: AsRef<str>>(each: &[S], order: Option<&[String]>) -> Values {
        let mut place: HashMap<String, u32> = HashMap::new();
        let mut met: Vec<String> = Vec::new();
        // A run of solids shares its words, so most are the last one's.
        let mut last: (&str, u32) = ("", NONE);
        let at: Vec<u32> = each
            .iter()
            .map(|w| {
                let w = w.as_ref().trim();
                if w != last.0 {
                    let k = if w.is_empty() {
                        NONE
                    } else {
                        *place.entry(w.to_lowercase()).or_insert_with(|| {
                            met.push(w.to_string());
                            met.len() as u32 - 1
                        })
                    };
                    last = (w, k);
                }
                last.1
            })
            .collect();
        let mut listed: HashMap<String, usize> = HashMap::new();
        // One listed twice is where it's first listed.
        order.unwrap_or_default().iter().enumerate().for_each(|(k, w)| _ = listed.entry(w.trim().to_lowercase()).or_insert(k));
        let on_list: Vec<usize> = met.iter().map(|w| listed.get(&w.to_lowercase()).copied().unwrap_or(usize::MAX)).collect();
        let mut by: Vec<usize> = (0..met.len()).collect();
        by.sort_by(|a, b| on_list[*a].cmp(&on_list[*b]).then_with(|| natural(&met[*a], &met[*b])));
        let mut now = vec![NONE; met.len()];
        by.iter().enumerate().for_each(|(k, w)| now[*w] = k as u32);
        let own = vec![None; met.len()];
        Values::Words { words: by.into_iter().map(|k| std::mem::take(&mut met[k])).collect(), at: at.into_iter().map(|k| if k == NONE { NONE } else { now[k as usize] }).collect(), along: false, own }
    }

    /// Words given in their order, whether or not a solid has each.
    fn in_order(words: Vec<String>, at: Vec<u32>, along: bool) -> Values {
        let own = vec![None; words.len()];
        Values::Words { words, at, along, own }
    }

    /// Read from words as they stand: dates where every one is a date, else numbers where every one is a number and some
    /// aren't whole, else words.
    fn read<S: AsRef<str>>(each: &[S], order: Option<&[String]>) -> Values {
        let there = || each.iter().map(|w| w.as_ref().trim()).filter(|w| !w.is_empty());
        if order.is_none() && there().next().is_some_and(|w| day(w).is_some()) && there().all(|w| day(w).is_some()) {
            return Values::Days(each.iter().map(|w| day(w.as_ref().trim())).collect());
        }
        let number = |w: &str| w.parse::<f64>().ok().filter(|x| x.is_finite());
        if order.is_none() && there().next().is_some_and(|w| number(w).is_some()) && there().all(|w| number(w).is_some()) && there().any(|w| number(w).is_some_and(|x| x.fract() != 0.0)) {
            return Values::Numbers(each.iter().map(|w| number(w.as_ref().trim()).unwrap_or(f64::NAN)).collect());
        }
        Values::of_words(each, order)
    }

    /// Numbers as they are, or as words where they're names.
    fn of_numbers(each: Vec<f64>, may_name: bool) -> Values {
        let mut met: BTreeSet<i64> = BTreeSet::new();
        let names = may_name
            && each.iter().filter(|x| x.is_finite()).all(|x| {
                x.fract() == 0.0 && x.abs() < 1e9 && {
                    met.insert(*x as i64);
                    met.len() <= MOST_NUMBER_WORDS
                }
            });
        if names { Values::Numbers(each).read_as(ReadAs::Words) } else { Values::Numbers(each) }
    }

    /// The same read as words or as numbers, where they can be: a word that isn't a number is no value then.
    pub fn read_as(self, how: ReadAs) -> Values {
        match (how, self) {
            (ReadAs::Words, Values::Numbers(v)) => Values::of_words(&v.iter().map(|x| number_word(*x)).collect::<Vec<_>>(), None),
            (ReadAs::Words, Values::Days(v)) => Values::of_words(&v.iter().map(|d| d.map(|d| d.to_string()).unwrap_or_default()).collect::<Vec<_>>(), None),
            (ReadAs::Numbers, Values::Words { words, at, .. }) => {
                let each: Vec<f64> = words.iter().map(|w| w.parse().ok().filter(|x: &f64| x.is_finite()).unwrap_or(f64::NAN)).collect();
                Values::Numbers(at.into_iter().map(|k| each.get(k as usize).copied().unwrap_or(f64::NAN)).collect())
            }
            (_, same) => same,
        }
    }
}

/// A date, or a time to the minute, as the app writes them.
fn day(w: &str) -> Option<NaiveDate> {
    if w.len() != 10 && w.len() != 16 {
        return None;
    }
    NaiveDate::parse_from_str(w.get(..10)?, "%Y-%m-%d").ok()
}

/// The project's solids, and what's worked out of them once however many fields are read.
pub(crate) struct Solids<'a> {
    held: &'a SetupCache,
    project: &'a Project,
    pub of: Vec<&'a Arc<Object>>,
    pub is: Arc<Measured>,
    rows: RefCell<HashMap<ObjectId, Rc<Vec<u32>>>>,
}

/// What a solid's `material` says it is, as the seam cut writes it: waste, or else coal; none where it says nothing.
pub(super) fn material_of(o: &Object) -> Option<Material> {
    let said = attribute_ci(&o.attributes, "material").map(attribute_word).is_some_and(|m| !m.is_empty());
    said.then(|| if is_waste(&o.attributes) { Material::Waste } else { Material::Coal })
}

/// Every solid's volume of record, across the machine's cores: each is added up over its triangles.
pub(super) fn volumes(of: &[&Arc<Object>]) -> Vec<f64> {
    let volume = |o: &&Arc<Object>| if let Body::Solid(s) = &o.body { s.volume() } else { 0.0 };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        let parts: Vec<_> = of.chunks(of.len().div_ceil(threads).max(1)).map(|part| scope.spawn(move || part.iter().map(volume).collect::<Vec<f64>>())).collect();
        parts.into_iter().flat_map(|p| p.join().expect("a volume")).collect()
    })
}

fn table_of(project: &Project, id: ObjectId) -> Option<(&Arc<Object>, &Arc<Table>)> {
    let o = project.object(id)?;
    if let Body::Table(t) = &o.body { Some((o, t)) } else { None }
}

/// The table's row each solid is on, as [`Solids::rows_of`] keeps it: from the matching the cache holds till a solid changes.
fn rows_in(held: &SetupCache, project: &Project, of: &[&Arc<Object>], object: &Arc<Object>, t: &Table) -> Vec<u32> {
    let words = || {
        let by = t.level_words();
        Cow::Owned((0..t.rows()).map(|r| by.iter().map(|l| l[r].clone()).collect()).collect::<Vec<Vec<String>>>())
    };
    let mut out = vec![NONE; of.len()];
    // They come in the project's order, as `of` is in.
    let mut k = 0;
    for leaf in held.solid_leaves_by(project, object, t, &t.level_names(), words).iter() {
        while of[k].id != leaf.solid {
            k += 1;
        }
        out[k] = leaf.leaf as u32;
    }
    out
}

fn schedule_of(project: &Project, id: ObjectId) -> Result<(&Object, &Schedule), String> {
    match project.object(id).map(|o| (&**o, &o.body)) {
        Some((o, Body::Schedule(s))) => Ok((o, s)),
        _ => Err("the scenario its solids were coloured by isn't in the project now".into()),
    }
}

impl<'a> Solids<'a> {
    pub fn new(held: &'a SetupCache, project: &'a Project) -> Solids<'a> {
        let of: Vec<&Arc<Object>> = project.objects().filter(|o| matches!(o.body, Body::Solid(_))).collect();
        Solids { held, project, of, is: held.measured(project), rows: RefCell::default() }
    }

    /// Each solid's value of a field. Refused, in a planner's words, where what it's read from has gone.
    pub fn values(&self, by: &ColourBy) -> Result<SolidValues, String> {
        match by {
            ColourBy::Solid { name } => Ok(self.on_the_solid(name.trim())),
            ColourBy::Field { table, column, block } => self.in_a_table(*table, column, *block),
            ColourBy::Run { schedule, what, level, date } => self.of_a_run(*schedule, *what, level.trim(), date.trim()),
            ColourBy::Grouping { schedule, name } => self.in_a_group(*schedule, name.trim()),
        }
    }

    fn on_the_solid(&self, name: &str) -> SolidValues {
        let each: Vec<Option<&AttrValue>> = self.of.iter().map(|o| attribute_ci(&o.attributes, name)).collect();
        let on_any = each.iter().any(Option::is_some);
        if !on_any && MEASURES.iter().any(|m| m.eq_ignore_ascii_case(name)) {
            let v = if name.eq_ignore_ascii_case("volume") { self.is.volume.clone() } else { self.of.iter().map(|o| measure(o, name).unwrap_or(f64::NAN)).collect() };
            let unit = if name.eq_ignore_ascii_case("volume") { "BCM" } else { "m" };
            return SolidValues::new(name, unit, Values::Numbers(v));
        }
        let values = if each.iter().flatten().all(|a| matches!(a, AttrValue::Number(_))) {
            Values::of_numbers(each.iter().map(|a| if let Some(AttrValue::Number(x)) = a { *x } else { f64::NAN }).collect(), true)
        } else {
            Values::read(&each.iter().map(|a| a.map(attribute_word).unwrap_or_default()).collect::<Vec<_>>(), None)
        };
        let tonnes: Vec<f64> = self.of.iter().map(|o| if let Some(AttrValue::Number(t)) = attribute_ci(&o.attributes, "tonnes") { *t } else { f64::NAN }).collect();
        let mut out = SolidValues::new(name, "", values);
        out.tonnes = Some(tonnes).filter(|t| t.iter().any(|t| t.is_finite()));
        if !on_any {
            out.said.push(format!("no solid has {name}"));
        }
        out
    }

    /// The table's row each solid is on, matched as the play matches them, case aside; [`NONE`] for one on no row of it.
    fn rows_of(&self, object: &Arc<Object>, t: &Table) -> Rc<Vec<u32>> {
        if let Some(rows) = self.rows.borrow().get(&object.id) {
            return rows.clone();
        }
        let rows = Rc::new(rows_in(self.held, self.project, &self.of, object, t));
        self.rows.borrow_mut().insert(object.id, rows.clone());
        rows
    }

    fn in_a_table(&self, id: ObjectId, column: &str, block: bool) -> Result<SolidValues, String> {
        let (o, stored) = table_of(self.project, id).ok_or("the table its solids were coloured by isn't in the project now")?;
        let rows = self.rows_of(o, stored);
        let worked = if block || stored.calculated.iter().any(|c| c.name.eq_ignore_ascii_case(column)) { self.held.worked_out(stored, self.project) } else { stored.clone() };
        let t = &*worked;
        let c = t.columns.iter().find(|c| c.name == column).or_else(|| t.columns.iter().find(|c| c.name.eq_ignore_ascii_case(column))).ok_or_else(|| format!("{} has no {column} now", o.name))?;
        // A bench's coal and waste are on one row: its coal's ash isn't its waste's.
        let holds = (!block).then(|| c.name.split('\\').rev().skip(1).find_map(|p| [("coal", Material::Coal), ("waste", Material::Waste)].into_iter().find(|(w, _)| p.eq_ignore_ascii_case(w)).map(|(_, m)| m))).flatten();
        let row = |k: usize| Some(rows[k] as usize).filter(|r| *r != NONE as usize && holds.zip(self.is.material[k]).is_none_or(|(a, b)| a == b));
        let level = t.level_names().iter().any(|l| l.eq_ignore_ascii_case(&c.name));
        let values = match &c.values {
            ColumnValues::Text(v) => {
                let each: Vec<&str> = (0..self.of.len()).map(|k| row(k).and_then(|r| v[r].as_deref()).unwrap_or_default()).collect();
                if level { Values::of_words(&each, t.positions(&c.name)) } else { Values::read(&each, None) }
            }
            ColumnValues::Number(v) => {
                let v = if block { Cow::Owned(self.by_block(o, t, &c.name, v)?) } else { Cow::Borrowed(v) };
                let each: Vec<f64> = (0..self.of.len()).map(|k| row(k).and_then(|r| v[r]).unwrap_or(f64::NAN)).collect();
                if level { Values::Numbers(each).read_as(ReadAs::Words) } else { Values::of_numbers(each, c.rule.is_none() && c.unit.is_empty()) }
            }
        };
        let field = c.name.rsplit('\\').next().unwrap_or(&c.name);
        let mut out = SolidValues::new(field, &c.unit, values);
        out.tonnes = t.beside(&c.name, "tonnes").and_then(|n| t.column(n)).and_then(|c| if let ColumnValues::Number(v) = &c.values { Some(self.shared(v, t.rows(), &row)) } else { None });
        Ok(out)
    }

    /// A field added up over each block, on each of its rows.
    fn by_block(&self, o: &Object, t: &Table, column: &str, v: &[Option<f64>]) -> Result<Vec<Option<f64>>, String> {
        let rule = t.column(column).and_then(|c| c.rule.as_ref()).ok_or_else(|| format!("{column} of {} has no way to add up over a block", o.name))?;
        let (at, blocks) = blocks_of(t);
        let mut rows: Vec<Vec<usize>> = vec![Vec::new(); blocks];
        at.iter().enumerate().for_each(|(r, b)| rows[*b as usize].push(r));
        let mut out = vec![None; t.rows()];
        for rows in &rows {
            let total = zd_core::table_model::total(t, column, rule, v, rows);
            rows.iter().for_each(|r| out[*r] = total);
        }
        Ok(out)
    }

    /// Each row's amount shared among its solids by their volume.
    fn shared(&self, v: &[Option<f64>], rows: usize, row: &dyn Fn(usize) -> Option<usize>) -> Vec<f64> {
        let mut volume = vec![0.0; rows];
        (0..self.of.len()).filter_map(|k| Some((k, row(k)?))).for_each(|(k, r)| volume[r] += self.is.volume[k]);
        (0..self.of.len()).map(|k| row(k).and_then(|r| Some(v[r]? * if volume[r] > 0.0 { self.is.volume[k] / volume[r] } else { 0.0 })).unwrap_or(f64::NAN)).collect()
    }

    fn in_a_group(&self, id: ObjectId, name: &str) -> Result<SolidValues, String> {
        let (o, s) = schedule_of(self.project, id)?;
        let (table, t) = s.table.and_then(|t| table_of(self.project, t)).ok_or_else(|| format!("{} has no table picked", o.name))?;
        let view = schedule_groups(self.project, id)?;
        if let Some(refused) = view.refused {
            return Err(refused);
        }
        let g = view.groupings.into_iter().find(|g| g.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("{} has no grouping {name} now", o.name))?;
        let rows = self.rows_of(table, t);
        let each: Vec<&str> = rows.iter().map(|r| g.leaf_group.get(*r as usize).and_then(|k| g.groups.get(*k as usize)).map_or("", String::as_str)).collect();
        // Made groups are named for their blocks, so in natural order; typed ones in the table's.
        let order = (!g.made).then_some(g.groups.as_slice());
        Ok(SolidValues::new(&g.name, "", Values::of_words(&each, order)))
    }

    fn of_a_run(&self, id: ObjectId, what: RunField, level: &str, date: &str) -> Result<SolidValues, String> {
        let (o, s) = schedule_of(self.project, id)?;
        let (table, t) = s.table.and_then(|t| table_of(self.project, t)).ok_or_else(|| format!("{} has no table picked", o.name))?;
        // Three long reads that need nothing of each other, so at once: the run, the solids' rows and whether the run is old.
        let known = self.rows.borrow().contains_key(&table.id);
        let (project, held, of) = (self.project, self.held, &self.of);
        let (run, rows, state) = std::thread::scope(|scope| {
            let rows = scope.spawn(move || (!known).then(|| rows_in(held, project, of, table, t)));
            let state = scope.spawn(move || schedule_run_state(held, project, id));
            let run = run_read(Some(held), project, id);
            (run, rows.join().expect("the rows"), state.join().expect("the run's state"))
        });
        if let Some(rows) = rows {
            self.rows.borrow_mut().insert(table.id, Rc::new(rows));
        }
        let run = run?.ok_or_else(|| format!("{} hasn't been run", o.name))?;
        let dug = Moved::of(self, o, s, &run)?;
        let mut out = dug.read(what, level, date)?;
        if let Some(first) = state?.changed.first() {
            out.said.push(format!("{}'s run is old: {}", o.name, first.said));
        }
        Ok(out)
    }
}

/// Each row's block, and how many there are: its words on the levels above the seam, or down to the level Block where a
/// table of blocks has no level under them.
fn blocks_of(t: &Table) -> (Vec<u32>, usize) {
    let names = t.level_names();
    let above = match names.last() {
        Some(last) if levels_above_seam(&names) + 1 == names.len() && last.eq_ignore_ascii_case("block") => names.len(),
        _ => levels_above_seam(&names),
    };
    let by = t.level_words();
    let mut met: HashMap<String, u32> = HashMap::new();
    let at = (0..t.rows())
        .map(|r| {
            let mut key = String::new();
            for l in &by[..above] {
                key.push_str(&l[r].trim().to_lowercase());
                key.push('\u{1f}');
            }
            let next = met.len() as u32;
            *met.entry(key).or_insert(next)
        })
        .collect();
    (at, met.len())
}

/// A run's tasks by the solids they moved: a pit solid's are those that dug its row, its coal's or its waste's where its
/// `material` says which and there are any; a dump solid's are the loads tipped in its block.
struct Moved<'a> {
    solids: &'a Solids<'a>,
    o: &'a Object,
    s: &'a Schedule,
    run: &'a RunRead<'a>,
    log: &'a Table,
    /// Each solid's lot of tasks; [`NONE`] for one the run knows nothing of.
    lot: Vec<u32>,
    tasks: Lots,
    /// Each of the run's leaves' row in the scheduled table.
    leaf_row: Vec<Option<usize>>,
    /// Each solid's row in the scheduled table, and its block in the dumps' one.
    rows: Rc<Vec<u32>>,
    dump: Vec<u32>,
    filled: Option<(&'a Object, &'a Table)>,
    /// Each task's dump block; [`NONE`] where it tipped nothing.
    to: Vec<u32>,
    digs: Vec<bool>,
    holds: Vec<Option<Material>>,
}

/// Each lot's tasks, one list of them all in the lots' order.
struct Lots {
    from: Vec<u32>,
    tasks: Vec<u32>,
}

impl Lots {
    /// From each lot and a task of it; a lot's stay in the order given.
    fn of(lots: usize, pairs: &[(u32, u32)]) -> Lots {
        let mut from = vec![0; lots + 1];
        pairs.iter().for_each(|(l, _)| from[*l as usize + 1] += 1);
        (0..lots).for_each(|l| from[l + 1] += from[l]);
        let (mut next, mut tasks) = (from.clone(), vec![0; pairs.len()]);
        for (l, t) in pairs {
            tasks[next[*l as usize] as usize] = *t;
            next[*l as usize] += 1;
        }
        Lots { from, tasks }
    }

    fn each(&self) -> impl Iterator<Item = &[u32]> {
        self.from.windows(2).map(|w| &self.tasks[w[0] as usize..w[1] as usize])
    }
}

impl<'a> Moved<'a> {
    fn of(solids: &'a Solids<'a>, o: &'a Object, s: &'a Schedule, run: &'a RunRead<'a>) -> Result<Moved<'a>, String> {
        let project = solids.project;
        let Body::Table(log) = &run.output.body else { return Err(format!("{}'s output isn't a table", o.name)) };
        let (table, t) = s.table.and_then(|t| table_of(project, t)).ok_or_else(|| format!("{} has no table picked", o.name))?;
        let names = |k: usize| run.processes[k].name.as_str();
        let (coal, waste) = coal_and_waste(project, s, run.processes.iter().map(|p| (p.name.as_str(), p.unit.as_str())));
        let holds: Vec<Option<Material>> = (0..run.processes.len()).map(|k| if coal.iter().any(|c| c == names(k)) { Some(Material::Coal) } else { waste.iter().any(|w| w == names(k)).then_some(Material::Waste) }).collect();
        // Where no process is known to dig, they all count: a run whose processes have gone.
        let none_dig = run.processes.iter().all(|p| p.digs != Some(true));
        let digs: Vec<bool> = run.processes.iter().map(|p| none_dig || p.digs == Some(true)).collect();

        let filled = filled_of(project, &o.name);
        let to: Vec<u32> = match filled {
            Some((_, f)) => numbers(log, DUMP_ROW).iter().map(|r| if *r >= 1.0 && *r <= f.rows() as f64 { *r as u32 - 1 } else { NONE }).collect(),
            None => vec![NONE; log.rows()],
        };
        // Three lots a leaf: all that was dug, its coal, its waste; then one a dump block.
        let leaves = run.leaves.len();
        let mut pairs: Vec<(u32, u32)> = Vec::with_capacity(3 * log.rows());
        for r in 0..log.rows() {
            let (leaf, p) = (run.tasks.leaf[r] as usize, run.tasks.process[r] as usize);
            if digs[p] {
                pairs.push((3 * leaf as u32, r as u32));
                if let Some(m) = holds[p] {
                    pairs.push((3 * leaf as u32 + if m == Material::Coal { 1 } else { 2 }, r as u32));
                }
            }
            if to[r] != NONE {
                pairs.push((3 * leaves as u32 + to[r], r as u32));
            }
        }
        let tasks = Lots::of(3 * leaves + filled.map_or(0, |(_, f)| f.rows()), &pairs);

        let mut rows = solids.rows_of(table, t);
        let on_row = |rows: usize, found: &[Option<usize>]| {
            let mut on = vec![NONE; rows];
            found.iter().enumerate().for_each(|(k, r)| if let Some(r) = r { on[*r] = k as u32 });
            on
        };
        let leaf_row = leaf_rows(t, &run.levels, &run.leaves);
        let leaf_on = on_row(t.rows(), &leaf_row);
        let mut dump = vec![NONE; solids.of.len()];
        if let (Some((_, f)), Some((d, dt))) = (filled, s.dumps.and_then(|d| table_of(project, d))) {
            let block_on = on_row(dt.rows(), &leaf_rows(dt, &f.level_names(), &block_rows(f)));
            dump = solids.rows_of(d, dt).iter().map(|r| if *r == NONE { NONE } else { block_on[*r as usize] }).collect();
            // A solid both tables find is on the one whose own layer it's on, or whose levels name more of what it says of
            // itself, the pit's where they name as much: `strip` alone finds every lift of a dump strip.
            let (pit_levels, dump_levels) = (t.level_names(), dt.level_names());
            let fits = |k: usize, t: &Table, levels: &[String]| {
                let o = solids.of[k];
                (t.own_layer().is_none_or(|l| l == o.layer), levels.iter().filter(|l| attribute_ci(&o.attributes, l).is_some()).count())
            };
            let mut own = (*rows).clone();
            for (k, (row, block)) in own.iter_mut().zip(&mut dump).enumerate().filter(|(_, (r, b))| **r != NONE && **b != NONE) {
                if fits(k, dt, &dump_levels) > fits(k, t, &pit_levels) { *row = NONE } else { *block = NONE }
            }
            rows = Rc::new(own);
        }
        let lot = (0..solids.of.len())
            .map(|k| match (rows[k], dump[k]) {
                (NONE, NONE) => NONE,
                (NONE, b) => 3 * leaves as u32 + b,
                (row, _) if leaf_on[row as usize] == NONE => NONE,
                (row, _) => {
                    let leaf = leaf_on[row as usize];
                    // Coal whose waste is off and that isn't dug yet has no date: only a run with no process for coal at all
                    // says of it what it says of its row.
                    let own = solids.is.material[k].filter(|m| holds.contains(&Some(*m)));
                    3 * leaf + match own { None => 0, Some(Material::Coal) => 1, Some(Material::Waste) => 2 }
                }
            })
            .collect();
        Ok(Moved { solids, o, s, run, log, lot, tasks, leaf_row, rows, dump, filled, to, digs, holds })
    }

    /// A value a solid from one a lot; none for a lot with no tasks.
    fn each<T: Clone>(&self, none: T, value: impl Fn(&[u32]) -> Option<T>) -> Vec<T> {
        let by_lot: Vec<T> = self.tasks.each().map(|t| if t.is_empty() { None } else { value(t) }.unwrap_or_else(|| none.clone())).collect();
        self.lot.iter().map(|k| by_lot.get(*k as usize).unwrap_or(&none).clone()).collect()
    }

    /// The one with the most of `amount` over a lot's tasks, the first met where two have as much.
    fn most(tasks: &[u32], of: impl Fn(usize) -> u32, amount: &[f64]) -> Option<u32> {
        let mut sums: Vec<(u32, f64)> = Vec::new();
        for r in tasks.iter().map(|r| *r as usize) {
            let k = of(r);
            if k == NONE {
                continue;
            }
            match sums.iter_mut().find(|(x, _)| *x == k) {
                Some((_, s)) => *s += amount[r],
                None => sums.push((k, amount[r])),
            }
        }
        sums.into_iter().reduce(|a, b| if b.1 > a.1 { b } else { a }).map(|(k, _)| k)
    }

    fn sum(tasks: &[u32], v: &[f64]) -> f64 {
        tasks.iter().map(|r| v[*r as usize]).sum()
    }

    /// A number of each task averaged over a lot by hours.
    fn by_hours(&self, v: &[f64]) -> Values {
        let hours = &self.run.hours;
        Values::Numbers(self.each(f64::NAN, |t| {
            let known = || t.iter().map(|r| *r as usize).filter(|r| v[*r] > 0.0 && hours[*r] > 0.0);
            let over: f64 = known().map(|r| hours[r]).sum();
            (over > 0.0).then(|| known().map(|r| v[r] * hours[r]).sum::<f64>() / over)
        }))
    }

    fn days(&self, hour: impl Fn(&[u32]) -> f64) -> Result<Values, String> {
        let first = self.run.first.ok_or_else(|| format!("{}'s run says no dates", self.o.name))?;
        // A task finishing at midnight was dug the day before.
        Ok(Values::Days(self.each(None, |t| Some(Some(first + Duration::days(((hour(t) - 1e-6).max(0.0) / 24.0).floor() as i64))))))
    }

    /// A word a task has in the log, the one with the most hours.
    fn log_word(&self, column: &str) -> Values {
        let each = words(self.log, column);
        let mut place: HashMap<&str, u32> = HashMap::new();
        let mut met: Vec<&str> = Vec::new();
        let at: Vec<u32> = each
            .iter()
            .map(|w| {
                if w.is_empty() {
                    return NONE;
                }
                *place.entry(w.as_str()).or_insert_with(|| {
                    met.push(w);
                    met.len() as u32 - 1
                })
            })
            .collect();
        let said = self.each(NONE, |t| Self::most(t, |r| at[r], &self.run.hours));
        Values::of_words(&said.iter().map(|k| met.get(*k as usize).copied().unwrap_or("")).collect::<Vec<_>>(), None)
    }

    fn read(&self, what: RunField, level: &str, date: &str) -> Result<SolidValues, String> {
        let run = self.run;
        let (tasks, hours) = (&run.tasks, &run.hours);
        let last = |t: &[u32]| t.iter().map(|r| tasks.finish[*r as usize]).fold(0.0, f64::max);
        let first = |t: &[u32]| t.iter().map(|r| tasks.start[*r as usize]).fold(f64::INFINITY, f64::min);
        let is = |field: &str, unit: &str, values: Values| Ok(SolidValues::new(field, unit, values));
        match what {
            RunField::Digger => {
                // The fleet's own order, the units that moved nothing left out.
                let at = self.each(NONE, |t| Self::most(t, |r| tasks.unit[r], hours));
                is("Digger", "", used(&run.units, at))
            }
            RunField::Process => {
                let at = self.each(NONE, |t| Self::most(t, |r| tasks.process[r], hours));
                is("Process", "", used(&run.processes.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), at))
            }
            RunField::TruckFleet => is("Truck fleet", "", self.log_word(FLEET)),
            RunField::CycleFrom => is("Cycle from", "", self.log_word(CYCLE_BY)),
            RunField::DateDug => is("Date dug", "", self.days(last)?),
            RunField::DateStarted => is("Date started", "", self.days(|t| first(t) + 2e-6)?),
            RunField::Period => {
                let start = run.first.ok_or_else(|| format!("{}'s run says no dates", self.o.name))?;
                let line = Timeline { start };
                let (rows, _) = reporting_rows(self.solids.project, self.o.id);
                let cut = |kind: zd_sched::PeriodKind| {
                    let p = zd_sched::kind_edges(kind, &line, run.end_hour);
                    let at = self.each(NONE, |t| Some(p.edges.partition_point(|e| *e < last(t) - 1e-6).max(1) as u32 - 1));
                    used_along(&p.labels, at)
                };
                // The finest of the months, quarters and years it's reported by that are few enough to tell apart: shifts, days
                // and weeks are too many, and may stop before the run does.
                let ticked: Vec<_> = zd_sched::PeriodKind::ALL.into_iter().filter(|k| rows.iter().any(|r| r.grain == (*k).into())).collect();
                let finest = ticked.first().copied().unwrap_or(zd_sched::PeriodKind::Month);
                let many = |v: &Values| matches!(v, Values::Words { words, .. } if words.len() > MOST_PERIODS);
                let coarser = zd_sched::PeriodKind::ALL.into_iter().skip_while(|k| *k != finest).skip(1);
                let (mut by, mut values) = (finest, cut(finest));
                for kind in coarser {
                    if !many(&values) {
                        break;
                    }
                    (by, values) = (kind, cut(kind));
                }
                let word = |k: zd_sched::PeriodKind| zd_sched::Grain::from(k).word();
                let said = if by == finest { Vec::new() } else { vec![format!("{} is dug over more than {MOST_PERIODS} {}s, so it's coloured by {}", self.o.name, word(finest), word(by))] };
                Ok(SolidValues { said, ..SolidValues::new("Reporting period", "", values) })
            }
            RunField::State => is("State", "", self.state()?),
            RunField::WentTo => self.went_to(level),
            RunField::CameFrom => self.came_from(level),
            RunField::Rate => {
                let unit = self.one_unit();
                is("Rate", &if unit.is_empty() { "an hour".into() } else { format!("{unit} an hour") }, self.by_hours(&numbers(self.log, "Rate")))
            }
            RunField::RateShare => is("Rate against the usual", "%", self.by_hours(&self.against_usual())),
            RunField::CycleTime => {
                // Over the loads, as the Hauls page has it: a lot of short ones and one long one isn't the middle of the two.
                let (cycle, trucks) = (numbers(self.log, "Cycle time"), numbers(self.log, HOURS));
                is("Cycle time", "min", Values::Numbers(self.each(f64::NAN, |t| {
                    let known = || t.iter().map(|r| *r as usize).filter(|r| cycle[*r] > 0.0 && trucks[*r] > 0.0);
                    let loads: f64 = known().map(|r| 60.0 * trucks[r] / cycle[r]).sum();
                    (loads > 0.0).then(|| 60.0 * known().map(|r| trucks[r]).sum::<f64>() / loads)
                })))
            }
            RunField::TrucksWanted => is("Trucks wanted", "", self.by_hours(&numbers(self.log, WANTED))),
            RunField::TruckWait => is("Waiting for trucks", "h", self.added(WAITED)?),
            RunField::TipWait => is("Waiting to tip", "h", self.added(STOOD)?),
            RunField::CostBcm | RunField::CostTonne => self.cost(what),
            RunField::RatioLeft => self.ratio_left(date),
        }
    }

    /// Hours added up over a lot; refused where the run kept none.
    fn added(&self, column: &str) -> Result<Values, String> {
        if self.log.column(column).is_none() {
            return Err(format!("{}'s run has no {}", self.o.name, column.to_lowercase()));
        }
        let v = numbers(self.log, column);
        Ok(Values::Numbers(self.each(f64::NAN, |t| Some(Self::sum(t, &v)))))
    }

    /// The unit its digging is measured in, where it's all one.
    fn one_unit(&self) -> String {
        let mut units = self.run.processes.iter().zip(&self.digs).filter(|(_, d)| **d).map(|(p, _)| p.unit.as_str());
        let first = units.next().unwrap_or_default();
        if units.all(|u| u == first) { first.to_string() } else { String::new() }
    }

    /// Each task's rate as a percentage of the one its unit works that process at for the most hours.
    fn against_usual(&self) -> Vec<f64> {
        let rate = numbers(self.log, "Rate");
        let mut hours: HashMap<(u32, u32), Vec<(f64, f64)>> = HashMap::new();
        for (r, rate) in rate.iter().enumerate().filter(|(_, x)| **x > 0.0) {
            let at = hours.entry((self.run.tasks.unit[r], self.run.tasks.process[r])).or_default();
            match at.iter_mut().find(|(x, _)| x == rate) {
                Some((_, h)) => *h += self.run.hours[r],
                None => at.push((*rate, self.run.hours[r])),
            }
        }
        let usual: HashMap<(u32, u32), f64> = hours.into_iter().filter_map(|(k, v)| v.into_iter().reduce(|a, b| if b.1 > a.1 { b } else { a }).map(|(x, _)| (k, x))).collect();
        rate.iter().enumerate().map(|(r, x)| if *x > 0.0 { usual.get(&(self.run.tasks.unit[r], self.run.tasks.process[r])).map_or(f64::NAN, |u| 100.0 * x / u) } else { f64::NAN }).collect()
    }

    fn cost(&self, what: RunField) -> Result<SolidValues, String> {
        let costing = Costing::of(self.solids.project, self.s, self.run)?.filter(Costing::priced).ok_or_else(|| format!("{} has no costs with a rate", self.o.name))?;
        let each = costing.by_task();
        let (over, of, unit) = if what == RunField::CostBcm { (costing.waste(), Material::Waste, "$ a BCM") } else { (costing.coal(), Material::Coal, "$ a tonne") };
        // Drilling and the like on the waste's own row is the waste's cost, and not in the lots, which are what dug.
        let mut besides = vec![0.0; self.run.leaves.len()];
        if of == Material::Waste {
            (0..each.len()).filter(|r| !self.digs[self.run.tasks.process[*r] as usize]).for_each(|r| besides[self.run.tasks.leaf[r] as usize] += each[r]);
        }
        let v = self.tasks.each().enumerate().map(|(k, t)| {
            let mine = || t.iter().map(|r| *r as usize).filter(|r| self.holds[self.run.tasks.process[*r] as usize] == Some(of));
            let over: f64 = mine().map(|r| over[r]).sum();
            let more = besides.get(k / 3).filter(|_| k < 3 * besides.len()).copied().unwrap_or(0.0);
            if over > 0.0 { (mine().map(|r| each[r]).sum::<f64>() + more) / over } else { f64::NAN }
        });
        let v: Vec<f64> = v.collect();
        Ok(SolidValues::new(if of == Material::Waste { "Cost a BCM" } else { "Cost a tonne" }, unit, Values::Numbers(self.lot.iter().map(|k| v.get(*k as usize).copied().unwrap_or(f64::NAN)).collect())))
    }

    /// Each solid's block's waste not yet dug at a date over its coal not yet dug, as the monthly figures have both: by each
    /// digging process's own field, a task under way counted by the operating hours its digger has put in.
    fn ratio_left(&self, date: &str) -> Result<SolidValues, String> {
        let (run, name) = (self.run, &self.o.name);
        let of = |m: Material| (0..run.processes.len()).filter(|p| self.digs[*p] && self.holds[*p] == Some(m)).collect::<Vec<usize>>();
        let kinds = [("waste", of(Material::Waste)), ("coal", of(Material::Coal))];
        for (what, mine) in &kinds {
            let unit = |p: &usize| run.processes[*p].unit.trim();
            let first = mine.first().ok_or_else(|| format!("{name} digs no {what}, so it has no strip ratio"))?;
            if mine.iter().any(|p| !unit(p).eq_ignore_ascii_case(unit(first))) {
                return Err(format!("{name}'s {what} processes are in different units, so it has no strip ratio"));
            }
        }
        let first = run.first.ok_or_else(|| format!("{name}'s run says no dates"))?;
        let hour = if date.is_empty() { 0.0 } else { hours_of(date, &Timeline { start: first })? };

        let (table, stored) = self.s.table.and_then(|t| table_of(self.solids.project, t)).expect("picked, or there'd be no lots");
        let worked = self.solids.held.worked_out(stored, self.solids.project);
        let mut left: Vec<Option<Vec<f64>>> = vec![None; run.processes.len()];
        for p in kinds.iter().flat_map(|(_, mine)| mine) {
            let field = &run.processes[*p].field;
            let has = self.has(&worked, *p).ok_or_else(|| format!("{} has no {field} now, so {name} has no strip ratio", table.name))?;
            left[*p] = Some(has.iter().map(|x| x.unwrap_or(0.0)).collect());
        }
        let mine: Vec<bool> = left.iter().map(Option::is_some).collect();
        each_share(run.spans(), &[0.0, hour], &run.clocks, |r| mine[run.tasks.process[r] as usize], |r, k, share| {
            if let (0, Some(row), Some(left)) = (k, self.leaf_row[run.tasks.leaf[r] as usize], &mut left[run.tasks.process[r] as usize]) {
                left[row] -= run.tasks.done[r] * share;
            }
        });

        let (block, blocks) = blocks_of(stored);
        let mut sums = vec![[0.0; 2]; blocks];
        for (k, (_, mine)) in kinds.iter().enumerate() {
            for p in mine {
                let (left, has) = (left[*p].as_ref().expect("read"), self.has(&worked, *p).expect("read"));
                for ((b, left), has) in block.iter().zip(left).zip(has) {
                    // What's dug to a millionth is dug.
                    if *left > has.unwrap_or(0.0) * 1e-6 {
                        sums[*b as usize][k] += left;
                    }
                }
            }
        }
        let ratio = |row: u32| match sums.get(*block.get(row as usize)? as usize)? {
            [w, c] if *c > 0.0 => Some(w / c),
            [w, _] if *w > 0.0 => Some(f64::INFINITY),
            _ => None,
        };
        let unit = format!("{}/{}", run.processes[kinds[0].1[0]].unit, run.processes[kinds[1].1[0]].unit);
        let values = Values::Numbers(self.rows.iter().map(|r| ratio(*r).unwrap_or(f64::NAN)).collect());
        Ok(SolidValues { endless: Some(NO_COAL_LEFT), ..SolidValues::new(RATIO_LEFT, &unit, values) })
    }

    /// What a process has on each row of the scheduled table, where its field is one of numbers.
    fn has<'t>(&self, worked: &'t Table, p: usize) -> Option<&'t Vec<Option<f64>>> {
        match &worked.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&self.run.processes[p].field))?.values {
            ColumnValues::Number(v) => Some(v),
            ColumnValues::Text(_) => None,
        }
    }

    /// The dump blocks' names at a level, or whole; none where the run tipped nothing.
    fn dump_words(&self, level: &str) -> Result<Vec<String>, String> {
        let (_, f) = self.filled.ok_or_else(|| format!("{}'s run sent no waste to dumps", self.o.name))?;
        at_level(&f.level_names(), &block_rows(f), level).ok_or_else(|| format!("{}'s dumps have no level {level}", self.o.name))
    }

    fn went_to(&self, level: &str) -> Result<SolidValues, String> {
        let names = self.dump_words(level)?;
        let loose = numbers(self.log, LOOSE);
        let at = self.each(NONE, |t| Self::most(t, |r| self.to[r], &loose));
        // A dump solid is where it is, tipped on yet or not.
        let each: Vec<&str> = (0..at.len()).map(|k| if self.lot[k] == NONE || self.on_a_dump(k) { self.dump_of(k) } else { at[k] }).map(|b| names.get(b as usize).map_or("", String::as_str)).collect();
        // Told from the pit's own level of the name: dump strip 3 isn't pit strip 3.
        let field = if level.is_empty() { "Dump".into() } else { format!("Dump {}", level.to_lowercase()) };
        Ok(SolidValues::new(&field, "", Values::of_words(&each, None)))
    }

    fn came_from(&self, level: &str) -> Result<SolidValues, String> {
        let run = self.run;
        let names = at_level(&run.levels, &run.leaves, level).ok_or_else(|| format!("{}'s table has no level {level}", self.o.name))?;
        let words = Values::of_words(&names, None);
        let Values::Words { words, at: leaf_at, .. } = words else { unreachable!("words") };
        let loose = numbers(self.log, LOOSE);
        let at = self.each(NONE, |t| Self::most(t, |r| leaf_at[run.tasks.leaf[r] as usize], if t.iter().any(|r| loose[*r as usize] > 0.0) { &loose } else { &run.hours }));
        // The pit's strips are the colours they are anywhere, so a dump reads against the pit.
        Ok(SolidValues::new(if level.is_empty() { "Came from" } else { level }, "", used(&words, at)))
    }

    fn on_a_dump(&self, k: usize) -> bool {
        self.rows[k] == NONE && self.dump[k] != NONE
    }

    fn dump_of(&self, k: usize) -> u32 {
        if self.on_a_dump(k) { self.dump[k] } else { NONE }
    }

    /// Each solid's state: a pit solid's digging processes against what its row has for them, to a millionth; a dump's
    /// tipped against its room.
    fn state(&self) -> Result<Values, String> {
        const WORDS: [(&str, Rgb); 7] = [
            ("Dug", [0x3d, 0x9b, 0x5c]),
            ("Part dug", [0xf2, 0xa6, 0x00]),
            ("Not dug", [0x9d, 0xb4, 0xcc]),
            ("Nowhere to tip", [0xd9, 0x36, 0x3e]),
            ("Full", [0x7a, 0x5c, 0x3e]),
            ("Part full", [0xc4, 0x9a, 0x6c]),
            ("Empty", [0xe6, 0xd8, 0xc3]),
        ];
        let (project, run) = (self.solids.project, self.run);
        let (table, stored) = self.s.table.and_then(|t| table_of(project, t)).expect("picked, or there'd be no lots");
        let worked = self.solids.held.worked_out(stored, project);
        // What each process that digs has on each row.
        let has: Vec<Option<&Vec<Option<f64>>>> = (0..run.processes.len()).map(|p| if self.digs[p] { self.has(&worked, p) } else { None }).collect();
        // Rows are only the run's own while the table is as it ran on.
        let same = ran_on(&run.output.attributes).is_some_and(|(id, revision)| id == table.id.to_string() && revision == table.revision);
        let nowhere: Vec<HashSet<u32>> = match self.filled.and_then(|(o, _)| o.attributes.get(NOWHERE_ROWS_ATTRIBUTE)) {
            Some(AttrValue::Text(w)) if same => run.processes.iter().map(|p| rows_from_words(w, &p.name)).collect(),
            _ => vec![HashSet::new(); run.processes.len()],
        };
        let mut done: HashMap<(u32, u32), f64> = HashMap::new();
        let mut row_of = vec![NONE; run.leaves.len()];
        let pit = 3 * row_of.len() as u32;
        for (k, lot) in self.lot.iter().enumerate().filter(|(_, l)| **l < pit) {
            row_of[*lot as usize / 3] = self.rows[k];
        }
        for r in 0..run.tasks.leaf.len() {
            *done.entry((row_of[run.tasks.leaf[r] as usize], run.tasks.process[r])).or_default() += run.tasks.done[r];
        }
        let (tipped, room) = self.filled.map(|(_, f)| (fill_numbers(f, "Tipped"), fill_numbers(f, "Room"))).unwrap_or_default();

        let of = |k: usize| -> u32 {
            if self.on_a_dump(k) {
                let (t, r) = (tipped[self.dump[k] as usize], room[self.dump[k] as usize]);
                return if r > 0.0 && t >= r * (1.0 - 1e-6) { 4 } else if t > 0.0 { 5 } else { 6 };
            }
            let row = self.rows[k];
            if row == NONE {
                return NONE;
            }
            let there = |p: &usize| has[*p].and_then(|v| v[row as usize]).is_some_and(|x| x > 0.0);
            let own = self.solids.is.material[k].filter(|m| self.holds.contains(&Some(*m)));
            let mine: Vec<usize> = (0..has.len()).filter(there).filter(|p| own.is_none() || self.holds[*p] == own).collect();
            if mine.is_empty() {
                return NONE;
            }
            let share = |p: &usize| done.get(&(row, *p as u32)).copied().unwrap_or(0.0) / has[*p].and_then(|v| v[row as usize]).unwrap_or(1.0);
            if mine.iter().all(|p| share(p) >= 1.0 - 1e-6) {
                0
            } else if mine.iter().any(|p| nowhere[*p].contains(&(row + 1))) {
                3
            } else if mine.iter().any(|p| share(p) > 0.0) {
                1
            } else {
                2
            }
        };
        let at: Vec<u32> = (0..self.lot.len()).map(of).collect();
        let Values::Words { words, at, along, .. } = used(&WORDS.map(|(w, _)| w.to_string()), at) else { unreachable!("words") };
        let own = words.iter().map(|w| WORDS.iter().find(|(x, _)| x == w).map(|(_, c)| *c)).collect();
        Ok(Values::Words { words, at, along, own })
    }
}

/// The places' words at a level, case aside, or all of them joined with none named.
fn at_level(levels: &[String], places: &[Vec<String>], level: &str) -> Option<Vec<String>> {
    if level.is_empty() {
        return Some(places.iter().map(|w| w.iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" › ")).collect());
    }
    let k = levels.iter().position(|l| l.eq_ignore_ascii_case(level))?;
    Some(places.iter().map(|w| w[k].clone()).collect())
}

/// The words some solid has, in the order given.
fn used(words: &[String], at: Vec<u32>) -> Values {
    let mut there = vec![false; words.len()];
    at.iter().filter(|k| **k != NONE).for_each(|k| there[*k as usize] = true);
    let mut now = vec![NONE; words.len()];
    let kept: Vec<String> = (0..words.len()).filter(|k| there[*k]).enumerate().map(|(n, k)| { now[k] = n as u32; words[k].clone() }).collect();
    Values::in_order(kept, at.into_iter().map(|k| if k == NONE { NONE } else { now[k as usize] }).collect(), false)
}

/// The same, on a ramp from the first to the last.
fn used_along(words: &[String], at: Vec<u32>) -> Values {
    match used(words, at) {
        Values::Words { words, at, own, .. } => Values::Words { words, at, along: true, own },
        other => other,
    }
}

/// Every solid's value of one field, by its id, for a table, a property or a chart to show beside its colour.
pub fn solid_values(held: &SetupCache, project: &Project, by: &ColourBy) -> Result<(Vec<ObjectId>, SolidValues), String> {
    let solids = Solids::new(held, project);
    let values = solids.values(by)?;
    Ok((solids.of.iter().map(|o| o.id).collect(), values))
}
