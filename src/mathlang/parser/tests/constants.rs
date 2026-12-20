use super::*;
use crate::mathlang::names;
use crate::mathlang::names::{
    is_physical_constant_alias, is_physical_constant_slug, PHYSICAL_CONSTANT_ALIASES,
};

const SAGE_CONSTANTS: &[&str] = &[
    "golden_ratio",
    "euler_gamma",
    "catalan",
    "log2",
    "khinchin",
    "glaisher",
    "twinprime",
    "mertens",
];

#[test]
fn parses_builtin_sage_symbolic_constants_with_spans() {
    for (input, normalized) in [
        ("pi", "pi"),
        ("π", "pi"),
        ("e", "e"),
        ("golden_ratio", "golden_ratio"),
        ("euler_gamma", "euler_gamma"),
        ("catalan", "catalan"),
        ("log2", "log2"),
        ("khinchin", "khinchin"),
        ("glaisher", "glaisher"),
        ("twinprime", "twinprime"),
        ("mertens", "mertens"),
        ("inf", "inf"),
        ("∞", "inf"),
        ("infinity", "infinity"),
        ("oo", "oo"),
        ("i", "i"),
        ("I", "I"),
    ] {
        let parsed = expr(input);
        assert!(
            matches!(
                &parsed,
                Expr::Ident { name, span }
                    if name == normalized && *span == Span::new(0, input.len())
            ),
            "{input}: {parsed:?}"
        );
    }

    let Expr::Unary {
        op,
        expr: inner,
        span,
    } = expr("-infinity")
    else {
        panic!("expected unary minus");
    };
    assert_eq!(op, UnaryOp::Neg);
    assert_eq!(span, Span::new(0, 9));
    assert!(matches!(
        *inner,
        Expr::Ident { ref name, span } if name == "infinity" && span == Span::new(1, 9)
    ));

    // Ordinary variables and previously supported names keep their meanings.
    for (input, normalized) in [
        ("phi", "phi"),
        ("φ", "phi"),
        ("gamma", "gamma"),
        ("γ", "gamma"),
        ("GoldenRatio", "GoldenRatio"),
        ("NaN", "NaN"),
        ("golden", "golden"),
        ("c", "c"),
        ("h", "h"),
        ("G", "G"),
        ("k", "k"),
        ("R", "R"),
        ("m_e", "m_e"),
    ] {
        assert!(
            matches!(&expr(input), Expr::Ident { name, .. } if name == normalized),
            "{input}: {:?}",
            expr(input)
        );
    }
}

#[test]
fn parses_physical_constant_atoms_arithmetic_and_precedence() {
    for (input, expected_name) in [
        ("#c", "c"),
        ("#speed_of_light", "speed_of_light"),
        ("#mu_0", "mu_0"),
        ("#epsilon_0", "epsilon_0"),
        ("#h", "h"),
        ("#Planck", "Planck"),
        ("#hbar", "hbar"),
        ("#G", "G"),
        ("#gravitational_constant", "gravitational_constant"),
        ("#g", "g"),
        ("#e", "e"),
        ("#elementary_charge", "elementary_charge"),
        ("#eV", "eV"),
        ("#electron_volt", "electron_volt"),
        ("#R", "R"),
        ("#gas_constant", "gas_constant"),
        ("#alpha", "alpha"),
        ("#fine_structure", "fine_structure"),
        ("#N_A", "N_A"),
        ("#Avogadro", "Avogadro"),
        ("#k", "k"),
        ("#Boltzmann", "Boltzmann"),
        ("#k", "k"),
        ("#k_B", "k_B"),
        ("#k_b", "k_b"),
        ("#sigma", "sigma"),
        ("#Stefan_Boltzmann", "Stefan_Boltzmann"),
        ("#Wien", "Wien"),
        ("#Rydberg", "Rydberg"),
        ("#m_e", "m_e"),
        ("#electron_mass", "electron_mass"),
        ("#m_p", "m_p"),
        ("#proton_mass", "proton_mass"),
        ("#m_n", "m_n"),
        ("#neutron_mass", "neutron_mass"),
        ("#u", "u"),
        ("#atomic_mass", "atomic_mass"),
        // Lowercase normalized slugs, including the digit-leading SciPy key.
        ("#speed_of_light_in_vacuum", "speed_of_light_in_vacuum"),
        (
            "#electron_mass_energy_equivalent",
            "electron_mass_energy_equivalent",
        ),
        ("#foo_bar", "foo_bar"),
        ("#foo_bar_baz", "foo_bar_baz"),
        (
            "#220_lattice_spacing_of_silicon",
            "220_lattice_spacing_of_silicon",
        ),
        ("#1_2", "1_2"),
    ] {
        let parsed = expr(input);
        assert_eq!(
            parsed,
            Expr::PhysicalConstant {
                name: expected_name.to_string(),
                span: Span::new(0, input.len()),
            },
            "{input}"
        );
    }

    let Expr::Binary { op, lhs, rhs, span } = expr("2 #hbar") else {
        panic!("expected implicit multiplication");
    };
    assert_eq!(op, BinaryOp::ImplicitMul);
    assert_eq!(span, Span::new(0, 7));
    assert!(matches!(
        *lhs,
        Expr::Number { ref value, span } if value == "2" && span == Span::new(0, 1)
    ));
    assert!(matches!(
        *rhs,
        Expr::PhysicalConstant { ref name, span }
            if name == "hbar" && span == Span::new(2, 7)
    ));

    assert!(matches!(
        expr("x #c"),
        Expr::Binary {
            op: BinaryOp::ImplicitMul,
            ..
        }
    ));
    assert!(matches!(
        expr("#hbar * #c"),
        Expr::Binary {
            op: BinaryOp::Mul,
            ..
        }
    ));
    assert!(matches!(
        expr("#c^2"),
        Expr::Binary {
            op: BinaryOp::Pow,
            lhs,
            ..
        } if matches!(*lhs, Expr::PhysicalConstant { ref name, .. } if name == "c")
    ));
    assert!(matches!(
        expr("#e / #m_e"),
        Expr::Binary {
            op: BinaryOp::Div,
            lhs,
            rhs,
            ..
        } if matches!(*lhs, Expr::PhysicalConstant { ref name, .. } if name == "e")
            && matches!(*rhs, Expr::PhysicalConstant { ref name, .. } if name == "m_e")
    ));
    assert!(matches!(
        expr("(#c + #h)^2"),
        Expr::Binary {
            op: BinaryOp::Pow,
            lhs,
            ..
        } if matches!(*lhs, Expr::Binary { op: BinaryOp::Add, .. })
    ));
    assert!(matches!(
        expr("-#c"),
        Expr::Unary {
            op: UnaryOp::Neg,
            expr,
            ..
        } if matches!(*expr, Expr::PhysicalConstant { ref name, .. } if name == "c")
    ));
    assert!(matches!(
        expr("approx(#c, 12)"),
        Expr::Call { ref name, ref args, .. }
            if name == "approx" && args.len() == 2
    ));
    assert!(matches!(
        expr("#c * i"),
        Expr::Binary {
            op: BinaryOp::Mul,
            rhs,
            ..
        } if matches!(*rhs, Expr::Ident { ref name, .. } if name == "i")
    ));
    assert!(matches!(
        expr("lim x->#c x"),
        Expr::Limit { target, .. }
            if matches!(*target, Expr::PhysicalConstant { ref name, .. } if name == "c")
    ));
    assert!(matches!(
        expr("int 0..#c x dx"),
        Expr::Integral { upper: Some(upper), .. }
            if matches!(*upper, Expr::PhysicalConstant { ref name, .. } if name == "c")
    ));
}

#[test]
fn builtin_and_physical_constants_are_not_free_variables() {
    let vars = expression_free_variables(&expr("golden_ratio*x + #c + infinity + gamma"));
    let names: Vec<&str> = vars.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, vec!["gamma", "x"]);
}

#[test]
fn rejects_malformed_physical_constant_forms_with_positioned_diagnostics() {
    assert_error(
        "#",
        Span::new(0, 1),
        "`#` must be immediately followed by a physical constant name, e.g. `#c`",
        Some("#c"),
    );
    assert_error(
        "##",
        Span::new(0, 2),
        "malformed physical constant: `#` must be followed by a name, not another `#`",
        Some("single `#`"),
    );
    assert_error(
        "##c",
        Span::new(0, 2),
        "malformed physical constant: `#` must be followed by a name, not another `#`",
        Some("single `#`"),
    );
    assert_error(
        "# c",
        Span::new(0, 3),
        "`#` must be immediately followed by a physical constant name with no whitespace",
        Some("remove the space"),
    );
    assert_error(
        "#\tc",
        Span::new(0, 3),
        "`#` must be immediately followed by a physical constant name with no whitespace",
        Some("remove the space"),
    );
    assert_error(
        "#1",
        Span::new(0, 2),
        "malformed physical constant: expected an ASCII name immediately after `#`, found `1`",
        Some("#c"),
    );
    assert_error(
        "#+",
        Span::new(0, 2),
        "malformed physical constant: expected an ASCII name immediately after `#`, found `+`",
        Some("#c"),
    );
    assert_error(
        "#π",
        Span::new(0, 3),
        "physical constant names must be ASCII; found `π`",
        Some("ASCII"),
    );
    assert_error(
        "#α",
        Span::new(0, 3),
        "physical constant names must be ASCII; found `α`",
        Some("ASCII"),
    );
    assert_error(
        "#i",
        Span::new(0, 2),
        "`#i` is not a physical constant; use bare `i` for the imaginary unit",
        Some("write `i` without `#`"),
    );
    assert_error(
        "#I",
        Span::new(0, 2),
        "`#I` is not a physical constant; use bare `I` for the imaginary unit",
        Some("write `I` without `#`"),
    );
    for (input, name) in [
        ("#foo", "foo"),
        ("#golden", "golden"),
        ("#GoldenRatio", "GoldenRatio"),
        ("#NaN", "NaN"),
        ("#phi", "phi"),
    ] {
        let (span, message, hint) = parse_error(input);
        assert_eq!(span, Span::new(0, input.len()), "{input}");
        assert_eq!(
            message,
            format!("unknown physical constant name `#{name}`"),
            "{input}"
        );
        let hint = hint.unwrap_or_else(|| panic!("{input}: expected hint"));
        assert!(
            hint.to_lowercase().contains("case-sensitive") && hint.contains("#c"),
            "{input}: {hint:?}"
        );
    }
    for input in [
        "#foo__bar",
        "#foo_",
        "#_foo",
        "#C_1",
        "#k_B_extra_Upper",
        "#1.5_2",
    ] {
        let (span, message, hint) = parse_error(input);
        assert_eq!(span.start, 0, "{input}");
        assert!(
            message.contains("malformed physical constant") || message.contains("found"),
            "{input}: {message:?}"
        );
        assert!(hint.is_some(), "{input}");
    }
    assert_error(
        "#foo__bar",
        Span::new(0, 9),
        "malformed physical constant name `#foo__bar`; slugs use lowercase ASCII letters, digits, and single underscores",
        Some("#electron_mass"),
    );
    assert_error(
        "#foo_",
        Span::new(0, 5),
        "malformed physical constant name `#foo_`; slugs use lowercase ASCII letters, digits, and single underscores",
        Some("#electron_mass"),
    );
}

#[test]
fn rejects_physical_constant_assignment_and_const_targets() {
    for (input, message, hint) in [
        (
            "#c = 5",
            "physical constant expression `#c` cannot be used as an assignment target",
            "assign to a plain variable name",
        ),
        (
            "#m_e = x",
            "physical constant expression `#m_e` cannot be used as an assignment target",
            "assign to a plain variable name",
        ),
        (
            "#c = const",
            "physical constant expression `#c` cannot be declared as a constant",
            "choose another constant name",
        ),
        (
            "#Planck = const",
            "physical constant expression `#Planck` cannot be declared as a constant",
            "choose another constant name",
        ),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}");
        let name_len = input.find(" =").expect("target followed by =");
        assert_eq!(err[0].span, Span::new(0, name_len), "{input}: {err:?}");
        assert_eq!(err[0].message, message, "{input}");
        let actual_hint = err[0]
            .hint
            .as_deref()
            .unwrap_or_else(|| panic!("{input}: expected hint"));
        assert!(actual_hint.contains(hint), "{input}: {actual_hint:?}");
    }
}

#[test]
fn rejects_builtin_constants_in_all_assignment_const_and_binder_positions() {
    // Assignment and `name = const` targets use the shared reserved vocabulary.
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
        "inf",
        "oo",
        "pi",
        "e",
        "i",
        "I",
    ] {
        for kind in ["assignment", "constant"] {
            let input = if kind == "assignment" {
                format!("{name} = 5")
            } else {
                format!("{name} = const")
            };
            let err = parse(&input).unwrap_err();
            assert_eq!(err.len(), 1, "{input}");
            if matches!(name, "i" | "I") {
                assert!(
                    err[0].message.contains("imaginary unit"),
                    "{input}: {:?}",
                    err[0].message
                );
            } else {
                assert!(
                    err[0].message.contains("built-in or reserved")
                        && err[0].message.contains(kind),
                    "{input}: {:?}",
                    err[0]
                );
            }
            assert!(err[0].span.start == 0, "{input}: {:?}", err[0]);
        }
    }

    for (input, role) in [
        ("plot(x, golden_ratio=0..1)", "a plot variable"),
        ("lim golden_ratio->0 x", "a limit variable"),
        ("sum n, golden_ratio=1..2", "a summation variable"),
        ("prod n, golden_ratio=1..2", "a product variable"),
        (
            "taylor(sin(x), golden_ratio=0)",
            "a taylor expansion variable",
        ),
        ("int x dx, golden_ratio=0..1", "an integration variable"),
        ("d/de x", "a derivative variable"),
        ("int x de", "an integration variable"),
        ("solve(x = 1, golden_ratio)", "a solve variable"),
        ("solve([x = 1], [golden_ratio])", "a solve variable"),
        (
            "nint(x, golden_ratio=0..1)",
            "a numerical integration variable",
        ),
        (
            "find_root(x^2 = 4, golden_ratio=0..3)",
            "a root-finding variable",
        ),
        ("nsolve(x = 1, golden_ratio=1)", "an nsolve variable"),
        (
            "ode(y' = k*y, golden_ratio, x)",
            "an ODE dependent variable",
        ),
        (
            "ode(y' = k*y, y, golden_ratio)",
            "an ODE independent variable",
        ),
        (
            "laplace(x, golden_ratio, s)",
            "the `laplace` source variable",
        ),
        (
            "fourier(x, t, golden_ratio)",
            "the `fourier` target variable",
        ),
        ("catalan_t == 0", "a PDE dependent variable"),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}: {err:?}");
        assert!(
            err[0].message.contains("built-in or reserved") && err[0].message.contains(role),
            "{input}: {:?}",
            err[0]
        );
        assert!(err[0].span.end > err[0].span.start, "{input}");
    }

    // i/I keep their specialized imaginary-unit diagnostics in these binders.
    for input in ["plot(x, i=0..1)", "taylor(sin(x), I=0)", "int x dx, i=0..1"] {
        let err = parse(input).unwrap_err();
        assert!(
            err[0].message.contains("imaginary unit"),
            "{input}: {:?}",
            err[0]
        );
    }
}

#[test]
fn rejects_physical_constants_in_binder_and_solve_positions() {
    for (input, role) in [
        ("plot(x, #c=0..1)", "a plot variable"),
        ("lim #c->0 x", "a limit variable"),
        ("sum n, #c=1..2", "a summation variable"),
        ("prod n, #c=1..2", "a product variable"),
        ("taylor(sin(x), #c=0)", "a taylor expansion variable"),
        ("int x dx, #c=0..1", "an integration variable"),
        ("d/#c x", "a derivative variable"),
        ("solve(x = 1, #c)", "a solve variable"),
        ("solve([x = 1], [#c])", "a solve variable"),
        ("nint(x, #c=0..1)", "a numerical integration variable"),
        ("find_root(x^2 = 4, #c=0..3)", "a root-finding variable"),
        ("nsolve(x = 1, #c=1)", "an nsolve variable"),
        ("ode(y' = k*y, #c, x)", "an ODE dependent variable"),
        ("ode(y' = k*y, y, #c)", "an ODE independent variable"),
        ("laplace(x, #c, s)", "the `laplace` source variable"),
        ("fourier(x, t, #c)", "the `fourier` target variable"),
    ] {
        let err = parse(input).unwrap_err();
        assert_eq!(err.len(), 1, "{input}: {err:?}");
        assert!(
            err[0].message.contains("physical constant expression `#c`")
                && err[0].message.contains(role),
            "{input}: {:?}",
            err[0]
        );
        assert!(err[0].span.end > err[0].span.start, "{input}");
    }
}

#[test]
fn phi_and_gamma_remain_ordinary_variables_alongside_builtin_constants() {
    for input in ["phi = const", "φ = const", "gamma = const", "γ = const"] {
        assert!(
            matches!(
                parse(input).unwrap(),
                Calculation::ConstantDeclaration { .. }
            ),
            "{input}"
        );
    }
    for (input, name, sage_name) in [
        ("phi = 2", "phi", "2"),
        ("γ = 2", "gamma", "2"),
        ("golden = 3", "golden", "3"),
        ("NaN = 4", "NaN", "4"),
    ] {
        let Calculation::Assignment {
            name: actual,
            value,
            ..
        } = parse(input).unwrap()
        else {
            panic!("{input}: expected assignment");
        };
        assert_eq!(actual, name, "{input}");
        assert_eq!(
            value,
            Expr::Number {
                value: sage_name.into(),
                span: Span::new(input.find('=').unwrap() + 2, input.len())
            },
            "{input}"
        );
    }

    let parsed = expr("phi + golden_ratio");
    assert!(matches!(
        parsed,
        Expr::Binary {
            op: BinaryOp::Add,
            lhs,
            rhs,
            ..
        } if matches!(*lhs, Expr::Ident { ref name, .. } if name == "phi")
            && matches!(*rhs, Expr::Ident { ref name, .. } if name == "golden_ratio")
    ));
    assert!(parse("d/dx (phi x^2)").is_ok());
    assert!(parse("golden_ratio = const").is_err());
    assert!(parse("phi = golden_ratio").is_ok());
}

#[test]
fn raw_sage_input_with_hash_is_untouched() {
    let parsed = parse("sage: #c").unwrap();
    assert!(matches!(
        parsed,
        Calculation::RawSage { ref code, span } if code == "#c" && span == Span::new(0, 8)
    ));
    let parsed = parse("sage: golden_ratio + scipy.constants.c").unwrap();
    assert!(matches!(
        parsed,
        Calculation::RawSage { ref code, .. }
            if code == "golden_ratio + scipy.constants.c"
    ));
}

#[test]
fn physical_constant_alias_and_slug_vocabulary_matches_parser_acceptance() {
    for name in [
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
    ] {
        assert!(PHYSICAL_CONSTANT_ALIASES.contains(&name), "missing {name}");
        assert!(is_physical_constant_alias(name), "{name}");
        assert!(parse(&format!("#{name}")).is_ok(), "#{name}");
    }
    for name in [
        "golden",
        "phi",
        "golden_ratio",
        "NaN",
        "GoldenRatio",
        "c_",
        "C",
    ] {
        assert!(!is_physical_constant_alias(name), "{name}");
    }
    for name in [
        "speed_of_light_in_vacuum",
        "electron_mass_energy_equivalent",
        "foo_bar",
        "foo_1",
        "220_lattice_spacing_of_silicon",
    ] {
        assert!(is_physical_constant_slug(name), "{name}");
    }
    for name in [
        "c", "foo", "_foo", "foo_", "foo__bar", "Foo_bar", "foo_Bar", "foo-bar", "foo bar",
    ] {
        assert!(!is_physical_constant_slug(name), "{name}");
    }

    // Sanity: parser and names vocabulary agree on every Sage constant.
    for name in SAGE_CONSTANTS {
        assert!(names::is_reserved_constant_name(name), "{name}");
    }
}
