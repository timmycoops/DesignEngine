//! The plant run with its hours, its piles and the trains (decision 0135; Coal blender plan, CB4), a period after another.
//!
//! **ROM piles.** Each feed group's coal waits on a pile of its own, mixed as it comes in, so what's taken off it is the
//! pile's average. A period's coal is all there from its start, as the ideal's is. What the plant hasn't the hours for is
//! washed later, at the quality it went in. A pile with more on it than it has room for is washed first, before better
//! coal elsewhere; the pit isn't held back by one, so a pile may end over its room, and says so.
//!
//! **Product piles.** What's made goes on its product's pile and trains take it off, so many tonnes a month for all products
//! together: first what a pile has no room for, then by rank. No more is made than the piles and the trains can take. With
//! no limit on the trains everything made is railed in its period.
//!
//! **After the pit** the plant runs on until the piles are empty. From the last period coal is dug in, the last of a pile is
//! washed however little there is, as no more is coming; what meets no spec, washed or not, stays, and is what's left at the end.
//!
//! Periods are worked in order, as each starts with what the last one left.
//!
//! **By price** (PC1) each pile's coal is given a value for later from the whole run first (`campaign::ahead`), and a period
//! washes what makes more now than that. The plant may then have hours left and coal waiting: it's kept. The run is worked by
//! rank too, beside it, and the better is given back: the fewer tonnes short of the least wanted, then the more it's worth.
//! Trains take the dearest product first, after what a pile has no room for.

use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate};

use crate::blend::{Blend, Product, Solver, Source, by_price};
use crate::calendar::{Timeline, UnitClock};
use crate::campaign::{Ahead, Coming, Dug, Limits, NEAR, Plan, Plant, in_order, may_end, plan_from, worth_kept};

/// Coal on a pile or dug: the tonnes on each washability curve, and the stone in it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Heap {
    pub coal: BTreeMap<usize, f64>,
    pub stone: f64,
}

impl Heap {
    pub fn tonnes(&self) -> f64 {
        self.coal.values().sum::<f64>() + self.stone
    }

    pub fn add(&mut self, more: &Heap) {
        for (curve, t) in &more.coal {
            *self.coal.entry(*curve).or_default() += t;
        }
        self.stone += more.stone;
    }

    /// So much of it, all of it alike.
    pub fn part(&self, share: f64) -> Heap {
        Heap { coal: self.coal.iter().map(|(c, t)| (*c, t * share)).collect(), stone: self.stone * share }
    }
}

/// A product's pile: what's on it as the run starts, and what it holds; none, any.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ProductPile {
    pub start: f64,
    pub room: Option<f64>,
}

/// The plant's rate and hours, its piles and the trains.
#[derive(Debug, Clone)]
pub struct Works<'a> {
    /// Tonnes fed an operating hour.
    pub rate: f64,
    pub clock: &'a UnitClock,
    /// What each feed group's ROM pile holds; none, any.
    pub rooms: Vec<Option<f64>>,
    pub products: Vec<ProductPile>,
    /// The most railed a month, all products together; none, any.
    pub trains: Option<f64>,
}

/// A period: its clock hours, and how many months it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    pub from: f64,
    pub to: f64,
    pub months: f64,
}

/// How many months a stretch of clock hours is: each calendar month's part of it, a whole one as 1.
pub fn months_in(line: &Timeline, from: f64, to: f64) -> f64 {
    let mut out = 0.0;
    let mut month = line.at(from).date().with_day(1).expect("a first");
    loop {
        // From the schedule's first day, which may be part way through its month.
        let hours = |d: NaiveDate| 24.0 * (d - line.start).num_days() as f64;
        let next = month + Months::new(1);
        let (a, b) = (hours(month), hours(next));
        if a >= to {
            return out;
        }
        out += (b.min(to) - a.max(from)) / (b - a);
        month = next;
    }
}

/// The coal the plant is given.
pub struct Supply<'a> {
    /// The feed group of each source.
    pub group: Vec<usize>,
    /// What's on the piles as the run starts, a source.
    pub start: Vec<Heap>,
    /// What's dug in each period, a source; the pit is done after the last.
    pub dug: Vec<BTreeMap<usize, Heap>>,
    /// The periods, on past the pit's last for the plant to run on in.
    pub periods: Vec<Stretch>,
    /// A source's coal as the blend takes it, from what's on its pile.
    pub source: &'a (dyn Fn(usize, &Heap) -> Source + Sync),
}

/// A product's pile over a period, in tonnes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stock {
    pub start: f64,
    pub made: f64,
    pub railed: f64,
    pub end: f64,
}

/// What stopped the plant washing more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// It ran every hour it had.
    Hours,
    /// It washed all it could make product of.
    Coal,
    /// Its product piles are full, waiting for trains.
    Trains,
    /// Coal that could be washed is worth more later.
    Kept,
}

impl Held {
    pub fn word(self) -> &'static str {
        match self {
            Held::Hours => "Hours",
            Held::Coal => "Coal",
            Held::Trains => "Trains",
            Held::Kept => "Kept",
        }
    }
}

/// A period run.
#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    pub period: usize,
    /// Which source each of the plan's is.
    pub of: Vec<usize>,
    /// Those sources as they were washed: what was on the pile and what was dug.
    pub sources: Vec<Source>,
    pub plan: Plan,
    /// Tonnes of each source on its pile at the start, dug, and on it at the end.
    pub start: Vec<f64>,
    pub dug: Vec<f64>,
    pub end: Vec<f64>,
    pub products: Vec<Stock>,
    /// Operating hours there were, the tonnes they allow, and the tonnes washed.
    pub hours: f64,
    pub most: f64,
    pub washed: f64,
    /// The most the trains could take.
    pub trains: Option<f64>,
    pub held: Held,
    /// Tonnes the plant had hours for and kept for later, as they're worth more then.
    pub kept: f64,
}

/// A whole run's product, by one way of choosing.
#[derive(Debug, Clone, PartialEq)]
pub struct Total {
    pub made: Vec<f64>,
    /// What each sells for, $.
    pub value: Vec<f64>,
    /// What washing cost, $.
    pub washing: f64,
    /// Products at their prices, less what washing cost.
    pub worth: f64,
    /// Tonnes each is short of the least wanted, every period together.
    pub short: Vec<f64>,
}

impl Total {
    /// Tonnes short of the least wanted, every product together.
    pub fn all_short(&self) -> f64 {
        self.short.iter().sum()
    }
}

/// A run by price beside the same by rank.
#[derive(Debug, Clone, PartialEq)]
pub struct Beside {
    pub by_price: Total,
    pub by_rank: Total,
    /// The run by rank was the better, and is the one given.
    pub rank_kept: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub ran: Vec<Ran>,
    /// Where products are made by price.
    pub beside: Option<Beside>,
}

/// Under this many tonnes a pile is empty: what's left is the solver's rounding.
pub const EMPTY: f64 = 0.5;
/// Under this, 100 g, what's left of a source is taken off its pile, or it would be carried and solved for every period after.
pub const DUST: f64 = 1e-4;

/// Every period run, on until the piles are empty or nothing more can be done with them; a refusal names its period.
/// `products` is each period's, as prices and tonnes may change from one to the next.
pub fn plant_run(coal: &Supply<'_>, products: &[Vec<Product>], plant: &Plant, works: &Works<'_>, solver: &(dyn Solver + Sync)) -> Result<Run, (usize, String)> {
    if !products.iter().any(|p| by_price(p)) {
        return Ok(Run { ran: run(coal, products, plant, works, solver, None)?, beside: None });
    }
    Ok(plant_runs(coal, &[products], plant, works, solver)?.swap_remove(0))
}

/// The same by price at each of several prices, side by side: `ways` are each period's products at each, alike but for
/// their prices. By rank none of those has a say, so that run is worked once and valued at each.
pub fn plant_runs(coal: &Supply<'_>, ways: &[&[Vec<Product>]], plant: &Plant, works: &Works<'_>, solver: &(dyn Solver + Sync)) -> Result<Vec<Run>, (usize, String)> {
    let Some(first) = ways.first() else { return Ok(Vec::new()) };
    let ranked = by_rank(first);
    let (priced, ranked) = std::thread::scope(|scope| {
        let rank = scope.spawn(|| run(coal, &ranked, plant, works, solver, None));
        let price = |products: &[Vec<Product>]| coming(coal, products, plant, works, solver).map_err(|e| (0, e)).and_then(|ahead| run(coal, products, plant, works, solver, Some(&ahead)));
        let priced: Vec<_> = ways.iter().map(|products| scope.spawn(move || price(products))).collect();
        let done = |e| std::panic::resume_unwind(e);
        (priced.into_iter().map(|p| p.join().unwrap_or_else(done)).collect::<Result<Vec<_>, _>>(), rank.join().unwrap_or_else(done))
    });
    let (priced, ranked) = (priced?, ranked?);
    // Two runs are as short as each other within what the campaigns are chosen to.
    let near = NEAR * coal.start.iter().chain(coal.dug.iter().flat_map(|d| d.values())).map(Heap::tonnes).sum::<f64>();
    let better = |(priced, products): (Vec<Ran>, &&[Vec<Product>])| {
        let (by_price, by_rank) = (total(&priced, products), total(&ranked, products));
        let rank_kept = if (by_price.all_short() - by_rank.all_short()).abs() > near { by_rank.all_short() < by_price.all_short() } else { by_rank.worth > by_price.worth };
        Run { ran: if rank_kept { ranked.clone() } else { priced }, beside: Some(Beside { by_price, by_rank, rank_kept }) }
    };
    Ok(priced.into_iter().zip(ways).map(better).collect())
}

/// Each period's products as they're made by rank: with no prices.
pub fn by_rank(products: &[Vec<Product>]) -> Vec<Vec<Product>> {
    products.iter().map(|p| p.iter().map(|p| Product { price: None, ..p.clone() }).collect()).collect()
}

/// What a run made, what it's worth at each period's prices, and what it's short of.
fn total(ran: &[Ran], products: &[Vec<Product>]) -> Total {
    total_of(products[0].len(), ran.iter().map(|r| (&r.plan.blend, r.sources.as_slice(), products[r.period].as_slice())))
}

/// The same of any blends, a period each: what was made, of which sources, and its products with their prices.
pub fn total_of<'a>(products: usize, periods: impl Iterator<Item = (&'a Blend, &'a [Source], &'a [Product])>) -> Total {
    let none = || vec![0.0; products];
    let mut out = Total { made: none(), value: none(), washing: 0.0, worth: 0.0, short: none() };
    for (blend, sources, products) in periods {
        out.washing += blend.washed(sources).iter().zip(sources).map(|(t, s)| t * s.wash_cost).sum::<f64>();
        for (k, value) in blend.sells_for(products).into_iter().enumerate() {
            out.value[k] += value;
            out.made[k] += blend.products[k].tonnes;
            out.short[k] += (products[k].least_tonnes.unwrap_or(0.0) - blend.products[k].tonnes).max(0.0);
        }
    }
    out.worth = out.value.iter().sum::<f64>() - out.washing;
    out
}

/// What the plant can feed in a period, by its hours.
fn most_in(works: &Works<'_>, when: &Stretch) -> f64 {
    works.rate * (works.clock.op_at(when.to) - works.clock.op_at(when.from))
}

/// What each pile's coal is worth kept, from the whole run: on past the pit until the hours and the trains could be through
/// all its coal.
fn coming(coal: &Supply<'_>, products: &[Vec<Product>], plant: &Plant, works: &Works<'_>, solver: &dyn Solver) -> Result<Ahead, String> {
    let mut all = coal.start.clone();
    let mut dug: Vec<Vec<f64>> = Vec::new();
    let mut waiting = 0.0;
    for (n, when) in coal.periods.iter().enumerate() {
        if n >= coal.dug.len() && waiting < EMPTY {
            break;
        }
        let mut of: Vec<f64> = if n == 0 { coal.start.iter().map(Heap::tonnes).collect() } else { vec![0.0; all.len()] };
        for (s, h) in coal.dug.get(n).into_iter().flatten() {
            of[*s] += h.tonnes();
            all[*s].add(h);
        }
        let through = works.trains.map_or(f64::INFINITY, |t| t * when.months).min(most_in(works, when));
        waiting = (waiting + of.iter().sum::<f64>() - through).max(0.0);
        dug.push(of);
    }
    let when = &coal.periods[..dug.len()];
    let c = Coming {
        sources: all.iter().enumerate().map(|(s, h)| (coal.source)(s, h)).collect(),
        group: coal.group.clone(),
        most: when.iter().map(|w| most_in(works, w)).collect(),
        trains: when.iter().map(|w| works.trains.map(|t| t * w.months)).collect(),
        stock: works.products.iter().map(|p| (p.start, p.room)).collect(),
        dug,
    };
    worth_kept(&c, products, plant, solver)
}

/// One run, its products by rank or by price as they say; `ahead` is what coal is worth kept.
fn run(coal: &Supply<'_>, products: &[Vec<Product>], plant: &Plant, works: &Works<'_>, solver: &dyn Solver, ahead: Option<&Ahead>) -> Result<Vec<Ran>, (usize, String)> {
    let washes = plant.washes().len();
    let mut from: Vec<usize> = (0..washes).collect();
    let mut heaps = coal.start.clone();
    let mut stock: Vec<f64> = works.products.iter().map(|p| p.start).collect();
    let mut out: Vec<Ran> = Vec::new();
    let mut plans: Vec<(Plan, Vec<usize>)> = Vec::new();
    // Periods past the pit in which nothing moved, and how many of them the plant had hours in.
    let (mut still, mut tried) = (0, 0);
    let nothing = BTreeMap::new();
    for (n, when) in coal.periods.iter().enumerate() {
        let products = &products[n];
        // No more is coming once the last is dug.
        let (last, past) = (n + 1 >= coal.dug.len(), n >= coal.dug.len());
        if past && heaps.iter().map(Heap::tonnes).sum::<f64>() < EMPTY && stock.iter().sum::<f64>() < EMPTY {
            break;
        }
        let dug = coal.dug.get(n).unwrap_or(&nothing);
        let start: Vec<f64> = heaps.iter().map(Heap::tonnes).collect();
        for (s, h) in dug {
            heaps[*s].add(h);
        }
        // One dug and with nothing the plant can wash is kept with the others, as nothing.
        let of: Vec<usize> = (0..heaps.len()).filter(|s| heaps[*s].tonnes() > 0.0 || dug.contains_key(s)).collect();
        let sources: Vec<Source> = of.iter().map(|s| (coal.source)(*s, &heaps[*s])).collect();
        let on = |g: usize| of.iter().zip(&sources).filter(|(s, _)| coal.group[**s] == g).map(|(_, x)| x.tonnes).sum::<f64>();
        let hours = works.clock.op_at(when.to) - works.clock.op_at(when.from);
        // A running day is the average of the days it runs in the period.
        let days = running_days(works.clock, when);
        let a_day = if days > 0.0 { works.rate * hours / days } else { 0.0 };
        let trains = works.trains.map(|t| t * when.months);
        let limits = Limits {
            a_day,
            most: most_in(works, when),
            over: works.rooms.iter().enumerate().filter_map(|(g, room)| Some((g, on(g) - (*room)?))).filter(|o| o.1 > EMPTY).collect(),
            room: works.products.iter().zip(&stock).map(|(p, s)| p.room.map(|r| r - s)).collect(),
            trains,
            last,
            kept: ahead.map_or(Vec::new(), |a| a.at(n, &of)),
        };
        let (most, kept) = (limits.most, limits.kept.clone());
        let d = Dug { group: of.iter().map(|s| coal.group[*s]).collect(), sources, days: (when.to - when.from) / 24.0, limits: Some(limits) };
        let (plan, at) = plan_from(&d, products, plant, &from, solver).map_err(|e| (n, e))?;
        from = may_end(&at, &from);

        let mut moved = 0.0;
        for (k, s) in of.iter().enumerate() {
            let (had, left) = (d.sources[k].tonnes, plan.blend.sources[k].not_placed.max(0.0));
            moved += had - left;
            heaps[*s] = if left < DUST { Heap::default() } else { heaps[*s].part((left / had).min(1.0)) };
        }
        let mut list: Vec<Stock> = stock.iter().zip(&plan.blend.products).map(|(s, m)| Stock { start: *s, made: m.tonnes, railed: 0.0, end: s + m.tonnes }).collect();
        rail(&mut list, products, works, trains);
        let railed: f64 = list.iter().map(|s| s.railed).sum();
        moved += railed;
        stock = list.iter().map(|s| s.end).collect();

        let washed = plan.campaigns.iter().map(|c| c.fed).fold(0.0, |a, b| a + b);
        let left = |g: usize| of.iter().filter(|s| coal.group[**s] == g).map(|s| heaps[*s].tonnes()).sum::<f64>();
        let waiting = (0..works.rooms.len()).any(|g| left(g) >= if last { EMPTY } else { (plant.shortest * a_day).max(EMPTY) });
        let full = works.products.iter().zip(&stock).any(|(p, s)| p.room.is_some_and(|r| *s >= r - r.max(1.0) * 1e-4));
        let all_railed = trains.is_some_and(|t| railed >= t * (1.0 - 1e-6));
        // Coal with a value for later, but for what no wash of makes its cost back.
        let for_later: f64 = of.iter().zip(&kept).filter(|(s, v)| **v > 0.0 && !plan.at_a_loss.contains(&coal.group[**s])).map(|(s, _)| heaps[*s].tonnes()).sum();
        let mut for_later = for_later.min(most - washed);
        let held = if washed >= most * (1.0 - 1e-6) && !of.is_empty() {
            Held::Hours
        } else if waiting && full && all_railed {
            Held::Trains
        } else if waiting && for_later >= EMPTY {
            Held::Kept
        } else {
            Held::Coal
        };
        if held != Held::Kept {
            for_later = 0.0;
        }
        out.push(Ran {
            period: n,
            start: of.iter().map(|s| start[*s]).collect(),
            dug: of.iter().map(|s| dug.get(s).map_or(0.0, Heap::tonnes)).collect(),
            end: of.iter().map(|s| heaps[*s].tonnes()).collect(),
            of,
            sources: d.sources,
            plan: plan.clone(),
            products: list,
            hours,
            most,
            washed,
            trains,
            held,
            kept: for_later,
        });
        plans.push((plan, at));
        if past {
            if moved >= EMPTY {
                (still, tried) = (0, 0);
                continue;
            }
            still += 1;
            tried += usize::from(hours > 0.0);
            // Twice with hours and nothing done, or never any more hours: nothing will be, unless coal is kept for a period
            // still to come.
            if (tried >= 2 && ahead.is_none_or(|a| n >= a.periods())) || works.clock.next_working(when.to).is_none() {
                break;
            }
        }
    }
    out.truncate(out.len() - still);
    plans.truncate(out.len());
    in_order(&mut plans, washes);
    for (ran, (plan, _)) in out.iter_mut().zip(plans) {
        ran.plan = plan;
        timed(ran, works, &coal.periods[ran.period]);
    }
    Ok(out)
}

/// The days of a period with any operating hours, a part of a day as that.
fn running_days(clock: &UnitClock, when: &Stretch) -> f64 {
    let mut days = 0.0;
    let mut t = when.from;
    while t < when.to {
        let next = ((t / 24.0).floor() * 24.0 + 24.0).min(when.to);
        if clock.op_at(next) - clock.op_at(t) > 1e-9 {
            days += (next - t) / 24.0;
        }
        t = next;
    }
    days
}

/// Trains loaded: what each pile has no room for, then the rest by rank, or the dearest first where products have prices.
fn rail(list: &mut [Stock], products: &[Product], works: &Works<'_>, trains: Option<f64>) {
    let mut there = trains.unwrap_or(f64::INFINITY);
    let mut load = |s: &mut Stock, want: f64| {
        let t = want.clamp(0.0, there);
        there -= t;
        s.railed += t;
        s.end = (s.end - t).max(0.0);
    };
    let mut order: Vec<usize> = (0..list.len()).collect();
    let price = |p: usize| products[p].price.as_ref().map_or(0.0, |x| x.tonne);
    order.sort_by(|a, b| price(*b).total_cmp(&price(*a)).then(products[*a].rank.cmp(&products[*b].rank)));
    for &p in &order {
        if let Some(room) = works.products[p].room {
            let over = list[p].end - room;
            load(&mut list[p], over);
        }
    }
    for &p in &order {
        let rest = list[p].end;
        load(&mut list[p], rest);
    }
}

/// Each campaign's start and length by the plant's clock: one after another from the period's first working hour.
fn timed(ran: &mut Ran, works: &Works<'_>, when: &Stretch) {
    let at = |work: f64| works.clock.time_after(when.from, work).unwrap_or(when.to).min(when.to);
    let mut done = 0.0;
    for c in &mut ran.plan.campaigns {
        let begins = works.clock.next_working(at(done)).unwrap_or(when.to).min(when.to);
        done += c.fed / works.rate;
        c.starts = (begins - when.from) / 24.0;
        c.days = (at(done) - begins).max(0.0) / 24.0;
    }
}
