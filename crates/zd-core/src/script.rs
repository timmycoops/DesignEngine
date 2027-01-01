//! A script of the project (the Build Plan's "Tables and scripts plan", decision 9, `docs/decisions/0099-tables-and-scripts.md`):
//! Starlark that a dataflow's formula, a calculated column or another script loads by its name,
//! `load("qualities", "by_tonnes")`, so a site's own functions are written once and used everywhere. What loads it keeps
//! its id, so a run names the revision it read.

use serde::{Deserialize, Serialize};

/// Its Starlark, and a line on what it's for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub source: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// The tables a script looks up by name, in order, each once (the Build Plan's "Schedule quantities plan", decisions 1
/// and 2): `lookup("Rates", "bcm_per_hour", ...)` names Rates, `interpolate("Yield curve", ...)` names Yield curve,
/// `rows(of="Blocks")` names Blocks (decision 0151). A name worked out as the script runs can't be read off its source,
/// and isn't bound.
pub fn lookups_in(source: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let of = rows_in(source).into_iter().filter_map(|r| r.of).map(|n| (n, String::new()));
    for (name, _) in calls_in(source, "lookup").into_iter().chain(calls_in(source, "interpolate")).chain(of) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The curves a script reads, each its table and `x` column as written: `interpolate("Yield curve", unit.ash, x="ash",
/// ...)` gives ("Yield curve", "ash"), so the table can be checked as a curve when either is saved. One read with a key
/// nearest or between (Waste allocation plan, decision 6) reads a grid, many rows at each `x`, and isn't checked so.
pub fn curves_in(source: &str) -> Vec<(String, String)> {
    calls_in(source, "interpolate")
        .into_iter()
        .filter(|(_, rest)| !rest.contains("nearest(") && !rest.contains("between("))
        .filter_map(|(name, rest)| quoted_after(&rest, "x").map(|x| (name, x)))
        .collect()
}

/// A named argument's quoted value in what follows a call's first argument: `x="ash"` gives ash.
fn quoted_after(rest: &str, key: &str) -> Option<String> {
    let mut from = 0;
    while let Some(at) = rest[from..].find(key).map(|a| a + from) {
        from = at + key.len();
        if rest[..at].chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let Some(after) = rest[from..].trim_start().strip_prefix('=') else { continue };
        let after = after.trim_start();
        let quote = match after.chars().next() {
            Some(q @ ('"' | '\'')) => q,
            _ => continue,
        };
        return after[1..].find(quote).map(|end| after[1..1 + end].to_string());
    }
    None
}

/// Each call of `function` whose first argument is a quoted name: the name, and the rest of its line after it.
fn calls_in(source: &str, function: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in source.lines() {
        let line = line.split('#').next().unwrap_or("");
        let mut from = 0;
        while let Some(at) = line[from..].find(function).map(|a| a + from) {
            from = at + function.len();
            if line[..at].chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                continue;
            }
            let Some(rest) = line[from..].trim_start().strip_prefix('(') else { continue };
            let rest = rest.trim_start();
            let quote = match rest.chars().next() {
                Some(q @ ('"' | '\'')) => q,
                _ => continue,
            };
            if let Some(end) = rest[1..].find(quote) {
                out.push((rest[1..1 + end].to_string(), rest[2 + end..].to_string()));
            }
        }
    }
    out
}

/// What a script reads of other rows (the Build Plan's "Table calculations plan", TC2,
/// `docs/decisions/0151-other-rows.md`), read off its source: a `rows(…)` call and what follows it, or a `.total(…)` and
/// the like on rows held in a name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowsRead {
    /// The line it's on, from 1.
    pub line: usize,
    /// The other table it reads, `of="Blocks"`; none for its own.
    pub of: Option<String>,
    /// On rows its source doesn't say the table of: a function handed them. They may be its own table's or any it reads.
    pub either: bool,
    /// The columns it names: added up, weighted by, filtered on.
    pub columns: Vec<String>,
    /// The orders it puts them in, as written: `margin down`.
    pub orders: Vec<String>,
    /// The columns it's within, which both tables have.
    pub within: Vec<String>,
    /// A name of it is worked out as the script runs, so it may be any column.
    pub built: bool,
}

/// An order as it's written, `margin down`: the column, and whether the most comes first where it says. A column of the
/// whole name is that column.
pub fn order_named(by: &str) -> (&str, Option<bool>) {
    let by = by.trim();
    for (end, down) in [(" down", true), (" up", false)] {
        let at = by.len().saturating_sub(end.len());
        if at > 0 && by.is_char_boundary(at) && by[at..].eq_ignore_ascii_case(end) {
            return (by[..at].trim_end(), Some(down));
        }
    }
    (by, None)
}

impl RowsRead {
    /// Whether it names a column of the rows it reads, its case aside.
    pub fn names(&self, column: &str) -> bool {
        self.columns.iter().chain(&self.within).any(|c| c.eq_ignore_ascii_case(column))
            || self.orders.iter().any(|o| o.trim().eq_ignore_ascii_case(column) || order_named(o).0.eq_ignore_ascii_case(column))
    }

    /// Whether it may read its own table's rows.
    pub fn own(&self) -> bool {
        self.of.is_none()
    }

    /// The names it has that `known` isn't, as they're written: a column mistyped.
    pub fn unknown<'a>(&'a self, known: &'a dyn Fn(&str) -> bool) -> impl Iterator<Item = &'a str> {
        let orders = self.orders.iter().filter(move |o| !known(o.trim())).map(|o| order_named(o).0);
        self.columns.iter().chain(&self.within).map(String::as_str).chain(orders).filter(move |n| !known(n))
    }

    fn column(&mut self, arg: &[Piece]) {
        match named(arg) {
            Some(names) => self.columns.extend(names),
            None => self.built = true,
        }
    }

    /// The columns a filter names, each before its colon: in `"coal_out: <=" + row.end`, `coal_out`. What they may hold
    /// isn't a name, though a column may be called the same.
    fn filter(&mut self, arg: &[Piece]) {
        let (mut ends, mut found) = (true, false);
        for w in arg.iter().filter_map(Piece::words) {
            for (i, part) in w.split(';').enumerate().filter(|(_, part)| !part.trim().is_empty()) {
                let name = part.split_once(':').map_or("", |(n, _)| n.trim());
                match name {
                    // The rest of a value begun before it.
                    _ if i == 0 && !ends => {}
                    n if n.is_empty() || n.contains(['%', '{']) => self.built = true,
                    n => self.columns.push(n.to_string()),
                }
                found = true;
            }
            ends = w.trim_end().ends_with(';');
        }
        self.built |= !found;
    }
}

/// What's called on rows, each with a column in quotes.
const OF_ROWS: [&str; 6] = ["total", "average", "most", "least", "first", "last"];

/// A piece of a script: a name, words in quotes (their backslashes read), or one other character.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Name(String),
    Words(String),
    Other(char),
}

impl Piece {
    fn words(&self) -> Option<&str> {
        if let Piece::Words(w) = self { Some(w) } else { None }
    }
}

/// A script's pieces, its comments and spaces left out, and the line each is on.
fn pieces(source: &str) -> (Vec<Piece>, Vec<usize>) {
    let chars: Vec<char> = source.chars().collect();
    let (mut out, mut lines) = (Vec::new(), Vec::new());
    let (mut i, mut line) = (0, 1);
    while i < chars.len() {
        let c = chars[i];
        let (start, was) = (i, out.len());
        match c {
            '#' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '"' | '\'' => {
                let triple = chars[i..].starts_with(&[c, c, c]);
                i += if triple { 3 } else { 1 };
                let mut words = String::new();
                while i < chars.len() && !(if triple { chars[i..].starts_with(&[c, c, c]) } else { chars[i] == c || chars[i] == '\n' }) {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                    }
                    words.push(chars[i]);
                    i += 1;
                }
                i += if triple { 3 } else { 1 };
                out.push(Piece::Words(words));
            }
            c if c.is_alphabetic() || c == '_' => {
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                out.push(Piece::Name(chars[start..i].iter().collect()));
            }
            c => {
                // A backslash carries a line on to the next.
                if !c.is_whitespace() && c != '\\' {
                    out.push(Piece::Other(c));
                }
                i += 1;
            }
        }
        if out.len() > was {
            lines.push(line);
        }
        i = i.min(chars.len());
        line += chars[start..i].iter().filter(|c| **c == '\n').count();
    }
    (out, lines)
}

/// One argument of a call: its name where it's given one, and its pieces.
type Argument<'a> = (Option<&'a str>, &'a [Piece]);

/// A call's arguments, each its name where it's given one and its pieces, and where the call ends; `open` is its bracket.
fn arguments(p: &[Piece], open: usize) -> (Vec<Argument<'_>>, usize) {
    let (mut depth, mut from, mut i) = (1, open + 1, open + 1);
    let mut out = Vec::new();
    let mut take = |from: usize, to: usize| match &p[from..to] {
        [] => {}
        [Piece::Name(n), Piece::Other('='), rest @ ..] if rest.first() != Some(&Piece::Other('=')) => out.push((Some(n.as_str()), rest)),
        arg => out.push((None, arg)),
    };
    while i < p.len() {
        match &p[i] {
            Piece::Other('(' | '[' | '{') => depth += 1,
            Piece::Other(')' | ']' | '}') => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Piece::Other(',') if depth == 1 => {
                take(from, i);
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    take(from.min(i), i);
    (out, i)
}

/// The names an argument gives in quotes, a list's or a choice's each; none where one is built up as the script runs.
fn named(arg: &[Piece]) -> Option<Vec<String>> {
    let names: Vec<String> = arg.iter().filter_map(Piece::words).map(String::from).collect();
    let built = arg.iter().any(|p| matches!(p, Piece::Other('+' | '%')) || *p == Piece::Name("format".into()));
    (!names.is_empty() && !built).then_some(names)
}

/// What a script reads of other rows, a call at a time.
pub fn rows_in(source: &str) -> Vec<RowsRead> {
    if !source.contains("rows") && !OF_ROWS.iter().any(|m| source.contains(m)) {
        return Vec::new();
    }
    let (p, lines) = pieces(source);
    let name = |i: usize| if let Some(Piece::Name(n)) = p.get(i) { Some(n.as_str()) } else { None };
    let is = |i: usize, c: char| p.get(i) == Some(&Piece::Other(c));
    // `.total(` and the like, from its dot.
    let method = |dot: usize| is(dot, '.') && name(dot + 1).is_some_and(|n| OF_ROWS.contains(&n)) && is(dot + 2, '(');
    let read = |r: &mut RowsRead, dot: usize| arguments(&p, dot + 2).0.iter().for_each(|(_, a)| r.column(a));
    let mut out: Vec<RowsRead> = Vec::new();
    // Names that hold rows, `r = rows(within="strip")`, and the dots read with the call before them.
    let mut held: Vec<(&str, usize)> = Vec::new();
    let mut with_it = std::collections::HashSet::new();
    for (i, &line) in lines.iter().enumerate() {
        if name(i) == Some("rows") && is(i + 1, '(') && !(i > 0 && is(i - 1, '.')) {
            let (args, end) = arguments(&p, i + 1);
            let mut r = RowsRead { line, ..Default::default() };
            for (k, a) in &args {
                match *k {
                    Some("of") => match named(a) {
                        Some(w) if w.len() == 1 => r.of = w.into_iter().next(),
                        _ => r.either = true,
                    },
                    Some("within") => match named(a) {
                        Some(w) => r.within.extend(w),
                        None => r.built = true,
                    },
                    Some("by") => match named(a) {
                        Some(w) => r.orders.extend(w),
                        None => r.built = true,
                    },
                    Some("where") => r.filter(a),
                    _ => {}
                }
            }
            if method(end + 1) {
                read(&mut r, end + 1);
                with_it.insert(end + 1);
            }
            if i >= 2
                && is(i - 1, '=')
                && let Some(n) = name(i - 2)
            {
                held.push((n, out.len()));
            }
            out.push(r);
        } else if method(i) && !with_it.contains(&i) {
            let from = i.checked_sub(1).and_then(name).and_then(|n| held.iter().rev().find(|(h, _)| *h == n)).map(|(_, at)| &out[*at]);
            let mut r = match from {
                Some(f) => RowsRead { line, of: f.of.clone(), either: f.either, ..Default::default() },
                None => RowsRead { line, either: true, ..Default::default() },
            };
            read(&mut r, i);
            out.push(r);
        }
    }
    out
}

/// What a script reads of a scenario's last run (the Build Plan's "Table calculations plan", TC3,
/// `docs/decisions/0152-the-schedule-on-any-row.md`), read off its source: a `schedule("LOM", process="Coal dig")`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunAsked {
    /// The line it's on, from 1.
    pub line: usize,
    /// The scenario; none where its name is worked out as the script runs.
    pub scenario: Option<String>,
    /// The processes it names.
    pub processes: Vec<String>,
}

/// Each time a script reads a scenario's last run.
pub fn runs_in(source: &str) -> Vec<RunAsked> {
    if !source.contains("schedule") {
        return Vec::new();
    }
    let (p, lines) = pieces(source);
    let other = |i: usize, c: char| p.get(i) == Some(&Piece::Other(c));
    let mut out = Vec::new();
    for (i, &line) in lines.iter().enumerate() {
        if p[i] != Piece::Name("schedule".into()) || !other(i + 1, '(') || (i > 0 && other(i - 1, '.')) {
            continue;
        }
        let mut asked = RunAsked { line, ..Default::default() };
        for (k, a) in arguments(&p, i + 1).0 {
            match (k, a) {
                (None, [Piece::Words(w)]) if asked.scenario.is_none() => asked.scenario = Some(w.clone()),
                (Some("process"), a) => asked.processes.extend(named(a).unwrap_or_default()),
                _ => {}
            }
        }
        out.push(asked);
    }
    out
}

/// The scenarios a script reads the last run of by name, in order, each once.
pub fn scenarios_in(source: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in runs_in(source).into_iter().filter_map(|r| r.scenario) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The parameter columns a script reads through `p` (Table setup plan, decision 4): `p.min_burden`, `u.p.dip`,
/// `getattr(p, "rd_default", None)`, and a starter Move step's settings named in its top lines (`ROOF_LOSS =
/// "roof_loss"`, decision 0115), each once in order. A name built as the script runs isn't seen.
pub fn parameters_read_in(source: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        if !n.is_empty() && n != "at" && !names.iter().any(|m| m == n) {
            names.push(n.to_string());
        }
    };
    for line in source.lines() {
        let line = line.split('#').next().unwrap_or("");
        if let Some((name, value)) = line.split_once('=')
            && !name.is_empty()
            && name.trim_end().chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            && name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            && let Some(column) = value.trim().strip_prefix('"').and_then(|v| v.strip_suffix('"'))
        {
            add(column);
            continue;
        }
        let bytes = line.as_bytes();
        let mut from = 0;
        while let Some(at) = line[from..].find("p.").map(|a| a + from) {
            from = at + 2;
            if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_') {
                continue;
            }
            let name: String = line[at + 2..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            add(&name);
        }
        let mut from = 0;
        while let Some(at) = line[from..].find("getattr(").map(|a| a + from) {
            from = at + 8;
            let rest = line[at + 8..].trim_start();
            let Some(rest) = rest.strip_prefix('p').filter(|r| r.trim_start().starts_with(',')) else { continue };
            let rest = rest.trim_start()[1..].trim_start();
            let Some(q @ ('"' | '\'')) = rest.chars().next() else { continue };
            if let Some(end) = rest[1..].find(q) {
                add(&rest[1..1 + end]);
            }
        }
    }
    names
}

/// The columns a script reads of the parameter table named `table` by name: `lookup("Rates", "bcm_per_hour", ...)`
/// gives bcm_per_hour; `interpolate("Yield curve", x, x="ash", y="yield")` gives ash and yield; a column named as the
/// script runs, `lookup("Rates", name)`, gives `*`, every column.
pub fn columns_looked_up_in(source: &str, table: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (name, rest) in calls_in(source, "lookup") {
        if name != table {
            continue;
        }
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix(',') else { continue };
        let rest = rest.trim_start();
        // A column named as the script runs (`lookup("T", name)`) can't be read off it: every column, `*`.
        let Some(q @ ('"' | '\'')) = rest.chars().next() else {
            if !names.iter().any(|n| n == "*") {
                names.push("*".to_string());
            }
            continue;
        };
        if let Some(end) = rest[1..].find(q) {
            let column = rest[1..1 + end].to_string();
            if !names.contains(&column) {
                names.push(column);
            }
        }
    }
    for (name, rest) in calls_in(source, "interpolate") {
        if name != table {
            continue;
        }
        for key in ["x", "y"] {
            if let Some(column) = quoted_after(&rest, key).filter(|c| !names.contains(c)) {
                names.push(column);
            }
        }
    }
    names
}

/// The names a script's `load` lines ask for, in order, each once: `load("qualities", "by_tonnes")` asks for
/// `qualities`. Comments are passed over.
pub fn loads_in(source: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in source.lines() {
        let line = line.split('#').next().unwrap_or("").trim_start();
        let Some(rest) = line.strip_prefix("load") else { continue };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('(') else { continue };
        let rest = rest.trim_start();
        let quote = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => q,
            _ => continue,
        };
        if let Some(end) = rest[1..].find(quote) {
            let name = rest[1..1 + end].to_string();
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A starter Move step's settings, named in its top lines (decision 0115), read as the parameters it reads.
    #[test]
    fn a_starter_step_s_settings_are_the_parameters_it_reads() {
        let source = "ROOF_LOSS = \"roof_loss\"\nFLOOR_LOSS = \"floor_loss\"\nlower = \"not_a_setting\"\n\ndef allocate(column, p):\n    x = p.edge_loss\n";
        assert_eq!(parameters_read_in(source), ["roof_loss", "floor_loss", "edge_loss"]);
    }

    #[test]
    fn a_script_s_loads_are_read_off_its_source() {
        let source = "load(\"qualities\", \"by_tonnes\")\nload( 'limits', 'clamp_ash')\n# load(\"commented\", \"x\")\nload(\"qualities\", \"other\")\ndef formula(unit):\n    pass\n";
        assert_eq!(loads_in(source), ["qualities", "limits"]);
    }

    #[test]
    fn curves_and_lookups_are_read_off_the_source() {
        let source = "def formula(unit):
    y = interpolate(\"Yield curve\", unit.ash, x=\"ash\", y=\"yield\", seam=unit.seam)
    r = lookup('Rates', 'bcm_per_hour')  # lookup(\"not this\")
    z = my_lookup(\"nor this\")
";
        assert_eq!(lookups_in(source), ["Rates", "Yield curve"]);
        assert_eq!(curves_in(source), [("Yield curve".to_string(), "ash".to_string())]);
        // A grid read with a graded key isn't a curve to check: many rows at each x.
        assert!(curves_in("f = interpolate(\"Factors\", t, x=\"zone_thickness\", y=\"dragline\", dip=nearest(12))").is_empty());
    }

    #[test]
    fn what_a_script_reads_of_other_rows_is_read_off_it() {
        let own = |columns: &[&str], orders: &[&str], within: &[&str]| {
            let all = |w: &[&str]| w.iter().map(|w| w.to_string()).collect();
            RowsRead { line: 1, columns: all(columns), orders: all(orders), within: all(within), ..Default::default() }
        };
        assert_eq!(rows_in(r#"rows(by="margin down", upto=True).total("margin")"#), [own(&["margin"], &["margin down"], &[])]);
        assert_eq!(rows_in(r#"row.coal / rows(within=["strip", 'block']).total("Coal\\tonnes")"#), [own(&["Coal\\tonnes"], &[], &["strip", "block"])]);
        // What a filter may hold isn't a column: one called waste doesn't read itself here.
        assert_eq!(rows_in("rows(where=\"material: waste; ash: <18\") \\\n  .average(\"ash\", by=\"coal\")  # rows(by=\"no\")"), [own(&["material", "ash", "ash", "coal"], &[], &[])]);
        assert_eq!(rows_in("x = rows(next=4).count() + arrows(by=\"no\")"), [own(&[], &[], &[])]);
        // Another table's: its name is one the script looks up, and its columns aren't the row's own.
        let months = r#"rows(of="Blocks", where="coal_out: <=" + row.end + " 14:00; pit: 1", within="strip").total("coal")"#;
        let read = &rows_in(months)[0];
        assert_eq!((read.of.as_deref(), read.own(), read.built, read.columns.join(" "), read.names("COAL_OUT"), read.names("strip")), (Some("Blocks"), false, false, "coal_out pit coal".into(), true, true));
        assert_eq!(lookups_in(&format!("lookup(\"Prices\", \"x\") + {months}")), ["Prices", "Blocks"]);
        // Held in a name, its table is the one it was made of; handed to a function, it may be either.
        let held = rows_in("def formula(row):\n    r = rows(of=\"Blocks\")\n    row.x = r.total(\"coal\") / q.most(\"ash\") + near(row).first(\"rd\")\n");
        assert_eq!((held[1].of.as_deref(), held[1].names("coal"), held[1].line), (Some("Blocks"), true, 3));
        assert!(held[2].either && held[2].names("ash") && held[3].either && held[3].names("rd"));
        // A name worked out as it runs may be any.
        for built in ["rows(by=name).count()", "rows().total(what)", "rows().total(\"Coal\\\\\" + what)", "rows(where=w).count()", "rows(where=level + \": 1\").count()", "rows(where=\"%s: 1\" % level).count()", "rows(within=level).count()"] {
            assert!(rows_in(built)[0].built, "{built}");
        }
        assert!(!rows_in("rows(upto=True, last=n, where=\"ash: <%d\" % cut).count()")[0].built);
        assert!(own(&[], &["ROM ratio down"], &[]).names("ROM ratio") && !own(&[], &["ROM ratio down"], &[]).names("ratio") && own(&[], &["step up"], &[]).names("step up"));
        let known = |n: &str| ["coal", "margin"].contains(&n);
        assert_eq!(own(&["cole", "coal"], &["margin down", "ashes up"], &["strip"]).unknown(&known).collect::<Vec<_>>(), ["cole", "strip", "ashes"]);
    }

    #[test]
    fn the_parameters_a_script_reads_are_read_off_it() {
        let source = "def allocate(column, p):\n    t = p.min_burden + u.p.dip  # p.not_this\n    d = getattr(p, \"rd_default\", None)\n    r = lookup(\"Rates\", \"bcm\", key=1)\n    y = interpolate(\"Yield\", a, x=\"ash\", y=\"yield\")\n    top.p = 1\n";
        assert_eq!(parameters_read_in(source), ["min_burden", "dip", "rd_default"]);
        assert_eq!(columns_looked_up_in(source, "Rates"), ["bcm"]);
        assert_eq!(columns_looked_up_in(source, "Yield"), ["ash", "yield"]);
        assert!(columns_looked_up_in(source, "Other").is_empty());
        assert_eq!(columns_looked_up_in("f = lambda c: lookup(\"Rates\", c)\n", "Rates"), ["*"]);
    }
}