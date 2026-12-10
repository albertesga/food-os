//! Implementación de [`MilpSolver`] con `good_lp` + `microlp` (Rust puro, ADR 0003). Es el único
//! fichero que importa `good_lp`: para cambiar a HiGHS bastaría otra implementación del trait.
use good_lp::solvers::microlp::microlp;
use good_lp::{
    variable, Constraint, Expression, ProblemVariables, ResolutionError, Solution, SolutionStatus,
    SolverModel, Variable, WithTimeLimit,
};

use super::milp::{Cmp, LinearModel, MilpSolver, SolveStatus, SolverOutcome};

pub struct MicroLpSolver;

fn expr(vars: &[Variable], terms: &[(usize, f64)]) -> Expression {
    let mut e = Expression::from(0.0);
    for &(i, c) in terms {
        e.add_mul(c, vars[i]);
    }
    e
}

impl MilpSolver for MicroLpSolver {
    fn name(&self) -> &'static str {
        "microlp (good_lp)"
    }

    fn solve(&self, m: &LinearModel, time_limit_s: f64) -> SolverOutcome {
        let mut pv = ProblemVariables::new();
        let vars: Vec<Variable> = m
            .vars
            .iter()
            .map(|v| {
                if v.binary {
                    pv.add(variable().binary())
                } else if v.upper.is_finite() {
                    pv.add(variable().min(v.lower).max(v.upper))
                } else {
                    pv.add(variable().min(v.lower))
                }
            })
            .collect();
        let mut problem = pv
            .minimise(expr(&vars, &m.objective))
            .using(microlp)
            .with_time_limit(time_limit_s);
        for r in &m.rows {
            let e = expr(&vars, &r.terms);
            let c: Constraint = match r.cmp {
                Cmp::Le => e.leq(r.rhs),
                Cmp::Ge => e.geq(r.rhs),
                Cmp::Eq => e.eq(r.rhs),
            };
            problem.add_constraint(c);
        }
        match problem.solve() {
            Ok(sol) => SolverOutcome {
                status: match sol.status() {
                    SolutionStatus::Optimal => SolveStatus::Optimal,
                    SolutionStatus::TimeLimit | SolutionStatus::GapLimit => SolveStatus::Stopped,
                },
                values: vars.iter().map(|v| sol.value(*v)).collect(),
            },
            Err(e) => SolverOutcome {
                status: match e {
                    ResolutionError::Infeasible => SolveStatus::Infeasible,
                    ResolutionError::Unbounded => SolveStatus::Unbounded,
                    other => SolveStatus::Error(other.to_string()),
                },
                values: vec![],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resuelve_un_milp_pequeno() {
        // min x + 10 y  s.a.  x ≥ 3,5 · y ... con y binaria y x + 5y ≥ 6.
        let mut m = LinearModel::default();
        let x = m.continuous(0.0, 10.0);
        let y = m.binary();
        m.row(vec![(x, 1.0), (y, 5.0)], Cmp::Ge, 6.0);
        m.cost(x, 1.0);
        m.cost(y, 10.0);
        let out = MicroLpSolver.solve(&m, 5.0);
        assert_eq!(out.status, SolveStatus::Optimal);
        assert!((out.values[x] - 6.0).abs() < 1e-6 && out.values[y].abs() < 1e-6);
    }

    #[test]
    fn detecta_infactible() {
        let mut m = LinearModel::default();
        let x = m.continuous(0.0, 5.0);
        m.row(vec![(x, 1.0)], Cmp::Ge, 6.0);
        m.cost(x, 1.0);
        assert_eq!(MicroLpSolver.solve(&m, 5.0).status, SolveStatus::Infeasible);
    }
}
