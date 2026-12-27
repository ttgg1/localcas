//! Friendly AST lowering to explicit Qalculate! expressions and metadata.
//!
//! The generated code contains only explicit Qalculate! operators, function
//! calls, canonical unit names, validated identifiers, and curated constant
//! names. Unsupported friendly constructs are rejected with positioned
//! Qalculate! diagnostics before any worker dispatch.

use crate::cas::BackendFeature;
use crate::mathlang::ast::{BinaryOp, Calculation, ConversionTarget, Expr, SumKind, UnaryOp};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::names::{is_imaginary_unit_name, is_reserved_constant_name};
use crate::mathlang::units::{
    canonicalize_unit_spelling, composite_unit_dimension, expr_dimension, resolve_unit_dimension,
    UnitExpr,
};

const PREC_ADD: u8 = 1;
const PREC_QUANTITY: u8 = 2;
const PREC_MUL: u8 = 3;
const PREC_UNARY: u8 = 4;
const PREC_POW: u8 = 5;
const PREC_ATOM: u8 = 6;

const BOUND_VARIABLES: &[&str] = &["x", "y", "z", "n"];

const NAMED_SAGE_CONSTANTS: &[&str] = &[
    "golden_ratio",
    "euler_gamma",
    "catalan",
    "log2",
    "khinchin",
    "glaisher",
    "twinprime",
    "mertens",
];

const QALCULATE_FUNCTIONS: &[&str] = &[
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
    "asinh",
    "acosh",
    "atanh",
    "ln",
    "log",
    "exp",
    "sqrt",
    "abs",
    "round",
    "floor",
    "ceil",
    "sgn",
    "gcd",
    "lcm",
    "mod",
    "gamma",
    "erf",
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
    "comb",
    "factorial",
    "Factorial",
    "perm",
    "arrangements",
    "falling_factorial",
    "rising_factorial",
    "multinomial",
    "simplify",
    "expand",
    "factor",
    "approx",
    "solve",
    "diff",
    "integrate",
    "sum",
    "product",
    "limit",
    "taylor",
    "nint",
    "find_root",
    "nsolve",
    "plot",
    "steps",
];

/// Metadata for one Qalculate! built-in constant (mathematical or physical).
///
/// The constants catalog maps `is_physical` to its own category enum so the
/// math-language layer does not depend on the catalog layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QalculateConstant {
    pub slug: &'static str,
    pub qalc_name: &'static str,
    pub preferred_alias: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub value: &'static str,
    pub units: Option<&'static str>,
    pub is_physical: bool,
    pub aliases: &'static [&'static str],
    pub latex: &'static str,
}

/// Curated constants supported by the Qalculate! backend.
///
/// Mathematical entries use bare names; physical entries are selected with
/// `#` aliases or normalized slugs. This is the single metadata table shared by
/// lowering and the static Qalculate! constants catalog.
pub const QALCULATE_CONSTANTS: &[QalculateConstant] = &[
    QalculateConstant {
        slug: "pi",
        qalc_name: "pi",
        preferred_alias: "pi",
        title: "Pi",
        description: "Ratio of a circle's circumference to its diameter.",
        value: "3.14159265358979323846...",
        units: None,
        is_physical: false,
        aliases: &[],
        latex: "\\pi",
    },
    QalculateConstant {
        slug: "e",
        qalc_name: "e",
        preferred_alias: "e",
        title: "Euler's number",
        description: "Base of the natural logarithm, e = exp(1).",
        value: "2.71828182845904523536...",
        units: None,
        is_physical: false,
        aliases: &[],
        latex: "e",
    },
    QalculateConstant {
        slug: "i",
        qalc_name: "i",
        preferred_alias: "i",
        title: "Imaginary unit",
        description: "The imaginary unit i with i^2 = -1, also written I.",
        value: "i",
        units: None,
        is_physical: false,
        aliases: &["I"],
        latex: "\\mathrm{i}",
    },
    QalculateConstant {
        slug: "golden_ratio",
        qalc_name: "golden",
        preferred_alias: "golden_ratio",
        title: "Golden ratio",
        description: "The golden ratio phi = (1 + sqrt(5))/2.",
        value: "1.61803398874989484820...",
        units: None,
        is_physical: false,
        aliases: &[],
        latex: "\\phi",
    },
    QalculateConstant {
        slug: "catalan",
        qalc_name: "catalan",
        preferred_alias: "catalan",
        title: "Catalan's constant",
        description: "Catalan's constant G = 0.915965...",
        value: "0.91596559417721901505...",
        units: None,
        is_physical: false,
        aliases: &[],
        latex: "G",
    },
    QalculateConstant {
        slug: "speed_of_light_in_vacuum",
        qalc_name: "c",
        preferred_alias: "c",
        title: "Speed of light in vacuum",
        description: "Speed of light in vacuum, exact in SI.",
        value: "299792458",
        units: Some("m/s"),
        is_physical: true,
        aliases: &["c", "speed_of_light"],
        latex: "c",
    },
    QalculateConstant {
        slug: "planck_constant",
        qalc_name: "Planck",
        preferred_alias: "h",
        title: "Planck constant",
        description: "Quantum of electromagnetic action, exact in SI.",
        value: "6.62607015e-34",
        units: Some("J s"),
        is_physical: true,
        aliases: &["h", "Planck"],
        latex: "h",
    },
    QalculateConstant {
        slug: "reduced_planck_constant",
        qalc_name: "hbar",
        preferred_alias: "hbar",
        title: "Reduced Planck constant",
        description: "Planck constant divided by 2*pi.",
        value: "1.054571817e-34",
        units: Some("J s"),
        is_physical: true,
        aliases: &["hbar"],
        latex: "\\hbar",
    },
    QalculateConstant {
        slug: "gravitational_constant",
        qalc_name: "G",
        preferred_alias: "G",
        title: "Gravitational constant",
        description: "Newtonian constant of gravitation.",
        value: "6.67430e-11",
        units: Some("m^3/(kg s^2)"),
        is_physical: true,
        aliases: &["G", "newtonian_constant_of_gravitation"],
        latex: "G",
    },
    QalculateConstant {
        slug: "standard_acceleration_of_gravity",
        qalc_name: "g_0",
        preferred_alias: "g",
        title: "Standard acceleration of gravity",
        description: "Conventional standard acceleration due to gravity, exact in SI.",
        value: "9.80665",
        units: Some("m/s^2"),
        is_physical: true,
        aliases: &["g"],
        latex: "g",
    },
    QalculateConstant {
        slug: "elementary_charge",
        qalc_name: "e_charge",
        preferred_alias: "e",
        title: "Elementary charge",
        description: "Electric charge of a proton, exact in SI.",
        value: "1.602176634e-19",
        units: Some("C"),
        is_physical: true,
        aliases: &["e", "elementary_charge"],
        latex: "e",
    },
    QalculateConstant {
        slug: "electron_volt",
        qalc_name: "eV",
        preferred_alias: "eV",
        title: "Electron volt",
        description: "Energy gained by an electron accelerated by one volt, exact in SI.",
        value: "1.602176634e-19",
        units: Some("J"),
        is_physical: true,
        aliases: &["eV", "electron_volt"],
        latex: "\\mathrm{eV}",
    },
    QalculateConstant {
        slug: "molar_gas_constant",
        qalc_name: "gas_constant",
        preferred_alias: "R",
        title: "Molar gas constant",
        description: "Molar gas constant, exact from the Boltzmann and Avogadro constants.",
        value: "8.31446261815324",
        units: Some("J/(mol K)"),
        is_physical: true,
        aliases: &["R", "gas_constant"],
        latex: "R",
    },
    QalculateConstant {
        slug: "fine_structure_constant",
        qalc_name: "alpha",
        preferred_alias: "alpha",
        title: "Fine-structure constant",
        description: "Dimensionless fine-structure constant of electromagnetism.",
        value: "7.2973525643e-3",
        units: None,
        is_physical: true,
        aliases: &["alpha", "fine_structure"],
        latex: "\\alpha",
    },
    QalculateConstant {
        slug: "avogadro_constant",
        qalc_name: "avogadro",
        preferred_alias: "N_A",
        title: "Avogadro constant",
        description: "Number of elementary entities per mole, exact in SI.",
        value: "6.02214076e23",
        units: Some("1/mol"),
        is_physical: true,
        aliases: &["N_A", "Avogadro"],
        latex: "N_{A}",
    },
    QalculateConstant {
        slug: "boltzmann_constant",
        qalc_name: "k_B",
        preferred_alias: "k_B",
        title: "Boltzmann constant",
        description: "Relation between temperature and energy, exact in SI.",
        value: "1.380649e-23",
        units: Some("J/K"),
        is_physical: true,
        aliases: &["k_B", "k", "Boltzmann"],
        latex: "k_{B}",
    },
    QalculateConstant {
        slug: "stefan_boltzmann_constant",
        qalc_name: "sigma",
        preferred_alias: "sigma",
        title: "Stefan-Boltzmann constant",
        description: "Constant relating black-body radiance to temperature, exact in SI.",
        value: "5.670374419e-8",
        units: Some("W/(m^2 K^4)"),
        is_physical: true,
        aliases: &["sigma", "Stefan_Boltzmann"],
        latex: "\\sigma",
    },
    QalculateConstant {
        slug: "rydberg_constant",
        qalc_name: "Rydberg",
        preferred_alias: "Rydberg",
        title: "Rydberg constant",
        description: "Rydberg constant for infinite nuclear mass.",
        value: "10973731.568157",
        units: Some("1/m"),
        is_physical: true,
        aliases: &["Rydberg"],
        latex: "R_{\\infty}",
    },
    QalculateConstant {
        slug: "electron_mass",
        qalc_name: "m_e",
        preferred_alias: "m_e",
        title: "Electron mass",
        description: "Rest mass of the electron.",
        value: "9.1093837139e-31",
        units: Some("kg"),
        is_physical: true,
        aliases: &["m_e", "electron_mass"],
        latex: "m_{e}",
    },
    QalculateConstant {
        slug: "proton_mass",
        qalc_name: "m_p",
        preferred_alias: "m_p",
        title: "Proton mass",
        description: "Rest mass of the proton.",
        value: "1.67262192595e-27",
        units: Some("kg"),
        is_physical: true,
        aliases: &["m_p", "proton_mass"],
        latex: "m_{p}",
    },
    QalculateConstant {
        slug: "neutron_mass",
        qalc_name: "m_n",
        preferred_alias: "m_n",
        title: "Neutron mass",
        description: "Rest mass of the neutron.",
        value: "1.67492750056e-27",
        units: Some("kg"),
        is_physical: true,
        aliases: &["m_n", "neutron_mass"],
        latex: "m_{n}",
    },
    QalculateConstant {
        slug: "atomic_mass_constant",
        qalc_name: "u",
        preferred_alias: "u",
        title: "Atomic mass constant",
        description: "Unified atomic mass unit.",
        value: "1.66053906892e-27",
        units: Some("kg"),
        is_physical: true,
        aliases: &["u", "atomic_mass"],
        latex: "u",
    },
    QalculateConstant {
        slug: "vacuum_electric_permittivity",
        qalc_name: "epsilon_0",
        preferred_alias: "epsilon_0",
        title: "Vacuum electric permittivity",
        description: "Electric constant (vacuum permittivity).",
        value: "8.8541878188e-12",
        units: Some("F/m"),
        is_physical: true,
        aliases: &["epsilon_0"],
        latex: "\\epsilon_{0}",
    },
    QalculateConstant {
        slug: "vacuum_magnetic_permeability",
        qalc_name: "mu_0",
        preferred_alias: "mu_0",
        title: "Vacuum magnetic permeability",
        description: "Magnetic constant (vacuum permeability).",
        value: "1.25663706127e-6",
        units: Some("N/A^2"),
        is_physical: true,
        aliases: &["mu_0"],
        latex: "\\mu_{0}",
    },
];

fn matches_constant(constant: &QalculateConstant, token: &str) -> bool {
    constant.slug == token
        || constant.qalc_name == token
        || constant.preferred_alias == token
        || constant.aliases.contains(&token)
}

fn math_constant_qalc_name(name: &str) -> Option<&'static str> {
    match name {
        "pi" => Some("pi"),
        "e" => Some("e"),
        "i" | "I" => Some("i"),
        "golden_ratio" | "golden" => Some("golden"),
        "catalan" => Some("catalan"),
        "inf" | "oo" | "infinity" => Some("infinity"),
        _ => None,
    }
}

fn physical_constant_qalc_name(name: &str) -> Option<&'static str> {
    QALCULATE_CONSTANTS
        .iter()
        .filter(|constant| constant.is_physical)
        .find_map(|constant| matches_constant(constant, name).then_some(constant.qalc_name))
}

/// Resolve a Qalculate! constant token (canonical slug or accepted alias,
/// optionally prefixed with `#`) to its Qalculate! name.
///
/// Hashed tokens are physical constants first (`#e` is elementary charge);
/// bare math constant names keep their mathematical meaning (`e` is Euler's
/// number). Canonical slugs resolve in either form.
pub fn qalc_constant_name(token: &str) -> Option<&'static str> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (token, hashed) = match trimmed.strip_prefix('#') {
        Some(rest) => (rest, true),
        None => (trimmed, false),
    };
    if token.is_empty() {
        return None;
    }
    if !hashed {
        if let Some(name) = math_constant_qalc_name(token) {
            return Some(name);
        }
    }
    if let Some(name) = physical_constant_qalc_name(token) {
        return Some(name);
    }
    if hashed {
        math_constant_qalc_name(token)
    } else {
        None
    }
}

/// Whether `token` names a curated Qalculate! mathematical or physical constant.
pub fn constant_token_supported(token: &str) -> bool {
    qalc_constant_name(token).is_some()
}

/// All bare canonical slugs, aliases, and supported math constant tokens.
pub fn supported_constant_tokens() -> Vec<&'static str> {
    let mut tokens = Vec::new();
    for constant in QALCULATE_CONSTANTS {
        tokens.push(constant.slug);
        tokens.push(constant.qalc_name);
        tokens.push(constant.preferred_alias);
        tokens.extend(constant.aliases.iter().copied());
    }
    tokens.extend(["inf", "oo", "infinity"]);
    tokens.sort_unstable();
    tokens.dedup();
    tokens
}

/// Build the explicit Qalculate! diagnostic for a disabled backend capability.
pub fn unsupported_diagnostic(feature: BackendFeature, span: Span) -> Diagnostic {
    unsupported_phrase(feature.label(), span)
}

fn unsupported_phrase(feature: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: {feature}; select SageMath in Settings for {feature}."
        ),
        hint: Some(format!("select SageMath in Settings for {feature}")),
    }
}

fn unsupported_unknown_call(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: unknown function `{name}`; select SageMath in Settings for advanced Sage-only helpers."
        ),
        hint: Some("use a supported Qalculate! function or select SageMath in Settings".to_string()),
    }
}

fn unsupported_call_form(name: &str, span: Span) -> Diagnostic {
    unsupported_phrase(&format!("{name}(...) argument form"), span)
}

fn unsupported_wrong_arity(name: &str, expected: &str, found: usize, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: {name}(...) expects {expected}, found {found}; select SageMath in Settings for {name}(...)."
        ),
        hint: Some(format!(
            "write {name}(...) with {expected}, or select SageMath in Settings"
        )),
    }
}

fn unsupported_bound_variable(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: bound variable `{name}`; use x, y, z, or n, or select SageMath in Settings for other bound variables."
        ),
        hint: Some(
            "use x, y, z, or n as the bound variable, or select SageMath in Settings".to_string(),
        ),
    }
}

fn unsupported_solve_form(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unsupported by Qalculate! backend: this solve(...) argument form (systems, equation lists, and variable lists are unsupported); select SageMath in Settings for solving equations.".to_string(),
        hint: Some(
            "write solve(equation) or solve(equation, x), or select SageMath in Settings for systems"
                .to_string(),
        ),
    }
}

fn unsupported_solve_unknowns(count: usize, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: solve(...) requires exactly one free unknown variable, found {count}; select SageMath in Settings for equation solving."
        ),
        hint: Some(
            "write solve(equation, x) with a single equation, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

fn unsupported_factor(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unsupported by Qalculate! backend: factor(...) is not supported; select SageMath in Settings for symbolic factorization.".to_string(),
        hint: Some(
            "use simplify or expand for automatic simplification, or select SageMath in Settings for factorization"
                .to_string(),
        ),
    }
}

fn unsupported_approx(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unsupported by Qalculate! backend: approx(...) argument form; select SageMath in Settings for numeric approximation.".to_string(),
        hint: Some("select SageMath in Settings for configurable numeric approximation".to_string()),
    }
}

fn unsupported_constant(name: &str, span: Span) -> Diagnostic {
    let label = format!("#{}", name.trim_start_matches('#'));
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: physical constant `{label}` is not in the Qalculate! catalog; select SageMath in Settings for physical constants."
        ),
        hint: Some(
            "use a supported Qalculate! physical constant or select SageMath in Settings".to_string(),
        ),
    }
}

fn unsupported_constant_declaration(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: constant declaration `{name} = const`; select SageMath in Settings for symbolic constant declarations."
        ),
        hint: Some(
            "assign a numeric or symbolic value instead, or select SageMath in Settings for constant declarations"
                .to_string(),
        ),
    }
}

fn unsafe_identifier(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: unsafe identifier `{name}`; select SageMath in Settings for symbolic evaluation."
        ),
        hint: Some(
            "use ASCII letters, digits, and underscores in variable names, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

fn reserved_assignment_name(name: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: reserved assignment name `{name}`; choose another name or select SageMath in Settings."
        ),
        hint: Some(
            "choose a different variable name such as `a` or `x`, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReservedIdentifierKind {
    Unit,
    Constant,
    Function,
}

impl ReservedIdentifierKind {
    fn label(self) -> &'static str {
        match self {
            ReservedIdentifierKind::Unit => "a Qalculate! unit",
            ReservedIdentifierKind::Constant => "a Qalculate! constant",
            ReservedIdentifierKind::Function => "a Qalculate! function",
        }
    }
}

fn reserved_identifier(name: &str, kind: ReservedIdentifierKind, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: `{name}` is reserved as {} and cannot be used as a free variable; use x, y, z, or n, assign a different name, or select SageMath in Settings for symbolic evaluation.",
            kind.label()
        ),
        hint: Some(
            "use x, y, z, or n, assign a different variable name, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

fn ambiguous_argument_order(call_name: &str, second: &str, fourth: &str, span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: format!(
            "unsupported by Qalculate! backend: ambiguous {call_name}(...) argument order: both `{second}` and `{fourth}` are bound variables; write {call_name}(expr, var, lower, upper) or {call_name}(expr, lower, upper, var) with unambiguous bounds, or select SageMath in Settings for {call_name}(...)."
        ),
        hint: Some(format!(
            "use non-variable bounds or an unambiguous argument order, or select SageMath in Settings for {call_name}(...)"
        )),
    }
}

fn incompatible_conversion(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unsupported by Qalculate! backend: incompatible units in conversion; select SageMath in Settings for cross-dimension unit conversions.".to_string(),
        hint: Some(
            "convert between compatible dimensions, or select SageMath in Settings".to_string(),
        ),
    }
}

fn incompatible_arithmetic(span: Span) -> Diagnostic {
    Diagnostic {
        span,
        message: "unsupported by Qalculate! backend: incompatible units in addition or subtraction; select SageMath in Settings for unit arithmetic.".to_string(),
        hint: Some(
            "add or subtract quantities with compatible dimensions, or select SageMath in Settings"
                .to_string(),
        ),
    }
}

/// Lower a friendly expression to explicit Qalculate! expression code.
pub fn expr_to_qalculate(expr: &Expr) -> Result<String, Diagnostic> {
    lower(expr)
}

/// Lower a complete friendly calculation for the Qalculate! backend.
pub fn calculation_to_qalculate(
    calculation: &Calculation,
) -> Result<(String, String, crate::mathlang::CalculationKind), Diagnostic> {
    match calculation {
        Calculation::Expression(expr) => {
            let code = lower(expr)?;
            Ok((
                code.clone(),
                code,
                crate::mathlang::CalculationKind::Expression,
            ))
        }
        Calculation::Assignment {
            name, value, span, ..
        } => {
            let name = validate_assignment_name(name, *span)?;
            if matches!(value, Expr::Ident { name, .. } if name == "const") {
                return Err(unsupported_constant_declaration(&name, *span));
            }
            let code = lower(value)?;
            Ok((
                format!("{name} = {code}"),
                code,
                crate::mathlang::CalculationKind::Assignment { name },
            ))
        }
        Calculation::ConstantDeclaration { name, span } => {
            Err(unsupported_constant_declaration(name, *span))
        }
        Calculation::RawSage { span, .. } => {
            Err(unsupported_diagnostic(BackendFeature::RawCode, *span))
        }
    }
}

fn lower(expr: &Expr) -> Result<String, Diagnostic> {
    match expr {
        Expr::Number { value, .. } => Ok(normalize_number_literal(value)),
        Expr::Ident { name, span } => ident_to_qalculate(name, *span),
        Expr::PhysicalConstant { name, span } => match physical_constant_qalc_name(name) {
            Some(qalc_name) => Ok(qalc_name.to_string()),
            None => Err(unsupported_constant(name, *span)),
        },
        Expr::Unary { op, expr, .. } => {
            let inner = maybe_paren(expr, PREC_UNARY)?;
            match op {
                UnaryOp::Neg => Ok(format!("-{inner}")),
                UnaryOp::Pos => Ok(format!("+{inner}")),
            }
        }
        Expr::Binary {
            op, lhs, rhs, span, ..
        } => binary_to_qalculate(*op, lhs, rhs, *span),
        Expr::Call { name, args, span } => call_to_qalculate(name, args, *span),
        Expr::Factorial { expr, .. } => Ok(format!("factorial({})", lower(expr)?)),
        Expr::Equation { lhs, rhs, .. } => Ok(format!("{} = {}", lower(lhs)?, lower(rhs)?)),
        Expr::Integral {
            integrand,
            var,
            lower: bound_lower,
            upper: bound_upper,
            span,
        } => {
            let var = validate_bound_variable(var, *span)?;
            match (bound_lower, bound_upper) {
                (None, None) => Ok(format!("integrate({})", lower(integrand)?)),
                (Some(lower_bound), Some(upper_bound)) => Ok(format!(
                    "integrate({}, {}, {}, {})",
                    lower(integrand)?,
                    lower(lower_bound)?,
                    lower(upper_bound)?,
                    var
                )),
                _ => Err(unsupported_call_form("integrate", *span)),
            }
        }
        Expr::Derivative {
            var, expr, span, ..
        } => {
            let var = validate_bound_variable(var, *span)?;
            Ok(format!("diff({}, {})", lower(expr)?, var))
        }
        Expr::Limit { span, .. } => Err(unsupported_call_form("limit", *span)),
        Expr::SumProduct {
            kind,
            expr,
            var,
            lower: bound_lower,
            upper: bound_upper,
            span,
        } => {
            let var = validate_bound_variable(var, *span)?;
            let name = match kind {
                SumKind::Sum => "sum",
                SumKind::Product => "product",
            };
            Ok(format!(
                "{}({}, {}, {}, {})",
                name,
                lower(expr)?,
                lower(bound_lower)?,
                lower(bound_upper)?,
                var
            ))
        }
        Expr::Plot { span, .. } => Err(unsupported_diagnostic(BackendFeature::Plots, *span)),
        Expr::Taylor { span, .. } => Err(unsupported_call_form("taylor", *span)),
        Expr::NInt { span, .. } => Err(unsupported_call_form("nint", *span)),
        Expr::FindRoot { span, .. } => Err(unsupported_call_form("find_root", *span)),
        Expr::NSolve { span, .. } => Err(unsupported_call_form("nsolve", *span)),
        Expr::Vector { span, .. } => Err(unsupported_diagnostic(BackendFeature::Vectors, *span)),
        Expr::Matrix { span, .. } => Err(unsupported_diagnostic(BackendFeature::Matrices, *span)),
        Expr::EquationList { span, .. } => Err(unsupported_phrase("equation lists", *span)),
        Expr::Prime { span, .. } => Err(unsupported_diagnostic(BackendFeature::Odes, *span)),
        Expr::Ode { span, .. } => Err(unsupported_diagnostic(BackendFeature::Odes, *span)),
        Expr::Pde { span, .. } => Err(unsupported_diagnostic(BackendFeature::Pdes, *span)),
        Expr::Transform { span, .. } => {
            Err(unsupported_diagnostic(BackendFeature::Transforms, *span))
        }
        Expr::Quantity { value, unit, .. } => quantity_to_qalculate(value, unit),
        Expr::UnitQuantity { unit, .. } => {
            let unit = unit_to_qalculate(unit);
            if unit == "1" {
                Ok("1".to_string())
            } else {
                Ok(format!("1 {unit}"))
            }
        }
        Expr::Conversion {
            expr, target, span, ..
        } => conversion_to_qalculate(expr, target, *span),
    }
}

fn binary_to_qalculate(
    op: BinaryOp,
    lhs: &Expr,
    rhs: &Expr,
    span: Span,
) -> Result<String, Diagnostic> {
    match op {
        BinaryOp::Add => {
            check_add_sub_dimensions(lhs, rhs, span)?;
            Ok(format!(
                "{}+{}",
                maybe_paren(lhs, PREC_ADD)?,
                maybe_paren(rhs, PREC_ADD)?
            ))
        }
        BinaryOp::Sub => {
            check_add_sub_dimensions(lhs, rhs, span)?;
            let rhs_rendered = if precedence(rhs) <= PREC_ADD {
                format!("({})", lower(rhs)?)
            } else {
                lower(rhs)?
            };
            Ok(format!("{}-{}", maybe_paren(lhs, PREC_ADD)?, rhs_rendered))
        }
        BinaryOp::Mul | BinaryOp::ImplicitMul => Ok(format!(
            "{}*{}",
            maybe_paren(lhs, PREC_MUL)?,
            maybe_paren(rhs, PREC_MUL)?
        )),
        BinaryOp::Div => {
            let rhs_rendered = if precedence(rhs) <= PREC_MUL {
                format!("({})", lower(rhs)?)
            } else {
                lower(rhs)?
            };
            Ok(format!("{}/{}", maybe_paren(lhs, PREC_MUL)?, rhs_rendered))
        }
        BinaryOp::Pow => {
            let base = if precedence(lhs) < PREC_ATOM {
                format!("({})", lower(lhs)?)
            } else {
                lower(lhs)?
            };
            let exponent = if precedence(rhs) < PREC_UNARY {
                format!("({})", lower(rhs)?)
            } else {
                lower(rhs)?
            };
            Ok(format!("{base}^{exponent}"))
        }
        BinaryOp::Cross => Err(unsupported_diagnostic(BackendFeature::Vectors, span)),
    }
}

fn check_add_sub_dimensions(lhs: &Expr, rhs: &Expr, span: Span) -> Result<(), Diagnostic> {
    if let (Some(left), Some(right)) = (expr_dimension(lhs), expr_dimension(rhs)) {
        if !left.compatible(&right) {
            return Err(incompatible_arithmetic(span));
        }
    }
    Ok(())
}

fn conversion_to_qalculate(
    inner: &Expr,
    target: &ConversionTarget,
    span: Span,
) -> Result<String, Diagnostic> {
    if let Some(source) = expr_dimension(inner) {
        match target {
            ConversionTarget::Base => {}
            ConversionTarget::Units(unit) => {
                if let Some(target_dimension) = composite_unit_dimension(unit) {
                    if !source.compatible(&target_dimension) {
                        return Err(incompatible_conversion(span));
                    }
                }
            }
        }
    }
    let rendered = lower(inner)?;
    match target {
        ConversionTarget::Base => Ok(format!("{rendered} to base")),
        ConversionTarget::Units(unit) => Ok(format!("{rendered} to {}", unit_to_qalculate(unit))),
    }
}

fn quantity_to_qalculate(value: &Expr, unit: &UnitExpr) -> Result<String, Diagnostic> {
    let unit_text = unit_to_qalculate(unit);
    if unit_text == "1" {
        return lower(value);
    }
    let value_text = if precedence(value) <= PREC_MUL {
        format!("({})", lower(value)?)
    } else {
        lower(value)?
    };
    Ok(format!("{value_text} {unit_text}"))
}

fn qalc_unit_name(id: &str) -> &str {
    match id {
        "degC" => "celsius",
        "degF" => "fahrenheit",
        "G" => "gauss",
        other => other,
    }
}

fn unit_atom(name: &str, numerator: i128, denominator: i64) -> String {
    if numerator == 1 && denominator == 1 {
        name.to_string()
    } else if denominator == 1 {
        format!("{name}^{numerator}")
    } else {
        format!("{name}^({numerator}/{denominator})")
    }
}

fn unit_to_qalculate(unit: &UnitExpr) -> String {
    let mut positive = Vec::new();
    let mut negative = Vec::new();
    for factor in &unit.factors {
        let name = qalc_unit_name(&factor.id);
        if factor.exponent.is_negative() {
            let magnitude = -i128::from(factor.exponent.numerator);
            negative.push(unit_atom(name, magnitude, factor.exponent.denominator));
        } else if !factor.exponent.is_zero() {
            positive.push(unit_atom(
                name,
                i128::from(factor.exponent.numerator),
                factor.exponent.denominator,
            ));
        }
    }
    if positive.is_empty() && negative.is_empty() {
        return "1".to_string();
    }
    if negative.is_empty() {
        return positive.join("*");
    }
    if positive.is_empty() {
        return unit
            .factors
            .iter()
            .map(|factor| {
                unit_atom(
                    qalc_unit_name(&factor.id),
                    i128::from(factor.exponent.numerator),
                    factor.exponent.denominator,
                )
            })
            .collect::<Vec<_>>()
            .join("*");
    }
    let numerator = positive.join("*");
    if negative.len() > 1 {
        format!("{numerator}/({})", negative.join("*"))
    } else {
        format!("{numerator}/{}", negative[0])
    }
}

fn maybe_paren(expr: &Expr, parent_prec: u8) -> Result<String, Diagnostic> {
    let rendered = lower(expr)?;
    if precedence(expr) < parent_prec {
        Ok(format!("({rendered})"))
    } else {
        Ok(rendered)
    }
}

fn precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::Binary { op, .. } => match op {
            BinaryOp::Add | BinaryOp::Sub => PREC_ADD,
            BinaryOp::Mul | BinaryOp::ImplicitMul | BinaryOp::Div | BinaryOp::Cross => PREC_MUL,
            BinaryOp::Pow => PREC_POW,
        },
        Expr::Unary { .. } => PREC_UNARY,
        Expr::Equation { .. } | Expr::Conversion { .. } => 0,
        Expr::Call { name, args, .. } => match name.as_str() {
            "rect" => PREC_ADD,
            "polar" => PREC_MUL,
            "log" if args.len() == 2 => PREC_MUL,
            "falling_factorial" | "rising_factorial" | "multinomial" => PREC_MUL,
            "simplify" | "expand" => args.first().map(precedence).unwrap_or(PREC_ATOM),
            _ => PREC_ATOM,
        },
        Expr::Number { .. }
        | Expr::Ident { .. }
        | Expr::PhysicalConstant { .. }
        | Expr::Factorial { .. }
        | Expr::Integral { .. }
        | Expr::Derivative { .. }
        | Expr::Limit { .. }
        | Expr::SumProduct { .. }
        | Expr::Plot { .. }
        | Expr::Taylor { .. }
        | Expr::NInt { .. }
        | Expr::FindRoot { .. }
        | Expr::NSolve { .. }
        | Expr::Vector { .. }
        | Expr::Matrix { .. }
        | Expr::EquationList { .. }
        | Expr::Prime { .. }
        | Expr::Ode { .. }
        | Expr::Pde { .. }
        | Expr::Transform { .. } => PREC_ATOM,
        // Rendered as implicit multiplication, which Qalculate! binds looser
        // than explicit multiplication, division, and powers.
        Expr::Quantity { .. } | Expr::UnitQuantity { .. } => PREC_QUANTITY,
    }
}

fn call_to_qalculate(name: &str, args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match name {
        "sin" => unary_call(name, args, span, "sin"),
        "cos" => unary_call(name, args, span, "cos"),
        "tan" => unary_call(name, args, span, "tan"),
        "cot" => unary_call(name, args, span, "cot"),
        "sec" => unary_call(name, args, span, "sec"),
        "csc" => unary_call(name, args, span, "csc"),
        "asin" | "arcsin" => unary_call(name, args, span, "asin"),
        "acos" | "arccos" => unary_call(name, args, span, "acos"),
        "atan" | "arctan" => unary_call(name, args, span, "atan"),
        "sinh" => unary_call(name, args, span, "sinh"),
        "cosh" => unary_call(name, args, span, "cosh"),
        "tanh" => unary_call(name, args, span, "tanh"),
        "asinh" => unary_call(name, args, span, "asinh"),
        "acosh" => unary_call(name, args, span, "acosh"),
        "atanh" => unary_call(name, args, span, "atanh"),
        "ln" => unary_call(name, args, span, "ln"),
        "log" => match args {
            [arg] => Ok(format!("ln({})", lower(arg)?)),
            [arg, base] => Ok(format!("ln({})/ln({})", lower(arg)?, lower(base)?)),
            _ => Err(unsupported_wrong_arity(
                "log",
                "1 or 2 arguments",
                args.len(),
                span,
            )),
        },
        "exp" => unary_call(name, args, span, "exp"),
        "sqrt" => unary_call(name, args, span, "sqrt"),
        "abs" => unary_call(name, args, span, "abs"),
        "round" => unary_call(name, args, span, "round"),
        "floor" => unary_call(name, args, span, "floor"),
        "ceil" => unary_call(name, args, span, "ceil"),
        "sgn" => unary_call(name, args, span, "sgn"),
        "gamma" => unary_call(name, args, span, "gamma"),
        "erf" => unary_call(name, args, span, "erf"),
        "conjugate" | "conj" => unary_call(name, args, span, "conj"),
        "real_part" | "re" => unary_call(name, args, span, "re"),
        "imag_part" | "im" => unary_call(name, args, span, "im"),
        "arg" => unary_call(name, args, span, "arg"),
        "polar" => match args {
            [radius, angle] => {
                let radius = maybe_paren(radius, PREC_MUL)?;
                let angle = maybe_paren(angle, PREC_MUL)?;
                Ok(format!("{radius}*exp(i*{angle})"))
            }
            _ => Err(unsupported_wrong_arity(
                "polar",
                "2 arguments",
                args.len(),
                span,
            )),
        },
        "rect" => match args {
            [radius, angle] => {
                let radius = maybe_paren(radius, PREC_MUL)?;
                let angle = lower(angle)?;
                Ok(format!("{radius}*cos({angle})+i*{radius}*sin({angle})"))
            }
            _ => Err(unsupported_wrong_arity(
                "rect",
                "2 arguments",
                args.len(),
                span,
            )),
        },
        "gcd" | "lcm" => variadic_call(name, args, span, name, 2),
        "mod" => binary_call(name, args, span, "mod"),
        "binom" | "choose" => binary_call(name, args, span, "comb"),
        "perm" | "arrangements" => binary_call(name, args, span, "perm"),
        "factorial" | "Factorial" => unary_call(name, args, span, "factorial"),
        "falling_factorial" => match args {
            [n, k] => {
                let n_rendered = lower(n)?;
                let difference = binary_to_qalculate(BinaryOp::Sub, n, k, span)?;
                Ok(format!("factorial({n_rendered})/factorial({difference})"))
            }
            _ => Err(unsupported_wrong_arity(
                name,
                "2 arguments",
                args.len(),
                span,
            )),
        },
        "rising_factorial" => match args {
            [n, k] => {
                let n_rendered = lower(n)?;
                let sum = binary_to_qalculate(BinaryOp::Add, n, k, span)?;
                Ok(format!("gamma({sum})/gamma({n_rendered})"))
            }
            _ => Err(unsupported_wrong_arity(
                name,
                "2 arguments",
                args.len(),
                span,
            )),
        },
        "multinomial" => multinomial_to_qalculate(args, span),
        "simplify" | "expand" => match args {
            [arg] => lower(arg),
            _ => Err(unsupported_wrong_arity(
                name,
                "1 argument",
                args.len(),
                span,
            )),
        },
        "approx" => Err(unsupported_approx(span)),
        "factor" => Err(unsupported_factor(span)),
        "solve" => solve_to_qalculate(args, span),
        "diff" => match args {
            [expr, var] => {
                let body = lower(expr)?;
                let var = bound_variable_argument("diff", var)?;
                Ok(format!("diff({body}, {var})"))
            }
            _ => Err(unsupported_wrong_arity(
                "diff",
                "2 arguments",
                args.len(),
                span,
            )),
        },
        "integrate" => integrate_to_qalculate(args, span),
        "sum" | "product" => sum_product_call(name, args, span),
        "limit" | "taylor" | "nint" | "find_root" | "nsolve" => {
            Err(unsupported_call_form(name, span))
        }
        "plot" => Err(unsupported_diagnostic(BackendFeature::Plots, span)),
        "steps" => Err(unsupported_diagnostic(
            BackendFeature::AdvancedHelpers,
            span,
        )),
        "dot" | "cross" | "norm" | "grad" | "div" | "curl" | "laplacian" | "vector" => {
            Err(unsupported_diagnostic(BackendFeature::Vectors, span))
        }
        "physical_constant" | "physical_constants" => Err(unsupported_diagnostic(
            BackendFeature::PhysicalConstants,
            span,
        )),
        "normal"
        | "gaussian"
        | "normal_cdf"
        | "normal_mean"
        | "normal_variance"
        | "normal_stddev"
        | "binomial"
        | "binomial_cdf"
        | "binomial_mean"
        | "binomial_variance"
        | "binomial_stddev"
        | "poisson"
        | "poisson_cdf"
        | "poisson_mean"
        | "poisson_variance"
        | "poisson_stddev"
        | "exponential"
        | "exponential_cdf"
        | "exponential_mean"
        | "exponential_variance"
        | "exponential_stddev"
        | "uniform"
        | "uniform_cdf"
        | "uniform_mean"
        | "uniform_variance"
        | "uniform_stddev"
        | "geometric"
        | "geometric_cdf"
        | "geometric_mean"
        | "geometric_variance"
        | "geometric_stddev" => Err(unsupported_diagnostic(BackendFeature::Distributions, span)),
        "mean" | "variance" | "stddev" => {
            Err(unsupported_diagnostic(BackendFeature::Statistics, span))
        }
        "boltzmann" | "fermi_dirac" | "bose_einstein" | "maxwell_boltzmann" | "partition" => Err(
            unsupported_diagnostic(BackendFeature::AdvancedHelpers, span),
        ),
        "laplace" | "inverse_laplace" | "fourier" | "inverse_fourier" => {
            Err(unsupported_diagnostic(BackendFeature::Transforms, span))
        }
        "det" | "transpose" | "inverse" | "rank" | "trace" | "rref" | "eigenvalues"
        | "eigenvectors" | "charpoly" => {
            Err(unsupported_diagnostic(BackendFeature::Matrices, span))
        }
        _ => Err(unsupported_unknown_call(name, span)),
    }
}

fn unary_call(name: &str, args: &[Expr], span: Span, target: &str) -> Result<String, Diagnostic> {
    match args {
        [arg] => Ok(format!("{target}({})", lower(arg)?)),
        _ => Err(unsupported_wrong_arity(
            name,
            "1 argument",
            args.len(),
            span,
        )),
    }
}

fn binary_call(name: &str, args: &[Expr], span: Span, target: &str) -> Result<String, Diagnostic> {
    match args {
        [left, right] => Ok(format!("{target}({}, {})", lower(left)?, lower(right)?)),
        _ => Err(unsupported_wrong_arity(
            name,
            "2 arguments",
            args.len(),
            span,
        )),
    }
}

fn variadic_call(
    name: &str,
    args: &[Expr],
    span: Span,
    target: &str,
    minimum: usize,
) -> Result<String, Diagnostic> {
    if args.len() < minimum {
        return Err(unsupported_wrong_arity(
            name,
            &format!("at least {minimum} arguments"),
            args.len(),
            span,
        ));
    }
    Ok(format!("{target}({})", join_args(args)?))
}

fn multinomial_to_qalculate(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    if args.len() < 2 {
        return Err(unsupported_wrong_arity(
            "multinomial",
            "at least 2 arguments",
            args.len(),
            span,
        ));
    }
    let mut sum_terms = Vec::with_capacity(args.len());
    let mut denominators = Vec::with_capacity(args.len());
    for arg in args {
        let rendered = lower(arg)?;
        if precedence(arg) < PREC_ADD {
            sum_terms.push(format!("({rendered})"));
        } else {
            sum_terms.push(rendered.clone());
        }
        denominators.push(format!("factorial({rendered})"));
    }
    Ok(format!(
        "factorial({})/({})",
        sum_terms.join("+"),
        denominators.join("*")
    ))
}

fn integrate_to_qalculate(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [integrand] => Ok(format!("integrate({})", lower(integrand)?)),
        [integrand, variable] => {
            bound_variable_argument("integrate", variable)?;
            Ok(format!("integrate({})", lower(integrand)?))
        }
        [integrand, second, third, fourth] => {
            let second_var = bound_identifier(second);
            let fourth_var = bound_identifier(fourth);
            match (second_var, fourth_var) {
                (Some(var), None) => Ok(format!(
                    "integrate({}, {}, {}, {})",
                    lower(integrand)?,
                    lower(third)?,
                    lower(fourth)?,
                    var
                )),
                (None, Some(var)) => Ok(format!(
                    "integrate({}, {}, {}, {})",
                    lower(integrand)?,
                    lower(second)?,
                    lower(third)?,
                    var
                )),
                (Some(second_var), Some(fourth_var)) => Err(ambiguous_argument_order(
                    "integrate",
                    second_var,
                    fourth_var,
                    span,
                )),
                (None, None) => Err(unsupported_call_form("integrate", span)),
            }
        }
        _ => Err(unsupported_wrong_arity(
            "integrate",
            "1, 2, or 4 arguments",
            args.len(),
            span,
        )),
    }
}

fn sum_product_call(name: &str, args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [expr, second, third, fourth] => {
            let second_var = bound_identifier(second);
            let fourth_var = bound_identifier(fourth);
            match (second_var, fourth_var) {
                (Some(var), None) => Ok(format!(
                    "{name}({}, {}, {}, {})",
                    lower(expr)?,
                    lower(third)?,
                    lower(fourth)?,
                    var
                )),
                (None, Some(var)) => Ok(format!(
                    "{name}({}, {}, {}, {})",
                    lower(expr)?,
                    lower(second)?,
                    lower(third)?,
                    var
                )),
                (Some(second_var), Some(fourth_var)) => {
                    Err(ambiguous_argument_order(name, second_var, fourth_var, span))
                }
                (None, None) => Err(unsupported_call_form(name, span)),
            }
        }
        _ => Err(unsupported_wrong_arity(
            name,
            "4 arguments",
            args.len(),
            span,
        )),
    }
}

fn solve_to_qalculate(args: &[Expr], span: Span) -> Result<String, Diagnostic> {
    match args {
        [equation] => {
            if !matches!(equation, Expr::Equation { .. }) {
                return Err(unsupported_solve_form(span));
            }
            let unknown_count = free_unknown_count(equation);
            if unknown_count != 1 {
                return Err(unsupported_solve_unknowns(unknown_count, span));
            }
            Ok(format!("solve({})", lower(equation)?))
        }
        [equation, variable] => {
            if !matches!(equation, Expr::Equation { .. }) {
                return Err(unsupported_solve_form(span));
            }
            let var = match variable {
                Expr::Ident { name, .. } if is_supported_bound_variable(name) => name.clone(),
                Expr::Ident { name, span } => return Err(unsupported_bound_variable(name, *span)),
                _ => return Err(unsupported_solve_form(span)),
            };
            Ok(format!("solve({}, {var})", lower(equation)?))
        }
        _ => Err(unsupported_solve_form(span)),
    }
}

fn free_unknown_count(expr: &Expr) -> usize {
    crate::mathlang::expression_free_variables(expr)
        .into_iter()
        .filter(|(name, _)| !is_imaginary_unit_name(name))
        .count()
}

fn bound_variable_argument(call_name: &str, expr: &Expr) -> Result<String, Diagnostic> {
    match expr {
        Expr::Ident { name, span } if is_supported_bound_variable(name) => Ok(name.clone()),
        Expr::Ident { name, span } => Err(unsupported_bound_variable(name, *span)),
        _ => Err(unsupported_call_form(call_name, expr.span())),
    }
}

fn bound_identifier(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Ident { name, .. } if is_supported_bound_variable(name) => Some(name.as_str()),
        _ => None,
    }
}

fn validate_bound_variable(var: &str, span: Span) -> Result<String, Diagnostic> {
    if is_supported_bound_variable(var) {
        Ok(var.to_string())
    } else {
        Err(unsupported_bound_variable(var, span))
    }
}

fn is_supported_bound_variable(name: &str) -> bool {
    BOUND_VARIABLES.contains(&name)
}

fn join_args(args: &[Expr]) -> Result<String, Diagnostic> {
    let mut rendered = Vec::with_capacity(args.len());
    for arg in args {
        rendered.push(lower(arg)?);
    }
    Ok(rendered.join(", "))
}

fn qalc_reserved_identifier_kind(name: &str) -> Option<ReservedIdentifierKind> {
    if QALCULATE_CONSTANTS
        .iter()
        .filter(|constant| constant.is_physical)
        .any(|constant| matches_constant(constant, name))
    {
        return Some(ReservedIdentifierKind::Constant);
    }
    if resolve_unit_dimension(name).is_some()
        || canonicalize_unit_spelling(name).is_some()
        || matches!(name, "celsius" | "fahrenheit" | "gauss")
    {
        return Some(ReservedIdentifierKind::Unit);
    }
    if QALCULATE_FUNCTIONS
        .iter()
        .any(|function| function.eq_ignore_ascii_case(name))
    {
        return Some(ReservedIdentifierKind::Function);
    }
    None
}

fn ident_to_qalculate(name: &str, span: Span) -> Result<String, Diagnostic> {
    if let Some(qalc_name) = math_constant_qalc_name(name) {
        return Ok(qalc_name.to_string());
    }
    if NAMED_SAGE_CONSTANTS.contains(&name) {
        return Err(unsupported_phrase(&format!("constant `{name}`"), span));
    }
    validate_identifier(name, span)?;
    if let Some(kind) = qalc_reserved_identifier_kind(name) {
        return Err(reserved_identifier(name, kind, span));
    }
    Ok(name.to_string())
}

fn validate_assignment_name(name: &str, span: Span) -> Result<String, Diagnostic> {
    validate_identifier(name, span)?;
    if is_reserved_assignment_name(name) {
        Err(reserved_assignment_name(name, span))
    } else {
        Ok(name.to_string())
    }
}

fn is_reserved_assignment_name(name: &str) -> bool {
    name == "const"
        || is_reserved_constant_name(name)
        || qalc_constant_name(name).is_some()
        || QALCULATE_CONSTANTS
            .iter()
            .any(|constant| constant.qalc_name == name)
        || qalc_reserved_identifier_kind(name).is_some()
}

fn validate_identifier(name: &str, span: Span) -> Result<String, Diagnostic> {
    if is_valid_identifier(name) {
        Ok(name.to_string())
    } else {
        Err(unsafe_identifier(name, span))
    }
}

fn is_valid_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        }
        _ => false,
    }
}

fn normalize_number_literal(value: &str) -> String {
    let split = value.find(['.', 'e', 'E']).unwrap_or(value.len());
    let (integer_part, suffix) = value.split_at(split);
    if integer_part.is_empty() {
        return format!("0{value}");
    }
    if !integer_part.bytes().all(|byte| byte.is_ascii_digit()) {
        return value.to_string();
    }
    let trimmed = integer_part.trim_start_matches('0');
    let integer_part = if trimmed.is_empty() { "0" } else { trimmed };
    format!("{integer_part}{suffix}")
}

#[cfg(test)]
#[path = "qalculate_tests.rs"]
mod tests;
