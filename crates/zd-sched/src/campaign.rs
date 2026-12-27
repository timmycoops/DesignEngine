//! The campaign plan (decision 0135; Coal blender plan, CB3): what a plant can run of a period's coal, beside the ideal.
//!
//! The plant washes one feed group at a time, at one of its standard densities, into one product, or into two where it
//! washes the sinks again at a second density: the first wash's is never ranked after the second's. A campaign lasts a least time, and the density changes only so often. A
//! feed group's coal is fed as it's mixed, every source in it in proportion; coal that may go past the plant is a pile of
//! its own in its group, so what's sold as dug doesn't change what's washed.
//!
//! **Time.** Where nothing says how fast the plant is, it's taken to wash the period's coal evenly through the
//! period: a day is a day's share of the period's tonnes. A group with less than the shortest campaign's coal isn't washed.
//! With a rate, `plant_run` gives each period its [`Limits`]: what the hours allow, the piles' room and the trains.
//!
//! **Which campaigns run** is a whole-number programme, products in rank order as the ideal's are, then the fewest
//! campaigns and densities that make the same. Which run is within a ten-thousandth of the period's coal of the best.
//! The tonnes, and what easing a spec is worth, come from a linear programme with those campaigns held. Every campaign is a
//! blend the ideal could have made, so the first rank never makes more here.
//!
//! **A site's own plant.** Where a source says what the plant makes of it at each density (`Source::plant`), that is what a
//! wash gives, in place of what floats there: losses, fines and stone are in it. A second product is what the denser density
//! makes beyond the lighter one, so the fines go with the first. [`at_the_plant`] is the best of those densities with no
//! campaigns: any source's coal may be split between them. A plant's yields come from its own numbers, so nothing keeps
//! them under the perfect cut's.
//!
//! **Density changes** count one into a period unless it starts at the density the last one ended on. Where the plant has
//! more densities than it may change to, a period knows where the one before may have ended.

use crate::blend::{AtSet, Blend, Flow, HAIR, Left, Lp, Made, NOTHING, Product, SAME_CUT, Solver, Source, check, most_held, told};

/// A plant as a scenario's Plant table says it.
#[derive(Debug, Clone, PartialEq)]
pub struct Plant {
    /// Its standard densities, lightest first.
    pub densities: Vec<f64>,
    /// Whether one wash may make two products: the floats at one density, and its sinks' floats at a heavier one.
    pub two: bool,
    /// The shortest campaign, days.
    pub shortest: f64,
    /// The most density changes a month; none, any number.
    pub most_changes: Option<u32>,
}

/// A period's coal for the plant: its sources, the feed group each is in, and how long it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Dug {
    pub sources: Vec<Source>,
    pub group: Vec<usize>,
    pub days: f64,
    /// What holds a plant with a rate; none, and it washes the coal evenly through the period.
    pub limits: Option<Limits>,
}

/// What holds the plant in a period where it has a rate (CB4), in tonnes.
#[derive(Debug, Clone, PartialEq)]
pub struct Limits {
    /// What it washes in a running day, and the most it has hours for.
    pub a_day: f64,
    pub most: f64,
    /// Feed groups with more coal than their pile holds, and how much more: washed before any other coal.
    pub over: Vec<(usize, f64)>,
    /// What each product's pile has room for; none, any.
    pub room: Vec<Option<f64>>,
    /// The most railed, all products together, which makes room; none, and a pile is never full.
    pub trains: Option<f64>,
    /// Whether the pit has finished: the last of a pile is washed then however little there is.
    pub last: bool,
}

/// What the plant is set to: a density, and where its sinks are washed again, a heavier one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wash {
    pub first: f64,
    pub second: Option<f64>,
}

/// What a campaign made of a product.
#[derive(Debug, Clone, PartialEq)]
pub struct Lot {
    pub product: usize,
    pub tonnes: f64,
    pub qualities: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Campaign {
    pub group: usize,
    pub wash: Wash,
    pub fed: f64,
    /// Days into its period, and how long it lasts.
    pub starts: f64,
    pub days: f64,
    /// The first wash's, then the second's.
    pub lots: Vec<Lot>,
}

/// A period's campaign plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Where the coal went, as the ideal tells it.
    pub blend: Blend,
    /// In the order they run.
    pub campaigns: Vec<Campaign>,
    /// Density changes, one into the period with them.
    pub changes: usize,
    /// Each product's tonnes at the standard densities with no shortest campaign and no limit on changes: between it and
    /// the ideal is what the densities cost, and between it and the plan what the campaign rules do.
    pub at_densities: Vec<f64>,
    /// Feed groups with too little coal for the shortest campaign.
    pub too_little: Vec<usize>,
}

/// How near the most a rank's tonnes are chosen, as a part of the period's coal: 10 t in 100 kt. Proving the last of it
/// can't be had takes most of the time and no plant would see it.
pub const NEAR: f64 = 1e-4;

/// A month's days, for how many months a period is.
const MONTH: f64 = 365.25 / 12.0;

impl Plant {
    fn check(&self) -> Result<(), String> {
        if self.densities.is_empty() || self.densities.iter().any(|d| !d.is_finite() || *d <= 0.0) || self.densities.windows(2).any(|w| w[1] - w[0] <= SAME_CUT) {
            return Err("the plant's densities are each over 0, lightest first, none twice".into());
        }
        if !self.shortest.is_finite() || self.shortest < 0.0 {
            return Err("the plant's shortest campaign isn't a number of days".into());
        }
        Ok(())
    }

    pub(crate) fn washes(&self) -> Vec<Wash> {
        let one = self.densities.iter().map(|d| Wash { first: *d, second: None });
        let pairs = self.densities.iter().enumerate().filter(|_| self.two).flat_map(|(k, a)| self.densities[k + 1..].iter().map(|b| Wash { first: *a, second: Some(*b) }));
        one.chain(pairs).collect()
    }

    /// Density changes a period of so many days may have: a month's for each month it is, one at the least.
    fn changes_in(&self, days: f64) -> Option<usize> {
        self.most_changes.map(|n| n as usize * (days / MONTH).round().max(1.0) as usize)
    }
}

/// A campaign that could run: a feed group at a wash, into a product or two.
#[derive(Clone, Copy)]
struct Could {
    group: usize,
    /// Its place in the plant's washes.
    wash: usize,
    into: [Option<usize>; 2],
}

/// Coal fed together: a feed group's sources that may go past the plant, or those that may not.
struct Pile {
    group: usize,
    sources: Vec<usize>,
    tonnes: f64,
}

/// A plant's own yield at a density, by its place.
fn made_at(made: &[AtSet], density: f64) -> Option<usize> {
    made.iter().position(|m| (m.density - density).abs() <= SAME_CUT)
}

/// What a wash's first or second lot takes of a source: each fraction that floats in it, or a density of the plant's own
/// yields (true), with the part of the source it is. The second lot is the denser setting's less the lighter one's, and
/// nothing where that makes no more coal, or coal of a quality there can't be.
fn lot_of(s: &Source, wash: &Wash, lot: usize) -> Vec<(usize, bool, f64)> {
    let Some(made) = &s.plant else {
        return s.fractions.iter().enumerate().filter(|(_, f)| f.mass > 0.0 && Ready::floats(wash, lot, f.to)).map(|(k, f)| (k, false, f.mass)).collect();
    };
    let at = |d: f64| made_at(made, d).expect("checked as the period was made ready");
    let first = at(wash.first);
    if lot == 0 {
        return vec![(first, true, made[first].part)];
    }
    let Some(second) = wash.second.map(at) else { return Vec::new() };
    let (light, dense) = (&made[first], &made[second]);
    let more = dense.part > light.part && dense.qualities.iter().zip(&light.qualities).all(|(d, l)| dense.part * d >= light.part * l);
    if more { vec![(second, true, dense.part), (first, true, -light.part)] } else { Vec::new() }
}

/// What a tonne of a pile gives a product.
struct Gives {
    product: usize,
    tonnes: f64,
    /// Each quality times those tonnes.
    sums: Vec<f64>,
}

/// Coal of a pile sent one way: into a campaign, or past the plant. One of no pile isn't coal: what a full pile has had
/// taken off it, or what a product's pile has had railed for want of room.
struct Way {
    pile: Option<usize>,
    campaign: Option<usize>,
    gives: Vec<Gives>,
}

/// The ways coal may go in a period and the rows they keep to, in parts of its coal.
struct Programme<'a> {
    products: &'a [Product],
    ways: Vec<Way>,
    rows: Vec<(Vec<(usize, f64)>, f64)>,
    /// Each spec with a row: its product, its place there, its row and what that was scaled by.
    specs: Vec<(usize, usize, usize, f64)>,
    /// What's made the most of before any product: coal off piles that are full.
    first: Vec<f64>,
}

impl<'a> Programme<'a> {
    fn new(products: &'a [Product], piles: &[Pile], ways: Vec<Way>, total: f64) -> Self {
        let mut rows: Vec<(Vec<(usize, f64)>, f64)> = piles.iter().enumerate().map(|(n, p)| (ways.iter().enumerate().filter(|(_, w)| w.pile == Some(n)).map(|(i, _)| (i, 1.0)).collect(), p.tonnes / total)).collect();
        let mut specs = Vec::new();
        for (p, product) in products.iter().enumerate() {
            let into = || ways.iter().enumerate().flat_map(|(i, w)| w.gives.iter().filter(|g| g.product == p).map(move |g| (i, g)));
            for (s, spec) in product.specs.iter().enumerate() {
                // How far over the limit a tonne of it is, times its tonnes.
                let mut terms: Vec<(usize, f64)> = into().map(|(i, g)| (i, spec.limit.over_by(g.sums[spec.quality], g.tonnes))).collect();
                let scale = terms.iter().map(|t| t.1.abs()).fold(0.0, f64::max);
                if scale > 0.0 {
                    terms.iter_mut().for_each(|t| t.1 /= scale);
                    specs.push((p, s, rows.len(), scale));
                    rows.push((terms, 0.0));
                }
            }
            if let Some(most) = product.most_tonnes {
                rows.push((into().map(|(i, g)| (i, g.tonnes)).collect(), most / total));
            }
        }
        let first = vec![0.0; ways.len()];
        Programme { products, ways, rows, specs, first }
    }

    /// Tonnes a unit of each way gives the products of a rank.
    fn gain(&self, rank: u32) -> Vec<f64> {
        self.ways.iter().map(|w| w.gives.iter().filter(|g| self.products[g.product].rank == rank).map(|g| g.tonnes).sum()).collect()
    }

    fn made(&self, x: &[f64], p: usize) -> f64 {
        self.ways.iter().zip(x).flat_map(|(w, v)| w.gives.iter().filter(|g| g.product == p).map(move |g| g.tonnes * v)).sum()
    }

    fn ranks(&self) -> Vec<u32> {
        let mut ranks: Vec<u32> = self.products.iter().map(|p| p.rank).collect();
        ranks.sort_unstable();
        ranks.dedup();
        ranks
    }

    /// The most of each rank in turn, the ones before held: the flows, and each spec's price.
    fn most(&self, more: &[(Vec<(usize, f64)>, f64)], solver: &dyn Solver) -> Result<(Vec<f64>, Vec<Vec<f64>>), String> {
        let mut rows: Vec<_> = self.rows.iter().chain(more).cloned().collect();
        let mut worth: Vec<Vec<f64>> = self.products.iter().map(|p| vec![0.0; p.specs.len()]).collect();
        let mut x = vec![0.0; self.ways.len()];
        // Nothing the plant can wash and nothing that may go past it: there's nothing to solve.
        if self.ways.is_empty() {
            return Ok((x, worth));
        }
        let mut held = Vec::new();
        if self.first.iter().any(|f| *f > 0.0) {
            let solved = solver.most(&Lp { gain: self.first.clone(), rows: rows.clone() })?;
            sound(&solved.x, self.ways.len())?;
            held.push(rows.len());
            rows.push(hold(&self.first, &solved.x, HAIR));
        }
        for rank in self.ranks() {
            let mut lp = Lp { gain: self.gain(rank), rows: rows.clone() };
            let solved = most_held(solver, &mut lp, &held)?;
            sound(&solved.x, self.ways.len())?;
            for &(p, s, row, scale) in self.specs.iter().filter(|r| self.products[r.0].rank == rank) {
                worth[p][s] = (solved.worth[row] * self.made(&solved.x, p) / scale).max(0.0);
            }
            held.push(rows.len());
            rows.push(hold(&lp.gain, &solved.x, HAIR));
            x = solved.x;
        }
        Ok((x, worth))
    }
}

/// A row holding a gain at what an answer made of it, less a hair for the rounding.
fn hold(gain: &[f64], x: &[f64], hair: f64) -> (Vec<(usize, f64)>, f64) {
    let made: f64 = gain.iter().zip(x).map(|(g, v)| g * v).sum();
    (gain.iter().enumerate().filter(|(_, g)| **g != 0.0).map(|(i, g)| (i, -g)).collect(), -(made - hair).max(0.0))
}

fn sound(x: &[f64], n: usize) -> Result<(), String> {
    if x.len() == n && x.iter().all(|v| v.is_finite()) { Ok(()) } else { Err("the solver gave no answer to the campaigns".into()) }
}

/// A period made ready to plan: its piles and every campaign that could run.
struct Ready<'a> {
    dug: &'a Dug,
    products: &'a [Product],
    qualities: usize,
    total: f64,
    piles: Vec<Pile>,
    washes: Vec<Wash>,
    could: Vec<Could>,
    /// The shortest campaign, in parts of the period's coal.
    shortest: f64,
    changes: Option<usize>,
}

impl<'a> Ready<'a> {
    fn new(dug: &'a Dug, products: &'a [Product], plant: &Plant) -> Result<Self, String> {
        plant.check()?;
        let qualities = check(&dug.sources, products)?;
        for s in &dug.sources {
            if let Some(d) = plant.densities.iter().find(|d| s.plant.as_ref().is_some_and(|made| made_at(made, **d).is_none())) {
                return Err(format!("the plant's yield of {} at {d} isn't given", s.name));
            }
        }
        if dug.group.len() != dug.sources.len() || !(dug.days.is_finite() && dug.days > 0.0) {
            return Err("a period for the plant needs a feed group for each source and its days".into());
        }
        let mut piles: Vec<(bool, Pile)> = Vec::new();
        for (n, s) in dug.sources.iter().enumerate().filter(|(_, s)| s.tonnes > 0.0) {
            let k = piles.iter().position(|(past, p)| *past == s.bypass && p.group == dug.group[n]).unwrap_or_else(|| {
                piles.push((s.bypass, Pile { group: dug.group[n], sources: Vec::new(), tonnes: 0.0 }));
                piles.len() - 1
            });
            piles[k].1.sources.push(n);
            piles[k].1.tonnes += s.tonnes;
        }
        let piles: Vec<Pile> = piles.into_iter().map(|p| p.1).collect();
        let mut out = Ready { dug, products, qualities, total: piles.iter().map(|p| p.tonnes).sum(), piles, washes: plant.washes(), could: Vec::new(), shortest: plant.shortest / dug.days, changes: plant.changes_in(dug.days) };
        if let Some(l) = &dug.limits {
            out.shortest = if out.total > 0.0 { plant.shortest * l.a_day / out.total } else { 0.0 };
        }
        let allows = |p: usize, density: f64| products[p].highest_cut.is_none_or(|cut| density <= cut + SAME_CUT);
        for group in out.groups() {
            for (w, wash) in out.washes.iter().enumerate() {
                for a in (0..products.len()).filter(|p| allows(*p, wash.first)) {
                    let seconds: Vec<Option<usize>> = match wash.second {
                        None => vec![None],
                        Some(d) => (0..products.len()).filter(|b| *b != a && products[*b].rank >= products[a].rank && allows(*b, d)).map(Some).collect(),
                    };
                    let all = seconds.into_iter().map(|b| Could { group, wash: w, into: [Some(a), b] });
                    // One that makes nothing of a product it's for isn't a campaign.
                    let makes = |c: &Could| (0..2).filter(|l| c.into[*l].is_some()).all(|l| out.piles.iter().filter(|p| p.group == group).any(|p| out.gives(p, wash, l, a).tonnes > 0.0));
                    let list: Vec<Could> = all.filter(makes).collect();
                    out.could.extend(list);
                }
            }
        }
        Ok(out)
    }

    fn groups(&self) -> Vec<usize> {
        let mut g: Vec<usize> = self.piles.iter().map(|p| p.group).collect();
        g.sort_unstable();
        g.dedup();
        g
    }

    fn group_tonnes(&self, group: usize) -> f64 {
        self.piles.iter().filter(|p| p.group == group).map(|p| p.tonnes).sum()
    }

    /// The least a campaign of a group is fed, in parts of the period's coal: the shortest's, or the last of its pile.
    fn least(&self, group: usize) -> f64 {
        if self.dug.limits.as_ref().is_some_and(|l| l.last) { self.shortest.min(self.group_tonnes(group) / self.total * (1.0 - 10.0 * NOTHING)) } else { self.shortest }
    }

    /// Whether a group has the shortest campaign's coal.
    fn enough(&self, group: usize) -> bool {
        self.group_tonnes(group) >= self.total * self.least(group) * (1.0 - 1e-9)
    }

    /// Whether a fraction floats in a wash's first or second lot.
    fn floats(wash: &Wash, lot: usize, to: Option<f64>) -> bool {
        let under = |d: f64| to.is_some_and(|t| t <= d + SAME_CUT);
        if lot == 0 { under(wash.first) } else { wash.second.is_some_and(under) && !under(wash.first) }
    }

    /// What a tonne of a pile gives a product: a lot of a wash.
    fn gives(&self, pile: &Pile, wash: &Wash, lot: usize, product: usize) -> Gives {
        let mut g = Gives { product, tonnes: 0.0, sums: vec![0.0; self.qualities] };
        for s in pile.sources.iter().map(|n| &self.dug.sources[*n]) {
            for (k, set, part) in lot_of(s, wash, lot) {
                let t = s.tonnes / pile.tonnes * part * s.efficiency[product] * s.water.product;
                g.tonnes += t;
                g.sums.iter_mut().zip(s.qualities(k, set)).for_each(|(sum, q)| *sum += t * q);
            }
        }
        g
    }

    /// The programme of some campaigns, each named by its place in `list`, and the coal that may go past the plant.
    fn programme(&self, list: &[Could]) -> Programme<'a> {
        let mut ways = Vec::new();
        for (c, could) in list.iter().enumerate() {
            for (n, p) in self.piles.iter().enumerate().filter(|(_, p)| p.group == could.group) {
                let gives = (0..2).filter_map(|l| could.into[l].map(|product| self.gives(p, &self.washes[could.wash], l, product))).filter(|g| g.tonnes > 0.0).collect();
                ways.push(Way { pile: Some(n), campaign: Some(c), gives });
            }
        }
        for (n, p) in self.piles.iter().enumerate().filter(|(_, p)| self.dug.sources[p.sources[0]].bypass) {
            let sums: Vec<f64> = (0..self.qualities).map(|q| p.sources.iter().map(|s| self.dug.sources[*s].tonnes / p.tonnes * self.dug.sources[*s].raw(q)).sum()).collect();
            ways.extend((0..self.products.len()).map(|product| Way { pile: Some(n), campaign: None, gives: vec![Gives { product, tonnes: 1.0, sums: sums.clone() }] }));
        }
        let Some(limits) = &self.dug.limits else { return Programme::new(self.products, &self.piles, ways, self.total) };
        // A column a full pile, and one a product whose pile may be: neither is coal.
        let aside = |ways: &mut Vec<Way>| {
            ways.push(Way { pile: None, campaign: None, gives: Vec::new() });
            ways.len() - 1
        };
        let over: Vec<(usize, usize, f64)> = limits.over.iter().map(|(g, t)| (aside(&mut ways), *g, t / self.total)).collect();
        let railed: Vec<(usize, usize, f64)> = if limits.trains.is_some() { limits.room.iter().enumerate().filter_map(|(p, r)| Some((p, (*r)?))).map(|(p, r)| (aside(&mut ways), p, r.max(0.0) / self.total)).collect() } else { Vec::new() };
        let mut p = Programme::new(self.products, &self.piles, ways, self.total);
        let places = |f: &dyn Fn(&Way) -> f64| -> Vec<(usize, f64)> { p.ways.iter().enumerate().map(|(i, w)| (i, f(w))).filter(|t| t.1 != 0.0).collect() };
        let mut rows = vec![(places(&|w| f64::from(u8::from(w.campaign.is_some()))), limits.most / self.total)];
        for &(k, group, most) in &over {
            rows.push((vec![(k, 1.0)], most));
            let mut off = places(&|w| if w.pile.is_some_and(|n| self.piles[n].group == group) { -1.0 } else { 0.0 });
            off.push((k, 1.0));
            rows.push((off, 0.0));
        }
        for &(k, product, room) in &railed {
            let mut made = places(&|w| w.gives.iter().filter(|g| g.product == product).map(|g| g.tonnes).sum());
            made.push((k, -1.0));
            rows.push((made, room));
        }
        if let Some(trains) = limits.trains.filter(|_| !railed.is_empty()) {
            rows.push((railed.iter().map(|r| (r.0, 1.0)).collect(), trains / self.total));
        }
        p.rows.extend(rows);
        over.iter().for_each(|o| p.first[o.0] = 1.0);
        p
    }

    /// Each campaign fed the shortest's coal at the least: rows for the ones that run. Less a hair, as they were chosen by
    /// a solver to one: a few seconds of a day.
    fn long_enough(&self, p: &Programme<'_>, list: &[Could], hair: f64) -> Vec<(Vec<(usize, f64)>, f64)> {
        let least = |c: &Could| self.least(c.group) - hair;
        list.iter().enumerate().filter(|(_, could)| least(could) > 0.0).map(|(c, could)| (p.ways.iter().enumerate().filter(|(_, w)| w.campaign == Some(c)).map(|(i, _)| (i, -1.0)).collect(), -least(could))).collect()
    }

    /// Whether the plant has more washes than it may change between, so which it's at matters from period to period.
    fn counts_changes(&self) -> bool {
        self.changes.is_some_and(|n| self.washes.len() > n)
    }

    /// The campaigns that run: the most of each rank in turn, then the fewest campaigns and densities that make it. `from`
    /// is which washes the period before may have ended at.
    fn chosen(&self, from: &[usize], solver: &dyn Solver) -> Result<Vec<Could>, String> {
        let list: Vec<Could> = self.could.iter().filter(|c| self.enough(c.group)).copied().collect();
        if list.is_empty() {
            return Ok(list);
        }
        let p = self.programme(&list);
        let (ways, runs) = (p.ways.len(), list.len());
        let (run, set, same) = (|c: usize| ways + c, |w: usize| ways + runs + w, ways + runs + self.washes.len());
        let mut rows = p.rows.clone();
        for (c, could) in list.iter().enumerate() {
            let fed = |sign: f64| p.ways.iter().enumerate().filter(move |(_, w)| w.campaign == Some(c)).map(move |(i, _)| (i, sign));
            rows.push((fed(1.0).chain([(run(c), -self.group_tonnes(could.group) / self.total)]).collect(), 0.0));
            if self.shortest > 0.0 {
                rows.push((fed(-1.0).chain([(run(c), self.least(could.group))]).collect(), 0.0));
            }
            rows.push((vec![(run(c), 1.0), (set(could.wash), -1.0)], 0.0));
        }
        if let Some(n) = self.changes.filter(|_| self.counts_changes()) {
            // A period's changes are its washes, less one where it starts at the last one's.
            rows.push(((0..self.washes.len()).map(|w| (set(w), 1.0)).chain([(same, -1.0)]).collect(), n as f64));
            rows.push((from.iter().map(|w| (set(*w), -1.0)).chain([(same, 1.0)]).collect(), 0.0));
        }
        let whole: Vec<usize> = (ways..=same).collect();
        let columns = same + 1;
        let gain_of = |gain: &[f64], x: &[f64]| -> f64 { gain.iter().zip(x).map(|(g, v)| g * v).sum() };
        // Whole numbers are slow, so first what each rank could come to with the campaigns in parts: where that's no more
        // than there is already, there's nothing to choose.
        let better = |gain: Vec<f64>, rows: &[(Vec<(usize, f64)>, f64)], x: Vec<f64>, near: f64| -> Result<Vec<f64>, String> {
            let mut lp = Lp { gain, rows: rows.to_vec() };
            let kept = lp.rows.len();
            lp.rows.extend(whole.iter().map(|k| (vec![(*k, 1.0)], 1.0)));
            if let Ok(parts) = solver.most(&lp)
                && gain_of(&lp.gain, &parts.x) <= gain_of(&lp.gain, &x) + near
            {
                return Ok(x);
            }
            lp.rows.truncate(kept);
            let x = solver.most_whole(&lp, &whole, &x, near)?;
            sound(&x, columns)?;
            Ok(x)
        };
        // The most with no campaign rules, where it keeps them all the same; else nothing washed, which always does.
        let free = p.most(&[], solver)?.0;
        let mut x = self.with_runs(&p, &list, &free, from).unwrap_or_else(|| vec![0.0; columns]);
        let full = p.first.iter().any(|f| *f > 0.0).then(|| p.first.clone());
        for mut gain in full.into_iter().chain(p.ranks().into_iter().map(|rank| p.gain(rank))) {
            gain.resize(columns, 0.0);
            x = better(gain.clone(), &rows, x, NEAR)?;
            rows.push(hold(&gain, &x, NOTHING * 10.0));
        }
        // Campaigns and densities are counted, so within one of the fewest is the fewest.
        let mut fewest = vec![0.0; columns];
        fewest[ways..same].fill(-1.0);
        x = better(fewest, &rows, x, 0.99)?;
        Ok(list.into_iter().enumerate().filter(|(c, _)| x[run(*c)] > 0.5).map(|(_, c)| c).collect())
    }

    /// An answer for `chosen` from flows that keep the campaign rules as they are; none where they break one.
    fn with_runs(&self, p: &Programme<'_>, list: &[Could], flows: &[f64], from: &[usize]) -> Option<Vec<f64>> {
        let flows: Vec<f64> = flows.iter().map(|v| if *v < NOTHING { 0.0 } else { *v }).collect();
        let fed = |c: usize| -> f64 { p.ways.iter().zip(&flows).filter(|(w, _)| w.campaign == Some(c)).map(|(_, v)| v).sum() };
        let runs: Vec<bool> = (0..list.len()).map(|c| fed(c) > 0.0).collect();
        if (0..list.len()).any(|c| runs[c] && fed(c) < self.least(list[c].group)) {
            return None;
        }
        let set: Vec<bool> = (0..self.washes.len()).map(|w| list.iter().zip(&runs).any(|(c, r)| *r && c.wash == w)).collect();
        let same = from.iter().any(|w| set[*w]);
        let used = set.iter().filter(|s| **s).count();
        if self.counts_changes() && self.changes.is_some_and(|n| used > n + usize::from(same)) {
            return None;
        }
        let part = |b: bool| if b { 1.0 } else { 0.0 };
        Some(flows.into_iter().chain(runs.into_iter().chain(set).map(part)).chain([part(same)]).collect())
    }

    /// The plan with its campaigns chosen, not yet in order.
    fn planned(&self, list: &[Could], solver: &dyn Solver) -> Result<(Plan, Vec<usize>), String> {
        let (blend, campaigns, washes) = self.placed(list, solver)?;
        // With a rate its coal waits for more to come, and what the densities allow is asked of the coal as it was dug.
        let (at_densities, too_little) = if self.dug.limits.is_some() {
            (vec![0.0; self.products.len()], Vec::new())
        } else {
            let free = self.programme(&self.could);
            let (most, _) = free.most(&[], solver)?;
            ((0..self.products.len()).map(|k| free.made(&most, k) * self.total).collect(), self.groups().into_iter().filter(|g| !self.enough(*g)).collect())
        };
        Ok((Plan { blend, campaigns, changes: 0, at_densities, too_little }, washes))
    }

    /// Where the coal goes with these campaigns, each one and the wash it's at.
    fn placed(&self, list: &[Could], solver: &dyn Solver) -> Result<(Blend, Vec<Campaign>, Vec<usize>), String> {
        let p = self.programme(list);
        // Chosen to the choosing's tolerance in every row, which together may come to more than one hair: then ten, and at
        // the most a hundred, a part in five thousand of the coal.
        let with = |hairs: f64| p.most(&self.long_enough(&p, list, 20.0 * NOTHING * hairs), solver);
        let (mut x, worth) = with(1.0).or_else(|_| with(10.0)).or_else(|_| with(100.0))?;
        x.iter_mut().for_each(|v| *v = if *v < NOTHING { 0.0 } else { *v * self.total });
        let worth: Vec<Vec<f64>> = worth.into_iter().map(|w| w.into_iter().map(|v| v * self.total).collect()).collect();
        let sources = &self.dug.sources;
        // Each source's share of what its pile sent, by product and fraction.
        let mut washed = vec![0.0; sources.len()];
        let mut flows: Vec<(Flow, f64)> = Vec::new();
        for (way, v) in p.ways.iter().zip(&x).filter(|(_, v)| **v > 0.0) {
            let Some(pile) = way.pile.map(|n| &self.piles[n]) else { continue };
            for &n in &pile.sources {
                let s = &sources[n];
                let sent = v * s.tonnes / pile.tonnes;
                match way.campaign {
                    None => flows.push((Flow { source: n, fraction: None, set: false, product: way.gives[0].product, gives: 1.0 }, sent)),
                    Some(c) => {
                        washed[n] += sent;
                        for (lot, product) in list[c].into.iter().enumerate().filter_map(|(l, p)| p.map(|p| (l, p))) {
                            let takes = lot_of(s, &self.washes[list[c].wash], lot);
                            flows.extend(takes.into_iter().map(|(k, set, part)| (Flow { source: n, fraction: Some(k), set, product, gives: part * s.efficiency[product] * s.water.product }, sent)));
                        }
                    }
                }
            }
        }
        flows.sort_by_key(|(f, _)| (f.source, f.product));
        let (flows, sent): (Vec<Flow>, Vec<f64>) = flows.into_iter().unzip();
        let mut blend = told(sources, self.products, self.qualities, &flows, &sent, &worth, &washed);
        self.say_unmet(&mut blend.products);

        let rate = self.dug.limits.as_ref().map_or(self.total / self.dug.days, |l| l.a_day);
        let mut campaigns = Vec::new();
        let mut washes = Vec::new();
        for (c, could) in list.iter().enumerate() {
            let mine = || p.ways.iter().zip(&x).filter(|(w, _)| w.campaign == Some(c));
            let fed: f64 = mine().map(|(_, v)| v).sum();
            if fed <= 0.0 {
                continue;
            }
            let lot = |product: usize| {
                let of = || mine().flat_map(|(w, v)| w.gives.iter().filter(|g| g.product == product).map(move |g| (g, *v)));
                let tonnes: f64 = of().map(|(g, v)| g.tonnes * v).sum();
                Lot { product, tonnes, qualities: (0..self.qualities).map(|q| of().map(|(g, v)| g.sums[q] * v).sum::<f64>() / tonnes).collect() }
            };
            campaigns.push(Campaign { group: could.group, wash: self.washes[could.wash], fed, starts: 0.0, days: fed / rate, lots: could.into.iter().flatten().map(|p| lot(*p)).collect() });
            washes.push(could.wash);
        }
        Ok((blend, campaigns, washes))
    }

    /// Where none of a product was made: the specs no campaign here, nor coal past the plant, meets on its own.
    fn say_unmet(&self, made: &mut [Made]) {
        let list: Vec<Could> = self.could.iter().filter(|c| self.enough(c.group)).copied().collect();
        let all = self.programme(&list);
        for (p, m) in made.iter_mut().enumerate() {
            let into = || all.ways.iter().flat_map(|w| &w.gives).filter(|g| g.product == p);
            m.open = into().next().is_some();
            m.unmet = if m.tonnes > 0.0 { Vec::new() } else { self.products[p].specs.iter().enumerate().filter(|(_, s)| !into().any(|g| s.limit.over_by(g.sums[s.quality], g.tonnes) <= g.tonnes * 1e-9)).map(|(k, _)| k).collect() };
        }
    }

    /// A period with no coal.
    fn nothing(&self) -> Plan {
        let none = |p: &Product| Made { tonnes: 0.0, qualities: vec![None; self.qualities], parts: Vec::new(), specs: Vec::new(), unmet: (0..p.specs.len()).collect(), cut_adds: 0.0, open: false };
        Plan { blend: Blend { products: self.products.iter().map(none).collect(), sources: vec![Left { rejects: 0.0, not_placed: 0.0 }; self.dug.sources.len()] }, campaigns: Vec::new(), changes: 0, at_densities: vec![0.0; self.products.len()], too_little: Vec::new() }
    }

    fn plan(&self, from: &[usize], solver: &dyn Solver) -> Result<(Plan, Vec<usize>), String> {
        if self.total <= 0.0 {
            return Ok((self.nothing(), Vec::new()));
        }
        self.planned(&self.chosen(from, solver)?, solver)
    }
}

/// The best a plant's densities make of a period's coal, and what of each source is washed at each.
#[derive(Debug, Clone, PartialEq)]
pub struct AtDensities {
    pub blend: Blend,
    /// A source, the wash it's at and the tonnes of it washed so. What's left of it is sold as dug or not placed.
    pub washed: Vec<(usize, Wash, f64)>,
}

/// The best a plant's densities make of a period's coal, with no campaigns: any source's coal may be split between them.
/// `two` lets a wash make two products.
pub fn at_the_plant(sources: &[Source], products: &[Product], densities: &[f64], two: bool, solver: &dyn Solver) -> Result<AtDensities, String> {
    // Each source a feed group of its own, no campaign too short and no limit on changes.
    let plant = Plant { densities: densities.to_vec(), two, shortest: 0.0, most_changes: None };
    let d = Dug { sources: sources.to_vec(), group: (0..sources.len()).collect(), days: 1.0, limits: None };
    let r = Ready::new(&d, products, &plant)?;
    if r.total <= 0.0 {
        return Ok(AtDensities { blend: r.nothing().blend, washed: Vec::new() });
    }
    let (blend, washes, _) = r.placed(&r.could, solver)?;
    // One of each way into the products, so a source may be at the same wash more than once.
    let mut washed: Vec<(usize, Wash, f64)> = Vec::new();
    for c in washes {
        match washed.iter_mut().find(|w| w.0 == c.group && w.1 == c.wash) {
            Some(w) => w.2 += c.fed,
            None => washed.push((c.group, c.wash, c.fed)),
        }
    }
    Ok(AtDensities { blend, washed })
}

/// One period's campaigns, not yet in order, and the wash each is at; `from` is which the plant may be at as it starts.
pub(crate) fn plan_from(dug: &Dug, products: &[Product], plant: &Plant, from: &[usize], solver: &dyn Solver) -> Result<(Plan, Vec<usize>), String> {
    Ready::new(dug, products, plant)?.plan(from, solver)
}

/// Every period's campaign plan, in order; a refusal names its period by place. Periods are worked side by side, and one
/// again where it can't start at a density the last could end at.
pub fn campaign_plans(periods: &[Dug], products: &[Product], plant: &Plant, solver: &(dyn Solver + Sync)) -> Result<Vec<Plan>, (usize, String)> {
    let ready: Vec<Ready<'_>> = periods.iter().enumerate().map(|(n, d)| Ready::new(d, products, plant).map_err(|e| (n, e))).collect::<Result<_, _>>()?;
    let washes = plant.washes().len();
    let all: Vec<usize> = (0..washes).collect();
    let mut plans: Vec<(Plan, Vec<usize>)> = crate::side_by_side(ready.len(), |n| ready[n].plan(&all, solver)).into_iter().enumerate().map(|(n, p)| p.map_err(|e| (n, e))).collect::<Result<_, _>>()?;
    // Each was let start at any density. That's its best still where it starts at one the last may have ended at, or has a
    // change to spare; only the others are worked again. A plant's first density is no change.
    let mut from = all;
    for (n, r) in ready.iter().enumerate() {
        let u = used(&plans[n].1);
        if r.counts_changes() && r.changes.is_some_and(|c| u.len() > c) && !u.iter().any(|w| from.contains(w)) {
            plans[n] = r.plan(&from, solver).map_err(|e| (n, e))?;
        }
        from = may_end(&plans[n].1, &from);
    }
    in_order(&mut plans, washes);
    Ok(plans.into_iter().map(|p| p.0).collect())
}

/// The washes used in a period, lightest first, each once.
fn used(at: &[usize]) -> Vec<usize> {
    let mut u = at.to_vec();
    u.sort_unstable();
    u.dedup();
    u
}

/// Which washes a period may end at, by where the one before may have: any it uses but the one it has to start at. One
/// with no campaigns leaves the plant as it was.
pub(crate) fn may_end(at: &[usize], from: &[usize]) -> Vec<usize> {
    let u = used(at);
    let start: Vec<usize> = u.iter().copied().filter(|w| from.contains(w)).collect();
    match (u.len(), start.as_slice()) {
        (0, _) => from.to_vec(),
        (n, [only]) if n > 1 => u.into_iter().filter(|w| w != only).collect(),
        _ => u,
    }
}

/// Each period's campaigns put in order, its densities one after another: starting where the last period ended where it can,
/// and ending where the next can start. Counts the changes and gives each campaign its start.
pub(crate) fn in_order(plans: &mut [(Plan, Vec<usize>)], washes: usize) {
    let uses: Vec<Vec<usize>> = plans.iter().map(|p| used(&p.1)).collect();
    let mut from: Vec<Vec<usize>> = vec![(0..washes).collect()];
    for u in &uses {
        from.push(may_end(u, &from[from.len() - 1]));
    }
    let mut last: Option<usize> = None;
    for (n, (plan, at)) in plans.iter_mut().enumerate() {
        let u = &uses[n];
        if u.is_empty() {
            continue;
        }
        let next = uses[n + 1..].iter().find(|u| !u.is_empty());
        let start = last.filter(|w| u.contains(w));
        // The end the next period can start at, else the heaviest; never the start where there's more than one.
        let ends = || from[n + 1].iter().copied().filter(|w| u.contains(w) && (u.len() == 1 || Some(*w) != start));
        let end = ends().find(|w| next.is_some_and(|x| x.contains(w))).or_else(|| ends().next_back()).unwrap_or(u[u.len() - 1]);
        let first = start.or_else(|| u.iter().copied().find(|w| *w != end)).unwrap_or(end);
        let place = |w: usize| if w == first { 0 } else if w == end { washes + 1 } else { w + 1 };
        plan.changes = u.len() - usize::from(last.is_none() || start.is_some());
        let mut order: Vec<usize> = (0..at.len()).collect();
        order.sort_by_key(|k| (place(at[*k]), plan.campaigns[*k].group));
        plan.campaigns = order.into_iter().map(|k| plan.campaigns[k].clone()).collect();
        let mut day = 0.0;
        for c in &mut plan.campaigns {
            c.starts = day;
            day += c.days;
        }
        last = Some(end);
    }
}
