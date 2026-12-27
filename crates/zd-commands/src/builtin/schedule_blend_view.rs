//! What the Blend page shows (decision 0135, CB2): a scenario's blend read back from the tables it wrote, a period at a
//! time, and one source's coal by density. Only sums and words from those tables: nothing is worked out again here.

use serde::Serialize;
use zd_core::{Body, ColumnValues, ObjectId, Project, Table};
use zd_sched::blend_inputs::{approximate, plant_from_table, products_from_table};
use zd_sched::price_inputs::prices_from_table;

use super::schedule_blend::{BlendState, CAMPAIGNS_TABLE, EVEN_WASH_COST, PLANT_WASHED_AT, RUN_TABLES, blend_table, blend_tables, part_table, same, schedule_blend_state};
use super::schedule_blend_plant::{BlendPlant, plant_on};
use super::schedule_blend_price::{WASHING, WORTH_TABLE};
use super::schedule_results::{numbers, words};

/// A quality blended, and whether averaging it by mass is only approximate.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendQuality {
    pub name: String,
    pub approximate: bool,
}

/// A spec of a product as it was blended.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendSpec {
    pub quality: String,
    pub least: Option<f64>,
    pub most: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendProduct {
    pub name: String,
    pub rank: f64,
    pub highest_cut: Option<f64>,
    /// The cuts its coal is washed at give the highest one its cut lets in; none where its cut is under them all.
    pub cut_read_as: Option<f64>,
    pub specs: Vec<BlendSpec>,
    /// The tonnes a month a contract wants of it and the most that sells, and its prices, as its tables have them now.
    pub least: Option<f64>,
    pub most: Option<f64>,
    pub prices: Vec<BlendPrice>,
}

/// A product's price from a date, none from the start, and how it moves: each quality's name, base and $ off for each one over.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendPrice {
    pub from: Option<String>,
    pub price: f64,
    pub moves: Vec<(String, f64, f64)>,
}

/// What a spec came to in a period.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendMet {
    pub came_to: Option<f64>,
    /// Tonnes easing it by one adds, or $ by price; none where nothing was made.
    pub worth: Option<f64>,
    /// Whether no coal there meets it.
    pub unmet: bool,
}

/// A product in a period.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendMade {
    pub tonnes: f64,
    /// By the qualities' order; none where nothing was made.
    pub qualities: Vec<Option<f64>>,
    /// The densest cut used; none with tonnes made is coal washed past every cut.
    pub densest: Option<f64>,
    pub cut_costs: f64,
    pub why: String,
    pub specs: Vec<BlendMet>,
    /// Its price a tonne as the period starts, before its quality moves it, and what it sells for, $; none and 0 with no prices.
    pub price: Option<f64>,
    pub value: f64,
    /// The tonnes a contract wants of it and the most that sells, for the period; none where it has none.
    pub least_tonnes: Option<f64>,
    pub most_tonnes: Option<f64>,
    /// The best at the densities of its table's own plant, with no campaigns, where the blend is of its yields.
    pub plant: Option<BlendAtPlant>,
    /// The same as the plant can run it, where the scenario has one.
    pub plan: Option<BlendPlanned>,
}

/// A product in a period at the best of its table's plant.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendAtPlant {
    pub tonnes: f64,
    pub qualities: Vec<Option<f64>>,
    pub densest: Option<f64>,
    pub why: String,
    pub specs: Vec<BlendMet>,
    pub value: f64,
}

/// Where a source's coal goes at the best of its table's plant.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendCoalAtPlant {
    pub into: Vec<f64>,
    pub rejects: f64,
    pub not_placed: f64,
    pub water: f64,
    /// Tonnes of it washed at each of `BlendPlant::washes`.
    pub washed: Vec<f64>,
}

/// A product in a period of the campaign plan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendPlanned {
    /// Its tonnes at the plant's densities with no campaign rules.
    pub at_densities: f64,
    /// By its campaign rules too, with any hours it needs; none where it has no feed rate, as `tonnes` is that.
    pub by_rules: Option<f64>,
    pub tonnes: f64,
    pub qualities: Vec<Option<f64>>,
    pub why: String,
    pub specs: Vec<BlendMet>,
    pub value: f64,
    /// What `by_rules` sells for, where there's one.
    pub by_rules_value: Option<f64>,
}

/// Where a source's coal goes in the campaign plan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendCoalPlanned {
    pub group: String,
    pub into: Vec<f64>,
    pub rejects: f64,
    /// With a feed rate, what's left when the run ends.
    pub not_placed: f64,
    pub water: f64,
    /// On its pile at the period's start and end; 0 with no feed rate.
    pub start: f64,
    pub end: f64,
}

/// A pile over a period.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendPile {
    /// `ROM` or `Product`.
    pub kind: String,
    pub name: String,
    pub start: f64,
    pub into: f64,
    pub out: f64,
    pub end: f64,
    pub room: Option<f64>,
}

/// A thing in or out over a period; solids and water none where no moistures are given.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendBalance {
    /// `In` or `Out`.
    pub side: String,
    pub what: String,
    pub tonnes: f64,
    pub solids: Option<f64>,
    pub water: Option<f64>,
}

/// The plant's run over a period, where it has a feed rate.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendRun {
    pub hours: f64,
    pub could_wash: f64,
    pub washed: f64,
    /// `Hours`, `Coal`, `Trains` or `Kept`.
    pub held: String,
    /// The first and last day of each run of days with no hours.
    pub shut: Vec<(String, String)>,
    /// The most the trains could take; none, any.
    pub trains: Option<f64>,
    pub railed: f64,
    /// Tonnes it had hours for and kept for later, as they're worth more then.
    pub kept: f64,
    pub piles: Vec<BlendPile>,
    pub balance: Vec<BlendBalance>,
}

/// What a campaign made of a product.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendLot {
    pub product: String,
    pub tonnes: f64,
    pub qualities: Vec<Option<f64>>,
}

/// A campaign, in the order they run in its period.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendCampaign {
    pub group: String,
    pub density: f64,
    pub second_density: Option<f64>,
    /// When it starts and ends, `2027-01-30 14:30`.
    pub from: String,
    pub to: String,
    /// Days into its period.
    pub starts: f64,
    pub days: f64,
    pub fed: f64,
    pub lots: Vec<BlendLot>,
}

/// A source's coal in a period, or, over a whole run, in all of them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendCoal {
    pub source: String,
    pub tonnes: f64,
    pub stone: f64,
    pub on_default: f64,
    pub raw: Vec<Option<f64>>,
    /// The reserves' own values, where Feed names their fields.
    pub reserves: Vec<Option<f64>>,
    pub into: Vec<f64>,
    pub rejects: f64,
    pub not_placed: f64,
    /// The water the plant adds to it.
    pub water: f64,
    pub clean: Option<f64>,
    /// Coal its table's plant gives no yield, so not placed by any of them.
    pub no_yield: f64,
    pub plant: Option<BlendCoalAtPlant>,
    pub plan: Option<BlendCoalPlanned>,
}

/// What washing a period's coal costs by each answer, $; none for one there isn't.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendWashing {
    pub ideal: f64,
    pub plant: Option<f64>,
    /// By the plan's campaign rules alone, where it has a feed rate.
    pub by_rules: Option<f64>,
    pub plan: Option<f64>,
}

/// A plan over the whole run by one way of choosing: a product each, then what washing costs and what it's all worth, $.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendWay {
    pub made: Vec<f64>,
    pub value: Vec<f64>,
    /// Tonnes each is short of the least wanted.
    pub short: Vec<f64>,
    pub washing: f64,
    pub worth: f64,
}

/// The plan by price and the same by rank, whichever was kept.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendBeside {
    pub price: BlendWay,
    pub rank: BlendWay,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendPeriod {
    pub label: String,
    /// Its first and last day.
    pub from: String,
    pub to: String,
    pub made: Vec<BlendMade>,
    pub coal: Vec<BlendCoal>,
    /// None run, or the scenario has no plant.
    pub campaigns: Vec<BlendCampaign>,
    /// What the plant ran and its piles came to, where it has a feed rate.
    pub run: Option<BlendRun>,
    /// Where its products are valued.
    pub washing: Option<BlendWashing>,
}

/// A scenario's blend: its state, and with it what it came to.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BlendView {
    pub state: BlendState,
    /// Whether it was blended with a plant, so there's a campaign plan beside the ideal.
    pub planned: bool,
    /// Whether that plan is what the plant's hours, its piles and the trains allow.
    pub rated: bool,
    /// Whether its products were made by price: what easing a spec or a highest cut adds is then in $, not tonnes.
    pub by_price: bool,
    /// The same of the plan, one by rank being kept where that's worth more.
    pub plan_by_price: bool,
    /// Whether every product has a price, whichever way they're made.
    pub valued: bool,
    /// By price with a feed rate, the plan by price beside the same by rank.
    pub beside: Option<BlendBeside>,
    /// $ a tonne of coal fed to the plant, as its table has it now.
    pub wash_cost: f64,
    /// The plant on its table, whether or not the blend is of its yields.
    pub plant: Option<BlendPlant>,
    pub qualities: Vec<BlendQuality>,
    pub products: Vec<BlendProduct>,
    pub periods: Vec<BlendPeriod>,
}

/// A density fraction of a source, over the periods asked for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendFraction {
    /// `under 1.4`, `1.4 to 1.6`, `over 1.6`, `stone`.
    pub fraction: String,
    pub floats_at: Option<f64>,
    pub tonnes: f64,
    pub qualities: Vec<Option<f64>>,
    pub into: Vec<f64>,
    pub rejects: f64,
    pub not_placed: f64,
}

/// A table's columns by name, a missing one as empty.
struct Read<'a>(&'a Table);

impl Read<'_> {
    fn numbers(&self, name: &str) -> Vec<Option<f64>> {
        self.0.columns.iter().find(|c| c.name == name).map_or_else(
            || vec![None; self.0.rows()],
            |c| match &c.values {
                ColumnValues::Number(v) => v.clone(),
                ColumnValues::Text(_) => vec![None; self.0.rows()],
            },
        )
    }

    fn tonnes(&self, name: &str) -> Vec<f64> {
        numbers(self.0, name).into_iter().map(|x| if x.is_finite() { x } else { 0.0 }).collect()
    }

    /// The columns between two others, which the blend writes a quality each.
    fn between(&self, after: &str, before: &str) -> Vec<String> {
        let place = |n: &str| self.0.columns.iter().position(|c| c.name == n);
        match (place(after), place(before)) {
            (Some(a), Some(b)) if a < b => self.0.columns[a + 1..b].iter().map(|c| c.name.clone()).collect(),
            _ => Vec::new(),
        }
    }
}

/// The names in a column, each once, as they first come.
fn once(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        if out.last() != Some(n) && !out.contains(n) {
            out.push(n.clone());
        }
    }
    out
}

/// A scenario's blend for the Blend page; with none, its state alone.
pub fn schedule_blend_view(project: &Project, id: ObjectId) -> Result<BlendView, String> {
    let state = schedule_blend_state(project, id)?;
    let Some(Body::Schedule(schedule)) = project.object(id).map(|o| &o.body) else { return Err(format!("no schedule {id}")) };
    let mut plant = schedule.table.and_then(|t| plant_on(project, t));
    // What its tables say now, of what a blend doesn't write down; one that doesn't read is refused as it's blended.
    let part = |id| part_table(project, id).ok().flatten();
    let rows = part(schedule.products).and_then(|t| products_from_table(&t).ok()).unwrap_or_default();
    let sells = part(schedule.prices).and_then(|t| prices_from_table(&t).ok()).unwrap_or_default();
    let wash_cost = part(schedule.plant).and_then(|t| plant_from_table(&t).ok()).map_or(0.0, |p| p.wash_cost);
    let tables = blend_tables(project, id);
    let of = |what: &str| tables.iter().find(|t| t.0 == what).map(|t| Read(t.1));
    // One written by an older build is blended again before it's shown.
    let (Some(p), Some(s), Some(c), Some(f)) = (of("blend products"), of("blend specs"), of("blend coal"), of("blend fractions")) else {
        return Ok(BlendView { state: BlendState { blended: false, ..state }, plant, ..BlendView::default() });
    };
    let qualities = p.between("Tonnes", "Highest cut");
    let (period, product) = (words(p.0, "Period"), words(p.0, "Product"));
    let names = once(&product);
    let (rank, highest) = (p.numbers("Rank"), p.numbers("Highest cut"));
    let cuts = f.numbers("Floats at");
    let read_as = |cut: f64| cuts.iter().flatten().copied().filter(|c| *c <= cut + zd_sched::blend::SAME_CUT).reduce(f64::max);

    let (s_period, s_product, s_quality) = (words(s.0, "Period"), words(s.0, "Product"), words(s.0, "Quality"));
    let (least, most, came_to, worth, said) = (s.numbers("At least"), s.numbers("At most"), s.numbers("Came to"), s.numbers("Worth of easing by one"), words(s.0, "Said"));
    let first = s_period.first().cloned().unwrap_or_default();
    let products = names
        .iter()
        .enumerate()
        .map(|(k, name)| BlendProduct {
            name: name.clone(),
            rank: rank[k].unwrap_or(1.0),
            highest_cut: highest[k],
            cut_read_as: highest[k].and_then(read_as),
            specs: (0..s_quality.len()).filter(|r| s_period[*r] == first && s_product[*r] == *name).map(|r| BlendSpec { quality: s_quality[r].clone(), least: least[r], most: most[r] }).collect(),
            least: rows.iter().find(|r| same(&r.name, name)).and_then(|r| r.least),
            most: rows.iter().find(|r| same(&r.name, name)).and_then(|r| r.most),
            prices: sells.iter().filter(|p| same(&p.product, name)).map(|p| BlendPrice { from: p.from.map(|d| d.to_string()), price: p.tonne, moves: p.moves.iter().map(|m| (m.quality.clone(), m.base, m.off)).collect() }).collect(),
        })
        .collect::<Vec<_>>();

    let labels = once(&period);
    let (from, to) = (words(p.0, "From"), words(p.0, "To"));
    let day = |l: &String, of: &[String]| period.iter().position(|x| x == l).map(|r| of[r].clone()).unwrap_or_default();
    let mut periods: Vec<BlendPeriod> = labels.iter().map(|l| BlendPeriod { label: l.clone(), from: day(l, &from), to: day(l, &to), made: Vec::new(), coal: Vec::new(), campaigns: Vec::new(), run: None, washing: None }).collect();
    let place = |l: &String| labels.iter().position(|x| x == l);
    let by_quality = |t: &Read<'_>, prefix: &str| -> Vec<Vec<Option<f64>>> { qualities.iter().map(|q| t.numbers(&format!("{prefix}{q}"))).collect() };
    let at = |columns: &[Vec<Option<f64>>], r: usize| columns.iter().map(|c| c[r]).collect::<Vec<_>>();
    let (tonnes, made_q, densest, costs, why) = (p.tonnes("Tonnes"), by_quality(&p, ""), p.numbers("Densest cut used"), p.tonnes("Highest cut costs"), words(p.0, "Why"));
    let planned = p.0.columns.iter().any(|c| c.name == "Plan tonnes");
    // By its yields: the columns a blend of them has, not whether the table has a plant now.
    let on_plant = p.0.columns.iter().any(|c| c.name == "Plant tonnes");
    let (best_tonnes, best_q, best_densest) = (p.tonnes("Plant tonnes"), by_quality(&p, "Plant "), p.numbers("Plant densest cut used"));
    let best_why = if on_plant { words(p.0, "Plant why") } else { Vec::new() };
    let (best_came_to, best_worth) = (s.numbers("Plant came to"), s.numbers("Plant worth of easing by one"));
    let by_rules = p.numbers("With its campaigns");
    let (at_densities, plan_tonnes, plan_q) = (p.tonnes("At plant densities"), p.tonnes("Plan tonnes"), by_quality(&p, "Plan "));
    let plan_why = if planned { words(p.0, "Plan why") } else { Vec::new() };
    let (plan_came_to, plan_worth) = (s.numbers("Plan came to"), s.numbers("Plan worth of easing by one"));
    let valued = p.0.columns.iter().any(|c| c.name == "Value");
    let (price, value, best_value) = (p.numbers("Price"), p.tonnes("Value"), p.tonnes("Plant value"));
    let (by_rules_value, plan_value) = (p.numbers("With its campaigns value"), p.tonnes("Plan value"));
    let (least_tonnes, most_tonnes) = (p.numbers("Least tonnes"), p.numbers("Most tonnes"));
    for r in 0..period.len() {
        let Some(k) = place(&period[r]) else { continue };
        let plan = planned.then(|| BlendPlanned { at_densities: at_densities[r], by_rules: by_rules[r], tonnes: plan_tonnes[r], qualities: at(&plan_q, r), why: plan_why[r].clone(), specs: Vec::new(), value: plan_value[r], by_rules_value: by_rules_value[r] });
        let plant = on_plant.then(|| BlendAtPlant { tonnes: best_tonnes[r], qualities: at(&best_q, r), densest: best_densest[r], why: best_why[r].clone(), specs: Vec::new(), value: best_value[r] });
        periods[k].made.push(BlendMade { tonnes: tonnes[r], qualities: at(&made_q, r), densest: densest[r], cut_costs: costs[r], why: why[r].clone(), specs: Vec::new(), price: price[r], value: value[r], least_tonnes: least_tonnes[r], most_tonnes: most_tonnes[r], plant, plan });
    }
    for r in 0..s_period.len() {
        let (Some(k), Some(p)) = (place(&s_period[r]), names.iter().position(|n| *n == s_product[r])) else { continue };
        let made = &mut periods[k].made[p];
        made.specs.push(BlendMet { came_to: came_to[r], worth: worth[r], unmet: said[r].starts_with("no coal meets") });
        if let Some(plant) = &mut made.plant {
            plant.specs.push(BlendMet { came_to: best_came_to[r], worth: best_worth[r], unmet: false });
        }
        if let Some(plan) = &mut made.plan {
            // Why none was made is in its own words; which spec no campaign meets isn't kept apart.
            plan.specs.push(BlendMet { came_to: plan_came_to[r], worth: plan_worth[r], unmet: false });
        }
    }
    let (c_period, source) = (words(c.0, "Period"), words(c.0, "Source"));
    let (fed, stone, fallback, rejects, left) = (c.tonnes("Tonnes"), c.tonnes("Stone"), c.tonnes("On a default curve"), c.tonnes("Rejects"), c.tonnes("Not placed"));
    let (raw, reserves, clean) = (by_quality(&c, "Raw "), by_quality(&c, "Reserves "), c.numbers("Reserves clean coal"));
    let into: Vec<Vec<f64>> = names.iter().map(|n| c.tonnes(&format!("Into {n}"))).collect();
    let plan_into: Vec<Vec<f64>> = names.iter().map(|n| c.tonnes(&format!("Plan into {n}"))).collect();
    let (plan_rejects, plan_left) = (c.tonnes("Plan rejects"), c.tonnes("Plan not placed"));
    let (water, plan_water, start, end) = (c.tonnes("Water added"), c.tonnes("Plan water added"), c.tonnes("On its pile at the start"), c.tonnes("On its pile at the end"));
    let no_yield = c.tonnes("No plant yield");
    let best_into: Vec<Vec<f64>> = names.iter().map(|n| c.tonnes(&format!("Plant into {n}"))).collect();
    let (best_rejects, best_left, best_water) = (c.tonnes("Plant rejects"), c.tonnes("Plant not placed"), c.tonnes("Plant water added"));
    let washes: Vec<String> = c.0.columns.iter().filter_map(|x| x.name.strip_prefix(PLANT_WASHED_AT)).map(String::from).collect();
    let washed: Vec<Vec<f64>> = washes.iter().map(|w| c.tonnes(&format!("{PLANT_WASHED_AT}{w}"))).collect();
    let group = if planned { words(c.0, "Feed group") } else { Vec::new() };
    // What washing costs, a period's sources added up; none where the blend hasn't that answer.
    let costs = |name: &str| c.0.columns.iter().any(|x| x.name == name).then(|| c.tonnes(name));
    let (wash, best_wash, even_wash, plan_wash) = (costs("Wash cost"), costs("Plant wash cost"), costs(EVEN_WASH_COST), costs("Plan wash cost"));
    if valued {
        periods.iter_mut().for_each(|p| p.washing = Some(BlendWashing { ideal: 0.0, plant: best_wash.as_ref().map(|_| 0.0), by_rules: even_wash.as_ref().map(|_| 0.0), plan: plan_wash.as_ref().map(|_| 0.0) }));
    }
    for r in 0..c_period.len() {
        let Some(k) = place(&c_period[r]) else { continue };
        if let Some(w) = &mut periods[k].washing {
            w.ideal += wash.as_ref().map_or(0.0, |v| v[r]);
            for (sum, v) in [(&mut w.plant, &best_wash), (&mut w.by_rules, &even_wash), (&mut w.plan, &plan_wash)] {
                *sum = sum.zip(v.as_ref()).map(|(a, v)| a + v[r]);
            }
        }
        periods[k].coal.push(BlendCoal {
            source: source[r].clone(),
            tonnes: fed[r],
            stone: stone[r],
            on_default: fallback[r],
            raw: at(&raw, r),
            reserves: at(&reserves, r),
            into: into.iter().map(|v| v[r]).collect(),
            rejects: rejects[r],
            not_placed: left[r],
            water: water[r],
            clean: clean[r],
            no_yield: no_yield[r],
            plant: on_plant.then(|| BlendCoalAtPlant { into: best_into.iter().map(|v| v[r]).collect(), rejects: best_rejects[r], not_placed: best_left[r], water: best_water[r], washed: washed.iter().map(|v| v[r]).collect() }),
            plan: planned.then(|| BlendCoalPlanned { group: group[r].clone(), into: plan_into.iter().map(|v| v[r]).collect(), rejects: plan_rejects[r], not_placed: plan_left[r], water: plan_water[r], start: start[r], end: end[r] }),
        });
    }
    if let Some(t) = blend_table(project, id, CAMPAIGNS_TABLE).filter(|_| planned) {
        for (k, c) in campaigns_of(&Read(t), &qualities).into_iter().filter_map(|(period, c)| Some((place(&period)?, c))) {
            periods[k].campaigns.push(c);
        }
    }
    let runs = RUN_TABLES.map(|what| blend_table(project, id, what).map(Read));
    let rated = planned && runs.iter().all(Option::is_some);
    if let ([Some(plant), Some(piles), Some(balance)], true) = (&runs, rated) {
        for (period, run) in runs_of(plant, piles, balance) {
            if let Some(k) = place(&period) {
                periods[k].run = Some(run);
            }
        }
    }
    let beside = blend_table(project, id, WORTH_TABLE).filter(|_| rated).map(|t| beside_of(&Read(t), &names));
    let qualities = qualities.into_iter().map(|name| BlendQuality { approximate: approximate(&name), name }).collect();
    if let Some(p) = &mut plant {
        (p.used, p.washes) = (on_plant, washes);
    }
    let in_money = |t: &Read<'_>, name: &str| t.0.columns.iter().any(|c| c.name == name && c.unit == "$");
    let (by_price, plan_by_price) = (in_money(&p, "Highest cut costs"), in_money(&s, "Plan worth of easing by one"));
    Ok(BlendView { state, planned, rated, by_price, plan_by_price, valued, beside, wash_cost, plant, qualities, products, periods })
}

/// The plan by price and the same by rank as written, by the products' order.
fn beside_of(t: &Read<'_>, names: &[String]) -> BlendBeside {
    let (by, what) = (words(t.0, "Made by"), words(t.0, "What"));
    let (tonnes, value, short) = (t.tonnes("Tonnes"), t.tonnes("Value"), t.tonnes("Short of its least"));
    let way = |of: &str| {
        // The products' rows are in their order and come before its washing, which a product may be named as.
        let rows: Vec<usize> = (0..by.len()).filter(|r| by[*r] == of).collect();
        let each = |v: &[f64]| rows.iter().take(names.len()).map(|r| v[*r]).collect::<Vec<_>>();
        let washing = rows.last().filter(|r| what[**r] == WASHING).map_or(0.0, |r| -value[*r]);
        BlendWay { made: each(&tonnes), value: each(&value), short: each(&short), washing, worth: rows.iter().map(|r| value[*r]).sum() }
    };
    BlendBeside { price: way("price"), rank: way("rank") }
}

/// The plant's run written, a period each.
fn runs_of(plant: &Read<'_>, piles: &Read<'_>, balance: &Read<'_>) -> Vec<(String, BlendRun)> {
    let (period, held, shut) = (words(plant.0, "Period"), words(plant.0, "Held back by"), words(plant.0, "Shut"));
    let (hours, could, washed, trains, railed) = (plant.tonnes("Hours"), plant.tonnes("Could wash"), plant.tonnes("Washed"), plant.numbers("Trains"), plant.tonnes("Railed"));
    let kept = plant.tonnes("Kept for later");
    let days = |w: &str| w.split("; ").filter_map(|r| r.split_once(" to ")).map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let mut out: Vec<(String, BlendRun)> = (0..period.len())
        .map(|r| (period[r].clone(), BlendRun { hours: hours[r], could_wash: could[r], washed: washed[r], held: held[r].clone(), shut: days(&shut[r]), trains: trains[r], railed: railed[r], kept: kept[r], piles: Vec::new(), balance: Vec::new() }))
        .collect();
    let at: std::collections::HashMap<&String, usize> = period.iter().enumerate().map(|(k, l)| (l, k)).collect();
    let (of, kind, name) = (words(piles.0, "Period"), words(piles.0, "Kind"), words(piles.0, "Pile"));
    let (start, into, off, end, room) = (piles.tonnes("Start"), piles.tonnes("In"), piles.tonnes("Out"), piles.tonnes("End"), piles.numbers("Room"));
    for r in 0..of.len() {
        let Some(k) = at.get(&of[r]) else { continue };
        out[*k].1.piles.push(BlendPile { kind: kind[r].clone(), name: name[r].clone(), start: start[r], into: into[r], out: off[r], end: end[r], room: room[r] });
    }
    let (of, side, what) = (words(balance.0, "Period"), words(balance.0, "Side"), words(balance.0, "What"));
    let (tonnes, solids, water) = (balance.tonnes("Tonnes"), balance.numbers("Solids"), balance.numbers("Water"));
    for r in 0..of.len() {
        let Some(k) = at.get(&of[r]) else { continue };
        out[*k].1.balance.push(BlendBalance { side: side[r].clone(), what: what[r].clone(), tonnes: tonnes[r], solids: solids[r], water: water[r] });
    }
    out
}

/// The campaigns written, each with its period.
fn campaigns_of(t: &Read<'_>, qualities: &[String]) -> Vec<(String, BlendCampaign)> {
    let text = |name: &str| words(t.0, name);
    let (period, group, into, second, from, to) = (text("Period"), text("Feed group"), text("Into"), text("Second into"), text("From"), text("To"));
    let (density, second_density) = (t.tonnes("Density"), t.numbers("Second density"));
    let (starts, days, fed) = (t.tonnes("Start day"), t.tonnes("Days"), t.tonnes("Fed"));
    let made = ["Made", "Second made"].map(|m| (t.tonnes(m), qualities.iter().map(|q| t.numbers(&format!("{m} {q}"))).collect::<Vec<_>>()));
    let lot = |product: &str, l: usize, r: usize| BlendLot { product: product.into(), tonnes: made[l].0[r], qualities: made[l].1.iter().map(|q| q[r]).collect() };
    (0..period.len())
        .map(|r| {
            let lots = std::iter::once(lot(&into[r], 0, r)).chain((!second[r].is_empty()).then(|| lot(&second[r], 1, r))).collect();
            (period[r].clone(), BlendCampaign { group: group[r].clone(), density: density[r], second_density: second_density[r], from: from[r].clone(), to: to[r].clone(), starts: starts[r], days: days[r], fed: fed[r], lots })
        })
        .collect()
}

/// One source's coal by density, lightest first and stone last: in one period, by its name, or over all of them.
pub fn schedule_blend_fractions(project: &Project, id: ObjectId, source: &str, period: Option<&str>) -> Result<Vec<BlendFraction>, String> {
    let tables = blend_tables(project, id);
    let get = |what: &str| tables.iter().find(|t| t.0 == what).map(|t| Read(t.1)).ok_or("it hasn't been blended yet");
    let (f, products) = (get("blend fractions")?, once(&words(get("blend products")?.0, "Product")));
    let (periods, sources, names, at, tonnes) = (words(f.0, "Period"), words(f.0, "Source"), words(f.0, "Fraction"), f.numbers("Floats at"), f.tonnes("Tonnes"));
    let first_into = products.first().map_or("Rejects".to_string(), |p| format!("Into {p}"));
    let qualities: Vec<Vec<Option<f64>>> = f.between("Tonnes", &first_into).iter().map(|q| f.numbers(q)).collect();
    let into: Vec<Vec<f64>> = products.iter().map(|p| f.tonnes(&format!("Into {p}"))).collect();
    let (rejects, left) = (f.tonnes("Rejects"), f.tonnes("Not placed"));
    let mut out: Vec<BlendFraction> = Vec::new();
    for r in (0..names.len()).filter(|r| sources[*r] == source && period.is_none_or(|p| periods[*r] == p)) {
        let k = out.iter().position(|x| x.fraction == names[r]).unwrap_or_else(|| {
            out.push(BlendFraction { fraction: names[r].clone(), floats_at: at[r], tonnes: 0.0, qualities: vec![Some(0.0); qualities.len()], into: vec![0.0; into.len()], rejects: 0.0, not_placed: 0.0 });
            out.len() - 1
        });
        let x = &mut out[k];
        x.tonnes += tonnes[r];
        x.rejects += rejects[r];
        x.not_placed += left[r];
        x.into.iter_mut().zip(&into).for_each(|(a, v)| *a += v[r]);
        // Tonnes times the quality until they're all in.
        x.qualities.iter_mut().zip(&qualities).for_each(|(a, v)| *a = a.zip(v[r]).map(|(a, v)| a + v * tonnes[r]));
    }
    for x in &mut out {
        let t = x.tonnes;
        x.qualities.iter_mut().for_each(|q| *q = q.filter(|_| t > 0.0).map(|q| q / t));
    }
    let stone = |x: &BlendFraction| x.fraction == "stone";
    out.sort_by(|a, b| stone(a).cmp(&stone(b)).then(a.floats_at.unwrap_or(f64::MAX).total_cmp(&b.floats_at.unwrap_or(f64::MAX))));
    Ok(out)
}
