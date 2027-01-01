//! A table's levels and fields set by hand (decision 0111, workstream 1, the Build Plan's "Nodes and fields plan"):
//! `table.levels` keeps its levels and their positions in order, `table.fields` sets a field's rule, basis or unit,
//! and `table.fraction_set` adds a fraction set's columns. Each writes the table's next revision, undone as one.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Basis, Body, Change, FieldRule, FractionSet, ObjectId, ObjectKind, Table, TableLevel};

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

fn table_of<'a>(inputs: &'a Inputs<'_>, id: ObjectId) -> Result<(&'a zd_core::Object, &'a Table), CommandError> {
    let object = inputs.object(id)?;
    match &object.body {
        Body::Table(t) => Ok((object, t)),
        _ => Err(CommandError::WrongKind { id, expected: ObjectKind::Table, found: object.kind() }),
    }
}

fn revised(object: &zd_core::Object, table: Table) -> Change {
    Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(Arc::new(table))) }
}

/// `table.levels`: the table's levels, top down, its structure, with each level's positions in order (decision 1); a level
/// the table has no column for gets one, empty (decision 0118).
pub struct SetTableLevels;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetTableLevelsParams {
    pub table: ObjectId,
    pub levels: Vec<TableLevel>,
}

impl Command for SetTableLevels {
    type Params = SetTableLevelsParams;
    const NAME: &'static str = "table.levels";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Set a table's levels, top down, and each level's positions in order (strips 1 to 10, benches top down, a site's own order)",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("levels", FieldType::Text, "The levels, top down: each {name, positions, fixed, default, seam}; a word not listed is added at the end in order, a seam where the blocks have it, a default word kept unless given. `seam` true marks the level a block's rows stack under, needed where it isn't named Seam or Horizon; kept unless given")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its levels kept")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        if p.levels.is_empty() {
            return Err(CommandError::Invalid("a table needs a level at least".into()));
        }
        let mut next = table.clone();
        // A level's default word (decision 0129, workstream 3): as it was unless given, none where given blank.
        let mut levels = p.levels.clone();
        // Which is the seam, the same (0159), till another is marked.
        let marked = levels.iter().any(|l| l.seam == Some(true));
        for level in &mut levels {
            let was = table.levels.iter().find(|k| k.name.eq_ignore_ascii_case(level.name.trim()));
            level.seam = level.seam.or_else(|| was.and_then(|k| k.seam).filter(|_| !marked));
            let name = was.map_or_else(|| level.name.trim().to_string(), |k| k.name.clone());
            level.default = super::table_schema::level_default(table, &name, level.default.as_deref()).map_err(CommandError::Invalid)?;
        }
        let set = next.set_levels(levels).map_err(CommandError::Invalid)?;
        let added = set.added;
        let names: Vec<String> = next.levels.iter().map(|l| l.name.clone()).collect();
        let mut said = format!("{}'s levels: {}", object.name, names.join(" › "));
        if !set.made.is_empty() {
            let rows = next.rows();
            said.push_str(&format!(
                "; {} new, empty in {rows} row{}, filled by an input that brings {} by name",
                set.made.join(", "),
                if rows == 1 { "" } else { "s" },
                if set.made.len() == 1 { "it" } else { "them" }
            ));
        }
        if !added.is_empty() {
            said.push_str(&format!("; {} position{} not listed added in order", added.len(), if added.len() == 1 { "" } else { "s" }));
        }
        if let Some(s) = next.seam_level().filter(|&i| next.levels[i].seam == Some(true)) {
            said.push_str(&format!("; {} is the seam", next.levels[s].name));
        }
        let fixed: Vec<String> = next.levels.iter().filter(|l| l.fixed).map(|l| format!("{} ({})", l.name, l.positions.len())).collect();
        if !fixed.is_empty() {
            said.push_str(&format!("; fixed: {}", fixed.join(", ")));
        }
        if let Some(off) = next.off_lists_said() {
            said.push_str(&format!("; rows off a fixed list, kept as they are: {off}"));
        }
        Ok(Outcome::new(vec![revised(object, next)]).message(said))
    }
}

/// One field's settings to change; what's left out stays as it is.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldSettings {
    /// The field's full name, folders and all (`Insitu\Coal\ash`), or a calculated column's.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<FieldRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    /// Takes its basis off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_basis: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// `table.fields`: a field's rule, basis or unit (decisions 3 to 5). A weight that can't be one is refused, named.
pub struct SetTableFields;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetTableFieldsParams {
    pub table: ObjectId,
    pub fields: Vec<FieldSettings>,
}

impl Command for SetTableFields {
    type Params = SetTableFieldsParams;
    const NAME: &'static str = "table.fields";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Set how a table's fields split and add (adds up, weighted by, same for all of it, worked out again, approximate), their basis and unit",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![Field::new("fields", FieldType::Text, "Each {name, rule, basis, no_basis, unit}; what's left out stays as it is")],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, its fields set")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        if p.fields.is_empty() {
            return Err(CommandError::Invalid("no field to set".into()));
        }
        let mut next = table.clone();
        for f in &p.fields {
            if f.basis.is_some() && f.no_basis {
                return Err(CommandError::Invalid(format!("{} can't take a basis and have none", f.name)));
            }
            if let Some(c) = next.columns.iter_mut().find(|c| c.name == f.name) {
                if let Some(r) = &f.rule {
                    if matches!(c.values, zd_core::ColumnValues::Text(_)) {
                        return Err(CommandError::Invalid(format!("{} holds words: only numbers split and add", f.name)));
                    }
                    if *r == FieldRule::FromInputs {
                        return Err(CommandError::Invalid(format!("{} has no formula to work out again: only a calculated column does", f.name)));
                    }
                    c.rule = Some(r.clone());
                }
                if let Some(b) = f.basis {
                    c.basis = Some(b);
                }
                if f.no_basis {
                    c.basis = None;
                }
                if let Some(u) = &f.unit {
                    c.unit = u.trim().to_string();
                }
            } else if let Some(c) = next.calculated.iter_mut().find(|c| c.name == f.name) {
                if f.basis.is_some() || f.no_basis {
                    return Err(CommandError::Invalid(format!("{} is a calculated column: its basis is its inputs'", f.name)));
                }
                if let Some(r) = &f.rule {
                    c.rule = r.clone();
                }
                if let Some(u) = &f.unit {
                    c.unit = u.trim().to_string();
                }
            } else {
                return Err(CommandError::Invalid(format!("{} has no field {}", object.name, f.name)));
            }
        }
        next.check_rules().map_err(CommandError::Invalid)?;
        let n = p.fields.len();
        Ok(Outcome::new(vec![revised(object, next)]).message(format!("{}: {n} field{} set", object.name, if n == 1 { "" } else { "s" })))
    }
}

/// `table.fraction_set`: a fraction set's columns added to a table, empty, for washability (decision 6).
pub struct AddFractionSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddFractionSetParams {
    pub table: ObjectId,
    pub set: FractionSet,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    /// The row dataflow that writes its columns (0135): the set is kept and its columns left to it. One already on the
    /// table, of the same cuts and with nothing in it, is taken over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_by: Option<ObjectId>,
}

impl Command for AddFractionSet {
    type Params = AddFractionSetParams;
    const NAME: &'static str = "table.fraction_set";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Add a fraction set to a table: tonnes and qualities at each density fraction (F1.30 … S2.00), empty until filled",
            inputs: vec![Field::object("table", ObjectKind::Table, "The table")],
            params: vec![
                Field::new("set", FieldType::Text, "The set: {name, cuts (densities, lightest first), qualities}"),
                Field::new("basis", FieldType::Text, "The basis its tonnes and qualities are on"),
                Field::object("filled_by", ObjectKind::Dataflow, "The row dataflow that writes its columns; none, they're added empty"),
            ],
            outputs: vec![Field::object("table", ObjectKind::Table, "The table, the set's columns added")],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let (object, table) = table_of(inputs, p.table)?;
        let mut next = table.clone();
        let fractions = p.set.fractions().len();
        if let Some(flow) = p.filled_by {
            let by = inputs.object(flow)?;
            if !matches!(&by.body, Body::Dataflow(d) if d.rows) {
                return Err(CommandError::Invalid(format!("{} isn't a row dataflow, so it can't fill a fraction set", by.name)));
            }
            next.keep_fraction_set(p.set.clone()).map_err(CommandError::Invalid)?;
            return Ok(Outcome::new(vec![revised(object, next)]).message(format!("{}: fraction set {}, {fractions} fractions from {} to {}, filled by {} when it's run", object.name, p.set.name, p.set.fractions()[0], p.set.fractions()[fractions - 1], by.name)));
        }
        next.add_fraction_set(p.set.clone(), p.basis).map_err(CommandError::Invalid)?;
        Ok(Outcome::new(vec![revised(object, next)]).message(format!("{}: fraction set {} added, {fractions} fractions from {} to {}", object.name, p.set.name, p.set.fractions()[0], p.set.fractions()[fractions - 1])))
    }
}
