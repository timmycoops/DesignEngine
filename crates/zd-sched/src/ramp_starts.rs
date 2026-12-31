//! Where a rolling ramp could start (decision 0142, RR3): the blocks of its pits, its line moved along them, and which first
//! blocks it fits from. Nothing is planned or run: a ramp that fits here can still wait in a loop with another line, which
//! its own run says.

use zd_core::{ColumnValues, Table};

use crate::deps::{Rule, RuleKind, rules_from_table};
use crate::groups::{self, Groups, Places};
use crate::inputs::{self, Process};
use crate::names::{Levels, name_rows_from_table};
use crate::params::Params;
use crate::ramps::{Asked, Down, RampPits, StripGround};
use crate::sets::{Sets, set_rows_from_table};
use crate::setup::{SetupTables, linked};
use crate::side_by_side;
use crate::tasks::{Placed, asked_ramp, strip_and_block, within_words};

/// A rolling ramp's line and the blocks it could go along.
#[derive(Debug, Clone, PartialEq)]
pub struct RampBlocks {
    /// Its rule's name, `rolling ramp West`, and the table's word for a block.
    pub name: String,
    pub level: String,
    pub down: Down,
    /// Its pits' blocks that have something to dig, in the table's order.
    pub blocks: Vec<String>,
}

impl RampBlocks {
    fn place(&self, block: &str) -> Option<usize> {
        self.blocks.iter().position(|b| b.eq_ignore_ascii_case(block.trim()))
    }

    fn named(&self, block: &str) -> Result<usize, String> {
        self.place(block).ok_or_else(|| format!("{} names {} {block}, which none of its strips has", self.name, self.level.to_lowercase()))
    }

    /// A way down moved along the blocks by so many, its shape kept.
    pub fn moved(&self, down: &Down, by: i64) -> Result<Down, String> {
        self.set_down_at(down, self.named(&down.from)? as i64 + by, false)
    }

    /// A way down moved to start at a block, its shape kept: each block it names as far from the first, on the same side or,
    /// the other way, on the other. None where that isn't one of its blocks.
    pub fn starting_at(&self, down: &Down, block: &str, other_way: bool) -> Option<Result<Down, String>> {
        Some(self.set_down_at(down, self.place(block)? as i64, other_way))
    }

    fn set_down_at(&self, down: &Down, start: i64, other_way: bool) -> Result<Down, String> {
        let (first, last, level) = (self.named(&down.from)? as i64, self.blocks.len() as i64 - 1, self.level.to_lowercase());
        let end = |to: i64| if to < 0 { (&self.blocks[0], "first") } else { (&self.blocks[last as usize], "last") };
        if !(0..=last).contains(&start) {
            let (block, which) = end(start);
            return Err(format!("{} would start past {level} {block}, the {which} it has", self.name));
        }
        let moved = down.with_blocks(|b| {
            let along = self.named(b)? as i64 - first;
            let to = if other_way { start - along } else { start + along };
            if (0..=last).contains(&to) {
                return Ok(self.blocks[to as usize].clone());
            }
            let (block, which) = end(to);
            Err(format!("{} from {level} {}{} would go past {level} {block}, the {which} it has", self.name, self.blocks[start as usize], if other_way { " the other way" } else { "" }))
        })?;
        Ok(if other_way { moved.way_about() } else { moved })
    }
}

/// A ramp from one first block, going one way.
#[derive(Debug, Clone, PartialEq)]
pub struct RampStart {
    pub block: String,
    /// Whether it goes the other way from the line as it's written.
    pub other_way: bool,
    /// Its way down; none where its shape goes past the blocks there are.
    pub down: Option<Down>,
    /// Why it doesn't fit.
    pub refused: Option<String>,
    /// The pieces it would leave standing on its own, how steep and its tallest step, where the solids say.
    pub pieces: usize,
    pub grade: Option<f64>,
    pub step: Option<f64>,
}

/// A line of the dependencies read far enough to try its ramp.
struct Line<'a> {
    table: &'a Table,
    levels: Vec<String>,
    placed: Placed,
    at: (usize, usize),
    pits: RampPits,
    down: Down,
    name: String,
    ground: Option<&'a StripGround>,
}

impl Line<'_> {
    /// Its levels again: they keep what they've looked up, so each thread has its own.
    fn levels(&self) -> Levels<'_> {
        Levels::new(self.table, &self.levels, self.at, &self.placed.words, &self.placed.place, &self.placed.at)
    }
}

/// Which leaves the processes that dig have something of.
fn dug_leaves(table: &Table, processes: &[Process]) -> Vec<bool> {
    let mut out = vec![false; table.rows()];
    for p in processes.iter().filter(|p| p.digs) {
        let column = table.column(&p.field).or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&p.field)));
        if let Some(ColumnValues::Number(v)) = column.map(|c| &c.values) {
            out.iter_mut().zip(v).for_each(|(o, q)| *o |= q.is_some_and(|q| q > 0.0));
        }
    }
    out
}

/// The groups' columns on the table, where the setup has any.
fn grouped(s: &SetupTables<'_>) -> Result<Option<Table>, String> {
    let Some(t) = s.groups else { return Ok(None) };
    let rows = groups::group_rows_from_table(t)?;
    let (places, params) = (Places::default(), Params::default());
    let groups: Groups = groups::work_out_with(s.table, &rows, s.places.unwrap_or(&places), s.params.unwrap_or(&params))?;
    Ok((!groups.list.is_empty()).then(|| groups.on(s.table)))
}

fn with_line<T>(s: SetupTables<'_>, row: usize, then: impl FnOnce(&Line<'_>) -> T) -> Result<T, String> {
    let rules: Vec<Rule> = s.dependencies.map(rules_from_table).ok_or("the scenario has no dependencies")??;
    let i = rules.iter().position(|r| r.row == Some(row)).filter(|&i| rules[i].kind == RuleKind::RollingRamp).ok_or_else(|| format!("dependencies row {row} isn't a rolling ramp"))?;
    let (processes, ..) = linked(s.table, &inputs::processes_from_table(s.processes)?)?;
    let with_groups = grouped(&s)?;
    let table = with_groups.as_ref().unwrap_or(s.table);
    let levels = table.level_names();
    let at = strip_and_block(&levels)?;
    let placed = Placed::of(table, &levels);
    let ground = s.strips.map(|g| &**g);
    let (pits, down) = {
        let lv = Levels::new(table, &levels, at, &placed.words, &placed.place, &placed.at).with_names(&s.names.map_or(Ok(Vec::new()), name_rows_from_table)?)?;
        let sets = Sets::work_out(&s.sets.map_or(Ok(Vec::new()), set_rows_from_table)?, &lv)?;
        let asked: Asked<'_> = asked_ramp(&lv, &rules, i, &sets, within_words(table, &levels, &table.level_words(), &rules[i])?)?;
        let mut order_rows: Vec<usize> = (0..table.rows()).collect();
        order_rows.sort_by(|&a, &b| placed.at[a].cmp(&placed.at[b]).then(a.cmp(&b)));
        let pits = RampPits::of(&lv, &asked, &dug_leaves(table, &processes), &order_rows, ground).map_err(|e| format!("{}: {e}", rules[i].name))?;
        (pits, rules[i].down.clone().expect("a rolling ramp's row has its way down"))
    };
    Ok(then(&Line { table, levels, placed, at, pits, down, name: rules[i].name.clone(), ground }))
}

fn blocks_of(line: &Line<'_>) -> RampBlocks {
    RampBlocks { name: line.name.clone(), level: line.levels[line.at.1].clone(), down: line.down.clone(), blocks: line.pits.blocks(&line.levels()) }
}

/// The blocks a rolling ramp could go along, its line at a row of the dependencies (from 1).
pub fn ramp_blocks(s: SetupTables<'_>, row: usize) -> Result<RampBlocks, String> {
    with_line(s, row, blocks_of)
}

/// A rolling ramp tried from every block of its pits, its shape kept: as its line goes, then the other way. Each says what
/// it leaves standing or why it doesn't fit.
pub fn ramp_starts(s: SetupTables<'_>, row: usize) -> Result<(RampBlocks, Vec<RampStart>), String> {
    with_line(s, row, |line| {
        let of = blocks_of(line);
        let n = of.blocks.len();
        let tried = side_by_side(2 * n, |i| {
            let (block, other_way) = (&of.blocks[i % n], i >= n);
            let down = of.starting_at(&of.down, block, other_way).expect("one of its blocks");
            let mut start = RampStart { block: block.clone(), other_way, down: None, refused: None, pieces: 0, grade: None, step: None };
            match down {
                Ok(down) => {
                    match line.pits.with(&line.levels(), &down, line.ground) {
                        Ok(l) => (start.pieces, start.grade, start.step) = (l.pieces, l.grade.map(|g| g.0), l.step),
                        Err(e) => start.refused = Some(e),
                    }
                    start.down = Some(down);
                }
                Err(e) => start.refused = Some(e),
            }
            start
        });
        (of, tried)
    })
}
