//! The dependencies plan's worked cases (D1), each with a known answer worked out by hand. Every case is round the clock
//! from 1 January 2027, so a clock hour is an operating hour and day n runs from 24(n-1) h to 24n h.

use zd_core::{ColumnValues, Table, TableColumn, TableLevel};

use crate::assign::Assign;
use crate::calendar::Timeline;
use crate::calendar::tests::day;
use crate::deps::{Rule, rules_from_table};
use crate::inputs::tests::{table, text};
use crate::inputs::{Fleet, Process};
use crate::periods::{event_log, why_words};
use crate::sequence::tests::round_the_clock;
use crate::sequence::{Event, sequence};
use crate::tasks::tests::{find, strip_table, waits};
use crate::tasks::{Plan, plan_tasks_with};

/// `strips` strips of `blocks` blocks, each of the `seams`, every leaf 100 m drilled, 1,000 kg charged, one shot and
/// 10,000 BCM dug; a `Shot` field (blast group) of `per_shot` blocks a shot, and a `Group` field of `per_group`.
fn drill_and_blast_table(strips: usize, blocks: usize, seams: &[&str], per_shot: usize, per_group: usize) -> Table {
    let (mut s, mut b, mut seam, mut shot, mut group) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 1..=strips {
        for j in 1..=blocks {
            for k in seams {
                s.push(Some(i.to_string()));
                b.push(Some(format!("B{j}")));
                seam.push(Some(k.to_string()));
                shot.push(Some(format!("S{}", (j - 1) / per_shot + 1)));
                group.push(Some(format!("G{}", (j - 1) / per_group + 1)));
            }
        }
    }
    let n = s.len();
    let mut t = Table {
        columns: vec![
            TableColumn::text("Strip", s),
            TableColumn::text("Block", b),
            TableColumn::text("Seam", seam),
            TableColumn::text("Shot", shot),
            TableColumn::text("Group", group),
            TableColumn::number("Drill\\metres", "m", vec![Some(100.0); n]),
            TableColumn::number("Charge\\kg", "kg", vec![Some(1_000.0); n]),
            TableColumn::number("Blast\\shots", "", vec![Some(1.0); n]),
            TableColumn::number("Waste\\volume", "m³", vec![Some(10_000.0); n]),
        ],
        ..Table::default()
    };
    t.levels = vec![TableLevel::new("Strip"), TableLevel::new("Block"), TableLevel::fixed("Seam", seams)];
    t
}

/// Drill, charge, blast and dig, in that order; dig the one digging process.
fn drill_and_blast(by_unit: bool) -> Vec<Process> {
    let mut p = vec![
        Process::new("Drill", "Drill\\metres", 1.0, false),
        Process::new("Charge", "Charge\\kg", 2.0, false),
        Process::new("Blast", "Blast\\shots", 3.0, false),
        Process::new("Dig", "Waste\\volume", 4.0, true),
    ];
    for x in p.iter_mut().take(3) {
        x.by_blast_unit = by_unit;
    }
    p
}

/// A dependencies table from its columns, as a planner types it.
fn rules(columns: &[(&str, &[&str])]) -> Vec<Rule> {
    rules_from_table(&table(columns.iter().map(|(name, words)| text(name, words)).collect())).unwrap()
}

/// The schedule, everything done, round the clock from 1 January 2027.
fn schedule(t: &Table, plan: &Plan, fleet: &Fleet) -> Vec<Event> {
    let assign = Assign::new(t, plan, fleet).unwrap();
    let s = sequence(plan, fleet, &assign, &round_the_clock(fleet), &Timeline { start: day(2027, 1, 1) });
    assert!(s.undone.is_empty(), "{} tasks undone", s.undone.len());
    s.events
}

fn event<'a>(plan: &Plan, events: &'a [Event], words: &str) -> &'a Event {
    events.iter().find(|e| plan.task_words(e.task) == words).unwrap_or_else(|| panic!("no event {words}"))
}

/// Drilling 2 days, charging 1, a 1-hour blast, then the dig 2 days after the blast: two process order rows, the
/// second with the lag. Drill 0–48 h, charge 48–72 h, blast 72–73 h, dig from 121 h: 1 am on day 6.
#[test]
fn the_dig_waits_two_days_after_the_blast_and_starts_on_day_6() {
    let t = drill_and_blast_table(1, 1, &["U"], 1, 1);
    let deps = rules(&[("rule", &["process order", "process order"]), ("processes", &["Drill, Charge, Blast", "Blast, Dig"]), ("lag", &["", "2 days"])]);
    let plan = plan_tasks_with(&t, &drill_and_blast(false), &deps).unwrap();
    let fleet = Fleet::simple("", &[("DR1", 0, 100.0 / 48.0), ("CH1", 1, 1_000.0 / 24.0), ("SF1", 2, 1.0), ("EX1", 3, 1_000.0)]);
    let events = schedule(&t, &plan, &fleet);
    let at: Vec<(f64, f64)> = events.iter().map(|e| (e.start, e.finish)).collect();
    assert_eq!(at, [(0.0, 48.0), (48.0, 72.0), (72.0, 73.0), (121.0, 131.0)]);
    let line = Timeline { start: day(2027, 1, 1) };
    assert_eq!(line.at(121.0).date(), day(2027, 1, 6), "day 6");
    assert_eq!(why_words(&plan, &line, &events[3]), "2 days after Blast on 1 › B1 › U (process order, row 2)");
    assert_eq!(plan.links_said(), "3 links: 2 process order, row 1, 1 process order, row 2");
}

/// Two blocks blasted at once: the blast group `Shot` puts B1 and B2 in S1, B3 and B4 in S2. Drill, charge and blast
/// are a task a shot, their quantities summed; each block's dig waits for its shot's blast.
#[test]
fn a_blast_group_of_two_blocks_is_drilled_charged_and_blasted_as_one() {
    let t = drill_and_blast_table(1, 4, &["U"], 2, 4);
    let deps = rules(&[("rule", &["process order", "along the strip", "blast unit"]), ("group", &["", "", "Shot"])]);
    let plan = plan_tasks_with(&t, &drill_and_blast(true), &deps).unwrap();
    assert_eq!(plan.tasks.len(), 2 * 3 + 4, "drill, charge and blast a shot; dig a block");
    let drill = find(&plan, "Drill on 1 › B1+B2 › U");
    assert_eq!(plan.tasks[drill].quantity, 200.0);
    assert_eq!(plan.tasks[drill].parts.len(), 2);
    assert_eq!(waits(&plan, find(&plan, "Dig on 1 › B2 › U")), ["Blast on 1 › B1+B2 › U", "Dig on 1 › B1 › U"]);
    assert_eq!(waits(&plan, find(&plan, "Dig on 1 › B3 › U")), ["Dig on 1 › B2 › U", "Blast on 1 › B3+B4 › U"]);
    assert_eq!(plan.links_said(), "11 links: 8 process order, 3 along the strip, 2 blast units");

    // The event log says the shot's blocks, and by leaf each block gets its share of the shot's metres.
    let fleet = Fleet::simple("", &[("DR1", 0, 100.0), ("CH1", 1, 1_000.0), ("SF1", 2, 1.0), ("EX1", 3, 1_000.0)]);
    let events = schedule(&t, &plan, &fleet);
    let log = event_log(&plan, &fleet, &events, &Timeline { start: day(2027, 1, 1) });
    let ColumnValues::Text(blocks) = &log.column("Block").unwrap().values else { panic!("words") };
    assert_eq!(blocks[0].as_deref(), Some("B1+B2"));
    let leaves = crate::periods::leaf_table(&plan, &events, &Timeline { start: day(2027, 1, 1) });
    assert_eq!(leaves.rows(), 4);
    let ColumnValues::Number(drilled) = &leaves.column("Done\\Drill").unwrap().values else { panic!("numbers") };
    assert_eq!(drilled, &[Some(100.0); 4]);
}

/// Two seams, each its own blast horizon (no horizon field: each place in the stack its own). Down the stack, the lower
/// horizon's drilling waits for the upper's dig: U is drilled, charged, blasted and dug (10 + 1 + 1 + 10 h) before L is
/// drilled from 22 h.
#[test]
fn the_lower_horizon_is_drilled_when_the_upper_is_dug() {
    let t = drill_and_blast_table(1, 1, &["U", "L"], 1, 1);
    let deps = rules(&[("rule", &["process order", "down the stack", "blast unit"])]);
    let plan = plan_tasks_with(&t, &drill_and_blast(true), &deps).unwrap();
    assert_eq!(waits(&plan, find(&plan, "Drill on 1 › B1 › L")), ["Dig on 1 › B1 › U"]);
    let fleet = Fleet::simple("", &[("DR1", 0, 10.0), ("CH1", 1, 1_000.0), ("SF1", 2, 1.0), ("EX1", 3, 1_000.0)]);
    let events = schedule(&t, &plan, &fleet);
    assert_eq!(event(&plan, &events, "Dig on 1 › B1 › U").finish, 22.0);
    assert_eq!(event(&plan, &events, "Drill on 1 › B1 › L").start, 22.0);
    assert_eq!(why_words(&plan, &Timeline { start: day(2027, 1, 1) }, event(&plan, &events, "Drill on 1 › B1 › L")), "after Dig on 1 › B1 › U (down the stack)");

    // Both seams one horizon: one drill task for both, and L's dig waits for U's (the shared tasks left out).
    let mut t = t;
    t.columns.push(TableColumn::text("Horizon", vec![Some("H".into()); 2]));
    let deps = rules(&[("rule", &["process order", "down the stack", "blast unit"]), ("horizon", &["", "", "Horizon"])]);
    let plan = plan_tasks_with(&t, &drill_and_blast(true), &deps).unwrap();
    assert_eq!(plan.tasks.len(), 3 + 2);
    assert_eq!(waits(&plan, find(&plan, "Dig on 1 › B1 › L")), ["Blast on 1 › B1 › U+L", "Dig on 1 › B1 › U"]);
}

/// Shots of two blocks, the drill rig its own unit: drilling isn't along the strip, so it runs ahead, and shot 2 is
/// drilled (10–20 h) while shot 1 is charged (1 h), blasted (2 h, a shot a block) and dug (13–33 h).
#[test]
fn group_2_is_drilled_while_group_1_is_dug() {
    let t = drill_and_blast_table(1, 4, &["U"], 2, 4);
    let deps = rules(&[("rule", &["process order", "along the strip", "blast unit"]), ("group", &["", "", "Shot"])]);
    let plan = plan_tasks_with(&t, &drill_and_blast(true), &deps).unwrap();
    let fleet = Fleet::simple("", &[("DR1", 0, 20.0), ("CH1", 1, 2_000.0), ("SF1", 2, 1.0), ("EX1", 3, 1_000.0)]);
    let events = schedule(&t, &plan, &fleet);
    let drill_2 = event(&plan, &events, "Drill on 1 › B3+B4 › U");
    assert_eq!((drill_2.start, drill_2.finish), (10.0, 20.0));
    assert_eq!((event(&plan, &events, "Dig on 1 › B1 › U").start, event(&plan, &events, "Dig on 1 › B2 › U").finish), (13.0, 33.0));
}

/// Ten blocks in two groups of five, the strip mined `n to 1`: blocks 6 to 10 are dug first, B10 to B6, then B5 to B1.
#[test]
fn n_to_1_digs_blocks_6_to_10_first() {
    let t = drill_and_blast_table(1, 10, &["U"], 1, 5);
    let deps = rules(&[("rule", &["process order", "along the strip"]), ("group", &["", "Group"]), ("order", &["", "n to 1"])]);
    let processes = &drill_and_blast(false)[3..];
    let plan = plan_tasks_with(&t, processes, &deps).unwrap();
    let fleet = Fleet::simple("", &[("EX1", 0, 1_000.0)]);
    let events = schedule(&t, &plan, &fleet);
    let blocks: Vec<String> = events.iter().map(|e| plan.words[plan.tasks[e.task].row][1].clone()).collect();
    assert_eq!(blocks, ["B10", "B9", "B8", "B7", "B6", "B5", "B4", "B3", "B2", "B1"]);
    // Blocks in a group in any order keep only group after group: the free unit takes the table's order inside each.
    let deps = rules(&[("rule", &["along the strip"]), ("group", &["Group"]), ("order", &["n to 1"]), ("within", &["any"])]);
    let plan = plan_tasks_with(&t, processes, &deps).unwrap();
    let events = schedule(&t, &plan, &fleet);
    let blocks: Vec<String> = events.iter().map(|e| plan.words[plan.tasks[e.task].row][1].clone()).collect();
    assert_eq!(blocks, ["B6", "B7", "B8", "B9", "B10", "B1", "B2", "B3", "B4", "B5"]);
    assert_eq!(plan.links_said(), "25 links: 25 along the strip", "every block of group 1 waits for every block of group 2");
}

/// B2 held until 10 January: the excavator digs B1 (0–10 h) and waits, B2 from 216 h, B3 after it.
#[test]
fn a_hold_keeps_a_block_until_its_day() {
    let t = strip_table(1, 3);
    let processes = &crate::tasks::tests::dig_processes()[..1];
    let deps = rules(&[("rule", &["along the strip", "hold"]), ("where", &["", "block: B2"]), ("until", &["", "2027-01-10"])]);
    let plan = plan_tasks_with(&t, processes, &deps).unwrap();
    let fleet = Fleet::simple("", &[("EX1", 0, 1_000.0)]);
    let events = schedule(&t, &plan, &fleet);
    let b2u = event(&plan, &events, "Waste dig on 1 › B2 › U");
    assert_eq!(b2u.start, 216.0);
    assert_eq!(why_words(&plan, &Timeline { start: day(2027, 1, 1) }, b2u), "held to 2027-01-10 00:00 (hold)");
    assert_eq!(event(&plan, &events, "Waste dig on 1 › B3 › U").start, 236.0, "after B2 U and B2 L");
    assert_eq!(plan.links_said(), "4 links: 4 along the strip, 2 tasks held (hold)");
}

/// A link by hand: strip 1's B1 waits for strip 2's B3, both leaves, coal last. Two strips of three blocks, the three
/// rules on; the link's first tasks wait for its last.
#[test]
fn a_link_by_hand_holds_one_block_for_another() {
    let t = strip_table(2, 3);
    let deps = rules(&[
        ("rule", &["process order", "down the stack", "along the strip", "link"]),
        ("from", &["", "", "", "strip: 2; block: B3"]),
        ("to", &["", "", "", "strip: 1; block: B1"]),
    ]);
    let plan = plan_tasks_with(&t, &crate::tasks::tests::dig_processes(), &deps).unwrap();
    // Each of B1's leaves' first task (its waste) waits for each of B3's leaves' last (its coal).
    let w = waits(&plan, find(&plan, "Waste dig on 1 › B1 › U"));
    assert_eq!(w, ["Coal dig on 2 › B3 › U", "Coal dig on 2 › B3 › L"]);
    assert_eq!(plan.links[3], 4);
    let fleet = crate::sequence::tests::excavator_and_loader();
    let events = schedule(&t, &plan, &fleet);
    let b3l = event(&plan, &events, "Coal dig on 2 › B3 › L").finish;
    assert!(event(&plan, &events, "Waste dig on 1 › B1 › U").start >= b3l);
}

/// Across strips at L: strip 2's B1 starts when strip 1's B1 is dug to the L seam (its coal), and not before.
#[test]
fn across_strips_a_block_waits_for_the_one_on_the_strip_before() {
    let t = strip_table(2, 3);
    let deps = rules(&[("rule", &["process order", "down the stack", "along the strip", "across strips"]), ("at", &["", "", "", "L"])]);
    let plan = plan_tasks_with(&t, &crate::tasks::tests::dig_processes(), &deps).unwrap();
    assert_eq!(waits(&plan, find(&plan, "Waste dig on 2 › B1 › U")), ["Coal dig on 1 › B1 › L"]);
    assert_eq!(plan.links[3], 3, "a link a block on strip 2");
    // At U, the block waits for strip 1's U coal only.
    let deps = rules(&[("rule", &["across strips"]), ("at", &["U"])]);
    let plan = plan_tasks_with(&t, &crate::tasks::tests::dig_processes(), &deps).unwrap();
    assert_eq!(waits(&plan, find(&plan, "Waste dig on 2 › B2 › U")), ["Coal dig on 1 › B2 › U"]);
    let fleet = crate::sequence::tests::excavator_and_loader();
    let events = schedule(&t, &plan, &fleet);
    assert!(event(&plan, &events, "Waste dig on 2 › B2 › U").start >= event(&plan, &events, "Coal dig on 1 › B2 › U").finish);
}

/// Seams set both ways, down the stack U before L and a link L before U, is a loop: refused before a run, naming both
/// rules.
#[test]
fn a_seam_order_set_both_ways_is_refused() {
    let t = strip_table(1, 1);
    let deps = rules(&[("rule", &["process order", "down the stack", "link"]), ("from", &["", "", "seam: L"]), ("to", &["", "", "seam: U"])]);
    let e = plan_tasks_with(&t, &crate::tasks::tests::dig_processes(), &deps).unwrap_err();
    assert!(e.starts_with("dependencies make a loop"), "{e}");
    assert!(e.contains("(down the stack)") && e.contains("(link)") && e.ends_with("Switch off or change one of down the stack, link, process order."), "{e}");
    // A process by blast unit with no blast unit rule, and a field the table hasn't, are refused naming the row.
    let e = plan_tasks_with(&drill_and_blast_table(1, 1, &["U"], 1, 1), &drill_and_blast(true), &rules(&[("rule", &["process order"])])).unwrap_err();
    assert_eq!(e, "dependencies: Drill, Charge, Blast are done by blast unit, but no blast unit rule is on");
    let e = plan_tasks_with(&t, &crate::tasks::tests::dig_processes(), &rules(&[("rule", &["along the strip"]), ("group", &["Panel"])])).unwrap_err();
    assert_eq!(e, "dependencies row 1: the group field Panel isn't in the table");
}

/// Along the strip at 50 % done: three excavators, B2 starts when B1 is half dug, 5 h in.
#[test]
fn a_share_lag_starts_the_next_block_half_way_through() {
    let t = strip_table(1, 2);
    let processes = &crate::tasks::tests::dig_processes()[..1];
    let deps = rules(&[("rule", &["along the strip"]), ("lag", &["50 %"])]);
    let plan = plan_tasks_with(&t, processes, &deps).unwrap();
    let fleet = Fleet::simple("", &[("EX1", 0, 1_000.0), ("EX2", 0, 1_000.0), ("EX3", 0, 1_000.0)]);
    let events = schedule(&t, &plan, &fleet);
    let b2u = event(&plan, &events, "Waste dig on 1 › B2 › U");
    assert_eq!(b2u.start, 5.0);
    assert_eq!(why_words(&plan, &Timeline { start: day(2027, 1, 1) }, b2u), "with Waste dig on 1 › B1 › U 50 % done (along the strip)");
}

/// The large mine's size (140,000 blocks): 140 strips of 1,000 blocks, two seams, shots of five blocks, groups of ten
/// along the strip, across strips at L. Run in release with `--ignored --nocapture`; printed: tasks, links, the time to
/// link them and to schedule them.
#[test]
#[ignore]
fn timing_the_large_mine_s_size() {
    let t = drill_and_blast_table(140, 1_000, &["U", "L"], 5, 10);
    let deps = rules(&[
        ("rule", &["process order", "down the stack", "along the strip", "across strips", "blast unit"]),
        ("group", &["", "", "Group", "Group", "Shot"]),
        ("at", &["", "", "", "L", ""]),
    ]);
    let started = std::time::Instant::now();
    let plan = plan_tasks_with(&t, &drill_and_blast(true), &deps).unwrap();
    let linked = started.elapsed().as_secs_f64() * 1000.0;
    let fleet = Fleet::simple("", &[("DR1", 0, 50.0), ("DR2", 0, 50.0), ("CH1", 1, 5_000.0), ("SF1", 2, 2.0), ("EX1", 3, 2_000.0), ("EX2", 3, 2_000.0), ("EX3", 3, 2_000.0)]);
    let assign = Assign::new(&t, &plan, &fleet).unwrap();
    let started = std::time::Instant::now();
    let s = sequence(&plan, &fleet, &assign, &round_the_clock(&fleet), &Timeline { start: day(2027, 1, 1) });
    let scheduled = started.elapsed().as_secs_f64() * 1000.0;
    assert!(s.undone.is_empty());
    println!("{} leaves, {} tasks; {}; linked in {linked:.0} ms, scheduled in {scheduled:.0} ms", t.rows(), plan.tasks.len(), plan.links_said());
}
