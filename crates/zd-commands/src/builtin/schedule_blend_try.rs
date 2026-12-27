//! A scenario's coal blended at several prices of one product, to see where the mix changes (decision 0135, "Product
//! pricing plan" PC3). Nothing is written: the project is only read, and each answer is over the whole run. The coal is
//! read once and the plan by rank worked once, as neither depends on a price; the prices are then worked side by side.

use serde::Serialize;
use zd_core::{Body, ObjectId, Project};
use zd_sched::blend::{Blend, Product, Source, ideal};
use zd_sched::blend_highs::Highs;
use zd_sched::campaign::{at_the_plant, campaign_plans};
use zd_sched::plant_run::{Total, by_rank, total_of};

use super::schedule_blend::{Mixer, Worked, same, schedule_blend_state, worked};
use super::schedule_blend_price::goods;
use super::schedule_blend_run::ran;
use super::schedule_blend_view::BlendWay;

/// The most prices tried at once.
pub const MOST_TRIED: usize = 9;

/// What's made at one price tried: by price and by rank, each valued at it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendTry {
    pub price: f64,
    pub by_price: BlendWay,
    pub by_rank: BlendWay,
    /// The plan by rank is worth more here, so it's the one a blend by price would keep.
    pub rank_kept: bool,
}

/// A product's prices tried.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendTries {
    /// The product's place in `products`.
    pub product: usize,
    pub products: Vec<String>,
    /// The periods it was blended by.
    pub by: String,
    /// Which answer is counted: `plan` what the plant can run, `plant` the best of the table's own, or `ideal`.
    pub answer: &'static str,
    pub tries: Vec<BlendTry>,
    pub ms: f64,
}

fn way(t: &Total) -> BlendWay {
    BlendWay { made: t.made.clone(), value: t.value.clone(), short: t.short.clone(), washing: t.washing, worth: t.worth }
}

/// A scenario blended by price with `product` at each of `prices`, whatever its dates, and every other product at its own.
/// `by` as `schedule.blend` has it; empty, as it was last blended.
pub fn schedule_try_prices(project: &Project, id: ObjectId, by: &str, product: &str, prices: &[f64]) -> Result<BlendTries, String> {
    let started = std::time::Instant::now();
    let o = project.object(id).ok_or_else(|| format!("no object {id}"))?;
    let Body::Schedule(s) = &o.body else { return Err(format!("{} isn't a schedule", o.name)) };
    let named = |e: String| format!("{}: {e}", o.name);
    if prices.is_empty() || prices.len() > MOST_TRIED {
        return Err(named(format!("try 1 to {MOST_TRIED} prices at once, not {}", prices.len())));
    }
    if let Some(p) = prices.iter().find(|p| !p.is_finite() || **p < 0.0) {
        return Err(named(format!("a price tried is {p}: $ a tonne, 0 or more")));
    }
    let by = match by.trim().to_lowercase() {
        b if !b.is_empty() => b,
        _ => Some(schedule_blend_state(project, id)?.by).filter(|b| !b.is_empty()).unwrap_or_else(|| "reporting".into()),
    };
    let mut w = worked(project, o, s, &by).map_err(named)?;
    let place = w.rows.iter().position(|r| same(&r.name, product.trim())).ok_or_else(|| named(format!("{product} isn't one of its products")))?;
    let mut ways: Vec<Vec<Vec<Product>>> = Vec::new();
    for price in prices {
        ways.push(goods(project, s, &mut w.coal, &w.rows, w.plant.as_ref(), w.first, Some((place, *price))).map_err(named)?.by_period);
    }
    let (tries, answer) = tried(&w, &ways).map_err(named)?;
    let tries = prices.iter().zip(tries).map(|(price, (p, r, rank_kept))| BlendTry { price: *price, by_price: way(&p), by_rank: way(&r), rank_kept }).collect();
    Ok(BlendTries { product: place, products: w.rows.iter().map(|r| r.name.clone()).collect(), by, answer, tries, ms: started.elapsed().as_secs_f64() * 1e3 })
}

/// The run by price and by rank at each way its products are priced, and whether the one by rank is the better.
type Tried = Vec<(Total, Total, bool)>;

fn tried(w: &Worked, ways: &[Vec<Vec<Product>>]) -> Result<(Tried, &'static str), String> {
    let Worked { feeds, rows, plant, coal, run, .. } = w;
    let mixer = Mixer::new(coal, feeds, rows, plant.as_ref());
    if let (Some(plant), Some(run)) = (plant, run) {
        let each: Vec<&[Vec<Product>]> = ways.iter().map(Vec::as_slice).collect();
        let runs = ran(coal, &mixer.order, &each, plant, run, &|s, h| mixer.on_pile(s, h))?;
        let beside = runs.into_iter().filter_map(|r| r.beside).map(|b| (b.by_price, b.by_rank, b.rank_kept)).collect();
        return Ok((beside, "plan"));
    }
    let count = coal.fed.keys().next_back().map_or(0, |k| k.0 + 1);
    let months: Vec<(usize, Vec<usize>, Vec<Source>)> = zd_sched::side_by_side(count, |p| mixer.dug_in(p)).into_iter().enumerate().map(|(p, (of, sources, _))| (p, of, sources)).filter(|m| !m.2.is_empty()).collect();
    let labels = &coal.periods.labels;
    // Its periods worked side by side already, so one way after another.
    let blends = |products: &[Vec<Product>]| -> Result<Vec<Blend>, String> {
        if let Some(plant) = plant {
            let dug: Vec<_> = months.iter().map(|(p, of, sources)| mixer.to_plan(*p, of, sources.clone())).collect();
            let of: Vec<Vec<Product>> = months.iter().map(|m| products[m.0].clone()).collect();
            let plans = campaign_plans(&dug, &of, &plant.plant, &Highs).map_err(|(n, e)| format!("{}: {e}", labels[months[n].0]))?;
            return Ok(plans.into_iter().map(|p| p.blend).collect());
        }
        let one = |n: usize| -> Result<Blend, String> {
            let (p, _, sources) = &months[n];
            let made = match &coal.plant {
                Some(own) => at_the_plant(sources, &products[*p], &own.densities, false, &Highs).map(|b| b.blend),
                None => ideal(sources, &products[*p], &Highs),
            };
            made.map_err(|e| format!("{}: {e}", labels[*p]))
        };
        zd_sched::side_by_side(months.len(), one).into_iter().collect()
    };
    let total = |blends: &[Blend], products: &[Vec<Product>]| total_of(rows.len(), months.iter().zip(blends).map(|(m, b)| (b, m.2.as_slice(), products[m.0].as_slice())));
    let ranked = blends(&by_rank(&ways[0]))?;
    let tries = ways.iter().map(|products| Ok((total(&blends(products)?, products), total(&ranked, products), false))).collect::<Result<_, String>>()?;
    Ok((tries, if plant.is_some() { "plan" } else if coal.plant.is_some() { "plant" } else { "ideal" }))
}
