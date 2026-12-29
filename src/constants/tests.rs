use super::*;
use crate::sage::protocol::{ConstantEntry, ErrorInfo, Request, Response};

const UNAVAILABLE_MESSAGE: &str =
    "SciPy is not available in the configured Sage Python; physical constants are unavailable.";

#[allow(clippy::too_many_arguments)]
fn wire_entry(
    name: &str,
    title: &str,
    aliases: &[&str],
    key: &str,
    value: &str,
    unit: &str,
    uncertainty: &str,
    relative: &str,
) -> ConstantEntry {
    ConstantEntry {
        name: name.into(),
        title: title.into(),
        aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
        scipy_key: key.into(),
        value: value.into(),
        unit: unit.into(),
        uncertainty: uncertainty.into(),
        relative_uncertainty: relative.into(),
    }
}

fn fixture_scipy_entries() -> Vec<ConstantEntry> {
    vec![
        wire_entry(
            "speed_of_light_in_vacuum",
            "speed of light in vacuum",
            &["c", "speed_of_light"],
            "speed of light in vacuum",
            "299792458.0",
            "m s^-1",
            "0.0",
            "0.0",
        ),
        wire_entry(
            "electron_mass",
            "electron mass",
            &["m_e", "electron_mass"],
            "electron mass",
            "9.1093837139e-31",
            "kg",
            "2.8e-40",
            "3.0737534919376406e-10",
        ),
        wire_entry(
            "220_lattice_spacing_of_silicon",
            "220 lattice spacing of silicon",
            &[],
            "220 lattice spacing of silicon",
            "1.920155716e-10",
            "m",
            "3.2e-18",
            "1.6666666666666667e-8",
        ),
        wire_entry(
            "fine_structure_constant",
            "fine-structure constant",
            &["alpha", "fine_structure"],
            "fine-structure constant",
            "0.0072973525643",
            "",
            "1.1e-12",
            "1.5e-10",
        ),
    ]
}

#[test]
fn static_sage_catalog_has_complete_unique_entries_and_pinned_previews() {
    let entries = ConstantsCatalog::static_sage_entries();
    assert_eq!(entries.len(), 12);
    let expected = [
        ("sage:pi", "pi", "pi", "\\pi", "pi"),
        ("sage:e", "e", "e", "e", "e"),
        ("sage:i", "i", "i", "\\mathrm{i}", "I"),
        (
            "sage:golden_ratio",
            "golden_ratio",
            "golden_ratio",
            "\\phi",
            "golden_ratio",
        ),
        (
            "sage:euler_gamma",
            "euler_gamma",
            "euler_gamma",
            "\\gamma_E",
            "euler_gamma",
        ),
        ("sage:catalan", "catalan", "catalan", "G", "catalan"),
        ("sage:log2", "log2", "log2", "\\log(2)", "log2"),
        ("sage:khinchin", "khinchin", "khinchin", "K_0", "khinchin"),
        ("sage:glaisher", "glaisher", "glaisher", "A", "glaisher"),
        (
            "sage:twinprime",
            "twinprime",
            "twinprime",
            "C_2",
            "twinprime",
        ),
        ("sage:mertens", "mertens", "mertens", "B_1", "mertens"),
        ("sage:inf", "inf", "inf", "\\infty", "oo"),
    ];
    let mut ids = std::collections::HashSet::new();
    for (entry, (id, name, insert, latex, sage)) in entries.iter().zip(expected) {
        assert_eq!(entry.id, id);
        assert_eq!(entry.source, ConstantSource::Sage);
        assert_eq!(entry.category, ConstantCategory::Mathematical);
        assert_eq!(entry.name, name);
        assert_eq!(entry.insert, insert);
        assert_eq!(entry.latex, latex);
        assert_eq!(entry.sage, sage);
        assert!(ids.insert(entry.id.clone()), "duplicate id {}", entry.id);
        assert!(!entry.title.is_empty(), "{} missing title", entry.id);
        assert!(
            !entry.description.is_empty(),
            "{} missing description",
            entry.id
        );
        assert!(!entry.value.is_empty(), "{} missing value text", entry.id);
        assert!(entry.python.is_none());
        assert!(entry.units.is_none());
        assert!(entry.uncertainty.is_none());
        assert!(entry.relative_uncertainty.is_none());
        assert!(entry.codata.is_none());
        assert!(entry.scipy_key.is_none());
        // Every static insert expression must compile as friendly notation.
        let compiled = crate::mathlang::compile(&entry.insert)
            .unwrap_or_else(|err| panic!("{} insert does not compile: {err:?}", entry.id));
        assert!(!compiled.sage_code.is_empty());
    }
    assert_eq!(ids.len(), 12);
    let imaginary = entries.iter().find(|entry| entry.name == "i").unwrap();
    assert_eq!(imaginary.aliases, vec!["I"]);
    let infinity = entries.iter().find(|entry| entry.name == "inf").unwrap();
    assert_eq!(infinity.aliases, vec!["oo", "infinity"]);
}

#[test]
fn unavailable_fixture_converts_to_ok_catalog_with_sage_entries_only() {
    let response = Response::Constants {
        id: 1,
        ok: true,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(ErrorInfo {
            kind: "ImportError".into(),
            message: UNAVAILABLE_MESSAGE.into(),
        }),
    };
    let catalog = ConstantsCatalog::from_response(response).expect("unavailable is Ok");
    assert!(!catalog.available);
    assert_eq!(catalog.codata, None);
    assert_eq!(catalog.error.as_deref(), Some(UNAVAILABLE_MESSAGE));
    assert_eq!(catalog.entries.len(), 12);
    assert_eq!(catalog.sage_entries().count(), 12);
    assert_eq!(catalog.scipy_entries().count(), 0);
    assert!(catalog.get("scipy:speed_of_light_in_vacuum").is_none());
    assert!(catalog.get("sage:golden_ratio").is_some());
}

#[test]
fn available_fixture_maps_scipy_entries_to_typed_catalog() {
    let response = Response::Constants {
        id: 2,
        ok: true,
        available: true,
        codata: Some("CODATA 2022".into()),
        entries: fixture_scipy_entries(),
        error: None,
    };
    let catalog = ConstantsCatalog::from_response(response).expect("available fixture converts");
    assert!(catalog.available);
    assert_eq!(catalog.codata.as_deref(), Some("CODATA 2022"));
    assert_eq!(catalog.error, None);
    assert_eq!(catalog.entries.len(), 16);
    assert_eq!(catalog.sage_entries().count(), 12);
    assert_eq!(catalog.scipy_entries().count(), 4);

    let light = catalog
        .get("scipy:speed_of_light_in_vacuum")
        .expect("light entry present");
    assert_eq!(light.source, ConstantSource::SciPy);
    assert_eq!(light.category, ConstantCategory::Physical);
    assert_eq!(light.name, "speed_of_light_in_vacuum");
    assert_eq!(light.insert, "#speed_of_light_in_vacuum");
    assert_eq!(light.title, "speed of light in vacuum");
    assert_eq!(
        light.latex, r"\mathrm{speed\_of\_light\_in\_vacuum}",
        "LaTeX preview uses readable escaped slug fallback without input sigil"
    );
    assert_eq!(
        light.sage,
        "__localcas_physical_constant__('speed_of_light_in_vacuum')"
    );
    assert_eq!(light.python.as_deref(), Some("scipy.constants.c"));
    assert_eq!(light.value, "299792458.0");
    assert_eq!(light.units.as_deref(), Some("m s^-1"));
    assert_eq!(light.uncertainty.as_deref(), Some("0.0"));
    assert_eq!(light.relative_uncertainty.as_deref(), Some("0.0"));
    assert_eq!(light.codata.as_deref(), Some("CODATA 2022"));
    assert_eq!(light.scipy_key.as_deref(), Some("speed of light in vacuum"));
    assert_eq!(light.aliases, vec!["c", "speed_of_light"]);
    assert!(!light.description.is_empty());

    let electron = catalog.get("scipy:electron_mass").unwrap();
    assert_eq!(electron.python.as_deref(), Some("scipy.constants.m_e"));
    assert_eq!(electron.latex, "m_{e}");

    let silicon = catalog.get("scipy:220_lattice_spacing_of_silicon").unwrap();
    assert_eq!(
        silicon.python.as_deref(),
        Some("scipy.constants.physical_constants['220 lattice spacing of silicon']")
    );
    assert_eq!(
        silicon.latex,
        r"\mathrm{220\_lattice\_spacing\_of\_silicon}"
    );

    let alpha = catalog.get("scipy:fine_structure_constant").unwrap();
    assert_eq!(alpha.units, None, "empty SciPy units become dimensionless");
    assert_eq!(alpha.python.as_deref(), Some("scipy.constants.alpha"));
    assert_eq!(alpha.latex, r"\mathrm{fine\_structure\_constant}");

    for (name, expected) in [
        ("c", "c"),
        ("speed_of_light", "c"),
        ("hbar", r"\hbar"),
        ("mu_0", r"\mu_{0}"),
        ("epsilon_0", r"\epsilon_{0}"),
        ("h", "h"),
        ("Planck", "h"),
        ("G", "G"),
        ("gravitational_constant", "G"),
        ("g", "g"),
        ("e", "e"),
        ("elementary_charge", "e"),
        ("eV", r"\mathrm{eV}"),
        ("electron_volt", r"\mathrm{eV}"),
        ("R", "R"),
        ("gas_constant", "R"),
        ("alpha", r"\alpha"),
        ("fine_structure", r"\alpha"),
        ("N_A", "N_{A}"),
        ("Avogadro", "N_{A}"),
        ("k", "k_{B}"),
        ("Boltzmann", "k_{B}"),
        ("k_B", "k_{B}"),
        ("sigma", r"\sigma"),
        ("Stefan_Boltzmann", r"\sigma"),
        ("m_e", "m_{e}"),
        ("electron_mass", "m_{e}"),
        ("m_p", "m_{p}"),
        ("proton_mass", "m_{p}"),
        ("m_n", "m_{n}"),
        ("neutron_mass", "m_{n}"),
        ("u", "u"),
        ("atomic_mass", "u"),
        ("Rydberg", r"R_{\infty}"),
        ("Wien", r"\mathrm{Wien}"),
        ("some_unknown_slug", r"\mathrm{some\_unknown\_slug}"),
    ] {
        let rendered = crate::mathlang::latex::physical_constant_latex(name);
        assert_eq!(rendered, expected, "{name}");
        assert!(!rendered.contains('#'), "{name} leaked input sigil");
    }
}

#[test]
fn conversion_rejects_malformed_or_failed_constants_responses() {
    let wrong_variant = Response::Result {
        id: 3,
        ok: true,
        latex: None,
        text: None,
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    };
    let err = ConstantsCatalog::from_response(wrong_variant).unwrap_err();
    assert!(err.contains("constants"), "{err}");

    let failed = Response::Constants {
        id: 4,
        ok: false,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(ErrorInfo {
            kind: "RuntimeError".into(),
            message: "builder exploded".into(),
        }),
    };
    let err = ConstantsCatalog::from_response(failed).unwrap_err();
    assert!(
        err.contains("RuntimeError") && err.contains("builder exploded"),
        "{err}"
    );

    let failed_without_detail = Response::Constants {
        id: 5,
        ok: false,
        available: false,
        codata: None,
        entries: vec![],
        error: None,
    };
    let err = ConstantsCatalog::from_response(failed_without_detail).unwrap_err();
    assert!(err.contains("constants"), "{err}");

    let missing_codata = Response::Constants {
        id: 6,
        ok: true,
        available: true,
        codata: None,
        entries: fixture_scipy_entries(),
        error: None,
    };
    let err = ConstantsCatalog::from_response(missing_codata).unwrap_err();
    assert!(err.contains("CODATA"), "{err}");

    let mut entries = fixture_scipy_entries();
    entries[0].name.clear();
    let malformed_entry = Response::Constants {
        id: 7,
        ok: true,
        available: true,
        codata: Some("CODATA 2022".into()),
        entries,
        error: None,
    };
    let err = ConstantsCatalog::from_response(malformed_entry).unwrap_err();
    assert!(err.contains("malformed"), "{err}");

    let mut duplicate_entries = fixture_scipy_entries();
    duplicate_entries.push(duplicate_entries[0].clone());
    let duplicate = Response::Constants {
        id: 8,
        ok: true,
        available: true,
        codata: Some("CODATA 2022".into()),
        entries: duplicate_entries,
        error: None,
    };
    let err = ConstantsCatalog::from_response(duplicate).unwrap_err();
    assert!(err.contains("duplicate"), "{err}");
}

#[test]
fn filter_and_search_cover_sources_categories_units_and_fields() {
    let response = Response::Constants {
        id: 9,
        ok: true,
        available: true,
        codata: Some("CODATA 2022".into()),
        entries: fixture_scipy_entries(),
        error: None,
    };
    let catalog = ConstantsCatalog::from_response(response).unwrap();

    let sage_only = catalog.filter(&CatalogFilter {
        source: Some(ConstantSource::Sage),
        ..Default::default()
    });
    assert_eq!(sage_only.len(), 12);
    assert!(sage_only
        .iter()
        .all(|entry| entry.source == ConstantSource::Sage));

    let scipy_only = catalog.filter(&CatalogFilter {
        source: Some(ConstantSource::SciPy),
        ..Default::default()
    });
    assert_eq!(scipy_only.len(), 4);

    let physical = catalog.filter(&CatalogFilter {
        category: Some(ConstantCategory::Physical),
        ..Default::default()
    });
    assert_eq!(physical.len(), 4);

    let mathematical = catalog.filter(&CatalogFilter {
        category: Some(ConstantCategory::Mathematical),
        ..Default::default()
    });
    assert_eq!(mathematical.len(), 12);

    let per_second = catalog.filter(&CatalogFilter {
        unit: "s^-1".into(),
        ..Default::default()
    });
    assert_eq!(per_second.len(), 1);
    assert_eq!(per_second[0].id, "scipy:speed_of_light_in_vacuum");

    let kilogram = catalog.filter(&CatalogFilter {
        unit: "KG".into(),
        ..Default::default()
    });
    assert_eq!(kilogram.len(), 1);
    assert_eq!(kilogram[0].id, "scipy:electron_mass");

    // Search matches name, alias, title, description, units, and value.
    let by_name = catalog.search("golden_ratio");
    assert_eq!(by_name.len(), 1);
    assert_eq!(by_name[0].id, "sage:golden_ratio");

    let by_alias = catalog.filter(&CatalogFilter {
        query: "speed_of_light".into(),
        ..Default::default()
    });
    assert_eq!(by_alias.len(), 1);
    assert_eq!(by_alias[0].id, "scipy:speed_of_light_in_vacuum");

    let by_hash_alias = catalog.search("#m_e");
    assert_eq!(by_hash_alias.len(), 0);
    let by_alias_m_e = catalog.search("m_e");
    assert_eq!(by_alias_m_e.len(), 1);
    assert_eq!(by_alias_m_e[0].id, "scipy:electron_mass");

    let by_title = catalog.search("SPEED OF LIGHT");
    assert_eq!(by_title.len(), 1);

    let by_units = catalog.search("m s^-1");
    assert_eq!(by_units.len(), 1);

    let by_value = catalog.search("299792458");
    assert_eq!(by_value.len(), 1);

    let by_description = catalog.search("circumference");
    assert_eq!(by_description.len(), 1);
    assert_eq!(by_description[0].id, "sage:pi");

    let combined = catalog.filter(&CatalogFilter {
        source: Some(ConstantSource::SciPy),
        category: Some(ConstantCategory::Physical),
        unit: "kg".into(),
        query: "electron".into(),
    });
    assert_eq!(combined.len(), 1);
    assert_eq!(combined[0].id, "scipy:electron_mass");

    let none = catalog.filter(&CatalogFilter {
        source: Some(ConstantSource::SciPy),
        query: "golden".into(),
        ..Default::default()
    });
    assert!(none.is_empty());
}

#[test]
fn catalog_roundtrips_request_shape_used_by_conversion_test() {
    // Keep the request shape visible to catalog unit tests without coupling
    // the pure model to supervisor internals.
    let serialized = serde_json::to_string(&Request::Constants { id: 11 }).unwrap();
    assert_eq!(serialized, r#"{"type":"constants","id":11}"#);
}

#[test]
fn static_source_and_category_labels_are_stable() {
    assert_eq!(ConstantSource::Sage.as_str(), "Sage");
    assert_eq!(ConstantSource::SciPy.as_str(), "SciPy");
    assert_eq!(ConstantCategory::Mathematical.as_str(), "Mathematical");
    assert_eq!(ConstantCategory::Physical.as_str(), "Physical");
    assert_eq!(ConstantSource::Sage.to_string(), "Sage");
    assert_eq!(ConstantCategory::Physical.to_string(), "Physical");
}

#[test]
fn value_latex_formats_every_static_sage_constant() {
    let expected = [
        ("pi", r"3.14159265358979323846\ldots"),
        ("e", r"2.71828182845904523536\ldots"),
        ("i", r"\mathrm{i}"),
        ("golden_ratio", r"1.61803398874989484820\ldots"),
        ("euler_gamma", r"0.57721566490153286061\ldots"),
        ("catalan", r"0.91596559417721901505\ldots"),
        ("log2", r"0.69314718055994530942\ldots"),
        ("khinchin", r"2.68545200106530644531\ldots"),
        ("glaisher", r"1.28242712910062263688\ldots"),
        ("twinprime", r"0.66016181584686957393\ldots"),
        ("mertens", r"0.26149721284764278376\ldots"),
        ("inf", r"\infty"),
    ];
    let entries = ConstantsCatalog::static_sage_entries();
    assert_eq!(entries.len(), expected.len());
    for (entry, (name, latex)) in entries.iter().zip(expected) {
        assert_eq!(entry.name, name);
        assert_eq!(entry.value_latex(), latex, "{}", entry.name);
    }
}

#[test]
fn value_latex_formats_numeric_scientific_and_special_values() {
    assert_eq!(constant_value_latex("299792458.0", None), "299792458");
    assert_eq!(constant_value_latex("1.2300", None), "1.2300");
    assert_eq!(
        constant_value_latex("0.0072973525643", None),
        "0.0072973525643"
    );
    assert_eq!(
        constant_value_latex("9.1093837139e-31", Some("kg")),
        r"9.1093837139 \times 10^{-31}\,\mathrm{kg}"
    );
    assert_eq!(
        constant_value_latex("1.2345678901234567e+100", None),
        r"1.2345678901234567 \times 10^{100}"
    );
    assert_eq!(
        constant_value_latex("6.02214076e+23", Some("mol^-1")),
        r"6.02214076 \times 10^{23}\,\mathrm{mol}^{-1}"
    );
    assert_eq!(
        constant_value_latex("3.14159265358979323846...", None),
        r"3.14159265358979323846\ldots"
    );
    assert_eq!(constant_value_latex("i", None), r"\mathrm{i}");
    assert_eq!(constant_value_latex("infinity", None), r"\infty");
    assert_eq!("", constant_value_latex("", None));
    assert_eq!("42", constant_value_latex("42", Some("   ")));
    assert_eq!("42", constant_value_latex("42", Some("**")));
}

#[test]
fn value_latex_formats_scipy_units_safely() {
    for (units, expected) in [
        ("m s^-1", r"\mathrm{m}\,\mathrm{s}^{-1}"),
        ("kg", r"\mathrm{kg}"),
        ("J Hz^-1", r"\mathrm{J}\,\mathrm{Hz}^{-1}"),
        (
            "(GeV/c^2)^-2",
            r"\left(\mathrm{GeV}/\mathrm{c}^{2}\right)^{-2}",
        ),
        (
            "kg m^2 s^-3 A^-1 mol^-1 K^-1 cd sr",
            r"\mathrm{kg}\,\mathrm{m}^{2}\,\mathrm{s}^{-3}\,\mathrm{A}^{-1}\,\mathrm{mol}^{-1}\,\mathrm{K}^{-1}\,\mathrm{cd}\,\mathrm{sr}",
        ),
        ("C_90", r"\mathrm{C}_{90}"),
        ("ohm", r"\Omega"),
        ("degC", r"{}^\circ\mathrm{C}"),
        ("degF", r"{}^\circ\mathrm{F}"),
        ("um", r"\mu\mathrm{m}"),
        ("unknown_unit", r"\mathrm{unknown\_unit}"),
        ("foo-bar", r"\mathrm{foo-bar}"),
    ] {
        assert_eq!(
            constant_value_latex("1", Some(units)),
            format!("1\\,{expected}"),
            "units {units:?}"
        );
    }
}

#[test]
fn value_latex_never_panics_or_injects_raw_unit_latex() {
    for units in [
        "(GeV/c^2",
        "m {\\frac{1}{2}}",
        "x_\\evil",
        ")))",
        "^",
        "m^",
        "m^(1/2)^",
        "m^(bad)",
    ] {
        let rendered = constant_value_latex("1", Some(units));
        assert!(
            rendered.starts_with("1\\,"),
            "units {units:?} rendered {rendered:?}"
        );
        assert!(
            rendered.matches('{').count() == rendered.matches('}').count(),
            "unbalanced braces for {units:?}: {rendered:?}"
        );
    }
    let injected = constant_value_latex("1", Some("m {\\frac{1}{2}}"));
    assert!(!injected.contains("\\frac"), "{injected}");
    assert!(!injected.contains("{1}{2}"), "{injected}");
}

#[test]
fn unsupported_capability_constants_response_never_injects_static_sage_entries() {
    let message = crate::cas::maxima::constants_unavailable_message();
    let response = Response::Constants {
        id: 3,
        ok: true,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(ErrorInfo {
            kind: "UnsupportedCapability".into(),
            message: message.into(),
        }),
    };
    let catalog = ConstantsCatalog::from_response(response).expect("unsupported is Ok");
    assert!(!catalog.available);
    assert_eq!(catalog.codata, None);
    assert_eq!(catalog.error.as_deref(), Some(message));
    assert!(catalog.entries.is_empty());
    assert_eq!(catalog.sage_entries().count(), 0);
    assert_eq!(catalog.scipy_entries().count(), 0);
}

#[test]
fn qalculate_catalog_uses_single_curated_table_without_sage_or_scipy_rows() {
    let entries = ConstantsCatalog::qalculate_entries();
    assert_eq!(entries.len(), 24);
    assert_eq!(
        entries.len(),
        crate::mathlang::qalculate::QALCULATE_CONSTANTS.len()
    );
    let math = entries
        .iter()
        .filter(|entry| entry.category == ConstantCategory::Mathematical)
        .count();
    let physical = entries
        .iter()
        .filter(|entry| entry.category == ConstantCategory::Physical)
        .count();
    assert_eq!((math, physical), (5, 19));

    let mut ids = std::collections::HashSet::new();
    for (entry, metadata) in entries
        .iter()
        .zip(crate::mathlang::qalculate::QALCULATE_CONSTANTS)
    {
        assert_eq!(entry.id, format!("qalculate:{}", metadata.slug));
        assert!(ids.insert(entry.id.clone()), "duplicate {}", entry.id);
        assert_eq!(entry.source, ConstantSource::Qalculate);
        assert_eq!(
            entry.category,
            if metadata.is_physical {
                ConstantCategory::Physical
            } else {
                ConstantCategory::Mathematical
            }
        );
        assert_eq!(entry.name, metadata.slug);
        assert_eq!(entry.title, metadata.title);
        assert_eq!(entry.description, metadata.description);
        assert_eq!(entry.value, metadata.value);
        assert_eq!(entry.latex, metadata.latex);
        assert_eq!(entry.units.as_deref(), metadata.units);
        assert_eq!(
            entry.aliases,
            metadata
                .aliases
                .iter()
                .map(|alias| (*alias).to_string())
                .collect::<Vec<_>>()
        );
        assert_eq!(entry.codata.as_deref(), Some("Qalculate! built-in catalog"));
        assert!(entry.python.is_none());
        assert!(entry.scipy_key.is_none());
        assert!(entry.uncertainty.is_none());
        assert!(entry.relative_uncertainty.is_none());
        if metadata.is_physical {
            assert_eq!(entry.insert, format!("#{}", metadata.preferred_alias));
        } else {
            assert_eq!(entry.insert, metadata.preferred_alias);
        }
        assert_eq!(entry.sage, entry.insert);
        assert!(!entry.notes.as_deref().unwrap_or("").is_empty() || !metadata.is_physical);
        assert!(
            crate::mathlang::compile(&entry.insert).is_ok(),
            "{} insert {} must compile",
            entry.id,
            entry.insert
        );
    }
    assert_eq!(ids.len(), 24);

    let pi = entries
        .iter()
        .find(|entry| entry.id == "qalculate:pi")
        .unwrap();
    assert_eq!(pi.insert, "pi");
    assert_eq!(ConstantSource::Qalculate.as_str(), "Qalculate!");
    let c = entries
        .iter()
        .find(|entry| entry.id == "qalculate:speed_of_light_in_vacuum")
        .unwrap();
    assert_eq!(c.insert, "#c");
    assert_eq!(c.units.as_deref(), Some("m/s"));
    assert_eq!(c.value, "299792458");
}

#[test]
fn static_qalculate_catalog_queries_filters_and_aliases_without_static_sage_entries() {
    let catalog = ConstantsCatalog::static_qalculate_catalog();
    assert!(catalog.available);
    assert_eq!(catalog.error, None);
    assert_eq!(
        catalog.codata.as_deref(),
        Some("Qalculate! built-in catalog")
    );
    assert_eq!(catalog.entries.len(), 24);
    assert_eq!(catalog.sage_entries().count(), 0);
    assert_eq!(catalog.scipy_entries().count(), 0);
    assert_eq!(catalog.qalculate_catalog_entries().count(), 24);
    assert!(catalog.get("qalculate:pi").is_some());
    assert!(catalog.sage_entries().next().is_none());
    assert!(catalog
        .search("speed of light")
        .iter()
        .any(|entry| entry.id == "qalculate:speed_of_light_in_vacuum"));
    assert!(catalog
        .search("Planck")
        .iter()
        .any(|entry| entry.id == "qalculate:planck_constant"));
    assert!(catalog
        .search("299792458")
        .iter()
        .any(|entry| entry.id == "qalculate:speed_of_light_in_vacuum"));
    assert!(catalog
        .search("h")
        .iter()
        .any(|entry| entry.id == "qalculate:planck_constant"));
    assert!(catalog
        .entries
        .iter()
        .any(|entry| entry.id == "qalculate:elementary_charge"
            && entry.aliases == vec!["e", "elementary_charge"]));
    assert!(catalog
        .entries
        .iter()
        .any(|entry| entry.id == "qalculate:boltzmann_constant"
            && entry.aliases == vec!["k_B", "k", "Boltzmann"]));

    let physical = catalog.filter(&CatalogFilter {
        source: Some(ConstantSource::Qalculate),
        category: Some(ConstantCategory::Physical),
        ..Default::default()
    });
    assert_eq!(physical.len(), 19);
    let math = catalog.filter(&CatalogFilter {
        source: Some(ConstantSource::Qalculate),
        category: Some(ConstantCategory::Mathematical),
        ..Default::default()
    });
    assert_eq!(math.len(), 5);
    let energy = catalog.filter(&CatalogFilter {
        unit: "J".to_string(),
        ..Default::default()
    });
    assert!(energy
        .iter()
        .any(|entry| entry.id == "qalculate:planck_constant"));
}

#[test]
fn static_catalog_constants_response_never_injects_sage_or_scipy_entries() {
    let message = crate::cas::qalculate::constants_message();
    let response = Response::Constants {
        id: 4,
        ok: true,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(ErrorInfo {
            kind: "StaticCatalog".into(),
            message: message.into(),
        }),
    };
    let catalog = ConstantsCatalog::from_response(response).expect("static catalog is Ok");
    assert!(!catalog.available);
    assert_eq!(catalog.error.as_deref(), Some(message));
    assert!(catalog.entries.is_empty());
    assert_eq!(catalog.sage_entries().count(), 0);
    assert_eq!(catalog.scipy_entries().count(), 0);
}
