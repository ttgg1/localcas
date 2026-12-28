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

/// Numeric primitive functions implemented by numeric-only manifests and
/// explicitly mapped custom manifests. They stay out of the shared
/// [`GENERIC_FUNCTIONS`] list so symbolic built-in classifiers keep reporting
/// them as advanced helpers unless the backend explicitly supports them.
const NUMERIC_PRIMITIVE_FUNCTIONS: &[&str] = &[
    "asinh", "acosh", "atanh", "round", "floor", "ceil", "sign", "sgn", "erf",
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

/// Parse friendly input and classify the features it requires under a concrete
/// capability table.
///
/// Numeric-only manifests support expressions and assignments through
/// `numeric_evaluation` and integer/division syntax through
/// `numeric_evaluation` when `exact_rationals` is disabled, matching manifest
/// lowering. Symbolic constant declarations still require `symbolic_evaluation`.
pub fn required_features_for_capabilities(
    input: &str,
    capabilities: &BackendCapabilities,
) -> Result<Vec<BackendFeature>, Vec<Diagnostic>> {
    let calculation = crate::mathlang::parse(input)?;
    Ok(calculation_required_features_for_capabilities(
        &calculation,
        capabilities,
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

/// Classify a parsed friendly calculation under a concrete capability table.
pub fn calculation_required_features_for_capabilities(
    calculation: &Calculation,
    capabilities: &BackendCapabilities,
) -> Vec<BackendFeature> {
    let mut features = FeatureSet {
        backend: Some(capabilities.backend),
        capability_profile: Some(CapabilityProfile::from_capabilities(capabilities)),
        ..FeatureSet::default()
    };
    collect_calculation(&mut features, calculation);
    features.finish()
}

fn calculation_required_features_with_backend(
    calculation: &Calculation,
    backend: Option<BackendId>,
) -> Vec<BackendFeature> {
    let mut features = FeatureSet {
        backend,
        ..FeatureSet::default()
    };
    collect_calculation(&mut features, calculation);
    features.finish()
}

fn collect_calculation(features: &mut FeatureSet, calculation: &Calculation) {
    match calculation {
        Calculation::Expression(expr) => {
            features.add(features.evaluation_feature());
            features.collect_expr(expr);
        }
        Calculation::Assignment { value, .. } => {
            features.add(features.evaluation_feature());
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

/// Classify a friendly expression tree under a concrete capability table.
pub fn expr_required_features_for_capabilities(
    expr: &Expr,
    capabilities: &BackendCapabilities,
) -> Vec<BackendFeature> {
    let mut features = FeatureSet {
        backend: Some(capabilities.backend),
        capability_profile: Some(CapabilityProfile::from_capabilities(capabilities)),
        ..FeatureSet::default()
    };
    features.collect_expr(expr);
    features.finish()
}

/// Capability families explicitly associated with a friendly function call
/// name, or `None` for an unknown call. Generic math primitives return
/// `Some(Vec::new())`.
pub fn call_feature_family(name: &str, backend: Option<BackendId>) -> Option<Vec<BackendFeature>> {
    let features = FeatureSet {
        backend,
        ..FeatureSet::default()
    };
    classify_call_family(features, name)
}

/// Capability-aware variant of [`call_feature_family`] used by manifest
/// lowering. Numeric primitives are recognized only when the capability table
/// describes a numeric-only backend or the call belongs to a custom manifest.
pub fn call_feature_family_for_capabilities(
    name: &str,
    capabilities: &BackendCapabilities,
) -> Option<Vec<BackendFeature>> {
    let features = FeatureSet {
        backend: Some(capabilities.backend),
        capability_profile: Some(CapabilityProfile::from_capabilities(capabilities)),
        ..FeatureSet::default()
    };
    classify_call_family(features, name)
}

fn classify_call_family(mut features: FeatureSet, name: &str) -> Option<Vec<BackendFeature>> {
    let known = features.collect_call_family(name);
    if !known {
        return None;
    }
    Some(features.finish())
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

#[derive(Debug, Clone, Copy)]
struct CapabilityProfile {
    symbolic: bool,
    numeric: bool,
    exact: bool,
}

impl CapabilityProfile {
    fn from_capabilities(capabilities: &BackendCapabilities) -> Self {
        Self {
            symbolic: capabilities.supports(BackendFeature::SymbolicEvaluation),
            numeric: capabilities.supports(BackendFeature::NumericEvaluation),
            exact: capabilities.supports(BackendFeature::ExactRationals),
        }
    }
}

#[derive(Default)]
struct FeatureSet {
    features: Vec<BackendFeature>,
    backend: Option<BackendId>,
    capability_profile: Option<CapabilityProfile>,
}

impl FeatureSet {
    fn add(&mut self, feature: BackendFeature) {
        if !self.features.contains(&feature) {
            self.features.push(feature);
        }
    }

    fn allows_numeric_primitives(&self) -> bool {
        matches!(self.backend, Some(BackendId::Custom(_)))
            || self
                .capability_profile
                .is_some_and(|profile| profile.numeric && !profile.symbolic)
    }

    fn evaluation_feature(&self) -> BackendFeature {
        match self.capability_profile {
            Some(profile) if !profile.symbolic && profile.numeric => {
                BackendFeature::NumericEvaluation
            }
            _ => BackendFeature::SymbolicEvaluation,
        }
    }

    fn exact_or_numeric_feature(&mut self) {
        let feature = match self.capability_profile {
            Some(profile) if !profile.exact && profile.numeric => BackendFeature::NumericEvaluation,
            _ => BackendFeature::ExactRationals,
        };
        self.add(feature);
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
                    self.exact_or_numeric_feature();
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
                    self.exact_or_numeric_feature();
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
            Expr::Ode {
                equation,
                initial_conditions,
                ..
            } => {
                self.add(BackendFeature::Odes);
                self.collect_expr(equation);
                for condition in initial_conditions {
                    self.collect_expr(&condition.point);
                    self.collect_expr(&condition.value);
                }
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

    /// Add only the capability family implied by a function name. Returns
    /// `false` for an unknown function (which callers treat as advanced).
    fn collect_call_family(&mut self, name: &str) -> bool {
        match name {
            "solve" => self.add(BackendFeature::Solve),
            "approx" => self.add(BackendFeature::NumericEvaluation),
            "nint" => {
                self.add(BackendFeature::Calculus);
                self.add(BackendFeature::NumericEvaluation);
            }
            "find_root" => {
                self.add(BackendFeature::Solve);
                self.add(BackendFeature::NumericEvaluation);
            }
            "nsolve" => self.add_nsolve_feature(),
            "diff" | "integrate" | "limit" | "sum" | "product" | "taylor" => {
                self.add(BackendFeature::Calculus)
            }
            "plot" => self.add(BackendFeature::Plots),
            "steps" => self.add(BackendFeature::AdvancedHelpers),
            "unit" => self.add(BackendFeature::UnitsConversions),
            _ if DISTRIBUTION_FUNCTIONS.contains(&name) => self.add(BackendFeature::Distributions),
            _ if STATISTICS_FUNCTIONS.contains(&name) => self.add(BackendFeature::Statistics),
            _ if STATMECH_FUNCTIONS.contains(&name) => self.add(BackendFeature::AdvancedHelpers),
            _ if TRANSFORM_FUNCTIONS.contains(&name) => self.add(BackendFeature::Transforms),
            _ if MATRIX_FUNCTIONS.contains(&name) => self.add(BackendFeature::Matrices),
            _ if VECTOR_FUNCTIONS.contains(&name) => self.add(BackendFeature::Vectors),
            _ if COMPLEX_FUNCTIONS.contains(&name) => self.add(BackendFeature::Complex),
            _ if COMBINATORICS_FUNCTIONS.contains(&name) => self.add(BackendFeature::Combinatorics),
            _ if self.backend == Some(BackendId::PariGp)
                && PARI_GP_EXACT_FUNCTIONS.contains(&name) =>
            {
                self.add(BackendFeature::ExactRationals)
            }
            _ if GENERIC_FUNCTIONS.contains(&name) => {}
            _ if self.allows_numeric_primitives()
                && NUMERIC_PRIMITIVE_FUNCTIONS.contains(&name) => {}
            _ => return false,
        }
        true
    }

    fn collect_call(&mut self, name: &str, args: &[Expr]) {
        if !self.collect_call_family(name) {
            self.add(BackendFeature::AdvancedHelpers);
        }
        for (index, arg) in args.iter().enumerate() {
            // The optional second argument of a system solve is a variable
            // list, not vector arithmetic.
            if name == "solve"
                && index == 1
                && matches!(args.first(), Some(Expr::EquationList { .. }))
            {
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
