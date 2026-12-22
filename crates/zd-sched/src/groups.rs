//! Groups (decision 0122, D2a): groupings the schedule makes over the table's leaves without touching the table. The
//! Groups table, a row a way to make groups, read top down: within a grouping the first row that fits a leaf wins, and a
//! leaf no row fits keeps its block as its group (counted, so the check can say so).
//!
//! Columns: `grouping` (its name: Area, Mining group, Blast group), `group` (the group's name, for the ways that name
//! one), `how` (below), `value`, `where` (filter words keeping the row to some leaves, `seam: U`, a grouping made by rows
//! above included) and `order` (a number setting the groups' order, or a parameter's column read once the grouping is
//! made, so a table filtered on the grouping itself gives each group its own; none is block order).
//!
//! The ways (`how`):
//! - **range**: the leaves the value's filter words keep (`strip: 1-12`, `range: North`).
//! - **inside**: the leaves of blocks whose centre in plan is inside the closed string the value names.
//! - **every**: every n blocks along each strip in block order, starting again on each strip, at a block outside the
//!   row's `where`, at a block already in a group of the grouping, and where n changes. n may be a parameter's column,
//!   `Area settings › n`, read for each block's first leaf as the walk reaches it (D2b).
//! - **length**: blocks along the strip until their length reaches the value, `Length: 250` (a field and the length, the
//!   length a number or a parameter's column).
//! - **split lines**: blocks along the strip, a group ending where a string the value names (or a layer's strings)
//!   passes between two blocks' centres.
//! - **field**: the leaf's word in the field the value names.
//! - **parameter**: the word a parameter's column gives the leaf, `Area settings › group`: its first row that fits, a table
//!   filtered on any level, field or grouping made above. A leaf no row of it fits goes on to the grouping's next row.
//!
//! Every, length and split lines make their groups, named by their first and last block (`B01-B05`). A grouping is then
//! a column of words on the table the rules read, so `group`, `within`, `where`, `from` and `to` take it as a level.

use std::collections::{BTreeMap, HashMap};

use zd_core::leaves::rows_fitting;
use zd_core::{ColumnValues, Table, TableColumn, table_model::is_seam_level};

use crate::inputs::{optional, words};
use crate::params::{Num, ParamRead, ParamRef, Params};
use crate::tasks::strip_and_block;

/// The columns a new Groups table is made with.
pub const COLUMNS: [&str; 6] = ["grouping", "group", "how", "value", "where", "order"];

/// How a Groups row makes its groups.
#[derive(Debug, Clone, PartialEq)]
pub enum How {
    Range(BTreeMap<String, String>),
    Inside(String),
    /// A whole number of blocks, or a parameter's column read for each block as the walk reaches it.
    Every(Num),
    /// A field of lengths and the length a group reaches, or a parameter's column read for each block.
    Length { field: String, length: Num },
    Split(Vec<String>),
    Field(String),
    /// A parameter's column whose words name the groups.
    Parameter(ParamRef),
}

impl How {
    pub const WORDS: [&'static str; 7] = ["range", "inside", "every", "length", "split lines", "field", "parameter"];

    /// Whether the row makes its groups (named by their blocks) rather than naming one.
    pub fn makes(&self) -> bool {
        matches!(self, How::Every(_) | How::Length { .. } | How::Split(_))
    }
}

/// A row of the Groups table.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupRow {
    /// Its row in the table, from 1.
    pub row: usize,
    pub grouping: String,
    pub group: String,
    pub how: How,
    pub when: BTreeMap<String, String>,
    /// The groups' order, a number or a parameter's column read for each group's first leaf; none is block order.
    pub order: Option<Num>,
}

fn filter(word: &str, what: &str) -> Result<BTreeMap<String, String>, String> {
    zd_core::filter_from_words(word).map_err(|e| format!("{what}: {e}"))
}

/// The Groups table read: a row a way, every row refused naming it. Empty rows are passed over.
pub fn group_rows_from_table(table: &Table) -> Result<Vec<GroupRow>, String> {
    let col = |name: &str| optional(table, name).map(words).unwrap_or_else(|| vec![String::new(); table.rows()]);
    let [grouping, group, how, value, wh, order] = COLUMNS.map(col);
    let mut rows = Vec::new();
    for r in 0..table.rows() {
        let row = r + 1;
        let say = |e: String| format!("groups row {row}: {e}");
        if [&grouping, &group, &how, &value].iter().all(|c| c[r].is_empty()) {
            continue;
        }
        if grouping[r].is_empty() {
            return Err(say("name its grouping, like Area or Mining group".into()));
        }
        let v = value[r].trim();
        let how = match how[r].trim().to_ascii_lowercase().as_str() {
            "range" => How::Range(filter(v, "value").map_err(say)?),
            "inside" if v.is_empty() => return Err(say("inside needs a closed string's name in value".into())),
            "inside" => How::Inside(v.to_string()),
            "every" => match Num::read(v, "every") {
                Ok(Num::Given(n)) if n >= 1.0 && n.fract() == 0.0 => How::Every(Num::Given(n)),
                Ok(Num::Param(p)) => How::Every(Num::Param(p)),
                _ => return Err(say(format!("every needs a whole number of blocks of 1 or more in value, or a parameter's column like Area settings › n, not {v:?}"))),
            },
            "length" => {
                let bad = || say(format!("length needs a field and a length in value, like Length: 250 or Length: Area settings › length, not {v:?}"));
                let (field, length) = v.split_once(':').ok_or_else(bad)?;
                let field = field.trim().to_string();
                match Num::read(length, "length") {
                    _ if field.is_empty() => return Err(bad()),
                    Ok(Num::Given(l)) if l > 0.0 => How::Length { field, length: Num::Given(l) },
                    Ok(Num::Param(p)) => How::Length { field, length: Num::Param(p) },
                    _ => return Err(bad()),
                }
            }
            "split lines" | "split" => {
                let names: Vec<String> = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                if names.is_empty() {
                    return Err(say("split lines needs the strings' names (or a layer's) in value".into()));
                }
                How::Split(names)
            }
            "field" if v.is_empty() => return Err(say("field needs the field's name in value".into())),
            "field" => How::Field(v.to_string()),
            "parameter" => How::Parameter(ParamRef::read(v).ok_or_else(|| say(format!("parameter needs a parameter's column in value, like Area settings › group, not {v:?}")))?),
            other => return Err(say(format!("how is {other:?}: {}", How::WORDS.join(", ")))),
        };
        if !how.makes() && !matches!(how, How::Field(_) | How::Parameter(_)) && group[r].is_empty() {
            return Err(say(format!("name the group its {} makes", how_word(&how))));
        }
        let order = match order[r].trim() {
            "" => None,
            w => Some(Num::read(w, "order").map_err(say)?),
        };
        rows.push(GroupRow { row, grouping: grouping[r].trim().to_string(), group: group[r].trim().to_string(), how, when: filter(&wh[r], "where").map_err(say)?, order });
    }
    Ok(rows)
}

fn how_word(how: &How) -> &'static str {
    match how {
        How::Range(_) => "range",
        How::Inside(_) => "inside",
        How::Every(_) => "every",
        How::Length { .. } => "length",
        How::Split(_) => "split lines",
        How::Field(_) => "field",
        How::Parameter(_) => "parameter",
    }
}

/// A string in plan: a polygon for inside, a line for split lines.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanString {
    pub name: String,
    pub layer: String,
    pub closed: bool,
    pub points: Vec<[f64; 2]>,
}

/// Where the leaves are in plan and the project's strings, for inside and split lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Places {
    /// Each leaf's extent in plan, `[x min, y min, x max, y max]`, its solids'; none where it has none.
    pub extents: Vec<Option<[f64; 4]>>,
    pub strings: Vec<PlanString>,
}

impl Places {
    /// The strings a name gives: the string of that name, else every string on the layer of that name.
    fn named(&self, name: &str) -> Vec<&PlanString> {
        let own: Vec<&PlanString> = self.strings.iter().filter(|s| s.name.eq_ignore_ascii_case(name)).collect();
        if !own.is_empty() {
            return own;
        }
        self.strings.iter().filter(|s| s.layer.eq_ignore_ascii_case(name)).collect()
    }
}

/// A grouping worked out: a word a leaf, and where each came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Grouping {
    pub name: String,
    /// Each leaf's group; a leaf no row fits has its block's word.
    pub words: Vec<String>,
    /// The Groups row (from 1) that set each leaf's group; none for a leaf left to its block.
    pub from: Vec<Option<usize>>,
    /// Each leaf's group's order, where its row gives one; none is block order.
    pub order: Vec<Option<f64>>,
    /// Whether each leaf's group was made (every, length, split lines): matched across strips by its place.
    pub made: Vec<bool>,
}

impl Grouping {
    /// How many groups (a word a strip for made ones), leaves and leaves left to their block.
    pub fn counts(&self, strip_of: &[String]) -> (usize, usize, usize) {
        let mut groups = std::collections::HashSet::new();
        for (r, w) in self.words.iter().enumerate() {
            if self.from[r].is_some() {
                groups.insert(if self.made[r] { (strip_of[r].as_str(), w.as_str()) } else { ("", w.as_str()) });
            }
        }
        let left = self.from.iter().filter(|f| f.is_none()).count();
        (groups.len(), self.words.len() - left, left)
    }
}

/// A schedule's groupings, in the order the Groups table first names them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Groups {
    pub list: Vec<Grouping>,
}

impl Groups {
    pub fn named(&self, name: &str) -> Option<&Grouping> {
        self.list.iter().find(|g| g.name.eq_ignore_ascii_case(name.trim()))
    }

    /// The table with each grouping as a column of words, so filters and the rules read them as fields.
    pub fn on(&self, table: &Table) -> Table {
        let mut t = table.clone();
        for g in &self.list {
            t.columns.push(TableColumn::text(&g.name, g.words.iter().map(|w| Some(w.clone())).collect()));
        }
        t
    }

    /// For the check: each grouping's groups and leaves, `Area: 2 groups on 1,200 leaves`, with the leaves left to their
    /// block after.
    pub fn said(&self, table: &Table) -> String {
        let strip_of = strip_words(table);
        self.list
            .iter()
            .map(|g| {
                let (groups, leaves, left) = g.counts(&strip_of);
                let mut s = format!("{}: {} group{} on {} lea{}", g.name, crate::setup::amount(groups as f64), if groups == 1 { "" } else { "s" }, crate::setup::amount(leaves as f64), if leaves == 1 { "f" } else { "ves" });
                if left > 0 {
                    s.push_str(&format!(", {} left to their block", crate::setup::amount(left as f64)));
                }
                s
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Each leaf's strip, its words down to the strip level joined, for counting made groups a strip.
fn strip_words(table: &Table) -> Vec<String> {
    let levels = table.level_names();
    let by_level = table.level_words();
    let Ok((strip, _)) = strip_and_block(&levels) else { return vec![String::new(); table.rows()] };
    (0..table.rows()).map(|r| (0..=strip).map(|k| by_level[k][r].as_str()).collect::<Vec<_>>().join(" › ")).collect()
}

/// The table's strips and blocks: each strip's blocks in block order, each block's leaves.
struct Shape {
    strips: Vec<Vec<Vec<usize>>>,
    block_word: Vec<String>,
    levels_below: Vec<String>,
    /// Each level's words, a row a leaf, to name a leaf.
    by_level: Vec<Vec<String>>,
}

impl Shape {
    /// A leaf in words: `1 › B4 › U`.
    fn leaf_said(&self, leaf: usize) -> String {
        self.by_level.iter().map(|w| w[leaf].as_str()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" › ")
    }
}

fn shape(table: &Table) -> Result<Shape, String> {
    let levels = table.level_names();
    let (strip, block) = strip_and_block(&levels)?;
    let by_level = table.level_words();
    // Each level's words once, in the level's order.
    let place = |k: usize| -> HashMap<&str, usize> {
        let mut w: Vec<&str> = by_level[k].iter().map(String::as_str).collect::<std::collections::HashSet<_>>().into_iter().collect();
        w.sort_by(|a, b| table.level_order(&levels[k], a, b));
        w.into_iter().enumerate().map(|(i, w)| (w, i)).collect()
    };
    let places: Vec<HashMap<&str, usize>> = (0..=block).map(place).collect();
    // Each leaf's place on each level down to the block, a word looked up only where it differs from the row before's.
    let at: Vec<Vec<usize>> = (0..=block)
        .map(|k| {
            let mut last: Option<(&str, usize)> = None;
            by_level[k]
                .iter()
                .map(|w| match last {
                    Some((x, p)) if x == w => p,
                    _ => {
                        let p = places[k][w.as_str()];
                        last = Some((w, p));
                        p
                    }
                })
                .collect()
        })
        .collect();
    // A leaf's strip as one number, its levels down to the strip counted in turn; then sorted by strip and block.
    let mut keyed: Vec<(u128, usize, usize)> = (0..table.rows())
        .map(|r| {
            let code = (0..=strip).fold(0u128, |code, k| code * (places[k].len() as u128 + 1) + at[k][r] as u128);
            (code, at[block][r], r)
        })
        .collect();
    keyed.sort_unstable();
    let mut strips: Vec<Vec<Vec<usize>>> = Vec::new();
    let mut last: Option<(u128, usize)> = None;
    for (code, b, r) in keyed {
        match last {
            Some((c, _)) if c != code => strips.push(vec![vec![r]]),
            None => strips.push(vec![vec![r]]),
            Some((_, x)) if x != b => strips.last_mut().expect("a strip").push(vec![r]),
            Some(_) => strips.last_mut().expect("a strip").last_mut().expect("a block").push(r),
        }
        last = Some((code, b));
    }
    Ok(Shape {
        strips,
        block_word: by_level[block].clone(),
        levels_below: levels[block + 1..].to_vec(),
        by_level,
    })
}

/// A block's centre in plan: the middle of its leaves' extents together.
fn centre(leaves: &[usize], places: &Places) -> Option<[f64; 2]> {
    let mut b: Option<[f64; 4]> = None;
    for e in leaves.iter().filter_map(|&r| places.extents.get(r).copied().flatten()) {
        b = Some(match b {
            None => e,
            Some(b) => [b[0].min(e[0]), b[1].min(e[1]), b[2].max(e[2]), b[3].max(e[3])],
        });
    }
    b.map(|b| [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0])
}

/// Whether a point is inside a closed string in plan (crossings counted along a line to the east).
pub fn inside(p: [f64; 2], polygon: &[[f64; 2]]) -> bool {
    let mut is_in = false;
    let n = polygon.len();
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                is_in = !is_in;
            }
        }
    }
    is_in
}

/// Whether two segments in plan cross (touching at an end counts).
pub fn crosses(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0) || d1 == 0.0 || d2 == 0.0) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0) || d3 == 0.0 || d4 == 0.0) && !(d1 == 0.0 && d2 == 0.0)
}

/// A line's segments, a closed string's closing one too.
fn segments(s: &PlanString) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    let n = s.points.len();
    let count = if s.closed && n > 2 { n } else { n.saturating_sub(1) };
    (0..count).map(move |i| (s.points[i], s.points[(i + 1) % n]))
}

/// A run of blocks along a strip being made into a group.
#[derive(Default)]
struct Run {
    blocks: Vec<usize>,
    leaves: Vec<usize>,
    /// The n or length the run's blocks read: a block reading another closes it.
    size: f64,
    length: f64,
    last_centre: Option<[f64; 2]>,
}

/// The groupings the rows make, in the order first named. A row may filter on a grouping made by rows above it, not on
/// one made below or on its own.
pub fn work_out(table: &Table, rows: &[GroupRow], places: &Places) -> Result<Groups, String> {
    work_out_with(table, rows, places, &Params::default())
}

/// The groupings as [`work_out`] makes them, an every count, a length or an order naming a parameter's column read for
/// each block or leaf (0122, D2b): its table may filter on any level, field or grouping made by rows above.
pub fn work_out_with(table: &Table, rows: &[GroupRow], places: &Places, params: &Params) -> Result<Groups, String> {
    let mut names: Vec<String> = Vec::new();
    for r in rows {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(&r.grouping)) {
            names.push(r.grouping.clone());
        }
    }
    let levels = table.level_names();
    for (name, row) in names.iter().map(|n| (n, rows.iter().find(|r| r.grouping.eq_ignore_ascii_case(n)).expect("named by a row"))) {
        if table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(name)) || levels.iter().any(|l| l.eq_ignore_ascii_case(name)) {
            return Err(format!("groups row {}: {name} is a field of the table already; name the grouping something else", row.row));
        }
    }
    let shape = shape(table)?;
    let n_rows = table.rows();
    let mut groups = Groups::default();
    // What the rows filter on and read, with the groupings as they're made: the whole table where a named range is used.
    let mut read: Vec<String> = Vec::new();
    for r in rows {
        read.extend(r.when.keys().cloned());
        match &r.how {
            How::Range(f) => read.extend(f.keys().cloned()),
            How::Field(f) | How::Length { field: f, .. } => read.push(f.clone()),
            _ => {}
        }
        for p in row_params(r) {
            if let Some((_, t)) = params.named(&p.table) {
                read.extend(t.filters.iter().cloned());
            }
        }
    }
    let mut with = if read.iter().any(|k| k.eq_ignore_ascii_case("range")) {
        table.clone()
    } else {
        Table { columns: table.columns.iter().filter(|c| read.iter().any(|k| k.eq_ignore_ascii_case(&c.name))).cloned().collect(), levels: table.levels.clone(), ..Table::default() }
    };
    for name in &names {
        let mine: Vec<&GroupRow> = rows.iter().filter(|r| r.grouping.eq_ignore_ascii_case(name)).collect();
        // A row may filter on groupings made already, not this one or one after.
        for r in &mine {
            let keys = r.when.keys().chain(match &r.how {
                How::Range(f) => Some(f.keys()),
                _ => None,
            }.into_iter().flatten());
            for k in keys {
                if let Some(later) = names.iter().skip_while(|n| !n.eq_ignore_ascii_case(name)).find(|n| n.eq_ignore_ascii_case(k)) {
                    return Err(format!("groups row {}: it filters on {later}, which is made by its own rows or rows below; move {later}'s rows above it", r.row));
                }
            }
        }
        let mut g = Grouping { name: name.clone(), words: vec![String::new(); n_rows], from: vec![None; n_rows], order: vec![None; n_rows], made: vec![false; n_rows] };
        for r in &mine {
            work_row(&with, r, &shape, places, params, &mut g)?;
        }
        for i in 0..n_rows {
            if g.from[i].is_none() {
                g.words[i] = shape.block_word[i].clone();
            }
        }
        with.columns.push(TableColumn::text(&g.name, g.words.iter().map(|w| Some(w.clone())).collect()));
        orders_read(&with, &mine, &shape, params, &mut g)?;
        groups.list.push(g);
    }
    Ok(groups)
}

/// The leaves a filter keeps, every name in it checked first.
fn keeps(table: &Table, rows: usize, when: &BTreeMap<String, String>, row: usize, what: &str) -> Result<Vec<bool>, String> {
    let has = |k: &str| table.columns.iter().any(|c| c.name.eq_ignore_ascii_case(k));
    if let Some(key) = when.keys().find(|k| !k.eq_ignore_ascii_case("range") && !has(k)) {
        return Err(format!("groups row {row}: {what} names {key}, which the table hasn't"));
    }
    let mut keep = vec![when.is_empty(); rows];
    if !when.is_empty() {
        for r in rows_fitting(table, when) {
            keep[r] = true;
        }
    }
    Ok(keep)
}

/// The parameters a row reads.
fn row_params(r: &GroupRow) -> Vec<&crate::params::ParamRef> {
    let mut out = Vec::new();
    if let How::Every(Num::Param(p)) | How::Length { length: Num::Param(p), .. } = &r.how {
        out.push(p);
    }
    if let How::Parameter(p) = &r.how {
        out.push(p);
    }
    if let Some(Num::Param(p)) = &r.order {
        out.push(p);
    }
    out
}

/// A parameter read for a Groups row, refused naming the row.
fn read_for(table: &Table, r: &GroupRow, num: Option<&Num>, params: &Params) -> Result<Option<ParamRead>, String> {
    match num {
        Some(Num::Param(p)) => params.read(table, p).map(Some).map_err(|e| format!("groups row {}: {e}", r.row)),
        _ => Ok(None),
    }
}

/// One Groups row's leaves put in their groups, those in a group of the grouping already passed over.
fn work_row(table: &Table, r: &GroupRow, shape: &Shape, places: &Places, params: &Params, g: &mut Grouping) -> Result<(), String> {
    let n = g.words.len();
    let fits = keeps(table, n, &r.when, r.row, "where")?;
    // Each leaf's order: the row's number; a parameter's is read once the grouping is made.
    let mut set = |g: &mut Grouping, leaf: usize, word: String| {
        g.words[leaf] = word;
        g.from[leaf] = Some(r.row);
        g.order[leaf] = match r.order {
            Some(Num::Given(x)) => Some(x),
            _ => None,
        };
        g.made[leaf] = r.how.makes();
    };
    let open = |g: &Grouping, leaf: usize| fits[leaf] && g.from[leaf].is_none();
    match &r.how {
        How::Range(f) => {
            let inside = keeps(table, n, f, r.row, "value")?;
            let took: Vec<usize> = (0..n).filter(|&l| inside[l] && open(g, l)).collect();
            for leaf in took {
                set(g, leaf, r.group.clone());
            }
        }
        How::Field(name) => {
            let c = optional(table, name).ok_or_else(|| format!("groups row {}: the field {name} isn't in the table", r.row))?;
            let w = words(c);
            let took: Vec<usize> = (0..n).filter(|&l| open(g, l) && !w[l].is_empty()).collect();
            for leaf in took {
                set(g, leaf, w[leaf].clone());
            }
        }
        How::Parameter(p) => {
            let read = params.read(table, p).map_err(|e| format!("groups row {}: {e}", r.row))?;
            let took: Vec<usize> = (0..n).filter(|&l| open(g, l) && read.at(l).is_some()).collect();
            for leaf in took {
                let (word, _) = read.word(leaf, || shape.leaf_said(leaf)).map_err(|e| format!("groups row {}: {e}", r.row))?;
                if !word.trim().is_empty() {
                    set(g, leaf, word.trim().to_string());
                }
            }
        }
        How::Inside(name) => {
            let polygon = places.named(name);
            let polygon = match polygon.as_slice() {
                [] => return Err(format!("groups row {}: no string or layer named {name:?} to be inside", r.row)),
                [one] if one.closed && one.points.len() >= 3 => &one.points,
                [one] => return Err(format!("groups row {}: {} isn't a closed string", r.row, one.name)),
                _ => return Err(format!("groups row {}: {} strings are named {name:?}; name one closed string", r.row, polygon.len())),
            };
            let mut unplaced = Vec::new();
            for blocks in &shape.strips {
                for leaves in blocks {
                    if !leaves.iter().any(|&l| open(g, l)) {
                        continue;
                    }
                    match centre(leaves, places) {
                        None => unplaced.push(leaves[0]),
                        Some(c) if inside(c, polygon) => {
                            let took: Vec<usize> = leaves.iter().copied().filter(|&l| open(g, l)).collect();
                            for l in took {
                                set(g, l, r.group.clone());
                            }
                        }
                        Some(_) => {}
                    }
                }
            }
            if !unplaced.is_empty() {
                let first = &shape.block_word[unplaced[0]];
                return Err(format!("groups row {}: {} block{} have no solid to place {} by in plan, {first} the first", r.row, unplaced.len(), if unplaced.len() == 1 { "" } else { "s" }, if unplaced.len() == 1 { "it" } else { "them" }));
            }
        }
        How::Every(_) | How::Length { .. } | How::Split(_) => walk(table, r, shape, places, params, &fits, g, &mut set)?,
    }
    Ok(())
}

/// The order of the groups each row made, where it names a parameter's column: read for each leaf once the grouping is
/// on the table, so a row of `Area settings` filtered on Area gives South's groups their order.
fn orders_read(table: &Table, rows: &[&GroupRow], shape: &Shape, params: &Params, g: &mut Grouping) -> Result<(), String> {
    for r in rows {
        let Some(read) = read_for(table, r, r.order.as_ref(), params)? else { continue };
        for leaf in 0..g.words.len() {
            if g.from[leaf] == Some(r.row) {
                let (x, _) = read.number(leaf, || shape.leaf_said(leaf)).map_err(|e| format!("groups row {}: order: {e}", r.row))?;
                g.order[leaf] = Some(x);
            }
        }
    }
    Ok(())
}

/// Every, length and split lines: each strip's blocks in order, runs closed as the row says, each run a group named by
/// its first and last block.
#[allow(clippy::too_many_arguments)]
fn walk(table: &Table, r: &GroupRow, shape: &Shape, places: &Places, params: &Params, fits: &[bool], g: &mut Grouping, set: &mut dyn FnMut(&mut Grouping, usize, String)) -> Result<(), String> {
    let size_of = match &r.how {
        How::Every(n) => Some(n),
        How::Length { length, .. } => Some(length),
        _ => None,
    };
    let size_read = read_for(table, r, size_of, params)?;
    // The row's where above the stack: a block it leaves out breaks a run; one it keeps whose own leaves it leaves out
    // (a block with no U, for seam: U) is passed over.
    let above: BTreeMap<String, String> = r.when.iter().filter(|(k, _)| !shape.levels_below.iter().any(|l| l.eq_ignore_ascii_case(k)) && !is_seam_level(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    let fits_above = if above.len() == r.when.len() { fits.to_vec() } else { keeps(table, fits.len(), &above, r.row, "where")? };
    let length_of = match &r.how {
        How::Length { field, .. } => {
            let c = optional(table, field).ok_or_else(|| format!("groups row {}: the length field {field} isn't in the table", r.row))?;
            let ColumnValues::Number(v) = &c.values else { return Err(format!("groups row {}: {field} holds words, not lengths", r.row)) };
            Some(v.clone())
        }
        _ => None,
    };
    let lines: Vec<&PlanString> = match &r.how {
        How::Split(names) => {
            let mut all = Vec::new();
            for n in names {
                let found = places.named(n);
                if found.is_empty() {
                    return Err(format!("groups row {}: no string or layer named {n:?} to split by", r.row));
                }
                all.extend(found);
            }
            all
        }
        _ => Vec::new(),
    };
    let close = |run: &mut Run, g: &mut Grouping, set: &mut dyn FnMut(&mut Grouping, usize, String)| {
        if let (Some(&first), Some(&last)) = (run.blocks.first(), run.blocks.last()) {
            let (a, b) = (&shape.block_word[first], &shape.block_word[last]);
            let name = if a == b { a.clone() } else { format!("{a}-{b}") };
            for &l in &run.leaves {
                set(g, l, name.clone());
            }
        }
        *run = Run::default();
    };
    for blocks in &shape.strips {
        let mut run = Run::default();
        for leaves in blocks {
            if !leaves.iter().any(|&l| fits_above[l]) {
                close(&mut run, g, set);
                continue;
            }
            if leaves.iter().any(|&l| fits[l] && g.from[l].is_some()) {
                close(&mut run, g, set);
            }
            let open: Vec<usize> = leaves.iter().copied().filter(|&l| fits[l] && g.from[l].is_none()).collect();
            let Some(&first) = open.first() else { continue };
            let here = match &r.how {
                How::Split(_) => {
                    let c = centre(leaves, places).ok_or_else(|| format!("groups row {}: block {} has no solid to place it by in plan", r.row, shape.block_word[first]))?;
                    if let Some(p) = run.last_centre
                        && lines.iter().any(|s| segments(s).any(|(a, b)| crosses(p, c, a, b)))
                    {
                        close(&mut run, g, set);
                    }
                    Some(c)
                }
                _ => None,
            };
            // The block's n or length: the row's, or its parameter read for the block's first leaf.
            let size = match (size_of, &size_read) {
                (Some(Num::Given(x)), _) => *x,
                (_, Some(read)) => {
                    let (x, row) = read.number(first, || shape.leaf_said(first)).map_err(|e| format!("groups row {}: {e}", r.row))?;
                    let fine = match r.how {
                        How::Every(_) => x >= 1.0 && x.fract() == 0.0,
                        _ => x > 0.0 && x.is_finite(),
                    };
                    if !fine {
                        let (what, need) = if matches!(r.how, How::Every(_)) { ("every", "a whole number of blocks of 1 or more") } else { ("length", "a length above 0") };
                        return Err(format!("groups row {}: {} gives {} {x} for {}: {what} needs {need}", r.row, params.row_said(&read.param.table, row), read.param.column, shape.leaf_said(first)));
                    }
                    x
                }
                _ => 0.0,
            };
            if !run.blocks.is_empty() && run.size != size {
                close(&mut run, g, set);
            }
            run.size = size;
            run.blocks.push(first);
            run.leaves.extend(&open);
            run.last_centre = here;
            match (&r.how, &length_of) {
                (How::Every(_), _) if run.blocks.len() as f64 >= size => close(&mut run, g, set),
                (How::Length { .. }, Some(v)) => {
                    run.length += open.iter().filter_map(|&l| v[l]).fold(0.0, f64::max);
                    if run.length >= size {
                        close(&mut run, g, set);
                    }
                }
                _ => {}
            }
        }
        close(&mut run, g, set);
    }
    Ok(())
}
