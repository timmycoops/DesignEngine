//! A scenario's roads and truck speeds (decision 0139, DH3), and the cycle times worked out from them.
//!
//! Two tables of the scenario's own, and two columns of its trucks:
//!
//! - **Roads**: `road` (a string of the project, by its name), `from` and `to` (days it's open, both in; empty from the start
//!   or to the end), `limit` (km/h) and `resistance` (rolling resistance beyond what the speeds are for, in per cent). A road
//!   that changes has a row for each time, no two on one day.
//! - **Truck speeds**: `fleet` (empty for every fleet with no rows of its own), `grade` (per cent, up above zero), and `loaded`
//!   and `empty` (km/h).
//! - `fixed minutes` on **Trucks**: loading, spotting, tipping and queueing; and `site factor`, which sets a cycle to the
//!   site's own times: 0.85 makes one 1 ÷ 0.85 as long.
//!
//! A load goes from its block's floor to the top of the dump block it's tipped at ([`crate::hauls`]). A time in the cycles
//! table still wins; these are for what it says nothing about, and only for what goes to a dump. Where no road open takes a
//! load to a dump block, that dump can't be used for it.

use std::sync::Arc;

use chrono::{Duration, NaiveDate};
use zd_core::Table;

use crate::climbs::{Climbs, Exit, PitsNow, Up};
use crate::hauls::{Access, Network, Road, Route, Speeds, Times, cycle};
use crate::inputs::{column, maybe_date, numbers, optional, words, words_or_empty};
use crate::setup::Part;
use crate::tasks::Plan;

/// The columns of a roads table and a truck speeds table, in order.
pub const ROAD_COLUMNS: [&str; 5] = ["road", "from", "to", "limit#", "resistance#"];
pub const SPEED_COLUMNS: [&str; 4] = ["fleet", "grade#", "loaded#", "empty#"];
/// The columns a trucks table may have for them.
pub const FIXED_COLUMN: &str = "fixed minutes";
pub const FACTOR_COLUMN: &str = "site factor";

/// A string of the project a road may be.
#[derive(Debug, Clone, PartialEq)]
pub struct RoadString {
    pub name: String,
    pub closed: bool,
    pub points: Vec<[f64; 3]>,
}

/// Where a scenario's roads, blocks and dumps are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ground {
    /// The strings its roads name.
    pub strings: Vec<RoadString>,
    /// Each row of the scheduled table: the middle of its solids in plan, at their floor. None for one with no solid.
    pub blocks: Vec<Option<[f64; 3]>>,
    /// Each row of the dumps table: the middle of its solids in plan, at their top.
    pub dumps: Vec<Option<[f64; 3]>>,
}

/// The tables the cycle times are worked out from.
#[derive(Debug, Clone, Copy)]
pub struct RoadTables<'a> {
    pub roads: &'a Table,
    pub speeds: &'a Table,
    pub ground: &'a Arc<Ground>,
}

/// A row of the roads table.
#[derive(Debug, Clone, PartialEq)]
struct RoadRow {
    name: String,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    limit: Option<f64>,
    resistance: f64,
}

impl RoadRow {
    fn on(&self, day: NaiveDate) -> bool {
        self.from.is_none_or(|d| day >= d) && self.to.is_none_or(|d| day <= d)
    }
}

fn road_rows(table: &Table) -> Result<Vec<RoadRow>, String> {
    let names = words(column(table, "roads", "road")?);
    let [from, to] = ["from", "to"].map(|n| words_or_empty(table, n));
    let number = |name: &str| optional(table, name).map_or_else(|| vec![(None, String::new()); table.rows()], |c| numbers(c).into_iter().zip(words(c)).collect());
    let (limits, resistances) = (number("limit"), number("resistance"));
    let mut out: Vec<RoadRow> = Vec::new();
    for r in 0..table.rows() {
        let what = format!("roads row {}", r + 1);
        if names[r].is_empty() {
            return Err(format!("{what} names no road"));
        }
        let (from, to) = (maybe_date(&from[r], &what)?, maybe_date(&to[r], &what)?);
        if let (Some(a), Some(b)) = (from, to)
            && b < a
        {
            return Err(format!("{what}: {b} is before {a}"));
        }
        let limit = match &limits[r] {
            (Some(x), _) if x.is_finite() && *x > 0.0 => Some(*x),
            (None, w) if w.is_empty() => None,
            (_, w) => return Err(format!("{what}: limit is {w:?}, a speed in km/h above zero")),
        };
        let resistance = match &resistances[r] {
            (Some(x), _) if x.is_finite() && *x >= 0.0 => *x,
            (None, w) if w.is_empty() => 0.0,
            (_, w) => return Err(format!("{what}: resistance is {w:?}, a per cent, 0 or more")),
        };
        // Two rows of a road are two times it's open.
        if let Some(k) = out.iter().position(|o| o.name.eq_ignore_ascii_case(&names[r]) && from.is_none_or(|a| o.to.is_none_or(|b| a <= b)) && o.from.is_none_or(|a| to.is_none_or(|b| a <= b))) {
            return Err(format!("{what}: {} is open on the same days on row {}", names[r], k + 1));
        }
        out.push(RoadRow { name: names[r].clone(), from, to, limit, resistance });
    }
    Ok(out)
}

/// The strings a roads table names, for whoever holds the project's to find.
pub fn road_names(table: &Table) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in words_or_empty(table, "road").into_iter().filter(|w| !w.is_empty()) {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&w)) {
            out.push(w);
        }
    }
    out
}

/// Each fleet's speeds, by its own rows or else those that name none: the lots of them there are, and each fleet's.
fn speeds_of(table: &Table, fleets: &[String]) -> Result<(Vec<Speeds>, Vec<Option<usize>>), String> {
    let who = words_or_empty(table, "fleet");
    let [grade, loaded, empty] = ["grade", "loaded", "empty"].map(|n| column(table, "truck speeds", n).map(|c| (numbers(c), words(c))));
    let (grade, loaded, empty) = (grade?, loaded?, empty?);
    let mut lots: Vec<(String, Vec<[f64; 3]>)> = Vec::new();
    for r in 0..table.rows() {
        if !who[r].is_empty() && !fleets.iter().any(|f| f.eq_ignore_ascii_case(&who[r])) {
            return Err(format!("truck speeds row {}: {} isn't a fleet of the trucks", r + 1, who[r]));
        }
        let mut row = [0.0; 3];
        for (k, (name, (x, w))) in [("grade", &grade), ("loaded", &loaded), ("empty", &empty)].into_iter().enumerate() {
            row[k] = x[r].filter(|x| x.is_finite()).ok_or_else(|| format!("truck speeds row {}: {name} is {:?}, a number", r + 1, w[r]))?;
        }
        match lots.iter_mut().find(|l| l.0.eq_ignore_ascii_case(&who[r])) {
            Some(l) => l.1.push(row),
            None => lots.push((who[r].clone(), vec![row])),
        }
    }
    let find = |name: &str| lots.iter().position(|l| l.0.eq_ignore_ascii_case(name));
    let of = fleets.iter().map(|f| find(f).or_else(|| find(""))).collect();
    let made = lots.iter().map(|(who, rows)| Speeds::new(rows.clone()).map_err(|e| format!("truck speeds{}: {e}", if who.is_empty() { String::new() } else { format!(" of {who}") })));
    Ok((made.collect::<Result<_, _>>()?, of))
}

/// Where a lot of places meet the roads, one after another.
#[derive(Debug, Clone)]
struct Meets {
    /// Where each place's start in the list, and where the last's end.
    from: Vec<u32>,
    all: Vec<Access>,
}

impl Meets {
    fn new(network: &Network, places: &[Option<[f64; 3]>]) -> Meets {
        let mut m = Meets { from: vec![0], all: Vec::new() };
        for p in places {
            m.all.extend(p.map(|p| network.access(p)).unwrap_or_default());
            m.from.push(m.all.len() as u32);
        }
        m
    }

    fn of(&self, place: usize) -> &[Access] {
        &self.all[self.from[place] as usize..self.from[place + 1] as usize]
    }
}

/// The roads joined, and where every block and dump block meets each. On a large mine it's most of what working the hauls
/// out takes, and only the strings and the solids change it.
#[derive(Debug)]
struct Laid {
    ground: Arc<Ground>,
    names: Vec<String>,
    network: Network,
    blocks: Meets,
    dumps: Meets,
}

/// The cycle times of a scenario's trucks worked out from its roads.
#[derive(Debug, Clone)]
pub struct Hauls {
    laid: Arc<Laid>,
    rows: Vec<RoadRow>,
    /// The days the roads open change, the schedule's first the first, and which lot of roads is open from each.
    days: Vec<(NaiveDate, usize)>,
    /// For each lot of roads open together, how long each lot of speeds takes over them.
    times: Vec<Arc<Vec<Times>>>,
    /// Each fleet's speeds, its fixed minutes and its factor; none for one with no speeds.
    fleets: Vec<Option<(usize, f64, f64)>>,
    speeds: Arc<Vec<Speeds>>,
    /// The pits with a rolling ramp, for the ways up out of them.
    climbs: Option<Arc<Climbs>>,
}

/// A road as it's drawn: its length in plan, its steepest grade in per cent, and the roads it meets.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoadFacts {
    pub metres: f64,
    pub steepest: f64,
    pub meets: Vec<String>,
}

/// What a fleet's rows say of its cycles.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct FleetCycle {
    pub fixed: Option<f64>,
    pub factor: Option<f64>,
    /// Whether it carries waste, the only thing that's tipped.
    pub waste: bool,
}

impl Hauls {
    /// Read from the tables for fleets by name, from the schedule's first day. `kept` is another's, whose roads and places
    /// are used again where they're the same.
    pub(crate) fn read(t: RoadTables<'_>, fleets: &[(String, FleetCycle)], start: NaiveDate, kept: Option<&Hauls>) -> Result<Hauls, (Part, String)> {
        let rows = road_rows(t.roads).map_err(|e| (Part::Roads, e))?;
        let names: Vec<String> = fleets.iter().map(|f| f.0.clone()).collect();
        let (speeds, of) = speeds_of(t.speeds, &names).map_err(|e| (Part::Speeds, e))?;
        let mut mine = Vec::new();
        for ((name, c), of) in fleets.iter().zip(of) {
            mine.push(match (of, c.fixed) {
                (Some(of), Some(fixed)) => Some((of, fixed, c.factor.unwrap_or(1.0))),
                (Some(_), None) if c.waste => return Err((Part::Trucks, format!("the fleet {name} has truck speeds and no {FIXED_COLUMN}: give how long it takes to load, spot, tip and queue, on any of its rows"))),
                _ => None,
            });
        }

        let called: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
        let laid = match kept.filter(|k| Arc::ptr_eq(&k.laid.ground, t.ground) && k.laid.names == called) {
            Some(k) => k.laid.clone(),
            None => {
                let mut roads = Vec::new();
                for (k, r) in rows.iter().enumerate() {
                    let mut named = t.ground.strings.iter().filter(|s| s.name.eq_ignore_ascii_case(&r.name));
                    let s = named.next().ok_or_else(|| (Part::Roads, format!("roads row {}: the project has no string called {}", k + 1, r.name)))?;
                    if named.next().is_some() {
                        return Err((Part::Roads, format!("roads row {}: the project has more than one string called {}, so rename the road's", k + 1, r.name)));
                    }
                    roads.push(Road { name: s.name.clone(), points: s.points.clone(), closed: s.closed, limit: None, resistance: 0.0 });
                }
                let network = Network::new(roads).map_err(|e| (Part::Roads, e))?;
                let (blocks, dumps) = (Meets::new(&network, &t.ground.blocks), Meets::new(&network, &t.ground.dumps));
                Arc::new(Laid { ground: t.ground.clone(), names: called, network, blocks, dumps })
            }
        };
        let mut network = laid.network.clone();
        for (road, r) in network.roads.iter_mut().zip(&rows) {
            (road.limit, road.resistance) = (r.limit, r.resistance);
        }

        let mut changes: Vec<NaiveDate> = rows.iter().flat_map(|r| [r.from, r.to.map(|d| d + Duration::days(1))]).flatten().filter(|d| *d > start).collect();
        changes.push(start);
        changes.sort_unstable();
        changes.dedup();
        let (mut days, mut opens): (Vec<(NaiveDate, usize)>, Vec<Vec<bool>>) = (Vec::new(), Vec::new());
        for day in changes {
            let open: Vec<bool> = rows.iter().map(|r| r.on(day)).collect();
            let lot = opens.iter().position(|o| *o == open).unwrap_or_else(|| {
                opens.push(open);
                opens.len() - 1
            });
            days.push((day, lot));
        }
        let times = opens
            .iter()
            .map(|open| {
                let open = network.open(open);
                Arc::new(speeds.iter().map(|s| open.times(s)).collect())
            })
            .collect();
        Ok(Hauls { laid, rows, days, times, fleets: mine, speeds: Arc::new(speeds), climbs: None })
    }

    /// With the ways up the plan's rolling ramps.
    pub(crate) fn up_ramps(mut self, plan: &Plan) -> Hauls {
        self.climbs = Climbs::new(&plan.ramps, &self.laid.ground.blocks, &self.laid.network).map(Arc::new);
        self
    }

    /// The pits with a ramp before anything is dug, for the ways up out of them; none with no ramp.
    pub(crate) fn pits<'a>(&'a self, plan: &'a Plan) -> Option<PitsNow<'a>> {
        self.climbs.as_ref().map(|c| PitsNow::new(c, &self.speeds, plan))
    }

    /// The same with when a run finished each task, to be taken on to a moment of a run ([`PitsNow::on_to`]).
    pub(crate) fn pits_of_run<'a>(&'a self, plan: &'a Plan, finished: &[Option<f64>]) -> Option<PitsNow<'a>> {
        self.climbs.as_ref().map(|c| PitsNow::of_run(c, &self.speeds, plan, finished))
    }

    /// The ways up from a block for a fleet's trucks as its pit stands; none out of a pit with no ramp.
    pub(crate) fn up(&self, fleet: usize, block: usize, pits: &PitsNow<'_>) -> Option<Up> {
        pits.up(block, self.fleets[fleet]?.0)
    }

    /// The pits with a ramp whose top no road comes to, each by one of its pieces, and how many there are with one.
    pub(crate) fn ramps_met(&self, plan: &Plan) -> (Vec<usize>, usize) {
        let roads = self.climbs.as_ref().map_or(&[][..], |c| &c.roads);
        let far = roads.iter().zip(&plan.ramps.pits).filter(|(r, _)| r.is_empty()).map(|(_, strips)| strips[0][0].leaves[0] as usize);
        (far.collect(), roads.len())
    }

    /// Whether a fleet's cycles are worked out.
    pub fn works(&self, fleet: usize) -> bool {
        self.fleets[fleet].is_some()
    }

    fn times_on(&self, day: NaiveDate) -> &[Times] {
        let k = self.days.partition_point(|d| d.0 <= day);
        &self.times[self.days[k.max(1) - 1].1]
    }

    /// The whole cycle for a truck of a fleet from a block to a dump block on a day; none where no road open takes it there,
    /// or the fleet's aren't worked out.
    pub fn minutes(&self, fleet: usize, day: NaiveDate, block: usize, dump: usize, up: Option<&Up>) -> Option<f64> {
        self.from(fleet, day, block, up)?(dump)
    }

    /// As [`Hauls::minutes`] for one block with the ways `up` out of its pit, to be asked of many dump blocks. None where the fleet's aren't worked out.
    pub(crate) fn from<'a>(&'a self, fleet: usize, day: NaiveDate, block: usize, up: Option<&'a Up>) -> Option<impl Fn(usize) -> Option<f64> + 'a> {
        let (speeds, fixed, factor) = self.fleets[fleet]?;
        let times = &self.times_on(day)[speeds];
        let own = self.laid.blocks.of(block);
        // Asked of every dump open: where the ways up meet the roads is looked up once.
        let ups: Vec<(f64, &[Access])> = up.zip(self.climbs.as_ref()).map_or(Vec::new(), |(up, c)| up.iter().map(|x| (x.minutes, c.access(x))).collect());
        Some(move |dump: usize| {
            let to = self.laid.dumps.of(dump);
            let ways = ups.iter().filter_map(|(m, at)| Some(m + times.there_and_back(at, to)?));
            times.there_and_back(own, to).into_iter().chain(ways).min_by(f64::total_cmp).map(|t| cycle(t, fixed, factor))
        })
    }

    /// The least travelling minutes from a block to a dump block, and the way up out of its pit that takes; none for that
    /// where it goes along its own bench to a road at its level.
    fn best_way<'a>(&self, times: &Times, block: usize, dump: usize, up: Option<&'a Up>) -> Option<(f64, Option<&'a Exit>)> {
        let to = self.laid.dumps.of(dump);
        let own = times.there_and_back(self.laid.blocks.of(block), to).map(|m| (m, None));
        let Some((up, climbs)) = up.zip(self.climbs.as_ref()) else { return own };
        let ups = up.iter().filter_map(|x| Some((x.minutes + times.there_and_back(climbs.access(x), to)?, Some(x))));
        own.into_iter().chain(ups).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The way a truck of a fleet goes from a block to a dump block on a day, whose minutes are [`Hauls::minutes`] before the
    /// fleet's own; none where that's none.
    pub fn route(&self, fleet: usize, day: NaiveDate, block: usize, dump: usize, up: Option<&Up>) -> Option<Route> {
        let (speeds, ..) = self.fleets[fleet]?;
        let laid = &*self.laid;
        let open: Vec<bool> = self.rows.iter().map(|r| r.on(day)).collect();
        let (open, times) = (laid.network.open(&open), &self.times_on(day)[speeds]);
        let to = (laid.ground.dumps[dump]?, laid.dumps.of(dump));
        match self.best_way(times, block, dump, up)?.1 {
            None => open.route(times, (laid.ground.blocks[block]?, laid.blocks.of(block)), to),
            Some(x) => Some(x.before(open.route(times, (x.top(), self.climbs.as_ref()?.access(x)), to)?, &self.speeds[speeds])),
        }
    }

    /// A fleet's fixed minutes and the factor that sets its cycles to the site; none where its cycles aren't worked out.
    pub fn set_to(&self, fleet: usize) -> Option<(f64, f64)> {
        self.fleets[fleet].map(|(_, fixed, factor)| (fixed, factor))
    }

    /// How far a dump block's top is above a block's floor; none where either has no solid.
    pub fn climb(&self, block: usize, dump: usize) -> Option<f64> {
        Some(self.laid.ground.dumps.get(dump).copied()??[2] - self.laid.ground.blocks.get(block).copied()??[2])
    }

    /// What each row of the roads table is.
    pub fn roads(&self) -> Vec<RoadFacts> {
        let facts = self.laid.network.road_facts();
        let mut out: Vec<RoadFacts> = facts.into_iter().map(|(metres, steepest, meets)| RoadFacts { metres, steepest, meets: meets.into_iter().map(|r| self.rows[r].name.clone()).collect() }).collect();
        for (r, f) in out.iter_mut().enumerate() {
            // A road with a row for each time it's open meets itself at every turn.
            f.meets.retain(|m| !m.eq_ignore_ascii_case(&self.rows[r].name));
            f.meets.sort_unstable();
            f.meets.dedup();
        }
        out
    }

    /// The name of a road, as its row has it.
    pub fn road_name(&self, road: usize) -> &str {
        &self.rows[road].name
    }

    /// The cycle to the quickest of some dump blocks from anywhere, on a day: out of a pit with a ramp straight up at its
    /// grade, as nothing says yet what's standing.
    pub(crate) fn quickest<'a>(&'a self, fleet: usize, day: NaiveDate, dumps: &[u32], pits: Option<&'a PitsNow<'_>>) -> Option<impl Fn(usize) -> Option<f64> + 'a> {
        let (speeds, fixed, factor) = self.fleets[fleet]?;
        let quickest = self.times_on(day)[speeds].quickest(dumps.iter().map(|&d| self.laid.dumps.of(d as usize)));
        Some(move |block: usize| {
            let own = quickest.from(self.laid.blocks.of(block));
            let up = pits.zip(self.climbs.as_ref()).and_then(|(p, c)| p.lifted(block, speeds).iter().filter_map(|x| Some(x.minutes + quickest.from(c.access(x))?)).min_by(f64::total_cmp));
            own.into_iter().chain(up).min_by(f64::total_cmp).map(|t| cycle(t, fixed, factor))
        })
    }

    /// The days the roads open change after the first.
    pub fn changes(&self) -> impl Iterator<Item = NaiveDate> + '_ {
        self.days[1..].iter().map(|d| d.0)
    }

    /// Whether some road, on some day of the schedule, takes a load from each of these blocks to one of these dump blocks.
    pub(crate) fn reached(&self, blocks: &[usize], dumps: &[u32]) -> Vec<bool> {
        let mut out = vec![false; blocks.len()];
        for times in self.times.iter().filter_map(|t| t.first()) {
            let lots: std::collections::BTreeSet<usize> = dumps.iter().flat_map(|&d| self.laid.dumps.of(d as usize)).filter_map(|a| times.lot(a)).collect();
            for (o, &b) in out.iter_mut().zip(blocks) {
                let up = self.climbs.as_ref().filter(|_| self.laid.ground.blocks[b].is_some()).and_then(|c| Some(&c.roads[c.pit_of(b)?]));
                let on = |l: Option<usize>| l.is_some_and(|l| lots.contains(&l));
                *o = *o || self.laid.blocks.of(b).iter().any(|a| on(times.lot(a))) || up.is_some_and(|r| r.iter().any(|&r| on(times.road_lot(r as usize))));
            }
        }
        out
    }

    /// Whether any road comes to a dump block's level on some day.
    pub fn meets_dump(&self, dump: usize) -> bool {
        self.times.iter().filter_map(|t| t.first()).any(|t| self.laid.dumps.of(dump).iter().any(|a| t.lot(a).is_some()))
    }

    /// Of some rows of the scheduled table and all of the dumps', how many have no solid to say where they are.
    pub(crate) fn unplaced(&self, blocks: &[usize]) -> (usize, usize) {
        let g = &self.laid.ground;
        (blocks.iter().filter(|&&b| g.blocks[b].is_none()).count(), g.dumps.iter().filter(|d| d.is_none()).count())
    }

    /// The roads in a sentence or two: how many and how long, when they change, and any that don't join the rest on the first day.
    pub(crate) fn said(&self) -> String {
        let roads = road_count(&self.rows);
        let metres = self.laid.network.metres();
        let long = if metres < 1000.0 { format!("{metres:.0} m") } else { format!("{:.1} km", metres / 1000.0) };
        let mut out = format!("{roads} road{}, {long}.", if roads == 1 { "" } else { "s" });
        if self.days.len() > 1 {
            let n = self.days.len() - 1;
            out += &format!(" What's open changes on {n} day{}, first {}.", if n == 1 { "" } else { "s" }, self.days[1].0);
        }
        let first = &self.times[self.days[0].1][0];
        let mut lots: std::collections::BTreeMap<usize, Vec<&str>> = std::collections::BTreeMap::new();
        for (r, row) in self.rows.iter().enumerate() {
            if let Some(l) = first.road_lot(r) {
                lots.entry(l).or_default().push(&row.name);
            }
        }
        let first_open: usize = lots.values().map(Vec::len).sum();
        match lots.len() {
            0 => out += " None is open on the first day.",
            1 if roads > 1 && first_open == self.rows.len() => out += " They all join.",
            1 => {}
            n => out += &format!(" On the first day they're {n} lots that don't join: {}.", lots.values().take(6).map(|v| if v.len() > 4 { format!("{} and {} more", v[..3].join(", "), v.len() - 3) } else { v.join(", ") }).collect::<Vec<_>>().join("; ")),
        }
        out
    }
}

fn road_count(rows: &[RoadRow]) -> usize {
    (0..rows.len()).filter(|&k| !rows[..k].iter().any(|r| r.name.eq_ignore_ascii_case(&rows[k].name))).count()
}
