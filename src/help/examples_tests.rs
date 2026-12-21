use super::*;
use std::collections::{HashMap, HashSet};

#[test]
fn catalog_has_unique_ids_nonempty_fields_and_all_categories() {
    let examples = all_examples();
    assert!(examples.len() >= 70, "expected a rich examples catalog");
    let mut ids = HashSet::new();
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    for entry in examples {
        assert!(ids.insert(entry.id), "duplicate example id {}", entry.id);
        assert!(!entry.id.trim().is_empty());
        assert!(!entry.title.trim().is_empty(), "{} title", entry.id);
        assert!(
            !entry.description.trim().is_empty(),
            "{} description",
            entry.id
        );
        assert!(!entry.input.trim().is_empty(), "{} input", entry.id);
        assert!(!entry.tags.is_empty(), "{} tags", entry.id);
        assert!(
            entry.tags.iter().all(|tag| !tag.trim().is_empty()),
            "{} empty tag",
            entry.id
        );
        *counts.entry(entry.category.label()).or_default() += 1;
    }
    for category in ExampleCategory::ALL {
        assert!(
            counts.get(category.label()).copied().unwrap_or(0) >= 3,
            "category {} needs at least 3 examples",
            category.label()
        );
    }
}

#[test]
fn every_example_compiles_through_mathlang() {
    for entry in all_examples() {
        let compiled = crate::mathlang::compile(entry.input).unwrap_or_else(|diags| {
            panic!(
                "example {} `{}` failed to compile: {diags:?}",
                entry.id, entry.input
            )
        });
        assert!(
            !compiled.sage_code.trim().is_empty(),
            "example {} compiled to empty Sage",
            entry.id
        );
        if compiled.kind != crate::mathlang::CalculationKind::RawSage {
            assert!(
                compiled.latex.is_some(),
                "example {} has no LaTeX preview",
                entry.id
            );
        }
    }
}

#[test]
fn curated_physics_examples_use_builtin_constants() {
    let examples = all_examples();
    let cases: [(&str, &str, &[&str]); 7] = [
        (
            "physics-kinematics",
            "1/2*#g*(3 s)^2 to m",
            &["#g", "meters"],
        ),
        ("physics-pendulum", "2*pi*sqrt(2 m/#g)", &["#g", "seconds"]),
        ("unit-force-newton", "#g * 2 kg to N", &["#g"]),
        (
            "hep-relativistic-energy",
            "#m_e * #c^2 / sqrt(1 - 0.6^2)",
            &["#m_e", "#c"],
        ),
        (
            "hep-compton-shift",
            "#h / (#m_e * #c) * (1 - cos(pi/3))",
            &["#h", "#m_e", "#c"],
        ),
        (
            "hep-higgs-vev",
            "1/sqrt(sqrt(2)*#fermi_coupling_constant)",
            &["#fermi_coupling_constant", "GeV"],
        ),
        (
            "hep-rydberg-transition",
            "#rydberg_constant_times_hc_in_ev*(1/2^2 - 1/3^2)",
            &["#rydberg_constant_times_hc_in_ev", "eV"],
        ),
    ];
    for (id, input, description_needles) in cases {
        let entry = examples
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing physics example {id}"));
        assert_eq!(entry.input, input, "{id}");
        assert_eq!(entry.category, ExampleCategory::Physics, "{id}");
        for needle in description_needles {
            assert!(
                entry.description.contains(needle),
                "{id} description should credit built-in constant {needle:?}: {}",
                entry.description
            );
        }
        let compiled = crate::mathlang::compile(entry.input)
            .unwrap_or_else(|diags| panic!("physics example {id} failed to compile: {diags:?}"));
        assert!(!compiled.sage_code.trim().is_empty(), "{id}");
        assert!(compiled.latex.is_some(), "{id}");
    }
    for entry in examples
        .iter()
        .filter(|entry| entry.category == ExampleCategory::Physics)
    {
        for stale in [
            "9.1093837",
            "6.62607015",
            "299792458",
            "9.81",
            "1.1663787",
            "13.6",
        ] {
            assert!(
                !entry.input.contains(stale),
                "physics example {} uses hardcoded constant {stale} where a built-in `#constant` exists: `{}`",
                entry.id,
                entry.input
            );
        }
    }
}

#[test]
fn catalog_covers_semicolon_matrices_and_column_vectors() {
    let examples = all_examples();
    for (id, input) in [
        ("matrix-semicolon-literal", "[1, 2; 3, 4]"),
        ("matrix-column-vector", "[1; 2; 3]"),
        ("matrix-identity-product", "[1, 0; 0, 1] * [x; y]"),
    ] {
        let entry = examples
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing semicolon matrix example {id}"));
        assert_eq!(entry.input, input, "{id}");
        assert_eq!(entry.category, ExampleCategory::Algebra, "{id}");
        let compiled = crate::mathlang::compile(entry.input)
            .unwrap_or_else(|diags| panic!("semicolon matrix example {id} failed: {diags:?}"));
        assert!(!compiled.sage_code.trim().is_empty(), "{id}");
        assert!(compiled.latex.is_some(), "{id}");
    }
}

#[test]
fn catalog_covers_implemented_features_and_graduate_hep_examples() {
    let inputs: Vec<&str> = all_examples().iter().map(|e| e.input).collect();
    let has = |needle: &str| inputs.iter().any(|input| input.contains(needle));
    for needle in [
        "int ",
        "d/dx",
        "lim ",
        "sum ",
        "prod ",
        "taylor(",
        "nint",
        "find_root",
        "nsolve",
        "solve(",
        "simplify(",
        "factor(",
        "expand(",
        "approx(",
        "plot(",
        "= const",
        "sage:",
        "==",
        "u_t",
        "laplace(",
        "inverse_laplace(",
        "fourier(",
        "inverse_fourier(",
        "dot(",
        "cross(",
        "grad(",
        "div(",
        "curl(",
        "laplacian(",
        "det(",
        "eigenvalues(",
        "polar(",
        "rect(",
        "5 m to ft",
        "50 mph -> km/h",
        "25 °C to °F",
        "sqrt(9 m^2)",
        "sin(90 deg)",
        "phi * unit(m)",
        "x^",
        "[[",
        "[",
    ] {
        assert!(
            has(needle),
            "examples catalog missing coverage for `{needle}`"
        );
    }
    assert!(inputs.iter().any(|input| input.contains("i)")));
    assert!(inputs
        .iter()
        .any(|input| input.trim_start().starts_with("a =")));
    assert!(inputs.iter().any(|input| input.contains("sqrt(")));

    let graduate_hep: Vec<&ExampleEntry> = all_examples()
        .iter()
        .filter(|entry| entry.tags.iter().any(|tag| tag == "graduate"))
        .collect();
    assert!(
        graduate_hep.len() >= 8,
        "expected at least 8 graduate particle/HEP examples, found {}",
        graduate_hep.len()
    );
    for needle in [
        "relativity",
        "particle physics",
        "qcd",
        "qft",
        "collider",
        "luminosity",
        "standard model",
        "compton",
    ] {
        assert!(
            graduate_hep
                .iter()
                .any(|entry| entry.tags.iter().any(|tag| tag == needle)
                    || entry.title.to_lowercase().contains(needle)),
            "graduate examples missing HEP coverage `{needle}`"
        );
    }
}

#[test]
fn catalog_covers_combinatorics_and_factorial_examples() {
    let examples = all_examples();
    for (id, input) in [
        ("binomial-coefficient", "binom(5, 2)"),
        ("binomial-shortcut", "(5; 2)"),
        ("factorial-postfix", "5!"),
        ("multinomial-parts", "multinomial(3, 1, 2)"),
        ("falling-factorial", "perm(5, 2)"),
        ("gamma-function", "gamma(5)"),
    ] {
        let entry = examples
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing combinatorics example {id}"));
        assert_eq!(entry.input, input, "{id}");
        assert_eq!(entry.category, ExampleCategory::Algebra, "{id}");
        let compiled = crate::mathlang::compile(entry.input).unwrap_or_else(|diags| {
            panic!("combinatorics example {id} failed to compile: {diags:?}")
        });
        assert!(!compiled.sage_code.trim().is_empty(), "{id}");
        assert!(compiled.latex.is_some(), "{id}");
    }
    let inputs: Vec<&str> = examples.iter().map(|entry| entry.input).collect();
    for needle in ["binom(", "(5; 2)", "5!", "multinomial(", "perm(", "gamma("] {
        assert!(
            inputs.iter().any(|input| input.contains(needle)),
            "examples catalog missing combinatorics coverage for `{needle}`"
        );
    }
}

#[test]
fn category_filter_and_search_are_case_insensitive_and_token_based() {
    let all = filter_examples("", None);
    assert_eq!(all.len(), all_examples().len());

    let calculus = filter_examples("", Some(ExampleCategory::Calculus));
    assert!(calculus.len() >= 10);
    assert!(calculus
        .iter()
        .all(|entry| entry.category == ExampleCategory::Calculus));

    let plots = filter_examples("PLOT", Some(ExampleCategory::Plotting));
    assert!(!plots.is_empty());
    assert!(plots
        .iter()
        .all(|entry| entry.category == ExampleCategory::Plotting));

    let integral = filter_examples("INTEGRAL definite", None);
    assert!(integral
        .iter()
        .any(|entry| entry.input.contains("int ") || entry.input.starts_with("nint")));

    let multi = filter_examples("laplace transform", None);
    assert!(!multi.is_empty());
    assert!(multi
        .iter()
        .any(|entry| entry.input.starts_with("laplace(")));

    let hep = filter_examples("graduate particle physics", None);
    assert!(hep.len() >= 8);

    assert!(filter_examples("zzzz-nothing-matches", None).is_empty());
    assert!(filter_examples("int", Some(ExampleCategory::Plotting)).is_empty());
}

#[test]
fn acceptance_examples_are_present_and_clickable_inputs_compile() {
    for input in ["int 1/(1+x^2) dx", "phi = const"] {
        let matches = filter_examples(input, None);
        assert!(
            matches.iter().any(|entry| entry.input == input),
            "missing example `{input}`"
        );
    }
}

#[test]
fn hep_decay_examples_match_formulas_and_numeric_expectations() {
    use std::f64::consts::PI;
    let example = |id: &str| {
        all_examples()
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing example {id}"))
    };

    let momentum_entry = example("hep-two-body-momentum");
    assert_eq!(
        momentum_entry.input,
        "sqrt((10^2 - (1 + 2)^2)*(10^2 - (1 - 2)^2))/(2*10)"
    );
    assert!(
        !momentum_entry.input.contains("2*sqrt(10)"),
        "denominator must use sqrt(s)=10, not a nested square root"
    );
    let s = 10.0_f64.powi(2);
    let m1 = 1.0_f64;
    let m2 = 2.0_f64;
    let p = ((s - (m1 + m2).powi(2)) * (s - (m1 - m2).powi(2))).sqrt() / (2.0 * s.sqrt());
    assert!((p - 4.745_787_605_866_912).abs() < 1e-9, "p={p}");
    assert!(
        ((p - 4.745_787).abs() < 1e-5),
        "two-body momentum should be ~4.746 GeV, got {p}"
    );

    let width_entry = example("hep-two-body-width");
    assert_eq!(width_entry.input, "1.5/(8*pi*5^2)*12");
    let gamma = 1.5 * 12.0 / (8.0 * PI * 5.0_f64.powi(2));
    assert!(
        (gamma - 0.028_647_889_756_541_16).abs() < 1e-12,
        "width={gamma}"
    );
    assert!(
        (gamma - 0.028_647_89).abs() < 1e-8,
        "two-body width should be ~0.02865 GeV, got {gamma}"
    );
}

#[test]
fn catalog_covers_integration_steps_examples() {
    let examples = all_examples();
    for (id, input) in [
        ("integration-steps-indefinite", "steps(int x^2 dx)"),
        ("integration-steps-definite", "steps(int 0..1 x^2 dx)"),
        ("integration-steps-parts", "steps(int x*exp(x) dx)"),
    ] {
        let entry = examples
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing integration steps example {id}"));
        assert_eq!(entry.input, input, "{id}");
        assert_eq!(entry.category, ExampleCategory::Calculus, "{id}");
        assert!(
            entry.tags.iter().any(|tag| tag == "steps"),
            "{id}: tags missing steps: {:?}",
            entry.tags
        );
        let compiled = crate::mathlang::compile(entry.input).unwrap_or_else(|diags| {
            panic!("integration steps example {id} failed to compile: {diags:?}")
        });
        assert!(
            compiled
                .sage_code
                .starts_with("__localcas_integration_steps__("),
            "{id}: unexpected Sage lowering: {}",
            compiled.sage_code
        );
        assert!(compiled.latex.is_some(), "{id}");
    }
    let inputs: Vec<&str> = examples.iter().map(|entry| entry.input).collect();
    for needle in [
        "steps(int x^2 dx)",
        "steps(int 0..1 x^2 dx)",
        "steps(int x*exp(x) dx)",
    ] {
        assert!(
            inputs.iter().any(|input| input.contains(needle)),
            "examples catalog missing integration steps coverage for `{needle}`"
        );
    }
}

#[test]
fn catalog_covers_probability_distribution_examples() {
    let examples = all_examples();
    for (id, input, category) in [
        ("normal-pdf", "normal(0, 1, x)", ExampleCategory::Algebra),
        (
            "gaussian-alias",
            "gaussian(0, sigma, 0)",
            ExampleCategory::Algebra,
        ),
        (
            "binomial-pmf",
            "binomial(10, 1/2, 5)",
            ExampleCategory::Algebra,
        ),
        ("poisson-pmf", "poisson(2, 3)", ExampleCategory::Algebra),
        (
            "normal-cdf",
            "normal_cdf(0, 1, x)",
            ExampleCategory::Algebra,
        ),
        (
            "normal-mean",
            "normal_mean(0, sigma)",
            ExampleCategory::Algebra,
        ),
        (
            "exponential-pdf",
            "exponential(2, x)",
            ExampleCategory::Algebra,
        ),
        ("uniform-pdf", "uniform(0, 2, 1)", ExampleCategory::Algebra),
        (
            "geometric-pmf",
            "geometric(1/2, 3)",
            ExampleCategory::Algebra,
        ),
        (
            "binomial-cdf",
            "binomial_cdf(10, 1/2, 5)",
            ExampleCategory::Algebra,
        ),
        (
            "physics-boltzmann-factor",
            "exponential(1/(k*T), E)",
            ExampleCategory::Physics,
        ),
    ] {
        let entry = examples
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing distribution example {id}"));
        assert_eq!(entry.input, input, "{id}");
        assert_eq!(entry.category, category, "{id}");
        let compiled = crate::mathlang::compile(entry.input).unwrap_or_else(|diags| {
            panic!("distribution example {id} failed to compile: {diags:?}")
        });
        assert!(!compiled.sage_code.trim().is_empty(), "{id}");
        assert!(compiled.latex.is_some(), "{id}");
    }
    let inputs: Vec<&str> = examples.iter().map(|entry| entry.input).collect();
    for needle in [
        "normal(",
        "gaussian(",
        "binomial(",
        "poisson(",
        "exponential(",
        "uniform(",
        "geometric(",
        "normal_cdf(",
        "binomial_cdf(",
        "normal_mean(",
        "exponential(1/(k*T), E)",
    ] {
        assert!(
            inputs.iter().any(|input| input.contains(needle)),
            "examples catalog missing distribution coverage for `{needle}`"
        );
    }
    let search = filter_examples("distribution probability", None);
    assert!(
        search.iter().any(|entry| entry.id == "normal-pdf"),
        "distribution search should find normal-pdf"
    );
}

#[test]
fn catalog_covers_statistics_and_statmech_examples() {
    let examples = all_examples();
    for (id, input, category) in [
        (
            "statmech-mean",
            "mean([1, 2, 3, 4])",
            ExampleCategory::Algebra,
        ),
        (
            "statmech-variance",
            "variance([1, 2, 3, 4])",
            ExampleCategory::Algebra,
        ),
        (
            "statmech-stddev",
            "stddev([1, 2, 3, 4])",
            ExampleCategory::Algebra,
        ),
        (
            "statmech-boltzmann",
            "boltzmann(E, T)",
            ExampleCategory::Physics,
        ),
        (
            "statmech-fermi-dirac",
            "fermi_dirac(0, 0, T)",
            ExampleCategory::Physics,
        ),
        (
            "statmech-bose-einstein",
            "bose_einstein(E, mu, T)",
            ExampleCategory::Physics,
        ),
        (
            "statmech-maxwell-boltzmann",
            "maxwell_boltzmann(1, 1, v)",
            ExampleCategory::Physics,
        ),
        (
            "statmech-partition",
            "partition([[0, 1], [1, 3]], T)",
            ExampleCategory::Physics,
        ),
    ] {
        let entry = examples
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing statmech example {id}"));
        assert_eq!(entry.input, input, "{id}");
        assert_eq!(entry.category, category, "{id}");
        let compiled = crate::mathlang::compile(entry.input)
            .unwrap_or_else(|diags| panic!("statmech example {id} failed to compile: {diags:?}"));
        assert!(!compiled.sage_code.trim().is_empty(), "{id}");
        assert!(compiled.latex.is_some(), "{id}");
    }
    let inputs: Vec<&str> = examples.iter().map(|entry| entry.input).collect();
    for needle in [
        "mean(",
        "variance(",
        "stddev(",
        "boltzmann(",
        "fermi_dirac(",
        "bose_einstein(",
        "maxwell_boltzmann(",
        "partition([[",
    ] {
        assert!(
            inputs.iter().any(|input| input.contains(needle)),
            "examples catalog missing statistics/statmech coverage for `{needle}`"
        );
    }
    let search = filter_examples("statistics", None);
    assert!(
        search.iter().any(|entry| entry.id == "statmech-mean"),
        "statistics search should find statmech-mean"
    );
    let search = filter_examples("statistical mechanics", None);
    assert!(
        search.iter().any(|entry| entry.id == "statmech-partition"),
        "statistical mechanics search should find statmech-partition"
    );
}

#[test]
fn catalog_covers_symbolic_and_physical_constants_examples() {
    let examples = all_examples();
    for (id, input, category) in [
        ("golden-ratio", "golden_ratio", ExampleCategory::Algebra),
        (
            "golden-ratio-approx",
            "approx(golden_ratio, 12)",
            ExampleCategory::Algebra,
        ),
        ("euler-gamma", "euler_gamma", ExampleCategory::Algebra),
        ("physical-speed-of-light", "#c", ExampleCategory::Physics),
        (
            "physical-photon-hbar-c",
            "#hbar * #c",
            ExampleCategory::Physics,
        ),
        (
            "physical-charge-mass-ratio",
            "#e / #m_e",
            ExampleCategory::Physics,
        ),
    ] {
        let entry = examples
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing constants example {id}"));
        assert_eq!(entry.input, input, "{id}");
        assert_eq!(entry.category, category, "{id}");
        assert!(!entry.title.trim().is_empty(), "{id}");
        assert!(!entry.description.trim().is_empty(), "{id}");
        assert!(!entry.tags.is_empty(), "{id}");
        let compiled = crate::mathlang::compile(entry.input)
            .unwrap_or_else(|diags| panic!("constants example {id} failed to compile: {diags:?}"));
        assert!(!compiled.sage_code.trim().is_empty(), "{id}");
        assert!(compiled.latex.is_some(), "{id}");
    }
    let inputs: Vec<&str> = examples.iter().map(|entry| entry.input).collect();
    for needle in [
        "golden_ratio",
        "approx(golden_ratio, 12)",
        "euler_gamma",
        "#c",
        "#hbar * #c",
        "#e / #m_e",
    ] {
        assert!(
            inputs.iter().any(|input| input.contains(needle)),
            "examples catalog missing constants coverage for `{needle}`"
        );
    }
    let golden = examples
        .iter()
        .find(|entry| entry.id == "golden-ratio")
        .unwrap();
    let compiled = crate::mathlang::compile(golden.input).unwrap();
    assert_eq!(compiled.latex.as_deref(), Some(r"\phi"));
    let physical = examples
        .iter()
        .find(|entry| entry.id == "physical-speed-of-light")
        .unwrap();
    let compiled = crate::mathlang::compile(physical.input).unwrap();
    assert_eq!(compiled.latex.as_deref(), Some("c"));
    assert_eq!(compiled.sage_code, "__localcas_physical_constant__('c')");
}

#[test]
fn catalog_covers_units_and_conversion_examples() {
    let examples = all_examples();
    for (id, input, category) in [
        ("unit-length-ft", "5 m to ft", ExampleCategory::Physics),
        ("unit-speed-mph", "50 mph -> km/h", ExampleCategory::Physics),
        (
            "unit-feet-inches",
            "5 ft + 2 in to m",
            ExampleCategory::Physics,
        ),
        (
            "unit-force-newton",
            "#g * 2 kg to N",
            ExampleCategory::Physics,
        ),
        ("unit-energy-ev", "1 eV to J", ExampleCategory::Physics),
        (
            "unit-temperature-f",
            "25 °C to °F",
            ExampleCategory::Physics,
        ),
        ("unit-energy-kwh", "1 kWh to MJ", ExampleCategory::Physics),
        (
            "unit-physical-hbar-c",
            "#hbar * #c to eV nm",
            ExampleCategory::Physics,
        ),
        (
            "unit-physical-kbt",
            "#k_B * 300 K to eV",
            ExampleCategory::Physics,
        ),
        ("unit-area-sqrt", "sqrt(9 m^2)", ExampleCategory::Algebra),
        ("unit-angle-sin", "sin(90 deg)", ExampleCategory::Algebra),
        (
            "unit-symbolic-escape",
            "phi * unit(m)",
            ExampleCategory::Algebra,
        ),
    ] {
        let entry = examples
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("missing units example {id}"));
        assert_eq!(entry.input, input, "{id}");
        assert_eq!(entry.category, category, "{id}");
        assert!(!entry.title.trim().is_empty(), "{id}");
        assert!(!entry.description.trim().is_empty(), "{id}");
        assert!(!entry.tags.is_empty(), "{id}");
        assert!(
            entry.tags.iter().any(|tag| tag == "units"),
            "{id} should be tagged units"
        );
        let compiled = crate::mathlang::compile(entry.input)
            .unwrap_or_else(|diags| panic!("units example {id} failed to compile: {diags:?}"));
        assert!(!compiled.sage_code.trim().is_empty(), "{id}");
        assert!(compiled.latex.is_some(), "{id}");
    }
    let inputs: Vec<&str> = examples.iter().map(|entry| entry.input).collect();
    for needle in [
        "5 m to ft",
        "50 mph -> km/h",
        "5 ft + 2 in to m",
        "#g * 2 kg to N",
        "1 eV to J",
        "25 °C to °F",
        "1 kWh to MJ",
        "sqrt(9 m^2)",
        "sin(90 deg)",
        "#hbar * #c to eV nm",
        "#k_B * 300 K to eV",
        "phi * unit(m)",
    ] {
        assert!(
            inputs.iter().any(|input| input.contains(needle)),
            "examples catalog missing units coverage for `{needle}`"
        );
    }
    let search = filter_examples("units", None);
    assert!(
        search.len() >= 12,
        "units search should find the curated units examples, found {}",
        search.len()
    );
    let conversion_search = filter_examples("units conversion", None);
    assert!(
        conversion_search
            .iter()
            .any(|entry| entry.id == "unit-length-ft"),
        "unit conversion search should find unit-length-ft"
    );
}
