//! A template's structure (`docs/decisions/0160-a-template-holds-the-table-s-structure.md`): the levels and fields of the table it was
//! saved from and what its run reads, so an empty table is built from it and a new pit's blocks are matched to it. The table keeps
//! the template's names, so its dataflow, formulas and scenarios read them as they're written; what a pit's own solids call each
//! level is put on the table's copies of them as they're taken in, and what its seam model calls a quality is a source on its step.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use zd_core::recipe::{LibraryFlow, NamedTable, ReservesHeld, RowsHeld, Template};
use zd_core::{
    Attributes, Body, ColumnValues, DataflowField, FieldSource, INPUT_COLUMN, InterrogateStep, Object, ObjectId, ObjectKind, Project, RunStep, Table, TableColumn, TableIn, TableLevel, attribute_ci,
};

use super::recipe::{flow_of, owner_ranges, unique_name};
use super::template::base_name;

/// What a run reads off a block beside its levels and its dataflow's fields: whether it's coal, and its place in the stack.
pub(super) const BLOCK_WORDS: [&str; 2] = ["material", "horizon"];

/// The columns that say where a row came from, which reading blocks or a file makes.
const ROW_COLUMNS: [&str; 3] = [INPUT_COLUMN, "name", "case"];

fn no_rows(c: &TableColumn) -> TableColumn {
    let values = match c.values {
        ColumnValues::Number(_) => ColumnValues::Number(Vec::new()),
        ColumnValues::Text(_) => ColumnValues::Text(Vec::new()),
    };
    TableColumn { values, ..c.clone() }
}

fn named_table(project: &Project, id: ObjectId, reader: &[zd_core::Range]) -> Option<NamedTable> {
    let o = project.object(id)?;
    let Body::ParameterTable(t) = &o.body else { return None };
    let ranges = if zd_core::recipe::owner_of(&o.attributes).is_some() { owner_ranges(project, o) } else { reader };
    Some(NamedTable { id: Some(id), name: base_name(&o.name).to_string(), table: t.with_range_names(ranges) })
}

/// A table's structure put into its template, and what of it isn't kept.
pub(super) fn hold(project: &Project, t: &Table, out: &mut Template, left: &mut Vec<String>) -> Result<(), String> {
    out.levels = t.levels.iter().map(|l| TableLevel { positions: if l.fixed { l.positions.clone() } else { Vec::new() }, ..l.clone() }).collect();
    if let Some(r) = t.reserves_step() {
        out.reserves = ReservesHeld { sources: r.sources.clone(), parameters: r.parameters.as_ref().map(|p| p.with_range_names(&t.ranges)), stack: r.stack.clone() };
    }
    let mut renamed: BTreeMap<String, String> = BTreeMap::new();
    for step in &t.steps {
        match step {
            RunStep::Interrogate(i) if out.interrogate.iter().all(|h| h.model == i.model) => out.interrogate.push(i.clone()),
            RunStep::Interrogate(_) => left.push("its Interrogate step on a second seam model".into()),
            RunStep::Rows(r) => {
                let flow = flow_of(project, r.dataflow)?;
                // What it writes is named for it, and its own copy's name has its table's in it.
                let called = project.object(r.dataflow).map(|o| o.name.clone()).unwrap_or_default();
                renamed.extend(renames(&flow, &called, &flow.name));
                let tables = r.tables.as_ref().map(|ids| ids.iter().filter_map(|id| named_table(project, *id, &t.ranges)).collect());
                out.rows.push(RowsHeld { flow, called, tables, range: zd_core::ranges::to_names(&t.ranges, &r.range) });
            }
            RunStep::Script(_) => left.push("a script among its steps".into()),
            RunStep::Reserves(_) => {}
        }
    }
    out.fields = t
        .columns
        .iter()
        .filter(|c| !t.is_level(&c.name) && !ROW_COLUMNS.iter().any(|n| n.eq_ignore_ascii_case(&c.name)))
        .map(no_rows)
        .collect();
    out.fraction_sets = t.fraction_sets.clone();
    Ok(())
}

/// The columns a row dataflow writes that are named for it, by what it was called to what it's called.
pub(super) fn renames(flow: &LibraryFlow, was: &str, now: &str) -> Vec<(String, String)> {
    if was == now {
        return Vec::new();
    }
    let (a, b) = (flow.dataflow.row_columns(was), flow.dataflow.row_columns(now));
    a.into_iter().zip(b).map(|((_, a), (_, b))| (a, b)).filter(|(a, b)| a != b).collect()
}

/// Why a table can't be built from a template: it has its rows or its dataflow already.
pub(super) fn has_its_own(name: &str, t: &Table) -> Option<String> {
    if t.reserves_step().is_some() {
        return Some(format!("{name} has its dataflow and fields already"));
    }
    let other = t.inputs.iter().find(|i| !matches!(i, TableIn::Solids(_)))?;
    Some(format!("{name}'s rows come from {}, not solids", other.label()))
}

/// Whether a template's levels and fields can be laid down on a table: one with no rows of its own, or only its solids'.
pub(super) fn takes_structure(t: &Table, template: &Template) -> bool {
    !template.levels.is_empty() && has_its_own("", t).is_none() && (t.solids_in().is_some() || t.rows() == 0)
}

/// A table with the template's levels and fields: its own levels kept where it has them, its own fields beside the template's.
/// The rows its solids gave go where a dataflow is to make them.
pub(super) fn built(t: &Table, template: &Template, names: &BTreeMap<String, String>) -> Result<Table, String> {
    let mut next = if template.flow.is_some() { super::reserves_run::without_solid_rows(t).0.into_owned() } else { t.clone() };
    if next.levels.is_empty() {
        next.set_levels(template.levels.clone())?;
    }
    let rows = next.rows();
    for f in &template.fields {
        let name = names.get(&f.name).unwrap_or(&f.name);
        if next.columns.iter().any(|c| c.name.eq_ignore_ascii_case(name)) || next.calculated.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
            continue;
        }
        let values = match f.values {
            ColumnValues::Number(_) => ColumnValues::Number(vec![None; rows]),
            ColumnValues::Text(_) => ColumnValues::Text(vec![None; rows]),
        };
        next.columns.push(TableColumn { name: name.clone(), values, ..f.clone() });
    }
    for s in &template.fraction_sets {
        if !next.fraction_sets.iter().any(|h| h.name.eq_ignore_ascii_case(&s.name)) {
            next.fraction_sets.push(s.clone());
        }
    }
    Ok(next)
}

/// What each row dataflow of a template is to be called here, none of them a name the project has, and the fields that go by it.
pub(super) fn row_names(project: &Project, template: &Template, chosen: &mut BTreeSet<String>) -> (Vec<String>, BTreeMap<String, String>) {
    let mut fields = BTreeMap::new();
    let mut names = Vec::new();
    for r in &template.rows {
        let name = unique_name(project, ObjectKind::Dataflow, &r.flow.name, chosen);
        fields.extend(renames(&r.flow, &r.called, &name));
        names.push(name);
    }
    (names, fields)
}

/// The dataflow's fields read off a block, each by the attribute that gives it.
fn attribute_fields<'a>(flow: &'a LibraryFlow, sources: &'a BTreeMap<String, FieldSource>) -> Vec<(&'a str, &'a str, bool)> {
    let of = |name: &'a str, source: &'a FieldSource, words: bool| match sources.get(name).unwrap_or(source) {
        FieldSource::Attribute { attribute } => Some((name, attribute.as_str(), words)),
        _ => None,
    };
    let mut out = Vec::new();
    for d in std::iter::once(&flow.dataflow).chain(flow.add_ons.iter().map(|a| &a.dataflow)) {
        out.extend(d.fields.iter().filter_map(|DataflowField { field, source }| of(&field.name, source, false)));
        out.extend(d.words.iter().filter_map(|w| of(&w.name, &w.source, true)));
    }
    out
}

/// A reserves step's sources and its Interrogate steps with what this pit calls each attribute the dataflow reads: refused where
/// one isn't an attribute any field of it reads.
pub(super) fn read_by_their_names(template: &Template, reads: &BTreeMap<String, String>) -> Result<(BTreeMap<String, FieldSource>, Vec<InterrogateStep>), String> {
    let mut sources = template.reserves.sources.clone();
    let mut interrogate = template.interrogate.clone();
    let Some(flow) = &template.flow else { return Ok((sources, interrogate)) };
    let fields = attribute_fields(flow, &template.reserves.sources);
    for (attribute, theirs) in reads {
        let theirs = theirs.trim();
        if theirs.is_empty() || theirs == attribute {
            continue;
        }
        let of: Vec<&str> = fields.iter().filter(|(_, a, _)| a.eq_ignore_ascii_case(attribute)).map(|(f, ..)| *f).collect();
        if of.is_empty() {
            let level = template.levels.iter().any(|l| l.name.eq_ignore_ascii_case(attribute)) || BLOCK_WORDS.iter().any(|w| w.eq_ignore_ascii_case(attribute));
            return Err(if level { format!("{attribute} is filled as its solids are taken in: say so there") } else { format!("no field of {} reads {attribute}", flow.name) });
        }
        for f in of {
            sources.insert(f.to_string(), FieldSource::Attribute { attribute: theirs.to_string() });
        }
        for step in &mut interrogate {
            let (Some(code), Some(new)) = (attribute.strip_prefix(step.prefix.as_str()), theirs.strip_prefix(step.prefix.as_str())) else { continue };
            step.variables.iter_mut().filter(|v| v.eq_ignore_ascii_case(code)).for_each(|v| *v = new.to_string());
            step.weights = std::mem::take(&mut step.weights)
                .into_iter()
                .map(|(k, by)| {
                    let to = |v: String| if v.eq_ignore_ascii_case(code) { new.to_string() } else { v };
                    (to(k), by.into_iter().map(to).collect())
                })
                .collect();
        }
    }
    Ok((sources, interrogate))
}

/// A block's attributes with what fills each level put under the level's own name, in place of one of that name.
pub(super) fn filled(attributes: &Attributes, picks: &BTreeMap<String, String>) -> Attributes {
    let mut out = attributes.clone();
    for (level, from) in picks {
        let Some(value) = attribute_ci(attributes, from).cloned() else { continue };
        let same: Vec<String> = out.iter().map(|(k, _)| k.to_string()).filter(|k| k != level && k.eq_ignore_ascii_case(level)).collect();
        same.iter().for_each(|k| _ = out.remove(k));
        out.insert(level.clone(), value);
    }
    out
}

/// What fills each level of a table from its solids, checked: each a level, or a word a run reads off a block, spelled as the
/// table has it, and filled by an attribute some of the solids have.
pub(super) fn checked_picks<'a>(name: &str, t: &Table, solids: impl Iterator<Item = &'a Object> + Clone, picks: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for (level, from) in picks {
        let from = from.trim();
        let own = t.levels.iter().map(|l| l.name.as_str()).chain(BLOCK_WORDS).find(|n| n.eq_ignore_ascii_case(level));
        let level = own.ok_or_else(|| format!("{name} has no level {level}"))?;
        if from.is_empty() || from == level {
            continue;
        }
        if !solids.clone().any(|o| attribute_ci(&o.attributes, from).is_some()) {
            return Err(format!("none of the solids has {from}, to fill {level}"));
        }
        out.insert(level.to_string(), from.to_string());
    }
    Ok(out)
}

/// Something a template reads off a pit's blocks, and what of theirs gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockRead {
    /// The template's own name for it.
    pub name: String,
    /// A level, or a word a run reads; rather than a field's attribute.
    pub level: bool,
    /// A level's default word, where a block with none is placed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    pub words: bool,
    /// The dataflow's fields that read it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
    /// What gives it here: as asked, else of its own name.
    pub from: Option<String>,
    /// The seam model gives it as the blocks are interrogated, so none has it yet.
    pub interrogated: bool,
    /// Measured off each solid as the table runs, as none has a volume yet (0161).
    pub measured: bool,
    /// How many of the blocks have it.
    pub blocks: usize,
}

/// What a template reads off a pit's blocks, and what those blocks have to give.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BlockReads {
    pub blocks: usize,
    pub reads: Vec<BlockRead>,
    /// The attributes the blocks have, and what interrogating them by the seam model would write.
    pub attributes: Vec<String>,
    pub variables: Vec<String>,
    /// Whether it interrogates them on a seam model.
    pub interrogates: bool,
    /// Whether it wants a seam model: it interrogates, or has no stack of its own to order a column by.
    pub wants_model: bool,
}

/// Each thing a template reads off blocks, matched to these solids and this seam model: as `asked`, else by name.
pub(super) fn block_reads(project: &Project, template: &Template, solids: &[ObjectId], model: Option<ObjectId>, asked: &BTreeMap<String, String>) -> Result<BlockReads, String> {
    let solids: Vec<&Object> = solids.iter().filter_map(|id| project.object(*id)).filter(|o| matches!(o.body, Body::Solid(_))).map(|o| o.as_ref()).collect();
    let mut have: BTreeMap<String, usize> = BTreeMap::new();
    for o in &solids {
        for (k, _) in o.attributes.iter() {
            *have.entry(k.to_string()).or_default() += 1;
        }
    }
    let mut variables = BTreeSet::new();
    let interrogates = !template.interrogate.is_empty();
    if let (Some(id), true) = (model, interrogates) {
        let Some(Body::SeamModel(m)) = project.object(id).map(|o| &o.body) else { return Err("that isn't a seam model".into()) };
        let prefix = &template.interrogate[0].prefix;
        variables.extend(m.horizons.iter().flat_map(|h| h.grids.keys()).map(|code| format!("{prefix}{code}")));
    }
    let find = |name: &str| {
        let wanted = asked.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str()).filter(|v| !v.trim().is_empty());
        let all = || have.keys().chain(&variables);
        match wanted {
            Some(w) => all().find(|k| k.as_str() == w),
            None => all().find(|k| k.as_str() == name).or_else(|| all().find(|k| k.eq_ignore_ascii_case(name))),
        }
        .cloned()
    };
    let read = |name: &str, level: bool, default: Option<String>, words: bool, fields: Vec<String>| {
        let from = find(name);
        let blocks = from.as_ref().and_then(|f| have.get(f)).copied().unwrap_or(0);
        BlockRead { name: name.to_string(), level, default, words, fields, interrogated: blocks == 0 && from.as_ref().is_some_and(|f| variables.contains(f)), measured: false, from, blocks }
    };
    let mut reads: Vec<BlockRead> = template.levels.iter().map(|l| read(&l.name, true, l.default.clone(), true, Vec::new())).collect();
    if let Some(flow) = &template.flow {
        for w in BLOCK_WORDS {
            if !reads.iter().any(|r| r.name.eq_ignore_ascii_case(w)) {
                reads.push(read(w, true, None, true, Vec::new()));
            }
        }
        let mut by: Vec<(&str, bool, Vec<String>)> = Vec::new();
        for (field, attribute, words) in attribute_fields(flow, &template.reserves.sources) {
            match by.iter_mut().find(|(a, ..)| a.eq_ignore_ascii_case(attribute)) {
                Some((.., fields)) => fields.push(field.to_string()),
                None => by.push((attribute, words, vec![field.to_string()])),
            }
        }
        for (attribute, words, fields) in by {
            if !reads.iter().any(|r| r.name.eq_ignore_ascii_case(attribute)) {
                reads.push(read(attribute, false, None, words, fields));
            }
        }
    }
    // No volume on any block: the run measures them all, so each measure the dataflow reads comes from that.
    if reads.iter().any(|r| r.name.eq_ignore_ascii_case("volume") && r.from.is_none()) {
        for r in reads.iter_mut().filter(|r| !r.level && r.from.is_none()) {
            r.measured = super::MEASURES.iter().any(|m| m.eq_ignore_ascii_case(&r.name));
        }
    }
    Ok(BlockReads { blocks: solids.len(), reads, attributes: have.into_keys().collect(), variables: variables.into_iter().collect(), interrogates, wants_model: template.flow.is_some() && (interrogates || template.reserves.stack.is_empty()) })
}
