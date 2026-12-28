//! Constants picker rows, preferred aliases, search ranking, and notes.

use std::collections::HashSet;

use crate::assist::{AssistKind, AssistRow};
use crate::constants::{
    CatalogConstant, ConstantCategory, ConstantSource, ConstantsCatalog, UNAVAILABLE_SCIPY_MESSAGE,
};

/// Preferred conventional short aliases keyed by normalized SciPy slug.
///
/// Each list is ordered by preference; the first alias actually present in the
/// constant's runtime `aliases` list is used. Matching is also attempted on the
/// normalized title so small slug/title spelling differences stay stable.
const PREFERRED_ALIASES: &[(&str, &[&str])] = &[
    ("speed_of_light_in_vacuum", &["c", "speed_of_light"]),
    ("vacuum_mag_permeability", &["mu_0"]),
    ("vacuum_magnetic_permeability", &["mu_0"]),
    ("vacuum_electric_permittivity", &["epsilon_0"]),
    ("planck_constant", &["h", "Planck"]),
    ("reduced_planck_constant", &["hbar"]),
    (
        "newtonian_constant_of_gravitation",
        &["G", "gravitational_constant"],
    ),
    ("standard_acceleration_of_gravity", &["g"]),
    ("elementary_charge", &["e", "elementary_charge"]),
    ("electron_volt", &["eV", "electron_volt"]),
    ("molar_gas_constant", &["R", "gas_constant"]),
    ("fine_structure_constant", &["alpha", "fine_structure"]),
    ("avogadro_constant", &["N_A", "Avogadro"]),
    ("boltzmann_constant", &["k_B", "k", "Boltzmann"]),
    ("stefan_boltzmann_constant", &["sigma", "Stefan_Boltzmann"]),
    ("wien_wavelength_displacement_law_constant", &["Wien"]),
    ("rydberg_constant", &["Rydberg"]),
    ("electron_mass", &["m_e", "electron_mass"]),
    ("proton_mass", &["m_p", "proton_mass"]),
    ("neutron_mass", &["m_n", "neutron_mass"]),
    ("atomic_mass_constant", &["u", "atomic_mass"]),
];

/// Friendly unavailability note for the constants popup, if SciPy is missing.
pub fn constant_note(catalog: &ConstantsCatalog) -> Option<String> {
    if catalog.available && catalog.error.is_none() {
        return None;
    }
    Some(
        catalog
            .error
            .clone()
            .filter(|message| !message.trim().is_empty())
            .unwrap_or_else(|| UNAVAILABLE_SCIPY_MESSAGE.to_string()),
    )
}

/// Build constants picker rows for `query`, ranked and filtered case-insensitively.
///
/// Static Sage entries always remain available with bare insertion text.
/// Physical SciPy entries insert `#c`-style aliases, falling back to the
/// canonical `#slug`. When SciPy is unavailable, only static entries are
/// offered and [`constant_note`] carries the friendly explanation.
pub fn constant_picker_rows(catalog: &ConstantsCatalog, query: &str) -> Vec<AssistRow> {
    let query_lower = query.trim().to_lowercase();
    let dynamic_unavailable = !catalog.available || catalog.error.is_some();
    let mut ranked: Vec<(u8, AssistRow)> = Vec::new();
    let mut seen_inserts: HashSet<String> = HashSet::new();

    for constant in &catalog.entries {
        if matches!(
            &constant.source,
            ConstantSource::SciPy | ConstantSource::Qalculate | ConstantSource::Manifest(_)
        ) && dynamic_unavailable
        {
            continue;
        }
        let primary_insert = primary_insert(constant);
        let (value_units, provenance) = value_units_and_provenance(constant, catalog);
        let description = row_description(constant, &value_units);
        let meta = format!("{value_units} · {provenance}");
        let group = Some(constant.category.as_str().to_string());

        if let Some(tier) = primary_match_tier(constant, &primary_insert, &query_lower) {
            if seen_inserts.insert(primary_insert.clone()) {
                let row = AssistRow {
                    kind: AssistKind::Constant,
                    display: display_text(constant, &primary_insert),
                    insert_text: primary_insert.clone(),
                    detail: constant.title.clone(),
                    signature: primary_insert.clone(),
                    description: description.clone(),
                    example: primary_insert.clone(),
                    meta: meta.clone(),
                    group: group.clone(),
                };
                ranked.push((tier, row));
            }
        }

        if query_lower.is_empty() {
            continue;
        }
        for alias in &constant.aliases {
            if alias == &preferred_alias(constant).unwrap_or_default() {
                continue;
            }
            let alias_insert = match &constant.source {
                ConstantSource::SciPy => format!("#{alias}"),
                ConstantSource::Sage => alias.clone(),
                ConstantSource::Qalculate | ConstantSource::Manifest(_) => {
                    if constant.category == ConstantCategory::Physical {
                        format!("#{alias}")
                    } else {
                        alias.clone()
                    }
                }
            };
            let Some(tier) = alias_match_tier(alias, &query_lower) else {
                continue;
            };
            if !seen_inserts.insert(alias_insert.clone()) {
                continue;
            }
            let row = AssistRow {
                kind: AssistKind::Constant,
                display: alias_insert.clone(),
                insert_text: alias_insert.clone(),
                detail: format!("{} (alias of {})", constant.title, primary_insert),
                signature: alias_insert.clone(),
                description: description.clone(),
                example: alias_insert,
                meta: meta.clone(),
                group: group.clone(),
            };
            ranked.push((tier, row));
        }
    }

    ranked.sort_by_key(|(tier, _)| *tier);
    ranked.into_iter().map(|(_, row)| row).collect()
}

/// Resolved constant metadata for one source token, ready for inline display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantDetails<'a> {
    pub constant: &'a CatalogConstant,
    /// Canonical/preferred insertion token (`#c`, `#slug`, or bare `pi`).
    pub token: String,
    pub title: String,
    pub description: String,
    pub value: String,
    pub units: Option<String>,
    /// Formatted `value units` or `value dimensionless`.
    pub value_units: String,
    /// Source/provenance line (e.g. `SciPy · CODATA 2022`, `Sage · exact`).
    pub provenance: String,
    pub source: ConstantSource,
    pub category: ConstantCategory,
}

impl ConstantDetails<'_> {
    /// Concise description for the inline help line: the title for runtime
    /// SciPy entries (whose catalog description is generic) and the catalog
    /// description for static Sage constants (falling back to the title).
    pub fn inline_description(&self) -> &str {
        match &self.source {
            ConstantSource::SciPy => self.title.as_str(),
            ConstantSource::Sage | ConstantSource::Qalculate | ConstantSource::Manifest(_)
                if !self.description.is_empty() =>
            {
                self.description.as_str()
            }
            ConstantSource::Sage | ConstantSource::Qalculate | ConstantSource::Manifest(_) => {
                self.title.as_str()
            }
        }
    }
}

/// Resolve an exact constant source token against the current catalog.
///
/// `#alias`/`#slug` tokens resolve runtime SciPy physical constants when the
/// catalog is available (`available && error.is_none()`); bare static Sage
/// names/aliases resolve the bundled Sage constants and stay usable when
/// SciPy is absent. Unknown tokens, bare physical-constant names, and
/// unavailable SciPy entries return `None`.
pub fn constant_for_token<'a>(
    catalog: &'a ConstantsCatalog,
    token: &str,
) -> Option<ConstantDetails<'a>> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (name, hashed) = match trimmed.strip_prefix('#') {
        Some(rest) => (rest, true),
        None => (trimmed, false),
    };
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let catalog_ready = catalog.available && catalog.error.is_none();
    if hashed {
        if !catalog_ready {
            return None;
        }
        let constant = catalog
            .entries
            .iter()
            .find(|constant| {
                constant.source == ConstantSource::SciPy && scipy_token_matches(constant, name)
            })
            .or_else(|| {
                catalog.entries.iter().find(|constant| {
                    constant.source == ConstantSource::Qalculate
                        && constant.category == ConstantCategory::Physical
                        && qalculate_token_matches(constant, name)
                })
            })
            .or_else(|| {
                catalog.entries.iter().find(|constant| {
                    matches!(&constant.source, ConstantSource::Manifest(_))
                        && constant.category == ConstantCategory::Physical
                        && manifest_token_matches(constant, name)
                })
            })?;
        return Some(constant_details(constant, catalog));
    }
    let constant = catalog
        .entries
        .iter()
        .find(|constant| {
            constant.source == ConstantSource::Sage && sage_token_matches(constant, name)
        })
        .or_else(|| {
            if !catalog_ready {
                return None;
            }
            catalog.entries.iter().find(|constant| {
                constant.source == ConstantSource::Qalculate
                    && constant.category == ConstantCategory::Mathematical
                    && qalculate_token_matches(constant, name)
            })
        })
        .or_else(|| {
            if !catalog_ready {
                return None;
            }
            catalog.entries.iter().find(|constant| {
                matches!(&constant.source, ConstantSource::Manifest(_))
                    && constant.category == ConstantCategory::Mathematical
                    && manifest_token_matches(constant, name)
            })
        })?;
    Some(constant_details(constant, catalog))
}

fn scipy_token_matches(constant: &CatalogConstant, name: &str) -> bool {
    preferred_alias(constant).is_some_and(|alias| alias == name)
        || constant.aliases.iter().any(|alias| alias == name)
        || canonical_slug(constant) == name
        || constant.name == name
}

fn sage_token_matches(constant: &CatalogConstant, name: &str) -> bool {
    constant.name == name
        || primary_insert(constant) == name
        || constant.aliases.iter().any(|alias| alias == name)
}

fn qalculate_token_matches(constant: &CatalogConstant, name: &str) -> bool {
    constant.name == name
        || preferred_alias(constant).is_some_and(|alias| alias == name)
        || primary_insert(constant).trim_start_matches('#') == name
        || constant.aliases.iter().any(|alias| alias == name)
}

fn manifest_token_matches(constant: &CatalogConstant, name: &str) -> bool {
    constant.name == name
        || constant.insert.trim().trim_start_matches('#') == name
        || primary_insert(constant).trim_start_matches('#') == name
        || constant.aliases.iter().any(|alias| alias == name)
}

fn constant_details<'a>(
    constant: &'a CatalogConstant,
    catalog: &ConstantsCatalog,
) -> ConstantDetails<'a> {
    let (value_units, provenance) = value_units_and_provenance(constant, catalog);
    let units = constant
        .units
        .as_deref()
        .map(str::trim)
        .filter(|units| !units.is_empty())
        .map(str::to_string);
    ConstantDetails {
        constant,
        token: primary_insert(constant),
        title: constant.title.trim().to_string(),
        description: constant.description.trim().to_string(),
        value: constant.value.trim().to_string(),
        units,
        value_units,
        provenance,
        source: constant.source.clone(),
        category: constant.category,
    }
}

fn primary_insert(constant: &CatalogConstant) -> String {
    match &constant.source {
        ConstantSource::Sage => {
            let insert = constant.insert.trim();
            let bare = insert.trim_start_matches('#');
            if bare.is_empty() {
                constant.name.clone()
            } else {
                bare.to_string()
            }
        }
        ConstantSource::SciPy => {
            if let Some(alias) = preferred_alias(constant) {
                format!("#{alias}")
            } else {
                format!("#{}", canonical_slug(constant))
            }
        }
        ConstantSource::Qalculate | ConstantSource::Manifest(_) => {
            let insert = constant.insert.trim();
            if !insert.is_empty() {
                insert.to_string()
            } else if constant.category == ConstantCategory::Physical {
                format!("#{}", canonical_slug(constant))
            } else {
                canonical_slug(constant)
            }
        }
    }
}

fn display_text(_constant: &CatalogConstant, primary_insert: &str) -> String {
    primary_insert.to_string()
}

fn canonical_slug(constant: &CatalogConstant) -> String {
    let raw = constant.name.trim().trim_start_matches('#');
    if raw.is_empty() {
        constant
            .insert
            .trim()
            .trim_start_matches('#')
            .trim_start_matches("scipy:")
            .to_string()
    } else {
        raw.to_string()
    }
}

fn preferred_alias(constant: &CatalogConstant) -> Option<String> {
    if matches!(
        constant.source,
        ConstantSource::Qalculate | ConstantSource::Manifest(_)
    ) {
        let insert = constant.insert.trim();
        if insert.is_empty() {
            return None;
        }
        return Some(insert.trim_start_matches('#').to_string());
    }
    if constant.source != ConstantSource::SciPy {
        return None;
    }
    let normalized_name = normalize_key(&constant.name);
    let normalized_title = normalize_key(&constant.title);
    let entry = PREFERRED_ALIASES.iter().find(|(key, _)| {
        *key == normalized_name || *key == normalized_title || constant.name == *key
    })?;
    entry
        .1
        .iter()
        .find(|alias| {
            constant
                .aliases
                .iter()
                .any(|candidate| candidate == **alias)
        })
        .map(|alias| (*alias).to_string())
        .filter(|alias| !alias.is_empty())
}

fn normalize_key(raw: &str) -> String {
    let mut out = String::new();
    let mut pending_separator = false;
    for ch in raw.trim().trim_start_matches('#').to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_separator && !out.is_empty() {
                out.push('_');
            }
            pending_separator = false;
            out.push(ch);
        } else {
            pending_separator = true;
        }
    }
    out
}

fn value_units_and_provenance(
    constant: &CatalogConstant,
    catalog: &ConstantsCatalog,
) -> (String, String) {
    let units = constant
        .units
        .as_deref()
        .map(str::trim)
        .filter(|units| !units.is_empty());
    let value_units = match units {
        Some(units) => format!("{} {}", constant.value.trim(), units),
        None => format!("{} dimensionless", constant.value.trim()),
    };
    let provenance = match &constant.source {
        ConstantSource::Sage => "Sage · exact".to_string(),
        ConstantSource::Manifest(label) => constant
            .codata
            .as_deref()
            .or(catalog.codata.as_deref())
            .map(str::trim)
            .filter(|version| !version.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("{label} manifest catalog")),
        ConstantSource::SciPy => {
            let raw_version = constant
                .codata
                .as_deref()
                .or(catalog.codata.as_deref())
                .map(str::trim)
                .filter(|version| !version.is_empty())
                .unwrap_or("unknown");
            if raw_version.to_uppercase().starts_with("CODATA") {
                format!("SciPy · {raw_version}")
            } else {
                format!("SciPy · CODATA {raw_version}")
            }
        }
        ConstantSource::Qalculate => constant
            .codata
            .as_deref()
            .or(catalog.codata.as_deref())
            .map(str::trim)
            .filter(|version| !version.is_empty())
            .unwrap_or("Qalculate! built-in catalog")
            .to_string(),
    };
    (value_units, provenance)
}

fn row_description(constant: &CatalogConstant, value_units: &str) -> String {
    match &constant.source {
        ConstantSource::SciPy => format!("{} — {}", constant.title.trim(), value_units),
        ConstantSource::Sage | ConstantSource::Qalculate | ConstantSource::Manifest(_) => {
            let description = constant.description.trim().trim_end_matches('.');
            if description.is_empty() {
                format!("{} — {}", constant.title.trim(), value_units)
            } else {
                format!(
                    "{} — {} ({})",
                    constant.title.trim(),
                    description,
                    value_units
                )
            }
        }
    }
}

fn primary_match_tier(
    constant: &CatalogConstant,
    primary_insert: &str,
    query_lower: &str,
) -> Option<u8> {
    if query_lower.is_empty() {
        return Some(0);
    }
    let slug = canonical_slug(constant).to_lowercase();
    let title = constant.title.to_lowercase();
    let preferred = preferred_alias(constant)
        .map(|alias| alias.to_lowercase())
        .unwrap_or_default();
    let insert = primary_insert.to_lowercase();
    let exact_or_prefix_terms = [
        slug.as_str(),
        title.as_str(),
        preferred.as_str(),
        insert.as_str(),
    ];
    for term in exact_or_prefix_terms {
        if !term.is_empty() && term == query_lower {
            return Some(0);
        }
    }
    for term in exact_or_prefix_terms {
        if !term.is_empty() && term.starts_with(query_lower) {
            return Some(1);
        }
    }

    let symbol_terms = [
        constant.name.to_lowercase(),
        constant.latex.to_lowercase(),
        constant.sage.to_lowercase(),
        constant.insert.to_lowercase(),
    ];
    let alias_terms: Vec<String> = constant
        .aliases
        .iter()
        .map(|alias| alias.to_lowercase())
        .collect();
    let substring_terms = [
        slug.as_str(),
        title.as_str(),
        preferred.as_str(),
        insert.as_str(),
    ];
    if substring_terms
        .into_iter()
        .chain(symbol_terms.iter().map(String::as_str))
        .chain(alias_terms.iter().map(String::as_str))
        .any(|term| !term.is_empty() && term.contains(query_lower))
    {
        return Some(2);
    }

    let description_terms = [
        Some(constant.description.to_lowercase()),
        Some(constant.value.to_lowercase()),
        constant.units.as_ref().map(|units| units.to_lowercase()),
        constant.scipy_key.as_ref().map(|key| key.to_lowercase()),
        constant.notes.as_ref().map(|notes| notes.to_lowercase()),
        constant.python.as_ref().map(|python| python.to_lowercase()),
    ];
    if description_terms
        .into_iter()
        .flatten()
        .any(|term| term.contains(query_lower))
    {
        return Some(3);
    }
    None
}

fn alias_match_tier(alias: &str, query_lower: &str) -> Option<u8> {
    let alias_lower = alias.to_lowercase();
    if alias_lower == query_lower {
        Some(0)
    } else if alias_lower.starts_with(query_lower) {
        Some(1)
    } else if alias_lower.contains(query_lower) {
        Some(2)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::ConstantsCatalog;
    use crate::sage::protocol::{ConstantEntry, ErrorInfo, Response};

    fn wire_entry(
        name: &str,
        title: &str,
        aliases: &[&str],
        value: &str,
        unit: &str,
    ) -> ConstantEntry {
        ConstantEntry {
            name: name.into(),
            title: title.into(),
            aliases: aliases.iter().map(|alias| (*alias).to_string()).collect(),
            scipy_key: title.into(),
            value: value.into(),
            unit: unit.into(),
            uncertainty: "0.0".into(),
            relative_uncertainty: "0.0".into(),
        }
    }

    fn fixture_entries() -> Vec<ConstantEntry> {
        vec![
            wire_entry(
                "speed_of_light_in_vacuum",
                "speed of light in vacuum",
                &["c", "speed_of_light"],
                "299792458.0",
                "m s^-1",
            ),
            wire_entry(
                "reduced_planck_constant",
                "reduced Planck constant",
                &["hbar"],
                "1.054571817e-34",
                "J s",
            ),
            wire_entry(
                "boltzmann_constant",
                "Boltzmann constant",
                &["k", "Boltzmann", "k_B"],
                "1.380649e-23",
                "J K^-1",
            ),
            wire_entry(
                "avogadro_constant",
                "Avogadro constant",
                &["N_A", "Avogadro"],
                "6.02214076e23",
                "mol^-1",
            ),
            wire_entry(
                "slug_with_underscore",
                "Slug with underscore",
                &[],
                "42.0",
                "m",
            ),
        ]
    }

    fn available_catalog() -> ConstantsCatalog {
        ConstantsCatalog::from_response(Response::Constants {
            id: 1,
            ok: true,
            available: true,
            codata: Some("CODATA 2022".into()),
            entries: fixture_entries(),
            error: None,
        })
        .expect("fixture catalog")
    }

    fn unavailable_catalog() -> ConstantsCatalog {
        ConstantsCatalog::from_response(Response::Constants {
            id: 2,
            ok: true,
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(ErrorInfo {
                kind: "ImportError".into(),
                message: "SciPy missing for test".into(),
            }),
        })
        .expect("unavailable fixture catalog")
    }

    fn rows_for<'a>(rows: &'a [AssistRow], insert: &str) -> &'a AssistRow {
        rows.iter()
            .find(|row| row.insert_text == insert)
            .unwrap_or_else(|| {
                panic!(
                    "missing row `{insert}` in {:?}",
                    rows.iter().map(|r| &r.insert_text).collect::<Vec<_>>()
                )
            })
    }

    #[test]
    fn speed_of_light_query_prefers_short_alias_and_exact_alias_row_inserts_alias() {
        let catalog = available_catalog();
        let rows = constant_picker_rows(&catalog, "spe");
        let first = &rows[0];
        assert_eq!(first.kind, AssistKind::Constant);
        assert_eq!(first.insert_text, "#c");
        assert_eq!(first.display, "#c");
        assert_eq!(first.signature, "#c");
        assert_eq!(first.example, "#c");
        assert!(first.description.to_lowercase().contains("speed of light"));
        assert!(first.meta.contains("299792458.0"));
        assert!(first.meta.contains("m s^-1"));
        assert!(first.meta.contains("SciPy · CODATA 2022"));
        assert_eq!(first.group.as_deref(), Some("Physical"));

        let exact = constant_picker_rows(&catalog, "speed_of_light");
        let alias_row = rows_for(&exact, "#speed_of_light");
        assert_eq!(alias_row.display, "#speed_of_light");
        assert_eq!(alias_row.signature, "#speed_of_light");
        assert_eq!(alias_row.example, "#speed_of_light");
        assert_eq!(
            constant_picker_rows(&catalog, "speed_of_light")
                .iter()
                .filter(|row| row.insert_text == "#speed_of_light")
                .count(),
            1,
            "alias rows must be deduped by insertion text"
        );
    }

    #[test]
    fn preferred_aliases_cover_conventional_constants_and_fallback_to_slug() {
        let catalog = available_catalog();
        for (query, expected) in [
            ("hbar", "#hbar"),
            ("reduced planck", "#hbar"),
            ("boltzmann", "#k_B"),
            ("avogadro", "#N_A"),
            ("slug with underscore", "#slug_with_underscore"),
            ("slug_with_underscore", "#slug_with_underscore"),
        ] {
            let rows = constant_picker_rows(&catalog, query);
            assert!(
                rows.iter().any(|row| row.insert_text == expected),
                "query `{query}` missing `{expected}`: {:?}",
                rows.iter().map(|row| &row.insert_text).collect::<Vec<_>>()
            );
        }

        let fallback = constant_picker_rows(&catalog, "slug_with_underscore");
        let row = rows_for(&fallback, "#slug_with_underscore");
        assert_eq!(row.display, "#slug_with_underscore");
        assert!(row
            .description
            .to_lowercase()
            .contains("slug with underscore"));
        assert!(row.meta.contains("SciPy · CODATA 2022"));
    }

    #[test]
    fn search_matches_aliases_titles_slugs_symbols_and_values_case_insensitively() {
        let catalog = available_catalog();
        for query in [
            "speed_of_light",
            "SPEED OF LIGHT",
            "speed_of_light_in_vacuum",
            "299792458",
            "M S^-1",
            "physical constant reported",
        ] {
            let rows = constant_picker_rows(&catalog, query);
            assert!(
                rows.iter().any(|row| row.insert_text == "#c"),
                "query `{query}` did not find speed of light"
            );
        }
        for query in ["golden", "GOLDEN_RATIO", "3.14159"] {
            let expected = if query.contains("14159") {
                "pi"
            } else {
                "golden_ratio"
            };
            let rows = constant_picker_rows(&catalog, query);
            assert!(
                rows.iter().any(|row| row.insert_text == expected),
                "query `{query}` missing `{expected}`"
            );
        }

        let rows = constant_picker_rows(&catalog, "pi");
        let pi = rows_for(&rows, "pi");
        assert_eq!(pi.kind, AssistKind::Constant);
        assert_eq!(pi.display, "pi");
        assert_eq!(pi.signature, "pi");
        assert_eq!(pi.example, "pi");
        assert!(pi.meta.contains("Sage · exact"));
    }

    #[test]
    fn exact_and_prefix_matches_rank_ahead_of_substring_and_description_matches() {
        let catalog = available_catalog();
        let rows = constant_picker_rows(&catalog, "h");
        let prefix_positions: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.insert_text.to_lowercase().starts_with("#h"))
            .map(|(index, _)| index)
            .collect();
        let substring_positions: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| !row.insert_text.to_lowercase().starts_with("#h"))
            .map(|(index, _)| index)
            .collect();
        if let (Some(&last_prefix), Some(&first_substring)) =
            (prefix_positions.last(), substring_positions.first())
        {
            assert!(
                last_prefix < first_substring,
                "prefix matches must precede substring/description matches"
            );
        }

        let rows = constant_picker_rows(&catalog, "boltzmann");
        let alias_pos = rows
            .iter()
            .position(|row| row.insert_text == "#Boltzmann")
            .expect("exact alias row");
        let substring_like = rows
            .iter()
            .position(|row| row.insert_text == "#k_B")
            .expect("preferred primary row");
        assert!(
            alias_pos < substring_like,
            "exact alias should rank ahead of primary prefix/alias match"
        );
    }

    #[test]
    fn unavailable_scipy_keeps_static_sage_rows_and_reports_friendly_note() {
        let catalog = unavailable_catalog();
        assert_eq!(
            constant_note(&catalog).as_deref(),
            Some("SciPy missing for test")
        );
        let rows = constant_picker_rows(&catalog, "pi");
        let pi = rows_for(&rows, "pi");
        assert_eq!(pi.insert_text, "pi");
        assert_eq!(pi.display, "pi");
        assert!(pi.meta.contains("Sage · exact"));
        assert!(!rows.iter().any(|row| row.insert_text.starts_with('#')));
        assert!(constant_picker_rows(&catalog, "speed_of_light").is_empty());
        assert!(constant_picker_rows(&catalog, "golden_ratio")
            .iter()
            .any(|row| row.insert_text == "golden_ratio"));

        let mut fallback = unavailable_catalog();
        fallback.error = None;
        assert_eq!(
            constant_note(&fallback).as_deref(),
            Some(UNAVAILABLE_SCIPY_MESSAGE)
        );
        assert_eq!(constant_note(&available_catalog()), None);
    }

    #[test]
    fn every_physical_inserted_expression_compiles() {
        let catalog = available_catalog();
        let mut inserts = HashSet::new();
        for query in [
            "",
            "speed_of_light",
            "hbar",
            "k_B",
            "N_A",
            "slug_with_underscore",
        ] {
            for row in constant_picker_rows(&catalog, query) {
                assert!(!row.description.is_empty());
                assert!(!row.signature.is_empty());
                assert!(!row.example.is_empty());
                assert_eq!(row.insert_text, row.example);
                inserts.insert(row.insert_text.clone());
            }
        }
        for expected in ["#c", "#hbar", "#k_B", "#N_A", "#slug_with_underscore"] {
            assert!(inserts.contains(expected), "missing `{expected}`");
        }
        for insert in inserts {
            assert!(
                crate::mathlang::compile(&insert).is_ok(),
                "constant insert `{insert}` must compile"
            );
        }
        for row in constant_picker_rows(&catalog, "") {
            assert!(
                crate::mathlang::compile(&row.example).is_ok(),
                "static example `{}` must compile",
                row.example
            );
        }
    }

    #[test]
    fn constant_for_token_resolves_hashed_scipy_tokens_and_bare_sage_tokens() {
        let catalog = available_catalog();
        let c = constant_for_token(&catalog, "#c").expect("#c lookup");
        assert_eq!(c.constant.name, "speed_of_light_in_vacuum");
        assert_eq!(c.token, "#c");
        assert_eq!(c.title, "speed of light in vacuum");
        assert_eq!(
            c.description,
            "Physical constant reported by SciPy at runtime."
        );
        assert_eq!(c.value, "299792458.0");
        assert_eq!(c.units.as_deref(), Some("m s^-1"));
        assert_eq!(c.value_units, "299792458.0 m s^-1");
        assert_eq!(c.provenance, "SciPy · CODATA 2022");
        assert_eq!(c.source, ConstantSource::SciPy);
        assert_eq!(c.category, ConstantCategory::Physical);
        assert_eq!(c.inline_description(), "speed of light in vacuum");

        for token in ["#speed_of_light", "#speed_of_light_in_vacuum", " #c "] {
            let resolved =
                constant_for_token(&catalog, token).unwrap_or_else(|| panic!("{token} lookup"));
            assert_eq!(
                resolved.constant.name, "speed_of_light_in_vacuum",
                "{token}"
            );
            assert_eq!(resolved.token, "#c", "{token}");
        }
        assert_eq!(
            constant_for_token(&catalog, "#Boltzmann")
                .expect("Boltzmann alias")
                .token,
            "#k_B"
        );
        let fallback = constant_for_token(&catalog, "#slug_with_underscore").expect("slug lookup");
        assert_eq!(fallback.token, "#slug_with_underscore");
        assert_eq!(fallback.value_units, "42.0 m");
        assert_eq!(fallback.inline_description(), "Slug with underscore");

        let pi = constant_for_token(&catalog, "pi").expect("pi lookup");
        assert_eq!(pi.token, "pi");
        assert_eq!(pi.source, ConstantSource::Sage);
        assert_eq!(pi.category, ConstantCategory::Mathematical);
        assert_eq!(pi.title, "Pi");
        assert!(pi.description.contains("circle's circumference"));
        assert_eq!(pi.value_units, "3.14159265358979323846... dimensionless");
        assert_eq!(pi.provenance, "Sage · exact");
        assert_eq!(pi.inline_description(), pi.description);
        assert_eq!(constant_for_token(&catalog, "oo").unwrap().token, "inf");
        assert_eq!(
            constant_for_token(&catalog, "infinity").unwrap().token,
            "inf"
        );
        assert_eq!(constant_for_token(&catalog, "I").unwrap().token, "i");

        for token in [
            "",
            " ",
            "#",
            "unknown",
            "#unknown",
            "c",
            "hbar",
            "speed_of_light",
            "#pi",
            "pi#",
            "#c extra",
            "#m/s",
        ] {
            assert!(
                constant_for_token(&catalog, token).is_none(),
                "`{token}` must not resolve"
            );
        }
    }

    #[test]
    fn constant_for_token_keeps_static_sage_when_scipy_is_unavailable() {
        let catalog = unavailable_catalog();
        for token in [
            "#c",
            "#hbar",
            "#k_B",
            "#N_A",
            "#speed_of_light",
            "#slug_with_underscore",
        ] {
            assert!(
                constant_for_token(&catalog, token).is_none(),
                "unavailable SciPy token `{token}` must not resolve"
            );
        }
        let pi = constant_for_token(&catalog, "pi").expect("static pi stays usable");
        assert_eq!(pi.source, ConstantSource::Sage);
        assert_eq!(constant_for_token(&catalog, "oo").unwrap().token, "inf");
        assert_eq!(constant_for_token(&catalog, "I").unwrap().token, "i");

        let mut error_catalog = available_catalog();
        error_catalog.error = Some("SciPy missing".into());
        assert!(constant_for_token(&error_catalog, "#c").is_none());
        assert!(constant_for_token(&error_catalog, "pi").is_some());

        let mut unavailable_with_entries = available_catalog();
        unavailable_with_entries.available = false;
        assert!(constant_for_token(&unavailable_with_entries, "#c").is_none());
        assert!(constant_for_token(&unavailable_with_entries, "golden_ratio").is_some());
    }

    #[test]
    fn constant_lookup_covers_every_catalog_entry_token_and_provenance() {
        let catalog = available_catalog();
        for constant in &catalog.entries {
            let primary = primary_insert(constant);
            let resolved = constant_for_token(&catalog, &primary)
                .unwrap_or_else(|| panic!("primary token `{primary}` for `{}`", constant.name));
            assert_eq!(resolved.constant.id, constant.id);
            assert_eq!(resolved.token, primary);
            assert_eq!(resolved.source, constant.source);
            assert!(!resolved.title.is_empty());
            assert!(!resolved.description.is_empty());
            assert!(!resolved.value_units.is_empty());
            assert!(!resolved.provenance.is_empty());
            if constant.source == ConstantSource::SciPy {
                for alias in &constant.aliases {
                    let token = format!("#{alias}");
                    let alias_resolved = constant_for_token(&catalog, &token)
                        .unwrap_or_else(|| panic!("alias `{token}`"));
                    assert_eq!(alias_resolved.constant.id, constant.id, "{token}");
                    assert_eq!(alias_resolved.token, primary, "{token}");
                }
                let slug = format!("#{}", canonical_slug(constant));
                assert_eq!(
                    constant_for_token(&catalog, &slug)
                        .expect("slug lookup")
                        .constant
                        .id,
                    constant.id
                );
            } else {
                for alias in &constant.aliases {
                    let alias_resolved = constant_for_token(&catalog, alias)
                        .unwrap_or_else(|| panic!("Sage alias `{alias}`"));
                    assert_eq!(alias_resolved.constant.id, constant.id, "{alias}");
                }
            }
        }

        let unavailable = unavailable_catalog();
        for constant in unavailable.sage_entries() {
            assert!(
                constant_for_token(&unavailable, &constant.name).is_some(),
                "static `{}` should resolve without SciPy",
                constant.name
            );
            for alias in &constant.aliases {
                assert!(
                    constant_for_token(&unavailable, alias).is_some(),
                    "static alias `{alias}` should resolve without SciPy"
                );
            }
        }
    }
}

#[cfg(test)]
mod qalculate_tests {
    use super::*;

    fn qalculate_catalog() -> ConstantsCatalog {
        ConstantsCatalog::static_qalculate_catalog()
    }

    #[test]
    fn qalculate_tokens_resolve_physical_aliases_and_bare_math_constants() {
        let catalog = qalculate_catalog();
        let c = constant_for_token(&catalog, "#c").expect("#c lookup");
        assert_eq!(c.constant.id, "qalculate:speed_of_light_in_vacuum");
        assert_eq!(c.token, "#c");
        assert_eq!(c.source, ConstantSource::Qalculate);
        assert_eq!(c.category, ConstantCategory::Physical);
        assert_eq!(c.value_units, "299792458 m/s");
        assert_eq!(c.provenance, "Qalculate! built-in catalog");
        assert_eq!(
            c.inline_description(),
            "Speed of light in vacuum, exact in SI."
        );

        for token in ["#speed_of_light", "#speed_of_light_in_vacuum"] {
            let resolved =
                constant_for_token(&catalog, token).unwrap_or_else(|| panic!("{token} lookup"));
            assert_eq!(resolved.constant.id, c.constant.id, "{token}");
            assert_eq!(resolved.token, "#c", "{token}");
        }
        assert_eq!(
            constant_for_token(&catalog, "#Boltzmann")
                .expect("Boltzmann alias")
                .token,
            "#k_B"
        );
        assert_eq!(
            constant_for_token(&catalog, "#e")
                .expect("e charge alias")
                .constant
                .id,
            "qalculate:elementary_charge"
        );
        assert_eq!(
            constant_for_token(&catalog, "#Planck")
                .expect("Planck alias")
                .token,
            "#h"
        );

        let pi = constant_for_token(&catalog, "pi").expect("pi lookup");
        assert_eq!(pi.token, "pi");
        assert_eq!(pi.source, ConstantSource::Qalculate);
        assert_eq!(pi.category, ConstantCategory::Mathematical);
        assert_eq!(pi.provenance, "Qalculate! built-in catalog");
        assert_eq!(pi.inline_description(), pi.description);
        assert_eq!(constant_for_token(&catalog, "I").unwrap().token, "i");
        assert_eq!(
            constant_for_token(&catalog, "golden_ratio").unwrap().token,
            "golden_ratio"
        );
        assert_eq!(
            constant_for_token(&catalog, "catalan").unwrap().token,
            "catalan"
        );

        for token in [
            "", " ", "#", "unknown", "#pi", "#unknown", "c", "hbar", "#m/s",
        ] {
            assert!(
                constant_for_token(&catalog, token).is_none(),
                "`{token}` must not resolve"
            );
        }
    }

    #[test]
    fn qalculate_tokens_still_reject_when_catalog_unavailable_or_errored() {
        let mut unavailable = qalculate_catalog();
        unavailable.available = false;
        for token in ["#c", "pi", "I"] {
            assert!(constant_for_token(&unavailable, token).is_none(), "{token}");
        }

        let mut errored = qalculate_catalog();
        errored.error = Some("bridge failed".to_string());
        for token in ["#c", "pi"] {
            assert!(constant_for_token(&errored, token).is_none(), "{token}");
        }
    }

    #[test]
    fn qalculate_picker_queries_insert_preferred_aliases_and_keep_sage_out() {
        let catalog = qalculate_catalog();
        let rows = constant_picker_rows(&catalog, "speed");
        let first = &rows[0];
        assert_eq!(first.insert_text, "#c");
        assert_eq!(first.display, "#c");
        assert_eq!(first.signature, "#c");
        assert!(first.meta.contains("Qalculate! built-in catalog"));
        assert_eq!(first.group.as_deref(), Some("Physical"));
        assert!(first.description.to_lowercase().contains("speed of light"));

        let alias = rows
            .iter()
            .find(|row| row.insert_text == "#speed_of_light")
            .expect("speed_of_light alias row");
        assert_eq!(alias.example, "#speed_of_light");

        let pions = constant_picker_rows(&catalog, "pi");
        let pi = pions
            .iter()
            .find(|row| row.insert_text == "pi")
            .expect("pi row");
        assert_eq!(pi.display, "pi");
        assert!(pi.meta.contains("Qalculate! built-in catalog"));
        assert!(!pions
            .iter()
            .any(|row| row.insert_text.contains("euler_gamma")));

        let all = constant_picker_rows(&catalog, "");
        assert_eq!(all.len(), 24);
        assert!(all.iter().any(|row| row.insert_text == "pi"));
        assert!(all.iter().any(|row| row.insert_text == "#c"));
        assert!(all.iter().any(|row| row.insert_text == "#N_A"));
        assert!(all.iter().any(|row| row.insert_text == "golden_ratio"));
        assert!(!all.iter().any(|row| row.insert_text == "euler_gamma"));
        assert!(!all.iter().any(|row| row.insert_text == "log2"));
        for row in &all {
            assert!(
                crate::mathlang::compile(&row.insert_text).is_ok(),
                "insert `{}` must compile",
                row.insert_text
            );
        }

        let mut unavailable = catalog;
        unavailable.available = false;
        assert!(constant_picker_rows(&unavailable, "").is_empty());
        assert!(constant_picker_rows(&unavailable, "#c").is_empty());
    }
}

#[cfg(test)]
mod pari_gp_tests {
    use super::*;
    use crate::constants::ConstantsCatalog;

    fn pari_gp_unavailable_catalog() -> ConstantsCatalog {
        ConstantsCatalog {
            available: false,
            codata: None,
            entries: Vec::new(),
            error: Some(crate::cas::pari_gp::constants_unavailable_message().to_string()),
        }
    }

    #[test]
    fn pari_gp_picker_is_empty_and_reports_unavailable_note() {
        let catalog = pari_gp_unavailable_catalog();
        assert_eq!(
            constant_note(&catalog).as_deref(),
            Some(crate::cas::pari_gp::constants_unavailable_message())
        );
        for query in ["", "pi", "c", "#c", "#speed_of_light", "golden_ratio"] {
            assert!(
                constant_picker_rows(&catalog, query).is_empty(),
                "PARI/GP picker must be empty for query {query:?}"
            );
        }
    }
}

#[cfg(test)]
mod manifest_catalog_tests {
    use super::*;
    use crate::cas::load_manifest;
    use crate::constants::ConstantSource;

    fn manifest() -> crate::cas::BackendManifest {
        load_manifest(
            r##"schema_version = 2

[backend]
id = "toy_cas"
display_name = "Toy CAS"
code_label = "Toy"
error_label = "Toy error"
raw_code_label = "raw toy"
thread_prefix = "toy"
override_key = "toy_path"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
command = ["/bin/true"]
args = []

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = true
plots = false
raw_code = false
session_assignments = true
replay = false
advanced_helpers = false

[catalog]
kind = "inline"

[[catalog.constants]]
slug = "c"
token = "#c"
title = "Toy speed of light"
description = "Toy physical constant from the manifest."
value = "299792458"
units = "m s^-1"
physical = true
aliases = ["speed_of_light", "light"]
latex = "c"
provenance = "Toy manifest constants"

[[catalog.constants]]
slug = "golden_ratio"
token = "golden_ratio"
title = "Toy golden ratio"
description = "Toy mathematical constant."
value = "1.618033988749895"
aliases = ["phi_toy"]

[syntax]
raw_prefix = "toy:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]

[syntax.functions]
"##,
        )
        .expect("toy manifest")
    }

    #[test]
    fn manifest_catalog_builds_sources_tokens_values_and_aliases() {
        let manifest = manifest();
        let catalog = ConstantsCatalog::manifest_catalog(&manifest);
        assert!(catalog.available);
        assert_eq!(catalog.error, None);
        assert_eq!(catalog.manifest_catalog_entries().count(), 2);
        assert_eq!(catalog.sage_entries().count(), 0);
        assert_eq!(catalog.scipy_entries().count(), 0);

        let c = catalog
            .get("manifest:toy_cas:c")
            .expect("manifest constant");
        assert_eq!(c.source, ConstantSource::Manifest("Toy CAS".into()));
        assert_eq!(c.category, ConstantCategory::Physical);
        assert_eq!(c.insert, "#c");
        assert_eq!(c.value, "299792458");
        assert_eq!(c.units.as_deref(), Some("m s^-1"));
        assert_eq!(c.codata.as_deref(), Some("Toy manifest constants"));
        assert_eq!(c.aliases, vec!["speed_of_light", "light"]);

        let golden = catalog
            .get("manifest:toy_cas:golden_ratio")
            .expect("golden ratio");
        assert_eq!(golden.category, ConstantCategory::Mathematical);
        assert_eq!(golden.insert, "golden_ratio");
        assert_eq!(golden.codata.as_deref(), Some("Toy CAS manifest catalog"));
    }

    #[test]
    fn manifest_picker_and_inline_lookup_support_tokens_aliases_and_provenance() {
        let catalog = ConstantsCatalog::manifest_catalog(&manifest());
        let rows = constant_picker_rows(&catalog, "Toy");
        let first = rows.first().expect("toy speed row");
        assert_eq!(first.insert_text, "#c");
        assert!(
            first.meta.contains("Toy manifest constants"),
            "{}",
            first.meta
        );
        assert_eq!(first.group.as_deref(), Some("Physical"));

        let alias_rows = constant_picker_rows(&catalog, "speed_of_light");
        let alias = alias_rows
            .iter()
            .find(|row| row.insert_text == "#speed_of_light")
            .expect("alias row");
        assert_eq!(alias.example, "#speed_of_light");

        let math_rows = constant_picker_rows(&catalog, "golden");
        assert!(math_rows
            .iter()
            .any(|row| row.insert_text == "golden_ratio"));
        let phi = constant_picker_rows(&catalog, "phi_toy");
        assert!(phi.iter().any(|row| row.insert_text == "phi_toy"));

        let c = constant_for_token(&catalog, "#c").expect("#c lookup");
        assert_eq!(c.token, "#c");
        assert_eq!(c.source, ConstantSource::Manifest("Toy CAS".into()));
        assert_eq!(c.value_units, "299792458 m s^-1");
        assert_eq!(c.provenance, "Toy manifest constants");
        assert_eq!(
            constant_for_token(&catalog, "#speed_of_light")
                .unwrap()
                .token,
            "#c"
        );
        assert_eq!(constant_for_token(&catalog, "#light").unwrap().token, "#c");
        let golden = constant_for_token(&catalog, "golden_ratio").expect("bare token");
        assert_eq!(golden.token, "golden_ratio");
        assert_eq!(golden.category, ConstantCategory::Mathematical);
        assert_eq!(
            constant_for_token(&catalog, "phi_toy").unwrap().token,
            "golden_ratio"
        );
        assert!(constant_for_token(&catalog, "#golden_ratio").is_none());
        assert!(constant_for_token(&catalog, "c").is_none());

        let unavailable = ConstantsCatalog {
            available: false,
            codata: None,
            entries: catalog.entries.clone(),
            error: Some("disabled".into()),
        };
        assert!(constant_picker_rows(&unavailable, "").is_empty());
        assert!(constant_for_token(&unavailable, "#c").is_none());
    }

    #[test]
    fn physical_manifest_token_without_hash_is_normalized_in_all_paths() {
        let mut manifest = manifest();
        let c_entry = manifest
            .catalog
            .as_mut()
            .unwrap()
            .constants
            .iter_mut()
            .find(|constant| constant.slug == "c")
            .expect("c entry");
        c_entry.token = "c".to_string();
        c_entry.latex = None;
        let catalog = ConstantsCatalog::manifest_catalog(&manifest);
        let c = catalog.get("manifest:toy_cas:c").unwrap();
        assert_eq!(c.insert, "#c");
        assert_eq!(c.sage, "#c");
        assert_eq!(c.latex, "#c");
        assert!(crate::mathlang::compile(&c.insert).is_ok());

        let resolved = constant_for_token(&catalog, "#c").expect("#c lookup");
        assert_eq!(resolved.token, "#c");
        assert_eq!(resolved.constant.insert, "#c");
        assert!(constant_for_token(&catalog, "c").is_none());
        let rows = constant_picker_rows(&catalog, "Toy");
        assert!(rows.iter().any(|row| row.insert_text == "#c"), "{rows:?}");
        assert!(rows.iter().all(|row| row.insert_text != "c"), "{rows:?}");
    }
    fn write_external_manifest(
        dir: &std::path::Path,
        filename: &str,
    ) -> crate::cas::BackendManifest {
        std::fs::create_dir_all(dir).expect("create external manifest dir");
        std::fs::write(
            dir.join("constants.json"),
            r##"{
  "constants": [
    {
      "slug": "c",
      "token": "#c",
      "title": "Toy speed of light",
      "description": "Toy physical constant from an external file.",
      "value": "299792458",
      "units": "m s^-1",
      "physical": true,
      "category": "physical",
      "aliases": ["speed_of_light", "light"],
      "latex": "c",
      "provenance": "Toy external catalog"
    },
    {
      "slug": "golden_ratio",
      "token": "golden_ratio",
      "title": "Toy golden ratio",
      "description": "Toy mathematical constant from an external file.",
      "value": "1.618033988749895",
      "physical": false,
      "category": "mathematical",
      "aliases": ["phi_toy"]
    }
  ]
}"##,
        )
        .expect("write external catalog");
        let source = r##"schema_version = 2

[backend]
id = "toy_external_cas"
display_name = "Toy External CAS"
code_label = "Toy"
error_label = "Toy error"
raw_code_label = "raw toy"
thread_prefix = "toy"
override_key = "toy_external_path"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
command = ["/bin/true"]
args = []

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = true
plots = false
raw_code = false
session_assignments = true
replay = false
advanced_helpers = false

[catalog]
kind = "external"
path = "constants.json"

[syntax]
raw_prefix = "toy:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]

[syntax.functions]
"##;
        let path = dir.join(filename);
        std::fs::write(&path, source).expect("write manifest");
        crate::cas::load_manifest_file(&path).expect("external manifest loads")
    }

    #[test]
    fn external_manifest_catalog_loads_picker_inline_and_provenance() {
        let unique = format!(
            "localcas-assist-external-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        let manifest = write_external_manifest(&dir, "toy_external.toml");
        let catalog = ConstantsCatalog::manifest_catalog(&manifest);
        assert!(catalog.available);
        assert_eq!(catalog.manifest_catalog_entries().count(), 2);
        let c = catalog
            .get("manifest:toy_external_cas:c")
            .expect("external constant c");
        assert_eq!(
            c.source,
            ConstantSource::Manifest("Toy External CAS".into())
        );
        assert_eq!(c.category, ConstantCategory::Physical);
        assert_eq!(c.insert, "#c");
        assert_eq!(c.units.as_deref(), Some("m s^-1"));
        assert_eq!(c.codata.as_deref(), Some("Toy external catalog"));
        let golden = catalog
            .get("manifest:toy_external_cas:golden_ratio")
            .expect("external golden ratio");
        assert_eq!(golden.category, ConstantCategory::Mathematical);
        assert_eq!(golden.insert, "golden_ratio");

        let rows = constant_picker_rows(&catalog, "speed_of_light");
        assert!(rows.iter().any(|row| row.insert_text == "#speed_of_light"));
        let rows = constant_picker_rows(&catalog, "phi_toy");
        assert!(rows.iter().any(|row| row.insert_text == "phi_toy"));
        let details = constant_for_token(&catalog, "#c").expect("#c external lookup");
        assert_eq!(details.token, "#c");
        assert_eq!(details.value_units, "299792458 m s^-1");
        assert_eq!(details.provenance, "Toy external catalog");
        let math = constant_for_token(&catalog, "golden_ratio").expect("external bare token");
        assert_eq!(math.token, "golden_ratio");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
