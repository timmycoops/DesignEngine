//! Version 4 to 5 (decision 0129, workstream 3): levels from one place.
//!
//! - A level's default word (pit `Pit`: where a solid with no word for the level is placed) was kept in a `levels`
//!   attribute on the table's object, `pit=Pit;strip;block;seam;bench`, written by a table's first reserves run and by
//!   a take-in with a dataflow. It is now on the level itself, under `default`, and the attribute goes.
//! - A table taken in with a dataflow and never run had that attribute and no levels: it now has the levels the
//!   attribute named, each with its default word.
//! - A table with rows that was told no levels (one a script or a schedule wrote) had them guessed from its words
//!   columns each time they were asked for. It now keeps them, each with its positions, as a table brought up from
//!   before version 3 does. A schedule's event log keeps who, what and where (its words columns before the first
//!   quantity), not when and why.
//!
//! This step has shipped: it works on JSON and on nothing of this build's types, and the names it reads by are its
//! own copies, so what it makes of an older file stays the same however levels move on. It reads the levels of a
//! table's words columns as the step from version 2 worked them out, which never changes either.

use serde_json::{Map, Value, json};

use super::Stored;

/// The step: every table's `levels` attribute moved onto its levels, and levels written onto a table with rows and
/// none.
pub(super) fn levels_one_place(stored: &mut Stored) -> Result<Vec<String>, String> {
    let values = stored.values();
    let (mut moved, mut named, mut written) = (0, 0, 0);
    stored.each_object("table", |_, body, attributes| {
        let Some(table) = body.as_object_mut() else { return Ok(false) };
        let mut changed = false;
        let said = attributes.as_object_mut().and_then(|a| a.remove("levels"));
        changed |= said.is_some();
        let said = said.as_ref().and_then(Value::as_str).map(levels_said).unwrap_or_default();
        if !filled(table, "levels") {
            // Told none: those its words columns name, where it has rows; else those its attribute named.
            let mut levels = super::older_tables::levels_of_words(table, values)?;
            if attributes.get("schedule table").and_then(Value::as_str) == Some("events") {
                let first: Vec<&str> = column_names(table).into_iter().take_while(|n| !n.contains('\\')).collect();
                levels.retain(|l| l.get("name").and_then(Value::as_str).is_some_and(|n| first.contains(&n)));
            }
            if !levels.is_empty() {
                written += 1;
            } else if !said.is_empty() {
                levels = said.iter().map(|(name, _)| json!({ "name": name })).collect();
                named += 1;
            }
            if !levels.is_empty() {
                table.insert("levels".into(), Value::Array(levels));
                changed = true;
            }
        }
        // Each default word onto the level of its name, case ignored.
        let mut any = false;
        for level in table.get_mut("levels").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            let name = level.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
            if let Some((_, Some(default))) = said.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                level.insert("default".into(), json!(default));
                any = true;
            }
        }
        moved += usize::from(any);
        Ok(changed)
    })?;
    let one = |n: usize, one: &'static str, many: &'static str| if n == 1 { one } else { many };
    let tables = |n: usize| if n == 1 { "1 table".to_string() } else { format!("{n} tables") };
    let mut out = Vec::new();
    if named > 0 {
        out.push(format!("{} taken in with a dataflow and not yet run {} the dataflow's levels (decision 0129); save to keep it", tables(named), one(named, "has", "have")));
    }
    if moved > 0 {
        out.push(format!("{} {} each level's default word on the level itself, in place of a `levels` attribute (decision 0129); save to keep it", tables(moved), one(moved, "keeps", "keep")));
    }
    if written > 0 {
        out.push(format!(
            "{} with rows and no levels of {} own {} those {} words columns name (decision 0129); save to keep it",
            tables(written),
            one(written, "its", "their"),
            one(written, "keeps", "keep"),
            one(written, "its", "their")
        ));
    }
    Ok(out)
}

fn filled(table: &Map<String, Value>, key: &str) -> bool {
    table.get(key).and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}

/// A table's columns by name, in order, from either form of body.
fn column_names(table: &Map<String, Value>) -> Vec<&str> {
    table.get("columns").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c.get("name").and_then(Value::as_str)).collect()
}

/// What a `levels` attribute said: each level top down, with its default word where it gave one
/// (`pit=Pit;strip;block`).
fn levels_said(words: &str) -> Vec<(String, Option<String>)> {
    words
        .split(';')
        .map(|l| match l.split_once('=') {
            Some((name, default)) => (name.trim().to_string(), Some(default.to_string()).filter(|d| !d.trim().is_empty())),
            None => (l.trim().to_string(), None),
        })
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(tables: &[(&str, Value, Value)]) -> (Vec<String>, Vec<(Value, Value)>) {
        let mut stored = Stored::new();
        let at: Vec<usize> = tables.iter().map(|(name, body, attributes)| stored.push_with_attributes("table", name, body.to_string(), attributes.to_string())).collect();
        let said = levels_one_place(&mut stored).unwrap();
        let out = at.iter().map(|&k| (serde_json::from_str(stored.body(k)).unwrap(), serde_json::from_str(stored.attributes(k).unwrap()).unwrap())).collect();
        (said, out)
    }

    /// A folder's table, values in its body: a words column a level's name, written by a run.
    fn words(name: &str, values: &[&str]) -> Value {
        json!({ "name": name, "kind": "text", "values": values })
    }

    #[test]
    fn a_levels_attribute_moves_onto_the_levels_of_its_names() {
        let body = json!({ "columns": [words("pit", &["West", "West"]), words("Strip", &["1", "2"])], "levels": [{ "name": "pit", "positions": ["West"] }, { "name": "Strip", "positions": ["1", "2"], "fixed": true }] });
        let (said, out) = run(&[("Reserves", body, json!({ "levels": "pit=Pit;strip=None yet;block", "case": "Base" }))]);
        assert_eq!(said, ["1 table keeps each level's default word on the level itself, in place of a `levels` attribute (decision 0129); save to keep it"]);
        let (body, attributes) = &out[0];
        assert_eq!(body["levels"], json!([{ "name": "pit", "positions": ["West"], "default": "Pit" }, { "name": "Strip", "positions": ["1", "2"], "fixed": true, "default": "None yet" }]), "by name, case ignored; a level the table hasn't is not made");
        assert_eq!(attributes, &json!({ "case": "Base" }), "the attribute goes, the rest stay");
    }

    #[test]
    fn a_table_taken_in_and_never_run_takes_the_levels_its_attribute_named() {
        let body = json!({ "columns": [], "steps": [{ "kind": "reserves", "dataflow": "0000000000000000000000000000000a" }], "inputs": [{ "kind": "solids" }] });
        let (said, out) = run(&[("New", body, json!({ "levels": "pit=Pit;strip;block;seam;bench" }))]);
        assert_eq!(said, ["1 table taken in with a dataflow and not yet run has the dataflow's levels (decision 0129); save to keep it", "1 table keeps each level's default word on the level itself, in place of a `levels` attribute (decision 0129); save to keep it"]);
        assert_eq!(out[0].0["levels"], json!([{ "name": "pit", "default": "Pit" }, { "name": "strip" }, { "name": "block" }, { "name": "seam" }, { "name": "bench" }]));
        assert_eq!(out[0].1, json!({}));
    }

    #[test]
    fn a_table_with_rows_and_no_levels_keeps_those_its_words_columns_name() {
        // A script's table: strip and seam written, a comment entered, a tonnage.
        let script = json!({ "columns": [
            words("strip", &["2", "10", "2"]),
            words("seam", &["U", "U", "L"]),
            { "name": "comment", "kind": "text", "made": "entered", "values": ["", "check", ""] },
            { "name": "Insitu\\tonnes", "kind": "number", "unit": "t", "values": [1.0, 2.0, 3.0] },
        ] });
        // A schedule's event log: who, what and where before the first quantity; when and why after it.
        let events = json!({ "columns": [
            words("Unit", &["EX1", "EX1"]),
            words("Process", &["Coal", "Waste"]),
            words("Strip", &["1", "1"]),
            { "name": "Done\\Coal", "kind": "number", "values": [5.0, null] },
            words("Start", &["2027-01-01", "2027-01-02"]),
            words("Why", &["first", "after Coal"]),
        ] });
        // A table with levels, one with no rows and one built from its inputs are left as they are.
        let own = json!({ "columns": [words("strip", &["1"]), words("zone", &["A"])], "levels": [{ "name": "strip", "positions": ["1"] }] });
        let empty = json!({ "columns": [] });
        let inputs = json!({ "columns": [words("strip", &["1"])], "inputs": [{ "kind": "csv" }] });
        let (said, out) = run(&[("Script", script, json!({})), ("LOM events", events, json!({ "schedule table": "events" })), ("Own", own.clone(), json!({})), ("Empty", empty.clone(), json!({})), ("Inputs", inputs.clone(), json!({}))]);
        assert_eq!(said, ["2 tables with rows and no levels of their own keep those their words columns name (decision 0129); save to keep it"]);
        assert_eq!(out[0].0["levels"], json!([{ "name": "strip", "positions": ["2", "10"] }, { "name": "seam", "positions": ["U", "L"] }]), "natural order, a seam as its rows hold it; the entered comment is no level");
        assert_eq!(out[1].0["levels"], json!([{ "name": "Unit", "positions": ["EX1"] }, { "name": "Process", "positions": ["Coal", "Waste"] }, { "name": "Strip", "positions": ["1"] }]));
        assert_eq!((&out[2].0, &out[3].0, &out[4].0), (&own, &empty, &inputs));
    }

    #[test]
    fn a_table_with_nothing_to_bring_up_is_left_byte_for_byte() {
        let mut stored = Stored::new();
        let body = r#"{"columns":[ ],"levels":[{"name":"strip"}]}"#;
        let at = stored.push_with_attributes("table", "T", body.to_string(), r#"{ "case":"Base" }"#.to_string());
        assert!(levels_one_place(&mut stored).unwrap().is_empty());
        assert_eq!((stored.body(at), stored.attributes(at), stored.rewritten()), (body, Some(r#"{ "case":"Base" }"#), false));
    }
}
