//! `table.import`: a CSV read into a table of the project (the Build Plan's "Tables and scripts plan", decision 12), so a
//! Deswik or Vulcan reserves export, or blocks with a site's own attribute names, can be run through a dataflow by a
//! mapping. Its first line names the columns (a unit in brackets, `Vol (m3)`); a column whose every filled cell is a
//! number is numbers, the rest words. The columns are Source, the table's input (Table model, decision 8): changed by importing again, not typed over. A column
//! in cubic metres or tonnes adds up by summing; the others have no rule until a script gives one.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zd_core::{Body, Change, Table, TableColumn};
use zd_core::FieldRule;

use crate::{Command, CommandError, CommandSpec, Field, FieldType, Inputs, Outcome};

pub struct ImportTable;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportTableParams {
    /// Its name: the file's own, without `.csv`, where none is given.
    #[serde(default)]
    pub name: String,
    /// The file's text; or `path`, the file read.
    #[serde(default)]
    pub csv: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default = "tables_layer")]
    pub layer: String,
    /// How each column is read (decision 0124): levels, fields with their folders and rules, the row's name, left out.
    /// Without one the file is read as it was before 0124, every column a field by its header, so scripts that read
    /// the table's columns by those names keep working.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<zd_core::CsvMapping>,
}

fn tables_layer() -> String {
    super::TABLES_LAYER.into()
}

/// The file as a table: a column a header, numbers where every filled cell is one.
pub fn table_of_csv(csv: &str) -> Result<Table, String> {
    let file = super::update_records::read_file(csv)?;
    if file.rows.is_empty() {
        return Err("the file has a header and no rows".into());
    }
    let mut columns = Vec::with_capacity(file.names.len());
    for (k, name) in file.names.iter().enumerate() {
        let cells: Vec<&str> = file.rows.iter().map(|r| r[k].as_str()).collect();
        let numbers: Option<Vec<Option<f64>>> = cells
            .iter()
            .map(|c| match c.trim() {
                "" => Some(None),
                t => t.parse::<f64>().ok().filter(|x| x.is_finite()).map(Some),
            })
            .collect();
        let unit = file.units[k].clone();
        let column = match numbers {
            Some(values) if values.iter().any(Option::is_some) => {
                let sums = matches!(unit.to_ascii_lowercase().as_str(), "m3" | "m³" | "bcm" | "t" | "tonnes" | "lcm");
                if sums { TableColumn::adding(name, &unit, FieldRule::AddsUp, values) } else { TableColumn { rule: FieldRule::of_measure(name), ..TableColumn::number(name, &unit, values) } }
            }
            _ => TableColumn::text(name, cells.iter().map(|c| Some(c.trim().to_string()).filter(|w| !w.is_empty())).collect()),
        };
        let mut column = column;
        column.kind = zd_core::ColumnKind::Source;
        columns.push(column);
    }
    let mut table = Table { columns, ..Table::default() };
    table.check()?;
    // A file read whole, with no mapping, is told no levels: it takes those its words columns name (decision 0129,
    // workstream 3).
    table.levels_from_words();
    zd_core::table_model::settle_written(&mut table);
    Ok(table)
}

impl Command for ImportTable {
    type Params = ImportTableParams;
    const NAME: &'static str = "table.import";

    fn spec(&self) -> CommandSpec {
        CommandSpec {
            name: Self::NAME,
            summary: "Read a CSV into a table of the project: a reserves export, or blocks with a site's own names, to run a dataflow on by a mapping",
            inputs: vec![],
            params: vec![
                Field::new("name", FieldType::Text, "The table's name"),
                Field::new("csv", FieldType::Text, "The file's text: a header line naming the columns, then a row a line"),
                Field::new("path", FieldType::Text, "Or the CSV file to read"),
                Field::new("layer", FieldType::Text, "Its layer"),
                Field::new("mapping", FieldType::Text, "How each column is read: a level, a field (name with folders, unit, rule), the row's name or left out (decision 0124); without one, every column a field by its header"),
            ],
            outputs: vec![Field::object("table", zd_core::ObjectKind::Table, "The table")],
        }
    }

    fn run(&self, _inputs: &Inputs<'_>, p: &Self::Params) -> Result<Outcome, CommandError> {
        let read;
        let (csv, stem) = match &p.path {
            Some(path) => {
                read = std::fs::read_to_string(path).map_err(|e| CommandError::Invalid(format!("{path} can't be read: {e}")))?;
                (read.as_str(), std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())
            }
            None => (p.csv.as_str(), String::new()),
        };
        let name = if p.name.trim().is_empty() { stem.trim() } else { p.name.trim() };
        if name.is_empty() {
            return Err(CommandError::Invalid("the table needs a name".into()));
        }
        if let Some(mapping) = &p.mapping {
            let (table, said) = super::table_inputs::new_table_of_csv(name, p.path.as_deref().unwrap_or_default(), csv, mapping)?;
            let change = Change::Create { name: name.to_string(), layer: p.layer.clone(), attributes: Default::default(), body: Body::Table(Arc::new(table)) };
            return Ok(Outcome::new(vec![change]).message(said));
        }
        let mut table = table_of_csv(csv).map_err(CommandError::Invalid)?;
        // Kept as the table's input (decision 0117, decision 6): the file, when it was read, the columns it gave.
        let read_unix_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let file = p.path.clone().unwrap_or_default();
        table.inputs.push(zd_core::TableIn::Csv(zd_core::CsvIn { file, name: if stem.trim().is_empty() { "pasted".to_string() } else { stem.trim().to_string() }, read_unix_ms, columns: table.columns.iter().map(|c| c.name.clone()).collect(), levels: Default::default(), mapping: None }));
        let (rows, columns) = (table.rows(), table.columns.len());
        let numbers = table.columns.iter().filter(|c| matches!(c.values, zd_core::ColumnValues::Number(_))).count();
        let change = Change::Create { name: name.to_string(), layer: p.layer.clone(), attributes: Default::default(), body: Body::Table(Arc::new(table)) };
        Ok(Outcome::new(vec![change]).message(format!("{name}: {rows} rows, {columns} columns ({numbers} of numbers, {} of words)", columns - numbers)))
    }
}

#[cfg(test)]
mod tests {
    use super::table_of_csv;
    use zd_core::ColumnValues;

    #[test]
    fn a_csv_s_columns_are_numbers_where_every_filled_cell_is_one() {
        let t = table_of_csv("Strip,Blk,Seam_Name,Vol (m3),RD_ad\n3,B5,L,10402,1.43\n3,B5,M-L,51246,\n").unwrap();
        assert_eq!(t.rows(), 2);
        assert!(matches!(t.column("Strip").unwrap().values, ColumnValues::Number(_)));
        assert!(matches!(t.column("Blk").unwrap().values, ColumnValues::Text(_)));
        let vol = t.column("Vol").unwrap();
        assert_eq!((vol.unit.as_str(), vol.rule.is_some()), ("m3", true), "cubic metres sum");
        assert!(t.column("RD_ad").unwrap().rule.is_none(), "no rule until a script gives one");
        assert!(table_of_csv("a,b\n").is_err(), "a header and no rows");
    }
}
