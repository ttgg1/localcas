//! Canonical unit vocabulary and unit-expression helpers.
//!
//! The worker unit catalog (Task 47) must resolve the same canonical ids and
//! aliases. Parser diagnostics and lowerings only ever emit ids from this
//! module, so lowering arguments stay deterministic ASCII text.

use std::collections::BTreeMap;

use crate::mathlang::ast::{BinaryOp, ConversionTarget, Expr, UnaryOp};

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

    pub const fn from_int(numerator: i64) -> Self {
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

/// Seven-dimensional physical dimension vector matching the worker order:
/// length, mass, time, current, temperature, amount, luminous intensity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitDimension {
    pub length: UnitExponent,
    pub mass: UnitExponent,
    pub time: UnitExponent,
    pub current: UnitExponent,
    pub temperature: UnitExponent,
    pub amount: UnitExponent,
    pub luminous: UnitExponent,
}

impl UnitDimension {
    pub const DIMENSIONLESS: Self = Self::from_int(0, 0, 0, 0, 0, 0, 0);
    pub const LENGTH: Self = Self::from_int(1, 0, 0, 0, 0, 0, 0);
    pub const MASS: Self = Self::from_int(0, 1, 0, 0, 0, 0, 0);
    pub const TIME: Self = Self::from_int(0, 0, 1, 0, 0, 0, 0);
    pub const CURRENT: Self = Self::from_int(0, 0, 0, 1, 0, 0, 0);
    pub const TEMPERATURE: Self = Self::from_int(0, 0, 0, 0, 1, 0, 0);
    pub const AMOUNT: Self = Self::from_int(0, 0, 0, 0, 0, 1, 0);
    pub const LUMINOUS: Self = Self::from_int(0, 0, 0, 0, 0, 0, 1);
    pub const FREQUENCY: Self = Self::from_int(0, 0, -1, 0, 0, 0, 0);
    pub const FORCE: Self = Self::from_int(1, 1, -2, 0, 0, 0, 0);
    pub const PRESSURE: Self = Self::from_int(-1, 1, -2, 0, 0, 0, 0);
    pub const ENERGY: Self = Self::from_int(2, 1, -2, 0, 0, 0, 0);
    pub const POWER: Self = Self::from_int(2, 1, -3, 0, 0, 0, 0);
    pub const CHARGE: Self = Self::from_int(0, 0, 1, 1, 0, 0, 0);
    pub const VOLTAGE: Self = Self::from_int(2, 1, -3, -1, 0, 0, 0);
    pub const CAPACITANCE: Self = Self::from_int(-2, -1, 4, 2, 0, 0, 0);
    pub const RESISTANCE: Self = Self::from_int(2, 1, -3, -2, 0, 0, 0);
    pub const CONDUCTANCE: Self = Self::from_int(-2, -1, 3, 2, 0, 0, 0);
    pub const MAGNETIC_FLUX: Self = Self::from_int(2, 1, -2, -1, 0, 0, 0);
    pub const MAGNETIC_FIELD: Self = Self::from_int(0, 1, -2, -1, 0, 0, 0);
    pub const INDUCTANCE: Self = Self::from_int(2, 1, -2, -2, 0, 0, 0);
    pub const ILLUMINANCE: Self = Self::from_int(-2, 0, 0, 0, 0, 0, 1);
    pub const DOSE: Self = Self::from_int(2, 0, -2, 0, 0, 0, 0);
    pub const CATALYTIC_ACTIVITY: Self = Self::from_int(0, 0, -1, 0, 0, 1, 0);
    pub const VELOCITY: Self = Self::from_int(1, 0, -1, 0, 0, 0, 0);
    pub const ACCELERATION: Self = Self::from_int(1, 0, -2, 0, 0, 0, 0);
    pub const VOLUME: Self = Self::from_int(3, 0, 0, 0, 0, 0, 0);
    pub const AREA: Self = Self::from_int(2, 0, 0, 0, 0, 0, 0);
    pub const WAVENUMBER: Self = Self::from_int(-1, 0, 0, 0, 0, 0, 0);
    pub const PERMITTIVITY: Self = Self::from_int(-3, -1, 4, 2, 0, 0, 0);
    pub const MAGNETIC_FIELD_STRENGTH: Self = Self::from_int(-1, 0, 0, 1, 0, 0, 0);

    pub const fn from_int(
        length: i64,
        mass: i64,
        time: i64,
        current: i64,
        temperature: i64,
        amount: i64,
        luminous: i64,
    ) -> Self {
        Self {
            length: UnitExponent::from_int(length),
            mass: UnitExponent::from_int(mass),
            time: UnitExponent::from_int(time),
            current: UnitExponent::from_int(current),
            temperature: UnitExponent::from_int(temperature),
            amount: UnitExponent::from_int(amount),
            luminous: UnitExponent::from_int(luminous),
        }
    }

    pub fn is_dimensionless(&self) -> bool {
        self.length.is_zero()
            && self.mass.is_zero()
            && self.time.is_zero()
            && self.current.is_zero()
            && self.temperature.is_zero()
            && self.amount.is_zero()
            && self.luminous.is_zero()
    }

    pub fn compatible(&self, other: &Self) -> bool {
        self == other
    }

    pub fn multiply(&self, other: &Self) -> Option<Self> {
        Some(Self {
            length: self.length.added_to(other.length)?,
            mass: self.mass.added_to(other.mass)?,
            time: self.time.added_to(other.time)?,
            current: self.current.added_to(other.current)?,
            temperature: self.temperature.added_to(other.temperature)?,
            amount: self.amount.added_to(other.amount)?,
            luminous: self.luminous.added_to(other.luminous)?,
        })
    }

    pub fn divided_by(&self, other: &Self) -> Option<Self> {
        Some(Self {
            length: self.length.added_to(other.length.negated()?)?,
            mass: self.mass.added_to(other.mass.negated()?)?,
            time: self.time.added_to(other.time.negated()?)?,
            current: self.current.added_to(other.current.negated()?)?,
            temperature: self.temperature.added_to(other.temperature.negated()?)?,
            amount: self.amount.added_to(other.amount.negated()?)?,
            luminous: self.luminous.added_to(other.luminous.negated()?)?,
        })
    }

    pub fn pow(&self, exponent: UnitExponent) -> Option<Self> {
        Some(Self {
            length: self.length.multiplied_by(exponent)?,
            mass: self.mass.multiplied_by(exponent)?,
            time: self.time.multiplied_by(exponent)?,
            current: self.current.multiplied_by(exponent)?,
            temperature: self.temperature.multiplied_by(exponent)?,
            amount: self.amount.multiplied_by(exponent)?,
            luminous: self.luminous.multiplied_by(exponent)?,
        })
    }
}

/// Static metadata for one canonical unit id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitMetadata {
    pub id: &'static str,
    pub display_name: &'static str,
    pub symbol: &'static str,
    pub description: &'static str,
    pub family: &'static str,
    pub dimension: UnitDimension,
    pub prefixable: bool,
    pub common_rank: Option<u8>,
}

pub static UNIT_METADATA: &[UnitMetadata] = &[
    UnitMetadata {
        id: "m",
        display_name: "metre",
        symbol: "m",
        description: "Length (metre)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "kg",
        display_name: "kilogram",
        symbol: "kg",
        description: "Mass (kilogram)",
        family: "Mass",
        dimension: UnitDimension::MASS,
        prefixable: false,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "g",
        display_name: "gram",
        symbol: "g",
        description: "Mass (gram)",
        family: "Mass",
        dimension: UnitDimension::MASS,
        prefixable: true,
        common_rank: Some(1),
    },
    UnitMetadata {
        id: "s",
        display_name: "second",
        symbol: "s",
        description: "Time (second)",
        family: "Time",
        dimension: UnitDimension::TIME,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "A",
        display_name: "ampere",
        symbol: "A",
        description: "Current (ampere)",
        family: "Current",
        dimension: UnitDimension::CURRENT,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "K",
        display_name: "kelvin",
        symbol: "K",
        description: "Temperature (kelvin)",
        family: "Temperature",
        dimension: UnitDimension::TEMPERATURE,
        prefixable: true,
        common_rank: Some(2),
    },
    UnitMetadata {
        id: "mol",
        display_name: "mole",
        symbol: "mol",
        description: "Amount (mole)",
        family: "Amount",
        dimension: UnitDimension::AMOUNT,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "cd",
        display_name: "candela",
        symbol: "cd",
        description: "Luminous intensity (candela)",
        family: "Luminous intensity",
        dimension: UnitDimension::LUMINOUS,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "Hz",
        display_name: "hertz",
        symbol: "Hz",
        description: "Frequency (hertz)",
        family: "Frequency",
        dimension: UnitDimension::FREQUENCY,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "N",
        display_name: "newton",
        symbol: "N",
        description: "Force (newton)",
        family: "Force",
        dimension: UnitDimension::FORCE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "Pa",
        display_name: "pascal",
        symbol: "Pa",
        description: "Pressure (pascal)",
        family: "Pressure",
        dimension: UnitDimension::PRESSURE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "J",
        display_name: "joule",
        symbol: "J",
        description: "Energy (joule)",
        family: "Energy",
        dimension: UnitDimension::ENERGY,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "W",
        display_name: "watt",
        symbol: "W",
        description: "Power (watt)",
        family: "Power",
        dimension: UnitDimension::POWER,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "C",
        display_name: "coulomb",
        symbol: "C",
        description: "Charge (coulomb)",
        family: "Charge",
        dimension: UnitDimension::CHARGE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "V",
        display_name: "volt",
        symbol: "V",
        description: "Voltage (volt)",
        family: "Voltage",
        dimension: UnitDimension::VOLTAGE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "F",
        display_name: "farad",
        symbol: "F",
        description: "Capacitance (farad)",
        family: "Capacitance",
        dimension: UnitDimension::CAPACITANCE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "ohm",
        display_name: "ohm",
        symbol: "ohm",
        description: "Resistance (ohm)",
        family: "Resistance",
        dimension: UnitDimension::RESISTANCE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "S",
        display_name: "siemens",
        symbol: "S",
        description: "Conductance (siemens)",
        family: "Conductance",
        dimension: UnitDimension::CONDUCTANCE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "Wb",
        display_name: "weber",
        symbol: "Wb",
        description: "Magnetic flux (weber)",
        family: "Magnetic flux",
        dimension: UnitDimension::MAGNETIC_FLUX,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "T",
        display_name: "tesla",
        symbol: "T",
        description: "Magnetic field (tesla)",
        family: "Magnetic field",
        dimension: UnitDimension::MAGNETIC_FIELD,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "H",
        display_name: "henry",
        symbol: "H",
        description: "Inductance (henry)",
        family: "Inductance",
        dimension: UnitDimension::INDUCTANCE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "lm",
        display_name: "lumen",
        symbol: "lm",
        description: "Luminous flux (lumen)",
        family: "Luminous flux",
        dimension: UnitDimension::LUMINOUS,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "lx",
        display_name: "lux",
        symbol: "lx",
        description: "Illuminance (lux)",
        family: "Illuminance",
        dimension: UnitDimension::ILLUMINANCE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "Bq",
        display_name: "becquerel",
        symbol: "Bq",
        description: "Frequency (becquerel)",
        family: "Frequency",
        dimension: UnitDimension::FREQUENCY,
        prefixable: true,
        common_rank: Some(4),
    },
    UnitMetadata {
        id: "Gy",
        display_name: "gray",
        symbol: "Gy",
        description: "Dose (gray)",
        family: "Dose",
        dimension: UnitDimension::DOSE,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "Sv",
        display_name: "sievert",
        symbol: "Sv",
        description: "Dose (sievert)",
        family: "Dose",
        dimension: UnitDimension::DOSE,
        prefixable: true,
        common_rank: Some(1),
    },
    UnitMetadata {
        id: "kat",
        display_name: "katal",
        symbol: "kat",
        description: "Catalytic activity (katal)",
        family: "Catalytic activity",
        dimension: UnitDimension::CATALYTIC_ACTIVITY,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "rad",
        display_name: "radian",
        symbol: "rad",
        description: "Angle (radian)",
        family: "Angle/dimensionless",
        dimension: UnitDimension::DIMENSIONLESS,
        prefixable: true,
        common_rank: Some(1),
    },
    UnitMetadata {
        id: "sr",
        display_name: "steradian",
        symbol: "sr",
        description: "Solid angle (steradian)",
        family: "Angle/dimensionless",
        dimension: UnitDimension::DIMENSIONLESS,
        prefixable: true,
        common_rank: Some(4),
    },
    UnitMetadata {
        id: "deg",
        display_name: "degree",
        symbol: "deg",
        description: "Angle (degree)",
        family: "Angle/dimensionless",
        dimension: UnitDimension::DIMENSIONLESS,
        prefixable: false,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "degC",
        display_name: "degree Celsius",
        symbol: "degC",
        description: "Temperature (degree Celsius)",
        family: "Temperature",
        dimension: UnitDimension::TEMPERATURE,
        prefixable: false,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "degF",
        display_name: "degree Fahrenheit",
        symbol: "degF",
        description: "Temperature (degree Fahrenheit)",
        family: "Temperature",
        dimension: UnitDimension::TEMPERATURE,
        prefixable: false,
        common_rank: Some(1),
    },
    UnitMetadata {
        id: "min",
        display_name: "minute",
        symbol: "min",
        description: "Time (minute)",
        family: "Time",
        dimension: UnitDimension::TIME,
        prefixable: false,
        common_rank: Some(4),
    },
    UnitMetadata {
        id: "h",
        display_name: "hour",
        symbol: "h",
        description: "Time (hour)",
        family: "Time",
        dimension: UnitDimension::TIME,
        prefixable: false,
        common_rank: Some(5),
    },
    UnitMetadata {
        id: "day",
        display_name: "day",
        symbol: "day",
        description: "Time (day)",
        family: "Time",
        dimension: UnitDimension::TIME,
        prefixable: false,
        common_rank: Some(6),
    },
    UnitMetadata {
        id: "L",
        display_name: "litre",
        symbol: "L",
        description: "Volume (litre)",
        family: "Volume",
        dimension: UnitDimension::VOLUME,
        prefixable: true,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "t",
        display_name: "tonne",
        symbol: "t",
        description: "Mass (tonne)",
        family: "Mass",
        dimension: UnitDimension::MASS,
        prefixable: true,
        common_rank: Some(4),
    },
    UnitMetadata {
        id: "ft",
        display_name: "foot",
        symbol: "ft",
        description: "Length (foot)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: false,
        common_rank: Some(4),
    },
    UnitMetadata {
        id: "in",
        display_name: "inch",
        symbol: "in",
        description: "Length (inch)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: false,
        common_rank: Some(5),
    },
    UnitMetadata {
        id: "yd",
        display_name: "yard",
        symbol: "yd",
        description: "Length (yard)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: false,
        common_rank: Some(7),
    },
    UnitMetadata {
        id: "mi",
        display_name: "mile",
        symbol: "mi",
        description: "Length (mile)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: false,
        common_rank: Some(6),
    },
    UnitMetadata {
        id: "lb",
        display_name: "pound",
        symbol: "lb",
        description: "Mass (pound)",
        family: "Mass",
        dimension: UnitDimension::MASS,
        prefixable: false,
        common_rank: Some(3),
    },
    UnitMetadata {
        id: "eV",
        display_name: "electronvolt",
        symbol: "eV",
        description: "Energy (electronvolt)",
        family: "Energy",
        dimension: UnitDimension::ENERGY,
        prefixable: true,
        common_rank: Some(1),
    },
    UnitMetadata {
        id: "angstrom",
        display_name: "angstrom",
        symbol: "angstrom",
        description: "Length (angstrom)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: false,
        common_rank: Some(10),
    },
    UnitMetadata {
        id: "barn",
        display_name: "barn",
        symbol: "barn",
        description: "Area (barn)",
        family: "Area",
        dimension: UnitDimension::AREA,
        prefixable: false,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "u",
        display_name: "atomic mass unit",
        symbol: "u",
        description: "Mass (atomic mass unit)",
        family: "Mass",
        dimension: UnitDimension::MASS,
        prefixable: false,
        common_rank: Some(5),
    },
    UnitMetadata {
        id: "au",
        display_name: "astronomical unit",
        symbol: "au",
        description: "Length (astronomical unit)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: false,
        common_rank: Some(11),
    },
    UnitMetadata {
        id: "ly",
        display_name: "light-year",
        symbol: "ly",
        description: "Length (light-year)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: false,
        common_rank: Some(12),
    },
    UnitMetadata {
        id: "pc",
        display_name: "parsec",
        symbol: "pc",
        description: "Length (parsec)",
        family: "Length",
        dimension: UnitDimension::LENGTH,
        prefixable: false,
        common_rank: Some(13),
    },
    UnitMetadata {
        id: "bar",
        display_name: "bar",
        symbol: "bar",
        description: "Pressure (bar)",
        family: "Pressure",
        dimension: UnitDimension::PRESSURE,
        prefixable: true,
        common_rank: Some(2),
    },
    UnitMetadata {
        id: "atm",
        display_name: "atmosphere",
        symbol: "atm",
        description: "Pressure (atmosphere)",
        family: "Pressure",
        dimension: UnitDimension::PRESSURE,
        prefixable: false,
        common_rank: Some(3),
    },
    UnitMetadata {
        id: "torr",
        display_name: "torr",
        symbol: "torr",
        description: "Pressure (torr)",
        family: "Pressure",
        dimension: UnitDimension::PRESSURE,
        prefixable: false,
        common_rank: Some(5),
    },
    UnitMetadata {
        id: "mmHg",
        display_name: "millimetre of mercury",
        symbol: "mmHg",
        description: "Pressure (millimetre of mercury)",
        family: "Pressure",
        dimension: UnitDimension::PRESSURE,
        prefixable: false,
        common_rank: Some(4),
    },
    UnitMetadata {
        id: "cal",
        display_name: "calorie",
        symbol: "cal",
        description: "Energy (calorie)",
        family: "Energy",
        dimension: UnitDimension::ENERGY,
        prefixable: true,
        common_rank: Some(5),
    },
    UnitMetadata {
        id: "erg",
        display_name: "erg",
        symbol: "erg",
        description: "Energy (erg)",
        family: "Energy",
        dimension: UnitDimension::ENERGY,
        prefixable: false,
        common_rank: Some(8),
    },
    UnitMetadata {
        id: "dyn",
        display_name: "dyne",
        symbol: "dyn",
        description: "Force (dyne)",
        family: "Force",
        dimension: UnitDimension::FORCE,
        prefixable: false,
        common_rank: Some(1),
    },
    UnitMetadata {
        id: "G",
        display_name: "gauss",
        symbol: "G",
        description: "Magnetic field (gauss)",
        family: "Magnetic field",
        dimension: UnitDimension::MAGNETIC_FIELD,
        prefixable: false,
        common_rank: Some(1),
    },
    UnitMetadata {
        id: "Mx",
        display_name: "maxwell",
        symbol: "Mx",
        description: "Magnetic flux (maxwell)",
        family: "Magnetic flux",
        dimension: UnitDimension::MAGNETIC_FLUX,
        prefixable: false,
        common_rank: Some(1),
    },
    UnitMetadata {
        id: "Oe",
        display_name: "oersted",
        symbol: "Oe",
        description: "Magnetic field strength (oersted)",
        family: "Magnetic field strength",
        dimension: UnitDimension::MAGNETIC_FIELD_STRENGTH,
        prefixable: false,
        common_rank: Some(0),
    },
    UnitMetadata {
        id: "arcmin",
        display_name: "arcminute",
        symbol: "arcmin",
        description: "Angle (arcminute)",
        family: "Angle/dimensionless",
        dimension: UnitDimension::DIMENSIONLESS,
        prefixable: false,
        common_rank: Some(2),
    },
    UnitMetadata {
        id: "arcsec",
        display_name: "arcsecond",
        symbol: "arcsec",
        description: "Angle (arcsecond)",
        family: "Angle/dimensionless",
        dimension: UnitDimension::DIMENSIONLESS,
        prefixable: false,
        common_rank: Some(3),
    },
    UnitMetadata {
        id: "rpm",
        display_name: "revolution per minute",
        symbol: "rpm",
        description: "Frequency (revolution per minute)",
        family: "Frequency",
        dimension: UnitDimension::FREQUENCY,
        prefixable: false,
        common_rank: Some(3),
    },
    UnitMetadata {
        id: "mph",
        display_name: "mile per hour",
        symbol: "mph",
        description: "Speed (mile per hour)",
        family: "Speed",
        dimension: UnitDimension::VELOCITY,
        prefixable: false,
        common_rank: Some(2),
    },
    UnitMetadata {
        id: "Wh",
        display_name: "watt-hour",
        symbol: "Wh",
        description: "Energy (watt-hour)",
        family: "Energy",
        dimension: UnitDimension::ENERGY,
        prefixable: true,
        common_rank: Some(6),
    },
];

/// Look up static metadata for a canonical (unprefixed) unit id.
pub fn unit_metadata(id: &str) -> Option<&'static UnitMetadata> {
    UNIT_METADATA.iter().find(|metadata| metadata.id == id)
}

/// Resolved metadata for a canonical unit id, alias/spelling, or allowed
/// immediate SI-prefixed unit token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitTokenMetadata {
    /// Canonical unit token/id (normalized, e.g. `m`, `km`, `MeV`, `ohm`).
    pub id: String,
    /// Human-readable unit name (e.g. `metre`, `kilometre`).
    pub display_name: String,
    /// One-line description derived from [`UNIT_METADATA`] (e.g. `Length (metre)`).
    pub description: String,
    /// Physical quantity family (e.g. `Length`).
    pub family: &'static str,
    pub dimension: UnitDimension,
    /// True only for an unprefixed canonical unit that accepts SI prefixes.
    pub prefixable: bool,
}

/// Resolve a single unit token (canonical id, alias/normalized spelling, or
/// allowed immediate SI-prefixed form) to inline metadata.
///
/// Rejects empty/whitespace-containing tokens, unknown spellings, and
/// prefixed forms whose base unit is not prefixable.
pub fn unit_token_metadata(raw: &str) -> Option<UnitTokenMetadata> {
    let token = raw.trim();
    if token.is_empty() || token.chars().any(char::is_whitespace) {
        return None;
    }
    let canonical = canonicalize_unit_spelling(token)?;
    if let Some(metadata) = unit_metadata(&canonical) {
        return Some(UnitTokenMetadata {
            id: metadata.id.to_string(),
            display_name: metadata.display_name.to_string(),
            description: metadata.description.to_string(),
            family: metadata.family,
            dimension: metadata.dimension,
            prefixable: metadata.prefixable,
        });
    }
    prefixed_unit_token_metadata(&canonical)
}

fn prefixed_unit_token_metadata(canonical_id: &str) -> Option<UnitTokenMetadata> {
    let mut best: Option<&UnitMetadata> = None;
    for metadata in UNIT_METADATA {
        if !metadata.prefixable {
            continue;
        }
        let Some(prefix_symbol) = canonical_id.strip_suffix(metadata.id) else {
            continue;
        };
        if prefix_symbol.is_empty() || !is_prefix_symbol(prefix_symbol) {
            continue;
        }
        if best.is_none_or(|current| metadata.id.len() > current.id.len()) {
            best = Some(metadata);
        }
    }
    let base = best?;
    let prefix_symbol = &canonical_id[..canonical_id.len() - base.id.len()];
    let prefix_name = prefix_long_name(prefix_symbol)?;
    let display_name = format!("{prefix_name}{}", base.display_name);
    Some(UnitTokenMetadata {
        id: canonical_id.to_string(),
        display_name: display_name.clone(),
        description: format!("{} ({display_name})", base.family),
        family: base.family,
        dimension: base.dimension,
        prefixable: false,
    })
}

fn is_prefix_symbol(symbol: &str) -> bool {
    UNIT_PREFIXES.iter().any(|(_, emitted)| *emitted == symbol)
}

fn prefix_long_name(symbol: &str) -> Option<&'static str> {
    let mut fallback: Option<&'static str> = None;
    for (spelling, emitted) in UNIT_PREFIXES {
        if *emitted != symbol {
            continue;
        }
        if *spelling != *emitted {
            return Some(*spelling);
        }
        fallback.get_or_insert(*spelling);
    }
    fallback
}

fn prefixed_unit_dimension(canonical_id: &str) -> Option<UnitDimension> {
    let mut prefixes: Vec<&str> = UNIT_PREFIXES.iter().map(|(text, _)| *text).collect();
    prefixes.sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
    prefixes.dedup();
    for prefix in prefixes {
        let Some(rest) = canonical_id.strip_prefix(prefix) else {
            continue;
        };
        if rest.is_empty() || !is_prefixable_unit(rest) {
            continue;
        }
        if let Some(metadata) = unit_metadata(rest) {
            return Some(metadata.dimension);
        }
    }
    None
}

/// Resolve a canonical or immediate SI-prefixed unit id to its dimension.
pub fn resolve_unit_dimension(id: &str) -> Option<UnitDimension> {
    if let Some(metadata) = unit_metadata(id) {
        return Some(metadata.dimension);
    }
    let canonical = canonicalize_unit_spelling(id)?;
    if let Some(metadata) = unit_metadata(&canonical) {
        return Some(metadata.dimension);
    }
    prefixed_unit_dimension(&canonical)
}

/// Combine the dimensions of all factors in a canonical unit expression.
/// Returns `None` when any factor is unknown or an exponent overflows.
pub fn composite_unit_dimension(unit: &UnitExpr) -> Option<UnitDimension> {
    let mut dimension = UnitDimension::DIMENSIONLESS;
    for factor in &unit.factors {
        let base = resolve_unit_dimension(&factor.id)?;
        let powered = base.pow(factor.exponent)?;
        dimension = dimension.multiply(&powered)?;
    }
    Some(dimension)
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

pub(crate) fn parse_number_exponent(raw: &str) -> Option<UnitExponent> {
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
#[path = "units_tests.rs"]
mod tests;
