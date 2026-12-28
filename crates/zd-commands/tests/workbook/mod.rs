//! Reads a report's workbook back and works its formulas out again, for the tests of `Session::write_schedule_workbook`.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{Cursor, Read};

use zd_commands::builtin::ReportSheet;

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Empty,
    N(f64),
    S(String),
    B(bool),
    Many(Vec<Val>),
}

impl Val {
    pub fn n(&self) -> f64 {
        match self {
            Val::N(v) => *v,
            Val::B(b) => f64::from(u8::from(*b)),
            Val::Empty => 0.0,
            v => panic!("{v:?} isn't a number"),
        }
    }

    fn all(self) -> Vec<Val> {
        if let Val::Many(v) = self { v } else { vec![self] }
    }

    /// Numbers only, as SUM reads a range: words and empties passed over.
    fn sum(self) -> f64 {
        self.all().iter().map(|v| if let Val::N(n) = v { *n } else { 0.0 }).sum()
    }
}

/// One operator over two values, or over each of a range.
fn each(a: Val, b: Val, f: &dyn Fn(&Val, &Val) -> Val) -> Val {
    match (&a, &b) {
        (Val::Many(x), Val::Many(y)) => Val::Many(x.iter().zip(y).map(|(x, y)| f(x, y)).collect()),
        (Val::Many(x), _) => Val::Many(x.iter().map(|x| f(x, &b)).collect()),
        _ => f(&a, &b),
    }
}

pub type At = (u32, u32);

#[derive(Default)]
pub struct Sheet {
    pub cells: HashMap<At, (Val, Option<String>)>,
    pub xml: String,
}

pub struct Book {
    pub names: Vec<String>,
    pub sheets: HashMap<String, Sheet>,
    pub parts: Vec<String>,
}

fn plain(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn inside<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let from = s.find(a)? + a.len();
    Some(&s[from..from + s[from..].find(b)?])
}

/// `C8` as its row and column, from 1.
fn place(cell: &str) -> At {
    let cell = cell.replace('$', "");
    let k = cell.find(|c: char| c.is_ascii_digit()).unwrap();
    (cell[k..].parse().unwrap(), cell[..k].bytes().fold(0, |n, c| n * 26 + u32::from(c - b'A') + 1))
}

impl Book {
    pub fn read(bytes: &[u8]) -> Book {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let parts: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
        let mut part = |name: &str| {
            let mut s = String::new();
            zip.by_name(name).unwrap_or_else(|e| panic!("{name}: {e}")).read_to_string(&mut s).unwrap();
            s
        };
        let words: Vec<String> = part("xl/sharedStrings.xml").split("<si>").skip(1).map(|s| plain(&s[s.find('>').unwrap() + 1..s.find("</t>").unwrap()])).collect();
        let names: Vec<String> = part("xl/workbook.xml").split("<sheet ").skip(1).map(|s| plain(inside(s, "name=\"", "\"").unwrap())).collect();
        let mut sheets = HashMap::new();
        for (k, name) in names.iter().enumerate() {
            let xml = part(&format!("xl/worksheets/sheet{}.xml", k + 1));
            let mut cells = HashMap::new();
            for c in xml.split("<c ").skip(1) {
                let (head, body) = c.split_once('>').unwrap();
                let v = inside(body, "<v>", "</v>").map(plain);
                let value = match (inside(head, "t=\"", "\""), v) {
                    (Some("s"), Some(v)) => Val::S(words[v.parse::<usize>().unwrap()].clone()),
                    (Some("str"), v) => Val::S(v.unwrap_or_default()),
                    (None, Some(v)) => Val::N(v.parse().unwrap()),
                    (None, None) => Val::Empty,
                    other => panic!("{other:?}"),
                };
                cells.insert(place(inside(head, "r=\"", "\"").unwrap()), (value, inside(body, "<f>", "</f>").map(plain)));
            }
            sheets.insert(name.clone(), Sheet { cells, xml });
        }
        Book { names, sheets, parts }
    }

    pub fn stored(&self, sheet: &str, at: At) -> Val {
        self.sheets[sheet].cells.get(&at).map_or(Val::Empty, |c| c.0.clone())
    }

    /// A cell worked out again, never read from what's stored beside its formula.
    pub fn worked(&self, sheet: &str, at: At) -> Val {
        match self.sheets.get(sheet).unwrap_or_else(|| panic!("no sheet {sheet}")).cells.get(&at) {
            None => Val::Empty,
            Some((v, None)) => v.clone(),
            Some((_, Some(f))) => {
                let mut r = Reader { book: self, sheet, f, at: 0 };
                let v = r.compare();
                assert_eq!(r.at, f.len(), "read to the end of {f}");
                v
            }
        }
    }

    /// Every formula comes to what's stored with it. Returns how many there are.
    pub fn formulas_hold(&self) -> usize {
        let mut n = 0;
        for (name, sheet) in &self.sheets {
            for (at, (stored, f)) in &sheet.cells {
                let Some(f) = f else { continue };
                n += 1;
                match (self.worked(name, *at), stored) {
                    (Val::N(a), Val::N(b)) => assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{name} {at:?} {f}: {a} is not {b}"),
                    (a, b) => assert_eq!(&a, b, "{name} {at:?} {f}"),
                }
            }
        }
        n
    }
}

/// Reads what formulas the workbook has, and nothing else: a function it doesn't know fails the test.
struct Reader<'a> {
    book: &'a Book,
    sheet: &'a str,
    f: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.f[self.at..]
    }

    fn take(&mut self, s: &str) -> bool {
        let is = self.rest().starts_with(s);
        self.at += if is { s.len() } else { 0 };
        is
    }

    fn compare(&mut self) -> Val {
        let a = self.add();
        if self.take("<=") {
            let b = self.add();
            each(a, b, &|a, b| Val::B(a.n() <= b.n()))
        } else if self.take("=") {
            let b = self.add();
            each(a, b, &|a, b| Val::B(match (a, b) {
                (Val::S(a), Val::S(b)) => a.eq_ignore_ascii_case(b),
                (Val::S(_), _) | (_, Val::S(_)) => false,
                _ => a.n() == b.n(),
            }))
        } else {
            a
        }
    }

    fn add(&mut self) -> Val {
        let mut a = self.times();
        loop {
            let sign = if self.take("+") { 1.0 } else if self.take("-") { -1.0 } else { return a };
            let b = self.times();
            a = Val::N(a.n() + sign * b.n());
        }
    }

    fn times(&mut self) -> Val {
        let mut a = self.one();
        loop {
            if self.take("*") {
                a = Val::N(a.n() * self.one().n());
            } else if self.take("/") {
                a = Val::N(a.n() / self.one().n());
            } else {
                return a;
            }
        }
    }

    fn one(&mut self) -> Val {
        if self.take("-") {
            let v = self.one();
            return each(v, Val::Empty, &|a, _| Val::N(-a.n()));
        }
        if self.take("(") {
            let v = self.compare();
            assert!(self.take(")"), "{}", self.f);
            return v;
        }
        if self.take("\"") {
            let mut s = String::new();
            loop {
                let end = self.rest().find('"').unwrap();
                s.push_str(&self.rest()[..end]);
                self.at += end + 1;
                if !self.take("\"") {
                    return Val::S(s);
                }
                s.push('"');
            }
        }
        let mut sheet = self.sheet.to_string();
        if self.take("'") {
            let end = self.rest().find("'!").unwrap();
            sheet = self.rest()[..end].to_string();
            self.at += end + 2;
        }
        let end = self.rest().find(|c: char| !(c.is_ascii_alphanumeric() || c == '$' || c == '.')).unwrap_or(self.rest().len());
        let word = self.rest()[..end].to_string();
        self.at += end;
        if self.take("(") {
            return self.call(&word);
        }
        if word.starts_with(|c: char| c.is_ascii_digit()) {
            return Val::N(word.parse().unwrap());
        }
        let from = place(&word);
        if !self.take(":") {
            return self.book.worked(&sheet, from);
        }
        let end = self.rest().find(|c: char| !(c.is_ascii_alphanumeric() || c == '$')).unwrap_or(self.rest().len());
        let to = place(&self.rest()[..end]);
        self.at += end;
        Val::Many((from.0..=to.0).flat_map(|r| (from.1..=to.1).map(move |c| (r, c))).map(|at| self.book.worked(&sheet, at)).collect())
    }

    fn call(&mut self, name: &str) -> Val {
        let mut args = Vec::new();
        loop {
            args.push(self.compare());
            if self.take(")") {
                break;
            }
            assert!(self.take(","), "{}", self.f);
        }
        let mut a = args.into_iter();
        let mut next = || a.next().unwrap();
        match name {
            "SUM" => Val::N(a.map(Val::sum).sum()),
            "MIN" => Val::N(a.map(|v| v.n()).fold(f64::INFINITY, f64::min)),
            "MAX" => Val::N(a.map(|v| v.n()).fold(f64::NEG_INFINITY, f64::max)),
            "ABS" => Val::N(next().n().abs()),
            "IF" => {
                let (test, yes, no) = (next(), next(), next());
                if test.n() != 0.0 { yes } else { no }
            }
            "SUMPRODUCT" => {
                let number = |v: &Val| if let Val::N(n) = v { *n } else { 0.0 };
                Val::N(next().all().iter().zip(&next().all()).map(|(a, b)| number(a) * number(b)).sum())
            }
            "SUMIFS" => {
                let (sum, over, want) = (next().all(), next().all(), next());
                Val::N(sum.iter().zip(&over).filter(|(_, o)| **o == want).map(|(s, _)| if let Val::N(n) = s { *n } else { 0.0 }).sum())
            }
            "COUNTIF" => {
                let (over, want) = (next().all(), next());
                Val::N(over.iter().filter(|o| **o == want).count() as f64)
            }
            other => panic!("{other} isn't one the workbook should have"),
        }
    }
}

/// A sheet of the report is on its own sheet, every row under its group in order, the first figure in C8, and every figure the
/// report's own to the last digit. Returns how many were read.
pub fn sheet_is(book: &Book, name: &str, sheet: &ReportSheet) -> usize {
    let (mut row, mut group, mut read) = (7, None, 0);
    let words = |at: At| if let Val::S(s) = book.stored(name, at) { s } else { String::new() };
    let columns = sheet.labels.len() as u32;
    for (k, label) in sheet.labels.iter().enumerate() {
        assert_eq!((words((3, 3 + k as u32)), words((6, 3 + k as u32))), (label.clone(), sheet.years[k].clone().unwrap_or_default()), "{name}");
    }
    assert_eq!(words((3, 3 + columns)), "Total", "{name}");
    for r in &sheet.rows {
        if group != Some(&r.group) {
            row += u32::from(group.is_some());
            assert_eq!(words((row, 1)), r.group, "{name}");
            group = Some(&r.group);
        }
        row += 1;
        assert_eq!(words((row, 1)), r.name, "{name}");
        for (k, want) in r.values.iter().chain([&r.total]).enumerate() {
            match (book.stored(name, (row, 3 + k as u32)), want) {
                (Val::N(got), Some(want)) => assert_eq!(got, *want, "{name} {}", r.name),
                (Val::Empty, None) => {}
                (Val::S(s), None) if s.is_empty() => {}
                (got, want) => panic!("{name} {} {k}: {got:?} is not {want:?}", r.name),
            }
            read += 1;
        }
    }
    read
}
