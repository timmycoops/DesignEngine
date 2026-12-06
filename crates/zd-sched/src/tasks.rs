//! Tasks and the three orders (decision 0100: "a task is a process on a leaf"; dependencies decisions 2 and 3).
//!
//! A task is a process on a leaf of the table wherever the leaf holds that process's quantity above zero. The table's
//! levels set the structure as Ready for a schedule reads it: the block level is the one just above the seam level (the
//! last level where there's none), the strip level the one above that, the levels below the block down the stack. Three
//! orders link the tasks, and only these in S1:
//!
//! 1. **The process order on a leaf**: a task waits for the leaf's tasks of the next lower order (drill, charge, blast,
//!    dig; waste before coal).
//! 2. **Down the stack**: a leaf's first tasks wait for the last tasks of the leaf above it in its block (the seam above
//!    dug before the one below starts).
//! 3. **Along the strip, digging only**: a digging process on a leaf waits for the same process on the leaf before it
//!    along its strip, the same place in the stack, blocks in the table's order (by the block level's positions, else
//!    natural order, B2 before B10).
//!
//! Across strips nothing waits in S1; the order every free unit chooses in is the table's (pit, strip, block, then down
//! the stack, then the process order).

use std::collections::BTreeMap;

use zd_core::{Basis, ColumnValues, Table, TableLevel, table_model::is_seam_level};

use crate::inputs::Process;

/// A process on a leaf.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    /// The leaf: its row in the table.
    pub row: usize,
    /// The process, its place in the processes list.
    pub process: usize,
    /// Its quantity, in the process field's unit.
    pub quantity: f64,
    /// Its place in the order free units choose in, from 0.
    pub rank: usize,
    /// The tasks it waits for.
    pub waits_on: Vec<usize>,
}

/// How many links each order made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Links {
    pub process_order: usize,
    pub down_the_stack: usize,
    pub along_the_strip: usize,
}

impl Links {
    pub fn total(&self) -> usize {
        self.process_order + self.down_the_stack + self.along_the_strip
    }
}

/// The tasks of a table and what read them.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// The table's levels, top down, and each with its positions as the table keeps them.
    pub levels: Vec<String>,
    pub level_defs: Vec<TableLevel>,
    /// The strip and block levels, by place in `levels`.
    pub strip: usize,
    pub block: usize,
    /// Each leaf's word at each level, a row a leaf.
    pub words: Vec<Vec<String>>,
    /// The processes in the order read, with each one's field unit and the table's total of it.
    pub processes: Vec<Process>,
    pub units: Vec<String>,
    pub bases: Vec<Option<Basis>>,
    pub totals: Vec<f64>,
    pub tasks: Vec<Task>,
    pub links: Links,
}

impl Plan {
    /// A task in words: `Waste dig on 1 › B2 › U`.
    pub fn task_words(&self, t: usize) -> String {
        let task = &self.tasks[t];
        format!("{} on {}", self.processes[task.process].name, self.words[task.row].join(" › "))
    }
}

/// The strip and block levels as Ready for a schedule reads them.
pub fn strip_and_block(levels: &[String]) -> Result<(usize, usize), String> {
    if levels.is_empty() {
        return Err("the table has no levels: name a strip level and a block level at least".into());
    }
    let seam = levels.iter().position(|l| is_seam_level(l));
    let block = match seam {
        Some(s) => s.checked_sub(1),
        None => Some(levels.len() - 1),
    };
    match block.filter(|&b| b >= 1) {
        Some(b) => Ok((b - 1, b)),
        None => Err(format!("the table needs a strip level and a block level above the seam: it has {}", levels.join(" › "))),
    }
}

/// The tasks a table's leaves make for these processes, linked by the three orders.
pub fn plan_tasks(table: &Table, processes: &[Process]) -> Result<Plan, String> {
    let levels = table.level_names();
    let (strip, block) = strip_and_block(&levels)?;
    let by_level = table.level_words();
    let rows = table.rows();
    let words: Vec<Vec<String>> = (0..rows).map(|r| by_level.iter().map(|l| l[r].clone()).collect()).collect();

    // Each level's words in the table's order, so a row's place on each level is a number.
    let place: Vec<BTreeMap<String, usize>> = levels
        .iter()
        .enumerate()
        .map(|(k, level)| {
            let mut w: Vec<String> = by_level[k].clone();
            w.sort_by(|a, b| table.level_order(level, a, b));
            w.dedup();
            w.into_iter().enumerate().map(|(i, w)| (w, i)).collect()
        })
        .collect();
    let at: Vec<Vec<usize>> = words.iter().map(|w| w.iter().enumerate().map(|(k, w)| place[k][w]).collect()).collect();

    // The processes in their order, ties as listed.
    let mut by_order: Vec<usize> = (0..processes.len()).collect();
    by_order.sort_by(|&a, &b| processes[a].order.total_cmp(&processes[b].order).then(a.cmp(&b)));

    // Each process's quantities.
    let mut quantities = Vec::with_capacity(processes.len());
    let mut units = Vec::with_capacity(processes.len());
    let mut totals = Vec::with_capacity(processes.len());
    let mut bases = Vec::with_capacity(processes.len());
    for p in processes {
        let c = table
            .columns
            .iter()
            .find(|c| c.name == p.field)
            .or_else(|| table.columns.iter().find(|c| c.name.eq_ignore_ascii_case(&p.field)))
            .ok_or_else(|| format!("the table has no field {} for {}", p.field, p.name))?;
        let ColumnValues::Number(v) = &c.values else {
            return Err(format!("{} for {} is words, not a quantity", c.name, p.name));
        };
        if let Some(r) = v.iter().position(|x| x.is_some_and(|x| x < 0.0 || !x.is_finite())) {
            return Err(format!("{} is {} on {}: a quantity can't be below zero", c.name, v[r].unwrap_or(f64::NAN), words[r].join(" › ")));
        }
        totals.push(v.iter().flatten().sum());
        units.push(c.unit.clone());
        bases.push(c.basis);
        quantities.push(v.clone());
    }

    // A task for each leaf and process with a quantity, in the order units choose in.
    let mut tasks: Vec<Task> = Vec::new();
    let mut of_leaf: Vec<Vec<usize>> = vec![Vec::new(); rows];
    let mut order_rows: Vec<usize> = (0..rows).collect();
    order_rows.sort_by(|&a, &b| at[a].cmp(&at[b]).then(a.cmp(&b)));
    for &r in &order_rows {
        for &p in &by_order {
            if let Some(q) = quantities[p][r].filter(|q| *q > 0.0) {
                of_leaf[r].push(tasks.len());
                tasks.push(Task { row: r, process: p, quantity: q, rank: tasks.len(), waits_on: Vec::new() });
            }
        }
    }

    let mut links = Links::default();
    let order_of = |t: &Task| processes[t.process].order;

    // 1. The process order on a leaf: each task waits for the tasks of the next lower order there.
    for leaf in &of_leaf {
        for (i, &t) in leaf.iter().enumerate() {
            let mine = order_of(&tasks[t]);
            let lower: Vec<usize> = leaf[..i].iter().copied().filter(|&u| order_of(&tasks[u]) < mine).collect();
            if let Some(top) = lower.iter().map(|&u| order_of(&tasks[u])).max_by(f64::total_cmp) {
                let next_lower: Vec<usize> = lower.into_iter().filter(|&u| order_of(&tasks[u]) == top).collect();
                for u in next_lower {
                    tasks[t].waits_on.push(u);
                    links.process_order += 1;
                }
            }
        }
    }

    let first_and_last = |leaf: &[usize], tasks: &[Task]| -> (Vec<usize>, Vec<usize>) {
        let lo = leaf.iter().map(|&t| order_of(&tasks[t])).min_by(f64::total_cmp).unwrap_or(0.0);
        let hi = leaf.iter().map(|&t| order_of(&tasks[t])).max_by(f64::total_cmp).unwrap_or(0.0);
        (
            leaf.iter().copied().filter(|&t| order_of(&tasks[t]) == lo).collect(),
            leaf.iter().copied().filter(|&t| order_of(&tasks[t]) == hi).collect(),
        )
    };

    // 2. Down the stack: leaves of one block in their order, each with tasks waiting for the one above that has some.
    let mut blocks: BTreeMap<Vec<usize>, Vec<usize>> = BTreeMap::new();
    for &r in &order_rows {
        if !of_leaf[r].is_empty() {
            blocks.entry(at[r][..=block].to_vec()).or_default().push(r);
        }
    }
    for stack in blocks.values() {
        for w in stack.windows(2) {
            let (_, above_last) = first_and_last(&of_leaf[w[0]], &tasks);
            let (below_first, _) = first_and_last(&of_leaf[w[1]], &tasks);
            for &t in &below_first {
                for &u in &above_last {
                    tasks[t].waits_on.push(u);
                    links.down_the_stack += 1;
                }
            }
        }
    }

    // 3. Along the strip, digging only: per strip, place in the stack and digging process, leaves in block order.
    let mut lines: BTreeMap<(Vec<usize>, Vec<usize>, usize), Vec<usize>> = BTreeMap::new();
    for &r in &order_rows {
        for &t in &of_leaf[r] {
            let p = tasks[t].process;
            if processes[p].digs {
                let key = (at[r][..=strip].to_vec(), at[r][block + 1..].to_vec(), p);
                lines.entry(key).or_default().push(t);
            }
        }
    }
    for line in lines.values_mut() {
        line.sort_by(|&a, &b| at[tasks[a].row][block].cmp(&at[tasks[b].row][block]).then(a.cmp(&b)));
        for w in line.windows(2) {
            tasks[w[1]].waits_on.push(w[0]);
            links.along_the_strip += 1;
        }
    }

    for t in &mut tasks {
        t.waits_on.sort_unstable();
        t.waits_on.dedup();
    }
    let level_defs = levels.iter().map(|l| table.levels.iter().find(|d| d.name.eq_ignore_ascii_case(l)).cloned().unwrap_or_else(|| TableLevel::new(l))).collect();
    Ok(Plan { levels, level_defs, strip, block, words, processes: processes.to_vec(), units, bases, totals, tasks, links })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use zd_core::TableColumn;

    /// One strip of `blocks` blocks, seams U over L, each leaf 10,000 BCM of waste and 5,000 t of coal.
    pub(crate) fn strip_table(strips: usize, blocks: usize) -> Table {
        let mut s = Vec::new();
        let mut b = Vec::new();
        let mut seam = Vec::new();
        for i in 1..=strips {
            for j in 1..=blocks {
                for k in ["U", "L"] {
                    s.push(Some(i.to_string()));
                    b.push(Some(format!("B{j}")));
                    seam.push(Some(k.to_string()));
                }
            }
        }
        let n = s.len();
        let mut t = Table {
            columns: vec![
                TableColumn::text("Strip", s),
                TableColumn::text("Block", b),
                TableColumn::text("Seam", seam),
                TableColumn::number("Scheduled\\Waste\\volume", "m³", vec![Some(10_000.0); n]),
                TableColumn::number("Scheduled\\Coal\\tonnes", "t", vec![Some(5_000.0); n]),
            ],
            ..Table::default()
        };
        t.levels = vec![zd_core::TableLevel::new("Strip"), zd_core::TableLevel::new("Block"), zd_core::TableLevel::fixed("Seam", &["U", "L"])];
        t
    }

    pub(crate) fn dig_processes() -> Vec<Process> {
        vec![
            Process { name: "Waste dig".into(), field: "Scheduled\\Waste\\volume".into(), order: 1.0, digs: true },
            Process { name: "Coal dig".into(), field: "Scheduled\\Coal\\tonnes".into(), order: 2.0, digs: true },
        ]
    }

    fn waits(plan: &Plan, t: usize) -> Vec<String> {
        plan.tasks[t].waits_on.iter().map(|&u| plan.task_words(u)).collect()
    }

    fn find(plan: &Plan, words: &str) -> usize {
        (0..plan.tasks.len()).find(|&t| plan.task_words(t) == words).unwrap_or_else(|| panic!("no task {words}"))
    }

    #[test]
    fn the_three_orders_link_a_strip_of_blocks_and_seams() {
        let plan = plan_tasks(&strip_table(1, 5), &dig_processes()).unwrap();
        assert_eq!((plan.strip, plan.block), (0, 1));
        assert_eq!(plan.tasks.len(), 20, "5 blocks × 2 seams × waste and coal");
        // Seam L sorts after U by its Fixed list, not by name.
        assert_eq!(plan.task_words(0), "Waste dig on 1 › B1 › U");
        assert_eq!(plan.task_words(3), "Coal dig on 1 › B1 › L");
        assert_eq!(waits(&plan, find(&plan, "Coal dig on 1 › B2 › U")), vec!["Coal dig on 1 › B1 › U", "Waste dig on 1 › B2 › U"]);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 1 › B2 › L")), vec!["Waste dig on 1 › B1 › L", "Coal dig on 1 › B2 › U"]);
        assert!(waits(&plan, find(&plan, "Waste dig on 1 › B1 › U")).is_empty());
        // 10 leaves each coal after waste; 5 blocks each L after U; 2 seams × 2 processes × 4 steps along.
        assert_eq!(plan.links, Links { process_order: 10, down_the_stack: 5, along_the_strip: 16 });
        assert_eq!(plan.totals, vec![100_000.0, 50_000.0]);
    }

    #[test]
    fn a_leaf_without_a_quantity_has_no_task_and_the_orders_close_over_it() {
        let mut t = strip_table(1, 3);
        // No U coal and no U waste on B2: its L waits on the block before along the strip, and nothing above it.
        if let ColumnValues::Number(v) = &mut t.columns[3].values {
            v[2] = None;
        }
        if let ColumnValues::Number(v) = &mut t.columns[4].values {
            v[2] = Some(0.0);
        }
        let plan = plan_tasks(&t, &dig_processes()).unwrap();
        assert_eq!(plan.tasks.len(), 10);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 1 › B2 › L")), vec!["Waste dig on 1 › B1 › L"]);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 1 › B3 › U")), vec!["Waste dig on 1 › B1 › U"], "along the strip past the empty leaf");
    }

    #[test]
    fn a_table_without_a_strip_and_block_or_a_field_is_refused() {
        let mut t = strip_table(1, 2);
        t.levels = vec![zd_core::TableLevel::new("Block"), zd_core::TableLevel::new("Seam")];
        assert!(plan_tasks(&t, &dig_processes()).unwrap_err().contains("needs a strip level and a block level"));
        let mut p = dig_processes();
        p[1].field = "ROM\\Coal\\tonnes".into();
        assert_eq!(plan_tasks(&strip_table(1, 2), &p).unwrap_err(), "the table has no field ROM\\Coal\\tonnes for Coal dig");
    }
}
