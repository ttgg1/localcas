//! Pure capability classification for friendly input.
//!
//! Maps parsed friendly AST constructs and commands to the declarative
//! [`BackendFeature`] families a backend must support to evaluate them. This
//! module never executes code or touches worker state; callers can check the
//! result against [`BackendCapabilities`] before dispatching a backend.

use crate::mathlang::ast::{BinaryOp, Calculation, Expr};
use crate::mathlang::diagnostics::Diagnostic;

use super::{BackendCapabilities, BackendFeature, BackendId};

/// Lower-level primitive friendly functions that SymPy-compatible backends
/// implement directly and that do not imply an advanced feature family.
const GENERIC_FUNCTIONS: &[&str] = &[
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "asin",
    "arcsin",
    "acos",
    "arccos",
    "atan",
    "arctan",
    "sinh",
    "cosh",
    "tanh",
    "ln",
    "log",
    "exp",
    "sqrt",
    "abs",
    "conjugate",
    "conj",
    "real_part",
    "re",
    "imag_part",
    "im",
    "arg",
    "polar",
    "rect",
    "binom",
    "choose",
    "factorial",
    "Factorial",
    "multinomial",
    "perm",
    "arrangements",
    "falling_factorial",
    "rising_factorial",
    "gamma",
    "simplify",
    "factor",
    "expand",
];

const COMBINATORICS_FUNCTIONS: &[&str] = &[
    "binom",
    "choose",
    "factorial",
    "Factorial",
    "multinomial",
    "perm",
    "arrangements",
    "falling_factorial",
    "rising_factorial",
];

const MATRIX_FUNCTIONS: &[&str] = &[
    "det",
    "transpose",
    "inverse",
    "rank",
    "trace",
    "rref",
    "eigenvalues",
    "eigenvectors",
    "charpoly",
];

const VECTOR_FUNCTIONS: &[&str] = &["dot", "cross", "norm", "grad", "div", "curl", "laplacian"];

const COMPLEX_FUNCTIONS: &[&str] = &[
    "conjugate",
    "conj",
    "real_part",
    "re",
    "imag_part",
    "im",
    "arg",
    "polar",
    "rect",
];

const DISTRIBUTION_FUNCTIONS: &[&str] = &[
    "normal",
    "gaussian",
    "normal_cdf",
    "normal_mean",
    "normal_variance",
    "normal_stddev",
    "binomial",
    "binomial_cdf",
    "binomial_mean",
    "binomial_variance",
    "binomial_stddev",
    "poisson",
    "poisson_cdf",
    "poisson_mean",
    "poisson_variance",
    "poisson_stddev",
    "exponential",
    "exponential_cdf",
    "exponential_mean",
    "exponential_variance",
    "exponential_stddev",
    "uniform",
    "uniform_cdf",
    "uniform_mean",
    "uniform_variance",
    "uniform_stddev",
    "geometric",
    "geometric_cdf",
    "geometric_mean",
    "geometric_variance",
    "geometric_stddev",
];

const STATISTICS_FUNCTIONS: &[&str] = &["mean", "variance", "stddev"];

const STATMECH_FUNCTIONS: &[&str] = &[
    "boltzmann",
    "fermi_dirac",
    "bose_einstein",
    "maxwell_boltzmann",
    "partition",
];

const TRANSFORM_FUNCTIONS: &[&str] = &["laplace", "inverse_laplace", "fourier", "inverse_fourier"];

/// PARI/GP-verified elementary, number-theory, and polynomial calls that its
/// lowering implements directly and does not gate behind advanced helpers.
/// These stay on their existing classification for other backends.
const PARI_GP_EXACT_FUNCTIONS: &[&str] = &[
    "gcd",
    "lcm",
    "mod",
    "isprime",
    "nextprime",
    "precprime",
    "prime",
    "primepi",
    "eulerphi",
    "numdiv",
    "moebius",
    "valuation",
    "polresultant",
    "poldegree",
    "polcoeff",
    "pollead",
    "subst",
    "polroots",
    "round",
    "floor",
    "ceil",
    "sgn",
    "asinh",
    "acosh",
    "atanh",
];

/// Parse friendly input and classify every backend feature it requires.
pub fn required_features(input: &str) -> Result<Vec<BackendFeature>, Vec<Diagnostic>> {
    let calculation = crate::mathlang::parse(input)?;
    Ok(calculation_required_features(&calculation))
}

/// Parse friendly input and classify every feature it requires for `backend`.
///
/// Most friendly constructs map to the same feature families on every
/// backend. Constructs implemented by a backend-specific helper (for example
/// `nsolve` on SymPy but not Maxima) are annotated with the correct
/// capability family for that backend without changing Sage/SymPy results.
pub fn required_features_for_backend(
    input: &str,
    backend: BackendId,
) -> Result<Vec<BackendFeature>, Vec<Diagnostic>> {
    let calculation = crate::mathlang::parse(input)?;
    Ok(calculation_required_features_for_backend(
        &calculation,
        backend,
    ))
}

/// Classify a parsed friendly calculation.
pub fn calculation_required_features(calculation: &Calculation) -> Vec<BackendFeature> {
    calculation_required_features_with_backend(calculation, None)
}

/// Classify a parsed friendly calculation for a specific backend.
pub fn calculation_required_features_for_backend(
    calculation: &Calculation,
    backend: BackendId,
) -> Vec<BackendFeature> {
    calculation_required_features_with_backend(calculation, Some(backend))
}

fn calculation_required_features_with_backend(
    calculation: &Calculation,
    backend: Option<BackendId>,
) -> Vec<BackendFeature> {
    let mut features = FeatureSet {
        backend,
        ..FeatureSet::default()
    };
    match calculation {
        Calculation::Expression(expr) => {
            features.add(BackendFeature::SymbolicEvaluation);
            features.collect_expr(expr);
        }
        Calculation::Assignment { value, .. } => {
            features.add(BackendFeature::SymbolicEvaluation);
            features.add(BackendFeature::SessionAssignments);
            features.add(BackendFeature::Replay);
            features.collect_expr(value);
        }
        Calculation::ConstantDeclaration { .. } => {
            features.add(BackendFeature::SymbolicEvaluation);
            features.add(BackendFeature::SessionAssignments);
            features.add(BackendFeature::Replay);
        }
        Calculation::RawSage { .. } => {
            features.add(BackendFeature::RawCode);
            features.add(BackendFeature::SessionAssignments);
            features.add(BackendFeature::Replay);
        }
    }
    features.finish()
}

/// Classify a friendly expression tree.
pub fn expr_required_features(expr: &Expr) -> Vec<BackendFeature> {
    let mut features = FeatureSet::default();
    features.collect_expr(expr);
    features.finish()
}

/// Classify a friendly expression tree for a specific backend.
pub fn expr_required_features_for_backend(expr: &Expr, backend: BackendId) -> Vec<BackendFeature> {
    let mut features = FeatureSet {
        backend: Some(backend),
        ..FeatureSet::default()
    };
    features.collect_expr(expr);
    features.finish()
}

/// Return required features that `capabilities` does not support, in stable
/// feature-family order.
pub fn missing_features(
    capabilities: &BackendCapabilities,
    required: &[BackendFeature],
) -> Vec<BackendFeature> {
    let mut missing = FeatureSet::default();
    for feature in required {
        if !capabilities.supports(*feature) {
            missing.add(*feature);
        }
    }
    missing.finish()
}

#[derive(Default)]
struct FeatureSet {
    features: Vec<BackendFeature>,
    backend: Option<BackendId>,
}

impl FeatureSet {
    fn add(&mut self, feature: BackendFeature) {
        if !self.features.contains(&feature) {
            self.features.push(feature);
        }
    }

    fn finish(mut self) -> Vec<BackendFeature> {
        self.features.sort_by_key(feature_order);
        self.features
    }

    fn collect_expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Number { value, .. } => {
                if value.contains(['.', 'e', 'E']) {
                    self.add(BackendFeature::NumericEvaluation);
                } else {
                    self.add(BackendFeature::ExactRationals);
                }
            }
            Expr::Ident { name, .. } => {
                if crate::mathlang::names::is_imaginary_unit_name(name) {
                    self.add(BackendFeature::Complex);
                }
            }
            Expr::PhysicalConstant { .. } => {
                self.add(BackendFeature::PhysicalConstants);
                self.add(BackendFeature::NumericEvaluation);
            }
            Expr::Unary { expr, .. } => self.collect_expr(expr),
            Expr::Binary { op, lhs, rhs, .. } => {
                if matches!(op, BinaryOp::Cross) {
                    self.add(BackendFeature::Vectors);
                }
                if matches!(op, BinaryOp::Div) {
                    self.add(BackendFeature::ExactRationals);
                }
                self.collect_expr(lhs);
                self.collect_expr(rhs);
            }
            Expr::Call { name, args, .. } => self.collect_call(name, args),
            Expr::Factorial { expr, .. } => {
                self.add(BackendFeature::Combinatorics);
                self.collect_expr(expr);
            }
            Expr::Equation { lhs, rhs, .. } => {
                self.add(BackendFeature::Solve);
                self.collect_expr(lhs);
                self.collect_expr(rhs);
            }
            Expr::Integral {
                integrand,
                lower,
                upper,
                ..
            } => {
                self.add(BackendFeature::Calculus);
                self.collect_expr(integrand);
                if let Some(lower) = lower {
                    self.collect_expr(lower);
                }
                if let Some(upper) = upper {
                    self.collect_expr(upper);
                }
            }
            Expr::Derivative { expr, .. } => {
                self.add(BackendFeature::Calculus);
                self.collect_expr(expr);
            }
            Expr::Limit { target, expr, .. } => {
                self.add(BackendFeature::Calculus);
                self.collect_expr(target);
                self.collect_expr(expr);
            }
            Expr::SumProduct {
                expr, lower, upper, ..
            } => {
                self.add(BackendFeature::Calculus);
                self.collect_expr(expr);
                self.collect_expr(lower);
                self.collect_expr(upper);
            }
            Expr::Plot {
                expr, lower, upper, ..
            } => {
                self.add(BackendFeature::Plots);
                self.collect_expr(expr);
                if let Some(lower) = lower {
                    self.collect_expr(lower);
                }
                if let Some(upper) = upper {
                    self.collect_expr(upper);
                }
            }
            Expr::Taylor { expr, point, .. } => {
                self.add(BackendFeature::Calculus);
                self.collect_expr(expr);
                if let Some(point) = point {
                    self.collect_expr(point);
                }
            }
            Expr::NInt {
                expr, lower, upper, ..
            } => {
                self.add(BackendFeature::Calculus);
                self.add(BackendFeature::NumericEvaluation);
                self.collect_expr(expr);
                self.collect_expr(lower);
                self.collect_expr(upper);
            }
            Expr::FindRoot {
                expr, lower, upper, ..
            } => {
                self.add(BackendFeature::Solve);
                self.add(BackendFeature::NumericEvaluation);
                self.collect_expr(expr);
                self.collect_expr(lower);
                self.collect_expr(upper);
            }
            Expr::NSolve {
                equation, guess, ..
            } => {
                self.add_nsolve_feature();
                self.collect_expr(equation);
                self.collect_expr(guess);
            }
            Expr::Vector { items, .. } => {
                self.add(BackendFeature::Vectors);
                for item in items {
                    self.collect_expr(item);
                }
            }
            Expr::Matrix { rows, .. } => {
                self.add(BackendFeature::Matrices);
                for row in rows {
                    for item in row {
                        self.collect_expr(item);
                    }
                }
            }
            Expr::EquationList { equations, .. } => {
                self.add(BackendFeature::Solve);
                for equation in equations {
                    self.collect_expr(equation);
                }
            }
            Expr::Prime { .. } => self.add(BackendFeature::Odes),
            Expr::Ode { equation, .. } => {
                self.add(BackendFeature::Odes);
                self.collect_expr(equation);
            }
            Expr::Pde { equation, .. } => {
                self.add(BackendFeature::Pdes);
                self.collect_expr(equation);
            }
            Expr::Transform { expr, .. } => {
                self.add(BackendFeature::Transforms);
                self.collect_expr(expr);
            }
            Expr::Quantity { value, .. } => {
                self.add(BackendFeature::UnitsConversions);
                self.collect_expr(value);
            }
            Expr::UnitQuantity { .. } => self.add(BackendFeature::UnitsConversions),
            Expr::Conversion { expr, .. } => {
                self.add(BackendFeature::UnitsConversions);
                self.collect_expr(expr);
            }
        }
    }

    /// `nsolve` is supported by SageMath and the SymPy helper, but Maxima and
    /// Qalculate! lowering reject it as an advanced helper. Keep the
    /// backend-neutral classification unchanged for Sage/SymPy while flagging
    /// Maxima and Qalculate!.
    fn add_nsolve_feature(&mut self) {
        if matches!(
            self.backend,
            Some(BackendId::Maxima | BackendId::Qalculate | BackendId::PariGp)
        ) {
            self.add(BackendFeature::AdvancedHelpers);
        } else {
            self.add(BackendFeature::Solve);
            self.add(BackendFeature::NumericEvaluation);
        }
    }

    fn collect_call(&mut self, name: &str, args: &[Expr]) {
        match name {
            "solve" => {
                self.add(BackendFeature::Solve);
                for (index, arg) in args.iter().enumerate() {
                    // The optional second argument of a system solve is a
                    // variable list, not vector arithmetic.
                    if index == 1 && matches!(args.first(), Some(Expr::EquationList { .. })) {
                        if let Expr::Vector { items, .. } = arg {
                            for item in items {
                                self.collect_expr(item);
                            }
                            continue;
                        }
                        if matches!(arg, Expr::Ident { .. }) {
                            continue;
                        }
                    }
                    self.collect_expr(arg);
                }
            }
            "approx" => {
                self.add(BackendFeature::NumericEvaluation);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            "nint" => {
                self.add(BackendFeature::Calculus);
                self.add(BackendFeature::NumericEvaluation);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            "find_root" => {
                self.add(BackendFeature::Solve);
                self.add(BackendFeature::NumericEvaluation);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            "nsolve" => {
                self.add_nsolve_feature();
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            "diff" | "integrate" | "limit" | "sum" | "product" | "taylor" => {
                self.add(BackendFeature::Calculus);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            "plot" => {
                self.add(BackendFeature::Plots);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            "steps" => {
                self.add(BackendFeature::AdvancedHelpers);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            "unit" => {
                self.add(BackendFeature::UnitsConversions);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if DISTRIBUTION_FUNCTIONS.contains(&name) => {
                self.add(BackendFeature::Distributions);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if STATISTICS_FUNCTIONS.contains(&name) => {
                self.add(BackendFeature::Statistics);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if STATMECH_FUNCTIONS.contains(&name) => {
                self.add(BackendFeature::AdvancedHelpers);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if TRANSFORM_FUNCTIONS.contains(&name) => {
                self.add(BackendFeature::Transforms);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if MATRIX_FUNCTIONS.contains(&name) => {
                self.add(BackendFeature::Matrices);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if VECTOR_FUNCTIONS.contains(&name) => {
                self.add(BackendFeature::Vectors);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if COMPLEX_FUNCTIONS.contains(&name) => {
                self.add(BackendFeature::Complex);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if COMBINATORICS_FUNCTIONS.contains(&name) => {
                self.add(BackendFeature::Combinatorics);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if GENERIC_FUNCTIONS.contains(&name) => {
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ if self.backend == Some(BackendId::PariGp)
                && PARI_GP_EXACT_FUNCTIONS.contains(&name) =>
            {
                self.add(BackendFeature::ExactRationals);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
            _ => {
                self.add(BackendFeature::AdvancedHelpers);
                for arg in args {
                    self.collect_expr(arg);
                }
            }
        }
    }
}

fn feature_order(feature: &BackendFeature) -> usize {
    BackendFeature::ALL
        .iter()
        .position(|candidate| candidate == feature)
        .unwrap_or(usize::MAX)
}

#[cfg(test)]
#[path = "features_tests.rs"]
mod tests;
