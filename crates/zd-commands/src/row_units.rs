//! A table row as a unit (decision 0129, workstream 4, `docs/decisions/0129-one-table-model.md`): the one way a row of a
//! table is handed to a formula, for a calculated column (0099), a row dataflow's formula step (0115) and an object
//! script. What a row's parameter rows are matched on, the parameters that gives, the cells a formula reads, and the
//! batches a formula is run in were each written three times, and a calculated column matched on a row's words only.
//!
//! A row's parameters are the first row of its tables that fits the row's words and numbers and holds the column.

use std::collections::HashSet;
use std::sync::Arc;

use zd_core::ranges::{RANGE_KEY, Ranges};
use zd_core::{AttrValue, Attributes, ColumnValues, ParamValue, ParameterTable, Table, TableColumn};
use zd_script::{ColumnInput, Formula, Problem, ScriptValue, UnitInput, UnitSets, Values};

/// How many units a formula is run on at once; a batch it stops in is run again a unit at a time.
pub const BATCH: usize = 256;

/// The columns these tables' rows can filter on, lower case: each table's filters and every row's own. A row's
/// attributes need hold only these to be matched.
pub fn filter_keys(tables: &[Arc<ParameterTable>]) -> HashSet<String> {
    let mut keys = HashSet::new();
    for t in tables {
        keys.extend(t.filters.iter().map(|k| k.to_lowercase()));
        for r in &t.rows {
            keys.extend(r.when.keys().map(|k| k.to_lowercase()));
        }
    }
    keys
}

/// Whether any parameter table looked up by name has a row that names a range (0157), so a record passed to `lookup` must
/// carry those it's in.
pub fn names_ranges(named: &[(String, zd_script::LookedUp)]) -> bool {
    named.iter().any(|(_, t)| matches!(t, zd_script::LookedUp::Parameters(p) if p.names_a_range()))
}

/// Refuses a parameter row naming a range the table it's read for hasn't (0157), by its table, where known, and its row:
/// read on, the row would fit nothing and the value under it be taken without a word.
pub fn check_ranges<'a>(ranges: &[zd_core::Range], tables: impl IntoIterator<Item = (&'a str, &'a ParameterTable)>) -> Result<(), String> {
    for (name, t) in tables {
        for (i, r) in t.rows.iter().enumerate() {
            zd_core::ranges::check(ranges, &r.when, None).map_err(|e| format!("{name} row {}: {e}", i + 1))?;
        }
    }
    Ok(())
}

/// A row's words and numbers as attributes: what a range or a step's filter fits, and what its parameter rows are matched
/// on. Only the columns `keys` names (lower case), where given; the ranges the row is in among them, where they name
/// `range` (0157). An empty cell gives nothing.
pub fn row_attributes(table: &Table, row: usize, keys: Option<&HashSet<String>>) -> Attributes {
    let mut a = Attributes::new();
    for c in table.columns.iter().filter(|c| keys.is_none_or(|k| k.contains(&c.name.to_lowercase()))) {
        match &c.values {
            ColumnValues::Text(v) => {
                if let Some(w) = v[row].as_deref().filter(|w| !w.is_empty()) {
                    a.insert(c.name.clone(), AttrValue::Text(w.to_string()));
                }
            }
            ColumnValues::Number(v) => {
                if let Some(x) = v[row] {
                    a.insert(c.name.clone(), AttrValue::Number(x));
                }
            }
        }
    }
    with_ranges(table, a, keys, |read| row_attributes(table, row, Some(read)))
}

/// Attributes with the ranges the row or group is in, where `keys` name `range` (0157): judged by what the table's ranges
/// read, which `of` gives.
fn with_ranges(table: &Table, a: Attributes, keys: Option<&HashSet<String>>, of: impl Fn(&HashSet<String>) -> Attributes) -> Attributes {
    if !keys.is_some_and(|k| k.contains(RANGE_KEY)) {
        return a;
    }
    let ranges = Ranges::of(table);
    let read: HashSet<String> = ranges.read_by().into_iter().filter(|k| k != RANGE_KEY).collect();
    let held = ranges.carrying(&of(&read)).get(RANGE_KEY).cloned().expect("always carried");
    let mut a = a;
    a.insert(RANGE_KEY.into(), held);
    a
}

/// A group of rows' attributes, for a subtotal worked from the group's own inputs: a column's word or number only where
/// every row of the group holds the same one (Tim, 2026-12-15). A column the rows differ on, or one any row leaves empty,
/// gives nothing, so a parameter row that filters on it doesn't fit the group.
pub fn group_attributes(table: &Table, rows: &[usize], keys: Option<&HashSet<String>>) -> Attributes {
    let mut a = Attributes::new();
    let Some((&first, rest)) = rows.split_first() else { return a };
    for c in table.columns.iter().filter(|c| keys.is_none_or(|k| k.contains(&c.name.to_lowercase()))) {
        match &c.values {
            ColumnValues::Text(v) => {
                let word = v[first].as_deref().filter(|w| !w.is_empty());
                if let Some(w) = word.filter(|w| rest.iter().all(|&r| v[r].as_deref() == Some(*w))) {
                    a.insert(c.name.clone(), AttrValue::Text(w.to_string()));
                }
            }
            ColumnValues::Number(v) => {
                if let Some(x) = v[first].filter(|x| rest.iter().all(|&r| v[r] == Some(*x))) {
                    a.insert(c.name.clone(), AttrValue::Number(x));
                }
            }
        }
    }
    with_ranges(table, a, keys, |read| group_attributes(table, rows, Some(read)))
}

/// A parameter's value as a formula reads it.
pub fn parameter_value(v: &ParamValue) -> ScriptValue {
    match v {
        ParamValue::Number(x) => ScriptValue::Number(*x),
        ParamValue::Text(w) => ScriptValue::Text(w.clone()),
    }
}

/// The parameters for a thing carrying these attributes: each value column of the tables, read in order, from the first
/// row that fits and holds it; none where no row does.
pub fn parameters_for(tables: &[Arc<ParameterTable>], attributes: &Attributes) -> Values {
    let refs: Vec<&ParameterTable> = tables.iter().map(|t| t.as_ref()).collect();
    let mut out: Vec<(&str, ScriptValue)> = Vec::new();
    for t in tables {
        for c in &t.columns {
            if out.iter().any(|(n, _)| *n == c.name) {
                continue;
            }
            let value = ParameterTable::lookup_in(&refs, attributes, &c.name).map_or(ScriptValue::None, |f| parameter_value(f.value));
            out.push((c.name.as_str(), value));
        }
    }
    zd_script::values(out)
}

/// The ways a formula writes a column's name in quotes: either quote, its backslashes doubled, or left as they are.
fn quoted(name: &str) -> Vec<String> {
    let doubled = name.replace('\\', "\\\\");
    let mut ways = Vec::new();
    for q in ['"', '\''] {
        ways.push(format!("{q}{}{q}", doubled.replace(q, &format!("\\{q}"))));
        if name.contains('\\') {
            ways.push(format!("{q}{name}{q}"));
        }
    }
    ways
}

/// Whether a formula names a column in quotes, as it must one with a space or a folder: `row["ROM ratio"]`. A scan of
/// its dotted names (`Formula::fields_read`) doesn't see these.
pub fn names_in_quotes(script: &str, column: &str) -> bool {
    quoted(column).iter().any(|q| script.contains(q.as_str()))
}

/// Whether a formula reads a column of its own row in quotes: `row["ROM ratio"]`, `row.above["cost"]` or
/// `getattr(row, "cost", 0)`. Not where it's only set, nor a name in quotes that's another thing's (a lookup's column).
pub(crate) fn read_in_quotes(script: &str, column: &str) -> bool {
    let Some(row) = zd_script::unit_name(script) else { return false };
    let code: String = script.lines().map(without_comment).collect::<Vec<_>>().join("\n");
    // The name just before: the row, or a part of it (`row.above`).
    let its_own = |before: &str| {
        let at = before.rfind(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.'))).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
        before[at..].strip_prefix(row.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    quoted(column).iter().any(|q| {
        code.match_indices(q.as_str()).any(|(at, w)| {
            let (before, after) = (code[..at].trim_end(), code[at + w.len()..].trim_start());
            if let Some(before) = before.strip_suffix('[') {
                let set = after.strip_prefix(']').is_some_and(|a| a.trim_start().starts_with('=') && !a.trim_start().starts_with("=="));
                return its_own(before.trim_end()) && !set;
            }
            let Some(before) = before.strip_suffix(',') else { return false };
            let asked = before.trim_end();
            its_own(asked) && ["getattr", "hasattr"].iter().any(|f| asked.rfind('(').is_some_and(|open| asked[..open].trim_end().ends_with(f)))
        })
    })
}

/// Whether a formula may read a column of its row that its source doesn't name: by a name worked out as it runs
/// (`row[name]`, `getattr(row, name)`), or in a function its row is handed to. It's then given every column: one it isn't
/// given reads as empty, and nothing would say so.
pub fn reads_names_worked_out(script: &str) -> bool {
    let code: String = script.lines().map(without_comment).collect::<Vec<_>>().join("\n");
    let Some(row) = code.lines().find_map(|l| l.trim_start().strip_prefix("def formula(")).and_then(|l| l.split([',', ')', ':']).next()).map(str::trim).filter(|w| !w.is_empty()) else {
        return false;
    };
    let named = |after: &str| after.trim_start().starts_with(['"', '\'']);
    let whole = |at: usize| !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
    // A name in quotes that ends the brackets: `row["Wash\\" + name]` starts with quotes and is worked out all the same.
    let alone = |after: &str, end: char| {
        let after = after.trim_start();
        let Some(quote) = after.chars().next().filter(|c| matches!(c, '"' | '\'')) else { return false };
        let mut escaped = false;
        let close = after.char_indices().skip(1).find(|&(_, c)| {
            let is = c == quote && !escaped;
            escaped = c == '\\' && !escaped;
            is
        });
        close.is_some_and(|(k, _)| after[k + 1..].trim_start().starts_with([end, ',']))
    };
    code.match_indices(row).filter(|(at, _)| whole(*at)).any(|(at, w)| {
        let (before, after) = (code[..at].trim_end(), &code[at + w.len()..]);
        if after.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
            return false;
        }
        let after = after.trim_start();
        if let Some(inside) = after.strip_prefix('[') {
            return !alone(inside, ']');
        }
        // Handed to a function: `getattr` and `hasattr` with a name in quotes read that one alone.
        if !before.ends_with(['(', ',', '=', '[']) || !after.starts_with([',', ')', ']', '\n', ';']) && !after.is_empty() {
            return false;
        }
        let asked = ["getattr(", "hasattr("].iter().any(|f| before.ends_with(f));
        if asked {
            return !after.strip_prefix(',').is_some_and(|a| named(a) && alone(a, ')'));
        }
        !before.ends_with("def formula(")
    })
}

/// A column as a formula writes it on its row: `row.tonnes`, or `row["ROM ratio"]` where the name can't follow a dot.
pub fn on_the_row(column: &str) -> String {
    if crate::builtin::plain_name(column) { format!("row.{column}") } else { format!("row[{}]", quoted(column)[0]) }
}

/// Whether a formula sets a column on its row: `row.name = …` or `row["name"] = …`, not `==`, and not in a comment.
pub fn sets_on_the_row(script: &str, column: &str) -> bool {
    let is_set = |after: &str| {
        let after = after.trim_start();
        after.starts_with('=') && !after.starts_with("==")
    };
    let dotted = format!(".{column}");
    let ways = quoted(column);
    script.lines().map(without_comment).any(|l| {
        l.match_indices(&dotted).any(|(at, w)| is_set(&l[at + w.len()..]))
            || ways.iter().any(|q| l.match_indices(q.as_str()).any(|(at, w)| l[..at].trim_end().ends_with('[') && l[at + w.len()..].trim_start().strip_prefix(']').is_some_and(is_set)))
    })
}

/// A line up to its comment: a `#` inside quotes is part of a name.
fn without_comment(line: &str) -> &str {
    let (mut quote, mut escaped) = (None, false);
    for (at, c) in line.char_indices() {
        match quote {
            Some(_) if escaped => escaped = false,
            Some(_) if c == '\\' => escaped = true,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '#' => return &line[..at],
            None if c == '"' || c == '\'' => quote = Some(c),
            None => {}
        }
    }
    line
}

/// A row's cells as a formula reads them, for the columns `takes` passes: a number, words, or none for an empty cell.
pub fn row_fields<'a>(table: &'a Table, row: usize, takes: &dyn Fn(&TableColumn) -> bool) -> Vec<(&'a str, ScriptValue)> {
    table
        .columns
        .iter()
        .filter(|c| takes(c))
        .map(|c| {
            let value = match &c.values {
                ColumnValues::Number(v) => v[row].map_or(ScriptValue::None, ScriptValue::Number),
                ColumnValues::Text(v) => v[row].clone().filter(|w| !w.is_empty()).map_or(ScriptValue::None, ScriptValue::Text),
            };
            (c.name.as_str(), value)
        })
        .collect()
}

/// The unit a row, a group of rows or an object is handed over as: its cells, and the parameters `tables` give a thing
/// carrying `attributes`. It has no working section and no ROM coal, which are a block column's, and of a block only the
/// ranges it's in, where the attributes say them, so `lookup(…, row)` can match a row that names one (0157).
pub fn unit_of(fields: Vec<(&str, ScriptValue)>, tables: &[Arc<ParameterTable>], attributes: &Attributes) -> UnitInput {
    let held = attributes.get(RANGE_KEY).map(|v| (RANGE_KEY, ScriptValue::Text(zd_core::attribute_word(v))));
    UnitInput { fields: zd_script::values(fields), block: zd_script::values(held), parameters: parameters_for(tables, attributes), section: None, rom_coal: None }
}

/// A formula run on every unit of `input`, a batch at a time on every core, and only a batch it stops in a unit at a time,
/// so many stopped units stay quick: what each unit that ran set, and each unit it stopped on with why, in the units'
/// order. The rest go on.
pub fn run_in_batches(formula: &Formula, input: &ColumnInput) -> (Vec<UnitSets>, Vec<(usize, Problem)>) {
    let all: Vec<usize> = (0..input.units.len()).collect();
    let mut sets = Vec::with_capacity(all.len());
    let mut stopped = Vec::new();
    let batches: Vec<&[usize]> = all.chunks(BATCH).collect();
    let jobs: Vec<(&ColumnInput, &[usize])> = batches.iter().map(|b| (input, *b)).collect();
    for (batch, ran) in batches.iter().zip(formula.run_many(&jobs)) {
        match ran {
            Ok(ran) => sets.extend(ran),
            Err(_) => {
                for &u in *batch {
                    match formula.run(input, &[u]) {
                        Ok(ran) => sets.extend(ran),
                        Err(p) => stopped.push((u, p)),
                    }
                }
            }
        }
    }
    (sets, stopped)
}

/// Where a formula stopped, as a note says it: the row's or object's label, the line and why.
pub fn stopped_words(label: &str, p: &Problem) -> String {
    let at = p.line.map_or(String::new(), |l| format!("line {l}: "));
    format!("{label} ({at}{})", in_words(&p.message))
}

/// Why a formula stopped, with Starlark's word for a blank cell put in a planner's.
pub fn in_words(message: &str) -> String {
    if message.contains("`NoneType`") { "something it reads is blank there: write (row.x or 0) to take a blank as 0".into() } else { message.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_worked_out_as_it_runs_is_seen() {
        let reads = |body: &str| reads_names_worked_out(&format!("def formula(row, p):\n    {body}\n"));
        for body in [
            r#"x = row["Wash\\" + name + "\\tonnes"]"#,
            "x = row[name]",
            "x = row [ name ]",
            "x = getattr(row, name, None)",
            "x = add_up(row, NAMES)",
            "x = add_up(NAMES, row)",
            "x = [f(n, row) for n in NAMES]",
            "r = row",
        ] {
            assert!(reads(body), "{body}");
        }
        for body in [
            r#"x = row["Insitu\\Coal\\tonnes"] * p.rate"#,
            r#"x = row['ROM ratio']"#,
            r#"x = row["it's \"so\""]"#,
            r#"x = getattr(row, "ash", None)"#,
            "row.x = row.ash + cuts[i] + p.rate",
            "x = arrow[i] + rows[i] + my.row[i]",
            "x = row.ash  # row[name] in a comment",
        ] {
            assert!(!reads(body), "{body}");
        }
        assert!(reads_names_worked_out("def formula(r):\n    r.x = r[n]\n"), "whatever its row is called");
    }
    use std::collections::BTreeMap;
    use zd_core::{ParameterRow, ValueColumn};

    fn rows() -> Table {
        Table {
            columns: vec![
                TableColumn::text("strip", vec![Some("1".into()), Some("1".into()), Some("2".into()), None]),
                TableColumn::number("bench", "", vec![Some(3.0), Some(3.0), Some(4.0), Some(4.0)]),
                TableColumn::number("ash", "%", vec![Some(10.0), None, Some(30.0), Some(40.0)]),
            ],
            ..Default::default()
        }
    }

    fn loss_by_bench() -> Arc<ParameterTable> {
        let row = |bench: Option<&str>, loss: f64| ParameterRow {
            when: bench.map(|b| BTreeMap::from([("bench".to_string(), b.to_string())])).unwrap_or_default(),
            values: BTreeMap::from([("loss".to_string(), ParamValue::Number(loss))]),
        };
        Arc::new(ParameterTable { filters: vec!["bench".into()], columns: vec![ValueColumn { name: "loss".into(), unit: "m".into(), text: false, note: String::new() }], rows: vec![row(Some("4"), 0.4), row(None, 0.1)] })
    }

    fn loss(v: &Values) -> ScriptValue {
        v.iter().find(|(n, _)| n == "loss").map(|(_, v)| v.clone()).unwrap()
    }

    /// Known answer: bench 4's row gives a loss of 0.4 m, every other row's 0.1 m. A row on bench 3 takes 0.1, one on
    /// bench 4 takes 0.4: the row's number is matched on, not only its words.
    #[test]
    fn a_row_s_parameters_are_matched_on_its_words_and_its_numbers() {
        let (t, tables) = (rows(), vec![loss_by_bench()]);
        let keys = filter_keys(&tables);
        assert_eq!(keys, HashSet::from(["bench".to_string()]));
        let at = |row: usize| loss(&parameters_for(&tables, &row_attributes(&t, row, Some(&keys))));
        assert_eq!(at(0), ScriptValue::Number(0.1));
        assert_eq!(at(2), ScriptValue::Number(0.4));
        // Its attributes hold only what the tables filter on; all of them when no keys are given.
        assert_eq!(row_attributes(&t, 2, Some(&keys)).len(), 1);
        assert_eq!(row_attributes(&t, 2, None).len(), 3);
        assert_eq!(row_attributes(&t, 3, None).len(), 2, "an empty cell gives nothing");
    }

    /// Known answer: rows 2 and 3 are both on bench 4, so the group takes bench 4's 0.4 m; rows 0 and 2 are on benches 3
    /// and 4, so the group has no bench and takes the row for every bench, 0.1 m.
    #[test]
    fn a_group_is_matched_on_a_number_only_where_every_row_holds_the_same() {
        let (t, tables) = (rows(), vec![loss_by_bench()]);
        let of = |rows: &[usize]| loss(&parameters_for(&tables, &group_attributes(&t, rows, None)));
        assert_eq!(of(&[2, 3]), ScriptValue::Number(0.4));
        assert_eq!(of(&[0, 2]), ScriptValue::Number(0.1));
        let a = group_attributes(&t, &[0, 1], None);
        assert_eq!(a.get("strip"), Some(&AttrValue::Text("1".into())));
        assert_eq!(a.get("bench"), Some(&AttrValue::Number(3.0)));
        assert_eq!(a.get("ash"), None, "one row has no ash");
        assert_eq!(group_attributes(&t, &[2, 3], None).get("strip"), None, "one row has no strip");
        assert!(group_attributes(&t, &[], None).is_empty());
    }

    #[test]
    fn a_row_s_cells_are_numbers_words_or_none() {
        let t = rows();
        let all = row_fields(&t, 3, &|_| true);
        assert_eq!(all, [("strip", ScriptValue::None), ("bench", ScriptValue::Number(4.0)), ("ash", ScriptValue::Number(40.0))]);
        let words_only = row_fields(&t, 0, &|c| matches!(c.values, ColumnValues::Text(_)));
        assert_eq!(words_only, [("strip", ScriptValue::Text("1".into()))]);
    }

    /// Known answer: ash doubled on four rows gives 20, none (it stops on the empty cell), 60 and 80. The stop is said for
    /// row 1 and the other three still run.
    #[test]
    fn a_formula_stopped_on_one_unit_goes_on_with_the_rest() {
        let t = rows();
        let declared = zd_script::Declared { fields: vec![zd_script::FieldDecl::number("ash", "%"), zd_script::FieldDecl::number("twice", "%")], labels: vec!["strip".into()], parameters: Vec::new(), libraries: Default::default(), lookups: Default::default() };
        let formula = Formula::compile("def formula(row, p):\n    row.twice = row.ash * 2\n", declared).unwrap();
        let input = ColumnInput { units: (0..4).map(|r| unit_of(row_fields(&t, r, &|_| true), &[], &Attributes::new())).collect(), ..Default::default() };
        let (sets, stopped) = run_in_batches(&formula, &input);
        let twice: Vec<(usize, Option<ScriptValue>)> = sets.iter().map(|s| (s.unit, s.get("twice").cloned())).collect();
        assert_eq!(twice, [(0, Some(ScriptValue::Number(20.0))), (2, Some(ScriptValue::Number(60.0))), (3, Some(ScriptValue::Number(80.0)))]);
        assert_eq!(stopped.len(), 1);
        assert_eq!(stopped[0].0, 1);
        assert!(stopped_words("row 2", &stopped[0].1).starts_with("row 2 (line 2: "), "{}", stopped_words("row 2", &stopped[0].1));
    }
}
