//! Formulas that read each other (the Build Plan's "Table calculations plan", TC1,
//! `docs/decisions/0150-formulas-read-anything.md`): which of a table's calculated columns each one reads, read off its
//! source, and the order they're worked out in, every one after those it reads. Formulas that read each other in a ring
//! have no order, and each is refused naming all of them.

use zd_core::{CalculatedColumn, FieldRule, RowsRead, Table, formula_reads, rows_in};

use crate::row_units;
use crate::table_calc::ParameterLookup;

/// The other calculated columns one reads, by their places in `calculated`: those its formula names on its row, by dot or
/// in quotes, and what its rule weights it by. A formula that names columns as it runs reads those it has the names of
/// anywhere, in the scripts it loads too. A column of values is read before a calculated one of its name.
pub(crate) fn worked_read(table: &Table, calculated: &[CalculatedColumn], at: usize, lookup: ParameterLookup<'_>) -> Vec<usize> {
    let c = &calculated[at];
    if calculated.len() < 2 {
        return Vec::new();
    }
    let dotted = zd_script::names_read(&c.script);
    let anywhere = row_units::reads_names_worked_out(&c.script).then(|| with_loaded(c, lookup));
    let weights = weights_of(&c.rule);
    let reads = |name: &str| {
        dotted.iter().any(|d| d == name)
            || row_units::read_in_quotes(&c.script, name)
            || anywhere.as_ref().is_some_and(|text| formula_reads(text, name))
            || weights.iter().any(|w| Table::named_beside(&c.name, w) == name)
    };
    (0..calculated.len()).filter(|&d| d != at && calculated[d].name != c.name && table.column(&calculated[d].name).is_none() && reads(&calculated[d].name)).collect()
}

/// A formula's source and that of the scripts it loads, which may read what it names.
pub(crate) fn with_loaded(c: &CalculatedColumn, lookup: ParameterLookup<'_>) -> String {
    let loaded = crate::builtin::libraries_of(&|id| lookup.held(id), &c.scripts).unwrap_or_default();
    loaded.iter().fold(c.script.clone(), |all, (_, source)| all + "\n" + source)
}

/// What a formula, and the scripts it loads, reads of its own table with each `rows(…)` (TC2, decision 0151): of another
/// table's rows, only what they share with this one's, its `within`.
pub(crate) fn own_rows_read(c: &CalculatedColumn, lookup: ParameterLookup<'_>) -> Vec<RowsRead> {
    let of_its_own = |r: RowsRead| if r.own() { r } else { RowsRead { line: r.line, built: r.built && r.within.is_empty(), within: r.within, ..Default::default() } };
    rows_in(&with_loaded(c, lookup)).into_iter().map(of_its_own).collect()
}

/// The calculated columns one reads of other rows, itself among them where it does: those a `rows(…)` names, and where it
/// names one as it runs, those it has the names of anywhere.
fn worked_through_rows(table: &Table, calculated: &[CalculatedColumn], at: usize, lookup: ParameterLookup<'_>) -> Vec<usize> {
    let c = &calculated[at];
    let read = own_rows_read(c, lookup);
    if read.is_empty() {
        return Vec::new();
    }
    let anywhere = read.iter().any(|r| r.built).then(|| with_loaded(c, lookup));
    let reads = |d: usize| {
        let name = &calculated[d].name;
        // On rows that may be another table's, a name of its own is that table's.
        read.iter().any(|r| r.names(name) && !(r.either && d == at)) || (d != at && anywhere.as_ref().is_some_and(|text| formula_reads(text, name)))
    };
    (0..calculated.len()).filter(|&d| (d == at || calculated[d].name != c.name) && table.column(&calculated[d].name).is_none() && reads(d)).collect()
}

/// The columns a rule totals by.
pub(crate) fn weights_of(rule: &FieldRule) -> Vec<&str> {
    match rule {
        FieldRule::WeightedBy(w) | FieldRule::Approximate(w) => std::iter::once(w.field.as_str()).chain(w.times.as_deref()).collect(),
        FieldRule::Ratio { of, per } => vec![of.as_str(), per.as_str()],
        _ => Vec::new(),
    }
}

/// The columns to work out for those `wanted`, each after what it reads, and why where one can't be: it's in a ring, or
/// reads one that is.
pub(crate) struct Order {
    pub at: Vec<usize>,
    pub refused: Vec<Option<String>>,
    /// What each reads on its own row, for those in `at`.
    pub reads: Vec<Vec<usize>>,
    /// What each reads of other rows.
    pub through: Vec<Vec<usize>>,
}

impl Order {
    /// Those worked out on every row of the table, whatever rows are asked for: what's read of other rows, and what that
    /// reads in turn. A filter on the screen never changes a number.
    pub fn on_every_row(&self) -> Vec<bool> {
        let mut every = vec![false; self.reads.len()];
        for &i in self.at.iter().rev() {
            self.through[i].iter().for_each(|&d| every[d] = true);
            if every[i] {
                self.reads[i].iter().for_each(|&d| every[d] = true);
            }
        }
        every
    }
}

pub(crate) fn in_order(table: &Table, calculated: &[CalculatedColumn], wanted: &dyn Fn(&str) -> bool, lookup: ParameterLookup<'_>) -> Order {
    let mut walk = Walk {
        calculated,
        read: &|at| (worked_read(table, calculated, at, lookup), worked_through_rows(table, calculated, at, lookup)),
        done: vec![false; calculated.len()],
        path: Vec::new(),
        out: Order { at: Vec::new(), refused: vec![None; calculated.len()], reads: vec![Vec::new(); calculated.len()], through: vec![Vec::new(); calculated.len()] },
    };
    for (i, c) in calculated.iter().enumerate() {
        if wanted(&c.name) && table.column(&c.name).is_none() {
            walk.visit(i);
        }
    }
    walk.out
}

struct Walk<'a> {
    calculated: &'a [CalculatedColumn],
    read: &'a dyn Fn(usize) -> (Vec<usize>, Vec<usize>),
    done: Vec<bool>,
    path: Vec<usize>,
    out: Order,
}

impl Walk<'_> {
    fn visit(&mut self, i: usize) {
        if self.done[i] {
            return;
        }
        if let Some(from) = self.path.iter().position(|&p| p == i) {
            let ring: Vec<&str> = self.path[from..].iter().map(|&p| self.calculated[p].name.as_str()).collect();
            let why = ring_words(&ring);
            for &p in &self.path[from..] {
                self.out.refused[p].get_or_insert_with(|| why.clone());
            }
            return;
        }
        self.path.push(i);
        let (reads, through) = (self.read)(i);
        let both: Vec<usize> = reads.iter().chain(&through).copied().collect();
        for &d in &both {
            self.visit(d);
        }
        self.path.pop();
        if self.out.refused[i].is_none()
            && let Some((d, why)) = both.iter().find_map(|&d| self.out.refused[d].as_ref().map(|w| (d, w)))
        {
            self.out.refused[i] = Some(format!("it reads {}, which can't be worked out: {why}", self.calculated[d].name));
        }
        self.done[i] = true;
        (self.out.reads[i], self.out.through[i]) = (reads, through);
        self.out.at.push(i);
    }
}

/// A ring of formulas in words: `revenue and margin read each other`, or `a reads b, b reads c and c reads a`.
pub(crate) fn ring_words(ring: &[&str]) -> String {
    match ring {
        [] => String::new(),
        [one] => format!("{one} reads itself, so it can't be worked out"),
        [a, b] => format!("{a} and {b} read each other, so neither can be worked out"),
        many => {
            let each: Vec<String> = many.iter().zip(many.iter().cycle().skip(1)).map(|(a, b)| format!("{a} reads {b}")).collect();
            let (last, rest) = each.split_last().expect("more than two");
            format!("{} and {last}, so none of them can be worked out", rest.join(", "))
        }
    }
}
