//! Values a person puts in a table (the Build Plan's "Tables and scripts plan", decisions 2 to 4,
//! `docs/decisions/0099-tables-and-scripts.md`): objects' attributes typed or pasted in the Tables tab's grid, and the
//! entered columns of a reserves table. Each is a command run, one undo; a number a run wrote is never typed over.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{AttrValue, Body, Change, ColumnValues, FieldRule, ObjectId, ObjectKind, Table, TableColumn};

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Note, Outcome};

/// A value typed in: a number, words, yes or no, or nothing (the value taken away).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Entry {
    Number(f64),
    Bool(bool),
    Text(String),
}

/// `object.set_attributes`: attributes set on objects, a cell at a time as the grid gives them, every object revised once
/// in one run. Its geometry, name and layer stay as they were; so does a solid's volume, the volume of record. A value of
/// nothing takes the attribute away.
pub struct SetAttributes;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetAttributesParams {
    pub cells: Vec<AttributeCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributeCell {
    pub object: ObjectId,
    pub attribute: String,
    #[serde(default)]
    pub value: Option<Entry>,
}

/// Attributes an object's own measures or the cut own: the grid shows them, but they're not typed over.
pub(crate) const NOT_TYPED: [&str; 5] = ["name", "layer", "kind", "volume", "tonnes"];

impl Command for SetAttributes {
    type Params = SetAttributesParams;
    const NAME: &'static str = "object.set_attributes";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Set attributes on objects, as typed or pasted in a table",
            inputs: vec![Field::new("cells", FieldType::Text, "Each object, attribute and value; no value takes the attribute away")],
            params: vec![],
            outputs: vec![],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        if p.cells.is_empty() {
            return Err(CommandError::Invalid("no attributes to set".into()));
        }
        // Every object once, its cells in the order given: the last value for an attribute wins.
        let mut by_object: BTreeMap<ObjectId, Vec<&AttributeCell>> = BTreeMap::new();
        for cell in &p.cells {
            let name = cell.attribute.trim();
            if name.is_empty() {
                return Err(CommandError::Invalid("an attribute needs a name".into()));
            }
            if NOT_TYPED.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                return Err(CommandError::Invalid(format!("{name} is the object's own, not an attribute to type: rename or measure it instead")));
            }
            by_object.entry(cell.object).or_default().push(cell);
        }
        let mut changes = Vec::new();
        let (mut set, mut taken) = (0usize, 0usize);
        for (id, cells) in &by_object {
            let object = inputs.object(*id)?;
            let mut attributes = object.attributes.clone();
            for cell in cells {
                let name = cell.attribute.trim().to_string();
                match &cell.value {
                    Some(Entry::Number(x)) if !x.is_finite() => return Err(CommandError::Invalid(format!("{}: {name} must be a number that's there", object.name))),
                    Some(Entry::Number(x)) => {
                        attributes.insert(name, AttrValue::Number(*x));
                        set += 1;
                    }
                    Some(Entry::Bool(b)) => {
                        attributes.insert(name, AttrValue::Bool(*b));
                        set += 1;
                    }
                    Some(Entry::Text(w)) if w.trim().is_empty() => {
                        taken += usize::from(attributes.remove(&name).is_some());
                    }
                    Some(Entry::Text(w)) => {
                        attributes.insert(name, AttrValue::Text(w.trim().to_string()));
                        set += 1;
                    }
                    None => taken += usize::from(attributes.remove(&name).is_some()),
                }
            }
            if attributes != object.attributes {
                changes.push(Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: Some(attributes), body: None });
            }
        }
        let objects = changes.len();
        let mut out = Outcome::new(changes);
        let mut said = format!("{set} value{} set", plural(set));
        if taken > 0 {
            said.push_str(&format!(", {taken} taken away"));
        }
        out.notes.push(Note::info(format!("{said} on {objects} object{}", plural(objects))));
        Ok(out)
    }
}

/// `table.enter`: values a person enters in a table's column (decision 2 of 0099), a column of their own, kept by each row's
/// key when its run runs again. A column that isn't there yet is made: numbers where every value given is one, else
/// words. A column a run wrote is refused: a reserve is changed through its inputs, never typed over (decision 3).
pub struct EnterInTable;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnterParams {
    pub table: ObjectId,
    pub column: String,
    /// A new column's unit (m3, t, %); a column that's there keeps its own.
    #[serde(default)]
    pub unit: String,
    /// A new column of words, whatever the values given; else numbers where every value given is one.
    #[serde(default)]
    pub words: bool,
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableCell {
    pub row: usize,
    #[serde(default)]
    pub value: Option<Entry>,
}

impl Command for EnterInTable {
    type Params = EnterParams;
    const NAME: &'static str = "table.enter";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Enter values in a table's own column, kept when its run runs again",
            inputs: vec![Field::new("table", FieldType::Text, "Id of a results table")],
            params: vec![
                Field::new("column", FieldType::Text, "The entered column, made if it isn't there"),
                Field::new("unit", FieldType::Text, "A new column's unit"),
                Field::new("cells", FieldType::Text, "Each row and its value; no value clears the cell"),
            ],
            outputs: vec![],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let object = inputs.object(p.table)?;
        let Body::Table(table) = &object.body else {
            return Err(CommandError::WrongKind { id: p.table, expected: ObjectKind::Table, found: object.kind() });
        };
        let name = p.column.trim();
        if name.is_empty() {
            return Err(CommandError::Invalid("the column needs a name".into()));
        }
        let rows = table.rows();
        if let Some(c) = p.cells.iter().find(|c| c.row >= rows) {
            return Err(CommandError::Invalid(format!("{} has {rows} rows, not a row {}", object.name, c.row + 1)));
        }
        let mut t: Table = (**table).clone();
        let at = match t.columns.iter().position(|c| c.name == name) {
            Some(at) if t.columns[at].kind.is_written() => {
                return Err(CommandError::Invalid(format!("{name} was written by the run: a reserve is changed through its blocks, its parameter rows or a formula, never typed over")));
            }
            Some(at) => at,
            None => {
                let numbers = !p.words && p.cells.iter().all(|c| !matches!(c.value, Some(Entry::Text(_)) | Some(Entry::Bool(_))));
                let column = if numbers { TableColumn { rule: FieldRule::of_measure(name), ..TableColumn::number(name, p.unit.trim(), vec![None; rows]) } } else { TableColumn::text(name, vec![None; rows]) };
                t.columns.push(column.entered());
                t.columns.len() - 1
            }
        };
        let column = &mut t.columns[at];
        let mut entered = 0;
        for cell in &p.cells {
            match &mut column.values {
                ColumnValues::Number(v) => {
                    v[cell.row] = match &cell.value {
                        None => None,
                        Some(Entry::Number(x)) if x.is_finite() => Some(*x),
                        Some(Entry::Text(w)) if w.trim().is_empty() => None,
                        Some(other) => return Err(CommandError::Invalid(format!("{name} holds numbers: row {} can't take {}", cell.row + 1, words(other)))),
                    }
                }
                ColumnValues::Text(v) => {
                    v[cell.row] = match &cell.value {
                        None => None,
                        Some(e) => Some(words(e)).filter(|w| !w.is_empty()),
                    }
                }
            }
            entered += 1;
        }
        let mut out = Outcome::new(vec![Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(Arc::new(t))) }]);
        out.notes.push(Note::info(format!("{}: {entered} value{} entered in {name}", object.name, plural(entered))));
        Ok(out)
    }
}

/// `table.remove_column`: a column a person entered taken out of a table; one the run wrote is refused.
pub struct RemoveColumn;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveColumnParams {
    pub table: ObjectId,
    pub column: String,
}

impl Command for RemoveColumn {
    type Params = RemoveColumnParams;
    const NAME: &'static str = "table.remove_column";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Take an entered column out of a table",
            inputs: vec![Field::new("table", FieldType::Text, "Id of a results table")],
            params: vec![Field::new("column", FieldType::Text, "The entered column")],
            outputs: vec![],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let object = inputs.object(p.table)?;
        let Body::Table(table) = &object.body else {
            return Err(CommandError::WrongKind { id: p.table, expected: ObjectKind::Table, found: object.kind() });
        };
        let mut t: Table = (**table).clone();
        if let Some(at) = t.calculated.iter().position(|c| c.name == p.column) {
            t.calculated.remove(at);
            // Another formula may read it, or be averaged by it (Table calculations plan, TC1).
            if let Some(c) = t.calculated.iter().find(|c| zd_core::formula_reads(&c.script, &p.column)) {
                return Err(CommandError::Invalid(format!("{}'s formula reads {}: change it there first", c.name, p.column)));
            }
            t.check_rules().map_err(|e| CommandError::Invalid(format!("{} can't go: {e}", p.column)))?;
        } else {
            let at = table.columns.iter().position(|c| c.name == p.column).ok_or_else(|| CommandError::Invalid(format!("{} has no column {}", object.name, p.column)))?;
            if table.columns[at].kind.is_written() {
                return Err(CommandError::Invalid(format!("{} was written by the run: only a column entered by hand, or calculated, comes out", p.column)));
            }
            t.columns.remove(at);
        }
        let mut out = Outcome::new(vec![Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(Arc::new(t))) }]);
        out.notes.push(Note::info(format!("{}: {} taken out", object.name, p.column)));
        Ok(out)
    }
}

/// `table.calculate`: a calculated column put on a table, or one there changed (decision 6 of 0099): a formula setting
/// the column on each row, how a group adds it up, and the parameter tables it reads. Its formula is checked against the
/// table first, every problem said with its line; a name a column of values has is refused. Nothing is worked out
/// here: the grid works it out when it's shown.
pub struct CalculateInTable;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalculateParams {
    /// The table; none with `objects`.
    #[serde(default)]
    pub table: Option<ObjectId>,
    /// On the Objects table (Table setup plan, decision 9): kept in its own table, made with the first.
    #[serde(default)]
    pub objects: bool,
    pub column: zd_core::CalculatedColumn,
    /// More columns put on with it, in one step: a start, a finish and a digger of each process (decision 0152).
    #[serde(default)]
    pub also: Vec<zd_core::CalculatedColumn>,
    /// The column it replaces, where it's renamed; none for a new one or one keeping its name.
    #[serde(default)]
    pub replaces: Option<String>,
}

impl Command for CalculateInTable {
    type Params = CalculateParams;
    const NAME: &'static str = "table.calculate";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Put a calculated column on a table: a formula on each row, and how a group adds it up",
            inputs: vec![Field::new("table", FieldType::Text, "Id of a results table")],
            params: vec![
                Field::new("column", FieldType::Text, "Its name, unit, script, how it adds up and the parameter tables it reads"),
                Field::new("also", FieldType::Text, "More columns put on with it, in one step, each as column"),
                Field::new("replaces", FieldType::Text, "The calculated column it replaces, where renamed"),
            ],
            outputs: vec![],
        }
    }

    fn run(&self, inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        // The Objects table's own (decision 9 of 0103): checked against every solid's row, kept in its own table.
        let project = inputs.project();
        let own = crate::objects_own::objects_own(project);
        let held: Option<&Arc<zd_core::Object>> = match (p.table, p.objects) {
            (_, true) => own,
            (Some(id), false) => Some(inputs.object(id)?),
            (None, false) => return Err(CommandError::Invalid("name the table, or put the column on the Objects table (objects)".into())),
        };
        let objects = p.objects || held.is_some_and(|o| matches!(&o.body, Body::Table(t) if t.objects));
        if let Some(o) = held {
            inputs.object(o.id)?;
        }
        let empty = Arc::new(Table { objects: true, ..Table::default() });
        let holder: &Arc<Table> = match held.map(|o| &o.body) {
            Some(Body::Table(t)) => t,
            Some(_) => {
                let o = held.unwrap();
                return Err(CommandError::WrongKind { id: o.id, expected: ObjectKind::Table, found: o.kind() });
            }
            None => &empty,
        };
        // The table as each column is checked on it, those put on before it there.
        let mut table: Table = if objects {
            Table { calculated: holder.calculated.clone(), ..crate::table_grid::objects_table(project, &crate::objects_own::solids(project), Some(crate::objects_own::OBJECTS_DENSITY)) }
        } else {
            (**holder).clone()
        };
        let name_of = held.map_or(crate::objects_own::OBJECTS_OWN.to_string(), |o| o.name.clone());
        let mut t: Table = (**holder).clone();
        let (mut made, mut new) = (Vec::new(), true);
        for (c, replaces) in std::iter::once((&p.column, p.replaces.as_deref())).chain(p.also.iter().map(|c| (c, None))) {
            let name = c.name.trim();
            if name.is_empty() {
                return Err(CommandError::Invalid("the calculated column needs a name".into()));
            }
            if table.column(name).is_some() {
                return Err(CommandError::Invalid(format!("{name} is a column of the table's values already: name the calculated column something else")));
            }
            // Its parameter tables read as the run reads them, each recorded as an input; the scripts it loads and the tables
            // it looks up bound by name; one line written out as the formula it stands for.
            for &id in &c.parameters {
                if !matches!(inputs.object(id)?.body, Body::ParameterTable(_)) {
                    return Err(CommandError::Invalid("a calculated column reads parameter tables as p only: look another table up by its name".into()));
                }
            }
            let c = zd_core::CalculatedColumn { name: name.to_string(), ..c.clone() };
            let c = &crate::table_calc::bound(project, &c).map_err(CommandError::Invalid)?;
            super::check_curves(inputs.objects(), &[c.script.as_str()]).map_err(CommandError::Invalid)?;
            for &id in c.scripts.iter().chain(&c.lookups) {
                inputs.object(id)?;
            }
            // Renamed: no other formula may still read it by the name it had.
            let old = replaces.unwrap_or(name);
            if old != name {
                if table.calculated.iter().any(|d| d.name == name) {
                    return Err(CommandError::Invalid(format!("the table has a calculated column {name} already: name this one something else")));
                }
                if let Some(reader) = table.calculated.iter().find(|d| d.name != old && zd_core::formula_reads(&d.script, old)) {
                    return Err(CommandError::Invalid(format!("{}'s formula reads {old}: change it there before renaming it", reader.name)));
                }
            }
            // The table as it will be, the column in its place.
            table.calculated.retain(|d| d.name != old);
            table.calculated.push(c.clone());
            table.check_rules().map_err(CommandError::Invalid)?;
            table.calculated.pop();
            let checked = crate::table_calc::check(&table, c, inputs);
            if !checked.problems.is_empty() {
                let said: Vec<String> = checked.problems.iter().map(|p| match p.line {
                    Some(l) => format!("line {l}: {}", p.message),
                    None => p.message.clone(),
                }).collect();
                return Err(CommandError::Invalid(format!("{name}: {}", said.join("; "))));
            }
            let column = c.clone();
            let how = match t.calculated.iter().position(|d| d.name == old) {
                Some(at) => {
                    t.calculated[at] = column;
                    "changed"
                }
                None => {
                    t.calculated.push(column);
                    "put on"
                }
            };
            table.calculated.clone_from(&t.calculated);
            new &= how == "put on";
            made.push((name.to_string(), how));
        }
        t.check().map_err(CommandError::Invalid)?;
        // A new formula changes nothing the table had: a run on it as it was still read what it holds now (0152).
        let t = match held.filter(|_| new) {
            Some(o) => t.reading_as(o),
            None => Table { only_added_to: None, ..t },
        };
        let change = match held {
            Some(object) => Change::Revise { id: object.id, base: object.revision, name: None, layer: None, attributes: None, body: Some(Body::Table(Arc::new(t))) },
            None => Change::Create { name: crate::objects_own::OBJECTS_OWN.into(), layer: "tables".into(), attributes: zd_core::Attributes::new(), body: Body::Table(Arc::new(t)) },
        };
        let mut out = Outcome::new(vec![change]);
        out.notes.extend(made.iter().map(|(name, how)| Note::info(format!("{name_of}: the calculated column {name} {how}"))));
        Ok(out)
    }
}

fn words(e: &Entry) -> String {
    match e {
        Entry::Number(x) => x.to_string(),
        Entry::Bool(b) => (if *b { "yes" } else { "no" }).to_string(),
        Entry::Text(w) => w.trim().to_string(),
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
