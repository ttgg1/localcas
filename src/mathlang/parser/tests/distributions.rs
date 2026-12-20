use super::*;
use crate::mathlang::ast::{Calculation, Expr};
use crate::mathlang::diagnostics::Span;
use crate::mathlang::names::{is_reserved_constant_name, FRIENDLY_FUNCTIONS};

const DISTRIBUTION_CALLS: &[(&str, &str, usize)] = &[
    ("normal", "normal(mu, sigma, x)", 3),
    ("gaussian", "gaussian(mu, sigma, x)", 3),
    ("normal_cdf", "normal_cdf(mu, sigma, x)", 3),
    ("normal_mean", "normal_mean(mu, sigma)", 2),
    ("normal_variance", "normal_variance(mu, sigma)", 2),
    ("normal_stddev", "normal_stddev(mu, sigma)", 2),
    ("binomial", "binomial(n, p, k)", 3),
    ("binomial_cdf", "binomial_cdf(n, p, k)", 3),
    ("binomial_mean", "binomial_mean(n, p)", 2),
    ("binomial_variance", "binomial_variance(n, p)", 2),
    ("binomial_stddev", "binomial_stddev(n, p)", 2),
    ("poisson", "poisson(lambda, k)", 2),
    ("poisson_cdf", "poisson_cdf(lambda, k)", 2),
    ("poisson_mean", "poisson_mean(lambda)", 1),
    ("poisson_variance", "poisson_variance(lambda)", 1),
    ("poisson_stddev", "poisson_stddev(lambda)", 1),
    ("exponential", "exponential(lambda, x)", 2),
    ("exponential_cdf", "exponential_cdf(lambda, x)", 2),
    ("exponential_mean", "exponential_mean(lambda)", 1),
    ("exponential_variance", "exponential_variance(lambda)", 1),
    ("exponential_stddev", "exponential_stddev(lambda)", 1),
    ("uniform", "uniform(a, b, x)", 3),
    ("uniform_cdf", "uniform_cdf(a, b, x)", 3),
    ("uniform_mean", "uniform_mean(a, b)", 2),
    ("uniform_variance", "uniform_variance(a, b)", 2),
    ("uniform_stddev", "uniform_stddev(a, b)", 2),
    ("geometric", "geometric(p, k)", 2),
    ("geometric_cdf", "geometric_cdf(p, k)", 2),
    ("geometric_mean", "geometric_mean(p)", 1),
    ("geometric_variance", "geometric_variance(p)", 1),
    ("geometric_stddev", "geometric_stddev(p)", 1),
];

#[test]
fn parses_distribution_family_calls_with_aliases_whitespace_greek_and_lambda() {
    for (name, _, arity) in DISTRIBUTION_CALLS {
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

    // Whitespace is ignored inside distribution calls.
    let spaced = "normal ( 0 , sigma , x )";
    assert!(matches!(
        expr(spaced),
        Expr::Call { ref name, ref args, span }
            if name == "normal" && args.len() == 3 && span == Span::new(0, spaced.len())
    ));

    // gaussian is a PDF alias for normal; binomial is the 3-arg PMF while
    // binom/choose stay 2-arg coefficients.
    assert!(matches!(
        expr("gaussian(0, sigma, 0)"),
        Expr::Call { ref name, ref args, .. } if name == "gaussian" && args.len() == 3
    ));
    assert!(matches!(
        expr("binomial(10, 1/2, 5)"),
        Expr::Call { ref name, ref args, .. } if name == "binomial" && args.len() == 3
    ));
    for name in ["binom", "choose"] {
        let input = format!("{name}(n, k)");
        assert!(matches!(
            expr(&input),
            Expr::Call { name: ref parsed, ref args, .. }
                if parsed == name && args.len() == 2
        ));
    }

    // Greek letters normalize to their ASCII identifiers; Greek lambda (λ)
    // becomes the symbolic identifier `lambda`.
    assert!(matches!(
        expr("normal(μ, σ, x)"),
        Expr::Call { ref name, ref args, .. }
            if name == "normal"
                && matches!(&args[0], Expr::Ident { name, .. } if name == "mu")
                && matches!(&args[1], Expr::Ident { name, .. } if name == "sigma")
                && args.len() == 3
    ));
    for input in ["poisson(lambda, k)", "poisson(λ, k)"] {
        assert!(
            matches!(
                expr(input),
                Expr::Call { ref name, ref args, .. }
                    if name == "poisson"
                        && matches!(&args[0], Expr::Ident { name, .. } if name == "lambda")
                        && matches!(&args[1], Expr::Ident { name, .. } if name == "k")
            ),
            "{input}"
        );
    }
    assert!(matches!(
        expr("exponential(λ, x)"),
        Expr::Call { ref name, ref args, .. }
            if name == "exponential"
                && matches!(&args[0], Expr::Ident { name, .. } if name == "lambda")
    ));

    let variables = expression_free_variables(&expr("normal(mu, sigma, x)"));
    assert_eq!(
        variables,
        vec![
            ("mu".to_string(), Span::new(7, 9)),
            ("sigma".to_string(), Span::new(11, 16)),
            ("x".to_string(), Span::new(18, 19)),
        ]
    );
    let variables = expression_free_variables(&expr("poisson(λ, k)"));
    assert_eq!(
        variables,
        vec![
            ("k".to_string(), Span::new(12, 13)),
            ("lambda".to_string(), Span::new(8, 10)),
        ]
    );

    let Calculation::Assignment { name, .. } = parse("rate = poisson(2, 3)").unwrap() else {
        panic!("expected assignment");
    };
    assert_eq!(name, "rate");
}

#[test]
fn rejects_distribution_arities_with_positioned_diagnostics_and_binomial_hint() {
    for (name, signature, arity) in DISTRIBUTION_CALLS {
        if *arity > 0 {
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
            let expected_count = match *arity {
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
        }

        let args = (1..=arity + 1)
            .map(|index| index.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let input = format!("{name}({args})");
        let extra = args.split(", ").last().unwrap();
        let extra_start = input.rfind(extra).unwrap();
        let span = Span::new(extra_start, extra_start + extra.len());
        let expected_count = match *arity {
            1 => "1 argument",
            2 => "2 arguments",
            3 => "3 arguments",
            other => panic!("unexpected arity {other}"),
        };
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

    // Wrong-arity `binomial` points users to the 2-arg coefficient helpers.
    for (input, span, message) in [
        (
            "binomial(2)",
            Span::new(10, 11),
            "`binomial` expects 3 arguments, found 1",
        ),
        (
            "binomial(10, 1/2)",
            Span::new(16, 17),
            "`binomial` expects 3 arguments, found 2",
        ),
        (
            "binomial(10, 1/2, 5, 6)",
            Span::new(21, 22),
            "too many arguments to `binomial`: expects 3 arguments, found 4",
        ),
    ] {
        let (actual_span, actual_message, hint) = parse_error(input);
        assert_eq!(actual_span, span, "{input}");
        assert_eq!(actual_message, message, "{input}");
        let hint = hint.unwrap_or_else(|| panic!("{input}: expected hint"));
        assert!(hint.contains("binom(n, k)"), "{input}: {hint}");
        assert!(hint.contains("choose(n, k)"), "{input}: {hint}");
        assert!(hint.contains("binomial(n, p, k)"), "{input}: {hint}");
    }
}

#[test]
fn rejects_distribution_non_scalar_arguments_with_positioned_diagnostics() {
    for (name, signature, arity) in DISTRIBUTION_CALLS {
        let rest = ", 1".repeat(arity - 1);
        let input = format!("{name}([1, 2]{rest})");
        let start = name.len() + 1;
        assert_error(
            &input,
            Span::new(start, start + 6),
            &format!("`{name}` expects scalar arguments, but argument 1 is a vector"),
            Some(&format!("write `{signature}` with scalar arguments")),
        );

        let matrix_input = format!("{name}([[1, 2], [3, 4]]{rest})");
        let matrix = "[[1, 2], [3, 4]]";
        let matrix_start = name.len() + 1;
        assert_error(
            &matrix_input,
            Span::new(matrix_start, matrix_start + matrix.len()),
            &format!("`{name}` expects scalar arguments, but argument 1 is a matrix"),
            Some(&format!("write `{signature}` with scalar arguments")),
        );
    }

    // Non-final arguments are validated with their own positions.
    assert_error(
        "geometric(1/2, [1, 2])",
        Span::new(15, 21),
        "`geometric` expects scalar arguments, but argument 2 is a vector",
        Some("write `geometric(p, k)` with scalar arguments"),
    );
    let equation = Expr::Equation {
        lhs: Box::new(Expr::Ident {
            name: "x".into(),
            span: Span::new(0, 1),
        }),
        rhs: Box::new(Expr::Number {
            value: "1".into(),
            span: Span::new(2, 3),
        }),
        span: Span::new(0, 3),
    };
    let diagnostic =
        scalar_argument_diagnostic("normal", 2, &equation, "normal(mu, sigma, x)").unwrap();
    assert!(diagnostic.message.contains("argument 3 is an equation"));
}

#[test]
fn reserves_all_distribution_names_and_keeps_aliases_bounded() {
    let distribution_names: Vec<&str> = DISTRIBUTION_CALLS
        .iter()
        .map(|(name, _, _)| *name)
        .collect();
    for name in &distribution_names {
        assert!(
            FRIENDLY_FUNCTIONS.contains(name),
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
            "`{name}` should not be a friendly function in v1"
        );
    }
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
    }
    assert!(!is_reserved_constant_name("gaussian_cdf"));
}
