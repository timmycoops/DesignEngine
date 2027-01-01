//! A script of the project (the Build Plan's "Tables and scripts plan", decision 9, `docs/decisions/0099-tables-and-scripts.md`):
//! Starlark that a dataflow's formula, a calculated column or another script loads by its name,
//! `load("qualities", "by_tonnes")`, so a site's own functions are written once and used everywhere. What loads it keeps
//! its id, so a run names the revision it read.

use std::ops::Range;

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

/// The tables a script looks up by a whole row, `lookup("Losses", "loss", row)`, each with the keys it gives by name beside
/// it: what the table is matched on is read off the row, whatever it's called (decision 0159).
pub fn looked_up_by_row(source: &str) -> Vec<(String, Vec<String>)> {
    let p = pieces(source).0;
    let mut out = Vec::new();
    for i in 0..p.len() {
        let called = p[i] == Piece::Name("lookup".into()) && p.get(i + 1) == Some(&Piece::Other('(')) && !(i > 0 && p[i - 1] == Piece::Other('.'));
        let Some(table) = p.get(i + 2).and_then(Piece::words).filter(|_| called) else { continue };
        let args = arguments(&p, i + 1).0;
        // After the table and the column, the row.
        let row = args.iter().find(|(k, _)| *k == Some("record")).or_else(|| args.iter().filter(|(k, _)| k.is_none()).nth(2));
        if row.is_some_and(|(_, a)| p[a.clone()] != [Piece::Name("None".into())]) {
            out.push((table.to_string(), args.iter().filter_map(|(k, _)| k.map(String::from)).collect()));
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
    let (out, lines, _) = pieces_at(source);
    (out, lines)
}

/// [`pieces`], and where each is in the source, its quotes included.
fn pieces_at(source: &str) -> (Vec<Piece>, Vec<usize>, Vec<Range<usize>>) {
    let (bytes, chars): (Vec<usize>, Vec<char>) = source.char_indices().unzip();
    let byte = |i: usize| bytes.get(i).copied().unwrap_or(source.len());
    let (mut out, mut lines, mut spans) = (Vec::new(), Vec::new(), Vec::new());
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
            spans.push(byte(start)..byte(i));
        }
        i = i.min(chars.len());
        line += chars[start..i].iter().filter(|c| **c == '\n').count();
    }
    (out, lines, spans)
}

/// One argument of a call: its name where it's given one, and which pieces it is.
type Argument<'a> = (Option<&'a str>, Range<usize>);

/// A call's arguments, each its name where it's given one and its pieces, and where the call ends; `open` is its bracket.
fn arguments(p: &[Piece], open: usize) -> (Vec<Argument<'_>>, usize) {
    let (mut depth, mut from, mut i) = (1, open + 1, open + 1);
    let mut out = Vec::new();
    let mut take = |from: usize, to: usize| match &p[from..to] {
        [] => {}
        [Piece::Name(n), Piece::Other('='), rest @ ..] if rest.first() != Some(&Piece::Other('=')) => out.push((Some(n.as_str()), from + 2..to)),
        _ => out.push((None, from..to)),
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
    let read = |r: &mut RowsRead, dot: usize| arguments(&p, dot + 2).0.into_iter().for_each(|(_, a)| r.column(&p[a]));
    let mut out: Vec<RowsRead> = Vec::new();
    // Names that hold rows, `r = rows(within="strip")`, and the dots read with the call before them.
    let mut held: Vec<(&str, usize)> = Vec::new();
    let mut with_it = std::collections::HashSet::new();
    for (i, &line) in lines.iter().enumerate() {
        if name(i) == Some("rows") && is(i + 1, '(') && !(i > 0 && is(i - 1, '.')) {
            let (args, end) = arguments(&p, i + 1);
            let mut r = RowsRead { line, ..Default::default() };
            for (k, a) in args {
                let a = &p[a];
                match k {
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

/// What the names in a formula become (the Build Plan's "Table calculations plan", TC7,
/// `docs/decisions/0158-templates-hold-everything.md`), each none to leave it as it's written.
pub struct Respell<'a> {
    /// A column or a level of the formula's own table.
    pub column: &'a dyn Fn(&str) -> Option<String>,
    /// A table it looks up.
    pub table: &'a dyn Fn(&str) -> Option<String>,
    /// A scenario it reads the last run of.
    pub scenario: &'a dyn Fn(&str) -> Option<String>,
    /// What a parameter table it looks up is filtered by: the table as written, and the key.
    pub key: &'a dyn Fn(&str, &str) -> Option<String>,
    /// What a table it looks up by the whole row goes by that the row has under another name, each with that name: the row's is
    /// given beside it (decision 0159).
    pub beside: &'a dyn Fn(&str) -> Vec<(String, String)>,
}

/// A formula with the names it has for its own table's columns, the tables it looks up and the scenarios it reads spelled
/// another way, and the rest of it as written; none where nothing changes. Only a name where a name is read is changed: words a
/// formula compares or gives (`"coal"`), a comment, and another table's own columns aren't.
pub fn respelled(source: &str, to: &Respell<'_>) -> Option<String> {
    let (p, _, at) = pieces_at(source);
    let name = |i: usize| if let Some(Piece::Name(n)) = p.get(i) { Some(n.as_str()) } else { None };
    let words = |i: usize| p.get(i).and_then(Piece::words);
    let is = |i: usize, c: char| p.get(i) == Some(&Piece::Other(c));
    // What a row is called: `row`, and what each function in it calls the first thing it's handed.
    let mut rows_called = vec!["row"];
    rows_called.extend((0..p.len()).filter(|&i| name(i) == Some("def") && is(i + 2, '(')).filter_map(|i| name(i + 3)));
    let mut out: Vec<(Range<usize>, String)> = Vec::new();
    // Where a name that had to go in brackets is closed.
    let mut closed: Vec<(Range<usize>, String)> = Vec::new();
    let mut put = |i: usize, new: Option<String>| out.extend(new.map(|n| (at[i].clone(), n)));
    let column = |w: &str| (to.column)(w);
    let in_order = |w: &str| column(w).or_else(|| Some(format!("{}{}", column(order_named(w).0)?, &w.trim()[order_named(w).0.len()..])));
    let in_filter = |w: &str| with_keys_named(w, &column);
    // The pieces of an argument that are words, each put through one of these.
    let each = |a: Range<usize>, how: &dyn Fn(&str) -> Option<String>| -> Vec<(usize, Option<String>)> { a.filter_map(|i| words(i).map(|w| (i, how(w).map(|n| in_quotes(&n))))).collect() };
    // Names that hold this table's rows, `r = rows(within="strip")`.
    let mut held: Vec<&str> = Vec::new();
    let mut own_call_ends = std::collections::HashSet::new();
    for i in 0..p.len() {
        let after_dot = i > 0 && is(i - 1, '.');
        if !after_dot && name(i).is_some_and(|n| rows_called.contains(&n)) {
            if is(i + 1, '.')
                && let Some(n) = name(i + 2)
                && !is(i + 3, '(')
                && let Some(new) = column(n)
            {
                if plain_word(&new) {
                    put(i + 2, Some(new));
                } else {
                    put(i + 1, Some(String::new()));
                    put(i + 2, Some(format!("[{}]", in_quotes(&new))));
                }
            } else if is(i + 1, '[')
                && is(i + 3, ']')
                && let Some(w) = words(i + 2)
            {
                put(i + 2, column(w).map(|n| in_quotes(&n)));
            } else if i >= 2
                && name(i - 2) == Some("getattr")
                && is(i + 1, ',')
                && let Some(w) = words(i + 2)
            {
                put(i + 2, column(w).map(|n| in_quotes(&n)));
            }
        }
        match name(i) {
            Some("rows") if !after_dot && is(i + 1, '(') => {
                let (args, end) = arguments(&p, i + 1);
                let own = !args.iter().any(|(k, _)| *k == Some("of"));
                for (k, a) in args {
                    let found = match k {
                        Some("of") => each(a, &|w| (to.table)(w)),
                        Some("within") if own => each(a, &column),
                        Some("by") if own => each(a, &in_order),
                        Some("where") if own => each(a, &in_filter),
                        _ => Vec::new(),
                    };
                    found.into_iter().for_each(|(i, new)| put(i, new));
                }
                if own {
                    own_call_ends.insert(end + 1);
                    if i >= 2 && is(i - 1, '=') {
                        held.extend(name(i - 2));
                    }
                }
            }
            Some("schedule") if !after_dot && is(i + 1, '(') => {
                if let Some(w) = words(i + 2) {
                    put(i + 2, (to.scenario)(w).map(|n| in_quotes(&n)));
                }
            }
            Some("lookup" | "interpolate") if !after_dot && is(i + 1, '(') => {
                let Some(table) = words(i + 2) else { continue };
                put(i + 2, (to.table)(table).map(|n| in_quotes(&n)));
                let (args, end) = arguments(&p, i + 1);
                for (k, a) in args.iter().cloned() {
                    let Some(new) = k.and_then(|k| (to.key)(table, k)) else { continue };
                    // The name and its `=` are the two pieces before what it's given.
                    if plain_word(&new) {
                        put(a.start - 2, Some(new));
                    } else {
                        put(a.start - 2, Some(format!("**{{{}", in_quotes(&new))));
                        put(a.start - 1, Some(": ".into()));
                        closed.push((at[a.end - 1].end..at[a.end - 1].end, "}".into()));
                    }
                }
                // The row it's handed whole, by the row's own name: what the table goes by and the row calls otherwise is given too.
                let row = args.iter().find(|(k, _)| *k == Some("record")).or_else(|| args.iter().filter(|(k, _)| k.is_none()).nth(2));
                if name(i) == Some("lookup")
                    && end < p.len()
                    && let Some(row) = row.filter(|(_, a)| a.len() == 1).and_then(|(_, a)| name(a.start)).filter(|n| rows_called.contains(n))
                {
                    let given = (to.beside)(table).into_iter().filter(|(k, _)| !args.iter().any(|(g, _)| g.is_some_and(|g| g.eq_ignore_ascii_case(k))));
                    let keys: Vec<String> = given.map(|(k, c)| if plain_word(&k) { format!("{k}={row}[{}]", in_quotes(&c)) } else { format!("**{{{}: {row}[{}]}}", in_quotes(&k), in_quotes(&c)) }).collect();
                    if !keys.is_empty() {
                        let after = at[end - 1].end;
                        closed.push((after..after, format!("{} {}", if is(end - 1, ',') { "" } else { "," }, keys.join(", "))));
                    }
                }
            }
            _ => {}
        }
        // `.total("coal")` and the like, on this table's rows.
        if is(i, '.') && name(i + 1).is_some_and(|n| OF_ROWS.contains(&n)) && is(i + 2, '(') {
            let on_held = i.checked_sub(1).and_then(name).is_some_and(|n| held.contains(&n));
            if on_held || own_call_ends.contains(&i) {
                for (_, a) in arguments(&p, i + 2).0 {
                    each(a, &column).into_iter().for_each(|(i, new)| put(i, new));
                }
            }
        }
    }
    out.extend(closed);
    out.sort_by_key(|(at, _)| at.start);
    let mut made = String::with_capacity(source.len());
    let mut from = 0;
    for (at, new) in out {
        made.push_str(&source[from..at.start]);
        made.push_str(&new);
        from = at.end;
    }
    made.push_str(&source[from..]);
    (made != source).then_some(made)
}

/// Filter words with what each part goes by spelled another way: `strip: 1-5; ash: <18`. What a part may hold isn't a name.
pub fn with_keys_named(words: &str, named: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut any = false;
    let out: Vec<String> = words
        .split(';')
        .map(|part| {
            let Some((k, rest)) = part.split_once(':') else { return part.to_string() };
            let Some(new) = named(k.trim()) else { return part.to_string() };
            any = true;
            let start = k.len() - k.trim_start().len();
            format!("{}{new}{}:{rest}", &k[..start], &k[start + k.trim().len()..])
        })
        .collect();
    any.then(|| out.join(";"))
}

/// Whether a name can follow a dot, or name an argument: letters, digits and `_`, not starting with a digit, and no word of the
/// language's own.
fn plain_word(name: &str) -> bool {
    const KEPT: [&str; 17] = ["and", "or", "not", "in", "if", "else", "for", "def", "return", "load", "lambda", "pass", "break", "continue", "is", "as", "class"];
    name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !KEPT.contains(&name)
}

/// A name in quotes as a script has it, its backslashes and quotes escaped.
fn in_quotes(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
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
            match (k, &p[a]) {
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

    /// A formula with the columns, tables, scenarios and keys in these pairs spelled another way.
    fn spelled(source: &str, columns: &[(&str, &str)], tables: &[(&str, &str)], keys: &[(&str, &str)]) -> Option<String> {
        let of = |pairs: &[(&str, &str)], n: &str| pairs.iter().find(|(a, _)| a.eq_ignore_ascii_case(n)).map(|(_, b)| b.to_string());
        respelled(source, &Respell { column: &|n| of(columns, n), table: &|n| of(tables, n), scenario: &|n| of(tables, n), key: &|_, n| of(keys, n), beside: &|_| Vec::new() })
    }

    /// A table the project has already, by Seam, looked up by a row whose seams are its Ply.
    #[test]
    fn a_row_that_calls_a_key_otherwise_gives_it_by_name() {
        let beside = |t: &str| if t == "Losses" { vec![("Seam".to_string(), "Ply".to_string())] } else { Vec::new() };
        let of = |source: &str, key: &str| respelled(source, &Respell { column: &|_| None, table: &|_| None, scenario: &|_| None, key: &|_, k| (k == "pit").then(|| key.to_string()), beside: &beside });
        for (was, now) in [
            (r#"row.t * (1 - lookup("Losses", "loss", row) / 100)"#, Some(r#"row.t * (1 - lookup("Losses", "loss", row, Seam=row["Ply"]) / 100)"#)),
            (r#"lookup("Losses", "loss", row, pit="N")"#, Some(r#"lookup("Losses", "loss", row, **{"Pit name": "N"}, Seam=row["Ply"])"#)),
            (r#"lookup("Losses", "loss", record=row, )"#, Some(r#"lookup("Losses", "loss", record=row, Seam=row["Ply"] )"#)),
            // Given already, another table, no row, and a row that isn't this one.
            (r#"lookup("Losses", "loss", row, seam="U")"#, None),
            (r#"lookup("Costs", "rate", row)"#, None),
            (r#"lookup("Losses", "loss")"#, None),
            (r#"lookup("Losses", "loss", other)"#, None),
        ] {
            assert_eq!(of(was, "Pit name").as_deref(), now, "{was}");
        }
        let spaced = |_: &str| vec![("Seam name".to_string(), "Ply".to_string())];
        let to = Respell { column: &|_| None, table: &|_| None, scenario: &|_| None, key: &|_, _| None, beside: &spaced };
        assert_eq!(respelled(r#"lookup("Losses", "loss", row)"#, &to).as_deref(), Some(r#"lookup("Losses", "loss", row, **{"Seam name": row["Ply"]})"#));
    }

    /// A run's column has its folders in its name, a backslash between, written twice in quotes: read and written so.
    #[test]
    fn a_name_with_folders_is_read_and_spelled_with_its_backslashes() {
        let to = [(r"Insitu\Coal\ash", r"ROM\Coal\ash"), ("coal", r"ROM\Coal\tonnes")];
        assert_eq!(spelled(r#"row["Insitu\\Coal\\ash"] * row.coal"#, &to, &[], &[]).as_deref(), Some(r#"row["ROM\\Coal\\ash"] * row["ROM\\Coal\\tonnes"]"#));
    }

    #[test]
    fn a_formula_s_columns_are_spelled_another_way_wherever_they_re_named_and_nowhere_else() {
        let to = [("coal", "Coal t"), ("waste", "waste_bcm"), ("strip", "Panel"), ("ash", "ash_ad")];
        for (was, now) in [
            ("row.waste / row.coal", Some(r#"row.waste_bcm / row["Coal t"]"#)),
            (r#"row["coal"] + getattr(row, 'waste', 0)"#, Some(r#"row["Coal t"] + getattr(row, "waste_bcm", 0)"#)),
            (r#"rows(by="coal down", upto=True).total("coal")"#, Some(r#"rows(by="Coal t down", upto=True).total("Coal t")"#)),
            (r#"row.coal / rows(within=["strip", "block"]).total("coal")"#, Some(r#"row["Coal t"] / rows(within=["Panel", "block"]).total("Coal t")"#)),
            (r#"rows(where="ash: <18; strip: 1-5").average("ash", by="coal")"#, Some(r#"rows(where="ash_ad: <18; Panel: 1-5").average("ash_ad", by="Coal t")"#)),
            // Words it compares or gives, a comment, a longer name and a number's own point aren't the column.
            (r#""coal" if row.material == "coal" else "waste"  # row.coal"#, None),
            ("row.coal_in + row.washed.coal", None),
            // Another table's rows are its own, and words it's handed.
            (r#"rows(of="Trucks", where="coal: >0").total("coal")"#, None),
        ] {
            assert_eq!(spelled(was, &to, &[], &[]).as_deref(), now, "{was}");
        }
        let long = "def formula(u, p):\n    r = rows(within=\"strip\")\n    u.ratio = r.total(\"waste\") / r.total(\"coal\")  # waste\n";
        assert_eq!(spelled(long, &to, &[], &[]).unwrap(), "def formula(u, p):\n    r = rows(within=\"Panel\")\n    u.ratio = r.total(\"waste_bcm\") / r.total(\"Coal t\")  # waste\n");
    }

    #[test]
    fn what_a_formula_looks_up_is_spelled_another_way_with_the_keys_it_s_found_by() {
        let tables = [("Prices", "Prices 2"), ("LOM", "LOM 2")];
        assert_eq!(spelled(r#"lookup("Prices", "price", on=row.end) + 1"#, &[], &tables, &[]).unwrap(), r#"lookup("Prices 2", "price", on=row.end) + 1"#);
        assert_eq!(spelled(r#"schedule("LOM", process="LOM").end"#, &[], &tables, &[]).unwrap(), r#"schedule("LOM 2", process="LOM").end"#);
        assert_eq!(spelled(r#"rows(of="Prices").total("LOM")"#, &[], &tables, &[]).unwrap(), r#"rows(of="Prices 2").total("LOM")"#);
        // A key by a name that can't be an argument's is handed over in brackets, what it's given spelled as well.
        let (columns, keys) = ([("seam", "Working section")], [("seam", "Working section")]);
        assert_eq!(spelled(r#"lookup("Prices", "price", seam=row.seam)"#, &columns, &[], &keys).unwrap(), r#"lookup("Prices", "price", **{"Working section": row["Working section"]})"#);
        assert_eq!(spelled(r#"lookup("Prices", "price", seam=row.seam, pit="A")"#, &[("seam", "ply")], &[], &[("seam", "ply")]).unwrap(), r#"lookup("Prices", "price", ply=row.ply, pit="A")"#);
    }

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

    #[test]
    fn a_table_looked_up_by_the_whole_row_says_the_keys_given_beside_it() {
        let by = looked_up_by_row("def formula(row, p):\n    a = lookup(\"Losses\", \"loss\", row) + lookup(\"Costs\", \"rate\", What=\"Waste\")\n    b = lookup(\"Rates\", \"rate\", row, seam=row[\"Ply\"], on=max(row.day, 3)) # lookup(\"Not this\", \"x\", row)\n    c = lookup(\"None\", \"x\", None)\n");
        assert_eq!(by, vec![("Losses".to_string(), vec![]), ("Rates".to_string(), vec!["seam".to_string(), "on".to_string()])]);
    }
}