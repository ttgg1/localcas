//! Typed constants catalog model shared by the bridge and the app.
//!
//! Static Sage mathematical constants live here as pure Rust data. SciPy
//! physical constants are converted from the worker's runtime catalog response
//! at the bridge boundary; no SciPy numeric values are hardcoded here.

use std::fmt;

use crate::mathlang::latex::identifier_latex;
use crate::mathlang::names::is_physical_constant_slug;
use crate::sage::protocol::Response;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstantSource {
    Sage,
    SciPy,
}

impl ConstantSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ConstantSource::Sage => "Sage",
            ConstantSource::SciPy => "SciPy",
        }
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
        if self.source.is_some_and(|source| constant.source != source) {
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
            let reason = error
                .map(|error| error.message)
                .filter(|message| !message.trim().is_empty())
                .unwrap_or_else(|| UNAVAILABLE_SCIPY_MESSAGE.to_string());
            return Ok(ConstantsCatalog {
                available: false,
                codata: None,
                entries: Self::static_sage_entries(),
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
                latex: format!("\\#{}", identifier_latex(&entry.name)),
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
