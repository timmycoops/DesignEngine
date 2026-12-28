//! What coal is worth kept on its pile (decision 0135; "Product pricing plan", PC1), for a plant that makes products by
//! price with piles to keep coal on.
//!
//! A period worked on its own spends the good blending coal early, and what waits is then hard to sell. So the whole run is
//! worked out once first, roughly: every pile's coal at its average over the run, campaigns in parts of any size, each
//! period with its hours, its trains and the coal dug in it, and what isn't washed carried to the next. A tonne kept at the
//! end of a period is worth what one more would add from the next period on. Each period's plan then weighs that against
//! what the tonne makes now.
//!
//! It only sets those values: every plan still keeps the campaign rules, the piles' true qualities and the solver's checks.
//! The room of a ROM pile is left out of it, as a full pile is washed first whatever its coal is worth.

use super::{Dug, Plant, Ready, Way, sound};
use crate::blend::{Lp, Product, Solver, Source, dearest};

/// The coal and the plant of a whole run.
pub(crate) struct Coming {
    /// Each source as all of its coal in the run together, and its feed group.
    pub sources: Vec<Source>,
    pub group: Vec<usize>,
    /// Tonnes of each that come in each period, what's on the piles as the run starts in the first.
    pub dug: Vec<Vec<f64>>,
    /// The tonnes each period has hours for, and the most its trains take; none, any.
    pub most: Vec<f64>,
    pub trains: Vec<Option<f64>>,
    /// What's on each product's pile as the run starts, and what it holds; none, any.
    pub stock: Vec<(f64, Option<f64>)>,
}

/// What a tonne of each source is worth on its pile at the end of each period. Past the last, nothing.
pub(crate) struct Ahead {
    kept: Vec<Vec<f64>>,
}

impl Ahead {
    pub(crate) fn periods(&self) -> usize {
        self.kept.len()
    }

    /// At the end of a period, for some of the sources.
    pub(crate) fn at(&self, period: usize, of: &[usize]) -> Vec<f64> {
        of.iter().map(|s| self.kept.get(period).map_or(0.0, |k| k[*s])).collect()
    }
}

/// Of the dearest price: what a tonne a contract is short of costs, so that a promise is kept before anything is sold.
const PROMISE: f64 = 10.0;

/// The part of its coal the first period is worked without, less each period after. Two coals that blend may be there in
/// just the tonnes that use both up, and a tonne more of one is then worth less than a tonne fewer costs. The plan asks what
/// taking a tonne would cost, so the coal there first is the coal that's short.
const SHORT: f64 = 1e-4;

/// The values, from the whole run at once. `products` is each period's.
pub(crate) fn worth_kept(coming: &Coming, products: &[Vec<Product>], plant: &Plant, solver: &dyn Solver) -> Result<Ahead, String> {
    let periods = coming.dug.len();
    let mut kept = vec![vec![0.0; coming.sources.len()]; periods];
    // The coal's ways are the same in every period; what they sell for, and the most and least wanted, aren't.
    let free: Vec<Product> = products[0].iter().map(|p| Product { least_tonnes: None, most_tonnes: None, ..p.clone() }).collect();
    let whole = Dug { sources: coming.sources.clone(), group: coming.group.clone(), days: 1.0, limits: None };
    let ready = Ready::new(&whole, &free, plant)?;
    if ready.total <= 0.0 {
        return Ok(Ahead { kept });
    }
    let p = ready.programme(&ready.could);
    let (ways, piles, made) = (p.ways.len(), ready.piles.len(), free.len());
    if ways == 0 {
        return Ok(Ahead { kept });
    }
    let unit = products.iter().map(|p| dearest(p)).fold(0.0, f64::max);
    // A period's columns: its ways, what each pile carries on, what's made of each least, and each product's pile and trains.
    let a_period = ways + piles + 3 * made;
    let column = |t: usize, k: usize| t * a_period + k;
    let (left, promised, stock, railed) = (ways, ways + piles, ways + piles + made, ways + piles + 2 * made);
    let mut lp = Lp { gain: vec![0.0; periods * a_period], rows: Vec::new() };
    let mut balance = vec![vec![0; piles]; periods];
    for t in 0..periods {
        let into = |product: usize, sign: f64| -> Vec<(usize, f64)> { p.ways.iter().enumerate().flat_map(|(i, w)| w.gives.iter().filter(|g| g.product == product).map(move |g| (column(t, i), sign * g.tonnes))).collect() };
        p.ways.iter().enumerate().for_each(|(i, w)| lp.gain[column(t, i)] = w.makes(&products[t]) / unit);
        let there = 1.0 - SHORT * (periods - t) as f64 / periods as f64;
        for (n, pile) in ready.piles.iter().enumerate() {
            let mut terms: Vec<(usize, f64)> = p.ways.iter().enumerate().filter(|(_, w)| w.pile == Some(n)).map(|(i, _)| (column(t, i), 1.0)).collect();
            terms.push((column(t, left + n), 1.0));
            if t > 0 {
                terms.push((column(t - 1, left + n), -1.0));
            }
            balance[t][n] = lp.rows.len();
            lp.rows.push((terms, pile.sources.iter().map(|s| coming.dug[t][*s]).sum::<f64>() * there / ready.total));
        }
        for &(_, _, row, _) in &p.specs {
            lp.rows.push((p.rows[row].0.iter().map(|(i, a)| (column(t, *i), *a)).collect(), 0.0));
        }
        let washed = |w: &Way| w.campaign.is_some();
        lp.rows.push((p.ways.iter().enumerate().filter(|(_, w)| washed(w)).map(|(i, _)| (column(t, i), 1.0)).collect(), coming.most[t] / ready.total));
        for (k, product) in products[t].iter().enumerate() {
            if let Some(most) = product.most_tonnes {
                lp.rows.push((into(k, 1.0), most / ready.total));
            }
            let y = column(t, promised + k);
            lp.rows.push((vec![(y, 1.0)], product.least_tonnes.unwrap_or(0.0) / ready.total));
            if product.least_tonnes.is_some() {
                lp.gain[y] = PROMISE;
                lp.rows.push((into(k, -1.0).into_iter().chain([(y, 1.0)]).collect(), 0.0));
            }
        }
        let Some(trains) = coming.trains[t] else { continue };
        for (k, (start, room)) in coming.stock.iter().enumerate() {
            // On the pile at the end is no less than what was there and what's made, less what's railed.
            let (on, off) = (column(t, stock + k), column(t, railed + k));
            let before = if t > 0 { Some((column(t - 1, stock + k), 1.0)) } else { None };
            lp.rows.push((into(k, 1.0).into_iter().chain([(on, -1.0), (off, -1.0)]).chain(before).collect(), if t > 0 { 0.0 } else { -start / ready.total }));
            lp.rows.extend(room.map(|r| (vec![(on, 1.0)], r.max(*start) / ready.total)));
        }
        lp.rows.push(((0..made).map(|k| (column(t, railed + k), 1.0)).collect(), trains / ready.total));
    }
    lp.rows.retain(|r| !r.0.is_empty());
    let solved = solver.most(&lp)?;
    sound(&solved.x, periods * a_period)?;
    for t in 1..periods {
        for (n, pile) in ready.piles.iter().enumerate() {
            let value = (solved.worth[balance[t][n]] * unit).max(0.0);
            pile.sources.iter().for_each(|s| kept[t - 1][*s] = value);
        }
    }
    Ok(Ahead { kept })
}
