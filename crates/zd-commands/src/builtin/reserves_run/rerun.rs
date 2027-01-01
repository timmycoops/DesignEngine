//! A table run again: its new rows put into the table that's there, what has changed since its run, and the run that made it.

use super::*;

/// A run again into a table (decision 0085): the table the run made for the case taken into the one given, its rows for
/// the blocks run replaced and every other row kept, as that table's next revision.
pub(super) fn into_table(out: &mut Outcome, project: &zd_core::Project, object: &Arc<Object>, prepared: &Prepared, p: &RunReservesParams) -> Result<(), CommandError> {
    let Body::Table(old) = &object.body else { unreachable!("checked as a table") };
    let made = std::mem::take(&mut out.changes);
    let Some(Change::Create { body: Body::Table(new), .. }) = made.into_iter().next() else {
        // Refused, its notes go with it: so why, here.
        let why: Vec<&str> = out.notes.iter().filter(|n| n.code == Some(Code::ReservesBlockStopped)).map(|n| n.text.as_str()).collect();
        let why = if why.is_empty() { String::new() } else { format!(": {}", why.join("; ")) };
        return Err(CommandError::Invalid(format!("no block of {} ran, so nothing was run again{why}", object.name)));
    };
    let case = crate::reserves_view::case_of(&object.attributes);
    // The columns the case's row dataflows write (Reserves case plan, decision 6): kept by each leaf's key, as entered
    // values are, until those dataflows run again; never written over by this run, which doesn't make them.
    let by_key = old.setup().as_ref().map(|s| super::super::row_columns_of(project, s)).unwrap_or_default();
    // The rows its solids input gave, a row a solid, read before the reserves dataflow was a step: the run makes the
    // table's rows from those solids, so they give way (decision 0117, workstream 2c).
    let (old, gave_way) = without_solid_rows(old);
    let (mut merged, lost) = merge_rerun(&old, &new, &prepared.upper, &case, &p.only, &by_key);
    // A table with no reserves dataflow of its own, run into by name, takes the setup this run was given.
    if !merged.has_setup()
        && let Some(setup) = new.setup()
    {
        merged.set_setup(setup);
    }
    // Its levels (decision 0129, workstream 3). A table with none takes the dataflow's, as a table a run makes does.
    // One with its own keeps them: each takes its default word from the dataflow, which places the blocks, a change
    // said; and where the two lists differ the run says so, naming both, and goes on.
    if merged.levels.is_empty() {
        merged.start_levels(prepared.dataflow.table_levels());
    } else {
        let changed = follow_defaults(&mut merged, &prepared.dataflow);
        if !changed.is_empty() {
            out.notes.push(Note::info(format!("{}: {} from {}, which places its blocks: {}", object.name, if changed.len() == 1 { "a level's default word is" } else { "its levels' default words are" }, prepared.name, changed.join("; "))));
        }
        if let Some(differ) = levels_differ(&merged, &prepared.dataflow) {
            out.notes.push(Note::warning(Code::LevelsDiffer, format!("{}: its levels and {}'s differ: {differ}", object.name, prepared.name)));
        }
    }
    // A level taking its first positions (a table taken in with its dataflow, run for the first time) has nothing new
    // to say: only a word added to a list the table already kept is said.
    let listed: Vec<String> = merged.levels.iter().filter(|l| !l.positions.is_empty()).map(|l| l.name.clone()).collect();
    let mut added = zd_core::table_model::settle_written(&mut merged);
    added.retain(|(level, _)| listed.contains(level));
    // The reserves checked against the table's own lists (0119): rows off a Fixed level's list said, kept as they are.
    if let Some(off) = merged.off_lists_said() {
        out.notes.push(Note::warning(Code::PositionsOffList, format!("{}: rows off a fixed level's list, kept as they are; a schedule can't map it until they're on it: {off}", object.name)));
    }
    let kept = merged.rows() - new.rows();
    if gave_way > 0 {
        out.notes.push(Note::info(format!("{}: the {gave_way} rows read from its solids, a row a solid, are now its reserves dataflow's rows", object.name)));
    }
    if !added.is_empty() {
        let words: Vec<String> = added.iter().map(|(level, w)| format!("{level} {w}")).collect();
        out.notes.push(Note::info(format!("{}: new position{} added to {} level{}: {}", object.name, plural(added.len()), if added.len() == 1 { "its" } else { "their" }, plural(added.len()), words.join(", "))));
    }
    out.changes = vec![Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(Arc::new(merged))) }];
    let under = if p.only.is_empty() { "every block".to_string() } else { p.only.join(" › ") };
    out.notes.push(Note::info(format!("{}: {under} run again, {} lea{} written, {kept} kept as they were", object.name, new.rows(), if new.rows() == 1 { "f" } else { "ves" })));
    // Values a person entered on a leaf the run no longer makes: said with each value, never dropped silently (0099).
    if !lost.is_empty() {
        out.notes.push(Note::warning(Code::ReservesEnteredLost, format!("{} entered value{} on leaves this run no longer makes, not kept: {}", lost.len(), plural(lost.len()), lost.join("; "))));
    }
    Ok(())
}

/// Each of the table's levels the dataflow has (by name, case ignored) given the dataflow's default word; what changed,
/// a line a level (`pit: West (was Pit)`).
pub(crate) fn follow_defaults(table: &mut Table, dataflow: &Dataflow) -> Vec<String> {
    let mut changed = Vec::new();
    for level in &mut table.levels {
        let Some(theirs) = dataflow.levels.iter().find(|l| l.attribute.eq_ignore_ascii_case(&level.name)) else { continue };
        let default = theirs.default.as_deref().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string);
        if level.default != default {
            let said = |d: &Option<String>| d.clone().unwrap_or_else(|| "none".to_string());
            changed.push(format!("{}: {} (was {})", level.name, said(&default), said(&level.default)));
            level.default = default;
        }
    }
    changed
}

/// Where a table's levels and its dataflow's differ, by name as written (a run writes each level's words to the
/// column of exactly its name): both lists, then what the run does with each one only one side has. None where they
/// are the same list.
pub(crate) fn levels_differ(table: &Table, dataflow: &Dataflow) -> Option<String> {
    let ours = table.level_names();
    let theirs: Vec<String> = dataflow.levels.iter().map(|l| l.attribute.clone()).collect();
    if ours == theirs {
        return None;
    }
    let only_theirs: Vec<&str> = theirs.iter().filter(|a| !ours.contains(a)).map(String::as_str).collect();
    let only_ours: Vec<&str> = ours.iter().filter(|a| !theirs.contains(a)).map(String::as_str).collect();
    let mut said = vec![format!("the table's are {}, the dataflow's {}", ours.join(" › "), theirs.join(" › "))];
    if !only_theirs.is_empty() {
        said.push(format!("{} {} written as {}, not {}", only_theirs.join(", "), if only_theirs.len() == 1 { "is" } else { "are" }, if only_theirs.len() == 1 { "a words field" } else { "words fields" }, if only_theirs.len() == 1 { "a level" } else { "levels" }));
    }
    if !only_ours.is_empty() {
        said.push(format!("{} {} no words from the run", only_ours.join(", "), if only_ours.len() == 1 { "gets" } else { "get" }));
    }
    if only_theirs.is_empty() && only_ours.is_empty() {
        said.push("the same levels in another order: the table keeps its own".to_string());
    }
    Some(said.join("; "))
}

/// A table without the rows its solids input gave (its `input` column says `solids`), and how many there were; a column
/// from its inputs left with no value goes with them, so the run's own column of that name is taken as the run writes it.
pub(in crate::builtin) fn without_solid_rows(t: &Table) -> (std::borrow::Cow<'_, Table>, usize) {
    let solid = |r: usize| matches!(t.column(zd_core::INPUT_COLUMN).map(|c| &c.values), Some(zd_core::ColumnValues::Text(v)) if v[r].as_deref() == Some("solids"));
    let keep: Vec<usize> = (0..t.rows()).filter(|&r| !solid(r)).collect();
    let gone = t.rows() - keep.len();
    if gone == 0 {
        return (std::borrow::Cow::Borrowed(t), 0);
    }
    let mut out = t.clone();
    out.columns = t
        .columns
        .iter()
        .filter_map(|c| {
            let values = match &c.values {
                zd_core::ColumnValues::Number(v) => zd_core::ColumnValues::Number(keep.iter().map(|&r| v[r]).collect()),
                zd_core::ColumnValues::Text(v) => zd_core::ColumnValues::Text(keep.iter().map(|&r| v[r].clone()).collect()),
            };
            let empty = match &values {
                zd_core::ColumnValues::Number(v) => v.iter().all(Option::is_none),
                zd_core::ColumnValues::Text(v) => v.iter().all(Option::is_none),
            };
            (!(empty && c.kind == zd_core::ColumnKind::Source)).then(|| TableColumn { values, ..c.clone() })
        })
        .collect();
    (std::borrow::Cow::Owned(out), gone)
}

/// `old` with its rows of `case` whose levels above the seam start with `only` taken out and `new`'s rows added after the
/// rest; columns by name, `old`'s first then any only `new` has, a value missing on either side left empty. A column a
/// person entered (decision 2 of 0099) keeps its values on the rows run again, matched by each row's key, its case and
/// its levels' words; a value whose leaf the run no longer makes is given back as `leaf: column = value`. The columns in
/// `by_key` (a case's row dataflows') are kept by each row's key the same way, a leaf gone taking its value with it.
pub(crate) fn merge_rerun(old: &Table, new: &Table, upper: &[String], case: &str, only: &[String], by_key: &[String]) -> (Table, Vec<String>) {
    let word = |t: &Table, name: &str, r: usize| match t.column(name).map(|c| &c.values) {
        Some(zd_core::ColumnValues::Text(v)) => v[r].clone().unwrap_or_default(),
        _ => String::new(),
    };
    let rerun = |r: usize| word(old, "case", r) == case && only.iter().zip(upper).all(|(w, level)| word(old, level, r) == *w);
    let keep: Vec<usize> = (0..old.rows()).filter(|&r| !rerun(r)).collect();
    // Each row's key: its case and its levels' words, the run's levels (an entered column is none of them).
    let levels = crate::reserves_view::levels(new);
    let key = |t: &Table, r: usize| std::iter::once(word(t, "case", r)).chain(levels.iter().map(|l| word(t, l, r))).collect::<Vec<_>>();
    let old_at: BTreeMap<Vec<String>, usize> = (0..old.rows()).filter(|&r| rerun(r)).map(|r| (key(old, r), r)).collect();
    let new_at: Vec<Option<usize>> = (0..new.rows()).map(|r| old_at.get(&key(new, r)).copied()).collect();
    let mut lost = Vec::new();
    let mut names: Vec<&TableColumn> = old.columns.iter().collect();
    names.extend(new.columns.iter().filter(|c| old.column(&c.name).is_none()));
    let columns = names
        .into_iter()
        .map(|like| {
            let from_old = old.column(&like.name);
            let from_new = new.column(&like.name);
            let entered = !like.kind.is_written();
            let keyed = entered || by_key.contains(&like.name);
            // A row run again: the run's value, or for an entered column the value its key had before.
            let source = |r: usize| if keyed { new_at[r].map(|o| (from_old, o)) } else { Some((from_new, r)) };
            if entered {
                let taken: std::collections::BTreeSet<usize> = new_at.iter().flatten().copied().collect();
                for (k, &r) in &old_at {
                    let value = match from_old.map(|c| &c.values) {
                        Some(zd_core::ColumnValues::Number(v)) => v[r].map(|x| x.to_string()),
                        Some(zd_core::ColumnValues::Text(v)) => v[r].clone(),
                        None => None,
                    };
                    if let Some(value) = value.filter(|_| !taken.contains(&r)) {
                        lost.push(format!("{}: {} = {value}", k.iter().filter(|w| !w.is_empty()).cloned().collect::<Vec<_>>().join(" "), like.name));
                    }
                }
            }
            let values = match &like.values {
                zd_core::ColumnValues::Number(_) => {
                    let get = |c: Option<&TableColumn>, r: usize| match c.map(|c| &c.values) {
                        Some(zd_core::ColumnValues::Number(v)) => v[r],
                        _ => None,
                    };
                    zd_core::ColumnValues::Number(keep.iter().map(|&r| get(from_old, r)).chain((0..new.rows()).map(|r| source(r).and_then(|(c, at)| get(c, at)))).collect())
                }
                zd_core::ColumnValues::Text(_) => {
                    let get = |c: Option<&TableColumn>, r: usize| match c.map(|c| &c.values) {
                        Some(zd_core::ColumnValues::Text(v)) => v[r].clone(),
                        _ => None,
                    };
                    zd_core::ColumnValues::Text(keep.iter().map(|&r| get(from_old, r)).chain((0..new.rows()).map(|r| source(r).and_then(|(c, at)| get(c, at)))).collect())
                }
            };
            let newest = from_new.unwrap_or(like);
            TableColumn { name: like.name.clone(), unit: newest.unit.clone(), rule: newest.rule.clone(), basis: newest.basis, kind: like.kind, values }
        })
        .collect();
    // The moves and ends of the columns run again replaced, every other column's kept (decision 0115).
    let rerun = |column: &str| {
        let mut words = column.split(" › ");
        words.next() == Some(case) && {
            let path: Vec<&str> = words.collect();
            path.len() >= only.len() && path.iter().zip(only).all(|(a, b)| *a == b.as_str())
        }
    };
    let moves = old.moves.iter().filter(|m| !rerun(&m.column)).chain(&new.moves).cloned().collect();
    let mut ends: BTreeMap<String, BTreeMap<String, f64>> = old.ends.iter().filter(|(k, _)| !rerun(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    ends.extend(new.ends.iter().map(|(k, v)| (k.clone(), v.clone())));
    let mut table = Table { columns, calculated: old.calculated.clone(), inputs: old.inputs.clone(), steps: old.steps.clone(), objects: old.objects, levels: old.levels.clone(), fraction_sets: old.fraction_sets.clone(), ranges: old.ranges.clone(), views: old.views.clone(), charts: old.charts.clone(), checks: old.checks.clone(), moves, ends, only_added_to: None };
    // A level the dataflow writes none of keeps its words column, empty (decision 0118).
    table.own_level_columns();
    (table, lost)
}

pub fn changed_since(project: &zd_core::Project, log: &[crate::LogEntry], table: ObjectId) -> Result<ChangedSince, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let record = table_run(log, object).ok_or_else(|| CommandError::Invalid(format!("{} wasn't made by a reserves run in this project's log", object.name)))?;
    let mut changed = ChangedSince::default();
    for read in read_since(project, log, record, object, true) {
        match read {
            ReadSince::Block(_) => changed.blocks += 1,
            ReadSince::Other(name) => changed.others.push(name),
            ReadSince::Gone => changed.gone += 1,
        }
    }
    // A row dataflow put on its steps since hasn't run: what it writes isn't there yet (a plant, 0135). One whose original
    // the run read, before the table owned its recipe, has.
    let copies = zd_core::recipe::copied_from(project, table);
    let ran = |id: ObjectId| record.inputs.iter().any(|i| i.id == id || copies.get(&id) == Some(&i.id));
    if let Body::Table(t) = &object.body {
        let rows = t.steps.iter().filter_map(|s| if let zd_core::RunStep::Rows(r) = s { Some(r.dataflow) } else { None });
        changed.not_run = rows.filter(|&id| !ran(id)).filter_map(|id| project.object(id)).map(|o| o.name.clone()).collect();
    }
    Ok(changed)
}

/// A run's settings read against the table's own copies (0112): a run before the table owned its recipe named the
/// originals; its own copies, the same until edited, are what the table reads now, and what its edits are drafted on.
pub(crate) fn onto_own_copies(project: &zd_core::Project, table: ObjectId, p: &mut RunReservesParams) {
    let forward: BTreeMap<ObjectId, ObjectId> = zd_core::recipe::copied_from(project, table).into_iter().map(|(copy, from)| (from, copy)).collect();
    let at = |id: &mut ObjectId| {
        if let Some(n) = forward.get(id) {
            *id = *n;
        }
    };
    at(&mut p.dataflow);
    p.add_ons.iter_mut().flatten().for_each(at);
    p.tables.iter_mut().flatten().for_each(at);
}

/// Whether a dataflow or parameter table gives what it gave at an earlier revision: the same but for its name and folder,
/// or a parameter table split since into parts, all still read, that give every column as it did (0157), and a dataflow
/// the same but for reading those parts, or ones put on that give nothing new.
/// `copies` are the table's own copies, each to the original a run before them read.
fn reads_the_same(project: &zd_core::Project, then: &Object, o: &Object, now: &std::collections::BTreeSet<ObjectId>, copies: &BTreeMap<ObjectId, ObjectId>) -> bool {
    use super::super::parameters_split::{read_differently, split_root};
    match (&then.body, &o.body) {
        (Body::ParameterTable(then), Body::ParameterTable(_)) => {
            let root = split_root(project, o.id);
            let parts: Vec<&ParameterTable> = now
                .iter()
                .filter(|&&id| split_root(project, id) == root)
                .filter_map(|&id| project.object(id))
                .filter_map(|o| if let Body::ParameterTable(t) = &o.body { Some(t.as_ref()) } else { None })
                .collect();
            read_differently(then, &parts).is_empty()
        }
        (Body::Dataflow(before), Body::Dataflow(after)) => before == after || added_to(project, then, o, copies).is_some_and(|a| a.is_empty()),
        _ => false,
    }
}

/// The parameters a dataflow reads now that it didn't, where that's all that's changed in it but its parts of a split:
/// those that give something the ones before them don't (0157). None where something else changed too.
fn added_to(project: &zd_core::Project, then: &Object, o: &Object, copies: &BTreeMap<ObjectId, ObjectId>) -> Option<Vec<ObjectId>> {
    use super::super::{parameters_new::added_since, parameters_split::unsplit};
    let (Body::Dataflow(then), Body::Dataflow(now)) = (&then.body, &o.body) else { return None };
    let mut was = (**now).clone();
    was.parameters = unsplit(project, &now.parameters);
    let only_added = |was: &Dataflow| {
        let mut kept = was.clone();
        kept.parameters.retain(|id| then.parameters.contains(id));
        (kept == **then).then(|| added_since(project, &then.parameters, &was.parameters))
    };
    only_added(&was).or_else(|| {
        zd_core::recipe::repoint_dataflow(&mut was, copies);
        only_added(&was)
    })
}

/// What's said of a dataflow or anything else a run read at `then` and is changed since: its name, or where all a dataflow
/// does is read parameters put on since, theirs (0157).
fn what_changed(project: &zd_core::Project, then: Option<&Arc<Object>>, o: &Object, copies: &BTreeMap<ObjectId, ObjectId>) -> Vec<ReadSince> {
    let added = then.and_then(|then| added_to(project, then, o, copies)).unwrap_or_default();
    let names: Vec<String> = added.iter().filter_map(|&id| project.object(id)).map(|o| o.name.clone()).collect();
    if names.is_empty() { vec![ReadSince::Other(o.name.clone())] } else { names.into_iter().map(ReadSince::Other).collect() }
}

/// What a table's run read that has changed or gone since, judged against what the table reads now (0111 and 0112): a
/// dataflow or parameter table it no longer names (its own copy took its place) is passed over, and a revision made only
/// by `table.own_recipe` (an object kept as the table's own, its owner set and its dataflow pointed at the copies)
/// changes no number. So a shared original marked as the library's as a project opened isn't said. With `copies`, for
/// the reserves run, each recipe object the table names that the run didn't read (its own copy) is said once anything
/// but the copying has revised it since the run.
pub(crate) fn read_since(project: &zd_core::Project, log: &[crate::LogEntry], record: &crate::RunRecord, table: &Object, copies: bool) -> Vec<ReadSince> {
    let now: std::collections::BTreeSet<ObjectId> = match &table.body {
        Body::Table(t) => zd_core::recipe::recipe_of(project, t).all().collect(),
        _ => Default::default(),
    };
    let made_by = |o: &Object| {
        log.iter().rev().find_map(|e| match e {
            crate::LogEntry::Run(r) if r.run == o.provenance => Some(r.command.as_str()),
            _ => None,
        })
    };
    let owning = |o: &Object| made_by(o) == Some(super::super::OwnRecipe::NAME);
    let recipe = |o: &Object| matches!(o.body, Body::Dataflow(_) | Body::ParameterTable(_));
    let originals = zd_core::recipe::copied_from(project, table.id);
    let mut out = Vec::new();
    for input in record.inputs.iter().filter(|i| i.id != table.id) {
        match project.object(input.id) {
            Some(o) if recipe(o) && !now.contains(&o.id) => {}
            Some(o) if o.revision == input.revision => {}
            // Renamed, put in a folder, or split into parts that give what it gave (0157): no number changed.
            Some(o) if recipe(o) && project.revision(input.id, input.revision).is_some_and(|then| reads_the_same(project, then, o, &now, &originals)) => {}
            Some(o) if matches!(o.body, Body::Solid(_)) => out.push(ReadSince::Block(o.name.clone())),
            Some(o) if o.revision == input.revision + 1 && owning(o) => {}
            Some(o) => out.extend(what_changed(project, project.revision(input.id, input.revision), o, &originals)),
            None => out.push(ReadSince::Gone),
        }
    }
    // A range its steps or its row range name, changed since (0113, decision 9).
    let dataflow = record.params.get("dataflow").and_then(|v| serde_json::from_value::<ObjectId>(v.clone()).ok());
    let mut dataflow = dataflow;
    if let (Some(d), Body::Table(_)) = (dataflow, &table.body) {
        // A run before the table owned its recipe named the original: its own copy is what it reads now.
        let forward: BTreeMap<ObjectId, ObjectId> = zd_core::recipe::copied_from(project, table.id).into_iter().map(|(copy, from)| (from, copy)).collect();
        dataflow = Some(forward.get(&d).copied().unwrap_or(d));
    }
    let row_range = match (&table.body, dataflow) {
        (Body::Table(t), Some(d)) if !copies => t.setup().as_ref().and_then(|s| s.row_dataflows.iter().find(|r| r.dataflow == d)).map(|r| r.range.clone()),
        _ => None,
    };
    for name in super::super::ranges_changed_since(project, log, record, table, dataflow, row_range.as_ref()) {
        out.push(ReadSince::Other(name));
    }
    // The ranges its row steps name, their own and their formulas' (decision 0115, 5c-2): they ran in this run.
    let rows: Vec<zd_core::RowDataflow> = record.params.get("row_dataflows").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    for listed in &rows {
        for name in super::super::ranges_changed_since(project, log, record, table, Some(listed.dataflow), Some(&listed.range)) {
            if !out.iter().any(|r| matches!(r, ReadSince::Other(n) if *n == name)) {
                out.push(ReadSince::Other(name));
            }
        }
    }
    if copies {
        let read: std::collections::BTreeSet<ObjectId> = record.inputs.iter().map(|i| i.id).collect();
        let after = log.iter().position(|e| matches!(e, crate::LogEntry::Run(r) if r.run == record.run)).unwrap_or(log.len());
        let since = |o: &Object| log[after..].iter().any(|e| matches!(e, crate::LogEntry::Run(r) if r.run == o.provenance));
        let copy_of_read = |o: &Object| match o.attributes.get(zd_core::recipe::COPIED_FROM) {
            Some(zd_core::AttrValue::Text(t)) => ObjectId::parse(t).is_some_and(|from| read.contains(&from)),
            _ => false,
        };
        for o in now.iter().filter(|id| !read.contains(id)).filter_map(|id| project.object(*id)) {
            // Its own copy renamed, put in a folder or split since (0157) gives what the original it was run on gave.
            let then = || {
                let input = originals.get(&o.id).and_then(|from| record.inputs.iter().find(|i| i.id == *from));
                input.and_then(|i| project.revision(i.id, i.revision))
            };
            if copy_of_read(o) && !owning(o) && since(o) && !then().is_some_and(|then| reads_the_same(project, then, o, &now, &originals)) {
                out.extend(what_changed(project, then(), o, &originals));
            }
        }
    }
    out
}

/// The settings to run a reserves table's blocks under `only` again into it (decision 0085): its setup as it is now
/// (decision 0129, workstream 4), the blocks it picks that are still there, the table and the run that last wrote it
/// named. What Run, Run again and every preview of the table read.
pub fn rerun_params(project: &zd_core::Project, log: &[crate::LogEntry], table: ObjectId, only: &[String]) -> Result<RunReservesParams, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let record = table_run(log, object);
    let setup = setup_of(project, table)?;
    // Its Input by a range of its own (0113).
    let ranges = match &object.body {
        Body::Table(t) => zd_core::Ranges::of(t),
        _ => zd_core::Ranges::none(),
    };
    let blocks = if setup.input.is_some() { Vec::new() } else { setup.blocks.resolve_in(project.objects(), &ranges) };
    if blocks.is_empty() && setup.input.is_none() {
        return Err(CommandError::Invalid(format!("{}'s setup picks no blocks: nothing to run again", object.name)));
    }
    // The run's own settings the setup doesn't hold (the layer and the name), from the table itself.
    let name = record.and_then(|r| serde_json::from_value::<RunReservesParams>(r.params.clone()).ok()).map_or_else(|| object.name.clone(), |p| p.name);
    Ok(RunReservesParams {
        dataflow: setup.dataflow,
        blocks,
        model: setup.model,
        stack: setup.stack,
        layer: project.layer(object.layer).map_or_else(|| object.layer.to_string(), |l| l.name.clone()),
        parameters: setup.parameters,
        name,
        table: Some(table),
        only: only.to_vec(),
        previous: record.map(|r| r.run),
        add_ons: setup.add_ons,
        sources: setup.sources,
        tables: setup.tables,
        input: setup.input,
        row_dataflows: setup.row_dataflows,
    })
}

/// What fills a reserves table (Table setup plan, decision 1): the setup it holds. A table made before setups was
/// given one from the run that made it as its file opened (decision 0129, workstream 4), so nothing here reads a
/// table's settings from the run log; one with no reserves dataflow is refused.
pub fn setup_of(project: &zd_core::Project, table: ObjectId) -> Result<zd_core::TableSetup, CommandError> {
    let object = project.object(table).ok_or(CommandError::MissingObject(table))?;
    let Body::Table(t) = &object.body else { return Err(CommandError::WrongKind { id: table, expected: ObjectKind::Table, found: object.kind() }) };
    t.setup().ok_or_else(|| CommandError::Invalid(format!("{} has no reserves dataflow in its setup, so there is nothing to run again: give it one in Setup", object.name)))
}

/// The reserves run that last wrote a table: the run its revision came from, or where a person has since entered values
/// in it (decision 2 of 0099), the last reserves run before that which made or revised it and wasn't undone, as the
/// file's step from version 5 finds it (decision 0129, workstream 4).
pub(crate) fn table_run<'a>(log: &'a [crate::LogEntry], object: &Object) -> Option<&'a crate::RunRecord> {
    if let Some(record) = run_of(log, object.provenance) {
        return Some(record);
    }
    let at = log.iter().position(|e| matches!(e, crate::LogEntry::Run(r) if r.run == object.provenance)).unwrap_or(log.len());
    // A run undone before then, and not put back, wrote nothing the table still holds.
    let mut undone: Vec<zd_core::RunId> = Vec::new();
    for e in &log[..at] {
        match e {
            crate::LogEntry::Undo { run, .. } => undone.push(*run),
            crate::LogEntry::Redo { run, .. } => undone.retain(|u| u != run),
            _ => {}
        }
    }
    log[..at].iter().rev().find_map(|e| match e {
        crate::LogEntry::Run(r) if r.command == RunReserves::NAME && r.outputs.iter().any(|o| o.id == object.id) && !undone.contains(&r.run) => Some(r),
        _ => None,
    })
}

/// The reserves run with this id in the log.
pub(super) fn run_of(log: &[crate::LogEntry], run: zd_core::RunId) -> Option<&crate::RunRecord> {
    log.iter().rev().find_map(|e| match e {
        crate::LogEntry::Run(r) if r.run == run && r.command == RunReserves::NAME => Some(r),
        _ => None,
    })
}

/// The run that last wrote a column of a table (decision 0085): the table's own run, else, where that ran a part of it
/// again that the column isn't in, the run before it, and so on back to one that wrote it.
pub(super) fn run_for_column<'a>(log: &'a [crate::LogEntry], latest: zd_core::RunId, column: &[String]) -> Option<&'a crate::RunRecord> {
    let mut at = run_of(log, latest)?;
    for _ in 0..log.len() {
        let Ok(p) = serde_json::from_value::<RunReservesParams>(at.params.clone()) else { return Some(at) };
        match (p.table, p.previous) {
            (Some(_), Some(previous)) if !column.starts_with(&p.only) => match run_of(log, previous) {
                Some(before) => at = before,
                None => return Some(at),
            },
            _ => return Some(at),
        }
    }
    Some(at)
}
