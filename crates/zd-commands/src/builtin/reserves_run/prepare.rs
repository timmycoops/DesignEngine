//! What a run reads before any column runs: the blocks or the imported pieces, the dataflow's steps made ready, and each unit's values.

use super::*;

/// Each column's neighbours along its strip (decision 0115, the Steps plan's decision 6): the blocks of the same case and
/// levels but the last, in order of the last level's words (numbers by value), each measured, its units added up by each
/// field's rule before any step. Made only where a step can read them.
pub(super) fn neighbours_of(prepared: &Prepared) -> HashMap<ColumnKey, Neighbours> {
    let mut by_strip: BTreeMap<(String, Vec<String>), Vec<&ColumnKey>> = BTreeMap::new();
    for key in prepared.columns.keys() {
        let strip = key.path[..key.path.len().saturating_sub(1)].to_vec();
        by_strip.entry((key.case.clone(), strip)).or_default().push(key);
    }
    let measured = |key: &ColumnKey| -> Option<zd_script::NeighbourBlock> {
        let blocks = prepared.columns.get(key)?;
        let values: Vec<Vec<f64>> = blocks.iter().filter_map(|o| unit_of(prepared, o).ok().map(|(_, _, _, v)| v)).collect();
        let refs: Vec<&[f64]> = values.iter().map(Vec::as_slice).collect();
        let totals = zd_reserves::add_up_values(&prepared.fields, &refs);
        let totals: Vec<(String, zd_script::ScriptValue)> = prepared
            .fields
            .list()
            .iter()
            .zip(totals)
            .map(|(f, x)| (f.name.clone(), if x.is_nan() { zd_script::ScriptValue::None } else { zd_script::ScriptValue::Number(x) }))
            .collect();
        let mut attributes = Attributes::new();
        for (level, word) in prepared.upper.iter().zip(&key.path) {
            attributes.insert(level.clone(), AttrValue::Text(word.clone()));
        }
        Some(zd_script::NeighbourBlock { name: key.words(), block: formulas::block_values(&attributes), totals: Arc::new(totals) })
    };
    let order = |a: &&ColumnKey, b: &&ColumnKey| {
        let (x, y) = (a.path.last().map(String::as_str).unwrap_or(""), b.path.last().map(String::as_str).unwrap_or(""));
        match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
            (Ok(p), Ok(q)) => p.total_cmp(&q),
            _ => x.cmp(y),
        }
    };
    let mut out = HashMap::new();
    for (_, mut keys) in by_strip {
        keys.sort_by(order);
        for (k, key) in keys.iter().enumerate() {
            let before = k.checked_sub(1).and_then(|j| measured(keys[j]));
            let after = keys.get(k + 1).and_then(|n| measured(n));
            out.insert((*key).clone(), (after, before));
        }
    }
    out
}

/// A table's rows as block pieces (decision 12 of 0099): each row's columns its attributes under their own names, the
/// mapped ones under the name the run reads; the volume from its column, a row without one refused, as is a mapping
/// naming a column the table hasn't. Each piece's id is the table's with its row, so it's the same every run.
pub(crate) fn pieces_of_table(get: &dyn Fn(ObjectId) -> Result<Arc<Object>, CommandError>, input: &zd_core::TableInput) -> Result<TablePieces, CommandError> {
    let object = get(input.table)?;
    let Body::Table(t) = &object.body else { return Err(CommandError::WrongKind { id: input.table, expected: ObjectKind::Table, found: object.kind() }) };
    let map = &input.map;
    let numbers = |what: &str, column: &str| -> Result<&Vec<Option<f64>>, CommandError> {
        match t.column(column).map(|c| &c.values) {
            Some(zd_core::ColumnValues::Number(v)) => Ok(v),
            Some(_) => Err(CommandError::Invalid(format!("{}'s {column}, mapped as the {what}, holds words, not numbers", object.name))),
            None => Err(CommandError::Invalid(format!("the mapping reads the {what} from {column}, a column {} hasn't", object.name))),
        }
    };
    if map.volume.trim().is_empty() {
        return Err(CommandError::Invalid(format!("the mapping names no volume column: say which of {}'s columns is the volume", object.name)));
    }
    let volume = numbers("volume", &map.volume)?;
    let thickness = map.thickness.as_deref().map(|c| numbers("thickness", c)).transpose()?;
    let area = map.area.as_deref().map(|c| numbers("plan area", c)).transpose()?;
    for (attribute, column) in &map.columns {
        if t.column(column).is_none() {
            return Err(CommandError::Invalid(format!("the mapping reads {attribute} from {column}, a column {} hasn't", object.name)));
        }
    }
    let value = |column: &str, row: usize| -> Option<AttrValue> {
        match t.column(column).map(|c| &c.values) {
            Some(zd_core::ColumnValues::Number(v)) => v[row].map(AttrValue::Number),
            Some(zd_core::ColumnValues::Text(v)) => v[row].clone().filter(|w| !w.trim().is_empty()).map(|w| AttrValue::Text(w.trim().to_string())),
            None => None,
        }
    };
    let mut pieces = Vec::with_capacity(t.rows());
    let mut imported = HashMap::with_capacity(t.rows());
    for row in 0..t.rows() {
        let mut attributes = Attributes::new();
        for c in &t.columns {
            if let Some(v) = value(&c.name, row) {
                attributes.insert(c.name.clone(), v);
            }
        }
        for (attribute, column) in &map.columns {
            match value(column, row) {
                Some(v) => attributes.insert(attribute.clone(), v),
                None => attributes.remove(attribute),
            };
        }
        let name = match attributes.get("name") {
            Some(AttrValue::Text(n)) => n.clone(),
            _ => format!("{} row {}", object.name, row + 1),
        };
        let v = volume[row].filter(|v| v.is_finite()).ok_or_else(|| CommandError::Invalid(format!("{name} has no volume in {}: every row of a table read as blocks gives one", map.volume)))?;
        let id = ObjectId::from_u128(input.table.as_u128().wrapping_add(((row as u128) + 1) << 64));
        imported.insert(id, ImportedPiece { volume: v, thickness: thickness.and_then(|t| t[row]), area: area.and_then(|a| a[row]) });
        pieces.push(Arc::new(Object { id, revision: object.revision, name, layer: object.layer, provenance: object.provenance, attributes, body: Body::Table(Arc::new(Table::default())) }));
    }
    Ok((pieces, imported, format!("{} r{}", object.name, object.revision)))
}

/// The horizons top down by a table's order column (decision 12): each horizon at its smallest order, smallest first.
pub(super) fn horizons_by_order(pieces: &[Arc<Object>], input: &zd_core::TableInput) -> Option<Vec<String>> {
    let column = input.map.order.as_deref()?;
    let mut order: Vec<(String, f64)> = Vec::new();
    for o in pieces {
        let (Some(h), Some(AttrValue::Number(k))) = (attribute_ci(&o.attributes, "horizon").map(attribute_word), o.attributes.get(column)) else { continue };
        match order.iter_mut().find(|(n, _)| *n == h) {
            Some((_, was)) => *was = was.min(*k),
            None => order.push((h, *k)),
        }
    }
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    Some(order.into_iter().map(|(h, _)| h).collect())
}

/// Reads the dataflow, its tables and the stack, checks its steps, and groups the blocks into columns.
pub(crate) fn prepare(get: &dyn Fn(ObjectId) -> Result<Arc<Object>, CommandError>, p: &RunReservesParams) -> Result<Prepared, CommandError> {
    let flow = get(p.dataflow)?;
    let Body::Dataflow(dataflow) = &flow.body else {
        return Err(CommandError::WrongKind { id: p.dataflow, expected: ObjectKind::Dataflow, found: flow.kind() });
    };
    let mut prepared = prepare_flow(&flow.name, dataflow, get, p, false)?;
    prepared.audit_dataflow = std::iter::once(format!("{} r{}", flow.name, flow.revision)).chain(prepared.audit_add_ons.iter().cloned()).collect::<Vec<_>>().join(" + ");
    Ok(prepared)
}

/// As `prepare`, for a dataflow as given: one being edited, not yet saved (decision 0077, 7d).
///
/// With `flagging`, a dataflow being edited: a formula's worked example that fails is kept in `failing`, not refused.
pub(crate) fn prepare_flow(name: &str, dataflow: &Arc<Dataflow>, get: &dyn Fn(ObjectId) -> Result<Arc<Object>, CommandError>, p: &RunReservesParams, flagging: bool) -> Result<Prepared, CommandError> {
    // A dataflow as given that still names a built-in step the starter steps replaced (one being edited, or given by a
    // script) runs with the starter steps in their place (decision 0115, 5c-1): the same numbers.
    let converted = {
        let mut d = (**dataflow).clone();
        (!zd_core::starter_steps::with_starter_steps(&mut d).is_empty()).then(|| Arc::new(d))
    };
    let dataflow = converted.as_ref().unwrap_or(dataflow);
    if dataflow.add_on {
        return Err(CommandError::Invalid(format!("{name} is an add-on: it runs with a main dataflow that lists it, or a table whose setup does")));
    }
    if dataflow.rows {
        return Err(CommandError::Invalid(format!("{name} is a row dataflow: it runs on a table's rows after final, as one of its row steps, not on blocks")));
    }
    // Its add-ons put in at their stage (Table setup plan, decision 2): the run's own list, else the dataflow's.
    let add_on_ids = p.add_ons.clone().unwrap_or_else(|| dataflow.add_ons.clone());
    // A table's own parameter tables (Table setup plan, decision 4), in place of the dataflow's; its add-ons' after.
    let dataflow: Arc<Dataflow> = match &p.tables {
        Some(tables) => Arc::new(Dataflow { parameters: tables.clone(), ..(**dataflow).clone() }),
        None => dataflow.clone(),
    };
    let dataflow = &dataflow;
    // The ranges its steps' filters (0113) and its parameters' rows (0157) may name, read only where one names a range: the table it runs into, else the
    // table that owns the dataflow.
    let parameters_name = |id: &ObjectId| get(*id).ok().is_some_and(|o| matches!(&o.body, Body::ParameterTable(t) if t.names_a_range()));
    let by_range = p.parameters.as_ref().is_some_and(|t| t.names_a_range()) || dataflow.parameters.iter().chain(&dataflow.lookups).any(parameters_name);
    let ranges = if by_range || dataflow.steps.iter().filter_map(|s| s.formula.as_ref()).any(|f| zd_core::ranges::names_a_range(&f.when)) {
        let owner = p.table.or_else(|| get(p.dataflow).ok().and_then(|o| zd_core::recipe::owner_of(&o.attributes)));
        match owner.and_then(|id| get(id).ok()) {
            Some(o) => match &o.body {
                Body::Table(t) => RunRanges { ranges: t.ranges.clone(), levels: zd_core::leaves::levels(t), defaults: zd_core::leaves::level_defaults(t) },
                _ => RunRanges::default(),
            },
            None => return Err(CommandError::Invalid(format!("{} names a range, and {name} runs into no table that has ranges", if by_range { "a parameter row" } else { "a step" }))),
        }
    } else {
        RunRanges::default()
    };
    // A step naming a range its table hasn't is refused, never run on nothing.
    for step in &dataflow.steps {
        if let Some(f) = &step.formula {
            zd_core::ranges::check(&ranges.ranges, &f.when, None).map_err(|e| CommandError::Invalid(format!("{name}'s step {}: {e}", step.step)))?;
        }
    }
    let mut audit_add_ons = Vec::new();
    let mut step_from = BTreeMap::new();
    let dataflow: Arc<Dataflow> = if add_on_ids.is_empty() {
        dataflow.clone()
    } else {
        let mut add_ons: Vec<(String, Arc<Dataflow>)> = Vec::new();
        for &id in &add_on_ids {
            let object = get(id)?;
            let Body::Dataflow(a) = &object.body else {
                return Err(CommandError::WrongKind { id, expected: ObjectKind::Dataflow, found: object.kind() });
            };
            audit_add_ons.push(format!("{} r{}", object.name, object.revision));
            for s in &a.steps {
                step_from.insert(s.step.clone(), id);
            }
            add_ons.push((object.name.clone(), a.clone()));
        }
        let pairs: Vec<(&str, &Dataflow)> = add_ons.iter().map(|(n, d)| (n.as_str(), d.as_ref())).collect();
        Arc::new(dataflow.with_add_ons(&pairs).map_err(CommandError::Invalid)?)
    };
    // A table's own sources (Table setup plan, decision 3): where a field comes from, in place of the dataflow's.
    let dataflow: Arc<Dataflow> = if p.sources.is_empty() {
        dataflow
    } else {
        let mut d = (*dataflow).clone();
        for (field, source) in &p.sources {
            if let Some(f) = d.fields.iter_mut().find(|f| f.field.name == *field) {
                f.source = source.clone();
            } else if let Some(w) = d.words.iter_mut().find(|w| w.name == *field) {
                w.source = source.clone();
            } else {
                return Err(CommandError::Invalid(format!("the setup says where {field} comes from, and {name} has no field {field}")));
            }
        }
        Arc::new(d)
    };
    let dataflow = &dataflow;
    dataflow.check().map_err(CommandError::Invalid)?;
    let fields = Arc::new(dataflow.engine_fields().map_err(CommandError::Invalid)?);
    let mut tables = Vec::new();
    let mut audit_tables: Vec<String> = Vec::new();
    let mut table_words: Vec<String> = Vec::new();
    if let Some(own) = &p.parameters {
        own.check().map_err(|e| CommandError::Invalid(format!("the step's parameter rows: {e}")))?;
        tables.push(Arc::new(own.clone()));
        audit_tables.push("the run's own rows".into());
        table_words.push("the run's own rows".into());
    }
    for &id in &dataflow.parameters {
        let object = get(id)?;
        audit_tables.push(format!("{} r{}", object.name, object.revision));
        table_words.push(format!("{} r{}", object.name, object.revision));
        let Body::ParameterTable(table) = &object.body else {
            return Err(CommandError::WrongKind { id, expected: ObjectKind::ParameterTable, found: object.kind() });
        };
        tables.push(table.clone());
    }
    // A table read in place of the blocks (decision 12 of 0099): its rows as pieces.
    let from_table = match &p.input {
        Some(input) => Some(pieces_of_table(get, input)?),
        None => None,
    };
    let named_rows = table_words.iter().map(String::as_str).zip(tables.iter().map(|t| t.as_ref()));
    crate::row_units::check_ranges(&ranges.ranges, named_rows).map_err(CommandError::Invalid)?;
    let horizons: Vec<String> = match p.model {
        None if p.stack.iter().all(|h| h.trim().is_empty()) && from_table.is_some() => {
            let input = p.input.as_ref().expect("with from_table");
            horizons_by_order(&from_table.as_ref().expect("given").0, input).unwrap_or_default()
        }
        Some(id) => {
            let object = get(id)?;
            let Body::SeamModel(model) = &object.body else {
                return Err(CommandError::WrongKind { id, expected: ObjectKind::SeamModel, found: object.kind() });
            };
            horizon_order(model).into_iter().map(|(h, _)| h).collect()
        }
        None => p.stack.iter().map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).collect(),
    };
    if horizons.is_empty() {
        return Err(CommandError::Invalid("no stack order: give the seam model, or the horizons top down".into()));
    }
    let built_in: Vec<&str> = STEPS.iter().map(|(n, _)| *n).collect();
    let table_refs: Vec<&ParameterTable> = tables.iter().map(|t| t.as_ref()).collect();
    let mut declared = formulas::declared(&fields, &table_refs);
    formulas::declare_words(&mut declared, &dataflow.words);
    declared.libraries = super::super::libraries_of(&|id| get(id).ok(), &dataflow.scripts).map_err(CommandError::Invalid)?;
    // The tables its scripts look up by name (Schedule quantities plan, decision 1): read by id, so the run records them.
    let named = super::super::lookups_by_id(&|id| get(id).ok(), &dataflow.lookups, &dataflow.lookup_names).map_err(CommandError::Invalid)?;
    for &id in &dataflow.lookups {
        let object = get(id)?;
        audit_tables.push(format!("{} r{} (looked up)", object.name, object.revision));
    }
    declared.lookups = Arc::new(zd_script::Lookups { own: tables.clone(), named, ..Default::default() });
    let mut failing: Vec<String> = Vec::new();
    let mut compiled: BTreeMap<usize, Arc<zd_script::Formula>> =
        formulas::check_formula_steps_flagging(dataflow, &built_in, &declared, flagging.then_some(&mut failing)).map_err(CommandError::Invalid)?.into_iter().map(|(i, f)| (i, Arc::new(f))).collect();
    let mut allocations: BTreeMap<usize, Arc<zd_script::Allocation>> =
        formulas::check_allocation_steps(dataflow, &built_in, &declared).map_err(CommandError::Invalid)?.into_iter().map(|(i, a)| (i, Arc::new(a))).collect();
    let mut steps = Vec::new();
    let table_steps = super::super::check_table_steps(dataflow, &built_in, &declared.libraries).map_err(CommandError::Invalid)?;
    for (i, s) in dataflow.steps.iter().enumerate().filter(|(_, s)| s.on && s.table.is_none()) {
        if let Some(f) = compiled.remove(&i) {
            steps.push((s.step.clone(), StepRun::Formula(f), s.clone()));
            continue;
        }
        if let Some(a) = allocations.remove(&i) {
            steps.push((s.step.clone(), StepRun::Allocation(a), s.clone()));
            continue;
        }
        let Some(f) = step_fn(&s.step) else {
            return Err(CommandError::Invalid(format!("the dataflow names a step {}, which this build doesn't have; it has {}", s.step, built_in.join(", "))));
        };
        steps.push((s.step.clone(), StepRun::BuiltIn(f), s.clone()));
    }
    let split = dataflow.column_levels();
    let upper: Vec<String> = dataflow.levels[..split].iter().map(|l| l.attribute.clone()).collect();
    let lower: Vec<String> = dataflow.levels[split..].iter().map(|l| l.attribute.clone()).collect();
    let mut columns: BTreeMap<ColumnKey, Vec<Arc<Object>>> = BTreeMap::new();
    let mut unplaced = Vec::new();
    let (blocks, imported, imported_from): (Vec<Arc<Object>>, HashMap<ObjectId, ImportedPiece>, Option<String>) = match from_table {
        Some((pieces, imported, from)) => {
            // Refused before it runs (decision 12): a piece with no material, or a horizon the stack hasn't.
            let mut missing: Vec<String> = Vec::new();
            for o in &pieces {
                let h = attribute_ci(&o.attributes, "horizon").map(attribute_word).unwrap_or_default();
                if !horizons.iter().any(|k| k.eq_ignore_ascii_case(&h)) && !missing.contains(&h) {
                    missing.push(h);
                }
                if attribute_ci(&o.attributes, "material").map(attribute_word).unwrap_or_default().is_empty() {
                    return Err(CommandError::Invalid(format!("{} has no material: map the column that says coal or waste to material", o.name)));
                }
            }
            if !missing.is_empty() {
                let named: Vec<String> = missing.iter().map(|h| if h.is_empty() { "(none)".to_string() } else { h.clone() }).collect();
                return Err(CommandError::Invalid(format!("{from}'s horizons {} aren't in the stack ({}): map the horizon column, or give the stack", named.join(", "), horizons.join(", "))));
            }
            (pieces, imported, Some(from))
        }
        None => {
            let mut blocks = Vec::with_capacity(p.blocks.len());
            for &id in &p.blocks {
                let object = get(id)?;
                if !matches!(object.body, Body::Solid(_)) {
                    return Err(CommandError::WrongKind { id, expected: ObjectKind::Solid, found: object.kind() });
                }
                blocks.push(object);
            }
            (blocks, HashMap::new(), None)
        }
    };
    // Each block carries the ranges it's in, where a parameter's row names one (0157), for every lookup made for it.
    let blocks: Vec<Arc<Object>> = match by_range {
        false => blocks,
        true => {
            let held = ranges.view();
            blocks.into_iter().map(|o| Arc::new(Object { attributes: held.carrying(&o.attributes), ..(*o).clone() })).collect()
        }
    };
    'blocks: for object in blocks {
        let word = |key: &str| attribute_ci(&object.attributes, key).map(attribute_word).filter(|w| !w.is_empty());
        let mut path = Vec::with_capacity(split);
        for level in &dataflow.levels[..split] {
            match word(&level.attribute).or_else(|| level.default.clone()) {
                Some(v) => path.push(v),
                None => {
                    unplaced.push((object.name.clone(), level.attribute.clone()));
                    continue 'blocks;
                }
            }
        }
        let case = word("case").unwrap_or_else(|| BASE.to_string());
        columns.entry(ColumnKey { case, path }).or_default().push(object);
    }
    let audit_tables = audit_tables.join("; ");
    let audit_dataflow = format!("{name} as edited");
    let mut prepared = Prepared { name: name.to_string(), ranges, failing, dataflow: dataflow.clone(), fields, tables, table_words, neighbours: HashMap::new(), horizons, steps, table_steps, declared, upper, lower, columns, unplaced, audit_dataflow, audit_tables, audit_add_ons, step_from, imported, imported_from };
    if prepared.steps.iter().any(|(_, s, _)| matches!(s, StepRun::Allocation(_))) {
        prepared.neighbours = neighbours_of(&prepared);
    }
    Ok(prepared)
}

/// A value from the parameter tables, read in order.
pub(super) fn parameter(tables: &[Arc<ParameterTable>], attributes: &Attributes, column: &str) -> Option<f64> {
    let refs: Vec<&ParameterTable> = tables.iter().map(|t| t.as_ref()).collect();
    ParameterTable::lookup_in(&refs, attributes, column).and_then(|f| match f.value {
        ParamValue::Number(n) => Some(*n),
        ParamValue::Text(t) => t.trim().parse().ok(),
    })
}

/// A unit's words as the table's words columns under `folder` (`ROM\Waste\process`), a word field each it has a word
/// for (Waste allocation plan, decision 2).
/// A word field named with a folder is a schedule field (decision 5), written as `Scheduled\<its name>` beside the unit's
/// Scheduled pieces and nowhere else.
pub(super) fn word_texts(u: &Unit, folder: &str) -> Vec<(String, String)> {
    u.words
        .iter()
        .filter(|(_, w)| !w.is_empty())
        .filter_map(|(field, word)| match zd_core::is_schedule_field(field) {
            false => Some((format!("{folder}\\{field}"), word.clone())),
            true if folder.starts_with("Scheduled\\") => Some((format!("Scheduled\\{field}"), word.clone())),
            true => None,
        })
        .collect()
}

/// A block's words as it becomes a unit (Waste allocation plan, decision 2): from its attribute (else the parameter
/// tables' column of the field's name), from a parameter column, or none for one a step works out.
pub(super) fn block_words(prepared: &Prepared, object: &Object) -> BTreeMap<String, String> {
    let refs: Vec<&ParameterTable> = prepared.tables.iter().map(|t| t.as_ref()).collect();
    let param = |column: &str| {
        ParameterTable::lookup_in(&refs, &object.attributes, column).map(|f| match f.value {
            ParamValue::Number(n) => format!("{n}"),
            ParamValue::Text(t) => t.trim().to_string(),
        })
    };
    prepared
        .dataflow
        .words
        .iter()
        .filter_map(|w| {
            let word = match &w.source {
                FieldSource::Attribute { attribute } => attribute_ci(&object.attributes, attribute).map(attribute_word).filter(|a| !a.is_empty()).or_else(|| param(&w.name)),
                FieldSource::Parameter { column } => param(column),
                _ => None,
            }?;
            (!word.is_empty()).then(|| (w.name.clone(), word))
        })
        .collect()
}

/// The bench a block is, from what the bench cut wrote (decision 0071): its label and floor, the ground below the levels
/// at minus infinity.
pub(super) fn bench_of(object: &Object) -> Result<Option<Bench>, String> {
    let Some(value) = attribute_ci(&object.attributes, "bench") else { return Ok(None) };
    let label = attribute_word(value);
    let floor = match attribute_ci(&object.attributes, "bench_floor") {
        Some(AttrValue::Number(f)) => *f,
        _ if label.starts_with("below") => f64::NEG_INFINITY,
        _ => return Err(format!("{} has a bench, {label}, but no bench_floor to put it in order", object.name)),
    };
    Ok(Some(Bench::new(&label, floor)))
}

/// A block as a unit: its stack place, labels, bench and a value a field.
pub(super) fn unit_of(prepared: &Prepared, object: &Object) -> Result<(u32, Labels, Option<Bench>, Vec<f64>), String> {
    // Its volume and plan area: the solid's own, or a table row's columns (decision 12 of 0099).
    let (volume, area, thickness) = match (&object.body, prepared.imported.get(&object.id)) {
        (Body::Solid(solid), _) => (solid.volume(), plan_area(solid.mesh()), None),
        (_, Some(piece)) => {
            let area = piece.area.or_else(|| piece.thickness.filter(|t| *t > 0.0).map(|t| piece.volume / t)).unwrap_or(f64::NAN);
            (piece.volume, area, piece.thickness)
        }
        _ => unreachable!("blocks are solids or a table's rows"),
    };
    let word = |key: &str| attribute_ci(&object.attributes, key).map(attribute_word).unwrap_or_default();
    let horizon = word("horizon");
    let stack = prepared
        .horizons
        .iter()
        .position(|h| h.eq_ignore_ascii_case(&horizon))
        .ok_or_else(|| format!("{}: its horizon '{horizon}' isn't in the stack ({})", object.name, prepared.horizons.join(", ")))?;
    let material = word("material");
    if material.is_empty() {
        return Err(format!("{} has no material", object.name));
    }
    let mut values = Vec::with_capacity(prepared.dataflow.fields.len());
    for f in &prepared.dataflow.fields {
        let summed = f.field.rule == FieldRule::AddsUp;
        let value = match &f.source {
            FieldSource::Volume => volume,
            FieldSource::PlanArea => area,
            FieldSource::Thickness => match thickness {
                Some(t) => t,
                None if area > 0.0 => volume / area,
                None => 0.0,
            },
            FieldSource::Attribute { attribute } => match attribute_ci(&object.attributes, attribute) {
                Some(AttrValue::Number(n)) => *n,
                _ => parameter(&prepared.tables, &object.attributes, &f.field.name).unwrap_or(f64::NAN),
            },
            // A setting no row gives is missing here; a step that needs it stops the block (0072, decision 3).
            FieldSource::Parameter { column } => parameter(&prepared.tables, &object.attributes, column).unwrap_or(f64::NAN),
            FieldSource::Worked => {
                if summed {
                    0.0
                } else {
                    f64::NAN
                }
            }
        };
        values.push(value);
    }
    // The volume of record, as the blocks carry it: none stops the block.
    if let Some(v) = prepared.dataflow.fields.iter().position(|f| f.field.kind == FieldKind::Volume)
        && !values[v].is_finite()
    {
        return Err(format!("{} has no {}: measure the blocks (solid.measure) or read the volume from the solid", object.name, prepared.dataflow.fields[v].field.name));
    }
    Ok((stack as u32, Labels::new(&material, &word("seam")), bench_of(object)?, values))
}
