//! A table's schema as text (decision 0118, decision 7; the Levels and fields plan's workstream 4): a line for the levels,
//! then a line a field, for the Edit schema sheet's Text view, Copy for AI and Python. The text is the whole schema: read
//! back, it is one `table.schema` change, checked whole first, one undo; a field left out of it is taken out.
//!
//! ```text
//! levels: Strip [1-20] › Block [B01-B12] › Seam
//! volume: m³, adds, the input
//! Insitu\Coal\tonnes: t, in situ, adds, a step
//! Insitu\Coal\ash: %, air dried, weighted by Insitu\Coal\tonnes, a step
//! Coal (t): was coal, t, adds, the input
//! ```

use zd_core::{Basis, ColumnKind, ColumnValues, FieldRule, ObjectId, SameTotal, Table, WeightBy};

use super::table_schema::{SchemaField, SchemaLevel, SchemaParams};

/// How the text reads, for a person or an AI writing it.
pub const SCHEMA_TEXT_RULES: &str = "\
A table's schema, a line each. The first line is its levels, top down: `levels: Strip › Block › Seam` (`levels: none` \
for none; `Panel (was Block)` renames a level; a field named there becomes a level, its words its positions). A level \
with its list in brackets is Fixed, the list the record, rows off it said and never added: `Strip [1-20] › Block \
[B01-B12] › Seam [U, M, L]`, a range `1-20` or `B01-B12`, words set off by commas; a level without brackets is Open, \
taking the words its rows bring. Then a line a field, in order: its name, a colon, then its settings, each set off by a comma:
- `words` where it holds words; numbers otherwise
- its unit, as written: `t`, `m³`, `%`, `MJ/kg`
- its basis: `in situ`, `air dried`, `as received` or `dry`
- how it adds up: `adds`; `weighted by <field>` (or `weighted by <field> × <factor field>`); `approximate by <field>` \
for one that doesn't blend linearly (CSN, HGI); `same` (or `same largest`, `same smallest`, `same words`); \
`ratio of <field> per <field>`; `worked out again` for a calculated field
- what fills it: `the input`, `typed in`, `a step`, or `a formula` for a calculated field (made in its formula editor)
- `was <old name>` where it's renamed
A field without a basis or a rule has none. A field the table has that isn't listed is taken out with its values; \
`input` is always kept. Folders are part of a name: `Insitu\\Coal\\ash`. Lines starting `#` are notes.";

fn kind_words(k: ColumnKind) -> &'static str {
    match k {
        ColumnKind::Source => "the input",
        ColumnKind::Entered => "typed in",
        ColumnKind::Written => "a step",
        ColumnKind::Calculated => "a formula",
    }
}

fn basis_words(b: Basis) -> &'static str {
    match b {
        Basis::InSitu => "in situ",
        Basis::AirDried => "air dried",
        Basis::AsReceived => "as received",
        Basis::Dry => "dry",
    }
}

fn weight_words(w: &WeightBy) -> String {
    match &w.times {
        Some(t) => format!("{} × {t}", w.field),
        None => w.field.clone(),
    }
}

fn rule_words(r: &FieldRule) -> String {
    match r {
        FieldRule::AddsUp => "adds".into(),
        FieldRule::WeightedBy(w) => format!("weighted by {}", weight_words(w)),
        FieldRule::Approximate(w) => format!("approximate by {}", weight_words(w)),
        FieldRule::Same(SameTotal::Nothing) => "same".into(),
        FieldRule::Same(SameTotal::Largest) => "same largest".into(),
        FieldRule::Same(SameTotal::Smallest) => "same smallest".into(),
        FieldRule::Same(SameTotal::Words) => "same words".into(),
        FieldRule::Ratio { of, per } => format!("ratio of {of} per {per}"),
        FieldRule::FromInputs => "worked out again".into(),
    }
}

/// The table's schema as text: its levels, then each field in order (columns, then calculated fields).
pub fn schema_text(table: &Table) -> String {
    let mut lines = Vec::new();
    lines.push(if table.levels.is_empty() { "levels: none".to_string() } else { format!("levels: {}", table.levels.iter().map(level_words).collect::<Vec<_>>().join(" › ")) });
    for c in table.columns.iter().filter(|c| !table.is_level(&c.name)) {
        let mut parts: Vec<String> = Vec::new();
        if matches!(c.values, ColumnValues::Text(_)) {
            parts.push("words".into());
        } else if !c.unit.is_empty() {
            parts.push(c.unit.clone());
        }
        if let Some(b) = c.basis {
            parts.push(basis_words(b).into());
        }
        if let Some(r) = &c.rule {
            parts.push(rule_words(r));
        }
        parts.push(kind_words(c.kind).into());
        lines.push(format!("{}: {}", c.name, parts.join(", ")));
    }
    for c in &table.calculated {
        let mut parts: Vec<String> = Vec::new();
        if !c.unit.is_empty() {
            parts.push(c.unit.clone());
        }
        parts.push(rule_words(&c.rule));
        parts.push("a formula".into());
        lines.push(format!("{}: {}", c.name, parts.join(", ")));
    }
    lines.join("\n")
}

/// The text for Copy for AI: how it reads, the table's schema now, and what to send back.
pub fn schema_brief(name: &str, table: &Table) -> String {
    format!(
        "# The schema of the table {name}\n\n{SCHEMA_TEXT_RULES}\n\nIts levels are its structure: every row is a node, a position on each level. Its fields are what each node holds. \
Change the schema below and give it back whole, the same way, to paste into the Edit schema sheet's Text view; nothing is written until Apply, which checks it all first.\n\n```text\n{}\n```\n",
        schema_text(table)
    )
}

fn weight_of(text: &str) -> WeightBy {
    match text.split_once(" × ").or_else(|| text.split_once(" x ")) {
        Some((f, t)) => WeightBy::times(f.trim(), t.trim()),
        None => WeightBy::field(text.trim()),
    }
}

fn rule_of(token: &str) -> Option<FieldRule> {
    let lower = token.to_lowercase();
    let after = |prefix: &str| lower.starts_with(prefix).then(|| token[prefix.len()..].trim());
    Some(match lower.as_str() {
        "adds" | "adds up" | "sum" => FieldRule::AddsUp,
        "same" => FieldRule::Same(SameTotal::Nothing),
        "same largest" => FieldRule::Same(SameTotal::Largest),
        "same smallest" => FieldRule::Same(SameTotal::Smallest),
        "same words" => FieldRule::Same(SameTotal::Words),
        "worked out again" => FieldRule::FromInputs,
        _ => {
            if let Some(w) = after("weighted by ") {
                FieldRule::WeightedBy(weight_of(w))
            } else if let Some(w) = after("approximate by ") {
                FieldRule::Approximate(weight_of(w))
            } else {
                let (of, per) = after("ratio of ")?.split_once(" per ")?;
                FieldRule::Ratio { of: of.trim().into(), per: per.trim().into() }
            }
        }
    })
}

fn basis_of(token: &str) -> Option<Basis> {
    match token.to_lowercase().replace('_', " ").as_str() {
        "in situ" => Some(Basis::InSitu),
        "air dried" => Some(Basis::AirDried),
        "as received" => Some(Basis::AsReceived),
        "dry" => Some(Basis::Dry),
        _ => None,
    }
}

fn kind_of(token: &str) -> Option<ColumnKind> {
    match token.to_lowercase().as_str() {
        "the input" => Some(ColumnKind::Source),
        "typed in" => Some(ColumnKind::Entered),
        "a step" => Some(ColumnKind::Written),
        "a formula" => Some(ColumnKind::Calculated),
        _ => None,
    }
}

/// One field's line read: its settings, each set at most once.
#[derive(Default)]
struct Line {
    was: Option<String>,
    words: Option<bool>,
    unit: Option<String>,
    basis: Option<Basis>,
    rule: Option<FieldRule>,
    kind: Option<ColumnKind>,
}

fn read_line(name: &str, settings: &str) -> Result<Line, String> {
    let mut l = Line::default();
    let twice = |what: &str| format!("{name} has {what} twice");
    for token in settings.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let lower = token.to_lowercase();
        if lower == "words" || lower == "numbers" {
            if l.words.replace(lower == "words").is_some() {
                return Err(twice("words or numbers"));
            }
        } else if let Some(was) = lower.starts_with("was ").then(|| token[4..].trim()) {
            if l.was.replace(was.to_string()).is_some() {
                return Err(twice("a was"));
            }
        } else if let Some(b) = basis_of(token) {
            if l.basis.replace(b).is_some() {
                return Err(twice("a basis"));
            }
        } else if let Some(k) = kind_of(token) {
            if l.kind.replace(k).is_some() {
                return Err(twice("what fills it"));
            }
        } else if let Some(r) = rule_of(token) {
            if l.rule.replace(r).is_some() {
                return Err(twice("a rule"));
            }
        } else if let Some(unit) = &l.unit {
            return Err(format!("{name}: {token} isn't a basis, a rule or what fills it, and its unit is {unit} already"));
        } else {
            l.unit = Some(token.to_string());
        }
    }
    if l.words == Some(true) && l.unit.is_some() {
        return Err(format!("{name} holds words: words have no unit"));
    }
    Ok(l)
}

/// A level as the levels line writes it (0119): a Fixed level with its list in brackets, ranges kept short
/// (`Block [B01-B12]`); an Open level by its name alone, its positions the words its rows bring.
fn level_words(l: &zd_core::TableLevel) -> String {
    if l.fixed { format!("{} [{}]", l.name, zd_core::positions_words(&l.positions)) } else { l.name.clone() }
}

/// A level in the levels line: `Panel`, `Panel (was Block)`, or either with its list, `Panel [B1-B12] (was Block)`.
/// A list in brackets makes it Fixed with those positions; none makes it Open, its positions kept as they were.
fn level_of(part: &str) -> Result<SchemaLevel, String> {
    let mut part = part.trim();
    let mut was = None;
    if let Some(open) = part.rfind(" (was ")
        && part.ends_with(')')
    {
        was = Some(part[open + 6..part.len() - 1].trim().to_string());
        part = part[..open].trim();
    }
    if let Some(open) = part.find('[') {
        if !part.ends_with(']') {
            return Err(format!("{part}: a level's list goes in brackets after its name, Block [B1-B12]"));
        }
        let name = part[..open].trim();
        let positions = zd_core::positions_from_text(&part[open + 1..part.len() - 1]).map_err(|e| format!("{name}'s list: {e}"))?;
        return Ok(SchemaLevel { name: name.into(), was, positions: Some(positions), fixed: Some(true) });
    }
    Ok(SchemaLevel { name: part.into(), was, positions: None, fixed: Some(false) })
}

/// The levels line split into its levels at `›` (or `>`), never inside a level's list.
fn levels_of(settings: &str) -> Result<Vec<SchemaLevel>, String> {
    let (mut parts, mut at, mut depth) = (Vec::new(), String::new(), 0usize);
    for c in settings.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            '›' | '>' if depth == 0 => {
                parts.push(std::mem::take(&mut at));
                continue;
            }
            _ => {}
        }
        at.push(c);
    }
    parts.push(at);
    parts.iter().map(|p| level_of(p)).collect()
}

/// The text read as one `table.schema` change on `table` (its id `id`), or the first line that can't be read, by number.
/// Fields the table has and the text leaves out are taken out; `input` and the levels never are.
pub fn schema_from_text(table: &Table, id: ObjectId, text: &str) -> Result<SchemaParams, String> {
    let mut levels: Option<Vec<SchemaLevel>> = None;
    let mut fields: Vec<SchemaField> = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |e: String| format!("line {}: {e}", n + 1);
        let (name, settings) = match line.split_once(": ") {
            Some((a, b)) => (a.trim(), b.trim()),
            None if line.ends_with(':') => (line.trim_end_matches(':').trim(), ""),
            None => return Err(at(format!("{line} has no colon: a line is a name, a colon, then its settings"))),
        };
        if name.eq_ignore_ascii_case("levels") && levels.is_none() && fields.is_empty() {
            levels = Some(if settings.eq_ignore_ascii_case("none") || settings.is_empty() { Vec::new() } else { levels_of(settings).map_err(at)? });
            continue;
        }
        let l = read_line(name, settings).map_err(at)?;
        let was_calc = table.calculated.iter().any(|c| c.name == l.was.as_deref().unwrap_or(name));
        if l.kind == Some(ColumnKind::Calculated) && !was_calc {
            return Err(at(format!("{name}: a calculated field is made with its formula, not here")));
        }
        if was_calc {
            if l.words == Some(true) || l.basis.is_some() {
                return Err(at(format!("{name} is worked out by its formula: numbers, its basis its inputs'")));
            }
            fields.push(SchemaField { name: name.into(), was: l.was, unit: Some(l.unit.unwrap_or_default()), rule: l.rule, ..Default::default() });
            continue;
        }
        let words = l.words.unwrap_or(false);
        fields.push(SchemaField {
            name: name.into(),
            was: l.was,
            words: Some(words),
            unit: Some(l.unit.unwrap_or_default()),
            kind: l.kind,
            no_basis: l.basis.is_none(),
            basis: l.basis,
            no_rule: l.rule.is_none(),
            rule: l.rule,
        });
    }
    // What the text leaves out is taken out: every field the table has (not a level, not input, not one becoming a level).
    let named = |n: &str| fields.iter().any(|f| f.name == n || f.was.as_deref() == Some(n)) || levels.iter().flatten().any(|l| l.name.eq_ignore_ascii_case(n) || l.was.as_deref() == Some(n));
    let take_out: Vec<String> = table
        .columns
        .iter()
        .map(|c| c.name.as_str())
        .chain(table.calculated.iter().map(|c| c.name.as_str()))
        .filter(|n| *n != zd_core::INPUT_COLUMN && !table.is_level(n) && !named(n))
        .map(String::from)
        .collect();
    Ok(SchemaParams { table: id, levels, fields, take_out })
}
