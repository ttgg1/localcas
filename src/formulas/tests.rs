use super::*;
use crate::render::{rasterize_latex, MathStyle};
use std::collections::{HashMap, HashSet};

#[test]
fn builtin_catalog_has_at_least_320_unique_valid_formulas() {
    let formulas = builtin_formulas();
    assert!(
        formulas.len() >= 320,
        "expected at least 320 built-in formulas, found {}",
        formulas.len()
    );
    let mut ids = HashSet::new();
    for formula in formulas {
        assert!(
            ids.insert(formula.id.clone()),
            "duplicate id {}",
            formula.id
        );
        assert!(!formula.id.trim().is_empty());
        assert!(!formula.title.trim().is_empty(), "{} title", formula.id);
        assert!(!formula.subject.trim().is_empty(), "{} subject", formula.id);
        assert!(!formula.topic.trim().is_empty(), "{} topic", formula.id);
        assert!(!formula.level.trim().is_empty(), "{} level", formula.id);
        assert!(
            LEVELS.contains(&formula.level.as_str()),
            "{} has unknown level {:?}",
            formula.id,
            formula.level
        );
        assert!(!formula.latex.trim().is_empty(), "{} latex", formula.id);
        assert!(
            !formula.description.trim().is_empty(),
            "{} description",
            formula.id
        );
        assert!(!formula.tags.is_empty(), "{} tags", formula.id);
        assert!(
            formula.tags.iter().all(|tag| !tag.trim().is_empty()),
            "{} empty tag",
            formula.id
        );
        assert!(!formula.variables.is_empty(), "{} variables", formula.id);
        for variable in &formula.variables {
            assert!(
                !variable.symbol.trim().is_empty()
                    && !variable.meaning.trim().is_empty()
                    && !variable.units.trim().is_empty(),
                "{} has incomplete variable row: {variable:?}",
                formula.id
            );
        }
        assert!(
            !formula.assumptions.is_empty(),
            "{} should document assumptions",
            formula.id
        );
        assert!(
            !formula.notes.is_empty(),
            "{} should include a note",
            formula.id
        );
        assert!(
            crate::render::validate_latex(&formula.latex).is_ok(),
            "{} has invalid LaTeX: {}",
            formula.id,
            formula.latex
        );
        if let Some(example) = &formula.friendly_example {
            assert!(!example.trim().is_empty(), "{} blank example", formula.id);
            let compiled = crate::mathlang::compile(example).unwrap_or_else(|diags| {
                panic!(
                    "{} friendly example `{example}` failed to compile: {diags:?}",
                    formula.id
                )
            });
            assert!(
                !compiled.sage_code.trim().is_empty(),
                "{} example compiled to empty Sage",
                formula.id
            );
        }
        if let Some(sage) = &formula.sage_equivalent {
            assert!(!sage.trim().is_empty(), "{} blank sage", formula.id);
        }
        for alternative in &formula.alternate_forms {
            assert!(
                !alternative.trim().is_empty(),
                "{} has a blank alternate form",
                formula.id
            );
            assert!(
                crate::render::validate_latex(alternative).is_ok(),
                "{} alternate form has invalid LaTeX: {alternative}",
                formula.id
            );
        }
    }
}

#[test]
fn graduate_formulas_document_units_metric_and_sign_conventions() {
    let mut graduate_count = 0usize;
    let mut graduate_with_alternates = 0usize;
    for formula in builtin_formulas() {
        let convention_text = formula
            .assumptions
            .iter()
            .chain(formula.notes.iter())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let generic_note = formula
            .notes
            .iter()
            .any(|note| note == "Standard textbook relation; SI units unless noted.");
        let has_gev_units = formula
            .variables
            .iter()
            .any(|variable| variable.units.to_lowercase().contains("gev"));
        let documents_natural = convention_text.contains("natural units")
            && (convention_text.contains("hbar = c = 1") || convention_text.contains("ℏ = c = 1"));
        let documents_si = convention_text.contains("si units");

        if formula.subject == GRADUATE_SUBJECT {
            graduate_count += 1;
            assert!(
                !generic_note,
                "{} still carries the generic SI template note",
                formula.id
            );
            assert!(
                documents_natural || documents_si,
                "{} must document natural units (hbar = c = 1) or SI units in assumptions/notes",
                formula.id
            );
            assert!(
                !formula.assumptions.is_empty() && !formula.notes.is_empty(),
                "{} must have per-entry assumptions and notes",
                formula.id
            );
            if matches!(
                formula.topic.as_str(),
                "Standard Model" | "QED" | "QCD" | "QFT"
            ) {
                assert!(
                    documents_natural && convention_text.contains("metric"),
                    "{} must state natural units and metric conventions",
                    formula.id
                );
            }
            if formula.topic == "Accelerator Physics" {
                assert!(
                    documents_si,
                    "{} accelerator entry must state SI conventions",
                    formula.id
                );
            }
            if !formula.alternate_forms.is_empty() {
                graduate_with_alternates += 1;
            }
        }

        if has_gev_units {
            assert!(
                convention_text.contains("gev"),
                "{} has GeV variables but does not explain GeV conventions",
                formula.id
            );
            assert!(
                documents_natural || documents_si,
                "{} has GeV variables without an explicit natural-units or SI convention statement",
                formula.id
            );
        }
    }
    assert!(graduate_count >= 70, "graduate formulas: {graduate_count}");
    assert!(
        graduate_with_alternates >= 8,
        "expected at least 8 graduate entries with documented alternate forms, found {graduate_with_alternates}"
    );
}

#[test]
fn corrected_formula_and_convention_invariants_hold() {
    let get = |id: &str| {
        builtin_formulas()
            .iter()
            .find(|formula| formula.id == id)
            .unwrap_or_else(|| panic!("missing formula {id}"))
    };

    // Deep inelastic scattering longitudinal term has coefficient -y^2/2.
    let dis = get("hep-qcd-dis-cross-section");
    assert!(
        dis.latex.contains(r"- \frac{y^{2}}{2}F_{L}"),
        "unexpected DIS latex: {}",
        dis.latex
    );
    assert!(!dis.latex.contains(r"- y^{2}F_{L}"));

    // Thin-film constructive reflection with one phase flip.
    let thin_film = get("wav-thin-film");
    assert!(thin_film.latex.contains(r"m + \frac{1}{2}"));
    assert!(thin_film.assumptions[0].contains("one reflection"));
    assert!(thin_film.notes.iter().any(|note| {
        note.contains("two reflection phase flips") && note.contains("2 n t = m lambda")
    }));
    assert!(thin_film
        .alternate_forms
        .iter()
        .any(|form| form.contains(r"2 n t = m\lambda")));

    // External work sign convention is consistent with the potential integral.
    let potential = get("em-potential-work");
    assert!(potential
        .latex
        .contains(r"\Delta V = \frac{W_{\mathrm{ext}}}{q}"));
    assert!(!potential.latex.contains(r"-\frac{W_{\mathrm{ext}}}{q}"));
    assert!(potential
        .latex
        .contains(r"-\int_{A}^{B} \vec{E}\cdot d\vec{r}"));

    // Kepler third-law example uses a physically sensible GM value.
    let kepler = get("mech-kepler-third");
    let example = kepler
        .friendly_example
        .as_deref()
        .expect("kepler friendly example");
    assert!(example.contains("3.986"), "example: {example}");
    assert!(!example.contains("9.81"));

    // Inclined normal-force duplicate removed in favour of a distinct Newton's-law entry.
    assert!(builtin_formulas()
        .iter()
        .all(|formula| formula.id != "mech-newton-friction-normal"));
    let apparent_weight = get("mech-newton-apparent-weight");
    assert!(apparent_weight.latex.contains(r"g + a"));
    assert!(apparent_weight.friendly_example.is_some());
}

#[test]
fn final_review_data_cleanup_invariants_hold() {
    let get = |id: &str| {
        builtin_formulas()
            .iter()
            .find(|formula| formula.id == id)
            .unwrap_or_else(|| panic!("missing formula {id}"))
    };

    // Thin-film two-flip example names a valid two-flip geometry.
    let thin_film = get("wav-thin-film");
    let thin_notes = thin_film.notes.join(" ");
    assert!(
        thin_notes.contains("n_above < n_film < n_substrate"),
        "thin-film note must give a valid two-flip example: {thin_notes}"
    );
    assert!(
        !thin_notes.contains("low-index film between higher-index media"),
        "low-index film between higher-index media is only one flip: {thin_notes}"
    );
    assert!(thin_notes.contains("2 n t = m lambda"));

    // Forward-backward asymmetry integrates the forward and backward
    // hemispheres with separate explicit limits.
    let afb = get("hep-coll-z-afb");
    assert!(
        afb.latex.contains(r"\sigma_{F} = \int_{0}^{1}"),
        "AFB latex missing forward integral: {}",
        afb.latex
    );
    assert!(
        afb.latex.contains(r"\sigma_{B} = \int_{-1}^{0}"),
        "AFB latex missing backward integral: {}",
        afb.latex
    );
    assert!(!afb.latex.contains(r"\sigma_{F,B}"));
    assert!(!afb.latex.contains(r"\pm 1}"));
    assert!(afb.description.contains("forward"));
    assert!(afb.description.contains("backward"));

    // Momentum fraction x is dimensionless.
    let parton_luminosity = get("hep-qcd-parton-luminosity");
    let x_variable = parton_luminosity
        .variables
        .iter()
        .find(|variable| variable.symbol == "x")
        .expect("parton luminosity x variable");
    assert_eq!(x_variable.units, "dimensionless");

    // SI luminosity/beam-size/pileup relations must not claim natural units
    // in their assumptions, and beam size only needs SI length/emittance.
    for id in [
        "hep-coll-luminosity-event-rate",
        "hep-coll-beam-sigma",
        "hep-coll-pileup",
    ] {
        let formula = get(id);
        let assumptions = formula.assumptions.join(" ").to_lowercase();
        assert!(
            !assumptions.contains("natural units")
                && !assumptions.contains("hbar = c = 1")
                && !assumptions.contains("ℏ = c = 1"),
            "{id} assumptions still claim natural units: {assumptions}"
        );
        assert!(
            assumptions.contains("si units"),
            "{id} assumptions should state SI units: {assumptions}"
        );
    }
    let beam_sigma = get("hep-coll-beam-sigma");
    let beam_assumptions = beam_sigma.assumptions.join(" ").to_lowercase();
    assert!(!beam_assumptions.contains("luminosity"));
    assert!(!beam_assumptions.contains("cross section"));

    // Variable legends cover critical/alternate-form symbols.
    for (id, symbol) in [
        ("hep-acc-critical-energy", "omega_c"),
        ("hep-acc-critical-energy", "epsilon_c"),
        ("hep-acc-synchrotron-radiation-power", "r_e"),
        ("hep-acc-synchrotron-radiation-power", "m_e"),
        ("hep-acc-synchrotron-energy-loss", "r_e"),
        ("hep-acc-synchrotron-energy-loss", "m_e"),
        ("hep-acc-synchrotron-energy-loss", "c"),
        ("hep-coll-z-peak", "Br"),
        ("em-faraday-law", "N"),
        ("hep-sm-fermi-constant", "hbar"),
        ("hep-sm-fermi-constant", "c"),
    ] {
        let formula = get(id);
        assert!(
            formula.variables.iter().any(|v| v.symbol == symbol),
            "{id} legend missing {symbol}"
        );
    }
    for formula in builtin_formulas() {
        let all_latex = std::iter::once(formula.latex.as_str())
            .chain(formula.alternate_forms.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ");
        let symbols: HashSet<&str> = formula
            .variables
            .iter()
            .map(|variable| variable.symbol.as_str())
            .collect();
        for (token, symbol) in [
            (r"\omega_{c}", "omega_c"),
            (r"r_{e}", "r_e"),
            (r"m_{e}", "m_e"),
            (r"\mathrm{Br}", "Br"),
            (r"\hbar", "hbar"),
        ] {
            if all_latex.contains(token) {
                assert!(
                    symbols.contains(symbol),
                    "{} uses {token} but legend lacks {symbol}",
                    formula.id
                );
            }
        }
        if formula.id == "em-faraday-law" {
            assert!(all_latex.contains(r"-N\frac"));
            assert!(symbols.contains("N"));
        }
    }

    // Browser/formula docs match the catalog: radian units/convention are noted
    // in legends or prose rather than claimed for every angular formula.
    let formulas_doc = include_str!("../../docs/guide/browser-settings-export.md");
    let formulas_normalized = formulas_doc
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(formulas_normalized.contains(
        "angular quantities carry `rad` units in variable legends or state the radian convention"
    ));
    assert!(
        !formulas_normalized.contains("dimensionless angular formulas state the radian convention")
    );
}

#[test]
fn coverage_checklist_topics_are_all_represented_with_minimums() {
    let formulas = builtin_formulas();
    let mut counts: HashMap<(&str, &str), usize> = HashMap::new();
    for formula in formulas {
        *counts
            .entry((formula.subject.as_str(), formula.topic.as_str()))
            .or_default() += 1;
    }
    assert!(COVERAGE_TOPICS.len() >= 78, "coverage checklist too small");
    for (subject, topic, minimum) in COVERAGE_TOPICS {
        let count = counts.get(&(*subject, *topic)).copied().unwrap_or(0);
        assert!(
            count >= *minimum,
            "topic {subject} / {topic} has {count} formulas, need at least {minimum}"
        );
    }
    let graduate: usize = COVERAGE_TOPICS
        .iter()
        .filter(|(subject, _, _)| *subject == GRADUATE_SUBJECT)
        .map(|(subject, topic, _)| counts.get(&(*subject, *topic)).copied().unwrap_or(0))
        .sum();
    assert!(
        graduate >= 70,
        "expected at least 70 graduate particle/HEP formulas, found {graduate}"
    );
    for (_, topic, _) in COVERAGE_TOPICS
        .iter()
        .filter(|(subject, _, _)| *subject == GRADUATE_SUBJECT)
    {
        let count = counts
            .get(&(GRADUATE_SUBJECT, *topic))
            .copied()
            .unwrap_or(0);
        assert!(
            count >= 10,
            "graduate topic {topic} has {count} formulas, need at least 10"
        );
    }
    // Every catalog entry belongs to a documented checklist topic.
    for formula in formulas {
        assert!(
            COVERAGE_TOPICS
                .iter()
                .any(|(subject, topic, _)| *subject == formula.subject && *topic == formula.topic),
            "{} uses undocumented subject/topic {} / {}",
            formula.id,
            formula.subject,
            formula.topic
        );
    }
    let subjects = subjects();
    assert_eq!(subjects.len(), 6);
    assert_eq!(subjects[0], "Mechanics");
    assert_eq!(subjects[5], GRADUATE_SUBJECT);
    assert!(topics_for_subject("Mechanics").contains(&"Fluid Dynamics"));
    assert!(topics_for_subject(GRADUATE_SUBJECT).contains(&"QCD"));
    assert!(topics_for_subject(GRADUATE_SUBJECT).contains(&"QFT"));
    assert!(topics_for_subject("Unknown").is_empty());
    assert!(LEVELS.contains(&"Graduate"));
}

#[test]
fn every_builtin_latex_rasterizes_via_ratex() {
    let style = MathStyle {
        font_size: 10,
        color: [255, 255, 255, 255],
        scale_percent: 100,
    };
    let mut failures = Vec::new();
    for formula in builtin_formulas() {
        match rasterize_latex(&formula.latex, &style) {
            Ok(image) => {
                assert!(image.width > 0 && image.height > 0, "{}", formula.id);
                assert_eq!(
                    image.rgba.len(),
                    (image.width * image.height * 4) as usize,
                    "{}",
                    formula.id
                );
            }
            Err(error) => failures.push(format!("{}: {error} [{}]", formula.id, formula.latex)),
        }
        for alternative in &formula.alternate_forms {
            match rasterize_latex(alternative, &style) {
                Ok(image) => {
                    assert!(
                        image.width > 0 && image.height > 0,
                        "{} alternate",
                        formula.id
                    );
                }
                Err(error) => {
                    failures.push(format!("{} alternate: {error} [{alternative}]", formula.id))
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} built-in formulas failed to rasterize:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn search_filters_tokens_subject_topic_level_and_favorites() {
    let formulas = builtin_formulas().to_vec();
    let favorites = HashSet::from([
        "mech-kinematics-v".to_string(),
        "thermo-ideal-gas-law".to_string(),
    ]);
    let all = search_formulas(&formulas, "", &FormulaFilter::default(), &favorites);
    assert_eq!(all.len(), formulas.len());

    let kinematics = search_formulas(
        &formulas,
        "KINEMATICS",
        &FormulaFilter::default(),
        &favorites,
    );
    assert!(!kinematics.is_empty());
    assert!(kinematics.iter().any(|f| f.id == "mech-kinematics-v"));

    let by_subject = search_formulas(
        &formulas,
        "",
        &FormulaFilter {
            subject: Some("Mechanics".to_string()),
            ..Default::default()
        },
        &favorites,
    );
    assert!(by_subject.len() >= 50);
    assert!(by_subject.iter().all(|f| f.subject == "Mechanics"));

    let by_topic = search_formulas(
        &formulas,
        "kinetic",
        &FormulaFilter {
            topic: Some("Kinetic Theory".to_string()),
            ..Default::default()
        },
        &favorites,
    );
    assert!(!by_topic.is_empty());
    assert!(by_topic.iter().all(|f| f.topic == "Kinetic Theory"));

    let advanced = search_formulas(
        &formulas,
        "",
        &FormulaFilter {
            level: Some("Advanced".to_string()),
            ..Default::default()
        },
        &favorites,
    );
    assert!(!advanced.is_empty());
    assert!(advanced.iter().all(|f| f.level == "Advanced"));

    let favs = search_formulas(
        &formulas,
        "",
        &FormulaFilter {
            favorites_only: true,
            ..Default::default()
        },
        &favorites,
    );
    assert_eq!(favs.len(), 2);
    assert!(favs.iter().all(|f| favorites.contains(&f.id)));

    // Searches description/LaTeX/variable meaning/notes/assumptions/tags too.
    let by_variable = search_formulas(
        &formulas,
        "Boltzmann constant",
        &FormulaFilter::default(),
        &favorites,
    );
    assert!(!by_variable.is_empty());
    let by_latex = search_formulas(&formulas, "\\frac", &FormulaFilter::default(), &favorites);
    assert!(!by_latex.is_empty());
    let missing = search_formulas(
        &formulas,
        "zzzz-no-formula-matches-this",
        &FormulaFilter::default(),
        &favorites,
    );
    assert!(missing.is_empty());

    let graduate = search_formulas(
        &formulas,
        "asymptotic freedom",
        &FormulaFilter {
            subject: Some(GRADUATE_SUBJECT.to_string()),
            topic: Some("QCD".to_string()),
            level: Some("Graduate".to_string()),
            ..Default::default()
        },
        &favorites,
    );
    assert!(!graduate.is_empty());
    assert!(graduate
        .iter()
        .all(|f| f.subject == GRADUATE_SUBJECT && f.topic == "QCD" && f.level == "Graduate"));
    let hep = search_formulas(
        &formulas,
        "luminosity",
        &FormulaFilter::default(),
        &favorites,
    );
    assert!(hep.iter().any(|f| f.subject == GRADUATE_SUBJECT));
}

#[test]
fn insert_input_prefers_friendly_example_then_sage_fallback() {
    let mut formula = Formula {
        id: "test".into(),
        title: "Test".into(),
        friendly_example: Some("  1/2*9.81*3^2  ".into()),
        sage_equivalent: Some("g*3**2/2".into()),
        ..Default::default()
    };
    assert_eq!(
        formula_insert_input(&formula),
        Some("1/2*9.81*3^2".to_string())
    );
    formula.friendly_example = Some("   ".into());
    assert_eq!(
        formula_insert_input(&formula),
        Some("sage: g*3**2/2".to_string())
    );
    formula.sage_equivalent = None;
    assert_eq!(formula_insert_input(&formula), None);
    formula.friendly_example = None;
    formula.sage_equivalent = Some("".into());
    assert_eq!(formula_insert_input(&formula), None);
}

#[test]
fn recent_formulas_returns_known_ids_in_recent_order() {
    let formulas = vec![
        Formula {
            id: "a".into(),
            ..Default::default()
        },
        Formula {
            id: "b".into(),
            ..Default::default()
        },
    ];
    let recent = vec!["b".to_string(), "missing".to_string(), "a".to_string()];
    let ids: Vec<&str> = recent_formulas(&formulas, &recent)
        .into_iter()
        .map(|f| f.id.as_str())
        .collect();
    assert_eq!(ids, vec!["b", "a"]);
}

#[test]
fn builtin_formulas_define_evaluable_workbench_or_explicit_reason() {
    let mut supported = 0usize;
    let mut unavailable = 0usize;
    for formula in builtin_formulas() {
        match formula_workbench(formula) {
            FormulaWorkbench::Available(spec) => {
                assert!(
                    formula.expression.is_some() && formula.output_symbol.is_some(),
                    "{} missing expression metadata",
                    formula.id
                );
                assert_eq!(
                    spec.output_symbol,
                    formula.output_symbol.clone().unwrap_or_default()
                );
                assert!(
                    expression_uses_all_inputs(formula),
                    "{} expression does not use every input variable: {}",
                    formula.id,
                    spec.expression
                );
                assert!(
                    expression_is_scalar(&spec.expression),
                    "{} expression is not a scalar expression: {}",
                    formula.id,
                    spec.expression
                );
                assert!(
                    spec.inputs
                        .iter()
                        .all(|input| variable_units_supported(&FormulaVariable {
                            symbol: input.symbol.clone(),
                            meaning: input.meaning.clone(),
                            units: input.unit.label.clone(),
                        })),
                    "{} input units did not resolve",
                    formula.id
                );
                supported += 1;
            }
            FormulaWorkbench::Unavailable(reason) => {
                assert!(
                    formula.expression.is_none(),
                    "{} has expression metadata that failed workbench validation: {reason}",
                    formula.id
                );
                assert!(
                    formula
                        .workbench_unavailable
                        .as_deref()
                        .is_some_and(|note| !note.trim().is_empty()),
                    "{} must carry an explicit workbench_unavailable reason",
                    formula.id
                );
                assert!(!reason.trim().is_empty(), "{} blank reason", formula.id);
                unavailable += 1;
            }
        }
    }
    assert!(supported >= 200, "supported built-ins: {supported}");
    assert!(unavailable >= 200, "explicitly unavailable: {unavailable}");
}

#[test]
fn builtin_evaluable_workbench_expressions_compile_after_substitution() {
    let mut checked = 0usize;
    for formula in builtin_formulas() {
        let FormulaWorkbench::Available(spec) = formula_workbench(formula) else {
            continue;
        };
        let mut state = FormulaWorkbenchState::new(&spec);
        for input in &mut state.inputs {
            input.value = "1".to_string();
        }
        let expression = state
            .validate_and_build(&spec)
            .unwrap_or_else(|error| panic!("{}: {error}", formula.id));
        crate::mathlang::compile(&expression).unwrap_or_else(|diagnostics| {
            panic!(
                "{} substituted expression `{expression}` failed to compile: {diagnostics:?}",
                formula.id
            )
        });
        checked += 1;
    }
    assert!(checked >= 200, "checked {checked}");
}

#[test]
fn workbench_specs_distinguish_output_and_input_units() {
    let formula = builtin_formulas()
        .iter()
        .find(|formula| formula.id == "em-coulomb-force")
        .expect("Coulomb formula");
    let FormulaWorkbench::Available(spec) = formula_workbench(formula) else {
        panic!("Coulomb force must be evaluable");
    };
    assert_eq!(spec.output_symbol, "F");
    assert_eq!(spec.output_unit.label, "N");
    let symbols: Vec<&str> = spec
        .inputs
        .iter()
        .map(|input| input.symbol.as_str())
        .collect();
    assert_eq!(symbols, vec!["epsilon_0", "q_1", "q_2", "r"]);
    assert_eq!(spec.inputs[3].unit.label, "m");
    assert!(spec.uses_units);
}

#[test]
fn workbench_builds_canonical_and_offset_unit_conversions() {
    let formula = builtin_formulas()
        .iter()
        .find(|formula| formula.id == "thermo-ideal-gas-law")
        .expect("ideal gas law");
    let FormulaWorkbench::Available(spec) = formula_workbench(formula) else {
        panic!("ideal gas law must be evaluable");
    };
    let mut state = FormulaWorkbenchState::new(&spec);
    assert_eq!(state.inputs.len(), 4);
    let symbols: Vec<&str> = spec
        .inputs
        .iter()
        .map(|input| input.symbol.as_str())
        .collect();
    let index = |symbol: &str| symbols.iter().position(|name| *name == symbol).unwrap();
    state.inputs[index("V")].value = "1000".into();
    state.inputs[index("V")].unit = "L".into();
    state.inputs[index("n")].value = "1".into();
    state.inputs[index("R")].value = "8.314".into();
    state.inputs[index("T")].value = "25".into();
    state.inputs[index("T")].unit = "degC".into();
    let expression = state.validate_and_build(&spec).expect("build expression");
    assert!(
        expression.contains("((1000 L) to m^3)"),
        "expected canonical volume conversion in {expression}"
    );
    assert!(
        expression.contains("((25 degC) to K)"),
        "expected offset temperature conversion in {expression}"
    );
    assert!(expression.contains("8.314"), "{expression}");
    crate::mathlang::compile(&expression).expect("conversion expression compiles");

    state.output_unit = "kPa".into();
    let converted = state
        .validate_and_build(&spec)
        .expect("build output conversion");
    assert!(converted.ends_with("to kPa"), "{converted}");
    crate::mathlang::compile(&converted).expect("output conversion compiles");
}

#[test]
fn workbench_validation_preserves_rows_and_reports_inline_errors() {
    let formula = builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinetic-energy")
        .expect("kinetic energy");
    let FormulaWorkbench::Available(spec) = formula_workbench(formula) else {
        panic!("kinetic energy must be evaluable");
    };
    let mut state = FormulaWorkbenchState::new(&spec);
    assert_eq!(
        spec.inputs
            .iter()
            .map(|i| i.symbol.as_str())
            .collect::<Vec<_>>(),
        vec!["m", "v"]
    );
    state.inputs[0].value = "2".into();
    state.inputs[1].value = "inf".into();
    let error = state
        .validate_and_build(&spec)
        .expect_err("non-finite rejected");
    assert!(error.contains("v"), "{error}");
    assert!(error.to_ascii_lowercase().contains("finite"), "{error}");
    assert_eq!(state.inputs[0].value, "2");
    assert!(state.inputs[0].error.is_none());
    assert!(state.inputs[1].error.as_deref().unwrap().contains("finite"));

    state.inputs[1].value = "3".into();
    state.inputs[1].unit = "s".into();
    state.inputs[0].unit = "not_a_unit".into();
    let error = state
        .validate_and_build(&spec)
        .expect_err("mismatch rejected");
    assert!(!error.is_empty());
    assert!(state.inputs[0].error.is_some());
    assert!(state.inputs[1].error.is_some());
    assert_eq!(state.inputs[0].value, "2");
    assert_eq!(state.inputs[1].value, "3");

    state.inputs[0].unit = "kg".into();
    state.inputs[1].unit = "m/s".into();
    state.output_unit = "J".into();
    let expression = state.validate_and_build(&spec).expect("valid rows recover");
    assert!(expression.contains("2 kg"), "{expression}");
    assert!(expression.contains("3 m/s"), "{expression}");
    assert!(state.inputs.iter().all(|input| input.error.is_none()));
}

#[test]
fn workbench_gates_unavailable_relations_and_backend_units_honestly() {
    let unavailable = builtin_formulas()
        .iter()
        .find(|formula| formula.id == "em-maxwell-gauss-e")
        .expect("Maxwell formula");
    match formula_workbench(unavailable) {
        FormulaWorkbench::Unavailable(reason) => {
            assert!(reason.len() > 10, "{reason}");
            assert!(!reason.contains("silent"), "{reason}");
        }
        FormulaWorkbench::Available(_) => panic!("vector field equation must be gated"),
    }

    let formula = builtin_formulas()
        .iter()
        .find(|formula| formula.id == "mech-kinetic-energy")
        .expect("kinetic energy");
    let FormulaWorkbench::Available(spec) = formula_workbench(formula) else {
        panic!("kinetic energy must be evaluable");
    };
    assert!(workbench_backend_supported(
        &spec,
        &crate::cas::BackendCapabilities::sage()
    ));
    assert!(!workbench_backend_supported(
        &spec,
        &crate::cas::BackendCapabilities::sympy()
    ));
}

#[test]
fn workbench_unit_rows_filter_compatible_units_and_include_canonical() {
    let length = resolve_unit("m").unwrap();
    let rows = workbench_unit_rows(&length, "");
    assert!(rows.iter().any(|row| row.insert_text == "ft"));
    assert!(rows.iter().any(|row| row.insert_text == "m"));
    assert!(rows.iter().all(|row| {
        crate::mathlang::parse_unit(&row.insert_text)
            .ok()
            .and_then(|unit| crate::mathlang::units::composite_unit_dimension(&unit))
            .is_some_and(|dimension| dimension == length.dimension)
    }));
    let temperature = resolve_unit("K").unwrap();
    let rows = workbench_unit_rows(&temperature, "celsius");
    assert!(rows.iter().any(|row| row.insert_text == "degC"));
}

#[test]
fn workbench_gating_rejects_non_scalar_unused_inputs_and_bad_output_symbols() {
    fn custom_formula(expression: &str, output_symbol: &str, variables: &[&str]) -> Formula {
        Formula {
            expression: Some(expression.to_string()),
            output_symbol: Some(output_symbol.to_string()),
            variables: variables
                .iter()
                .map(|symbol| FormulaVariable {
                    symbol: (*symbol).to_string(),
                    meaning: (*symbol).to_string(),
                    units: "dimensionless".to_string(),
                })
                .collect(),
            ..Default::default()
        }
    }

    let vector = custom_formula("[m, v]", "K", &["K", "m", "v"]);
    match formula_workbench(&vector) {
        FormulaWorkbench::Unavailable(reason) => {
            assert!(reason.contains("single scalar expression"), "{reason}");
        }
        FormulaWorkbench::Available(_) => panic!("vector expression must be rejected"),
    }

    let equation = custom_formula("F == m*a", "F", &["F", "m", "a"]);
    match formula_workbench(&equation) {
        FormulaWorkbench::Unavailable(reason) => {
            assert!(reason.contains("single scalar expression"), "{reason}");
        }
        FormulaWorkbench::Available(_) => panic!("equation expression must be rejected"),
    }

    let unused = custom_formula("1/2*m", "K", &["K", "m", "v"]);
    match formula_workbench(&unused) {
        FormulaWorkbench::Unavailable(reason) => {
            assert!(
                reason.contains("does not use input variable `v`"),
                "{reason}"
            );
        }
        FormulaWorkbench::Available(_) => panic!("expression without input v must be rejected"),
    }

    let reserved_output = custom_formula("m", "pi", &["pi", "m"]);
    match formula_workbench(&reserved_output) {
        FormulaWorkbench::Unavailable(reason) => {
            assert!(reason.contains("Output symbol `pi`"), "{reason}");
            assert!(reason.contains("friendly identifier"), "{reason}");
        }
        FormulaWorkbench::Available(_) => panic!("reserved output symbol must be rejected"),
    }

    let bad_output = custom_formula("m", "F!", &["F!", "m"]);
    match formula_workbench(&bad_output) {
        FormulaWorkbench::Unavailable(reason) => {
            assert!(reason.contains("Output symbol `F!`"), "{reason}");
        }
        FormulaWorkbench::Available(_) => panic!("non-identifier output symbol must be rejected"),
    }

    let ok = custom_formula("2*m", "K", &["K", "m"]);
    assert!(matches!(
        formula_workbench(&ok),
        FormulaWorkbench::Available(_)
    ));
}

#[test]
fn workbench_unit_conversion_definition_reports_accurate_reason() {
    let formula = builtin_formulas()
        .iter()
        .find(|formula| formula.id == "rel-unit-ev-joule")
        .expect("eV to joule formula");
    match formula_workbench(formula) {
        FormulaWorkbench::Unavailable(reason) => {
            assert!(reason.contains("Unit-conversion definition"), "{reason}");
            assert!(reason.contains("1 eV to J"), "{reason}");
            assert!(!reason.contains("Vector"), "{reason}");
        }
        FormulaWorkbench::Available(_) => panic!("unit conversion definition stays gated"),
    }
}
