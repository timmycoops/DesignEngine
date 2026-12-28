//! The ideal blend (decision 0135; Coal blender plan, CB1): the most product a period's coal allows at the specs.
//!
//! A source is some of the period's coal with its washability: density fractions, lightest first, each a share of its
//! mass with its qualities. The blend says how much of each fraction goes into each product. A source is washed from
//! the light end: a heavier fraction is never recovered further than a lighter one, so no light coal is thrown away to
//! lift a product's ash to a least one. What isn't bounded is how many cuts a plant would need to do it, so no plant
//! does better than this and most do worse.
//!
//! Products are made in rank order: the first rank's tonnes are the most there can be, then the next's with the first
//! held, and so on; products of one rank are made the most of together.
//!
//! **By price** ("Product pricing plan", PC1) they're made for the most money instead, all at once: each at its price,
//! which may move with its qualities, less what washing the coal costs. Either way a product's least tonnes are made
//! before anything else, in rank order. The solver's gains are then parts of the dearest price, so its tolerances are
//! still parts of the coal.
//!
//! A product may have a highest cut, the densest it may be washed at (CB2). Only fractions that float at it or lighter go
//! into it: one the cut falls inside is left out whole, as nothing says how it splits, and coal past the plant isn't
//! held to it.
//!
//! **Coal adds up by construction.** Only what goes into products comes from the solver; rejects and coal not placed
//! are what's left of each source, so products, rejects and coal not placed are the source's tonnes. Where the
//! plant's moistures are given (CB4) products and rejects are in tonnes at theirs, and it's the solids that add up.

/// A density fraction of a source: what floats at `to` and sinks at the fraction before it.
#[derive(Debug, Clone, PartialEq)]
pub struct Fraction {
    /// The density it floats at; none for the sinks, and for stone.
    pub to: Option<f64>,
    /// Its share of the source's mass, 0 to 1.
    pub mass: f64,
    /// Its value of each quality, in the blend's order.
    pub qualities: Vec<f64>,
}

/// What a site's own plant makes of a source at one of the densities it can be set to (0135, "Plant step plan" PL3), its
/// losses, its fines and the stone in the coal all in it.
#[derive(Debug, Clone, PartialEq)]
pub struct AtSet {
    pub density: f64,
    /// The part of the coal fed that's product, 0 to 1, before the water the plant adds.
    pub part: f64,
    /// That product's value of each quality.
    pub qualities: Vec<f64>,
}

/// Coal the blend may use: one seam's in one period, unless grouped another way.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub name: String,
    pub tonnes: f64,
    /// Lightest first, their masses adding to 1.
    pub fractions: Vec<Fraction>,
    /// Whether it may be sold as it's dug, past the plant.
    pub bypass: bool,
    /// The part of what floats that the plant recovers into each product, over 0 to 1. Coal past the plant loses none.
    pub efficiency: Vec<f64>,
    /// What washing it does to its tonnes; coal past the plant keeps its own moisture.
    pub water: Water,
    /// What the plant makes of it at each density, lightest first; none, and the plant cuts perfectly at its densities.
    /// The ideal never reads it: that's the perfect cut.
    pub plant: Option<Vec<AtSet>>,
    /// What washing a tonne of it costs, read where products are made by price. Coal past the plant costs none.
    pub wash_cost: f64,
}

impl Source {
    /// The whole of it unwashed: a quality's average by mass.
    pub fn raw(&self, quality: usize) -> f64 {
        self.fractions.iter().map(|f| f.mass * f.qualities[quality]).sum()
    }

    /// The qualities of a fraction, or with `set` of what the plant makes at a density, by its place.
    pub(crate) fn qualities(&self, k: usize, set: bool) -> &[f64] {
        match &self.plant {
            Some(made) if set => &made[k].qualities,
            _ => &self.fractions[k].qualities,
        }
    }
}

/// A limit on a product's quality.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// The quality, in the blend's order.
    pub quality: usize,
    pub limit: Limit,
}

/// What the plant's water does to its tonnes: how many of product and of rejects, at their own moisture, a tonne of solids
/// weighing what it does in the coal fed comes to. 1 and 1 where moisture isn't given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Water {
    pub product: f64,
    pub rejects: f64,
}

impl Default for Water {
    fn default() -> Self {
        Water { product: 1.0, rejects: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    AtLeast(f64),
    AtMost(f64),
}

impl Limit {
    pub fn value(self) -> f64 {
        match self {
            Limit::AtLeast(x) | Limit::AtMost(x) => x,
        }
    }

    /// How far past the limit a value is: over 0 breaks it.
    fn over(self, x: f64) -> f64 {
        match self {
            Limit::AtLeast(l) => l - x,
            Limit::AtMost(l) => x - l,
        }
    }

    /// The same of some tonnes, times them: `sum` is the quality times its tonnes.
    pub(crate) fn over_by(self, sum: f64, tonnes: f64) -> f64 {
        match self {
            Limit::AtLeast(l) => l * tonnes - sum,
            Limit::AtMost(l) => sum - l * tonnes,
        }
    }
}

/// How a price moves with a quality: so much off for each unit over the base, and on for each under it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    /// The quality, in the blend's order.
    pub quality: usize,
    pub base: f64,
    pub off: f64,
}

/// What a product sells for, net, a tonne.
#[derive(Debug, Clone, PartialEq)]
pub struct Price {
    pub tonne: f64,
    pub moves: Vec<Move>,
}

impl Price {
    /// What some tonnes sell for, `sum` each quality times them.
    pub fn of(&self, tonnes: f64, sum: impl Fn(usize) -> f64) -> f64 {
        tonnes * self.tonne - self.moves.iter().map(|m| m.off * (sum(m.quality) - m.base * tonnes)).sum::<f64>()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Product {
    pub name: String,
    /// 1 is made first; products of one rank are made together.
    pub rank: u32,
    pub specs: Vec<Spec>,
    /// The least of it wanted in the period: made before anything else, in rank order, as far as the coal goes.
    pub least_tonnes: Option<f64>,
    /// The most of it that can be sold in the period, if there's a limit.
    pub most_tonnes: Option<f64>,
    /// The highest density it may be washed at, if there's a limit.
    pub highest_cut: Option<f64>,
    /// Given, products are made for the most money; every product has one or none does.
    pub price: Option<Price>,
}

/// Whether products are made by price.
pub(crate) fn by_price(products: &[Product]) -> bool {
    products.iter().any(|p| p.price.is_some())
}

/// The dearest price, which gains are parts of; 1 where they're made by rank and gains are tonnes.
pub(crate) fn dearest(products: &[Product]) -> f64 {
    let top = products.iter().filter_map(|p| p.price.as_ref()).map(|p| p.tonne.abs()).fold(0.0, f64::max);
    if top > 0.0 { top } else { 1.0 }
}

/// The ranks there are, the first first.
pub(crate) fn ranks(products: &[Product]) -> Vec<u32> {
    let mut ranks: Vec<u32> = products.iter().map(|p| p.rank).collect();
    ranks.sort_unstable();
    ranks.dedup();
    ranks
}

/// Two densities are one cut within this.
pub const SAME_CUT: f64 = 1e-6;

impl Product {
    /// Whether a fraction may be washed into it: all of them with no highest cut, else those that float at it or lighter.
    pub fn takes(&self, f: &Fraction) -> bool {
        self.highest_cut.is_none_or(|cut| f.to.is_some_and(|to| to <= cut + SAME_CUT))
    }
}

/// A linear programme: the most of `gain · x`, every `x` 0 or more, each row's sum at most its limit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lp {
    pub gain: Vec<f64>,
    /// Each row's terms (a variable and its coefficient) and its limit.
    pub rows: Vec<(Vec<(usize, f64)>, f64)>,
}

/// An answer: each variable, and what one more unit of each row's limit adds to the gain.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved {
    pub x: Vec<f64>,
    pub worth: Vec<f64>,
}

/// What solves the blend's linear programmes.
pub trait Solver {
    fn most(&self, lp: &Lp) -> Result<Solved, String>;
    /// The same with some variables 0 or 1 and nothing between (the campaign plan's), from an answer that keeps every row
    /// (`from`), so there always is one: each variable, the gain within `near` of the most.
    fn most_whole(&self, lp: &Lp, whole: &[usize], from: &[f64], near: f64) -> Result<Vec<f64>, String>;
}

/// What a source gave a product.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub source: usize,
    /// Tonnes of each fraction in the product, after the plant's losses. By the plant's own yields, tonnes at each density
    /// it was set to instead: a second product is what the denser one makes less what the lighter did, so that one's is
    /// under 0. Either way they add up to what was washed into it.
    pub washed: Vec<f64>,
    /// Tonnes sold as dug.
    pub bypassed: f64,
}

/// How a spec came out.
#[derive(Debug, Clone, PartialEq)]
pub struct Met {
    pub spec: usize,
    pub value: f64,
    /// What one unit's easing adds at the margin: tonnes of product, or money where they're made by price. 0 where the spec
    /// holds nothing back.
    pub worth: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub tonnes: f64,
    /// Each quality by mass; none where none was made.
    pub qualities: Vec<Option<f64>>,
    pub parts: Vec<Part>,
    pub specs: Vec<Met>,
    /// Where none was made: the specs no coal here meets on its own, by index; empty where each can be met but not
    /// all together, or the coal went to a product before it. A highest cut counts: only what it lets in may meet one.
    pub unmet: Vec<usize>,
    /// Tonnes more its rank would make with no highest cut on this product, or money more where they're made by price; 0
    /// where the cut holds nothing back.
    pub cut_adds: f64,
    /// Whether any coal here may go into it at all; false where every fraction is heavier than its highest cut.
    pub open: bool,
}

impl Made {
    /// The densest coal washed into it: none where nothing was, and none within for sinks or stone.
    pub fn densest(&self, sources: &[Source]) -> Option<Option<f64>> {
        let used = self.parts.iter().flat_map(|a| a.washed.iter().zip(&sources[a.source].fractions)).filter(|(t, _)| **t > 0.0).map(|(_, f)| f.to);
        used.reduce(|a, b| Some(a?.max(b?)))
    }
}

/// Where a source's coal went: these and its parts in products add up to its tonnes, and the water the plant adds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Left {
    pub rejects: f64,
    pub not_placed: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Blend {
    pub products: Vec<Made>,
    pub sources: Vec<Left>,
}

impl Blend {
    /// What each product sells for; nothing where it has no price.
    pub fn sells_for(&self, products: &[Product]) -> Vec<f64> {
        let of = |(m, p): (&Made, &Product)| p.price.as_ref().map_or(0.0, |price| price.of(m.tonnes, |q| m.qualities[q].unwrap_or(0.0) * m.tonnes));
        self.products.iter().zip(products).map(of).collect()
    }

    /// Tonnes of each source washed.
    pub fn washed(&self, sources: &[Source]) -> Vec<f64> {
        let past = |n: usize| self.products.iter().flat_map(|m| &m.parts).filter(|a| a.source == n).map(|a| a.bypassed).sum::<f64>();
        sources.iter().zip(&self.sources).enumerate().map(|(n, (s, l))| (s.tonnes - l.not_placed - past(n)).max(0.0)).collect()
    }

    /// What it's worth: its products at their prices, less what washing the coal costs.
    pub fn worth(&self, sources: &[Source], products: &[Product]) -> f64 {
        self.sells_for(products).iter().sum::<f64>() - self.washed(sources).iter().zip(sources).map(|(t, s)| t * s.wash_cost).sum::<f64>()
    }
}

/// Below this part of the period's coal a flow is the solver's rounding, not coal: a tenth of a tonne in a million.
pub(crate) const NOTHING: f64 = 1e-7;

/// What a rank already made is held less this, in parts of the period's coal.
pub(crate) const HAIR: f64 = NOTHING * 1e-2;

/// The most of a programme some of whose rows hold what was made before (`held`). A hair is as fine as the solver works to,
/// so where it finds no answer they're let go ten hairs, then a hundred: a hundredth of a tonne in 100 kt.
pub(crate) fn most_held(solver: &dyn Solver, lp: &mut Lp, held: &[usize]) -> Result<Solved, String> {
    let mut found = solver.most(lp);
    for hairs in [10.0, 100.0] {
        if found.is_ok() || held.is_empty() {
            break;
        }
        held.iter().for_each(|r| lp.rows[*r].1 += HAIR * hairs);
        found = solver.most(lp);
    }
    found
}

/// A row holding a gain at what an answer made of it, less a hair for the rounding. One with costs in it may be under 0.
pub(crate) fn hold(gain: &[f64], x: &[f64], hair: f64) -> (Vec<(usize, f64)>, f64) {
    let made: f64 = gain.iter().zip(x).map(|(g, v)| g * v).sum();
    let floor = if gain.iter().any(|g| *g < 0.0) { f64::NEG_INFINITY } else { 0.0 };
    (gain.iter().enumerate().filter(|(_, g)| **g != 0.0).map(|(i, g)| (i, -g)).collect(), -(made - hair).max(floor))
}

/// A flow a source may send into a product: a fraction of it washed, or the whole of it past the plant.
#[derive(Clone, Copy)]
pub(crate) struct Flow {
    pub source: usize,
    /// None for coal past the plant.
    pub fraction: Option<usize>,
    /// Whether that's a density of the plant's own yields and not a fraction.
    pub set: bool,
    pub product: usize,
    /// Tonnes of product a tonne of the source gives through this flow.
    pub gives: f64,
}

/// The ideal blend of a period's sources into its products.
pub fn ideal(sources: &[Source], products: &[Product], solver: &dyn Solver) -> Result<Blend, String> {
    let qualities = check(sources, products)?;
    let total: f64 = sources.iter().map(|s| s.tonnes).sum();
    let flows = flows(sources, products);
    let value = |f: &Flow, q: usize| match f.fraction {
        Some(k) => sources[f.source].fractions[k].qualities[q],
        None => sources[f.source].raw(q),
    };
    let mut x = vec![0.0; flows.len()];
    let mut worth: Vec<Vec<f64>> = products.iter().map(|p| vec![0.0; p.specs.len()]).collect();
    let mut cut_adds = vec![0.0; products.len()];
    if total > 0.0 {
        // In parts of the period's coal, so the solver's tolerances are parts of it too.
        let mut rows = source_rows(sources, &flows, total);
        let mut spec_rows = Vec::new();
        for (p, product) in products.iter().enumerate() {
            for (s, spec) in product.specs.iter().enumerate() {
                let mut terms: Vec<(usize, f64)> = flows.iter().enumerate().filter(|(_, f)| f.product == p).map(|(i, f)| (i, f.gives * spec.limit.over(value(f, spec.quality)))).collect();
                let scale = terms.iter().map(|t| t.1.abs()).fold(0.0, f64::max);
                if scale > 0.0 {
                    terms.iter_mut().for_each(|t| t.1 /= scale);
                    spec_rows.push((p, s, rows.len(), scale));
                    rows.push((terms, 0.0));
                }
            }
            if let Some(most) = product.most_tonnes {
                rows.push((tonnes_of(&flows, p, 1.0), most / total));
            }
        }
        // A fraction over a product's highest cut has a row holding it at none, so its price says whether that costs any.
        let mut barred: Vec<Vec<usize>> = vec![Vec::new(); products.len()];
        for (i, f) in flows.iter().enumerate() {
            if f.fraction.is_some_and(|k| !products[f.product].takes(&sources[f.source].fractions[k])) {
                barred[f.product].push(rows.len());
                rows.push((vec![(i, 1.0)], 0.0));
            }
        }
        // A column a product with a least: how much of that is made.
        let mut columns = flows.len();
        let mut wanted: Vec<(usize, usize)> = Vec::new();
        for (p, least) in products.iter().enumerate().filter_map(|(p, x)| Some((p, x.least_tonnes?))) {
            let mut terms = tonnes_of(&flows, p, -1.0);
            terms.push((columns, 1.0));
            rows.extend([(vec![(columns, 1.0)], least / total), (terms, 0.0)]);
            wanted.push((p, columns));
            columns += 1;
        }
        // What's made the most of, in turn, and the products each tells of: the least of each rank, then the ranks, or
        // what they're all worth.
        let unit = dearest(products);
        let of_rank = |rank: u32| (0..products.len()).map(|p| products[p].rank == rank).collect::<Vec<bool>>();
        let mut aims: Vec<(Vec<f64>, Vec<bool>)> = Vec::new();
        for rank in ranks(products).into_iter().filter(|r| wanted.iter().any(|w| products[w.0].rank == *r)) {
            aims.push(((0..columns).map(|i| if wanted.iter().any(|w| w.1 == i && products[w.0].rank == rank) { 1.0 } else { 0.0 }).collect(), vec![false; products.len()]));
        }
        let mut aim = |of: &dyn Fn(&Flow) -> f64, tells: Vec<bool>| aims.push((flows.iter().map(of).chain(std::iter::repeat_n(0.0, columns - flows.len())).collect(), tells));
        if by_price(products) {
            // The lightest fraction is recovered the furthest, so it's how much is washed.
            let lightest: Vec<Option<usize>> = sources.iter().map(|s| s.fractions.iter().position(|f| f.mass > 0.0)).collect();
            let sells = |f: &Flow| products[f.product].price.as_ref().map_or(0.0, |p| p.of(f.gives, |q| f.gives * value(f, q)));
            let costs = |f: &Flow| if f.fraction.is_some() && f.fraction == lightest[f.source] { sources[f.source].wash_cost } else { 0.0 };
            aim(&|f| (sells(f) - costs(f)) / unit, vec![true; products.len()]);
        } else {
            ranks(products).into_iter().for_each(|rank| aim(&|f| if products[f.product].rank == rank { f.gives } else { 0.0 }, of_rank(rank)));
        }
        let mut holds: Vec<usize> = Vec::new();
        for (gain, tells) in aims {
            let mut lp = Lp { gain, rows: rows.clone() };
            let solved = most_held(solver, &mut lp, &holds)?;
            if solved.x.len() != columns || solved.x.iter().any(|v| !v.is_finite()) {
                return Err("the solver gave no answer to the blend".into());
            }
            let made = |p: usize| -> f64 { flows.iter().zip(&solved.x).filter(|(f, _)| f.product == p).map(|(f, v)| f.gives * v).sum() };
            for &(p, s, row, scale) in spec_rows.iter().filter(|r| tells[r.0]) {
                // Easing the limit by one unit is worth the row's price for each tonne of the product.
                worth[p][s] = (solved.worth[row] * made(p) * total / scale * unit).max(0.0);
            }
            let gained = |x: &[f64]| -> f64 { x.iter().zip(&lp.gain).map(|(v, g)| v * g).sum() };
            for p in (0..products.len()).filter(|p| tells[*p] && barred[*p].iter().any(|r| solved.worth[*r] > 1e-9)) {
                // The same again with this product's cut let go: no flow is over all the coal there is.
                let mut free = lp.clone();
                barred[p].iter().for_each(|r| free.rows[*r].1 = 1.0);
                let more = gained(&solver.most(&free)?.x) - gained(&solved.x);
                cut_adds[p] = if more > NOTHING { more * total * unit } else { 0.0 };
            }
            // Held at what it made, a hair under so the next programme has room for the rounding.
            holds.push(rows.len());
            rows.push(hold(&lp.gain, &solved.x, HAIR));
            x = solved.x;
        }
        x.iter_mut().for_each(|v| *v = if *v < NOTHING { 0.0 } else { *v * total });
    }
    // The lightest fraction is recovered the furthest, so it says how much of a source was washed.
    let lightest = |n: usize, s: &Source| {
        let first = s.fractions.iter().position(|f| f.mass > 0.0);
        let of = |k: Option<usize>| -> f64 { flows.iter().zip(&x).filter(|(f, _)| f.source == n && f.fraction == k).map(|(_, v)| v).sum() };
        if first.is_some() { of(first).min(s.tonnes - of(None)).max(0.0) } else { 0.0 }
    };
    let washed: Vec<f64> = sources.iter().enumerate().map(|(n, s)| lightest(n, s)).collect();
    let mut blend = told(sources, products, qualities, &flows, &x, &worth, &washed);
    blend.products.iter_mut().zip(cut_adds).for_each(|(m, adds)| m.cut_adds = adds);
    Ok(blend)
}

pub(crate) fn check(sources: &[Source], products: &[Product]) -> Result<usize, String> {
    // With no coal at all, as many as the specs name: a period that dug none makes none, and says so.
    let named = products.iter().flat_map(|p| &p.specs).map(|s| s.quality + 1).max().unwrap_or(0);
    let qualities = sources.iter().flat_map(|s| s.fractions.first()).map(|f| f.qualities.len()).next().unwrap_or(named);
    for s in sources {
        let name = &s.name;
        if !s.tonnes.is_finite() || s.tonnes < 0.0 {
            return Err(format!("{name} has {} tonnes", s.tonnes));
        }
        if s.fractions.is_empty() || s.fractions.iter().any(|f| !(0.0..=1.0 + 1e-9).contains(&f.mass) || f.qualities.len() != qualities || f.qualities.iter().any(|q| !q.is_finite())) {
            return Err(format!("{name}'s washability has a fraction without its mass or a quality"));
        }
        let mass: f64 = s.fractions.iter().map(|f| f.mass).sum();
        if (mass - 1.0).abs() > 1e-9 {
            return Err(format!("{name}'s fractions add up to {} % of it, not 100 %", mass * 100.0));
        }
        if ![s.water.product, s.water.rejects].iter().all(|w| w.is_finite() && *w > 0.0) {
            return Err(format!("{name}'s moistures leave no solids"));
        }
        if s.plant.iter().flatten().any(|m| !(0.0..=1.0 + 1e-9).contains(&m.part) || m.qualities.len() != qualities || m.qualities.iter().any(|q| !q.is_finite())) {
            return Err(format!("the plant's yield of {name} isn't from 0 to 100 % with its qualities"));
        }
        if s.efficiency.len() != products.len() || s.efficiency.iter().any(|e| !(*e > 0.0 && *e <= 1.0)) {
            return Err(format!("{name} needs a plant efficiency over 0 and up to 1 for each product"));
        }
        if !s.wash_cost.is_finite() || s.wash_cost < 0.0 {
            return Err(format!("{name}'s wash cost isn't a cost"));
        }
    }
    if by_price(products)
        && let Some(p) = products.iter().find(|p| p.price.is_none())
    {
        return Err(format!("{} has no price and other products have", p.name));
    }
    for p in products {
        if p.specs.iter().any(|s| s.quality >= qualities || !s.limit.value().is_finite()) {
            return Err(format!("{} has a spec on a quality the coal hasn't", p.name));
        }
        if p.most_tonnes.is_some_and(|m| !m.is_finite() || m < 0.0) {
            return Err(format!("{}'s most tonnes isn't a tonnage", p.name));
        }
        if p.least_tonnes.is_some_and(|m| !m.is_finite() || m < 0.0 || p.most_tonnes.is_some_and(|most| m > most)) {
            return Err(format!("{}'s least tonnes isn't a tonnage up to its most", p.name));
        }
        if p.price.iter().any(|x| !x.tonne.is_finite() || x.moves.iter().any(|m| m.quality >= qualities || !(m.base.is_finite() && m.off.is_finite()))) {
            return Err(format!("{}'s price isn't a price, or moves with a quality the coal hasn't", p.name));
        }
        if p.highest_cut.is_some_and(|c| !c.is_finite() || c <= 0.0) {
            return Err(format!("{}'s highest cut isn't a density", p.name));
        }
    }
    Ok(qualities)
}

fn flows(sources: &[Source], products: &[Product]) -> Vec<Flow> {
    let mut out = Vec::new();
    for (source, s) in sources.iter().enumerate().filter(|(_, s)| s.tonnes > 0.0) {
        for product in 0..products.len() {
            out.extend(s.fractions.iter().enumerate().filter(|(_, f)| f.mass > 0.0).map(|(k, f)| Flow { source, fraction: Some(k), set: false, product, gives: f.mass * s.efficiency[product] * s.water.product }));
            if s.bypass {
                out.push(Flow { source, fraction: None, set: false, product, gives: 1.0 });
            }
        }
    }
    out
}

/// Each source's rows: no more of it washed and sold as dug than there is, and no fraction recovered further than the
/// one lighter than it.
fn source_rows(sources: &[Source], flows: &[Flow], total: f64) -> Vec<(Vec<(usize, f64)>, f64)> {
    let mut rows = Vec::new();
    for (n, s) in sources.iter().enumerate().filter(|(_, s)| s.tonnes > 0.0) {
        let of = |k: Option<usize>, sign: f64| flows.iter().enumerate().filter(move |(_, f)| f.source == n && f.fraction == k).map(move |(i, _)| (i, sign));
        let there: Vec<usize> = (0..s.fractions.len()).filter(|k| s.fractions[*k].mass > 0.0).collect();
        rows.push((of(Some(there[0]), 1.0).chain(of(None, 1.0)).collect(), s.tonnes / total));
        rows.extend(there.windows(2).map(|w| (of(Some(w[1]), 1.0).chain(of(Some(w[0]), -1.0)).collect(), 0.0)));
    }
    rows
}

fn tonnes_of(flows: &[Flow], product: usize, sign: f64) -> Vec<(usize, f64)> {
    flows.iter().enumerate().filter(|(_, f)| f.product == product).map(|(i, f)| (i, sign * f.gives)).collect()
}

/// The solver's flows told as products, and what's left of each source, `washed` the tonnes of each the plant was fed. A
/// product's flows come a source at a time.
pub(crate) fn told(sources: &[Source], products: &[Product], qualities: usize, flows: &[Flow], x: &[f64], worth: &[Vec<f64>], washed: &[f64]) -> Blend {
    let mut made = Vec::new();
    let by_set = flows.iter().any(|f| f.set);
    let kinds = |s: &Source| if by_set { s.plant.as_ref().map_or(s.fractions.len(), Vec::len) } else { s.fractions.len() };
    for (p, product) in products.iter().enumerate() {
        let mut parts: Vec<Part> = Vec::new();
        for (f, v) in flows.iter().zip(x).filter(|(f, v)| f.product == p && **v > 0.0) {
            if parts.last().is_none_or(|l| l.source != f.source) {
                parts.push(Part { source: f.source, washed: vec![0.0; kinds(&sources[f.source])], bypassed: 0.0 });
            }
            let part = parts.last_mut().expect("just pushed");
            match f.fraction {
                Some(k) => part.washed[k] += f.gives * v,
                None => part.bypassed += f.gives * v,
            }
        }
        // From 0, as an empty sum is -0.
        let tonnes = parts.iter().map(|a| a.washed.iter().sum::<f64>() + a.bypassed).fold(0.0, |x, y| x + y);
        let of = |q: usize| {
            let sum: f64 = parts.iter().map(|a| a.washed.iter().enumerate().map(|(k, t)| t * sources[a.source].qualities(k, by_set)[q]).sum::<f64>() + a.bypassed * sources[a.source].raw(q)).sum();
            (tonnes > 0.0).then_some(sum / tonnes)
        };
        let qualities: Vec<Option<f64>> = (0..qualities).map(of).collect();
        let specs = product.specs.iter().enumerate().filter_map(|(s, spec)| Some(Met { spec: s, value: qualities[spec.quality]?, worth: worth[p][s] })).collect();
        let unmet = if tonnes > 0.0 { Vec::new() } else { (0..product.specs.len()).filter(|s| !any_meets(sources, product, &product.specs[*s])).collect() };
        let open = sources.iter().filter(|s| s.tonnes > 0.0).any(|s| s.bypass || s.fractions.iter().any(|f| f.mass > 0.0 && product.takes(f)));
        made.push(Made { tonnes, qualities, parts, specs, unmet, cut_adds: 0.0, open });
    }
    let left = sources
        .iter()
        .enumerate()
        .map(|(n, s)| {
            let bypassed: f64 = flows.iter().zip(x).filter(|(f, _)| f.source == n && f.fraction.is_none()).map(|(_, v)| v).sum();
            let sold: f64 = made.iter().flat_map(|m| &m.parts).filter(|a| a.source == n).map(|a| a.washed.iter().sum::<f64>()).sum();
            Left { rejects: (washed[n] - sold / s.water.product) * s.water.rejects, not_placed: s.tonnes - bypassed - washed[n] }
        })
        .collect();
    Blend { products: made, sources: left }
}

/// Whether some coal here meets a product's spec on its own: floats at any density its highest cut lets in, or the coal
/// as dug.
fn any_meets(sources: &[Source], product: &Product, spec: &Spec) -> bool {
    sources.iter().filter(|s| s.tonnes > 0.0).any(|s| {
        let (mut mass, mut sum) = (0.0, 0.0);
        let as_dug = s.bypass && spec.limit.over(s.raw(spec.quality)) <= 1e-9;
        as_dug || s.fractions.iter().filter(|f| f.mass > 0.0 && product.takes(f)).any(|f| {
            mass += f.mass;
            sum += f.mass * f.qualities[spec.quality];
            spec.limit.over(sum / mass) <= 1e-9
        })
    })
}
