//! Modelo lineal entero mixto NEUTRO (no depende de ningún solver) y la interfaz para resolverlo.
//! Cambiar de solver = otra implementación de [`MilpSolver`]; dominio, IPC y UI no cambian.

/// Variable continua acotada o binaria.
#[derive(Debug, Clone, PartialEq)]
pub struct VarDef {
    pub lower: f64,
    /// `f64::INFINITY` = sin cota superior.
    pub upper: f64,
    pub binary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    Le,
    Ge,
    Eq,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub terms: Vec<(usize, f64)>,
    pub cmp: Cmp,
    pub rhs: f64,
}

/// Minimizar `objective · x` sujeto a `rows` y a las cotas de `vars`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinearModel {
    pub vars: Vec<VarDef>,
    pub rows: Vec<Row>,
    pub objective: Vec<(usize, f64)>,
}

impl LinearModel {
    pub fn continuous(&mut self, lower: f64, upper: f64) -> usize {
        self.vars.push(VarDef {
            lower,
            upper,
            binary: false,
        });
        self.vars.len() - 1
    }
    pub fn binary(&mut self) -> usize {
        self.vars.push(VarDef {
            lower: 0.0,
            upper: 1.0,
            binary: true,
        });
        self.vars.len() - 1
    }
    pub fn row(&mut self, terms: Vec<(usize, f64)>, cmp: Cmp, rhs: f64) {
        self.rows.push(Row { terms, cmp, rhs });
    }
    pub fn cost(&mut self, var: usize, c: f64) {
        if c != 0.0 {
            self.objective.push((var, c));
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SolveStatus {
    /// El solver probó la optimalidad (dentro de sus tolerancias).
    Optimal,
    /// Solución factible sin optimalidad probada (límite de tiempo o de gap).
    Stopped,
    Infeasible,
    Unbounded,
    /// Error numérico, interno o límite de tiempo sin ninguna solución.
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolverOutcome {
    pub status: SolveStatus,
    /// Valor de cada variable; vacío si no hay solución.
    pub values: Vec<f64>,
}

pub trait MilpSolver {
    fn name(&self) -> &'static str;
    fn solve(&self, model: &LinearModel, time_limit_s: f64) -> SolverOutcome;
}
