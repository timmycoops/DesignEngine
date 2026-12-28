//! What a scenario's products sell for (decision 0135, "Product pricing plan" PC1), for `schedule.blend`: each period's
//! products with the price in force as it starts and the tonnes a contract wants or a market takes, whether they're made by
//! rank or by price, and what the blend is worth in words. Products are valued when they're made, not when they're railed.

use zd_core::{FieldRule, Project, Schedule, Table, TableColumn};
use zd_sched::blend::{Blend, Move, Price, Product, Source, Spec};
use zd_sched::blend_inputs::{PlantRows, ProductRows};
use zd_sched::plant_run::{Beside, Total, months_in};
use zd_sched::price_inputs::{PriceRow, price_on, prices_from_table};
use zd_sched::amount;

use super::schedule_blend::{Coal, Month, part_table, same, table_of};

/// `Schedule::made_by` where products are made for the most money.
pub(super) const BY_PRICE: &str = "price";

/// The products of a blend: what each period's are, and how they're chosen.
pub(super) struct Goods {
    /// By period of the coal's, with their prices where they're `valued`.
    pub(super) by_period: Vec<Vec<Product>>,
    pub(super) by_price: bool,
    /// Every product has a price, whichever way they're made.
    pub(super) valued: bool,
    /// $ a tonne of coal fed.
    pub(super) wash_cost: f64,
    /// A plan with hours and piles by price beside the same by rank.
    pub(super) beside: Option<Beside>,
}

impl Goods {
    /// The products as they're to be chosen: with no prices where that's by rank.
    pub(super) fn chosen(&self) -> Vec<Vec<Product>> {
        let bare = |p: &Product| Product { price: p.price.clone().filter(|_| self.by_price), ..p.clone() };
        self.by_period.iter().map(|p| p.iter().map(bare).collect()).collect()
    }

    /// What a tonne counts as in what easing a limit is worth: one by rank, and by price what the dearest sells for.
    pub(super) fn a_tonne(&self, by_price: bool) -> f64 {
        if by_price { self.by_period.iter().flatten().filter_map(|p| p.price.as_ref()).map(|p| p.tonne).fold(1.0, f64::max) } else { 1.0 }
    }

    /// Whether the campaign plan was chosen by price: one by rank is kept where it's worth more.
    pub(super) fn plan_by_price(&self) -> bool {
        self.by_price && !self.beside.as_ref().is_some_and(|b| b.rank_kept)
    }
}

/// A scenario's prices, a product each at the least; none where it has none. Refused where they don't read or a product has
/// none: a blend by rank then goes on without them.
///
/// One tried is a product's by its place on every date it has, still moving with its quality as it does on each.
fn prices_of(project: &Project, s: &Schedule, rows: &[ProductRows], tried: Option<(usize, f64)>) -> Result<Option<Vec<PriceRow>>, String> {
    let mut prices = part_table(project, s.prices)?.map(|t| prices_from_table(&t)).transpose()?.unwrap_or_default();
    if let Some((k, tonne)) = tried {
        let name = &rows[k].name;
        if !prices.iter().any(|p| same(&p.product, name)) {
            prices.insert(0, PriceRow { product: name.clone(), row: 0, from: None, tonne, moves: Vec::new() });
        }
        prices.iter_mut().filter(|p| same(&p.product, name)).for_each(|p| p.tonne = tonne);
    }
    if prices.is_empty() {
        return Ok(None);
    }
    if let Some(p) = prices.iter().find(|p| !rows.iter().any(|r| same(&r.name, &p.product))) {
        return Err(format!("prices row {}: {} isn't one of the products", p.row, p.product));
    }
    match rows.iter().find(|r| !prices.iter().any(|p| same(&p.product, &r.name))) {
        Some(r) => Err(format!("{} has no price and other products have: give it one too", r.name)),
        None => Ok(Some(prices)),
    }
}

/// Each period's products. `first` is the first period anything is made in. With a price `tried` for one of them, by its
/// place, they're made by price whichever way the scenario's are.
pub(super) fn goods(project: &Project, s: &Schedule, coal: &mut Coal, rows: &[ProductRows], plant: Option<&PlantRows>, first: usize, tried: Option<(usize, f64)>) -> Result<Goods, String> {
    let by_price = tried.is_some() || s.made_by == BY_PRICE;
    let priced = prices_of(project, s, rows, tried).and_then(|p| p.map(|p| moves_of(coal, rows, &p, first)).transpose());
    let priced = match priced {
        Err(e) if by_price => return Err(e),
        Ok(None) if by_price => return Err("its products are made by price, and it has no prices yet: give each product one in its prices table".into()),
        Err(e) => {
            coal.said.push(format!("nothing is valued: {e}"));
            None
        }
        Ok(p) => p,
    };
    let q_of = |n: &str| coal.qualities.iter().position(|q| same(q, n)).ok_or_else(|| format!("no curve gives {n}"));
    let specs: Vec<Vec<Spec>> = rows.iter().map(|p| p.specs.iter().map(|(q, limit)| Ok(Spec { quality: q_of(q)?, limit: *limit })).collect()).collect::<Result<_, String>>()?;
    let edges = &coal.periods;
    // A contract is for coal while the pit has any.
    let after = coal.fed.keys().next_back().map_or(0, |k| k.0 + 1);
    let of = |period: usize| -> Vec<Product> {
        let months = months_in(&coal.line, edges.edges[period], edges.ends[period]);
        let one = |(k, p): (usize, &ProductRows)| Product {
            name: p.name.clone(),
            rank: p.rank,
            specs: specs[k].clone(),
            least_tonnes: p.least.filter(|_| period < after).map(|t| t * months),
            most_tonnes: p.most.map(|t| t * months),
            highest_cut: p.highest_cut,
            price: priced.as_ref().map(|priced| priced.prices[period][k].clone()),
        };
        rows.iter().enumerate().map(one).collect()
    };
    let by_period = (0..edges.edges.len()).map(of).collect();
    let wash_cost = plant.map_or(0.0, |p| p.wash_cost);
    coal.said.extend(priced.iter().flat_map(|p| p.said.iter().cloned()));
    if by_price && wash_cost == 0.0 {
        coal.said.push("washing is taken to cost nothing: the plant's wash cost says what it does".into());
    }
    Ok(Goods { by_period, by_price, valued: priced.is_some(), wash_cost, beside: None })
}

/// Every period's prices, a product each.
struct Priced {
    prices: Vec<Vec<Price>>,
    said: Vec<String>,
}

fn moves_of(coal: &Coal, rows: &[ProductRows], prices: &[PriceRow], first: usize) -> Result<Priced, String> {
    let edges = &coal.periods;
    let day = |period: usize| coal.line.at(edges.edges[period]).date();
    for r in rows {
        if price_on(prices, &r.name, day(first)).is_none() {
            let from = prices.iter().find(|p| same(&p.product, &r.name)).and_then(|p| p.from).map(|d| d.to_string()).unwrap_or_default();
            return Err(format!("{} has no price on {}, when {} starts: its first is from {from}. With no date a price is from the start", r.name, day(first), edges.labels[first]));
        }
    }
    let mut said: Vec<String> = Vec::new();
    let mut read: Vec<Price> = Vec::new();
    for p in prices {
        let mut moves = Vec::new();
        for m in &p.moves {
            match (coal.qualities.iter().position(|q| same(q, &m.quality)), &coal.plant) {
                (Some(quality), _) => moves.push(Move { quality, base: m.base, off: m.off }),
                (None, Some(plant)) => {
                    let line = format!("{}'s price isn't moved by its {}: {} gives a yield and an ash alone", p.product, m.quality, plant.name);
                    if !said.contains(&line) {
                        said.push(line);
                    }
                }
                (None, None) => return Err(format!("prices row {}: {}'s price moves with {}, and the coal's washability doesn't give it for every fraction", p.row, p.product, m.quality)),
            }
        }
        read.push(Price { tonne: p.tonne, moves });
    }
    let at = |period: usize| -> Vec<Price> {
        rows.iter()
            .map(|r| {
                // Before anything is made there may be none yet.
                let p = price_on(prices, &r.name, day(period)).or_else(|| prices.iter().find(|p| same(&p.product, &r.name))).expect("every product has one");
                read[prices.iter().position(|x| std::ptr::eq(x, p)).expect("one of them")].clone()
            })
            .collect()
    };
    Ok(Priced { prices: (0..edges.edges.len()).map(at).collect(), said })
}

/// Money in words: `$1,234`, `-$5`.
pub(super) fn money(x: f64) -> String {
    let words = amount(x.abs());
    if x < 0.0 && words != "0" { format!("-${words}") } else { format!("${words}") }
}

/// The table of a plan by price beside the same by rank, written where there are both: with hours and piles.
pub const WORTH_TABLE: &str = "blend worth";
/// What its row of what washing costs is called.
pub(super) const WASHING: &str = "Washing";

/// `blend worth`: each way's products over the whole run, then what washing costs it as money less, so its values add up to
/// what it's worth.
pub(super) fn worth_written(rows: &[ProductRows], b: &Beside) -> Result<Table, String> {
    let ways = [("price", &b.by_price, !b.rank_kept), ("rank", &b.by_rank, b.rank_kept)];
    // A row's product by its place, or none for the washing.
    let at: Vec<(&str, &Total, bool, Option<usize>)> = ways.iter().flat_map(|(way, t, kept)| (0..rows.len()).map(Some).chain([None]).map(move |k| (*way, *t, *kept, k))).collect();
    let tonnes = |name: &str, f: fn(&Total) -> &Vec<f64>| TableColumn::adding(name, "t", FieldRule::AddsUp, at.iter().map(|x| x.3.map(|k| f(x.1)[k])).collect());
    let columns = vec![
        TableColumn::text("Made by", at.iter().map(|x| Some(x.0.to_string())).collect()),
        TableColumn::text("What", at.iter().map(|x| Some(x.3.map_or(WASHING.to_string(), |k| rows[k].name.clone()))).collect()),
        tonnes("Tonnes", |t| &t.made),
        TableColumn::adding("Value", "$", FieldRule::AddsUp, at.iter().map(|x| Some(x.3.map_or(-x.1.washing, |k| x.1.value[k]))).collect()),
        tonnes("Short of its least", |t| &t.short),
        TableColumn::text("Kept", at.iter().map(|x| Some(if x.2 { "yes" } else { "no" }.to_string())).collect()),
    ];
    table_of(columns, 2)
}

/// The answer that counts last for a period: its plan, else the best of its table's plant, else a perfect cut.
fn counts(m: &Month) -> (&Blend, &[Source]) {
    match (&m.plan, &m.best) {
        (Some(p), _) => (&p.blend, m.ran.as_ref().map_or(&m.sources, |r| &r.sources)),
        (None, Some(b)) => (&b.blend, &m.sources),
        (None, None) => (&m.blend, &m.sources),
    }
}

/// What the blend is worth, which way was the better, the coal that doesn't pay to wash, and any contract it falls short of.
pub(super) fn worth_said(coal: &Coal, rows: &[ProductRows], months: &[Month], goods: &Goods) -> Vec<String> {
    let mut out = Vec::new();
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let sum = |f: &dyn Fn(&Month) -> f64| months.iter().map(f).fold(0.0, |a, b| a + b);
    let of = |m: &Month| &goods.by_period[m.period];
    let planned = months.iter().all(|m| m.plan.is_some());
    if goods.valued {
        let sells = sum(&|m| counts(m).0.sells_for(of(m)).iter().sum());
        let worth = sum(&|m| counts(m).0.worth(counts(m).1, of(m)));
        let what = if planned { "the campaign plan" } else if coal.plant.is_some() { "the plant's best" } else { "it" };
        let dug: f64 = coal.fed.values().map(|f| f.tonnes).sum();
        let mut line = format!("{what} is worth {}: products sell for {} and washing costs {}, ${:.2} a tonne of coal dug", money(worth), money(sells), money(sells - worth), worth / dug);
        if planned || coal.plant.is_some() {
            line.push_str(&format!("; a perfect cut is worth {}", money(sum(&|m| m.blend.worth(&m.sources, of(m))))));
        }
        out.push(line);
    }
    if let Some(b) = &goods.beside {
        let short = |t: &Total| if t.all_short() >= 0.5 { format!(", {} t short of the least wanted", amount(t.all_short())) } else { String::new() };
        out.push(format!("the plan by price is worth {}{} and by rank {}{}: the one by {} is kept", money(b.by_price.worth), short(&b.by_price), money(b.by_rank.worth), short(&b.by_rank), if b.rank_kept { "rank" } else { "price" }));
    }
    // By group, as no wash of any of one pays. With piles the same coal waits period after period: what's left at the end.
    let mut left = vec![0.0; coal.groups.len()];
    let last = months.last().map(|m| m.period);
    for m in months.iter().filter(|m| m.ran.is_none() || Some(m.period) == last) {
        for (k, src) in m.of.iter().enumerate() {
            let (Some(plan), g) = (&m.plan, coal.sources[*src].group) else { continue };
            if plan.at_a_loss.contains(&g) {
                left[g] += plan.blend.sources[k].not_placed;
            }
        }
    }
    let lost: Vec<String> = left.iter().zip(&coal.groups).filter(|(t, _)| **t > 0.5).map(|(t, g)| format!("{g}, {} t", amount(*t))).collect();
    if !lost.is_empty() {
        let more = if lost.len() > 6 { format!("; and {} more", lost.len() - 6) } else { String::new() };
        out.push(format!("left unwashed, as what it makes is worth less than washing costs: {}{more}", lost[..lost.len().min(6)].join("; ")));
    }
    for (k, r) in rows.iter().enumerate().filter(|(_, r)| r.least.is_some()) {
        let short: Vec<(usize, f64)> = months.iter().filter_map(|m| Some((m.period, of(m)[k].least_tonnes? - counts(m).0.products[k].tonnes))).filter(|x| x.1 > SHORT).collect();
        if let Some((first, _)) = short.first() {
            out.push(format!("{} is short of its least of {} t a month in {} period{}, by {} t, first {}", r.name, amount(r.least.unwrap_or(0.0)), short.len(), s(short.len()), amount(short.iter().map(|x| x.1).sum()), coal.periods.labels[*first]));
        }
    }
    out
}

/// Tonnes a period may be under a contract and not be short: the campaigns' tolerance, 10 t in 100 kt.
const SHORT: f64 = 10.0;
