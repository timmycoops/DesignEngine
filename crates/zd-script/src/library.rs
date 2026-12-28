//! The library a formula calls (decision 0077): the arithmetic every reserves dataflow needs, written once in Rust and
//! tested here, so a script says `in_situ_rd(unit.rd, unit.mad, unit.mis)` rather than retyping Preston and Sanders.
//! Moistures are percentages, as the fields hold them.

use starlark::environment::GlobalsBuilder;
use starlark::values::float::UnpackFloat;
use starlark::values::list::UnpackList;
use starlark::values::none::NoneOr;

/// In situ density from an air-dried RD and the air-dried and in situ moistures (%), by Preston and Sanders (1993):
/// RD × (100 − Mad) ÷ (100 + RD × (Mis − Mad) − Mis).
pub fn in_situ_rd(rd: f64, mad: f64, mis: f64) -> f64 {
    rd * (100.0 - mad) / (100.0 + rd * (mis - mad) - mis)
}

/// The air-dried RD back from an in situ density: Preston and Sanders with the moistures swapped.
pub fn air_dried_rd(rd_is: f64, mad: f64, mis: f64) -> f64 {
    in_situ_rd(rd_is, mis, mad)
}

/// What a quality or tonnage on one moisture basis is multiplied by to put it on another: (100 − to) ÷ (100 − from).
/// Air dried to in situ is `moisture_factor(mad, mis)`.
pub fn moisture_factor(from: f64, to: f64) -> f64 {
    (100.0 - to) / (100.0 - from)
}

/// A value on one moisture basis put on another.
pub fn to_basis(value: f64, from: f64, to: f64) -> f64 {
    value * moisture_factor(from, to)
}

/// An average weighted by the weights given (a composite by thickness, mass or mass × yield); none where the weights add
/// to nothing.
pub fn weighted(values: &[f64], weights: &[f64]) -> Option<f64> {
    let total: f64 = weights.iter().sum();
    if values.len() != weights.len() || total == 0.0 {
        return None;
    }
    Some(values.iter().zip(weights).map(|(v, w)| v * w).sum::<f64>() / total)
}

/// What floats at a cut, from fractions of these tonnes and densities (Tromp's partition curve): of a fraction at density d,
/// 1 ÷ (1 + 3^((d − cut) ÷ Ep)), so half at the cut, three quarters an Ep lighter and a quarter an Ep heavier. An Ep of 0
/// is a perfect cut: all of what's at the cut or lighter. Gives the tonnes, and their average of `values` by those tonnes,
/// none where nothing floats.
pub fn floats_at(tonnes: &[f64], values: &[f64], densities: &[f64], cut: f64, ep: f64) -> (f64, Option<f64>) {
    let (mut floats, mut held) = (0.0, 0.0);
    for ((t, v), d) in tonnes.iter().zip(values).zip(densities) {
        let part = if ep > 0.0 {
            1.0 / (1.0 + (3f64.ln() * (d - cut) / ep).clamp(-700.0, 700.0).exp())
        } else if *d <= cut {
            1.0
        } else {
            0.0
        };
        floats += t * part;
        held += t * part * v;
    }
    (floats, (floats > 0.0).then_some(held / floats))
}

/// The tonnes within `within` of a cut: near-gravity coal, which a small change in the cut moves.
pub fn near_cut(tonnes: &[f64], densities: &[f64], cut: f64, within: f64) -> f64 {
    // A fraction right at the edge is in, whichever way its density rounds.
    tonnes.iter().zip(densities).filter(|(_, d)| (*d - cut).abs() <= within + 1e-9).map(|(t, _)| t).sum()
}

fn numbers(items: UnpackList<UnpackFloat>) -> Vec<f64> {
    items.items.iter().map(|x| x.0).collect()
}

/// The library as Starlark sees it, with the few maths functions Starlark leaves out.
#[starlark::starlark_module]
pub(crate) fn library(builder: &mut GlobalsBuilder) {
    /// In situ density from an air-dried RD, Mad and Mis (%), by Preston and Sanders.
    fn in_situ_rd(rd: UnpackFloat, mad: UnpackFloat, mis: UnpackFloat) -> anyhow::Result<f64> {
        Ok(crate::library::in_situ_rd(rd.0, mad.0, mis.0))
    }

    /// The air-dried RD back from an in situ density, Mad and Mis (%).
    fn air_dried_rd(rd_is: UnpackFloat, mad: UnpackFloat, mis: UnpackFloat) -> anyhow::Result<f64> {
        Ok(crate::library::air_dried_rd(rd_is.0, mad.0, mis.0))
    }

    /// (100 − to) ÷ (100 − from): a moisture basis to another.
    fn moisture_factor(from: UnpackFloat, to: UnpackFloat) -> anyhow::Result<f64> {
        Ok(crate::library::moisture_factor(from.0, to.0))
    }

    /// A value on the `from` moisture basis put on the `to` basis.
    fn to_basis(value: UnpackFloat, from: UnpackFloat, to: UnpackFloat) -> anyhow::Result<f64> {
        Ok(crate::library::to_basis(value.0, from.0, to.0))
    }

    /// An average weighted by `weights`; None where they add to nothing.
    fn weighted(values: UnpackList<UnpackFloat>, weights: UnpackList<UnpackFloat>) -> anyhow::Result<NoneOr<f64>> {
        let v: Vec<f64> = values.items.iter().map(|x| x.0).collect();
        let w: Vec<f64> = weights.items.iter().map(|x| x.0).collect();
        if v.len() != w.len() {
            anyhow::bail!("weighted: {} values but {} weights", v.len(), w.len());
        }
        Ok(match crate::library::weighted(&v, &w) {
            Some(x) => NoneOr::Other(x),
            None => NoneOr::None,
        })
    }

    /// The size of a number, never negative.
    fn abs(x: UnpackFloat) -> anyhow::Result<f64> {
        Ok(x.0.abs())
    }

    /// A number rounded to `digits` decimals (none: to a whole number).
    fn round(x: UnpackFloat, #[starlark(default = 0)] digits: i32) -> anyhow::Result<f64> {
        let scale = 10f64.powi(digits);
        Ok((x.0 * scale).round() / scale)
    }

    /// A number in words to so many decimals, `fixed(16.3245, 2)` is "16.32" and `fixed(15, 2)` "15.00": for what a step
    /// says (decision 0115), as Starlark's `%` has no `%.2f`.
    fn fixed(x: UnpackFloat, #[starlark(default = 0)] places: i32) -> anyhow::Result<String> {
        if !(0..=12).contains(&places) {
            anyhow::bail!("fixed takes 0 to 12 places, not {places}");
        }
        Ok(format!("{:.*}", places as usize, x.0))
    }

    /// e to the power x: what a plant's partition curve is written with.
    fn exp(x: UnpackFloat) -> anyhow::Result<f64> {
        Ok(x.0.exp())
    }

    /// The natural logarithm; refused for a number not over 0.
    fn ln(x: UnpackFloat) -> anyhow::Result<f64> {
        if x.0 <= 0.0 {
            anyhow::bail!("ln of a number not over 0 ({})", x.0);
        }
        Ok(x.0.ln())
    }

    /// What floats at a cut spread by Ep, and its average of `values` by tonnes (None where nothing floats).
    fn floats_at(
        tonnes: UnpackList<UnpackFloat>,
        values: UnpackList<UnpackFloat>,
        densities: UnpackList<UnpackFloat>,
        cut: UnpackFloat,
        ep: UnpackFloat,
    ) -> anyhow::Result<(f64, NoneOr<f64>)> {
        let (t, v, d) = (numbers(tonnes), numbers(values), numbers(densities));
        if t.len() != v.len() || t.len() != d.len() {
            anyhow::bail!("floats_at: {} tonnes, {} values and {} densities", t.len(), v.len(), d.len());
        }
        if ep.0 < 0.0 {
            anyhow::bail!("floats_at: an Ep of {} is under 0", ep.0);
        }
        let (floats, held) = crate::library::floats_at(&t, &v, &d, cut.0, ep.0);
        Ok((floats, held.map_or(NoneOr::None, NoneOr::Other)))
    }

    /// The tonnes whose density is within so much of a cut.
    fn near_cut(tonnes: UnpackList<UnpackFloat>, densities: UnpackList<UnpackFloat>, cut: UnpackFloat, within: UnpackFloat) -> anyhow::Result<f64> {
        let (t, d) = (numbers(tonnes), numbers(densities));
        if t.len() != d.len() {
            anyhow::bail!("near_cut: {} tonnes and {} densities", t.len(), d.len());
        }
        Ok(crate::library::near_cut(&t, &d, cut.0, within.0))
    }

    /// The square root; refused for a negative number.
    fn sqrt(x: UnpackFloat) -> anyhow::Result<f64> {
        if x.0 < 0.0 {
            anyhow::bail!("sqrt of a negative number ({})", x.0);
        }
        Ok(x.0.sqrt())
    }

    /// A number held between `low` and `high`.
    fn clamp(x: UnpackFloat, low: UnpackFloat, high: UnpackFloat) -> anyhow::Result<f64> {
        Ok(x.0.max(low.0).min(high.0))
    }
}
