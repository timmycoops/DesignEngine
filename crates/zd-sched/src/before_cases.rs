//! One place before another (0134, DP2), on a made-up mine of three pits that don't line up. Every answer is worked out
//! by hand from the mine below.
//!
//! - North: strips 1, 2, 3 and 5 (no 4), blocks B1 to B3 (B1 and B2 on strip 5); W1, U, W2, MD, W3, L down each block,
//!   with no MD on strips 3 and 5.
//! - South: strips S10, S20, S30 and S40, blocks C1 and C2; OB, VU1, VU2, IB, VL, and from S40 the seams are named K1 (for
//!   VU1 and VU2) and K2 (for VL).
//! - East: strips 1, 2 and 3, blocks D1 and D2; benches RL80, RL70 and RL60, coal in RL60.
//!
//! The waste benches have waste only and the seams coal only, so a leaf is one task.

use zd_core::{Table, TableColumn, TableLevel};

use crate::before::{Gaps, tasks_without};
use crate::deps::{Rule, rules_from_table};
use crate::groups::{Groups, Places, group_rows_from_table, work_out};
use crate::inputs::tests::{table, text};
use crate::names::name_rows_from_table;
use crate::params::Params;
use crate::release::release_logic;
use crate::sets::set_rows_from_table;
use crate::tasks::tests::{dig_processes, find, waits};
use crate::tasks::{Naming, Plan, plan_tasks_named};

const SEAMS: [&str; 16] = ["W1", "OB", "RL80", "U", "VU1", "K1", "VU2", "W2", "IB", "RL70", "MD", "W3", "L", "VL", "K2", "RL60"];
const WASTE: [&str; 8] = ["W1", "OB", "RL80", "W2", "IB", "RL70", "W3", "-"];

pub(crate) fn three_pits() -> Table {
    let mut rows: Vec<[String; 4]> = Vec::new();
    let mut put = |pit: &str, strip: &str, blocks: &[&str], seams: &[&str]| {
        for b in blocks {
            rows.extend(seams.iter().map(|s| [pit, strip, b, s].map(String::from)));
        }
    };
    for s in ["1", "2"] {
        put("North", s, &["B1", "B2", "B3"], &["W1", "U", "W2", "MD", "W3", "L"]);
    }
    put("North", "3", &["B1", "B2", "B3"], &["W1", "U", "W2", "W3", "L"]);
    put("North", "5", &["B1", "B2"], &["W1", "U", "W2", "W3", "L"]);
    for s in ["S10", "S20", "S30"] {
        put("South", s, &["C1", "C2"], &["OB", "VU1", "VU2", "IB", "VL"]);
    }
    put("South", "S40", &["C1", "C2"], &["OB", "K1", "IB", "K2"]);
    for s in ["1", "2", "3"] {
        put("East", s, &["D1", "D2"], &["RL80", "RL70", "RL60"]);
    }
    let col = |k: usize| rows.iter().map(|r| Some(r[k].clone())).collect::<Vec<_>>();
    let waste = |r: &[String; 4]| WASTE.contains(&r[3].as_str());
    let mut t = Table {
        columns: vec![
            TableColumn::text("Pit", col(0)),
            TableColumn::text("Strip", col(1)),
            TableColumn::text("Block", col(2)),
            TableColumn::text("Seam", col(3)),
            TableColumn::number("Scheduled\\Waste\\volume", "m³", rows.iter().map(|r| waste(r).then_some(10_000.0)).collect()),
            TableColumn::number("Scheduled\\Coal\\tonnes", "t", rows.iter().map(|r| (!waste(r)).then_some(5_000.0)).collect()),
        ],
        ..Table::default()
    };
    t.levels = vec![TableLevel::fixed("Pit", &["North", "South", "East"]), TableLevel::new("Strip"), TableLevel::new("Block"), TableLevel::fixed("Seam", &SEAMS)];
    t
}

/// Upper, Middle and Lower, as the Names page would have them.
const NAMES: [(&str, &str); 7] = [
    ("Upper", "pit: North; seam: U"),
    ("Upper", "pit: South; seam: VU1, VU2"),
    ("Upper", "pit: South; strip: S40; seam: K1"),
    ("Middle", "pit: North; seam: MD"),
    ("Lower", "pit: North; seam: L"),
    ("Lower", "pit: South; seam: VL, K2"),
    ("Lower", "pit: East; seam: RL60"),
];

fn naming(names: &[(&str, &str)], sets: &[(&str, &str)]) -> Naming {
    let two = |a: &str, b: &str, rows: &[(&str, &str)]| table(vec![text(a, &rows.iter().map(|r| r.0).collect::<Vec<_>>()), text(b, &rows.iter().map(|r| r.1).collect::<Vec<_>>())]);
    Naming { names: name_rows_from_table(&two("name", "where", names)).unwrap(), sets: set_rows_from_table(&two("set", "pits", sets)).unwrap(), ground: None }
}

fn rules(columns: &[(&str, &[&str])]) -> Vec<Rule> {
    rules_from_table(&table(columns.iter().map(|(name, words)| text(name, words)).collect())).unwrap()
}

fn planned(t: &Table, rules: &[Rule], groups: &Groups, naming: &Naming) -> Result<Plan, String> {
    plan_tasks_named(t, &dig_processes(), rules, groups, &Params::default(), naming)
}

/// One before, on its own.
fn before(from: &str, to: &str) -> Result<Plan, String> {
    planned(&three_pits(), &rules(&[("rule", &["before"]), ("from", &[from]), ("to", &[to])]), &Groups::default(), &naming(&NAMES, &[]))
}

fn on(plan: &Plan, words: &str) -> Vec<String> {
    waits(plan, find(plan, words))
}

#[test]
fn a_seam_finished_on_one_strip_before_a_seam_on_the_next() {
    // Seam by seam, each block with itself: MD on strip 1 before U on strip 2.
    let p = before("pit: North; strip: 1; block: B1; seam: MD", "strip: 2; block: B1; seam: U").unwrap();
    assert_eq!(on(&p, "Coal dig on North › 2 › B1 › U"), ["Coal dig on North › 1 › B1 › MD"]);
    assert_eq!(p.links, [1]);
    // All of the blocks where neither says: strip 1's three MD each hold strip 2's three U.
    let p = before("pit: North; strip: 1; seam: MD", "strip: 2; seam: U").unwrap();
    assert_eq!(p.links, [9]);
    assert_eq!(p.gaps, [Gaps::default()]);
}

#[test]
fn a_missing_seam_is_the_next_up_to_finish_and_the_next_down_to_wait() {
    // Strip 3 has no MD, which goes between W2 and W3. Finished, W2 stands for it: the next one up there is.
    let p = before("pit: North; strip: 3; block: B1; seam: MD", "strip: 5; block: B1; seam: W1").unwrap();
    assert_eq!(on(&p, "Waste dig on North › 5 › B1 › W1"), ["Waste dig on North › 3 › B1 › W2"]);
    assert_eq!((p.gaps[0].up, p.gaps[0].down), (1, 0));
    // Waiting, the next one down: W3.
    let p = before("pit: North; strip: 2; block: B1; seam: L", "strip: 3; block: B1; seam: MD").unwrap();
    assert_eq!(on(&p, "Waste dig on North › 3 › B1 › W3"), ["Coal dig on North › 2 › B1 › L"]);
    assert_eq!((p.gaps[0].up, p.gaps[0].down), (0, 1));
    assert_eq!(p.needed_said(), " 1 block without what waits on before: the next one down waits for it.");
}

/// Tim's case: seams 1, 2 and 3 in the deposit, one block with only 1 and 3. Seam 2 finished before the next strip's seam
/// 1, and 1 before 2 in each block, joins 1 to 3 where there's no 2.
#[test]
fn seam_1_joins_seam_3_where_seam_2_is_missing() {
    let rows = [("1", "1"), ("1", "3"), ("2", "1"), ("2", "2"), ("2", "3")];
    let mut t = Table {
        columns: vec![
            TableColumn::text("Strip", rows.iter().map(|_| Some("1".into())).collect()),
            TableColumn::text("Block", rows.iter().map(|r| Some(format!("B{}", r.0))).collect()),
            TableColumn::text("Seam", rows.iter().map(|r| Some(r.1.into())).collect()),
            TableColumn::number("Scheduled\\Waste\\volume", "m³", vec![None; 5]),
            TableColumn::number("Scheduled\\Coal\\tonnes", "t", vec![Some(5_000.0); 5]),
        ],
        ..Table::default()
    };
    t.levels = ["Strip", "Block", "Seam"].map(TableLevel::new).into();
    let p = planned(&t, &rules(&[("rule", &["before"]), ("from", &["seam: 1"]), ("to", &["seam: 2"])]), &Groups::default(), &Naming::default()).unwrap();
    assert_eq!(on(&p, "Coal dig on 1 › B1 › 3"), ["Coal dig on 1 › B1 › 1"]);
    assert_eq!(on(&p, "Coal dig on 1 › B2 › 2"), ["Coal dig on 1 › B2 › 1"]);
    assert_eq!((p.links[0], p.gaps[0].down), (2, 1));
}

#[test]
fn the_next_strip_is_the_next_there_is() {
    // North goes 1, 2, 3, 5: after 3 comes 5. South by its own names. The last strip of each has none after it.
    let p = before("seam: Lower", "strip: +1; seam: Upper").unwrap();
    assert_eq!(on(&p, "Coal dig on North › 5 › B1 › U"), ["Coal dig on North › 3 › B1 › L", "Coal dig on North › 3 › B2 › L", "Coal dig on North › 3 › B3 › L"]);
    assert_eq!(on(&p, "Coal dig on South › S40 › C1 › K1"), ["Coal dig on South › S30 › C1 › VL", "Coal dig on South › S30 › C2 › VL"]);
    // East has no Upper: nothing's above RL60 by name, so the next one down from Upper, RL80, waits.
    assert!(on(&p, "Coal dig on North › 1 › B1 › U").is_empty());
}

#[test]
fn a_strip_back_and_the_whole_width() {
    let p = before("strip: *; seam: Lower", "strip: -1; seam: Lower").unwrap();
    assert!(on(&p, "Coal dig on North › 5 › B1 › L").is_empty());
    assert_eq!(on(&p, "Coal dig on North › 3 › B1 › L"), ["Coal dig on North › 5 › B1 › L", "Coal dig on North › 5 › B2 › L"]);
}

#[test]
fn one_name_for_two_seams_and_part_way_through_a_pit() {
    // Upper on S10 is VU1 and VU2: both finished. On S40 it's K1.
    let p = before("pit: South; strip: S10; seam: Upper", "pit: North; strip: 1; block: B1; seam: Upper").unwrap();
    assert_eq!(on(&p, "Coal dig on North › 1 › B1 › U"), ["Coal dig on South › S10 › C1 › VU1", "Coal dig on South › S10 › C1 › VU2", "Coal dig on South › S10 › C2 › VU1", "Coal dig on South › S10 › C2 › VU2"]);
    let p = before("pit: South; strip: S40; seam: Upper", "pit: North; strip: 1; block: B1; seam: Upper").unwrap();
    assert_eq!(on(&p, "Coal dig on North › 1 › B1 › U"), ["Coal dig on South › S40 › C1 › K1", "Coal dig on South › S40 › C2 › K1"]);
    assert_eq!(p.names.said(), "3 names: Upper on 25 leaves, Middle on 6 leaves, Lower on 25 leaves");
    assert!(p.names_against.is_empty());
}

/// The names' order fills a gap in a pit without the seam at all: South has no Middle, which goes between its Upper and
/// its Lower.
#[test]
fn the_names_order_fills_a_pit_without_the_seam() {
    let p = before("pit: South; strip: S10; block: C1; seam: Middle", "pit: North; strip: 1; block: B1; seam: Upper").unwrap();
    // IB is under Upper and has no name: it's just under VU2, and above Middle.
    assert_eq!(on(&p, "Coal dig on North › 1 › B1 › U"), ["Waste dig on South › S10 › C1 › IB"]);
    let p = before("pit: North; strip: 1; block: B1; seam: Upper", "pit: South; strip: S10; block: C1; seam: Middle").unwrap();
    assert_eq!(on(&p, "Coal dig on South › S10 › C1 › VL"), ["Coal dig on North › 1 › B1 › U"]);
}

#[test]
fn down_to_a_seam_is_everything_above_it_too() {
    let p = before("pit: North; strip: 1; block: B1; seam: to Middle", "pit: East; strip: 1; block: D1; seam: RL80").unwrap();
    assert_eq!(on(&p, "Waste dig on East › 1 › D1 › RL80"), ["W1", "U", "W2", "MD"].map(|s| format!("{} on North › 1 › B1 › {s}", if s.starts_with('W') { "Waste dig" } else { "Coal dig" })));
    // One process of it.
    let p = before("pit: North; strip: 1; block: B1; seam: to Middle; process: Coal dig", "pit: East; strip: 1; block: D1; seam: RL80").unwrap();
    assert_eq!(on(&p, "Waste dig on East › 1 › D1 › RL80"), ["Coal dig on North › 1 › B1 › U", "Coal dig on North › 1 › B1 › MD"]);
}

/// With the stack in order in each block, down to Middle is held by MD alone, and only the top bench has to wait.
#[test]
fn the_links_are_the_fewest_that_hold_the_two_places() {
    let t = three_pits();
    let both = rules(&[("rule", &["down the stack", "before"]), ("from", &["", "pit: North; strip: 1; seam: to Middle"]), ("to", &["", "pit: East; strip: 1"])]);
    let p = planned(&t, &both, &Groups::default(), &naming(&NAMES, &[])).unwrap();
    // Three blocks' MD, two blocks' RL80.
    assert_eq!(p.links[1], 6);
    assert_eq!(on(&p, "Waste dig on East › 1 › D1 › RL80"), ["B1", "B2", "B3"].map(|b| format!("Coal dig on North › 1 › {b} › MD")));
    // With the stack left out to try, every bench holds and every bench waits: 12 by 6.
    let tasks = tasks_without(&p, &[0]).unwrap().unwrap();
    let made: usize = tasks.iter().map(|t| t.waits_on.iter().filter(|w| w.rule == 1).count()).sum();
    assert_eq!(made, 12 * 6);
    // A before left out needs no new links.
    assert!(tasks_without(&p, &[1]).unwrap().is_none());
    // Both make the same steps.
    let all = release_logic(&p.tasks, 2, &[]);
    assert_eq!(all.unwrap().step.len(), p.tasks.len());
}

#[test]
fn a_set_links_only_its_own_pits() {
    let t = three_pits();
    let of = |sets: &[(&str, &str)]| {
        let r = rules(&[("rule", &["down the stack", "before", "before"]), ("set", &["", "Dragline", "Truck"]), ("from", &["", "seam: Lower", "seam: Upper"]), ("to", &["", "strip: +1; seam: Upper", "strip: +1; seam: Upper"])]);
        planned(&t, &r, &Groups::default(), &naming(&NAMES, sets)).unwrap()
    };
    let (a, b) = (of(&[("Dragline", "North"), ("Truck", "South")]), of(&[("Dragline", "North, South"), ("Truck", "")]));
    let north = |p: &Plan| (0..p.tasks.len()).filter(|&t| p.task_words(t).contains("North")).map(|t| waits(p, t)).collect::<Vec<_>>();
    assert_eq!(north(&a), north(&b), "South's set changes nothing in North");
    let said = "Coal dig on South › S20 › C1 › VU1";
    assert!(on(&a, said).contains(&"Coal dig on South › S10 › C1 › VU2".to_string()));
    assert!(on(&b, said).contains(&"Coal dig on South › S10 › C1 › VL".to_string()));
    assert_eq!(b.links[2], 0);
}

/// The same group on the next strip: strip 5 has two blocks to strip 3's three, so B3's goes before the nearest, B2's.
#[test]
fn the_same_block_on_the_next_strip_or_the_nearest() {
    let p = before("pit: North; block: *; seam: Lower", "strip: +1; block: same; seam: Upper").unwrap();
    assert_eq!(on(&p, "Coal dig on North › 5 › B1 › U"), ["Coal dig on North › 3 › B1 › L"]);
    assert_eq!(on(&p, "Coal dig on North › 5 › B2 › U"), ["Coal dig on North › 3 › B2 › L", "Coal dig on North › 3 › B3 › L"]);
    assert_eq!(p.gaps[0].groups, 1);
}

#[test]
fn a_group_goes_with_the_same_group() {
    let t = three_pits();
    let g = group_rows_from_table(&table(vec![text("grouping", &["Side", "Side"]), text("how", &["range", "range"]), text("group", &["West", "East"]), text("where", &["block: B1, C1, D1", "block: B2, B3, C2, D2"])])).unwrap();
    let g = work_out(&t, &g, &Places::default()).unwrap();
    let on_groups = g.on(&t);
    let r = rules(&[("rule", &["before"]), ("from", &["pit: North; seam: Lower"]), ("to", &["strip: +1; Side: same; seam: Upper"])]);
    let p = planned(&on_groups, &r, &g, &naming(&NAMES, &[])).unwrap();
    assert_eq!(on(&p, "Coal dig on North › 2 › B1 › U"), ["Coal dig on North › 1 › B1 › L"]);
    assert_eq!(on(&p, "Coal dig on North › 2 › B2 › U"), ["Coal dig on North › 1 › B2 › L", "Coal dig on North › 1 › B3 › L"]);
}

#[test]
fn what_cannot_be_read_is_refused_naming_the_row() {
    let said = |from: &str, to: &str| before(from, to).map(|_| ()).unwrap_err();
    assert_eq!(said("pit: North; strip: 4", "pit: South; strip: S10"), "dependencies row 1: from: North has no Strip 4. In order they are 1, 2, 3, 5");
    assert!(said("seam: Uper", "strip: +1").contains("no Seam is Uper, and it isn't a shared name of one"));
    assert!(said("strip: +1", "strip: 2").contains("goes in to"));
    assert!(said("strip: 1", "strip: 2; block: +1").contains("only the Strip is counted on"));
    assert!(said("pit: North; strip: 1", "pit: North").contains("would wait for itself"));
    let t = three_pits();
    let r = rules(&[("rule", &["before", "before"]), ("from", &["pit: North; strip: 1", "pit: South; strip: S10"]), ("to", &["pit: South; strip: S10", "pit: North; strip: 1"])]);
    let e = planned(&t, &r, &Groups::default(), &Naming::default()).map(|_| ()).unwrap_err();
    assert!(e.contains("row 1") && e.contains("row 2"), "{e}");
    let r = rules(&[("rule", &["before"]), ("set", &["Dragline"]), ("from", &["strip: 1"]), ("to", &["strip: 2"])]);
    let e = planned(&t, &r, &Groups::default(), &naming(&[], &[("Truck", "North")])).map(|_| ()).unwrap_err();
    assert!(e.contains("there's no set Dragline: they are Truck"), "{e}");
    let e = planned(&t, &[], &Groups::default(), &naming(&[], &[("A", "North"), ("B", "North, East")])).map(|_| ()).unwrap_err();
    assert_eq!(e, "sets row 2: North uses A already: a pit uses one set");
    let e = planned(&t, &[], &Groups::default(), &naming(&[("U", "pit: South; seam: VU1")], &[])).map(|_| ()).unwrap_err();
    assert!(e.starts_with("names row 1: North › 1 › B1 › U is a Seam of its own called U"), "{e}");
}

/// Names the other way up from the table are said, not refused.
#[test]
fn names_against_the_table_are_said() {
    let p = planned(&three_pits(), &[], &Groups::default(), &naming(&[("Lower", "seam: L, VL"), ("Upper", "seam: U")], &[])).unwrap();
    assert_eq!(p.names_against, ["Upper is above Lower in North › 1 › B1"]);
}

/// Whether every pair a rule of places ties is held apart by the waits: each task of the first place done before each of
/// the second starts, by a chain of whole waits.
fn every_pair_held(p: &Plan, tasks: &[crate::tasks::Task], off: &[usize], kept: &dyn Fn(usize, usize) -> bool) {
    let n = tasks.len();
    // What each task has to be after, found by walking up its waits.
    let after = |t: usize| {
        let (mut seen, mut stack) = (vec![false; n], vec![t]);
        while let Some(x) = stack.pop() {
            for w in tasks[x].waits_on.iter().enumerate().filter(|(k, w)| !off.contains(&w.rule) && kept(x, *k)).map(|(_, w)| w) {
                if !std::mem::replace(&mut seen[w.on], true) {
                    stack.push(w.on);
                }
            }
        }
        seen
    };
    for tie in p.ties.iter().filter(|t| !off.contains(&t.rule)) {
        for &t in &tie.to {
            let seen = after(t as usize);
            for &u in &tie.from {
                assert!(seen[u as usize], "{} doesn't wait for {} with {off:?} off", p.task_words(t as usize), p.task_words(u as usize));
            }
        }
    }
}

/// The fewest links hold what every link would, whichever rules are left out to try, and so do the needed ones of them.
#[test]
fn the_fewest_links_hold_every_pair_whatever_is_left_out() {
    let t = three_pits();
    let r = rules(&[
        ("rule", &["process order", "down the stack", "along the strip", "before", "before", "before", "before"]),
        ("from", &["", "", "", "seam: Lower", "pit: North; strip: 2; seam: to Middle", "pit: South; strip: S10-S20; seam: Upper", "pit: East; strip: 1"]),
        ("to", &["", "", "", "strip: +1; seam: Upper", "pit: South; strip: S30", "pit: East; strip: 3; seam: RL70", "pit: North; strip: 5; seam: Lower"]),
        ("lag", &["", "", "", "2 days", "", "", ""]),
    ]);
    let p = planned(&t, &r, &Groups::default(), &naming(&NAMES, &[])).unwrap();
    assert!(p.links[3..].iter().all(|&n| n > 0), "{:?}", p.links);
    for off in 0..1usize << r.len() {
        let off: Vec<usize> = (0..r.len()).filter(|i| off & (1 << i) != 0).collect();
        let tasks = tasks_without(&p, &off).unwrap().unwrap_or_else(|| p.tasks.clone());
        every_pair_held(&p, &tasks, &off, &|_, _| true);
        let logic = release_logic(&tasks, r.len(), &off).expect("no loop");
        every_pair_held(&p, &tasks, &off, &|t, k| logic.needed.of(t)[k]);
    }
}

/// Lines of places at the large mine's size (140,000 blocks, two seams): `cargo test --release -p zd-sched
/// before_cases::timing -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_lines_at_the_large_mine_s_size() {
    let t = crate::tasks::tests::strip_table(140, 1_000);
    let n = naming(&[("Upper", "seam: U"), ("Lower", "seam: L")], &[]);
    for (from, to) in [("", ""), ("seam: Lower", "strip: +1; seam: Upper"), ("block: *; seam: Lower", "strip: +1; block: same; seam: Upper"), ("strip: 1-70", "strip: 71-140")] {
        let both: &[(&str, &[&str])] = &[("rule", &["process order", "down the stack", "along the strip", "before"]), ("from", &["", "", "", from]), ("to", &["", "", "", to])];
        let three: &[(&str, &[&str])] = &[("rule", &["process order", "down the stack", "along the strip"])];
        let r = rules(if from.is_empty() { three } else { both });
        let started = std::time::Instant::now();
        let p = planned(&t, &r, &Groups::default(), &n).unwrap();
        let linked = started.elapsed().as_secs_f64() * 1000.0;
        let started = std::time::Instant::now();
        let tasks = tasks_without(&p, &[0]).unwrap();
        println!("{from:?} before {to:?}: {} tasks, {} in {linked:.0} ms; without process order in {:.0} ms ({})", p.tasks.len(), p.links_said(), started.elapsed().as_secs_f64() * 1000.0, tasks.is_some());
    }
}
