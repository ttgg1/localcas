//! Unit picker rows and pure AST dimension inference.

use crate::assist::{AssistKind, AssistRow};
use crate::mathlang::ast::{BinaryOp, ConversionTarget, Expr, UnaryOp};
pub use crate::mathlang::units::UnitTokenMetadata;
use crate::mathlang::units::{
    canonicalize_unit_spelling, composite_unit_dimension, unit_token_metadata, UnitDimension,
    UnitExponent, UnitMetadata, UNIT_ALIASES, UNIT_METADATA,
};

struct ExtraUnit {
    expr: &'static str,
    display: &'static str,
    family: &'static str,
    description: &'static str,
    dimension: UnitDimension,
    common_rank: u8,
    meta_note: &'static str,
}

const EXTRA_UNITS: &[ExtraUnit] = &[
    ExtraUnit {
        expr: "km",
        display: "km",
        family: "Length",
        description: "Length (kilometre)",
        dimension: UnitDimension::LENGTH,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "cm",
        display: "cm",
        family: "Length",
        description: "Length (centimetre)",
        dimension: UnitDimension::LENGTH,
        common_rank: 2,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "mm",
        display: "mm",
        family: "Length",
        description: "Length (millimetre)",
        dimension: UnitDimension::LENGTH,
        common_rank: 3,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "um",
        display: "um",
        family: "Length",
        description: "Length (micrometre)",
        dimension: UnitDimension::LENGTH,
        common_rank: 8,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "nm",
        display: "nm",
        family: "Length",
        description: "Length (nanometre)",
        dimension: UnitDimension::LENGTH,
        common_rank: 9,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "mg",
        display: "mg",
        family: "Mass",
        description: "Mass (milligram)",
        dimension: UnitDimension::MASS,
        common_rank: 2,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "ms",
        display: "ms",
        family: "Time",
        description: "Time (millisecond)",
        dimension: UnitDimension::TIME,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "us",
        display: "us",
        family: "Time",
        description: "Time (microsecond)",
        dimension: UnitDimension::TIME,
        common_rank: 2,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "ns",
        display: "ns",
        family: "Time",
        description: "Time (nanosecond)",
        dimension: UnitDimension::TIME,
        common_rank: 3,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "mA",
        display: "mA",
        family: "Current",
        description: "Current (milliampere)",
        dimension: UnitDimension::CURRENT,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "mmol",
        display: "mmol",
        family: "Amount",
        description: "Amount (millimole)",
        dimension: UnitDimension::AMOUNT,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "kHz",
        display: "kHz",
        family: "Frequency",
        description: "Frequency (kilohertz)",
        dimension: UnitDimension::FREQUENCY,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "MHz",
        display: "MHz",
        family: "Frequency",
        description: "Frequency (megahertz)",
        dimension: UnitDimension::FREQUENCY,
        common_rank: 2,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "keV",
        display: "keV",
        family: "Energy",
        description: "Energy (kiloelectronvolt)",
        dimension: UnitDimension::ENERGY,
        common_rank: 2,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "MeV",
        display: "MeV",
        family: "Energy",
        description: "Energy (megaelectronvolt)",
        dimension: UnitDimension::ENERGY,
        common_rank: 3,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "GeV",
        display: "GeV",
        family: "Energy",
        description: "Energy (gigaelectronvolt)",
        dimension: UnitDimension::ENERGY,
        common_rank: 4,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "kWh",
        display: "kWh",
        family: "Energy",
        description: "Energy (kilowatt-hour)",
        dimension: UnitDimension::ENERGY,
        common_rank: 7,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "kPa",
        display: "kPa",
        family: "Pressure",
        description: "Pressure (kilopascal)",
        dimension: UnitDimension::PRESSURE,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "kW",
        display: "kW",
        family: "Power",
        description: "Power (kilowatt)",
        dimension: UnitDimension::POWER,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "MW",
        display: "MW",
        family: "Power",
        description: "Power (megawatt)",
        dimension: UnitDimension::POWER,
        common_rank: 2,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "mV",
        display: "mV",
        family: "Voltage",
        description: "Voltage (millivolt)",
        dimension: UnitDimension::VOLTAGE,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "kV",
        display: "kV",
        family: "Voltage",
        description: "Voltage (kilovolt)",
        dimension: UnitDimension::VOLTAGE,
        common_rank: 2,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "mL",
        display: "mL",
        family: "Volume",
        description: "Volume (millilitre)",
        dimension: UnitDimension::VOLUME,
        common_rank: 1,
        meta_note: "prefixed",
    },
    ExtraUnit {
        expr: "m/s",
        display: "m/s",
        family: "Speed",
        description: "Speed (metre per second)",
        dimension: UnitDimension::VELOCITY,
        common_rank: 0,
        meta_note: "compound",
    },
    ExtraUnit {
        expr: "km/h",
        display: "km/h",
        family: "Speed",
        description: "Speed (kilometre per hour)",
        dimension: UnitDimension::VELOCITY,
        common_rank: 1,
        meta_note: "compound",
    },
    ExtraUnit {
        expr: "m/s^2",
        display: "m/s^2",
        family: "Acceleration",
        description: "Acceleration (metre per second squared)",
        dimension: UnitDimension::ACCELERATION,
        common_rank: 0,
        meta_note: "compound",
    },
];

struct PickerEntry {
    insert_text: String,
    display: String,
    detail: String,
    signature: String,
    description: String,
    example: String,
    meta: String,
    group: String,
    family: String,
    dimension: UnitDimension,
    common_rank: Option<u8>,
    search_terms: Vec<String>,
}

impl PickerEntry {
    fn from_metadata(metadata: &UnitMetadata) -> Self {
        let mut search_terms = vec![
            metadata.id.to_string(),
            metadata.symbol.to_string(),
            metadata.display_name.to_string(),
            metadata.family.to_string(),
            metadata.description.to_string(),
        ];
        search_terms.extend(
            UNIT_ALIASES
                .iter()
                .filter(|(_, target)| *target == metadata.id)
                .map(|(alias, _)| (*alias).to_string()),
        );
        let prefix_note = if metadata.prefixable {
            "prefixable"
        } else {
            "not prefixable"
        };
        Self {
            insert_text: metadata.id.to_string(),
            display: metadata.symbol.to_string(),
            detail: metadata.description.to_string(),
            signature: metadata.id.to_string(),
            description: metadata.description.to_string(),
            example: format!("5 {}", metadata.id),
            meta: format!("{} · {}", metadata.family, prefix_note),
            group: metadata.family.to_string(),
            family: metadata.family.to_string(),
            dimension: metadata.dimension,
            common_rank: metadata.common_rank,
            search_terms,
        }
    }

    fn from_extra(spec: &ExtraUnit) -> Self {
        Self {
            insert_text: spec.expr.to_string(),
            display: spec.display.to_string(),
            detail: spec.description.to_string(),
            signature: spec.expr.to_string(),
            description: spec.description.to_string(),
            example: format!("5 {}", spec.expr),
            meta: format!("{} · {}", spec.family, spec.meta_note),
            group: spec.family.to_string(),
            family: spec.family.to_string(),
            dimension: spec.dimension,
            common_rank: Some(spec.common_rank),
            search_terms: vec![
                spec.expr.to_string(),
                spec.display.to_string(),
                spec.family.to_string(),
                spec.description.to_string(),
            ],
        }
    }

    fn into_row(self) -> AssistRow {
        AssistRow {
            kind: AssistKind::Unit,
            insert_text: self.insert_text,
            display: self.display,
            detail: self.detail,
            signature: self.signature,
            description: self.description,
            example: self.example,
            meta: self.meta,
            group: Some(self.group),
        }
    }
}

fn match_tier(
    terms: &[String],
    insert_text: &str,
    query_lower: &str,
    canonical_query: Option<&str>,
) -> Option<u8> {
    if query_lower.is_empty() {
        return Some(2);
    }
    if canonical_query.is_some_and(|canonical| canonical == insert_text) {
        return Some(0);
    }
    let mut best = 3u8;
    for term in terms {
        let term = term.to_lowercase();
        if term == query_lower {
            return Some(0);
        }
        if term.starts_with(query_lower) {
            best = best.min(1);
        } else if term.contains(query_lower) {
            best = best.min(2);
        }
    }
    (best < 3).then_some(best)
}

/// Resolve one unit token to the metadata needed for inline display.
///
/// Accepts canonical unit ids, aliases/normalized spellings, allowed
/// immediate SI-prefixed forms, and curated prefixed/compound entries from
/// [`EXTRA_UNITS`]. Rejects unknown tokens, conversion keywords (`to`, `base`,
/// `optimal`), compound expressions not in the curated extras, and prefixed
/// forms whose base unit is not prefixable.
pub fn unit_for_token(token: &str) -> Option<UnitTokenMetadata> {
    let trimmed = token.trim();
    if trimmed.is_empty()
        || trimmed.chars().any(char::is_whitespace)
        || matches!(trimmed, "to" | "base" | "optimal")
    {
        return None;
    }
    if let Some(spec) = EXTRA_UNITS
        .iter()
        .find(|spec| spec.expr == trimmed || spec.display == trimmed)
    {
        let derived = unit_token_metadata(spec.expr);
        let display_name = derived
            .map(|metadata| metadata.display_name)
            .unwrap_or_else(|| {
                spec.description
                    .split_once(" (")
                    .map(|(_, name)| name.trim_end_matches(')').to_string())
                    .unwrap_or_else(|| spec.description.to_string())
            });
        return Some(UnitTokenMetadata {
            id: spec.expr.to_string(),
            display_name,
            description: spec.description.to_string(),
            family: spec.family,
            dimension: spec.dimension,
            prefixable: false,
        });
    }
    unit_token_metadata(trimmed)
}

/// Build unit picker rows, optionally restricted to a compatible dimension.
///
/// An empty query returns every allowed row. Non-empty queries match
/// case-insensitively across ids/symbols, aliases/display names, families, and
/// descriptions, ranking exact and prefix matches ahead of substring matches.
pub fn unit_picker_rows(query: &str, dimension: Option<UnitDimension>) -> Vec<AssistRow> {
    let trimmed_query = query.trim();
    let query_lower = trimmed_query.to_lowercase();
    let canonical_query = canonicalize_unit_spelling(trimmed_query)
        .or_else(|| canonicalize_unit_spelling(&query_lower));
    let filter_by_dimension = dimension.is_some();
    let mut ranked: Vec<(u8, PickerEntry)> = Vec::new();

    for metadata in UNIT_METADATA {
        let entry = PickerEntry::from_metadata(metadata);
        if dimension.is_some_and(|required| !entry.dimension.compatible(&required)) {
            continue;
        }
        if let Some(tier) = match_tier(
            &entry.search_terms,
            &entry.insert_text,
            &query_lower,
            canonical_query.as_deref(),
        ) {
            ranked.push((tier, entry));
        }
    }
    for spec in EXTRA_UNITS {
        let entry = PickerEntry::from_extra(spec);
        if dimension.is_some_and(|required| !entry.dimension.compatible(&required)) {
            continue;
        }
        if let Some(tier) = match_tier(
            &entry.search_terms,
            &entry.insert_text,
            &query_lower,
            canonical_query.as_deref(),
        ) {
            ranked.push((tier, entry));
        }
    }

    ranked.sort_by(|(left_tier, left), (right_tier, right)| {
        let rank = |entry: &PickerEntry| entry.common_rank.unwrap_or(u8::MAX);
        left_tier
            .cmp(right_tier)
            .then_with(|| {
                if filter_by_dimension {
                    rank(left)
                        .cmp(&rank(right))
                        .then_with(|| left.family.cmp(&right.family))
                } else {
                    left.family
                        .cmp(&right.family)
                        .then_with(|| rank(left).cmp(&rank(right)))
                }
            })
            .then_with(|| left.insert_text.cmp(&right.insert_text))
    });

    ranked
        .into_iter()
        .map(|(_, entry)| entry.into_row())
        .collect()
}

/// Infer a physical dimension from a parsed expression without evaluating it.
///
/// Unknown identifiers, physical constants, non-numeric expressions, and
/// incompatible arithmetic return `None` rather than guessing a category.
pub fn expr_dimension(expr: &Expr) -> Option<UnitDimension> {
    match expr {
        Expr::Number { .. } => Some(UnitDimension::DIMENSIONLESS),
        Expr::Ident { .. } | Expr::PhysicalConstant { .. } => None,
        Expr::Unary { expr, .. } => expr_dimension(expr),
        Expr::Binary { op, lhs, rhs, .. } => match op {
            BinaryOp::Add | BinaryOp::Sub => {
                let left = expr_dimension(lhs)?;
                let right = expr_dimension(rhs)?;
                left.compatible(&right).then_some(left)
            }
            BinaryOp::Mul | BinaryOp::ImplicitMul => {
                let left = expr_dimension(lhs)?;
                let right = expr_dimension(rhs)?;
                left.multiply(&right)
            }
            BinaryOp::Div => {
                let left = expr_dimension(lhs)?;
                let right = expr_dimension(rhs)?;
                left.divided_by(&right)
            }
            BinaryOp::Pow => {
                let base = expr_dimension(lhs)?;
                let exponent = numeric_exponent(rhs)?;
                base.pow(exponent)
            }
            BinaryOp::Cross => None,
        },
        Expr::Call { name, args, .. } => call_dimension(name, args),
        Expr::Quantity { value, unit, .. } => {
            let value_dimension = expr_dimension(value)?;
            let unit_dimension = composite_unit_dimension(unit)?;
            value_dimension.multiply(&unit_dimension)
        }
        Expr::UnitQuantity { unit, .. } => composite_unit_dimension(unit),
        Expr::Conversion { expr, target, .. } => {
            let source = expr_dimension(expr)?;
            match target {
                ConversionTarget::Base => Some(source),
                ConversionTarget::Units(unit) => {
                    let target = composite_unit_dimension(unit)?;
                    source.compatible(&target).then_some(source)
                }
            }
        }
        Expr::Factorial { expr, .. } => {
            let dimension = expr_dimension(expr)?;
            dimension.is_dimensionless().then_some(dimension)
        }
        Expr::Equation { .. }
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
        | Expr::Transform { .. } => None,
    }
}

fn call_dimension(name: &str, args: &[Expr]) -> Option<UnitDimension> {
    if args.len() != 1 {
        return None;
    }
    let argument = expr_dimension(&args[0])?;
    match name {
        "sqrt" => argument.pow(UnitExponent::new(1, 2)?),
        "abs" => Some(argument),
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "exp"
        | "log" | "ln" | "log10" | "floor" | "ceil" | "round" | "sgn" => argument
            .is_dimensionless()
            .then_some(UnitDimension::DIMENSIONLESS),
        _ => None,
    }
}

fn numeric_exponent(expr: &Expr) -> Option<UnitExponent> {
    match expr {
        Expr::Number { value, .. } => parse_number_exponent(value),
        Expr::Unary { op, expr, .. } => {
            let exponent = numeric_exponent(expr)?;
            match op {
                UnaryOp::Neg => {
                    UnitExponent::new(exponent.numerator.checked_neg()?, exponent.denominator)
                }
                UnaryOp::Pos => Some(exponent),
            }
        }
        Expr::Binary {
            op: BinaryOp::Mul,
            lhs,
            rhs,
            ..
        } => {
            let left = numeric_exponent(lhs)?;
            let right = numeric_exponent(rhs)?;
            UnitExponent::new(
                left.numerator.checked_mul(right.numerator)?,
                left.denominator.checked_mul(right.denominator)?,
            )
        }
        Expr::Binary {
            op: BinaryOp::Div,
            lhs,
            rhs,
            ..
        } => {
            let left = numeric_exponent(lhs)?;
            let right = numeric_exponent(rhs)?;
            UnitExponent::new(
                left.numerator.checked_mul(right.denominator)?,
                left.denominator.checked_mul(right.numerator)?,
            )
        }
        _ => None,
    }
}

fn parse_number_exponent(raw: &str) -> Option<UnitExponent> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let (mantissa, exponent) = match raw.find(['e', 'E']) {
        Some(index) => {
            let exponent = raw[index + 1..].parse::<i32>().ok()?;
            (&raw[..index], exponent)
        }
        None => (raw, 0),
    };
    let (digits, fractional_digits) = match mantissa.split_once('.') {
        Some((whole, fraction)) => {
            if whole.is_empty() || fraction.is_empty() {
                return None;
            }
            (format!("{whole}{fraction}"), fraction.len())
        }
        None => (mantissa.to_string(), 0),
    };
    if !digits.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let mut numerator = digits.parse::<i64>().ok()?;
    let mut denominator = 10i64.checked_pow(u32::try_from(fractional_digits).ok()?)?;
    if exponent >= 0 {
        numerator = numerator.checked_mul(10i64.checked_pow(u32::try_from(exponent).ok()?)?)?;
    } else {
        denominator = denominator.checked_mul(10i64.checked_pow(exponent.unsigned_abs())?)?;
    }
    UnitExponent::new(numerator, denominator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathlang::ast::Calculation;
    use crate::mathlang::parser::parse;
    use crate::mathlang::units::resolve_unit_dimension;

    fn parsed_expr(input: &str) -> Expr {
        match parse(input).unwrap_or_else(|errors| panic!("{input}: {errors:?}")) {
            Calculation::Expression(expr) => expr,
            other => panic!("{input}: expected expression, got {other:?}"),
        }
    }

    fn dimension_of(input: &str) -> Option<UnitDimension> {
        expr_dimension(&parsed_expr(input))
    }

    fn inserted(rows: &[AssistRow]) -> Vec<&str> {
        rows.iter().map(|row| row.insert_text.as_str()).collect()
    }

    #[test]
    fn expr_dimension_infers_quantities_arithmetic_and_conversions() {
        assert_eq!(dimension_of("5"), Some(UnitDimension::DIMENSIONLESS));
        assert_eq!(dimension_of("5 m"), Some(UnitDimension::LENGTH));
        assert_eq!(dimension_of("100 km/h"), Some(UnitDimension::VELOCITY));
        assert_eq!(dimension_of("5 ft + 2 in"), Some(UnitDimension::LENGTH));
        assert_eq!(dimension_of("25 °C"), Some(UnitDimension::TEMPERATURE));
        assert_eq!(dimension_of("x"), None);
        assert_eq!(dimension_of("5 m/s^2 * 2 kg"), Some(UnitDimension::FORCE));
        assert_eq!(dimension_of("unit(m/s)"), Some(UnitDimension::VELOCITY));
        assert_eq!(dimension_of("sqrt(4 m^2)"), Some(UnitDimension::LENGTH));
        assert_eq!(dimension_of("5 m to ft"), Some(UnitDimension::LENGTH));
        assert_eq!(dimension_of("5 m to s"), None);
        assert_eq!(dimension_of("5 m + 2 s"), None);
        assert_eq!(dimension_of("(5 m)^2"), Some(UnitDimension::AREA));
        assert_eq!(dimension_of("5 m / 2 s"), Some(UnitDimension::VELOCITY));
        assert_eq!(dimension_of("(5 m)^3"), Some(UnitDimension::VOLUME));
        assert_eq!(dimension_of("5 m / 2"), Some(UnitDimension::LENGTH));
    }

    #[test]
    fn unit_picker_filters_by_compatible_dimension() {
        let length = unit_picker_rows("", Some(UnitDimension::LENGTH));
        let length_ids = inserted(&length);
        assert_eq!(length_ids.first().copied(), Some("m"));
        assert!(length_ids.contains(&"km"));
        assert!(length_ids.contains(&"cm"));
        assert!(length_ids.contains(&"mm"));
        assert!(length_ids.contains(&"ft"));
        assert!(length_ids.contains(&"in"));
        assert!(!length_ids.contains(&"s"));
        assert!(!length_ids.contains(&"kg"));
        for row in &length {
            assert_eq!(row.kind, AssistKind::Unit);
            assert_eq!(row.group.as_deref(), Some("Length"));
            assert!(row.signature == row.insert_text);
        }
        let position = |target: &str| {
            length_ids
                .iter()
                .position(|id| *id == target)
                .unwrap_or_else(|| panic!("missing {target}"))
        };
        assert!(position("m") < position("km"));
        assert!(position("km") < position("cm"));
        assert!(position("cm") < position("mm"));
        assert!(position("mm") < position("ft"));
        assert!(position("ft") < position("in"));

        let speed = unit_picker_rows("", Some(UnitDimension::VELOCITY));
        assert_eq!(inserted(&speed), vec!["m/s", "km/h", "mph"]);

        let temperature = unit_picker_rows("", Some(UnitDimension::TEMPERATURE));
        let temperature_ids = inserted(&temperature);
        assert!(temperature_ids.contains(&"degC"));
        assert!(temperature_ids.contains(&"degF"));
        assert!(temperature_ids.contains(&"K"));
        assert!(!temperature_ids.contains(&"m"));

        let energy = unit_picker_rows("", Some(UnitDimension::ENERGY));
        let energy_ids = inserted(&energy);
        for expected in ["J", "eV", "MeV", "GeV", "kWh", "cal"] {
            assert!(energy_ids.contains(&expected), "missing {expected}");
        }
        assert!(energy.iter().all(|row| row.meta.starts_with("Energy")));
    }

    #[test]
    fn unit_picker_all_rows_are_grouped_and_searchable() {
        let all = unit_picker_rows("", None);
        assert!(!all.is_empty());
        let mut groups: Vec<&str> = all
            .iter()
            .map(|row| row.group.as_deref().expect("unit rows are grouped"))
            .collect();
        let sorted = {
            let mut copy = groups.clone();
            copy.sort_unstable();
            copy
        };
        assert_eq!(groups, sorted, "empty query groups rows by family");
        groups.dedup();
        for family in [
            "Length",
            "Mass",
            "Time",
            "Energy",
            "Angle/dimensionless",
            "Speed",
            "Acceleration",
        ] {
            assert!(groups.contains(&family), "missing family {family}");
        }

        let feet = unit_picker_rows("FEET", None);
        assert_eq!(inserted(&feet).first().copied(), Some("ft"));
        let metre = unit_picker_rows("metre", None);
        assert_eq!(inserted(&metre).first().copied(), Some("m"));
        let length_search = unit_picker_rows("kilomet", None);
        assert!(inserted(&length_search).contains(&"km"));
        let kilometers = unit_picker_rows("kilometers", None);
        assert_eq!(inserted(&kilometers).first().copied(), Some("km"));
        let micro_seconds = unit_picker_rows("microseconds", None);
        assert_eq!(
            inserted(&micro_seconds).first().copied(),
            Some("us"),
            "spelled prefixed aliases resolve through canonicalization"
        );

        // Exact/prefix matches rank ahead of substring matches.
        let search_m = unit_picker_rows("m", None);
        assert_eq!(inserted(&search_m).first().copied(), Some("m"));
        let first_substring_only = inserted(&search_m)
            .iter()
            .position(|id| !id.starts_with('m') && *id != "m");
        if let Some(index) = first_substring_only {
            assert!(
                search_m[..index]
                    .iter()
                    .all(|row| row.insert_text.to_lowercase().starts_with('m')),
                "prefix matches must precede substring matches"
            );
        }

        assert!(unit_picker_rows("no-such-unit-xyz", None).is_empty());
    }

    #[test]
    fn extreme_numeric_exponents_return_none_without_panicking() {
        assert_eq!(parse_number_exponent("1e-2147483648"), None);
        assert_eq!(parse_number_exponent("1e2147483647"), None);
        assert_eq!(parse_number_exponent("1e-999999999999999999999"), None);
        assert_eq!(dimension_of("(5 m)^(1e-2147483648)"), None);
        assert_eq!(dimension_of("(5 m)^(1e2147483647)"), None);
    }

    #[test]
    fn every_unit_picker_row_compiles_its_example() {
        for row in unit_picker_rows("", None) {
            assert_eq!(row.kind, AssistKind::Unit);
            assert!(
                crate::mathlang::compile(&row.example).is_ok(),
                "example `{}` for `{}` must compile",
                row.example,
                row.insert_text
            );
            assert!(!row.display.is_empty());
            assert!(!row.detail.is_empty());
            assert!(!row.description.is_empty());
            assert!(!row.meta.is_empty());
            assert!(row.group.is_some());
        }
    }

    #[test]
    fn curated_extra_units_have_correct_dimensions() {
        for spec in EXTRA_UNITS {
            let input = format!("1 {}", spec.expr);
            let unit = match parsed_expr(&input) {
                Expr::Quantity { unit, .. } => unit,
                other => panic!("expected quantity for `{input}`, got {other:?}"),
            };
            assert_eq!(
                composite_unit_dimension(&unit),
                Some(spec.dimension),
                "dimension mismatch for curated `{}`",
                spec.expr
            );
            if !spec.expr.contains('/') && !spec.expr.contains('^') {
                assert_eq!(
                    resolve_unit_dimension(spec.expr),
                    Some(spec.dimension),
                    "resolver mismatch for curated `{}`",
                    spec.expr
                );
            }
        }
    }

    #[test]
    fn unit_lookup_resolves_canonical_aliases_prefixed_and_curated_entries() {
        let metre = unit_for_token("m").expect("metre lookup");
        assert_eq!(metre.id, "m");
        assert_eq!(metre.display_name, "metre");
        assert_eq!(metre.description, "Length (metre)");
        assert_eq!(metre.family, "Length");
        assert_eq!(metre.dimension, UnitDimension::LENGTH);
        assert!(metre.prefixable);

        for alias in ["metre", "meter", "meters", "metres"] {
            let resolved = unit_for_token(alias).unwrap_or_else(|| panic!("alias {alias}"));
            assert_eq!(resolved, metre, "{alias}");
        }
        let foot = unit_for_token("feet").expect("feet lookup");
        assert_eq!(foot.id, "ft");
        assert_eq!(foot.description, "Length (foot)");
        assert!(!foot.prefixable);

        let km = unit_for_token("km").expect("km lookup");
        assert_eq!(km.id, "km");
        assert_eq!(km.display_name, "kilometre");
        assert_eq!(km.description, "Length (kilometre)");
        assert_eq!(km.family, "Length");
        assert_eq!(km.dimension, UnitDimension::LENGTH);
        assert!(!km.prefixable);
        assert_eq!(unit_for_token("kilometers").expect("kilometers"), km);
        assert_eq!(unit_for_token("kilometres").expect("kilometres"), km);

        let micrometre = unit_for_token("µm").expect("µm lookup");
        assert_eq!(micrometre.id, "um");
        assert_eq!(micrometre.display_name, "micrometre");
        assert_eq!(micrometre.description, "Length (micrometre)");
        assert_eq!(unit_for_token("um").expect("um"), micrometre);

        let mev = unit_for_token("MeV").expect("MeV lookup");
        assert_eq!(mev.id, "MeV");
        assert_eq!(mev.display_name, "megaelectronvolt");
        assert_eq!(mev.description, "Energy (megaelectronvolt)");
        assert_eq!(mev.family, "Energy");
        assert_eq!(mev.dimension, UnitDimension::ENERGY);
        let kwh = unit_for_token("kWh").expect("kWh lookup");
        assert_eq!(kwh.id, "kWh");
        assert_eq!(kwh.description, "Energy (kilowatt-hour)");
        assert_eq!(kwh.dimension, UnitDimension::ENERGY);

        // Generic SI-prefixed units not curated in EXTRA_UNITS still resolve.
        let terahertz = unit_for_token("THz").expect("THz lookup");
        assert_eq!(terahertz.id, "THz");
        assert_eq!(terahertz.display_name, "terahertz");
        assert_eq!(terahertz.description, "Frequency (terahertz)");
        assert_eq!(terahertz.family, "Frequency");
        assert_eq!(terahertz.dimension, UnitDimension::FREQUENCY);
        assert!(!terahertz.prefixable);

        let speed = unit_for_token("m/s").expect("m/s lookup");
        assert_eq!(speed.id, "m/s");
        assert_eq!(speed.display_name, "metre per second");
        assert_eq!(speed.description, "Speed (metre per second)");
        assert_eq!(speed.family, "Speed");
        assert_eq!(speed.dimension, UnitDimension::VELOCITY);
        assert!(!speed.prefixable);
        let kmh = unit_for_token("km/h").expect("km/h lookup");
        assert_eq!(kmh.id, "km/h");
        assert_eq!(kmh.display_name, "kilometre per hour");
        assert_eq!(kmh.description, "Speed (kilometre per hour)");
        assert_eq!(kmh.dimension, UnitDimension::VELOCITY);
        let acceleration = unit_for_token("m/s^2").expect("m/s^2 lookup");
        assert_eq!(acceleration.id, "m/s^2");
        assert_eq!(acceleration.display_name, "metre per second squared");
        assert_eq!(
            acceleration.description,
            "Acceleration (metre per second squared)"
        );
        assert_eq!(acceleration.family, "Acceleration");
        assert_eq!(acceleration.dimension, UnitDimension::ACCELERATION);
        assert!(!acceleration.prefixable);

        // Unicode aliases resolve through canonical normalization.
        assert_eq!(unit_for_token("Ω").expect("Ω").id, "ohm");
        assert_eq!(unit_for_token("°C").expect("°C").id, "degC");
        assert_eq!(unit_for_token("Å").expect("Å").id, "angstrom");
    }

    #[test]
    fn unit_lookup_rejects_unknown_keywords_and_nonprefixable_prefixed_forms() {
        for token in [
            "",
            "   ",
            "no-such-unit-xyz",
            "to",
            "base",
            "optimal",
            "mean",
            "5 m",
            "m s",
            "m/s extra",
        ] {
            assert!(
                unit_for_token(token).is_none(),
                "`{token}` must not resolve"
            );
        }
        for token in ["kft", "kmin", "mmin", "kbarn", "mkg", "kday", "daft", "c"] {
            assert!(
                unit_for_token(token).is_none(),
                "non-prefixable prefixed `{token}` must not resolve"
            );
        }
        // Canonical `kg` is a base catalog unit, not prefix `k` + `g`.
        assert_eq!(unit_for_token("kg").expect("kg").id, "kg");
        assert!(unit_for_token("mg").is_some());
    }

    #[test]
    fn unit_lookup_covers_all_metadata_aliases_extras_and_unit_keywords() {
        for metadata in UNIT_METADATA {
            let resolved = unit_for_token(metadata.id)
                .unwrap_or_else(|| panic!("canonical `{}` missing lookup", metadata.id));
            assert_eq!(resolved.id, metadata.id);
            assert_eq!(resolved.display_name, metadata.display_name);
            assert_eq!(resolved.description, metadata.description);
            assert_eq!(resolved.family, metadata.family);
            assert_eq!(resolved.dimension, metadata.dimension);
            assert_eq!(resolved.prefixable, metadata.prefixable);
            assert!(
                resolved.description.contains(" (") && resolved.description.ends_with(')'),
                "unit `{}` needs a useful one-line description: {}",
                metadata.id,
                resolved.description
            );
        }
        for &(alias, canonical) in UNIT_ALIASES {
            let resolved =
                unit_for_token(alias).unwrap_or_else(|| panic!("alias `{alias}` missing lookup"));
            let metadata = crate::mathlang::units::unit_metadata(canonical)
                .unwrap_or_else(|| panic!("alias target `{canonical}` missing metadata"));
            assert_eq!(resolved.id, canonical, "alias `{alias}`");
            assert_eq!(resolved.display_name, metadata.display_name, "{alias}");
            assert_eq!(resolved.description, metadata.description, "{alias}");
            assert_eq!(resolved.family, metadata.family, "{alias}");
            assert_eq!(resolved.dimension, metadata.dimension, "{alias}");
            assert_eq!(resolved.prefixable, metadata.prefixable, "{alias}");
        }
        for spec in EXTRA_UNITS {
            let resolved = unit_for_token(spec.expr)
                .unwrap_or_else(|| panic!("extra `{}` missing lookup", spec.expr));
            assert_eq!(resolved.id, spec.expr);
            assert_eq!(resolved.description, spec.description);
            assert_eq!(resolved.family, spec.family);
            assert_eq!(resolved.dimension, spec.dimension);
            assert!(!resolved.display_name.is_empty());
            assert!(!resolved.description.is_empty());
            assert!(!resolved.prefixable);
        }
        for completion in crate::help::completions("", &[]) {
            if completion.kind != crate::help::CompletionKind::Unit {
                continue;
            }
            let token = completion.text.as_str();
            if matches!(token, "to" | "base") {
                assert!(unit_for_token(token).is_none(), "{token}");
            } else {
                assert!(
                    unit_for_token(token).is_some(),
                    "unit keyword `{token}` missing lookup metadata"
                );
            }
        }
    }
}
