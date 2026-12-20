use super::*;
use crate::mathlang::ast::{Calculation, Expr};
use crate::mathlang::diagnostics::Span;
use crate::mathlang::names::{is_reserved_constant_name, FRIENDLY_FUNCTIONS};

const STAT_CALLS: &[(&str, &str, usize)] = &[
    ("mean", "mean(v)", 1),
    ("variance", "variance(v)", 1),
    ("stddev", "stddev(v)", 1),
];

const STATMECH_SCALAR_CALLS: &[(&str, &str, usize)] = &[
    ("boltzmann", "boltzmann(E, T)", 2),
    ("fermi_dirac", "fermi_dirac(E, mu, T)", 3),
    ("bose_einstein", "bose_einstein(E, mu, T)", 3),
    ("maxwell_boltzmann", "maxwell_boltzmann(m, T, v)", 3),
];

#[test]
fn parses_statistics_and_statmech_calls_with_whitespace_greek_and_symbolic_constants() {
    for (name, _, _) in STAT_CALLS {
        let input = format!("{name}([1, 2, 3])");
        match expr(&input) {
            Expr::Call {
                name: parsed,
                args,
                span,
            } => {
                assert_eq!(parsed, *name, "{input}");
                assert_eq!(args.len(), 1, "{input}");
                assert!(matches!(args[0], Expr::Vector { .. }), "{input}");
                assert_eq!(span, Span::new(0, input.len()), "{input}");
            }
            other => panic!("{input}: expected call, got {other:?}"),
        }
    }

    for (name, _, arity) in STATMECH_SCALAR_CALLS {
        let args = (1..=*arity)
            .map(|index| index.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let input = format!("{name}({args})");
        match expr(&input) {
            Expr::Call {
                name: parsed,
                args,
                span,
            } => {
                assert_eq!(parsed, *name, "{input}");
                assert_eq!(args.len(), *arity, "{input}");
                assert_eq!(span, Span::new(0, input.len()), "{input}");
            }
            other => panic!("{input}: expected call, got {other:?}"),
        }
    }

    let partition_input = "partition([[0, 1], [1, 3]], T)";
    match expr(partition_input) {
        Expr::Call { name, args, span } => {
            assert_eq!(name, "partition");
            assert_eq!(args.len(), 2);
            assert!(matches!(args[0], Expr::Matrix { .. }));
            assert_eq!(span, Span::new(0, partition_input.len()));
        }
        other => panic!("expected partition call, got {other:?}"),
    }

    for input in [
        "mean ( [ 1 , 2 , 3 ] )",
        "variance ( [ x , y ] )",
        "stddev ( [ 1 , 2 ] )",
    ] {
        assert!(
            matches!(expr(input), Expr::Call { ref name, ref args, span }
                if args.len() == 1 && span == Span::new(0, input.len())
                    && matches!(name.as_str(), "mean" | "variance" | "stddev")),
            "{input}"
        );
    }
    for input in [
        "boltzmann ( E , T )",
        "fermi_dirac ( 0 , 0 , T )",
        "bose_einstein ( E , mu , T )",
        "maxwell_boltzmann ( m , T , v )",
        "partition ( [ [ 0 , 1 ] , [ 1 , 3 ] ] , T )",
    ] {
        assert!(
            matches!(expr(input), Expr::Call { ref args, span, .. }
                if !args.is_empty() && span == Span::new(0, input.len())),
            "{input}"
        );
    }

    // Greek letters normalize to ASCII identifiers.
    assert!(matches!(
        expr("boltzmann(ε, τ)"),
        Expr::Call { ref name, ref args, .. }
            if name == "boltzmann"
                && matches!(&args[0], Expr::Ident { name, .. } if name == "epsilon")
                && matches!(&args[1], Expr::Ident { name, .. } if name == "tau")
    ));
    assert!(matches!(
        expr("fermi_dirac(E, μ, T)"),
        Expr::Call { ref name, ref args, .. }
            if name == "fermi_dirac"
                && matches!(&args[1], Expr::Ident { name, .. } if name == "mu")
    ));
    assert!(matches!(
        expr("bose_einstein(ε, μ, τ)"),
        Expr::Call { ref name, ref args, .. }
            if name == "bose_einstein"
                && matches!(&args[0], Expr::Ident { name, .. } if name == "epsilon")
                && matches!(&args[1], Expr::Ident { name, .. } if name == "mu")
                && matches!(&args[2], Expr::Ident { name, .. } if name == "tau")
    ));
    assert!(matches!(
        expr("maxwell_boltzmann(μ, T, v)"),
        Expr::Call { ref name, ref args, .. }
            if name == "maxwell_boltzmann"
                && matches!(&args[0], Expr::Ident { name, .. } if name == "mu")
    ));
    assert!(matches!(
        expr("partition([[0, 1], [φ, 2]], τ)"),
        Expr::Call { ref name, ref args, .. }
            if name == "partition"
                && matches!(&args[0], Expr::Matrix { .. })
                && matches!(&args[1], Expr::Ident { name, .. } if name == "tau")
    ));

    // Free variables include normalized Greek names; symbolic constants stay
    // ordinary free variables and are allowed in stats/statmech arguments.
    let variables = expression_free_variables(&expr("boltzmann(ε, τ)"));
    assert_eq!(
        variables,
        vec![
            ("epsilon".to_string(), Span::new(10, 12)),
            ("tau".to_string(), Span::new(14, 16)),
        ]
    );
    assert!(parse("phi = const").is_ok());
    for input in [
        "mean([phi, 2*phi])",
        "variance([phi, 1])",
        "stddev([phi, 1])",
        "boltzmann(E, phi)",
        "fermi_dirac(E, mu, phi)",
        "bose_einstein(E, mu, phi)",
        "maxwell_boltzmann(phi, T, v)",
        "partition([[0, 1], [phi, 2]], T)",
        "partition([[0, 1], [1, 2]], phi)",
    ] {
        assert!(parse(input).is_ok(), "{input} should parse");
    }
}

#[test]
fn rejects_statistics_and_statmech_arities_with_positioned_diagnostics() {
    let calls: Vec<(&str, &str, usize)> = STAT_CALLS
        .iter()
        .chain(STATMECH_SCALAR_CALLS.iter())
        .copied()
        .chain(std::iter::once(("partition", "partition(levels, T)", 2)))
        .collect();
    for (name, signature, arity) in calls {
        let missing = arity - 1;
        let input = if missing == 0 {
            format!("{name}()")
        } else {
            let args = (1..=missing)
                .map(|index| index.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            format!("{name}({args})")
        };
        let span = Span::new(input.len() - 1, input.len());
        let expected_count = match arity {
            1 => "1 argument",
            2 => "2 arguments",
            3 => "3 arguments",
            other => panic!("unexpected arity {other}"),
        };
        assert_error(
            &input,
            span,
            &format!("`{name}` expects {expected_count}, found {missing}"),
            Some(&format!("write `{signature}`")),
        );

        let args = (1..=arity + 1)
            .map(|index| index.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let input = format!("{name}({args})");
        let extra = args.split(", ").last().unwrap();
        let extra_start = input.rfind(extra).unwrap();
        let span = Span::new(extra_start, extra_start + extra.len());
        assert_error(
            &input,
            span,
            &format!(
                "too many arguments to `{name}`: expects {expected_count}, found {}",
                arity + 1
            ),
            Some(&format!("write `{signature}`")),
        );
    }
}

#[test]
fn rejects_statmech_non_scalar_arguments_with_positioned_diagnostics() {
    for (name, signature, arity) in STATMECH_SCALAR_CALLS {
        for index in 0..*arity {
            let mut args: Vec<String> = (1..=*arity).map(|i| i.to_string()).collect();
            args[index] = "[1, 2]".to_string();
            let input = format!("{name}({})", args.join(", "));
            let start = input.find("[1, 2]").unwrap();
            assert_error(
                &input,
                Span::new(start, start + 6),
                &format!(
                    "`{name}` expects scalar arguments, but argument {} is a vector",
                    index + 1
                ),
                Some(&format!("write `{signature}` with scalar arguments")),
            );
        }
        let rest = ", 1".repeat(arity - 1);
        let input = format!("{name}([[1, 2], [3, 4]]{rest})");
        let matrix = "[[1, 2], [3, 4]]";
        let start = name.len() + 1;
        assert_error(
            &input,
            Span::new(start, start + matrix.len()),
            &format!("`{name}` expects scalar arguments, but argument 1 is a matrix"),
            Some(&format!("write `{signature}` with scalar arguments")),
        );
    }

    // Statistics list calls deliberately defer argument kind validation to the
    // worker; matrices/scalars still parse as single-argument calls.
    for input in ["mean([[1, 2], [3, 4]])", "variance(5)", "stddev([1, 2])"] {
        assert!(matches!(expr(input), Expr::Call { .. }), "{input}");
    }
}

#[test]
fn partition_validates_levels_matrix_and_temperature_with_positioned_diagnostics() {
    // Levels must be a bracket matrix literal, not a vector or scalar/name.
    assert_error(
        "partition(5, T)",
        Span::new(10, 11),
        "`partition` expects levels as a bracket matrix literal `[[E_i, g_i], ...]`, but argument 1 is not a bracket matrix literal",
        Some("write levels as `[energy, degeneracy]` rows"),
    );
    assert_error(
        "partition(levels, T)",
        Span::new(10, 16),
        "`partition` expects levels as a bracket matrix literal `[[E_i, g_i], ...]`, but argument 1 is not a bracket matrix literal",
        Some("write levels as `[energy, degeneracy]` rows"),
    );
    assert_error(
        "partition([0, 1], T)",
        Span::new(10, 16),
        "`partition` expects levels as a bracket matrix literal `[[E_i, g_i], ...]`, but argument 1 is a vector",
        Some("write levels as `[energy, degeneracy]` rows"),
    );
    assert_error(
        "partition(2*M, T)",
        Span::new(10, 13),
        "`partition` expects levels as a bracket matrix literal `[[E_i, g_i], ...]`, but argument 1 is not a bracket matrix literal",
        Some("write levels as `[energy, degeneracy]` rows"),
    );

    // Each row must have exactly 2 columns: [energy, degeneracy].
    assert_error(
        "partition([[0, 1, 2]], T)",
        Span::new(12, 19),
        "`partition` expects each levels row `[energy, degeneracy]` to have exactly 2 entries, but row 1 has 3 entries",
        Some("write each row as `[energy, degeneracy]`"),
    );
    assert_error(
        "partition([[0], [1]], T)",
        Span::new(12, 13),
        "`partition` expects each levels row `[energy, degeneracy]` to have exactly 2 entries, but row 1 has 1 entry",
        Some("write each row as `[energy, degeneracy]`"),
    );

    // General matrix shape diagnostics remain positioned for ragged rows.
    let (span, message, _) = parse_error("partition([[0, 1], [1, 3, 5]], T)");
    assert_eq!(span, Span::new(19, 28));
    assert!(
        message.contains("matrix row 2 has 3 entries, but row 1 has 2"),
        "{message}"
    );

    // Empty bracket literal is rejected by the general literal parser.
    let (span, message, _) = parse_error("partition([], T)");
    assert_eq!(span, Span::new(11, 12));
    assert!(
        message.contains("vector literal cannot be empty"),
        "{message}"
    );

    // Temperature must be structurally scalar.
    assert_error(
        "partition([[0, 1], [1, 3]], [1, 2])",
        Span::new(28, 34),
        "`partition` expects scalar arguments, but argument 2 is a vector",
        Some("write `partition(levels, T)` with scalar arguments"),
    );
    assert_error(
        "partition([[0, 1], [1, 3]], [[1, 2], [3, 4]])",
        Span::new(28, 44),
        "`partition` expects scalar arguments, but argument 2 is a matrix",
        Some("write `partition(levels, T)` with scalar arguments"),
    );

    // Valid rows (multiple levels, single level, symbolic entries) parse.
    for input in [
        "partition([[0, 1]], T)",
        "partition([[0, 1], [1, 3]], T)",
        "partition([[0, g0], [E1, g1]], T)",
    ] {
        assert!(
            matches!(expr(input), Expr::Call { ref name, .. } if name == "partition"),
            "{input}"
        );
    }
}

#[test]
fn reserves_all_statmech_names_and_keeps_deferred_helpers_bounded() {
    let names = [
        "mean",
        "variance",
        "stddev",
        "boltzmann",
        "fermi_dirac",
        "bose_einstein",
        "maxwell_boltzmann",
        "partition",
    ];
    for name in names {
        assert!(
            FRIENDLY_FUNCTIONS.contains(&name),
            "`{name}` missing from FRIENDLY_FUNCTIONS"
        );
        assert!(is_reserved_constant_name(name), "`{name}` must be reserved");
        for input in [format!("{name} = 5"), format!("{name} = const")] {
            let err = parse(&input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            assert!(
                err[0].message.contains("built-in or reserved"),
                "{input}: {:?}",
                err[0].message
            );
        }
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
    for helper in [
        "__localcas_stats_mean__",
        "__localcas_stats_variance__",
        "__localcas_stats_stddev__",
        "__localcas_statmech_boltzmann__",
        "__localcas_statmech_fermi_dirac__",
        "__localcas_statmech_bose_einstein__",
        "__localcas_statmech_maxwell_boltzmann__",
        "__localcas_statmech_partition__",
    ] {
        assert!(
            is_reserved_constant_name(helper),
            "`{helper}` must be reserved"
        );
    }

    let Calculation::Assignment { name, .. } = parse("total = mean([1, 2, 3])").unwrap() else {
        panic!("expected assignment");
    };
    assert_eq!(name, "total");
}
