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

use zd_core::{Basis, ColumnKind, ColumnValues, FieldRule, ObjectId, Table};

use super::table_schema::{SchemaField, SchemaLevel, SchemaParams};

/// How the text reads, for a person or an AI writing it.
pub const SCHEMA_TEXT_RULES: &str = "\
A table's schema, a line each. The first line is its levels, top down: `levels: Strip › Block › Seam` (`levels: none` \
for none; `Panel (was Block)` renames a level; a field named there becomes a level, its words its positions). A level \
with its list in brackets is Fixed, the list the record, rows off it said and never added: `Strip [1-20] › Block \
[B01-B12] › Seam [U, M, L]`, a range `1-20` or `B01-B12`, words set off by commas; a level without brackets is Open, \
taking the words its rows bring. The level a block's rows stack under is the one named Seam or Horizon; where it has \
another name, say so: `Ply (the seam)`. Then a line a field, in order: its name, a colon, then its settings, each set off by a comma:
- `words` where it holds words; numbers otherwise
- its unit, as written: `t`, `m³`, `%`, `MJ/kg`
- its basis: `in situ`, `air dried`, `as received` or `dry`
- how it adds up: `adds`; `weighted by <field>` (or `weighted by <field> × <factor field>`); `approximate by <field>` \
for one that doesn't blend linearly (CSN, HGI); `same` (or `same largest`, `same smallest`, `same words`, `same last` for the last row's); \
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

fn rule_words(r: &FieldRule) -> String {
    r.token()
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
        if c.words {
            parts.push("words".into());
        } else {
            if !c.unit.is_empty() {
                parts.push(c.unit.clone());
            }
            parts.push(rule_words(&c.rule));
        }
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

fn rule_of(token: &str) -> Option<FieldRule> {
    FieldRule::from_token(token)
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

/// How a level marked as the seam, or as not it, is written (0159).
const SEAM: &str = " (the seam)";
const NOT_SEAM: &str = " (not the seam)";

/// A level as the levels line writes it (0119): a Fixed level with its list in brackets, ranges kept short
/// (`Block [B01-B12]`); an Open level by its name alone, its positions the words its rows bring.
fn level_words(l: &zd_core::TableLevel) -> String {
    let mut words = if l.fixed { format!("{} [{}]", l.name, zd_core::positions_words(&l.positions)) } else { l.name.clone() };
    if let Some(d) = &l.default {
        words.push_str(&format!(" (else {d})"));
    }
    match l.seam {
        Some(true) => words.push_str(SEAM),
        Some(false) => words.push_str(NOT_SEAM),
        None => {}
    }
    words
}

/// A level in the levels line: `Panel`, `Panel (was Block)`, or either with its list, `Panel [B1-B12] (was Block)`.
/// A list in brackets makes it Fixed with those positions; none makes it Open, its positions kept as they were. Its
/// default word follows in brackets, `pit (else Pit)`: the text is the whole schema, so a level without one has none. The
/// seam level, where its name isn't Seam or Horizon, says so: `Ply (the seam)`.
fn level_of(part: &str) -> Result<SchemaLevel, String> {
    let mut part = part.trim();
    let mut was = None;
    let mut default = Some(String::new());
    let mut seam = None;
    // `(was …)`, `(else …)` and `(the seam)` at the end, in any order.
    for _ in 0..3 {
        if !part.ends_with(')') {
            break;
        }
        if let Some((left, is)) = [(SEAM, true), (NOT_SEAM, false)].iter().find_map(|(w, is)| part.strip_suffix(w).map(|left| (left, *is))) {
            (part, seam) = (left.trim(), Some(is));
            continue;
        }
        if let Some(open) = part.rfind(" (was ")
            && !part[open + 6..part.len() - 1].contains('(')
        {
            was = Some(part[open + 6..part.len() - 1].trim().to_string());
            part = part[..open].trim();
            continue;
        }
        if let Some(open) = part.rfind(" (else ")
            && !part[open + 7..part.len() - 1].contains('(')
        {
            default = Some(part[open + 7..part.len() - 1].trim().to_string());
            part = part[..open].trim();
            continue;
        }
        break;
    }
    let renamed = was.is_some();
    if let Some(open) = part.find('[') {
        if !part.ends_with(']') {
            return Err(format!("{part}: a level's list goes in brackets after its name, Block [B1-B12]"));
        }
        let name = part[..open].trim();
        let positions = zd_core::positions_from_text(&part[open + 1..part.len() - 1]).map_err(|e| format!("{name}'s list: {e}"))?;
        return Ok(SchemaLevel { name: name.into(), was, positions: Some(positions), fixed: Some(true), seam: unmarked(name, renamed, seam), default });
    }
    Ok(SchemaLevel { name: part.into(), was, positions: None, fixed: Some(false), seam: unmarked(part, renamed, seam), default })
}

/// The seam mark of a level as written: with none, one whose name doesn't say it's the seam isn't it, unless it's only
/// being renamed, which changes nothing else of it.
fn unmarked(name: &str, renamed: bool, seam: Option<bool>) -> Option<bool> {
    seam.or_else(|| (!renamed && !zd_core::table_model::is_seam_level(name)).then_some(false))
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
        let calc = table.calculated.iter().find(|c| c.name == l.was.as_deref().unwrap_or(name));
        let was_calc = calc.is_some();
        if l.kind == Some(ColumnKind::Calculated) && !was_calc {
            return Err(at(format!("{name}: a calculated field is made with its formula, not here")));
        }
        if let Some(c) = calc {
            if l.words.unwrap_or(false) != c.words || l.basis.is_some() {
                return Err(at(format!("{name} is worked out by its formula: {}, its basis its inputs'", if c.words { "words" } else { "numbers" })));
            }
            let unit = if c.words { None } else { Some(l.unit.unwrap_or_default()) };
            fields.push(SchemaField { name: name.into(), was: l.was, unit, rule: l.rule, ..Default::default() });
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
