//! What the Names page works by (decision 0134, DP4): every shared name written at once, what each pit stacks and what
//! it's called, names suggested for the places without one, and those places on the pit.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Body, ObjectId, ObjectKind, Project};
use zd_sched::names::{name_rows_each, shared_name_refused};
use zd_sched::stacks;

use super::schedule_held::{KeptStacks, SetupCache};
use super::schedule_names::{Setup, few, name_named_in, invalid};
use super::schedule_setup::checked_as_is;
use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

/// `schedule.set_names` (0134, decision 10): every shared name of a scenario written in place of those it had, a row a
/// place, top down in the deposit's order. A name gone whose places are all a new name's is that name renamed, followed in
/// the dependencies and sets that name it; one gone that's still in use is refused, saying where. One undo.
pub struct SetNames;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetNamesParams {
    pub schedule: ObjectId,
    /// The rows top to bottom; none leaves it with no shared names.
    pub names: Vec<NamePlace>,
}

/// A shared name and one of the places it stands for.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamePlace {
    pub name: String,
    /// Filter words: `pit: South; seam: VU1-VU2`.
    pub place: String,
    /// A planner's note on it; left out, as it was. A row may be a note alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Command for SetNames {
    type Params = SetNamesParams;
    const NAME: &'static str = "schedule.set_names";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Write every shared name at once, a row a place, top down in the deposit's order. A name given another word for the same places is followed in the dependencies and sets that name it; one taken away while it's in use is refused, saying where",
            inputs: vec![Field::object("schedule", ObjectKind::Schedule, "The schedule")],
            params: vec![Field::new("names", FieldType::Text, "The rows top to bottom, each its name and its place, filter words: pit: South; seam: VU1-VU2; or a column of the table: seam: *; Common seam: Upper; and a note, which may be alone")],
            outputs: vec![Field::object("names", ObjectKind::Table, "The Names table, written")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let mut setup = Setup::read(inputs, p.schedule)?;
        let mut rows: Vec<(String, String)> = Vec::with_capacity(p.names.len());
        for (i, given) in p.names.iter().enumerate() {
            let bad = |e: String| invalid(format!("names row {}: {e}", i + 1));
            let (name, place) = (given.name.trim(), given.place.trim());
            if name.is_empty() && place.is_empty() && given.note.as_deref().is_some_and(|n| !n.trim().is_empty()) {
                rows.push((String::new(), String::new()));
                continue;
            }
            if let Some(why) = shared_name_refused(name) {
                return Err(bad(why));
            }
            if zd_core::filter_from_words(place).map_err(|e| bad(format!("where: {e}")))?.is_empty() {
                return Err(bad(format!("say where {name} is, like pit: South; seam: VU1-VU2")));
            }
            // One name one way: the first row's.
            let name = rows.iter().map(|r| &r.0).find(|n| n.eq_ignore_ascii_case(name)).cloned().unwrap_or(name.to_string());
            rows.push((name, place.to_string()));
        }
        let names = setup.part("names");
        let had: Vec<(String, String)> = (0..names.rows.len()).map(|r| (names.cell(r, "name").to_string(), names.cell(r, "where").to_string())).collect();
        if rows.is_empty() && had.is_empty() {
            return Err(invalid(format!("{} has no shared names to take away", setup.o.name)));
        }
        // Each name once with its places, in words any order and spacing reads the same.
        let each = |rows: &[(String, String)]| -> Vec<(String, Vec<String>)> {
            let mut out: Vec<(String, Vec<String>)> = Vec::new();
            for (name, place) in rows.iter().filter(|r| !r.0.is_empty()) {
                let place = plain(place);
                match out.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
                    Some((_, p)) => p.push(place),
                    None => out.push((name.clone(), vec![place])),
                }
            }
            out.iter_mut().for_each(|(_, p)| p.sort());
            out
        };
        let (was, now) = (each(&had), each(&rows));
        let (mut renamed, mut n) = (Vec::new(), 0);
        for (name, places) in &was {
            let to = match now.iter().find(|(m, _)| m.eq_ignore_ascii_case(name)) {
                Some((m, _)) if m == name => continue,
                Some((m, _)) => m,
                None => match now.iter().find(|(m, p)| p == places && !was.iter().any(|(w, _)| w.eq_ignore_ascii_case(m))) {
                    Some((m, _)) => m,
                    None => {
                        let uses = setup.name_uses(inputs, name)?;
                        if !uses.is_empty() {
                            return Err(invalid(format!("{name} is in use, so it isn't taken away: {}", few(&uses))));
                        }
                        continue;
                    }
                },
            };
            if let Some((level, pits)) = setup.level_of_name(inputs, name)? {
                n += setup.rename(&name_named_in(&level, pits), name, to);
            }
            renamed.push(format!("{name} is now {to}"));
        }
        let names = setup.part("names");
        // A row whose place was there keeps any column of the planner's own.
        let mut left: Vec<Option<BTreeMap<String, String>>> = names.rows.iter().map(|r| Some(names.columns.iter().cloned().zip(r.iter().cloned()).collect())).collect();
        let column = |c: &str| names.at(c).map(|i| names.columns[i].clone());
        let (name_at, where_at, note_at) = (column("name"), column("where"), column("note"));
        let cells: Vec<BTreeMap<String, String>> = rows
            .iter()
            .zip(&p.names)
            .map(|((name, place), given)| {
                let old = had.iter().position(|(m, p)| plain(p) == plain(place) && (m.eq_ignore_ascii_case(name) || renamed.contains(&format!("{m} is now {name}"))));
                let mut cells = old.and_then(|i| left[i].take()).unwrap_or_default();
                cells.insert(name_at.clone().unwrap_or("name".into()), name.clone());
                cells.insert(where_at.clone().unwrap_or("where".into()), place.clone());
                if let Some(note) = &given.note {
                    cells.retain(|c, _| !c.eq_ignore_ascii_case("note"));
                    cells.insert(note_at.clone().unwrap_or("note".into()), note.trim().to_string());
                }
                cells
            })
            .collect();
        let all: Vec<usize> = (0..names.rows.len()).collect();
        names.replace(&all, &cells);
        let so_many = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let mut said = match now.len() {
            0 => format!("the shared names taken away, {}", so_many(was.len(), "name")),
            k => format!("{} written, {}", so_many(k, "shared name"), so_many(rows.iter().filter(|r| !r.0.is_empty()).count(), "place")),
        };
        if !renamed.is_empty() {
            said.push_str(&format!("; {}{}", renamed.join(", "), super::schedule_names::followed(n)));
        }
        setup.written(inputs, said)
    }
}

/// A place's words said one way: its parts in order, case and spaces aside.
fn plain(place: &str) -> String {
    let mut parts: Vec<String> = place
        .split(';')
        .filter_map(|p| p.split_once(':'))
        .map(|(k, list)| format!("{}:{}", k.trim(), list.split(',').map(str::trim).filter(|i| !i.is_empty()).collect::<Vec<_>>().join(",")).to_lowercase())
        .collect();
    parts.sort();
    parts.join(";")
}

/// The Names page's picture: the names, and each stacked level's stretches with what their places are called.
#[derive(Debug, Clone, Default, Serialize)]
pub struct NameStacksView {
    pub names: Vec<SharedNameView>,
    /// Rows of the Names table that can't be read, from 1, each with why; the rest are drawn without them.
    pub refused: Vec<(usize, String)>,
    pub levels: Vec<StackLevelView>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SharedNameView {
    pub name: String,
    pub level: String,
    pub leaves: usize,
    /// Where it's used, in words.
    pub uses: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct StackLevelView {
    pub level: String,
    /// Whether only its seams want a name.
    pub seams: bool,
    /// Whether every pit goes by the same words, so it needs no names.
    pub agree: bool,
    pub stretches: Vec<StretchView>,
    pub suggested: Vec<SuggestedView>,
    /// Its names top down with the suggested ones where they'd go.
    pub order: Vec<String>,
    pub unmatched: Vec<String>,
    pub columns: Vec<NameColumnView>,
    /// Leaves that want a name and have none.
    pub unnamed: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct StretchView {
    pub at: String,
    pub blocks: usize,
    pub words: Vec<StackWordView>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct StackWordView {
    pub word: String,
    pub coal: bool,
    pub name: Option<String>,
    pub leaves: usize,
    pub unnamed: usize,
    /// The place to name it by, where it has none.
    pub place: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SuggestedView {
    pub name: String,
    pub new: bool,
    pub place: String,
    pub at: String,
    pub by_word: bool,
    pub leaves: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct NameColumnView {
    pub column: String,
    pub names: Vec<NamePlace>,
    pub leaves: usize,
    pub without: usize,
    pub used: bool,
}

/// The names worked out on a schedule's table, its calculated columns and groupings on it, whether or not its check passes.
fn stacks_of(held: &SetupCache, project: &Project, id: ObjectId) -> Result<KeptStacks, String> {
    held.stacked(project, id, || stacks_made(held, project, id))
}

fn stacks_made(held: &SetupCache, project: &Project, id: ObjectId) -> Result<KeptStacks, String> {
    let (o, table_object, t, checked) = checked_as_is(held, project, id, None)?;
    let Body::Schedule(s) = &o.body else { unreachable!("checked as a schedule") };
    let names = s.names.and_then(|n| project.object(n)).and_then(|n| if let Body::Table(t) = &n.body { Some(t.clone()) } else { None });
    // A row that can't be read leaves the rest.
    let (mut rows, mut refused) = (Vec::new(), Vec::new());
    for row in names.as_deref().map(name_rows_each).unwrap_or_default() {
        match row {
            Ok(r) => rows.push(r),
            Err(e) => refused.push(e),
        }
    }
    let worked = held.worked_out(&t, project);
    let groups = &checked.check.groups;
    let mut out = if groups.list.is_empty() { stacks(&worked, &rows) } else { stacks(&groups.on(&worked), &rows) }?;
    out.refused.extend(refused);
    out.refused.sort();
    Ok((table_object.clone(), t, Arc::new(out)))
}

/// What a schedule's pits stack and what it's called, with names suggested for what has none.
pub fn schedule_name_stacks(held: &SetupCache, project: &Project, id: ObjectId) -> Result<NameStacksView, String> {
    let (_, t, s) = stacks_of(held, project, id)?;
    let levels = t.level_names();
    let inputs = Inputs::new(project, Default::default());
    let mut setup = Setup::read(&inputs, id).map_err(|e| e.to_string())?;
    let mut names = Vec::with_capacity(s.names.list.len());
    for n in &s.names.list {
        let uses = setup.name_uses(&inputs, &n.name).map_err(|e| e.to_string())?;
        names.push(SharedNameView { name: n.name.clone(), level: levels[n.level].clone(), leaves: n.leaves, uses });
    }
    let level = |l: zd_sched::StackLevel| StackLevelView {
        level: levels[l.level].clone(),
        seams: l.seams,
        agree: l.agree,
        unnamed: l.unnamed.len(),
        stretches: l
            .stretches
            .iter()
            .map(|x| StretchView {
                at: x.at.clone(),
                blocks: x.blocks,
                words: x.words.iter().map(|w| StackWordView { word: w.word.clone(), coal: w.coal, name: w.name.map(|n| s.names.list[n as usize].name.clone()), leaves: w.leaves, unnamed: w.unnamed, place: x.place_of(&levels[l.level], w, &l.stretches) }).collect(),
            })
            .collect(),
        suggested: l.suggested.into_iter().map(|x| SuggestedView { name: x.name, new: x.new, place: x.place, at: x.at, by_word: x.by_word, leaves: x.leaves }).collect(),
        order: l.order,
        unmatched: l.unmatched,
        columns: l.columns.into_iter().map(|c| NameColumnView { column: c.column, names: c.names.into_iter().map(|(name, place)| NamePlace { name, place, note: None }).collect(), leaves: c.leaves, without: c.without, used: c.used }).collect(),
    };
    Ok(NameStacksView { names, refused: s.refused.clone(), levels: s.levels.clone().into_iter().map(level).collect() })
}

/// A level's shared names on the pit: each solid with one, or wanting one.
#[derive(Debug, Clone, Default, Serialize)]
pub struct NamesOnPitView {
    pub ids: Vec<String>,
    /// Each solid's name, by its place in `names`; -1 for one that wants a name and has none.
    pub of: Vec<i32>,
    /// The level's names top down.
    pub names: Vec<String>,
    /// Leaves named, and leaves wanting a name.
    pub leaves: [usize; 2],
}

/// Which solid has which shared name at a level, and which want one.
pub fn schedule_names_on_pit(held: &SetupCache, project: &Project, id: ObjectId, level: &str) -> Result<NamesOnPitView, String> {
    let (table_object, t, s) = stacks_of(held, project, id)?;
    let levels = t.level_names();
    let k = levels.iter().position(|l| l.eq_ignore_ascii_case(level.trim())).ok_or_else(|| format!("{} has no level {level}", table_object.name))?;
    let mine: Vec<u32> = (0..s.names.list.len() as u32).filter(|&n| s.names.list[n as usize].level == k).collect();
    let mut of: Vec<Option<i32>> = (0..t.rows()).map(|r| s.names.name_of(k, r).and_then(|n| mine.iter().position(|&m| m == n)).map(|n| n as i32)).collect();
    let named = of.iter().flatten().count();
    let wanting = s.levels.iter().find(|l| l.level == k).map(|l| l.unnamed.as_slice()).unwrap_or_default();
    wanting.iter().for_each(|&r| of[r] = Some(-1));
    let words = || {
        let by = t.level_words();
        Cow::Owned((0..t.rows()).map(|r| by.iter().map(|l| l[r].clone()).collect()).collect())
    };
    let mut out = NamesOnPitView { names: mine.iter().map(|&n| s.names.list[n as usize].name.clone()).collect(), leaves: [named, wanting.len()], ..NamesOnPitView::default() };
    for solid in held.solid_leaves_by(project, &table_object, &t, &levels, words).iter() {
        if let Some(n) = of[solid.leaf] {
            out.ids.push(solid.id.clone());
            out.of.push(n);
        }
    }
    Ok(out)
}
