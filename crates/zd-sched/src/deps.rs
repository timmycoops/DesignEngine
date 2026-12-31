//! The dependencies table (decision 0100, dependencies decisions 2, 3, 5 and 8; D1): a row a rule, each switched on or
//! off, read by column name, case ignored. Every link a rule makes carries its name, so a task's why says which rule
//! held it back.
//!
//! Columns: `rule` (one of the words below), `on` (yes or no; empty is yes), `processes` (the processes it links, by
//! name, comma separated; empty is the rule's own default), `where` (a filter on the leaves, `strip: 1-5; seam: U`;
//! empty is every leaf), `group` (a field of the table or a grouping (0122): the mining group, or the blast group),
//! `horizon` (a field: the blast horizon), `order` (`1 to n`, `n to 1`, or a list of block or strip words), `within`
//! (`order` or `any`, and any levels or groupings the rule keeps inside, `Area` or `Area, any`), `at` (a
//! word of a level below the block: the horizon across strips waits for), `lag` (`2 days`, `12 h` or `50 %`), `until`
//! (a date) and `from` and `to` (filters, for a link by hand). A lag or a date may be a parameter's column instead
//! (`Area settings › lag_days`, 0122): read for each waiting task's leaf, or each held task's.
//!
//! The rules:
//! - **process order**: a leaf's task waits for its tasks of the next lower order (drill, charge, blast, dig); a blast
//!   unit's tasks count as each of its leaves'.
//! - **down the stack**: a leaf's first tasks wait for the last of the leaf above it in its block, tasks the two share
//!   (a blast unit holding both) left out.
//! - **along the strip**: digging processes go along each strip a place in the stack at a time, groups (the `group`
//!   field; each block its own with none) in the strip's block order, blocks in a group in that order too, or any order.
//! - **blocks level**: a bench of a block waits until the blocks beside it along the strip are dug to within so many benches
//!   of it (`within`: `1 bench`), by the table's own benches ([`crate::level`]). Ramp ground is kept level with ramp ground.
//! - **across strips**: a group's tasks wait for the matching group (same group word, or block with no group field) on
//!   the strip before, at the horizon `at` (every place in the stack with none).
//! - **blast unit**: the blocks blasted at one time (`group`) by the horizons blasted together (`horizon`); processes
//!   marked `by blast unit` make one task a blast unit, their quantities summed. It makes no links of its own.
//! - **hold**: tasks on the leaves `where` keeps start no sooner than `until`.
//! - **link**: tasks on the leaves `to` keeps wait for the tasks on the leaves `from` keeps.
//! - **before**: everything in the place `from` names is finished before anything in the place `to` names starts (0134):
//!   strips counted on from the first place's (`strip: +1`), down to a seam (`seam: to Upper`), the gaps filled
//!   ([`crate::before`]). Finished is waste dug and coal mined, unless `processes` (or `process:` in a place) names others.
//!
//! - **rolling ramp**: a ramp named `ramp` that goes down as `down` says, kept in the pit and moved on strip by strip
//!   (0142): what it leaves standing waits for the next strip's own digging ([`crate::ramps`]).
//!
//! More columns, there only once a row uses them ([`LINE_COLUMNS`]): `set`, the set of pits the rule is for (none is
//! every pit, [`crate::sets`]), `note`, the planner's own words, which nothing reads, and a rolling ramp's `ramp` and
//! `down`.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use zd_core::Table;

use crate::inputs::{date, optional, words, yes};
use crate::params::ParamRef;
use crate::ramps::Down;

/// What a rule does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuleKind {
    ProcessOrder,
    DownTheStack,
    AlongTheStrip,
    BlocksLevel,
    AcrossStrips,
    BlastUnit,
    Hold,
    Link,
    Before,
    RollingRamp,
}

impl RuleKind {
    pub const ALL: [RuleKind; 10] = [RuleKind::ProcessOrder, RuleKind::DownTheStack, RuleKind::AlongTheStrip, RuleKind::BlocksLevel, RuleKind::AcrossStrips, RuleKind::BlastUnit, RuleKind::Hold, RuleKind::Link, RuleKind::Before, RuleKind::RollingRamp];

    /// As the table's `rule` column says it.
    pub fn words(self) -> &'static str {
        match self {
            RuleKind::ProcessOrder => "process order",
            RuleKind::DownTheStack => "down the stack",
            RuleKind::AlongTheStrip => "along the strip",
            RuleKind::BlocksLevel => "blocks level",
            RuleKind::AcrossStrips => "across strips",
            RuleKind::BlastUnit => "blast unit",
            RuleKind::Hold => "hold",
            RuleKind::Link => "link",
            RuleKind::Before => "before",
            RuleKind::RollingRamp => "rolling ramp",
        }
    }

    /// Whether its links are made from places tied whole to one another ([`crate::before::Tie`]).
    pub fn ties(self) -> bool {
        matches!(self, RuleKind::Before | RuleKind::RollingRamp)
    }

    fn read(word: &str) -> Option<RuleKind> {
        let w = word.trim().to_ascii_lowercase();
        RuleKind::ALL.into_iter().find(|k| k.words() == w)
    }
}

/// How long after what it waits for a task may start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lag {
    /// The moment it's done.
    None,
    /// Clock hours after it's done.
    Hours(f64),
    /// A share of it done, from 0 to 1, by its unit's operating hours.
    Share(f64),
}

impl Lag {
    /// Read from `2 days`, `2 d`, `12 h`, `50 %`; empty is none.
    pub fn read(word: &str) -> Result<Lag, String> {
        let w = word.trim().to_ascii_lowercase();
        if w.is_empty() {
            return Ok(Lag::None);
        }
        let split = w.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(w.len());
        let (number, unit) = (w[..split].trim(), w[split..].trim());
        let x: f64 = number.parse().map_err(|_| format!("the lag {word:?} isn't a number and a unit, like 2 days, 12 h or 50 %"))?;
        Lag::of(x, unit).map_err(|e| format!("the lag {word:?} {e}"))
    }

    /// A number in a unit: days, hours or a share in %.
    pub fn of(x: f64, unit: &str) -> Result<Lag, String> {
        if !x.is_finite() || x < 0.0 {
            return Err("can't be below zero".into());
        }
        match unit.trim().to_ascii_lowercase().as_str() {
            "d" | "day" | "days" => Ok(Lag::Hours(24.0 * x)),
            "h" | "hr" | "hrs" | "hour" | "hours" => Ok(Lag::Hours(x)),
            "%" if x <= 100.0 => Ok(Lag::Share(x / 100.0)),
            "%" => Err("is a share above 100 %".into()),
            _ => Err("needs a unit: days, h or %".into()),
        }
    }

    /// A lag read from a parameter's column (0122, decision 10): the column's unit, else its name's end (`lag_days`,
    /// `wait_h`, `done_%`), says days, hours or a share.
    pub fn of_column(x: f64, unit: &str, column: &str) -> Result<Lag, String> {
        let c = column.trim().to_ascii_lowercase();
        let unit = if !unit.trim().is_empty() {
            unit.trim().to_string()
        } else if c.ends_with("days") || c.ends_with("_d") {
            "days".into()
        } else if c.ends_with("hours") || c.ends_with("_h") || c.ends_with("hrs") {
            "h".into()
        } else if c.ends_with('%') || c.ends_with("pct") {
            "%".into()
        } else {
            return Err(format!("the lag column {column} has no unit: give it days, h or %, or end its name in days, hours or %"));
        };
        Lag::of(x, &unit).map_err(|e| format!("the lag {x} {unit} from {column} {e}"))
    }

    /// In a planner's words, or empty for none: `2 days`, `12 h`, `50 % done`.
    pub fn words(self) -> String {
        match self {
            Lag::None => String::new(),
            Lag::Hours(h) if h > 0.0 && (h / 24.0).fract() == 0.0 => format!("{} day{}", h / 24.0, if h == 24.0 { "" } else { "s" }),
            Lag::Hours(h) => format!("{h} h"),
            Lag::Share(s) => format!("{} % done", s * 100.0),
        }
    }
}

/// The order blocks (or strips) are worked in along a strip (or across strips).
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// The level's own order: its positions, else natural (B2 before B10).
    Forward,
    Reverse,
    /// These words first, in this order; any others after, in the level's order.
    List(Vec<String>),
}

impl Order {
    fn read(word: &str) -> Order {
        let w = word.trim();
        match w.to_ascii_lowercase().replace(' ', "").as_str() {
            "" | "1ton" | "forward" => Order::Forward,
            "nto1" | "reverse" => Order::Reverse,
            _ => Order::List(w.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()),
        }
    }

    /// A word's rank: its place in the level (`place`), of `count`, turned as the order says.
    pub fn rank(&self, word: &str, place: usize, count: usize) -> usize {
        match self {
            Order::Forward => place,
            Order::Reverse => count - 1 - place,
            Order::List(list) => list.iter().position(|w| w.eq_ignore_ascii_case(word)).unwrap_or(list.len() + place),
        }
    }
}

/// A row of the dependencies table.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Its row, from 1; none for the three a schedule has without a table.
    pub row: Option<usize>,
    pub kind: RuleKind,
    /// Its name in a task's why and the counts: the rule's words, with its row where two rows share them.
    pub name: String,
    pub on: bool,
    /// The processes it links, by name; empty is the rule's default.
    pub processes: Vec<String>,
    pub when: BTreeMap<String, String>,
    pub group: String,
    pub horizon: String,
    pub order: Order,
    /// Blocks in a group in any order: only group after group is kept.
    pub any_within: bool,
    /// The levels or groupings along the strip and across strips keep inside (0122): `Area` links North's strips
    /// only to North's.
    pub within: Vec<String>,
    pub at: String,
    pub lag: Lag,
    /// A lag read from a parameter's column for each waiting task (0122, decision 10), in place of `lag`.
    pub lag_param: Option<ParamRef>,
    pub until: Option<NaiveDate>,
    /// A hold's date read from a parameter's column for each task held, in place of `until`.
    pub until_param: Option<ParamRef>,
    pub from: BTreeMap<String, String>,
    pub to: BTreeMap<String, String>,
    /// The set of pits it's for; empty is every pit.
    pub set: String,
    /// The processes of each place of a before, where the place names them itself.
    pub from_processes: Vec<String>,
    pub to_processes: Vec<String>,
    /// The way a rolling ramp goes down.
    pub down: Option<Down>,
}

impl Rule {
    pub(crate) fn new(kind: RuleKind) -> Rule {
        Rule {
            row: None,
            kind,
            name: kind.words().into(),
            on: true,
            processes: Vec::new(),
            when: BTreeMap::new(),
            group: String::new(),
            horizon: String::new(),
            order: Order::Forward,
            any_within: false,
            within: Vec::new(),
            at: String::new(),
            lag: Lag::None,
            lag_param: None,
            until: None,
            until_param: None,
            from: BTreeMap::new(),
            to: BTreeMap::new(),
            set: String::new(),
            from_processes: Vec::new(),
            to_processes: Vec::new(),
            down: None,
        }
    }

    /// How near level blocks are kept: so many of the level named, `1 bench` where it doesn't say.
    pub fn level_within(&self) -> Result<(usize, String), String> {
        const LIKE: &str = "say how many benches a block may be below the ones beside it, like 1 bench";
        let said = match self.within.as_slice() {
            [] => return Ok((1, "bench".into())),
            [one] => one,
            _ => return Err(format!("{:?} is more than one: {LIKE}", self.within.join(", "))),
        };
        let (number, level) = said.split_at(said.find(|c: char| !c.is_ascii_digit()).unwrap_or(said.len()));
        let n = number.parse::<usize>().ok().filter(|n| *n > 0 && !level.starts_with(['.', '-'])).ok_or_else(|| format!("{said:?}: {LIKE}"))?;
        Ok((n, if level.trim().is_empty() { "bench".into() } else { level.trim().to_string() }))
    }

    /// A rule with no row, as a test or a caller makes it.
    pub fn of(kind: RuleKind) -> Rule {
        Rule::new(kind)
    }
}

/// The three a schedule has with no dependencies table: process order, down the stack, along the strip (each block its
/// own group, the level's order, digging processes).
pub fn default_rules() -> Vec<Rule> {
    vec![Rule::new(RuleKind::ProcessOrder), Rule::new(RuleKind::DownTheStack), Rule::new(RuleKind::AlongTheStrip)]
}

/// The columns a new dependencies table is made with, and its three rows.
pub const COLUMNS: [&str; 13] = ["rule", "on", "processes", "where", "group", "horizon", "order", "within", "at", "lag", "until", "from", "to"];

/// The columns a dependencies table has only once a row uses them (0134, 0142).
pub const LINE_COLUMNS: [&str; 4] = ["set", "note", "ramp", "down"];

fn filter(word: &str, what: &str) -> Result<BTreeMap<String, String>, String> {
    zd_core::filter_from_words(word).map_err(|e| format!("{what}: {e}"))
}

/// The processes a place of a before names itself, taken out of its words.
fn take_processes(place: &mut BTreeMap<String, String>) -> Vec<String> {
    let Some(key) = place.keys().find(|k| ["process", "processes"].iter().any(|p| k.eq_ignore_ascii_case(p))).cloned() else { return Vec::new() };
    let list = place.remove(&key).unwrap_or_default();
    list.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// The dependencies table read: a row a rule, every row refused naming it. Rows switched off are kept (and make no
/// links), so the counts can say so.
pub fn rules_from_table(table: &Table) -> Result<Vec<Rule>, String> {
    let col = |name: &str| optional(table, name).map(words).unwrap_or_else(|| vec![String::new(); table.rows()]);
    let kinds = optional(table, "rule").map(words).ok_or("the dependencies table has no rule column")?;
    let [on, processes, wh, group, horizon, order, within, at, lag, until, from, to, set, ramp, down] =
        ["on", "processes", "where", "group", "horizon", "order", "within", "at", "lag", "until", "from", "to", "set", "ramp", "down"].map(col);
    let mut rules: Vec<Rule> = Vec::with_capacity(kinds.len());
    for (r, kind) in kinds.iter().enumerate() {
        let row = r + 1;
        let say = |e: String| format!("dependencies row {row}: {e}");
        if kind.is_empty() && [&processes, &wh, &group].iter().all(|c| c[r].is_empty()) {
            continue;
        }
        let kind = RuleKind::read(kind).ok_or_else(|| {
            say(format!("{kind:?} isn't a rule: {}", RuleKind::ALL.map(RuleKind::words).join(", ")))
        })?;
        let mut rule = Rule::new(kind);
        rule.row = Some(row);
        rule.on = yes(&on[r]).ok_or_else(|| say(format!("on is {:?}, yes or no", on[r])))?;
        rule.processes = processes[r].split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
        rule.when = filter(&wh[r], "where").map_err(say)?;
        rule.group = group[r].clone();
        rule.horizon = horizon[r].clone();
        rule.order = Order::read(&order[r]);
        for w in within[r].split(',').map(str::trim).filter(|w| !w.is_empty()) {
            match w.to_ascii_lowercase().as_str() {
                "order" | "in order" => rule.any_within = false,
                "any" | "any order" => rule.any_within = true,
                _ => rule.within.push(w.to_string()),
            }
        }
        rule.at = at[r].clone();
        match ParamRef::read(&lag[r]) {
            Some(p) => rule.lag_param = Some(p),
            None => rule.lag = Lag::read(&lag[r]).map_err(say)?,
        }
        match ParamRef::read(&until[r]) {
            Some(p) => rule.until_param = Some(p),
            None if until[r].is_empty() => {}
            None => rule.until = Some(date(&until[r], "until").map_err(say)?),
        }
        rule.from = filter(&from[r], "from").map_err(say)?;
        rule.to = filter(&to[r], "to").map_err(say)?;
        rule.set = set[r].clone();
        match kind {
            RuleKind::RollingRamp => {
                if ramp[r].is_empty() {
                    return Err(say("give the rolling ramp a name in ramp, like West".into()));
                }
                rule.name = format!("rolling ramp {}", ramp[r]);
                rule.down = Some(Down::read(&down[r]).map_err(|e| say(format!("{}: {e}", rule.name)))?);
                if matches!(rule.lag, Lag::Share(_)) {
                    return Err(say("ramp ground waits until the next strip is dug, so its lag is days or h, not a share".into()));
                }
            }
            RuleKind::BlocksLevel => {
                rule.level_within().map_err(|e| say(format!("within {e}")))?;
                if rule.lag != Lag::None || rule.lag_param.is_some() {
                    return Err(say("blocks level goes by benches, so it takes no lag".into()));
                }
            }
            RuleKind::Hold if rule.until.is_none() && rule.until_param.is_none() => return Err(say("a hold needs a date in until".into())),
            RuleKind::Link if rule.from.is_empty() || rule.to.is_empty() => return Err(say("a link needs the leaves it's from and to, like strip: 2; block: B3".into())),
            RuleKind::Before if rule.from.is_empty() || rule.to.is_empty() => return Err(say("a before needs the place that's finished in from and the one that waits in to, like strip: 1; seam: Seam 2".into())),
            RuleKind::Before if !rule.when.is_empty() => return Err(say("a before takes its places in from and to, not where".into())),
            RuleKind::Before if matches!(rule.lag, Lag::Share(_)) => return Err(say("a before waits until the first place is finished, so its lag is days or h, not a share".into())),
            RuleKind::Before => {
                rule.from_processes = take_processes(&mut rule.from);
                rule.to_processes = take_processes(&mut rule.to);
            }
            _ => {}
        }
        rules.push(rule);
    }
    // Two rows of one rule are told apart by their rows.
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for r in &rules {
        *seen.entry(r.name.to_lowercase()).or_default() += 1;
    }
    for r in &mut rules {
        if seen[&r.name.to_lowercase()] > 1 {
            r.name = format!("{}, row {}", r.name, r.row.expect("read from a row"));
        }
    }
    Ok(rules)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inputs::tests::{table, text};

    #[test]
    fn lags_read_in_days_hours_and_shares() {
        assert_eq!(Lag::read("").unwrap(), Lag::None);
        assert_eq!(Lag::read("2 days").unwrap(), Lag::Hours(48.0));
        assert_eq!(Lag::read("12 h").unwrap(), Lag::Hours(12.0));
        assert_eq!(Lag::read("50 %").unwrap(), Lag::Share(0.5));
        assert_eq!(Lag::read("2 days").unwrap().words(), "2 days");
        assert!(Lag::read("2 weeks").unwrap_err().contains("needs a unit"));
        assert!(Lag::read("150 %").unwrap_err().contains("above 100 %"));
    }

    #[test]
    fn orders_rank_forward_reversed_or_by_a_list() {
        assert_eq!(Order::read("1 to n").rank("B3", 2, 10), 2);
        assert_eq!(Order::read("n to 1").rank("B3", 2, 10), 7);
        let list = Order::read("B5, B4");
        assert_eq!((list.rank("B4", 3, 10), list.rank("B1", 0, 10)), (1, 2));
    }

    #[test]
    fn the_table_reads_a_row_a_rule_and_refuses_naming_the_row() {
        let t = table(vec![
            text("rule", &["process order", "along the strip", "along the strip", "hold"]),
            text("lag", &["", "", "50 %", ""]),
            text("group", &["", "Group", "", ""]),
            text("until", &["", "", "", "2027-03-01"]),
            text("where", &["", "", "", "strip: 2"]),
            text("on", &["", "", "no", ""]),
        ]);
        let rules = rules_from_table(&t).unwrap();
        assert_eq!(rules.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["process order", "along the strip, row 2", "along the strip, row 3", "hold"]);
        assert_eq!((rules[1].group.as_str(), rules[2].lag, rules[2].on), ("Group", Lag::Share(0.5), false));
        assert_eq!(rules[3].until, NaiveDate::from_ymd_opt(2027, 3, 1));
        let bad = table(vec![text("rule", &["sideways"])]);
        assert!(rules_from_table(&bad).unwrap_err().starts_with("dependencies row 1: \"sideways\" isn't a rule"));
        let bad = table(vec![text("rule", &["hold"])]);
        assert_eq!(rules_from_table(&bad).unwrap_err(), "dependencies row 1: a hold needs a date in until");
    }
}
