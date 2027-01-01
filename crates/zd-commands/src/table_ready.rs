//! Whether a schedule can map a table (Build a table plan, workstream 5, decision 0117; the fifth line 0119's): five
//! lines, each passing or saying what's missing. Worked out whenever shown, never stored; nothing here changes anything. Mapping a table to a
//! schedule stays the scheduler's (0100 stage A): this only says the table is ready for it.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use zd_core::{Body, ColumnValues, FieldRule, ObjectId, Project, Table, table_model::is_seam_level};

/// How many repeated or blank rows a line lists before saying how many more.
const LISTED: usize = 10;

/// One of the four lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadyLine {
    /// Levels a schedule can follow: a strip level and a block level above the seam, the blocks in order along it.
    Levels,
    /// Every node named once and none blank: a schedule finds a block by its key.
    Nodes,
    /// Every row's word for a Fixed level on its list (0119): the record names a schedule keeps to.
    Positions,
    /// Coal tonnes with a basis and waste BCM, each adding up.
    CoalAndWaste,
    /// Every quality weighted by tonnes (a density by volume).
    Qualities,
}

impl ReadyLine {
    /// The line's title, and its short word for the Tables list's "2 missing: levels, basis".
    pub fn words(&self) -> (&'static str, &'static str) {
        match self {
            ReadyLine::Levels => ("Levels a schedule can follow", "levels"),
            ReadyLine::Nodes => ("Every node named once", "names"),
            ReadyLine::Positions => ("Every row on its levels' lists", "positions"),
            ReadyLine::CoalAndWaste => ("Coal tonnes and waste BCM, each with its basis", "coal and waste"),
            ReadyLine::Qualities => ("Qualities carried by tonnes", "qualities"),
        }
    }
}

/// A line worked out.
#[derive(Debug, Clone, Serialize)]
pub struct ReadyCheck {
    pub line: ReadyLine,
    pub title: String,
    pub ok: bool,
    /// What it found, or what's missing, in a planner's words.
    pub said: String,
    /// The fields behind it: the coal and waste fields used, or the qualities named.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
    /// The rows behind it, counted from 0: the first repeated or blank rows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<usize>,
    /// A filter picking the first node named twice, for the grid to open on: its name where the table has a name
    /// field, else its word at each level.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub when: BTreeMap<String, String>,
}

/// Whether a schedule can map a table.
#[derive(Debug, Clone, Serialize)]
pub struct ScheduleReady {
    pub ready: bool,
    pub lines: Vec<ReadyCheck>,
    /// The short words of the lines that don't pass, in order.
    pub missing: Vec<String>,
    /// The schedule quantities it has (`Scheduled\…` fields of numbers): said, not asked for (0117 ws5, question 2).
    pub schedule_fields: Vec<String>,
    /// How many of its own checks fail now: said beside it, never stopping it (question 1).
    pub checks_failing: usize,
    /// The whole in a few words: `ready`, `ready for coal and waste only`, `2 missing: levels, coal and waste`, with
    /// `; 1 check fails` after.
    pub said: String,
}

/// Whether a schedule can map the table `table` of the project.
pub fn schedule_ready(project: &Project, table: ObjectId) -> Result<ScheduleReady, String> {
    let o = project.object(table).ok_or_else(|| format!("no object {table}"))?;
    let Body::Table(t) = &o.body else { return Err(format!("{} isn't a table", o.name)) };
    let failing = if t.checks.is_empty() {
        0
    } else {
        crate::table_checks::table_checks(project, table)?.iter().filter(|c| c.outcome == crate::table_checks::CheckOutcome::Fails).count()
    };
    Ok(table_ready(t, failing))
}

/// The five lines on a table, with how many of its checks fail.
pub fn table_ready(t: &Table, checks_failing: usize) -> ScheduleReady {
    let lines = vec![levels_line(t), nodes_line(t), positions_line(t), coal_and_waste_line(t), qualities_line(t)];
    let missing: Vec<String> = lines.iter().filter(|l| !l.ok).map(|l| l.line.words().1.to_string()).collect();
    let schedule_fields = scheduled_fields(t);
    let ready = missing.is_empty();
    let mut said = if !ready {
        format!("{} missing: {}", missing.len(), missing.join(", "))
    } else if schedule_fields.is_empty() {
        "ready for coal and waste only".to_string()
    } else {
        "ready".to_string()
    };
    if checks_failing > 0 {
        said.push_str(&format!("; {checks_failing} check{} {}", if checks_failing == 1 { "" } else { "s" }, if checks_failing == 1 { "fails" } else { "fail" }));
    }
    ScheduleReady { ready, lines, missing, schedule_fields, checks_failing, said }
}

fn line(line: ReadyLine, ok: bool, said: String) -> ReadyCheck {
    ReadyCheck { line, title: line.words().0.to_string(), ok, said, fields: Vec::new(), rows: Vec::new(), when: BTreeMap::new() }
}

/// The strip and block levels as the scheduler's dependencies read them (0111 decision 7): the block level is the one
/// just above the seam level (the last level where there's none), the strip level the one above that.
fn levels_line(t: &Table) -> ReadyCheck {
    let names = t.level_names();
    if names.is_empty() {
        return line(ReadyLine::Levels, false, "no levels: name its levels on Build's Levels…, a strip level and a block level at least".into());
    }
    let seam = names.iter().position(|l| is_seam_level(l));
    let block = match seam {
        Some(s) => s.checked_sub(1),
        None => Some(names.len() - 1),
    };
    let Some(b) = block.filter(|&b| b >= 1) else {
        let above = match seam {
            Some(0) => format!("nothing above {}", names[0]),
            _ => format!("only {}", names[..block.map_or(0, |b| b + 1)].join(" › ")),
        };
        return line(ReadyLine::Levels, false, format!("needs a strip level and a block level above the seam: it has {above}"));
    };
    let (strip, block) = (&names[b - 1], &names[b]);
    let order = if t.positions(block).is_some() { "by its positions" } else { "by name, in natural order (B2 before B10)" };
    let below = seam.map_or(String::new(), |s| format!(", {} down the stack", names[s..].join(" › ")));
    line(ReadyLine::Levels, true, format!("{} › {block} along each {strip} {order}{below}", names[..b].join(" › ")))
}

/// Every node named once (0111 decision 1): the first rows that repeat a name, or have none, listed.
fn nodes_line(t: &Table) -> ReadyCheck {
    if t.rows() == 0 {
        return line(ReadyLine::Nodes, false, "no rows yet: add an input on Build".into());
    }
    let names = t.node_names();
    let mut first: HashMap<&str, usize> = HashMap::new();
    let (mut repeated, mut blank) = (Vec::new(), Vec::new());
    for (i, n) in names.iter().enumerate() {
        if n.is_empty() {
            blank.push(i);
        } else if let Some(&j) = first.get(n.as_str()) {
            repeated.push((j, i));
        } else {
            first.insert(n, i);
        }
    }
    if repeated.is_empty() && blank.is_empty() {
        return line(ReadyLine::Nodes, true, format!("all {} nodes named once", fmt_count(names.len())));
    }
    let mut parts = Vec::new();
    if !repeated.is_empty() {
        let shown: Vec<String> = repeated.iter().take(LISTED).map(|&(j, i)| format!("{} (rows {} and {})", names[i], j + 1, i + 1)).collect();
        parts.push(format!("{} named twice: {}{}", plural(repeated.len(), "row is", "rows are"), shown.join(", "), more(repeated.len())));
    }
    if !blank.is_empty() {
        let shown: Vec<String> = blank.iter().take(LISTED).map(|i| (i + 1).to_string()).collect();
        parts.push(format!("{} no name: {}{}", plural(blank.len(), "row has", "rows have"), shown.join(", "), more(blank.len())));
    }
    let mut l = line(ReadyLine::Nodes, false, parts.join("; "));
    l.rows = repeated.iter().flat_map(|&(j, i)| [j, i]).chain(blank.iter().copied()).take(2 * LISTED).collect();
    l.rows.sort_unstable();
    l.rows.dedup();
    if let Some(&(_, i)) = repeated.first() {
        l.when = node_filter(t, &names[i], i);
    }
    l
}

/// Every row on its Fixed levels' lists (0119): the words off them said by level with their rows, the Grid opened on the
/// first. A table with no Fixed level passes, saying its lists take what the rows bring.
fn positions_line(t: &Table) -> ReadyCheck {
    let fixed: Vec<String> = t.levels.iter().filter(|l| l.fixed).map(|l| l.name.clone()).collect();
    if fixed.is_empty() {
        return line(ReadyLine::Positions, true, "no level's list is fixed: each takes the words its rows bring".into());
    }
    let Some(said) = t.off_lists_said() else {
        return line(ReadyLine::Positions, true, format!("every row on the fixed list{} of {}", if fixed.len() == 1 { "" } else { "s" }, fixed.join(", ")));
    };
    let off = t.off_lists();
    let mut l = line(ReadyLine::Positions, false, said);
    l.rows = off.iter().flat_map(|o| o.rows.iter().copied()).collect();
    l.rows.sort_unstable();
    l.rows.dedup();
    l.rows.truncate(2 * LISTED);
    if let Some(o) = off.iter().find(|o| !o.word.is_empty()) {
        l.when = BTreeMap::from([(o.level.clone(), o.word.clone())]);
    }
    l
}

/// A filter picking one node: its name where the table has a name field, else its word at each level.
fn node_filter(t: &Table, name: &str, row: usize) -> BTreeMap<String, String> {
    if t.column("name").is_some() {
        return BTreeMap::from([("name".to_string(), name.to_string())]);
    }
    t.level_names().into_iter().zip(t.level_words()).filter_map(|(l, w)| (!w[row].is_empty()).then(|| (l, w[row].clone()))).collect()
}

fn more(n: usize) -> String {
    if n > LISTED { format!(" and {} more", fmt_count(n - LISTED)) } else { String::new() }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{} {many}", fmt_count(n)) }
}

fn fmt_count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (k, c) in s.chars().enumerate() {
        if k > 0 && (s.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A field's name split into its folders and last name, lower case.
fn parts(name: &str) -> Vec<String> {
    name.split('\\').map(|p| p.trim().to_ascii_lowercase()).collect()
}

/// Whether a field's name says it's of a material: a folder or a word of its name.
fn is_of(name: &str, material: &str) -> bool {
    parts(name).iter().any(|p| p == material || p.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == material))
}

fn is_volume_unit(unit: &str) -> bool {
    matches!(unit, "m3" | "m³" | "bcm" | "BCM")
}

/// How well a field fits as the coal tonnes or waste BCM: a reserves table's own name first (in situ), then any stage's,
/// then any field of the material in that unit.
fn rank(name: &str, last: &str) -> u8 {
    let p = parts(name);
    let first = p.first().map(String::as_str).unwrap_or("");
    match (p.len(), p.last().map(String::as_str) == Some(last), first) {
        (3, true, "insitu" | "in situ") => 0,
        (3, true, _) => 1,
        _ => 2,
    }
}

/// Coal tonnes with a basis and waste BCM, each a field of numbers that adds up (0117 decision 9). Found by name: a
/// reserves table's `<stage>\Coal\tonnes` and `<stage>\Waste\volume` first, else any field in t or m³ whose name says
/// coal or waste. Picking which field is which stays the scheduler's mapping (question 3).
fn coal_and_waste_line(t: &Table) -> ReadyCheck {
    let adds = |c: &&zd_core::TableColumn| matches!(c.values, ColumnValues::Number(_)) && c.rule == Some(FieldRule::AddsUp);
    let mut coal: Vec<&zd_core::TableColumn> = t.columns.iter().filter(adds).filter(|c| c.unit == "t" && is_of(&c.name, "coal")).collect();
    coal.sort_by_key(|c| rank(&c.name, "tonnes"));
    let mut waste: Vec<&zd_core::TableColumn> = t.columns.iter().filter(adds).filter(|c| is_volume_unit(&c.unit) && is_of(&c.name, "waste")).collect();
    waste.sort_by_key(|c| rank(&c.name, "volume"));
    let mut missing = Vec::new();
    let mut found = Vec::new();
    let mut fields = Vec::new();
    // The coal a schedule maps is the first found (in situ first): it carries its own basis, never another stage's.
    match coal.first() {
        None => missing.push("no coal tonnes: a field in t that adds up, coal in its name (Insitu\\Coal\\tonnes)".to_string()),
        Some(c) => {
            match c.basis {
                None => missing.push(format!("{} has no basis: set it on Build's Fields… (in situ, air dried or as received)", c.name)),
                Some(b) => found.push(format!("coal {} ({})", c.name, b.words())),
            }
            fields.push(c.name.clone());
        }
    }
    match waste.first() {
        None => missing.push("no waste BCM: a field in m³ that adds up, waste in its name (Insitu\\Waste\\volume)".to_string()),
        Some(c) => {
            found.push(format!("waste {}", c.name));
            fields.push(c.name.clone());
        }
    }
    let ok = missing.is_empty();
    let mut l = line(ReadyLine::CoalAndWaste, ok, if ok { found.join(", ") } else { missing.join("; ") });
    l.fields = fields;
    l
}

/// Every quality carried by tonnes (0111 decision 3): a quality is a field in % or per kg (ash, CV) or an approximate one
/// (CSN, HGI), weighted by a weight in t or by a volume times a density. One with no weight, or weighted by an area, a
/// length or a volume alone, is named. A density, a dip, a thickness or a centroid isn't a quality: it's left to its own
/// rule.
fn qualities_line(t: &Table) -> ReadyCheck {
    let mut named: Vec<(String, String)> = Vec::new();
    let unit_of = |name: &str| t.column(name).map(|c| c.unit.clone()).unwrap_or_default();
    let mut weighed = 0;
    let fields = t.columns.iter().filter(|c| matches!(c.values, ColumnValues::Number(_))).map(|c| (&c.name, &c.unit, c.rule.as_ref())).chain(t.calculated.iter().filter(|c| !c.words).map(|c| (&c.name, &c.unit, Some(&c.rule))));
    for (name, unit, rule) in fields {
        let quality_unit = unit.contains('%') || unit.ends_with("/kg");
        if !quality_unit && !matches!(rule, Some(FieldRule::Approximate(_))) {
            continue;
        }
        match rule.and_then(|r| r.weight().map(|w| (r, w))) {
            Some((_, w)) => {
                weighed += 1;
                let Some(weight) = t.beside(name, &w.field) else {
                    named.push((name.clone(), format!("weighted by {}, which the table hasn't", w.field)));
                    continue;
                };
                if t.column(weight).and_then(|c| c.rule.as_ref()) != Some(&FieldRule::AddsUp) {
                    named.push((name.clone(), format!("weighted by {weight}, which doesn't add up")));
                    continue;
                }
                let wu = unit_of(weight);
                let by_tonnes = wu == "t" || (is_volume_unit(&wu) && w.times.is_some());
                if !by_tonnes {
                    let what = match wu.as_str() {
                        "m2" | "m²" => "an area".to_string(),
                        "m" => "a length".to_string(),
                        u if is_volume_unit(u) => "a volume with no density".to_string(),
                        "" => "a field with no unit".to_string(),
                        u => format!("a field in {u}"),
                    };
                    named.push((name.clone(), format!("weighted by {weight}, {what}, not tonnes")));
                }
            }
            None if quality_unit => match rule {
                Some(FieldRule::Ratio { .. } | FieldRule::FromInputs) => {}
                Some(r) => named.push((name.clone(), format!("{}: a quality is weighted by tonnes", r.words()))),
                None => named.push((name.clone(), "no rule to carry it: weight it by tonnes on Build's Fields…".to_string())),
            },
            None => {}
        }
    }
    if named.is_empty() {
        let said = if weighed == 0 { "no qualities to carry".to_string() } else { format!("{} carried by tonnes", plural(weighed, "quality", "qualities")) };
        return line(ReadyLine::Qualities, true, said);
    }
    let shown: Vec<String> = named.iter().take(LISTED).map(|(n, why)| format!("{n} {why}")).collect();
    let mut l = line(ReadyLine::Qualities, false, format!("{}{}", shown.join("; "), more(named.len())));
    l.fields = named.into_iter().map(|(n, _)| n).collect();
    l
}

/// The schedule quantities a table has: its fields of numbers under `Scheduled\`.
fn scheduled_fields(t: &Table) -> Vec<String> {
    t.columns.iter().filter(|c| matches!(c.values, ColumnValues::Number(_)) && parts(&c.name).first().is_some_and(|p| p == "scheduled") && c.name.contains('\\')).map(|c| c.name.clone()).collect()
}
