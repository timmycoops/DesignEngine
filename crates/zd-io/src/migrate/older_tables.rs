//! Version 2 to 3 (decision 0129, workstream 1): a table saved in an older form is rewritten in today's.
//!
//! Three forms, each on its own, so a table from any build between holds whichever it holds:
//!
//! - one `setup`, a reserves run's settings (before decision 0117), becomes the table's inputs and steps;
//! - a column's `add_up` and a calculated column's `adds`, in the names of before decision 0111 (`volume`, `mass`,
//!   `max`, `min`, a weight's `column`), become its `rule` in today's;
//! - a table with rows and no levels of its own takes them from its words columns, each with its positions in order,
//!   with what came from its input marked Source and a basis set where a field's name or weight says it plainly.
//!
//! This step has shipped: it works on JSON and on nothing of this build's types, and the orders it sorts by are its
//! own copies, so what it makes of an older file stays the same however the table model moves on.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::{Stored, TableValues};

/// The step: every table's body through the three rewrites, and a line a table on what was converted.
pub(super) fn older_tables(stored: &mut Stored) -> Result<Vec<String>, String> {
    let values = stored.values();
    let mut said = Vec::new();
    stored.each_body("table", |name, body| {
        let table = body.as_object_mut().ok_or("its body is not an object")?;
        let lists = setup_as_lists(table)?;
        let rules = rules_in_todays_names(table)?;
        let levels = levels_kept(table, values)?;
        if let Lists::Made { inputs, steps } = lists {
            said.push(format!("{name}: its setup is now {} and {} (Build a table, decision 0117); save to keep it", plural(inputs, "input"), plural(steps, "step")));
        }
        let mut parts = levels.words();
        if rules > 0 {
            parts.push(format!("the rules of {rules} fields kept as today's"));
        }
        if !parts.is_empty() {
            said.push(format!("{name}: converted as the project opened ({}); save to keep it", parts.join("; ")));
        }
        Ok(lists != Lists::None || rules > 0 || levels.changed)
    })?;
    Ok(said)
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("{n} {one}") } else { format!("{n} {one}s") }
}

/// What became of a table's `setup`.
#[derive(PartialEq)]
enum Lists {
    /// It had none.
    None,
    /// It had its lists already, or the setup was empty: the setup is dropped, as it was never read.
    Dropped,
    Made { inputs: usize, steps: usize },
}

/// Whether a list is there with something in it.
fn filled(table: &Map<String, Value>, key: &str) -> bool {
    table.get(key).and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}

/// A setup's own keys, as the builds that wrote one named them.
const SETUP_KEYS: [&str; 12] = ["dataflow", "add_ons", "tables", "blocks", "own_layer", "taken_from", "model", "stack", "parameters", "sources", "input", "row_dataflows"];

/// A `setup` as the table's inputs and steps (decision 0117, decision 12): its blocks the solids input, or the table it
/// reads the table input; its dataflow the reserves step, and its row dataflows the row steps after it, in their order.
fn setup_as_lists(table: &mut Map<String, Value>) -> Result<Lists, String> {
    let Some(setup) = table.remove("setup") else { return Ok(Lists::None) };
    if setup.is_null() || filled(table, "inputs") || filled(table, "steps") {
        return Ok(Lists::Dropped);
    }
    let setup = setup.as_object().ok_or("its setup is not an object")?;
    if let Some(key) = setup.keys().find(|k| !SETUP_KEYS.contains(&k.as_str())) {
        return Err(format!("its setup holds '{key}', which no build wrote"));
    }
    let given = |key: &str| setup.get(key).filter(|v| !v.is_null());
    let dataflow = given("dataflow").ok_or("its setup names no dataflow")?;
    let blocks = given("blocks").and_then(Value::as_object).ok_or("its setup has no blocks")?;

    let mut inputs = Vec::new();
    let picks_blocks = ["layers", "filter", "ids"].iter().any(|k| match blocks.get(*k) {
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        _ => false,
    });
    if given("input").is_none() || picks_blocks || given("own_layer").is_some() || given("taken_from").is_some() {
        let mut solids = Map::new();
        solids.insert("kind".into(), json!("solids"));
        solids.insert("blocks".into(), Value::Object(blocks.clone()));
        for key in ["own_layer", "taken_from"] {
            if let Some(v) = given(key) {
                solids.insert(key.into(), v.clone());
            }
        }
        inputs.push(Value::Object(solids));
    }
    if let Some(input) = given("input") {
        let mut read = input.as_object().ok_or("its setup's input is not an object")?.clone();
        read.insert("kind".into(), json!("table"));
        inputs.push(Value::Object(read));
    }

    let mut reserves = Map::new();
    reserves.insert("kind".into(), json!("reserves"));
    reserves.insert("dataflow".into(), dataflow.clone());
    for key in ["add_ons", "tables", "model", "stack", "parameters", "sources"] {
        if let Some(v) = given(key) {
            reserves.insert(key.into(), v.clone());
        }
    }
    let mut steps = vec![Value::Object(reserves)];
    for row in given("row_dataflows").and_then(Value::as_array).into_iter().flatten() {
        let mut step = row.as_object().ok_or("a row dataflow of its setup is not an object")?.clone();
        step.insert("kind".into(), json!("rows"));
        steps.push(Value::Object(step));
    }

    let made = Lists::Made { inputs: inputs.len(), steps: steps.len() };
    table.insert("inputs".into(), Value::Array(inputs));
    table.insert("steps".into(), Value::Array(steps));
    Ok(made)
}

/// Moves a rule kept under an older key to `rule`, and writes it in today's names. Returns whether it changed.
fn rule_under(holder: &mut Map<String, Value>, older: &str) -> Result<bool, String> {
    let mut changed = false;
    if let Some(rule) = holder.remove(older) {
        if holder.contains_key("rule") {
            return Err(format!("holds both '{older}' and 'rule'"));
        }
        holder.insert("rule".into(), rule);
        changed = true;
    }
    if let Some(rule) = holder.get_mut("rule") {
        changed |= todays_rule(rule)?;
    }
    Ok(changed)
}

/// A rule in today's names: `volume` and `mass` are weighted by the volume, `mass` times its density; `max` and `min`
/// are the same for all of it, the largest or smallest shown; a weight's `column` is its `field`.
fn todays_rule(rule: &mut Value) -> Result<bool, String> {
    let Some(held) = rule.as_object_mut() else { return Ok(false) };
    let today = match held.get("by").and_then(Value::as_str) {
        Some("volume") => json!({ "by": "weighted_by", "field": "volume" }),
        Some("mass") => {
            let density = held.get("density").and_then(Value::as_str).ok_or("a rule by mass names no density")?;
            json!({ "by": "weighted_by", "field": "volume", "times": density })
        }
        Some("max") => json!({ "by": "same", "total": "largest" }),
        Some("min") => json!({ "by": "same", "total": "smallest" }),
        Some("weighted_by") if held.contains_key("column") => {
            if held.contains_key("field") {
                return Err("a weight names both a 'column' and a 'field'".into());
            }
            let column = held.remove("column").unwrap_or(Value::Null);
            held.insert("field".into(), column);
            return Ok(true);
        }
        _ => return Ok(false),
    };
    *rule = today;
    Ok(true)
}

/// Every column's and calculated column's rule under `rule`, in today's names. Returns how many changed.
fn rules_in_todays_names(table: &mut Map<String, Value>) -> Result<usize, String> {
    let mut changed = 0;
    for (list, older) in [("columns", "add_up"), ("calculated", "adds")] {
        for column in table.get_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
            let Some(column) = column.as_object_mut() else { continue };
            let name = column.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
            if rule_under(column, older).map_err(|e| format!("its column '{name}' {e}"))? {
                changed += 1;
            }
        }
    }
    Ok(changed)
}

/// What a table with no levels of its own was given.
#[derive(Default)]
struct Kept {
    changed: bool,
    levels: Vec<String>,
    source: usize,
    basis: usize,
    unplaced: Vec<String>,
    duplicate: Option<String>,
}

impl Kept {
    /// What was done, a part each: counts and the fields to set, no values.
    fn words(&self) -> Vec<String> {
        let mut parts = Vec::new();
        if !self.levels.is_empty() {
            parts.push(format!("levels {} kept on the table", self.levels.join(" › ")));
        }
        if self.source > 0 {
            parts.push(format!("{} fields marked Source", self.source));
        }
        if self.basis > 0 {
            parts.push(format!("a basis set on {} fields", self.basis));
        }
        if !self.unplaced.is_empty() {
            let shown: Vec<&str> = self.unplaced.iter().take(8).map(String::as_str).collect();
            let more = if self.unplaced.len() > shown.len() { format!(" and {} more", self.unplaced.len() - shown.len()) } else { String::new() };
            parts.push(format!("{} fields need a basis set ({}{more})", self.unplaced.len(), shown.join(", ")));
        }
        if let Some(d) = &self.duplicate {
            parts.push(d.clone());
        }
        parts
    }
}

/// A table's values as a step reads them: in its own body (a folder's table, values and all) or in the file's entry its
/// body names (a `.zdp`'s).
enum Rows<'a> {
    InBody,
    InEntry(&'a str, &'a dyn TableValues),
}

/// A column as either form of body holds it. A `.zdp`'s header says `text` and what made it under `kind`; a folder's
/// column says words or numbers under `kind` and what made it under `made`.
struct Column {
    name: String,
    unit: String,
    text: bool,
    made: String,
}

impl Column {
    fn of(column: &Map<String, Value>, in_body: bool) -> Column {
        let word = |key: &str| column.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let text = if in_body { word("kind") == "text" } else { column.get("text").and_then(Value::as_bool).unwrap_or(false) };
        let made = word(if in_body { "made" } else { "kind" });
        Column { name: word("name"), unit: word("unit"), text, made: if made.is_empty() { "written".into() } else { made } }
    }
}

/// A mark to put on a column: which column, under which key, and what.
type Mark = (usize, &'static str, Value);

/// A table with rows and no levels of its own takes them from its words columns (decision 0111, decision 10): its
/// levels with their positions in order, what came from its input marked Source, and a basis where the field's name or
/// weight says it plainly. A table that keeps its own levels, or has no rows, is left as it is.
fn levels_kept(table: &mut Map<String, Value>, values: Option<&dyn TableValues>) -> Result<Kept, String> {
    if filled(table, "levels") {
        return Ok(Kept::default());
    }
    let (mut kept, levels, marks) = worked_out(table, values)?;
    kept.changed = !levels.is_empty() || !marks.is_empty();
    if !levels.is_empty() {
        table.insert("levels".into(), Value::Array(levels));
    }
    if let Some(columns) = table.get_mut("columns").and_then(Value::as_array_mut) {
        for (at, key, value) in marks {
            if let Some(column) = columns[at].as_object_mut() {
                column.insert(key.into(), value);
            }
        }
    }
    Ok(kept)
}

/// The levels [`levels_kept`] gives a table with rows and none of its own, as JSON, for the step from version 4
/// (decision 0129, workstream 3), which writes them onto tables made since this step ran. It reads this step's work
/// and changes none of it.
pub(super) fn levels_of_words(table: &Map<String, Value>, values: Option<&dyn TableValues>) -> Result<Vec<Value>, String> {
    worked_out(table, values).map(|(_, levels, _)| levels)
}

/// What [`levels_kept`] gives a table, worked out from it as it is: what to say, its levels, and the marks to put on
/// its columns.
fn worked_out(table: &Map<String, Value>, values: Option<&dyn TableValues>) -> Result<(Kept, Vec<Value>, Vec<Mark>), String> {
    let mut kept = Kept::default();
    let nothing = |kept| Ok((kept, Vec::new(), Vec::new()));
    let rows_in = match (table.get("entry").and_then(Value::as_str), values) {
        (Some(entry), Some(values)) => Rows::InEntry(entry, values),
        (Some(_), None) => return Err("its values are kept apart from it, and can't be read".into()),
        (None, _) => Rows::InBody,
    };
    let in_body = matches!(rows_in, Rows::InBody);
    let Some(held) = table.get("columns").and_then(Value::as_array).filter(|c| !c.is_empty()) else { return nothing(kept) };
    let columns: Vec<Column> = held.iter().map(|c| c.as_object().map(|c| Column::of(c, in_body)).ok_or("one of its columns is not an object")).collect::<Result<_, _>>()?;
    let rows = match &rows_in {
        Rows::InBody => held[0].get("values").and_then(Value::as_array).map_or(0, Vec::len),
        Rows::InEntry(entry, values) => values.rows(entry).ok_or_else(|| format!("{entry} is not in the file"))?,
    };
    if rows == 0 {
        return nothing(kept);
    }
    let words_of = |at: usize| -> Result<Vec<String>, String> {
        match &rows_in {
            Rows::InBody => Ok(held[at].get("values").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_str().unwrap_or_default().to_string()).collect()),
            Rows::InEntry(entry, values) => Ok(values.words(entry, &columns[at].name)?.into_iter().map(Option::unwrap_or_default).collect()),
        }
    };

    // The levels: its words columns outside any folder, but the case it's of, its nodes' names, which input a row came
    // from, and any a person entered. A table built from inputs with no reserves dataflow has the levels it's given,
    // never a guess.
    let reserves = table.get("steps").and_then(Value::as_array).is_some_and(|s| s.iter().any(|s| s.get("kind").and_then(Value::as_str) == Some("reserves")));
    let is_level = |c: &Column| !c.name.contains('\\') && !c.name.eq_ignore_ascii_case("case") && !c.name.eq_ignore_ascii_case("name") && c.name != "input" && matches!(c.made.as_str(), "written" | "source") && c.text;
    let guess: Vec<usize> = if filled(table, "inputs") && !reserves { Vec::new() } else { (0..columns.len()).filter(|&i| is_level(&columns[i])).collect() };
    let mut level_words: Vec<Vec<String>> = Vec::new();
    let mut levels = Vec::new();
    for &at in &guess {
        let words = words_of(at)?;
        let mut seen: Vec<String> = Vec::new();
        for w in &words {
            if !w.is_empty() && !seen.contains(w) {
                seen.push(w.clone());
            }
        }
        let positions = in_level_order(&columns[at].name, seen);
        let mut level = Map::new();
        level.insert("name".into(), json!(columns[at].name));
        if !positions.is_empty() {
            level.insert("positions".into(), json!(positions));
        }
        levels.push(Value::Object(level));
        kept.levels.push(columns[at].name.clone());
        level_words.push(words);
    }

    // What came from the input, and each field's basis.
    let made_key = if in_body { "made" } else { "kind" };
    let mut marks: Vec<Mark> = Vec::new();
    for (at, c) in columns.iter().enumerate() {
        if c.made == "written" && c.name.starts_with("Imported\\") {
            marks.push((at, made_key, json!("source")));
            kept.source += 1;
        }
        if held[at].get("basis").is_none_or(Value::is_null) && !c.text {
            let rule = held[at].get("rule");
            match plain_basis(c, rule) {
                Some(basis) => {
                    marks.push((at, "basis", json!(basis)));
                    kept.basis += 1;
                }
                None if rule.and_then(weight_times).is_some() || c.unit == "t" => kept.unplaced.push(c.name.clone()),
                None => {}
            }
        }
    }

    // Two nodes of one name: said, never fixed. A node's name is its `name` column's, else its levels' words joined,
    // leaving out the top levels every node shares.
    let names: Vec<String> = match columns.iter().position(|c| c.name == "name" && c.text) {
        Some(at) => words_of(at)?,
        None => {
            let shared = |w: &Vec<String>| w.iter().all(|x| *x == w[0]);
            let skip = level_words.iter().take(level_words.len().saturating_sub(1)).take_while(|w| shared(w)).count();
            (0..rows).map(|i| level_words[skip..].iter().map(|w| w[i].as_str()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_")).collect()
        }
    };
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (i, n) in names.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
        if let Some(j) = seen.insert(n, i) {
            kept.duplicate = Some(format!("two nodes are named {n}: rows {} and {}", j + 1, i + 1));
            break;
        }
    }
    Ok((kept, levels, marks))
}

/// The density a weighted or approximate rule's weight is worked with, where it names one.
fn weight_times(rule: &Value) -> Option<&str> {
    match rule.get("by").and_then(Value::as_str) {
        Some("weighted_by" | "approximate") => rule.get("times").and_then(Value::as_str),
        _ => None,
    }
}

/// The basis a field's name or weight says plainly (decision 0111, decision 5), if it does: a density or a tonnage by
/// its name, a quality by the density its weight is worked with.
fn plain_basis(c: &Column, rule: Option<&Value>) -> Option<&'static str> {
    let last = |n: &str| n.rsplit('\\').next().unwrap_or(n).to_ascii_lowercase();
    let by_name = |n: &str| -> Option<&'static str> {
        let n = last(n);
        if n.ends_with("_is") {
            Some("in_situ")
        } else if n.ends_with("_rom") {
            Some("as_received")
        } else if n.ends_with("_ad") || n.ends_with("_adt") || n == "rd" || n == "tonnes_ad_per_m3" {
            Some("air_dried")
        } else {
            None
        }
    };
    let weighted = rule.and_then(|r| r.get("by")).and_then(Value::as_str).is_some_and(|by| matches!(by, "weighted_by" | "approximate"));
    if weighted {
        return match rule.and_then(weight_times) {
            Some(times) => by_name(times),
            None => by_name(&c.name),
        };
    }
    if c.unit != "t" {
        return None;
    }
    let top = c.name.split('\\').next().unwrap_or("").to_ascii_lowercase();
    by_name(&c.name).or(match (last(&c.name).as_str(), top.as_str()) {
        ("tonnes", "insitu" | "in situ") => Some("in_situ"),
        ("tonnes", "rom") => Some("as_received"),
        _ => None,
    })
}

/// A level's words in the order a table first lists them: a seam as the rows hold it (the stack's order, top down), a
/// bench top down by its RL, any other level in natural order (B2 before B10).
fn in_level_order(level: &str, mut words: Vec<String>) -> Vec<String> {
    if level.eq_ignore_ascii_case("seam") || level.eq_ignore_ascii_case("horizon") {
        return words;
    }
    if level.eq_ignore_ascii_case("bench") {
        words.sort_by(|a, b| {
            let (x, y) = (bench_place(a), bench_place(b));
            x.0.cmp(&y.0).then(x.1.total_cmp(&y.1))
        });
    } else {
        words.sort_by(|a, b| natural(a, b));
    }
    words
}

/// Where a bench sorts, top down: above the levels first, then the numbers highest first, then below them.
fn bench_place(n: &str) -> (u8, f64) {
    if let Ok(rl) = n.parse::<f64>() {
        (1, -rl)
    } else if let Some(rl) = n.strip_prefix("above ").and_then(|r| r.parse::<f64>().ok()) {
        (0, -rl)
    } else if let Some(rl) = n.strip_prefix("below ").and_then(|r| r.parse::<f64>().ok()) {
        (2, -rl)
    } else {
        (2, 0.0)
    }
}

/// Words in natural order: runs of digits by their number (B2 before B10), the rest by letter, case aside.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let (mut m, mut n) = (String::new(), String::new());
                while let Some(c) = x.peek().copied().filter(char::is_ascii_digit) {
                    m.push(c);
                    x.next();
                }
                while let Some(c) = y.peek().copied().filter(char::is_ascii_digit) {
                    n.push(c);
                    y.next();
                }
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let order = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(p), Some(q)) => {
                let order = p.to_ascii_lowercase().cmp(&q.to_ascii_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                x.next();
                y.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MIGRATIONS, migrate};
    use super::*;

    /// A `.zdp`'s table values for these tests: each entry's rows, and its words columns.
    #[derive(Default)]
    struct Entries {
        rows: HashMap<String, usize>,
        words: HashMap<(String, String), Vec<Option<String>>>,
    }

    impl Entries {
        fn with(mut self, entry: &str, column: &str, words: &[&str]) -> Entries {
            self.rows.insert(entry.into(), words.len());
            self.words.insert((entry.into(), column.into()), words.iter().map(|w| (!w.is_empty()).then(|| w.to_string())).collect());
            self
        }
    }

    impl TableValues for Entries {
        fn rows(&self, entry: &str) -> Option<usize> {
            self.rows.get(entry).copied()
        }

        fn words(&self, entry: &str, column: &str) -> Result<Vec<Option<String>>, String> {
            self.words.get(&(entry.to_string(), column.to_string())).cloned().ok_or_else(|| format!("{entry}: no column '{column}'"))
        }
    }

    /// One table through this build's steps from version 2: its body after, what was said, and whether it changed.
    fn brought_up(body: Value, values: Option<&dyn TableValues>) -> Result<(Value, Vec<String>, bool), String> {
        let mut stored = match values {
            Some(v) => Stored::new().with_values(v),
            None => Stored::new(),
        };
        let at = stored.push("table", "Base", body.to_string());
        let said = migrate(&mut stored, 2, MIGRATIONS)?;
        Ok((serde_json::from_str(stored.body(at)).unwrap(), said, stored.rewritten()))
    }

    fn up(body: Value) -> (Value, Vec<String>, bool) {
        brought_up(body, None).unwrap()
    }

    #[test]
    fn a_setup_becomes_the_tables_inputs_and_steps() {
        // As the builds from 0110 to 0116 wrote one: its own layer, where it took its solids from, two row dataflows.
        let setup = json!({
            "dataflow": "d1", "add_ons": ["d2"], "tables": ["p1", "p2"],
            "blocks": { "layers": ["own"] }, "own_layer": "own", "taken_from": { "layers": ["design"], "filter": { "strip": "1-6" }, "moved": true },
            "model": "m1", "stack": ["U", "L"], "parameters": { "filters": [], "columns": [], "rows": [] }, "sources": { "dip": { "from": "parameter", "column": "design_dip" } },
            "row_dataflows": [{ "dataflow": "r1" }, { "dataflow": "r2", "tables": ["p3"], "range": { "strip": "1-3" } }]
        });
        let (table, said, changed) = up(json!({ "columns": [], "setup": setup }));
        assert!(changed && table.get("setup").is_none());
        assert_eq!(table["inputs"], json!([{ "kind": "solids", "blocks": { "layers": ["own"] }, "own_layer": "own", "taken_from": { "layers": ["design"], "filter": { "strip": "1-6" }, "moved": true } }]));
        assert_eq!(
            table["steps"],
            json!([
                { "kind": "reserves", "dataflow": "d1", "add_ons": ["d2"], "tables": ["p1", "p2"], "model": "m1", "stack": ["U", "L"], "parameters": { "filters": [], "columns": [], "rows": [] }, "sources": { "dip": { "from": "parameter", "column": "design_dip" } } },
                { "kind": "rows", "dataflow": "r1" },
                { "kind": "rows", "dataflow": "r2", "tables": ["p3"], "range": { "strip": "1-3" } }
            ])
        );
        assert_eq!(said, vec!["Base: its setup is now 1 input and 3 steps (Build a table, decision 0117); save to keep it"]);
    }

    #[test]
    fn a_setup_that_reads_a_table_makes_a_table_input_and_solids_only_where_it_picked_some() {
        let input = json!({ "table": "t9", "map": { "volume": "vol" } });
        // It picks no blocks: the table it reads is its one input.
        let (table, ..) = up(json!({ "columns": [], "setup": { "dataflow": "d1", "blocks": {}, "input": input } }));
        assert_eq!(table["inputs"], json!([{ "kind": "table", "table": "t9", "map": { "volume": "vol" } }]));
        assert_eq!(table["steps"], json!([{ "kind": "reserves", "dataflow": "d1" }]));
        // Empty lists pick none either.
        let (table, ..) = up(json!({ "columns": [], "setup": { "dataflow": "d1", "blocks": { "layers": [], "filter": {}, "ids": [] }, "input": input } }));
        assert_eq!(table["inputs"].as_array().unwrap().len(), 1);
        // It picks blocks as well: the solids first, then the table.
        let (table, said, _) = up(json!({ "columns": [], "setup": { "dataflow": "d1", "blocks": { "ids": ["b1"] }, "input": input } }));
        assert_eq!(table["inputs"], json!([{ "kind": "solids", "blocks": { "ids": ["b1"] } }, { "kind": "table", "table": "t9", "map": { "volume": "vol" } }]));
        assert_eq!(said, vec!["Base: its setup is now 2 inputs and 1 step (Build a table, decision 0117); save to keep it"]);
        // No table read and no blocks picked: the solids input, picking none, as a setup always had one.
        let (table, ..) = up(json!({ "columns": [], "setup": { "dataflow": "d1", "blocks": {} } }));
        assert_eq!(table["inputs"], json!([{ "kind": "solids", "blocks": {} }]));
    }

    #[test]
    fn a_setup_beside_lists_was_never_read_and_is_dropped() {
        let lists = json!({ "columns": [], "inputs": [{ "kind": "by_hand" }], "steps": [], "setup": { "dataflow": "d1", "blocks": {} } });
        let (table, said, changed) = up(lists);
        assert_eq!(table, json!({ "columns": [], "inputs": [{ "kind": "by_hand" }], "steps": [] }));
        assert!(changed && said.is_empty());
        let (table, said, _) = up(json!({ "columns": [], "setup": null }));
        assert_eq!(table, json!({ "columns": [] }));
        assert!(said.is_empty());
    }

    #[test]
    fn a_setup_this_step_cannot_read_stops_the_open() {
        let refused = |setup: Value| brought_up(json!({ "columns": [], "setup": setup }), None).unwrap_err();
        assert_eq!(refused(json!({ "blocks": {} })), "a file of version 2 could not be brought to version 3: table 'Base': its setup names no dataflow");
        assert!(refused(json!({ "dataflow": "d1" })).ends_with("its setup has no blocks"));
        assert!(refused(json!({ "dataflow": "d1", "blocks": {}, "seams": ["U"] })).ends_with("its setup holds 'seams', which no build wrote"));
    }

    #[test]
    fn rules_are_written_in_todays_names() {
        let column = |rule: Value| json!({ "name": "f", "kind": "number", "values": [], "add_up": rule });
        let today = |rule: Value| up(json!({ "columns": [column(rule)] })).0["columns"][0].clone();
        let named = |rule: Value| json!({ "name": "f", "kind": "number", "values": [], "rule": rule });
        assert_eq!(today(json!({ "by": "sum" })), named(json!({ "by": "sum" })));
        assert_eq!(today(json!({ "by": "volume" })), named(json!({ "by": "weighted_by", "field": "volume" })));
        assert_eq!(today(json!({ "by": "mass", "density": "rd_is" })), named(json!({ "by": "weighted_by", "field": "volume", "times": "rd_is" })));
        assert_eq!(today(json!({ "by": "max" })), named(json!({ "by": "same", "total": "largest" })));
        assert_eq!(today(json!({ "by": "min" })), named(json!({ "by": "same", "total": "smallest" })));
        assert_eq!(today(json!({ "by": "ratio", "of": "waste", "per": "coal" })), named(json!({ "by": "ratio", "of": "waste", "per": "coal" })));

        // A calculated column's `adds`, and a weight's `column`.
        let calculated = |adds: Value| up(json!({ "columns": [], "calculated": [{ "name": "c", "script": "", "adds": adds }] })).0["calculated"][0].clone();
        assert_eq!(calculated(json!({ "by": "from_inputs" })), json!({ "name": "c", "script": "", "rule": { "by": "from_inputs" } }));
        assert_eq!(calculated(json!({ "by": "max" })), json!({ "name": "c", "script": "", "rule": { "by": "same", "total": "largest" } }));
        assert_eq!(calculated(json!({ "by": "weighted_by", "column": "Insitu\\Coal\\volume" })), json!({ "name": "c", "script": "", "rule": { "by": "weighted_by", "field": "Insitu\\Coal\\volume" } }));

        // A rule both ways, or a mass with no density, is refused, naming the column.
        let e = brought_up(json!({ "columns": [{ "name": "ash", "add_up": { "by": "sum" }, "rule": { "by": "sum" } }] }), None).unwrap_err();
        assert!(e.ends_with("table 'Base': its column 'ash' holds both 'add_up' and 'rule'"), "{e}");
        let e = brought_up(json!({ "columns": [{ "name": "ash", "add_up": { "by": "mass" } }] }), None).unwrap_err();
        assert!(e.ends_with("its column 'ash' a rule by mass names no density"), "{e}");
    }

    /// A folder's table, values and all: strips 10, 2 and 1, blocks B1, B10 and B2, seams as the rows hold them.
    fn with_values() -> Value {
        let words = |name: &str, values: &[&str]| json!({ "name": name, "kind": "text", "values": values });
        let numbers = |name: &str, unit: &str| json!({ "name": name, "unit": unit, "kind": "number", "values": [1.0, 2.0, 3.0, 4.0] });
        let mut entered = words("comment", &["a", "b", "c", "d"]);
        entered["made"] = json!("entered");
        json!({ "columns": [
            words("case", &["Base", "Base", "Base", "Base"]),
            words("pit", &["Pit", "Pit", "Pit", "Pit"]),
            words("strip", &["10", "2", "2", "1"]),
            words("block", &["B10", "B2", "B2", "B1"]),
            words("seam", &["U", "U", "L", "M"]),
            words("bench", &["90", "above 100", "below 90", "100"]),
            words("Insitu\\process", &["Dragline", "Truck", "Truck", "Truck"]),
            entered,
            numbers("Imported\\Coal\\volume", "m3"),
            numbers("Insitu\\Coal\\tonnes", "t"),
        ] })
    }

    #[test]
    fn a_table_with_rows_and_no_levels_takes_them_from_its_words_columns() {
        let (table, said, changed) = up(with_values());
        assert!(changed);
        // The case, a column in a folder and one a person entered are no levels. Strips and blocks in natural order (2
        // before 10), seams as the rows hold them, benches top down.
        assert_eq!(
            table["levels"],
            json!([
                { "name": "pit", "positions": ["Pit"] },
                { "name": "strip", "positions": ["1", "2", "10"] },
                { "name": "block", "positions": ["B1", "B2", "B10"] },
                { "name": "seam", "positions": ["U", "L", "M"] },
                { "name": "bench", "positions": ["above 100", "100", "90", "below 90"] }
            ])
        );
        assert_eq!(table["columns"][8]["made"], json!("source"));
        assert_eq!(table["columns"][9]["basis"], json!("in_situ"));
        assert_eq!(table["columns"][4]["values"], json!(["U", "U", "L", "M"]), "values as they were");
        assert_eq!(said, vec!["Base: converted as the project opened (levels pit › strip › block › seam › bench kept on the table; 1 fields marked Source; a basis set on 1 fields); save to keep it"]);
    }

    #[test]
    fn a_zdp_tables_levels_are_read_from_its_values_entry() {
        let header = |name: &str| json!({ "name": name, "text": true });
        let body = json!({ "entry": "tables/a.parquet", "columns": [header("strip"), header("seam"), { "name": "note", "text": true, "kind": "entered" }, { "name": "Imported\\grade" }, { "name": "rd", "unit": "t/m3", "add_up": { "by": "volume" } }] });
        let values = Entries::default().with("tables/a.parquet", "strip", &["3", "3", "", "12"]).with("tables/a.parquet", "seam", &["B", "A", "B", "A"]);
        let (table, said, _) = brought_up(body.clone(), Some(&values)).unwrap();
        assert_eq!(table["levels"], json!([{ "name": "strip", "positions": ["3", "12"] }, { "name": "seam", "positions": ["B", "A"] }]));
        // A header says what made it under `kind`, and the density's basis comes from its name.
        assert_eq!(table["columns"][3], json!({ "name": "Imported\\grade", "kind": "source" }));
        assert_eq!(table["columns"][4], json!({ "name": "rd", "unit": "t/m3", "rule": { "by": "weighted_by", "field": "volume" }, "basis": "air_dried" }));
        assert_eq!(said, vec!["Base: converted as the project opened (levels strip › seam kept on the table; 1 fields marked Source; a basis set on 1 fields; the rules of 1 fields kept as today's); save to keep it"]);
        // Its values can't be read: the open stops, nothing guessed.
        assert!(brought_up(body.clone(), None).unwrap_err().ends_with("its values are kept apart from it, and can't be read"));
        assert!(brought_up(body, Some(&Entries::default())).unwrap_err().ends_with("tables/a.parquet is not in the file"));
    }

    #[test]
    fn a_table_that_keeps_its_levels_or_has_no_rows_or_is_built_from_inputs_is_left_alone() {
        // Its own levels: nothing of it is touched, not even a field whose basis its name says.
        let mut own = with_values();
        own["levels"] = json!([{ "name": "strip" }]);
        assert_eq!(up(own.clone()), (own, Vec::new(), false));
        // No rows.
        let empty = json!({ "columns": [{ "name": "strip", "kind": "text", "values": [] }, { "name": "Insitu\\Coal\\tonnes", "unit": "t", "kind": "number", "values": [] }] });
        assert_eq!(up(empty.clone()), (empty, Vec::new(), false));
        let none = json!({ "entry": "tables/a.parquet", "columns": [] });
        assert_eq!(brought_up(none.clone(), Some(&Entries::default())).unwrap(), (none, Vec::new(), false));
        // Built from inputs with no reserves dataflow (decision 0117): every words field would be a level, so none is
        // guessed. What came from the input and each plain basis are still marked.
        let mut built = with_values();
        built["inputs"] = json!([{ "kind": "csv", "file": "blocks.csv" }]);
        let (table, said, _) = up(built.clone());
        assert!(table.get("levels").is_none());
        assert_eq!(said, vec!["Base: converted as the project opened (1 fields marked Source; a basis set on 1 fields); save to keep it"]);
        // With a reserves dataflow among its steps, its words columns are its levels as before.
        built["steps"] = json!([{ "kind": "reserves", "dataflow": "d1" }]);
        assert_eq!(up(built).0["levels"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn a_basis_is_set_only_where_the_name_or_the_weight_says_it_plainly() {
        let field = |name: &str, unit: &str, rule: Value| json!({ "name": name, "unit": unit, "kind": "number", "values": [1.0], "rule": rule });
        let sum = json!({ "by": "sum" });
        let by = |times: &str| json!({ "by": "weighted_by", "field": "volume", "times": times });
        let cases = [
            (field("Insitu\\Coal\\tonnes", "t", sum.clone()), Some("in_situ")),
            (field("In situ\\Coal\\tonnes", "t", sum.clone()), Some("in_situ")),
            (field("ROM\\Coal\\tonnes", "t", sum.clone()), Some("as_received")),
            (field("Coal\\tonnes_adt", "t", sum.clone()), Some("air_dried")),
            (field("Product\\tonnes", "t", sum.clone()), None),
            (field("Insitu\\Coal\\volume", "m3", sum.clone()), None),
            (field("Insitu\\Coal\\rd", "t/m3", json!({ "by": "weighted_by", "field": "volume" })), Some("air_dried")),
            (field("Insitu\\Coal\\rd_is", "t/m3", json!({ "by": "weighted_by", "field": "volume" })), Some("in_situ")),
            (field("ROM\\Coal\\rd_rom", "t/m3", json!({ "by": "weighted_by", "field": "volume" })), Some("as_received")),
            (field("Insitu\\Coal\\ash", "%", by("rd")), Some("air_dried")),
            (field("Insitu\\Coal\\mis", "%", by("Insitu\\Coal\\rd_is")), Some("in_situ")),
            (field("Insitu\\Coal\\csn", "", json!({ "by": "approximate", "field": "volume", "times": "rd_rom" })), Some("as_received")),
            (field("Insitu\\Coal\\odd", "%", by("grade")), None),
            (field("Insitu\\Coal\\thickness", "m", json!({ "by": "same", "total": "largest" })), None),
        ];
        for (column, basis) in &cases {
            let (table, ..) = up(json!({ "columns": [column] }));
            assert_eq!(table["columns"][0].get("basis").and_then(Value::as_str), *basis, "{}", column["name"]);
        }
        // A basis a field already has is kept, and the tonnages and weighted qualities with none are named to be set.
        let mut set = cases[0].0.clone();
        set["basis"] = json!("dry");
        let (table, said, _) = up(json!({ "columns": [set, cases[4].0, cases[12].0, cases[5].0] }));
        assert_eq!(table["columns"][0]["basis"], json!("dry"));
        assert_eq!(said, vec!["Base: converted as the project opened (2 fields need a basis set (Product\\tonnes, Insitu\\Coal\\odd)); save to keep it"]);
    }

    #[test]
    fn two_nodes_of_one_name_are_said_and_left() {
        let words = |name: &str, values: &[&str]| json!({ "name": name, "kind": "text", "values": values });
        // By their levels' words, the pit every node shares left out: 3_B1 twice.
        let (_, said, _) = up(json!({ "columns": [words("pit", &["Pit", "Pit", "Pit"]), words("strip", &["3", "3", "4"]), words("block", &["B1", "B1", "B1"])] }));
        assert_eq!(said, vec!["Base: converted as the project opened (levels pit › strip › block kept on the table; two nodes are named 3_B1: rows 1 and 2); save to keep it"]);
        // By their `name` column where the table has one, which is no level.
        let (table, said, _) = up(json!({ "columns": [words("strip", &["3", "3", "4"]), words("name", &["a", "b", "a"])] }));
        assert_eq!(table["levels"], json!([{ "name": "strip", "positions": ["3", "4"] }]));
        assert_eq!(said, vec!["Base: converted as the project opened (levels strip kept on the table; two nodes are named a: rows 1 and 3); save to keep it"]);
    }

    #[test]
    fn a_table_in_todays_form_stays_byte_for_byte() {
        let body = r#"{"entry":"tables/a.parquet","columns":[{"name":"strip","text":true},{"name":"Insitu\\Coal\\tonnes","unit":"t","rule":{"by":"sum"}}],"calculated":[{"name":"ratio","script":"","rule":{"by":"from_inputs"}}],"inputs":[{"kind":"solids","blocks":{}}],"steps":[{"kind":"reserves","dataflow":"d1"}],"levels":[{"name":"strip","positions":["1","2"]}]}"#;
        let mut stored = Stored::new();
        let at = stored.push("table", "Base", body.to_string());
        // A parameter table's body is a table of another kind, and is not this step's.
        let other = stored.push("parameter_table", "Rates", r#"{"columns":[],"setup":1}"#.to_string());
        assert!(migrate(&mut stored, 2, MIGRATIONS).unwrap().is_empty());
        assert_eq!((stored.body(at), stored.body(other)), (body, r#"{"columns":[],"setup":1}"#));
        assert!(!stored.rewritten());
        // And a file of this version goes through nothing.
        let mut stored = Stored::new();
        stored.push("table", "Base", r#"{"columns":[],"setup":{}}"#.to_string());
        assert!(migrate(&mut stored, 3, MIGRATIONS).unwrap().is_empty());
    }

    #[test]
    fn words_sort_in_the_orders_a_table_first_lists_them() {
        let order = |level: &str, words: &[&str]| in_level_order(level, words.iter().map(|w| w.to_string()).collect());
        assert_eq!(order("block", &["B10", "B2", "b1", "B02", "A"]), ["A", "b1", "B2", "B02", "B10"]);
        assert_eq!(order("strip", &["12", "3", "1"]), ["1", "3", "12"]);
        assert_eq!(order("Seam", &["U", "L", "A"]), ["U", "L", "A"]);
        assert_eq!(order("horizon", &["2", "1"]), ["2", "1"]);
        assert_eq!(order("Bench", &["below 80", "100", "spoil", "above 120", "80", "120"]), ["above 120", "120", "100", "80", "below 80", "spoil"]);
    }

    #[test]
    fn bringing_up_a_large_table_is_quick() {
        // 140,000 leaves (the large mine's blocks) under three levels, as a `.zdp` holds them, and 60 fields.
        let rows = 140_000;
        let mut values = Entries::default();
        values.rows.insert("t".into(), rows);
        let level = |f: &dyn Fn(usize) -> String| (0..rows).map(|i| Some(f(i))).collect::<Vec<_>>();
        values.words.insert(("t".into(), "strip".into()), level(&|i| format!("{}", i / 7_000)));
        values.words.insert(("t".into(), "block".into()), level(&|i| format!("B{}", (i / 20) % 350)));
        values.words.insert(("t".into(), "seam".into()), level(&|i| format!("S{}", i % 20)));
        let mut columns: Vec<Value> = ["strip", "block", "seam"].iter().map(|n| json!({ "name": n, "text": true })).collect();
        columns.extend((0..60).map(|f| json!({ "name": format!("Insitu\\Coal\\f{f}"), "unit": "t", "add_up": { "by": "sum" } })));
        let start = std::time::Instant::now();
        let (table, said, _) = brought_up(json!({ "entry": "t", "columns": columns }), Some(&values)).unwrap();
        let ms = start.elapsed().as_secs_f64() * 1e3;
        println!("brought up {rows} leaves under 3 levels and 60 fields in {ms:.0} ms");
        let positions = |level: usize| table["levels"][level]["positions"].as_array().unwrap().len();
        assert_eq!((positions(0), positions(1), positions(2)), (20, 350, 20));
        // Tonnages whose names say no basis: none is guessed, and the first eight are named to be set.
        assert!(table["columns"][3].get("basis").is_none());
        assert!(said[0].contains("60 fields need a basis set (Insitu\\Coal\\f0, ") && said[0].contains("Insitu\\Coal\\f7 and 52 more); the rules of 60 fields kept as today's"), "{}", said[0]);
        assert!(ms < 10_000.0, "{ms} ms");
    }
}
