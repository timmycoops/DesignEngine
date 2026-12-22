//! The ranged parameters' worked cases (0122, D2b), each with a known answer worked out by hand: the plan's Pit A
//! example in small. Strips 1 to 4 of ten blocks (B1 to B10), seams U over L; Area North is strips 1 and 2, South 3 and
//! 4; Area settings gives North n 5, a 2 day lag and no hold, South n 3, a 4 day lag and a hold to 1 July 2027.

use std::sync::Arc;

use zd_core::{ParamValue, ParameterRow, ParameterTable, Table, ValueColumn};

use crate::deps::{Lag, Rule, rules_from_table};
use crate::groups::{GroupRow, Groups, Places, group_rows_from_table, work_out_with};
use crate::inputs::tests::{table, text};
use crate::params::Params;
use crate::tasks::tests::{dig_processes, find, strip_table, waits};
use crate::tasks::{Plan, plan_tasks_setup};

/// Area settings: a row an area, filtered on the grouping Area.
fn area_settings(north_n: f64, south_n: f64) -> ParameterTable {
    let row = |area: &str, n: f64, lag: f64, hold: Option<&str>| ParameterRow {
        when: [("Area".to_string(), area.to_string())].into(),
        values: [("n".to_string(), ParamValue::Number(n)), ("lag_days".to_string(), ParamValue::Number(lag))]
            .into_iter()
            .chain(hold.map(|h| ("hold".to_string(), ParamValue::Text(h.into()))))
            .chain([("order".to_string(), ParamValue::Number(if area == "North" { 2.0 } else { 1.0 }))])
            .collect(),
    };
    ParameterTable {
        filters: vec!["Area".into()],
        columns: vec![ValueColumn::number("n", "blocks"), ValueColumn::number("lag_days", "days"), ValueColumn::text("hold"), ValueColumn::number("order", "")],
        rows: vec![row("North", north_n, 2.0, None), row("South", south_n, 4.0, Some("2027-07-01"))],
    }
}

fn params(t: ParameterTable) -> Params {
    Params::new(vec![("Area settings".into(), Arc::new(t))])
}

fn group_rows(columns: &[(&str, &[&str])]) -> Vec<GroupRow> {
    group_rows_from_table(&table(columns.iter().map(|(name, words)| text(name, words)).collect())).unwrap()
}

fn rules(columns: &[(&str, &[&str])]) -> Vec<Rule> {
    rules_from_table(&table(columns.iter().map(|(name, words)| text(name, words)).collect())).unwrap()
}

/// The plan's Groups table: Area by strips, mining groups every Area settings › n.
fn pit_a_groups() -> Vec<GroupRow> {
    group_rows(&[
        ("grouping", &["Area", "Area", "Mining group"]),
        ("group", &["North", "South", ""]),
        ("how", &["range", "range", "every"]),
        ("value", &["strip: 1-2", "", "Area settings › n"]),
    ])
}

fn grouped(t: &Table, p: &Params) -> Groups {
    work_out_with(t, &pit_a_groups(), &Places::default(), p).unwrap()
}

/// The groups along a strip's U leaves, each once, in block order.
fn groups_along(t: &Table, g: &Groups, strip: usize) -> Vec<String> {
    let grouping = g.named("Mining group").unwrap();
    let words = t.level_words();
    let mut out: Vec<String> = Vec::new();
    for r in (0..t.rows()).filter(|&r| words[0][r] == strip.to_string() && words[2][r] == "U") {
        if out.last() != Some(&grouping.words[r]) {
            out.push(grouping.words[r].clone());
        }
    }
    out
}

fn plan(t: &Table, g: &Groups, p: &Params, deps: &[(&str, &[&str])]) -> Plan {
    plan_tasks_setup(t, &dig_processes(), &rules(deps), g, p).unwrap()
}

/// Every Area settings › n: North (n 5) in fives, South (n 3) in threes, the last group short.
#[test]
fn mining_groups_take_their_size_from_their_area_s_row() {
    let t = strip_table(4, 10);
    let p = params(area_settings(5.0, 3.0));
    let g = grouped(&t, &p);
    for strip in [1, 2] {
        assert_eq!(groups_along(&t, &g, strip), ["B1-B5", "B6-B10"], "strip {strip}");
    }
    for strip in [3, 4] {
        assert_eq!(groups_along(&t, &g, strip), ["B1-B3", "B4-B6", "B7-B9", "B10"], "strip {strip}");
    }
}

/// Changing North's n to 4 regroups North (B1-B4, B5-B8, B9-B10) and relinks only North: every South task waits on
/// exactly what it did.
#[test]
fn changing_one_row_relinks_only_its_area() {
    let t = strip_table(4, 10);
    let deps: &[(&str, &[&str])] = &[("rule", &["process order", "down the stack", "along the strip", "across strips"]), ("group", &["", "", "Mining group", "Mining group"]), ("within", &["", "", "", "Area"])];
    let (p5, p4) = (params(area_settings(5.0, 3.0)), params(area_settings(4.0, 3.0)));
    let (g5, g4) = (grouped(&t, &p5), grouped(&t, &p4));
    assert_eq!(groups_along(&t, &g4, 1), ["B1-B4", "B5-B8", "B9-B10"]);
    assert_eq!(groups_along(&t, &g4, 3), groups_along(&t, &g5, 3));
    let (a, b) = (plan(&t, &g5, &p5, deps), plan(&t, &g4, &p4, deps));
    let (mut same, mut changed) = (0, 0);
    for task in 0..a.tasks.len() {
        let words = a.task_words(task);
        let strip = &a.words[a.tasks[task].row][0];
        let (wa, wb) = (waits(&a, task), waits(&b, find(&b, &words)));
        if strip == "3" || strip == "4" {
            assert_eq!(wa, wb, "{words} is South's and waits as it did");
            same += 1;
        } else if wa != wb {
            changed += 1;
        }
    }
    assert_eq!(same, 80, "South: 2 strips × 10 blocks × 2 seams × 2 processes");
    assert!(changed > 0, "North relinked");
    // Across strips alone: North's strip 2 B5 U waits for strip 1's B5-B8 now (the second group by place, dug to its L),
    // where with n 5 it waited for B1-B5.
    let across: &[(&str, &[&str])] = &[("rule", &["across strips"]), ("group", &["Mining group"]), ("within", &["Area"])];
    let b = plan(&t, &g4, &p4, across);
    assert_eq!(waits(&b, find(&b, "Waste dig on 2 › B5 › U")), ["Coal dig on 1 › B5 › L", "Coal dig on 1 › B6 › L", "Coal dig on 1 › B7 › L", "Coal dig on 1 › B8 › L"]);
    let a = plan(&t, &g5, &p5, across);
    assert_eq!(waits(&a, find(&a, "Waste dig on 2 › B5 › U")), ["Coal dig on 1 › B1 › L", "Coal dig on 1 › B2 › L", "Coal dig on 1 › B3 › L", "Coal dig on 1 › B4 › L", "Coal dig on 1 › B5 › L"]);
}

/// A lag from Area settings is read for the waiting task: along the strip, North's blocks wait 2 days and South's 4;
/// a link from North to South waits South's 4 days, and one from South to North North's 2. Each why names the row.
#[test]
fn a_lag_is_read_for_the_waiting_task() {
    let t = strip_table(4, 10);
    let p = params(area_settings(5.0, 3.0));
    let g = grouped(&t, &p);
    let deps: &[(&str, &[&str])] = &[
        ("rule", &["along the strip", "link", "link"]),
        ("group", &["Mining group", "", ""]),
        ("processes", &["Waste dig", "Waste dig", "Waste dig"]),
        ("lag", &["Area settings › lag_days", "Area settings › lag_days", "Area settings › lag_days"]),
        ("from", &["", "strip: 1; block: B1; seam: U", "strip: 3; block: B10; seam: U"]),
        ("to", &["", "strip: 3; block: B1; seam: U", "strip: 2; block: B10; seam: U"]),
    ];
    let pl = plan(&t, &g, &p, deps);
    let wait = |words: &str, on: &str| *pl.tasks[find(&pl, words)].waits_on.iter().find(|w| w.on == find(&pl, on)).unwrap_or_else(|| panic!("{words} doesn't wait on {on}"));
    let north = wait("Waste dig on 1 › B6 › U", "Waste dig on 1 › B5 › U");
    assert_eq!((north.lag, north.given), (Lag::Hours(48.0), Some(0)));
    assert_eq!(pl.lag_from(&north).unwrap(), "Area settings row 1, Area: North");
    let south = wait("Waste dig on 3 › B4 › U", "Waste dig on 3 › B3 › U");
    assert_eq!((south.lag, south.given), (Lag::Hours(96.0), Some(1)));
    assert_eq!(pl.lag_from(&south).unwrap(), "Area settings row 2, Area: South");
    assert_eq!(wait("Waste dig on 3 › B1 › U", "Waste dig on 1 › B1 › U").lag, Lag::Hours(96.0), "North to South: South waits, South's 4 days");
    assert_eq!(wait("Waste dig on 2 › B10 › U", "Waste dig on 3 › B10 › U").lag, Lag::Hours(48.0), "South to North: North waits, North's 2 days");
}

/// A hold until Area settings › hold where Area: South holds South's 80 tasks (2 strips × 10 blocks × 2 seams × 2
/// processes) to 1 July 2027, each naming the row.
#[test]
fn a_hold_date_is_read_for_each_task_held() {
    let t = strip_table(4, 10);
    let p = params(area_settings(5.0, 3.0));
    let g = grouped(&t, &p);
    let pl = plan(&t, &g, &p, &[("rule", &["hold"]), ("where", &["Area: South"]), ("until", &["Area settings › hold"])]);
    assert_eq!(pl.links_said(), "0 links: 80 tasks held (hold)");
    let south = find(&pl, "Coal dig on 4 › B7 › L");
    assert_eq!(pl.held[south].map(|(d, _)| d.to_string()), Some("2027-07-01".into()));
    assert_eq!(pl.hold_from(south).unwrap(), "Area settings row 2, Area: South");
    assert_eq!(pl.held[find(&pl, "Coal dig on 1 › B7 › L")], None);
}

/// A group's order from Area settings › order: South's groups 1, North's 2.
#[test]
fn a_group_s_order_may_come_from_its_row() {
    let t = strip_table(4, 2);
    let p = params(area_settings(5.0, 3.0));
    let rows = group_rows(&[("grouping", &["Area", "Area"]), ("group", &["North", "South"]), ("how", &["range", "range"]), ("value", &["strip: 1-2", ""]), ("order", &["Area settings › order", "Area settings › order"])]);
    let g = work_out_with(&t, &rows, &Places::default(), &p).unwrap();
    let area = g.named("Area").unwrap();
    let strip = t.level_words()[0].clone();
    for r in 0..t.rows() {
        assert_eq!(area.order[r], Some(if strip[r] == "1" || strip[r] == "2" { 2.0 } else { 1.0 }), "leaf {r}");
    }
}

/// What's refused, naming the row and the leaf: an n that isn't a whole number, a lag no row gives, a lag column with no
/// unit, a parameter table filtering on a grouping made below, and one the project hasn't.
#[test]
fn a_parameter_no_row_gives_or_that_reads_wrong_is_refused_named() {
    let t = strip_table(4, 10);
    let refused_groups = |p: &Params, rows: &[GroupRow]| work_out_with(&t, rows, &Places::default(), p).unwrap_err();
    assert_eq!(
        refused_groups(&params(area_settings(5.0, 2.5)), &pit_a_groups()),
        "groups row 3: Area settings row 2, Area: South gives n 2.5 for 3 › B1 › U: every needs a whole number of blocks of 1 or more"
    );
    let mut no_south = area_settings(5.0, 3.0);
    no_south.rows[1].values.remove("lag_days");
    no_south.rows[1].values.remove("n");
    let p = params(no_south);
    assert_eq!(refused_groups(&p, &pit_a_groups()), "groups row 3: no row of Area settings gives n for 3 › B1 › U");
    let g = grouped(&t, &params(area_settings(5.0, 3.0)));
    let deps = rules(&[("rule", &["along the strip"]), ("lag", &["Area settings › lag_days"])]);
    let said = plan_tasks_setup(&t, &dig_processes(), &deps, &g, &p).unwrap_err();
    assert_eq!(said, "dependencies row 1: lag: no row of Area settings gives lag_days for 3 › B2 › U");
    let deps = rules(&[("rule", &["along the strip"]), ("lag", &["Area settings › order"])]);
    let said = plan_tasks_setup(&t, &dig_processes(), &deps, &g, &p).unwrap_err();
    assert_eq!(said, "dependencies row 1: lag: Area settings row 1, Area: North: the lag column order has no unit: give it days, h or %, or end its name in days, hours or %");
    // Area settings filtering on Mining group, made by the row reading it.
    let mut by_group = area_settings(5.0, 3.0);
    by_group.filters = vec!["Mining group".into()];
    let said = refused_groups(&params(by_group), &pit_a_groups());
    assert!(said.starts_with("groups row 3: Area settings filters on Mining group, which isn't a level, field or grouping of the table"), "{said}");
    assert_eq!(refused_groups(&Params::default(), &pit_a_groups()), "groups row 3: no parameter table named Area settings (the project has none)");
}

/// The large mine's size with the groups and lags from Area settings: 160 strips of 700 blocks, two seams, 448,000
/// tasks. Run in release with `--ignored --nocapture`; printed: the time to work out the groups, and to link the tasks.
#[test]
#[ignore]
fn timing_parameters_at_the_large_mine_s_size() {
    let t = strip_table(160, 700);
    let p = params(area_settings(5.0, 3.0));
    let rows = group_rows(&[
        ("grouping", &["Area", "Area", "Mining group"]),
        ("group", &["North", "South", ""]),
        ("how", &["range", "range", "every"]),
        ("value", &["strip: 1-80", "", "Area settings › n"]),
    ]);
    let started = std::time::Instant::now();
    let g = work_out_with(&t, &rows, &Places::default(), &p).unwrap();
    let grouped = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    let pl = plan(
        &t,
        &g,
        &p,
        &[("rule", &["process order", "down the stack", "along the strip", "across strips"]), ("group", &["", "", "Mining group", "Mining group"]), ("within", &["", "", "", "Area"]), ("at", &["", "", "", "L"]), ("lag", &["", "", "", "Area settings › lag_days"])],
    );
    let linked = started.elapsed().as_secs_f64() * 1000.0;
    println!("{} leaves, {} tasks; {}; groups in {grouped:.0} ms, linked in {linked:.0} ms", t.rows(), pl.tasks.len(), g.said(&t));
}

/// A grouping set from a parameter: `Digging › panel` gives strip 1 East and strip 2's L West, so its U and strip 3 go on
/// to the row below, Rest; with no row below they're left to their block.
#[test]
fn a_parameter_s_words_name_the_groups() {
    let t = strip_table(3, 1);
    let row = |when: &[(&str, &str)], panel: &str| ParameterRow { when: when.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), values: [("panel".to_string(), zd_core::ParamValue::Text(panel.into()))].into() };
    let p = Params::new(vec![(
        "Digging".into(),
        Arc::new(ParameterTable { filters: vec!["Strip".into(), "Seam".into()], columns: vec![ValueColumn::text("panel")], rows: vec![row(&[("Strip", "1")], "East"), row(&[("Strip", "2"), ("Seam", "L")], "West")] }),
    )]);
    let of = |rows: &[GroupRow]| work_out_with(&t, rows, &Places::default(), &p).unwrap().list[0].clone();
    let g = of(&group_rows(&[("grouping", &["Panel", "Panel"]), ("group", &["", "Rest"]), ("how", &["parameter", "range"]), ("value", &["Digging › panel", ""])]));
    assert_eq!(g.words, ["East", "East", "Rest", "West", "Rest", "Rest"]);
    let g = of(&group_rows(&[("grouping", &["Panel"]), ("how", &["parameter"]), ("value", &["Digging › panel"])]));
    assert_eq!((g.words[2].as_str(), g.from[2], g.from[0]), ("B1", None, Some(1)));
    let bad = group_rows_from_table(&table(vec![text("grouping", &["Panel"]), text("how", &["parameter"]), text("value", &["panel"])])).unwrap_err();
    assert!(bad.contains("parameter needs a parameter's column"), "{bad}");
    let gone = work_out_with(&t, &group_rows(&[("grouping", &["Panel"]), ("how", &["parameter"]), ("value", &["Digging › shift"])]), &Places::default(), &p).unwrap_err();
    assert_eq!(gone, "groups row 1: Digging has no column shift (it has panel)");
}
