use super::*;

#[test]
fn reserved_vocabulary_is_complete_and_allows_ordinary_names() {
    for name in FRIENDLY_FUNCTIONS
        .iter()
        .chain(FRIENDLY_CONSTANTS)
        .chain(FRIENDLY_COMMANDS)
        .chain(WORKER_TARGETS)
    {
        assert!(is_reserved_constant_name(name), "`{name}` must be reserved");
    }
    assert!(is_reserved_constant_name("const"));
    assert!(is_reserved_constant_name("taylor"));
    assert!(is_reserved_constant_name("__builtins__"));
    assert!(is_reserved_constant_name("__localcas_solve_auto__"));
    assert!(is_reserved_constant_name("__localcas_taylor_auto__"));
    assert!(is_reserved_constant_name("__localcas_solve_one__"));
    assert!(is_reserved_constant_name("__localcas_add__"));
    assert!(is_reserved_constant_name("__localcas_sub__"));
    assert!(is_reserved_constant_name("__localcas_dot__"));
    assert!(is_reserved_constant_name("__localcas_cross__"));
    assert!(is_reserved_constant_name("__localcas_norm__"));
    assert!(is_reserved_constant_name("__localcas_grad__"));
    assert!(is_reserved_constant_name("__localcas_div__"));
    assert!(is_reserved_constant_name("__localcas_curl__"));
    assert!(is_reserved_constant_name("__localcas_laplacian__"));
    assert!(is_reserved_constant_name("__localcas_det__"));
    assert!(is_reserved_constant_name("__localcas_transpose__"));
    assert!(is_reserved_constant_name("__localcas_inverse__"));
    assert!(is_reserved_constant_name("__localcas_rank__"));
    assert!(is_reserved_constant_name("__localcas_trace__"));
    assert!(is_reserved_constant_name("__localcas_rref__"));
    assert!(is_reserved_constant_name("__localcas_eigenvalues__"));
    assert!(is_reserved_constant_name("__localcas_eigenvectors__"));
    assert!(is_reserved_constant_name("__localcas_charpoly__"));
    assert!(is_reserved_constant_name("__localcas_solve_system__"));
    assert!(is_reserved_constant_name("__localcas_solve_one__"));
    assert!(is_reserved_constant_name("__localcas_polar__"));
    assert!(is_reserved_constant_name("__localcas_rect__"));
    for name in [
        "binom",
        "choose",
        "factorial",
        "multinomial",
        "perm",
        "arrangements",
        "falling_factorial",
        "rising_factorial",
        "binomial",
        "__localcas_multinomial__",
        "__localcas_gamma__",
    ] {
        assert!(is_reserved_constant_name(name), "`{name}` must be reserved");
    }
    assert!(
        !is_reserved_constant_name("gamma"),
        "`gamma` must stay usable as an ordinary Greek variable"
    );
    assert!(is_reserved_constant_name("nint"));
    assert!(is_reserved_constant_name("find_root"));
    assert!(is_reserved_constant_name("nsolve"));
    assert!(is_reserved_constant_name("__localcas_nint__"));
    assert!(is_reserved_constant_name("__localcas_find_root__"));
    assert!(is_reserved_constant_name("__localcas_nsolve__"));
    assert!(is_reserved_constant_name("ode"));
    assert!(is_reserved_constant_name("pde"));
    assert!(is_reserved_constant_name("laplace"));
    assert!(is_reserved_constant_name("inverse_laplace"));
    assert!(is_reserved_constant_name("fourier"));
    assert!(is_reserved_constant_name("inverse_fourier"));
    assert!(is_reserved_constant_name("__localcas_laplace__"));
    assert!(is_reserved_constant_name("__localcas_inverse_laplace__"));
    assert!(is_reserved_constant_name("__localcas_fourier__"));
    assert!(is_reserved_constant_name("__localcas_inverse_fourier__"));
    assert!(is_reserved_constant_name("__localcas_pde__"));
    assert!(is_reserved_constant_name("__localcas_pde_u_t__"));
    assert!(is_reserved_constant_name("__localcas_ode__"));
    assert!(is_reserved_constant_name("__localcas_ode_y0__"));
    assert!(is_reserved_constant_name("__localcas_ode_y1__"));
    assert!(is_reserved_constant_name("__localcas_ode_y2__"));
    assert!(is_imaginary_unit_name("i"));
    assert!(is_imaginary_unit_name("I"));
    assert!(is_reserved_constant_name("i"));
    assert!(is_reserved_constant_name("I"));
    assert!(is_reserved_constant_name("unit"));
    assert!(FRIENDLY_FUNCTIONS.contains(&"unit"));
    assert!(is_reserved_constant_name("__localcas_quantity__"));
    assert!(is_reserved_constant_name("__localcas_unit__"));
    assert!(is_reserved_constant_name("__localcas_convert__"));
    assert!(is_reserved_constant_name("steps"));
    assert!(FRIENDLY_FUNCTIONS.contains(&"steps"));
    assert!(is_reserved_constant_name("__localcas_integration_steps__"));
    assert!(
        !is_reserved_constant_name("to"),
        "`to` must stay contextual and usable as a variable name"
    );
    assert!(is_reserved_constant_name("conjugate"));
    assert!(is_reserved_constant_name("conj"));
    assert!(is_reserved_constant_name("real_part"));
    assert!(is_reserved_constant_name("re"));
    assert!(is_reserved_constant_name("imag_part"));
    assert!(is_reserved_constant_name("im"));
    assert!(is_reserved_constant_name("arg"));
    assert!(is_reserved_constant_name("polar"));
    assert!(is_reserved_constant_name("rect"));
    assert!(!is_imaginary_unit_name("j"));
    assert!(!is_reserved_constant_name("j"));
    assert!(is_reserved_constant_name("__localcas_add__"));
    assert!(is_reserved_constant_name("__localcas_sub__"));
    assert!(is_reserved_constant_name("Integer"));
    assert!(is_reserved_constant_name("RealNumber"));
    assert!(is_reserved_constant_name("matrix"));
    assert!(is_reserved_constant_name("SR"));
    assert!(is_reserved_constant_name("vector"));
    assert!(is_reserved_constant_name("dot"));
    assert!(is_reserved_constant_name("cross"));
    assert!(is_reserved_constant_name("norm"));
    assert!(is_reserved_constant_name("grad"));
    assert!(is_reserved_constant_name("div"));
    assert!(is_reserved_constant_name("curl"));
    assert!(is_reserved_constant_name("laplacian"));
    assert!(is_reserved_constant_name("det"));
    assert!(is_reserved_constant_name("transpose"));
    assert!(is_reserved_constant_name("inverse"));
    assert!(is_reserved_constant_name("rank"));
    assert!(is_reserved_constant_name("trace"));
    assert!(is_reserved_constant_name("rref"));
    assert!(is_reserved_constant_name("eigenvalues"));
    assert!(is_reserved_constant_name("eigenvectors"));
    assert!(is_reserved_constant_name("charpoly"));
    assert!(is_reserved_constant_name("__anything"));
    for name in ["phi", "x", "alpha", "_phi", "my_var"] {
        assert!(
            !is_reserved_constant_name(name),
            "`{name}` should be a usable constant name"
        );
    }
}

#[test]
fn worker_friendly_names_stay_within_shared_reserved_vocabulary() {
    let source = crate::sage::interpreter::WORKER_SCRIPT;
    let mut names = Vec::new();
    for marker in [
        "_SCALAR_COMBINATORICS_SAGE_NAMES = (",
        "_FRIENDLY_SAGE_NAMES = frozenset(",
    ] {
        let start = source
            .find(marker)
            .unwrap_or_else(|| panic!("worker must define {marker}"));
        let rest = &source[start..];
        let end = rest
            .find("\n)")
            .unwrap_or_else(|| panic!("worker {marker} must close with `)`"));
        let block = &rest[..end];
        for line in block.lines() {
            let line = line.trim();
            if let Some(name) = line
                .strip_prefix('"')
                .and_then(|line| line.strip_suffix("\","))
            {
                names.push(name);
            }
        }
    }
    assert!(!names.is_empty(), "failed to parse worker friendly names");
    for name in &names {
        assert!(
            is_reserved_constant_name(name),
            "worker friendly name `{name}` is missing from the shared reserved vocabulary"
        );
    }
    for expected in [
        "var",
        "N",
        "diff",
        "integrate",
        "limit",
        "product",
        "sum",
        "solve",
        "plot",
        "pi",
        "oo",
        "vector",
        "matrix",
        "SR",
        "Integer",
        "RealNumber",
        "I",
        "conjugate",
        "real_part",
        "imag_part",
        "arg",
        "binomial",
        "factorial",
        "falling_factorial",
        "rising_factorial",
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
    ] {
        assert!(
            names.contains(&expected),
            "worker friendly names unexpectedly lost `{expected}`"
        );
    }
    assert!(is_reserved_constant_name("__localcas_solve_auto__"));
    assert!(is_reserved_constant_name("__localcas_taylor_auto__"));
    assert!(is_reserved_constant_name("__localcas_solve_one__"));
    assert!(is_reserved_constant_name("__localcas_add__"));
    assert!(is_reserved_constant_name("__localcas_sub__"));
    assert!(is_reserved_constant_name("__localcas_polar__"));
    assert!(is_reserved_constant_name("__localcas_rect__"));
    assert!(is_reserved_constant_name("__localcas_multinomial__"));
    assert!(is_reserved_constant_name("__localcas_gamma__"));
    assert!(!is_reserved_constant_name("gamma"));
    assert!(is_reserved_constant_name("__localcas_ode__"));
    assert!(is_reserved_constant_name("__localcas_ode_y0__"));
    assert!(is_reserved_constant_name("ode"));
    assert!(is_reserved_constant_name("pde"));
    assert!(is_reserved_constant_name("laplace"));
    assert!(is_reserved_constant_name("inverse_laplace"));
    assert!(is_reserved_constant_name("fourier"));
    assert!(is_reserved_constant_name("inverse_fourier"));
    assert!(is_reserved_constant_name("__localcas_laplace__"));
    assert!(is_reserved_constant_name("__localcas_inverse_laplace__"));
    assert!(is_reserved_constant_name("__localcas_fourier__"));
    assert!(is_reserved_constant_name("__localcas_inverse_fourier__"));
    assert!(is_reserved_constant_name("__localcas_integration_steps__"));
    assert!(is_reserved_constant_name("steps"));
    assert!(is_reserved_constant_name("__localcas_pde__"));
    assert_eq!(split_pde_suffix_identifier("u_t"), Some(("u", "t")));
    assert_eq!(split_pde_suffix_identifier("u_txy"), Some(("u", "txy")));
    assert_eq!(split_pde_suffix_identifier("v_0"), None);
    assert_eq!(split_pde_suffix_identifier("x_max"), None);
    assert_eq!(split_pde_suffix_identifier("a_b"), None);
    assert_eq!(split_pde_suffix_identifier("u_x_y"), None);
    assert_eq!(split_pde_suffix_identifier("_t"), None);
    assert_eq!(split_pde_suffix_identifier("u_"), None);
    assert_eq!(pde_marker_name("u", None), "__localcas_pde_u__");
    assert_eq!(pde_marker_name("u", Some("tx")), "__localcas_pde_u_tx__");
}

#[test]
fn distribution_names_reserved_and_aliases_bounded() {
    for name in [
        "normal",
        "gaussian",
        "normal_cdf",
        "normal_mean",
        "normal_variance",
        "normal_stddev",
        "binomial",
        "binomial_cdf",
        "binomial_mean",
        "binomial_variance",
        "binomial_stddev",
        "poisson",
        "poisson_cdf",
        "poisson_mean",
        "poisson_variance",
        "poisson_stddev",
        "exponential",
        "exponential_cdf",
        "exponential_mean",
        "exponential_variance",
        "exponential_stddev",
        "uniform",
        "uniform_cdf",
        "uniform_mean",
        "uniform_variance",
        "uniform_stddev",
        "geometric",
        "geometric_cdf",
        "geometric_mean",
        "geometric_variance",
        "geometric_stddev",
    ] {
        assert!(
            FRIENDLY_FUNCTIONS.contains(&name),
            "`{name}` missing from FRIENDLY_FUNCTIONS"
        );
        assert!(is_reserved_constant_name(name), "`{name}` must be reserved");
    }
    for name in [
        "gaussian_cdf",
        "gaussian_mean",
        "gaussian_variance",
        "gaussian_stddev",
        "sample",
        "rvs",
    ] {
        assert!(
            !FRIENDLY_FUNCTIONS.contains(&name),
            "`{name}` must not be a friendly function in v1"
        );
        assert!(
            !is_reserved_constant_name(name),
            "`{name}` should stay unreserved in v1"
        );
    }
}

#[test]
fn statistics_and_statmech_names_reserved_and_bounded() {
    for name in [
        "mean",
        "variance",
        "stddev",
        "boltzmann",
        "fermi_dirac",
        "bose_einstein",
        "maxwell_boltzmann",
        "partition",
    ] {
        assert!(
            FRIENDLY_FUNCTIONS.contains(&name),
            "`{name}` missing from FRIENDLY_FUNCTIONS"
        );
        assert!(is_reserved_constant_name(name), "`{name}` must be reserved");
    }
    for name in ["maxwell_speed", "mean_energy", "expectation"] {
        assert!(
            !FRIENDLY_FUNCTIONS.contains(&name),
            "`{name}` must not be a friendly function in v1"
        );
        assert!(
            !is_reserved_constant_name(name),
            "`{name}` should stay unreserved in v1"
        );
    }
}

#[test]
fn distribution_worker_helpers_registered_and_bounded() {
    let source = crate::sage::interpreter::WORKER_SCRIPT;
    for helper in [
        "normal",
        "normal_cdf",
        "normal_mean",
        "normal_variance",
        "normal_stddev",
        "binomial",
        "binomial_cdf",
        "binomial_mean",
        "binomial_variance",
        "binomial_stddev",
        "poisson",
        "poisson_cdf",
        "poisson_mean",
        "poisson_variance",
        "poisson_stddev",
        "exponential",
        "exponential_cdf",
        "exponential_mean",
        "exponential_variance",
        "exponential_stddev",
        "uniform",
        "uniform_cdf",
        "uniform_mean",
        "uniform_variance",
        "uniform_stddev",
        "geometric",
        "geometric_cdf",
        "geometric_mean",
        "geometric_variance",
        "geometric_stddev",
    ] {
        let target = format!("__localcas_dist_{helper}__");
        assert!(
            is_reserved_constant_name(&target),
            "`{target}` must be reserved"
        );
        assert!(
            source.contains(&format!("\"{helper}\":")),
            "worker distribution helper registry missing `{helper}`"
        );
    }
    assert!(
        source.contains("\"__localcas_dist_%s__\""),
        "worker must register distribution helpers dynamically"
    );
    assert!(
        !source.contains("\"gaussian\":"),
        "worker must lower gaussian to the normal helper"
    );
}

#[test]
fn statmech_worker_helpers_registered_and_bounded() {
    let source = crate::sage::interpreter::WORKER_SCRIPT;
    for helper in ["mean", "variance", "stddev"] {
        let target = format!("__localcas_stats_{helper}__");
        assert!(
            is_reserved_constant_name(&target),
            "`{target}` must be reserved"
        );
        assert!(
            source.contains(&format!("\"{helper}\":")),
            "worker statistics helper registry missing `{helper}`"
        );
    }
    for helper in [
        "boltzmann",
        "fermi_dirac",
        "bose_einstein",
        "maxwell_boltzmann",
        "partition",
    ] {
        let target = format!("__localcas_statmech_{helper}__");
        assert!(
            is_reserved_constant_name(&target),
            "`{target}` must be reserved"
        );
        assert!(
            source.contains(&format!("\"{helper}\":")),
            "worker statmech helper registry missing `{helper}`"
        );
    }
    assert!(
        source.contains("\"__localcas_stats_%s__\""),
        "worker must register statistics helpers dynamically"
    );
    assert!(
        source.contains("\"__localcas_statmech_%s__\""),
        "worker must register statmech helpers dynamically"
    );
    for name in ["maxwell_speed", "mean_energy", "expectation"] {
        assert!(
            !source.contains(&format!("\"{name}\":")),
            "worker must not register deferred helper `{name}`"
        );
    }
}

#[test]
fn builtin_sage_constants_reserved_and_ordinary_names_preserved() {
    for name in [
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
        "infinity",
    ] {
        assert!(FRIENDLY_CONSTANTS.contains(&name), "{name}");
        assert!(is_reserved_constant_name(name), "{name}");
    }
    for name in [
        "phi",
        "gamma",
        "GoldenRatio",
        "NaN",
        "golden",
        "c",
        "h",
        "G",
        "g",
        "k",
        "R",
        "m_e",
        "m_p",
        "m_n",
        "u",
        "sigma",
        "alpha",
        "eV",
        "Planck",
        "N_A",
        "Wien",
        "Rydberg",
        "Boltzmann",
        "Avogadro",
        "electron_mass",
        "proton_mass",
        "neutron_mass",
        "atomic_mass",
    ] {
        assert!(
            !is_reserved_constant_name(name),
            "`{name}` must stay an ordinary variable name"
        );
    }
    assert!(is_reserved_constant_name("e"));
    assert!(is_reserved_constant_name("pi"));
    assert!(is_reserved_constant_name("inf"));
    assert!(is_reserved_constant_name("oo"));
    assert!(is_reserved_constant_name("i"));
    assert!(is_reserved_constant_name("I"));
}

#[test]
fn physical_constant_alias_table_and_slug_normalization_are_exact() {
    let expected = [
        "c",
        "speed_of_light",
        "mu_0",
        "epsilon_0",
        "h",
        "Planck",
        "hbar",
        "G",
        "gravitational_constant",
        "g",
        "e",
        "elementary_charge",
        "eV",
        "electron_volt",
        "R",
        "gas_constant",
        "alpha",
        "fine_structure",
        "N_A",
        "Avogadro",
        "k",
        "Boltzmann",
        "k_B",
        "sigma",
        "Stefan_Boltzmann",
        "Wien",
        "Rydberg",
        "m_e",
        "electron_mass",
        "m_p",
        "proton_mass",
        "m_n",
        "neutron_mass",
        "u",
        "atomic_mass",
    ];
    assert_eq!(PHYSICAL_CONSTANT_ALIASES, expected);
    let mut seen = std::collections::HashSet::new();
    for name in PHYSICAL_CONSTANT_ALIASES {
        assert!(seen.insert(*name), "duplicate alias {name}");
        assert!(is_physical_constant_alias(name), "{name}");
    }
    for name in ["golden", "phi", "golden_ratio", "NaN", "GoldenRatio", "k_b"] {
        assert!(!is_physical_constant_alias(name), "{name}");
    }
    for name in [
        "electron_mass",
        "speed_of_light_in_vacuum",
        "foo_bar",
        "foo_bar_baz",
        "foo_1",
        "220_lattice_spacing_of_silicon",
        "1_2",
    ] {
        assert!(is_physical_constant_slug(name), "{name}");
    }
    for name in [
        "c", "foo", "_foo", "foo_", "foo__bar", "Foo_bar", "foo_Bar", "foo-bar", "foo bar", "1",
    ] {
        assert!(!is_physical_constant_slug(name), "{name}");
    }
}

#[test]
fn worker_constant_aliases_and_friendly_names_match_rust_vocabulary() {
    let source = crate::sage::interpreter::WORKER_SCRIPT;
    let start = source
        .find("_PHYSICAL_CONSTANT_ALIASES = {")
        .expect("worker must define physical constant alias metadata");
    let rest = &source[start..];
    let end = rest
        .find("\n}")
        .expect("worker alias table must close with `}`");
    let block = &rest[..end];
    let mut aliases = Vec::new();
    for line in block.lines() {
        let line = line.trim();
        if let Some(after_quote) = line.strip_prefix('"') {
            if let Some((name, _)) = after_quote.split_once('"') {
                aliases.push(name.to_string());
            }
        }
    }
    aliases.sort();
    let mut expected: Vec<String> = PHYSICAL_CONSTANT_ALIASES
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    expected.sort();
    assert_eq!(aliases, expected);
    for helper in [
        "_localcas_physical_constant__",
        "_localcas_physical_constant",
        "_localcas_physical_constant_slug",
        "physical_constants",
    ] {
        assert!(source.contains(helper), "worker missing {helper}");
    }
    for name in [
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
    ] {
        assert!(
            source.contains(&format!("\"{name}\",")),
            "worker friendly names missing {name}"
        );
    }
}
