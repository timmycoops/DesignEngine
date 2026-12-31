//! The least truck time a run's loads could have taken (decision 0139, DH6), by hand and against every way there is given to the solver at once.
//! Truck hours are held to a millionth of an hour.

use crate::blend::{Lp, Solver};
use crate::blend_highs::Highs;
use crate::dumps::{RanDumps, Sent, Shut};
use crate::dumps_cases::{dumped, dumps, holds};
use crate::haul_best::{Best, Hauled, Offers};
use crate::trucks_cases::{Case, Ran};

const NEAR: f64 = 1e-6;

/// The run's loads, what's left in each dump block, and when each opened.
fn loads(r: &Ran) -> (Vec<Hauled>, Vec<f64>, Vec<Option<f64>>) {
    let of = |e: &crate::sequence::Event| {
        let (h, t) = (e.haul?, e.tip?);
        Some(Hauled { unit: e.unit, task: e.task, start: e.start, to: t.block, bcm: e.quantity, loose: t.loose, minutes: h.minutes, hours: h.trucks * e.worked, up: None })
    };
    let d = r.at.dumps.as_ref().unwrap();
    (r.s.events.iter().filter_map(of).collect(), d.room.iter().zip(&r.s.fills).map(|(room, f)| room - f.loose).collect(), r.s.fills.iter().map(|f| f.opened).collect())
}

fn best(r: &Ran) -> (Vec<Hauled>, Best) {
    let (loads, spare, opened) = loads(r);
    let offers = Offers::new(r.at.dumps.as_ref().unwrap(), r.at.haulage.as_ref().unwrap(), &r.at.plan, &opened);
    let b = offers.best(&loads, &spare, &Highs).unwrap();
    keeps(&loads, &spare, &b);
    (loads, b)
}

/// The best sends no more of a load away than there is, fills no block over its room and isn't worse than the run.
fn keeps(loads: &[Hauled], spare: &[f64], b: &Best) {
    let mut left = spare.to_vec();
    let mut away = vec![0.0; loads.len()];
    for m in &b.moved {
        let l = &loads[m.load];
        away[m.load] += m.bcm;
        left[l.to] += m.bcm * l.loose / l.bcm;
        left[m.to] -= m.bcm * l.loose / l.bcm;
    }
    assert!(left.iter().all(|x| *x > -1e-3), "over its room: {left:?}");
    assert!(away.iter().zip(loads).all(|(a, l)| *a < l.bcm + 1e-3), "more than was dug: {away:?}");
    assert!(b.least <= b.hours + NEAR && b.least > 0.0);
    assert!((b.least - b.floor).abs() < 1e-5 * b.hours, "settled");
    assert!((b.moved.iter().map(|m| m.saved).sum::<f64>() - (b.hours - b.least)).abs() < NEAR);
}

fn near(got: f64, hand: f64) {
    assert!((got - hand).abs() < NEAR, "{got}, by hand {hand}");
}

/// Two strips of 10,000 BCM, 100 loads each. The near dump holds one: 10 minutes from either. The far one is 12 minutes from strip 1
/// and 30 from strip 2.
fn swapped() -> Case {
    let mut c = dumped(&[10_000.0, 10_000.0], &[("Near", "1", 12_500.0, 0.0), ("Far", "1", 50_000.0, 0.0)]);
    c.cycles = vec![["", "Waste dig", "", "", "", "10"], ["", "Waste dig", "strip: 1", "", "", "12"], ["", "Waste dig", "", "", "", "30"], ["", "Coal dig", "", "", "", "24"]];
    c.cycle_dumps = vec!["strip: Near", "", "", ""];
    c
}

/// Strip 1 is dug first and takes the near dump, so strip 2 goes far: 100 x 40 / 60 is 66.667 truck hours. The other way round is 100 x 22 / 60,
/// 36.667: strip 1's 2 more minutes make the room that saves strip 2 its 20.
#[test]
fn the_first_dug_takes_the_room_the_next_needed_more() {
    let r = swapped().run();
    holds(&r);
    let (loads, b) = best(&r);
    near(b.hours, 4000.0 / 60.0);
    near(b.least, 2200.0 / 60.0);
    let mut moved: Vec<(usize, usize, f64)> = b.moved.iter().map(|m| (loads[m.load].task, m.to, m.saved)).collect();
    moved.sort_by_key(|m| m.0);
    assert_eq!(moved.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), [(0, 1), (1, 0)]);
    near(moved[0].2, -200.0 / 60.0);
    near(moved[1].2, 2000.0 / 60.0);

    // A period at a time there's nothing to swap with: strip 1 has the nearest there is, and strip 2 finds it full.
    let (loads, spare, opened) = self::loads(&r);
    let offers = Offers::new(r.at.dumps.as_ref().unwrap(), r.at.haulage.as_ref().unwrap(), &r.at.plan, &opened);
    let first = offers.best_of(&loads, &[(0, 1.0)], &[0.0, 50_000.0], &Highs).unwrap();
    let next = offers.best_of(&loads, &[(1, 1.0)], &spare, &Highs).unwrap();
    near(first.least, 1000.0 / 60.0);
    near(next.least, 3000.0 / 60.0);
    // Half of each: half of the saving.
    let half = offers.best_of(&loads, &[(0, 0.5), (1, 0.5)], &[6_250.0, 43_750.0], &Highs).unwrap();
    near(half.hours, 2000.0 / 60.0);
    near(half.least, 1000.0 / 60.0);
}

/// The same with the near dump opening once strip 1 is dug: strip 1 had only the far one, so the run is the best there is.
#[test]
fn a_dump_not_open_yet_isnt_offered() {
    let mut c = swapped();
    c.releases = vec![["strip: Near", "strip: 1", "", "", "", ""]];
    let (_, b) = best(&c.run());
    near(b.hours, 2200.0 / 60.0);
    near(b.least, b.hours);
    assert!(b.moved.is_empty());
}

/// A line that keeps strip 2 off the near dump holds in the best too; and a line sending it to the far one first, with the near
/// one next, is an order the best needn't keep.
#[test]
fn the_best_sends_waste_only_where_a_line_lets_it() {
    let mut c = swapped();
    c.tips = vec![["", "strip: 1", "", "", "", "", ""], ["", "strip: 2", "strip: Far", "", "", "", ""]];
    let (_, b) = best(&c.run());
    near(b.hours, 4000.0 / 60.0);
    near(b.least, b.hours);
    c.tips = vec![["", "", "strip: Far", "", "", "", ""], ["", "", "", "", "", "", ""]];
    let (_, b) = best(&c.run());
    near(b.hours, 4200.0 / 60.0);
    near(b.least, 2200.0 / 60.0);
}

/// The near dump has room for half as much again at 1.25, and strip 2's line makes 1.5 m³ a BCM: strip 1 leaves 3,125 m³, which
/// strip 2 fills with 2,083.333 BCM, its other 7,916.667 going far. The best has all of strip 2 in it, 15,000 m³, and 500 BCM of strip 1.
#[test]
fn room_goes_by_each_lines_swell() {
    let mut c = swapped();
    c.dumps = Some(dumps(&[("Near", "1", 15_625.0, 0.0), ("Far", "1", 50_000.0, 0.0)]));
    c.tips = vec![["", "strip: 1", "", "", "", "", "1.25"], ["", "strip: 2", "", "", "", "", "1.5"]];
    let (_, b) = best(&c.run());
    let near_bcm = 3_125.0 / 1.5;
    near(b.hours, (100.0 * 10.0 + near_bcm / 100.0 * 10.0 + (10_000.0 - near_bcm) / 100.0 * 30.0) / 60.0);
    near(b.least, (5.0 * 10.0 + 95.0 * 12.0 + 100.0 * 10.0) / 60.0);
}

/// A pit of strips, two diggers and dumps in lifts, by the same made-up times each run: the best is what the solver makes of
/// every way at once, and the dumps offered are those the Dumps page says were open.
#[test]
fn a_pits_best_is_that_of_every_way_at_once() {
    const MINUTES: [&str; 7] = ["11", "14", "19", "23", "28", "35", "41"];
    let mut better = 0;
    for turn in 0..12usize {
        let waste: Vec<f64> = (0..12).map(|i| 5_000.0 + 1_100.0 * ((i * 5 + turn) % 7) as f64).collect();
        let of = ["1", "2", "3", "4"];
        let blocks: Vec<(&str, &str, f64, f64)> = of.iter().flat_map(|s| ["1", "2"].map(|l| (*s, l, 17_000.0, 0.0))).collect();
        let mut c = dumped(&waste, &blocks);
        c.units[1] = ["EX2", "", "", ""];
        c.rates = vec![["EX1", "Waste dig", "", "1000"], ["EX2", "Waste dig", "", "700"]];
        c.loads = ["waste", "coal"];
        c.releases = vec![["strip: 4", "strip: 3", "", "", "", ""]];
        let strips = ["strip: 1-3", "strip: 4-6", "strip: 7-9", "strip: 10-12"];
        (c.cycles, c.cycle_dumps) = (Vec::new(), Vec::new());
        for (i, strip) in strips.iter().enumerate() {
            for (j, dump) in ["strip: 1", "strip: 2", "strip: 3", "strip: 4"].iter().enumerate() {
                c.cycles.push(["", "Waste dig", strip, "", "", MINUTES[(i * 3 + j * 5 + turn * (i + j + 1)) % 7]]);
                c.cycle_dumps.push(dump);
            }
        }
        let r = c.run();
        holds(&r);
        let (loads, b) = best(&r);
        let every = all_at_once(&r, &loads);
        // Settled to a hundred-thousandth of the truck hours.
        assert!((b.least - every).abs() < 1e-5 * b.hours, "{}, every way at once {every}", b.least);
        better += usize::from(b.least < b.hours - 1.0);
    }
    assert!(better > 4, "{better} of 12 runs could be bettered: the pit tests nothing");
}

/// The least truck hours with every way given at once: from the Dumps page's own reading of what was open to each load.
fn all_at_once(r: &Ran, loads: &[Hauled]) -> f64 {
    let d = r.at.dumps.as_ref().unwrap();
    let mut ran = RanDumps { finished: vec![None; r.at.plan.tasks.len()], full: r.s.fills.iter().map(|f| f.full).collect() };
    r.s.events.iter().for_each(|e| ran.finished[e.task] = Some(ran.finished[e.task].unwrap_or(0.0).max(e.finish)));
    let none = vec![0.0; d.room.len()];
    let (mut gain, mut rows) = (Vec::new(), Vec::<(Vec<(usize, f64)>, f64)>::new());
    rows.extend(d.room.iter().map(|x| (Vec::new(), *x)));
    // Every BCM goes somewhere, as going nowhere gains nothing and a load is worth more than any haul.
    const WORTH: f64 = 1e3;
    for l in loads {
        let a_minute = l.hours / l.bcm / l.minutes;
        let part = rows.len();
        rows.push((Vec::new(), l.bcm));
        for c in d.choices(&r.at.plan, r.at.haulage.as_deref(), &ran, &none, Sent { unit: l.unit, task: l.task, at: l.start }) {
            // One full by then had been open: a load before it may leave it the room.
            if c.on && matches!(c.shut, None | Some(Shut::Full)) {
                rows[part].0.push((gain.len(), 1.0));
                rows[c.block].0.push((gain.len(), 1.25));
                gain.push(WORTH * a_minute - a_minute * c.minutes.unwrap());
            }
        }
    }
    let x = Highs.most(&Lp { gain: gain.clone(), rows }).unwrap().x;
    let all: f64 = loads.iter().map(|l| WORTH * l.hours / l.minutes).sum();
    all - x.iter().zip(&gain).map(|(x, g)| x * g).sum::<f64>()
}

/// How long the best of a large run takes: by month, and its first loads as whole runs.
pub(crate) fn time_best(at: &crate::setup::Prepared, s: &crate::sequence::Sequenced) {
    let d = at.dumps.as_ref().unwrap();
    let of = |e: &crate::sequence::Event| {
        let (h, t) = (e.haul?, e.tip?);
        Some(Hauled { unit: e.unit, task: e.task, start: e.start, to: t.block, bcm: e.quantity, loose: t.loose, minutes: h.minutes, hours: h.trucks * e.worked, up: None })
    };
    let loads: Vec<Hauled> = s.events.iter().filter_map(of).collect();
    let opened: Vec<Option<f64>> = s.fills.iter().map(|f| f.opened).collect();
    let offers = Offers::new(d, at.haulage.as_ref().unwrap(), &at.plan, &opened);
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    const MONTH: f64 = 730.0;
    let n = (s.end() / MONTH).ceil() as usize;
    let mut parts = vec![Vec::new(); n];
    let mut spare = vec![d.room.clone(); n];
    for (i, l) in loads.iter().enumerate() {
        let k = (l.start / MONTH) as usize;
        parts[k].push((i, 1.0));
        spare[k..].iter_mut().for_each(|r| r[l.to] -= l.loose);
    }
    let t = std::time::Instant::now();
    let all = crate::side_by_side(n, |k| offers.best_of(&loads, &parts[k], &spare[k], &Highs).unwrap());
    let sum = |f: fn(&Best) -> f64| all.iter().map(f).sum::<f64>();
    println!("  {} loads in {n} months: {:.0} truck hours, {:.0} at the least and no less than {:.0}, in {:.0} ms", loads.len(), sum(|b| b.hours), sum(|b| b.least), sum(|b| b.floor), ms(t));
    let (mut n, mut spare) = (0, d.room.clone());
    for size in [1_250, 2_500, 5_000] {
        loads[n..size].iter().for_each(|l| spare[l.to] -= l.loose);
        n = size;
        let t = std::time::Instant::now();
        let b = offers.best(&loads[..n], &spare, &Highs).unwrap();
        println!("  the first {n} at once: {:.0} truck hours, {:.0} at the least and no less than {:.0}, in {:.0} ms", b.hours, b.least, b.floor, ms(t));
    }
}
