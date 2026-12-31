//! Rolling ramps up the dumps (decision 0142, RR5), each case worked out by hand and run through the check as a run is, on
//! the pit of [`crate::dumps_cases`]: EX1 digging waste at 1,000 BCM/h. A BCM makes one cube here, so a dump block of
//! 10,000 m³ takes 10 h.
//!
//! Hours are held to a billionth of an hour and quantities to a millionth of a BCM or cube.

use std::sync::Arc;

use zd_core::{Table, TableColumn, TableLevel};

use crate::dumps::{Dumps, Unused};
use crate::dumps_cases::{are, dumped, holds};
use crate::ramps::{LeafGround, StripGround};
use crate::trucks_cases::{Case, Ran};

const ROOM: f64 = 10_000.0;
const LONG: f64 = 100.0;

/// Strips of blocks of lifts, 10,000 m³ each, the first level a dump where there are several.
fn dump(of: &[&str], strips: usize, blocks: usize, lifts: usize) -> Table {
    let mut at: Vec<[String; 4]> = Vec::new();
    for d in of {
        for s in 1..=strips {
            for b in 1..=blocks {
                (1..=lifts).for_each(|l| at.push([d.to_string(), s.to_string(), b.to_string(), l.to_string()]));
            }
        }
    }
    let names = ["Dump", "Strip", "Block", "Lift"];
    let skip = usize::from(of.len() == 1);
    let mut columns: Vec<TableColumn> = (skip..4).map(|k| TableColumn::text(names[k], at.iter().map(|w| Some(w[k].clone())).collect())).collect();
    columns.push(TableColumn::number("volume", "m³", vec![Some(ROOM); at.len()]));
    let mut t = Table { columns, ..Table::default() };
    t.start_levels(names[skip..].iter().map(|n| TableLevel::new(n)).collect());
    t
}

/// Where they are: blocks 100 m long going east, and lifts of these thicknesses from RL 100 up.
fn ground(strips: usize, blocks: usize, thick: &[f64]) -> StripGround {
    let mut leaves = Vec::new();
    for _ in 0..strips {
        for b in 0..blocks {
            let mut floor = 100.0;
            for t in thick {
                leaves.push(Some(LeafGround { along: [LONG * b as f64, LONG * (b + 1) as f64], top: floor + t, floor }));
                floor += t;
            }
        }
    }
    let way = vec![Some([1.0, 0.0]); leaves.len()];
    StripGround { leaves, way }
}

/// This much waste to a dump, filled in its table's order, with these ramps: `dump`, `ramp`, `up`.
fn ramped(waste: f64, dumps: Table, ramps: &[[&'static str; 3]]) -> Case {
    Case { dumps: Some(dumps), tips: vec![["", "", "", "", "", "order", "1"]], ramps: ramps.to_vec(), ..dumped(&[waste], &[]) }
}

fn of(r: &Ran) -> &Dumps {
    r.at.dumps.as_ref().expect("dumps")
}

/// The dump blocks a ramp leaves open, and those of them that stay.
fn open(d: &Dumps) -> (Vec<String>, Vec<String>) {
    let some = |f: &dyn Fn(usize) -> bool| (0..d.words.len()).filter(|&b| f(b)).map(|b| d.words[b].join(" ")).collect();
    (some(&|b| d.ramps().holds(b)), some(&|b| d.ramps().keeps(b)))
}

fn refused(c: &Case) -> String {
    c.check().refusal()
}

/// Two strips of three blocks and three lifts, a ramp up blocks 1 to 3. Each strip is filled to lift 1 on block 1, 2 on
/// block 2 and 3 on block 3. Strip 1's block 1 lift 2 opens once strip 2 is filled as far as it is to lift 2, at 110 h, and
/// lift 3 of blocks 1 and 2 once it's all it is, at 130 h. Strip 2's three stay: 150,000 of the 180,000 m³ is used.
const FILLED: [(&str, &str, f64, f64, f64, f64); 15] = [
    ("1", "1 › 1 › 1", 0.0, 10.0, ROOM, 0.0),
    ("1", "1 › 2 › 1", 10.0, 20.0, ROOM, 0.0),
    ("1", "1 › 2 › 2", 20.0, 30.0, ROOM, 0.0),
    ("1", "1 › 3 › 1", 30.0, 40.0, ROOM, 0.0),
    ("1", "1 › 3 › 2", 40.0, 50.0, ROOM, 0.0),
    ("1", "1 › 3 › 3", 50.0, 60.0, ROOM, 0.0),
    ("1", "2 › 1 › 1", 60.0, 70.0, ROOM, 0.0),
    ("1", "2 › 2 › 1", 70.0, 80.0, ROOM, 0.0),
    ("1", "2 › 2 › 2", 80.0, 90.0, ROOM, 0.0),
    ("1", "2 › 3 › 1", 90.0, 100.0, ROOM, 0.0),
    ("1", "2 › 3 › 2", 100.0, 110.0, ROOM, 0.0),
    ("1", "1 › 1 › 2", 110.0, 120.0, ROOM, 0.0),
    ("1", "2 › 3 › 3", 120.0, 130.0, ROOM, 0.0),
    ("1", "1 › 1 › 3", 130.0, 140.0, ROOM, 0.0),
    ("1", "1 › 2 › 3", 140.0, 150.0, ROOM, 0.0),
];

#[test]
fn a_ramp_is_built_up_a_lift_a_block_and_buried_once_the_next_strip_is_up() {
    let r = ramped(160_000.0, dump(&["1"], 2, 3, 3), &[["", "West", "blocks 1 to 3"]]).run();
    are(&r, &FILLED);
    holds(&r);
    let d = of(&r);
    let (held, stays) = open(d);
    assert_eq!(held, ["1 1 2", "1 1 3", "1 2 3", "2 1 2", "2 1 3", "2 2 3"]);
    assert_eq!(stays, ["2 1 2", "2 1 3", "2 2 3"]);
    // The last 10,000 BCM has nowhere to go: what's over strip 2's ramp is never filled, and says so.
    let left: Vec<String> = (0..18).filter_map(|b| Some(format!("{}: {}", d.words[b].join(" "), d.why(&r.at.plan, &r.s.fills[b])?))).collect();
    assert_eq!(left.len(), 3);
    assert_eq!(left[0], "2 1 2: Left open over ramp West, with no strip after it to bury it (releases row 1).");
    assert_eq!(r.s.fills[9 + 1].unused, Some(Unused::OverRamp { block: 10 }));
    assert_eq!(d.needs(&r.at.plan), (160_000.0, 150_000.0));
    // And at every load there was a way up.
    assert_eq!(d.no_way_up(&r.s.fills), Vec::<usize>::new());
    let said = d.said(&r.at.plan);
    assert!(said.contains("Ramp West: 6 dump blocks left open over it in 2 strips."), "{said}");
    assert!(said.contains("Over the last ramps 30,000 m³ of room stays open"), "{said}");
}

/// A release that has each strip wait for the one before it to be full leaves out what's over the ramp, or the two would
/// wait for each other. The strips are filled in turn already, so it's the same to the hour.
#[test]
fn a_strip_after_the_one_before_leaves_the_ramp_out() {
    let mut c = ramped(150_000.0, dump(&["1"], 2, 3, 3), &[["", "West", "blocks 1 to 3"]]);
    c.releases = vec![["strip: 2", "", "", "strip: -1", "", ""]];
    let r = c.run();
    are(&r, &FILLED);
    holds(&r);
    let said = of(&r).said(&r.at.plan);
    assert!(said.contains("the other releases leave out 3 dump blocks."), "{said}");
}

/// By a grade, from the solids: 10 % over 100 m blocks is a 10 m lift a block, as above. A lift of 5 m under one of 15 m is
/// all up by block 2's far end, 20 m. At 5 % the ramp is 15 m up by the end, and the dump is 30.
#[test]
fn a_ramp_at_a_grade_goes_by_the_lifts_own_tops() {
    let at = |thick: &[f64], up: &'static str| {
        let mut c = ramped(10_000.0, dump(&["1"], 2, 3, thick.len()), &[["", "West", up]]);
        c.dump_strips = Some(Arc::new(ground(2, 3, thick)));
        c
    };
    let even = at(&[10.0; 3], "from block 1 east, at 10 %").run();
    assert_eq!(open(of(&even)).0, ["1 1 2", "1 1 3", "1 2 3", "2 1 2", "2 1 3", "2 2 3"]);
    let line = &of(&even).ramps().lines[0];
    let (grade, step) = (line.grade.clone().unwrap(), line.step.unwrap());
    assert!((grade.0 - 0.1).abs() < 1e-12 && (step - 10.0).abs() < 1e-9, "{grade:?} {step}");
    let uneven = at(&[5.0, 15.0], "from block 1 east, at 10 %").run();
    assert_eq!(open(of(&uneven)).0, ["1 1 2", "2 1 2"]);
    let short = refused(&at(&[10.0; 3], "from block 1 east, at 5 %"));
    assert!(short.contains("at 5 % it's 15 m up by Block 3 of 1, and the top there is 30 m up"), "{short}");
    // The same way with no solids to go by.
    let mut none = at(&[10.0; 3], "from block 1 east, at 10 %");
    none.dump_strips = None;
    assert!(refused(&none).contains("in the project"), "{}", refused(&none));
}

/// Two dumps, a ramp in one of them; then a switchback up it, blocks 3 to 2 and back to 3 or 4.
#[test]
fn a_ramp_is_kept_to_its_dump_and_can_turn_back() {
    let one = ramped(10_000.0, dump(&["North", "South"], 2, 3, 3), &[["dump: South", "West", "blocks 1 to 3"]]).run();
    let (held, _) = open(of(&one));
    assert!(held.len() == 6 && held.iter().all(|w| w.starts_with("South")), "{held:?}");
    let back = ramped(300_000.0, dump(&["1"], 3, 4, 3), &[["", "West", "blocks 3 to 2, then back to 3"]]).run();
    holds(&back);
    assert_eq!(of(&back).no_way_up(&back.s.fills), Vec::<usize>::new());
}

/// On a bigger dump whichever way the ramp goes, two diggers fill all there is to fill, never where there's no way up, and
/// leave only what's over the last strip's: each strip filled a lift at a time, or a block's neighbours get two lifts ahead
/// of it and a truck can't get between them.
#[test]
fn a_dump_with_a_ramp_is_filled_but_for_the_last_with_a_way_up_to_every_load() {
    for up in ["blocks 1 to 4", "blocks 8 to 5", "blocks 3 to 6", "blocks 4 to 3, then back to 5"] {
        let mut c = ramped(4.0 * 8.0 * 4.0 * ROOM, dump(&["1"], 4, 8, 4), &[["", "West", up]]);
        c.dump_strips = Some(Arc::new(ground(4, 8, &[10.0; 4])));
        c.units.push(["EX2", "", "", ""]);
        c.rates.push(["EX2", "Waste dig", "", "700"]);
        let columns = c.run();
        let stuck = of(&columns).no_way_up(&columns.s.fills);
        assert!(!stuck.is_empty() && of(&columns).no_way_up_said(&stuck).contains("after dump strip: same; lift: -1"), "{up}");
        c.releases = vec![["", "", "", "strip: same; lift: -1", "", ""]];
        let r = c.run();
        holds(&r);
        let d = of(&r);
        let (held, stays) = open(d);
        // A switchback's way back is over what its first leg leaves open, so the last strips lose more.
        assert!(held.len() == 4 * stays.len() || up.contains("back"), "{up}");
        for (b, f) in r.s.fills.iter().enumerate() {
            assert_eq!(f.full.is_none(), d.ramps().keeps(b), "{up}: {}", d.block_words(b));
        }
        assert_eq!(d.no_way_up(&r.s.fills).len(), 0, "{up}: {}", d.no_way_up_said(&d.no_way_up(&r.s.fills)));
    }
}

/// A dump and a pit of one shape leave the same pieces, lifts from the bottom for benches from the top, with every way there
/// is to write one, and are as steep and step as far.
#[test]
fn a_dump_s_ramp_is_the_pit_s_turned_over() {
    use crate::ramps_cases::{ground as dug, lines, planned, whole};
    let mut fit = 0;
    for thick in [&[10.0; 4][..], &[5.0, 15.0, 4.0, 8.0]] {
        for way in ["blocks 1 to 4", "blocks 8 to 5", "blocks 3 to 6", "blocks 4 to 3, then back to 5", "from block 1 east, at 10 %", "from block 8 west, at 8 %", "from block 3 east, at 12 %", "blocks 5 to 2, then back 3 to 8, at 9 %", "from block 1 east, at 3 %"] {
            let pit = whole(4, 8, 4);
            let p = planned(&pit, &lines(4, &[("West", "", way)], &[]), Some(dug(&pit, LONG, thick)));
            let mut c = ramped(10_000.0, dump(&["1"], 4, 8, 4), &[["", "West", way]]);
            c.dump_strips = Some(Arc::new(ground(4, 8, thick)));
            let Ok(p) = p else {
                assert!(!c.check().ready(), "{way}");
                continue;
            };
            fit += 1;
            let r = c.run();
            let d = of(&r);
            assert!(p.ramps.held == d.ramps().held && p.ramps.stays == d.ramps().stays, "{way}");
            let (a, b) = (&p.ramps.lines[0], &d.ramps().lines[0]);
            assert_eq!((a.strips, a.pieces, a.stays), (b.strips, b.pieces, b.stays), "{way}");
            let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
            assert!(near(a.grade.as_ref().unwrap().0, b.grade.as_ref().unwrap().0) && near(a.step.unwrap(), b.step.unwrap()), "{way}");
        }
    }
    assert!(fit >= 14, "{fit} fit");
}

#[test]
fn a_ramp_that_cant_be_says_what_to_write_instead() {
    let at = |t: Table, ramp: [&'static str; 3]| refused(&ramped(10_000.0, t, &[ramp]));
    let three = || dump(&["1"], 2, 3, 3);
    assert!(at(three(), ["", "", "blocks 1 to 3"]).contains("releases row 1 has a ramp's way up and no name: name it in ramp"));
    assert!(at(three(), ["", "West", ""]).contains("say its way up in up, like blocks 1 to 7"));
    assert!(at(three(), ["", "West", "sideways"]).contains("isn't a way up: say the blocks it goes up"));
    assert!(at(three(), ["block: 1", "West", "blocks 1 to 3"]).contains("name dumps and strips in dump, not a block"));
    assert!(at(three(), ["", "West", "blocks 1 to 9"]).contains("the dump has no Block 9"));
    let short = at(dump(&["1"], 2, 4, 3), ["", "West", "blocks 1 to 2"]);
    assert!(short.contains("it goes up 2 lifts and the dump has 3: end it at Block 3"), "{short}");
    let flat = at(crate::dumps_cases::dumps(&[("1", "1", ROOM, 0.0), ("1", "2", ROOM, 10.0)]), ["", "West", "blocks 1 to 3"]);
    assert!(flat.contains("needs a strip, a block and a lift level, in that order. It has Strip › Lift"), "{flat}");
    let mut both = ramped(10_000.0, three(), &[]);
    both.releases = vec![["", "strip: 1", "", "", "", ""]];
    both.ramps = vec![["", "West", "blocks 1 to 3"]];
    both.same_row = true;
    assert!(refused(&both).contains("put its after on a row of its own"), "{}", refused(&both));
    // Its lifts the other way up from its solids.
    let mut over = ramped(10_000.0, three(), &[["", "West", "blocks 1 to 3"]]);
    let mut g = ground(2, 3, &[10.0; 3]);
    g.leaves.chunks_mut(3).for_each(<[_]>::reverse);
    over.dump_strips = Some(Arc::new(g));
    let said = refused(&over);
    assert!(said.contains("the table fills 1 before 2, and its solids have it on top") && said.contains("in order, bottom up"), "{said}");
}
