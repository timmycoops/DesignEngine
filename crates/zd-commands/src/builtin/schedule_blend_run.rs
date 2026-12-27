//! The plant run with its hours, its piles and the trains (decision 0135, CB4), for `schedule.blend`: what its Plant and
//! Stockpiles tables, the scenario's calendars and its downtime come to, the run itself, and what it writes: `blend plant`,
//! a row a period; `blend piles`, a row a pile a period; and `blend balance`, every tonne in and out with its water.

use std::collections::BTreeMap;

use zd_core::{FieldRule, Project, Schedule, Table, TableColumn, WeightBy};
use zd_sched::blend::{Product, Source};
use zd_sched::blend_highs::Highs;
use zd_sched::blend_inputs::{Moisture, PLANT_WHO, PileKind, PlantRows, ProductRows, Stockpiles, stockpiles_from_table};
use zd_sched::campaign::Plan;
use zd_sched::plant_run::{EMPTY, Heap, Held, ProductPile, Ran, Run, Stretch, Supply, Works, plant_run, plant_runs};
use zd_sched::{Timeline, UnitClock, amount};

use super::schedule_blend::{Coal, Month, part_table, same, some, table_of};

/// A row a period: the plant's hours, what they allow and what it washed.
pub const PLANT_RUN_TABLE: &str = "blend plant";
/// A row a pile a period.
pub const PILES_TABLE: &str = "blend piles";
/// A row a thing in or out a period.
pub const BALANCE_TABLE: &str = "blend balance";

/// Years past the pit the plant may run on in: more than any pile takes, so the piles end it and not this.
const RUN_ON_YEARS: f64 = 50.0;
/// The same in clock hours.
pub(super) const RUN_ON: f64 = RUN_ON_YEARS * 365.25 * 24.0;

/// The plant's rate and hours, its piles and the trains, with the coal's own sources and groups.
pub(super) struct Rated {
    rate: f64,
    clock: UnitClock,
    /// On the ROM piles as the run starts, a source of the coal.
    start: Vec<Heap>,
    rooms: Vec<Option<f64>>,
    products: Vec<ProductPile>,
    trains: Option<f64>,
}

impl Rated {
    /// Whether there's coal or product on a pile as the run starts.
    pub(super) fn has_stock(&self) -> bool {
        self.start.iter().any(|h| h.tonnes() > 0.0) || self.products.iter().any(|p| p.start > 0.0)
    }
}

/// The plant's hours: its calendar, less the downtime that names it or the plant.
fn plant_clock(project: &Project, s: &Schedule, calendar: &str, line: &Timeline) -> Result<UnitClock, String> {
    let calendars = part_table(project, s.calendars)?.ok_or("the plant has a feed rate, and there are no calendars to say its hours")?;
    let calendars = zd_sched::inputs::calendars_from_table(&calendars)?;
    let name = zd_sched::inputs::only_calendar(calendar, &calendars).map_err(|e| format!("the plant: {e}"))?;
    let down = part_table(project, s.downtime)?.map(|t| zd_sched::inputs::downtime_from_table(&t)).transpose()?.unwrap_or_default();
    let its: Vec<_> = down.iter().filter(|d| same(&d.who, &name) || same(&d.who, PLANT_WHO)).collect();
    Ok(UnitClock::new(line.start, calendars.named(&name).expect("just found"), &its, None, None, 1.0))
}

/// The plant's rate, hours and piles, where it has a rate; its Stockpiles rows found among the feed groups, their sources and
/// the products.
pub(super) fn rated(project: &Project, s: &Schedule, plant: &PlantRows, coal: &Coal, rows: &[ProductRows]) -> Result<Option<Rated>, String> {
    let Some(rate) = plant.rate else { return Ok(None) };
    let clock = plant_clock(project, s, &plant.calendar, &coal.line)?;
    let stock = part_table(project, s.stockpiles)?.map(|t| stockpiles_from_table(&t)).transpose()?.unwrap_or_default();
    let mut out = Rated { rate, clock, start: vec![Heap::default(); coal.sources.len()], rooms: vec![None; coal.groups.len()], products: vec![ProductPile::default(); rows.len()], trains: stock.trains };
    piles_found(&stock, coal, rows, &mut out)?;
    Ok(Some(out))
}

/// The sources a ROM pile's name is: a feed group's, or one by its own name, or several, `Rider + Upper`. A pile named by
/// its sources stays right when they're washed together another way.
fn sources_of(name: &str, coal: &Coal) -> Vec<usize> {
    let of = |f: &dyn Fn(usize) -> bool| (0..coal.sources.len()).filter(|s| f(*s)).collect::<Vec<_>>();
    if let Some(g) = coal.groups.iter().position(|g| same(g, name)) {
        return of(&|s| coal.sources[s].group == g);
    }
    let one = |n: &str| of(&|s| same(&coal.sources[s].name, n) || same(&coal.sources[s].own, n));
    let whole = one(name);
    if !whole.is_empty() {
        return whole;
    }
    let parts: Vec<Vec<usize>> = name.split('+').map(|n| one(n.trim())).collect();
    if parts.iter().any(Vec::is_empty) { Vec::new() } else { parts.concat() }
}

fn piles_found(stock: &Stockpiles, coal: &Coal, rows: &[ProductRows], out: &mut Rated) -> Result<(), String> {
    let mut given: BTreeMap<usize, usize> = BTreeMap::new();
    for p in &stock.piles {
        let at = format!("stockpiles row {}", p.row);
        let rom = if p.kind == Some(PileKind::Product) { Vec::new() } else { sources_of(&p.name, coal) };
        let product = rows.iter().position(|r| same(&r.name, &p.name)).filter(|_| p.kind != Some(PileKind::Rom));
        match (rom.is_empty(), product) {
            (false, Some(_)) => return Err(format!("{at}: {} is both a product and coal of the feed: say ROM or product in its kind", p.name)),
            (true, None) => {
                let what = match p.kind {
                    Some(PileKind::Rom) => "a feed group or a source this run digs",
                    Some(PileKind::Product) => "a product",
                    None => "a feed group or a source this run digs, or a product",
                };
                return Err(format!("{at}: {} isn't {what}", p.name));
            }
            (true, Some(k)) => {
                if let Some(room) = p.room.filter(|r| *r < p.start) {
                    return Err(format!("{at}: {} starts with {} t and has room for {} t", p.name, amount(p.start), amount(room)));
                }
                out.products[k] = ProductPile { start: p.start, room: p.room };
            }
            (false, None) => {
                let group = coal.sources[rom[0]].group;
                if let Some(other) = rom.iter().map(|s| coal.sources[*s].group).find(|g| *g != group) {
                    return Err(format!("{at}: {} is in two feed groups, {} and {}, and each has a pile of its own: give each a row", p.name, coal.groups[group], coal.groups[other]));
                }
                for s in &rom {
                    if let Some(row) = given.insert(*s, p.row) {
                        return Err(format!("{at}: {} is on the pile of row {row} too", coal.sources[*s].name));
                    }
                }
                if let Some(room) = p.room {
                    *out.rooms[group].get_or_insert(0.0) += room;
                }
                if p.start > 0.0 {
                    // Taken to be as the first of its coal dug is, as nothing says what's in it.
                    let first = coal.fed.iter().find(|((_, s), f)| rom.contains(s) && f.tonnes > f.no_yield).map(|f| f.0).ok_or_else(|| format!("{at}: this run digs no coal of {}, so how what's on its pile washes isn't known", p.name))?.0;
                    let dug = |s: usize| coal.fed.get(&(first, s)).map(|f| f.heap()).unwrap_or_default();
                    let all: f64 = rom.iter().map(|s| dug(*s).tonnes()).sum();
                    rom.iter().for_each(|s| out.start[*s] = dug(*s).part(p.start / all));
                }
            }
        }
    }
    for (g, room) in out.rooms.iter().enumerate() {
        let start: f64 = (0..coal.sources.len()).filter(|s| coal.sources[*s].group == g).map(|s| out.start[s].tonnes()).sum();
        if let Some(room) = room.filter(|r| start > r * (1.0 + 1e-9)) {
            return Err(format!("the ROM pile of {} starts with {} t and has room for {} t", coal.groups[g], amount(start), amount(room)));
        }
    }
    Ok(())
}

/// The plant run from the first period with coal, on past the last until its piles are empty: its periods by their place in
/// the coal's, its sources by theirs in `order`. `ways` are the products of each of the coal's periods: one of them, or
/// several alike but for their prices, a run each.
pub(super) fn ran(coal: &Coal, order: &[usize], ways: &[&[Vec<Product>]], plant: &PlantRows, w: &Rated, source: &(dyn Fn(usize, &Heap) -> Source + Sync)) -> Result<Vec<Run>, String> {
    let first = if w.has_stock() { 0 } else { coal.fed.keys().next().map_or(0, |k| k.0) };
    let after = coal.fed.keys().next_back().map_or(first, |k| k.0 + 1);
    let edges = &coal.periods;
    let place: BTreeMap<usize, usize> = order.iter().enumerate().map(|(j, s)| (*s, j)).collect();
    let mut dug = vec![BTreeMap::new(); after - first];
    for ((period, s), f) in &coal.fed {
        dug[period - first].insert(place[s], f.heap());
    }
    let supply = Supply {
        group: order.iter().map(|s| coal.sources[*s].group).collect(),
        start: order.iter().map(|s| w.start[*s].clone()).collect(),
        dug,
        periods: (first..edges.edges.len()).map(|p| Stretch { from: edges.edges[p], to: edges.ends[p], months: zd_sched::plant_run::months_in(&coal.line, edges.edges[p], edges.ends[p]) }).collect(),
        source: &|j, h| source(order[j], h),
    };
    let works = Works { rate: w.rate, clock: &w.clock, rooms: w.rooms.clone(), products: w.products.clone(), trains: w.trains };
    let ways: Vec<&[Vec<Product>]> = ways.iter().map(|w| &w[first..]).collect();
    let runs = if let [one] = ways[..] { plant_run(&supply, one, &plant.plant, &works, &Highs).map(|r| vec![r]) } else { plant_runs(&supply, &ways, &plant.plant, &works, &Highs) };
    let mut out = runs.map_err(|(n, e)| format!("{}: {e}", edges.labels[first + n]))?;
    out.iter_mut().flat_map(|r| &mut r.ran).for_each(|r| r.period += first);
    Ok(out)
}

/// A pile over a period.
struct Pile<'a> {
    kind: &'static str,
    name: &'a str,
    start: f64,
    into: f64,
    out: f64,
    end: f64,
    room: Option<f64>,
}

fn piles_of<'a>(coal: &'a Coal, rows: &'a [ProductRows], w: &Rated, m: &Month, r: &Ran) -> Vec<Pile<'a>> {
    let rom = coal.groups.iter().enumerate().map(|(g, name)| {
        let sum = |v: &[f64]| m.of.iter().zip(v).filter(|(s, _)| coal.sources[**s].group == g).map(|(_, t)| t).fold(0.0, |a, b| a + b);
        let (start, into, end) = (sum(&r.start), sum(&r.dug), sum(&r.end));
        Pile { kind: "ROM", name, start, into, out: start + into - end, end, room: w.rooms[g] }
    });
    let product = rows.iter().zip(&r.products).zip(&w.products).map(|((p, s), pile)| Pile { kind: "Product", name: &p.name, start: s.start, into: s.made, out: s.railed, end: s.end, room: pile.room });
    rom.chain(product).collect()
}

/// A thing in or out over a period: its tonnes, and its water in them where moistures are given.
struct Balance {
    side: &'static str,
    what: String,
    tonnes: f64,
    water: Option<f64>,
}

fn balance_of(coal: &Coal, rows: &[ProductRows], m: &Month, r: &Ran, plan: &Plan, moisture: Option<Moisture>) -> Vec<Balance> {
    let sum = |v: &[f64]| v.iter().fold(0.0, |a, b| a + b);
    let row = |side, what: &str, tonnes: f64, of: fn(Moisture) -> f64| Balance { side, what: what.into(), tonnes, water: moisture.map(|x| tonnes * of(x)) };
    // Coal the table's plant gives no yield never goes on a pile.
    let none: f64 = m.of.iter().filter_map(|s| coal.fed.get(&(m.period, *s))).map(|f| f.no_yield).sum();
    let mut into = vec![row("In", "ROM piles at the start", sum(&r.start), |x| x.rom), row("In", "Coal dug", sum(&r.dug) + none, |x| x.rom)];
    if moisture.is_some() {
        let added = (0..m.of.len()).map(|k| water_added(&plan.blend, &r.sources, k)).fold(0.0, |a, b| a + b);
        into.push(Balance { side: "In", what: "Water the plant adds".into(), tonnes: added, water: Some(added) });
    }
    for (p, made) in rows.iter().zip(&plan.blend.products) {
        // Coal sold past the plant has the coal's own moisture.
        let past: f64 = made.parts.iter().map(|a| a.bypassed).sum();
        into.push(Balance { side: "Out", what: p.name.clone(), tonnes: made.tonnes, water: moisture.map(|x| (made.tonnes - past) * x.product + past * x.rom) });
    }
    into.push(row("Out", "Rejects", plan.blend.sources.iter().map(|s| s.rejects).fold(0.0, |a, b| a + b), |x| x.rejects));
    if none > 0.0 {
        into.push(row("Out", "Coal with no plant yield", none, |x| x.rom));
    }
    into.push(row("Out", "ROM piles at the end", sum(&r.end), |x| x.rom));
    into
}

/// The tonnes of water the plant adds to a source's coal: what its products and rejects weigh over what went in.
pub(super) fn water_added(b: &zd_sched::blend::Blend, sources: &[Source], k: usize) -> f64 {
    let w = sources[k].water;
    let washed: f64 = b.products.iter().flat_map(|p| &p.parts).filter(|a| a.source == k).flat_map(|a| &a.washed).sum();
    washed * (1.0 - 1.0 / w.product) + b.sources[k].rejects * (1.0 - 1.0 / w.rejects)
}

/// The days of a period with no hours, `2027-03-10 to 2027-03-14`, a run of them each.
fn shut(clock: &UnitClock, line: &Timeline, from: f64, to: f64) -> String {
    let mut runs: Vec<(f64, f64)> = Vec::new();
    let mut t = from;
    while t < to {
        let next = ((t / 24.0).floor() * 24.0 + 24.0).min(to);
        if clock.op_at(next) - clock.op_at(t) <= 1e-9 {
            match runs.last_mut() {
                Some(r) if r.1 == t => r.1 = next,
                _ => runs.push((t, next)),
            }
        }
        t = next;
    }
    let day = |t: f64| line.at(t).date();
    runs.iter().map(|(a, b)| format!("{} to {}", day(*a), day(*b - 1.0))).collect::<Vec<_>>().join("; ")
}

/// `blend plant`, `blend piles` and `blend balance`.
pub(super) fn run_written(coal: &Coal, rows: &[ProductRows], months: &[Month], w: &Rated, moisture: Option<Moisture>) -> Result<Vec<(&'static str, Table)>, String> {
    let at: Vec<(&Month, &Ran, &Plan)> = months.iter().filter_map(|m| Some((m, m.ran.as_ref()?, m.plan.as_ref()?))).collect();
    let edges = &coal.periods;
    let text = |name: &str, f: &dyn Fn(&Month, &Ran) -> String| TableColumn::text(name, at.iter().map(|(m, r, _)| some(f(m, r))).collect());
    let adds = |name: &str, unit: &str, f: &dyn Fn(&Month, &Ran, &Plan) -> f64| TableColumn::adding(name, unit, FieldRule::AddsUp, at.iter().map(|(m, r, p)| Some(f(m, r, p))).collect());
    let plant = table_of(
        vec![
            text("Period", &|m, _| edges.labels[m.period].clone()),
            text("From", &|m, _| edges.from[m.period].clone()),
            text("To", &|m, _| edges.to[m.period].clone()),
            adds("Hours", "h", &|_, r, _| r.hours),
            adds("Could wash", "t", &|_, r, _| r.most),
            adds("Washed", "t", &|_, r, _| r.washed),
            text("Held back by", &|_, r| r.held.word().into()),
            adds("Kept for later", "t", &|_, r, _| r.kept),
            text("Shut", &|m, _| shut(&w.clock, &coal.line, edges.edges[m.period], edges.ends[m.period])),
            TableColumn::adding("Trains", "t", FieldRule::AddsUp, at.iter().map(|(_, r, _)| r.trains).collect()),
            adds("Railed", "t", &|_, r, _| r.products.iter().map(|p| p.railed).sum()),
            adds("Water added", "t", &|m, r, p| (0..m.of.len()).map(|k| water_added(&p.blend, &r.sources, k)).fold(0.0, |a, b| a + b)),
        ],
        1,
    )?;
    let piles: Vec<(&Month, Pile<'_>)> = at.iter().flat_map(|(m, r, _)| piles_of(coal, rows, w, m, r).into_iter().map(move |p| (*m, p))).collect();
    let word = |name: &str, f: &dyn Fn(&Month, &Pile<'_>) -> String| TableColumn::text(name, piles.iter().map(|(m, p)| some(f(m, p))).collect());
    let number = |name: &str, f: &dyn Fn(&Pile<'_>) -> Option<f64>| TableColumn::number(name, "t", piles.iter().map(|(_, p)| f(p)).collect());
    let moved = |name: &str, f: &dyn Fn(&Pile<'_>) -> f64| TableColumn::adding(name, "t", FieldRule::AddsUp, piles.iter().map(|(_, p)| Some(f(p))).collect());
    // What's on a pile isn't added up over periods: only what goes on and comes off is.
    let piles = table_of(vec![word("Period", &|m, _| edges.labels[m.period].clone()), word("Kind", &|_, p| p.kind.into()), word("Pile", &|_, p| p.name.into()), number("Start", &|p| Some(p.start)), moved("In", &|p| p.into), moved("Out", &|p| p.out), number("End", &|p| Some(p.end)), number("Room", &|p| p.room)], 3)?;
    let balance: Vec<(&Month, Balance)> = at.iter().flat_map(|(m, r, p)| balance_of(coal, rows, m, r, p, moisture).into_iter().map(move |b| (*m, b))).collect();
    let word = |name: &str, f: &dyn Fn(&Month, &Balance) -> String| TableColumn::text(name, balance.iter().map(|(m, b)| some(f(m, b))).collect());
    let number = |name: &str, f: &dyn Fn(&Balance) -> Option<f64>| TableColumn::adding(name, "t", FieldRule::AddsUp, balance.iter().map(|(_, b)| f(b)).collect());
    let mut columns = vec![word("Period", &|m, _| edges.labels[m.period].clone()), word("Side", &|_, b| b.side.into()), word("What", &|_, b| b.what.clone()), number("Tonnes", &|b| Some(b.tonnes))];
    if moisture.is_some() {
        columns.push(TableColumn::adding("Moisture", "%", FieldRule::WeightedBy(WeightBy::field("Tonnes")), balance.iter().map(|(_, b)| b.water.filter(|_| b.tonnes.abs() > 1e-9).map(|x| x / b.tonnes * 100.0)).collect()));
        columns.push(number("Solids", &|b| b.water.map(|x| b.tonnes - x)));
        columns.push(number("Water", &|b| b.water));
    }
    Ok(vec![(PLANT_RUN_TABLE, plant), (PILES_TABLE, piles), (BALANCE_TABLE, table_of(columns, 3)?)])
}

/// What the run came to in words: what held it back, its fullest piles, how long it runs on, what's left and how it adds up.
pub(super) fn run_said(coal: &Coal, rows: &[ProductRows], months: &[Month], w: &Rated, moisture: Option<Moisture>) -> Vec<String> {
    let at: Vec<(&Month, &Ran, &Plan)> = months.iter().filter_map(|m| Some((m, m.ran.as_ref()?, m.plan.as_ref()?))).collect();
    let label = |m: &Month| coal.periods.labels[m.period].as_str();
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let held = |h: Held| at.iter().filter(|(_, r, _)| r.held == h).count();
    let on = |r: &Ran| r.end.iter().sum::<f64>();
    let (washed, most) = at.iter().fold((0.0, 0.0), |a, (_, r, _)| (a.0 + r.washed, a.1 + r.most));
    let mut out = vec![format!(
        "the plant at {} t/h: {} t washed, {:.0} % of its hours; short of hours in {} of {} period{}, waiting for trains in {}",
        amount(w.rate),
        amount(washed),
        if most > 0.0 { washed / most * 100.0 } else { 0.0 },
        held(Held::Hours),
        at.len(),
        s(at.len()),
        held(Held::Trains)
    )];
    if let Some((m, r, _)) = at.iter().max_by(|a, b| on(a.1).total_cmp(&on(b.1))).filter(|(_, r, _)| on(r) > EMPTY) {
        out.push(format!("the most coal waiting is {} t, at the end of {}", amount(on(r)), label(m)));
    }
    // The same coal may be kept period after period, so the most at once and not a sum.
    if let Some((m, r, _)) = at.iter().max_by(|a, b| a.1.kept.total_cmp(&b.1.kept)).filter(|(_, r, _)| r.kept > EMPTY) {
        out.push(format!("the plant had hours to spare in {} period{} and kept coal for later, when it's worth more: the most {} t, in {}", held(Held::Kept), s(held(Held::Kept)), amount(r.kept), label(m)));
    }
    for (g, room) in w.rooms.iter().enumerate() {
        let Some(room) = room else { continue };
        let over: Vec<(&Month, f64)> = at.iter().map(|(m, r, _)| (*m, piles_of(coal, rows, w, m, r)[g].end - room)).filter(|(_, x)| *x > EMPTY).collect();
        if let Some((first, _)) = over.first() {
            out.push(format!("more coal than the ROM pile of {} holds in {} period{} from {}, by up to {} t: the pit isn't held back for it", coal.groups[g], over.len(), s(over.len()), label(first), amount(over.iter().map(|x| x.1).fold(0.0, f64::max))));
        }
    }
    if w.start.iter().any(|h| h.tonnes() > 0.0) {
        out.push("what's on a ROM pile at the start is taken to be as the first of its coal dug is".into());
    }
    let after = coal.fed.iter().filter(|(_, f)| f.tonnes > 0.0).map(|(k, _)| k.0).next_back().unwrap_or(0);
    let on_past = at.iter().filter(|(m, ..)| m.period > after).count();
    let Some((last, r, plan)) = at.last() else { return out };
    if on_past > 0 {
        out.push(format!("it runs on {on_past} period{} past the last coal dug, to {}, until its piles are empty; from the last coal dug it washes what's left of a pile however little there is", s(on_past), label(last)));
    }
    if on(r) > EMPTY {
        let unmet: Vec<&str> = rows.iter().zip(&plan.blend.products).filter(|(_, p)| !p.unmet.is_empty() || !p.open).map(|(row, _)| row.name.as_str()).collect();
        out.push(format!("{} t of coal is left on the ROM piles at the end: {}", amount(on(r)), if unmet.len() == rows.len() { "no campaign makes a product of it" } else { "the plant got no further with it" }));
    }
    let unsold: f64 = r.products.iter().map(|p| p.end).sum();
    if unsold > EMPTY {
        out.push(format!("{} t of product is left on its piles at the end", amount(unsold)));
    }
    // In is what was there and dug, and the water; out is products, rejects and what's left.
    let mut sums = [0.0; 4];
    for (n, (m, r, p)) in at.iter().enumerate() {
        for b in balance_of(coal, rows, m, r, p, moisture) {
            let counts = !(b.what == "ROM piles at the start" && n > 0 || b.what == "ROM piles at the end" && n + 1 < at.len());
            if counts {
                let k = usize::from(b.side == "Out");
                sums[k] += b.tonnes;
                sums[k + 2] += b.tonnes - b.water.unwrap_or(0.0);
            }
        }
    }
    let apart = |a: f64, b: f64| (a - b).abs() > a.abs() * 1e-9 + 0.01;
    out.push(match moisture {
        _ if apart(sums[0], sums[1]) || apart(sums[2], sums[3]) => format!("the plant's coal doesn't add up: {} t in and {} t out", amount(sums[0]), amount(sums[1])),
        Some(_) => format!("{} t in with the water added and {} t out; {} t of solids both ways", amount(sums[0]), amount(sums[1]), amount(sums[2])),
        None => format!("{} t in and {} t out; with no moistures given, tonnes are at the coal's own throughout", amount(sums[0]), amount(sums[1])),
    });
    out
}
