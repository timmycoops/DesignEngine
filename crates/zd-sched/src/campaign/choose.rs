//! Which campaigns run (decision 0135): the most of each rank in turn, or by price the most they're worth, then the fewest
//! campaigns and densities that make it.
//!
//! Whether a campaign runs is a whole number, and whole numbers are slow, so an answer is worked out first with campaigns
//! in parts, which is quick and never less than the best there is. Its parts are made whole, and only where that falls
//! short of it by more than [`NEAR`] is the solver asked for the best in whole numbers.
//!
//! **The fewest** are proven where few campaigns could run ([`PROVEN`]). With more, the proof takes far longer than all the
//! rest, so what isn't needed is taken away instead: a campaign, a density, and a density whose campaigns can move to
//! another in use. What's made stays within [`NEAR`] of the best; there may be a campaign or a density change more.

use super::{Could, NEAR, NOTHING, Programme, Ready, sound};
use crate::blend::{Lp, Solver, hold};

type Row = (Vec<(usize, f64)>, f64);

/// With this many campaigns that could run or fewer, the fewest that make the most are proven to be.
pub(super) const PROVEN: usize = 32;

/// A part of the shortest campaign under this is the solver's rounding.
const PART: f64 = 1e-6;

/// How near the most a product's least tonnes are chosen: 1 t in 100 kt, as they're promised.
const PROMISED: f64 = 1e-5;

/// An answer: the flows, then whether each campaign runs, whether each wash is used, and whether the period starts at one
/// the last may have ended at.
type Answer = Vec<f64>;

pub(super) struct Choosing<'a, 'b> {
    ready: &'b Ready<'a>,
    p: Programme<'a>,
    list: Vec<Could>,
    /// Which washes the period before may have ended at.
    from: &'b [usize],
    solver: &'b dyn Solver,
}

impl<'a, 'b> Choosing<'a, 'b> {
    pub(super) fn new(ready: &'b Ready<'a>, list: Vec<Could>, from: &'b [usize], solver: &'b dyn Solver) -> Self {
        Choosing { p: ready.programme(&list), ready, list, from, solver }
    }

    fn run(&self, campaign: usize) -> usize {
        self.p.ways.len() + campaign
    }

    fn set(&self, wash: usize) -> usize {
        self.run(self.list.len()) + wash
    }

    fn same(&self) -> usize {
        self.set(self.ready.washes.len())
    }

    /// The campaigns that run.
    pub(super) fn chosen(self) -> Result<Vec<Could>, String> {
        let mut rows = self.rules();
        let rules = rows.len();
        // The most with no campaign rules, where it keeps them all the same; else nothing washed, which always does.
        let free = self.p.most(&[], self.solver)?.0;
        let mut x = self.as_they_are(&free).unwrap_or_else(|| vec![0.0; self.same() + 1]);
        let mut to_spare = Vec::new();
        for (gain, near) in self.gains() {
            let most;
            (x, most) = self.better(&gain, &rows, x, near)?;
            rows.push(hold(&gain, &x, NOTHING * 10.0));
            // What it may give up and still be within the tolerance of the most there is, where that's known.
            to_spare.push(most.filter(|_| near == NEAR).map_or(0.0, |most| (total(&gain, &x) - (most - NEAR)).max(0.0)));
        }
        if self.list.len() <= self.ready.proven {
            // Campaigns and densities are counted, so within one of the fewest is the fewest.
            x = self.better(&self.fewest(), &rows, x, 0.99)?.0;
        } else {
            // A row of tonnes is never let under none; one of money may be, where a promise costs more than it makes.
            rows[rules..].iter_mut().zip(to_spare).for_each(|(row, spare)| row.1 = if row.1 > 0.0 { row.1 + spare } else { (row.1 + spare).min(0.0) });
            x = self.fewer(&rows, x);
        }
        let runs = self.running(&x);
        Ok(self.list.into_iter().zip(runs).filter(|(_, runs)| *runs).map(|(c, _)| c).collect())
    }

    /// The rows every answer keeps: the coal and the specs, the shortest campaign, and the changes of density.
    fn rules(&self) -> Vec<Row> {
        let r = self.ready;
        let mut rows = self.p.rows.clone();
        for (c, could) in self.list.iter().enumerate() {
            let fed = |sign: f64| self.p.ways.iter().enumerate().filter(move |(_, w)| w.campaign == Some(c)).map(move |(i, _)| (i, sign));
            rows.push((fed(1.0).chain([(self.run(c), -r.group_tonnes(could.group) / r.total)]).collect(), 0.0));
            if r.shortest > 0.0 {
                rows.push((fed(-1.0).chain([(self.run(c), r.least(could.group))]).collect(), 0.0));
            }
            rows.push((vec![(self.run(c), 1.0), (self.set(could.wash), -1.0)], 0.0));
        }
        if let Some(n) = r.changes.filter(|_| r.counts_changes()) {
            // A period's changes are its washes, less one where it starts at the last one's.
            rows.push(((0..r.washes.len()).map(|w| (self.set(w), 1.0)).chain([(self.same(), -1.0)]).collect(), n as f64));
            rows.push((self.from.iter().map(|w| (self.set(*w), -1.0)).chain([(self.same(), 1.0)]).collect(), 0.0));
        }
        rows
    }

    /// What's made the most of, in turn, and how near the most: coal off piles that are full, the least of each product, then
    /// each rank or what they're worth.
    fn gains(&self) -> Vec<(Vec<f64>, f64)> {
        let full = self.p.first.iter().any(|f| *f > 0.0).then(|| (self.p.first.clone(), NEAR));
        let least = self.p.least.iter().map(|g| (g.clone(), PROMISED));
        let mut gains: Vec<(Vec<f64>, f64)> = full.into_iter().chain(least).chain(self.p.aims().into_iter().map(|a| (a.0, NEAR))).collect();
        gains.iter_mut().for_each(|g| g.0.resize(self.same() + 1, 0.0));
        gains
    }

    /// Less one for each campaign that runs and each density used.
    fn fewest(&self) -> Vec<f64> {
        (0..=self.same()).map(|k| if k >= self.run(0) && k < self.same() { -1.0 } else { 0.0 }).collect()
    }

    /// The most of a gain to within `near` of it, no less than `x` makes; with the most it could be, where that shows it.
    fn better(&self, gain: &[f64], rows: &[Row], x: Answer, near: f64) -> Result<(Answer, Option<f64>), String> {
        let mut x = x;
        if let Some(parts) = self.in_parts(gain, rows, None) {
            let most = total(gain, &parts);
            if most > total(gain, &x) + near
                && let Some(whole) = self.made_whole(gain, rows, &parts)
                && total(gain, &whole) > total(gain, &x)
            {
                x = whole;
            }
            if most <= total(gain, &x) + near {
                return Ok((x, Some(most)));
            }
        }
        let whole: Vec<usize> = (self.run(0)..=self.same()).collect();
        let x = self.solver.most_whole(&Lp { gain: gain.to_vec(), rows: rows.to_vec() }, &whole, &x, near)?;
        sound(&x, self.same() + 1)?;
        Ok((x, None))
    }

    /// The most of a gain where a part of a campaign may run, and so no less than the best in whole ones; `without` a wash.
    fn in_parts(&self, gain: &[f64], rows: &[Row], without: Option<usize>) -> Option<Answer> {
        let mut lp = Lp { gain: gain.to_vec(), rows: rows.to_vec() };
        lp.rows.extend((self.run(0)..=self.same()).map(|k| (vec![(k, 1.0)], 1.0)));
        lp.rows.extend(without.map(|w| (vec![(self.set(w), 1.0)], 0.0)));
        self.solver.most(&lp).ok().map(|s| s.x).filter(|x| sound(x, self.same() + 1).is_ok())
    }

    /// The campaigns an answer has a part of, run whole: the smallest left out till those there keep every rule.
    fn made_whole(&self, gain: &[f64], rows: &[Row], parts: &[f64]) -> Option<Answer> {
        let size: Vec<f64> = (0..self.list.len()).map(|c| self.fed(parts, c) / self.ready.least(self.list[c].group).max(NOTHING)).collect();
        let mut runs: Vec<bool> = size.iter().map(|s| *s > PART).collect();
        loop {
            if let Some(x) = self.with_these(gain, rows, &runs) {
                return Some(x);
            }
            let smallest = (0..runs.len()).filter(|c| runs[*c]).min_by(|a, b| size[*a].total_cmp(&size[*b]))?;
            runs[smallest] = false;
        }
    }

    /// The most of a gain with these campaigns running and no others, by a programme of their flows alone; none where that
    /// breaks a rule.
    fn with_these(&self, gain: &[f64], rows: &[Row], runs: &[bool]) -> Option<Answer> {
        let mut x = vec![0.0; self.same() + 1];
        for (c, could) in self.list.iter().enumerate().filter(|(c, _)| runs[*c]) {
            x[self.run(c)] = 1.0;
            x[self.set(could.wash)] = 1.0;
        }
        if self.ready.counts_changes() && self.from.iter().any(|w| x[self.set(*w)] > 0.5) {
            x[self.same()] = 1.0;
        }
        let flows: Vec<usize> = self.p.ways.iter().enumerate().filter(|(_, w)| w.campaign.is_none_or(|c| runs[c])).map(|(i, _)| i).collect();
        let mut place = vec![None; x.len()];
        flows.iter().enumerate().for_each(|(n, i)| place[*i] = Some(n));
        let mut lp = Lp { gain: flows.iter().map(|i| gain[*i]).collect(), rows: Vec::new() };
        for (terms, limit) in rows {
            let left = limit - terms.iter().filter(|(i, _)| place[*i].is_none()).map(|(i, a)| a * x[*i]).sum::<f64>();
            let terms: Vec<(usize, f64)> = terms.iter().filter_map(|(i, a)| Some((place[*i]?, *a))).collect();
            if !terms.is_empty() {
                lp.rows.push((terms, left));
            } else if left < -NOTHING {
                return None;
            }
        }
        if !flows.is_empty() {
            let made = self.solver.most(&lp).ok()?.x;
            sound(&made, flows.len()).ok()?;
            flows.iter().zip(made).for_each(|(i, v)| x[*i] = v);
        }
        Some(x)
    }

    /// Fewer campaigns and densities that keep the rows: each that isn't needed taken away, from the answer there is and
    /// from the fewest in parts, with every density and without each.
    fn fewer(&self, rows: &[Row], x: Answer) -> Answer {
        let mut x = self.moved(rows, self.dropped(rows, x));
        for without in std::iter::once(None).chain(self.used(&x).into_iter().map(Some)) {
            let other = self.in_parts(&self.fewest(), rows, without).and_then(|parts| self.made_whole(&self.none(), rows, &parts));
            if let Some(other) = other.map(|o| self.moved(rows, self.dropped(rows, o))).filter(|o| self.count(o) < self.count(&x)) {
                x = other;
            }
        }
        x
    }

    /// Every campaign the rows can do without left out, the smallest first.
    fn dropped(&self, rows: &[Row], mut x: Answer) -> Answer {
        let mut runs = self.running(&x);
        for c in self.by_size(&x, |_| true) {
            runs[c] = false;
            match self.with_these(&self.none(), rows, &runs) {
                Some(less) => x = less,
                None => runs[c] = true,
            }
        }
        x
    }

    /// A density left out where each of its campaigns can move to another that's in use, for as long as one can be.
    fn moved(&self, rows: &[Row], mut x: Answer) -> Answer {
        while let Some(less) = self.used(&x).into_iter().find_map(|w| self.moved_off(rows, &x, w)) {
            x = less;
        }
        x
    }

    /// An answer with the campaigns at a wash each moved to another in use; none where one can't be.
    fn moved_off(&self, rows: &[Row], x: &Answer, wash: usize) -> Option<Answer> {
        let others: Vec<usize> = self.used(x).into_iter().filter(|w| *w != wash).collect();
        let mut runs = self.running(x);
        let mut out = None;
        for c in self.by_size(x, |c| c.wash == wash) {
            runs[c] = false;
            let to = (0..runs.len()).filter(|k| !runs[*k] && self.list[*k].group == self.list[c].group && others.contains(&self.list[*k].wash));
            let (k, moved) = to.map(Some).chain([None]).find_map(|k| {
                let mut with = runs.clone();
                k.into_iter().for_each(|k| with[k] = true);
                Some((k, self.with_these(&self.none(), rows, &with)?))
            })?;
            k.into_iter().for_each(|k| runs[k] = true);
            out = Some(moved);
        }
        out
    }

    /// An answer from flows that keep the campaign rules as they are; none where they break one.
    fn as_they_are(&self, flows: &[f64]) -> Option<Answer> {
        let r = self.ready;
        let flows: Vec<f64> = flows.iter().map(|v| if *v < NOTHING { 0.0 } else { *v }).collect();
        let runs: Vec<bool> = (0..self.list.len()).map(|c| self.fed(&flows, c) > 0.0).collect();
        if (0..runs.len()).any(|c| runs[c] && self.fed(&flows, c) < r.least(self.list[c].group)) {
            return None;
        }
        let set: Vec<bool> = (0..r.washes.len()).map(|w| self.list.iter().zip(&runs).any(|(c, r)| *r && c.wash == w)).collect();
        let same = self.from.iter().any(|w| set[*w]);
        let used = set.iter().filter(|s| **s).count();
        if r.counts_changes() && r.changes.is_some_and(|n| used > n + usize::from(same)) {
            return None;
        }
        let part = |b: bool| if b { 1.0 } else { 0.0 };
        Some(flows.into_iter().chain(runs.into_iter().chain(set).map(part)).chain([part(same)]).collect())
    }

    /// The coal a campaign is fed, in parts of the period's.
    fn fed(&self, x: &[f64], campaign: usize) -> f64 {
        self.p.ways.iter().zip(x).filter(|(w, _)| w.campaign == Some(campaign)).map(|(_, v)| v).sum()
    }

    fn running(&self, x: &[f64]) -> Vec<bool> {
        (0..self.list.len()).map(|c| x[self.run(c)] > 0.5).collect()
    }

    /// The campaigns that run of those asked for, the least fed first.
    fn by_size(&self, x: &[f64], of: impl Fn(&Could) -> bool) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.list.len()).filter(|c| x[self.run(*c)] > 0.5 && of(&self.list[*c])).collect();
        out.sort_by(|a, b| self.fed(x, *a).total_cmp(&self.fed(x, *b)));
        out
    }

    /// The washes in use, the one with the fewest campaigns first.
    fn used(&self, x: &[f64]) -> Vec<usize> {
        let at = |w: usize| self.list.iter().zip(self.running(x)).filter(|(c, runs)| *runs && c.wash == w).count();
        let mut out: Vec<(usize, usize)> = (0..self.ready.washes.len()).map(|w| (at(w), w)).filter(|n| n.0 > 0).collect();
        out.sort_unstable();
        out.into_iter().map(|n| n.1).collect()
    }

    /// Its campaigns and its densities.
    fn count(&self, x: &[f64]) -> usize {
        self.running(x).into_iter().filter(|r| *r).count() + self.used(x).len()
    }

    /// No gain: any answer that keeps the rows is as good.
    fn none(&self) -> Vec<f64> {
        vec![0.0; self.same() + 1]
    }
}

fn total(gain: &[f64], x: &[f64]) -> f64 {
    gain.iter().zip(x).map(|(g, v)| g * v).sum()
}
