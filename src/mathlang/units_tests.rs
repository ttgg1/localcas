use super::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[test]
fn canonical_unit_vocabulary_is_unique_and_consistent() {
    let mut canonical = HashSet::new();
    for id in CANONICAL_UNITS {
        assert!(canonical.insert(*id), "duplicate canonical unit id `{id}`");
        assert!(
            !id.is_empty() && id.chars().all(|ch| ch.is_ascii_alphanumeric()),
            "canonical unit id `{id}` must be safe ASCII"
        );
    }
    for base in PREFIXABLE_UNITS {
        assert!(
            canonical.contains(base),
            "prefixable unit `{base}` is not a canonical unit"
        );
    }
    let mut aliases = HashSet::new();
    for (alias, target) in UNIT_ALIASES {
        assert!(aliases.insert(*alias), "duplicate unit alias `{alias}`");
        assert!(
            canonical.contains(target),
            "alias `{alias}` points to unknown canonical unit `{target}`"
        );
        assert_eq!(
            canonicalize_unit_spelling(alias).as_deref(),
            Some(*target),
            "alias `{alias}` must resolve to `{target}`"
        );
    }
    for (_, symbol) in UNIT_PREFIXES {
        assert!(!symbol.is_empty());
        assert!(symbol.chars().all(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn canonical_ids_and_key_aliases_are_pinned_for_worker_drift() {
    for id in [
        "m", "kg", "g", "s", "A", "K", "mol", "cd", "N", "Pa", "J", "W", "C", "V", "F", "ohm",
        "Hz", "eV", "angstrom", "deg", "degC", "degF", "min", "h", "L", "ft", "in", "mph", "Wh",
        "cal",
    ] {
        assert!(is_canonical_unit(id), "canonical id `{id}` missing");
    }
    for (raw, expected) in [
        ("m", "m"),
        ("meters", "m"),
        ("metres", "m"),
        ("kg", "kg"),
        ("kilograms", "kg"),
        ("s", "s"),
        ("seconds", "s"),
        ("sec", "s"),
        ("A", "A"),
        ("amperes", "A"),
        ("K", "K"),
        ("kelvin", "K"),
        ("mol", "mol"),
        ("moles", "mol"),
        ("cd", "cd"),
        ("Hz", "Hz"),
        ("N", "N"),
        ("Pa", "Pa"),
        ("J", "J"),
        ("W", "W"),
        ("C", "C"),
        ("V", "V"),
        ("F", "F"),
        ("ohm", "ohm"),
        ("Ω", "ohm"),
        ("Ω", "ohm"),
        ("S", "S"),
        ("Wb", "Wb"),
        ("T", "T"),
        ("H", "H"),
        ("deg", "deg"),
        ("°", "deg"),
        ("degC", "degC"),
        ("°C", "degC"),
        ("celsius", "degC"),
        ("degF", "degF"),
        ("°F", "degF"),
        ("fahrenheit", "degF"),
        ("rad", "rad"),
        ("min", "min"),
        ("minutes", "min"),
        ("h", "h"),
        ("hours", "h"),
        ("day", "day"),
        ("L", "L"),
        ("liters", "L"),
        ("ft", "ft"),
        ("feet", "ft"),
        ("in", "in"),
        ("inches", "in"),
        ("mph", "mph"),
        ("eV", "eV"),
        ("Å", "angstrom"),
        ("angstrom", "angstrom"),
        ("u", "u"),
        ("amu", "u"),
        ("bar", "bar"),
        ("atm", "atm"),
        ("torr", "torr"),
        ("mmHg", "mmHg"),
        ("cal", "cal"),
        ("kcal", "kcal"),
        ("erg", "erg"),
        ("dyn", "dyn"),
        ("G", "G"),
        ("gauss", "G"),
        ("Mx", "Mx"),
        ("Oe", "Oe"),
        ("arcmin", "arcmin"),
        ("arcsec", "arcsec"),
        ("sr", "sr"),
        ("rpm", "rpm"),
        ("kWh", "kWh"),
    ] {
        assert_eq!(
            canonicalize_unit_spelling(raw).as_deref(),
            Some(expected),
            "unit spelling `{raw}`"
        );
    }
}

#[test]
fn canonicalizes_si_prefixes_unicode_and_alias_plurals() {
    for (raw, expected) in [
        ("km", "km"),
        ("mm", "mm"),
        ("cm", "cm"),
        ("um", "um"),
        ("µm", "um"),
        ("μm", "um"),
        ("nm", "nm"),
        ("fm", "fm"),
        ("MeV", "MeV"),
        ("GeV", "GeV"),
        ("keV", "keV"),
        ("kPa", "kPa"),
        ("MPa", "MPa"),
        ("ns", "ns"),
        ("ms", "ms"),
        ("us", "us"),
        ("µs", "us"),
        ("mg", "mg"),
        ("ug", "ug"),
        ("kWh", "kWh"),
        ("MWh", "MWh"),
        ("mbar", "mbar"),
        ("dam", "dam"),
        ("dm", "dm"),
        ("Mm", "Mm"),
        ("kilometers", "km"),
        ("millimeters", "mm"),
        ("centimeters", "cm"),
        ("micrometers", "um"),
        ("microseconds", "us"),
        ("nanoseconds", "ns"),
        ("kilocalories", "kcal"),
        ("millibars", "mbar"),
    ] {
        assert_eq!(
            canonicalize_unit_spelling(raw).as_deref(),
            Some(expected),
            "unit spelling `{raw}`"
        );
    }
    for unknown in ["foo", "k", "µ", "μ", "m-", "kfoo", "metersfoo"] {
        assert_eq!(
            canonicalize_unit_spelling(unknown),
            None,
            "`{unknown}` must be unknown"
        );
    }
}

#[test]
fn canonical_unit_expression_formatting_is_deterministic() {
    let single = |id: &str, n: i64, d: i64| UnitExpr::single(id, UnitExponent::new(n, d).unwrap());
    assert_eq!(single("m", 1, 1).canonical_string(), "m");
    assert_eq!(single("m", 2, 1).canonical_string(), "m^2");
    assert_eq!(single("s", -1, 1).canonical_string(), "s^-1");
    assert_eq!(single("m", 1, 2).canonical_string(), "m^(1/2)");
    assert_eq!(single("s", -3, 2).canonical_string(), "s^(-3/2)");
    assert_eq!(single("m", 1, 1).latex(), r"\mathrm{m}");
    assert_eq!(single("s", -1, 1).latex(), r"\mathrm{s}^{-1}");
    assert_eq!(single("m", 1, 2).latex(), r"\mathrm{m}^{1/2}");

    let velocity = single("m", 1, 1).divided_by(&single("s", 2, 1)).unwrap();
    assert_eq!(velocity.canonical_string(), "m/s^2");
    assert_eq!(velocity.latex(), r"\mathrm{m}/\mathrm{s}^{2}");

    let force = single("kg", 1, 1)
        .multiply(&single("m", 1, 1))
        .unwrap()
        .divided_by(&single("s", 2, 1))
        .unwrap();
    assert_eq!(force.canonical_string(), "kg m/s^2");
    assert_eq!(force.latex(), r"\mathrm{kg}\,\mathrm{m}/\mathrm{s}^{2}");

    let specific_heat = single("J", 1, 1)
        .divided_by(&single("kg", 1, 1))
        .unwrap()
        .divided_by(&single("K", 1, 1))
        .unwrap();
    assert_eq!(specific_heat.canonical_string(), "J/(kg K)");
    assert_eq!(
        specific_heat.latex(),
        r"\mathrm{J}/\left(\mathrm{kg}\,\mathrm{K}\right)"
    );

    let energy = single("eV", 1, 1).multiply(&single("nm", 1, 1)).unwrap();
    assert_eq!(energy.canonical_string(), "eV nm");
    assert_eq!(energy.latex(), r"\mathrm{eV}\,\mathrm{nm}");

    let speed = single("km", 1, 1).divided_by(&single("h", 1, 1)).unwrap();
    assert_eq!(speed.canonical_string(), "km/h");
    assert_eq!(speed.latex(), r"\mathrm{km}/\mathrm{h}");
}

#[test]
fn unit_algebra_reduces_rational_exponents_and_cancels_factors() {
    let m = UnitExpr::single("m", UnitExponent::from_int(1));
    let s = UnitExpr::single("s", UnitExponent::from_int(1));
    let root = m.pow(UnitExponent::new(1, 2).unwrap()).unwrap();
    assert_eq!(root.factors[0].exponent, UnitExponent::new(1, 2).unwrap());
    assert_eq!(root.pow(UnitExponent::from_int(2)).unwrap(), m);
    assert_eq!(root.multiply(&root).unwrap(), m);
    assert_eq!(m.divided_by(&m).unwrap(), UnitExpr::dimensionless());
    assert_eq!(
        UnitExpr::from_factors([
            UnitFactor::new("m", UnitExponent::new(2, 4).unwrap()),
            UnitFactor::new("s", UnitExponent::from_int(1)),
            UnitFactor::new("s", UnitExponent::from_int(-1)),
        ])
        .unwrap(),
        UnitExpr::single("m", UnitExponent::new(1, 2).unwrap())
    );
    let combined = m.multiply(&s).unwrap().divided_by(&s).unwrap();
    assert_eq!(combined, m);
    assert_eq!(
        m.divided_by(&s).unwrap().multiply(&s).unwrap(),
        m,
        "division and multiplication cancel dimensions"
    );
}

#[test]
fn unit_exponent_overflow_is_fallible_and_min_guards_do_not_panic() {
    let max = UnitExponent::from_int(i64::MAX);
    let min = UnitExponent::from_int(i64::MIN);
    assert_eq!(min.negated(), None);
    assert_eq!(min.abs(), None);
    assert_eq!(max.multiplied_by(UnitExponent::from_int(2)), None);
    let big = UnitExponent::new(1, 4_000_000_000).unwrap();
    assert_eq!(big.added_to(big), None);

    assert!(UnitExpr::from_factors([
        UnitFactor::new("m", max),
        UnitFactor::new("m", UnitExponent::from_int(1)),
    ])
    .is_none());
    let m = UnitExpr::single("m", UnitExponent::from_int(1));
    assert!(UnitExpr::single("m", UnitExponent::from_int(2))
        .pow(max)
        .is_none());
    assert!(UnitExpr::single("m", max).multiply(&m).is_none());
    assert!(UnitExpr::single("m", max)
        .divided_by(&UnitExpr::single("m", UnitExponent::from_int(-1)))
        .is_none());
    assert_eq!(
        m.pow(UnitExponent::from_int(2)).unwrap(),
        m.multiply(&m).unwrap()
    );

    // Directly constructed `i64::MIN` exponents must not panic while formatting.
    let extreme = UnitExpr::single("m", min);
    assert!(!extreme.canonical_string().is_empty());
    assert!(!extreme.latex().is_empty());
}

#[test]
fn unicode_unit_latex_mappings_are_pinned() {
    assert_eq!(unit_latex("m"), r"\mathrm{m}");
    assert_eq!(unit_latex("ohm"), r"\Omega");
    assert_eq!(unit_latex("angstrom"), r"\mathring{\mathrm{A}}");
    assert_eq!(unit_latex("deg"), r"{}^\circ");
    assert_eq!(unit_latex("degC"), r"{}^\circ\mathrm{C}");
    assert_eq!(unit_latex("degF"), r"{}^\circ\mathrm{F}");
    assert_eq!(unit_latex("um"), r"\mu\mathrm{m}");
    assert_eq!(unit_latex("us"), r"\mu\mathrm{s}");
    assert_eq!(unit_latex("uohm"), r"\mu\Omega");
    assert_eq!(unit_latex("km"), r"\mathrm{km}");
    assert_eq!(unit_latex("MeV"), r"\mathrm{MeV}");
    assert_eq!(unit_latex("u"), r"\mathrm{u}");
}

#[test]
fn unit_dimension_algebra_and_compatibility() {
    let length_time = UnitDimension::LENGTH
        .multiply(&UnitDimension::TIME)
        .unwrap();
    assert_eq!(length_time, UnitDimension::from_int(1, 0, 1, 0, 0, 0, 0));
    assert_eq!(
        length_time.divided_by(&UnitDimension::TIME),
        Some(UnitDimension::LENGTH)
    );
    assert_eq!(
        UnitDimension::LENGTH.divided_by(&UnitDimension::TIME),
        Some(UnitDimension::VELOCITY)
    );
    assert_eq!(
        UnitDimension::LENGTH.pow(UnitExponent::from_int(-1)),
        Some(UnitDimension::WAVENUMBER)
    );
    assert_eq!(
        UnitDimension::ENERGY.divided_by(&UnitDimension::TIME),
        Some(UnitDimension::POWER)
    );
    assert_eq!(
        UnitDimension::POWER.divided_by(&UnitDimension::CURRENT),
        Some(UnitDimension::VOLTAGE)
    );

    assert_eq!(
        UnitDimension::AREA.pow(UnitExponent::new(1, 2).unwrap()),
        Some(UnitDimension::LENGTH)
    );
    let root = UnitDimension::LENGTH
        .pow(UnitExponent::new(1, 2).unwrap())
        .unwrap();
    assert_eq!(root.length, UnitExponent::new(1, 2).unwrap());
    assert_eq!(root.multiply(&root).unwrap(), UnitDimension::LENGTH);
    assert!(!root.compatible(&UnitDimension::LENGTH));
    assert!(!root.is_dimensionless());
    assert!(UnitDimension::DIMENSIONLESS.is_dimensionless());
    assert_eq!(
        UnitDimension::DIMENSIONLESS.pow(UnitExponent::from_int(7)),
        Some(UnitDimension::DIMENSIONLESS)
    );
    assert!(UnitDimension::LENGTH.compatible(&UnitDimension::LENGTH));
    assert!(!UnitDimension::LENGTH.compatible(&UnitDimension::MASS));
}

#[test]
fn static_unit_metadata_covers_catalog_and_exposes_fields() {
    assert_eq!(UNIT_METADATA.len(), CANONICAL_UNITS.len());
    let mut seen = HashSet::new();
    for id in CANONICAL_UNITS {
        let metadata = unit_metadata(id).unwrap_or_else(|| panic!("missing metadata for `{id}`"));
        assert_eq!(metadata.id, *id);
        assert_eq!(metadata.symbol, *id);
        assert!(seen.insert(metadata.id), "duplicate metadata for `{id}`");
        assert!(!metadata.display_name.is_empty());
        assert!(!metadata.description.is_empty());
        assert!(!metadata.family.is_empty());
        assert_eq!(metadata.prefixable, is_prefixable_unit(id));
        assert!(metadata.common_rank.is_some());
        assert_eq!(resolve_unit_dimension(id), Some(metadata.dimension));
    }
    assert!(unit_metadata("not_a_unit").is_none());

    let metre = unit_metadata("m").unwrap();
    assert_eq!(metre.family, "Length");
    assert_eq!(metre.display_name, "metre");
    assert_eq!(metre.dimension, UnitDimension::LENGTH);
    assert!(metre.prefixable);
    assert_eq!(metre.description, "Length (metre)");
}

#[test]
fn prefixed_and_composite_unit_dimensions_resolve() {
    for (raw, expected) in [
        ("km", UnitDimension::LENGTH),
        ("cm", UnitDimension::LENGTH),
        ("mm", UnitDimension::LENGTH),
        ("um", UnitDimension::LENGTH),
        ("µm", UnitDimension::LENGTH),
        ("nm", UnitDimension::LENGTH),
        ("MeV", UnitDimension::ENERGY),
        ("GeV", UnitDimension::ENERGY),
        ("kWh", UnitDimension::ENERGY),
        ("kg", UnitDimension::MASS),
        ("mg", UnitDimension::MASS),
        ("kPa", UnitDimension::PRESSURE),
        ("MHz", UnitDimension::FREQUENCY),
        ("mbar", UnitDimension::PRESSURE),
        ("ms", UnitDimension::TIME),
        ("kilometers", UnitDimension::LENGTH),
    ] {
        assert_eq!(
            resolve_unit_dimension(raw),
            Some(expected),
            "dimension for `{raw}`"
        );
    }
    for unknown in ["foo", "kfoo", "m-", "c", "E_h", "C_90", "mmin", "kk"] {
        assert_eq!(
            resolve_unit_dimension(unknown),
            None,
            "`{unknown}` must not resolve"
        );
    }

    let int = UnitExponent::from_int(1);
    let speed = UnitExpr::single("km", int)
        .divided_by(&UnitExpr::single("h", int))
        .unwrap();
    assert_eq!(
        composite_unit_dimension(&speed),
        Some(UnitDimension::VELOCITY)
    );

    let acceleration = UnitExpr::single("m", int)
        .divided_by(&UnitExpr::single("s", UnitExponent::from_int(2)))
        .unwrap();
    assert_eq!(
        composite_unit_dimension(&acceleration),
        Some(UnitDimension::ACCELERATION)
    );
    let force = acceleration.multiply(&UnitExpr::single("kg", int)).unwrap();
    assert_eq!(composite_unit_dimension(&force), Some(UnitDimension::FORCE));

    let root = UnitExpr::single("m", UnitExponent::new(1, 2).unwrap());
    assert_eq!(
        composite_unit_dimension(&root),
        UnitDimension::LENGTH.pow(UnitExponent::new(1, 2).unwrap())
    );
    assert_eq!(
        composite_unit_dimension(&UnitExpr::dimensionless()),
        Some(UnitDimension::DIMENSIONLESS)
    );
    assert_eq!(
        composite_unit_dimension(&UnitExpr::single("bogus", int)),
        None
    );
}

const WORKER_UNITS_SOURCE: &str = include_str!("../sage/worker/29_units_catalog.py");

fn parse_python_string_literal(source: &str, start: usize) -> Option<(String, usize)> {
    let mut chars = source[start..].char_indices();
    let (_, quote) = chars.next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let mut out = String::new();
    let mut escaped = false;
    for (offset, ch) in chars {
        if escaped {
            out.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            return Some((out, start + offset + ch.len_utf8()));
        }
        out.push(ch);
    }
    None
}

fn skip_worker_ws_and_comments(source: &str, mut index: usize, limit: usize) -> usize {
    let bytes = source.as_bytes();
    while index < limit {
        let ch = source[index..].chars().next().unwrap();
        if ch.is_whitespace() {
            index += ch.len_utf8();
        } else if ch == '#' {
            while index < limit && bytes[index] != b'\n' {
                index += 1;
            }
        } else {
            break;
        }
    }
    index
}

fn find_matching_worker_delimiter(
    source: &str,
    open_index: usize,
    open: char,
    close: char,
) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open_index;
    while index < source.len() {
        let ch = source[index..].chars().next()?;
        if ch == '"' || ch == '\'' {
            let (_, next) = parse_python_string_literal(source, index)?;
            index = next;
            continue;
        }
        if ch == '#' {
            while index < source.len() && source.as_bytes()[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
        index += ch.len_utf8();
    }
    None
}

fn split_worker_top_level_commas(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0isize;
    let mut start = 0usize;
    let mut index = 0usize;
    while index < text.len() {
        let ch = text[index..].chars().next().unwrap();
        if ch == '"' || ch == '\'' {
            let (_, next) = parse_python_string_literal(text, index).unwrap();
            index = next;
            continue;
        }
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
        index += ch.len_utf8();
    }
    let tail = text[start..].trim();
    if !text.trim().is_empty() {
        parts.push(tail);
    }
    parts
}

fn parse_worker_rational(raw: &str) -> Option<UnitExponent> {
    let raw = raw.trim();
    if let Some(inner) = raw
        .strip_prefix("Fraction(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        let numerator = parts.first()?.parse::<i64>().ok()?;
        let denominator = parts.get(1).copied().unwrap_or("1").parse::<i64>().ok()?;
        return UnitExponent::new(numerator, denominator);
    }
    if let Some((numerator, denominator)) = raw.split_once('/') {
        return UnitExponent::new(
            numerator.trim().parse::<i64>().ok()?,
            denominator.trim().parse::<i64>().ok()?,
        );
    }
    UnitExponent::new(raw.parse::<i64>().ok()?, 1)
}

fn parse_worker_dim_vector_args(inner: &str) -> UnitDimension {
    let mut dimension = UnitDimension::DIMENSIONLESS;
    for part in split_worker_top_level_commas(inner) {
        if part.is_empty() {
            continue;
        }
        let (key, value) = part
            .split_once('=')
            .unwrap_or_else(|| panic!("malformed dimension argument `{part}`"));
        let exponent = parse_worker_rational(value)
            .unwrap_or_else(|| panic!("malformed dimension exponent `{value}`"));
        match key.trim() {
            "length" => dimension.length = exponent,
            "mass" => dimension.mass = exponent,
            "time" => dimension.time = exponent,
            "current" => dimension.current = exponent,
            "temperature" => dimension.temperature = exponent,
            "amount" => dimension.amount = exponent,
            "luminous" => dimension.luminous = exponent,
            other => panic!("unknown dimension component `{other}`"),
        }
    }
    dimension
}

fn parse_worker_dim_expression(
    expression: &str,
    named: &BTreeMap<String, UnitDimension>,
) -> UnitDimension {
    let expression = expression.trim();
    if let Some(dimension) = named.get(expression) {
        return *dimension;
    }
    let call_prefix = "_localcas_dim_vector(";
    if let Some(rest) = expression.strip_prefix(call_prefix) {
        let inner = rest
            .strip_suffix(')')
            .unwrap_or_else(|| panic!("malformed dim vector call `{expression}`"));
        return parse_worker_dim_vector_args(inner);
    }
    panic!("unrecognized worker dimension expression `{expression}`");
}

fn parse_worker_named_dimensions(source: &str) -> BTreeMap<String, UnitDimension> {
    let mut named = BTreeMap::new();
    let needle = "_LOCALCAS_DIM";
    let mut search = 0usize;
    while let Some(relative) = source[search..].find(needle) {
        let start = search + relative;
        let mut end = start;
        while end < source.len() {
            let ch = source[end..].chars().next().unwrap();
            if ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_' {
                end += ch.len_utf8();
            } else {
                break;
            }
        }
        let name = &source[start..end];
        let after_name = skip_worker_ws_and_comments(source, end, source.len());
        if after_name < source.len()
            && source[after_name..].starts_with('=')
            && !source[after_name..].starts_with("==")
        {
            let value_start = skip_worker_ws_and_comments(source, after_name + 1, source.len());
            let call_prefix = "_localcas_dim_vector(";
            if source[value_start..].starts_with(call_prefix) {
                let open = value_start + call_prefix.len() - 1;
                let close = find_matching_worker_delimiter(source, open, '(', ')')
                    .unwrap_or_else(|| panic!("unclosed dim vector for `{name}`"));
                let dimension = parse_worker_dim_vector_args(&source[open + 1..close]);
                named.insert(name.to_string(), dimension);
                search = close + 1;
                continue;
            }
        }
        search = end.max(start + 1);
    }
    named
}

fn parse_worker_unit_entries(
    source: &str,
    named: &BTreeMap<String, UnitDimension>,
) -> BTreeMap<String, UnitDimension> {
    let def_marker = "def _localcas_build_base_unit_metadata():";
    let def_start = source
        .find(def_marker)
        .expect("worker metadata builder function");
    let entries_marker = "entries = {";
    let entries_relative = source[def_start..]
        .find(entries_marker)
        .expect("worker entries dict");
    let open = def_start + entries_relative + entries_marker.len() - 1;
    let close =
        find_matching_worker_delimiter(source, open, '{', '}').expect("closed worker entries dict");
    let body = &source[open + 1..close];
    let mut entries = BTreeMap::new();
    let mut index = 0usize;
    while index < body.len() {
        let ch = body[index..].chars().next().unwrap();
        if ch.is_whitespace() {
            index += ch.len_utf8();
            continue;
        }
        if ch == '#' {
            while index < body.len() && body.as_bytes()[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        let (key, next) = parse_python_string_literal(body, index)
            .unwrap_or_else(|| panic!("expected worker key string at byte {index}"));
        index = skip_worker_ws_and_comments(body, next, body.len());
        assert!(
            body[index..].starts_with(':'),
            "expected `:` after worker key `{key}`"
        );
        index = skip_worker_ws_and_comments(body, index + 1, body.len());
        let value_marker = "_localcas_unit_entry(";
        assert!(
            body[index..].starts_with(value_marker),
            "expected `_localcas_unit_entry` for worker key `{key}`"
        );
        let open_paren = index + value_marker.len() - 1;
        let close_paren = find_matching_worker_delimiter(body, open_paren, '(', ')')
            .unwrap_or_else(|| panic!("unclosed unit entry for `{key}`"));
        let args = split_worker_top_level_commas(&body[open_paren + 1..close_paren]);
        assert!(
            args.len() >= 2,
            "worker entry `{key}` must have factor and dim arguments"
        );
        let dimension = parse_worker_dim_expression(args[1], named);
        assert!(
            entries.insert(key.clone(), dimension).is_none(),
            "duplicate worker unit entry `{key}`"
        );
        index = skip_worker_ws_and_comments(body, close_paren + 1, body.len());
        if body[index..].starts_with(',') {
            index += 1;
        }
    }
    entries
}

fn parse_worker_prefixable_units(source: &str) -> BTreeSet<String> {
    let marker = "_LOCALCAS_PREFIXABLE_UNITS = frozenset(";
    let start = source.find(marker).expect("worker prefixable units set");
    let open_relative = source[start..]
        .find('{')
        .expect("worker prefixable set body");
    let open = start + open_relative;
    let close = find_matching_worker_delimiter(source, open, '{', '}')
        .expect("closed worker prefixable set");
    let body = &source[open + 1..close];
    let mut units = BTreeSet::new();
    let mut index = 0usize;
    while index < body.len() {
        let ch = body[index..].chars().next().unwrap();
        if ch == '"' || ch == '\'' {
            let (unit, next) = parse_python_string_literal(body, index)
                .expect("closed string in prefixable units set");
            units.insert(unit);
            index = next;
        } else {
            index += ch.len_utf8();
        }
    }
    units
}

#[test]
fn worker_unit_catalog_matches_rust_metadata() {
    let source = WORKER_UNITS_SOURCE;
    let named_dimensions = parse_worker_named_dimensions(source);
    assert!(
        named_dimensions.contains_key("_LOCALCAS_DIMENSIONLESS"),
        "worker dimension parser missed `_LOCALCAS_DIMENSIONLESS`"
    );
    let worker_entries = parse_worker_unit_entries(source, &named_dimensions);
    let worker_prefixable = parse_worker_prefixable_units(source);

    let canonical: BTreeSet<String> = CANONICAL_UNITS.iter().map(|id| (*id).to_string()).collect();
    let worker_only: BTreeSet<String> = ["c", "E_h", "C_90"]
        .into_iter()
        .map(str::to_string)
        .collect();
    for id in &canonical {
        assert!(
            worker_entries.contains_key(id),
            "worker metadata missing canonical unit `{id}`"
        );
    }
    for key in worker_entries.keys() {
        assert!(
            canonical.contains(key) || worker_only.contains(key),
            "unexpected worker unit metadata key `{key}`"
        );
    }

    let rust_prefixable: BTreeSet<String> = PREFIXABLE_UNITS
        .iter()
        .map(|id| (*id).to_string())
        .collect();
    assert_eq!(
        worker_prefixable, rust_prefixable,
        "worker prefixable units drift from Rust PREFIXABLE_UNITS"
    );

    for id in &canonical {
        let metadata = unit_metadata(id).unwrap_or_else(|| panic!("missing metadata for `{id}`"));
        assert_eq!(
            worker_entries.get(id),
            Some(&metadata.dimension),
            "worker dimension drift for canonical unit `{id}`"
        );
    }
}

#[test]
fn extreme_numeric_exponents_return_none_without_panicking() {
    assert_eq!(parse_number_exponent("1e-2147483648"), None);
    assert_eq!(parse_number_exponent("1e2147483647"), None);
    assert_eq!(parse_number_exponent("1e-999999999999999999999"), None);

    let dimension_of = |input: &str| {
        let calculation = crate::mathlang::parser::parse(input)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        let crate::mathlang::ast::Calculation::Expression(expr) = calculation else {
            panic!("{input}: expected expression");
        };
        expr_dimension(&expr)
    };
    assert_eq!(dimension_of("(5 m)^(1e-2147483648)"), None);
    assert_eq!(dimension_of("(5 m)^(1e2147483647)"), None);
}

#[test]
fn unit_token_metadata_resolves_canonical_aliases_and_prefixed_tokens() {
    let metre = unit_token_metadata("m").expect("metre");
    assert_eq!(metre.id, "m");
    assert_eq!(metre.display_name, "metre");
    assert_eq!(metre.description, "Length (metre)");
    assert_eq!(metre.family, "Length");
    assert_eq!(metre.dimension, UnitDimension::LENGTH);
    assert!(metre.prefixable);

    let meters = unit_token_metadata("meters").expect("meters alias");
    assert_eq!(meters, metre);

    let km = unit_token_metadata("km").expect("km");
    assert_eq!(km.id, "km");
    assert_eq!(km.display_name, "kilometre");
    assert_eq!(km.description, "Length (kilometre)");
    assert_eq!(km.family, "Length");
    assert_eq!(km.dimension, UnitDimension::LENGTH);
    assert!(!km.prefixable);
    assert_eq!(unit_token_metadata("kilometers").expect("kilometers"), km);

    let unicode_micrometre = unit_token_metadata("µm").expect("µm");
    assert_eq!(unicode_micrometre.id, "um");
    assert_eq!(unicode_micrometre.display_name, "micrometre");
    assert_eq!(unicode_micrometre.description, "Length (micrometre)");

    let kwh = unit_token_metadata("kWh").expect("kWh");
    assert_eq!(kwh.display_name, "kilowatt-hour");
    assert_eq!(kwh.description, "Energy (kilowatt-hour)");
    assert_eq!(kwh.dimension, UnitDimension::ENERGY);
    assert!(!kwh.prefixable);

    for rejected in ["", "  ", "to", "base", "kft", "kmin", "mkg", "bogus", "m/s"] {
        assert!(
            unit_token_metadata(rejected).is_none(),
            "`{rejected}` must not resolve as a single unit token"
        );
    }
}
