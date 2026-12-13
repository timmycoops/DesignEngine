//! Version 3 to 4 (decision 0129, workstream 2): one rule vocabulary.
//!
//! - A dataflow's field said how it adds up under `add_up`, in names of its own (`sum`, `volume`, `mass` with a
//!   density, `max`, `min`). It now holds the rule its column in a table shows, under `rule`: adds up; weighted by the
//!   dataflow's volume field, or by that volume × a density; the same for all of it with the largest or the smallest
//!   shown.
//! - A thickness, an area, a length, a width and a dip were written to a table with no rule and totalled by block
//!   because of their names. They now say so: the dataflow's field and the table's column each hold a by-block rule
//!   (`stacked`, `footprint`, `own`, `by_area`).
//! - A workflow step that saves a dataflow holds the dataflow, so its fields are rewritten the same way.
//!
//! The run log is left as it is: it is the record of what was run, and nothing reads a dataflow back from it.
//!
//! This step has shipped: it works on JSON and on nothing of this build's types, and the names it reads by are its
//! own copies, so what it makes of an older file stays the same however the rules move on.

use serde_json::{Map, Value, json};

use super::Stored;

/// The step: every dataflow's fields, every workflow step that saves a dataflow, and every table's columns that were
/// totalled by block by their names.
pub(super) fn one_rule(stored: &mut Stored) -> Result<Vec<String>, String> {
    let mut said = Vec::new();
    let mut kept = Vec::new();
    let dataflows = stored.each_body("dataflow", |name, body| {
        let done = dataflow_rules(body)?;
        kept.extend(done.kept.iter().map(|k| format!("{name}: {k}")));
        Ok(done.fields > 0)
    })?;
    let workflows = stored.each_body("workflow", |name, body| {
        let mut changed = false;
        for step in body.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten() {
            let Some(action) = step.get_mut("action") else { continue };
            if action.get("command").and_then(Value::as_str) != Some("dataflow.save") {
                continue;
            }
            if let Some(content) = action.get_mut("settings").and_then(|s| s.get_mut("content")) {
                let done = dataflow_rules(content)?;
                kept.extend(done.kept.iter().map(|k| format!("{name}, a step that saves a dataflow: {k}")));
                changed |= done.fields > 0;
            }
        }
        Ok(changed)
    })?;
    let mut columns = 0;
    let tables = stored.each_body("table", |_, body| {
        let n = by_block_columns(body);
        columns += n;
        Ok(n > 0)
    })?;
    if dataflows + workflows > 0 {
        let mut what = vec![plural(dataflows, "dataflow")];
        if workflows > 0 {
            what.push(plural(workflows, "workflow"));
        }
        said.push(format!("The fields of {} hold the rule their columns show in a table (decision 0129); save to keep it", what.join(" and ")));
    }
    if tables > 0 {
        said.push(format!(
            "{} in {} totalled by block by their names (thickness, area, length, width, dip) now say so in their rule (decision 0129); save to keep it",
            plural(columns, "field"),
            plural(tables, "table")
        ));
    }
    said.extend(kept);
    Ok(said)
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("{n} {one}") } else { format!("{n} {one}s") }
}

/// What rewriting one dataflow's fields did.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Rewritten {
    /// How many fields were rewritten.
    pub fields: usize,
    /// A line for each measure whose rule was not the usual one, and so is kept as it was.
    pub kept: Vec<String>,
}

/// The by-block total a column of this name was given by the table, where it had no rule: the last part of its name.
fn block_total(name: &str) -> Option<&'static str> {
    match name.rsplit('\\').next().unwrap_or(name) {
        "thickness" => Some("stacked"),
        "area" => Some("footprint"),
        "length" => Some("own"),
        "width" | "dip" => Some("by_area"),
        _ => None,
    }
}

/// Rewrites a dataflow's fields from `add_up` to `rule` (also a library file's dataflows, `zd_io::library`). A field
/// already under `rule` is left as it is.
pub(crate) fn dataflow_rules(dataflow: &mut Value) -> Result<Rewritten, String> {
    let mut done = Rewritten::default();
    let Some(fields) = dataflow.get_mut("fields").and_then(Value::as_array_mut) else { return Ok(done) };
    let word = |f: &Value, key: &str| f.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let volume = fields.iter().find(|f| word(f, "kind") == "volume").map(|f| word(f, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| "volume".to_string());
    for field in fields.iter_mut() {
        let (name, kind) = (word(field, "name"), word(field, "kind"));
        let Some(field) = field.as_object_mut() else { return Err("a field is not an object".into()) };
        let Some(add_up) = field.remove("add_up") else { continue };
        if field.contains_key("rule") {
            return Err(format!("its field {name} holds both add_up and rule, which no build wrote"));
        }
        let by = add_up.get("by").and_then(Value::as_str).unwrap_or("").to_string();
        let part = |key: &str| add_up.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("its field {name} adds up by {by} with no {key}"));
        let plain = match by.as_str() {
            "sum" => json!({ "by": "sum" }),
            "volume" => json!({ "by": "weighted_by", "field": volume }),
            "mass" => json!({ "by": "weighted_by", "field": volume, "times": part("density")? }),
            "max" => json!({ "by": "same", "total": "largest" }),
            "min" => json!({ "by": "same", "total": "smallest" }),
            "ratio" => json!({ "by": "ratio", "of": part("of")?, "per": part("per")? }),
            other => return Err(format!("its field {name} adds up by '{other}', which no build wrote")),
        };
        // A run wrote these with no rule, and the table totalled them by block where their names said how.
        let measure = matches!(kind.as_str(), "thickness" | "area" | "length") || name == "dip";
        let rule = if !measure {
            plain
        } else {
            let total = block_total(&name);
            // Down a block's column of units a stacked thickness is added and the rest are the largest.
            match (total, by.as_str()) {
                (Some(t @ "stacked"), "sum") | (Some(t @ ("footprint" | "own" | "by_area")), "max") => json!({ "by": "block", "total": t }),
                _ => {
                    let was = if total.is_some() { "was totalled by block" } else { "had no total" };
                    done.kept.push(format!("{name} keeps the rule its units add up by ({by}); its column {was} in a table, and adds up by that rule from the next run"));
                    plain
                }
            }
        };
        field.insert("rule".into(), rule);
        done.fields += 1;
    }
    Ok(done)
}

/// Gives a table's number columns with no rule, named as a block's measure, the by-block rule they were totalled by.
/// Returns how many.
fn by_block_columns(table: &mut Value) -> usize {
    let mut n = 0;
    for column in table.get_mut("columns").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(column) = column.as_object_mut() else { continue };
        if is_words(column) || column.get("rule").is_some_and(|r| !r.is_null()) {
            continue;
        }
        let Some(total) = column.get("name").and_then(Value::as_str).and_then(block_total) else { continue };
        column.insert("rule".into(), json!({ "by": "block", "total": total }));
        n += 1;
    }
    n
}

/// Whether a column holds words: `kind` text where a folder holds the whole table, `text` in a `.zdp`'s header.
fn is_words(column: &Map<String, Value>) -> bool {
    column.get("kind").and_then(Value::as_str) == Some("text") || column.get("text").and_then(Value::as_bool) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str, kind: &str, add_up: Value) -> Value {
        json!({ "name": name, "kind": kind, "add_up": add_up, "from": "worked" })
    }

    fn rules(mut dataflow: Value) -> (Vec<(String, Value)>, Rewritten) {
        let done = dataflow_rules(&mut dataflow).unwrap();
        let fields = dataflow["fields"].as_array().unwrap().iter().map(|f| (f["name"].as_str().unwrap().to_string(), f["rule"].clone())).collect();
        (fields, done)
    }

    #[test]
    fn a_dataflows_fields_hold_the_tables_rule() {
        let (fields, done) = rules(json!({ "fields": [
            field("volume", "volume", json!({ "by": "sum" })),
            field("thickness", "thickness", json!({ "by": "sum" })),
            field("area", "area", json!({ "by": "max" })),
            field("length", "length", json!({ "by": "max" })),
            field("width", "length", json!({ "by": "max" })),
            field("dip", "other", json!({ "by": "max" })),
            field("rd", "density", json!({ "by": "volume" })),
            field("ash", "quality", json!({ "by": "mass", "density": "rd" })),
            field("ash_cutoff", "setting", json!({ "by": "min" })),
            field("min_parting", "setting", json!({ "by": "max" })),
            field("Waste\\Dragline\\volume", "other", json!({ "by": "sum" })),
        ], "steps": [{ "step": "initialise" }] }));
        let rule = |name: &str| fields.iter().find(|(n, _)| n == name).unwrap().1.clone();
        assert_eq!(rule("volume"), json!({ "by": "sum" }));
        assert_eq!(rule("thickness"), json!({ "by": "block", "total": "stacked" }));
        assert_eq!(rule("area"), json!({ "by": "block", "total": "footprint" }));
        assert_eq!(rule("length"), json!({ "by": "block", "total": "own" }));
        assert_eq!(rule("width"), json!({ "by": "block", "total": "by_area" }));
        assert_eq!(rule("dip"), json!({ "by": "block", "total": "by_area" }));
        assert_eq!(rule("rd"), json!({ "by": "weighted_by", "field": "volume" }));
        assert_eq!(rule("ash"), json!({ "by": "weighted_by", "field": "volume", "times": "rd" }));
        assert_eq!(rule("ash_cutoff"), json!({ "by": "same", "total": "smallest" }));
        assert_eq!(rule("min_parting"), json!({ "by": "same", "total": "largest" }));
        assert_eq!(rule("Waste\\Dragline\\volume"), json!({ "by": "sum" }));
        assert_eq!(done, Rewritten { fields: 11, kept: Vec::new() });
    }

    #[test]
    fn a_weight_names_the_dataflows_own_volume_field() {
        let (fields, _) = rules(json!({ "fields": [field("bcm", "volume", json!({ "by": "sum" })), field("rd", "density", json!({ "by": "volume" })), field("ash", "quality", json!({ "by": "mass", "density": "rd" }))] }));
        assert_eq!(fields[1].1, json!({ "by": "weighted_by", "field": "bcm" }));
        assert_eq!(fields[2].1, json!({ "by": "weighted_by", "field": "bcm", "times": "rd" }));
    }

    #[test]
    fn a_measure_with_an_unusual_rule_keeps_what_its_units_add_up_by_and_says_so() {
        // A thickness under another name had no total in a table; a dip that was added was totalled by block.
        let (fields, done) = rules(json!({ "fields": [field("thick", "thickness", json!({ "by": "sum" })), field("dip", "other", json!({ "by": "sum" })), field("reach", "length", json!({ "by": "max" }))] }));
        assert_eq!(fields[0].1, json!({ "by": "sum" }));
        assert_eq!(fields[1].1, json!({ "by": "sum" }));
        assert_eq!(fields[2].1, json!({ "by": "same", "total": "largest" }));
        assert_eq!(done.fields, 3);
        assert_eq!(done.kept.len(), 3);
        assert!(done.kept[0].starts_with("thick keeps the rule its units add up by (sum); its column had no total in a table"), "{}", done.kept[0]);
        assert!(done.kept[1].contains("its column was totalled by block in a table"), "{}", done.kept[1]);
    }

    #[test]
    fn a_field_already_under_rule_is_left_and_one_no_build_wrote_is_refused() {
        let today = json!({ "fields": [{ "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "volume" }] });
        let mut same = today.clone();
        assert_eq!(dataflow_rules(&mut same).unwrap(), Rewritten::default());
        assert_eq!(same, today);
        let refused = |f: Value| dataflow_rules(&mut json!({ "fields": [f] })).unwrap_err();
        assert!(refused(field("x", "other", json!({ "by": "median" }))).contains("adds up by 'median', which no build wrote"));
        assert!(refused(field("x", "quality", json!({ "by": "mass" }))).contains("adds up by mass with no density"));
        assert!(refused(json!({ "name": "x", "kind": "other", "add_up": { "by": "sum" }, "rule": { "by": "sum" } })).contains("both add_up and rule"));
    }

    #[test]
    fn a_tables_measures_with_no_rule_say_they_are_by_block() {
        // A folder's whole table and a `.zdp`'s header, each with a measure, words of the same name, and a rule kept.
        let mut folder = json!({ "columns": [
            { "name": "strip", "kind": "text", "values": ["1"] },
            { "name": "ROM\\Coal\\thickness", "unit": "m", "kind": "number", "values": [2.0] },
            { "name": "ROM\\Coal\\area", "kind": "number", "values": [100.0], "rule": null },
            { "name": "width", "kind": "number", "values": [50.0], "rule": { "by": "same", "total": "largest" } },
            { "name": "area", "kind": "text", "values": ["north"] },
            { "name": "ROM\\Coal\\reach", "kind": "number", "values": [1.0] },
        ] });
        assert_eq!(by_block_columns(&mut folder), 2);
        let rule = |t: &Value, i: usize| t["columns"][i].get("rule").cloned();
        assert_eq!(rule(&folder, 1), Some(json!({ "by": "block", "total": "stacked" })));
        assert_eq!(rule(&folder, 2), Some(json!({ "by": "block", "total": "footprint" })));
        assert_eq!(rule(&folder, 3), Some(json!({ "by": "same", "total": "largest" })));
        assert_eq!((rule(&folder, 0), rule(&folder, 4), rule(&folder, 5)), (None, None, None));
        let mut header = json!({ "entry": "tables/a.parquet", "columns": [{ "name": "dip", "text": true }, { "name": "Insitu\\Coal\\dip", "unit": "deg" }, { "name": "Insitu\\Coal\\length", "kind": "written" }] });
        assert_eq!(by_block_columns(&mut header), 2);
        assert_eq!(rule(&header, 1), Some(json!({ "by": "block", "total": "by_area" })));
        assert_eq!(rule(&header, 2), Some(json!({ "by": "block", "total": "own" })));
        assert_eq!(by_block_columns(&mut header), 0, "done once");
    }

    #[test]
    fn the_step_rewrites_dataflows_workflow_steps_and_tables_and_says_what_it_did() {
        let dataflow = json!({ "fields": [field("volume", "volume", json!({ "by": "sum" })), field("thick", "thickness", json!({ "by": "sum" }))] });
        let workflow = json!({ "steps": [
            { "id": 1, "action": { "kind": "command", "command": "dataflow.save", "settings": { "name": "Flow", "content": dataflow.clone() }, "inputs": {} } },
            { "id": 2, "action": { "kind": "command", "command": "reserves.run", "settings": { "fields": [field("x", "other", json!({ "by": "sum" }))] }, "inputs": {} } },
            { "id": 3, "action": { "kind": "pause" } },
        ] });
        let table = json!({ "columns": [{ "name": "ROM\\Coal\\thickness", "kind": "number", "values": [] }, { "name": "ROM\\Coal\\dip", "kind": "number", "values": [] }] });
        let untouched = json!({ "columns": [{ "name": "tonnes", "kind": "number", "values": [], "rule": { "by": "sum" } }] });
        let mut stored = Stored::new();
        let flow = stored.push("dataflow", "Flow", dataflow.to_string());
        let pit = stored.push("workflow", "Pit", workflow.to_string());
        let base = stored.push("table", "Base", table.to_string());
        let plain = stored.push("table", "Plain", untouched.to_string());
        let said = one_rule(&mut stored).unwrap();
        assert_eq!(
            said,
            [
                "The fields of 1 dataflow and 1 workflow hold the rule their columns show in a table (decision 0129); save to keep it",
                "2 fields in 1 table totalled by block by their names (thickness, area, length, width, dip) now say so in their rule (decision 0129); save to keep it",
                "Flow: thick keeps the rule its units add up by (sum); its column had no total in a table, and adds up by that rule from the next run",
                "Pit, a step that saves a dataflow: thick keeps the rule its units add up by (sum); its column had no total in a table, and adds up by that rule from the next run",
            ]
        );
        let body = |at: usize| -> Value { serde_json::from_str(stored.body(at)).unwrap() };
        assert_eq!(body(flow)["fields"][0], json!({ "name": "volume", "kind": "volume", "rule": { "by": "sum" }, "from": "worked" }));
        let steps = body(pit);
        assert_eq!(steps["steps"][0]["action"]["settings"]["content"]["fields"][1]["rule"], json!({ "by": "sum" }));
        assert_eq!(steps["steps"][1], workflow["steps"][1], "another command's settings are its own");
        assert_eq!(body(base)["columns"][1]["rule"], json!({ "by": "block", "total": "by_area" }));
        assert_eq!(stored.body(plain), untouched.to_string(), "byte for byte");
        // Run again on what it made: nothing to do, nothing said.
        assert_eq!(one_rule(&mut stored).unwrap(), Vec::<String>::new());
    }
}
