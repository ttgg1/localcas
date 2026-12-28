//! Typed constants catalog model shared by the bridge and the app.
//!
//! Static Sage mathematical constants live here as pure Rust data. SciPy
//! physical constants are converted from the worker's runtime catalog response
//! at the bridge boundary; no SciPy numeric values are hardcoded here.

use std::fmt;

use crate::mathlang::latex::{escape_latex_text, physical_constant_latex};
use crate::mathlang::names::is_physical_constant_slug;
use crate::mathlang::units::{canonicalize_unit_spelling, unit_latex};
use crate::sage::protocol::Response;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ConstantSource {
    Sage,
    SciPy,
    Qalculate,
    /// Static catalog declared by a backend manifest, carrying the manifest
    /// display name as its provenance label.
    Manifest(String),
}

impl ConstantSource {
    pub fn as_str(&self) -> &str {
        match self {
            ConstantSource::Sage => "Sage",
            ConstantSource::SciPy => "SciPy",
            ConstantSource::Qalculate => "Qalculate!",
            ConstantSource::Manifest(label) => label,
        }
    }

    pub fn is_manifest(&self) -> bool {
        matches!(self, ConstantSource::Manifest(_))
    }
}

impl fmt::Display for ConstantSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstantCategory {
    Mathematical,
    Physical,
}

impl ConstantCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            ConstantCategory::Mathematical => "Mathematical",
            ConstantCategory::Physical => "Physical",
        }
    }
}

impl fmt::Display for ConstantCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogConstant {
    pub id: String,
    pub source: ConstantSource,
    pub category: ConstantCategory,
    /// Canonical identifier without `#` (for example `golden_ratio` or the
    /// normalized SciPy slug `speed_of_light_in_vacuum`).
    pub name: String,
    pub title: String,
    pub description: String,
    /// Expression inserted into the input editor (`golden_ratio`, `#c`-style
    /// `#slug` for SciPy entries).
    pub insert: String,
    pub latex: String,
    pub sage: String,
    pub python: Option<String>,
    pub value: String,
    pub units: Option<String>,
    pub uncertainty: Option<String>,
    pub relative_uncertainty: Option<String>,
    pub codata: Option<String>,
    pub scipy_key: Option<String>,
    pub aliases: Vec<String>,
    pub notes: Option<String>,
}

impl CatalogConstant {
    pub fn matches_query(&self, query: &str) -> bool {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return true;
        }
        let candidates = [
            Some(self.name.as_str()),
            Some(self.title.as_str()),
            Some(self.description.as_str()),
            Some(self.insert.as_str()),
            Some(self.value.as_str()),
            self.units.as_deref(),
            Some(self.sage.as_str()),
            self.python.as_deref(),
            self.scipy_key.as_deref(),
            self.notes.as_deref(),
        ];
        if candidates
            .into_iter()
            .flatten()
            .any(|field| field.to_lowercase().contains(&needle))
        {
            return true;
        }
        self.aliases
            .iter()
            .any(|alias| alias.to_lowercase().contains(&needle))
    }

    /// Typeset this constant's value (with units when present) for the detail
    /// preview. The symbolic `latex` field stays the source for symbol
    /// metadata and Copy LaTeX.
    pub fn value_latex(&self) -> String {
        constant_value_latex(&self.value, self.units.as_deref())
    }
}

/// Format a constant value and optional raw unit string as safe LaTeX.
pub fn constant_value_latex(value: &str, units: Option<&str>) -> String {
    let value_tex = format_constant_value_latex(value);
    let units_tex = match units.map(str::trim).filter(|units| !units.is_empty()) {
        Some(units) => unit_string_latex(units),
        None => String::new(),
    };
    if units_tex.is_empty() {
        value_tex
    } else {
        format!("{value_tex}\\,{units_tex}")
    }
}

fn format_constant_value_latex(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    match trimmed {
        "i" | "I" => return "\\mathrm{i}".to_string(),
        "inf" | "infinity" | "oo" => return "\\infty".to_string(),
        "-inf" | "-infinity" | "-oo" => return "-\\infty".to_string(),
        "NaN" | "nan" => return "\\mathrm{NaN}".to_string(),
        _ => {}
    }
    let (core, ellipsis) = match trimmed.strip_suffix("...") {
        Some(core) => (core.trim_end(), true),
        None => (trimmed, false),
    };
    let rendered = if let Some((mantissa, exponent)) = split_scientific_notation(core) {
        let mantissa = trim_trailing_decimal_zero(mantissa);
        match (is_numeric_literal(mantissa), normalize_exponent(exponent)) {
            (true, Some(exponent)) => {
                format!("{mantissa} \\times 10^{{{exponent}}}")
            }
            _ => format!("\\mathrm{{{}}}", escape_latex_text(core)),
        }
    } else if is_numeric_literal(core) {
        trim_trailing_decimal_zero(core).to_string()
    } else {
        format!("\\mathrm{{{}}}", escape_latex_text(core))
    };
    if ellipsis {
        format!("{rendered}\\ldots")
    } else {
        rendered
    }
}

fn trim_trailing_decimal_zero(value: &str) -> &str {
    value.strip_suffix(".0").unwrap_or(value)
}

fn split_scientific_notation(value: &str) -> Option<(&str, &str)> {
    let index = value.find(['e', 'E'])?;
    let (mantissa, exponent_with_marker) = value.split_at(index);
    let exponent = exponent_with_marker.get(1..)?;
    if exponent.is_empty() || exponent.contains(['e', 'E']) {
        return None;
    }
    Some((mantissa, exponent))
}

fn normalize_exponent(raw: &str) -> Option<String> {
    let (sign, digits) = match raw.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", raw.strip_prefix('+').unwrap_or(raw)),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Some("0".to_string());
    }
    Some(format!("{sign}{digits}"))
}

fn is_numeric_literal(value: &str) -> bool {
    let value = value.strip_prefix(['+', '-']).unwrap_or(value);
    let mut seen_digit = false;
    let mut seen_dot = false;
    for ch in value.chars() {
        if ch.is_ascii_digit() {
            seen_digit = true;
        } else if ch == '.' && !seen_dot {
            seen_dot = true;
        } else {
            return false;
        }
    }
    seen_digit
}

fn unit_string_latex(units: &str) -> String {
    let mut parser = UnitLatexParser {
        chars: units.chars().collect(),
        pos: 0,
    };
    parser.parse_expr(false).trim().to_string()
}

struct UnitLatexParser {
    chars: Vec<char>,
    pos: usize,
}

impl UnitLatexParser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn parse_expr(&mut self, stop_at_rparen: bool) -> String {
        let mut parts = Vec::new();
        loop {
            self.skip_separators();
            if self.at_end() || (stop_at_rparen && self.peek() == Some(')')) {
                break;
            }
            if matches!(self.peek(), Some('/') | Some('^')) {
                if let Some(ch) = self.peek() {
                    self.pos += 1;
                    parts.push(unit_token_latex(&ch.to_string()));
                }
                continue;
            }
            let start = self.pos;
            let term = self.parse_term();
            if self.pos == start {
                let ch = self.peek().unwrap_or(' ');
                self.pos += 1;
                parts.push(unit_token_latex(&ch.to_string()));
            } else if !term.is_empty() {
                parts.push(term);
            }
        }
        parts.join("\\,")
    }

    fn parse_term(&mut self) -> String {
        let mut rendered = self.parse_factor();
        if rendered.is_empty() {
            return rendered;
        }
        loop {
            let saved = self.pos;
            self.skip_whitespace();
            if self.peek() == Some('/') {
                self.pos += 1;
                self.skip_whitespace();
                let denominator = self.parse_factor();
                if denominator.is_empty() {
                    rendered.push('/');
                } else {
                    rendered.push('/');
                    rendered.push_str(&denominator);
                }
            } else {
                self.pos = saved;
                break;
            }
        }
        rendered
    }

    fn parse_factor(&mut self) -> String {
        self.skip_whitespace();
        let mut rendered = match self.peek() {
            Some('(') => {
                self.pos += 1;
                let inner = self.parse_expr(true);
                if self.peek() == Some(')') {
                    self.pos += 1;
                }
                format!("\\left({inner}\\right)")
            }
            Some(')') | Some('/') | Some('^') | Some('*') | None => return String::new(),
            Some(_) => {
                let atom = self.take_atom();
                if atom.is_empty() {
                    return String::new();
                }
                unit_atom_latex(&atom)
            }
        };
        if self.peek() == Some('^') {
            self.pos += 1;
            rendered.push_str(&self.parse_exponent());
        }
        rendered
    }

    fn take_atom(&mut self) -> String {
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() || matches!(ch, '(' | ')' | '/' | '*' | '^' | '·') {
                break;
            }
            self.pos += 1;
        }
        self.chars[start..self.pos].iter().collect()
    }

    fn parse_exponent(&mut self) -> String {
        if self.peek() == Some('(') {
            self.pos += 1;
            let mut content = String::new();
            while let Some(ch) = self.peek() {
                self.pos += 1;
                if ch == ')' {
                    break;
                }
                content.push(ch);
            }
            return match normalize_rational_exponent(&content) {
                Some(exponent) => format!("^{{{exponent}}}"),
                None => format!("^{{\\mathrm{{{}}}}}", escape_latex_text(content.trim())),
            };
        }
        let mut raw = String::new();
        if matches!(self.peek(), Some('+') | Some('-')) {
            if let Some(sign) = self.peek() {
                raw.push(sign);
                self.pos += 1;
            }
        }
        while let Some(ch) = self.peek().filter(|ch| ch.is_ascii_digit()) {
            raw.push(ch);
            self.pos += 1;
        }
        match normalize_exponent(&raw) {
            Some(exponent) => format!("^{{{exponent}}}"),
            None if raw.is_empty() => String::new(),
            None => format!("^{{\\mathrm{{{}}}}}", escape_latex_text(&raw)),
        }
    }

    fn skip_separators(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() || matches!(ch, '*' | '·') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }
}

fn normalize_rational_exponent(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    match trimmed.split_once('/') {
        Some((numerator, denominator)) => Some(format!(
            "{}/{}",
            normalize_exponent(numerator.trim())?,
            normalize_exponent(denominator.trim())?
        )),
        None => normalize_exponent(trimmed),
    }
}

fn unit_atom_latex(atom: &str) -> String {
    if let Some((base, subscript)) = atom.split_once('_') {
        if !subscript.is_empty() {
            if let Some(canonical) = canonicalize_unit_spelling(base) {
                let base_tex = unit_latex(&canonical);
                let subscript_tex = if subscript.bytes().all(|byte| byte.is_ascii_digit()) {
                    subscript.to_string()
                } else {
                    format!("\\mathrm{{{}}}", escape_latex_text(subscript))
                };
                return format!("{base_tex}_{{{subscript_tex}}}");
            }
        }
    }
    if let Some(canonical) = canonicalize_unit_spelling(atom) {
        return unit_latex(&canonical);
    }
    unit_token_latex(atom)
}

fn unit_token_latex(token: &str) -> String {
    format!("\\mathrm{{{}}}", escape_latex_text(token))
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CatalogFilter {
    pub source: Option<ConstantSource>,
    pub category: Option<ConstantCategory>,
    /// Case-insensitive substring matched against a constant's units text;
    /// empty means no unit filtering.
    pub unit: String,
    /// Case-insensitive substring matched against searchable fields.
    pub query: String,
}

impl CatalogFilter {
    pub fn matches(&self, constant: &CatalogConstant) -> bool {
        if self
            .source
            .as_ref()
            .is_some_and(|source| &constant.source != source)
        {
            return false;
        }
        if self
            .category
            .is_some_and(|category| constant.category != category)
        {
            return false;
        }
        let unit_needle = self.unit.trim().to_lowercase();
        if !unit_needle.is_empty()
            && !constant
                .units
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(&unit_needle)
        {
            return false;
        }
        constant.matches_query(&self.query)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantsCatalog {
    pub available: bool,
    pub codata: Option<String>,
    pub entries: Vec<CatalogConstant>,
    /// Friendly availability reason when SciPy is missing/unavailable.
    pub error: Option<String>,
}

pub const UNAVAILABLE_SCIPY_MESSAGE: &str =
    "SciPy is not available in the configured Sage Python; physical constants are unavailable.";

fn normalize_manifest_token(token: &str, physical: bool) -> String {
    let trimmed = token.trim();
    if physical {
        let bare = trimmed.trim_start_matches('#');
        format!("#{bare}")
    } else {
        trimmed.to_string()
    }
}

impl ConstantsCatalog {
    /// Convert a worker constants response into the typed app catalog.
    ///
    /// `available: false` is a successful outcome carrying the friendly reason
    /// and the static Sage catalog only. Malformed/failed worker responses are
    /// `Err` so the supervisor can restart the worker per protocol-error
    /// semantics.
    pub fn from_response(response: Response) -> Result<Self, String> {
        let Response::Constants {
            ok,
            available,
            codata,
            entries,
            error,
            ..
        } = response
        else {
            return Err(
                "protocol error: expected a constants catalog response from the worker".to_string(),
            );
        };

        if !ok {
            let detail = match error {
                Some(error) if !error.message.is_empty() => {
                    format!("{}: {}", error.kind, error.message)
                }
                Some(error) => error.kind,
                None => "worker reported an unspecified constants catalog error".to_string(),
            };
            return Err(format!(
                "worker could not load the physical constants catalog: {detail}"
            ));
        }

        if !available {
            let static_catalog_only = error.as_ref().is_some_and(|error| {
                matches!(
                    error.kind.as_str(),
                    "UnsupportedCapability" | "StaticCatalog"
                )
            });
            let reason = error
                .map(|error| error.message)
                .filter(|message| !message.trim().is_empty())
                .unwrap_or_else(|| UNAVAILABLE_SCIPY_MESSAGE.to_string());
            return Ok(ConstantsCatalog {
                available: false,
                codata: None,
                entries: if static_catalog_only {
                    Vec::new()
                } else {
                    Self::static_sage_entries()
                },
                error: Some(reason),
            });
        }

        let codata = codata
            .filter(|version| !version.trim().is_empty())
            .ok_or_else(|| {
                "malformed constants catalog response: missing CODATA provenance".to_string()
            })?;

        let mut seen_names = std::collections::HashSet::new();
        let mut scipy_entries = Vec::with_capacity(entries.len());
        for entry in entries {
            if !is_physical_constant_slug(&entry.name) {
                return Err(format!(
                    "malformed constants catalog entry: invalid constant name {:?}",
                    entry.name
                ));
            }
            if entry.title.trim().is_empty() || entry.scipy_key.trim().is_empty() {
                return Err(format!(
                    "malformed constants catalog entry `{}`: missing title or SciPy key",
                    entry.name
                ));
            }
            if entry.value.parse::<f64>().is_err()
                || entry.uncertainty.parse::<f64>().is_err()
                || entry.relative_uncertainty.parse::<f64>().is_err()
            {
                return Err(format!(
                    "malformed constants catalog entry `{}`: non-numeric runtime metadata",
                    entry.name
                ));
            }
            if !seen_names.insert(entry.name.clone()) {
                return Err(format!(
                    "malformed constants catalog response: duplicate constant `{}`",
                    entry.name
                ));
            }

            let python = python_equivalent(&entry.aliases, &entry.scipy_key);
            let units = if entry.unit.is_empty() {
                None
            } else {
                Some(entry.unit)
            };
            let uncertainty = if entry.uncertainty.is_empty() {
                None
            } else {
                Some(entry.uncertainty)
            };
            let relative_uncertainty = if entry.relative_uncertainty.is_empty() {
                None
            } else {
                Some(entry.relative_uncertainty)
            };
            scipy_entries.push(CatalogConstant {
                id: format!("scipy:{}", entry.name),
                source: ConstantSource::SciPy,
                category: ConstantCategory::Physical,
                name: entry.name.clone(),
                title: entry.title,
                description: "Physical constant reported by SciPy at runtime.".to_string(),
                insert: format!("#{}", entry.name),
                latex: physical_constant_latex(&entry.name),
                sage: format!("__localcas_physical_constant__('{}')", entry.name),
                python: Some(python),
                value: entry.value,
                units,
                uncertainty,
                relative_uncertainty,
                codata: Some(codata.clone()),
                scipy_key: Some(entry.scipy_key),
                aliases: entry.aliases,
                notes: None,
            });
        }

        let mut merged = Self::static_sage_entries();
        merged.extend(scipy_entries);
        Ok(ConstantsCatalog {
            available: true,
            codata: Some(codata),
            entries: merged,
            error: None,
        })
    }

    pub fn static_sage_entries() -> Vec<CatalogConstant> {
        vec![
            sage_entry(
                "pi",
                "Pi",
                "Ratio of a circle's circumference to its diameter.",
                "pi",
                "\\pi",
                "pi",
                "3.14159265358979323846...",
                &[],
                Some("Exact symbolic constant; use approx(pi, n) for digits."),
            ),
            sage_entry(
                "e",
                "Euler's number",
                "Base of the natural logarithm, e = exp(1).",
                "e",
                "e",
                "e",
                "2.71828182845904523536...",
                &[],
                Some("Exact symbolic constant; use approx(e, n) for digits."),
            ),
            sage_entry(
                "i",
                "Imaginary unit",
                "The imaginary unit i with i^2 = -1, also written I.",
                "i",
                "\\mathrm{i}",
                "I",
                "i",
                &["I"],
                Some("Exact symbolic constant; bare I is accepted as an alias."),
            ),
            sage_entry(
                "golden_ratio",
                "Golden ratio",
                "The golden ratio phi = (1 + sqrt(5))/2.",
                "golden_ratio",
                "\\phi",
                "golden_ratio",
                "1.61803398874989484820...",
                &[],
                Some("Use golden_ratio; phi remains an ordinary variable name."),
            ),
            sage_entry(
                "euler_gamma",
                "Euler-Mascheroni constant",
                "The Euler-Mascheroni constant gamma_E = 0.57721...",
                "euler_gamma",
                "\\gamma_E",
                "euler_gamma",
                "0.57721566490153286061...",
                &[],
                Some("Exact symbolic constant; gamma remains an ordinary variable."),
            ),
            sage_entry(
                "catalan",
                "Catalan's constant",
                "Catalan's constant G = 0.915965...",
                "catalan",
                "G",
                "catalan",
                "0.91596559417721901505...",
                &[],
                Some("Exact symbolic constant; use approx(catalan, n) for digits."),
            ),
            sage_entry(
                "log2",
                "Natural logarithm of 2",
                "The natural logarithm of 2, log(2).",
                "log2",
                "\\log(2)",
                "log2",
                "0.69314718055994530942...",
                &[],
                Some("Exact symbolic constant; log2 is a constant, not a function."),
            ),
            sage_entry(
                "khinchin",
                "Khinchin's constant",
                "Khinchin's constant K_0 = 2.6854520010...",
                "khinchin",
                "K_0",
                "khinchin",
                "2.68545200106530644531...",
                &[],
                Some("Exact symbolic constant defined by Khinchin's theorem."),
            ),
            sage_entry(
                "glaisher",
                "Glaisher-Kinkelin constant",
                "The Glaisher-Kinkelin constant A = 1.2824271291...",
                "glaisher",
                "A",
                "glaisher",
                "1.28242712910062263688...",
                &[],
                Some("Exact symbolic constant; use approx(glaisher, n) for digits."),
            ),
            sage_entry(
                "twinprime",
                "Twin prime constant",
                "The twin prime constant C_2 = 0.6601618158...",
                "twinprime",
                "C_2",
                "twinprime",
                "0.66016181584686957393...",
                &[],
                Some("Exact symbolic constant; use approx(twinprime, n) for digits."),
            ),
            sage_entry(
                "mertens",
                "Meissel-Mertens constant",
                "The Meissel-Mertens constant B_1 = 0.2614972128...",
                "mertens",
                "B_1",
                "mertens",
                "0.26149721284764278376...",
                &[],
                Some("Exact symbolic constant; use approx(mertens, n) for digits."),
            ),
            sage_entry(
                "inf",
                "Positive infinity",
                "Positive infinity, also written oo or infinity; -infinity is negative infinity.",
                "inf",
                "\\infty",
                "oo",
                "infinity",
                &["oo", "infinity"],
                Some("Exact symbolic extended-real value; not a finite number."),
            ),
        ]
    }

    /// Built-in Qalculate! constants catalog derived from the single curated
    /// metadata table shared with lowering.
    pub fn qalculate_entries() -> Vec<CatalogConstant> {
        let provenance = crate::cas::qalculate::BUILTIN_CONSTANTS_CATALOG.to_string();
        crate::mathlang::qalculate::QALCULATE_CONSTANTS
            .iter()
            .map(|constant| {
                let category = if constant.is_physical {
                    ConstantCategory::Physical
                } else {
                    ConstantCategory::Mathematical
                };
                let insert = if constant.is_physical {
                    format!("#{}", constant.preferred_alias)
                } else {
                    constant.preferred_alias.to_string()
                };
                let aliases: Vec<String> = constant
                    .aliases
                    .iter()
                    .map(|alias| (*alias).to_string())
                    .collect();
                let notes = if constant.is_physical {
                    Some(format!(
                        "Qalculate! name `{}`; bare physical names require the `#` prefix.",
                        constant.qalc_name
                    ))
                } else if constant.qalc_name != constant.slug {
                    Some(format!("Qalculate! name `{}`.", constant.qalc_name))
                } else {
                    None
                };
                CatalogConstant {
                    id: format!("qalculate:{}", constant.slug),
                    source: ConstantSource::Qalculate,
                    category,
                    name: constant.slug.to_string(),
                    title: constant.title.to_string(),
                    description: constant.description.to_string(),
                    insert,
                    latex: constant.latex.to_string(),
                    sage: if constant.is_physical {
                        format!("#{}", constant.preferred_alias)
                    } else {
                        constant.preferred_alias.to_string()
                    },
                    python: None,
                    value: constant.value.to_string(),
                    units: constant.units.map(str::to_string),
                    uncertainty: None,
                    relative_uncertainty: None,
                    codata: Some(provenance.clone()),
                    scipy_key: None,
                    aliases,
                    notes,
                }
            })
            .collect()
    }

    /// Alias for the built-in Qalculate! entry list.
    pub fn static_qalculate_entries() -> Vec<CatalogConstant> {
        Self::qalculate_entries()
    }

    /// Static Qalculate! catalog ready for immediate offline use in the app.
    pub fn static_qalculate_catalog() -> Self {
        Self {
            available: true,
            codata: Some(crate::cas::qalculate::BUILTIN_CONSTANTS_CATALOG.to_string()),
            entries: Self::qalculate_entries(),
            error: None,
        }
    }

    /// Build static entries for a manifest inline catalog. Returns an empty
    /// list for manifests without `[catalog] kind = "inline"`.
    pub fn manifest_entries(
        manifest: &crate::cas::manifest::BackendManifest,
    ) -> Vec<CatalogConstant> {
        Self::manifest_entries_for(manifest)
    }

    /// Build the static catalog declared by an inline manifest catalog.
    pub fn manifest_catalog(manifest: &crate::cas::manifest::BackendManifest) -> Self {
        let display_name = manifest.backend.display_name.clone();
        let entries = Self::manifest_entries(manifest);
        Self {
            available: true,
            codata: Some(format!("{display_name} manifest catalog")),
            entries,
            error: None,
        }
    }

    fn manifest_entries_for(
        manifest: &crate::cas::manifest::BackendManifest,
    ) -> Vec<CatalogConstant> {
        use crate::cas::manifest::CatalogKind;
        let Some(catalog) = manifest.catalog.as_ref() else {
            return Vec::new();
        };
        if !matches!(catalog.kind, CatalogKind::Inline | CatalogKind::External) {
            return Vec::new();
        }
        let label = manifest.backend.display_name.clone();
        let backend_id = manifest.backend.id.clone();
        let default_provenance = format!("{label} manifest catalog");
        catalog
            .constants
            .iter()
            .map(|constant| {
                let category =
                    if constant.physical || constant.category.as_deref() == Some("physical") {
                        ConstantCategory::Physical
                    } else {
                        ConstantCategory::Mathematical
                    };
                let insert = normalize_manifest_token(&constant.token, constant.physical);
                CatalogConstant {
                    id: format!("manifest:{backend_id}:{}", constant.slug),
                    source: ConstantSource::Manifest(label.clone()),
                    category,
                    name: constant.slug.clone(),
                    title: constant.title.clone(),
                    description: constant.description.clone(),
                    insert: insert.clone(),
                    latex: constant.latex.clone().unwrap_or_else(|| insert.clone()),
                    sage: insert,
                    python: None,
                    value: constant.value.clone(),
                    units: constant.units.clone(),
                    uncertainty: None,
                    relative_uncertainty: None,
                    codata: Some(
                        constant
                            .provenance
                            .clone()
                            .unwrap_or_else(|| default_provenance.clone()),
                    ),
                    scipy_key: None,
                    aliases: constant.aliases.clone(),
                    notes: None,
                }
            })
            .collect()
    }

    pub fn manifest_catalog_entries(&self) -> impl Iterator<Item = &CatalogConstant> {
        self.entries
            .iter()
            .filter(|entry| entry.source.is_manifest())
    }

    pub fn sage_entries(&self) -> impl Iterator<Item = &CatalogConstant> {
        self.entries
            .iter()
            .filter(|entry| entry.source == ConstantSource::Sage)
    }

    pub fn scipy_entries(&self) -> impl Iterator<Item = &CatalogConstant> {
        self.entries
            .iter()
            .filter(|entry| entry.source == ConstantSource::SciPy)
    }

    pub fn qalculate_catalog_entries(&self) -> impl Iterator<Item = &CatalogConstant> {
        self.entries
            .iter()
            .filter(|entry| entry.source == ConstantSource::Qalculate)
    }

    pub fn get(&self, id: &str) -> Option<&CatalogConstant> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn filter(&self, filter: &CatalogFilter) -> Vec<&CatalogConstant> {
        self.entries
            .iter()
            .filter(|constant| filter.matches(constant))
            .collect()
    }

    pub fn search(&self, query: &str) -> Vec<&CatalogConstant> {
        self.filter(&CatalogFilter {
            query: query.to_string(),
            ..Default::default()
        })
    }
}

/// Free-function alias for the built-in Qalculate! catalog entries.
pub fn qalculate_entries() -> Vec<CatalogConstant> {
    ConstantsCatalog::qalculate_entries()
}

/// Free-function alias for the static Qalculate! catalog.
pub fn static_qalculate_catalog() -> ConstantsCatalog {
    ConstantsCatalog::static_qalculate_catalog()
}

#[allow(clippy::too_many_arguments)]
fn sage_entry(
    name: &str,
    title: &str,
    description: &str,
    insert: &str,
    latex: &str,
    sage: &str,
    value: &str,
    aliases: &[&str],
    notes: Option<&str>,
) -> CatalogConstant {
    CatalogConstant {
        id: format!("sage:{name}"),
        source: ConstantSource::Sage,
        category: ConstantCategory::Mathematical,
        name: name.to_string(),
        title: title.to_string(),
        description: description.to_string(),
        insert: insert.to_string(),
        latex: latex.to_string(),
        sage: sage.to_string(),
        python: None,
        value: value.to_string(),
        units: None,
        uncertainty: None,
        relative_uncertainty: None,
        codata: None,
        scipy_key: None,
        aliases: aliases.iter().map(|alias| (*alias).to_string()).collect(),
        notes: notes.map(str::to_string),
    }
}

fn python_equivalent(aliases: &[String], scipy_key: &str) -> String {
    if let Some(alias) = aliases.first().filter(|alias| is_python_identifier(alias)) {
        return format!("scipy.constants.{alias}");
    }
    let escaped = scipy_key.replace('\\', "\\\\").replace('\'', "\\'");
    format!("scipy.constants.physical_constants['{escaped}']")
}

fn is_python_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
