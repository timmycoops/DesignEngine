//! The groups plan's worked cases (0122, D2a), each with a known answer worked out by hand. The tables are
//! [`strip_table`]'s: strips 1 to n of blocks B1 to Bm, seams U over L. In plan, block j of strip i is the square
//! x from 100(j-1) to 100j, y from 50(i-1) to 50i, so its centre is (100j - 50, 50i - 25).

use zd_core::{Table, TableColumn};

use crate::deps::{Rule, rules_from_table};
use crate::groups::{GroupRow, Groups, PlanString, Places, group_rows_from_table, work_out};
use crate::inputs::tests::{table, text};
use crate::tasks::tests::{dig_processes, find, strip_table, waits};
use crate::tasks::{Plan, plan_tasks_grouped};

/// A Groups table from its columns, as a planner types it.
fn group_rows(columns: &[(&str, &[&str])]) -> Vec<GroupRow> {
    group_rows_from_table(&table(columns.iter().map(|(name, words)| text(name, words)).collect())).unwrap()
}

fn refused(columns: &[(&str, &[&str])], t: &Table, places: &Places) -> String {
    let rows = group_rows_from_table(&table(columns.iter().map(|(name, words)| text(name, words)).collect())).unwrap();
    work_out(t, &rows, places).map(|_| ()).unwrap_err()
}

fn rules(columns: &[(&str, &[&str])]) -> Vec<Rule> {
    rules_from_table(&table(columns.iter().map(|(name, words)| text(name, words)).collect())).unwrap()
}

/// Each leaf of a strip_table on the grid in plan: block j of strip i the square x 100(j-1)..100j, y 50(i-1)..50i.
fn places(t: &Table) -> Places {
    let (s, b) = (&t.columns[0], &t.columns[1]);
    let word = |c: &TableColumn, r: usize| match &c.values {
        zd_core::ColumnValues::Text(v) => v[r].clone().unwrap(),
        _ => unreachable!(),
    };
    let extents = (0..t.rows())
        .map(|r| {
            let i: f64 = word(s, r).parse().unwrap();
            let j: f64 = word(b, r)[1..].parse().unwrap();
            Some([100.0 * (j - 1.0), 50.0 * (i - 1.0), 100.0 * j, 50.0 * i])
        })
        .collect();
    Places { extents, strings: Vec::new() }
}

fn string(name: &str, closed: bool, points: &[[f64; 2]]) -> PlanString {
    PlanString { name: name.into(), layer: "Design".into(), closed, points: points.to_vec() }
}

/// A grouping's group on each block of a strip, at its U leaf, in block order: `["B1-B5", …]`, a word a block.
fn along(t: &Table, g: &Groups, grouping: &str, strip: usize, seam: &str) -> Vec<String> {
    let grouping = g.named(grouping).unwrap();
    let words = t.level_words();
    (0..t.rows()).filter(|&r| words[0][r] == strip.to_string() && words[2][r] == seam).map(|r| grouping.words[r].clone()).collect()
}

/// The groups along a strip, each once, in block order.
fn groups_along(t: &Table, g: &Groups, grouping: &str, strip: usize, seam: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in along(t, g, grouping, strip, seam) {
        if out.last() != Some(&w) {
            out.push(w);
        }
    }
    out
}

#[test]
fn north_and_south_by_a_range_and_by_a_polygon_are_the_same_groups() {
    let t = strip_table(30, 4);
    let p = places(&t);
    let by_range = work_out(&t, &group_rows(&[("grouping", &["Area", "Area"]), ("group", &["North", "South"]), ("how", &["range", "range"]), ("value", &["strip: 1-12", ""])]), &p).unwrap();
    // Strips 1 to 12 have centres y 25 to 575; strip 13's is 625.
    let mut p2 = p.clone();
    p2.strings.push(string("Pit A north", true, &[[-10.0, -10.0], [410.0, -10.0], [410.0, 600.0], [-10.0, 600.0]]));
    let by_polygon = work_out(&t, &group_rows(&[("grouping", &["Area", "Area"]), ("group", &["North", "South"]), ("how", &["inside", "range"]), ("value", &["Pit A north", ""])]), &p2).unwrap();
    let area = by_range.named("Area").unwrap();
    assert_eq!(area.words, by_polygon.named("Area").unwrap().words);
    assert_eq!(area.words.iter().filter(|w| *w == "North").count(), 12 * 4 * 2, "12 strips × 4 blocks × 2 seams");
    assert_eq!(area.from[0], Some(1));
    assert_eq!(by_polygon.named("Area").unwrap().from.last().copied().flatten(), Some(2), "strip 30 falls to the second row");
    assert_eq!(by_range.said(&t), "Area: 2 groups on 240 leaves");
}

#[test]
fn every_five_on_twenty_three_blocks_gives_five_five_five_five_three() {
    let t = strip_table(2, 23);
    let g = work_out(&t, &group_rows(&[("grouping", &["Mining group"]), ("how", &["every"]), ("value", &["5"])]), &Places::default()).unwrap();
    assert_eq!(groups_along(&t, &g, "Mining group", 1, "U"), ["B1-B5", "B6-B10", "B11-B15", "B16-B20", "B21-B23"]);
    assert_eq!(along(&t, &g, "Mining group", 2, "L")[20..], ["B21-B23", "B21-B23", "B21-B23"], "starting again on each strip, both seams");
    // Five groups a strip, counted a strip: 10 on 92 leaves.
    assert_eq!(g.said(&t), "Mining group: 10 groups on 92 leaves");
}

#[test]
fn groups_of_five_on_u_and_three_on_l() {
    let t = strip_table(1, 10);
    let g = work_out(&t, &group_rows(&[("grouping", &["Mining group", "Mining group"]), ("how", &["every", "every"]), ("value", &["5", "3"]), ("where", &["seam: U", "seam: L"])]), &Places::default()).unwrap();
    assert_eq!(groups_along(&t, &g, "Mining group", 1, "U"), ["B1-B5", "B6-B10"]);
    assert_eq!(groups_along(&t, &g, "Mining group", 1, "L"), ["B1-B3", "B4-B6", "B7-B9", "B10"]);
}

#[test]
fn a_group_already_made_breaks_the_run_and_it_starts_again_after() {
    let t = strip_table(1, 23);
    let g = work_out(
        &t,
        &group_rows(&[("grouping", &["Mining group", "Mining group"]), ("group", &["Ramp", ""]), ("how", &["range", "every"]), ("value", &["block: B4-B9", "5"])]),
        &Places::default(),
    )
    .unwrap();
    assert_eq!(groups_along(&t, &g, "Mining group", 1, "U"), ["B1-B3", "Ramp", "B10-B14", "B15-B19", "B20-B23"]);
}

#[test]
fn a_strip_crossing_from_north_to_south_starts_again_at_the_line() {
    // North is B1 to B7 of each strip, groups of 5 there and 3 in the south.
    let t = strip_table(1, 16);
    let g = work_out(
        &t,
        &group_rows(&[
            ("grouping", &["Area", "Area", "Mining group", "Mining group"]),
            ("group", &["North", "South", "", ""]),
            ("how", &["range", "range", "every", "every"]),
            ("value", &["block: B1-B7", "", "5", "3"]),
            ("where", &["", "", "Area: North", "Area: South"]),
        ]),
        &Places::default(),
    )
    .unwrap();
    assert_eq!(groups_along(&t, &g, "Mining group", 1, "U"), ["B1-B5", "B6-B7", "B8-B10", "B11-B13", "B14-B16"]);
}

#[test]
fn a_split_line_between_b7_and_b8_ends_a_group_there() {
    let t = strip_table(2, 12);
    let mut p = places(&t);
    // Centres are at x 650 (B7) and 750 (B8): a line at x 700 across both strips, and one at x 1000 across strip 2 only.
    p.strings.push(string("Split 1", false, &[[700.0, -20.0], [700.0, 120.0]]));
    p.strings.push(string("Split 2", false, &[[1000.0, 60.0], [1000.0, 120.0]]));
    let g = work_out(&t, &group_rows(&[("grouping", &["Dig group"]), ("how", &["split lines"]), ("value", &["Split 1, Split 2"])]), &p).unwrap();
    assert_eq!(groups_along(&t, &g, "Dig group", 1, "U"), ["B1-B7", "B8-B12"]);
    assert_eq!(groups_along(&t, &g, "Dig group", 2, "L"), ["B1-B7", "B8-B10", "B11-B12"]);
    // A layer's name gives its strings.
    let by_layer = work_out(&t, &group_rows(&[("grouping", &["Dig group"]), ("how", &["split lines"]), ("value", &["Design"])]), &p).unwrap();
    assert_eq!(by_layer.named("Dig group").unwrap().words, g.named("Dig group").unwrap().words);
}

#[test]
fn length_adds_blocks_until_it_reaches_the_value() {
    let mut t = strip_table(1, 8);
    // Each block 40 m along the strip: 40 + 40 + 40 = 120 reaches 100 on the third.
    t.columns.push(TableColumn::number("Length", "m", vec![Some(40.0); t.rows()]));
    let g = work_out(&t, &group_rows(&[("grouping", &["Mining group"]), ("how", &["length"]), ("value", &["Length: 100"])]), &Places::default()).unwrap();
    assert_eq!(groups_along(&t, &g, "Mining group", 1, "U"), ["B1-B3", "B4-B6", "B7-B8"]);
}

#[test]
fn a_field_gives_each_leaf_its_word_and_a_leaf_no_row_fits_keeps_its_block() {
    let mut t = strip_table(1, 4);
    t.columns.push(text("Panel", &["P1", "P1", "P1", "P1", "", "", "P2", "P2"]));
    let g = work_out(&t, &group_rows(&[("grouping", &["Campaign"]), ("how", &["field"]), ("value", &["Panel"])]), &Places::default()).unwrap();
    assert_eq!(along(&t, &g, "Campaign", 1, "U"), ["P1", "P1", "B3", "P2"]);
    assert_eq!(g.said(&t), "Campaign: 2 groups on 6 leaves, 2 left to their block");
}

#[test]
fn a_groups_row_refuses_naming_itself() {
    let t = strip_table(1, 4);
    let none = Places::default();
    assert_eq!(refused(&[("grouping", &["Seam"]), ("group", &["All"]), ("how", &["range"])], &t, &none), "groups row 1: Seam is a field of the table already; name the grouping something else");
    assert_eq!(
        refused(&[("grouping", &["Mining group", "Area"]), ("group", &["", "North"]), ("how", &["every", "range"]), ("value", &["5", ""]), ("where", &["Area: North", ""])], &t, &none),
        "groups row 1: it filters on Area, which is made by its own rows or rows below; move Area's rows above it"
    );
    assert_eq!(refused(&[("grouping", &["Area"]), ("group", &["North"]), ("how", &["inside"]), ("value", &["Pit A north"])], &t, &none), "groups row 1: no string or layer named \"Pit A north\" to be inside");
    assert_eq!(refused(&[("grouping", &["Area"]), ("group", &["North"]), ("how", &["inside"]), ("value", &["Pit A north"])], &t, &Places { extents: vec![None; 8], strings: vec![string("Pit A north", true, &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]])] }), "groups row 1: 4 blocks have no solid to place them by in plan, B1 the first");
    let rows = group_rows_from_table(&table(vec![text("grouping", &["Mining group"]), text("how", &["every"]), text("value", &["0"])])).unwrap_err();
    assert_eq!(rows, "groups row 1: every needs a whole number of blocks of 1 or more in value, or a parameter's column like Area settings › n, not \"0\"");
    let rows = group_rows_from_table(&table(vec![text("grouping", &["Area"]), text("how", &["range"]), text("value", &["strip: 1"])])).unwrap_err();
    assert_eq!(rows, "groups row 1: name the group its range makes");
}

/// Pit A in small: strips 1 to 4 of 6 blocks, North strips 1 and 2, South 3 and 4; mining groups of 3 along the strip.
fn pit_a() -> (Table, Groups) {
    let t = strip_table(4, 6);
    let g = work_out(
        &t,
        &group_rows(&[
            ("grouping", &["Area", "Area", "Mining group"]),
            ("group", &["North", "South", ""]),
            ("how", &["range", "range", "every"]),
            ("value", &["strip: 1-2", "", "3"]),
        ]),
        &Places::default(),
    )
    .unwrap();
    (t, g)
}

fn plan(t: &Table, g: &Groups, deps: &[(&str, &[&str])]) -> Plan {
    plan_tasks_grouped(t, &dig_processes(), &rules(deps), g).unwrap()
}

#[test]
fn across_strips_within_area_links_north_to_north_and_south_to_south() {
    let (t, g) = pit_a();
    let p = plan(&t, &g, &[("rule", &["process order", "down the stack", "across strips"]), ("group", &["", "", "Mining group"]), ("within", &["", "", "Area"])]);
    // A group's top leaves (U) wait for the matching group on the strip before, dug to its bottom (L): strip 2's B1-B3 on
    // strip 1's, by place; strip 3 is South's first, so it waits on nothing across.
    assert_eq!(waits(&p, find(&p, "Waste dig on 2 › B2 › U")), ["Coal dig on 1 › B1 › L", "Coal dig on 1 › B2 › L", "Coal dig on 1 › B3 › L"]);
    assert!(waits(&p, find(&p, "Waste dig on 3 › B2 › U")).is_empty());
    assert_eq!(waits(&p, find(&p, "Waste dig on 4 › B5 › U")), ["Coal dig on 3 › B4 › L", "Coal dig on 3 › B5 › L", "Coal dig on 3 › B6 › L"]);
    // By hand: 2 pairs of strips × 2 groups × 3 waiting blocks × 3 held blocks = 36 across.
    assert_eq!(p.links_said(), "108 links: 48 process order, 24 down the stack, 36 across strips");
    // Without within, strip 3 waits on strip 2.
    let p = plan(&t, &g, &[("rule", &["across strips"]), ("group", &["Mining group"])]);
    assert_eq!(waits(&p, find(&p, "Waste dig on 3 › B2 › U")).len(), 3);
}

#[test]
fn made_groups_match_across_strips_by_their_place_not_their_name() {
    // Strip 1 in threes (B1-B3, B4-B6), strip 2 in twos (B1-B2, B3-B4, B5-B6): no name in common.
    let t = strip_table(2, 6);
    let g = work_out(&t, &group_rows(&[("grouping", &["Mining group", "Mining group"]), ("how", &["every", "every"]), ("value", &["3", "2"]), ("where", &["strip: 1", "strip: 2"])]), &Places::default()).unwrap();
    let p = plan(&t, &g, &[("rule", &["across strips"]), ("group", &["Mining group"]), ("at", &["U"]), ("processes", &["Waste dig"])]);
    assert_eq!(waits(&p, find(&p, "Waste dig on 2 › B1 › U")), ["Waste dig on 1 › B1 › U", "Waste dig on 1 › B2 › U", "Waste dig on 1 › B3 › U"]);
    assert_eq!(waits(&p, find(&p, "Waste dig on 2 › B3 › U")), ["Waste dig on 1 › B4 › U", "Waste dig on 1 › B5 › U", "Waste dig on 1 › B6 › U"]);
    // Strip 1 has no third group: the nearest, its second, stands for it (0134).
    assert_eq!(waits(&p, find(&p, "Waste dig on 2 › B5 › U")), ["Waste dig on 1 › B4 › U", "Waste dig on 1 › B5 › U", "Waste dig on 1 › B6 › U"]);
    assert_eq!(p.gaps[0].groups, 1);
    assert_eq!(p.needed_said(), " 1 time a strip hadn't the group on across strips: the nearest stands for it.");
}

#[test]
fn along_the_strip_by_mining_group_and_a_link_from_north_to_south() {
    let (t, g) = pit_a();
    let p = plan(
        &t,
        &g,
        &[("rule", &["along the strip", "link"]), ("group", &["Mining group", ""]), ("within", &["any", ""]), ("processes", &["Waste dig", "Waste dig"]), ("from", &["", "Area: North; seam: U"]), ("to", &["", "Area: South; strip: 3; block: B1; seam: U"]), ("lag", &["", "30 days"])],
    );
    // Groups in any order within: B4-B6 waits for every block of B1-B3.
    assert_eq!(waits(&p, find(&p, "Waste dig on 1 › B5 › L")), ["Waste dig on 1 › B1 › L", "Waste dig on 1 › B2 › L", "Waste dig on 1 › B3 › L"]);
    // The link: strip 3's B1 U waits for every North U leaf's waste, 30 days after.
    let t3 = find(&p, "Waste dig on 3 › B1 › U");
    assert_eq!(waits(&p, t3).len(), 12);
    assert_eq!(p.tasks[t3].waits_on[0].lag, crate::deps::Lag::Hours(720.0));
}

#[test]
fn a_named_group_in_the_middle_of_a_strip_keeps_its_place_unless_ordered() {
    let t = strip_table(1, 9);
    let rows = |order: &'static str| group_rows(&[("grouping", &["Mining group", "Mining group"]), ("group", &["Ramp", ""]), ("how", &["range", "every"]), ("value", &["block: B4-B6", "3"]), ("order", &[order, ""])]);
    let deps: &[(&str, &[&str])] = &[("rule", &["along the strip"]), ("group", &["Mining group"]), ("processes", &["Waste dig"])];
    let g = work_out(&t, &rows(""), &Places::default()).unwrap();
    let p = plan(&t, &g, deps);
    assert_eq!(waits(&p, find(&p, "Waste dig on 1 › B4 › U")), ["Waste dig on 1 › B3 › U"], "the ramp after B1-B3, by block order");
    // Ordered first, the ramp is dug before B1.
    let g = work_out(&t, &rows("1"), &Places::default()).unwrap();
    let p = plan(&t, &g, deps);
    assert!(waits(&p, find(&p, "Waste dig on 1 › B4 › U")).is_empty());
    assert_eq!(waits(&p, find(&p, "Waste dig on 1 › B1 › U")), ["Waste dig on 1 › B6 › U"]);
}

/// The large mine's size: 160 strips of 700 blocks, two seams, 448,000 tasks; North and South by strips, mining groups
/// of 5 in the north and 3 in the south, blast groups of 2. Run in release with `--ignored --nocapture`; printed: the
/// time to work out the groups, and to link the tasks by them.
#[test]
#[ignore]
fn timing_groups_at_the_large_mine_s_size() {
    let t = strip_table(160, 700);
    let rows = group_rows(&[
        ("grouping", &["Area", "Area", "Mining group", "Mining group", "Blast group"]),
        ("group", &["North", "South", "", "", ""]),
        ("how", &["range", "range", "every", "every", "every"]),
        ("value", &["strip: 1-80", "", "5", "3", "2"]),
        ("where", &["", "", "Area: North", "Area: South", ""]),
    ]);
    let started = std::time::Instant::now();
    let g = work_out(&t, &rows, &Places::default()).unwrap();
    let grouped = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    let p = plan(&t, &g, &[("rule", &["process order", "down the stack", "along the strip", "across strips"]), ("group", &["", "", "Mining group", "Mining group"]), ("within", &["", "", "", "Area"]), ("at", &["", "", "", "L"])]);
    let linked = started.elapsed().as_secs_f64() * 1000.0;
    println!("{} leaves, {} tasks; {}; groups in {grouped:.0} ms, linked in {linked:.0} ms", t.rows(), p.tasks.len(), g.said(&t), );
}
