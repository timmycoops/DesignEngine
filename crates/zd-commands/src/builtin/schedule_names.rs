//! A planner's own sorts and groups by name (decision 0133, decisions 6 to 8): `schedule.save_sort` and
//! `schedule.save_grouping` make one, change it or give it another name, `schedule.delete_sort` and
//! `schedule.delete_grouping` take one away. A rename follows everywhere the scenario names it (its path lines, its
//! other sorts and groups, its rates, its dependencies and the parameter tables its setup reads) in the same undo; one
//! still in use is not deleted, and the refusal says where it's used. A scenario's sets of dependencies and its shared
//! names (decision 0134) go the same way: `schedule.save_set`, `delete_set`, `save_name` and `delete_name`.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Body, Change, Object, ObjectId, ObjectKind, ParameterTable, Project, Schedule, Table, TableColumn};
use zd_sched::paths::directed;
use zd_sched::sorts::{name_refused, sorts_from_table};

use super::schedule::SCHEDULES_LAYER;
use super::schedule_path_edits::{cells_as_words, words_table};
use super::schedule_setup::{SETUP_PARTS, owned_by, part_of, part_rows_written, set_part, setup_table};
use super::schedule_tree::names_parameter_table;
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

pub(super) fn invalid(e: impl Into<String>) -> CommandError {
    CommandError::Invalid(e.into())
}

/// A schedule's own table as words to edit; an empty one with its part's columns where it has none yet.
pub(super) struct PartRows<'a> {
    part: &'static str,
    pub(super) o: Option<&'a Arc<Object>>,
    pub(super) columns: Vec<String>,
    pub(super) rows: Vec<Vec<String>>,
    changed: bool,
}

impl<'a> PartRows<'a> {
    fn read(inputs: &'a Inputs<'_>, schedule: &str, s: &Schedule, part: &'static str) -> Result<PartRows<'a>, CommandError> {
        let o = part_of(s, part).and_then(|id| inputs.object(id).ok());
        let (columns, rows) = match o.map(|x| &x.body) {
            Some(Body::Table(t)) => words_table(t),
            Some(_) => return Err(invalid(format!("{schedule}'s {part} isn't a table"))),
            None => (SETUP_PARTS.iter().find(|(k, _)| *k == part).expect("a setup part").1.iter().map(|c| c.trim_end_matches('#').to_string()).collect(), Vec::new()),
        };
        Ok(PartRows { part, o, columns, rows, changed: false })
    }

    pub(super) fn at(&self, column: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.eq_ignore_ascii_case(column))
    }

    pub(super) fn cell(&self, r: usize, column: &str) -> &str {
        self.at(column).map(|k| self.rows[r][k].trim()).unwrap_or("")
    }

    /// The rows naming `name` in `column`.
    pub(super) fn named(&self, column: &str, name: &str) -> Vec<usize> {
        (0..self.rows.len()).filter(|&r| self.cell(r, column).eq_ignore_ascii_case(name)).collect()
    }

    /// The rows at `at` replaced by `cells`, where the first of them stood; at the end where there was none. A column
    /// the table hasn't is added where a cell is given for it.
    pub(super) fn replace(&mut self, at: &[usize], cells: &[BTreeMap<String, String>]) {
        for name in cells.iter().flat_map(|c| c.iter().filter(|(_, v)| !v.is_empty()).map(|(k, _)| k)) {
            if self.at(name).is_none() {
                self.columns.push(name.clone());
                self.rows.iter_mut().for_each(|r| r.push(String::new()));
            }
        }
        let new: Vec<Vec<String>> = cells.iter().map(|c| self.columns.iter().map(|k| c.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()).unwrap_or_default()).collect()).collect();
        let first = at.first().copied().unwrap_or(self.rows.len());
        let mut row = 0;
        self.rows.retain(|_| (!at.contains(&row), row += 1).0);
        self.rows.splice(first..first, new);
        self.changed = true;
    }

    /// Rows put in above the row at `to`, at the end where that's how many there are.
    fn insert(&mut self, to: usize, cells: &[BTreeMap<String, String>]) {
        self.replace(&[], cells);
        self.rows[to..].rotate_right(cells.len());
    }

    /// The change that writes it back, if it changed: its table revised, or made as the schedule's own.
    fn written(&self, inputs: &Inputs<'_>, o: &Object, s: &mut Schedule) -> Result<Vec<Change>, CommandError> {
        if !self.changed {
            return Ok(Vec::new());
        }
        if let Some(x) = self.o {
            let Body::Table(t) = &x.body else { unreachable!("read as a table") };
            let next = part_rows_written(self.part, t, &self.columns, &self.rows).map_err(|e| invalid(format!("{}: {e}", x.name)))?;
            return Ok(vec![Change::revise_body(x, Body::Table(Arc::new(next)))]);
        }
        let base = format!("{} {}", o.name, self.part);
        let taken = |n: &str| inputs.objects().any(|x| x.name.eq_ignore_ascii_case(n));
        let name = std::iter::once(base.clone()).chain((2..).map(|k| format!("{base} {k}"))).find(|n| !taken(n)).expect("a free name");
        let id = ObjectId::new();
        let layer = if s.layer.is_empty() { SCHEDULES_LAYER.to_string() } else { s.layer.clone() };
        set_part(s, self.part, Some(id)).map_err(invalid)?;
        let columns: Vec<&str> = self.columns.iter().map(String::as_str).collect();
        let rows: Vec<Vec<&str>> = self.rows.iter().map(|r| r.iter().map(String::as_str).collect()).collect();
        Ok(vec![
            Change::CreateAs { id, name, layer, attributes: owned_by(o.id, Default::default()), body: Body::Table(Arc::new(setup_table(&columns, &rows))) },
            Change::revise_body(o, Body::Schedule(Arc::new(s.clone()))),
        ])
    }
}

/// How a cell of the setup names a sort, a grouping, a set or a shared name.
#[derive(Clone, Copy)]
pub(super) enum Naming<'n> {
    /// Filter words, by a part's name: `strip: 1-5; Area: North`.
    Filter,
    /// A path line's order or a sort's: a comma list, a way round after each name.
    Order,
    /// A comma list of names and other words: `Area, any`.
    List,
    /// The whole cell.
    Whole,
    /// Names set off by strokes, or one alone: `strip / Mining group`.
    Strokes,
    /// In the list of a level's filter words, alone or as `to Upper`, `!Upper` or an end of `Upper-Lower`; words with no
    /// part named are that list.
    Word(&'n str),
}

impl Naming<'_> {
    /// The cell with `old` named `new`, the rest of it as written; none where it doesn't name it.
    pub(super) fn renamed(self, cell: &str, old: &str, new: &str) -> Option<String> {
        // One name inside its words, the spaces round it and what follows it kept.
        let put = |words: &str, is: bool| -> Option<String> {
            let start = words.len() - words.trim_start().len();
            is.then(|| format!("{}{new}{}", &words[..start], &words[start + old.len()..]))
        };
        let each = |by: char, one: &dyn Fn(&str) -> Option<String>| -> Option<String> {
            let mut any = false;
            let out: Vec<String> = cell
                .split(by)
                .map(|item| match one(item) {
                    Some(x) => {
                        any = true;
                        x
                    }
                    None => item.to_string(),
                })
                .collect();
            any.then(|| out.join(&by.to_string()))
        };
        match self {
            Naming::Whole => put(cell, cell.trim().eq_ignore_ascii_case(old)),
            Naming::Strokes => put(cell, cell.trim().eq_ignore_ascii_case(old)).or_else(|| each('/', &|item| put(item, item.trim().eq_ignore_ascii_case(old)))),
            Naming::List => each(',', &|item| put(item, item.trim().eq_ignore_ascii_case(old))),
            Naming::Order => each(',', &|item| put(item, directed(item).0.eq_ignore_ascii_case(old))),
            Naming::Filter => each(';', &|item| put(item, item.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(old)))),
            Naming::Word(level) => {
                let word = |item: &str| -> Option<String> {
                    let start = item.len() - item.trim_start().len();
                    let after = |s: &str| s.len() - s.trim_start().len();
                    let mut from = start;
                    if item[from..].starts_with('!') {
                        from += 1 + after(&item[from + 1..]);
                    }
                    let bare = item[from..].trim_end();
                    let is = |w: &str| w.trim().eq_ignore_ascii_case(old);
                    let put = |a: usize, w: &str| {
                        let a = a + after(w);
                        Some(format!("{}{new}{}", &item[..a], &item[a + old.len()..]))
                    };
                    if is(bare) {
                        return put(from, bare);
                    }
                    if bare.get(..3).is_some_and(|t| t.eq_ignore_ascii_case("to ")) && is(&bare[3..]) {
                        return put(from + 3, &bare[3..]);
                    }
                    // Both ends where both are it.
                    let dash = bare.match_indices('-').map(|(i, _)| i).find(|&i| is(&bare[..i]) || is(&bare[i + 1..]))?;
                    let end = |w: &str| if is(w) { format!("{}{new}{}", &w[..after(w)], &w[after(w) + old.len()..]) } else { w.to_string() };
                    Some(format!("{}{}-{}{}", &item[..from], end(&bare[..dash]), end(&bare[dash + 1..]), &item[from + bare.len()..]))
                };
                let list = |words: &str| -> Option<String> {
                    let new: Vec<Option<String>> = words.split(',').map(word).collect();
                    new.iter().any(Option::is_some).then(|| words.split(',').zip(new).map(|(was, now)| now.unwrap_or_else(|| was.to_string())).collect::<Vec<_>>().join(","))
                };
                if !cell.contains(':') {
                    return list(cell);
                }
                each(';', &|item| item.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(level)).and_then(|(k, words)| Some(format!("{k}:{}", list(words)?))))
            }
        }
    }
}

/// Where a scenario's own tables name a grouping: the part, the column and how. A groups row's `value` names one only
/// for a way that reads filter words or a field, so it's read by its `how`.
pub(super) const GROUPING_NAMED_IN: [(&str, &str, Naming); 21] = [
    ("paths", "place", Naming::Filter),
    ("paths", "order", Naming::Order),
    ("paths", "group", Naming::Strokes),
    ("sorts", "by", Naming::Order),
    ("rates", "where", Naming::Filter),
    ("cycles", "where", Naming::Filter),
    ("tips", "where", Naming::Filter),
    ("releases", "after", Naming::Filter),
    ("dependencies", "where", Naming::Filter),
    ("dependencies", "from", Naming::Filter),
    ("dependencies", "to", Naming::Filter),
    ("dependencies", "group", Naming::Whole),
    ("dependencies", "horizon", Naming::Whole),
    ("dependencies", "within", Naming::List),
    ("sets", "pits", Naming::Filter),
    ("names", "where", Naming::Filter),
    ("groups", "where", Naming::Filter),
    ("groups", "value", Naming::Filter),
    ("feed", "source", Naming::List),
    ("feed", "feed group", Naming::List),
    ("feed", "bypass", Naming::Filter),
];

/// Whether a cell of a path line, or of a sort or a grouping it goes by, names a sort (or a `grouping`).
pub(super) fn names_in_path(part: &str, column: &str, cell: &str, name: &str, grouping: bool) -> bool {
    let at: &[(&str, &str, Naming)] = if grouping { &GROUPING_NAMED_IN } else { &SORT_NAMED_IN };
    at.iter().any(|(p, c, how)| *p == part && c.eq_ignore_ascii_case(column) && how.renamed(cell, name, name).is_some())
}

/// Where a sort is named: a path line's order.
const SORT_NAMED_IN: [(&str, &str, Naming); 1] = [("paths", "order", Naming::Order)];

/// Where a set is named: the rules that are of it.
const SET_NAMED_IN: [(&str, &str, Naming); 1] = [("dependencies", "set", Naming::Whole)];

/// Where a shared name of a level is named: a rule's places and horizon, and a set's pits where they're of that level.
pub(super) fn name_named_in(level: &str, pits: bool) -> Vec<(&'static str, &'static str, Naming<'_>)> {
    let word = Naming::Word(level);
    let mut out = vec![("dependencies", "where", word), ("dependencies", "from", word), ("dependencies", "to", word), ("dependencies", "at", Naming::Whole)];
    if pits {
        out.push(("sets", "pits", word));
    }
    out
}

/// A schedule and what of it a name may be in: its own tables, and the parameter tables its setup reads.
pub(super) struct Setup<'a> {
    pub(super) o: &'a Arc<Object>,
    s: Schedule,
    parts: Vec<PartRows<'a>>,
    params: Vec<(&'a Arc<Object>, ParameterTable, bool)>,
}

impl<'a> Setup<'a> {
    pub(super) fn read(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<Setup<'a>, CommandError> {
        let o = inputs.object(id)?;
        let Body::Schedule(s) = &o.body else {
            return Err(CommandError::WrongKind { id, expected: ObjectKind::Schedule, found: o.kind() });
        };
        let parts = ["paths", "sorts", "rates", "dependencies", "groups", "sets", "names", "feed", "cycles", "tips", "releases"].into_iter().map(|p| PartRows::read(inputs, &o.name, s, p)).collect::<Result<Vec<_>, _>>()?;
        let params = inputs
            .objects()
            .filter(|t| matches!(t.body, Body::ParameterTable(_)) && reads_table(inputs, s, t))
            .filter_map(|t| match &t.body {
                Body::ParameterTable(p) => Some((t, (**p).clone(), false)),
                _ => None,
            })
            .collect();
        Ok(Setup { o, s: (**s).clone(), parts, params })
    }

    pub(super) fn part(&mut self, part: &str) -> &mut PartRows<'a> {
        self.parts.iter_mut().find(|p| p.part == part).expect("a part read")
    }

    /// The scheduled table, which a sort's names and a new name are held against.
    fn table<'i>(&self, inputs: &'i Inputs<'_>) -> Result<Option<&'i Table>, CommandError> {
        Ok(match self.s.table.and_then(|id| inputs.object(id).ok()).map(|x| &x.body) {
            Some(Body::Table(t)) => Some(&**t),
            _ => None,
        })
    }

    /// Whether the scheduled table has a level or a field of a name already.
    fn on_table(table: Option<&Table>, name: &str) -> bool {
        table.is_some_and(|t| t.columns.iter().map(|c| &c.name).chain(t.calculated.iter().map(|c| &c.name)).any(|c| c.eq_ignore_ascii_case(name)) || t.level_names().iter().any(|l| l.eq_ignore_ascii_case(name)))
    }

    /// Refuses a name a sort or a grouping can't have, or that something else a line could name has already.
    fn free(&mut self, inputs: &Inputs<'_>, name: &str, was: Option<&str>) -> Result<(), CommandError> {
        if let Some(why) = name_refused(name) {
            return Err(invalid(why));
        }
        if was.is_some_and(|w| w.eq_ignore_ascii_case(name)) {
            return Ok(());
        }
        if Setup::on_table(self.table(inputs)?, name) {
            return Err(invalid(format!("{name} is a level or a field of the table already: name it something else")));
        }
        for (part, column, what) in [("sorts", "sort", "sort"), ("groups", "grouping", "grouping")] {
            if !self.part(part).named(column, name).is_empty() {
                return Err(invalid(format!("{} has a {what} named {name} already", self.o.name)));
            }
        }
        Ok(())
    }

    /// Every cell naming `old`, given to `each` as the part, its row and the cell renamed `new`; what it names it as.
    fn cells(parts: &mut [PartRows<'a>], at: &[(&str, &str, Naming<'_>)], old: &str, new: &str, mut each: impl FnMut(&mut PartRows<'a>, usize, usize, String)) {
        for &(part, column, how) in at {
            let p = parts.iter_mut().find(|p| p.part == part).expect("a part read");
            let Some(k) = p.at(column) else { continue };
            for r in 0..p.rows.len() {
                let how = match (part, column) {
                    ("groups", "value") => match p.cell(r, "how").to_ascii_lowercase().as_str() {
                        "range" => Naming::Filter,
                        "field" => Naming::Whole,
                        _ => continue,
                    },
                    _ => how,
                };
                if let Some(cell) = how.renamed(&p.rows[r][k], old, new) {
                    each(p, r, k, cell);
                }
            }
        }
    }

    /// Where a name is used, in a planner's words, each once.
    fn uses(&mut self, at: &[(&str, &str, Naming<'_>)], name: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        Setup::cells(&mut self.parts, at, name, name, |p, r, _, _| {
            let said = match p.part {
                "paths" => format!("{}'s line {}", p.cell(r, "unit"), p.cell(r, "line")),
                "sorts" => format!("the sort {}", p.cell(r, "sort")),
                "groups" => format!("the grouping {}", p.cell(r, "grouping")),
                "sets" => format!("the set {}", p.cell(r, "set")),
                "names" => format!("the shared name {}", p.cell(r, "name")),
                "dependencies" => format!("the rule {} (dependencies row {})", p.cell(r, "rule"), r + 1),
                part => format!("{part} row {}", r + 1),
            };
            if !out.contains(&said) {
                out.push(said);
            }
        });
        out
    }

    /// Where a grouping is used, the parameter tables filtered by it too. Its own rows go with it, so what they name
    /// doesn't hold it back.
    fn grouping_uses(&mut self, name: &str) -> Vec<String> {
        let own = format!("the grouping {name}");
        let mut uses: Vec<String> = self.uses(&GROUPING_NAMED_IN, name).into_iter().filter(|u| !u.eq_ignore_ascii_case(&own)).collect();
        uses.extend(self.params.iter().filter(|(_, t, _)| t.filters.iter().any(|f| f.eq_ignore_ascii_case(name))).map(|(t, ..)| format!("the parameter table {}", t.name)));
        uses
    }

    /// Renames everywhere it's used: how many cells, the paths' own counted by line.
    pub(super) fn rename(&mut self, at: &[(&str, &str, Naming<'_>)], old: &str, new: &str) -> usize {
        let mut n = 0;
        Setup::cells(&mut self.parts, at, old, new, |p, r, k, cell| {
            p.rows[r][k] = cell;
            p.changed = true;
            n += 1;
        });
        n
    }

    pub(super) fn written(mut self, inputs: &Inputs<'_>, said: String) -> Result<Outcome, CommandError> {
        let mut changes = Vec::new();
        for p in &self.parts {
            changes.extend(p.written(inputs, self.o, &mut self.s)?);
        }
        changes.extend(self.params.into_iter().filter(|p| p.2).map(|(t, p, _)| Change::revise_body(t, Body::ParameterTable(Arc::new(p)))));
        Ok(Outcome::new(changes).message(format!("{}: {said}", self.o.name)))
    }
}

/// Whether a schedule's setup reads a parameter table: a cell of one of its tables names a column of it, or a
/// calculated column looks it up.
fn reads_table(inputs: &Inputs<'_>, s: &Schedule, t: &Object) -> bool {
    s.owned_parts().iter().filter_map(|(_, id)| inputs.object(*id).ok()).any(|x| names_parameter_table(&x.body, t.id, &t.name))
}

/// Up to five of a list, the rest counted: `EX1's line 2, EX3's line 1 and 4 more`.
pub(super) fn few(list: &[String]) -> String {
    let more = list.len().saturating_sub(5);
    let said = list.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    if more > 0 { format!("{said} and {more} more") } else { said }
}

/// A sort or a grouping of the scenario's own, and where it's used, in words: what a delete is refused by.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NameUsesView {
    /// `sort`, `grouping`, `set` or `name`.
    pub kind: &'static str,
    pub name: String,
    pub uses: Vec<String>,
}

/// Every sort, grouping, set and shared name of a schedule with where it's used, each kind in its table's order.
pub fn schedule_name_uses(project: &Project, id: ObjectId) -> Result<Vec<NameUsesView>, String> {
    let inputs = Inputs::new(project, Default::default());
    let mut setup = Setup::read(&inputs, id).map_err(|e| e.to_string())?;
    let mut out: Vec<NameUsesView> = Vec::new();
    for (part, kind) in [("sorts", "sort"), ("groups", "grouping"), ("sets", "set"), ("names", "name")] {
        let p = setup.part(part);
        let names: Vec<String> = (0..p.rows.len()).map(|r| p.cell(r, kind).to_string()).filter(|n| !n.is_empty()).collect();
        for name in names {
            if out.iter().any(|x| x.kind == kind && x.name.eq_ignore_ascii_case(&name)) {
                continue;
            }
            let uses = match kind {
                "sort" => setup.uses(&SORT_NAMED_IN, &name),
                "set" => setup.uses(&SET_NAMED_IN, &name),
                "name" => setup.name_uses(&inputs, &name).map_err(|e| e.to_string())?,
                _ => setup.grouping_uses(&name),
            };
            out.push(NameUsesView { kind, name, uses });
        }
    }
    Ok(out)
}

pub(super) fn followed(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => ", and the one place that names it".into(),
        n => format!(", and the {n} places that name it"),
    }
}

/// `schedule.save_sort` (0133): a sort of a planner's own made or changed: its name and what it goes by, as a path
/// line's order writes it. With `was`, the sort of that name is the one changed, and every path line naming it follows
/// a new name. Refused where it goes by something the table hasn't. A schedule with no sorts table is given one. One undo.
pub struct SaveSort;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveSortParams {
    pub schedule: ObjectId,
    /// Its name; a sort of this name already is changed.
    pub name: String,
    /// What it goes by, `waste / coal_t down, strip`; left out, as it was.
    #[serde(default)]
    pub by: Option<String>,
    /// The name of the sort changed, where it gets another.
    #[serde(default)]
    pub was: Option<String>,
}

impl Command for SaveSort {
    type Params = SaveSortParams;
    const NAME: &'static str = "schedule.save_sort";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make, change or rename a sort of a planner's own, for a path line's order; a rename follows in every line that names it",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("name", FieldType::Text, "Its name"),
                Field::new("by", FieldType::Text, "What it goes by, first to last, each up or down: waste / coal_t down, strip; left out, as it was"),
                Field::new("was", FieldType::Text, "The name of the sort changed, where it gets another"),
            ],
            outputs: vec![Field::object("sorts", ObjectKind::Table, "The Sorts table")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let name = p.name.trim().to_string();
        let was = p.was.as_deref().map(str::trim).filter(|w| !w.is_empty());
        let at = setup.part("sorts").named("sort", was.unwrap_or(&name));
        if let (Some(w), true) = (was, at.is_empty()) {
            return Err(invalid(format!("{} has no sort named {w}", setup.o.name)));
        }
        let own = at.first().map(|&r| setup.part("sorts").cell(r, "sort").to_string());
        setup.free(inputs, &name, own.as_deref())?;
        let kept = at.first().map(|&r| setup.part("sorts").cell(r, "by").to_string());
        let Some(by) = p.by.as_deref().map(|b| b.trim().to_string()).or(kept) else {
            return Err(invalid(format!("say what {name} goes by, like strip or waste / coal_t down")));
        };
        setup.goes_by(inputs, &name, &by)?;
        let n = own.as_deref().map(|w| setup.rename(&SORT_NAMED_IN, w, &name)).unwrap_or(0);
        let said = match own {
            None => format!("made the sort {name}, by {by}"),
            Some(w) if w == name => format!("the sort {name} goes by {by}"),
            Some(w) => format!("the sort {w} is now {name}, by {by}{}", followed(n)),
        };
        // Its row changed in place, so any column of the planner's own on it stays.
        let sorts = setup.part("sorts");
        match (at.first(), sorts.at("sort"), sorts.at("by")) {
            (Some(&r), Some(i), Some(k)) => {
                (sorts.rows[r][i], sorts.rows[r][k]) = (name, by);
                sorts.changed = true;
            }
            _ => sorts.replace(&at, &[[("sort".to_string(), name), ("by".to_string(), by)].into()]),
        }
        setup.written(inputs, said)
    }
}

impl Setup<'_> {
    /// Refuses what a sort can't go by: nothing, another sort, or a name that's no level, field or grouping.
    fn goes_by(&mut self, inputs: &Inputs<'_>, name: &str, by: &str) -> Result<(), CommandError> {
        let one = Table { columns: vec![TableColumn::text("sort", vec![Some(name.into())]), TableColumn::text("by", vec![Some(by.into())])], ..Table::default() };
        let read = sorts_from_table(&one).map_err(|e| invalid(e.trim_start_matches("sorts row 1: ")))?;
        let table = self.table(inputs)?;
        for item in read.iter().flat_map(|s| &s.by) {
            let (names, _) = directed(item);
            let parts: Vec<&str> = names.split(" / ").map(str::trim).collect();
            for n in &parts {
                if !self.part("sorts").named("sort", n).is_empty() {
                    return Err(invalid(format!("{name} can't go by {n}, a sort itself: write out what that one goes by")));
                }
                let grouping = parts.len() == 1 && !self.part("groups").named("grouping", n).is_empty();
                if table.is_some() && !grouping && !Setup::on_table(table, n) {
                    return Err(invalid(format!("{name} goes by {n}, which isn't a level or a field of the table, or a grouping")));
                }
            }
        }
        Ok(())
    }
}

/// `schedule.delete_sort` (0133): a sort taken away; refused while a path line names it, saying which. One undo.
pub struct DeleteSort;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteSortParams {
    pub schedule: ObjectId,
    pub name: String,
}

impl Command for DeleteSort {
    type Params = DeleteSortParams;
    const NAME: &'static str = "schedule.delete_sort";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Delete a sort of a planner's own; refused while a path line names it, saying which",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("name", FieldType::Text, "Its name")],
            outputs: vec![Field::object("sorts", ObjectKind::Table, "The Sorts table, the sort gone")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let at = setup.part("sorts").named("sort", p.name.trim());
        let Some(&r) = at.first() else { return Err(invalid(format!("{} has no sort named {}", setup.o.name, p.name.trim()))) };
        let name = setup.part("sorts").cell(r, "sort").to_string();
        let uses = setup.uses(&SORT_NAMED_IN, &name);
        if !uses.is_empty() {
            return Err(invalid(format!("{name} is in use, so it isn't deleted: {}", few(&uses))));
        }
        setup.part("sorts").replace(&at, &[]);
        setup.written(inputs, format!("deleted the sort {name}"))
    }
}

/// `schedule.save_grouping` (0133): a grouping of a planner's own made, changed or renamed: its rows of the Groups table,
/// top down (the first that fits a leaf wins), each a group, how it's made, its value, where and its order. With `was`, the
/// grouping of that name is the one changed, and a new name follows everywhere the scenario names it, the parameter
/// tables its setup reads among them. Rows left out stay as they were. One undo.
pub struct SaveGrouping;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveGroupingParams {
    pub schedule: ObjectId,
    pub name: String,
    /// Its rows, each `group`, `how`, `value`, `where` and `order` as the Groups table has them; left out, as they were.
    #[serde(default, deserialize_with = "rows_as_words")]
    pub rows: Option<Vec<BTreeMap<String, String>>>,
    /// The name of the grouping changed, where it gets another.
    #[serde(default)]
    pub was: Option<String>,
}

fn rows_as_words<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<BTreeMap<String, String>>>, D::Error> {
    #[derive(Deserialize)]
    struct Rows(#[serde(deserialize_with = "cells_as_words")] Vec<BTreeMap<String, String>>);
    Ok(Option::<Rows>::deserialize(d)?.map(|r| r.0))
}

impl Command for SaveGrouping {
    type Params = SaveGroupingParams;
    const NAME: &'static str = "schedule.save_grouping";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make, change or rename a grouping of a planner's own; a rename follows in the paths, sorts, groups, rates, dependencies and parameter tables that name it",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("name", FieldType::Text, "Its name"),
                Field::new("rows", FieldType::Text, "Its rows top down, each group, how (range, inside, every, length, split lines, field, parameter), value, where, order; left out, as they were"),
                Field::new("was", FieldType::Text, "The name of the grouping changed, where it gets another"),
            ],
            outputs: vec![Field::object("groups", ObjectKind::Table, "The Groups table")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let name = p.name.trim().to_string();
        let was = p.was.as_deref().map(str::trim).filter(|w| !w.is_empty());
        let at = setup.part("groups").named("grouping", was.unwrap_or(&name));
        if let (Some(w), true) = (was, at.is_empty()) {
            return Err(invalid(format!("{} has no grouping named {w}", setup.o.name)));
        }
        let own = at.first().map(|&r| setup.part("groups").cell(r, "grouping").to_string());
        setup.free(inputs, &name, own.as_deref())?;
        if own.is_none() && p.rows.as_ref().is_none_or(Vec::is_empty) {
            return Err(invalid(format!("say how {name} makes its groups: a row at least")));
        }
        if p.rows.as_ref().is_some_and(Vec::is_empty) {
            return Err(invalid(format!("{name} would have no rows left: delete the grouping instead")));
        }
        let mut rows = None;
        if let Some(given) = &p.rows {
            let columns = SETUP_PARTS.iter().find(|(k, _)| *k == "groups").expect("a groups part").1;
            let mut cells: Vec<BTreeMap<String, String>> = Vec::new();
            for (i, g) in given.iter().enumerate() {
                if let Some(k) = g.keys().find(|k| !columns.iter().any(|c| c.eq_ignore_ascii_case(k)) && setup.part("groups").at(k).is_none()) {
                    return Err(invalid(format!("row {}: {k} isn't a column of the groups: {}", i + 1, columns.join(", "))));
                }
                let mut c: BTreeMap<String, String> = g.iter().filter(|(k, _)| !k.eq_ignore_ascii_case("grouping")).map(|(k, v)| (k.clone(), v.trim().to_string())).collect();
                c.insert("grouping".into(), name.clone());
                cells.push(c);
            }
            let of = |c: &str| cells.iter().map(|r| r.iter().find(|(k, _)| k.eq_ignore_ascii_case(c)).map(|(_, v)| v.clone())).collect::<Vec<_>>();
            let read = Table { columns: columns.iter().map(|c| TableColumn::text(c, of(c))).collect(), ..Table::default() };
            let made = zd_sched::group_rows_from_table(&read).map_err(|e| invalid(e.trim_start_matches("groups ")))?;
            if made.len() < cells.len() {
                return Err(invalid(format!("a row of {name} says nothing: leave it out")));
            }
            rows = Some(cells);
        }
        let mut n = 0;
        if let Some(w) = own.as_deref().filter(|w| *w != name) {
            setup.rename_in_parameters(inputs, w, &name, &mut n)?;
            n += setup.rename(&GROUPING_NAMED_IN, w, &name);
        }
        let groups = setup.part("groups");
        let count = rows.as_ref().map_or(at.len(), Vec::len);
        match rows {
            // After the rename, so a row of its own naming another by the old name is as given.
            Some(cells) => groups.replace(&at, &cells),
            None => {
                let k = groups.at("grouping").expect("a grouping column, as its rows were found by it");
                at.iter().for_each(|&r| groups.rows[r][k] = name.clone());
                groups.changed = true;
            }
        }
        let rows_said = format!("{count} row{}", if count == 1 { "" } else { "s" });
        let said = match own {
            None => format!("made the grouping {name}, {rows_said}"),
            Some(w) if w == name => format!("the grouping {name} has {rows_said}"),
            Some(w) => format!("the grouping {w} is now {name}, {rows_said}{}", followed(n)),
        };
        setup.written(inputs, said)
    }
}

impl Setup<'_> {
    /// The parameter tables this scenario's setup reads that filter by the grouping, renamed too. One another scenario
    /// reads, with a grouping of the old name of its own, is refused: the rename would leave that one's filter naming
    /// nothing.
    fn rename_in_parameters(&mut self, inputs: &Inputs<'_>, old: &str, new: &str, n: &mut usize) -> Result<(), CommandError> {
        for (t, p, changed) in self.params.iter_mut() {
            if !p.filters.iter().any(|f| f.eq_ignore_ascii_case(old)) {
                continue;
            }
            for other in inputs.objects().filter(|o| o.id != self.o.id) {
                let Body::Schedule(s) = &other.body else { continue };
                if reads_table(inputs, s, t) && !PartRows::read(inputs, &other.name, s, "groups")?.named("grouping", old).is_empty() {
                    return Err(invalid(format!("{} filters by {old}, and {} reads it too with its own {old}: rename {old} there first, or give {} a table of its own", t.name, other.name, self.o.name)));
                }
            }
            if let Some(f) = p.filters.iter().find(|f| f.eq_ignore_ascii_case(new) && !f.eq_ignore_ascii_case(old)) {
                return Err(invalid(format!("{} filters by {f} already, beside {old}", t.name)));
            }
            let rename = |k: &mut String| {
                if k.eq_ignore_ascii_case(old) {
                    *k = new.to_string();
                }
            };
            p.filters.iter_mut().for_each(rename);
            for row in &mut p.rows {
                row.when = std::mem::take(&mut row.when).into_iter().map(|(mut k, v)| (rename(&mut k), (k, v)).1).collect();
            }
            p.check().map_err(|e| invalid(format!("{}: {e}", t.name)))?;
            *changed = true;
            *n += 1;
        }
        Ok(())
    }
}

/// `schedule.delete_grouping` (0133): a grouping taken away, every row of it; refused while anything the scenario reads
/// names it, saying what. One undo.
pub struct DeleteGrouping;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteGroupingParams {
    pub schedule: ObjectId,
    pub name: String,
}

impl Command for DeleteGrouping {
    type Params = DeleteGroupingParams;
    const NAME: &'static str = "schedule.delete_grouping";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Delete a grouping of a planner's own; refused while the scenario's setup names it, saying where",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("name", FieldType::Text, "Its name")],
            outputs: vec![Field::object("groups", ObjectKind::Table, "The Groups table, the grouping's rows gone")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let at = setup.part("groups").named("grouping", p.name.trim());
        let Some(&r) = at.first() else { return Err(invalid(format!("{} has no grouping named {}", setup.o.name, p.name.trim()))) };
        let name = setup.part("groups").cell(r, "grouping").to_string();
        let uses = setup.grouping_uses(&name);
        if !uses.is_empty() {
            return Err(invalid(format!("{name} is in use, so it isn't deleted: {}", few(&uses))));
        }
        setup.part("groups").replace(&at, &[]);
        setup.written(inputs, format!("deleted the grouping {name}, {} row{}", at.len(), if at.len() == 1 { "" } else { "s" }))
    }
}

impl Setup<'_> {
    /// The level a shared name is of, as its rows' `where` says: the lowest it names; and whether that's above the strip.
    /// None where there's no table yet, or none of its levels is named.
    pub(super) fn level_of_name(&mut self, inputs: &Inputs<'_>, name: &str) -> Result<Option<(String, bool)>, CommandError> {
        let Some(table) = self.table(inputs)? else { return Ok(None) };
        let levels = zd_core::leaves::levels(table);
        let strip = zd_sched::tasks::strip_and_block(&levels).map_or(0, |x| x.0);
        let names = self.part("names");
        let low = names.named("name", name).iter().flat_map(|&r| names.cell(r, "where").split(';')).filter_map(|w| levels.iter().position(|l| w.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(l)))).max();
        Ok(low.map(|k| (levels[k].clone(), k < strip)))
    }

    /// Where a shared name is used.
    pub(super) fn name_uses(&mut self, inputs: &Inputs<'_>, name: &str) -> Result<Vec<String>, CommandError> {
        let Some((level, pits)) = self.level_of_name(inputs, name)? else { return Ok(Vec::new()) };
        Ok(self.uses(&name_named_in(&level, pits), name))
    }
}

/// `schedule.save_set` (0134): a set of dependencies made, changed or renamed: its name and the pits that go by it, their
/// words at the level above the strip or filter words where a pit is a grouping. A new name follows in every dependency of
/// it. One undo.
pub struct SaveSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveSetParams {
    pub schedule: ObjectId,
    /// Its name; a set of this name already is changed.
    pub name: String,
    /// The pits that use it, `North, East` or `Area: North`; empty for none yet; left out, as they were.
    #[serde(default)]
    pub pits: Option<String>,
    /// The name of the set changed, where it gets another.
    #[serde(default)]
    pub was: Option<String>,
}

impl Command for SaveSet {
    type Params = SaveSetParams;
    const NAME: &'static str = "schedule.save_set";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make, change or rename a set of dependencies and the pits that go by it; a rename follows in every dependency of it",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("name", FieldType::Text, "Its name"),
                Field::new("pits", FieldType::Text, "The pits that use it: North, East, or Area: North where a pit is a grouping; left out, as they were"),
                Field::new("was", FieldType::Text, "The name of the set changed, where it gets another"),
            ],
            outputs: vec![Field::object("sets", ObjectKind::Table, "The Sets table")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let name = p.name.trim().to_string();
        if let Some(why) = zd_sched::sets::set_name_refused(&name) {
            return Err(invalid(why));
        }
        let was = p.was.as_deref().map(str::trim).filter(|w| !w.is_empty());
        let sets = setup.part("sets");
        let at = sets.named("set", was.unwrap_or(&name));
        if let (Some(w), true) = (was, at.is_empty()) {
            return Err(invalid(format!("{} has no set named {w}", setup.o.name)));
        }
        let own = at.first().map(|&r| sets.cell(r, "set").to_string());
        if own.as_ref().is_some_and(|w| !w.eq_ignore_ascii_case(&name)) && !sets.named("set", &name).is_empty() {
            return Err(invalid(format!("{} has a set named {name} already", setup.o.name)));
        }
        let pits = p.pits.as_deref().map(|x| x.trim().to_string()).or_else(|| at.first().map(|&r| sets.cell(r, "pits").to_string())).unwrap_or_default();
        if pits.contains(':') {
            zd_core::filter_from_words(&pits).map_err(|e| invalid(format!("pits: {e}")))?;
        }
        let n = own.as_deref().filter(|w| *w != name).map(|w| setup.rename(&SET_NAMED_IN, w, &name)).unwrap_or(0);
        let used = if pits.is_empty() { "used by no pit yet".to_string() } else { format!("used by {pits}") };
        let said = match own {
            None => format!("made the set {name}, {used}"),
            Some(w) if w == name => format!("the set {name} is {used}"),
            Some(w) => format!("the set {w} is now {name}, {used}{}", followed(n)),
        };
        let sets = setup.part("sets");
        match (at.first(), sets.at("set"), sets.at("pits")) {
            (Some(&r), Some(i), Some(k)) => {
                (sets.rows[r][i], sets.rows[r][k]) = (name, pits);
                sets.changed = true;
            }
            _ => sets.replace(&at, &[[("set".to_string(), name), ("pits".to_string(), pits)].into()]),
        }
        setup.written(inputs, said)
    }
}

/// `schedule.delete_set` (0134): a set taken away; refused while a dependency is of it, saying which. One undo.
pub struct DeleteSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteSetParams {
    pub schedule: ObjectId,
    pub name: String,
}

impl Command for DeleteSet {
    type Params = DeleteSetParams;
    const NAME: &'static str = "schedule.delete_set";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Delete a set of dependencies; refused while a dependency is of it, saying which",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("name", FieldType::Text, "Its name")],
            outputs: vec![Field::object("sets", ObjectKind::Table, "The Sets table, the set gone")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let at = setup.part("sets").named("set", p.name.trim());
        let Some(&r) = at.first() else { return Err(invalid(format!("{} has no set named {}", setup.o.name, p.name.trim()))) };
        let name = setup.part("sets").cell(r, "set").to_string();
        let uses = setup.uses(&SET_NAMED_IN, &name);
        if !uses.is_empty() {
            return Err(invalid(format!("{name} is in use, so it isn't deleted: {}", few(&uses))));
        }
        setup.part("sets").replace(&at, &[]);
        setup.written(inputs, format!("deleted the set {name}"))
    }
}

/// `schedule.save_name` (0134): a shared name made, changed, moved or renamed: the places it stands for, a row each
/// (`pit: South; seam: VU1-VU2`), and its place in the deposit's order. A new name follows in the dependencies and sets
/// that name it. One undo.
pub struct SaveName;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveNameParams {
    pub schedule: ObjectId,
    /// Its name; a shared name of this already is changed.
    pub name: String,
    /// The places it stands for, each filter words; left out, as they were.
    #[serde(default)]
    pub places: Option<Vec<String>>,
    /// The name it goes just above in the deposit's order, `""` for the bottom; left out, where it was, a new one at the
    /// bottom.
    #[serde(default)]
    pub above: Option<String>,
    /// The shared name changed, where it gets another.
    #[serde(default)]
    pub was: Option<String>,
}

impl Command for SaveName {
    type Params = SaveNameParams;
    const NAME: &'static str = "schedule.save_name";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Make, change, move or rename a shared name: one name for the bench, seam, strip or pit that different places call by different words; a rename follows in the dependencies and sets that name it",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![
                Field::new("name", FieldType::Text, "Its name"),
                Field::new("places", FieldType::Text, "The places it stands for, each filter words: pit: South; seam: VU1-VU2; left out, as they were"),
                Field::new("above", FieldType::Text, "The name it goes just above in the deposit's order, top down; empty for the bottom; left out, where it was"),
                Field::new("was", FieldType::Text, "The shared name changed, where it gets another"),
            ],
            outputs: vec![Field::object("names", ObjectKind::Table, "The Names table")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let name = p.name.trim().to_string();
        if let Some(why) = zd_sched::names::shared_name_refused(&name) {
            return Err(invalid(why));
        }
        let was = p.was.as_deref().map(str::trim).filter(|w| !w.is_empty());
        let names = setup.part("names");
        let at = names.named("name", was.unwrap_or(&name));
        if let (Some(w), true) = (was, at.is_empty()) {
            return Err(invalid(format!("{} has no shared name {w}", setup.o.name)));
        }
        let own = at.first().map(|&r| names.cell(r, "name").to_string());
        if own.as_ref().is_some_and(|w| !w.eq_ignore_ascii_case(&name)) && !names.named("name", &name).is_empty() {
            return Err(invalid(format!("{} has a shared name {name} already", setup.o.name)));
        }
        let places: Option<Vec<String>> = p.places.as_ref().map(|x| x.iter().map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect());
        if places.as_ref().map_or(own.is_none(), Vec::is_empty) {
            return Err(invalid(format!("say where {name} is, like pit: South; seam: VU1-VU2{}", if own.is_some() { ", or delete the name instead" } else { "" })));
        }
        if let Some(e) = places.iter().flatten().find_map(|w| zd_core::filter_from_words(w).err()) {
            return Err(invalid(format!("where: {e}")));
        }
        let above = p.above.as_deref().map(str::trim);
        if let Some(a) = above.filter(|a| !a.is_empty())
            && (setup.part("names").named("name", a).is_empty() || own.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(a)))
        {
            return Err(invalid(format!("{name} can't go above {a}: {}", if own.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(a)) { "it's the same name" } else { "there's no shared name of that" })));
        }
        let mut n = 0;
        if let Some(w) = own.as_deref().filter(|w| *w != name)
            && let Some((level, pits)) = setup.level_of_name(inputs, w)?
        {
            n = setup.rename(&name_named_in(&level, pits), w, &name);
        }
        let names = setup.part("names");
        let (i, k) = (names.at("name"), names.at("where"));
        let count = places.as_ref().map_or(at.len(), Vec::len);
        // Its rows as they were with any column of the planner's own, or as given.
        let rows: Vec<BTreeMap<String, String>> = match places {
            Some(given) => given.into_iter().map(|w| [("name".to_string(), name.clone()), ("where".to_string(), w)].into()).collect(),
            None => at.iter().map(|&r| names.columns.iter().cloned().zip(names.rows[r].iter().cloned()).map(|(c, v)| if c.eq_ignore_ascii_case("name") { (c, name.clone()) } else { (c, v) }).collect()).collect(),
        };
        match above {
            None if i.is_some() && k.is_some() => names.replace(&at, &rows),
            _ => {
                names.replace(&at, &[]);
                let to = above.filter(|a| !a.is_empty()).and_then(|a| names.named("name", a).first().copied()).unwrap_or(names.rows.len());
                names.insert(to, &rows);
            }
        }
        let said_places = format!("{count} place{}", if count == 1 { "" } else { "s" });
        let said = match own {
            None => format!("made the shared name {name}, {said_places}"),
            Some(w) if w == name => format!("the shared name {name} has {said_places}"),
            Some(w) => format!("the shared name {w} is now {name}, {said_places}{}", followed(n)),
        };
        setup.written(inputs, said)
    }
}

/// `schedule.delete_name` (0134): a shared name taken away, every place of it; refused while a dependency or a set names
/// it, saying which. One undo.
pub struct DeleteName;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteNameParams {
    pub schedule: ObjectId,
    pub name: String,
}

impl Command for DeleteName {
    type Params = DeleteNameParams;
    const NAME: &'static str = "schedule.delete_name";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Delete a shared name; refused while a dependency or a set names it, saying which",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("name", FieldType::Text, "Its name")],
            outputs: vec![Field::object("names", ObjectKind::Table, "The Names table, the name's rows gone")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let at = setup.part("names").named("name", p.name.trim());
        let Some(&r) = at.first() else { return Err(invalid(format!("{} has no shared name {}", setup.o.name, p.name.trim()))) };
        let name = setup.part("names").cell(r, "name").to_string();
        let uses = setup.name_uses(inputs, &name)?;
        if !uses.is_empty() {
            return Err(invalid(format!("{name} is in use, so it isn't deleted: {}", few(&uses))));
        }
        setup.part("names").replace(&at, &[]);
        setup.written(inputs, format!("deleted the shared name {name}, {} place{}", at.len(), if at.len() == 1 { "" } else { "s" }))
    }
}

#[cfg(test)]
mod tests {
    use super::Naming;

    /// A name changed inside a cell leaves every other word, space and way round as typed; one that only holds the name
    /// (`Areas`, `Area 2`) is another name.
    #[test]
    fn a_name_is_changed_inside_a_cell_and_nothing_else_is() {
        assert_eq!(Naming::Filter.renamed("strip: 1-3;  area: North, Area", "Area", "Zone").as_deref(), Some("strip: 1-3;  Zone: North, Area"));
        assert_eq!(Naming::Filter.renamed("Area 2: North", "Area", "Zone"), None);
        assert_eq!(Naming::Order.renamed("strip, Lean first ↓,Lean first down, Lean", "Lean first", "Rich").as_deref(), Some("strip, Rich ↓,Rich down, Lean"));
        assert_eq!(Naming::Order.renamed("Lean first / t", "Lean first", "Rich"), None);
        assert_eq!(Naming::List.renamed("Area, any", "area", "Zone").as_deref(), Some("Zone, any"));
        assert_eq!(Naming::Whole.renamed(" Area", "Area", "Zone").as_deref(), Some(" Zone"));
        assert_eq!(Naming::Whole.renamed("Areas", "Area", "Zone"), None);
    }

    /// A shared name in a level's list, alone, down to it, left out, or an end of a range; never the same word of another
    /// level.
    #[test]
    fn a_shared_name_is_changed_in_its_level_s_list_only() {
        let seam = Naming::Word("Seam");
        assert_eq!(seam.renamed("pit: Upper; seam: upper, Lower", "Upper", "Top").as_deref(), Some("pit: Upper; seam: Top, Lower"));
        assert_eq!(seam.renamed("seam: to Upper", "Upper", "Top").as_deref(), Some("seam: to Top"));
        assert_eq!(seam.renamed("seam: !Upper ,  L", "Upper", "Top").as_deref(), Some("seam: !Top ,  L"));
        assert_eq!(seam.renamed("strip: 1; seam: Upper - Lower", "Upper", "Top").as_deref(), Some("strip: 1; seam: Top - Lower"));
        assert_eq!(seam.renamed("seam: Middle-Upper", "Upper", "Top").as_deref(), Some("seam: Middle-Top"));
        assert_eq!(seam.renamed("seam: Upper 2; strip: Upper", "Upper", "Top"), None);
        assert_eq!(Naming::Word("Pit").renamed("West, East", "West", "Old").as_deref(), Some("Old, East"));
    }
}
