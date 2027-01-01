//! A table's schema changed in place (decision 0118, workstream 1b): a field or level renamed with everything on the
//! table that names it following, a field changed between numbers and words, a field taken out. `table.schema` in
//! `zd-commands` puts these together as one change; each here changes nothing when it refuses.
//!
//! What follows a rename, all on the table itself: its levels and the inputs' picks, a CSV input's mapping (the level
//! or field a column of the file becomes, its levels top down, a level's one word) and the rows a row dataflow runs
//! on (decision 0129, workstream 3), every rule that weighs by it or works a ratio from it (spelled so it still finds
//! it), its views (filter, grouping, fields shown, sort), charts (filter, fields, along, by), checks (filter, field)
//! and ranges (their words). A calculated column whose formula reads it is refused: a formula is the planner's text,
//! changed in its editor, never rewritten here.

use crate::table_lists::{ColumnAs, RunStep, TableIn};
use crate::table_model::FieldRule;
use crate::{ColumnValues, Table};

/// The folder of a field's name (`Insitu\Coal` of `Insitu\Coal\ash`), if it has one.
fn folder(name: &str) -> Option<&str> {
    name.rsplit_once('\\').map(|(f, _)| f)
}

/// How `field` names `target` (a full name) so `Table::beside` finds it: as it stands where it holds a `\` or the field
/// is in no folder; else none can, a plain name beside a field in a folder being looked for in that folder.
fn spelled(field: &str, target: &str) -> Option<String> {
    if target.contains('\\') || folder(field).is_none() { Some(target.to_string()) } else { None }
}

/// Whether a formula reads a field: `row["name"]`, `row['name']` or `row.name`, or of other rows,
/// `rows(by="name down")`. A field in a folder is written with its backslashes doubled, `row["ROM\\\\Coal\\\\ash"]`, as
/// Starlark's quotes need.
pub fn formula_reads(script: &str, name: &str) -> bool {
    let quoted = |n: &str| script.contains(&format!("\"{n}\"")) || script.contains(&format!("'{n}'"));
    if quoted(name) || quoted(&name.replace('\\', "\\\\")) {
        return true;
    }
    if crate::rows_in(script).iter().any(|r| r.own() && r.names(name)) {
        return true;
    }
    let dotted = format!(".{name}");
    script.match_indices(&dotted).any(|(at, _)| {
        let after = script[at + dotted.len()..].chars().next();
        !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

impl Table {
    /// Renames a field or a level's column, everything on the table that names it following (see the module). Refused,
    /// nothing changed: no such column, a new name blank or taken, a calculated column's formula reading it, a rule
    /// that couldn't find it under its new name. Returns what followed, in words.
    pub fn rename_column(&mut self, old: &str, new: &str) -> Result<Vec<String>, String> {
        let new = new.trim();
        if new.is_empty() {
            return Err(format!("{old} needs a name"));
        }
        if self.column(old).is_none() {
            return Err(format!("the table has no field {old}"));
        }
        if old == new {
            return Ok(Vec::new());
        }
        if self.column(new).is_some() || self.calculated.iter().any(|c| c.name == new) {
            return Err(format!("{old} can't be {new}: the table has a field {new} already"));
        }
        if self.is_level(old) && new.contains('\\') {
            return Err(format!("the level {old} can't be {new}: a level is a plain word, with no folder"));
        }
        if let Some(c) = self.calculated.iter().find(|c| formula_reads(&c.script, old)) {
            return Err(format!("{}'s formula reads {old}: change it there first, then rename {old}", c.name));
        }
        let mut next = self.clone();
        let mut said = Vec::new();
        // Rules, worked out on the table before: each weight or ratio that finds `old` is spelled to find `new`, and the
        // renamed field's own, read from where it was, spelled from where it will be.
        let respell = |field_now: &str, field_then: &str, name: &str| -> Result<Option<String>, String> {
            let Some(target) = self.beside(field_now, name).map(str::to_string).or_else(|| self.column(name).map(|c| c.name.clone())) else { return Ok(None) };
            let target = if target == old { new.to_string() } else { target };
            if field_now != old && target != new {
                return Ok(None);
            }
            spelled(field_then, &target).map(Some).ok_or_else(|| format!("{field_then} would look for {target} in its own folder: give {target} a folder, or keep {field_then} beside it"))
        };
        let mut rules = Vec::new();
        for c in self.columns.iter().map(|c| (c.name.as_str(), c.rule.as_ref())).chain(self.calculated.iter().map(|c| (c.name.as_str(), Some(&c.rule)))) {
            let (name, Some(rule)) = c else { continue };
            let then = if name == old { new } else { name };
            let changed = match rule {
                FieldRule::WeightedBy(w) | FieldRule::Approximate(w) => {
                    let field = respell(name, then, &w.field)?;
                    let times = match &w.times {
                        Some(t) => respell(name, then, t)?,
                        None => None,
                    };
                    (field.is_some() || times.is_some()).then(|| {
                        let mut w = w.clone();
                        if let Some(f) = field {
                            w.field = f;
                        }
                        if let Some(t) = times {
                            w.times = Some(t);
                        }
                        if matches!(rule, FieldRule::WeightedBy(_)) { FieldRule::WeightedBy(w) } else { FieldRule::Approximate(w) }
                    })
                }
                FieldRule::Ratio { of, per } => {
                    let (o, p) = (respell(name, then, of)?, respell(name, then, per)?);
                    (o.is_some() || p.is_some()).then(|| FieldRule::Ratio { of: o.unwrap_or_else(|| of.clone()), per: p.unwrap_or_else(|| per.clone()) })
                }
                _ => None,
            };
            if let Some(r) = changed {
                rules.push((name.to_string(), r));
            }
        }
        for (name, rule) in rules {
            if name != old {
                said.push(format!("{name}'s rule"));
            }
            if let Some(c) = next.columns.iter_mut().find(|c| c.name == name) {
                c.rule = Some(rule);
            } else if let Some(c) = next.calculated.iter_mut().find(|c| c.name == name) {
                c.rule = rule;
            }
        }
        if let Some(c) = next.columns.iter_mut().find(|c| c.name == old) {
            c.name = new.to_string();
        }
        // The seam stays the seam whatever it's called now (decision 0159).
        let seam = next.seam_level();
        for l in &mut next.levels {
            if l.name == old {
                l.name = new.to_string();
            }
        }
        if let Some(i) = seam.filter(|&i| next.seam_level() != Some(i)) {
            next.levels[i].seam = Some(true);
        }
        for input in &mut next.inputs {
            if let Some(picks) = input.level_picks_mut() {
                let moved: Vec<(String, String)> = picks.iter().filter(|(l, c)| *l == old || *c == old).map(|(l, c)| (l.clone(), c.clone())).collect();
                for (l, c) in moved {
                    picks.remove(&l);
                    picks.insert(if l == old { new.to_string() } else { l }, if c == old { new.to_string() } else { c });
                }
            }
        }
        let rekey = |when: &mut std::collections::BTreeMap<String, String>| -> bool {
            match when.remove(old) {
                Some(v) => {
                    when.insert(new.to_string(), v);
                    true
                }
                None => false,
            }
        };
        let swap = |name: &mut String| -> bool {
            if name == old {
                *name = new.to_string();
                true
            } else {
                false
            }
        };
        // A CSV read through a mapping (decision 0124) is read the same way at its next Refresh: what a column of the
        // file becomes, the levels top down and a level's one word follow the new name, or the old one would come back
        // as a level or a field beside it.
        for input in &mut next.inputs {
            let label = input.label();
            let TableIn::Csv(csv) = input else { continue };
            let Some(mapping) = &mut csv.mapping else { continue };
            let mut hit = false;
            for column in &mut mapping.columns {
                hit |= match &mut column.becomes {
                    ColumnAs::Level { level } => swap(level),
                    ColumnAs::Field { name, .. } => swap(name),
                    ColumnAs::RowName | ColumnAs::LeaveOut => false,
                };
            }
            for level in &mut mapping.levels {
                hit |= swap(level);
            }
            hit |= rekey(&mut mapping.words);
            if hit {
                said.push(format!("the mapping of its CSV {label}"));
            }
        }
        // The rows a row dataflow runs on name the table's columns, a level most often (`strip: 1-6`).
        let mut ranges = 0;
        for step in &mut next.steps {
            if let RunStep::Rows(rows) = step
                && rekey(&mut rows.range)
            {
                ranges += 1;
            }
        }
        if ranges > 0 {
            said.push(if ranges == 1 { "the rows a row dataflow runs on".to_string() } else { format!("the rows {ranges} row dataflows run on") });
        }
        for v in &mut next.views {
            let mut hit = rekey(&mut v.when);
            for g in v.group.iter_mut().chain(v.columns.iter_mut()) {
                hit |= swap(g);
            }
            if let Some(s) = &mut v.sort {
                hit |= swap(&mut s.column);
            }
            if hit {
                said.push(format!("the view {}", v.name));
            }
        }
        for c in &mut next.charts {
            let mut hit = rekey(&mut c.when);
            for f in c.fields.iter_mut().chain(c.along.iter_mut()).chain(c.by.iter_mut()) {
                hit |= swap(f);
            }
            if hit {
                said.push(format!("the chart {}", c.name));
            }
        }
        for k in &mut next.checks {
            let mut hit = rekey(&mut k.when);
            if let Some(f) = &mut k.field {
                hit |= swap(f);
            }
            if hit {
                said.push(format!("the check {}", k.name));
            }
        }
        for r in &mut next.ranges {
            if rekey(&mut r.words) {
                said.push(format!("the range {}", r.name));
            }
        }
        next.check()?;
        next.check_rules()?;
        *self = next;
        Ok(said)
    }

    /// Changes a field between numbers and words (decision 0118): numbers written as words (3 as "3"); words read as
    /// numbers, refused naming the first row whose word isn't one. Words have no rule or basis, so a field made words
    /// loses them, said. A level or a calculated field is refused; a weight or ratio that reads it is refused by the rules.
    pub fn retype_column(&mut self, name: &str, words: bool) -> Result<Option<String>, String> {
        if self.is_level(name) {
            return Err(format!("{name} is a level: a level holds words"));
        }
        let Some(at) = self.columns.iter().position(|c| c.name == name) else {
            return Err(if self.calculated.iter().any(|c| c.name == name) { format!("{name} is worked out by its formula: change what it gives there") } else { format!("the table has no field {name}") });
        };
        if words {
            let rules = self.columns.iter().filter_map(|c| c.rule.as_ref().map(|r| (c.name.as_str(), r))).chain(self.calculated.iter().map(|c| (c.name.as_str(), &c.rule)));
            for (field, rule) in rules {
                if let FieldRule::Ratio { of, per } = rule
                    && [of, per].iter().any(|n| self.beside(field, n).or_else(|| self.column(n).map(|c| c.name.as_str())) == Some(name))
                {
                    return Err(format!("{field} is worked out from {name}: it has to stay numbers"));
                }
            }
            if let Some(c) = self.calculated.iter().find(|c| formula_reads(&c.script, name)) {
                return Err(format!("{}'s formula reads {name} as a number: it has to stay numbers", c.name));
            }
        }
        let mut next = self.clone();
        let c = &mut next.columns[at];
        let mut said = None;
        match (&c.values, words) {
            (ColumnValues::Number(v), true) => {
                c.values = ColumnValues::Text(v.iter().map(|x| x.map(|x| x.to_string())).collect());
                if c.rule.is_some() || c.basis.is_some() {
                    said = Some(format!("{name} is words now, so it has no rule or basis"));
                }
                c.rule = None;
                c.basis = None;
            }
            (ColumnValues::Text(v), false) => {
                let mut out = Vec::with_capacity(v.len());
                for (i, w) in v.iter().enumerate() {
                    match w.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
                        None => out.push(None),
                        Some(w) => out.push(Some(w.replace(',', "").parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{name} can't be numbers: row {} says {w}", i + 1))?)),
                    }
                }
                c.values = ColumnValues::Number(out);
            }
            _ => return Ok(None),
        }
        next.check_rules()?;
        *self = next;
        Ok(said)
    }

    /// Takes a field out, its values with it (decision 0118). Refused, nothing changed, where something on the table reads
    /// it: a rule's weight or ratio, a calculated column's formula, a chart, a check or a range; the `input` column; a
    /// level (taken out of the levels first, its words then a field). A view showing or grouping by it just stops, said.
    pub fn take_out_column(&mut self, name: &str) -> Result<Vec<String>, String> {
        if name == crate::INPUT_COLUMN {
            return Err("input says which input each row came from: it stays while the table has inputs".into());
        }
        if self.is_level(name) {
            return Err(format!("{name} is a level: take it out of the levels first"));
        }
        if self.calculated.iter().any(|c| c.name == name) {
            let mut next = self.clone();
            next.calculated.retain(|c| c.name != name);
            next.check_rules().map_err(|e| format!("{name} can't go: {e}"))?;
            if let Some(c) = next.calculated.iter().find(|c| formula_reads(&c.script, name)) {
                return Err(format!("{}'s formula reads {name}: change it there first", c.name));
            }
            *self = next;
            return Ok(Vec::new());
        }
        if self.column(name).is_none() {
            return Err(format!("the table has no field {name}"));
        }
        if let Some(c) = self.calculated.iter().find(|c| formula_reads(&c.script, name)) {
            return Err(format!("{}'s formula reads {name}: change it there first", c.name));
        }
        for c in &self.charts {
            if c.when.contains_key(name) || c.fields.iter().chain(c.along.iter()).chain(c.by.iter()).any(|f| f == name) {
                return Err(format!("the chart {} draws {name}: change or take out the chart first", c.name));
            }
        }
        for k in &self.checks {
            if k.when.contains_key(name) || k.field.as_deref() == Some(name) {
                return Err(format!("the check {} reads {name}: change or take out the check first", k.name));
            }
        }
        for r in &self.ranges {
            if r.words.contains_key(name) {
                return Err(format!("the range {} is by {name}: change or take out the range first", r.name));
            }
        }
        let mut next = self.clone();
        next.columns.retain(|c| c.name != name);
        next.check_rules().map_err(|e| format!("{name} can't go: {e}"))?;
        let mut said = Vec::new();
        for v in &mut next.views {
            let before = (v.when.len(), v.group.len(), v.columns.len(), v.sort.is_some());
            v.when.remove(name);
            v.group.retain(|g| g != name);
            v.columns.retain(|g| g != name);
            if v.sort.as_ref().is_some_and(|s| s.column == name) {
                v.sort = None;
            }
            if before != (v.when.len(), v.group.len(), v.columns.len(), v.sort.is_some()) {
                said.push(format!("the view {} no longer shows it", v.name));
            }
        }
        for input in &mut next.inputs {
            if let Some(picks) = input.level_picks_mut() {
                picks.retain(|_, c| c != name);
            }
        }
        *self = next;
        Ok(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table_model::WeightBy;
    use crate::{TableColumn, TableLevel};

    /// Two blocks of coal: in situ tonnes, ash weighted by them beside it, a ratio of waste to coal, a strip level.
    fn table() -> Table {
        let mut t = Table {
            columns: vec![
                TableColumn::text("strip", vec![Some("3".into()), Some("4".into())]),
                TableColumn::adding("Insitu\\Coal\\tonnes", "t", FieldRule::AddsUp, vec![Some(100.0), Some(300.0)]),
                TableColumn::number("Insitu\\Coal\\ash", "%", vec![Some(10.0), Some(14.0)]),
                TableColumn::adding("Insitu\\Waste\\volume", "m3", FieldRule::AddsUp, vec![Some(800.0), Some(1200.0)]),
                TableColumn::number("ratio", "", vec![None, None]),
                TableColumn::text("note", vec![Some("12".into()), Some("1,500.5".into())]),
            ],
            ..Table::default()
        };
        t.columns[2].rule = Some(FieldRule::WeightedBy(WeightBy::field("tonnes")));
        t.columns[4].rule = Some(FieldRule::Ratio { of: "Insitu\\Waste\\volume".into(), per: "Insitu\\Coal\\tonnes".into() });
        t.set_levels(vec![TableLevel::new("strip")]).unwrap();
        t
    }

    #[test]
    fn a_rename_carries_the_rules_that_find_it() {
        let mut t = table();
        // The tonnes ash is weighted by, beside it: renamed in its folder, the ash still finds it by its plain name.
        t.rename_column("Insitu\\Coal\\tonnes", "Insitu\\Coal\\dry tonnes").unwrap();
        assert_eq!(t.column("Insitu\\Coal\\ash").unwrap().rule, Some(FieldRule::WeightedBy(WeightBy::field("Insitu\\Coal\\dry tonnes"))));
        assert_eq!(t.column("ratio").unwrap().rule, Some(FieldRule::Ratio { of: "Insitu\\Waste\\volume".into(), per: "Insitu\\Coal\\dry tonnes".into() }));
        // Ash moved to another folder keeps its own weight, spelled in full.
        t.rename_column("Insitu\\Coal\\ash", "ROM\\Coal\\ash").unwrap();
        let weight = t.column("ROM\\Coal\\ash").unwrap().rule.clone().unwrap();
        assert_eq!(weight, FieldRule::WeightedBy(WeightBy::field("Insitu\\Coal\\dry tonnes")));
        let rows = [0, 1];
        let total = crate::table_model::total(&t, "ROM\\Coal\\ash", &weight, &[Some(10.0), Some(14.0)], &rows).unwrap();
        assert!((total - 13.0).abs() < 1e-12, "(10 × 100 + 14 × 300) / 400 = 13, got {total}");
        // The level follows; a level with a folder, a name taken, a blank name are refused, nothing changed.
        t.rename_column("strip", "Strip").unwrap();
        assert_eq!(t.level_names(), ["Strip"]);
        let before = t.clone();
        assert!(t.rename_column("Strip", "Pit\\Strip").unwrap_err().contains("plain word"));
        assert!(t.rename_column("ratio", "note").unwrap_err().contains("already"));
        assert!(t.rename_column("ratio", " ").unwrap_err().contains("needs a name"));
        assert_eq!(t, before);
    }

    /// Decision 0129, workstream 3: a level renamed is renamed everywhere the table names it, so a Refresh or a Run
    /// doesn't bring the old name back beside the new one.
    #[test]
    fn a_seam_level_renamed_is_still_the_seam() {
        let mut t = Table { columns: vec![TableColumn::text("Strip", vec![Some("1".into())]), TableColumn::text("Seam", vec![Some("U".into())])], ..Table::default() };
        t.set_levels(vec![TableLevel::new("Strip"), TableLevel::new("Seam")]).unwrap();
        t.rename_column("Seam", "Ply").unwrap();
        assert_eq!((t.seam_level(), t.levels[1].seam), (Some(1), Some(true)));
        t.rename_column("Strip", "Panel").unwrap();
        assert_eq!((t.seam_level(), t.levels[0].seam), (Some(1), None));
    }

    #[test]
    fn a_rename_follows_into_a_csv_s_mapping_and_the_rows_a_row_dataflow_runs_on() {
        use crate::table_lists::{ColumnAs, CsvColumnAs, CsvIn, CsvMapping, RunStep, TableIn};
        use crate::{ObjectId, RowDataflow};
        let mut t = table();
        let column = |column: &str, becomes| CsvColumnAs { column: column.into(), becomes };
        // One file with a column for the strip and a note; another with no strip column, every row of it strip 9.
        let blocks = CsvMapping {
            columns: vec![
                column("STRIP", ColumnAs::Level { level: "strip".into() }),
                column("Comment", ColumnAs::Field { name: "note".into(), unit: String::new(), rule: None, words: true }),
                column("id", ColumnAs::RowName),
                column("spare", ColumnAs::LeaveOut),
            ],
            levels: vec!["strip".into()],
            words: Default::default(),
        };
        let extra = CsvMapping { columns: vec![column("t", ColumnAs::Field { name: "ratio".into(), unit: String::new(), rule: None, words: false })], levels: vec!["strip".into()], words: [("strip".to_string(), "9".to_string())].into() };
        t.inputs.push(TableIn::Csv(CsvIn { name: "blocks".into(), mapping: Some(blocks), ..CsvIn::default() }));
        t.inputs.push(TableIn::Csv(CsvIn { name: "extra".into(), mapping: Some(extra), ..CsvIn::default() }));
        let rows = |on: &str| RunStep::Rows(RowDataflow { dataflow: ObjectId::from_u128(9), tables: None, range: [(on.to_string(), "3-4".to_string())].into() });
        t.steps.push(rows("strip"));
        t.steps.push(rows("note"));

        let said = t.rename_column("strip", "Strip").unwrap();
        for part in ["the mapping of its CSV blocks", "the mapping of its CSV extra", "the rows a row dataflow runs on"] {
            assert!(said.iter().any(|s| s == part), "{part} not in {said:?}");
        }
        let mapping = |t: &Table, at: usize| match &t.inputs[at] {
            TableIn::Csv(c) => c.mapping.clone().unwrap(),
            other => panic!("{other:?} is not a CSV"),
        };
        assert_eq!(mapping(&t, 0).columns[0].becomes, ColumnAs::Level { level: "Strip".into() });
        assert_eq!((mapping(&t, 0).levels, mapping(&t, 1).levels), (vec!["Strip".to_string()], vec!["Strip".to_string()]));
        assert_eq!(mapping(&t, 1).words, [("Strip".to_string(), "9".to_string())].into(), "the level's one word goes by its new name");
        let range = |t: &Table, at: usize| match &t.steps[at] {
            RunStep::Rows(r) => r.range.clone(),
            other => panic!("{other:?} is not a row dataflow"),
        };
        assert_eq!((range(&t, 0), range(&t, 1)), ([("Strip".to_string(), "3-4".to_string())].into(), [("note".to_string(), "3-4".to_string())].into()));

        // A field renamed: the column of the file that fills it fills it under its new name; the rest is untouched.
        let said = t.rename_column("note", "comment").unwrap();
        assert!(said.iter().any(|s| s == "the mapping of its CSV blocks") && !said.iter().any(|s| s == "the mapping of its CSV extra"), "{said:?}");
        assert_eq!(mapping(&t, 0).columns[1].becomes, ColumnAs::Field { name: "comment".into(), unit: String::new(), rule: None, words: true });
        assert_eq!((mapping(&t, 0).columns[2].becomes.clone(), mapping(&t, 0).columns[3].becomes.clone()), (ColumnAs::RowName, ColumnAs::LeaveOut));
        assert_eq!(range(&t, 1), [("comment".to_string(), "3-4".to_string())].into());
    }

    #[test]
    fn words_become_numbers_only_where_every_word_is_one() {
        let mut t = table();
        t.retype_column("note", false).unwrap();
        assert_eq!(t.column("note").unwrap().values, ColumnValues::Number(vec![Some(12.0), Some(1500.5)]), "1,500.5 read as 1500.5");
        let said = t.retype_column("Insitu\\Coal\\ash", true).unwrap();
        assert!(said.unwrap().contains("no rule or basis"));
        assert_eq!(t.column("Insitu\\Coal\\ash").unwrap().values, ColumnValues::Text(vec![Some("10".into()), Some("14".into())]));
        // A weight made words is refused by the rule that needs it; a level stays words.
        let before = t.clone();
        assert!(t.retype_column("Insitu\\Coal\\tonnes", true).is_err());
        assert!(t.retype_column("strip", false).unwrap_err().contains("level"));
        if let ColumnValues::Text(v) = &mut t.columns[0].values {
            v[1] = Some("four".into());
        }
        t.levels.clear();
        assert!(t.retype_column("strip", false).unwrap_err().contains("row 2 says four"));
        t.levels = before.levels.clone();
        t.columns[0] = before.columns[0].clone();
        assert_eq!(t, before);
    }

    #[test]
    fn a_field_something_reads_is_refused_and_one_nothing_reads_goes() {
        let mut t = table();
        assert!(t.take_out_column("Insitu\\Coal\\tonnes").unwrap_err().contains("weighted by"));
        assert!(t.take_out_column("strip").unwrap_err().contains("level"));
        t.take_out_column("ratio").unwrap();
        t.take_out_column("Insitu\\Waste\\volume").unwrap();
        assert!(t.column("Insitu\\Waste\\volume").is_none());
        assert!(formula_reads("def formula(row, p):\n    return row.ash * 2", "ash"));
        assert!(!formula_reads("return row.ashes", "ash"));
        assert!(formula_reads(r#"rows(by="ash down", upto=True).count()"#, "ash") && !formula_reads(r#"rows(of="Blocks", by="ash down").count()"#, "ash"));
        assert!(formula_reads(r#"return row["Insitu\\Coal\\ash"]"#, r"Insitu\Coal\ash"), "a folder's backslashes, doubled as a formula writes them");
        assert!(!formula_reads(r#"return row["Insitu\\Coal\\ash_ad"]"#, r"Insitu\Coal\ash"));
    }
}
