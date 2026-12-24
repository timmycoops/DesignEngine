//! The release logic of a plan (decision 0134), before any equipment is put on it. Two things from the links the rules
//! made, all rules read together:
//!
//! - **steps**: step 1 is every task that waits for nothing; each step does everything released, then sees what that lets
//!   go. No rates, units or dates, so a lag and a hold don't move a task's step.
//! - **needed links**: a link is covered when a chain of other links already makes the task wait that long. Leaving every
//!   covered link out changes no task's start. A link with a lag is always kept, and a chain covers only where its last
//!   link waits for the whole task, not a share of it.
//!
//! All pairs reached (n²/8 bytes) is out of the question at a million tasks. Each task looks back from what it waits for
//! only as far as the earliest task it waits for, and only through tasks whose labels say they could get there: a label is
//! a task's place in a few walks of the links, and one that isn't inside another's can't be reached from it.
//!
//! The rules named as covering another's links are found in a second look, through needed links only, so a rule said to
//! cover another is never one that could itself be taken out with it.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::deps::Lag;
use crate::tasks::{Task, Wait};

/// Walks of the links the labels are made from: each rules out more.
const WALKS: usize = 4;
/// Tasks one task's look back may visit before what's left is kept: keeping a covered link is never wrong, only spare.
const MOST_VISITS: usize = 100_000;

/// What one rule's links came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuleNeed {
    pub made: usize,
    pub needed: usize,
    /// The rules on the chains of needed links that cover the rest, each with how many it helps cover, the most first.
    pub by: Vec<(usize, usize)>,
}

/// Beside each task's `waits_on`, whether each link is needed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Needed {
    from: Vec<u32>,
    needed: Vec<bool>,
}

impl Needed {
    pub fn of(&self, t: usize) -> &[bool] {
        &self.needed[self.from[t] as usize..self.from[t + 1] as usize]
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReleaseLogic {
    /// The step each task is released on, from 0.
    pub step: Vec<u32>,
    /// Tasks released on each step.
    pub released: Vec<u32>,
    pub needed: Needed,
    /// Links made, and those needed.
    pub made: usize,
    pub kept: usize,
    pub rules: Vec<RuleNeed>,
    /// Tasks whose look back stopped at the limit, so a covered link may be among those kept.
    pub stopped: usize,
}

/// The links as one list, each pair of tasks once a rule, for walking fast.
struct Links {
    from: Vec<u32>,
    on: Vec<u32>,
    rule: Vec<u16>,
    /// Waits for the whole task: false for a share of it.
    whole: Vec<bool>,
}

impl Links {
    fn of(&self, t: usize) -> std::ops::Range<usize> {
        self.from[t] as usize..self.from[t + 1] as usize
    }
}

fn whole(lag: Lag) -> bool {
    !matches!(lag, Lag::Share(s) if s < 1.0)
}

fn no_lag(lag: Lag) -> bool {
    match lag {
        Lag::None => true,
        Lag::Hours(h) => h <= 0.0,
        Lag::Share(s) => s >= 1.0,
    }
}

/// Each task's step, and the tasks in an order that puts what's waited for first. None for a loop.
fn steps(links: &Links, n: usize) -> Option<(Vec<u32>, Vec<u32>)> {
    let mut after_from = vec![0u32; n + 1];
    for &u in &links.on {
        after_from[u as usize + 1] += 1;
    }
    for k in 0..n {
        after_from[k + 1] += after_from[k];
    }
    let mut next = after_from.clone();
    let mut after = vec![0u32; links.on.len()];
    for t in 0..n {
        for k in links.of(t) {
            let u = links.on[k] as usize;
            after[next[u] as usize] = t as u32;
            next[u] += 1;
        }
    }
    let mut waiting: Vec<u32> = (0..n).map(|t| links.of(t).len() as u32).collect();
    let mut step = vec![0u32; n];
    let mut order: Vec<u32> = (0..n as u32).filter(|&t| waiting[t as usize] == 0).collect();
    let mut at = 0;
    while at < order.len() {
        let u = order[at] as usize;
        at += 1;
        for &t in &after[after_from[u] as usize..after_from[u + 1] as usize] {
            let t = t as usize;
            step[t] = step[t].max(step[u] + 1);
            waiting[t] -= 1;
            if waiting[t] == 0 {
                order.push(t as u32);
            }
        }
    }
    (order.len() == n).then_some((step, order))
}

/// One walk's labels: each task's place as the walk leaves it, and the least place of anything it waits for, however far
/// back. If `t` waits for `u` through any chain, `u`'s label is inside `t`'s.
fn walk(links: &Links, n: usize, order: &[u32], turn: usize) -> Vec<[u32; 2]> {
    let mut label = vec![[u32::MAX; 2]; n];
    let mut seen = vec![false; n];
    let mut place = 0u32;
    let mut stack: Vec<(u32, u32)> = Vec::new();
    // From the tasks nothing waits for, back: the reverse of the order they come free in reaches each of those first.
    let mut begin = |root: usize, label: &mut Vec<[u32; 2]>| {
        if seen[root] {
            return;
        }
        seen[root] = true;
        stack.push((root as u32, 0));
        while let Some((t, k)) = stack.pop() {
            let range = links.of(t as usize);
            let many = range.len();
            if (k as usize) < many {
                stack.push((t, k + 1));
                // Each walk takes a task's links in another order, so each rules out different pairs.
                let i = match turn {
                    0 => k as usize,
                    1 => many - 1 - k as usize,
                    _ => (k as usize + (t as usize).wrapping_mul(2_654_435_761).wrapping_add(turn * 40_503) % many) % many,
                };
                let u = links.on[range.start + i] as usize;
                if !seen[u] {
                    seen[u] = true;
                    stack.push((u as u32, 0));
                }
            } else {
                let low = range.map(|i| label[links.on[i] as usize][0]).min().unwrap_or(place).min(place);
                label[t as usize] = [low, place];
                place += 1;
            }
        }
    };
    if turn.is_multiple_of(2) {
        for &t in order.iter().rev() {
            begin(t as usize, &mut label);
        }
    } else {
        // The last to come free first still, those of a step the other way round.
        let mut other: Vec<u32> = order.to_vec();
        other.reverse();
        let half = other.len() / 2;
        other.rotate_left(half / (turn + 1));
        // Only the tasks nothing waits for are roots; the rest are reached from them whichever comes first.
        let mut waited = vec![false; n];
        for &u in &links.on {
            waited[u as usize] = true;
        }
        for &t in other.iter().filter(|&&t| !waited[t as usize]) {
            begin(t as usize, &mut label);
        }
    }
    label
}

/// One thread's marks and lists, kept between tasks.
struct Look {
    seen: Vec<u32>,
    now: u32,
    /// Tasks reached: the task, the one it was reached from (its place in this list) and the rule of the link between.
    trail: Vec<(u32, u32, u16)>,
    /// What's still to be found: the link's place in the list, the task and its step.
    wanted: Vec<(u32, u32, u32)>,
    /// The rules of the chain last found, each once.
    chain: Vec<u16>,
}

/// The start of a trail: a link of the task itself.
const FIRST: u32 = u32::MAX;

impl Look {
    fn new(n: usize) -> Look {
        Look { seen: vec![0; n], now: 0, trail: Vec::new(), wanted: Vec::new(), chain: Vec::new() }
    }

    /// The rules from a place on the trail back to the task, and `last`, into `chain`.
    fn chain_of(&mut self, from: u32, last: u16) {
        self.chain.clear();
        self.chain.push(last);
        let mut at = from;
        while at != FIRST {
            let (_, before, rule) = self.trail[at as usize];
            if !self.chain.contains(&rule) {
                self.chain.push(rule);
            }
            at = before;
        }
    }

    /// Looks back from the task's own links, already on the trail, for the tasks wanted: each found through a chain whose
    /// last link waits for the whole of it is handed to `found` with that chain's rules, where they're asked for. Returns
    /// whether it stopped at the limit.
    fn back(&mut self, w: &Web<'_>, name: bool, mut found: impl FnMut(u32, &[u16])) -> bool {
        let inside = |u: u32, x: u32| w.labels.iter().all(|l| l[x as usize][0] <= l[u as usize][0] && l[u as usize][1] <= l[x as usize][1]);
        self.now += 1;
        let mut at = 0;
        while at < self.trail.len() && !self.wanted.is_empty() {
            if at >= MOST_VISITS {
                return true;
            }
            let x = self.trail[at].0;
            let here = at as u32;
            at += 1;
            let sx = w.step[x as usize];
            if !self.wanted.iter().any(|&(_, u, su)| su < sx && inside(u, x)) {
                continue;
            }
            for k in w.links.of(x as usize) {
                let y = w.links.on[k];
                if w.links.whole[k] {
                    while let Some(i) = self.wanted.iter().position(|q| q.1 == y) {
                        let (link, ..) = self.wanted.swap_remove(i);
                        if name {
                            self.chain_of(here, w.links.rule[k]);
                        }
                        found(link, &self.chain);
                    }
                }
                if self.seen[y as usize] != self.now {
                    self.seen[y as usize] = self.now;
                    let sy = w.step[y as usize];
                    if self.wanted.iter().any(|&(_, u, su)| su < sy && inside(u, y)) {
                        self.trail.push((y, here, w.links.rule[k]));
                    }
                }
            }
        }
        false
    }
}

/// The links with each task's step and labels.
struct Web<'a> {
    links: &'a Links,
    step: &'a [u32],
    labels: &'a [Vec<[u32; 2]>],
}

/// Every task looked at by a few threads, a chunk at a time, each with its own `T`.
fn over_tasks<T: Send>(n: usize, new: impl Fn() -> T + Sync, each: impl Fn(&mut T, usize) + Sync) -> Vec<T> {
    const CHUNK: usize = 2_048;
    let threads = std::thread::available_parallelism().map_or(4, |p| p.get()).min(16).min(n / CHUNK + 1);
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let all: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut own = new();
                    loop {
                        let from = next.fetch_add(CHUNK, Ordering::Relaxed);
                        if from >= n {
                            return own;
                        }
                        for t in from..(from + CHUNK).min(n) {
                            each(&mut own, t);
                        }
                    }
                })
            })
            .collect();
        all.into_iter().map(|a| a.join().expect("looking back doesn't panic")).collect()
    })
}

/// The release logic of the tasks' waits, `rules` of them named in the links and those `off` left out (none for all on).
/// None where the links make a loop.
pub fn release_logic(tasks: &[Task], rules: usize, off: &[usize]) -> Option<ReleaseLogic> {
    let n = tasks.len();
    let on: Vec<bool> = (0..rules).map(|r| !off.contains(&r)).collect();
    let mut out = ReleaseLogic { rules: vec![RuleNeed::default(); rules], ..ReleaseLogic::default() };
    let total: usize = tasks.iter().map(|t| t.waits_on.len()).sum();
    out.needed = Needed { from: Vec::with_capacity(n + 1), needed: vec![false; total] };
    // One link a pair of tasks to look through, the strongest: a link with a lag covers one without; else the first rule's.
    // Links with a lag are all needed whatever else there is.
    let mut links = Links { from: Vec::with_capacity(n + 1), on: Vec::new(), rule: Vec::new(), whole: Vec::new() };
    // Whether each link kept so far may be covered (no lag), and its place in all the waits.
    let (mut open, mut place): (Vec<bool>, Vec<u32>) = (Vec::new(), Vec::new());
    links.from.push(0);
    out.needed.from.push(0);
    let mut at = 0u32;
    for task in tasks {
        let list = &task.waits_on;
        for (k, w) in list.iter().enumerate().filter(|(_, w)| on[w.rule]) {
            out.made += 1;
            out.rules[w.rule].made += 1;
            // The waits are sorted by the task waited for, so another rule's on the same pair is beside it.
            let same = |x: &Wait, first: bool| if no_lag(x.lag) { first } else { whole(x.lag) };
            let twice = no_lag(w.lag)
                && (list[..k].iter().rev().take_while(|x| x.on == w.on).any(|x| on[x.rule] && same(x, true)) || list[k + 1..].iter().take_while(|x| x.on == w.on).any(|x| on[x.rule] && same(x, false)));
            if twice {
                continue;
            }
            out.needed.needed[at as usize + k] = true;
            links.on.push(w.on as u32);
            links.rule.push(w.rule as u16);
            links.whole.push(whole(w.lag));
            open.push(no_lag(w.lag));
            place.push(at + k as u32);
        }
        at += list.len() as u32;
        out.needed.from.push(at);
        links.from.push(links.on.len() as u32);
    }
    let (step, order) = steps(&links, n)?;
    out.released = vec![0; step.iter().max().map_or(0, |s| *s as usize + 1)];
    for &s in &step {
        out.released[s as usize] += 1;
    }

    let labels: Vec<Vec<[u32; 2]>> = std::thread::scope(|scope| {
        let walks: Vec<_> = (0..WALKS).map(|turn| scope.spawn({ let (links, order) = (&links, &order); move || walk(links, n, order, turn) })).collect();
        walks.into_iter().map(|w| w.join().expect("a walk doesn't panic")).collect()
    });
    let web = Web { links: &links, step: &step, labels: &labels };
    let found = over_tasks(n, || (Look::new(n), Vec::new(), 0usize), |(look, covered, stopped), t| {
        let range = links.of(t);
        look.wanted.clear();
        if range.len() < 2 {
            return;
        }
        look.wanted.extend(range.clone().filter(|&k| open[k]).map(|k| (k as u32, links.on[k], step[links.on[k] as usize])));
        if look.wanted.is_empty() {
            return;
        }
        look.trail.clear();
        look.trail.extend(range.map(|k| (links.on[k], FIRST, links.rule[k])));
        *stopped += usize::from(look.back(&web, false, |k, _| covered.push(k)));
    });
    for (_, covered, stopped) in found {
        out.stopped += stopped;
        for k in covered {
            out.needed.needed[place[k as usize] as usize] = false;
        }
    }

    // What covers each link left out, through the needed links only.
    let mut kept = Links { from: vec![0], on: Vec::new(), rule: Vec::new(), whole: Vec::new() };
    for t in 0..n {
        for k in links.of(t).filter(|&k| out.needed.needed[place[k] as usize]) {
            kept.on.push(links.on[k]);
            kept.rule.push(links.rule[k]);
            kept.whole.push(links.whole[k]);
        }
        kept.from.push(kept.on.len() as u32);
    }
    let web = Web { links: &kept, step: &step, labels: &labels };
    let needed = &out.needed;
    let by = over_tasks(n, || (Look::new(n), vec![0usize; rules * rules]), |(look, by), t| {
        let list = &tasks[t].waits_on;
        look.wanted.clear();
        look.wanted.extend(list.iter().zip(needed.of(t)).enumerate().filter(|(_, (w, need))| on[w.rule] && !**need).map(|(k, (w, _))| (k as u32, w.on as u32, step[w.on])));
        if look.wanted.is_empty() {
            return;
        }
        // One of the task's own needed links on the same pair covers it by itself.
        look.trail.clear();
        for k in kept.of(t) {
            look.trail.push((kept.on[k], FIRST, kept.rule[k]));
            if kept.whole[k] {
                look.wanted.retain(|&(i, u, _)| {
                    if u == kept.on[k] {
                        by[list[i as usize].rule * rules + kept.rule[k] as usize] += 1;
                    }
                    u != kept.on[k]
                });
            }
        }
        look.back(&web, true, |i, chain| {
            for &r in chain {
                by[list[i as usize].rule * rules + r as usize] += 1;
            }
        });
    });
    for (r, rule) in out.rules.iter_mut().enumerate() {
        rule.by = (0..rules).map(|c| (c, by.iter().map(|(_, b)| b[r * rules + c]).sum())).filter(|x: &(usize, usize)| x.1 > 0).collect();
        rule.by.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    }
    for (t, task) in tasks.iter().enumerate() {
        for (w, _) in task.waits_on.iter().zip(out.needed.of(t)).filter(|x| *x.1) {
            out.rules[w.rule].needed += 1;
            out.kept += 1;
        }
    }
    out.step = step;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assign::Assign;
    use crate::calendar::Timeline;
    use crate::calendar::tests::day;
    use crate::deps::rules_from_table;
    use crate::deps_cases::{drill_and_blast, drill_and_blast_table};
    use crate::inputs::Fleet;
    use crate::inputs::tests::{table, text};
    use crate::sequence::sequence;
    use crate::sequence::tests::round_the_clock;
    use crate::tasks::tests::{dig_processes, strip_table};
    use crate::tasks::{Plan, plan_tasks_with};

    fn wait(on: usize, rule: usize, lag: Lag) -> Wait {
        Wait { on, rule, lag, given: None }
    }

    /// Tasks with these waits and nothing else.
    fn tasks(waits: Vec<Vec<Wait>>) -> Vec<Task> {
        waits.into_iter().enumerate().map(|(t, waits_on)| Task { row: t, parts: vec![(t, 1.0)], process: 0, quantity: 1.0, rank: t, waits_on }).collect()
    }

    /// The plan run on every link its rules made, as before 0134.
    fn on_every_link(plan: &Plan) -> Plan {
        let mut logic = (*plan.release).clone();
        logic.needed.needed.fill(true);
        Plan { release: std::sync::Arc::new(logic), ..plan.clone() }
    }

    /// 0 ‹ 1 ‹ 2, and 2 waits for 0 too: covered by the chain, unless it has a lag, or the chain waits for only half of 0.
    #[test]
    fn a_chain_covers_the_long_way_round() {
        let of = |long: Lag, first: Lag, second: Lag| {
            let t = tasks(vec![vec![], vec![wait(0, 0, first)], vec![wait(0, 1, long), wait(1, 0, second)]]);
            let r = release_logic(&t, 2, &[]).unwrap();
            assert_eq!((r.step.clone(), r.released.clone()), (vec![0, 1, 2], vec![1, 1, 1]));
            r.needed.of(2).to_vec()
        };
        assert_eq!(of(Lag::None, Lag::None, Lag::None), [false, true]);
        assert_eq!(of(Lag::Hours(48.0), Lag::None, Lag::None), [true, true], "a lag is always kept");
        assert_eq!(of(Lag::None, Lag::Share(0.5), Lag::None), [true, true], "the chain lets 1 start at half of 0");
        assert_eq!(of(Lag::None, Lag::None, Lag::Share(0.5)), [false, true], "2 is still after 1 starts, after all of 0");
        assert_eq!(of(Lag::None, Lag::Hours(5.0), Lag::None), [false, true]);
    }

    #[test]
    fn two_rules_on_one_link_keep_one() {
        let t = tasks(vec![vec![], vec![wait(0, 0, Lag::None), wait(0, 1, Lag::None)], vec![wait(0, 0, Lag::None), wait(0, 1, Lag::Hours(24.0))]]);
        let r = release_logic(&t, 2, &[]).unwrap();
        assert_eq!((r.needed.of(1), r.needed.of(2)), (&[true, false][..], &[false, true][..]));
        assert_eq!((r.made, r.kept), (4, 2));
        assert_eq!((r.rules[0].by.clone(), r.rules[1].by.clone()), (vec![(1, 1)], vec![(0, 1)]));
        // With the first rule left out, the second's links are all needed.
        let r = release_logic(&t, 2, &[0]).unwrap();
        assert_eq!((r.needed.of(1), r.needed.of(2)), (&[false, true][..], &[false, true][..]));
        assert_eq!((r.made, r.kept, r.rules[0].made), (2, 2, 0));
    }

    #[test]
    fn a_loop_has_no_release_logic() {
        assert!(release_logic(&tasks(vec![vec![wait(1, 0, Lag::None)], vec![wait(0, 0, Lag::None)]]), 1, &[]).is_none());
    }

    /// Two hundred rules, each a link of one chain, and one link from the last task to the first: all 200 cover it, so no
    /// rule's place in the list is too far down to be named.
    #[test]
    fn a_long_list_of_rules_names_every_one_that_covers() {
        let mut w: Vec<Vec<Wait>> = (0..=200).map(|t| if t == 0 { vec![] } else { vec![wait(t - 1, t - 1, Lag::None)] }).collect();
        w[200].insert(0, wait(0, 200, Lag::None));
        let r = release_logic(&tasks(w), 201, &[]).unwrap();
        assert_eq!((r.rules[200].made, r.rules[200].needed, r.kept), (1, 0, 200));
        assert_eq!(r.rules[200].by, (0..200).map(|k| (k, 1)).collect::<Vec<_>>());
    }

    /// One strip of three blocks, seams U over L, a task each, top down and along the strip, worked out by hand: steps of
    /// 1, 2, 2 and 1 tasks, 7 links all needed. B1 before B3 on U adds a link the strip's own already make.
    #[test]
    fn a_strip_of_three_blocks_and_a_line_that_adds_nothing() {
        let t = strip_table(1, 3);
        let rules = |rows: &[&str], from: &[&str], to: &[&str]| rules_from_table(&table(vec![text("rule", rows), text("from", from), text("to", to)])).unwrap();
        let plan = plan_tasks_with(&t, &dig_processes()[..1], &rules(&["down the stack", "along the strip"], &["", ""], &["", ""])).unwrap();
        assert_eq!((plan.release.released.as_slice(), plan.release.made, plan.release.kept), (&[1, 2, 2, 1][..], 7, 7));
        let plan = plan_tasks_with(&t, &dig_processes()[..1], &rules(&["down the stack", "along the strip", "link"], &["", "", "block: B1; seam: U"], &["", "", "block: B3; seam: U"])).unwrap();
        assert_eq!((plan.release.released.as_slice(), plan.release.made, plan.release.kept), (&[1, 2, 2, 1][..], 8, 7));
        assert_eq!(plan.release.rules[2], RuleNeed { made: 1, needed: 0, by: vec![(1, 1)] });
    }

    /// Against every pair worked out the long way, on 300 made-up webs of 60 tasks: exactly the covered links go, and
    /// what must finish before what is unchanged.
    #[test]
    fn matches_every_pair_worked_out() {
        let mut seed = 7u64;
        let mut roll = |m: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % m
        };
        for _ in 0..300 {
            let n = 60;
            let links_each = 1 + roll(6);
            let w: Vec<Vec<Wait>> = (0..n)
                .map(|t| {
                    let mut l: Vec<Wait> = (0..if t == 0 { 0 } else { roll(links_each + 1) })
                        .map(|_| {
                            let lag = match roll(8) {
                                0 => Lag::Hours(24.0),
                                1 => Lag::Share(0.5),
                                _ => Lag::None,
                            };
                            wait(roll(t as u64) as usize, roll(3) as usize, lag)
                        })
                        .collect();
                    l.sort_by_key(|x| (x.on, x.rule));
                    l.dedup_by_key(|x| (x.on, x.rule));
                    l
                })
                .collect();
            // after[t][u]: 2 where t starts after all of u, 1 where after its start only, by the links let through.
            let after = |keep: &dyn Fn(usize, usize) -> bool| {
                let mut a = vec![vec![0u8; n]; n];
                for t in 0..n {
                    for (_, x) in w[t].iter().enumerate().filter(|&(k, _)| keep(t, k)) {
                        a[t][x.on] = a[t][x.on].max(if whole(x.lag) { 2 } else { 1 });
                        for u in 0..n {
                            a[t][u] = a[t][u].max(a[x.on][u]);
                        }
                    }
                }
                a
            };
            let made = tasks(w.clone());
            let r = release_logic(&made, 3, &[]).unwrap();
            assert_eq!(r.stopped, 0);
            assert_eq!(after(&|_, _| true), after(&|t, k| r.needed.of(t)[k]), "the same tasks wait for the same tasks");
            // A rule left out is as if it had never been written.
            let less: Vec<Vec<Wait>> = w.iter().map(|l| l.iter().copied().filter(|x| x.rule != 1).collect()).collect();
            let (off, never) = (release_logic(&made, 3, &[1]).unwrap(), release_logic(&tasks(less), 3, &[]).unwrap());
            assert_eq!((&off.step, &off.rules, off.made, off.kept), (&never.step, &never.rules, never.made, never.kept));
            // The rules said to cover another's links all have needed links of their own.
            for x in &r.rules {
                assert!(x.by.iter().all(|&(c, _)| r.rules[c].needed > 0) && (x.made == x.needed || !x.by.is_empty()));
            }
            // None of those left out could be told from the rest: each kept link without a lag is needed.
            for t in 0..n {
                for k in (0..w[t].len()).filter(|&k| r.needed.of(t)[k] && no_lag(w[t][k].lag)) {
                    let without = after(&|a, b| r.needed.of(a)[b] && (a, b) != (t, k));
                    assert!(without[t][w[t][k].on] < 2, "a link kept that a chain covers");
                }
            }
        }
    }

    fn five_rules() -> Vec<crate::deps::Rule> {
        rules_from_table(&table(vec![
            text("rule", &["process order", "down the stack", "along the strip", "across strips", "blast unit"]),
            text("group", &["", "", "Group", "Group", "Shot"]),
            text("at", &["", "", "", "L", ""]),
        ]))
        .unwrap()
    }

    /// The same schedule, task for task, with only the needed links.
    #[test]
    fn the_schedule_is_the_same_with_only_the_needed_links() {
        let t = drill_and_blast_table(6, 40, &["U", "M", "L"], 5, 10);
        let plan = plan_tasks_with(&t, &drill_and_blast(true), &five_rules()).unwrap();
        assert!(plan.release.kept < plan.release.made, "{} of {}", plan.release.kept, plan.release.made);
        let fleet = Fleet::simple("", &[("DR1", 0, 50.0), ("CH1", 1, 5_000.0), ("SF1", 2, 2.0), ("EX1", 3, 2_000.0), ("EX2", 3, 1_500.0)]);
        let run = |p: &Plan| {
            let assign = Assign::new(&t, p, &fleet).unwrap();
            let s = sequence(p, &crate::paths::Reach::everywhere(&t, p, &fleet, &assign), &round_the_clock(&fleet), &Timeline { start: day(2027, 1, 1) });
            assert!(s.undone.is_empty());
            s.events.iter().map(|e| (e.task, e.unit, e.start.to_bits(), e.finish.to_bits())).collect::<Vec<_>>()
        };
        assert_eq!(run(&plan), run(&on_every_link(&plan)));
    }

    /// The whole schedule at the large mine's size, both ways: the same start and finish for every task.
    #[test]
    #[ignore]
    fn the_schedule_is_the_same_at_the_large_mine_s_size() {
        let t = drill_and_blast_table(140, 1_000, &["U", "L"], 5, 10);
        let plan = plan_tasks_with(&t, &drill_and_blast(true), &five_rules()).unwrap();
        let fleet = Fleet::simple("", &[("DR1", 0, 50.0), ("DR2", 0, 50.0), ("CH1", 1, 5_000.0), ("SF1", 2, 2.0), ("EX1", 3, 2_000.0), ("EX2", 3, 2_000.0), ("EX3", 3, 2_000.0)]);
        let run = |p: &Plan| {
            let assign = Assign::new(&t, p, &fleet).unwrap();
            let reach = crate::paths::Reach::everywhere(&t, p, &fleet, &assign);
            let started = std::time::Instant::now();
            let s = sequence(p, &reach, &round_the_clock(&fleet), &Timeline { start: day(2027, 1, 1) });
            println!("{} links: scheduled {} tasks in {:.0} ms", (0..p.tasks.len()).map(|t| p.release.needed.of(t).iter().filter(|x| **x).count()).sum::<usize>(), s.events.len(), started.elapsed().as_secs_f64() * 1000.0);
            s.events.iter().map(|e| (e.task, e.unit, e.start.to_bits(), e.finish.to_bits())).collect::<Vec<_>>()
        };
        assert!(run(&plan) == run(&on_every_link(&plan)), "the two schedules differ");
    }

    /// `cargo test --release -p zd-sched release::tests::timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing_at_the_large_mine_s_size() {
        let t = drill_and_blast_table(140, 1_000, &["U", "L"], 5, 10);
        for by_shot in [true, false] {
            let started = std::time::Instant::now();
            let rules = if by_shot { five_rules() } else { five_rules().into_iter().take(4).collect() };
            let plan = plan_tasks_with(&t, &drill_and_blast(by_shot), &rules).unwrap();
            let linked = started.elapsed().as_secs_f64() * 1000.0;
            let started = std::time::Instant::now();
            let r = release_logic(&plan.tasks, plan.rules.len(), &[]).unwrap();
            println!("{} tasks; {} links made in {linked:.0} ms, {} needed; {} steps; worked out in {:.0} ms ({} stopped)", plan.tasks.len(), r.made, r.kept, r.released.len(), started.elapsed().as_secs_f64() * 1000.0, r.stopped);
            for (rule, x) in plan.rules.iter().zip(&r.rules) {
                println!("  {}: {x:?}", rule.name);
            }
        }
    }
}

#[cfg(test)]
mod gap_fill {
    use crate::deps::rules_from_table;
    use crate::inputs::tests::{table, text};
    use crate::tasks::plan_tasks_with;
    use crate::before::Gaps;
    use crate::tasks::tests::{dig_processes, find, strip_table, waits};

    /// Three strips of two blocks, seams U over L; strip 1 B2 has no L, and strip 2 B1 has no U. Across strips at L: strip
    /// 1's U stands for its missing L on B2, and strip 2's L on B1 waits in place of its missing U.
    #[test]
    fn a_missing_seam_takes_the_next_that_exists() {
        let mut t = strip_table(3, 2);
        // Rows: strip, block, U then L.
        let keep: Vec<usize> = (0..12).filter(|&r| r != 3 && r != 4).collect();
        for c in &mut t.columns {
            match &mut c.values {
                zd_core::ColumnValues::Number(v) => *v = keep.iter().map(|&r| v[r]).collect(),
                zd_core::ColumnValues::Text(v) => *v = keep.iter().map(|&r| v[r].clone()).collect(),
            }
        }
        let rules = rules_from_table(&table(vec![text("rule", &["across strips"]), text("at", &["L"])])).unwrap();
        let plan = plan_tasks_with(&t, &dig_processes(), &rules).unwrap();
        assert_eq!(plan.gaps[0].up, 1);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 2 › B2 › U")), ["Coal dig on 1 › B2 › U"]);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 2 › B1 › L")), ["Coal dig on 1 › B1 › L"]);
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 3 › B1 › U")), ["Coal dig on 2 › B1 › L"]);
        // No seam named: all of each block, to its own lowest, and that's no gap.
        let rules = rules_from_table(&table(vec![text("rule", &["across strips"])])).unwrap();
        let plan = plan_tasks_with(&t, &dig_processes(), &rules).unwrap();
        assert_eq!(plan.gaps[0], Gaps::default());
        assert_eq!(waits(&plan, find(&plan, "Waste dig on 2 › B2 › U")), ["Coal dig on 1 › B2 › U"]);
    }

    /// A rule at a seam no leaf has links nothing, and says so rather than going quiet.
    #[test]
    fn a_seam_no_leaf_has_is_said() {
        let rules = rules_from_table(&table(vec![text("rule", &["across strips"]), text("at", &["M7"])])).unwrap();
        let plan = plan_tasks_with(&strip_table(2, 2), &dig_processes(), &rules).unwrap();
        assert_eq!((plan.links.clone(), plan.nowhere.clone()), (vec![0], vec![0]));
        assert_eq!(plan.needed_said(), " across strips is at M7, which no leaf has, so it links nothing.");
    }

    /// The whole of a strip as one group: block B2 of strip 1 stops at U, and strip 2 waits for it as well as for B1's L.
    #[test]
    fn every_block_of_a_group_is_waited_for_down_to_what_it_has() {
        let mut t = strip_table(2, 2);
        let keep: Vec<usize> = (0..8).filter(|&r| r != 3).collect();
        for c in &mut t.columns {
            match &mut c.values {
                zd_core::ColumnValues::Number(v) => *v = keep.iter().map(|&r| v[r]).collect(),
                zd_core::ColumnValues::Text(v) => *v = keep.iter().map(|&r| v[r].clone()).collect(),
            }
        }
        t.columns.push(zd_core::TableColumn::text("All", vec![Some("all".into()); 7]));
        for (at, filled) in [("L", 1), ("", 0)] {
            let rules = rules_from_table(&table(vec![text("rule", &["across strips"]), text("group", &["All"]), text("at", &[at])])).unwrap();
            let plan = plan_tasks_with(&t, &dig_processes(), &rules).unwrap();
            assert_eq!(plan.gaps[0].up, filled);
            assert_eq!(waits(&plan, find(&plan, "Waste dig on 2 › B1 › U")), ["Coal dig on 1 › B1 › L", "Coal dig on 1 › B2 › U"], "to {at:?}");
        }
    }
}
