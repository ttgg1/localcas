use super::*;
use std::collections::HashSet;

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
