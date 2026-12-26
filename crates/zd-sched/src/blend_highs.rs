//! HiGHS for the blend's linear programmes (decision 0100, decision 9; 0135).

use std::num::NonZeroU32;

use highs::{Col, HighsModelStatus, RowProblem, Sense};

use crate::blend::{Lp, Solved, Solver};

/// The solver the blender uses: HiGHS's simplex on one thread, so the same coal gives the same blend every time and
/// periods can be solved side by side.
pub struct Highs;

/// How far a row may be broken, in parts of the period's coal: under what the blend calls nothing.
const WITHIN: f64 = 1e-9;

impl Solver for Highs {
    fn most(&self, lp: &Lp) -> Result<Solved, String> {
        let mut p = RowProblem::default();
        let x: Vec<Col> = lp.gain.iter().map(|g| p.add_column(*g, 0.0..)).collect();
        for (terms, limit) in &lp.rows {
            p.add_row(..=*limit, terms.iter().map(|(i, a)| (x[*i], *a)).collect::<Vec<_>>());
        }
        let mut model = p.try_optimise(Sense::Maximise).map_err(|s| format!("the blend couldn't be given to the solver ({s:?})"))?;
        model.set_threads(NonZeroU32::MIN);
        for (option, value) in [("primal_feasibility_tolerance", WITHIN), ("dual_feasibility_tolerance", WITHIN)] {
            model.try_set_option(option, value).map_err(|_| format!("the solver has no {option}"))?;
        }
        model.try_set_option("solver", "simplex").map_err(|_| "the solver has no simplex".to_string())?;
        let solved = model.try_solve().map_err(|s| format!("the solver failed on the blend ({s:?})"))?;
        match solved.status() {
            HighsModelStatus::Optimal => {
                let s = solved.get_solution();
                Ok(Solved { x: s.columns().to_vec(), worth: s.dual_rows().to_vec() })
            }
            HighsModelStatus::Infeasible => Err("no blend fits".into()),
            other => Err(format!("the solver stopped before an answer ({other:?})")),
        }
    }
}
