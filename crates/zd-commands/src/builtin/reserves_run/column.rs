//! One column run through the dataflow's steps: the built-in steps by name, formulas and allocations, with what each wrote.

use super::*;

pub(super) fn is_coal(u: &Unit) -> bool {
    u.in_situ.material.eq_ignore_ascii_case("coal")
}

/// Where a column's material is now, by destination in words (its kind, not the section it went into), in BCM: the
/// underburden from outside the model said apart. What's left where it lay is `ground`.
pub(super) fn ends_by_destination(column: &Column) -> BTreeMap<String, f64> {
    let v = column.fields().volume();
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for u in column.units() {
        let words = zd_reserves::Destination { into: None, ..zd_reserves::Destination::of(u) }.words();
        let key = if column.origins()[u.origin as usize].object == OUT_OF_MODEL { format!("underburden: {words}") } else { words };
        *out.entry(key).or_default() += u.value(v);
    }
    out
}

/// The fields of the units a built-in step reads (decision 0084), declared beside the steps for the Dataflow view to
/// light; the fields a step changes are seen on the units. `join_benches` adds every field up, its shares by volume and
/// thickness; `rom_ash_cutoff` adds up the ash it tests by its own rule. A field the dataflow lacks is left out.
pub(super) fn builtin_fields_read(step: &DataflowStep, fields: &Fields) -> Vec<String> {
    let list = fields.list();
    let (volume, thickness) = (list[fields.volume()].name.clone(), list[fields.thickness()].name.clone());
    let of_kind = |kind: FieldKind| list.iter().filter(move |f| f.kind == kind).map(|f| f.name.clone());
    let named = |setting: &str| fields.at(step.setting(setting)).ok().map(|i| list[i].name.clone());
    match step.step.as_str() {
        "initialise" => std::iter::once(thickness).chain(of_kind(FieldKind::Area)).collect(),
        "in_situ" => named("rd_is").into_iter().collect(),
        "join_benches" => vec![volume, thickness],
        "working_sections" => named("discarded").into_iter().chain([thickness, volume]).collect(),
        "final" => std::iter::once(volume).chain(of_kind(FieldKind::Quality)).collect(),
        _ => Vec::new(),
    }
}

/// Pieces as the folders they went to, in the order first written: their units, once each, and their volume added up.
pub(super) fn writes_of(pieces: &[Piece], volume: usize) -> Vec<StepWrite> {
    let mut writes: Vec<StepWrite> = Vec::new();
    for piece in pieces {
        let at = match writes.iter().position(|w| w.folder == piece.folder) {
            Some(at) => at,
            None => {
                writes.push(StepWrite { folder: piece.folder.clone(), units: Vec::new(), volume: 0.0 });
                writes.len() - 1
            }
        };
        let w = &mut writes[at];
        if !w.units.contains(&piece.unit) {
            w.units.push(piece.unit);
        }
        w.volume += piece.values[volume];
    }
    writes
}

pub(super) fn view(run: &ColumnRun<'_>, step: &str, said: Vec<String>) -> StepView {
    let became = |b: &Became| {
        let kind = format!("{:?}", b.kind).to_lowercase();
        if b.detail.is_empty() { kind } else { format!("{kind} ({})", b.detail) }
    };
    let fields = run.column.fields();
    let units = run
        .column
        .units()
        .iter()
        .map(|u: &Unit| UnitView {
            id: u.id,
            horizon: run.horizons[u.stack as usize].clone(),
            material: u.in_situ.material.clone(),
            seam: u.in_situ.seam.clone(),
            bench: u.bench.as_ref().map(|b| b.label.clone()),
            joined: u.joined.map(|j| run.column.joins()[j as usize].benches.iter().map(|b| (b.bench.label.clone(), b.share)).collect()).unwrap_or_default(),
            became: u.became.as_ref().map(became),
            section: u.section.as_ref().map(|s| format!("{} {} {}", s.id.map_or(String::new(), |i| i.to_string()), s.material, s.seam).trim().to_string()),
            rom: u.rom.as_ref().map(|s| format!("{} {} {}", s.id.map_or(String::new(), |i| i.to_string()), s.material, s.seam).trim().to_string()),
            values: fields.list().iter().zip(u.values()).map(|(f, v)| (f.name.clone(), *v)).collect(),
            words: u.words.clone(),
        })
        .collect();
    StepView { step: step.to_string(), dataflow: None, units, said, kind: StepKind::Input, rule: String::new(), when: BTreeMap::new(), source: None, fits: Vec::new(), reads: Vec::new(), workings: Vec::new(), writes: Vec::new(), fields_read: Vec::new(), moves: Vec::new(), ends: ends_by_destination(&run.column) }
}

/// One column: its blocks made units, then each step in turn. With `preview`, the column after each step, with what
/// each step is, the units it took and the parameters it read: the notebook's cells (decision 0081).
pub(super) fn run_column(prepared: &Prepared, key: &ColumnKey, blocks: &[Arc<Object>], mut preview: Option<&mut Vec<StepView>>) -> Result<Ran, Stopped> {
    let stop = |why: String| Stopped { why };
    let (mut run, input_volume) = begin_column(prepared, key, blocks)?;
    let volume = prepared.fields.volume();
    if let Some(p) = preview.as_deref_mut() {
        // What reading the blocks said (a volume measured before a cut) goes with the column as input, as does Imported.
        let mut input = view(&run, "as input", run.said.since(&Said::default()));
        input.writes = writes_of(&run.rows, volume);
        p.push(input);
        run.reads = Some(std::cell::RefCell::new(Vec::new()));
        run.workings = Some(std::cell::RefCell::new(Vec::new()));
    }
    for (i, (name, step, settings)) in prepared.steps.iter().enumerate() {
        let before = preview.is_some().then(|| run.said.clone());
        let written = run.rows.len();
        let moved = run.step_moves.len();
        let fits: Vec<UnitId> = match (preview.is_some(), step) {
            (true, StepRun::Formula(_)) => formula_fits(&run, settings).into_iter().map(|at| run.column.units()[at].id).collect(),
            (true, StepRun::BuiltIn(_) | StepRun::Allocation(_)) => run.column.units().iter().map(|u| u.id).collect(),
            _ => Vec::new(),
        };
        run_checked(&mut run, prepared, i, input_volume).map_err(stop)?;
        if let (Some(p), Some(before)) = (preview.as_deref_mut(), before) {
            let mut cell = view(&run, name, run.said.since(&before));
            cell.dataflow = prepared.step_from.get(name).copied();
            cell.fits = fits;
            cell.reads = run.reads.as_ref().map(|r| std::mem::take(&mut *r.borrow_mut())).unwrap_or_default();
            cell.workings = run.workings.as_ref().map(|w| std::mem::take(&mut *w.borrow_mut())).unwrap_or_default();
            cell.writes = writes_of(&run.rows[written..], volume);
            cell.moves = run.step_moves[moved..].to_vec();
            match step {
                StepRun::Formula(formula) => {
                    let f = settings.formula.as_ref();
                    cell.kind = StepKind::Formula;
                    cell.fields_read = formula.fields_read();
                    cell.when = f.map(|f| f.when.clone()).unwrap_or_default();
                    cell.source = f.map(|f| f.script.clone());
                    // A formula's own reads are in its trace; what its fields' parameters gave isn't the step's.
                    cell.reads.clear();
                }
                StepRun::Allocation(_) => {
                    cell.kind = StepKind::Allocation;
                    cell.source = settings.allocation.as_ref().map(|a| a.script.clone());
                }
                StepRun::BuiltIn(_) => {
                    cell.kind = StepKind::BuiltIn;
                    cell.fields_read = builtin_fields_read(settings, &prepared.fields);
                    cell.rule =STEPS.iter().find(|(n, _)| *n == settings.step).map_or(String::new(), |(_, r)| r.to_string());
                }
            }
            p.push(cell);
        }
    }
    let imbalance = input_volume - (run.column.balance()[volume] - run.added_volume);
    let placed = if run.finalised { run.placed } else { Vec::new() };
    let ends = ends_by_destination(&run.column);
    Ok(Ran { moves: run.moves, finalised: run.finalised, placed, key: key.clone(), rows: run.rows, said: run.said, imbalance, input_volume, step_moves: run.step_moves, ends })
}

/// A column's blocks made units, its imported rows written: ready for its steps. Gives back its input volume too.
pub(super) fn begin_column<'a>(prepared: &'a Prepared, key: &ColumnKey, blocks: &[Arc<Object>]) -> Result<(ColumnRun<'a>, f64), Stopped> {
    let stop = |why: String| Stopped { why };
    let mut column = Column::new(key.clone(), prepared.fields.clone());
    let mut attributes = Vec::with_capacity(blocks.len());
    let mut mismatched: Vec<String> = Vec::new();
    let mut block_area: f64 = 0.0;
    for object in blocks {
        let (stack, labels, bench, values) = unit_of(prepared, object).map_err(stop)?;
        // The volume the block carries against its solid's: a block measured before it was last cut is said.
        if let (Body::Solid(solid), Some(v)) = (&object.body, prepared.dataflow.fields.iter().position(|f| f.field.kind == FieldKind::Volume)) {
            let (carried, own) = (values[v], solid.volume());
            if (carried - own).abs() > 1e-6 * own.abs().max(1.0) {
                mismatched.push(object.name.clone());
            }
        }
        let origin = Origin { object: object.id.to_string(), name: object.name.clone() };
        column.push_bench_input(origin, stack, labels, bench, values).map_err(|e| stop(e.to_string()))?;
        let last = column.len() - 1;
        column.unit_mut(last).words = block_words(prepared, object);
        attributes.push(object.attributes.clone());
        if let Body::Solid(solid) = &object.body {
            block_area = block_area.max(plan_area(solid.mesh()));
        } else if let Some(piece) = prepared.imported.get(&object.id) {
            let area = piece.area.or_else(|| piece.thickness.filter(|t| *t > 0.0).map(|t| piece.volume / t)).unwrap_or(0.0);
            block_area = block_area.max(area);
        }
    }
    let volume = prepared.fields.volume();
    let input_volume = column.balance()[volume];
    let mut run = ColumnRun {
        column,
        horizons: prepared.horizons.clone(),
        attributes,
        tables: &prepared.tables,
        table_words: &prepared.table_words,
        dataflow: &prepared.dataflow,
        ranges: &prepared.ranges,
        rows: Vec::new(),
        lower: &prepared.lower,
        upper: &prepared.upper,
        said: Said::default(),
        added_volume: 0.0,
        block_area,
        reads: None,
        workings: None,
        moves: Vec::new(),
        step_moves: Vec::new(),
        neighbours: prepared.neighbours.get(key),
        finalised: false,
        placed: Vec::new(),
        asked: None,
    };
    for name in &mismatched {
        run.said.name("whose volume isn't its solid's (measured before it was cut again?)", name);
    }
    // Imported: each block as read, before any step.
    write_pieces(&mut run, |_| Some("Imported".into()), |_| Vec::new());
    Ok((run, input_volume))
}

/// A unit's labels as a formula reads them and a formula step's filter matches them.
pub(super) fn unit_labels(u: &Unit) -> [(&'static str, Option<String>); 4] {
    let became = u.became.as_ref().map(|b| serde_json::to_value(b.kind).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default());
    [("seam", Some(u.in_situ.seam.clone())), ("material", Some(u.in_situ.material.clone())), ("bench", u.bench.as_ref().map(|b| b.label.clone())), ("became", became)]
}

/// A formula step on a column (decision 0077): the units its filter fits, top down, each with its fields, labels, block,
/// parameters and working section added up; what it sets written back. It may not set the volume, the volume of record:
/// moving material is a built-in step's work. What it prints is said with the step's name.
pub(super) fn run_formula(run: &mut ColumnRun<'_>, formula: &zd_script::Formula, step: &DataflowStep, declared: &zd_script::Declared) -> Result<(), String> {
    use zd_script::ScriptValue;
    let (input, which) = formula_input(run, step, declared);
    let fields = run.column.fields().clone();
    let out = formula.run(&input, &which).map_err(|p| {
        let unit = p.unit.map(|u| format!(" on {}", run.name_of(u))).unwrap_or_default();
        format!("{}{unit}", Problem { unit: None, ..p })
    })?;
    let volume = fields.volume();
    for done in out {
        for (field, value) in done.sets {
            // A word field (Waste allocation plan, decision 2) takes words, or None to clear it.
            if run.dataflow.words.iter().any(|w| w.name == field) {
                let word = match value {
                    ScriptValue::Text(t) => Some(t),
                    ScriptValue::None => None,
                    ScriptValue::Number(x) => return Err(format!("it sets the word field {field} to a number ({x}) on {}: give it words", run.name_of(done.unit))),
                };
                run.column.unit_mut(done.unit).set_word(&field, word);
                continue;
            }
            let i = fields.at(&field).map_err(|e| e.to_string())?;
            if i == volume {
                return Err(format!("it sets {field} on {}: the volume is of record, and moving material is a built-in step's work", run.name_of(done.unit)));
            }
            let x = match value {
                ScriptValue::Number(x) => x,
                ScriptValue::None => f64::NAN,
                ScriptValue::Text(t) => return Err(format!("it sets {field} to words ({t:?}) on {}", run.name_of(done.unit))),
            };
            run.column.unit_mut(done.unit).set(i, x);
        }
        for placed in &done.placed {
            place_onto(run, done.unit, placed)?;
        }
        let v = run.column.units()[done.unit].value(volume);
        for text in done.said {
            run.said.count(format!("printed by {}: {text}", step.step), v);
        }
    }
    Ok(())
}

/// One step of a column, then its balance: the one way a step is run, for the Run and for every preview and trace
/// (decision 0129, workstream 4). What's in the column is what came in, to `BALANCE_TOLERANCE` of it (decision 0115).
/// A step that stops, or one that leaves the column off balance, is said with the column's words and the step's name.
pub(super) fn run_checked(run: &mut ColumnRun<'_>, prepared: &Prepared, i: usize, input_volume: f64) -> Result<(), String> {
    let (name, step, settings) = &prepared.steps[i];
    run_step(run, step, settings, &prepared.declared).map_err(|why| format!("{} at {name}: {why}", run.column.key.words()))?;
    let off = input_volume - (run.column.balance()[prepared.fields.volume()] - run.added_volume);
    if off.abs() > BALANCE_TOLERANCE * input_volume.abs().max(1.0) {
        return Err(format!("{} at {name}: the column doesn't balance after it, {} m³ {} (only a split or a move shares a volume out)", run.column.key.words(), vol(off.abs()), if off > 0.0 { "lost" } else { "made" }));
    }
    Ok(())
}

/// A step of the column, whatever kind: a built-in step, a formula on its units, or an allocation script on the column.
/// Run only through `run_checked`, so no step goes without its balance.
fn run_step(run: &mut ColumnRun<'_>, step: &StepRun, settings: &DataflowStep, declared: &zd_script::Declared) -> Result<(), String> {
    match step {
        StepRun::BuiltIn(f) => f(run, settings),
        StepRun::Formula(f) => run_formula(run, f, settings, declared),
        StepRun::Allocation(a) => run_allocation(run, a, settings, declared, false).map(|_| ()),
    }
}

/// Where each unit ends once `final` writes it (Waste allocation plan, decision 4), as `final` decides: a member of a ROM
/// coal section ends in ROM coal; the rest ends in ROM waste, but for small volumes, the underburden left outside the
/// model and model waste below the last coal, which aren't mined.
pub(super) fn ends_of(run: &ColumnRun<'_>) -> HashMap<UnitId, zd_script::Ends> {
    let mut ends = HashMap::new();
    for s in sections_of(run).iter().filter(|s| s.coal) {
        for at in rom_members(run, s.id) {
            ends.insert(run.column.units()[at].id, zd_script::Ends::Coal);
        }
    }
    let last_coal = (0..run.column.len()).rev().find(|&i| {
        let u = &run.column.units()[i];
        is_coal(u) && !run.is_out_of_model(u)
    });
    for (i, u) in run.column.units().iter().enumerate() {
        if ends.contains_key(&u.id) || run.is_out_of_model(u) || u.became.as_ref().is_some_and(|b| b.kind == BecameKind::SmallVolume) {
            continue;
        }
        if last_coal.is_some_and(|c| i > c) && !is_coal(u) {
            continue;
        }
        ends.insert(u.id, zd_script::Ends::Waste);
    }
    ends
}

/// The column's own attributes: its levels above the seam (pit, strip, block), what its parameters `p` are read by.
pub(super) fn column_attributes(run: &ColumnRun<'_>) -> Attributes {
    let mut attributes = Attributes::new();
    for (level, word) in run.upper.iter().zip(&run.column.key.path) {
        attributes.insert(level.clone(), AttrValue::Text(word.clone()));
    }
    // The ranges the whole column is in, where a parameter's row names one (0157).
    if run.tables.iter().any(|t| t.names_a_range()) { run.ranges.view().carrying(&attributes) } else { attributes }
}

/// An allocation step on a column (Waste allocation plan, decisions 1, 3 and 4): the script given the column's units,
/// where each ends, each block's attributes and parameters and the column's own; the column it leaves taken as the run's.
/// Each split is said and, in the notebook, worked on its pieces; each value placed goes to `final`; each parameter it
/// read is traced to its table and row. With `trace`, the run traced line by line, given back.
pub(super) fn run_allocation(run: &mut ColumnRun<'_>, allocation: &zd_script::Allocation, step: &DataflowStep, declared: &zd_script::Declared, trace: bool) -> Result<Option<zd_script::Trace>, String> {
    let tables: Vec<&ParameterTable> = run.tables.iter().map(|t| t.as_ref()).collect();
    let column_attributes = column_attributes(run);
    let input = zd_script::AllocationInput {
        column: run.column.clone(),
        name: run.column.key.words(),
        blocks: run.attributes.iter().map(formulas::block_values).collect(),
        parameters: run.attributes.iter().map(|a| formulas::parameter_values(&tables, declared, a)).collect(),
        column_block: formulas::block_values(&column_attributes),
        column_parameters: formulas::parameter_values(&tables, declared, &column_attributes),
        ends: ends_of(run),
        next_block: run.neighbours.and_then(|n| n.0.clone()),
        previous_block: run.neighbours.and_then(|n| n.1.clone()),
        block_area: run.block_area,
    };
    let (done, traced) = if trace {
        let (t, done) = allocation.trace(input);
        match done {
            Some(done) => (done, Some(t)),
            None => return Ok(Some(t)),
        }
    } else {
        (allocation.run(input).map_err(|p| p.to_string())?, None)
    };
    let v = run.column.fields().volume();
    run.column = done.column;
    // A split a move made is said as the move (decision 0115), not again as a split.
    let moved_from: std::collections::HashSet<UnitId> = done.moves.iter().map(|m| m.from).collect();
    for split in &done.splits {
        let made: Vec<UnitId> = split.pieces.iter().flatten().copied().collect();
        let Some(at) = made.iter().find_map(|&id| run.column.position(id)) else { continue };
        let volume: f64 = made.iter().filter_map(|&id| run.column.position(id)).map(|at| run.column.units()[at].value(v)).sum();
        if !moved_from.contains(&split.unit) {
            run.said.count(format!("split by {} into {} pieces", step.step, made.len()), volume);
        }
        run.work(&made, || {
            let pieces: Vec<String> = made.iter().filter_map(|&id| run.column.position(id)).map(|at| format!("{} m³", vol(run.column.units()[at].value(v)))).collect();
            Line::sum("split", format!("{} by {}: {}", run.words_of(at), split.how, pieces.join(" + ")), volume, "m³").then(format!("{} pieces, adding back to the unit", made.len()))
        });
    }
    for (unit, placed) in &done.placed {
        let at = run.column.position(*unit).ok_or("a unit went missing")?;
        place_onto(run, at, placed)?;
    }
    // The pieces a step moved written where today's built-in steps write them, at the step (decision 0115): a coal loss
    // under Loss\Roof and the like, thin loss under Loss\Thin, dilution under Dilution\Roof and the like, high ROM ash
    // loss under Loss\High ROM ash, a small volume under Small volume; each said by where it went.
    let moved: std::collections::HashSet<UnitId> = done.moves.iter().map(|m| m.piece).collect();
    if !moved.is_empty() {
        write_pieces(run, |u| if moved.contains(&u.id) { moved_folder(u) } else { None }, |_| Vec::new());
        for m in &done.moves {
            run.said.count(move_words(&m.to), m.volume);
        }
    }
    // Each move kept (decision 0115): its node, where it went and the node it went into, its BCM and tonnes, and the step,
    // line and parameter rows that did it.
    if !done.moves.is_empty() {
        let refs: Vec<&ParameterTable> = run.tables.iter().map(|t| t.as_ref()).collect();
        let density = run.column.fields().list().iter().position(|f| f.kind == FieldKind::Density);
        for m in &done.moves {
            let Some(at) = run.column.position(m.from).or_else(|| run.column.position(m.piece)) else { continue };
            let into = m.to.into.as_ref().and_then(|s| (0..run.column.len()).find(|&i| run.column.units()[i].section.as_ref().is_some_and(|l| l.id == Some(s.id))));
            let piece = run.column.position(m.piece).unwrap_or(at);
            let tonnes = density.map(|d| run.column.units()[piece].value(d)).filter(|rd| rd.is_finite()).map(|rd| m.volume * rd);
            let attributes = &run.attributes[run.column.units()[at].origin as usize];
            // The parameter rows the step had read for this block by the time it moved.
            let read: Vec<String> = done.read[..m.reads.min(done.read.len())]
                .iter()
                .filter(|(whose, _)| whose.is_none() || *whose == Some(m.from) || *whose == Some(m.piece))
                .map(|(whose, name)| {
                    let found = match whose {
                        Some(_) => ParameterTable::lookup_in(&refs, attributes, name),
                        None => ParameterTable::lookup_in(&refs, &column_attributes, name),
                    };
                    match found {
                        Some(f) => format!("{} row {}: {name}", prepared_table_word(run, f.table), f.row + 1),
                        None => format!("{name}: no row"),
                    }
                })
                .fold(Vec::new(), |mut v, x| {
                    if !v.contains(&x) {
                        v.push(x);
                    }
                    v
                });
            run.step_moves.push(zd_core::TableMove {
                column: column_words(&run.column.key),
                from: run.name_of(at),
                to: m.to.words(),
                into: into.map(|i| run.name_of(i)),
                bcm: m.volume,
                tonnes,
                step: step.step.clone(),
                line: m.line,
                read: read.join("; "),
            });
        }
    }
    for text in &done.said {
        let column = run.column.key.words();
        run.said.name(&format!("printed by {}: {text}", step.step), &column);
    }
    for (what, detail) in &done.checks {
        run.said.name(what, detail);
    }
    // What the step read, for a case kept at a step to run again from the first step that reads an edited setting
    // (Reserves case plan, decision 9): a Move step's settings as a built-in step's were (0115, 5c-1).
    for (_, name) in &done.read {
        run.note_asked(name);
    }
    if run.reads.is_some() {
        let top = run.column.units().first().map(|u| u.id);
        for (whose, name) in &done.read {
            match whose.and_then(|id| run.column.position(id)) {
                Some(at) => {
                    run.lookup(at, name);
                }
                None => run.lookup_for_column(top, &column_attributes, name),
            }
        }
    }
    Ok(traced)
}
/// A schedule field a formula placed onto another leaf of the column (Waste allocation plan, decision 5): the leaf is the
/// unit's own with the levels it named put in, each named level one below the column; a joined unit's value is shared
/// over its benches by their in situ shares, as its own pieces are. Only a field that adds up by sum moves to another leaf.
pub(super) fn place_onto(run: &mut ColumnRun<'_>, at: usize, placed: &zd_script::Placed) -> Result<(), String> {
    let fields = run.column.fields();
    let field = fields.at(&placed.field).map_err(|e| e.to_string())?;
    if !fields.is_summed(field) {
        return Err(format!("it places {} onto another leaf from {}, but it doesn't add up by sum: only a sum moves to another leaf", placed.field, run.name_of(at)));
    }
    // Onto the leaves another unit of the column is written on (an allocation's `unit=`), by its benches' shares.
    if let Some(id) = placed.unit {
        let unit = run.column.units()[at].id;
        let onto = run.column.position(id).ok_or_else(|| format!("it places {} onto a unit that's gone from the column", placed.field))?;
        let u = &run.column.units()[onto];
        let shares: Vec<(u32, f64)> = match u.joined {
            Some(j) => run.column.joins()[j as usize].benches.iter().map(|b| (b.origin, b.share)).collect(),
            None => vec![(u.origin, 1.0)],
        };
        for (origin, share) in shares {
            let attributes = &run.attributes[origin as usize];
            let leaf: Vec<String> = run.lower.iter().map(|l| attribute_ci(attributes, l).map(attribute_word).unwrap_or_default()).collect();
            run.placed.push(Placement { unit, field, leaf, value: placed.value * share });
        }
        return Ok(());
    }
    let mut named: Vec<(usize, String)> = Vec::new();
    for (level, word) in &placed.onto {
        let Some(l) = run.lower.iter().position(|m| m.eq_ignore_ascii_case(level)) else {
            return Err(format!("it places {} onto {level}={word}, but {level} isn't a level below the column ({})", placed.field, run.lower.join(", ")));
        };
        named.push((l, word.clone()));
    }
    let u = &run.column.units()[at];
    let shares: Vec<(u32, f64)> = match u.joined {
        Some(j) => run.column.joins()[j as usize].benches.iter().map(|b| (b.origin, b.share)).collect(),
        None => vec![(u.origin, 1.0)],
    };
    let unit = u.id;
    for (origin, share) in shares {
        let attributes = &run.attributes[origin as usize];
        let mut leaf: Vec<String> = run.lower.iter().map(|l| attribute_ci(attributes, l).map(attribute_word).unwrap_or_default()).collect();
        for (l, word) in &named {
            leaf[*l] = word.clone();
        }
        run.placed.push(Placement { unit, field, leaf, value: placed.value * share });
    }
    Ok(())
}

/// Where `final` writes what formulas placed (Waste allocation plan, decision 5): each onto its leaf where the column has
/// something scheduled there, that leaf's own spelling kept; one onto a leaf with nothing scheduled lands nowhere and is
/// said with its block, never written.
pub(super) fn land_placements(run: &mut ColumnRun<'_>, pieces: &[Piece]) {
    let scheduled: Vec<&Vec<String>> = pieces.iter().filter(|p| p.folder.starts_with("Scheduled\\")).map(|p| &p.leaf).collect();
    let same = |a: &[String], b: &[String]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.trim().eq_ignore_ascii_case(y.trim()));
    let placed = std::mem::take(&mut run.placed);
    for mut p in placed {
        if let Some(leaf) = scheduled.iter().find(|l| same(l, &p.leaf)) {
            p.leaf = (*leaf).clone();
            if let Some(at) = run.column.position(p.unit) {
                let name = run.column.fields().list()[p.field].name.clone();
                let words: Vec<String> = run.lower.iter().zip(&p.leaf).filter(|(_, w)| !w.is_empty()).map(|(l, w)| format!("{l} {w}")).collect();
                let value = p.value;
                run.work(&[p.unit], || Line::sum("placed", format!("{} {name}", run.words_of(at)), value, "").then(format!("Scheduled\\{name}, on the leaf {}", words.join(", "))));
            }
            run.placed.push(p);
        } else {
            let name = run.column.fields().list()[p.field].name.clone();
            let words: Vec<String> = run.lower.iter().zip(&p.leaf).filter(|(_, w)| !w.is_empty()).map(|(l, w)| format!("{l} {w}")).collect();
            let block = run.column.position(p.unit).map(|at| run.name_of(at)).unwrap_or_default();
            run.said.name(&format!("{name} placed onto {}, a leaf with nothing scheduled on it: not written", words.join(", ")), &block);
        }
    }
}

/// What a formula step is handed for a column: every unit top down, with its fields, labels, block, parameters, working
/// section and ROM section's coal added up, and the column's; and the units its filter fits.
pub(super) fn formula_input(run: &ColumnRun<'_>, step: &DataflowStep, declared: &zd_script::Declared) -> (zd_script::ColumnInput, Vec<usize>) {
    use zd_script::{ColumnInput, ScriptValue, UnitInput, Values};
    let fields = run.column.fields().clone();
    let names: Vec<&str> = fields.list().iter().map(|f| f.name.as_str()).collect();
    let numbers = |values: &[f64]| -> Vec<(String, ScriptValue)> {
        names.iter().zip(values).map(|(n, v)| (n.to_string(), if v.is_nan() { ScriptValue::None } else { ScriptValue::Number(*v) })).collect()
    };
    let tables: Vec<&ParameterTable> = run.tables.iter().map(|t| t.as_ref()).collect();
    let blocks: Vec<Values> = run.attributes.iter().map(formulas::block_values).collect();
    let params: Vec<Values> = run.attributes.iter().map(|a| formulas::parameter_values(&tables, declared, a)).collect();
    // Each working section's units, added up by their rules.
    let mut ids: Vec<u32> = Vec::new();
    let section_of: Vec<Option<usize>> = run
        .column
        .units()
        .iter()
        .map(|u| {
            let id = u.section.as_ref()?.id?;
            Some(ids.iter().position(|&i| i == id).unwrap_or_else(|| {
                ids.push(id);
                ids.len() - 1
            }))
        })
        .collect();
    let sections: Vec<Values> = (0..ids.len())
        .map(|s| Arc::new(numbers(&run.column.add_up((0..run.column.len()).filter(|&at| section_of[at] == Some(s))))))
        .collect();
    // Each ROM coal section's coal (its plies, nothing done to them) added up, and the units in each: its coal, partings,
    // dilution and coal lost into it from a neighbour.
    let mut rom_of: Vec<Option<usize>> = vec![None; run.column.len()];
    let rom_coals: Vec<Values> = sections_of(run)
        .into_iter()
        .filter(|s| s.coal)
        .enumerate()
        .map(|(k, s)| {
            for i in rom_members(run, s.id) {
                rom_of[i] = Some(k);
            }
            Arc::new(numbers(&run.column.add_up(plies_of(run, &s))))
        })
        .collect();
    let units: Vec<UnitInput> = run
        .column
        .units()
        .iter()
        .enumerate()
        .map(|(at, u)| {
            let mut values = numbers(u.values());
            values.extend(unit_labels(u).into_iter().map(|(k, v)| (k.to_string(), v.map_or(ScriptValue::None, ScriptValue::Text))));
            values.extend(run.dataflow.words.iter().map(|w| (w.name.clone(), u.word(&w.name).map_or(ScriptValue::None, |x| ScriptValue::Text(x.to_string())))));
            UnitInput { fields: Arc::new(values), block: blocks[u.origin as usize].clone(), parameters: params[u.origin as usize].clone(), section: section_of[at], rom_coal: rom_of[at] }
        })
        .collect();
    let which = formula_fits(run, step);
    (ColumnInput { units, sections, rom_coals, column: Arc::new(numbers(&run.column.balance())), rows: None }, which)
}

/// The units a formula step's filter takes, top down: matched on each unit's labels and its block's attributes.
pub(super) fn formula_fits(run: &ColumnRun<'_>, step: &DataflowStep) -> Vec<usize> {
    let when = step.formula.as_ref().map(|f| f.when.clone()).unwrap_or_default();
    let ranges = run.ranges.view();
    (0..run.column.len())
        .filter(|&at| {
            let u = &run.column.units()[at];
            let mut attributes = run.attributes[u.origin as usize].clone();
            for (k, v) in unit_labels(u) {
                if let Some(v) = v {
                    attributes.insert(k.to_string(), AttrValue::Text(v));
                }
            }
            ranges.fits(&when, &attributes)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zd_core::{AttrValue, Attributes, Body, Change, Project, RunId, Solid, TriMesh};

    /// A box 100 m by 50 m between two levels, as a block solid of strip 3, block B1.
    fn block(name: &str, z: (f64, f64), horizon: &str, material: &str) -> Change {
        let vertices: Vec<[f64; 3]> = (0..8).map(|i| [if i & 1 == 1 { 100.0 } else { 0.0 }, if i >> 1 & 1 == 1 { 50.0 } else { 0.0 }, if i >> 2 & 1 == 1 { z.1 } else { z.0 }]).collect();
        let triangles = vec![[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]];
        let mut attributes = Attributes::new();
        attributes.insert("strip".into(), AttrValue::Number(3.0));
        for (key, word) in [("block", "B1"), ("horizon", horizon), ("material", material), ("seam", "U")] {
            attributes.insert(key.into(), AttrValue::Text(word.into()));
        }
        Change::Create { name: name.into(), layer: "blocks".into(), attributes, body: Body::Solid(Solid::new(TriMesh::new(vertices, triangles)).unwrap()) }
    }

    /// The one checked step every run of a column goes through (decision 0129, workstream 4), on a column of known
    /// volume: OB 10 m over U coal 4 m, 100 m by 50 m, so 50,000 + 20,000 = 70,000 m³ in. A step that keeps that
    /// passes. The same step judged against 5,000 m³ more than the column holds has lost 5,000 m³, and against
    /// 5,000 m³ less has made it: each stops the column with the Run's sentence. The tolerance is 1e-9 of the volume
    /// in (0.00007 m³ here): half of it passes, twice it stops.
    #[test]
    fn a_step_is_run_then_the_column_s_volume_is_checked_against_what_came_in() {
        let mut project = Project::new();
        let flow: zd_core::Dataflow = serde_json::from_value(serde_json::json!({
            "fields": [
                { "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" },
                { "name": "thickness", "kind": "thickness", "rule": { "by": "block", "total": "stacked" }, "from": "thickness" },
                { "name": "area", "kind": "area", "rule": { "by": "block", "total": "footprint" }, "from": "plan_area" }
            ],
            "steps": [{ "step": "initialise" }]
        }))
        .unwrap();
        let made = project
            .apply(RunId::new(), vec![block("3_B1_OB", (20.0, 30.0), "OB", "waste"), block("3_B1_U", (16.0, 20.0), "U", "coal"), Change::Create { name: "Flow".into(), layer: "reserves".into(), attributes: Attributes::new(), body: Body::Dataflow(Arc::new(flow)) }])
            .unwrap();
        let ids: Vec<ObjectId> = made.changes.iter().map(|c| c.id).collect();
        let p: RunReservesParams = serde_json::from_value(serde_json::json!({ "dataflow": ids[2], "blocks": ids[..2], "stack": ["OB", "U", "below U"], "layer": "reserves" })).unwrap();
        let get = |id: ObjectId| project.object(id).cloned().ok_or(CommandError::MissingObject(id));
        let prepared = prepare(&get, &p).unwrap();
        let (key, blocks) = prepared.columns.iter().next().unwrap();
        let checked = |against: f64| {
            let (mut run, input_volume) = begin_column(&prepared, key, blocks).map_err(|s| s.why).unwrap();
            assert!((input_volume - 70_000.0).abs() < 1e-6, "{input_volume} m³ in");
            run_checked(&mut run, &prepared, 0, input_volume + against)
        };
        assert_eq!(checked(0.0), Ok(()));
        let off = |what: &str| Err(format!("Pit/3/B1 at initialise: the column doesn't balance after it, 5,000 m³ {what} (only a split or a move shares a volume out)"));
        assert_eq!(checked(5_000.0), off("lost"));
        assert_eq!(checked(-5_000.0), off("made"));
        assert_eq!(checked(0.000_035), Ok(()), "within 1e-9 of 70,000 m³");
        assert!(checked(0.000_14).is_err(), "beyond it");
    }
}
