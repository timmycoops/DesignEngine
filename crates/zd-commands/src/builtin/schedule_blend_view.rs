//! What the Blend page shows (decision 0135, CB2): a scenario's blend read back from the tables it wrote, a period at a
//! time, and one source's coal by density. Only sums and words from those tables: nothing is worked out again here.

use serde::Serialize;
use zd_core::{ColumnValues, ObjectId, Project, Table};
use zd_sched::blend_inputs::approximate;

use super::schedule_blend::{BlendState, blend_tables, schedule_blend_state};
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
}

/// What a spec came to in a period.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendMet {
    pub came_to: Option<f64>,
    /// Tonnes easing it by one adds; none where nothing was made.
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
    pub clean: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlendPeriod {
    pub label: String,
    pub made: Vec<BlendMade>,
    pub coal: Vec<BlendCoal>,
}

/// A scenario's blend: its state, and with it what it came to.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BlendView {
    pub state: BlendState,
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
    let tables = blend_tables(project, id);
    let of = |what: &str| tables.iter().find(|t| t.0 == what).map(|t| Read(t.1));
    // One written by an older build is blended again before it's shown.
    let (Some(p), Some(s), Some(c), Some(f)) = (of("blend products"), of("blend specs"), of("blend coal"), of("blend fractions")) else {
        return Ok(BlendView { state: BlendState { blended: false, ..state }, ..BlendView::default() });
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
        })
        .collect::<Vec<_>>();

    let labels = once(&period);
    let mut periods: Vec<BlendPeriod> = labels.iter().map(|l| BlendPeriod { label: l.clone(), made: Vec::new(), coal: Vec::new() }).collect();
    let place = |l: &String| labels.iter().position(|x| x == l);
    let by_quality = |t: &Read<'_>, prefix: &str| -> Vec<Vec<Option<f64>>> { qualities.iter().map(|q| t.numbers(&format!("{prefix}{q}"))).collect() };
    let at = |columns: &[Vec<Option<f64>>], r: usize| columns.iter().map(|c| c[r]).collect::<Vec<_>>();
    let (tonnes, made_q, densest, costs, why) = (p.tonnes("Tonnes"), by_quality(&p, ""), p.numbers("Densest cut used"), p.tonnes("Highest cut costs"), words(p.0, "Why"));
    for r in 0..period.len() {
        let Some(k) = place(&period[r]) else { continue };
        periods[k].made.push(BlendMade { tonnes: tonnes[r], qualities: at(&made_q, r), densest: densest[r], cut_costs: costs[r], why: why[r].clone(), specs: Vec::new() });
    }
    for r in 0..s_period.len() {
        let (Some(k), Some(p)) = (place(&s_period[r]), names.iter().position(|n| *n == s_product[r])) else { continue };
        periods[k].made[p].specs.push(BlendMet { came_to: came_to[r], worth: worth[r], unmet: said[r].starts_with("no coal meets") });
    }
    let (c_period, source) = (words(c.0, "Period"), words(c.0, "Source"));
    let (fed, stone, fallback, rejects, left) = (c.tonnes("Tonnes"), c.tonnes("Stone"), c.tonnes("On a default curve"), c.tonnes("Rejects"), c.tonnes("Not placed"));
    let (raw, reserves, clean) = (by_quality(&c, "Raw "), by_quality(&c, "Reserves "), c.numbers("Reserves clean coal"));
    let into: Vec<Vec<f64>> = names.iter().map(|n| c.tonnes(&format!("Into {n}"))).collect();
    for r in 0..c_period.len() {
        let Some(k) = place(&c_period[r]) else { continue };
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
            clean: clean[r],
        });
    }
    let qualities = qualities.into_iter().map(|name| BlendQuality { approximate: approximate(&name), name }).collect();
    Ok(BlendView { state, qualities, products, periods })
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
