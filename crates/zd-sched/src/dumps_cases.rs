//! Dumps (decision 0139), each case worked out by hand and run through the check as a run is, on the pit of
//! [`crate::trucks_cases`]: round the clock from 1 January 2027, EX1 digging waste at 1,000 BCM/h, LD1 coal at 500 t/h, a
//! truck carrying 100 BCM on a 30 minute cycle, so EX1 keeps 5 busy. A BCM makes 1.25 m³ in a dump unless it's said.
//!
//! Hours are held to a billionth of an hour and quantities to a millionth of a BCM, tonne or cube.

use zd_core::{Table, TableColumn, TableLevel};

use crate::dumps::{Choice, Fill, RanDumps, Sent, Shut, Unused};
use crate::sequence::{Event, Why};
use crate::trucks::TruckShare;
use crate::trucks_cases::{Case, HOUR, Ran, case};

const CUBE: f64 = 1e-6;

/// Dump blocks: `strip`, `lift`, their room in m³ and their level.
pub(crate) fn dumps(of: &[(&str, &str, f64, f64)]) -> Table {
    let text = |name: &str, f: &dyn Fn(&(&str, &str, f64, f64)) -> String| TableColumn::text(name, of.iter().map(|x| Some(f(x))).collect());
    let mut t = Table {
        columns: vec![
            text("Strip", &|x| x.0.into()),
            text("Lift", &|x| x.1.into()),
            TableColumn::number("volume", "m³", of.iter().map(|x| Some(x.2)).collect()),
            TableColumn::number("centroid_z", "m", of.iter().map(|x| Some(x.3)).collect()),
        ],
        ..Table::default()
    };
    t.start_levels(vec![TableLevel::new("Strip"), TableLevel::new("Lift")]);
    t
}

/// EX1 on strips of waste, plenty of trucks and no limit, all of it to these dumps.
pub(crate) fn dumped(waste: &[f64], of: &[(&str, &str, f64, f64)]) -> Case {
    let strips: Vec<(f64, f64)> = waste.iter().map(|w| (*w, 0.0)).collect();
    Case { limit: false, dumps: Some(dumps(of)), tips: vec![[""; 7]], ..case(&strips, "50") }
}

pub(crate) fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < HOUR
}

/// The pieces dug: the task's strip, the dump block, start, finish, BCM and the hours stood before it.
pub(crate) fn pieces(r: &Ran) -> Vec<(String, String, f64, f64, f64, f64)> {
    let of = |e: &Event| {
        let to = e.tip.map_or(String::new(), |t| r.at.dumps.as_ref().unwrap().block_words(t.block));
        (r.at.plan.words[r.at.plan.tasks[e.task].row][0].clone(), to, e.start, e.finish, e.quantity, e.stood)
    };
    r.s.events.iter().map(of).collect()
}

pub(crate) fn are(r: &Ran, hand: &[(&str, &str, f64, f64, f64, f64)]) {
    let got = pieces(r);
    let same = |g: &(String, String, f64, f64, f64, f64), h: &(&str, &str, f64, f64, f64, f64)| g.0 == h.0 && g.1 == h.1 && near(g.2, h.2) && near(g.3, h.3) && (g.4 - h.4).abs() < CUBE && near(g.5, h.5);
    assert!(got.len() == hand.len() && got.iter().zip(hand).all(|(g, h)| same(g, h)), "{got:?}\nby hand {hand:?}");
}

/// Everything that must hold however the dumps are filled: what's dug at its swell is what's in them, none holds more than
/// its room, nothing goes in one before it opens, and none opens before what it waits for is dug or full.
pub(crate) fn holds(r: &Ran) {
    let d = r.at.dumps.as_ref().expect("dumps");
    let mut sent = vec![0.0; d.room.len()];
    for e in &r.s.events {
        let Some(t) = e.tip else { continue };
        sent[t.block] += t.loose;
        let f = &r.s.fills[t.block];
        assert!(f.opened.is_some_and(|o| o <= e.start + HOUR), "tipped before it opened");
        assert!(f.full.is_none_or(|x| x >= e.finish - HOUR), "tipped after it was full");
    }
    for (b, f) in r.s.fills.iter().enumerate() {
        assert!((f.loose - sent[b]).abs() < CUBE * d.room[b].max(1.0), "{}: {} in it, {} sent", d.block_words(b), f.loose, sent[b]);
        assert!(f.loose <= d.room[b] * (1.0 + 1e-9), "{} is over its room", d.block_words(b));
        assert_eq!(f.unused.is_some(), f.first.is_none(), "{}", d.block_words(b));
    }
    let mut dug = vec![0.0; r.at.plan.tasks.len()];
    r.s.events.iter().for_each(|e| dug[e.task] += e.quantity);
    for (t, task) in r.at.plan.tasks.iter().enumerate().filter(|(t, _)| !r.s.undone.contains(t)) {
        assert!((dug[t] - task.quantity).abs() < CUBE * task.quantity.max(1.0), "{} is dug whole", r.at.plan.task_words(t));
    }
    r.adds_up();
}

/// 100,000 BCM into a lift that holds 100,000 m³ and the one over it: the first takes 80,000 BCM and is full at 80 h, and
/// the last 20,000 goes in the second by 100 h.
#[test]
fn a_full_lift_opens_the_next_and_the_digging_goes_on() {
    let r = dumped(&[100_000.0], &[("1", "1", 100_000.0, 0.0), ("1", "2", 100_000.0, 0.0)]).run();
    are(&r, &[("1", "1 › 1", 0.0, 80.0, 80_000.0, 0.0), ("1", "1 › 2", 80.0, 100.0, 20_000.0, 0.0)]);
    let f = &r.s.fills;
    assert!(f[0].full == Some(80.0) && f[1].opened == Some(80.0) && f[1].full.is_none() && f[1].last == Some(100.0));
    assert!((f[0].loose - 100_000.0).abs() < CUBE && (f[1].loose - 25_000.0).abs() < CUBE);
    assert_eq!(r.s.events[1].why, Why::NextDump);
    assert!(r.s.undone.is_empty() && r.s.nowhere.is_empty());
    holds(&r);
    // Cut at 50 h and 90 h: 50,000, 40,000 and 10,000 BCM.
    let (done, _) = r.cut(&[0.0, 50.0, 90.0]);
    assert!([50_000.0, 40_000.0, 10_000.0].iter().zip(&done).all(|(a, b)| (a - b).abs() < CUBE), "{done:?}");
}

/// The same with the second strip opening 20 h after the first is full: EX1 stands from 80 h to 100 h and is done at 120 h.
#[test]
fn a_digger_with_nowhere_to_tip_stands_till_a_dump_opens() {
    let mut c = dumped(&[100_000.0], &[("1", "1", 100_000.0, 0.0), ("2", "1", 100_000.0, 0.0)]);
    c.releases = vec![["strip: 2", "", "", "strip: -1", "20 h", ""]];
    let r = c.run();
    are(&r, &[("1", "1 › 1", 0.0, 80.0, 80_000.0, 0.0), ("1", "2 › 1", 100.0, 120.0, 20_000.0, 20.0)]);
    holds(&r);
    // From 6 January, clock hour 120, in place of the lag: 40 h.
    c.releases = vec![["strip: 2", "", "", "", "", "2027-01-06"]];
    are(&c.run(), &[("1", "1 › 1", 0.0, 80.0, 80_000.0, 0.0), ("1", "2 › 1", 120.0, 140.0, 20_000.0, 40.0)]);
}

/// Tim's release: dump strip 1 opens once pit strip 2 is dug. EX1 digs strip 1 for it and has to wait for EX2, 10 h on
/// strip 2, which goes to strip 9.
#[test]
fn a_dump_strip_waits_for_the_dig_that_makes_its_room() {
    let mut c = dumped(&[10_000.0, 10_000.0], &[("1", "1", 100_000.0, 0.0), ("9", "1", 100_000.0, 0.0)]);
    c.units[1] = ["EX2", "", "", ""];
    c.rates = vec![["EX1", "Waste dig", "strip: 1", "1000"], ["EX2", "Waste dig", "strip: 2", "1000"]];
    c.loads = ["waste", "coal"];
    c.tips = vec![["", "strip: 1", "strip: 1", "", "", "", ""], ["", "strip: 2", "strip: 9", "", "", "", ""]];
    c.releases = vec![["strip: 1", "strip: 2", "Waste dig", "", "", ""]];
    let r = c.run();
    are(&r, &[("2", "9 › 1", 0.0, 10.0, 10_000.0, 0.0), ("1", "1 › 1", 10.0, 20.0, 10_000.0, 10.0)]);
    holds(&r);
    // Said from the dump's own strip, the same; two days later, 48 h more.
    c.releases = vec![["strip: 1", "strip: +1", "", "", "2 days", ""]];
    are(&c.run(), &[("2", "9 › 1", 0.0, 10.0, 10_000.0, 0.0), ("1", "1 › 1", 58.0, 68.0, 10_000.0, 58.0)]);
}

/// Two dumps, strip 2 on a 15 minute cycle and strip 1 on the 30: the nearest is filled first, 10,000 m³ or 8 h, on half
/// the trucks; in the table's order, strip 1. A line above for strip 1 beats both.
#[test]
fn the_shortest_haul_is_first_unless_a_line_or_an_order_says_so() {
    let mut c = dumped(&[12_000.0], &[("1", "1", 10_000.0, 0.0), ("2", "1", 10_000.0, 0.0)]);
    c.cycles = vec![["", "Waste dig", "", "", "", "15"], ["", "", "", "", "", "30"]];
    c.cycle_dumps = vec!["strip: 2", ""];
    let near_first = [("1", "2 › 1", 0.0, 8.0, 8_000.0, 0.0), ("1", "1 › 1", 8.0, 12.0, 4_000.0, 0.0)];
    let far_first = [("1", "1 › 1", 0.0, 8.0, 8_000.0, 0.0), ("1", "2 › 1", 8.0, 12.0, 4_000.0, 0.0)];
    let r = c.run();
    are(&r, &near_first);
    let trucks: Vec<f64> = r.s.events.iter().map(|e| e.haul.unwrap().trucks).collect();
    assert!((trucks[0] - 2.5).abs() < 1e-12 && (trucks[1] - 5.0).abs() < 1e-12, "{trucks:?}");
    holds(&r);
    // The loader table goes by the nearest it may go to.
    let h = r.at.haulage.as_ref().unwrap();
    assert!((h.loading(&r.at.plan, &r.at.reach)[0].minutes.unwrap() - 15.0).abs() < 1e-12);
    assert_eq!(h.row_fits(&r.at.plan, &r.at.reach).iter().map(|r| r.blocks).collect::<Vec<_>>(), [1, 1]);
    c.tips = vec![["", "", "", "", "", "order", ""]];
    are(&c.run(), &far_first);
    c.tips = vec![["", "", "strip: 1", "", "", "", ""], [""; 7]];
    are(&c.run(), &far_first);
    // Strip 1's line stops after 1 January: at 24 h, but only as a dump block is chosen, so it's no matter here.
    c.tips = vec![["", "", "strip: 1", "2027-01-02", "", "", ""], ["", "", "", "", "", "", ""]];
    are(&c.run(), &near_first);
}

/// Low to low: pit strips at 10 m and 60 m, dumps at 55 m and 15 m.
#[test]
fn low_waste_goes_to_the_low_dump_and_high_to_the_high() {
    let mut c = dumped(&[8_000.0, 8_000.0], &[("1", "1", 50_000.0, 55.0), ("2", "1", 50_000.0, 15.0)]);
    c.scheduled.columns.push(TableColumn::number("centroid_z", "m", vec![Some(10.0), Some(60.0)]));
    c.tips = vec![["", "", "", "", "", "low to low", ""]];
    are(&c.run(), &[("1", "2 › 1", 0.0, 8.0, 8_000.0, 0.0), ("2", "1 › 1", 8.0, 16.0, 8_000.0, 0.0)]);
    c.tips[0][5] = "low to low: RL";
    assert!(c.refused().contains("low to low goes by RL, which the scheduled table hasn't"), "{}", c.refused());
}

/// Room for 8,000 of 10,000 BCM: EX1 digs 8 h of it and stands for good, and the next strip is never started. A lift with
/// nothing in it says what it waited for.
#[test]
fn when_the_dumps_are_full_the_digging_stops_and_says_so() {
    let c = dumped(&[10_000.0, 5_000.0], &[("1", "1", 10_000.0, 0.0)]);
    let r = c.run();
    are(&r, &[("1", "1 › 1", 0.0, 8.0, 8_000.0, 0.0)]);
    assert_eq!((r.s.undone.len(), r.s.nowhere.len()), (2, 2));
    let said = c.check().lines.iter().find(|l| l.title.starts_with("Dumps")).unwrap().said.clone();
    assert!(said.contains("It makes 18,750 m³, 8,750 more than there's room for"), "{said}");

    let mut c = dumped(&[10_000.0], &[("1", "1", 50_000.0, 0.0), ("1", "2", 50_000.0, 0.0), ("2", "1", 50_000.0, 0.0), ("3", "1", 50_000.0, 0.0), ("4", "1", 50_000.0, 0.0), ("5", "1", 0.0, 0.0)]);
    c.tips = vec![["", "", "strip: 1-3, 5", "", "", "", ""]];
    c.releases = vec![["strip: 3", "strip: 1", "", "", "3 days", ""]];
    let r = c.run();
    let why: Vec<Option<Unused>> = r.s.fills.iter().map(|f| f.unused).collect();
    assert_eq!(why, [None, Some(Unused::AfterDump { row: None, block: 0 }), Some(Unused::NotNeeded), Some(Unused::Later(82.0)), Some(Unused::NoLine), Some(Unused::NoRoom)]);
    let d = r.at.dumps.as_ref().unwrap();
    let words = |b: usize| d.why(&r.at.plan, &r.s.fills[b]).unwrap();
    assert_eq!(words(1), "Not open: 1 › 1 below it isn't full.");
    assert_eq!(words(3), "Not open until 2027-01-04 10:00, after the last task.");
    let t = d.table(&r.at.plan, &r.s.fills);
    assert!(t.check().is_ok() && t.rows() == 6);
}

/// EX1 leaves after 1 January. Its dump is full at 8 h and the next opens on the 3rd, so once it's found it would leave
/// 10,000 BCM part dug it takes the 5,000 instead, and the rest is left whole.
#[test]
fn a_task_it_would_leave_standing_is_passed_over() {
    let mut c = dumped(&[10_000.0, 5_000.0], &[("1", "1", 10_000.0, 0.0), ("2", "1", 90_000.0, 0.0)]);
    c.units[0][3] = "2027-01-01";
    c.releases = vec![["strip: 2", "", "", "", "", "2027-01-03"]];
    let r = c.run();
    are(&r, &[("2", "1 › 1", 0.0, 5.0, 5_000.0, 0.0)]);
    assert_eq!(r.s.undone.len(), 1);
    holds(&r);
}

/// 10,000 BCM over 5,000 t, 4,000 BCM of it in the first dump block. The coal waits for all of the waste, 10 h; let start
/// with 60 % of it, for 6 h, which is dug in the second piece.
#[test]
fn what_follows_waits_for_the_last_piece_or_the_share_wherever_it_is() {
    let mut c = dumped(&[0.0], &[("1", "1", 5_000.0, 0.0), ("2", "1", 50_000.0, 0.0)]);
    c.scheduled = crate::trucks_cases::strips(&[(10_000.0, 5_000.0)]);
    for limit in [false, true] {
        c.limit = limit;
        for (rules, coal) in [(vec![], 10.0), (vec![["process order", "60 %", ""]], 6.0), (vec![["process order", "20 %", ""]], 2.0)] {
            c.rules = rules;
            let r = c.run();
            assert_eq!(r.s.events.iter().filter(|e| e.unit == 0).count(), 2);
            r.is(1, 0, (coal, coal + 10.0, 0.0));
            holds(&r);
        }
    }
}

/// On 4 trucks EX1 digs 4/5 of its hours: 8,000 BCM fills the first block in 10 h, and it's 2.5 h on the next 2,000. While
/// it stands for a dump, EX2 has its trucks.
#[test]
fn short_of_trucks_a_piece_takes_longer_and_a_stood_digger_lets_its_go() {
    for share in TruckShare::ALL {
        let mut c = dumped(&[10_000.0], &[("1", "1", 10_000.0, 0.0), ("2", "1", 50_000.0, 0.0)]);
        (c.limit, c.share) = (true, share);
        c.trucks[0][2] = "4";
        let r = c.run();
        are(&r, &[("1", "1 › 1", 0.0, 10.0, 8_000.0, 0.0), ("1", "2 › 1", 10.0, 12.5, 2_000.0, 0.0)]);
        r.is(0, 0, (0.0, 10.0, 2.0));
        holds(&r);
    }
    // Evenly on 5 trucks, EX1 and EX2 dig half their hours: EX1's block of 5,000 m³ takes 4,000 BCM and is full at 8 h. EX2
    // has all 5 from then: 6,000 left of its 10,000 at 8 h, done at 14 h. EX1's next opens on the 2nd: 24 h to 30 h.
    let mut c = dumped(&[10_000.0, 10_000.0], &[("1", "1", 5_000.0, 0.0), ("2", "1", 50_000.0, 0.0), ("3", "1", 50_000.0, 0.0)]);
    (c.limit, c.share) = (true, TruckShare::Evenly);
    c.trucks[0][2] = "5";
    c.units[1] = ["EX2", "", "", ""];
    c.rates = vec![["EX1", "Waste dig", "strip: 1", "1000"], ["EX2", "Waste dig", "strip: 2", "1000"]];
    c.tips = vec![["", "strip: 1", "strip: 1, 3", "", "", "", ""], ["", "strip: 2", "strip: 2", "", "", "", ""]];
    c.releases = vec![["strip: 3", "", "", "", "", "2027-01-02"]];
    let r = c.run();
    are(&r, &[("1", "1 › 1", 0.0, 8.0, 4_000.0, 0.0), ("2", "2 › 1", 0.0, 14.0, 10_000.0, 0.0), ("1", "3 › 1", 24.0, 30.0, 6_000.0, 16.0)]);
    holds(&r);
}

/// Twelve pit strips, three diggers and a loader, four dump strips of three lifts, a strip opening behind each three dug:
/// whatever the trucks and however they're shared it all adds up, and with trucks to spare the limit changes nothing. Waste
/// nothing says where to tip is dug as it would be with no dumps, to the last bit.
#[test]
fn a_pit_full_of_dumps_adds_up() {
    let of: Vec<(f64, f64)> = (0..12).map(|i| (7_000.0 + 1_300.0 * f64::from(i * 5 % 7), 900.0 + 170.0 * f64::from(i * 3 % 5))).collect();
    let strip = ["1", "2", "3", "4"];
    let blocks: Vec<(&str, &str, f64, f64)> = (0..12).map(|i| (strip[i / 3], ["1", "2", "3"][i % 3], 11_000.0 + 2_100.0 * ((i * 7 % 5) as f64), 0.0)).collect();
    let mut c = dumped(&[0.0], &blocks);
    c.scheduled = crate::trucks_cases::strips(&of);
    c.units = vec![["EX1", "", "", ""], ["LD1", "", "", ""], ["EX2", "", "", ""], ["EX3", "", "", ""]];
    c.rates = vec![["EX1", "Waste dig", "", "1000"], ["LD1", "Coal dig", "", "500"], ["EX2", "Waste dig", "", "700"], ["EX3", "Waste dig", "", "450"]];
    c.calendars = vec![["Site", "2027-01-01", "20", "90"]];
    c.cycles = vec![["", "Waste dig", "", "", "", "18"], ["", "Waste dig", "", "", "", "27"], ["", "", "", "", "", "35"]];
    c.cycle_dumps = vec!["strip: 1-2", "strip: 3", ""];
    c.releases = vec![["strip: 2", "strip: 3", "", "", "", ""], ["strip: 3", "strip: 6", "", "", "1 day", ""], ["strip: 4", "strip: 9", "", "", "", ""]];
    let free = c.run();
    holds(&free);
    let several = |r: &Ran| r.s.events.iter().filter(|e| e.why == Why::NextDump).count();
    assert!(several(&free) >= 5 && free.s.events.iter().any(|e| e.stood > 0.0), "{} next dumps", several(&free));
    let when = |r: &Ran| r.s.events.iter().map(|e| (e.task, e.start.to_bits(), e.finish.to_bits(), e.tip)).collect::<Vec<_>>();
    for share in TruckShare::ALL {
        c.share = share;
        for trucks in ["4", "7", "11", "400"] {
            c.limit = true;
            c.trucks[0][2] = trucks;
            let r = c.run();
            holds(&r);
            if trucks == "400" {
                let (mut a, mut b) = (when(&r), when(&free));
                a.sort_by_key(|x| (x.0, x.1));
                b.sort_by_key(|x| (x.0, x.1));
                let off = a.iter().zip(&b).filter(|(a, b)| a.0 != b.0 || !near(f64::from_bits(a.1), f64::from_bits(b.1)) || !near(f64::from_bits(a.2), f64::from_bits(b.2)) || a.3.map(|t| t.block) != b.3.map(|t| t.block)).count();
                assert_eq!((a.len(), off), (b.len(), 0));
            }
        }
    }
    // Where waste goes read, and nothing on its lines: as with none.
    c.limit = false;
    c.tips = vec![["", "strip: 1", "", "2030-01-01", "", "", ""]];
    let r = c.run();
    let last = r.s.events.iter().find(|e| e.tip.is_some()).expect("strip 1's waste");
    assert_eq!((r.at.line.start + chrono::Duration::days(last.start as i64 / 24)).to_string(), "2030-01-01", "it waits for its line to start");
    c.tips = vec![["Waste dig", "Scheduled\\Coal\\tonnes: 900", "", "", "", "", ""]];
    c.scheduled = crate::trucks_cases::strips(&of.iter().map(|x| (if x.1 == 900.0 { 0.0 } else { x.0 }, x.1)).collect::<Vec<_>>());
    let read = c.run();
    assert!(read.at.dumps.is_some() && read.s.events.iter().all(|e| e.tip.is_none()));
    c.dumps = None;
    c.cycle_dumps.clear();
    c.cycles = vec![["", "", "", "", "", "35"]];
    assert_eq!(when(&read), when(&c.run()));
}

/// Strip 1's dump opens on 2 January. With advance on EX1 digs strip 2 meanwhile, 10 h; with it off it waits for strip 1.
#[test]
fn a_line_with_advance_off_waits_for_its_next_tasks_dump() {
    let mut c = dumped(&[10_000.0, 10_000.0], &[("1", "1", 90_000.0, 0.0), ("2", "1", 90_000.0, 0.0)]);
    c.tips = vec![["", "strip: 1", "strip: 1", "", "", "", ""], ["", "strip: 2", "strip: 2", "", "", "", ""]];
    c.releases = vec![["strip: 1", "", "", "", "", "2027-01-02"]];
    c.paths = vec![["EX1", "1", "Waste dig", "", "yes"]];
    are(&c.run(), &[("2", "2 › 1", 0.0, 10.0, 10_000.0, 0.0), ("1", "1 › 1", 24.0, 34.0, 10_000.0, 14.0)]);
    c.paths[0][4] = "no";
    are(&c.run(), &[("1", "1 › 1", 24.0, 34.0, 10_000.0, 24.0), ("2", "2 › 1", 34.0, 44.0, 10_000.0, 0.0)]);
}

#[test]
fn dumps_that_cannot_open_or_do_not_read_are_refused() {
    let of = [("1", "1", 10_000.0, 0.0), ("1", "2", 10_000.0, 0.0), ("2", "1", 10_000.0, 0.0)];
    let c = dumped(&[10_000.0], &of);
    let refused = |f: &dyn Fn(&mut Case)| {
        let mut c = c.clone();
        f(&mut c);
        c.refused()
    };
    let is = |said: String, words: &str| assert!(said.contains(words), "{said}\nnot: {words}");
    is(refused(&|c| c.releases = vec![["strip: 1", "", "", "strip: 2", "", ""], ["strip: 2", "", "", "strip: 1", "", ""]]), "dumps wait for each other to be full");
    is(refused(&|c| c.releases = vec![["strip: 2", "", "", "", "", ""]]), "says nothing to wait for");
    is(refused(&|c| c.releases = vec![["strip: 2", "strip: 1", "", "", "50 %", ""]]), "its lag is in days or h");
    is(refused(&|c| c.releases = vec![["strip: 7", "strip: 1", "", "", "", ""]]), "nothing in the table is strip: 7");
    // Dump strip 2 has no pit strip 2 beside it.
    is(refused(&|c| c.releases = vec![["", "strip: same", "", "", "", ""]]), "there's none of that name there. They are 1");
    is(refused(&|c| c.tips = vec![["Coal dig", "", "", "", "", "", ""]]), "a dump is filled by volume");
    is(refused(&|c| c.tips = vec![["", "", "", "", "", "nearest", ""]]), "shortest, order or low to low");
    is(refused(&|c| c.tips = vec![["", "", "", "", "", "", "0.8"]]), "1 or more");
    is(refused(&|c| c.tips = vec![["", "bench: 4", "", "", "", "", ""]]), "names bench, which the table hasn't");
    is(refused(&|c| c.dumps.as_mut().unwrap().columns.remove(2).name.clear()), "has no volume");
    is(refused(&|c| (c.dumps, c.cycle_dumps, c.limit) = (None, vec!["strip: 1", ""], true)), "the scenario has no dumps");
    // Dumps and no word of what goes to them is only said.
    let mut none = c.clone();
    none.tips.clear();
    let line = none.check().lines.into_iter().find(|l| l.title.starts_with("Dumps")).unwrap();
    assert!(line.ok && line.said.contains("nothing is tipped"), "{}", line.said);
    assert!(none.run().s.fills == Vec::<Fill>::new());
}

/// A run as the Dumps page reads it back, and the cubes spoken for in each dump block by a clock hour, but by the piece
/// sent at that hour.
fn read_back(r: &Ran, at: f64) -> (RanDumps, Vec<f64>) {
    let mut ran = RanDumps { finished: vec![None; r.at.plan.tasks.len()], full: r.s.fills.iter().map(|f| f.full).collect() };
    let mut taken = vec![0.0; r.s.fills.len()];
    for e in &r.s.events {
        ran.finished[e.task] = Some(ran.finished[e.task].map_or(e.finish, |f: f64| f.max(e.finish)));
        if let Some(t) = e.tip.filter(|_| e.start < at) {
            taken[t.block] += t.loose;
        }
    }
    r.s.undone.iter().for_each(|&t| ran.finished[t] = None);
    (ran, taken)
}

fn choices(r: &Ran, task: usize, at: f64) -> Vec<Choice> {
    let (ran, taken) = read_back(r, at);
    r.at.dumps.as_ref().unwrap().choices(&r.at.plan, r.at.haulage.as_deref(), &ran, &taken, Sent { unit: 0, task, at })
}

/// The digger that stands 20 h: at the start strip 2's dump waits for strip 1's to be full, at 90 h it's settling, and at
/// 100 h it's the one open.
#[test]
fn each_load_says_why_the_other_dumps_were_shut() {
    let mut c = dumped(&[100_000.0], &[("1", "1", 100_000.0, 0.0), ("2", "1", 100_000.0, 0.0)]);
    c.releases = vec![["strip: 2", "", "", "strip: -1", "20 h", ""]];
    let r = c.run();
    let d = r.at.dumps.as_ref().unwrap();
    let shut = |at: f64| choices(&r, 0, at).into_iter().map(|c| c.shut).collect::<Vec<_>>();
    assert_eq!(shut(0.0), [None, Some(Shut::Dump { row: Some(1), block: 0, until: Some(80.0) })]);
    assert_eq!(shut(90.0), [Some(Shut::Full), Some(Shut::Settling { row: Some(1), until: 100.0 })]);
    assert_eq!(shut(100.0), [Some(Shut::Full), None]);
    let words = |at: f64, k: usize| d.shut_words(&r.at.plan, &shut(at)[k].unwrap());
    assert_eq!(words(0.0, 1), "1 › 1 wasn't full until 2027-01-04 08:00 (releases row 1)");
    assert_eq!(words(90.0, 1), "Settling until 2027-01-05 04:00 (releases row 1)");
    let left: Vec<f64> = choices(&r, 0, 100.0).iter().map(|c| c.left).collect();
    assert!(left[0].abs() < CUBE && (left[1] - 100_000.0).abs() < CUBE, "{left:?}");

    // Of two things it waits for, the later is why; what was never done is said so.
    c.releases = vec![["strip: 2", "", "", "", "", "2027-01-02"], ["strip: 2", "", "", "strip: 1", "", ""]];
    let r = c.run();
    assert_eq!(choices(&r, 0, 0.0)[1].shut, Some(Shut::Dump { row: Some(2), block: 0, until: Some(80.0) }));
    let mut c = dumped(&[10_000.0], &[("1", "1", 50_000.0, 0.0), ("1", "2", 50_000.0, 0.0), ("2", "1", 0.0, 0.0), ("3", "1", 50_000.0, 0.0)]);
    c.releases = vec![["strip: 3", "", "", "", "", "2027-02-01"]];
    let r = c.run();
    let got: Vec<Option<Shut>> = choices(&r, 0, 0.0).into_iter().map(|c| c.shut).collect();
    assert_eq!(got, [None, Some(Shut::Dump { row: None, block: 0, until: None }), Some(Shut::NoRoom), Some(Shut::NotBefore { row: 1, until: 744.0 })]);
    assert_eq!(r.at.dumps.as_ref().unwrap().shut_words(&r.at.plan, &got[1].unwrap()), "1 › 1 was never full, the one below it");
}

/// The two dumps on 15 and 30 minutes, a line above for strip 1 from 2 January only: on the 1st that line is off, and its
/// dump is still had by the line below.
#[test]
fn a_load_s_dumps_have_their_minutes_and_the_line_that_lets_it() {
    let mut c = dumped(&[12_000.0], &[("1", "1", 10_000.0, 0.0), ("2", "1", 10_000.0, 0.0)]);
    c.cycles = vec![["", "Waste dig", "", "", "", "15"], ["", "", "", "", "", "30"]];
    c.cycle_dumps = vec!["strip: 2", ""];
    c.tips = vec![["", "", "strip: 1", "2027-01-02", "", "", ""], [""; 7]];
    let r = c.run();
    let got: Vec<(usize, usize, bool, Option<f64>)> = choices(&r, 0, 0.0).iter().map(|c| (c.block, c.row, c.on, c.minutes)).collect();
    assert_eq!(got, [(0, 2, true, Some(30.0)), (1, 2, true, Some(15.0))]);
    c.tips = vec![["", "", "strip: 1", "2027-01-02", "", "", ""], ["", "", "strip: 2", "", "", "", ""]];
    let r = c.run();
    let got: Vec<(usize, usize, bool)> = choices(&r, 0, 0.0).iter().map(|c| (c.block, c.row, c.on)).collect();
    assert_eq!(got, [(1, 2, true), (0, 1, false)], "the line that's on first");
}

/// Strips of 10,000, 20,000 and 30,000 BCM: the first line has strip 1 at 1.5, the second strips 1 and 2 at 1.25, and
/// nothing has strip 3.
#[test]
fn each_line_says_what_it_sends_and_each_release_what_it_opens() {
    let mut c = dumped(&[10_000.0, 20_000.0, 30_000.0], &[("1", "1", 50_000.0, 0.0), ("2", "1", 40_000.0, 0.0), ("2", "2", 40_000.0, 0.0), ("3", "1", 9_000.0, 0.0)]);
    c.tips = vec![["", "strip: 1", "strip: 1", "", "", "", "1.5"], ["", "strip: 1-2", "", "", "", "", ""]];
    c.releases = vec![["strip: 2-3", "strip: same", "", "", "", ""], ["strip: 3", "", "", "strip: -1", "", ""]];
    let r = c.run();
    let d = r.at.dumps.as_ref().unwrap();
    let f = d.line_fits(&r.at.plan);
    assert_eq!(f.iter().map(|f| (f.row, f.tasks, f.first, f.blocks)).collect::<Vec<_>>(), [(1, 1, 1, 1), (2, 2, 1, 4)]);
    let hand = [(10_000.0, 15_000.0, 50_000.0), (20_000.0, 25_000.0, 139_000.0)];
    assert!(f.iter().zip(hand).all(|(f, h)| (f.bcm - h.0).abs() < CUBE && (f.loose - h.1).abs() < CUBE && (f.room - h.2).abs() < CUBE), "{f:?}");
    let none = d.unsent(&r.at.plan);
    assert!(none.len() == 1 && none[0].tasks.len() == 1 && (none[0].bcm - 30_000.0).abs() < CUBE, "{none:?}");
    let o = d.release_opens(&r.at.plan, 3);
    assert_eq!(o.iter().map(|o| (o.row, o.blocks, o.dumps, o.places)).collect::<Vec<_>>(), [(1, 3, 0, 2), (2, 1, 2, 1)]);
    assert_eq!(o[0].said[0], ("2".into(), "Waste dig on 2 › B1 › U".into()));
    assert_eq!(o[1].said, [("3 › 1".into(), "2 full".into())]);
    assert_eq!(d.unheld(), 1);
}

/// A large mine's size: 100 strips of 700 blocks and two seams (280,000 tasks), ten diggers and five loaders short of
/// trucks, into 10,000 dump blocks: each dump strip opens eight strips behind the digging, ten lifts high.
#[test]
#[ignore = "a timing"]
fn timing_dumps_at_the_large_mine_s_size() {
    const EX: [&str; 10] = ["EX1", "EX2", "EX3", "EX4", "EX5", "EX6", "EX7", "EX8", "EX9", "EX10"];
    const LD: [&str; 5] = ["LD1", "LD2", "LD3", "LD4", "LD5"];
    let words = |f: &dyn Fn(usize) -> usize| (0..10_000).map(|i| Some((f(i) + 1).to_string())).collect::<Vec<_>>();
    // 1,400 million BCM at 1.25 is 1,750 million m³: room for 1,850.
    let mut table = Table {
        columns: vec![TableColumn::text("Strip", words(&|i| i / 100)), TableColumn::text("Block", words(&|i| i / 10 % 10)), TableColumn::text("Lift", words(&|i| i % 10)), TableColumn::number("room", "m³", vec![Some(185_000.0); 10_000])],
        ..Table::default()
    };
    table.start_levels(vec![TableLevel::new("Strip"), TableLevel::new("Block"), TableLevel::new("Lift")]);
    let mut c = case(&[], "60");
    c.scheduled = crate::tasks::tests::strip_table(100, 700);
    c.units = EX.iter().chain(&LD).map(|u| [*u, "", "", ""]).collect();
    c.rates = EX.iter().map(|u| [*u, "Waste dig", "", "3000"]).chain(LD.iter().map(|u| [*u, "Coal dig", "", "2000"])).collect();
    c.share = TruckShare::Soonest;
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    for with in ["no dumps", "dumps", "a ramp up them"] {
        if with != "no dumps" {
            c.dumps = Some(table.clone());
            c.tips = vec![["", "", "", "", "", "", ""]];
            c.releases = vec![["", "strip: -8", "", "", "", ""]];
            c.cycles = vec![["", "Waste dig", "", "", "", "18"], ["", "Waste dig", "", "", "", "27"], ["", "", "", "", "", "30"]];
            c.cycle_dumps = vec!["strip: 1-30", "strip: 31-60", ""];
        }
        if with == "a ramp up them" {
            c.ramps = vec![["", "Dump road", "blocks 1 to 10"]];
        }
        let t = std::time::Instant::now();
        let read = c.check();
        assert!(read.ready(), "{}", read.refusal());
        let checked = ms(t);
        let at = read.prepared.unwrap();
        let t = std::time::Instant::now();
        let s = crate::sequence::sequence_with(&at.plan, &at.reach, &at.clocks, &at.line, at.haulage.as_deref(), true, at.dumps.as_deref());
        println!("{with}: {} tasks, {} pieces, {} left, checked in {checked:.0} ms, run in {:.0} ms", at.plan.tasks.len(), s.events.len(), s.undone.len(), ms(t));
    }
}
