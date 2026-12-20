//! Canonical unit vocabulary and unit-expression helpers.
//!
//! The worker unit catalog (Task 47) must resolve the same canonical ids and
//! aliases. Parser diagnostics and lowerings only ever emit ids from this
//! module, so lowering arguments stay deterministic ASCII text.

use std::collections::BTreeMap;

/// Canonical (unprefixed) unit ids supported by the parser and worker.
pub const CANONICAL_UNITS: &[&str] = &[
    "m", "kg", "g", "s", "A", "K", "mol", "cd", "Hz", "N", "Pa", "J", "W", "C", "V", "F", "ohm",
    "S", "Wb", "T", "H", "lm", "lx", "Bq", "Gy", "Sv", "kat", "rad", "sr", "deg", "degC", "degF",
    "min", "h", "day", "L", "t", "ft", "in", "yd", "mi", "lb", "eV", "angstrom", "barn", "u", "au",
    "ly", "pc", "bar", "atm", "torr", "mmHg", "cal", "erg", "dyn", "G", "Mx", "Oe", "arcmin",
    "arcsec", "rpm", "mph", "Wh",
];

/// Canonical unit ids that accept an immediate SI prefix (symbol or name).
pub const PREFIXABLE_UNITS: &[&str] = &[
    "m", "g", "s", "A", "K", "mol", "cd", "Hz", "N", "Pa", "J", "W", "C", "V", "F", "ohm", "S",
    "Wb", "T", "H", "lm", "lx", "Bq", "Gy", "Sv", "kat", "rad", "sr", "L", "t", "eV", "bar", "cal",
    "Wh",
];

/// Alias spelling -> canonical unit id. ASCII aliases are matched after
/// Unicode unit spellings are normalized (`Ω` -> `ohm`, `µ`/`μ` -> `u`,
/// `Å` -> `angstrom`, `°C` -> `degC`, `°F` -> `degF`, `°` -> `deg`).
pub const UNIT_ALIASES: &[(&str, &str)] = &[
    // SI base
    ("m", "m"),
    ("meter", "m"),
    ("meters", "m"),
    ("metre", "m"),
    ("metres", "m"),
    ("kg", "kg"),
    ("kilogram", "kg"),
    ("kilograms", "kg"),
    ("g", "g"),
    ("gram", "g"),
    ("grams", "g"),
    ("s", "s"),
    ("sec", "s"),
    ("secs", "s"),
    ("second", "s"),
    ("seconds", "s"),
    ("A", "A"),
    ("amp", "A"),
    ("amps", "A"),
    ("ampere", "A"),
    ("amperes", "A"),
    ("K", "K"),
    ("kelvin", "K"),
    ("kelvins", "K"),
    ("mol", "mol"),
    ("mole", "mol"),
    ("moles", "mol"),
    ("cd", "cd"),
    ("candela", "cd"),
    ("candelas", "cd"),
    // SI derived
    ("Hz", "Hz"),
    ("hertz", "Hz"),
    ("N", "N"),
    ("newton", "N"),
    ("newtons", "N"),
    ("Pa", "Pa"),
    ("pascal", "Pa"),
    ("pascals", "Pa"),
    ("J", "J"),
    ("joule", "J"),
    ("joules", "J"),
    ("W", "W"),
    ("watt", "W"),
    ("watts", "W"),
    ("C", "C"),
    ("coulomb", "C"),
    ("coulombs", "C"),
    ("V", "V"),
    ("volt", "V"),
    ("volts", "V"),
    ("F", "F"),
    ("farad", "F"),
    ("farads", "F"),
    ("ohm", "ohm"),
    ("ohms", "ohm"),
    ("Ohm", "ohm"),
    ("Ω", "ohm"),
    ("Ω", "ohm"),
    ("S", "S"),
    ("siemens", "S"),
    ("Wb", "Wb"),
    ("weber", "Wb"),
    ("webers", "Wb"),
    ("T", "T"),
    ("tesla", "T"),
    ("teslas", "T"),
    ("H", "H"),
    ("henry", "H"),
    ("henries", "H"),
    ("lm", "lm"),
    ("lumen", "lm"),
    ("lumens", "lm"),
    ("lx", "lx"),
    ("lux", "lx"),
    ("Bq", "Bq"),
    ("becquerel", "Bq"),
    ("becquerels", "Bq"),
    ("Gy", "Gy"),
    ("gray", "Gy"),
    ("grays", "Gy"),
    ("Sv", "Sv"),
    ("sievert", "Sv"),
    ("sieverts", "Sv"),
    ("kat", "kat"),
    ("katal", "kat"),
    ("katals", "kat"),
    // Angles and temperatures
    ("rad", "rad"),
    ("radian", "rad"),
    ("radians", "rad"),
    ("sr", "sr"),
    ("steradian", "sr"),
    ("steradians", "sr"),
    ("deg", "deg"),
    ("degree", "deg"),
    ("degrees", "deg"),
    ("°", "deg"),
    ("degC", "degC"),
    ("°C", "degC"),
    ("celsius", "degC"),
    ("Celsius", "degC"),
    ("degF", "degF"),
    ("°F", "degF"),
    ("fahrenheit", "degF"),
    ("Fahrenheit", "degF"),
    ("arcmin", "arcmin"),
    ("arcminute", "arcmin"),
    ("arcminutes", "arcmin"),
    ("arcsec", "arcsec"),
    ("arcsecond", "arcsec"),
    ("arcseconds", "arcsec"),
    ("rpm", "rpm"),
    // Time
    ("min", "min"),
    ("minute", "min"),
    ("minutes", "min"),
    ("h", "h"),
    ("hr", "h"),
    ("hrs", "h"),
    ("hour", "h"),
    ("hours", "h"),
    ("day", "day"),
    ("days", "day"),
    // Volume/mass/length
    ("L", "L"),
    ("l", "L"),
    ("liter", "L"),
    ("liters", "L"),
    ("litre", "L"),
    ("litres", "L"),
    ("t", "t"),
    ("tonne", "t"),
    ("tonnes", "t"),
    ("ft", "ft"),
    ("foot", "ft"),
    ("feet", "ft"),
    ("in", "in"),
    ("inch", "in"),
    ("inches", "in"),
    ("yd", "yd"),
    ("yard", "yd"),
    ("yards", "yd"),
    ("mi", "mi"),
    ("mile", "mi"),
    ("miles", "mi"),
    ("lb", "lb"),
    ("lbs", "lb"),
    ("pound", "lb"),
    ("pounds", "lb"),
    ("mph", "mph"),
    // Energy/atomic/astronomy/mechanics
    ("Wh", "Wh"),
    ("watt_hour", "Wh"),
    ("watt_hours", "Wh"),
    ("eV", "eV"),
    ("electronvolt", "eV"),
    ("electronvolts", "eV"),
    ("electron_volt", "eV"),
    ("electron_volts", "eV"),
    ("angstrom", "angstrom"),
    ("angstroms", "angstrom"),
    ("Å", "angstrom"),
    ("å", "angstrom"),
    ("barn", "barn"),
    ("barns", "barn"),
    ("u", "u"),
    ("amu", "u"),
    ("atomic_mass_unit", "u"),
    ("au", "au"),
    ("AU", "au"),
    ("astronomical_unit", "au"),
    ("astronomical_units", "au"),
    ("ly", "ly"),
    ("lightyear", "ly"),
    ("lightyears", "ly"),
    ("light_year", "ly"),
    ("light_years", "ly"),
    ("pc", "pc"),
    ("parsec", "pc"),
    ("parsecs", "pc"),
    ("bar", "bar"),
    ("bars", "bar"),
    ("atm", "atm"),
    ("atmosphere", "atm"),
    ("atmospheres", "atm"),
    ("torr", "torr"),
    ("Torr", "torr"),
    ("mmHg", "mmHg"),
    ("cal", "cal"),
    ("calorie", "cal"),
    ("calories", "cal"),
    ("erg", "erg"),
    ("ergs", "erg"),
    ("dyn", "dyn"),
    ("dyne", "dyn"),
    ("dynes", "dyn"),
    ("G", "G"),
    ("gauss", "G"),
    ("Mx", "Mx"),
    ("maxwell", "Mx"),
    ("maxwells", "Mx"),
    ("Oe", "Oe"),
    ("oersted", "Oe"),
    ("oersteds", "Oe"),
];

/// Prefix spelling -> emitted prefix symbol. Longer forms are listed first;
/// parsing also continues past a prefix whose remainder is not a unit.
pub const UNIT_PREFIXES: &[(&str, &str)] = &[
    ("yocto", "y"),
    ("zepto", "z"),
    ("atto", "a"),
    ("femto", "f"),
    ("pico", "p"),
    ("nano", "n"),
    ("micro", "u"),
    ("milli", "m"),
    ("centi", "c"),
    ("deci", "d"),
    ("deca", "da"),
    ("deka", "da"),
    ("hecto", "h"),
    ("kilo", "k"),
    ("mega", "M"),
    ("giga", "G"),
    ("tera", "T"),
    ("peta", "P"),
    ("exa", "E"),
    ("zetta", "Z"),
    ("yotta", "Y"),
    ("da", "da"),
    ("Y", "Y"),
    ("Z", "Z"),
    ("E", "E"),
    ("P", "P"),
    ("T", "T"),
    ("G", "G"),
    ("M", "M"),
    ("k", "k"),
    ("h", "h"),
    ("d", "d"),
    ("c", "c"),
    ("m", "m"),
    ("u", "u"),
    ("n", "n"),
    ("p", "p"),
    ("f", "f"),
    ("a", "a"),
    ("z", "z"),
    ("y", "y"),
];

/// Normalize Unicode unit spellings before alias/prefix lookup.
pub fn normalize_unit_spelling(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            'µ' | 'μ' => out.push('u'),
            'Ω' | 'Ω' => out.push_str("ohm"),
            'Å' | 'å' => out.push_str("angstrom"),
            '°' => match chars.peek() {
                Some('C') => {
                    chars.next();
                    out.push_str("degC");
                }
                Some('F') => {
                    chars.next();
                    out.push_str("degF");
                }
                _ => out.push_str("deg"),
            },
            other => out.push(other),
        }
    }
    out
}

/// Resolve a unit spelling (including Unicode and immediate SI prefixes) to its
/// canonical id. Returns `None` for unknown or malformed unit atoms.
pub fn canonicalize_unit_spelling(raw: &str) -> Option<String> {
    if raw.is_empty() || raw == "µ" || raw == "μ" {
        return None;
    }
    let spelling = normalize_unit_spelling(raw);
    if let Some((_, canonical)) = UNIT_ALIASES.iter().find(|(alias, _)| *alias == spelling) {
        return Some((*canonical).to_string());
    }
    for (prefix_text, prefix_symbol) in UNIT_PREFIXES {
        let Some(rest) = spelling.strip_prefix(prefix_text) else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        if let Some((_, base)) = UNIT_ALIASES.iter().find(|(alias, _)| *alias == rest) {
            if is_prefixable_unit(base) {
                return Some(format!("{prefix_symbol}{base}"));
            }
        }
    }
    None
}

/// Whether `id` is a canonical unprefixed base unit that accepts an SI prefix.
pub fn is_prefixable_unit(id: &str) -> bool {
    PREFIXABLE_UNITS.contains(&id)
}

/// Whether `id` is a canonical unprefixed base unit.
pub fn is_canonical_unit(id: &str) -> bool {
    CANONICAL_UNITS.contains(&id)
}

/// LaTeX rendering for a single canonical unit id (without exponent).
pub fn unit_latex(id: &str) -> String {
    match id {
        "ohm" => "\\Omega".to_string(),
        "angstrom" => "\\mathring{\\mathrm{A}}".to_string(),
        "deg" => "{}^\\circ".to_string(),
        "degC" => "{}^\\circ\\mathrm{C}".to_string(),
        "degF" => "{}^\\circ\\mathrm{F}".to_string(),
        _ => {
            if let Some(rest) = id.strip_prefix('u') {
                if !rest.is_empty() && is_prefixable_unit(rest) {
                    return format!("\\mu{}", unit_latex(rest));
                }
            }
            format!("\\mathrm{{{id}}}")
        }
    }
}

/// Reduced rational exponent for a unit factor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitExponent {
    pub numerator: i64,
    pub denominator: i64,
}

impl UnitExponent {
    /// Construct a reduced exponent with a positive denominator.
    pub fn new(numerator: i64, denominator: i64) -> Option<Self> {
        if denominator == 0 {
            return None;
        }
        let (numerator, denominator) = if denominator < 0 {
            (numerator.checked_neg()?, denominator.checked_neg()?)
        } else {
            (numerator, denominator)
        };
        let divisor = gcd(numerator.unsigned_abs(), denominator.unsigned_abs()) as i64;
        Some(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    pub fn from_int(numerator: i64) -> Self {
        Self {
            numerator,
            denominator: 1,
        }
    }

    pub fn is_one(self) -> bool {
        self.numerator == 1 && self.denominator == 1
    }

    pub fn is_zero(self) -> bool {
        self.numerator == 0
    }

    pub fn is_negative(self) -> bool {
        self.numerator < 0
    }

    pub fn negated(self) -> Option<Self> {
        Some(Self {
            numerator: self.numerator.checked_neg()?,
            denominator: self.denominator,
        })
    }

    pub fn abs(self) -> Option<Self> {
        Some(Self {
            numerator: self.numerator.checked_abs()?,
            denominator: self.denominator,
        })
    }

    pub fn multiplied_by(self, other: Self) -> Option<Self> {
        let numerator = self.numerator.checked_mul(other.numerator)?;
        let denominator = self.denominator.checked_mul(other.denominator)?;
        Self::new(numerator, denominator)
    }

    pub fn added_to(self, other: Self) -> Option<Self> {
        let left = self.numerator.checked_mul(other.denominator)?;
        let right = other.numerator.checked_mul(self.denominator)?;
        let numerator = left.checked_add(right)?;
        let denominator = self.denominator.checked_mul(other.denominator)?;
        Self::new(numerator, denominator)
    }
}

fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}

/// One canonical unit id raised to a reduced rational exponent.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnitFactor {
    pub id: String,
    pub exponent: UnitExponent,
}

impl UnitFactor {
    pub fn new(id: impl Into<String>, exponent: UnitExponent) -> Self {
        Self {
            id: id.into(),
            exponent,
        }
    }
}

/// Canonical product of unit factors with reduced, non-zero exponents.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnitExpr {
    pub factors: Vec<UnitFactor>,
}

impl UnitExpr {
    pub fn dimensionless() -> Self {
        Self {
            factors: Vec::new(),
        }
    }

    pub fn single(id: impl Into<String>, exponent: UnitExponent) -> Self {
        let factors = if exponent.is_zero() {
            Vec::new()
        } else {
            vec![UnitFactor::new(id, exponent)]
        };
        Self { factors }
    }

    pub fn from_factors(factors: impl IntoIterator<Item = UnitFactor>) -> Option<Self> {
        let mut merged: BTreeMap<String, UnitExponent> = BTreeMap::new();
        for factor in factors {
            if factor.exponent.is_zero() {
                continue;
            }
            if let Some(existing) = merged.get_mut(&factor.id) {
                *existing = existing.added_to(factor.exponent)?;
            } else {
                merged.insert(factor.id, factor.exponent);
            }
        }
        let mut factors: Vec<UnitFactor> = merged
            .into_iter()
            .filter(|(_, exponent)| !exponent.is_zero())
            .map(|(id, exponent)| UnitFactor::new(id, exponent))
            .collect();
        factors.sort_by(|left, right| canonical_cmp(&left.id, &right.id));
        Some(Self { factors })
    }

    pub fn is_empty(&self) -> bool {
        self.factors.is_empty()
    }

    pub fn multiply(&self, other: &Self) -> Option<Self> {
        Self::from_factors(self.factors.iter().chain(other.factors.iter()).cloned())
    }

    pub fn divided_by(&self, other: &Self) -> Option<Self> {
        let mut factors = self.factors.clone();
        for factor in &other.factors {
            factors.push(UnitFactor::new(
                factor.id.clone(),
                factor.exponent.negated()?,
            ));
        }
        Self::from_factors(factors)
    }

    pub fn pow(&self, exponent: UnitExponent) -> Option<Self> {
        let mut factors = Vec::with_capacity(self.factors.len());
        for factor in &self.factors {
            factors.push(UnitFactor::new(
                factor.id.clone(),
                factor.exponent.multiplied_by(exponent)?,
            ));
        }
        Self::from_factors(factors)
    }

    /// Deterministic ASCII canonical string used by lowering.
    pub fn canonical_string(&self) -> String {
        let (positive, negative) = self.partition_factors();
        if positive.is_empty() && negative.is_empty() {
            return "1".to_string();
        }
        if positive.is_empty() {
            return negative
                .iter()
                .map(|factor| canonical_atom(&factor.id, factor.exponent))
                .collect::<Vec<_>>()
                .join(" ");
        }
        let numerator = positive
            .iter()
            .map(|factor| canonical_atom(&factor.id, factor.exponent))
            .collect::<Vec<_>>()
            .join(" ");
        if negative.is_empty() {
            return numerator;
        }
        let denominator = negative
            .iter()
            .map(|factor| canonical_atom(&factor.id, denominator_exponent(factor.exponent)))
            .collect::<Vec<_>>()
            .join(" ");
        if negative.len() > 1 {
            format!("{numerator}/({denominator})")
        } else {
            format!("{numerator}/{denominator}")
        }
    }

    /// LaTeX rendering for a unit expression.
    pub fn latex(&self) -> String {
        let (positive, negative) = self.partition_factors();
        if positive.is_empty() && negative.is_empty() {
            return "1".to_string();
        }
        if positive.is_empty() {
            return negative
                .iter()
                .map(|factor| latex_atom(&factor.id, factor.exponent))
                .collect::<Vec<_>>()
                .join("\\,");
        }
        let numerator = positive
            .iter()
            .map(|factor| latex_atom(&factor.id, factor.exponent))
            .collect::<Vec<_>>()
            .join("\\,");
        if negative.is_empty() {
            return numerator;
        }
        let denominator = negative
            .iter()
            .map(|factor| latex_atom(&factor.id, denominator_exponent(factor.exponent)))
            .collect::<Vec<_>>()
            .join("\\,");
        if negative.len() > 1 {
            format!("{numerator}/\\left({denominator}\\right)")
        } else {
            format!("{numerator}/{denominator}")
        }
    }

    fn partition_factors(&self) -> (Vec<&UnitFactor>, Vec<&UnitFactor>) {
        let mut positive = Vec::new();
        let mut negative = Vec::new();
        for factor in &self.factors {
            if factor.exponent.is_negative() {
                negative.push(factor);
            } else if !factor.exponent.is_zero() {
                positive.push(factor);
            }
        }
        (positive, negative)
    }
}

fn denominator_exponent(exponent: UnitExponent) -> UnitExponent {
    exponent.abs().unwrap_or(UnitExponent {
        numerator: i64::MAX,
        denominator: exponent.denominator,
    })
}

fn canonical_atom(id: &str, exponent: UnitExponent) -> String {
    if exponent.is_one() {
        id.to_string()
    } else {
        format!("{id}^{}", canonical_exponent_body(exponent))
    }
}

fn canonical_exponent_body(exponent: UnitExponent) -> String {
    if exponent.denominator == 1 {
        exponent.numerator.to_string()
    } else {
        format!("({}/{})", exponent.numerator, exponent.denominator)
    }
}

fn latex_atom(id: &str, exponent: UnitExponent) -> String {
    let base = unit_latex(id);
    if exponent.is_one() {
        base
    } else if exponent.denominator == 1 {
        format!("{base}^{{{}}}", exponent.numerator)
    } else {
        format!("{base}^{{{}/{}}}", exponent.numerator, exponent.denominator)
    }
}

fn canonical_cmp(left: &str, right: &str) -> std::cmp::Ordering {
    base_order_rank(left)
        .cmp(&base_order_rank(right))
        .then_with(|| left.cmp(right))
}

fn base_order_rank(id: &str) -> usize {
    const BASE_ORDER: &[&str] = &["kg", "m", "s", "A", "K", "mol", "cd"];
    BASE_ORDER
        .iter()
        .position(|candidate| *candidate == id)
        .unwrap_or(BASE_ORDER.len())
}

#[cfg(test)]
#[path = "units_tests.rs"]
mod tests;
