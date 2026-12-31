//! Trucks limiting a schedule (decision 0136), each case worked out by hand and run through the check as a run is. Round
//! the clock from 1 January 2027, so a clock hour is an operating hour. EX1 and EX2 dig waste at 1,000 BCM/h and LD1 coal at
//! 500 t/h. A truck carries 100 BCM or 100 t: on a 30 minute cycle EX1 keeps 1,000 / 100 × 30 / 60 = 5 busy, and on 24
//! minutes LD1 keeps 500 / 100 × 24 / 60 = 2.
//!
//! Hours are held to a billionth of an hour and quantities to a millionth of a BCM or tonne.

use zd_core::{Table, TableColumn, TableLevel};

use crate::inputs::tests::{table, text};
use crate::periods::{TaskSpans, cut_run};
use crate::sequence::{Sequenced, sequence, sequence_with};
use crate::setup::{Prepared, SetupTables, check};
use crate::tasks::tests::strip_table;
use crate::steady::{steady_fleet, try_fleet};
use crate::trucks::{TaskTrucks, TruckCut, TruckRun, TruckShare, Want, cut_trucks, how_far, share_at};

pub(crate) const HOUR: f64 = 1e-9;

/// A scenario's tables; each case changes what it's about. Words, as they're typed: an empty number cell is empty.
#[derive(Clone)]
pub(crate) struct Case {
    pub scheduled: Table,
    /// `unit, truck fleet, truck priority, leaves`.
    pub units: Vec<[&'static str; 4]>,
    /// `unit, process, where, rate`.
    pub rates: Vec<[&'static str; 4]>,
    /// `fleet, from, trucks, calendar, waste, coal`.
    pub trucks: Vec<[&'static str; 6]>,
    /// `unit, process, where, from, to, minutes`.
    pub cycles: Vec<[&'static str; 6]>,
    /// `calendar, from, hours, availability`.
    pub calendars: Vec<[&'static str; 4]>,
    /// `process, truck load`.
    pub loads: [&'static str; 2],
    pub downtime: Vec<[&'static str; 3]>,
    /// `rule, lag, where`, in place of the three every schedule has; none for those.
    pub rules: Vec<[&'static str; 3]>,
    pub limit: bool,
    pub share: TruckShare,
    /// `fewest trucks`, a unit each; none, and the column isn't there.
    pub fewest: Vec<&'static str>,
    /// The dumps (0139), if any; `process, where, dumps, from, to, pick, swell`; `dump, after, process, after dump, lag,
    /// from`; and the dump each cycles row is for, none and the column isn't there.
    pub dumps: Option<Table>,
    pub tips: Vec<[&'static str; 7]>,
    pub releases: Vec<[&'static str; 6]>,
    pub cycle_dumps: Vec<&'static str>,
    /// `unit, line, process, place, advance`; none, and each digs wherever its rates allow. Then `unit, line, deadhead`.
    pub paths: Vec<[&'static str; 5]>,
    pub deadheads: Vec<[&'static str; 3]>,
    /// `road, from, to, limit, resistance`; `fleet, grade, loaded, empty`; where they and the blocks are; and each trucks
    /// row's `fixed minutes` and `site factor`, none and the columns aren't there (0139, DH3).
    pub roads: Vec<[&'static str; 5]>,
    pub speeds: Vec<[&'static str; 4]>,
    pub ground: Option<std::sync::Arc<crate::roads::Ground>>,
    pub fixed: Vec<[&'static str; 2]>,
    /// The dependencies as a whole table, in place of `rules`, and where the leaves are along their strips.
    pub lines: Option<Table>,
    pub strips: Option<std::sync::Arc<crate::StripGround>>,
    /// Ramps up the dumps (0142): `dump, ramp, up`, a releases row each after those above, or on the first of them; and
    /// where the dump blocks are along their strips.
    pub ramps: Vec<[&'static str; 3]>,
    pub same_row: bool,
    pub dump_strips: Option<std::sync::Arc<crate::StripGround>>,
}

pub(crate) fn words<const N: usize>(names: [&str; N], numbers: &[&str], rows: &[[&'static str; N]]) -> Table {
    let column = |(k, name): (usize, &&str)| {
        let cells: Vec<&str> = rows.iter().map(|r| r[k]).collect();
        if numbers.contains(name) { TableColumn::number(name, "", cells.iter().map(|w| w.parse().ok()).collect()) } else { text(name, &cells) }
    };
    table(names.iter().enumerate().map(column).collect())
}

/// Strips of one block and one seam, each its waste (BCM) and coal (t).
pub(crate) fn strips(of: &[(f64, f64)]) -> Table {
    let n = of.len();
    let names: Vec<Option<String>> = (1..=n).map(|i| Some(i.to_string())).collect();
    let mut t = Table {
        columns: vec![
            TableColumn::text("Strip", names),
            TableColumn::text("Block", vec![Some("B1".into()); n]),
            TableColumn::text("Seam", vec![Some("U".into()); n]),
            TableColumn::number("Scheduled\\Waste\\volume", "m³", of.iter().map(|x| Some(x.0)).collect()),
            TableColumn::number("Scheduled\\Coal\\tonnes", "t", of.iter().map(|x| Some(x.1)).collect()),
        ],
        ..Table::default()
    };
    t.levels = vec![TableLevel::new("Strip"), TableLevel::new("Block"), TableLevel::new("Seam")];
    t
}

/// EX1 on strip 1's waste and LD1 on any coal, with a number of trucks.
pub(crate) fn case(of: &[(f64, f64)], trucks: &'static str) -> Case {
    Case {
        scheduled: strips(of),
        units: vec![["EX1", "", "", ""], ["LD1", "", "", ""]],
        rates: vec![["EX1", "Waste dig", "", "1000"], ["LD1", "Coal dig", "", "500"]],
        trucks: vec![["Trucks", "", trucks, "", "100", "100"]],
        cycles: vec![["", "Waste dig", "", "", "", "30"], ["", "Coal dig", "", "", "", "24"]],
        calendars: vec![["Site", "2027-01-01", "24", ""]],
        loads: ["waste", "coal"],
        downtime: Vec::new(),
        rules: Vec::new(),
        limit: true,
        share: TruckShare::Evenly,
        fewest: Vec::new(),
        dumps: None,
        tips: Vec::new(),
        releases: Vec::new(),
        cycle_dumps: Vec::new(),
        paths: Vec::new(),
        deadheads: Vec::new(),
        roads: Vec::new(),
        speeds: Vec::new(),
        ground: None,
        fixed: Vec::new(),
        lines: None,
        strips: None,
        ramps: Vec::new(),
        same_row: false,
        dump_strips: None,
    }
}

pub(crate) struct Ran {
    pub at: Prepared,
    pub s: Sequenced,
    pub trucks: TruckRun,
}

impl Case {
    pub fn check(&self) -> crate::setup::Check {
        let processes = table(vec![
            text("process", &["Waste dig", "Coal dig"]),
            TableColumn::number("order", "", vec![Some(1.0), Some(2.0)]),
            text("field", &["Scheduled\\Waste\\volume", "Scheduled\\Coal\\tonnes"]),
            text("truck load", &self.loads),
        ]);
        let mut equipment = words(["unit", "truck fleet", "truck priority", "leaves"], &["truck priority"], &self.units);
        if !self.fewest.is_empty() {
            equipment.columns.push(text("fewest trucks", &self.fewest));
        }
        let rates = words(["unit", "process", "where", "rate"], &["rate"], &self.rates);
        let trucks = words(["fleet", "from", "trucks", "calendar", "waste", "coal"], &["trucks", "waste", "coal"], &self.trucks);
        let trucks = if self.fixed.is_empty() {
            trucks
        } else {
            let mut t = trucks;
            t.columns.extend(words(["fixed minutes", "site factor"], &["fixed minutes", "site factor"], &self.fixed).columns);
            t
        };
        let roads = words(["road", "from", "to", "limit", "resistance"], &["limit", "resistance"], &self.roads);
        let speeds = words(["fleet", "grade", "loaded", "empty"], &["grade", "loaded", "empty"], &self.speeds);
        let cycles = words(["unit", "process", "where", "from", "to", "minutes"], &[], &self.cycles);
        let cycles = if self.cycle_dumps.is_empty() {
            cycles
        } else {
            let mut c = cycles;
            c.columns.push(text("dump", &self.cycle_dumps));
            c
        };
        let rows: Vec<[&str; 6]> = self.paths.iter().map(|&[a, b, c, d, e]| [a, b, c, d, e, ""]).chain(self.deadheads.iter().map(|&[a, b, d]| [a, b, "", "", "", d])).collect();
        let paths = words(["unit", "line", "process", "place", "advance", "deadhead"], &["line"], &rows);
        let tips = words(["process", "where", "dumps", "from", "to", "pick", "swell"], &["swell"], &self.tips);
        let mut rows: Vec<[&str; 8]> = self.releases.iter().map(|&[a, b, c, d, e, f]| [a, b, c, d, e, f, "", ""]).collect();
        for &[dump, ramp, up] in &self.ramps {
            match rows.first_mut().filter(|_| self.same_row) {
                Some(r) => [r[0], r[6], r[7]] = [dump, ramp, up],
                None => rows.push([dump, "", "", "", "", "", ramp, up]),
            }
        }
        let releases = words(["dump", "after", "process", "after dump", "lag", "from", "ramp", "up"], &[], &rows);
        let calendars = words(["calendar", "from", "hours", "availability"], &["hours"], &self.calendars);
        // Only every unit's own calendar where there are several: the site's.
        let equipment = if self.calendars.iter().any(|c| c[0] != "Site") {
            let mut e = equipment;
            e.columns.push(text("calendar", &vec!["Site"; self.units.len()]));
            e
        } else {
            equipment
        };
        let downtime = words(["who", "from", "to"], &[], &self.downtime);
        let rules = words(["rule", "lag", "where"], &[], &self.rules);
        check(SetupTables { table: &self.scheduled, processes: &processes, rates: &rates, paths: Some(&paths).filter(|_| !self.paths.is_empty()), sorts: None, equipment: Some(&equipment), calendars: &calendars, downtime: Some(&downtime), dependencies: self.lines.as_ref().or(Some(&rules).filter(|_| !self.rules.is_empty())), sets: None, names: None, groups: None, places: None, params: None, trucks: Some(&trucks), cycles: Some(&cycles).filter(|_| self.roads.is_empty() || !self.cycles.is_empty()), truck_limit: self.limit, truck_share: self.share, dumps: self.dumps.as_ref(), tips: Some(&tips), releases: Some(&releases), roads: Some(&roads).filter(|_| !self.roads.is_empty()), speeds: Some(&speeds).filter(|_| !self.speeds.is_empty()), ground: self.ground.as_ref(), strips: self.strips.as_ref(), dump_strips: self.dump_strips.as_ref() })
    }

    pub fn run(&self) -> Ran {
        let c = self.check();
        assert!(c.ready(), "{}", c.refusal());
        let at = c.prepared.expect("ready");
        let haulage = at.haulage.clone().expect("trucks read");
        let mut s = sequence_with(&at.plan, &at.reach, &at.clocks, &at.line, Some(&haulage), self.limit, at.dumps.as_deref());
        let trucks = TruckRun::new(&haulage, self.limit, std::mem::take(&mut s.far));
        // Kept with the output and read back, it's the same to the last bit.
        let back = TruckRun::from_words(&trucks.words()).expect("reads back");
        assert_eq!((back.limited, back.share, &back.places, back.words()), (trucks.limited, self.share, &trucks.places, trucks.words()));
        Ran { at, s, trucks: back }
    }

    pub fn refused(&self) -> String {
        let c = self.check();
        assert!(!c.ready(), "not refused");
        c.refusal()
    }
}

impl Ran {
    /// When a unit's nth task starts and finishes, and how long it waited for trucks.
    fn job(&self, unit: usize, n: usize) -> (f64, f64, f64) {
        self.s.events.iter().filter(|e| e.unit == unit).nth(n).map(|e| (e.start, e.finish, e.waited)).expect("dug")
    }

    pub fn is(&self, unit: usize, n: usize, hand: (f64, f64, f64)) {
        let got = self.job(unit, n);
        assert!((got.0 - hand.0).abs() < HOUR && (got.1 - hand.1).abs() < HOUR && (got.2 - hand.2).abs() < HOUR, "unit {unit} task {n}: {got:?}, by hand {hand:?}");
    }

    /// Every task is dug, between its start and its finish, for the hours its work takes, waits the rest of its unit's
    /// operating hours, and starts after its unit's last.
    pub fn adds_up(&self) {
        let e = &self.s.events;
        let wanted: Vec<f64> = e.iter().map(|e| e.haul.map_or(0.0, |h| h.trucks)).collect();
        let fleet: Vec<Option<usize>> = e.iter().map(|e| e.haul.map(|h| h.fleet)).collect();
        let place: Vec<usize> = e.iter().map(|e| e.haul.map_or(0, |h| h.place)).collect();
        let trucks = TaskTrucks { run: &self.trucks, fleet: &fleet, place: &place, wanted: &wanted };
        let mut free = vec![0.0; self.at.clocks.len()];
        for (r, e) in e.iter().enumerate() {
            let clock = &self.at.clocks[e.unit];
            let there = clock.op_at(e.finish) - clock.op_at(e.start);
            let dug = trucks.dug(r, clock, e.start, e.finish).unwrap_or(there);
            assert!((dug - e.worked).abs() < 1e-6, "task {r} dug {dug} h of {}", e.worked);
            assert!((there - e.worked - e.waited).abs() < 1e-6, "task {r}: {there} h, {} worked, {} waited", e.worked, e.waited);
            assert!(e.start >= free[e.unit] - HOUR, "task {r} starts before its unit is free");
            free[e.unit] = e.finish;
        }
    }

    /// Its quantities a period and its trucks, cut at the hours given.
    pub fn cut(&self, edges: &[f64]) -> (Vec<f64>, TruckCut) {
        let e = &self.s.events;
        let of = |f: &dyn Fn(&crate::sequence::Event) -> f64| e.iter().map(f).collect::<Vec<f64>>();
        let (start, finish, hours, wanted) = (of(&|e| e.start), of(&|e| e.finish), of(&|e| e.worked), of(&|e| e.haul.map_or(0.0, |h| h.trucks)));
        let done = of(&|e| e.quantity);
        let (unit, process): (Vec<u32>, Vec<u32>) = e.iter().map(|e| (e.unit as u32, self.at.plan.tasks[e.task].process as u32)).unzip();
        let fleet: Vec<Option<usize>> = e.iter().map(|e| e.haul.map(|h| h.fleet)).collect();
        let place: Vec<usize> = e.iter().map(|e| e.haul.map_or(0, |h| h.place)).collect();
        let trucks = TaskTrucks { run: &self.trucks, fleet: &fleet, place: &place, wanted: &wanted };
        let leaf = vec![0u32; e.len()];
        let spans = TaskSpans { start: &start, finish: &finish, unit: &unit, process: &process, leaf: &leaf, done: &done, hours: &hours, trucks: Some(trucks) };
        let clocks: Vec<_> = self.at.clocks.iter().cloned().map(Some).collect();
        let end = finish.iter().copied().fold(0.0, f64::max);
        let c = cut_run(&self.at, e, Some(&self.trucks), edges, end);
        let done: Vec<f64> = (0..edges.len()).map(|k| c.done.iter().map(|p| p[k]).sum()).collect();
        (done, cut_trucks(spans, clocks.len(), edges, end, &clocks).expect("trucks"))
    }
}

#[test]
fn a_fleet_is_shared_first_in_line_first_and_evenly_where_it_runs_out() {
    let how_far = |wants: &[(usize, f64)], places, there| how_far(&wants.iter().map(|&(place, hours)| Want { place, hours, least: 0.0 }).collect::<Vec<_>>(), places, there);
    // Coal wants 2 and is first, waste wants 5: of 4 trucks waste has 2 of its 5.
    let far = how_far(&[(0, 2.0), (1, 5.0)], 2, 4.0);
    assert!(share_at(far, 0) == 1.0 && (share_at(far, 1) - 0.4).abs() < 1e-12);
    // One place: 4 of the 7 wanted, each short by the same proportion.
    assert_eq!(share_at(how_far(&[(0, 2.0), (0, 5.0)], 1, 4.0), 0), 4.0 / 7.0);
    // Enough, none wanted and none there.
    assert_eq!(how_far(&[(0, 2.0), (1, 5.0)], 2, 7.0), 2.0);
    assert_eq!(how_far(&[], 2, 0.0), 2.0);
    let far = how_far(&[(0, 2.0), (1, 5.0)], 2, 0.0);
    assert_eq!((share_at(far, 0), share_at(far, 1)), (0.0, 0.0));
}

/// 8,000 BCM: 8 h with the 5 it wants, no quicker with 9. With 4 it digs 4/5 of the time: 10 h, 2 of them waiting, and
/// 8 h of digging × 5 trucks is 40 truck hours either way.
#[test]
fn a_digger_short_of_trucks_takes_longer_and_waits() {
    for trucks in ["5", "9"] {
        case(&[(8_000.0, 0.0)], trucks).run().is(0, 0, (0.0, 8.0, 0.0));
    }
    let r = case(&[(8_000.0, 0.0)], "4").run();
    r.is(0, 0, (0.0, 10.0, 2.0));
    let (done, t) = r.cut(&[0.0]);
    assert!((done[0] - 8_000.0).abs() < 1e-6);
    assert!((t.used[0][0] - 40.0).abs() < HOUR && (t.there[0][0] - 40.0).abs() < HOUR);
    // The 2 h waited would have used 10 more; 50 truck hours in 10 h is the 5 trucks it wants.
    assert!((t.short[0][0] - 10.0).abs() < HOUR && (t.waited[0][0] - 2.0).abs() < HOUR && (t.wanted[0][0].unwrap() - 5.0).abs() < HOUR);
}

/// Cut at 5 h, half of it is dug either side: 4,000 BCM and 20 truck hours each.
#[test]
fn a_task_kept_waiting_is_cut_by_the_hours_it_was_dug() {
    let (done, t) = case(&[(8_000.0, 0.0)], "4").run().cut(&[0.0, 5.0]);
    assert!(done.iter().all(|d| (d - 4_000.0).abs() < 1e-6), "{done:?}");
    assert!(t.used[0].iter().all(|h| (h - 20.0).abs() < HOUR), "{:?}", t.used);
}

/// That waste and 2,000 t of coal on another strip, 4 trucks. Coal first: coal has its 2 and is done in 4 h; waste has 2 of 5
/// till then (1.6 h dug), then 4 of 5: 6.4 / 0.8 = 8 h more, done at 12 h. Given the same place in line they share 4 for the
/// 7 wanted: coal 4 / (4/7) = 7 h; waste has 4 h dug by then and 4 / 0.8 = 5 h more, 12 h again. Waste put first has 4 of
/// 5 to 10 h and coal none, then its 4 h: 14 h.
#[test]
fn coal_goes_first_unless_a_unit_says_its_place() {
    let mut c = case(&[(8_000.0, 0.0), (0.0, 2_000.0)], "4");
    let r = c.run();
    r.is(1, 0, (0.0, 4.0, 0.0));
    r.is(0, 0, (0.0, 12.0, 4.0));
    // Cut at 4 h: 1,600 BCM and all the coal, 16 truck hours, every one there was.
    let (done, t) = r.cut(&[0.0, 4.0]);
    assert!((done[0] - 3_600.0).abs() < 1e-6 && (done[1] - 6_400.0).abs() < 1e-6, "{done:?}");
    assert!((t.used[0][0] - 16.0).abs() < HOUR && (t.used[0][1] - 32.0).abs() < HOUR, "{:?}", t.used);

    c.units[0][2] = "1";
    let r = c.run();
    r.is(1, 0, (0.0, 7.0, 3.0));
    r.is(0, 0, (0.0, 12.0, 4.0));

    c.units[0][2] = "0";
    let r = c.run();
    r.is(0, 0, (0.0, 10.0, 2.0));
    r.is(1, 0, (0.0, 14.0, 10.0));
}

/// Two on waste, 4,000 BCM each, on 60 and 30 minute cycles: they want 10 and 5. With 6 trucks each digs 6/15 of the time:
/// 4 / 0.4 = 10 h, on 4 and 2 trucks.
#[test]
fn waste_diggers_are_short_by_the_same_proportion() {
    let mut c = case(&[(4_000.0, 0.0), (4_000.0, 0.0)], "6");
    c.units[1][0] = "EX2";
    c.rates = vec![["EX1", "Waste dig", "strip: 1", "1000"], ["EX2", "Waste dig", "strip: 2", "1000"]];
    c.cycles = vec![["EX1", "", "", "", "", "60"], ["", "", "", "", "", "30"]];
    c.scheduled.columns.remove(4);
    c.scheduled.columns.push(TableColumn::number("Scheduled\\Coal\\tonnes", "t", vec![None, None]));
    let r = c.run();
    for u in 0..2 {
        r.is(u, 0, (0.0, 10.0, 6.0));
    }
    let on = |u: usize| r.s.events.iter().find(|e| e.unit == u).map(|e| e.worked * e.haul.unwrap().trucks / (e.finish - e.start)).unwrap();
    assert!((on(0) - 4.0).abs() < HOUR && (on(1) - 2.0).abs() < HOUR);
}

/// 5 trucks at 80 % give what 4 do round the clock: 10 h. A digger at 80 % too is at its rate 4 trucks' worth a clock hour,
/// so waits for none: 8 / 0.8 = 10 h.
#[test]
fn both_sides_availability_counts() {
    let mut c = case(&[(8_000.0, 0.0)], "5");
    c.trucks[0][3] = "Trucks 80";
    c.calendars.push(["Trucks 80", "2027-01-01", "24", "80"]);
    c.run().is(0, 0, (0.0, 10.0, 2.0));
    let mut c = case(&[(8_000.0, 0.0)], "5");
    c.calendars[0][3] = "80";
    c.run().is(0, 0, (0.0, 10.0, 0.0));
}

/// 40,000 BCM, 4 trucks then 5 from the second day: 24 × 0.8 = 19.2 h dug the first day and 20.8 h more: 44.8 h.
#[test]
fn trucks_that_come_later_are_shared_from_their_day() {
    let mut c = case(&[(40_000.0, 0.0)], "4");
    c.trucks.push(["Trucks", "2027-01-02", "5", "", "", ""]);
    c.run().is(0, 0, (0.0, 44.8, 4.8));
    // None on the second and third: 24 h at the full 5, 48 h waiting, 16 h more.
    c.trucks = vec![["Trucks", "", "5", "", "100", "100"], ["Trucks", "2027-01-02", "0", "", "", ""], ["Trucks", "2027-01-04", "5", "", "", ""]];
    c.run().is(0, 0, (0.0, 88.0, 48.0));
    // The same two days down.
    c.trucks.truncate(1);
    c.downtime = vec![["Trucks", "2027-01-02", "2027-01-03"]];
    c.run().is(0, 0, (0.0, 88.0, 48.0));
    // None till the third day: it's started when they come, not left waiting from the first.
    c.downtime.clear();
    c.trucks = vec![["Trucks", "2027-01-03", "5", "", "100", "100"]];
    c.run().is(0, 0, (48.0, 88.0, 0.0));
}

/// EX1 leaves after its first day with 30,000 BCM and 20,000 BCM to dig, 20 h and 30 h of work: at its full rate it could
/// dig the 20,000, with 4 trucks of 5 only 19,200 of it. It isn't started and left: it's passed over, and said.
#[test]
fn a_task_it_would_leave_unfinished_for_want_of_trucks_is_passed_over() {
    let mut c = case(&[(20_000.0, 0.0), (15_000.0, 0.0)], "5");
    c.units[0][3] = "2027-01-01";
    let r = c.run();
    r.is(0, 0, (0.0, 20.0, 0.0));
    assert_eq!((r.s.events.len(), r.s.undone.len(), r.s.short.len()), (1, 1, 0));
    c.trucks[0][2] = "4";
    let r = c.run();
    // The 15,000 waits for strip 1 no more than any strip does: 15 / 0.8 = 18.75 h.
    r.is(0, 0, (0.0, 18.75, 3.75));
    assert_eq!((r.s.events.len(), r.s.undone.len(), r.s.short.as_slice()), (1, 1, &[0][..]));
}

/// What waits on a task kept waiting follows its real finish: strip 1's coal after its waste, 10 h not 8.
#[test]
fn what_follows_waits_for_its_real_finish() {
    let r = case(&[(8_000.0, 2_000.0)], "4").run();
    r.is(0, 0, (0.0, 10.0, 2.0));
    r.is(1, 0, (10.0, 14.0, 0.0));
}

/// With as many trucks as are ever wanted the schedule is the one with no limit, to the bit, on 4 strips of 10 blocks and 2
/// seams with a digger and a loader; and with none of the tables it's the same again.
#[test]
fn enough_trucks_change_nothing() {
    for share in TruckShare::ALL {
        enough_trucks(share);
    }
}

fn enough_trucks(share: TruckShare) {
    let mut c = case(&[], "7");
    c.share = share;
    c.scheduled = strip_table(4, 10);
    let limited = c.run();
    c.limit = false;
    let not = c.run();
    let plain = sequence(&not.at.plan, &not.at.reach, &not.at.clocks, &not.at.line);
    let of = |s: &Sequenced| s.events.iter().map(|e| (e.task, e.unit, e.start.to_bits(), e.finish.to_bits())).collect::<Vec<_>>();
    assert_eq!(limited.s.events.len(), 160);
    assert_eq!(of(&limited.s), of(&plain));
    assert_eq!(of(&not.s), of(&plain));
    assert!(limited.s.events.iter().all(|e| e.waited == 0.0));
}

/// Short of trucks by any amount, on calendars with downtime both sides: never more truck hours than there were, every BCM
/// and tonne dug, each unit's waiting what its tasks say, cut into days.
#[test]
fn truck_hours_never_pass_what_there_were_and_quantities_add_back() {
    for share in TruckShare::ALL {
        never_more_than_there_were(share);
    }
}

fn never_more_than_there_were(share: TruckShare) {
    let mut last = 0.0;
    for trucks in ["7", "6", "5", "4", "3", "2", "1"] {
        let mut c = case(&[], trucks);
        c.share = share;
        c.scheduled = strip_table(3, 6);
        c.calendars = vec![["Site", "2027-01-01", "20", "85"], ["Haul", "2027-01-01", "22", "90"]];
        c.trucks[0][3] = "Haul";
        c.downtime = vec![["EX1", "2027-01-05", "2027-01-06"], ["Trucks", "2027-01-09", "2027-01-09"]];
        let r = c.run();
        assert!(r.s.undone.is_empty());
        let end = r.s.events.iter().map(|e| e.finish).fold(0.0, f64::max);
        // Every task dug for just the hours its work takes, and all of it no sooner than the trucks could carry it.
        r.adds_up();
        let need: f64 = r.s.events.iter().map(|e| e.worked * e.haul.unwrap().trucks).sum();
        let least = r.at.haulage.as_ref().unwrap().fleets[0].clock.time_after(0.0, need).unwrap();
        assert!(end >= least - 1e-6, "{trucks} trucks: {end}, before the {least} they need");
        assert!(end >= last - HOUR, "fewer trucks finished sooner: {end} after {last}");
        last = end;
        let edges: Vec<f64> = (0..).map(|d| 24.0 * d as f64).take_while(|t| *t < end).collect();
        let (done, t) = r.cut(&edges);
        assert!((done.iter().sum::<f64>() - 36.0 * 15_000.0).abs() < 1e-6 * 36.0);
        for k in 0..edges.len() {
            assert!(t.used[0][k] <= t.there[0][k] + 1e-6, "{trucks} trucks, day {k}: used {} of {}", t.used[0][k], t.there[0][k]);
        }
        let used: f64 = r.s.events.iter().map(|e| e.worked * e.haul.unwrap().trucks).sum();
        assert!((t.used[0].iter().sum::<f64>() - used).abs() < 1e-6);
        for u in 0..2 {
            let waited: f64 = r.s.events.iter().filter(|e| e.unit == u).map(|e| e.waited).sum();
            assert!((t.waited[u].iter().sum::<f64>() - waited).abs() < 1e-6, "{trucks} trucks, unit {u}");
        }
    }
}

/// With the limit off nothing waits, and what the trucks would have had to give is still counted: 40 h in 8 h is 5 trucks,
/// 8 h more than 4 have.
#[test]
fn with_the_limit_off_the_trucks_wanted_are_still_counted() {
    let mut c = case(&[(8_000.0, 0.0)], "4");
    c.limit = false;
    let r = c.run();
    r.is(0, 0, (0.0, 8.0, 0.0));
    let (_, t) = r.cut(&[0.0]);
    assert!((t.used[0][0] - 40.0).abs() < HOUR && (t.there[0][0] - 32.0).abs() < HOUR && (t.short[0][0] - 8.0).abs() < HOUR);
    assert!((t.wanted[0][0].unwrap() - 5.0).abs() < HOUR);
}

/// The first cycles row that fits: by place, by date, and by a field of the table a block at a time.
#[test]
fn a_cycle_time_is_the_first_row_that_fits() {
    let mut c = case(&[(8_000.0, 0.0), (8_000.0, 0.0), (8_000.0, 0.0)], "99");
    c.scheduled.columns.push(TableColumn::number("haul", "min", vec![Some(41.0), Some(42.0), Some(43.0)]));
    c.cycles = vec![["", "", "strip: 1", "", "", "20"], ["EX1", "", "strip: 2", "2027-01-02", "", "25"], ["", "", "", "", "", "haul"]];
    let took = |r: &Ran| r.s.events.iter().map(|e| e.haul.map(|h| (h.minutes, h.row)).unwrap()).collect::<Vec<_>>();
    assert_eq!(took(&c.run()), [(20.0, Some(1)), (42.0, Some(3)), (43.0, Some(3))]);
    c.cycles[1][3] = "2027-01-01";
    assert_eq!(took(&c.run()), [(20.0, Some(1)), (25.0, Some(2)), (43.0, Some(3))]);
}

#[test]
fn what_is_missing_refuses_a_limited_run_and_is_only_said_with_it_off() {
    let base = case(&[(8_000.0, 0.0), (8_000.0, 2_000.0)], "4");
    let with = |f: &dyn Fn(&mut Case)| {
        let mut c = base.clone();
        f(&mut c);
        let said = c.refused();
        c.limit = false;
        assert!(c.check().ready(), "refused with the limit off: {}", c.check().refusal());
        said
    };
    let said = with(&|c| c.cycles[0][2] = "strip: 1");
    assert!(said.contains("Waste dig: 1 task with no cycle time (EX1)") && said.contains('2'), "{said}");
    // A row that runs out leaves a gap from the day after.
    let said = with(&|c| c.cycles[0][4] = "2027-03-31");
    assert!(said.contains("Waste dig: 2 tasks with no cycle time from 2027-04-01 (EX1)"), "{said}");
    let said = with(&|c| c.trucks[0][5] = "");
    assert!(said.contains("Trucks has no coal load, and LD1 loads it on Coal dig."), "{said}");
    let said = with(&|c| c.trucks.push(["Small", "", "2", "", "50", "50"]));
    assert!(said.contains("EX1, LD1 name no truck fleet, and there are several."), "{said}");
    let said = with(&|c| c.loads = ["", "no"]);
    assert!(said.contains("no process loads trucks"), "{said}");
    let said = with(&|c| c.loads = ["coal", "coal"]);
    assert!(said.contains("Scheduled\\Waste\\volume is in m³, and a load of coal is in tonnes"), "{said}");
    let said = with(&|c| c.trucks.push(["Trucks", "2027-02-01", "6", "", "150", ""]));
    assert!(said.contains("Trucks that carry 150 are another fleet"), "{said}");
    let said = with(&|c| c.cycles[0][5] = "0");
    assert!(said.contains("cycles row 1"), "{said}");
}

/// A process that loads none, and a unit with no trucks, are dug at their rate whatever the fleet has.
#[test]
fn what_loads_no_trucks_is_not_held_up() {
    let mut c = case(&[(8_000.0, 0.0), (0.0, 2_000.0)], "1");
    c.loads = ["no", "coal"];
    let r = c.run();
    r.is(0, 0, (0.0, 8.0, 0.0));
    r.is(1, 0, (0.0, 8.0, 4.0));
    c.loads = ["waste", "coal"];
    c.units[0][1] = "none";
    c.run().is(0, 0, (0.0, 8.0, 0.0));
}

/// B2 may start with half of B1 dug, 8,000 BCM each, 4 trucks for the 5 each digger wants. EX1 has 4 of 5 till half of B1 is
/// dug at 4 / 0.8 = 5 h; then EX2 starts and they share 4 for 10: the other 4 h of B1 takes 10, to 15 h, by when EX2 has 4 h
/// dug and has 4 of 5 for the rest: 5 h more, 20 h.
#[test]
fn a_share_done_is_when_it_is_dug_not_when_it_would_have_been() {
    let mut c = case(&[(8_000.0, 0.0), (8_000.0, 0.0)], "4");
    c.scheduled.columns[0] = TableColumn::text("Strip", vec![Some("1".into()); 2]);
    c.scheduled.columns[1] = TableColumn::text("Block", vec![Some("B1".into()), Some("B2".into())]);
    c.units[1][0] = "EX2";
    c.rates = vec![["EX1", "Waste dig", "block: B1", "1000"], ["EX2", "Waste dig", "block: B2", "1000"]];
    c.rules = vec![["along the strip", "50 %", ""]];
    let r = c.run();
    r.is(0, 0, (0.0, 15.0, 7.0));
    r.is(1, 0, (5.0, 20.0, 7.0));
    r.adds_up();
}

/// Two fleets, three diggers and two loaders on different calendars, blocks half done letting the next start, trucks coming
/// and going: on each fleet never more truck hours than there were on any day, and every task adds up.
#[test]
fn many_diggers_on_two_fleets_add_up() {
    many_diggers(TruckShare::Evenly, &[]);
    many_diggers(TruckShare::Soonest, &[]);
    many_diggers(TruckShare::Soonest, &["4", "3", "2", "", "1"]);
}

fn many_diggers(share: TruckShare, fewest: &[&'static str]) {
    for (big, small) in [("30", "20"), ("9", "6"), ("5", "2"), ("2", "1")] {
        let mut c = case(&[], big);
        (c.share, c.fewest) = (share, fewest.to_vec());
        c.scheduled = strip_table(5, 8);
        c.units = vec![["EX1", "Trucks", "", ""], ["EX2", "Trucks", "1.5", ""], ["EX3", "Small", "", ""], ["LD1", "Small", "", ""], ["LD2", "Trucks", "", ""]];
        c.rates = vec![["EX1", "Waste dig", "", "1000"], ["EX2", "Waste dig", "", "700"], ["EX3", "Waste dig", "", "450"], ["LD1", "Coal dig", "", "500"], ["LD2", "Coal dig", "", "350"]];
        c.trucks = vec![["Trucks", "", big, "Haul", "100", "100"], ["Small", "", small, "Site", "60", "50"], ["Trucks", "2027-01-06", "1", "", "", ""], ["Trucks", "2027-01-11", big, "", "", ""]];
        c.cycles = vec![["EX2", "", "", "", "", "18"], ["", "Coal dig", "strip: 2", "", "", "47"], ["", "", "", "", "", "30"]];
        c.calendars = vec![["Site", "2027-01-01", "20", "85"], ["Haul", "2027-01-01", "22", "90"]];
        c.downtime = vec![["EX1", "2027-01-05", "2027-01-06"], ["Small", "2027-01-09", "2027-01-09"], ["Site", "2027-01-15", "2027-01-15"]];
        c.rules = vec![["process order", "", ""], ["down the stack", "", ""], ["along the strip", "50 %", ""]];
        let r = c.run();
        assert!(r.s.undone.is_empty());
        r.adds_up();
        let end = r.s.events.iter().map(|e| e.finish).fold(0.0, f64::max);
        let edges: Vec<f64> = (0..).map(|d| 24.0 * d as f64).take_while(|t| *t < end).collect();
        let (done, t) = r.cut(&edges);
        assert!((done.iter().sum::<f64>() - 80.0 * 15_000.0).abs() < 1e-4);
        for f in 0..2 {
            for k in 0..edges.len() {
                assert!(t.used[f][k] <= t.there[f][k] + 1e-6, "fleet {f}, day {k}: used {} of {}", t.used[f][k], t.there[f][k]);
            }
        }
    }
}

/// EX1 on strip 1's waste and EX2 on strip 2's, LD1 on the coal behind each as it's uncovered, `days` 1 for quantities in
/// hours and 24 for the same in days: 8 of waste a strip on 5 trucks each and 4 of coal on 2. With no limit the waste is
/// done at 8, strip 1's coal at 12 and strip 2's at 16: strip 1's waste is needed by 8 and strip 2's by 12.
fn two_strips(trucks: &'static str, share: TruckShare, days: f64) -> Case {
    let mut c = case(&[(8_000.0 * days, 2_000.0 * days), (8_000.0 * days, 2_000.0 * days)], trucks);
    c.units.insert(1, ["EX2", "", "", ""]);
    c.rates = vec![["EX1", "Waste dig", "strip: 1", "1000"], ["EX2", "Waste dig", "strip: 2", "1000"], ["LD1", "Coal dig", "", "500"]];
    c.share = share;
    c
}

/// 5 trucks for the 10 wanted. Needed soonest: all on strip 1 to 8 h, then the coal's 2 come first and EX2 has 3 of its 5 to
/// 12 h (2.4 h dug) and all 5 for the other 5.6: done at 17.6, its coal at 21.6. Evenly, each digs half the time: both done
/// at 16, coal to 20 and 24.
#[test]
fn trucks_go_to_the_waste_needed_soonest() {
    let r = two_strips("5", TruckShare::Soonest, 1.0).run();
    r.is(0, 0, (0.0, 8.0, 0.0));
    r.is(1, 0, (0.0, 17.6, 9.6));
    r.is(2, 0, (8.0, 12.0, 0.0));
    r.is(2, 1, (17.6, 21.6, 0.0));
    r.adds_up();
    assert_eq!(r.s.free_end, Some(16.0));
    let needed = |u: usize| r.s.events.iter().filter(|e| e.unit == u).map(|e| e.needed.unwrap()).collect::<Vec<_>>();
    assert_eq!((needed(0), needed(1), needed(2)), (vec![8.0], vec![12.0], vec![12.0, 16.0]));
    // Coal's places first, then the waste's, each by when it's needed and none left out.
    let place = |u: usize| r.s.events.iter().filter(|e| e.unit == u).map(|e| e.haul.unwrap().place).collect::<Vec<_>>();
    assert_eq!((place(2), place(0), place(1)), (vec![0, 1], vec![2], vec![3]));

    let r = two_strips("5", TruckShare::Evenly, 1.0).run();
    r.is(0, 0, (0.0, 16.0, 8.0));
    r.is(1, 0, (0.0, 16.0, 8.0));
    r.is(2, 1, (20.0, 24.0, 0.0));
    assert!(r.s.free_end.is_none() && r.s.events.iter().all(|e| e.needed.is_none()));
}

/// Coal behind strip 2 only: its waste is needed by 8 h and strip 1's by the end at 12, so EX2 goes first however the strips
/// are numbered. EX1 then has 3 of 5 to 12 h and all of them to 17.6.
#[test]
fn needed_soonest_is_by_what_waits_not_by_the_order_dug() {
    let mut c = two_strips("5", TruckShare::Soonest, 1.0);
    c.scheduled.columns[4] = TableColumn::number("Scheduled\\Coal\\tonnes", "t", vec![None, Some(2_000.0)]);
    let r = c.run();
    r.is(1, 0, (0.0, 8.0, 0.0));
    r.is(2, 0, (8.0, 12.0, 0.0));
    r.is(0, 0, (0.0, 17.6, 9.6));
    // A priority of its own still goes before: EX1 put first has its 5 to 8 h, and EX2 what's left after.
    c.units[0][2] = "1.5";
    let r = c.run();
    r.is(0, 0, (0.0, 8.0, 0.0));
    r.is(1, 0, (0.0, 16.0, 8.0));
}

/// Down a chain: B1 (8 h of waste), then B2 (4 h) with coal behind it that LD1, 20 h on other coal, starts at 20. B2 is needed
/// by 20, so must start by 16, and B1 is needed by then; two hours sooner with a 2 h lag between them; and where B2 may start
/// with half of B1 dug, by 20, the 4 h left of it after 16.
#[test]
fn what_is_needed_works_back_through_the_waste_in_front() {
    for (lag, first) in [("", 16.0), ("2 h", 14.0), ("50 %", 20.0)] {
        let mut c = case(&[(8_000.0, 0.0), (4_000.0, 2_000.0), (0.0, 10_000.0)], "99");
        c.scheduled.columns[0] = TableColumn::text("Strip", ["1", "1", "2"].iter().map(|w| Some(w.to_string())).collect());
        c.scheduled.columns[1] = TableColumn::text("Block", ["B1", "B2", "B1"].iter().map(|w| Some(w.to_string())).collect());
        c.rules = vec![["process order", "", ""], ["along the strip", lag, ""]];
        c.share = TruckShare::Soonest;
        let r = c.run();
        let needed: Vec<f64> = r.s.events.iter().filter(|e| e.unit == 0).map(|e| e.needed.unwrap()).collect();
        assert!((needed[0] - first).abs() < HOUR && (needed[1] - 20.0).abs() < HOUR, "{lag:?}: {needed:?}");
        // Never before the run with no limit had it done, which with trucks to spare is this one.
        assert!(r.s.events.iter().all(|e| e.needed.unwrap() >= e.finish - HOUR));
    }
}

/// EX2 isn't worth running with under 4: while the coal has 2 of the 5 it has none, not 3, and digs its 8 h from 12 to 20.
/// With 3 its fewest it runs as before. One with more its fewest than its block wants runs once it has all it wants. The first
/// in line has what there is, however few, so nothing hangs. Shared evenly it isn't used, and the check says so.
#[test]
fn a_digger_with_too_few_trucks_stands_unless_it_is_first() {
    let mut c = two_strips("5", TruckShare::Soonest, 1.0);
    for (fewest, done) in [("4", 20.0), ("3", 17.6), ("9", 20.0), ("0", 17.6)] {
        c.fewest = vec!["", fewest, ""];
        let r = c.run();
        r.is(0, 0, (0.0, 8.0, 0.0));
        r.is(1, 0, (0.0, done, done - 8.0));
        r.adds_up();
    }
    c.fewest = vec!["5", "5", ""];
    c.trucks[0][2] = "4";
    let r = c.run();
    // 4 of 5: 10 h, then coal to 14 with 2 of 4, 2 too few for EX2, which is first again after it: 8 / 0.8 = 10 h.
    r.is(0, 0, (0.0, 10.0, 2.0));
    r.is(1, 0, (0.0, 24.0, 16.0));
    let said = |c: &Case| c.check().lines.into_iter().find(|l| l.title.starts_with("Trucks")).unwrap().said;
    assert!(said(&c).contains("then the waste needed soonest.") && said(&c).contains("Fewest worth running with: EX1 5, EX2 5."), "{}", said(&c));
    c.share = TruckShare::Evenly;
    assert!(said(&c).contains("only used where trucks go to the waste needed soonest"), "{}", said(&c));
    c.run().is(1, 0, (0.0, 20.0, 12.0));
    c.fewest[0] = "some";
    assert!(c.refused().contains("EX1: its fewest trucks is \"some\""), "{}", c.refused());
}

/// The same two strips in days, ending on day 16 with no limit and 10 trucks at once. Needed soonest, EX1 has its 5 and EX2
/// what's left to day 8: with 8 trucks it has dug 4.8 by then and is done at 11.2, before its coal at 12, so nothing's later;
/// with 7, 3.2 by then and done at 12.8, 0.8 later; 6, 3.2 later; 5, 5.6; 4, 10. Evenly 9 end 0.89 later and 8 end 2.
#[test]
fn the_fewest_steady_trucks_are_found_by_running_them() {
    let steady = |share, days: &[f64]| steady_fleet(&two_strips("60", TruckShare::Evenly, 24.0).check().prepared.unwrap(), 0, share, days, &[]).unwrap();
    let s = steady(TruckShare::Soonest, &[0.0, 1.0, 4.0, 6.0, 10.0]);
    assert_eq!((s.free_end, s.busiest), (16.0 * 24.0, 10));
    assert_eq!(s.fewest, [(0.0, Some(8)), (1.0, Some(7)), (4.0, Some(6)), (6.0, Some(5)), (10.0, Some(4))]);
    for (trucks, later) in [(10, 0.0), (8, 0.0), (7, 0.8), (6, 3.2), (5, 5.6), (4, 10.0)] {
        let t = s.tried.iter().find(|t| t.trucks == trucks).unwrap();
        assert!((t.later - later).abs() < HOUR && t.undone == 0, "{t:?}");
    }
    // 5 hold 21.6 days × 5 truck days; 2 × 8 × 5 + 2 × 4 × 2 of them are used.
    let five = s.tried.iter().find(|t| t.trucks == 5).unwrap();
    assert!((five.used - 96.0 / 108.0).abs() < HOUR && (five.waited - 9.6 * 24.0).abs() < HOUR, "{five:?}");
    assert_eq!(steady(TruckShare::Evenly, &[0.0, 1.0, 2.0]).fewest, [(0.0, Some(10)), (1.0, Some(9)), (2.0, Some(8))]);
}

/// The answers are the runs' own: a fleet given the number found ends when the finder said, and with one fewer too late,
/// on a pit where trucks work other hours than the units and stand for a day. Where the trucks' own hours hold it up whatever
/// there are, there's no answer.
#[test]
fn the_number_found_does_it_and_one_fewer_does_not() {
    for share in TruckShare::ALL {
        let mut c = case(&[], "40");
        c.scheduled = strip_table(5, 8);
        c.units = vec![["EX1", "", "", ""], ["EX2", "", "", ""], ["LD1", "", "", ""]];
        c.rates = vec![["EX1", "Waste dig", "", "1000"], ["EX2", "Waste dig", "", "700"], ["LD1", "Coal dig", "", "500"]];
        c.calendars = vec![["Site", "2027-01-01", "20", "85"], ["Haul", "2027-01-01", "22", "90"]];
        c.trucks[0][3] = "Haul";
        c.share = share;
        let s = steady_fleet(&c.check().prepared.unwrap(), 0, share, &[1.0, 3.0], &[]).unwrap();
        for (days, n) in &s.fewest {
            let n = n.unwrap();
            for trucks in [n, n - 1] {
                c.trucks[0][2] = trucks.to_string().leak();
                let end = c.run().s.end();
                assert_eq!((end - s.free_end) / 24.0 <= days + 1e-6, trucks == n, "{share:?} {days} days, {trucks} trucks");
                let tried = s.tried.iter().find(|t| t.trucks == trucks).unwrap();
                assert!((tried.end - end).abs() < 1e-6, "{} said, {end} run", tried.end);
            }
        }
        c.downtime = vec![["Trucks", "2027-01-02", "2027-01-20"]];
        let s = steady_fleet(&c.check().prepared.unwrap(), 0, share, &[1.0], &[]).unwrap();
        assert_eq!(s.fewest, [(1.0, None)]);
    }
    let mut c = case(&[(8_000.0, 0.0)], "4");
    c.units[0][1] = "none";
    c.units[1][1] = "none";
    c.limit = false;
    let none = steady_fleet(&c.check().prepared.unwrap(), 0, TruckShare::Evenly, &[3.0], &[]).unwrap_err();
    assert!(none.contains("nothing in the schedule loads Trucks"), "{none}");
}

/// The same two strips ten days for a day: with no limit coal is dug from day 80 to 160, all 960,000 t of it in the 181 days of
/// the first six months. The second strip's 40 days of coal start on day 128 with 7 trucks, 152 with 6 (29 of them by day
/// 181), 176 with 5 (5 of them) and 220 with 4, at 12,000 t a day after the first strip's 480,000 t.
#[test]
fn a_fleet_tried_has_its_finish_its_early_coal_and_what_the_next_truck_does() {
    let ready = two_strips("60", TruckShare::Evenly, 240.0).check().prepared.unwrap();
    let t = try_fleet(&ready, 0, TruckShare::Soonest, &[4, 5, 6, 7]).unwrap();
    let near = |got: f64, hand: f64, within: f64| assert!((got - hand).abs() < within, "{got} against {hand}");
    near(t.free_end, 160.0 * 24.0, HOUR);
    near(t.free_coal.unwrap(), 960_000.0, 1e-3);
    assert_eq!((t.months, t.tries.len()), (6, 4));
    for (x, (trucks, later, coal, sooner, more)) in t.tries.iter().zip([(4, 100.0, 480_000.0, 44.0, 60_000.0), (5, 56.0, 540_000.0, 24.0, 288_000.0), (6, 32.0, 828_000.0, 24.0, 132_000.0), (7, 8.0, 960_000.0, 8.0, 0.0)]) {
        assert_eq!((x.at.trucks, x.at.undone), (trucks, 0));
        near(x.at.later, later, HOUR);
        near(x.coal.unwrap(), coal, 1e-3);
        let (days, tonnes) = x.more.unwrap();
        near(days, sooner, HOUR);
        near(tonnes.unwrap(), more, 1e-3);
    }
    assert!(try_fleet(&ready, 0, TruckShare::Soonest, &[]).is_err() && try_fleet(&ready, 0, TruckShare::Soonest, &[3, 0]).is_err());

    // LD1 leaves on 15 June, day 165: the second strip's coal is done by then only with enough trucks, so what's short of it isn't said to be sooner.
    let mut c = two_strips("60", TruckShare::Evenly, 240.0);
    c.units[2][3] = "2027-06-15";
    let t = try_fleet(&c.check().prepared.unwrap(), 0, TruckShare::Soonest, &[4, 9]).unwrap();
    assert!(t.tries[0].at.undone > 0 && t.tries[0].more.is_none() && t.tries[1].at.undone == 0 && t.tries[1].more == Some((0.0, Some(0.0))), "{t:?}");

    // A schedule that loads no coal has none to say.
    let mut c = case(&[(8_000.0, 0.0)], "4");
    c.loads = ["waste", ""];
    let t = try_fleet(&c.check().prepared.unwrap(), 0, TruckShare::Evenly, &[4]).unwrap();
    assert!(t.free_coal.is_none() && t.tries[0].coal.is_none() && (t.tries[0].more.unwrap().0 - 2.0 / 24.0).abs() < HOUR, "{t:?}");
}

/// What the Trucks page shows. EX1 digs 10,000 and 30,000 BCM at 1,000 BCM/h into 100 BCM trucks, 20 minutes on strip 1 and 40
/// on strip 2: 10 loads an hour, 35 minutes a load on average, so 5.833 trucks. LD1's coal is 24 minutes until 5 January, then
/// 30 on strip 1 alone: strip 2's 5,000 t has no time from the 5th, though it's dug before then with no limit.
#[test]
fn a_page_says_what_each_row_fits_and_what_keeps_each_digger_busy() {
    let mut c = case(&[(10_000.0, 4_000.0), (30_000.0, 5_000.0)], "10");
    c.cycles = vec![["", "Waste dig", "strip: 1", "", "", "20"], ["", "Waste dig", "", "", "", "40"], ["", "Coal dig", "", "", "2027-01-04", "24"], ["LD1", "Coal dig", "strip: 1", "", "", "30"]];
    let checked = c.check();
    assert!(!checked.ready() && checked.refusal().contains("Coal dig: 1 task with no cycle time from 2027-01-05 (LD1)"), "{}", checked.refusal());
    let at = checked.prepared.unwrap();
    assert!(at.haulage.is_none(), "not run on");
    let h = at.trucks_read.unwrap();
    let rows: Vec<_> = h.row_fits(&at.plan, &at.reach).into_iter().map(|r| (r.row, r.blocks, r.minutes.unwrap())).collect();
    assert_eq!(rows, [(1, 1, (20.0, 20.0)), (2, 1, (40.0, 40.0)), (3, 2, (24.0, 24.0)), (4, 1, (30.0, 30.0))]);
    let none = h.no_times(&at.plan, &at.reach);
    assert_eq!((none.len(), none[0].process, none[0].from.to_string().as_str(), none[0].units.as_slice()), (1, 1, "2027-01-05", &[1][..]));
    assert_eq!(none[0].tasks.iter().map(|&t| at.plan.tasks[t].row).collect::<Vec<_>>(), [1]);
    let loading = h.loading(&at.plan, &at.reach);
    let near = |got: Option<f64>, hand: f64| assert!((got.unwrap() - hand).abs() < HOUR, "{got:?} against {hand}");
    near(loading[0].loads, 10.0);
    near(loading[0].minutes, 35.0);
    near(loading[0].trucks(), 35.0 / 6.0);
    // The coal, 5 loads an hour on 24 minutes from the start.
    assert_eq!((loading.len(), loading[1].unit, loading[1].priority), (2, 1, 1.0));
    near(loading[1].trucks(), 2.0);

    // A digger on none has no line and needs no time.
    c.units[1][1] = "none";
    let at = c.check().prepared.unwrap();
    let h = at.trucks_read.unwrap();
    assert!(h.no_times(&at.plan, &at.reach).is_empty() && h.loading(&at.plan, &at.reach).len() == 1);
}
