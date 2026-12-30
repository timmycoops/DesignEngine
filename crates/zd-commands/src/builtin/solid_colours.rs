//! What every solid is painted and the legends that say why (decision 0140): the project's colouring worked out over the
//! values [`super::solid_values`] reads. A field has one legend however many layers and places it's read from.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use zd_core::{Body, ColourBy, ColourRule, Colours, DateStep, FieldLegend, LayerId, MOST_WORD_COLOURS, Material, NO_VALUE, ObjectId, Project, ReadAs, Rgb, RowKey, RunField, band_of, round_cuts, word_colour};

use super::schedule_held::SetupCache;
use super::solid_values::{NONE, RATIO_LEFT, SolidValues, Solids, Values};

/// A date's bands are the shortest that give this many or fewer.
const MOST_DATE_BANDS: usize = 24;

/// Words past this many keep no colour of their own: block names, a colour each only while they're on show.
const MOST_SETTLED: usize = 200;

/// What's beside a legend's numbers and isn't one, unless a planner picks another: dark, where no value is light.
const NOT_A_NUMBER: Rgb = [0x5b, 0x64, 0x72];

/// How a legend's rows run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LegendKind {
    Words,
    Numbers,
    Dates,
    /// The solids in their layer's colour.
    Own,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LegendRow {
    pub key: RowKey,
    pub label: String,
    /// None, the layer's own.
    pub colour: Option<Rgb>,
    /// The solids on show on it, or that would be were the row not hidden; their volume of record, and their tonnes where
    /// the field has tonnes beside it.
    pub solids: usize,
    pub bcm: f64,
    pub tonnes: Option<f64>,
    pub hidden: bool,
}

/// A field's legend over what's coloured by it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LegendView {
    pub field: String,
    pub unit: String,
    pub kind: LegendKind,
    /// A number's cut-offs, and whether a planner typed them.
    pub cuts: Vec<f64>,
    pub typed: bool,
    pub dates: Option<DateStep>,
    pub rows: Vec<LegendRow>,
    /// Whether its values are whole numbers that read as names or as numbers, whichever a planner says.
    pub either: bool,
    /// Whether its rows run along its ramp: numbers, dates and words in an order, such as periods.
    pub along: bool,
    /// Whether it's added up over each block, where every line it's for is a table's number that can be.
    pub by_block: Option<bool>,
    /// The lines of the colouring it's for, by their place.
    pub rules: Vec<u32>,
    /// A number's spread, for its cut-offs to be dragged on.
    pub chart: Option<LegendChart>,
}

/// How much is at each value of a field: the tonnes on show where the field has them beside it, else the BCM, in even steps
/// from the lowest value to the highest.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LegendChart {
    pub low: f64,
    pub high: f64,
    pub bars: Vec<f64>,
    pub tonnes: bool,
}

/// How many steps a chart has.
const CHART_BARS: usize = 48;

/// The colours words were given this time, for the project to keep: by field.
pub type Settled = Vec<(String, Vec<(String, Rgb)>)>;

/// Every solid's colour.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SolidColours {
    pub ids: Vec<ObjectId>,
    /// Each solid's legend and its row there.
    pub legend: Vec<u32>,
    pub row: Vec<u32>,
    pub legends: Vec<LegendView>,
    /// What to know of them: a field gone, a run that's old.
    pub said: Vec<String>,
    #[serde(skip)]
    pub settled: Settled,
}

/// Every solid's colour as the project is coloured now.
pub fn solid_colours(held: &SetupCache, project: &Project) -> SolidColours {
    worked_out(held, project, &project.display().colours)
}

/// Every solid's colour as a saved look has it, whatever is on show now: the project's legends, the look's lines and hidden rows.
pub fn colours_of_look(held: &SetupCache, project: &Project, name: &str) -> Result<SolidColours, String> {
    let look = project.colour_look(name)?;
    Ok(worked_out(held, project, &Colours { rules: look.rules, hidden: look.hidden, ..project.display().colours.clone() }))
}

/// Names to colour as the solids that have them are: the diggers of a run, the strips along a Gantt.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NamesAsked {
    /// The field whose legend they're on, the last part of a column's name.
    pub field: String,
    /// In the order they're listed; a new one takes the next colour.
    pub words: Vec<String>,
}

/// Each name's colour from its field's legend, read as a solid's value is, and the new ones for the project to keep. A blank is
/// the legend's no value.
pub fn name_colours(colours: &Colours, asked: &[NamesAsked]) -> (Vec<Vec<Rgb>>, Settled) {
    let mut settled: Settled = Vec::new();
    let mut legends: HashMap<String, Colours> = HashMap::new();
    let each = asked
        .iter()
        .map(|a| {
            let field = a.field.trim();
            // A field asked for twice has its first names' colours by the second.
            let mine = legends.entry(field.to_lowercase()).or_insert_with(|| Colours { legends: vec![colours.legend(field).cloned().unwrap_or_else(|| FieldLegend::new(field))], ..Colours::default() });
            let n = a.words.len();
            let shown = Shown { field: field.to_string(), unit: String::new(), parts: vec![(SolidValues::of_names(field, &a.words), (0..n as u32).collect())], rules: Vec::new() };
            let (mut legend, mut row) = (vec![0; n], vec![0; n]);
            let (_, rows, new) = legend_of(shown, mine, 0, &mut legend, &mut row);
            if !new.is_empty() {
                mine.legends[0].words.extend(new.iter().cloned());
                settled.push((mine.legends[0].field.clone(), new));
            }
            row.iter().map(|r| rows[*r as usize].colour.unwrap_or(NO_VALUE)).collect()
        })
        .collect();
    (each, settled)
}

/// The solids on the legends' hidden rows.
pub fn solids_on_hidden_rows(c: &SolidColours) -> HashSet<ObjectId> {
    let hidden: Vec<Vec<bool>> = c.legends.iter().map(|l| l.rows.iter().map(|r| r.hidden).collect()).collect();
    (0..c.ids.len()).filter(|&k| hidden[c.legend[k] as usize][c.row[k] as usize]).map(|k| c.ids[k]).collect()
}

/// The rule nearest a solid, by its layer and material: the deepest layer named over it, then one that names its material.
fn nearest(project: &Project, rules: &[ColourRule], layer: LayerId, material: Option<Material>) -> Option<usize> {
    let name = &project.layer(layer)?.name;
    let depth = |r: &ColourRule| -> Option<usize> {
        let Some(on) = r.on else { return Some(0) };
        let over = &project.layer(on)?.name;
        (over == name || name.strip_prefix(over.as_str()).is_some_and(|rest| rest.starts_with('\\'))).then_some(over.len() + 1)
    };
    let fits = |r: &ColourRule| r.material.is_none() || r.material == material;
    (0..rules.len()).filter(|&k| fits(&rules[k])).filter_map(|k| Some(((depth(&rules[k])?, rules[k].material.is_some()), k))).max().map(|(_, k)| k)
}

/// One field's readings, each with the solids it's for.
struct Shown {
    field: String,
    unit: String,
    parts: Vec<(SolidValues, Vec<u32>)>,
    rules: Vec<u32>,
}

fn worked_out(held: &SetupCache, project: &Project, colours: &Colours) -> SolidColours {
    let solids = Solids::new(held, project);
    let n = solids.of.len();
    let mut out = SolidColours { ids: solids.of.iter().map(|o| o.id).collect(), legend: vec![0; n], row: vec![0; n], ..SolidColours::default() };

    // Which rule each solid is on, then the solids of each thing read: two layers by one field are one reading.
    let mut rule_at: HashMap<(LayerId, Option<Material>), Option<usize>> = HashMap::new();
    let mut on: Vec<(Option<&ColourBy>, Vec<u32>, Vec<u32>)> = vec![(None, Vec::new(), Vec::new())];
    for (k, o) in solids.of.iter().enumerate() {
        let rule = *rule_at.entry((o.layer, solids.is.material[k])).or_insert_with(|| nearest(project, &colours.rules, o.layer, solids.is.material[k]));
        let by = rule.and_then(|r| colours.rules[r].by.as_ref());
        let at = on.iter().position(|(b, _, _)| *b == by).unwrap_or_else(|| {
            on.push((by, Vec::new(), Vec::new()));
            on.len() - 1
        });
        on[at].1.push(k as u32);
        if let Some(r) = rule.map(|r| r as u32).filter(|r| !on[at].2.contains(r)) {
            on[at].2.push(r);
        }
    }
    let (_, own, own_rules) = on.remove(0);

    let mut shown: Vec<Shown> = Vec::new();
    for (by, mine, rules) in on {
        let by = by.expect("the solids with none are first");
        // What can't be read is no value, and said: its solids are still counted.
        let read = solids.values(by).unwrap_or_else(|e| {
            let field = match by {
                ColourBy::Solid { name } | ColourBy::Grouping { name, .. } => name.clone(),
                ColourBy::Field { column, .. } => column.rsplit('\\').next().unwrap_or(column).to_string(),
                // Its legend is where another date is typed.
                ColourBy::Run { what: RunField::RatioLeft, .. } => RATIO_LEFT.to_string(),
                ColourBy::Run { .. } => "The last run".to_string(),
            };
            SolidValues { field, unit: String::new(), values: Values::Numbers(vec![f64::NAN; n]), tonnes: None, endless: None, said: vec![e] }
        });
        for said in &read.said {
            if !out.said.contains(said) {
                out.said.push(said.clone());
            }
        }
        match shown.iter_mut().find(|s| s.field.eq_ignore_ascii_case(&read.field)) {
            Some(s) => {
                s.parts.push((read, mine));
                s.rules.extend(rules);
            }
            None => shown.push(Shown { field: read.field.clone(), unit: read.unit.clone(), parts: vec![(read, mine)], rules }),
        }
    }
    let on_show: Vec<bool> = solids.of.iter().map(|o| project.is_shown_but_for_legends(o)).collect();

    for s in shown {
        let l = out.legends.len();
        let (legend, rows, settled) = legend_of(s, colours, l, &mut out.legend, &mut out.row);
        let chart = chart_of(&legend, &solids.is.volume, &on_show);
        let by_block = if legend.view.kind == LegendKind::Numbers { by_block(project, colours, &legend.view.rules) } else { None };
        out.legends.push(LegendView { rows, chart, by_block, ..legend.view });
        if !settled.is_empty() {
            out.settled.push((out.legends[l].field.clone(), settled));
        }
        for (k, t) in legend.tonnes {
            if on_show[k as usize] {
                *out.legends[l].rows[out.row[k as usize] as usize].tonnes.get_or_insert(0.0) += t;
            }
        }
    }
    if !own.is_empty() {
        let l = out.legends.len() as u32;
        let place = |m: Option<Material>| match m { Some(Material::Coal) => 0, Some(Material::Waste) => 1, None => 2 };
        let met: Vec<usize> = (0..3).filter(|p| own.iter().any(|k| place(solids.is.material[*k as usize]) == *p)).collect();
        let row = |p: &usize| {
            let word = ["Coal", "Waste", "Other"][*p];
            blank_row(RowKey::Word(word.into()), if met.len() == 1 && *p == 2 { "Its layer's colour".into() } else { word.into() }, None)
        };
        out.legends.push(LegendView { field: String::new(), unit: String::new(), kind: LegendKind::Own, cuts: Vec::new(), typed: false, dates: None, either: false, along: false, by_block: None, rows: met.iter().map(row).collect(), rules: own_rules, chart: None });
        for k in own {
            let p = place(solids.is.material[k as usize]);
            (out.legend[k as usize], out.row[k as usize]) = (l, met.iter().position(|m| *m == p).expect("met") as u32);
        }
    }

    for k in (0..n).filter(|&k| on_show[k]) {
        let row = &mut out.legends[out.legend[k] as usize].rows[out.row[k] as usize];
        row.solids += 1;
        row.bcm += solids.is.volume[k];
    }
    for l in &mut out.legends {
        for r in &mut l.rows {
            r.hidden = colours.is_hidden(&l.field, &r.key);
        }
    }
    out
}

/// Whether these lines are added up over each block; none where one of them can't be.
fn by_block(project: &Project, colours: &Colours, rules: &[u32]) -> Option<bool> {
    let each: Option<Vec<bool>> = rules
        .iter()
        .map(|r| match colours.rules[*r as usize].by.as_ref()? {
            ColourBy::Field { table, column, block } => match &project.object(*table)?.body {
                Body::Table(t) => t.column(column)?.rule.is_some().then_some(*block),
                _ => None,
            },
            _ => None,
        })
        .collect();
    each.map(|e| e.iter().all(|b| *b))
}

fn blank_row(key: RowKey, label: String, colour: Option<Rgb>) -> LegendRow {
    LegendRow { key, label, colour, solids: 0, bcm: 0.0, tonnes: None, hidden: false }
}

/// A legend begun: its view with no rows yet, each solid's tonnes, and each one's number where they're numbers.
struct Begun {
    view: LegendView,
    tonnes: Vec<(u32, f64)>,
    numbers: Vec<(u32, f64)>,
}

/// A number's spread; none where every solid has the same.
fn chart_of(l: &Begun, volume: &[f64], on_show: &[bool]) -> Option<LegendChart> {
    let (low, high) = l.numbers.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (_, x)| (a.min(*x), b.max(*x)));
    if low >= high {
        return None;
    }
    let mut chart = LegendChart { low, high, bars: vec![0.0; CHART_BARS], tonnes: !l.tonnes.is_empty() };
    let tonnes: HashMap<u32, f64> = l.tonnes.iter().copied().collect();
    for (k, x) in l.numbers.iter().filter(|(k, _)| on_show[*k as usize]) {
        let bar = (((x - low) / (high - low) * CHART_BARS as f64) as usize).min(CHART_BARS - 1);
        chart.bars[bar] += if chart.tonnes { tonnes.get(k).copied().unwrap_or(0.0) } else { volume[*k as usize] };
    }
    Some(chart)
}

/// One field's rows, each of its solids put on one.
fn legend_of(s: Shown, colours: &Colours, l: usize, legend_at: &mut [u32], row_at: &mut [u32]) -> (Begun, Vec<LegendRow>, Vec<(String, Rgb)>) {
    let blank = FieldLegend::new(&s.field);
    let chosen = colours.legend(&s.field).unwrap_or(&blank);
    let no_value = blank_row(RowKey::NoValue, "No value".into(), Some(chosen.no_value.unwrap_or(NO_VALUE)));
    let tonnes: Vec<(u32, f64)> = s.parts.iter().filter_map(|(v, mine)| Some((v.tonnes.as_ref()?, mine))).flat_map(|(t, mine)| mine.iter().filter(|k| t[**k as usize].is_finite()).map(|k| (*k, t[*k as usize])).collect::<Vec<_>>()).collect();

    // Two readings of one field that come two ways, a word on one layer and a number on another, are both words.
    let given = s.parts;
    let has_words = given.iter().any(|(v, _)| matches!(v.values, Values::Words { .. }));
    let kinds = given.iter().any(|(v, _)| matches!(&v.values, Values::Numbers(n) if n.iter().any(|x| x.is_finite()))) && given.iter().any(|(v, _)| matches!(v.values, Values::Days(_)));
    // Whole numbers that read as names are numbers after all beside others that aren't whole, or where cut-offs are typed.
    let names_only = |v: &Values| matches!(v, Values::Words { words, along: false, .. } if words.iter().all(|w| w.parse::<f64>().is_ok()));
    let numbers = |v: &Values| matches!(v, Values::Numbers(n) if n.iter().any(|x| x.is_finite()));
    let either = given.iter().all(|(v, _)| names_only(&v.values) || numbers(&v.values));
    let as_numbers = || given.iter().all(|(v, _)| names_only(&v.values) || matches!(v.values, Values::Numbers(_))) && (!chosen.cuts.is_empty() || given.iter().any(|(v, _)| numbers(&v.values)));
    let how = chosen.read_as.or_else(|| as_numbers().then_some(ReadAs::Numbers)).or_else(|| (has_words || kinds).then_some(ReadAs::Words));
    let endless = given.iter().find_map(|(v, _)| v.endless);
    let parts: Vec<(Values, Vec<u32>)> = given.into_iter().map(|(v, mine)| (if let Some(how) = how { v.read_as(how) } else { v.values }, mine)).collect();
    let has_words = parts.iter().any(|(v, _)| matches!(v, Values::Words { .. }));

    let mut view = LegendView { field: chosen.field.clone(), unit: s.unit, kind: LegendKind::Words, cuts: Vec::new(), typed: false, dates: None, either, along: true, by_block: None, rows: Vec::new(), rules: s.rules, chart: None };
    let mut each: Vec<(u32, f64)> = Vec::new();
    let mut rows: Vec<LegendRow> = Vec::new();
    let mut settled = Vec::new();
    let mut put = |k: u32, row: Option<usize>, last: usize| {
        (legend_at[k as usize], row_at[k as usize]) = (l as u32, row.unwrap_or(last) as u32);
    };
    if has_words {
        // Every reading's words as one list: the first's order, and any more in after them.
        let mut place: HashMap<String, usize> = HashMap::new();
        let mut words: Vec<(String, Option<Rgb>)> = Vec::new();
        let mut along = false;
        let mut taken: Vec<Vec<usize>> = Vec::new();
        for (v, mine) in &parts {
            let Values::Words { words: w, at, along: a, own } = v else {
                taken.push(Vec::new());
                continue;
            };
            along |= a;
            // Only the words its own solids have: another layer's strips aren't this one's.
            let mut there = vec![false; w.len()];
            mine.iter().filter(|k| at[**k as usize] != NONE).for_each(|k| there[at[*k as usize] as usize] = true);
            taken.push((0..w.len()).map(|k| {
                if !there[k] {
                    return usize::MAX;
                }
                *place.entry(w[k].to_lowercase()).or_insert_with(|| {
                    words.push((w[k].clone(), own[k]));
                    words.len() - 1
                })
            }).collect());
        }
        let count = words.len();
        view.along = along;
        let colours = word_colours(&words, chosen, along, &mut settled);
        rows.extend(words.into_iter().zip(colours).map(|((w, _), c)| blank_row(RowKey::Word(w.clone()), w, Some(c))));
        for ((v, mine), taken) in parts.iter().zip(&taken) {
            let Values::Words { at, .. } = v else {
                mine.iter().for_each(|k| put(*k, None, count));
                continue;
            };
            mine.iter().for_each(|k| put(*k, taken.get(at[*k as usize] as usize).copied(), count));
        }
    } else if parts.iter().any(|(v, _)| matches!(v, Values::Days(_))) {
        view.kind = LegendKind::Dates;
        let days = |v: &Values, k: u32| if let Values::Days(d) = v { d[k as usize] } else { None };
        let every = || parts.iter().flat_map(|(v, mine)| mine.iter().filter_map(|k| days(v, *k)));
        if let (Some(first), Some(last)) = (every().min(), every().max()) {
            let bands = |step: DateStep| (band_no(last, step) - band_no(first, step) + 1) as usize;
            let step = chosen.dates.unwrap_or_else(|| DateStep::ALL.into_iter().find(|s| bands(*s) <= MOST_DATE_BANDS).unwrap_or(DateStep::Year));
            let (from, count) = (band_no(first, step), bands(step));
            view.dates = Some(step);
            for k in 0..count {
                let label = band_label(from + k as i32, step);
                let colour = chosen.word(&label).unwrap_or_else(|| chosen.ramp.band(k, count, chosen.reversed));
                rows.push(blank_row(RowKey::Word(label.clone()), label, Some(colour)));
            }
            for (v, mine) in &parts {
                mine.iter().for_each(|k| put(*k, days(v, *k).map(|d| (band_no(d, step) - from) as usize), count));
            }
        } else {
            parts.iter().flat_map(|(_, mine)| mine).for_each(|k| put(*k, None, 0));
        }
    } else {
        view.kind = LegendKind::Numbers;
        let number = |v: &Values, k: u32| if let Values::Numbers(n) = v { n[k as usize] } else { f64::NAN };
        let (low, high) = parts.iter().flat_map(|(v, mine)| mine.iter().map(|k| number(v, *k))).filter(|x| x.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        view.typed = !chosen.cuts.is_empty();
        view.cuts = if view.typed { chosen.cuts.clone() } else { round_cuts(low, high) };
        let any = low <= high;
        let count = if any || view.typed { view.cuts.len() + 1 } else { 0 };
        for k in 0..count {
            let colour = chosen.bands.get(&(k as u32)).copied().unwrap_or_else(|| chosen.ramp.band(k, count, chosen.reversed));
            let key = if k == 0 { RowKey::Under } else { RowKey::From(view.cuts[k - 1]) };
            rows.push(blank_row(key, number_label(&view.cuts, k, low), Some(colour)));
        }
        // Waste over no coal is on a row after the bands.
        let beside = endless.filter(|_| parts.iter().any(|(v, mine)| mine.iter().any(|k| number(v, *k).is_infinite())));
        if let Some(word) = beside {
            rows.push(blank_row(RowKey::Word(word.into()), word.into(), Some(chosen.word(word).unwrap_or(NOT_A_NUMBER))));
        }
        let none = rows.len();
        for (v, mine) in &parts {
            mine.iter().for_each(|k| {
                let x = number(v, *k);
                if x.is_finite() {
                    each.push((*k, x));
                }
                put(*k, if x.is_finite() { Some(band_of(x, &view.cuts)) } else { beside.filter(|_| x.is_infinite()).map(|_| count) }, none);
            });
        }
    }
    rows.push(no_value);
    (Begun { view, tonnes, numbers: each }, rows, settled)
}

/// Each word's colour: a planner's or the one it was first given, its own (Dug), its place along the ramp, else the next
/// that no word there has. The new ones are settled, so a word met later never changes one that's there.
fn word_colours(words: &[(String, Option<Rgb>)], chosen: &FieldLegend, along: bool, settled: &mut Vec<(String, Rgb)>) -> Vec<Rgb> {
    let kept: HashMap<String, Rgb> = chosen.words.iter().map(|(w, c)| (w.to_lowercase(), *c)).collect();
    let mut used: BTreeMap<Rgb, usize> = BTreeMap::new();
    chosen.words.values().for_each(|c| *used.entry(*c).or_default() += 1);
    let mut next = 0;
    words
        .iter()
        .enumerate()
        .map(|(k, (w, own))| {
            if let Some(c) = kept.get(&w.to_lowercase()).copied().or(*own) {
                return c;
            }
            if along {
                return chosen.ramp.band(k, words.len(), chosen.reversed);
            }
            // The least used from here on, so past the last colour they start again evenly.
            let least = (0..MOST_WORD_COLOURS).map(|k| used.get(&word_colour(k)).copied().unwrap_or(0)).min().unwrap_or(0);
            while used.get(&word_colour(next)).copied().unwrap_or(0) > least {
                next = (next + 1) % MOST_WORD_COLOURS;
            }
            let c = word_colour(next);
            *used.entry(c).or_default() += 1;
            if kept.len() + settled.len() < MOST_SETTLED {
                settled.push((w.clone(), c));
            }
            c
        })
        .collect()
}

/// A date's band, counted from year 0.
fn band_no(d: NaiveDate, step: DateStep) -> i32 {
    (d.year() * 12 + d.month0() as i32).div_euclid(step.months() as i32)
}

fn band_label(n: i32, step: DateStep) -> String {
    let (each, first) = (12 / step.months() as i32, n * step.months() as i32);
    let year = first.div_euclid(12);
    match step {
        DateStep::Month => format!("{year}-{:02}", first.rem_euclid(12) + 1),
        DateStep::Quarter => format!("{year} Q{}", n.rem_euclid(each) + 1),
        DateStep::HalfYear => format!("{year} H{}", n.rem_euclid(each) + 1),
        DateStep::Year => year.to_string(),
    }
}

/// A band in words: `Under 10`, `10 to 12`, `12 and over`; with nothing to cut, the value they all have.
fn number_label(cuts: &[f64], band: usize, low: f64) -> String {
    match (band.checked_sub(1).map(|k| cuts[k]), cuts.get(band)) {
        (None, None) => format!("{low}"),
        (None, Some(to)) => format!("Under {to}"),
        (Some(from), Some(to)) => format!("{from} to {to}"),
        (Some(from), None) => format!("{from} and over"),
    }
}
