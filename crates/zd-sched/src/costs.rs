//! What a schedule costs (decision 0139, DH5): typed rates against what the run already says each task took. Nothing here changes
//! what's dug or when.
//!
//! The Costs table is the scenario's own, a row a rate:
//!
//! - `cost`: its name, `Truck haul, waste`. Costs of different names add up; where one has several rows, the first that fits a task
//!   is its rate there, as the first rates row is.
//! - `per`: what the rate is for one of: a `truck hour`, a `unit hour` (a digger's or a dragline's, worked, not waiting), a `BCM` or
//!   a `t` dug, or an `m³ tipped`, loose. A row fits only what has that: a truck hour only what was loaded into trucks.
//! - `who`: a unit, a class or a truck fleet; `process`: a process by name, or `all waste` or `all coal` for every one that digs it; `where`: places
//!   by the table's levels, `pit: North`. An empty cell fits anything.
//! - `rate`: $; empty isn't known yet, and counts nothing.
//! - `part`: `haul`, `dump`, `load` or `other`, for what hauling and dumping come to. Empty is `haul` for a truck hour, `dump` for a cube
//!   tipped and `other` for the rest.

use std::collections::BTreeMap;

use zd_core::{Table, TableColumn, filter_from_words, leaves::rows_fitting};

use crate::inputs::{column, numbers, optional, words, words_or_empty};

/// The columns of a costs table, in order.
pub const COST_COLUMNS: [&str; 7] = ["cost", "per", "who", "process", "where", "rate#", "part"];

/// What a row's `process` says for every process that digs waste, or coal: a process may itself be called Coal.
pub const ALL_WASTE: &str = "all waste";
pub const ALL_COAL: &str = "all coal";

/// What a rate is for one of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Per {
    TruckHour,
    UnitHour,
    Bcm,
    Tonne,
    Tipped,
}

impl Per {
    pub const ALL: [Per; 5] = [Per::TruckHour, Per::UnitHour, Per::Bcm, Per::Tonne, Per::Tipped];

    pub fn words(self) -> &'static str {
        match self {
            Per::TruckHour => "truck hour",
            Per::UnitHour => "unit hour",
            Per::Bcm => "BCM",
            Per::Tonne => "t",
            Per::Tipped => "m³ tipped",
        }
    }

    /// Read from a planner's words, any case.
    pub fn read(words: &str) -> Option<Per> {
        Some(match words.trim().to_lowercase().as_str() {
            "truck hour" | "truck hours" => Per::TruckHour,
            "unit hour" | "unit hours" | "digger hour" | "dragline hour" => Per::UnitHour,
            "bcm" => Per::Bcm,
            "t" | "tonne" | "tonnes" => Per::Tonne,
            "m³ tipped" | "m3 tipped" | "tipped" => Per::Tipped,
            _ => return None,
        })
    }
}

/// Which part of the job a cost is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostPart {
    Haul,
    Dump,
    Load,
    Other,
}

impl CostPart {
    pub const ALL: [CostPart; 4] = [CostPart::Haul, CostPart::Dump, CostPart::Load, CostPart::Other];

    pub fn word(self) -> &'static str {
        match self {
            CostPart::Haul => "haul",
            CostPart::Dump => "dump",
            CostPart::Load => "load",
            CostPart::Other => "other",
        }
    }

    fn of(per: Per) -> CostPart {
        match per {
            Per::TruckHour => CostPart::Haul,
            Per::Tipped => CostPart::Dump,
            _ => CostPart::Other,
        }
    }
}

/// A row of the costs table.
#[derive(Debug, Clone, PartialEq)]
pub struct CostRow {
    /// Its row in the table, from 1.
    pub row: usize,
    pub per: Per,
    who: String,
    process: String,
    places: BTreeMap<String, String>,
    pub rate: Option<f64>,
}

/// A cost: its rows, read top down.
#[derive(Debug, Clone, PartialEq)]
pub struct CostLine {
    pub name: String,
    pub part: CostPart,
    pub rows: Vec<CostRow>,
}

/// The costs of a table, in the order they first come.
pub fn costs_from_table(table: &Table) -> Result<Vec<CostLine>, String> {
    let names = words(column(table, "costs", "cost")?);
    let [per, who, process, places, part] = ["per", "who", "process", "where", "part"].map(|n| words_or_empty(table, n));
    let rates: Vec<(Option<f64>, String)> = optional(table, "rate").map_or_else(|| vec![(None, String::new()); table.rows()], |c| numbers(c).into_iter().zip(words(c)).collect());
    let mut out: Vec<(CostLine, bool)> = Vec::new();
    for r in 0..table.rows() {
        let (rate, rate_words) = &rates[r];
        if [&names[r], &per[r], &who[r], &process[r], &places[r], &part[r], rate_words].iter().all(|w| w.trim().is_empty()) {
            continue;
        }
        let what = format!("costs row {}", r + 1);
        let name = names[r].trim();
        if name.is_empty() {
            return Err(format!("{what} doesn't say what the cost is"));
        }
        let is = Per::read(&per[r]).ok_or_else(|| format!("{what}: per is {:?}, one of {}", per[r], Per::ALL.map(Per::words).join(", ")))?;
        let rate = match rate {
            Some(x) if x.is_finite() && *x >= 0.0 => Some(*x),
            None if rate_words.trim().is_empty() => None,
            _ => return Err(format!("{what}: rate is {rate_words:?}, what one {} costs in $, 0 or more", is.words())),
        };
        let places = filter_from_words(&places[r]).map_err(|e| format!("{what}: where {e}"))?;
        let given = match part[r].trim() {
            "" => None,
            w => Some(CostPart::ALL.into_iter().find(|p| p.word().eq_ignore_ascii_case(w)).ok_or_else(|| format!("{what}: part is {w:?}, one of {}", CostPart::ALL.map(CostPart::word).join(", ")))?),
        };
        let at = out.iter().position(|(l, _)| l.name.eq_ignore_ascii_case(name)).unwrap_or_else(|| {
            out.push((CostLine { name: name.into(), part: CostPart::of(is), rows: Vec::new() }, false));
            out.len() - 1
        });
        let (line, said) = &mut out[at];
        if let Some(p) = given {
            if *said && p != line.part {
                return Err(format!("{what}: {} is part of {} above, and a cost is part of one", line.name, line.part.word()));
            }
            (line.part, *said) = (p, true);
        }
        line.rows.push(CostRow { row: r + 1, per: is, who: who[r].trim().into(), process: process[r].trim().into(), places, rate });
    }
    Ok(out.into_iter().map(|(line, _)| line).collect())
}

/// Whether an amount in `unit` is BCM or tonnes, and how many of them one is.
pub fn measure(unit: &str) -> Option<(Per, f64)> {
    Some(match unit.trim().to_lowercase().as_str() {
        "bcm" | "m3" | "m³" => (Per::Bcm, 1.0),
        "kbcm" => (Per::Bcm, 1e3),
        "mbcm" | "mm3" | "mm³" => (Per::Bcm, 1e6),
        "t" | "tonne" | "tonnes" => (Per::Tonne, 1.0),
        "kt" => (Per::Tonne, 1e3),
        "mt" => (Per::Tonne, 1e6),
        _ => return None,
    })
}

/// What a run's tasks name by number.
#[derive(Debug, Clone, Copy)]
pub struct CostNames<'a> {
    /// Each unit and its class.
    pub units: &'a [(String, String)],
    /// Each process and the unit it's dug in, and which of them dig waste and coal.
    pub processes: &'a [(String, String)],
    pub waste: &'a [usize],
    pub coal: &'a [usize],
    pub fleets: &'a [String],
    pub levels: &'a [String],
    /// Each leaf's word at each level.
    pub leaves: &'a [Vec<String>],
}

/// A run's tasks, a row each: one tipped at several dumps is a row for each.
#[derive(Debug, Clone, Copy)]
pub struct CostTasks<'a> {
    pub unit: &'a [u32],
    pub process: &'a [u32],
    pub leaf: &'a [u32],
    pub done: &'a [f64],
    /// Hours its unit worked at it.
    pub hours: &'a [f64],
    /// The fleet it was loaded into and the truck hours it took; none and 0 for one that wasn't.
    pub fleet: &'a [Option<usize>],
    pub truck_hours: &'a [f64],
    /// Loose cubes it tipped at a dump.
    pub tipped: &'a [f64],
}

/// What a row of the costs table came to over a run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowCost {
    pub row: usize,
    /// How many of what it's per it was the rate of, and $.
    pub quantity: f64,
    pub cost: f64,
}

/// Each cost of each task, $, `[line][task]`, and what each row came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Costed {
    pub each: Vec<Vec<f64>>,
    pub rows: Vec<RowCost>,
}

/// What a row fits, worked out once for every task.
struct Fits {
    units: Vec<bool>,
    fleets: Vec<bool>,
    /// How many of what it's per one of each process's unit is; none where it isn't for that process.
    processes: Vec<Option<f64>>,
    leaves: Option<Vec<bool>>,
}

fn fits(row: &CostRow, n: &CostNames<'_>, places: &Table) -> Result<Fits, String> {
    let is = |w: &str| row.who.is_empty() || w.eq_ignore_ascii_case(&row.who);
    let named: Vec<usize> = match row.process.to_lowercase().as_str() {
        "" => (0..n.processes.len()).collect(),
        ALL_WASTE => n.waste.to_vec(),
        ALL_COAL => n.coal.to_vec(),
        w => n.processes.iter().position(|(p, _)| p.to_lowercase() == w).into_iter().collect(),
    };
    let one = |p: usize| match row.per {
        Per::Bcm | Per::Tonne => measure(&n.processes[p].1).filter(|(per, _)| *per == row.per).map(|(_, x)| x),
        _ => Some(1.0),
    };
    if let Some(key) = row.places.keys().find(|k| places.columns.iter().all(|c| !c.name.eq_ignore_ascii_case(k))) {
        return Err(format!("costs row {}: where names {key}, and the table's levels are {}", row.row, n.levels.join(", ")));
    }
    let leaves = (!row.places.is_empty()).then(|| {
        let mut on = vec![false; n.leaves.len()];
        rows_fitting(places, &row.places).into_iter().for_each(|r| on[r] = true);
        on
    });
    Ok(Fits { units: n.units.iter().map(|(name, class)| is(name) || is(class)).collect(), fleets: n.fleets.iter().map(|f| is(f)).collect(), processes: (0..n.processes.len()).map(|p| one(p).filter(|_| named.contains(&p))).collect(), leaves })
}

/// What every task of a run cost. Refused where a row names a level the table hasn't.
pub fn cost_tasks(lines: &[CostLine], names: &CostNames<'_>, t: &CostTasks<'_>) -> Result<Costed, String> {
    let places = Table { columns: names.levels.iter().enumerate().map(|(k, l)| TableColumn::text(l, names.leaves.iter().map(|w| w.get(k).cloned()).collect())).collect(), ..Table::default() };
    let mut out = Costed::default();
    for line in lines {
        let fit: Vec<Fits> = line.rows.iter().map(|r| fits(r, names, &places)).collect::<Result<_, _>>()?;
        let mut rows: Vec<RowCost> = line.rows.iter().map(|r| RowCost { row: r.row, quantity: 0.0, cost: 0.0 }).collect();
        let mut each = vec![0.0; t.done.len()];
        for (r, cost) in each.iter_mut().enumerate() {
            let (unit, process, leaf) = (t.unit[r] as usize, t.process[r] as usize, t.leaf[r] as usize);
            let first = line.rows.iter().zip(&fit).enumerate().find_map(|(k, (row, f))| {
                let per = f.processes[process]?;
                let quantity = match row.per {
                    Per::TruckHour => t.fleet[r].map(|_| t.truck_hours[r])?,
                    Per::UnitHour => t.hours[r],
                    Per::Bcm | Per::Tonne => t.done[r] * per,
                    Per::Tipped => Some(t.tipped[r]).filter(|x| *x > 0.0)?,
                };
                let who = f.units[unit] || t.fleet[r].is_some_and(|x| f.fleets[x]);
                (who && f.leaves.as_ref().is_none_or(|on| on[leaf])).then_some((k, quantity))
            });
            let Some((k, quantity)) = first else { continue };
            *cost = quantity * line.rows[k].rate.unwrap_or(0.0);
            rows[k].quantity += quantity;
            rows[k].cost += *cost;
        }
        out.each.push(each);
        out.rows.extend(rows);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[[&str; 7]]) -> Table {
        let column = |k: usize| rows.iter().map(move |r| Some(r[k].to_string()).filter(|w| !w.is_empty()));
        let columns = COST_COLUMNS.iter().enumerate().map(|(k, c)| match c.strip_suffix('#') {
            Some(name) if column(k).flatten().all(|w| w.parse::<f64>().is_ok()) => TableColumn::number(name, "", column(k).map(|w| w.and_then(|w| w.parse().ok())).collect()),
            name => TableColumn::text(name.unwrap_or(c), column(k).collect()),
        });
        Table { columns: columns.collect(), ..Table::default() }
    }

    fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
        of.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    /// Six tasks: EX1 trucks 1,000 BCM of prestrip in North in 2 h with 7 truck hours, and 500 in South in 1 h with 6; DL1 digs
    /// 3,000 BCM in 1.5 h with no trucks and tips it; LD1 trucks 400 t of coal in 0.5 h with 2; EX1 digs 0.8 kt of coal nobody
    /// hauls in 1 h; and EX1 rehandles 100 of something that's neither.
    fn run(rows: &[[&str; 7]]) -> Result<Costed, String> {
        let units = pairs(&[("EX1", "Digger"), ("DL1", "Dragline"), ("LD1", "Loader")]);
        let processes = pairs(&[("Prestrip", "BCM"), ("Uncover", "m³"), ("Coal", "t"), ("Clean up", "kt"), ("Rehandle", "")]);
        let (fleets, levels) = (["Big".to_string(), "Small".to_string()], ["Pit".to_string(), "Block".to_string()]);
        let leaves: Vec<Vec<String>> = [["North", "1"], ["South", "1"]].iter().map(|l| l.map(String::from).to_vec()).collect();
        let names = CostNames { units: &units, processes: &processes, waste: &[0, 1], coal: &[2, 3], fleets: &fleets, levels: &levels, leaves: &leaves };
        let tasks = CostTasks {
            unit: &[0, 0, 1, 2, 0, 0],
            process: &[0, 0, 1, 2, 3, 4],
            leaf: &[0, 1, 0, 0, 1, 1],
            done: &[1000.0, 500.0, 3000.0, 400.0, 0.8, 100.0],
            hours: &[2.0, 1.0, 1.5, 0.5, 1.0, 1.0],
            fleet: &[Some(0), Some(0), None, Some(1), None, None],
            truck_hours: &[7.0, 6.0, 0.0, 2.0, 0.0, 0.0],
            tipped: &[1250.0, 625.0, 3750.0, 0.0, 0.0, 0.0],
        };
        cost_tasks(&costs_from_table(&table(rows))?, &names, &tasks)
    }

    fn total(c: &Costed) -> Vec<f64> {
        c.each.iter().map(|e| e.iter().sum()).collect()
    }

    /// To a billionth of a $.
    fn near(a: &[f64], b: &[f64]) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9), "{a:?} against {b:?}");
    }

    #[test]
    fn each_rate_counts_what_it_is_per() {
        let c = run(&[
            ["Haul waste", "truck hour", "", "all waste", "", "460", ""],
            ["Haul coal", "truck hour", "", "All coal", "", "300", ""],
            ["Diggers", "unit hour", "Digger", "all waste", "", "1500", "load"],
            ["Dragline", "unit hour", "DL1", "", "", "5200", ""],
            ["Blast", "BCM", "", "", "", "0.75", ""],
            ["Dozers", "m3 tipped", "", "", "", "0.2", ""],
            ["Royalty", "t", "", "", "", "2", ""],
        ])
        .unwrap();
        // 13 truck hours at 460; 2 at 300; 3 digger hours on waste; 1.5 dragline hours; 4,500 BCM; 5,625 loose; 400 t and 0.8 kt.
        near(&total(&c), &[5980.0, 600.0, 4500.0, 7800.0, 3375.0, 1125.0, 2400.0]);
        near(&c.each[0], &[3220.0, 2760.0, 0.0, 0.0, 0.0, 0.0]);
        near(&c.rows.iter().map(|r| r.quantity).collect::<Vec<_>>(), &[13.0, 2.0, 3.0, 1.5, 4500.0, 5625.0, 1200.0]);
        let parts: Vec<_> = costs_from_table(&table(&[["a", "truck hour", "", "", "", "", ""], ["b", "tipped", "", "", "", "", ""], ["c", "BCM", "", "", "", "", ""], ["d", "unit hour", "", "", "", "", "Load"]])).unwrap().iter().map(|l| l.part).collect();
        assert_eq!(parts, [CostPart::Haul, CostPart::Dump, CostPart::Other, CostPart::Load], "guessed by what it's per, unless it says");
    }

    #[test]
    fn the_first_row_of_a_cost_that_fits_is_its_rate() {
        // South by its own rate, the rest of the big fleet's by another, and what no truck took by the tonne.
        let c = run(&[["Haul", "truck hour", "", "", "pit: South", "500", ""], ["haul", "truck hour", "Big", "", "", "400", ""], ["Haul", "t", "", "all coal", "", "1.9", ""]]).unwrap();
        near(&c.each[0], &[2800.0, 3000.0, 0.0, 760.0, 1520.0, 0.0]);
        near(&c.rows.iter().map(|r| r.cost).collect::<Vec<_>>(), &[3000.0, 2800.0, 2280.0]);
        // One with no rate yet still has the tasks it fits: the row under it isn't used in its place.
        let c = run(&[["Haul", "truck hour", "Big", "", "", "", ""], ["Haul", "truck hour", "", "", "", "300", ""]]).unwrap();
        near(&total(&c), &[600.0]);
        near(&[c.rows[0].quantity, c.rows[0].cost], &[13.0, 0.0]);
        // A process called Coal is that one, not every one that digs coal.
        near(&total(&run(&[["Load", "t", "", "Coal", "", "1", ""]]).unwrap()), &[400.0]);
        // One that isn't there fits nothing and says so by its quantity.
        near(&total(&run(&[["Load", "t", "", "Topsoil", "", "1", ""], ["Hire", "unit hour", "EX9", "", "", "1", ""]]).unwrap()), &[0.0, 0.0]);
    }

    #[test]
    fn a_table_that_does_not_read_says_which_row() {
        let refused = |rows: &[[&str; 7]]| run(rows).unwrap_err();
        assert!(refused(&[["", "BCM", "", "", "", "1", ""]]).contains("row 1 doesn't say what the cost is"));
        assert!(refused(&[["Blast", "hole", "", "", "", "1", ""]]).contains("per is \"hole\", one of truck hour, unit hour, BCM, t, m³ tipped"));
        assert!(refused(&[["Blast", "BCM", "", "", "", "-1", ""]]).contains("rate is"));
        assert!(refused(&[["Blast", "BCM", "", "", "", "lots", ""]]).contains("0 or more"));
        assert!(refused(&[["Blast", "BCM", "", "", "", "1", "drill"]]).contains("one of haul, dump, load, other"));
        assert!(refused(&[["Haul", "BCM", "", "", "", "1", "haul"], ["Haul", "t", "", "", "", "1", "load"]]).contains("row 2: Haul is part of haul above"));
        assert!(refused(&[["Blast", "BCM", "", "", "seam: U", "1", ""]]).contains("where names seam, and the table's levels are Pit, Block"));
        assert!(costs_from_table(&table(&[["", "", "", "", "", "", ""]])).unwrap().is_empty(), "an empty row says nothing");
    }
}
