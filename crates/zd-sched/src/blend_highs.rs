//! HiGHS for the blend's linear programmes (decision 0100, decision 9; 0135).

use std::num::NonZeroU32;

use highs::{Col, HighsModelStatus, RowProblem, Sense, Solution};

use crate::blend::{Lp, Solved, Solver};

/// The solver the blender uses: HiGHS's simplex on one thread, so the same coal gives the same blend every time and
/// periods can be solved side by side.
pub struct Highs;

/// How far a row may be broken, in parts of the period's coal: under what the blend calls nothing.
const WITHIN: f64 = 1e-9;

/// The same where some variables are 0 or 1: it only chooses, and a programme with the choices held sets the tonnes. As
/// tight as the other takes four times as long to the same choices.
const CHOOSING: f64 = 1e-6;

impl Solver for Highs {
    fn most(&self, lp: &Lp) -> Result<Solved, String> {
        let s = solved(lp, None)?;
        Ok(Solved { x: s.columns().to_vec(), worth: s.dual_rows().to_vec() })
    }

    fn most_whole(&self, lp: &Lp, whole: &[usize], from: &[f64], near: f64) -> Result<Vec<f64>, String> {
        // `from` keeps every row, so a refusal is the solver's own simplifying gone wrong: it's asked again without.
        let ask = |simplify: bool| solved(lp, Some(Whole { whole, from, near, simplify }));
        Ok(ask(true).or_else(|_| ask(false))?.columns().to_vec())
    }
}

/// What a programme with whole numbers is asked with.
struct Whole<'a> {
    whole: &'a [usize],
    from: &'a [f64],
    near: f64,
    simplify: bool,
}

fn solved(lp: &Lp, choose: Option<Whole<'_>>) -> Result<Solution, String> {
    let mut p = RowProblem::default();
    let mut is_whole = vec![false; lp.gain.len()];
    choose.iter().flat_map(|c| c.whole).for_each(|k| is_whole[*k] = true);
    let x: Vec<Col> = lp.gain.iter().zip(is_whole).map(|(g, whole)| if whole { p.add_integer_column(*g, 0.0..=1.0) } else { p.add_column(*g, 0.0..) }).collect();
    for (terms, limit) in &lp.rows {
        p.add_row(..=*limit, terms.iter().map(|(i, a)| (x[*i], *a)).collect::<Vec<_>>());
    }
    let mut model = p.try_optimise(Sense::Maximise).map_err(|s| format!("the blend couldn't be given to the solver ({s:?})"))?;
    model.set_threads(NonZeroU32::MIN);
    let within = if choose.is_some() { CHOOSING } else { WITHIN };
    let mut options = vec![("primal_feasibility_tolerance", within), ("dual_feasibility_tolerance", within)];
    if let Some(c) = &choose {
        options.extend([("mip_feasibility_tolerance", within), ("mip_rel_gap", 0.0), ("mip_abs_gap", c.near)]);
    }
    for (option, value) in options {
        model.try_set_option(option, value).map_err(|_| format!("the solver has no {option}"))?;
    }
    match &choose {
        None => model.try_set_option("solver", "simplex").map_err(|_| "the solver has no simplex".to_string())?,
        Some(c) => {
            model.try_set_solution(Some(c.from), None, None, None).map_err(|s| format!("the solver wouldn't start from an answer ({s:?})"))?;
            if !c.simplify {
                model.try_set_option("presolve", "off").map_err(|_| "the solver has no presolve".to_string())?;
            }
        }
    }
    let solved = model.try_solve().map_err(|s| format!("the solver failed on the blend ({s:?})"))?;
    match solved.status() {
        HighsModelStatus::Optimal => Ok(solved.get_solution()),
        HighsModelStatus::Infeasible => Err("no blend fits".into()),
        other => Err(format!("the solver stopped before an answer ({other:?})")),
    }
}
