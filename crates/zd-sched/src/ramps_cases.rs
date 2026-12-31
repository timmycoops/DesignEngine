//! Rolling ramps (0142) on made-up mines with every answer worked out by hand. Counts are exact; grades are to 1e-9.
//!
//! The small mine is two strips of three blocks and three benches of 10 m, blocks 100 m long. Its ramp goes down blocks 1
//! to 3, a bench a block, so a strip keeps block 1's benches 2 and 3 and block 2's bench 3. Six strips and two more past
//! them, of sixteen blocks and seven benches, are the mine the plan was drawn on.

use std::sync::Arc;

use zd_core::{Table, TableColumn, TableLevel};

use crate::deps::{Rule, rules_from_table};
use crate::groups::Groups;
use crate::inputs::Process;
use crate::inputs::tests::{table, text};
use crate::params::Params;
use crate::ramp_starts::{RampStart, ramp_blocks, ramp_starts};
use crate::ramps::{Down, StripGround};
use crate::setup::SetupTables;
use crate::tasks::tests::{find, waits};
use crate::tasks::{Naming, Plan, plan_tasks_named};
use crate::way_out::{Stop, no_way_out, ways_out};

/// Strips of blocks of benches, all numbered from 1, one after another; `there` says which a pit has.
pub(crate) fn mine(strips: usize, blocks: usize, benches: usize, there: impl Fn(usize, usize, usize) -> bool) -> Table {
    let mut rows: Vec<[usize; 3]> = Vec::new();
    for s in 1..=strips {
        for b in 1..=blocks {
            rows.extend((1..=benches).filter(|&k| there(s, b, k)).map(|k| [s, b, k]));
        }
    }
    let col = |i: usize| rows.iter().map(|r| Some(r[i].to_string())).collect::<Vec<_>>();
    let mut t = Table {
        columns: vec![TableColumn::text("Strip", col(0)), TableColumn::text("Block", col(1)), TableColumn::text("Horizon", col(2)), TableColumn::number("Volume", "m³", vec![Some(1_000.0); rows.len()])],
        ..Table::default()
    };
    let names: Vec<String> = (1..=benches).map(|k| k.to_string()).collect();
    t.levels = vec![TableLevel::new("Strip"), TableLevel::new("Block"), TableLevel::fixed("Horizon", &names.iter().map(String::as_str).collect::<Vec<_>>())];
    t
}

pub(crate) fn whole(strips: usize, blocks: usize, benches: usize) -> Table {
    mine(strips, blocks, benches, |_, _, _| true)
}

/// Where each leaf's solid is: blocks `long` metres each, benches of the thicknesses given, from RL 0 down.
pub(crate) fn ground(t: &Table, long: f64, thick: &[f64]) -> StripGround {
    let words = t.level_words();
    let n = |l: usize, r: usize| words[l][r].parse::<usize>().unwrap();
    let floor = |k: usize| -thick[..k].iter().sum::<f64>();
    let middle: Vec<_> = (0..t.rows()).map(|r| Some([(n(1, r) as f64 - 0.5) * long, n(0, r) as f64 * 100.0])).collect();
    let heights: Vec<_> = (0..t.rows()).map(|r| Some([floor(n(2, r) - 1), floor(n(2, r))])).collect();
    let reach = |r: usize, way: [f64; 2]| {
        let b = n(1, r) as f64;
        let (x, y) = ([(b - 1.0) * long, b * long], n(0, r) as f64 * 100.0);
        x.map(|x| x * way[0] + y * way[1])
    };
    StripGround::new(t, &middle, &heights, |ways| ways.iter().enumerate().map(|(r, w)| w.map(|w| reach(r, w))).collect()).unwrap()
}

/// Down each block, each bench of a strip before the same one of the next, and what's given: ramps as name, where, down.
pub(crate) fn lines(benches: usize, ramps: &[(&str, &str, &str)], more: &[(&str, &str, &str)]) -> Vec<Rule> {
    rules_from_table(&lines_table(benches, ramps, more)).unwrap()
}

pub(crate) fn lines_table(benches: usize, ramps: &[(&str, &str, &str)], more: &[(&str, &str, &str)]) -> Table {
    let mut c: [Vec<String>; 6] = Default::default();
    let mut row = |cells: [&str; 6]| c.iter_mut().zip(cells).for_each(|(c, w)| c.push(w.into()));
    row(["down the stack", "", "", "", "", ""]);
    for k in 1..=benches {
        row(["before", "", &format!("block: *; horizon: {k}"), &format!("strip: +1; block: same; horizon: {k}"), "", ""]);
    }
    for (name, wh, down) in ramps {
        row(["rolling ramp", wh, "", "", name, down]);
    }
    for (kind, from, to) in more {
        row([kind, "", from, to, "", ""]);
    }
    let names = ["rule", "where", "from", "to", "ramp", "down"];
    table(names.iter().zip(&c).map(|(n, w)| text(n, &w.iter().map(String::as_str).collect::<Vec<_>>())).collect())
}

pub(crate) fn planned(t: &Table, rules: &[Rule], ground: Option<StripGround>) -> Result<Plan, String> {
    let naming = Naming { ground: ground.map(Arc::new), ..Naming::default() };
    plan_tasks_named(t, &[Process::new("Dig", "Volume", 1.0, true)], rules, &Groups::default(), &Params::default(), &naming)
}

fn ramp(t: &Table, benches: usize, down: &str) -> Result<Plan, String> {
    planned(t, &lines(benches, &[("West", "", down)], &[]), None)
}

/// The words of the leaves of a strip that are ramp ground.
fn held(p: &Plan, strip: &str) -> Vec<String> {
    (0..p.words.len()).filter(|&r| p.ramps.holds(r) && p.words[r][0] == strip).map(|r| p.words[r][1..].join("/")).collect()
}

/// When each leaf is dug by the order it's released in, a step at a time.
fn by_step(p: &Plan) -> Vec<Option<[f64; 2]>> {
    p.dug(|t| Some([f64::from(p.release.step[t]), f64::from(p.release.step[t]) + 1.0]))
}

/// Links from ramp ground to the bench it's on and the one above, every pair of them, for the strips up to one: what the
/// drawing counted. A tie holds everything down to there.
fn links_beside(p: &Plan, last: usize) -> usize {
    let n = |t: u32, l: usize| p.words[p.tasks[t as usize].row][l].parse::<usize>().unwrap();
    p.ties
        .iter()
        .filter(|t| p.rules[t.rule].name.starts_with("rolling ramp"))
        .flat_map(|t| t.to.iter().map(move |&to| (t, to)))
        .filter(|&(_, to)| n(to, 0) <= last)
        .map(|(t, to)| t.from.iter().filter(|&&f| n(f, 2) + 1 >= n(to, 2)).count())
        .sum()
}

#[test]
fn a_bench_a_block_leaves_three_pieces_a_strip_and_five_release_steps() {
    let p = ramp(&whole(2, 3, 3), 3, "blocks 1 to 3").unwrap();
    assert_eq!(held(&p, "1"), ["1/2", "1/3", "2/3"]);
    assert_eq!(held(&p, "2"), ["1/2", "1/3", "2/3"]);
    let line = &p.ramps.lines[0];
    assert_eq!((line.name.as_str(), line.strips, line.pieces, line.stays), ("rolling ramp West", 2, 6, 3));
    // The last strip's three stay and have no task; the other 15 pieces go in five steps.
    assert_eq!(p.tasks.len(), 15);
    assert_eq!(p.release.released, [3, 5, 3, 2, 2]);
    assert_eq!(links_beside(&p, 2), 11);
    assert_eq!(p.ramps.left, [(0, 3_000.0)]);
    assert_eq!(no_way_out(&p.ramps, &by_step(&p)), Vec::<usize>::new());
    assert_eq!(p.ramps.said(&p).split(". ").next().unwrap(), "rolling ramp West: 6 pieces left standing in 2 strips");
}

#[test]
fn ramp_ground_waits_for_all_the_next_strip_digs_down_to_its_bench() {
    let p = ramp(&whole(2, 3, 3), 3, "blocks 1 to 3").unwrap();
    // Bench 2 of block 1 stands until strip 2 is dug down to bench 2 in blocks 2 and 3; its top bench is over them.
    let on = waits(&p, find(&p, "Dig on 1 › 1 › 2"));
    assert!(on.contains(&"Dig on 2 › 2 › 2".to_string()) && on.contains(&"Dig on 2 › 3 › 2".to_string()), "{on:?}");
    let step = |w: &str| p.release.step[find(&p, w)];
    for next in ["Dig on 2 › 1 › 1", "Dig on 2 › 2 › 2", "Dig on 2 › 3 › 2"] {
        assert!(step(next) < step("Dig on 1 › 1 › 2"), "{next}");
    }
    assert!(step("Dig on 2 › 3 › 3") < step("Dig on 1 › 2 › 3"));
}

#[test]
fn the_mine_the_plan_was_drawn_on_gives_the_same_pieces_and_links() {
    let t = whole(8, 16, 7);
    let one = planned(&t, &lines(7, &[("West", "", "blocks 1 to 7")], &[]), None).unwrap();
    let on_six = |p: &Plan| (1..=6).map(|s| held(p, &s.to_string()).len()).sum::<usize>();
    assert_eq!(on_six(&one), 126);
    assert_eq!(links_beside(&one, 6), 3_066);
    assert_eq!(no_way_out(&one.ramps, &by_step(&one)), Vec::<usize>::new());
    // Two ramps, one in each end: what's dug is what both let it.
    let two = planned(&t, &lines(7, &[("West", "", "blocks 1 to 7"), ("East", "", "blocks 16 to 10")], &[]), None).unwrap();
    assert_eq!(on_six(&two), 252);
    assert_eq!(no_way_out(&two.ramps, &by_step(&two)), Vec::<usize>::new());
    // Dug with no ramp, strip after strip, the same pit has pieces no truck gets out of.
    let none = planned(&t, &lines(7, &[], &[]), None).unwrap();
    assert!(!no_way_out(&one.ramps, &by_step(&none)).is_empty());
}

/// One strip of three blocks dug down block 2 alone: its third bench is two benches under both neighbours, so nothing gets
/// out of there once it's dug. The two above it have a bench's step to the surface.
#[test]
fn a_hole_two_benches_deep_has_no_way_out_and_is_named() {
    let p = ramp(&whole(2, 3, 3), 3, "blocks 1 to 3").unwrap();
    let row = |w: [&str; 3]| (0..p.words.len()).find(|&r| p.words[r] == w).unwrap();
    let mut dug = vec![None; p.words.len()];
    for (k, bench) in ["1", "2", "3"].iter().enumerate() {
        dug[row(["1", "2", bench])] = Some([k as f64, k as f64 + 1.0]);
    }
    let trapped = no_way_out(&p.ramps, &dug);
    assert_eq!(trapped, [row(["1", "2", "3"])]);
    assert_eq!(crate::ramps::no_way_out_said(&p, &trapped), "1 piece is dug with no way out for trucks along the strips or up a ramp: 1 › 2 › 3.");
    // The same with the solids' heights known: 20 m down over a 100 m block is no road.
    let t = whole(2, 3, 3);
    let q = planned(&t, &lines(3, &[("West", "", "blocks 1 to 3")], &[]), Some(ground(&t, 100.0, &[10.0; 3]))).unwrap();
    assert_eq!(no_way_out(&q.ramps, &dug), trapped);
    // With a neighbour a bench down first there's a step to it.
    dug[row(["1", "1", "1"])] = Some([0.0, 1.0]);
    assert_eq!(no_way_out(&p.ramps, &dug), Vec::<usize>::new());
}

/// Step 3 of the small mine: strip 1 is a bench down on block 1 and two on blocks 2 and 3, strip 2 a bench down all along.
/// Block 3's last bench goes on strip 1, and blocks 2 and 3's second bench on strip 2.
#[test]
fn the_way_out_goes_up_the_ramp_and_off_the_end_of_the_strip() {
    let t = whole(2, 3, 3);
    let p = planned(&t, &lines(3, &[("West", "", "blocks 1 to 3")], &[]), Some(ground(&t, 100.0, &[10.0; 3]))).unwrap();
    let row = |w: [&str; 3]| (0..p.words.len()).find(|&r| p.words[r] == w).unwrap() as u32;
    let stop = |w, floor| Stop { leaf: row(w), floor };
    let dug = by_step(&p);
    let ways = ways_out(&p.ramps, &dug, 2.0);
    let mut digging: Vec<_> = ways.digging.iter().map(|d| (d.0, d.1.floor, d.2)).collect();
    digging.sort_by_key(|d| d.0);
    assert_eq!(digging, [(row(["1", "3", "3"]), -20.0, true), (row(["2", "2", "2"]), -10.0, true), (row(["2", "3", "2"]), -10.0, true)]);
    // Along the bench to block 2, a bench up to block 1, and off that end of the strip; not up the wall to strip 2.
    let [deep, two, one] = [stop(["1", "3", "3"], -20.0), stop(["1", "2", "3"], -20.0), stop(["1", "1", "2"], -10.0)];
    assert_eq!(ways.legs[..2], [[deep, two], [two, one]]);
    assert_eq!(ways.ends[0], (Some(two), one, 0.0));
    // Strip 2's block 3 is at an end already; block 2 goes out over the side of the pit, away from strip 1.
    let [middle, east] = [stop(["2", "2", "2"], -10.0), stop(["2", "3", "2"], -10.0)];
    assert_eq!(ways.legs.len(), 2);
    assert_eq!(ways.ends[1..], [(Some(two), middle, 0.0), (Some(middle), east, 0.0)]);
    // Halfway through a step is the same moment; once all is dug nothing is.
    assert_eq!(ways_out(&p.ramps, &dug, 2.5), ways);
    assert_eq!(ways_out(&p.ramps, &dug, 5.0), Default::default());
    // Strip 1's ramp stands from the first step to the end of the fifth, strip 2's from the second for good.
    let standing: Vec<_> = p.ramps.standing(&dug).iter().map(|s| (s.ground.len(), s.from, s.until)).collect();
    assert_eq!(standing, [(3, 0.0, 5.0), (3, 1.0, f64::INFINITY)]);
}

/// At every step of every mine here, a piece has a way drawn just where the check says there is one.
#[test]
fn the_ways_drawn_agree_with_the_check() {
    let t = whole(4, 12, 5);
    let one = ramp(&t, 5, "blocks 6 to 4, then back 5 to 6").unwrap();
    let none = planned(&t, &lines(5, &[], &[]), None).unwrap();
    for (dug, some) in [(by_step(&one), false), (by_step(&none), true)] {
        let last = dug.iter().flatten().map(|d| d[1]).fold(0.0, f64::max) as usize;
        let mut trapped: Vec<usize> = (0..last).flat_map(|k| ways_out(&one.ramps, &dug, k as f64).digging).filter(|d| !d.2).map(|d| d.0 as usize).collect();
        let mut said = no_way_out(&one.ramps, &dug);
        trapped.sort_unstable();
        said.sort_unstable();
        // The check also looks as a piece's digging ends, when all that ends with it still stands: here the same moment.
        assert_eq!(trapped, said);
        assert_eq!(!said.is_empty(), some);
    }
}

#[test]
fn a_truck_gets_across_where_seams_pinch_out_and_the_floors_are_near_in_height() {
    // Block 2 hasn't bench 2, so dug to its bench 3 it's two places under block 3, dug to bench 1 at RL -10. A 100 m block
    // is 10 m of road at 10 %: from RL -15 a truck gets up to block 3 and out over block 4, from RL -40 it doesn't.
    let t = mine(1, 4, 4, |_, b, k| (b, k) != (2, 2));
    for (floor, trapped) in [(-15.0, 0), (-40.0, 1)] {
        let mut g = ground(&t, 100.0, &[10.0; 4]);
        let words = t.level_words();
        let at = (0..t.rows()).find(|&r| words[1][r] == "2" && words[2][r] == "3").unwrap();
        g.leaves[at].as_mut().unwrap().floor = floor;
        let p = planned(&t, &lines(4, &[("West", "", "blocks 4 to 1")], &[]), Some(g)).unwrap();
        let mut dug = vec![None; p.words.len()];
        for (b, k, start) in [("3", "1", 0.0), ("2", "1", 0.0), ("2", "3", 1.0), ("2", "4", 2.0)] {
            dug[(0..p.words.len()).find(|&r| p.words[r] == ["1", b, k]).unwrap()] = Some([start, start + 1.0]);
        }
        assert_eq!(no_way_out(&p.ramps, &dug).len(), trapped, "{floor}");
    }
}

#[test]
fn every_ramp_of_a_bench_a_block_finishes_and_has_a_way_out() {
    let t = whole(4, 12, 5);
    let mut tried = 0;
    // Straight down from every block both ways, and turned back after two or three benches.
    for top in 1..=12i32 {
        for way in [1, -1] {
            for turn in [0, 2, 3] {
                let (end, back) = if turn == 0 { (top + 4 * way, None) } else { (top + (turn - 1) * way, Some((top + (turn - 2) * way, top + (turn - 2) * way - (4 - turn) * way))) };
                if [Some(end), back.map(|b| b.0), back.map(|b| b.1)].into_iter().flatten().any(|b| !(1..=12).contains(&b)) {
                    continue;
                }
                let down = format!("blocks {top} to {end}{}", back.map_or(String::new(), |(a, b)| format!(", then back {a} to {b}")));
                let p = ramp(&t, 5, &down).unwrap_or_else(|e| panic!("{down}: {e}"));
                assert_eq!(no_way_out(&p.ramps, &by_step(&p)), Vec::<usize>::new(), "{down}");
                tried += 1;
            }
        }
    }
    assert!(tried > 40, "{tried}");
}

#[test]
fn a_grade_digs_each_bench_from_the_first_block_far_enough_down() {
    // 10 m a bench over 100 m a block is 10 %: the same as a bench a block.
    let t = whole(2, 3, 3);
    let by_blocks = planned(&t, &lines(3, &[("West", "", "blocks 1 to 3")], &[]), Some(ground(&t, 100.0, &[10.0; 3]))).unwrap();
    let by_grade = planned(&t, &lines(3, &[("West", "", "from block 1 east, at 10 %")], &[]), Some(ground(&t, 100.0, &[10.0; 3]))).unwrap();
    assert_eq!(by_grade.ramps.held, by_blocks.ramps.held);
    for p in [&by_blocks, &by_grade] {
        assert!((p.ramps.lines[0].grade.as_ref().unwrap().0 - 0.1).abs() < 1e-9);
        assert!((p.ramps.lines[0].step.unwrap() - 10.0).abs() < 1e-9);
    }
    // At 5 % it's a bench every two blocks: bench k is dug from block 2k.
    let t = whole(2, 6, 3);
    let p = planned(&t, &lines(3, &[("West", "", "from block 1 east, at 5 %")], &[]), Some(ground(&t, 100.0, &[10.0; 3]))).unwrap();
    assert_eq!(held(&p, "1"), ["1/1", "1/2", "1/3", "2/2", "2/3", "3/2", "3/3", "4/3", "5/3"]);
    // A 10 m bench over a 20 m one at 10 %: dug from blocks 1 and 3, a step of 20 m on the way.
    let t = whole(2, 3, 2);
    let p = planned(&t, &lines(2, &[("West", "", "from block 1 east, at 10 %")], &[]), Some(ground(&t, 100.0, &[10.0, 20.0]))).unwrap();
    assert_eq!(held(&p, "1"), ["1/2", "2/2"]);
    assert!((p.ramps.lines[0].step.unwrap() - 20.0).abs() < 1e-9);
    assert_eq!(no_way_out(&p.ramps, &by_step(&p)), Vec::<usize>::new());
    // The other way, from the last block.
    let p = planned(&t, &lines(2, &[("East", "", "from block 3 west, at 10 %")], &[]), Some(ground(&t, 100.0, &[10.0, 20.0]))).unwrap();
    assert_eq!(held(&p, "1"), ["2/2", "3/2"]);
}

/// A ramp from block 3 of six goes down both ways: a bench a block to block 5, and the same through blocks 2 and 1.
#[test]
fn a_ramp_that_starts_part_way_goes_down_behind_its_start_too() {
    let t = whole(2, 6, 3);
    let both = ["1/3", "2/2", "2/3", "3/2", "3/3", "4/3"];
    let g = ground(&t, 100.0, &[10.0; 3]);
    for down in ["blocks 3 to 5", "from block 3 east, at 10 %"] {
        let p = planned(&t, &lines(3, &[("West", "", down)], &[]), Some(g.clone())).unwrap();
        assert_eq!(held(&p, "1"), both, "{down}");
        assert_eq!(no_way_out(&p.ramps, &by_step(&p)), Vec::<usize>::new(), "{down}");
        assert!((p.ramps.lines[0].grade.as_ref().unwrap().0 - 0.1).abs() < 1e-9 && (p.ramps.lines[0].step.unwrap() - 10.0).abs() < 1e-9, "{down}");
    }
    // From the other end, block 4 going west, it's the same turned round.
    let p = ramp(&t, 3, "blocks 4 to 2").unwrap();
    assert_eq!(held(&p, "1"), ["3/3", "4/2", "4/3", "5/2", "5/3", "6/3"]);
    // Block 2 only 50 m long: its bench is 10 m down in 50, and at 10 % it waits for block 1 to be 150 m on.
    let mut short = g;
    let words = t.level_words();
    for r in (0..t.rows()).filter(|&r| words[1][r] == "2") {
        short.leaves[r].as_mut().unwrap().along[0] += 50.0;
    }
    let p = planned(&t, &lines(3, &[("West", "", "blocks 3 to 5")], &[]), Some(short.clone())).unwrap();
    assert!((p.ramps.lines[0].grade.as_ref().unwrap().0 - 0.2).abs() < 1e-9, "{:?}", p.ramps.lines[0].grade);
    let p = planned(&t, &lines(3, &[("West", "", "from block 3 east, at 10 %")], &[]), Some(short)).unwrap();
    assert_eq!(held(&p, "1"), ["1/3", "2/1", "2/2", "2/3", "3/2", "3/3", "4/3"]);
}

/// Three strips of three blocks, all dug a bench or more, so none of it is the surface: a truck a bench down gets out over the
/// sides of the pit, along its first and last strips, and not from the strip between them.
#[test]
fn trucks_get_out_over_the_sides_of_the_pit_a_step_down() {
    let t = whole(3, 3, 3);
    let p = ramp(&t, 3, "blocks 1 to 3").unwrap();
    let words = t.level_words();
    for (strip, trapped) in [("1", 0), ("2", 1), ("3", 0)] {
        // All dug out but the strip's middle block, which is a bench down and dug on.
        let dug: Vec<Option<[f64; 2]>> = (0..t.rows())
            .map(|r| match (words[0][r] == strip && words[1][r] == "2", words[2][r].as_str()) {
                (false, _) | (true, "1") => Some([f64::NEG_INFINITY, 0.0]),
                (true, "2") => Some([1.0, 2.0]),
                _ => None,
            })
            .collect();
        assert_eq!(ways_out(&p.ramps, &dug, 1.0).digging.iter().filter(|d| !d.2).count(), trapped, "strip {strip}");
    }
}

#[test]
fn a_switchback_goes_back_along_its_second_leg() {
    // Down 4, 3, then back at 4, 5: bench 1 from block 4 down, 2 from 3 down, 3 from 4 up, 4 from 5 up.
    let p = ramp(&whole(2, 6, 4), 4, "blocks 4 to 3, then back 4 to 5").unwrap();
    assert_eq!(held(&p, "1"), ["1/3", "1/4", "2/3", "2/4", "3/3", "3/4", "4/2", "4/4", "5/1", "5/2", "6/1", "6/2"]);
    assert_eq!(no_way_out(&p.ramps, &by_step(&p)), Vec::<usize>::new());
}

#[test]
fn a_ramp_that_moves_part_way_hands_over_strip_to_strip() {
    let p = planned(&whole(4, 4, 3), &lines(3, &[("West", "strip: 1, 2", "blocks 1 to 3"), ("East", "strip: 3, 4", "blocks 4 to 2")], &[]), None).unwrap();
    assert_eq!(held(&p, "2"), ["1/2", "1/3", "2/3"]);
    assert_eq!(held(&p, "3"), ["3/3", "4/2", "4/3"]);
    // Strip 2's ramp stands until strip 3 is dug to it, though strip 3's own is the other line's.
    let step = |w: &str| p.release.step[find(&p, w)];
    assert!(step("Dig on 3 › 3 › 2") < step("Dig on 2 › 1 › 2"));
    // Only strip 4's stays.
    assert_eq!((p.ramps.lines[0].stays, p.ramps.lines[1].stays), (0, 3));
}

#[test]
fn a_block_or_a_bench_a_strip_hasnt_is_stood_for_and_counted() {
    // Strip 2 starts at block 2, and block 3 of strip 1 has no bench 2.
    let p = ramp(&mine(3, 4, 3, |s, b, k| !(s == 2 && b == 1) && !(s == 1 && b == 3 && k == 2)), 3, "blocks 1 to 3").unwrap();
    assert_eq!(p.ramps.lines[0].filled, 1);
    assert_eq!(held(&p, "2"), ["2/3"]);
    assert!(p.ramps.said(&p).contains("1 strip without a block it names, so the nearest stands for it"), "{}", p.ramps.said(&p));
    assert_eq!(p.tasks.len(), 36 - 3 - 1 - 3, "all of it but strip 3's last ramp");
}

#[test]
fn a_ramp_that_cant_be_is_refused_and_says_what_to_write() {
    let t = whole(2, 9, 7);
    let e = ramp(&t, 7, "blocks 1 to 5").unwrap_err();
    assert!(e.contains("rolling ramp West: it goes down 5 benches and the pit has 7: end it at Block 7"), "{e}");
    let e = ramp(&t, 7, "blocks 5 to 9").unwrap_err();
    assert!(e.contains("there aren't enough blocks that way, so turn it back"), "{e}");
    let e = ramp(&t, 7, "blocks 1 to 70").unwrap_err();
    assert!(e.contains("the pit has no Block 70. In order they are 1, 2, 3"), "{e}");
    let e = ramp(&t, 7, "from block 1 east, at 10 %").unwrap_err();
    assert!(e.contains("needs the blocks' solids"), "{e}");
    let at = |down: &str| planned(&t, &lines(7, &[("West", "", down)], &[]), Some(ground(&t, 100.0, &[10.0; 7]))).unwrap_err();
    assert!(at("from block 1 north, at 10 %").contains("don't run north: say east or west"));
    let e = at("from block 1 east, at 5 %");
    assert!(e.contains("at 5 % it's 45 m down by Block 9 of 1, and the floor there is 70 m down"), "{e}");
    let e = planned(&t, &lines(7, &[("West", "block: 3", "blocks 1 to 7")], &[]), None).unwrap_err();
    assert!(e.contains("where names pits and strips, not a"), "{e}");
    // Benches named Bench are read as blocks: it says so, where every other refusal would only be puzzling.
    let mut t = whole(2, 3, 3);
    t.columns[2].name = "Bench".into();
    t.levels[2].name = "Bench".into();
    let only = lines(0, &[("West", "", "blocks 1 to 3")], &[]);
    let e = planned(&t, &only, None).unwrap_err();
    assert!(e.contains("Rename the level Bench to Horizon"), "{e}");
}

#[test]
fn a_ramp_is_refused_where_the_tables_order_down_a_block_isnt_its_solids() {
    // The first strip dug has only the deep seams, so a table that lists them as they're met has 3 above 2.
    let mut t = whole(2, 3, 3);
    let g = ground(&t, 100.0, &[10.0; 3]);
    t.levels[2] = TableLevel::fixed("Horizon", &["1", "3", "2"]);
    let e = planned(&t, &lines(0, &[("West", "", "blocks 1 to 3")], &[]), Some(g)).unwrap_err();
    assert!(e.contains("in 1 › 1 the table has 3 above 2, and its solids have it below: put the positions of the table's Horizon level in order, top down"), "{e}");
}

#[test]
fn benches_of_dipping_seams_arent_taken_for_a_list_out_of_order() {
    // Two seams in 10 m benches down a dip: U is dug in benches 100 to 80 and L under it from 90 to 70, up the dip. L's top
    // bench is wholly over U's lowest, and they're still in order: U is higher at its top and at its floor.
    let (mut strip, mut block, mut seam, mut bench) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for s in ["1", "2"] {
        for b in ["1", "2", "3", "4"] {
            for (k, rl) in [("U", "90"), ("U", "80"), ("U", "70"), ("L", "80"), ("L", "70"), ("L", "60")] {
                (strip.push(s), block.push(b), seam.push(k), bench.push(rl));
            }
        }
    }
    let mut t = table(vec![text("Strip", &strip), text("Block", &block), text("Seam", &seam), text("Bench", &bench)]);
    let n = strip.len();
    t.columns.push(TableColumn::number("Volume", "m3", vec![Some(1000.0); n]));
    t.levels = vec![TableLevel::new("Strip"), TableLevel::new("Block"), TableLevel::fixed("Seam", &["U", "L"]), TableLevel::fixed("Bench", &["90", "80", "70", "60"])];
    t.sync_levels();
    let of = |v: &str| v.parse::<f64>().unwrap();
    let ground = |t: &Table, up: f64| {
        let middle: Vec<_> = (0..n).map(|r| Some([(of(block[r]) - 0.5) * 100.0, of(strip[r]) * 100.0])).collect();
        let heights: Vec<_> = (0..n).map(|r| { let z = of(bench[r]) + if seam[r] == "L" { up } else { 0.0 }; Some([z + 10.0, z]) }).collect();
        let reach = |r: usize, way: [f64; 2]| [(of(block[r]) - 1.0) * 100.0, of(block[r]) * 100.0].map(|x| x * way[0] + of(strip[r]) * 100.0 * way[1]);
        StripGround::new(t, &middle, &heights, |ways| ways.iter().enumerate().map(|(r, w)| w.map(|w| reach(r, w))).collect()).unwrap()
    };
    let line = lines(0, &[("West", "", "from block 1 east, at 20 %")], &[]);
    assert!(planned(&t, &line, Some(ground(&t, 0.0))).is_ok(), "{:?}", planned(&t, &line, Some(ground(&t, 0.0))).err());
    // The whole of L over the whole of U is a list out of order still.
    let e = planned(&t, &line, Some(ground(&t, 40.0))).unwrap_err();
    assert!(e.contains("the table has U above L, and its solids have it below"), "{e}");
}

#[test]
fn a_ten_per_cent_switchback_under_thick_overburden_isnt_called_steeper() {
    // 30 m of overburden is under the first leg's end, 20 m down at the end of block 2, so it's dug from the way back,
    // block 5 at 50 m along: what's dug there doesn't count for the first leg, which passes the same blocks sooner.
    let t = whole(2, 6, 3);
    let p = planned(&t, &lines(3, &[("West", "", "blocks 3 to 2, then back 3 to 6, at 10 %")], &[]), Some(ground(&t, 100.0, &[30.0, 10.0, 10.0]))).unwrap();
    let (grade, _) = p.ramps.lines[0].grade.clone().unwrap();
    assert!(grade <= 0.1 + 1e-9, "{grade}");
    // The way back is at RL -30 at the far end of block 3, -40 at 4's and -50 at 5's.
    let dug: Vec<String> = (0..p.words.len()).filter(|&r| !p.ramps.holds(r) && p.words[r][0] == "1").map(|r| p.words[r][1..].join("/")).collect();
    assert_eq!(dug, ["3/1", "4/1", "4/2", "5/1", "5/2", "5/3", "6/1", "6/2", "6/3"]);
}

#[test]
fn a_strip_whose_block_numbers_double_back_has_no_grade_and_is_named() {
    // Strip 1's blocks run 1, 2, 3 along it. Strip 2's block 3 is numbered back at the start, over block 1: down three 10 m
    // benches by there is no distance at all, where a grade was given in the trillions of per cent.
    let t = whole(2, 3, 3);
    let back = |of: &[&str]| {
        let mut g = ground(&t, 100.0, &[10.0; 3]);
        let words = t.level_words();
        for r in (0..t.rows()).filter(|&r| of.contains(&words[0][r].as_str()) && words[1][r] == "3") {
            g.leaves[r].as_mut().unwrap().along = [-100.0, 0.0];
        }
        g
    };
    let line = |g| planned(&t, &lines(3, &[("West", "", "blocks 1 to 3")], &[]), Some(g)).unwrap().ramps.lines[0].clone();
    let one = line(back(&["2"]));
    let (grade, on) = one.grade.clone().unwrap();
    assert!((grade - 0.1).abs() < 1e-9 && on == "1", "strip 1's is still said: {grade} on {on}");
    assert_eq!(one.doubled.unwrap().said(), "block 3 is back past block 2 on 2, so the grade there isn't worked out");
    let both = line(back(&["1", "2"]));
    assert_eq!((both.grade, both.step), (None, None));
    assert_eq!(both.doubled.unwrap().said(), "block 3 is back past block 2 on 1, so the grade there isn't worked out, and 1 more strip's blocks double back too");
    assert_eq!(line(ground(&t, 100.0, &[10.0; 3])).doubled, None);
}

#[test]
fn a_loop_with_another_line_names_them_both() {
    // Strip 1's block 1 dug right down before strip 2 starts, and its ramp not until strip 2 is dug: neither can go first.
    let e = planned(&whole(3, 3, 3), &lines(3, &[("West", "", "blocks 1 to 3")], &[("before", "strip: 1; block: 1; horizon: 3", "strip: 2; block: 3; horizon: 1")]), None).unwrap_err();
    assert!(e.contains("rolling ramp West") && e.contains("before"), "{e}");
}

#[test]
fn along_the_strip_leaves_ramp_ground_to_its_ramp_and_says_how_much() {
    let p = planned(&whole(2, 3, 3), &lines(3, &[("West", "", "blocks 1 to 3")], &[("along the strip", "", "")]), None).unwrap();
    let along = p.rules.iter().position(|r| r.kind == crate::deps::RuleKind::AlongTheStrip).unwrap();
    assert_eq!(p.gaps[along].ramp, 3, "strip 1's; strip 2's stays and has no task");
    assert!(p.ramps.said(&p).contains("along the strip leaves out 3 pieces"), "{}", p.ramps.said(&p));
    // Bench 2 goes along blocks 2 and 3, with block 1's not in its way.
    assert_eq!(waits(&p, find(&p, "Dig on 1 › 2 › 2")).iter().filter(|w| w.contains("› 1 › 2")).count(), 0);
}

#[test]
fn a_blast_unit_half_on_a_ramp_is_split_there() {
    let t = whole(2, 3, 3);
    let mut processes = vec![Process::new("Blast", "Volume", 1.0, false), Process::new("Dig", "Volume", 2.0, true)];
    processes[0].by_blast_unit = true;
    // A bench of a strip is a blast unit: benches 2 and 3 are half on strip 1's ramp. Strip 2's ramp stays, not blasted.
    let mut bench = t.columns[2].clone();
    bench.name = "Shot".into();
    let mut side = t.columns[0].clone();
    side.name = "Side".into();
    let mut t = t;
    t.columns.extend([bench, side]);
    let mut rules = lines(3, &[("West", "", "blocks 1 to 3")], &[("process order", "", "")]);
    let mut unit = Rule::new(crate::deps::RuleKind::BlastUnit);
    (unit.group, unit.horizon) = ("Side".into(), "Shot".into());
    rules.push(unit);
    let p = plan_tasks_named(&t, &processes, &rules, &Groups::default(), &Params::default(), &Naming::default()).unwrap();
    assert_eq!(p.ramps.blasts, 2);
    assert_eq!(p.tasks.iter().filter(|t| t.process == 0).count(), 5 + 3);
    let q: f64 = p.tasks.iter().filter(|t| t.process == 0).map(|t| t.quantity).sum();
    assert_eq!(q, 15_000.0);
}

#[test]
fn a_way_down_is_written_as_its_row_says_it() {
    for said in ["blocks 1 to 7", "blocks 5 to 2, then back 3 to 5", "blocks B1 to B4, then back to B2, at 10 %", "blocks 1 to 7, at 7.25 %", "from block 1 east, at 8 %", "from block 1 north-east, at 12.5 %"] {
        let down = Down::read(said).unwrap();
        assert_eq!(down.to_string(), said);
        assert_eq!(Down::read(&down.to_string()).unwrap(), down);
    }
    // Said another way, it's written the plain one.
    assert_eq!(Down::read("Block 1 to 7 , at 10%").unwrap().to_string(), "blocks 1 to 7, at 10 %");
}

/// The setup a ramp is tried on: its table, one digging process and the ramp's line.
fn tried(t: &Table, wh: &str, down: &str, ground: Option<StripGround>) -> Result<Vec<RampStart>, String> {
    with_setup(t, wh, down, ground, |s| ramp_starts(s, 2).map(|x| x.1))
}

fn with_setup<T>(t: &Table, wh: &str, down: &str, ground: Option<StripGround>, then: impl FnOnce(SetupTables<'_>) -> T) -> T {
    let processes = table(vec![text("process", &["Dig"]), text("field", &["Volume"]), text("order", &["1"]), text("digs", &["yes"])]);
    let deps = table(vec![text("rule", &["down the stack", "rolling ramp"]), text("where", &["", wh]), text("ramp", &["", "West"]), text("down", &["", down])]);
    let none = Table::default();
    let ground = ground.map(Arc::new);
    then(SetupTables { table: t, processes: &processes, rates: &none, paths: None, sorts: None, equipment: None, calendars: &none, downtime: None, dependencies: Some(&deps), sets: None, names: None, groups: None, places: None, params: None, trucks: None, cycles: None, truck_limit: false, truck_share: Default::default(), dumps: None, tips: None, releases: None, roads: None, speeds: None, ground: None, strips: ground.as_ref(), dump_strips: None })
}

fn fits(starts: &[RampStart], other_way: bool) -> Vec<(String, String, usize)> {
    starts.iter().filter(|s| s.other_way == other_way && s.refused.is_none()).map(|s| (s.block.clone(), s.down.as_ref().unwrap().to_string(), s.pieces)).collect()
}

/// Three benches over five blocks: a ramp three blocks long starts at 1, 2 or 3, and the other way at 5, 4 or 3. Its strips
/// each leave 1 + 2 pieces on its own blocks, and the same again behind its start as far as the strip goes.
#[test]
fn a_ramp_is_tried_from_every_block_and_both_ways() {
    let t = whole(2, 5, 3);
    let starts = tried(&t, "", "blocks 1 to 3", None).unwrap();
    assert_eq!(starts.len(), 10);
    let row = |b: &str, d: &str, n: usize| (b.to_string(), d.to_string(), n);
    // From 1: benches 2 and 3 in block 1, bench 3 in block 2, in both strips. From 2, benches 2 and 3 in
    // block 1 as well, and from 3 two in block 2 and one in block 1: down both ways.
    assert_eq!(fits(&starts, false), [row("1", "blocks 1 to 3", 6), row("2", "blocks 2 to 4", 10), row("3", "blocks 3 to 5", 12)]);
    assert_eq!(fits(&starts, true), [row("3", "blocks 3 to 1", 12), row("4", "blocks 4 to 2", 10), row("5", "blocks 5 to 3", 6)]);
    let why = |b: &str, other: bool| starts.iter().find(|s| s.block == b && s.other_way == other).unwrap().refused.clone().unwrap();
    assert_eq!(why("4", false), "rolling ramp West from block 4 would go past block 5, the last it has");
    assert_eq!(why("2", true), "rolling ramp West from block 2 the other way would go past block 1, the first it has");
    // What each leaves is what a plan with that line leaves.
    for s in starts.iter().filter(|s| s.refused.is_none()) {
        let p = ramp(&t, 3, &s.down.as_ref().unwrap().to_string()).unwrap();
        assert_eq!(p.ramps.lines[0].pieces, s.pieces, "{s:?}");
    }
}

/// By the grade a ramp needs 300 m at 10 % for 30 m: from blocks 1 to 3 of five going east, and from 5 to 3 going west.
#[test]
fn a_ramp_at_a_grade_is_tried_to_the_end_of_the_strip() {
    let t = whole(2, 5, 3);
    let starts = tried(&t, "", "from block 1 east, at 10 %", Some(ground(&t, 100.0, &[10.0; 3]))).unwrap();
    let blocks = |other: bool| fits(&starts, other).into_iter().map(|f| f.1).collect::<Vec<_>>();
    assert_eq!(blocks(false), ["from block 1 east, at 10 %", "from block 2 east, at 10 %", "from block 3 east, at 10 %"]);
    assert_eq!(blocks(true), ["from block 3 west, at 10 %", "from block 4 west, at 10 %", "from block 5 west, at 10 %"]);
    let why = starts.iter().find(|s| s.block == "4" && !s.other_way).unwrap().refused.clone().unwrap();
    assert!(why.contains("at 10 % it's 20 m down by Block 5") && why.contains("30 m down"), "{why}");
    assert!((starts[0].grade.unwrap() - 0.1).abs() < 1e-9 && (starts[0].step.unwrap() - 10.0).abs() < 1e-9);
}

#[test]
fn a_ramp_moves_by_blocks_in_the_tables_order_with_its_turn() {
    let t = whole(2, 6, 3);
    with_setup(&t, "strip: 1", "blocks 4 to 2, then back 3 to 4", None, |s| {
        let b = ramp_blocks(s, 2).unwrap();
        assert_eq!((b.name.as_str(), b.level.as_str(), b.blocks.join(",").as_str()), ("rolling ramp West", "Block", "1,2,3,4,5,6"));
        let moved = |by: i64| b.moved(&b.down, by).map(|d| d.to_string());
        assert_eq!(moved(1).unwrap(), "blocks 5 to 3, then back 4 to 5");
        assert_eq!(moved(-1).unwrap(), "blocks 3 to 1, then back 2 to 3");
        assert_eq!(moved(-2).unwrap_err(), "rolling ramp West from block 2 would go past block 1, the first it has");
        assert_eq!(moved(3).unwrap_err(), "rolling ramp West would start past block 6, the last it has");
        assert_eq!(b.starting_at(&b.down, "6", false).unwrap().unwrap().to_string(), "blocks 6 to 4, then back 5 to 6");
        assert_eq!(b.starting_at(&b.down, "3", true).unwrap().unwrap().to_string(), "blocks 3 to 5, then back 4 to 3");
        assert!(b.starting_at(&b.down, "7", false).is_none());
        let other = Down::read("blocks 9 to 2").unwrap();
        assert_eq!(b.moved(&other, 1).unwrap_err(), "rolling ramp West names block 9, which none of its strips has");
        assert_eq!(ramp_blocks(s, 1).unwrap_err(), "dependencies row 1 isn't a rolling ramp");
    });
}

/// The small mine by its five release steps: the first strip's ramp stands from the first until the last, and the second's
/// from the step after, as its top bench waits for the first strip's, for good. Each holds three pieces of 1,000 m3.
#[test]
fn each_strips_ramp_says_how_long_it_stands_and_what_it_holds() {
    let p = ramp(&whole(2, 3, 3), 3, "blocks 1 to 3").unwrap();
    let by_strip = p.ramps.by_strip(&by_step(&p));
    let held = |g: &[u32]| g.iter().flat_map(|&r| p.ramps.amounts_in(r)).map(|a| a.2).sum::<f64>();
    let rows: Vec<_> = by_strip.iter().map(|s| (s.line, s.ground.len(), s.from, s.until, s.stays, held(&s.ground))).collect();
    assert_eq!(rows, [(0, 3, Some(0.0), Some(5.0), false, 3_000.0), (0, 3, Some(1.0), None, true, 3_000.0)]);
    // A strip nothing is dug on has no time it stands from.
    let none = p.ramps.by_strip(&vec![None; p.words.len()]);
    assert_eq!(none.iter().map(|s| (s.from, s.until)).collect::<Vec<_>>(), [(None, None); 2]);
}
