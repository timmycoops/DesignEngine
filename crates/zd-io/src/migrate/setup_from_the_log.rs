//! Version 5 to 6 (decision 0129, workstream 4): a reserves table holds its setup.
//!
//! A reserves table made before tables had setups (decision 0103) held none. What filled it was worked out from the
//! run log each time it was asked for: the settings of the reserves run that last wrote it. It now holds them, as the
//! table a run makes today does: that run's dataflow, seam model or stack, and own parameter rows as its reserves
//! step, and its blocks as its solids input, named one by one (Tim, 2026-12-15). Nothing reads a table's settings
//! from the run log after this.
//!
//! The run that last wrote a table is the run its revision came from, where that is a reserves run; else (values
//! entered by hand since, a field renamed) the last reserves run before that one which made or revised the table. A
//! run undone is not the one: the table's revision is the earlier run's again, and a run undone before values were
//! entered is passed over (the build before took it, in its reader of the log; none is known).
//!
//! A table that has a reserves step is left byte for byte, as is one no reserves run in the log wrote (a CSV's, a
//! script's, a schedule's), and one whose run's settings name no dataflow.
//!
//! This step works on JSON and on nothing of this build's types, and the names it reads by are its own copies, so
//! what it makes of an older file stays the same however a table's lists and the run log move on.

use serde_json::{Map, Value, json};

use super::{Made, Stored};

/// The step: every table a reserves run wrote that holds no reserves step is given that run's settings.
pub(super) fn setup_from_the_log(stored: &mut Stored) -> Result<Vec<String>, String> {
    let Some(log) = stored.read_run_log()? else { return Ok(Vec::new()) };
    let Some(log) = log.as_array() else { return Ok(Vec::new()) };
    let mut given: Vec<String> = Vec::new();
    stored.each_made("table", |made, body| {
        let Some(table) = body.as_object_mut() else { return Ok(false) };
        if list(table, "steps").iter().any(|s| kind(s) == "reserves") {
            return Ok(false);
        }
        let Some(params) = run_that_wrote(log, made).and_then(|run| run.get("params")).and_then(Value::as_object) else { return Ok(false) };
        let Some(dataflow) = params.get("dataflow").filter(|d| d.is_string()) else { return Ok(false) };

        // Its reserves step: the run's settings a setup holds, each where the run gave it.
        let mut step = Map::new();
        step.insert("kind".into(), json!("reserves"));
        step.insert("dataflow".into(), dataflow.clone());
        for key in ["add_ons", "tables", "model", "stack", "parameters", "sources"] {
            if let Some(value) = params.get(key).filter(|v| said(v)) {
                step.insert(key.into(), value.clone());
            }
        }
        let mut steps = list(table, "steps");
        steps.insert(0, Value::Object(step));
        table.insert("steps".into(), Value::Array(steps));

        // Its pieces: the table the run read in place of blocks, or its blocks, named one by one. An input of that kind
        // the table already holds is left as it is.
        let mut inputs = list(table, "inputs");
        let input = match params.get("input").and_then(Value::as_object) {
            Some(read) => {
                let mut input = read.clone();
                input.insert("kind".into(), json!("table"));
                input
            }
            None => {
                let mut blocks = Map::new();
                if let Some(ids) = params.get("blocks").filter(|v| said(v)) {
                    blocks.insert("ids".into(), ids.clone());
                }
                let mut input = Map::new();
                input.insert("kind".into(), json!("solids"));
                input.insert("blocks".into(), Value::Object(blocks));
                input
            }
        };
        let input_kind = input.get("kind").and_then(Value::as_str).unwrap_or_default().to_string();
        if !inputs.iter().any(|i| kind(i) == input_kind) {
            inputs.insert(0, Value::Object(input));
            table.insert("inputs".into(), Value::Array(inputs));
        }
        given.push(made.name.to_string());
        Ok(true)
    })?;
    if given.is_empty() {
        return Ok(Vec::new());
    }
    let (tables, holds, its) = if given.len() == 1 { ("1 reserves table".to_string(), "holds", "its") } else { (format!("{} reserves tables", given.len()), "hold", "their") };
    Ok(vec![format!(
        "{tables} made before tables kept a setup {holds} the settings of the run that made {}, {its} blocks named one by one (decision 0129): {}; save to keep it",
        if given.len() == 1 { "it" } else { "them" },
        given.join(", ")
    )])
}

/// A list a table's body holds under `key`; empty where it holds none.
fn list(table: &Map<String, Value>, key: &str) -> Vec<Value> {
    table.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// The kind an input or a step says it is.
fn kind(of: &Value) -> &str {
    of.get("kind").and_then(Value::as_str).unwrap_or_default()
}

/// Whether a run's setting says anything: not null, not an empty list or an empty set of names.
fn said(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => true,
    }
}

/// The reserves run that last wrote a table: the run its revision came from, or the last reserves run before that
/// one which made or revised it and wasn't undone.
fn run_that_wrote<'a>(log: &'a [Value], made: &Made<'_>) -> Option<&'a Value> {
    let text = |e: &'a Value, key: &str| e.get(key).and_then(Value::as_str);
    let is_run = |e: &'a Value| text(e, "event") == Some("run") && text(e, "run") == Some(made.provenance);
    let reserves = |e: &'a Value| text(e, "event") == Some("run") && text(e, "command") == Some("reserves.run");
    if let Some(run) = log.iter().rev().find(|e| is_run(e) && reserves(e)) {
        return Some(run);
    }
    let at = log.iter().position(is_run).unwrap_or(log.len());
    let wrote = |e: &'a Value| e.get("outputs").and_then(Value::as_array).is_some_and(|o| o.iter().any(|o| text(o, "id") == Some(made.id)));
    // A run undone before then, and not put back, wrote nothing the table still holds.
    let mut undone: Vec<&str> = Vec::new();
    for e in &log[..at] {
        match (text(e, "event"), text(e, "run")) {
            (Some("undo"), Some(run)) => undone.push(run),
            (Some("redo"), Some(run)) => undone.retain(|u| *u != run),
            _ => {}
        }
    }
    log[..at].iter().rev().find(|e| reserves(e) && wrote(e) && !text(e, "run").is_some_and(|run| undone.contains(&run)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "000000000000000000000000000000a1";
    const FLOW: &str = "000000000000000000000000000000f1";
    const MODEL: &str = "000000000000000000000000000000d1";

    fn reserves_run(run: &str, table: &str, params: Value) -> Value {
        json!({ "event": "run", "run": run, "command": "reserves.run", "params": params, "inputs": [], "outputs": [{ "id": table, "revision": 1, "change": "created", "name": "Reserves" }], "status": "ok" })
    }

    fn other_run(run: &str, command: &str, table: &str) -> Value {
        json!({ "event": "run", "run": run, "command": command, "params": {}, "inputs": [], "outputs": [{ "id": table, "revision": 2, "change": "revised", "name": "Reserves" }], "status": "ok" })
    }

    /// The step on one table of id `TABLE`, whose revision run `provenance` made, with `log`: what it said and the body.
    fn run(body: Value, provenance: &str, log: Value) -> (Vec<String>, Value, bool) {
        let mut stored = Stored::new().with_run_log(Some(log.to_string()));
        let at = stored.push_with_attributes("table", "Reserves", body.to_string(), "{}".to_string());
        stored.made_by(at, TABLE, provenance);
        let said = setup_from_the_log(&mut stored).unwrap();
        (said, serde_json::from_str(stored.body(at)).unwrap(), stored.rewritten())
    }

    fn params() -> Value {
        json!({ "blocks": ["0000000000000000000000000000000b", "0000000000000000000000000000000c"], "dataflow": FLOW, "layer": "10 reserves", "model": MODEL, "name": "{dataflow} {case}", "parameters": null, "stack": [] })
    }

    #[test]
    fn a_table_a_run_made_is_given_that_run_s_settings_and_blocks() {
        let (said, body, rewritten) = run(json!({ "columns": [] }), "r1", json!([reserves_run("r1", TABLE, params())]));
        assert_eq!(said, ["1 reserves table made before tables kept a setup holds the settings of the run that made it, its blocks named one by one (decision 0129): Reserves; save to keep it"]);
        assert!(rewritten);
        assert_eq!(body["steps"], json!([{ "kind": "reserves", "dataflow": FLOW, "model": MODEL }]), "what the run left unsaid is left out: no rows of its own, no stack");
        assert_eq!(body["inputs"], json!([{ "kind": "solids", "blocks": { "ids": ["0000000000000000000000000000000b", "0000000000000000000000000000000c"] } }]));
    }

    #[test]
    fn its_own_rows_a_stack_and_a_table_read_in_place_of_blocks_are_kept() {
        let own = json!({ "filters": [], "columns": [{ "name": "roof_loss", "unit": "m" }], "rows": [{ "when": {}, "values": { "roof_loss": 0.1 } }] });
        let read = json!({ "table": "000000000000000000000000000000c7", "keys": { "block": "Block" } });
        let p = json!({ "blocks": [], "dataflow": FLOW, "layer": "L", "model": null, "stack": ["U", "L"], "parameters": own, "input": read, "add_ons": ["000000000000000000000000000000f2"], "sources": { "rd": { "from": "attribute", "attribute": "rd" } } });
        let (_, body, _) = run(json!({ "columns": [], "steps": [{ "kind": "script", "script": "000000000000000000000000000000e1" }] }), "r1", json!([reserves_run("r1", TABLE, p)]));
        assert_eq!(
            body["steps"],
            json!([
                { "kind": "reserves", "dataflow": FLOW, "add_ons": ["000000000000000000000000000000f2"], "stack": ["U", "L"], "parameters": own, "sources": { "rd": { "from": "attribute", "attribute": "rd" } } },
                { "kind": "script", "script": "000000000000000000000000000000e1" }
            ]),
            "the reserves step first, a step it had after it"
        );
        assert_eq!(body["inputs"], json!([{ "kind": "table", "table": "000000000000000000000000000000c7", "keys": { "block": "Block" } }]));
    }

    #[test]
    fn the_run_is_the_one_the_table_s_revision_came_from_not_one_undone_since() {
        // r1 made it, r2 ran it again with another model, r3 (undone) was a third: its revision is r2's.
        let again = json!({ "blocks": ["0000000000000000000000000000000b"], "dataflow": FLOW, "layer": "L", "model": "000000000000000000000000000000d2" });
        let undone = json!({ "blocks": [], "dataflow": "000000000000000000000000000000f9", "layer": "L" });
        let log = json!([reserves_run("r1", TABLE, params()), reserves_run("r2", TABLE, again), reserves_run("r3", TABLE, undone), { "event": "undo", "run": "r3", "at_unix_ms": 1 }]);
        let (_, body, _) = run(json!({ "columns": [] }), "r2", log);
        assert_eq!(body["steps"][0]["model"], json!("000000000000000000000000000000d2"));
        assert_eq!(body["inputs"][0]["blocks"]["ids"], json!(["0000000000000000000000000000000b"]));
    }

    #[test]
    fn values_entered_since_leave_the_last_reserves_run_before_them() {
        // r1 made it; e1 entered values into it, so its revision is e1's; a reserves run after that made another table.
        let log = json!([reserves_run("r1", TABLE, params()), other_run("e1", "table.enter", TABLE), reserves_run("r2", "000000000000000000000000000000a2", json!({ "dataflow": "000000000000000000000000000000f9", "layer": "L" }))]);
        let (said, body, _) = run(json!({ "columns": [] }), "e1", log);
        assert_eq!(said.len(), 1);
        assert_eq!(body["steps"][0]["dataflow"], json!(FLOW));
    }

    #[test]
    fn a_run_undone_before_values_were_entered_is_passed_over() {
        // r1 made it; r2 ran it again with another model and was undone; e1 then entered values, so its revision is e1's.
        let again = json!({ "blocks": ["0000000000000000000000000000000b"], "dataflow": FLOW, "layer": "L", "model": "000000000000000000000000000000d2" });
        let undo = json!({ "event": "undo", "run": "r2", "at_unix_ms": 1 });
        let log = json!([reserves_run("r1", TABLE, params()), reserves_run("r2", TABLE, again.clone()), undo.clone(), other_run("e1", "table.enter", TABLE)]);
        let (_, body, _) = run(json!({ "columns": [] }), "e1", log);
        assert_eq!(body["steps"][0]["model"], json!(MODEL), "r1's");
        // Put back before the entry, it is the one.
        let redo = json!({ "event": "redo", "run": "r2", "at_unix_ms": 2 });
        let log = json!([reserves_run("r1", TABLE, params()), reserves_run("r2", TABLE, again), undo, redo, other_run("e1", "table.enter", TABLE)]);
        let (_, body, _) = run(json!({ "columns": [] }), "e1", log);
        assert_eq!(body["steps"][0]["model"], json!("000000000000000000000000000000d2"), "r2's");
    }

    #[test]
    fn a_table_with_a_setup_or_no_reserves_run_is_left_byte_for_byte() {
        let leave = |body: &str, provenance: &str, log: Value| {
            let mut stored = Stored::new().with_run_log(Some(log.to_string()));
            let at = stored.push_with_attributes("table", "T", body.to_string(), "{}".to_string());
            stored.made_by(at, TABLE, provenance);
            assert!(setup_from_the_log(&mut stored).unwrap().is_empty());
            assert_eq!((stored.body(at), stored.rewritten()), (body, false));
        };
        let log = json!([reserves_run("r1", TABLE, params())]);
        // It has a reserves step already.
        leave(r#"{"columns":[ ],"steps":[{"kind":"reserves","dataflow":"000000000000000000000000000000f1"}]}"#, "r1", log.clone());
        // No reserves run wrote it: a CSV's table.
        leave(r#"{"columns":[ ],"inputs":[{"kind":"csv"}]}"#, "i1", json!([other_run("i1", "table.import", TABLE)]));
        // Its run's settings name no dataflow.
        leave(r#"{"columns":[ ]}"#, "r1", json!([reserves_run("r1", TABLE, json!({ "layer": "L" }))]));
        // The reader said no id for it, or the file has no run log.
        let mut stored = Stored::new().with_run_log(Some(log.to_string()));
        let at = stored.push("table", "T", r#"{"columns":[ ]}"#.to_string());
        assert!(setup_from_the_log(&mut stored).unwrap().is_empty());
        assert_eq!(stored.body(at), r#"{"columns":[ ]}"#);
        let mut stored = Stored::new();
        let at = stored.push_with_attributes("table", "T", r#"{"columns":[ ]}"#.to_string(), "{}".to_string());
        stored.made_by(at, TABLE, "r1");
        assert!(setup_from_the_log(&mut stored).unwrap().is_empty());
    }

    #[test]
    fn two_tables_are_said_together() {
        let other = "000000000000000000000000000000a2";
        let mut stored = Stored::new().with_run_log(Some(json!([reserves_run("r1", TABLE, params()), reserves_run("r2", other, params())]).to_string()));
        for (name, id, run) in [("Reserves Base", TABLE, "r1"), ("Reserves 50m", other, "r2")] {
            let at = stored.push_with_attributes("table", name, json!({ "columns": [] }).to_string(), "{}".to_string());
            stored.made_by(at, id, run);
        }
        assert_eq!(setup_from_the_log(&mut stored).unwrap(), ["2 reserves tables made before tables kept a setup hold the settings of the run that made them, their blocks named one by one (decision 0129): Reserves Base, Reserves 50m; save to keep it"]);
    }
}
