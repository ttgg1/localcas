//! Constants picker rows, preferred aliases, search ranking, and notes.

use std::collections::HashSet;

use crate::assist::{AssistKind, AssistRow};
use crate::constants::{
    CatalogConstant, ConstantSource, ConstantsCatalog, UNAVAILABLE_SCIPY_MESSAGE,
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
    let scipy_unavailable = !catalog.available || catalog.error.is_some();
    let mut ranked: Vec<(u8, AssistRow)> = Vec::new();
    let mut seen_inserts: HashSet<String> = HashSet::new();

    for constant in &catalog.entries {
        if constant.source == ConstantSource::SciPy && scipy_unavailable {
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
            let alias_insert = match constant.source {
                ConstantSource::SciPy => format!("#{alias}"),
                ConstantSource::Sage => alias.clone(),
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

fn primary_insert(constant: &CatalogConstant) -> String {
    match constant.source {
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
    }
}

fn display_text(constant: &CatalogConstant, primary_insert: &str) -> String {
    match constant.source {
        ConstantSource::Sage => primary_insert.to_string(),
        ConstantSource::SciPy => primary_insert.to_string(),
    }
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
    let provenance = match constant.source {
        ConstantSource::Sage => "Sage · exact".to_string(),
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
    };
    (value_units, provenance)
}

fn row_description(constant: &CatalogConstant, value_units: &str) -> String {
    match constant.source {
        ConstantSource::SciPy => format!("{} — {}", constant.title.trim(), value_units),
        ConstantSource::Sage => {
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
}
