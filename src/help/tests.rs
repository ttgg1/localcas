use super::*;
use std::collections::HashSet;

const REQUIRED_KEYS: &[&str] = &[
    "quick_start",
    "int",
    "derivative",
    "limit",
    "sum",
    "prod",
    "solve",
    "simplify",
    "taylor",
    "inspect",
    "factor",
    "expand",
    "approx",
    "plot",
    "assignment",
    "constants",
    "raw_sage",
    "functions",
    "vectors",
    "matrices",
    "complex",
    "numerics",
    "ode",
    "pde",
    "transforms",
    "combinatorics",
    "distributions",
    "statmech",
    "units",
];

#[test]
fn registry_covers_all_constructs() {
    for key in REQUIRED_KEYS {
        let e = entry(key).unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(e.key, *key);
        assert!(!e.title.is_empty(), "{key} title empty");
        assert!(!e.category.is_empty(), "{key} category empty");
        assert!(!e.summary.is_empty(), "{key} summary empty");
        assert!(!e.sage_equivalent.is_empty(), "{key} sage empty");
        assert!(
            (1..=4).contains(&e.syntax.len()),
            "{key} needs 1-4 syntax forms"
        );
        let max_examples = match *key {
            "int" => 7,
            "functions" | "matrices" | "numerics" | "pde" | "transforms" | "combinatorics" => 8,
            "solve" => 5,
            "vectors" => 9,
            "distributions" | "statmech" | "units" => 12,
            "constants" => 10,
            "quick_start" => 9,
            "complex" => 7,
            "ode" => 6,
            "derivative" | "limit" | "sum" | "prod" | "simplify" | "factor" | "expand"
            | "approx" | "assignment" | "raw_sage" => 4,
            "plot" => 5,
            _ => 3,
        };
        assert!(
            (1..=max_examples).contains(&e.examples.len()),
            "{key} needs 1-{max_examples} examples"
        );
        assert!(e.syntax.iter().all(|s| !s.is_empty()));
        assert!(e.examples.iter().all(|ex| !ex.input.is_empty()));

        for example in e.examples {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!(
                    "{key} example {:?} failed to compile: {diags:?}",
                    example.input
                )
            });
            assert!(
                !compiled.sage_code.trim().is_empty(),
                "{key} example {:?} compiled to empty Sage",
                example.input
            );
        }
    }
    assert!(entry("does_not_exist").is_none());
    assert_eq!(all_entries().len(), REQUIRED_KEYS.len());
    let mut seen = HashSet::new();
    for e in all_entries() {
        assert!(seen.insert(e.key), "duplicate registry key {}", e.key);
    }
    assert_eq!(quick_start().key, "quick_start");
    assert_eq!(entry("quick_start").map(|e| e.key), Some("quick_start"));
    assert_eq!(templates().len(), 10);
    assert_eq!(
        (
            templates()[0].label,
            templates()[0].before,
            templates()[0].after
        ),
        ("∫", "int ", " dx")
    );
}

#[test]
fn quick_start_has_varied_compilable_examples() {
    let entry = entry("quick_start").expect("quick_start help entry");
    assert!(
        entry.examples.len() >= 5,
        "Quick Start needs at least 5 varied examples"
    );
    let inputs: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    for needle in ["2x + 3", "int ", "solve(", "= const", "plot(", "sage:"] {
        assert!(
            inputs.iter().any(|input| input.contains(needle)),
            "Quick Start examples missing `{needle}`: {inputs:?}"
        );
    }
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!(
                "quick_start example {:?} failed to compile: {diags:?}",
                example.input
            )
        });
        assert!(!compiled.sage_code.trim().is_empty());
    }
}

#[test]
fn help_registry_entries_offer_richer_example_sets() {
    for key in [
        "derivative",
        "limit",
        "sum",
        "prod",
        "solve",
        "simplify",
        "factor",
        "expand",
        "approx",
        "plot",
        "assignment",
        "raw_sage",
        "functions",
    ] {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key}"));
        assert!(
            (4..=5).contains(&entry.examples.len()),
            "{key} should have 4-5 examples, has {}",
            entry.examples.len()
        );
    }
    let int = entry("int").expect("int help entry");
    assert!(
        (4..=7).contains(&int.examples.len()),
        "int should have 4-7 examples, has {}",
        int.examples.len()
    );
    let constants = entry("constants").expect("constants entry");
    assert!(
        (4..=10).contains(&constants.examples.len()),
        "constants should have 4-10 examples, has {}",
        constants.examples.len()
    );
}

#[test]
fn templates_match_spec_and_order() {
    let expected = [
        ("∫", "int ", " dx"),
        ("d/dx", "d/dx ", ""),
        ("lim", "lim x->", " "),
        ("Σ", "sum ", ", n=1.."),
        ("solve", "solve(", ", x)"),
        ("simplify", "simplify(", ")"),
        ("factor", "factor(", ")"),
        ("expand", "expand(", ")"),
        ("approx", "approx(", ")"),
        ("plot", "plot(", ", x=-5..5)"),
    ];
    let actual = templates();
    assert_eq!(actual.len(), expected.len());
    for (i, (label, before, after)) in expected.iter().enumerate() {
        let t = &actual[i];
        assert_eq!((t.label, t.before, t.after), (*label, *before, *after));
    }
}

#[test]
fn symbolic_constants_help_entry_context_and_completions() {
    let entry = entry("constants").expect("constants help entry");
    assert_eq!(entry.title, "Constants");
    assert_eq!(entry.category, "Algebra");
    assert_eq!(
        entry.syntax,
        &[
            "<name> = const",
            "<built-in constant>",
            "#<physical_constant>",
            "#<alias> or #<scipy_slug>",
        ]
    );
    assert_eq!(
        entry.sage_equivalent,
        "phi = var('phi'); pi; e; golden_ratio; euler_gamma; infinity = oo; physical constants are resolved from scipy.constants at runtime and shown in result/copy Sage"
    );
    assert!(
        !entry.sage_equivalent.contains("#c =") && !entry.sage_equivalent.trim_start().is_empty(),
        "constants Sage equivalent must not use invalid `#c =` Sage assignment syntax: {}",
        entry.sage_equivalent
    );
    for needle in [
        "golden_ratio",
        "euler_gamma",
        "infinity = oo",
        "scipy.constants",
        "copy Sage",
    ] {
        assert!(
            entry.sage_equivalent.contains(needle),
            "constants Sage equivalent missing {needle:?}: {}",
            entry.sage_equivalent
        );
    }
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "phi = const",
            "d/dx (phi x^2)",
            "int phi x dx",
            "taylor(sin(phi x), x=0, 3)",
            "golden_ratio",
            "approx(golden_ratio, 12)",
            "euler_gamma",
            "#c",
            "#hbar * #c",
            "#e / #m_e",
        ]
    );
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!("constants example {:?} failed: {diags:?}", example.input)
        });
        assert!(!compiled.sage_code.trim().is_empty());
        assert!(compiled.latex.is_some(), "{:?}", example.input);
    }
    let note = entry.note.expect("constants note");
    for needle in [
        "symbolic",
        "Symbolic",
        "built-in",
        "value",
        "phi = const",
        "golden_ratio",
        r"\phi",
        r"\gamma_E",
        "exact",
        "approximate",
        "collision",
        "picker",
        "preferred",
        "fallback",
        "unavailable",
        "#c",
        "#hbar",
        "#e",
        "#m_e",
        "#k_B",
        "#N_A",
        "#i",
        "Enter",
        "`Up`/`Down`",
        "Esc",
        "SciPy",
        "catalog",
        "Constants tab",
        "Constants catalog",
        "Help panel",
        "units",
        "dimensionless",
        "relative precision",
        "provenance",
        "Copy name",
        "Copy value",
        "Copy units",
        "Copy LaTeX",
        "Copy Sage",
        "Copy Python",
        "Insert into input",
        "Refresh",
        "Retry",
        "missing",
        "worker survives",
        "NaN",
        "uppercase",
        "sampling",
        "rvs",
        "case-sensitive",
        "whitespace",
        "CODATA",
    ] {
        assert!(
            note.contains(needle),
            "constants note missing {needle:?}: {note}"
        );
    }

    assert_eq!(context_key("phi = const", 0), "constants");
    assert_eq!(context_key("phi = const", 5), "constants");
    assert_eq!(context_key("phi = const", 11), "constants");
    assert_eq!(context_key("φ = const", 0), "constants");
    assert_eq!(context_key("φ = const", 2), "constants");
    for constant in [
        "pi",
        "e",
        "inf",
        "oo",
        "infinity",
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
    ] {
        assert_eq!(context_key(constant, 0), "constants", "{constant}");
        assert_eq!(
            context_key(&format!("2*{constant}"), 2),
            "constants",
            "{constant}"
        );
    }
    assert_eq!(context_key("π + x", 0), "constants");
    for (input, cursor) in [
        ("#c", 0),
        ("#c", 1),
        ("#m_e", 1),
        ("#epsilon_0", 0),
        ("2 #hbar", 2),
        ("2 #hbar", 3),
        ("#hbar * #c", 0),
        ("#hbar * #c", 8),
        ("#220_lattice_spacing_of_silicon", 1),
    ] {
        assert_eq!(
            context_key(input, cursor),
            "constants",
            "{input} at {cursor}"
        );
    }
    assert_eq!(context_key("a = 5", 0), "assignment");
    assert_eq!(context_key("phi = 2", 0), "assignment");
    assert_eq!(context_key("phi + 1", 0), "quick_start");
    assert_eq!(context_key("gamma", 0), "combinatorics");

    for (prefix, expected) in [
        ("golden", &["golden_ratio"][..]),
        ("euler", &["euler_gamma"][..]),
        ("catal", &["catalan"][..]),
        ("log2", &["log2"][..]),
        ("khin", &["khinchin"][..]),
        ("glais", &["glaisher"][..]),
        ("twin", &["twinprime"][..]),
        ("mert", &["mertens"][..]),
        ("infi", &["infinity"][..]),
        ("oo", &["oo"][..]),
    ] {
        let c = completions(prefix, &[]);
        for name in expected {
            assert!(
                c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                "missing completion {name} for prefix {prefix}"
            );
        }
    }
    let all = completions("", &[]);
    for name in [
        "pi",
        "e",
        "inf",
        "oo",
        "infinity",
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
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing completion {name}"
        );
    }
    assert!(!all.iter().any(|x| x.text.starts_with('#')), "{all:?}");
}

#[test]
fn context_follows_cursor_and_constructs() {
    assert_eq!(context_key("", 0), "quick_start");
    assert_eq!(context_key("   ", 0), "quick_start");
    assert_eq!(context_key("x + 1", 2), "quick_start");
    assert_eq!(context_key("int x^2 dx", 2), "int");
    assert_eq!(context_key("int x^2 dx", 9), "int");
    assert_eq!(context_key("solve(x^2 = 4, x)", 1), "solve");
    assert_eq!(context_key("sin(x)", 0), "functions");
    assert_eq!(context_key("sin(x)", 2), "functions");
    assert_eq!(context_key("a = 5", 0), "assignment");
    assert_eq!(context_key("sage: factor(x^2 - 1)", 0), "raw_sage");

    assert_eq!(context_key("d/dx (x^3 e^x)", 0), "derivative");
    assert_eq!(context_key("d/dx (x^3 e^x)", 2), "derivative");
    assert_eq!(context_key("d/dx (x^3 e^x)", 3), "derivative");
    assert_eq!(context_key("d/dx (x^3 e^x)", 10), "constants");
    assert_eq!(context_key("lim x->0 sin(x)/x", 1), "limit");
    assert_eq!(context_key("sum 1/n^2, n=1..inf", 0), "sum");
    assert_eq!(context_key("Σ 1/n^2, n=1..inf", 0), "sum");
    assert_eq!(context_key("prod n, n=1..5", 0), "prod");
    assert_eq!(context_key("∏ n, n=1..5", 0), "prod");
    assert_eq!(context_key("simplify(x + x)", 0), "simplify");
    assert_eq!(context_key("factor(x^2 - 1)", 0), "factor");
    assert_eq!(context_key("expand((x+1)^2)", 0), "expand");
    assert_eq!(context_key("approx(pi)", 0), "approx");
    assert_eq!(context_key("plot(sin(x))", 0), "plot");
    // Function identifier under the cursor inside a construct.
    assert_eq!(context_key("plot(sin(x))", 5), "functions");
    assert_eq!(context_key("int x^2 sin(x) dx", 8), "functions");
}

#[test]
fn context_matches_word_boundaries_and_special_forms() {
    assert_eq!(context_key("sine(x)", 0), "quick_start");
    assert_eq!(context_key("sine(x)", 2), "quick_start");
    assert_eq!(context_key("integer", 0), "quick_start");
    assert_eq!(context_key("xxint", 0), "quick_start");
    assert_eq!(context_key("intx", 0), "quick_start");
    assert_eq!(context_key("x + sinx", 0), "quick_start");
    assert_eq!(context_key("ad/dx", 0), "quick_start");
    assert_eq!(context_key("d/dxy", 0), "quick_start");

    assert_eq!(context_key("  sage: int x dx", 0), "raw_sage");
    assert_eq!(context_key("sage: int x dx", 6), "raw_sage");
    assert_eq!(context_key("  a = 5", 2), "assignment");
    assert_eq!(context_key("a = 5", 2), "assignment");
    assert_eq!(context_key("a = sin(x)", 0), "assignment");
    assert_eq!(context_key("a = sin(x)", 4), "functions");
    assert_eq!(context_key("a=5", 0), "assignment");
    assert_eq!(context_key("solve(x = 2, x)", 0), "solve");

    // A bare top-level `==` is an equation, not an assignment.
    assert_eq!(context_key("a == 5", 0), "solve");
    assert_eq!(context_key("a == 5", 2), "solve");
    assert_eq!(context_key("a == 5", 3), "solve");
    assert_eq!(context_key("a == 5", 5), "solve");
}

#[test]
fn context_clamps_invalid_utf8_offsets_without_panicking() {
    let _ = context_key("π + x", 1); // inside multi-byte char: no panic
    assert_eq!(context_key("π + x", 1), "constants");
    assert_eq!(context_key("π + x", 0), "constants");
    let _ = context_key("π + x", 2);
    assert_eq!(context_key("π + x", 999), "constants");
    assert_eq!(context_key("int x^2 dx", 999), "int");
    assert_eq!(context_key("d/dθ x", 3), "derivative");
    let _ = context_key("d/dθ x", 4);
    assert_eq!(context_key("d/dθ x", 4), "derivative");
    assert_eq!(context_key("迷", 1), "quick_start");
    let _ = context_key("迷", 2);
    let _ = context_key("迷 + 1", usize::MAX);
}

#[test]
fn taylor_help_entry_context_and_completions() {
    let entry = entry("taylor").expect("taylor help entry");
    assert_eq!(entry.title, "Taylor expansions");
    assert_eq!(entry.category, "Calculus");
    assert_eq!(
        entry.syntax,
        &["taylor(expr)", "taylor(expr, x=a)", "taylor(expr, x=a, n)",]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "taylor(sin(x))",
            "taylor(ln(x), x=1)",
            "taylor(exp(x), x=0, 5)",
        ]
    );
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input)
            .unwrap_or_else(|diags| panic!("taylor example {:?} failed: {diags:?}", example.input));
        assert!(!compiled.sage_code.trim().is_empty());
    }
    assert_eq!(entry.sage_equivalent, "f.taylor(x, a, n)");
    let note = entry.note.expect("taylor note");
    assert!(note.contains("a=0"), "note: {note}");
    assert!(note.contains("n=3"), "note: {note}");
    assert!(
        note.to_lowercase().contains("truncated") || note.contains("degree"),
        "note: {note}"
    );

    assert_eq!(context_key("taylor(sin(x))", 0), "taylor");
    assert_eq!(context_key("taylor(sin(x))", 4), "taylor");
    assert_eq!(context_key("taylor(sin(x))", 8), "functions");
    assert_eq!(context_key("2 * taylor(exp(x))", 0), "taylor");
    assert_eq!(context_key("solve(taylor(x) = 0, x)", 6), "taylor");

    let c = completions("ta", &[]);
    assert!(c.iter().any(|x| x.text == "taylor" && !x.detail.is_empty()));
    assert!(completions("", &[]).iter().any(|x| x.text == "taylor"));
}

#[test]
fn context_vector_scanner_orders_constructs_and_handles_unclosed_literals() {
    assert_eq!(context_key("taylor(sin(x)) + [1,2,3]", 15), "taylor");
    assert_eq!(context_key("solve(x = 1, x) + [1,2,3]", 16), "solve");
    assert_eq!(context_key("[1, 2, 3", 0), "vectors");
    assert_eq!(context_key("[1, 2, 3", 5), "vectors");
    assert_eq!(context_key("[1, 2, 3", 8), "vectors");
    assert_eq!(context_key("[", 1), "vectors");
    assert_eq!(context_key("sin([1,2,3])", 0), "functions");
    assert_eq!(context_key("sin([1,2,3])", 5), "vectors");
}

#[test]
fn help_vocabulary_stays_within_shared_reserved_names() {
    use crate::mathlang::names;

    let help_names: HashSet<&str> = registry::FUNCTIONS
        .iter()
        .map(|(name, _)| *name)
        .chain(registry::COMMANDS.iter().map(|(name, _)| *name))
        .collect();
    for (name, detail) in registry::FUNCTIONS {
        if *name == "gamma" {
            // Greek γ normalizes to `gamma`; the call helper is internal,
            // so `gamma` must stay an ordinary variable name for context
            // and completion only.
            assert!(
                !names::is_reserved_constant_name("gamma"),
                "help function `gamma` must stay unreserved"
            );
            continue;
        }
        assert!(
            names::is_reserved_constant_name(name),
            "help function `{name}` ({detail}) is missing from the reserved vocabulary"
        );
    }
    for (name, detail) in registry::COMMANDS {
        if *name == "d/dx" || name.starts_with("sage:") {
            continue;
        }
        assert!(
            names::is_reserved_constant_name(name),
            "help command `{name}` ({detail}) is missing from the reserved vocabulary"
        );
    }
    for name in names::FRIENDLY_FUNCTIONS {
        assert!(
            help_names.contains(name),
            "shared friendly function `{name}` is missing from the help registry"
        );
    }
    for name in names::FRIENDLY_COMMANDS {
        assert!(
            help_names.contains(name),
            "shared friendly command `{name}` is missing from the help registry"
        );
        assert!(
            construct_key(name).is_some(),
            "help context scanner is missing command `{name}`"
        );
    }
    for name in names::FRIENDLY_CONSTANTS {
        assert!(
            help_names.contains(name),
            "help registry is missing constant `{name}`"
        );
        if !matches!(*name, "i" | "I") {
            assert_eq!(
                construct_key(name),
                Some("constants"),
                "help context scanner is missing constant `{name}`"
            );
        }
    }
}

#[test]
fn vectors_help_entry_context_and_completions() {
    let entry = entry("vectors").expect("vectors help entry");
    assert_eq!(entry.title, "Vectors & vector calculus");
    assert_eq!(entry.category, "Calculus");
    assert_eq!(
        entry.syntax,
        &[
            "[a, b, c]",
            "dot(u, v), cross(u, v), norm(u), u * v, u x v, u×v",
            "grad(f, coords), div(F, coords), curl(F, coords), laplacian(f, coords)",
            "grad(f), laplacian(f) (coords inferred when one free variable)",
        ]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "[1,2,3]*[1,2,3]",
            "[1,2,3] x [1,2,3]",
            "dot([1,2,3], [x,y,z])",
            "cross([x,y,z], [1,2,3])",
            "norm([1,2,3])",
            "grad(x^2*y + z^3, [x,y,z])",
            "div([x^2*y, y*z, z^2], [x,y,z])",
            "curl([x^2*y, y*z, z^2], [x,y,z])",
            "laplacian(x^2*y + z^3, [x,y,z])",
        ]
    );
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!("vectors example {:?} failed: {diags:?}", example.input)
        });
        assert!(
            !compiled.sage_code.trim().is_empty(),
            "vectors example {:?} compiled to empty Sage",
            example.input
        );
    }
    assert_eq!(
        entry.sage_equivalent,
        "vector([...]), u.dot_product(v), u.cross_product(v), u.norm(), f.gradient(coords), F.div(coords), F.curl(coords), sum(diff(f, v, 2) for v in coords)"
    );
    let note = entry.note.expect("vectors note");
    assert!(note.contains("cross-product shortcut"), "note: {note}");
    assert!(note.contains("ordinary variable"), "note: {note}");
    assert!(note.contains("`div(...)`"), "note: {note}");
    assert!(note.contains("`/`"), "note: {note}");
    assert!(note.contains("free symbol"), "note: {note}");
    assert!(note.contains("count as free symbols"), "note: {note}");
    assert!(note.contains("match the vector length"), "note: {note}");
    assert!(note.contains("semicolon"), "note: {note}");
    assert!(note.contains("`[1; 2; 3]`"), "note: {note}");
    assert!(note.contains("matrix"), "note: {note}");

    for (input, cursor) in [
        ("[1,2,3]", 0),
        ("[1,2,3]", 3),
        ("[1,2,3]*[1,2,3]", 0),
        ("[1,2,3]*[1,2,3]", 8),
        ("[1,2,3] x [1,2,3]", 8),
        ("dot([1,2,3], [x,y,z])", 0),
        ("dot([1,2,3], [x,y,z])", 1),
        ("dot([1,2,3], [x,y,z])", 12),
        ("cross([x,y,z], [1,2,3])", 0),
        ("norm([1,2,3])", 0),
        ("grad(x^2*y + z^3, [x,y,z])", 0),
        ("grad(x^2*y + z^3, [x,y,z])", 5),
        ("div([x^2*y, y*z, z^2], [x,y,z])", 0),
        ("curl([x^2*y, y*z, z^2], [x,y,z])", 0),
        ("laplacian(x^2*y + z^3, [x,y,z])", 0),
        ("v = [1,2,3]", 6),
    ] {
        assert_eq!(context_key(input, cursor), "vectors", "{input} at {cursor}");
    }
    assert_eq!(context_key("x^2", 0), "quick_start");
    assert_eq!(context_key("v = [1,2,3]", 0), "assignment");
    assert_eq!(context_key("sin([1,2,3])", 0), "functions");
    assert_eq!(context_key("[1;2;3]", 2), "matrices");
    assert_eq!(context_key("[1,2;3,4]", 4), "matrices");
    assert_eq!(context_key("[1,0;0,1] * [x; y]", 12), "matrices");
    assert_eq!(context_key("[1,2,3]", 2), "vectors");
    assert_eq!(context_key("[(5; 2)]", 2), "vectors");

    for (prefix, expected) in [
        ("d", &["dot", "div"][..]),
        ("c", &["cross", "curl"][..]),
        ("n", &["norm"][..]),
        ("g", &["grad"][..]),
        ("l", &["laplacian"][..]),
    ] {
        let c = completions(prefix, &[]);
        for name in expected {
            assert!(
                c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                "missing completion {name} for prefix {prefix}"
            );
        }
    }
    let all = completions("", &[]);
    for name in ["dot", "cross", "norm", "grad", "div", "curl", "laplacian"] {
        assert!(
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing completion {name}"
        );
    }
}

#[test]
fn matrices_help_entry_context_and_completions() {
    let entry = entry("matrices").expect("matrices help entry");
    assert_eq!(entry.title, "Matrices & linear systems");
    assert_eq!(entry.category, "Algebra");
    assert_eq!(
        entry.syntax,
        &[
            "[a, b; c, d] or [[a, b], [c, d]]",
            "det(M), transpose(M), inverse(M), rank(M), trace(M), rref(M)",
            "eigenvalues(M), eigenvectors(M), charpoly(M)",
            "solve([eq1, eq2], [x, y])",
        ]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "[[1, 2], [3, 4]]",
            "[1, 2; 3, 4]",
            "[1; 2; 3]",
            "[1, 0; 0, 1] * [x; y]",
            "det([1, 2; 3, 4])",
            "inverse([[1, 2], [3, 4]])",
            "eigenvalues([[2, -1], [-1, 2]])",
            "solve([x + y = 3, x - y = 1], [x, y])",
        ]
    );
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!("matrices example {:?} failed: {diags:?}", example.input)
        });
        assert!(
            !compiled.sage_code.trim().is_empty(),
            "matrices example {:?} compiled to empty Sage",
            example.input
        );
    }
    assert_eq!(
        entry.sage_equivalent,
        "matrix(SR, [[...], [...]]), M.det(), M.transpose(), M.inverse(), M.rank(), M.trace(), M.rref(), M.eigenvalues(), M.eigenvectors_right(), M.charpoly(), solve([...], [...], solution_dict=True)"
    );
    let note = entry.note.expect("matrices note");
    assert!(note.contains("square"), "note: {note}");
    assert!(note.contains("shape"), "note: {note}");
    assert!(note.contains("`div(...)`"), "note: {note}");
    assert!(note.contains("divergence"), "note: {note}");
    assert!(note.contains("system"), "note: {note}");
    assert!(note.contains("explicit"), "note: {note}");
    assert!(note.contains("infer"), "note: {note}");
    assert!(note.contains("semicolon"), "note: {note}");
    assert!(note.contains("`[1, 2; 3, 4]`"), "note: {note}");
    assert!(note.contains("`[1; 2; 3]`"), "note: {note}");
    assert!(note.contains("column"), "note: {note}");
    assert!(note.contains("`(n; k)`"), "note: {note}");

    for (input, cursor) in [
        ("[[1,2],[3,4]]", 0),
        ("[[1,2],[3,4]]", 2),
        ("[[1,2],[3,4]]", 5),
        ("[[1,2],[3,4]]", 8),
        ("[[1,2],[3,4]]", 12),
        ("[[x, y], [1, phi]]", 3),
        ("[[1,2],[3,4]", 5),
        ("[[1,2]", 2),
        ("[1,2;3,4]", 0),
        ("[1,2;3,4]", 4),
        ("[1;2;3]", 0),
        ("[1;2;3]", 4),
        ("[1,0;0,1] * [x; y]", 0),
        ("[1,0;0,1] * [x; y]", 12),
        ("[1;2;3", 4),
        ("det([1,2;3,4])", 0),
        ("det([[1,2],[3,4]])", 0),
        ("det([[1,2],[3,4]])", 5),
        ("transpose([[1,2],[3,4]])", 0),
        ("inverse([[1,2],[3,4]])", 0),
        ("rank([[1,2],[3,4]])", 0),
        ("trace([[1,2],[3,4]])", 0),
        ("rref([[1,2],[3,4]])", 0),
        ("eigenvalues([[2,-1],[-1,2]])", 0),
        ("eigenvectors([[2,-1],[-1,2]])", 0),
        ("charpoly([[2,-1],[-1,2]])", 0),
        ("solve([x+y=3, x-y=1], [x,y])", 0),
        ("solve([x+y=3, x-y=1], [x,y])", 8),
        ("solve([x+y=3, x-y=1], [x,y])", 24),
    ] {
        assert_eq!(
            context_key(input, cursor),
            "matrices",
            "{input} at {cursor}"
        );
    }
    assert_eq!(context_key("M = [[1,2],[3,4]]", 0), "assignment");
    assert_eq!(context_key("M = [[1,2],[3,4]]", 5), "matrices");
    assert_eq!(context_key("[1,2,3]", 2), "vectors");
    assert_eq!(context_key("solve(x = 1, x)", 0), "solve");
    assert_eq!(context_key("solve(x = 1, x)", 8), "solve");
    assert_eq!(context_key("x^2", 0), "quick_start");

    for (prefix, expected) in [
        ("de", &["det"][..]),
        ("tr", &["transpose", "trace"][..]),
        ("in", &["int", "inverse"][..]),
        ("ra", &["rank"][..]),
        ("rr", &["rref"][..]),
        ("eig", &["eigenvalues", "eigenvectors"][..]),
        ("ch", &["charpoly"][..]),
    ] {
        let c = completions(prefix, &[]);
        for name in expected {
            assert!(
                c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                "missing completion {name} for prefix {prefix}"
            );
        }
    }
    let all = completions("", &[]);
    for name in [
        "det",
        "transpose",
        "inverse",
        "rank",
        "trace",
        "rref",
        "eigenvalues",
        "eigenvectors",
        "charpoly",
    ] {
        assert!(
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing completion {name}"
        );
    }
}

#[test]
fn completions_include_commands_functions_and_vars() {
    let c = completions("si", &[]);
    assert!(c
        .iter()
        .any(|x| x.text == "simplify" && !x.detail.is_empty()));
    assert!(c.iter().any(|x| x.text == "sin"));
    assert!(completions("in", &[]).iter().any(|x| x.text == "int"));
    assert!(completions("al", &["alpha".into()])
        .iter()
        .any(|x| x.text == "alpha"));
}

#[test]
fn completions_order_dedup_and_details() {
    let c = completions(
        "",
        &["sin".into(), "alpha".into(), "alpha".into(), "int".into()],
    );
    assert!(!c.is_empty());
    let pos = |text: &str| {
        c.iter()
            .position(|x| x.text == text)
            .unwrap_or_else(|| panic!("missing {text}"))
    };
    let commands = [
        "int",
        "d/dx",
        "lim",
        "sum",
        "prod",
        "taylor",
        "solve",
        "simplify",
        "factor",
        "expand",
        "approx",
        "nint",
        "find_root",
        "nsolve",
        "ode",
        "pde",
        "plot",
        "dot",
        "cross",
        "norm",
        "grad",
        "div",
        "curl",
        "laplacian",
        "det",
        "transpose",
        "inverse",
        "rank",
        "trace",
        "rref",
        "eigenvalues",
        "eigenvectors",
        "charpoly",
    ];
    for pair in commands.windows(2) {
        assert!(pos(pair[0]) < pos(pair[1]), "command order: {pair:?}");
    }
    let first_function = c
        .iter()
        .position(|x| x.text == "sin")
        .expect("sin completion");
    assert!(commands.iter().all(|cmd| pos(cmd) < first_function));
    assert!(pos("sin") < pos("alpha"));
    assert_eq!(c.iter().filter(|x| x.text == "sin").count(), 1);
    assert_eq!(c.iter().filter(|x| x.text == "int").count(), 1);
    assert_eq!(c.iter().filter(|x| x.text == "alpha").count(), 1);
    assert!(c.iter().all(|x| !x.detail.is_empty()));
    assert!(c
        .iter()
        .any(|x| x.text == "alpha" && x.detail == "Session variable"));
    let mut seen = HashSet::new();
    for comp in &c {
        assert!(seen.insert(comp.text.clone()), "duplicate {}", comp.text);
    }
}

#[test]
fn completion_details_exposes_exact_per_symbol_metadata() {
    let mean = completion_details("mean").expect("mean metadata");
    assert_eq!(mean.text, "mean");
    assert_eq!(mean.kind, CompletionKind::Function);
    assert_eq!(mean.signature, "mean(list)");
    assert_eq!(mean.description, "arithmetic mean");
    assert_eq!(mean.example, "mean([1, 2, 3, 4])");

    let normal = completion_details("normal").expect("normal metadata");
    assert_eq!(normal.text, "normal");
    assert_eq!(normal.kind, CompletionKind::Function);
    assert_eq!(normal.signature, "normal(mu, sigma, x)");
    assert_eq!(normal.description, "normal probability density");
    assert_eq!(normal.example, "normal(0, 1, x)");

    let int = completion_details("int").expect("int metadata");
    assert_eq!(int.kind, CompletionKind::Command);
    assert_eq!(int.signature, "int <integrand> d<var>");
    assert_eq!(int.description, "definite or indefinite integral");
    assert_eq!(int.example, "int x^2 dx");

    let pi = completion_details("pi").expect("static constant metadata");
    assert_eq!(pi.signature, "pi");
    assert_eq!(
        pi.description,
        "ratio of a circle's circumference to its diameter"
    );
    assert_eq!(pi.example, "pi");

    // Exact lookup only: no prefix or case folding.
    assert!(completion_details("mea").is_none());
    assert!(completion_details("Mean").is_none());
    assert!(completion_details("").is_none());
    assert!(completion_details("no-such-entry").is_none());

    // The exact API returns the same metadata source as completions.
    for name in ["mean", "normal", "sin", "int", "to", "m"] {
        let exact = completion_details(name).unwrap_or_else(|| panic!("missing {name}"));
        let row = completions(name, &[])
            .into_iter()
            .find(|completion| completion.text == name)
            .unwrap_or_else(|| panic!("missing completion row {name}"));
        assert_eq!(exact, row, "{name}");
    }
    let to = completion_details("to").expect("unit keyword metadata");
    assert_eq!(to.kind, CompletionKind::Unit);
    assert_eq!(to.signature, "to <unit>");
    assert_eq!(to.example, "5 m to ft");
}

#[test]
fn every_command_and_function_has_specific_compiling_completion_metadata() {
    let help_summaries: HashSet<&str> = all_entries().iter().map(|entry| entry.summary).collect();
    let mut descriptions = HashSet::new();
    for &(name, detail) in registry::COMMANDS.iter().chain(registry::FUNCTIONS) {
        let completion =
            completion_details(name).unwrap_or_else(|| panic!("missing metadata for `{name}`"));
        assert_eq!(completion.text, name);
        assert!(
            !completion.signature.is_empty(),
            "`{name}` missing exact signature"
        );
        assert_ne!(
            completion.signature,
            format!("{name}(...)"),
            "`{name}` signature is a generic placeholder"
        );
        assert!(
            !completion.description.is_empty(),
            "`{name}` missing description"
        );
        assert!(!completion.example.is_empty(), "`{name}` missing example");
        assert!(
            detail.contains(" (") && detail.ends_with(')'),
            "`{name}` detail lacks structured signature/description: {detail}"
        );
        assert!(
            !help_summaries.contains(completion.description),
            "`{name}` description is a shared Help summary instead of per-symbol metadata: {}",
            completion.description
        );
        assert!(
            descriptions.insert(completion.description),
            "duplicate generic description for `{name}`: {}",
            completion.description
        );
        let kind = if registry::COMMANDS.iter().any(|(token, _)| *token == name) {
            CompletionKind::Command
        } else {
            CompletionKind::Function
        };
        assert_eq!(completion.kind, kind, "{name}");
        if detail.starts_with("Constant ") {
            assert_eq!(completion.signature, name, "{name} constant signature");
        } else {
            assert!(
                completion.signature.contains(name),
                "`{name}` signature `{}` should name the token",
                completion.signature
            );
        }
        let compiled = crate::mathlang::compile(&completion.example).unwrap_or_else(|diags| {
            panic!(
                "`{name}` example `{}` failed to compile: {diags:?}",
                completion.example
            )
        });
        assert!(
            !compiled.sage_code.trim().is_empty(),
            "`{name}` example compiled to empty Sage"
        );
    }
}

#[test]
fn completion_details_constant_tokens_match_static_sage_catalog() {
    let catalog = crate::constants::ConstantsCatalog {
        available: false,
        codata: None,
        entries: crate::constants::ConstantsCatalog::static_sage_entries(),
        error: None,
    };
    for constant in catalog.sage_entries() {
        let mut tokens = vec![
            constant.name.clone(),
            constant.insert.trim_start_matches('#').to_string(),
        ];
        tokens.extend(constant.aliases.iter().cloned());
        for token in tokens {
            let completion = completion_details(&token)
                .unwrap_or_else(|| panic!("static constant `{token}` missing completion metadata"));
            assert_eq!(completion.signature, token, "{token}");
            assert!(!completion.description.is_empty(), "{token}");
            assert_eq!(completion.example, token, "{token}");
            let details = crate::assist::constant_for_token(&catalog, &token)
                .unwrap_or_else(|| panic!("static constant `{token}` missing catalog lookup"));
            assert_eq!(details.source, crate::constants::ConstantSource::Sage);
        }
    }
    for &(name, detail) in registry::FUNCTIONS {
        if !detail.starts_with("Constant ") {
            continue;
        }
        let details = crate::assist::constant_for_token(&catalog, name)
            .unwrap_or_else(|| panic!("registry constant `{name}` missing catalog entry"));
        let expected_token = match name {
            "I" => "i",
            "oo" | "infinity" => "inf",
            other => other,
        };
        assert_eq!(details.token, expected_token, "{name}");
    }
}

#[test]
fn completions_include_metadata_for_every_registry_entry() {
    for &(name, _) in registry::COMMANDS
        .iter()
        .chain(registry::FUNCTIONS)
        .chain(registry::UNIT_KEYWORDS)
    {
        let c = completions(name, &[]);
        let completion = c
            .iter()
            .find(|candidate| candidate.text == name)
            .unwrap_or_else(|| panic!("missing completion for `{name}`"));
        assert!(
            !completion.signature.is_empty(),
            "`{name}` missing signature"
        );
        assert!(
            !completion.description.is_empty(),
            "`{name}` missing description"
        );
        assert!(!completion.example.is_empty(), "`{name}` missing example");
        let compiled = crate::mathlang::compile(&completion.example).unwrap_or_else(|diags| {
            panic!(
                "`{name}` example `{}` failed to compile: {diags:?}",
                completion.example
            )
        });
        assert!(
            !compiled.sage_code.trim().is_empty(),
            "`{name}` example compiled to empty Sage"
        );
    }
}

#[test]
fn completions_are_case_sensitive_and_prefix_only() {
    assert!(completions("SI", &[]).is_empty());
    assert!(completions("Int", &[]).is_empty());
    assert!(completions("zz", &[]).is_empty());
    let empty = completions("", &[]);
    assert!(empty.iter().any(|x| x.text == "int"));
    assert!(empty.iter().all(|x| !x.detail.is_empty()));
    assert!(empty.iter().any(|x| x.text == "pi"));
    assert!(empty.iter().any(|x| x.text == "sqrt"));
    let vars = completions("", &["w".into()]);
    assert_eq!(vars.last().expect("vars last").text, "w");
    assert_eq!(vars.last().expect("vars last").detail, "Session variable");
}

#[test]
fn session_variable_completions_are_not_shadowed_by_unit_keywords() {
    for (prefix, var) in [("m", "m"), ("s", "s"), ("to", "to"), ("min", "min")] {
        let c = completions(prefix, &[var.to_string()]);
        let matches: Vec<_> = c.iter().filter(|candidate| candidate.text == var).collect();
        assert_eq!(matches.len(), 1, "{var}: duplicate or missing completion");
        assert_eq!(
            matches[0].detail, "Session variable",
            "{var} completion should not be shadowed by a unit keyword"
        );
    }

    let c = completions("", &["m".into(), "to".into()]);
    for var in ["m", "to"] {
        let matches: Vec<_> = c.iter().filter(|candidate| candidate.text == var).collect();
        assert_eq!(matches.len(), 1, "{var}: duplicate or missing completion");
        assert_eq!(matches[0].detail, "Session variable", "{var}");
    }
}

#[test]
fn complex_help_entry_context_and_completions() {
    let entry = entry("complex").expect("complex help entry");
    assert_eq!(entry.title, "Complex numbers & phasors");
    assert_eq!(entry.category, "Algebra");
    assert_eq!(
        entry.syntax,
        &[
            "i, I (imaginary unit); a + b i",
            "abs(z), arg(z), conjugate(z), conj(z), real_part(z), re(z), imag_part(z), im(z)",
            "polar(r, theta) → r e^{i theta}",
            "rect(r, theta) → r cos(theta) + i r sin(theta)",
        ]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "(1 + 2i) * (3 - i)",
            "abs(3 + 4i)",
            "exp(i*pi)",
            "arg(i)",
            "conjugate(3 + 4i)",
            "polar(2, pi/3)",
            "rect(2, pi/3)",
        ]
    );
    for (example, sage_code) in entry.examples.iter().zip([
        "(1+2*I)*(3-I)",
        "abs(3+4*I)",
        "exp(I*pi)",
        "arg(I)",
        "conjugate(3+4*I)",
        "__localcas_polar__(2, pi/3)",
        "__localcas_rect__(2, pi/3)",
    ]) {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!("complex example {:?} failed: {diags:?}", example.input)
        });
        assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
        assert!(compiled.latex.is_some(), "{:?}", example.input);
    }
    assert_eq!(
        entry.sage_equivalent,
        "conjugate(z), real_part(z), imag_part(z), arg(z), r*exp(I*theta), r*cos(theta) + I*r*sin(theta)"
    );
    let note = entry.note.expect("complex note");
    assert!(note.contains("imaginary unit"), "note: {note}");
    assert!(note.contains("reserved"), "note: {note}");
    assert!(note.contains("`j`"), "note: {note}");
    assert!(note.contains("var('i')"), "note: {note}");
    assert!(note.contains("sage:"), "note: {note}");
    assert!(note.contains("polar"), "note: {note}");
    assert!(note.contains("rect"), "note: {note}");
    assert!(note.contains("scalar"), "note: {note}");
    assert!(note.contains("phi = const"), "note: {note}");
    assert!(note.contains("friendly error"), "note: {note}");

    for (input, cursor) in [
        ("(1 + 2i) * (3 - i)", 0),
        ("2i + 1", 0),
        ("conjugate(3 + 4i)", 0),
        ("conj(3 + 4i)", 0),
        ("real_part(3 + 4i)", 0),
        ("re(3 + 4i)", 0),
        ("imag_part(3 + 4i)", 0),
        ("im(3 + 4i)", 0),
        ("arg(i)", 0),
        ("polar(2, pi/3)", 0),
        ("rect(2, pi/3)", 0),
        ("exp(i*pi)", 4),
        ("abs(3 + 4i)", 9),
    ] {
        assert_eq!(context_key(input, cursor), "complex", "{input} at {cursor}");
    }
    assert_eq!(context_key("exp(i*pi)", 0), "functions");
    assert_eq!(context_key("abs(3 + 4i)", 0), "functions");
    assert_eq!(context_key("j + 1", 0), "quick_start");
    assert_eq!(context_key("sin(x)", 0), "functions");

    for (prefix, expected) in [
        ("con", &["conjugate", "conj"][..]),
        ("real", &["real_part"][..]),
        ("re", &["real_part", "re", "rect"][..]),
        ("imag", &["imag_part"][..]),
        ("im", &["imag_part", "im"][..]),
        ("arg", &["arg"][..]),
        ("pol", &["polar"][..]),
        ("rec", &["rect"][..]),
    ] {
        let c = completions(prefix, &[]);
        for name in expected {
            assert!(
                c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                "missing completion {name} for prefix {prefix}"
            );
        }
    }
    {
        let all = completions("", &[]);
        for name in [
            "conjugate",
            "conj",
            "real_part",
            "re",
            "imag_part",
            "im",
            "arg",
            "polar",
            "rect",
        ] {
            assert!(
                all.iter().any(|x| x.text == name && !x.detail.is_empty()),
                "missing completion {name}"
            );
        }
    }
}

#[test]
fn numerics_help_entry_context_and_completions() {
    let entry = entry("numerics").expect("numerics help entry");
    assert_eq!(entry.title, "Numerical methods");
    assert_eq!(entry.category, "Calculus");
    assert_eq!(
        entry.syntax,
        &[
            "nint(expr, x=a..b)",
            "nint <integrand> <a>..<b>",
            "find_root(expr-or-equation, x=a..b)",
            "nsolve(equation, x=guess)",
        ]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "nint(sin(x), x=0..pi)",
            "nint x^2 0..4",
            "nint(exp(-x^2), x=-inf..inf)",
            "find_root(x^2 = 4, x=0..3)",
            "nsolve(cos(x) = x, x=0.7)",
        ]
    );
    for (example, sage_code) in entry.examples.iter().zip([
        "__localcas_nint__(sin(x), 'x', 0, pi)",
        "__localcas_nint__(x**2, 'x', 0, 4)",
        "__localcas_nint__(exp(-x**2), 'x', -oo, oo)",
        "__localcas_find_root__(x**2==4, 'x', 0, 3)",
        "__localcas_nsolve__(cos(x)==x, 'x', 0.7)",
    ]) {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!("numerics example {:?} failed: {diags:?}", example.input)
        });
        assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
        assert!(compiled.latex.is_some(), "{:?}", example.input);
    }
    assert_eq!(
        entry.sage_equivalent,
        "numerical_integral(expr, a, b)[0]; find_root(expr-or-equation, a, b); sympy.nsolve(lhs-rhs, Symbol(var), guess)"
    );
    let note = entry.note.expect("numerics note");
    for needle in [
        "nint",
        "find_root",
        "nsolve",
        "inf",
        "SymPy",
        "sign change",
        "precision",
        "not",
        "reserved",
        "match",
        "free variable",
        "constant integrand",
        "symbolic constant",
        "shorthand",
    ] {
        assert!(note.contains(needle), "note missing {needle:?}: {note}");
    }

    for (input, cursor) in [
        ("nint(sin(x), x=0..pi)", 0),
        ("nint(sin(x), x=0..pi)", 2),
        ("nint x^2 0..4", 0),
        ("nint x^2 0..4", 7),
        ("find_root(cos(x) = x, x=0..1)", 0),
        ("find_root(cos(x) = x, x=0..1)", 5),
        ("nsolve(cos(x) = x, x=0.7)", 0),
        ("nsolve(cos(x) = x, x=0.7)", 2),
        ("2 * nint(sin(x), x=0..pi)", 0),
        ("x + nsolve(cos(x) = x, x=0.7)", 4),
        ("solve(find_root(x^2 = 4, x=0..3) = 0, x)", 8),
    ] {
        assert_eq!(
            context_key(input, cursor),
            "numerics",
            "{input} at {cursor}"
        );
    }
    assert_eq!(context_key("nint(sin(x), x=0..pi)", 6), "functions");
    assert_eq!(
        context_key("find_root(cos(x) = x, x=0..1)", 11),
        "functions"
    );
    assert_eq!(context_key("nsolve(cos(x) = x, x=0.7)", 8), "functions");
    assert_eq!(context_key("x^2", 0), "quick_start");

    for prefix in ["ni", "nint", "find", "find_", "ns", "nsolve"] {
        let c = completions(prefix, &[]);
        let expected = match prefix {
            "ni" | "nint" => "nint",
            "find" | "find_" => "find_root",
            _ => "nsolve",
        };
        assert!(
            c.iter().any(|x| x.text == expected && !x.detail.is_empty()),
            "missing completion {expected} for prefix {prefix}"
        );
    }
    let all = completions("", &[]);
    for name in ["nint", "find_root", "nsolve"] {
        assert!(
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing completion {name}"
        );
    }
}

#[test]
fn ode_help_entry_context_and_completions() {
    let entry = entry("ode").expect("ode help entry");
    assert_eq!(entry.title, "Differential equations");
    assert_eq!(entry.category, "Calculus");
    assert_eq!(
        entry.syntax,
        &[
            "y' == k*y  (prime shorthand; y'' for second order)",
            "y' == k*y, y(0) == 1",
            "y'(t) == -lambda*y(t)  (explicit independent variable)",
            "ode(equation, y, x, ics...)  (equation uses = or ==)",
        ]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "y' == k*y",
            "y'' + omega^2 y == 0",
            "y' == k*y, y(0) == 1",
            "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0",
            "y'(t) == -lambda*y(t)",
            "ode(y' = k*y, y, x)",
        ]
    );
    for (example, sage_code) in entry.examples.iter().zip([
        "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])",
        "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [])",
        "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, 0, 1]])",
        "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [[0, 0, 1], [1, 0, 0]])",
        "__localcas_ode__(__localcas_ode_y1__, -SR.symbol('lambda')*__localcas_ode_y0__, 'y', 't', 1, [])",
        "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])",
    ]) {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!("ode example {:?} failed: {diags:?}", example.input)
        });
        assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
        assert!(compiled.latex.is_some(), "{:?}", example.input);
    }
    assert!(
        entry.sage_equivalent.contains("dsolve") && entry.sage_equivalent.contains("desolve"),
        "sage equivalent: {}",
        entry.sage_equivalent
    );
    let note = entry.note.expect("ode note");
    for needle in [
        "prime",
        "initial condition",
        "symbolic",
        "parameter",
        "order",
        "nonlinear",
        "SymPy",
        "desolve",
        "phi = const",
        "default",
        "factorial",
    ] {
        assert!(note.contains(needle), "note missing {needle:?}: {note}");
    }
    assert!(
        !note.contains("factorials are not implemented"),
        "ode note still has stale factorial text: {note}"
    );

    for (input, cursor) in [
        ("y' == k*y", 0),
        ("y' == k*y", 1),
        ("y' == k*y", 5),
        ("y'' + omega^2 y == 0", 0),
        ("y'' + omega^2 y == 0", 10),
        ("y' == k*y, y(0) == 1", 0),
        ("y' == k*y, y(0) == 1", 16),
        ("y'(t) == -lambda*y(t)", 0),
        ("y'(t) == -lambda*y(t)", 9),
        ("ode(y' = k*y, y, x)", 0),
        ("ode(y' = k*y, y, x)", 4),
        ("ode(y' = k*y, y, x)", 15),
    ] {
        assert_eq!(context_key(input, cursor), "ode", "{input} at {cursor}");
    }
    assert_eq!(context_key("phi = const", 0), "constants");
    assert_eq!(context_key("x^2", 0), "quick_start");
    assert_eq!(context_key("d/dx x", 0), "derivative");

    for prefix in ["od", "ode"] {
        let c = completions(prefix, &[]);
        assert!(
            c.iter().any(|x| x.text == "ode" && !x.detail.is_empty()),
            "missing completion ode for prefix {prefix}"
        );
    }
    let all = completions("", &[]);
    assert!(all.iter().any(|x| x.text == "ode" && !x.detail.is_empty()));
}

#[test]
fn pde_help_entry_context_and_completions() {
    let entry = entry("pde").expect("pde help entry");
    assert_eq!(entry.title, "Partial differential equations");
    assert_eq!(entry.category, "Calculus");
    assert_eq!(
        entry.syntax,
        &[
            "u_t + c*u_x == 0  (suffix shorthand in a top-level == equation)",
            "u_tt, u_xx, u_xy  (repeated/mixed suffixes for higher/mixed partials)",
            "u_t == alpha*u_xx  (parses and previews; higher-order solve fails)",
            "u(x, t)  (dependent function; variables inferred from suffixes)",
        ]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "u_t + c*u_x == 0",
            "u_t == a*u_x",
            "u_x + u_y == 0",
            "u_t == 0",
            "u_t == alpha*u_xx",
        ]
    );
    for (example, sage_code) in entry.examples.iter().zip([
        "__localcas_pde__(__localcas_pde_u_t__+c*__localcas_pde_u_x__, 0, 'u', ['x', 't'], 1)",
        "__localcas_pde__(__localcas_pde_u_t__, a*__localcas_pde_u_x__, 'u', ['x', 't'], 1)",
        "__localcas_pde__(__localcas_pde_u_x__+__localcas_pde_u_y__, 0, 'u', ['x', 'y'], 1)",
        "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', ['x', 't'], 1)",
        "__localcas_pde__(__localcas_pde_u_t__, alpha*__localcas_pde_u_xx__, 'u', ['x', 't'], 2)",
    ]) {
        let compiled = crate::mathlang::compile(example.input)
            .unwrap_or_else(|diags| panic!("pde example {:?} failed: {diags:?}", example.input));
        assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
        assert!(compiled.latex.is_some(), "{:?}", example.input);
    }
    assert!(
        entry.sage_equivalent.contains("pdsolve")
            && entry.sage_equivalent.contains("Function")
            && entry.sage_equivalent.contains("Derivative"),
        "sage equivalent: {}",
        entry.sage_equivalent
    );
    let note = entry.note.expect("pde note");
    for needle in [
        "suffix",
        "u_t",
        "u_xx",
        "canonical",
        "x, y, z, t",
        "top-level",
        "==",
        "v_0",
        "T_1",
        "x_max",
        "symbolic",
        "phi = const",
        "first-order",
        "only first-order PDEs are currently supported",
        "https://docs.sympy.org/latest/modules/solvers/pde.html",
        "initial",
        "boundary",
        "not supported",
        "sage:",
        "pdsolve",
        "alpha*u_xx",
    ] {
        assert!(note.contains(needle), "note missing {needle:?}: {note}");
    }

    for (input, cursor) in [
        ("u_t + c*u_x == 0", 0),
        ("u_t + c*u_x == 0", 5),
        ("u_t + c*u_x == 0", 15),
        ("u_t == a*u_x", 0),
        ("u_t == a*u_x", 4),
        ("u_x + u_y == 0", 3),
        ("u_t == 0", 2),
        ("u_t == alpha*u_xx", 9),
        ("  u_t + c*u_x == 0  ", 2),
        ("φ_t + c*φ_x == 0", 0),
    ] {
        assert_eq!(context_key(input, cursor), "pde", "{input} at {cursor}");
    }
    assert_eq!(context_key("u_t + c*u_x", 0), "quick_start");
    assert_eq!(context_key("u_t = 5", 0), "assignment");
    assert_eq!(context_key("v_0 + 1", 0), "quick_start");
    assert_eq!(context_key("y' == k*y", 0), "ode");
    assert_eq!(context_key("ode(y' = k*y, y, x)", 0), "ode");
    assert_eq!(context_key("solve(x = 2, x)", 0), "solve");
    assert_eq!(context_key("sage: u_t == 0", 0), "raw_sage");
    assert_eq!(context_key("x^2", 0), "quick_start");

    for prefix in ["pd", "pde"] {
        let c = completions(prefix, &[]);
        assert!(
            c.iter().any(|x| x.text == "pde" && !x.detail.is_empty()),
            "missing completion pde for prefix {prefix}"
        );
    }
    let all = completions("", &[]);
    assert!(all.iter().any(|x| x.text == "pde" && !x.detail.is_empty()));
}

#[test]
fn transforms_help_entry_context_and_completions() {
    let entry = entry("transforms").expect("transforms help entry");
    assert_eq!(entry.title, "Laplace & Fourier transforms");
    assert_eq!(entry.category, "Calculus");
    assert_eq!(
        entry.syntax,
        &[
            "laplace(expr, t, s)",
            "inverse_laplace(expr, s, t)",
            "fourier(expr, x, k)",
            "inverse_fourier(expr, k, x)",
        ]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "laplace(1, t, s)",
            "laplace(exp(-a*t), t, s)",
            "inverse_laplace(1/(s + a), s, t)",
            "fourier(exp(-x^2), x, k)",
            "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
        ]
    );
    for (example, sage_code) in entry.examples.iter().zip([
        "__localcas_laplace__(1, 't', 's')",
        "__localcas_laplace__(exp(-a*t), 't', 's')",
        "__localcas_inverse_laplace__(1/(s+a), 's', 't')",
        "__localcas_fourier__(exp(-x**2), 'x', 'k')",
        "__localcas_inverse_fourier__(sqrt(pi)*exp(-k**2/4), 'k', 'x')",
    ]) {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!("transforms example {:?} failed: {diags:?}", example.input)
        });
        assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
        assert!(compiled.latex.is_some(), "{:?}", example.input);
    }
    for needle in [
        "laplace_transform",
        "inverse_laplace_transform",
        "fourier_transform",
        "inverse_fourier_transform",
        "Sage",
        "laplace(expr, t, s)",
    ] {
        assert!(
            entry.sage_equivalent.contains(needle),
            "sage equivalent missing {needle:?}: {}",
            entry.sage_equivalent
        );
    }
    let note = entry.note.expect("transforms note");
    for needle in [
        "laplace",
        "inverse_laplace",
        "fourier",
        "inverse_fourier",
        "one-sided",
        "causal",
        "t >= 0",
        "Heaviside",
        "physics",
        "non-unitary",
        "angular-frequency",
        "F(k)",
        "e^{-ikx}",
        "2π",
        "fresh",
        "target",
        "source",
        "declared symbolic constant",
        "phi = const",
        "scalar",
        "equation",
        "vector",
        "matrices",
        "list",
        "reserved",
        "`i`/`I`",
        "positioned",
        "SymPy 1.14",
        "Sage 10.10",
        "laplace_transform",
        "inverse_laplace_transform",
        "fourier_transform",
        "inverse_fourier_transform",
        "unsupported",
        "unevaluated",
        "first cut",
        "sage:",
    ] {
        assert!(note.contains(needle), "note missing {needle:?}: {note}");
    }

    for (input, cursor) in [
        ("laplace(1, t, s)", 0),
        ("laplace(1, t, s)", 2),
        ("laplace(1, t, s)", 15),
        ("laplace(exp(-a*t), t, s)", 0),
        ("inverse_laplace(1/(s + a), s, t)", 0),
        ("inverse_laplace(1/(s + a), s, t)", 4),
        ("fourier(exp(-x^2), x, k)", 0),
        ("fourier(exp(-x^2), x, k)", 5),
        ("inverse_fourier(F, k, x)", 0),
        ("inverse_fourier(F, k, x)", 10),
        ("1 + laplace(t, t, s)", 5),
        ("2*inverse_fourier(F, k, x)", 4),
        ("fourier(exp(-θ*x^2), x, ω)", 0),
        ("  laplace(1, t, s)  ", 2),
    ] {
        assert_eq!(
            context_key(input, cursor),
            "transforms",
            "{input} at {cursor}"
        );
    }
    assert_eq!(context_key("laplace(sin(x), t, s)", 9), "functions");
    assert_eq!(context_key("sage: laplace(1, t, s)", 0), "raw_sage");
    assert_eq!(context_key("x^2", 0), "quick_start");

    for (prefix, expected) in [
        ("lap", &["laplace"][..]),
        ("laplace", &["laplace"][..]),
        ("inv", &["inverse_laplace", "inverse_fourier"][..]),
        ("inverse_l", &["inverse_laplace"][..]),
        ("fou", &["fourier"][..]),
        ("inverse_f", &["inverse_fourier"][..]),
    ] {
        let c = completions(prefix, &[]);
        for name in expected {
            assert!(
                c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                "missing completion {name} for prefix {prefix}"
            );
        }
    }
    let all = completions("", &[]);
    for name in ["laplace", "inverse_laplace", "fourier", "inverse_fourier"] {
        assert!(
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing completion {name}"
        );
    }
}

#[test]
fn combinatorics_help_entry_context_and_completions() {
    let entry = entry("combinatorics").expect("combinatorics help entry");
    assert_eq!(entry.title, "Combinatorics and factorials");
    assert_eq!(entry.category, "Algebra");
    assert_eq!(
        entry.syntax,
        &[
            "binom(n, k), choose(n, k), (n; k)",
            "factorial(n), n!",
            "multinomial(k1, k2, ...)",
            "perm(n, k), arrangements(n, k), falling_factorial(n, k), rising_factorial(n, k), gamma(x)",
        ]
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "binom(5, 2)",
            "(5; 2)",
            "5!",
            "multinomial(3, 1, 2)",
            "perm(5, 2)",
        ]
    );
    for (example, (latex, sage_code)) in entry.examples.iter().zip([
        (r"\binom{5}{2}", "binomial(5, 2)"),
        (r"\binom{5}{2}", "binomial(5, 2)"),
        ("5!", "factorial(5)"),
        (
            r"\operatorname{multinomial}\left(3,\ 1,\ 2\right)",
            "__localcas_multinomial__(3, 1, 2)",
        ),
        (
            r"\operatorname{perm}\left(5,\ 2\right)",
            "falling_factorial(5, 2)",
        ),
    ]) {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!(
                "combinatorics example {:?} failed: {diags:?}",
                example.input
            )
        });
        assert_eq!(
            compiled.latex.as_deref(),
            Some(latex),
            "{:?}",
            example.input
        );
        assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
    }
    for needle in [
        "binomial",
        "factorial",
        "multinomial",
        "falling_factorial",
        "rising_factorial",
        "gamma",
    ] {
        assert!(
            entry.sage_equivalent.contains(needle),
            "sage equivalent missing {needle:?}: {}",
            entry.sage_equivalent
        );
    }
    let note = entry.note.expect("combinatorics note");
    for needle in [
        "precedence",
        "binds tighter",
        "generalized",
        "exact",
        "symbolic",
        "multinomial",
        "numeric",
        "gamma",
        "Greek",
        "γ",
        "double factorial",
        "out of scope",
        "binom",
        "choose",
        "(n; k)",
        "perm",
        "arrangements",
        "factorial",
    ] {
        assert!(note.contains(needle), "note missing {needle:?}: {note}");
    }

    for (input, cursor) in [
        ("binom(5, 2)", 0),
        ("binom(5, 2)", 2),
        ("choose(5, 2)", 0),
        ("factorial(5)", 0),
        ("multinomial(3, 1, 2)", 0),
        ("perm(5, 2)", 0),
        ("arrangements(5, 2)", 0),
        ("falling_factorial(5, 2)", 0),
        ("rising_factorial(5, 2)", 0),
        ("gamma(5)", 0),
        ("γ(5)", 0),
        ("2 * binom(5, 2)", 4),
    ] {
        assert_eq!(
            context_key(input, cursor),
            "combinatorics",
            "{input} at {cursor}"
        );
    }
    assert_eq!(context_key("sin(x)", 0), "functions");
    assert_eq!(context_key("x^2", 0), "quick_start");

    for (prefix, expected) in [
        ("bi", "binom"),
        ("cho", "choose"),
        ("fact", "factorial"),
        ("mult", "multinomial"),
        ("perm", "perm"),
        ("arr", "arrangements"),
        ("fall", "falling_factorial"),
        ("rising", "rising_factorial"),
        ("gam", "gamma"),
    ] {
        let c = completions(prefix, &[]);
        assert!(
            c.iter().any(|x| x.text == expected && !x.detail.is_empty()),
            "missing completion {expected} for prefix {prefix}"
        );
    }
    let all = completions("", &[]);
    for name in [
        "binom",
        "choose",
        "factorial",
        "multinomial",
        "perm",
        "arrangements",
        "falling_factorial",
        "rising_factorial",
        "gamma",
    ] {
        assert!(
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing completion {name}"
        );
    }
}

#[test]
fn readme_documents_combinatorics_and_factorials() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Combinatorics and factorials",
        "binom(5, 2)",
        "(5; 2)",
        "5!",
        "multinomial(3, 1, 2)",
        "perm(5, 2)",
        "falling_factorial",
        "rising_factorial",
        "gamma",
        "double factorial",
        "out of scope",
        "generalized",
        "exact",
        "binds tighter than",
        "precedence",
        "γ",
    ] {
        assert!(
            readme.contains(needle),
            "README missing combinatorics needle {needle:?}"
        );
    }
    assert!(
        !readme.contains("factorials are not implemented"),
        "README still has stale factorial note"
    );
}

#[test]
fn readme_documents_examples_and_formulas_browser() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Examples & Formulas browser",
        "Examples tab",
        "Curated physics Examples use built-in physical constants",
        "#fermi_coupling_constant",
        "#rydberg_constant_times_hc_in_ev",
        "Formulas tab",
        "header\n**Examples** button",
        "Browse examples",
        "Formula collection",
        "500+ independently written standard",
        "Graduate Particle & High-Energy Physics",
        "Standard Model",
        "QED",
        "QCD",
        "QFT",
        "Accelerator Physics",
        "Collider & HEP Phenomenology",
        "Add formula",
        "Edit",
        "Delete",
        "Copy LaTeX",
        "Copy Sage",
        "Copy Typst",
        "Insert into input",
        "does **not** auto-run",
        "replaces the current input text",
        "formulas.json",
        "formula_meta.json",
        "atomic",
        "built-in formulas",
        "read-only",
        "cannot be edited or deleted",
        "RaTeX",
        "Formula workbench",
        "output_symbol",
        "workbench_unavailable",
        "Substituted expression",
        "Calculate",
        "Insert into input",
        "units_conversions",
    ] {
        assert!(
            readme.contains(needle),
            "README missing examples/formulas documentation needle {needle:?}"
        );
    }
}

#[test]
fn readme_documents_transform_conventions_and_caveats() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Laplace and Fourier transforms",
        "laplace(1, t, s)",
        "laplace(exp(-a*t), t, s)",
        "inverse_laplace(1/(s + a), s, t)",
        "fourier(exp(-x^2), x, k)",
        "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
        "one-sided",
        "causal",
        "Heaviside",
        "physics",
        "non-unitary",
        "F(k)",
        "2π",
        "fresh",
        "declared symbolic constant",
        "SymPy",
        "Sage 10.10",
        "unsupported",
        "unevaluated",
        "sage:",
    ] {
        assert!(
            readme.contains(needle),
            "README missing transforms needle {needle:?}"
        );
    }
}

#[test]
fn readme_documents_pde_shortcut_and_first_order_limit() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Partial differential equations",
        "u_t + c*u_x == 0",
        "u_t == alpha*u_xx",
        "u_xx + u_yy == 0",
        "canonical",
        "x, y, z, t",
        "top-level",
        "v_0",
        "symbolic",
        "first-order",
        "only first-order PDEs are currently supported",
        "https://docs.sympy.org/latest/modules/solvers/pde.html",
    ] {
        assert!(
            readme.contains(needle),
            "README missing PDE documentation needle {needle:?}"
        );
    }
}

#[test]
fn distributions_help_entry_context_and_completions() {
    let entry = entry("distributions").expect("distributions help entry");
    assert_eq!(entry.title, "Probability distributions");
    assert_eq!(entry.category, "Statistics");
    assert!(
        (1..=4).contains(&entry.syntax.len()),
        "distributions syntax lines: {}",
        entry.syntax.len()
    );
    assert!(!entry.examples.is_empty());
    assert!(entry.examples.len() <= 12);
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
            "normal(0, 1, x)",
            "gaussian(0, sigma, 0)",
            "binomial(10, 1/2, 5)",
            "poisson(2, 3)",
            "exponential(2, x)",
            "uniform(0, 2, 1)",
            "geometric(1/2, 3)",
            "binomial_cdf(10, 1/2, 5)",
            "normal_cdf(0, 1, 0)",
            "normal_mean(0, sigma)",
            "normal_variance(0, sigma)",
            "normal_stddev(0, sigma)",
        ]
    );
    assert!(
        examples.iter().all(|input| !input.contains('+')),
        "distributions examples should each be a single call: {examples:?}"
    );
    for needle in [
        "normal(",
        "gaussian(",
        "binomial(",
        "poisson(",
        "exponential(",
        "uniform(",
        "geometric(",
        "binomial_cdf(",
        "normal_cdf(",
        "_mean(",
        "_variance(",
        "_stddev(",
    ] {
        assert!(
            examples.iter().any(|input| input.contains(needle)),
            "distributions examples missing `{needle}`: {examples:?}"
        );
    }
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!(
                "distributions example {:?} failed: {diags:?}",
                example.input
            )
        });
        assert!(!compiled.sage_code.trim().is_empty());
        assert!(compiled.latex.is_some());
    }
    let compiled = crate::mathlang::compile("binomial(10, 1/2, 5)").unwrap();
    assert_eq!(compiled.sage_code, "__localcas_dist_binomial__(10, 1/2, 5)");
    assert_eq!(
        compiled.latex.as_deref(),
        Some(r"\operatorname{binomial}\left(10,\ \frac{1}{2},\ 5\right)")
    );

    for needle in [
        "normal",
        "exp(-((x-mu)^2)/(2*sigma^2))",
        "erf",
        "binomial(n,k)",
        "p^k",
        "factorial(k)",
        "exp(-lambda*x)",
        "1/(b-a)",
        "(a+b)/2",
        "(b-a)^2/12",
        "p*(1-p)^(k-1)",
        "1-(1-p)^k",
        "(1-p)/p^2",
        "sqrt(1-p)/p",
    ] {
        assert!(
            entry.sage_equivalent.contains(needle),
            "distributions sage equivalent missing {needle:?}: {}",
            entry.sage_equivalent
        );
    }
    let note = entry.note.expect("distributions note");
    for needle in [
        "scalar",
        "PDF",
        "PMF",
        "gaussian",
        "alias",
        "normal_*",
        "gaussian_*",
        "binomial(n, p, k)",
        "binom",
        "choose",
        "Piecewise",
        "support",
        "x >= 0",
        "a <= x <= b",
        "k >= 1",
        "k >= 0",
        "CDF",
        "finite sum",
        "sum",
        "nonnegative integer",
        "symbolic",
        "lambda",
        "λ",
        "exact",
        "approx",
        "plots",
        "sampling",
        "rvs",
        "deferred",
        "friendly",
    ] {
        assert!(note.contains(needle), "note missing {needle:?}: {note}");
    }

    let all_names = [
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
    ];
    for name in all_names {
        assert_eq!(context_key(name, 0), "distributions", "context for {name}");
        assert_eq!(
            context_key(&format!("2 * {name}(0)"), 4),
            "distributions",
            "context inside expression for {name}"
        );
    }
    assert_eq!(context_key("normal(0, 1, x)", 4), "distributions");
    assert_eq!(context_key("poisson(λ, k)", 0), "distributions");
    assert_eq!(context_key("binom(5, 2)", 0), "combinatorics");
    assert_eq!(context_key("choose(5, 2)", 0), "combinatorics");
    assert_eq!(context_key("sin(x)", 0), "functions");
    assert_eq!(context_key("x^2", 0), "quick_start");

    for (prefix, expected) in [
        ("norm", "normal"),
        ("norm", "normal_cdf"),
        ("norm", "normal_mean"),
        ("norm", "normal_variance"),
        ("norm", "normal_stddev"),
        ("gau", "gaussian"),
        ("binom", "binomial"),
        ("binom", "binomial_cdf"),
        ("pois", "poisson"),
        ("expo", "exponential"),
        ("unif", "uniform"),
        ("geom", "geometric"),
    ] {
        let c = completions(prefix, &[]);
        assert!(
            c.iter().any(|x| x.text == expected && !x.detail.is_empty()),
            "missing completion {expected} for prefix {prefix}"
        );
    }
    let all = completions("", &[]);
    for name in all_names {
        assert!(
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing completion {name}"
        );
    }
}

#[test]
fn readme_documents_probability_distributions() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Probability distributions",
        "Statistics",
        "normal(0, 1, x)",
        "gaussian(0, sigma, 0)",
        "binomial(10, 1/2, 5)",
        "63/256",
        "poisson(2, 3)",
        "4/3*e^(-2)",
        "normal_cdf(0, 1, 0)",
        "binomial_cdf(10, 1/2, 5)",
        "319/512",
        "exponential(2, x)",
        "uniform(0, 2, 1)",
        "geometric(1/2, 3)",
        "normal_*",
        "gaussian_*",
        "support",
        "x >= 0",
        "a <= x <= b",
        "k >= 1",
        "k >= 0",
        "Piecewise",
        "finite sum",
        "symbolic Sage sum",
        "nonnegative integer",
        "binom(n, k)",
        "choose(n, k)",
        "binomial(n, p, k)",
        "lambda",
        "λ",
        "sampling",
        "rvs",
        "deferred",
        "scalar",
        "exact",
        "approx",
    ] {
        assert!(
            readme.contains(needle),
            "README missing probability distributions needle {needle:?}"
        );
    }
    assert!(
        !readme.contains("probability distributions are not implemented"),
        "README still has stale distribution note"
    );
}

#[test]
fn statmech_help_entry_context_and_completions() {
    let entry = entry("statmech").expect("statmech help entry");
    assert_eq!(entry.title, "Statistics and statistical mechanics");
    assert_eq!(entry.category, "Statistics");
    assert!(
        (1..=4).contains(&entry.syntax.len()),
        "statmech syntax lines: {}",
        entry.syntax.len()
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert!(examples.len() <= 12, "statmech examples: {examples:?}");
    assert_eq!(
        examples,
        vec![
            "mean([1, 2, 3, 4])",
            "variance([1, 2, 3, 4])",
            "stddev([1, 2, 3, 4])",
            "mean([x, y, z])",
            "boltzmann(E, T)",
            "fermi_dirac(0, 0, T)",
            "bose_einstein(E, mu, T)",
            "maxwell_boltzmann(m, T, v)",
            "partition([[0, 1], [1, 3]], T)",
            "T^2*d/dT ln(partition([[0, 1], [1, 3]], T))",
            "phi = const",
            "mean([phi, 1])",
        ]
    );
    for needle in [
        "mean(",
        "variance(",
        "stddev(",
        "boltzmann(",
        "fermi_dirac(",
        "bose_einstein(",
        "maxwell_boltzmann(",
        "partition(",
        "d/dT",
        "= const",
        "phi",
    ] {
        assert!(
            examples.iter().any(|input| input.contains(needle)),
            "statmech examples missing `{needle}`: {examples:?}"
        );
    }
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!(
                "statmech example {:?} failed to compile: {diags:?}",
                example.input
            )
        });
        assert!(!compiled.sage_code.trim().is_empty(), "{:?}", example.input);
        assert!(
            compiled.latex.is_some(),
            "{:?} missing latex",
            example.input
        );
    }
    let compiled = crate::mathlang::compile("mean([1, 2, 3, 4])").unwrap();
    assert_eq!(
        compiled.sage_code,
        "__localcas_stats_mean__(vector([1, 2, 3, 4]))"
    );
    assert_eq!(
        compiled.latex.as_deref(),
        Some(r"\operatorname{mean}\left(\begin{pmatrix} 1 \\ 2 \\ 3 \\ 4 \end{pmatrix}\right)")
    );

    for needle in [
        "mean",
        "variance",
        "stddev",
        "1/n",
        "population",
        "boltzmann",
        "exp(-E/T)",
        "fermi_dirac",
        "exp((E-mu)/T)",
        "bose_einstein",
        "maxwell_boltzmann",
        "sqrt(2/pi)",
        "(m/T)^(3/2)",
        "partition",
        "[energy, degeneracy]",
        "sum",
        "g_i",
        "exp(-E_i/T)",
        "k_B",
        "T^2",
        "ln Z",
        "d/dT",
    ] {
        assert!(
            entry.sage_equivalent.contains(needle),
            "statmech sage equivalent missing {needle:?}: {}",
            entry.sage_equivalent
        );
    }
    let note = entry.note.expect("statmech note");
    for needle in [
        "scalar",
        "mean",
        "variance",
        "stddev",
        "population",
        "1/n",
        "exact",
        "symbolic",
        "k_B = 1",
        "energy scale",
        "boltzmann",
        "fermi_dirac",
        "bose_einstein",
        "E > mu",
        "maxwell_boltzmann",
        "m > 0",
        "T > 0",
        "partition",
        "[energy, degeneracy]",
        "at least one",
        "T <= 0",
        "friendly",
        "worker survives",
        "approx",
        "plot",
        "symbolic constants",
        "phi = const",
        "maxwell_speed",
        "mean_energy",
        "expectation",
        "no distribution objects",
        "canonical average energy",
        "T^2",
        "d/dT",
        "ln Z",
    ] {
        assert!(
            note.contains(needle),
            "statmech note missing {needle:?}: {note}"
        );
    }

    let all_names = [
        "mean",
        "variance",
        "stddev",
        "boltzmann",
        "fermi_dirac",
        "bose_einstein",
        "maxwell_boltzmann",
        "partition",
    ];
    for name in all_names {
        assert_eq!(context_key(name, 0), "statmech", "context for {name}");
        assert_eq!(
            context_key(&format!("2 * {name}(1)"), 4),
            "statmech",
            "context inside expression for {name}"
        );
    }
    assert_eq!(context_key("boltzmann(ε, τ)", 0), "statmech");
    assert_eq!(context_key("partition([[0, 1]], T)", 0), "statmech");
    assert_eq!(context_key("binom(5, 2)", 0), "combinatorics");

    for (prefix, expected) in [
        ("mea", "mean"),
        ("var", "variance"),
        ("std", "stddev"),
        ("boltz", "boltzmann"),
        ("fermi", "fermi_dirac"),
        ("bose", "bose_einstein"),
        ("maxwell", "maxwell_boltzmann"),
        ("part", "partition"),
    ] {
        let c = completions(prefix, &[]);
        assert!(
            c.iter().any(|x| x.text == expected && !x.detail.is_empty()),
            "missing completion {expected} for prefix {prefix}"
        );
    }
    let all = completions("", &[]);
    for name in all_names {
        assert!(
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing completion {name}"
        );
    }
}

#[test]
fn readme_documents_statistics_and_statmech() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Statistics and statistical mechanics",
        "Statistics",
        "mean([1, 2, 3, 4])",
        "5/2",
        "variance([1, 2, 3, 4])",
        "5/4",
        "stddev([1, 2, 3, 4])",
        "sqrt(5)/2",
        "population variance",
        "1/n",
        "boltzmann(E, T)",
        "exp(-E/T)",
        "fermi_dirac(0, 0, T)",
        "1/2",
        "bose_einstein(E, mu, T)",
        "E > mu",
        "maxwell_boltzmann(m, T, v)",
        "m > 0",
        "T > 0",
        "sqrt(2/pi)",
        "partition([[0, 1], [1, 3]], T)",
        "1 + 3*exp(-1/T)",
        "T^2",
        "d/dT",
        "ln Z",
        "k_B = 1",
        "energy scale",
        "scalar",
        "friendly",
        "approx",
        "plot",
        "phi = const",
        "maxwell_speed",
        "mean_energy",
        "expectation",
        "deferred",
        "distribution objects",
    ] {
        assert!(
            readme.contains(needle),
            "README missing statistics/statmech needle {needle:?}"
        );
    }
}

#[test]
fn readme_documents_public_release_license_and_install_paths() {
    let readme = include_str!("../../README.md");
    for needle in [
        "GPL-3.0-or-later",
        "[`LICENSE`](LICENSE)",
        "${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE",
        "/usr/share/licenses/localcas/LICENSE",
        "Contributing and reporting issues",
    ] {
        assert!(
            readme.contains(needle),
            "README missing public release/license needle {needle:?}"
        );
    }
    let readme_normalized = readme.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        readme_normalized.contains("WITHOUT ANY WARRANTY"),
        "README missing GPL warranty disclaimer"
    );
}

#[test]
fn readme_documents_history_export() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Export",
        "calculation history",
        "PDF",
        "Typst",
        "LaTeX",
        "export_format",
        "export_typst_template",
        "export_latex_preamble",
        "export_clean",
        "Clean export (typeset only)",
        "LOCALCAS_HISTORY_BODY",
        "grape-suite",
        "MIT",
        "pandoc",
        "typst",
        "pdflatex",
        "XDG_DOWNLOAD_DIR",
        "$HOME/Downloads",
        "localcas-history-",
        "atomic",
        "\\Rightarrow",
        "Plot unavailable",
        "Uninstall",
        "invalid custom preamble is not detected",
        "pdflatex",
        "cross-process lock",
        "package cache",
        "localcas itself performs no network access",
    ] {
        assert!(
            readme.contains(needle),
            "README missing history export needle {needle:?}"
        );
    }
}

#[test]
fn solve_help_and_quick_start_document_top_level_equation_autosolve() {
    let solve = entry("solve").expect("solve help entry");
    assert!(
        solve
            .syntax
            .iter()
            .any(|line| line.contains("==") && line.contains("auto-solve")),
        "solve syntax: {:?}",
        solve.syntax
    );
    assert!(
        solve.summary.contains("==") || solve.summary.contains("auto-solve"),
        "solve summary: {}",
        solve.summary
    );
    let solve_examples: Vec<&str> = solve.examples.iter().map(|ex| ex.input).collect();
    assert!(
        solve_examples.contains(&"x^2 - 5x + 6 == 0"),
        "solve examples: {solve_examples:?}"
    );
    let compiled = crate::mathlang::compile("x^2 - 5x + 6 == 0").unwrap();
    assert_eq!(compiled.sage_code, "__localcas_solve_auto__(x**2-5*x+6==0)");
    let note = solve.note.expect("solve note");
    for needle in [
        "top-level",
        "==",
        "auto-solve",
        "a = 5",
        "solve(equation, x)",
        "solve([equations], [variables])",
        "symbolic constant",
        "unknown",
    ] {
        assert!(
            note.contains(needle),
            "solve note missing {needle:?}: {note}"
        );
    }

    let quick = quick_start();
    let quick_examples: Vec<&str> = quick.examples.iter().map(|ex| ex.input).collect();
    assert!(
        quick_examples.iter().any(|input| input.contains("==")),
        "Quick Start missing top-level == example: {quick_examples:?}"
    );
    assert!(
        quick.note.expect("quick_start note").contains("=="),
        "quick_start note should mention top-level == auto-solve"
    );

    assert_eq!(context_key("x^2 - 5x + 6 == 0", 0), "solve");
    assert_eq!(context_key("x^2 == -1", 8), "solve");
}

#[test]
fn readme_documents_semicolon_matrices_and_column_vectors() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "semicolon",
        "[1, 2; 3, 4]",
        "[1;2;3]",
        "[1,0,0;0,1,0;0,0,1]",
        "[1,0;0,1] * [x; y]",
        "[1, 2, 3]",
        "[[1, 2], [3, 4]]",
        "(n; k)",
        "column",
        "identity",
        "det([1, 2; 3, 4])",
        "inverse([1, 2; 3, 4])",
        "eigenvalues([2, -1; -1, 2])",
    ] {
        assert!(
            readme.contains(needle),
            "README missing semicolon matrix needle {needle:?}"
        );
    }
}

#[test]
fn readme_documents_top_level_equation_autosolve_shorthand() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "top-level",
        "auto-solve",
        "x^2 - 5x + 6 == 0",
        "x^2 == -1",
        "a = 5",
        "a = const",
        "solve(equation, x)",
        "solve([equations], [variables])",
        "symbolic constant",
        "__localcas_solve_auto__",
        "mixed",
        "extra",
    ] {
        assert!(
            readme.contains(needle),
            "README missing top-level equation needle {needle:?}"
        );
    }
}

#[test]
fn quick_start_help_documents_export_controls() {
    let note = quick_start().note.expect("quick_start note");
    for needle in [
        "Export",
        "PDF",
        "Typst",
        "LaTeX",
        "Settings",
        "Clean export",
        "LOCALCAS_HISTORY_BODY",
        "\\begin{document}",
        "preamble",
        "pdflatex",
        "compiler",
        "\\Rightarrow",
        "escaped",
        "plot",
        "background",
        "placeholder",
        "omitting",
        "package cache",
    ] {
        assert!(
            note.contains(needle),
            "quick_start note missing export needle {needle:?}"
        );
    }
}

#[test]
fn quick_start_and_functions_help_document_in_place_assist_and_keyboard_model() {
    let quick = quick_start();
    assert!(
        quick.summary.contains("picker")
            && quick.summary.contains("Tab")
            && quick.summary.contains("Ctrl+Space"),
        "quick_start summary should mention pickers, Ctrl+Space, and Tab: {}",
        quick.summary
    );
    let note = quick.note.expect("quick_start note");
    for needle in [
        "constants picker",
        "preferred short aliases",
        "#c",
        "#hbar",
        "#k_B",
        "#N_A",
        "specific alias rows",
        "fallback `#slug`",
        "friendly unavailable note",
        "`unit(`",
        "`to `",
        "`-> `",
        "9.81",
        "grouped by category",
        "dimension-compatible",
        "5 m to ",
        "100 km/h to ",
        "unknown dimensions",
        "signature",
        "description",
        "example",
        "contextual ranking",
        "`Enter` always evaluates",
        "`Up`/`Down`",
        "`Tab` or a mouse click",
        "`Ctrl+Space`",
        "`Shift+Tab`",
        "move keyboard focus",
        "`Esc` dismisses",
        "gated to the focused editor or an active popup",
        "ordinary typing never auto-opens",
        "Rail and Desk",
        "color schemes",
        "narrow windows",
    ] {
        assert!(
            note.contains(needle),
            "quick_start note missing in-place assist needle {needle:?}"
        );
    }

    let functions = entry("functions").expect("functions help entry");
    assert!(
        functions.summary.contains("signature")
            && functions.summary.contains("description")
            && functions.summary.contains("example"),
        "functions summary should mention enriched completion details: {}",
        functions.summary
    );
    let functions_note = functions.note.expect("functions note");
    for needle in [
        "signature",
        "description",
        "example",
        "contextually",
        "commands first at top level",
        "functions first in function contexts",
        "units first at unit positions",
        "constants after `#`",
        "Ordinary typing never opens",
        "`Ctrl+Space`",
        "`Tab`",
        "`Shift+Tab`",
        "move keyboard focus",
        "`Up`/`Down`",
        "`Enter`",
        "`Esc`",
        "gated to the focused editor or an active popup",
        "scheme-aware focus stroke",
        "Custom Desk history rows",
        "Rail and Desk",
        "color schemes",
        "narrow windows",
    ] {
        assert!(
            functions_note.contains(needle),
            "functions note missing completion/keyboard needle {needle:?}"
        );
    }
}

#[test]
fn prefix_plot_help_readme_context_and_completions() {
    let plot = entry("plot").expect("plot help entry");
    assert!(
        plot.syntax.contains(&"plot <expr> <lower> <upper>"),
        "plot syntax: {:?}",
        plot.syntax
    );
    assert!(
        plot.syntax.contains(&"plot <expr> <lower>..<upper>"),
        "plot syntax: {:?}",
        plot.syntax
    );
    let examples: Vec<&str> = plot.examples.iter().map(|ex| ex.input).collect();
    for expected in ["plot(sin(x))", "plot(x^2, x=-5..5)", "plot x^2 0 2"] {
        assert!(
            examples.contains(&expected),
            "plot examples missing {expected:?}: {examples:?}"
        );
    }
    let note = plot.note.expect("plot note");
    for needle in [
        "prefix",
        "lower",
        "upper",
        "bound atom",
        "parenthesized",
        "dimensionless",
        "unit",
        "free variable",
        "plot(expr, x=lower..upper)",
        "implicit multiplication",
        "top-level",
    ] {
        assert!(
            note.contains(needle),
            "plot note missing {needle:?}: {note}"
        );
    }
    for example in plot.examples {
        let compiled = crate::mathlang::compile(example.input)
            .unwrap_or_else(|diags| panic!("plot example {:?} failed: {diags:?}", example.input));
        assert_eq!(compiled.kind, crate::mathlang::CalculationKind::Plot);
    }

    let quick = quick_start();
    let quick_examples: Vec<&str> = quick.examples.iter().map(|ex| ex.input).collect();
    assert!(
        quick_examples.contains(&"plot x^2 0 2"),
        "Quick Start missing prefix plot example: {quick_examples:?}"
    );

    assert_eq!(context_key("plot x^2 0 2", 0), "plot");
    assert_eq!(context_key("plot x^2 0 2", 2), "plot");
    assert_eq!(context_key("plot x^2 0..2", 0), "plot");
    let completions = completions("plo", &[]);
    assert!(completions.iter().any(|item| item.text == "plot"
        && item.detail.contains("prefix")
        && item.detail.contains("plot(")));

    let readme = include_str!("../../docs/guide/notation-reference.md");
    for needle in [
        "plot x^2 0 2",
        "plot x^2 0..2",
        "plot sin(t)^2 -pi pi",
        "prefix",
        "lower",
        "upper",
        "bound atom",
        "parenthesized",
        "dimensionless",
        "free variable",
        "plot(expr, x=lower..upper)",
        "implicit multiplication",
        "top-level",
        "plot(x**2, (x, 0, 2), legend_label=\"x^2\")",
    ] {
        assert!(
            readme.contains(needle),
            "README missing prefix plot needle {needle:?}"
        );
    }
}

#[test]
fn readme_documents_builtin_and_physical_constants() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Built-in Sage constants",
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
        "infinity",
        r"\phi",
        r"\gamma_E",
        r"\log(2)",
        "phi = const",
        "approx(golden_ratio, 12)",
        "#c",
        "#g",
        "`#g` is `m/s^2`",
        "#hbar * #c",
        "#e / #m_e",
        "SciPy",
        "scipy.constants",
        "CODATA",
        "physical constant",
        "case-sensitive",
        "approximate",
        "no whitespace",
        "missing",
        "worker survives",
        "Collision",
        "NaN",
        "uppercase",
        "sampling",
    ] {
        assert!(
            readme.contains(needle),
            "README missing constants needle {needle:?}"
        );
    }
    assert!(
        !readme.contains("symbolic constants only support"),
        "README still has stale symbolic-constant note"
    );
}

#[test]
fn readme_documents_constants_catalog_tab_and_browser_actions() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Constants tab",
        "Constants catalog",
        "Examples, Formulas & Constants",
        "header Examples",
        "All",
        "Sage",
        "SciPy",
        "category",
        "unit",
        "search",
        "virtualized",
        "RaTeX",
        "stale-generation",
        "Loading",
        "unavailable",
        "Retry",
        "Refresh",
        "CODATA",
        "provenance",
        "uncertainty",
        "relative precision",
        "dimensionless",
        "Copy name",
        "Copy value",
        "Copy units",
        "Copy LaTeX",
        "Copy Sage",
        "Copy Python",
        "Insert into input",
        "does **not** auto-run",
        "missing SciPy",
        "no network",
        "worker generation",
        "static Sage",
        "third tab in the Examples, Formulas & Constants browser",
        "opened directly from the Help panel",
        "#speed_of_light_in_vacuum",
        "`#c` remains a supported input/search alias",
        "Infinity inserts bare `inf`",
    ] {
        assert!(
            readme.contains(needle),
            "README missing constants catalog needle {needle:?}"
        );
    }
    assert!(
        !readme.contains("#inf"),
        "README must not advertise `#inf` as a valid insert expression"
    );
}

#[test]
fn units_help_entry_context_and_completions() {
    let entry = entry("units").expect("units help entry");
    assert_eq!(entry.title, "Units and conversions");
    assert_eq!(entry.category, "Physics");
    assert!(
        !entry.summary.trim().is_empty(),
        "units summary must not be empty"
    );
    assert_eq!(
        entry.syntax.len(),
        4,
        "units entry should use four syntax lines"
    );
    assert!(entry.syntax.iter().all(|line| !line.trim().is_empty()));

    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    assert_eq!(
        examples,
        vec![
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
        ]
    );
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!(
                "units example {:?} failed to compile: {diags:?}",
                example.input
            )
        });
        assert!(
            !compiled.sage_code.trim().is_empty(),
            "units example {:?} compiled to empty Sage",
            example.input
        );
        assert!(
            compiled.latex.is_some(),
            "units example {:?} missing LaTeX preview",
            example.input
        );
    }

    for needle in [
        "__localcas_quantity__",
        "__localcas_unit__",
        "__localcas_convert__",
        "'m'",
        "'ft'",
        "'base'",
        "unit(",
    ] {
        assert!(
            entry.sage_equivalent.contains(needle),
            "units Sage equivalent missing {needle:?}: {}",
            entry.sage_equivalent
        );
    }

    let note = entry.note.expect("units note");
    for needle in [
        "collision",
        "5*m",
        "5 m",
        "unit(",
        "phi * unit(m)",
        "to",
        "->",
        "to base",
        "to optimal",
        "not implemented",
        "base",
        "SI base",
        "prefixes",
        "meters",
        "feet",
        "seconds",
        "km",
        "mm",
        "cm",
        "µm",
        "um",
        "nm",
        "MeV",
        "GeV",
        "kPa",
        "ns",
        "kWh",
        "min",
        "h",
        "day",
        "L",
        "ft",
        "in",
        "mph",
        "eV",
        "Å",
        "fm",
        "barn",
        "amu",
        "au",
        "ly",
        "pc",
        "bar",
        "atm",
        "torr",
        "mmHg",
        "cal",
        "kcal",
        "erg",
        "dyn",
        "G",
        "gauss",
        "Mx",
        "Oe",
        "deg",
        "rad",
        "arcmin",
        "arcsec",
        "sr",
        "rpm",
        "J/(kg K)",
        "m^2",
        "s^-1",
        "m^(1/2)",
        "m2",
        "s-1",
        "adjacent",
        "m 2",
        "whitespace",
        "Ω",
        "ohm",
        "°",
        "°C",
        "°F",
        "angle",
        "dimensionless",
        "affine",
        "Kelvin",
        "compound",
        "sin(90 deg)",
        "exp",
        "log",
        "sqrt(9 m^2)",
        "default",
        "SI base units",
        "16.40419948",
        "1.602176634e-19",
        "77",
        "LaTeX",
        "scientific notation",
        "10 significant digits",
        "approx",
        "N",
        "picker",
        "Tab",
        "9.81",
        "dimension-compatible",
        "100 km/h to",
        "grouped by category",
        "Enter",
        "`Up`/`Down`",
        "Esc",
        "both layouts",
        "narrow windows",
        "incompatible",
        "dimension",
        "non-scalar",
        "positioned",
        "friendly",
        "worker survives",
        "Sage",
        "constants",
        "#name",
        "#c",
        "#hbar",
        "#k_B",
        "#g",
        "#g * 2 kg to N",
        "#hbar * #c to eV nm",
        "#k_B * 300 K to eV",
        "s J",
        "J/K",
        "CODATA",
        "SciPy",
        "offline",
        "exact",
        "no network",
        "raw `sage:`",
        "copy Sage",
    ] {
        assert!(
            note.contains(needle),
            "units note missing {needle:?}: {note}"
        );
    }

    for (input, cursor) in [
        ("unit", 0),
        ("unit(m)", 0),
        ("unit(m)", 4),
        ("unit(m)", 5),
        ("unit(m/s^2)", 7),
        ("unit", 4),
        ("phi * unit(m)", 0),
        ("phi * unit(m)", 6),
        ("phi * unit(m)", 10),
        ("5 m", 0),
        ("5 m", 2),
        ("5 m", 3),
        ("5m", 0),
        ("9.81 m/s^2", 0),
        ("9.81 m/s^2", 7),
        ("5 m to ft", 0),
        ("5 m to ft", 3),
        ("5 m to ft", 5),
        ("5 m to ft", 9),
        ("5 m to base", 9),
        ("5 m to optimal", 9),
        ("50 mph -> km/h", 0),
        ("50 mph -> km/h", 3),
        ("50 mph -> km/h", 10),
        ("50 mph -> km/h", 14),
        ("5 ft + 2 in to m", 0),
        ("5 ft + 2 in to m", 9),
        ("5 ft + 2 in to m", 14),
        ("25 °C to °F", 0),
        ("25 °C to °F", 10),
        ("sqrt(9 m^2)", 7),
        ("sin(90 deg)", 4),
        ("sin(90 deg)", 8),
        ("#hbar * #c to eV nm", 11),
        ("#hbar * #c to eV nm", 14),
        ("#hbar * #c to eV nm", 18),
        ("#k_B * 300 K to eV", 10),
        ("5 m to", 5),
        ("d = 5 m to ft", 4),
        ("5 m * s", 5),
        ("5 m * sec(x)", 3),
    ] {
        assert_eq!(context_key(input, cursor), "units", "{input} at {cursor}");
    }
    // Collisions and existing context behavior are preserved.
    assert_eq!(context_key("5*m", 0), "quick_start");
    assert_eq!(context_key("5*m", 2), "quick_start");
    assert_eq!(context_key("m", 0), "quick_start");
    assert_eq!(context_key("x m", 0), "quick_start");
    assert_eq!(context_key("sin(90 deg)", 0), "functions");
    assert_eq!(context_key("2 sec(x)", 4), "functions");
    assert_eq!(context_key("2 min(1, 2)", 4), "quick_start");
    assert_eq!(context_key("#hbar * #c to eV nm", 0), "constants");
    assert_eq!(context_key("#hbar * #c to eV nm", 8), "constants");
    assert_eq!(context_key("#c to m/s", 0), "constants");
    assert_eq!(context_key("d = 5 m to ft", 0), "assignment");
    assert_eq!(context_key("lim x->0 sin(x)/x", 1), "limit");
    assert_eq!(context_key("d/dx (x^3 e^x)", 10), "constants");
    assert_eq!(context_key("laplace(sin(x), t, s)", 9), "functions");
    assert_eq!(context_key("x to y", 0), "quick_start");
    assert_eq!(context_key("to = 5", 0), "assignment");

    let completions_for_unit = completions("un", &[]);
    assert!(completions_for_unit
        .iter()
        .any(|x| x.text == "unit" && !x.detail.is_empty()));
    assert!(
        completions("", &[])
            .iter()
            .any(|x| x.text == "unit" && !x.detail.is_empty()),
        "unit completion missing"
    );
    for (prefix, expected) in [
        ("to", "to"),
        ("ba", "base"),
        ("mp", "mph"),
        ("de", "degC"),
        ("k", "kg"),
    ] {
        let c = completions(prefix, &[]);
        assert!(
            c.iter().any(|x| x.text == expected && !x.detail.is_empty()),
            "missing unit completion {expected} for prefix {prefix}"
        );
    }
    let all = completions("", &[]);
    for name in [
        "unit", "to", "base", "m", "kg", "s", "N", "J", "W", "Pa", "Hz", "eV", "MeV", "GeV", "km",
        "cm", "mm", "um", "nm", "ft", "in", "mi", "mph", "min", "h", "day", "L", "kWh", "deg",
        "rad", "degC", "degF", "Ω", "Å",
    ] {
        assert!(
            all.iter().any(|x| x.text == name && !x.detail.is_empty()),
            "missing unit completion {name}"
        );
    }
}

#[test]
fn integration_steps_help_entry_context_and_completions() {
    let entry = entry("int").expect("int help entry");
    assert!(
        entry
            .syntax
            .iter()
            .any(|line| line.starts_with("steps(int")),
        "int help syntax missing steps(...): {:?}",
        entry.syntax
    );
    assert!(
        entry.summary.contains("manualintegrate") || entry.summary.contains("steps"),
        "int summary should mention steps/manualintegrate: {:?}",
        entry.summary
    );
    let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
    for expected in ["int x^2 dx", "steps(int x^2 dx)", "steps(int 0..1 x^2 dx)"] {
        assert!(
            examples.contains(&expected),
            "int help examples missing {expected:?}: {examples:?}"
        );
    }
    for example in entry.examples {
        let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
            panic!(
                "int example {:?} failed to compile: {diags:?}",
                example.input
            )
        });
        assert!(!compiled.sage_code.trim().is_empty());
        assert!(compiled.latex.is_some());
    }
    let steps_indefinite = crate::mathlang::compile("steps(int x^2 dx)").expect("steps compile");
    assert_eq!(
        steps_indefinite.sage_code,
        "__localcas_integration_steps__(x**2, 'x', None, None)"
    );
    let steps_definite =
        crate::mathlang::compile("steps(int 0..1 x^2 dx)").expect("steps definite compile");
    assert_eq!(
        steps_definite.sage_code,
        "__localcas_integration_steps__(x**2, 'x', 0, 1)"
    );

    let note = entry.note.expect("int help note");
    for needle in [
        "steps(...)",
        "manualintegrate",
        "walkthrough",
        "substitution",
        "integration by parts",
        "friendly error",
        "int(...)",
        "simplify",
        "aligned",
        "Show steps",
        "Copy Sage",
        "__localcas_integration_steps__",
        "lower_or_None",
    ] {
        assert!(
            note.contains(needle),
            "int help note missing {needle:?}: {note}"
        );
    }

    for cursor in [0, 2, 6, 12] {
        assert_eq!(
            context_key("steps(int x^2 dx)", cursor),
            "int",
            "steps context at cursor {cursor}"
        );
    }
    for (input, cursor) in [("steps(int 0..1 x^2 dx)", 0), ("steps(int 0..1 x^2 dx)", 6)] {
        assert_eq!(context_key(input, cursor), "int", "{input} at {cursor}");
    }
    let completions_for_steps = completions("ste", &[]);
    assert!(
        completions_for_steps
            .iter()
            .any(|x| x.text == "steps" && !x.detail.is_empty()),
        "missing steps completion: {completions_for_steps:?}"
    );
    assert!(
        completions("", &[])
            .iter()
            .any(|x| x.text == "steps" && !x.detail.is_empty()),
        "missing steps completion in full list"
    );
}

#[test]
fn readme_documents_in_app_guide_and_canonical_sources() {
    let readme = include_str!("../../README.md");
    for needle in [
        "Guide and reference",
        "Guide & reference",
        "**Guide** tab",
        "in-app Guide",
        "docs/guide/",
        "offline",
        "canonical",
        "clickable",
        "without auto-running",
        "Search",
    ] {
        assert!(
            readme.contains(needle),
            "README missing guide documentation needle {needle:?}"
        );
    }
    for source in GUIDE_SOURCES {
        assert!(
            readme.contains(source.path),
            "README missing link to canonical guide source {}",
            source.path
        );
    }
}

#[test]
fn readme_and_guide_docs_document_guide_tab_help_entry_and_browser_title() {
    let readme = include_str!("../../README.md");
    for needle in [
        "Guide & reference",
        "Guide tab",
        "Examples, Formulas, Constants & Guide",
        "docs/guide/",
        "Help panel",
    ] {
        assert!(
            readme.contains(needle),
            "README missing in-app guide access needle {needle:?}"
        );
    }
    let guide_browser_doc = include_str!("../../docs/guide/browser-settings-export.md");
    for needle in [
        "Examples, Formulas, Constants & Guide",
        "Guide tab",
        "Guide & reference",
        "clickable examples",
    ] {
        assert!(
            guide_browser_doc.contains(needle),
            "browser guide document missing {needle:?}"
        );
    }
    let note = quick_start().note.expect("quick_start note");
    for needle in ["Guide tab", "Guide & reference"] {
        assert!(
            note.contains(needle),
            "quick_start note missing in-app guide entry needle {needle:?}"
        );
    }
}

#[test]
fn docs_and_help_document_compact_help_details_state_and_scope() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let compact_needles = [
        "compact",
        "category · backend",
        "wrapped summary",
        "primary actions",
        "guided tour",
        "up to two",
        "one native **details** disclosure collapsed by default",
        "enter/space",
        "visible focus",
        "accessible expanded state",
        "full syntax",
        "sage equivalent",
        "remaining examples",
        "template chips",
        "readable",
        "capability limits",
        "no duplicate capability",
        "resets collapsed",
        "same entry",
        "layout switches",
        "rail",
        "desk",
        "color schemes",
        "narrow windows",
        "f1 entry selection",
        "unchanged",
        "narrow help opens as a drawer with a close help button",
    ];
    let ui_docs = format!(
        "{}\n{}\n{}",
        include_str!("../../README.md"),
        include_str!("../../docs/guide/getting-started.md"),
        include_str!("../../docs/guide/browser-settings-export.md")
    );
    let docs: [(&str, String); 3] = [
        ("canonical UI docs", normalize(&ui_docs)),
        (
            "docs/guide/getting-started.md",
            normalize(include_str!("../../docs/guide/getting-started.md")),
        ),
        (
            "docs/guide/browser-settings-export.md",
            normalize(include_str!("../../docs/guide/browser-settings-export.md")),
        ),
    ];
    for (path, text) in &docs {
        for needle in compact_needles {
            assert!(
                text.contains(needle),
                "{path} missing compact Help documentation needle {needle:?}"
            );
        }
    }

    let adr = normalize(include_str!("../../docs/adr/0001-multiple-cas-backends.md"));
    for needle in [
        "compact help panel",
        "category · backend",
        "one native **details** disclosure collapsed by default",
        "readable support note",
        "capability limits",
        "no duplicate capability paragraph",
        "expanded **details**",
    ] {
        assert!(
            adr.contains(needle),
            "ADR missing compact Help documentation needle {needle:?}"
        );
    }

    let quick = normalize(quick_start().note.expect("quick_start note"));
    for needle in compact_needles {
        assert!(
            quick.contains(needle),
            "quick_start note missing compact Help needle {needle:?}"
        );
    }

    let stale_needles = [
        "all help sections expanded",
        "all sections expanded",
        "every help section expanded",
        "every section expanded",
        "expanded by default",
        "six collapsible sections",
        "six independent collapsible",
        "no details disclosure",
        "backend: sagemath",
        "backend: sympy",
    ];
    let mut corpus: Vec<(&str, String)> = docs.iter().map(|(p, t)| (*p, t.clone())).collect();
    corpus.push(("docs/adr/0001-multiple-cas-backends.md", adr));
    corpus.push(("quick_start note", quick));
    for (path, text) in corpus {
        for stale in stale_needles {
            assert!(
                !text.contains(stale),
                "{path} still contains stale Help layout wording {stale:?}"
            );
        }
    }
}

#[test]
fn readme_documents_integration_steps_walkthrough() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Step-by-step integration",
        "steps(int x^2 dx)",
        "steps(int 0..1 x^2 dx)",
        "steps(int x*exp(x) dx)",
        "manualintegrate",
        "Power rule",
        "substitution",
        "integration by parts",
        "friendly error",
        "try int(...) or simplify",
        "aligned",
        "Show steps",
        "__localcas_integration_steps__",
        "lower_or_None",
        "worker survives",
    ] {
        assert!(
            readme.contains(needle),
            "README missing integration steps needle {needle:?}"
        );
    }
}

#[test]
fn readme_documents_units_and_conversions() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    for needle in [
        "Units & conversions",
        "Units and conversions",
        "5 m to ft",
        "50 mph -> km/h",
        "5 ft + 2 in to m",
        "#g * 2 kg to N",
        "19.6133 N",
        "1 eV to J",
        "25 °C to °F",
        "1 kWh to MJ",
        "sqrt(9 m^2)",
        "sin(90 deg)",
        "#hbar * #c to eV nm",
        "#k_B * 300 K to eV",
        "phi * unit(m)",
        "unit(m)",
        "to base",
        "to optimal",
        "not implemented",
        "collision",
        "5*m",
        "meters",
        "feet",
        "seconds",
        "prefixes",
        "km",
        "µm",
        "μm",
        "Ω",
        "ohm",
        "Å",
        "°C",
        "°F",
        "min",
        "arcmin",
        "arcsec",
        "barn",
        "mmHg",
        "kWh",
        "J/(kg K)",
        "m^(1/2)",
        "m2",
        "s-1",
        "adjacent",
        "5 m 2",
        "affine",
        "Kelvin",
        "273.15 K",
        "77 degF",
        "16.40419948 ft",
        "1.602176634e-19 J",
        "10 significant digits",
        "scientific notation",
        "approx",
        "incompatible",
        "compound",
        "worker survives",
        "CODATA",
        "SciPy",
        "offline",
        "no network",
        "SI base",
        "exact",
        "__localcas_quantity__",
        "__localcas_unit__",
        "__localcas_convert__",
        "units and conversions",
        "Examples tab",
    ] {
        assert!(
            readme.contains(needle),
            "README missing units needle {needle:?}"
        );
    }
    assert!(
        !readme.contains("units and conversions are not implemented"),
        "README still has stale units note"
    );
}

#[test]
fn readme_and_guides_document_in_place_assist_and_keyboard_model() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme = canonical.as_str();
    let readme_lower = normalize(&readme.to_lowercase());
    for needle in [
        "in-place assist and completion",
        "constants picker",
        "preferred",
        "#c",
        "#hbar",
        "#k_b",
        "#n_a",
        "specific alias",
        "fallback",
        "#slug",
        "static sage",
        "unavailable note",
        "unit(",
        "to ",
        "-> ",
        "9.81",
        "dimension-compatible",
        "5 m to",
        "100 km/h to",
        "temperature",
        "unknown",
        "grouped by category",
        "signature",
        "description",
        "example",
        "contextual",
        "`enter` always evaluates",
        "up`/`down`",
        "`tab` or a mouse click",
        "`ctrl+space`",
        "`shift+tab`",
        "move keyboard focus",
        "`esc` dismisses",
        "escape handling is gated",
        "scheme-aware focus stroke",
        "focused custom desk history rows",
        "typing filters",
        "ordinary typing never",
        "rail",
        "desk",
        "color schemes",
        "narrow windows",
    ] {
        assert!(
            readme_lower.contains(needle),
            "README missing in-place assist needle {needle:?}"
        );
    }

    for (path, doc, needles) in [
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            &[
                "constants picker",
                "unit picker",
                "signature, description, and example",
                "contextually",
                "`enter` always evaluates",
                "up`/`down`",
                "`tab` or a mouse click",
                "`ctrl+space`",
                "`shift+tab`",
                "move keyboard focus",
                "`esc` dismisses",
                "gated to the focused editor or an active popup",
                "scheme-aware focus stroke",
                "ordinary typing never opens",
                "rail",
                "desk",
                "color schemes",
                "narrow windows",
            ][..],
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
            &[
                "constants picker",
                "preferred conventional short alias",
                "#c",
                "#hbar",
                "#k_b",
                "#n_a",
                "specific alias row",
                "fallback `#slug`",
                "friendly unavailable note",
                "unit pickers",
                "`unit(`",
                "`to `",
                "`-> `",
                "9.81",
                "grouped by category",
                "dimension-compatible",
                "5 m to",
                "100 km/h to",
                "temperature",
                "cannot be inferred",
                "signature, description, and example",
                "`enter` always evaluates",
                "up`/`down`",
                "`tab` or a mouse click",
                "`ctrl+space`",
                "`shift+tab`",
                "move keyboard focus",
                "`esc` dismisses",
                "gated to the focused editor or an active popup",
                "ordinary typing never opens",
                "narrow windows",
            ][..],
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
            &[
                "keyboard shortcuts",
                "`enter` evaluates",
                "`esc` dismisses the tour",
                "up`/`down` move the highlighted suggestion",
                "`ctrl+space` opens the completion/unit assist",
                "`shift+tab` selects the previous row",
                "with no popup open, `tab`/`shift+tab` move keyboard focus",
                "scheme-aware focus stroke",
                "gated to the focused editor or an active popup",
                "typing filters an open list",
                "ordinary typing never auto-opens completion",
                "constants picker on `#`",
                "unit pickers after `unit(`",
                "9.81",
                "signature/description/example",
                "rail",
                "desk",
                "color schemes",
                "narrow windows",
                "clamp horizontally",
            ][..],
        ),
    ] {
        let lower = normalize(&doc.to_lowercase());
        for needle in needles {
            assert!(
                lower.contains(needle),
                "{path} missing in-place assist needle {needle:?}"
            );
        }
    }

    let stale_needles = [
        "tab-only",
        "tab only",
        "tab cycles",
        "cycle the completion",
        "open/cycle",
        "tab-driven",
        "tab opens the completion",
        "tab opens the unit",
        "tab opens the popup",
        "tab opens or accepts",
        "tab to open completions",
        "tab when none is open",
        "explicit `tab` at a unit",
        "explicit `tab`",
        "tab/click accepts",
        "sole candidate is accepted immediately",
        "completion popup is tab-only",
        "functions inside calls",
        "functions first inside call arguments",
        "functions first in call arguments",
    ];
    let mut docs: Vec<(&str, &str)> = vec![("canonical docs", readme)];
    docs.extend(
        GUIDE_SOURCES
            .iter()
            .map(|source| (source.path, source.markdown)),
    );
    for (path, text) in docs {
        let lower = normalize(&text.to_lowercase());
        for stale in stale_needles {
            assert!(
                !lower.contains(stale),
                "{path} still contains stale completion wording {stale:?}"
            );
        }
    }
    for key in ["quick_start", "constants", "units", "functions"] {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key} help entry"));
        let text = normalize(
            &format!(
                "{} {} {}",
                entry.summary,
                entry.note.unwrap_or_default(),
                entry.syntax.join(" ")
            )
            .to_lowercase(),
        );
        for stale in stale_needles {
            assert!(
                !text.contains(stale),
                "help entry {key} still contains stale completion wording {stale:?}"
            );
        }
    }
}

#[test]
fn docs_and_agents_document_editor_tab_focus_ctrl_space_and_custom_row_focus() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let agents = normalize(include_str!("../../AGENTS.md"));
    for needle in [
        "editor_event_filter",
        "tab: popup_open",
        "no one-frame trap",
        "native egui traversal",
        "`ctrl+space` opens the existing explicit ranked assist popup",
        "escape routing is gated to the focused editor or an active popup",
        "paint_row_focus",
        "row_focus_stroke_width = 2.0",
        "scheme accent for unselected focus",
        "selection text color for selected focus",
        "native widgets keep native egui focus visuals",
    ] {
        assert!(
            agents.contains(needle),
            "AGENTS.md missing editor Tab focus/Ctrl+Space/custom-row focus needle {needle:?}"
        );
    }

    for (path, doc) in [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
        (
            "docs/guide/syntax-and-operators.md",
            include_str!("../../docs/guide/syntax-and-operators.md"),
        ),
    ] {
        let text = normalize(doc);
        for needle in [
            "ctrl+space",
            "shift+tab",
            "move keyboard focus",
            "popup is open",
            "focused editor or an active popup",
        ] {
            assert!(
                text.contains(needle),
                "{path} missing editor Tab focus/Ctrl+Space needle {needle:?}"
            );
        }
    }

    let browser = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    for needle in [
        "focused custom desk history rows and custom browser rows",
        "scheme-aware focus stroke",
        "selected-row text contrast",
        "native widgets use native egui focus visuals",
    ] {
        assert!(
            browser.contains(needle),
            "docs/guide/browser-settings-export.md missing custom-row focus needle {needle:?}"
        );
    }
    let canonical = crate::help::test_support::canonical_docs();
    let readme = normalize(&canonical);
    for needle in [
        "focused custom desk history rows and custom browser rows",
        "scheme-aware focus stroke",
    ] {
        assert!(
            readme.contains(needle),
            "canonical docs missing custom-row focus needle {needle:?}"
        );
    }

    for stale in [
        "explicit `tab` at a unit",
        "tab opens the completion",
        "tab opens the unit",
        "tab opens the popup",
        "tab opens or accepts",
        "tab to open completions",
        "tab when none is open",
    ] {
        for (path, doc) in [
            (
                "canonical docs",
                crate::help::test_support::canonical_docs().leak() as &str,
            ),
            ("AGENTS.md", include_str!("../../AGENTS.md")),
            (
                "docs/guide/getting-started.md",
                include_str!("../../docs/guide/getting-started.md"),
            ),
            (
                "docs/guide/browser-settings-export.md",
                include_str!("../../docs/guide/browser-settings-export.md"),
            ),
            (
                "docs/guide/constants-and-units.md",
                include_str!("../../docs/guide/constants-and-units.md"),
            ),
            (
                "docs/guide/raw-sage-and-diagnostics.md",
                include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
            ),
            (
                "docs/guide/syntax-and-operators.md",
                include_str!("../../docs/guide/syntax-and-operators.md"),
            ),
        ] {
            assert!(
                !normalize(doc).contains(stale),
                "{path} still contains stale Tab wording {stale:?}"
            );
        }
    }
}

#[test]
fn docs_and_help_document_accessible_rows_status_truncation_and_header_notices() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .replace('-', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let core_docs: [(&str, &str); 6] = [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        ("AGENTS.md", include_str!("../../AGENTS.md")),
        (
            "docs/adr/0001-multiple-cas-backends.md",
            include_str!("../../docs/adr/0001-multiple-cas-backends.md"),
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
    ];
    for (path, raw) in core_docs {
        let text = normalize(raw);
        for needle in [
            "accesskit",
            "selected state",
            "visual child labels under a hidden accessibility subtree",
            "scheme aware focus stroke",
            "space/enter",
            "text click",
            "non color only",
            "… pending",
            "● result",
            "▲ plot",
            "× error",
            "○ cancelled",
            "role::status",
            "error: <message>",
            "status: <detail>",
            "desk result header",
            "desk result header and desk history rows",
            "status/detail only",
            "raw sage preview",
            "rail history input",
            "inline help strip",
            "at most 24 px",
            "fixed height examples",
            "load →",
            "copy typst failed: <message>",
            "manifest errors (n)",
            "⚠ warning:",
            "dismiss replay warning",
            "error status pills",
            "open settings by click, enter, or space",
            "non error",
            "accessibility description",
            "rail compact",
            "help compact",
        ] {
            assert!(
                text.contains(needle),
                "{path} missing accessible rows/status/truncation/notices needle {needle:?}"
            );
        }
        for stale in ["hidden visual child labels", "result/value", "value/result"] {
            assert!(
                !text.contains(stale),
                "{path} contains stale accessible wording {stale:?}"
            );
        }
    }

    for (path, raw) in [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        ("AGENTS.md", include_str!("../../AGENTS.md")),
        (
            "docs/adr/0001-multiple-cas-backends.md",
            include_str!("../../docs/adr/0001-multiple-cas-backends.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
    ] {
        let text = normalize(raw);
        for needle in [
            "accessible_row_info",
            "accessible_row_child",
            "role::listitem",
            "role::button",
        ] {
            assert!(
                text.contains(needle),
                "{path} missing accessible row implementation/semantics needle {needle:?}"
            );
        }
    }

    let constants = normalize(include_str!("../../docs/guide/constants-and-units.md"));
    for needle in [
        "inline help strip",
        "hover tooltip and accessibility description",
        "inert",
        "single row",
        "at most 24 px",
        "accesskit roles",
        "explicit selected state",
        "visual child labels under a hidden accessibility subtree",
        "desk result header and desk history rows",
        "text click non selection",
        "non color only",
        "… pending",
        "● result",
        "▲ plot",
        "× error",
        "○ cancelled",
    ] {
        assert!(
            constants.contains(needle),
            "docs/guide/constants-and-units.md missing accessible/truncation needle {needle:?}"
        );
    }

    let backends = normalize(include_str!("../../docs/guide/backends.md"));
    for needle in [
        "error status pills are focusable/clickable",
        "open settings by click, enter, or space",
        "accessibility description",
        "settings/manifest/replay notices wrap below the top header row",
        "⚠ warning:",
        "dismiss",
    ] {
        assert!(
            backends.contains(needle),
            "docs/guide/backends.md missing status/notice needle {needle:?}"
        );
    }

    let quick = normalize(quick_start().note.expect("quick_start note"));
    for needle in [
        "accesskit roles",
        "full labels/descriptions",
        "visual child labels under a hidden accessibility subtree",
        "desk result header and desk history rows",
        "desk and rail expose accessible role::status",
        "selected state",
        "scheme aware focus stroke",
        "space/enter",
        "text click",
        "non color only",
        "… pending",
        "● result",
        "▲ plot",
        "× error",
        "○ cancelled",
        "role::status",
        "error: <message>",
        "status: <detail>",
        "inline help strip",
        "at most 24 px",
        "copy typst failed: <message>",
        "⚠ warning:",
        "dismiss replay warning",
        "error status pills",
        "open settings by click/enter/space",
        "rail compact reservations",
        "help compact layout",
    ] {
        assert!(
            quick.contains(needle),
            "quick_start note missing accessible/status/notice needle {needle:?}"
        );
    }

    let functions = normalize(
        entry("functions")
            .expect("functions entry")
            .note
            .expect("functions note"),
    );
    for needle in [
        "accesskit roles",
        "full untruncated labels",
        "explicit selected state",
        "visual child labels under a hidden accessibility subtree",
        "space/enter",
        "text click",
        "scheme aware focus stroke",
        "inline help strip",
        "hover tooltip and accessibility description",
        "inert and single row",
        "at most 24 px",
    ] {
        assert!(
            functions.contains(needle),
            "functions note missing accessible/truncation needle {needle:?}"
        );
    }

    for (key, entry_text) in [
        (
            "units",
            normalize(
                entry("units")
                    .expect("units entry")
                    .note
                    .expect("units note"),
            ),
        ),
        (
            "constants",
            normalize(
                entry("constants")
                    .expect("constants entry")
                    .note
                    .expect("constants note"),
            ),
        ),
    ] {
        for needle in [
            "inline help strip",
            "hover tooltip and accessibility description",
            "inert and single row",
            "at most 24 px",
        ] {
            assert!(
                entry_text.contains(needle),
                "{key} note missing inline-help disclosure needle {needle:?}"
            );
        }
    }

    let raw_note = normalize(
        entry("raw_sage")
            .expect("raw_sage entry")
            .note
            .expect("raw_sage note"),
    );
    for needle in [
        "raw sage previews",
        "hover tooltip and accessibility description",
        "non color only",
        "… pending",
        "● result",
        "▲ plot",
        "× error",
        "○ cancelled",
        "role::status",
        "⚠ warning:",
        "dismiss",
        "error status pills",
        "open settings with full detail in tooltip and accessibility description",
    ] {
        assert!(
            raw_note.contains(needle),
            "raw_sage note missing status/notification needle {needle:?}"
        );
    }
}

#[test]
fn docs_and_help_document_usage_ranked_completions_skeletons_and_reset() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let skeleton_docs: [(&str, &str); 6] = [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/syntax-and-operators.md",
            include_str!("../../docs/guide/syntax-and-operators.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
        (
            "docs/adr/0001-multiple-cas-backends.md",
            include_str!("../../docs/adr/0001-multiple-cas-backends.md"),
        ),
    ];
    for (path, raw) in skeleton_docs {
        let doc = normalize(raw);
        for exact in [
            "int  dx",
            "`d/dx `",
            "`solve(, x)`",
            "`plot(, x=-5..5)`",
            "duplicate `dx` guard",
        ] {
            assert!(
                raw.contains(exact),
                "{path} missing exact skeleton documentation needle {exact:?}"
            );
        }
        for needle in ["duplicate `dx` guard", "preserv", "auto-evaluat"] {
            assert!(
                doc.contains(needle),
                "{path} missing skeleton documentation needle {needle:?}"
            );
        }
    }

    let feature_docs: [(&str, &str); 5] = [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
        (
            "docs/adr/0001-multiple-cas-backends.md",
            include_str!("../../docs/adr/0001-multiple-cas-backends.md"),
        ),
    ];
    for (path, raw) in feature_docs {
        let doc = normalize(raw);
        for needle in [
            "usage-ranked",
            "frequency",
            "recency",
            "context tier",
            "capability filtering",
            "duplicate `dx` guard",
            "solve(, x)",
            "plot(, x=-5..5)",
            "usage.json",
            "reset completion usage",
            "auto-evaluat",
            "worker",
            "network",
        ] {
            assert!(
                doc.contains(needle),
                "{path} missing usage/completion documentation needle {needle:?}"
            );
        }
    }

    let syntax = normalize(include_str!("../../docs/guide/syntax-and-operators.md"));
    for needle in [
        "int dx",
        "`d/dx `",
        "`solve(, x)`",
        "`plot(, x=-5..5)`",
        "duplicate `dx` guard",
        "usage ranking",
        "reset",
    ] {
        assert!(
            syntax.contains(needle),
            "syntax guide missing completion skeleton/usage needle {needle:?}"
        );
    }

    let backends = normalize(include_str!("../../docs/guide/backends.md"));
    for needle in [
        "usage-ranked",
        "capability",
        "no backend-specific completion ui branches",
        "unknown entries stay visible",
        "no worker or network calls",
        "usage.json",
        "reset completion usage",
        "never auto-evaluate",
    ] {
        assert!(
            backends.contains(needle),
            "backends guide missing completion documentation needle {needle:?}"
        );
    }

    let constants = normalize(include_str!("../../docs/guide/constants-and-units.md"));
    for needle in [
        "usage-ranked",
        "capability-filtered",
        "dedicated `#` and unit/conversion pickers",
        "never mix stale or unsupported entries",
    ] {
        assert!(
            constants.contains(needle),
            "constants guide missing completion documentation needle {needle:?}"
        );
    }

    let quick = quick_start();
    assert!(
        quick.summary.contains("usage-ranked")
            && quick.summary.contains("skeletons")
            && quick.summary.contains("Tab"),
        "quick_start summary missing usage-ranked completion/skeleton wording: {}",
        quick.summary
    );
    let quick_note = quick.note.expect("quick_start note");
    assert!(
        quick_note.contains("int  dx")
            && quick_note.contains("duplicate `dx` guard")
            && quick_note.contains("`d/dx `"),
        "quick_start note missing exact skeleton/guard wording"
    );
    let quick_text = normalize(&format!("{} {}", quick.summary, quick_note));
    for needle in [
        "usage-ranked",
        "frequency",
        "recency",
        "context tier",
        "capability filtering",
        "duplicate `dx` guard",
        "solve(, x)",
        "plot(, x=-5..5)",
        "usage.json",
        "reset completion usage",
        "auto-evaluat",
        "worker",
        "network",
        "ordinary typing never auto-opens",
    ] {
        assert!(
            quick_text.contains(needle),
            "quick_start help missing usage/completion needle {needle:?}"
        );
    }

    let functions = entry("functions").expect("functions help entry");
    assert!(
        functions.summary.contains("usage-ranked")
            && functions.summary.contains("capability filtering")
            && functions.summary.contains("insertion skeletons"),
        "functions summary missing usage/completion wording: {}",
        functions.summary
    );
    let functions_note = functions.note.expect("functions note");
    assert!(
        functions_note.contains("int  dx")
            && functions_note.contains("duplicate `dx` guard")
            && functions_note.contains("`d/dx `"),
        "functions note missing exact skeleton/guard wording"
    );
    let functions_text = normalize(&format!("{} {}", functions.summary, functions_note));
    for needle in [
        "usage-ranked",
        "frequency",
        "recency",
        "context tier",
        "capability filtering",
        "duplicate `dx` guard",
        "solve(, x)",
        "plot(, x=-5..5)",
        "usage.json",
        "reset completion usage",
        "auto-evaluat",
        "worker",
        "network",
        "ordinary typing never opens",
        "commands first at top level",
        "session variables and mathematical constants first inside call arguments",
        "functions first in function contexts",
        "units first at unit positions",
        "constants after `#`",
    ] {
        assert!(
            functions_text.contains(needle),
            "functions help missing usage/completion needle {needle:?}"
        );
    }
}

const INLINE_HELP_DOC_LINES: &[&str] = &[
    "mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])",
    "normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)",
    "#c — speed of light in vacuum · 299792458 m s^-1",
    "m — length (metre) · prefixable unit",
];

fn inline_help_doc_test_catalog() -> crate::constants::ConstantsCatalog {
    use crate::sage::protocol::{ConstantEntry, Response};
    let response = Response::Constants {
        id: 1,
        ok: true,
        available: true,
        codata: Some("CODATA 2022".into()),
        entries: vec![ConstantEntry {
            name: "speed_of_light_in_vacuum".into(),
            title: "speed of light in vacuum".into(),
            aliases: vec!["c".into(), "speed_of_light".into()],
            scipy_key: "speed of light in vacuum".into(),
            value: "299792458.0".into(),
            unit: "m s^-1".into(),
            uncertainty: "0.0".into(),
            relative_uncertainty: "0.0".into(),
        }],
        error: None,
    };
    crate::constants::ConstantsCatalog::from_response(response).expect("fixture catalog")
}

#[test]
fn inline_help_documented_examples_match_resolver_output() {
    let catalog = inline_help_doc_test_catalog();
    let cases: [(&str, usize, &str); 4] = [
        ("mean([1, 2, 3, 4])", 2, INLINE_HELP_DOC_LINES[0]),
        ("normal(0, 1, x)", 3, INLINE_HELP_DOC_LINES[1]),
        ("#c ", 1, INLINE_HELP_DOC_LINES[2]),
        ("5 m", 3, INLINE_HELP_DOC_LINES[3]),
    ];
    for (input, cursor, expected) in cases {
        let help = crate::assist::inline_help(input, cursor, &catalog)
            .unwrap_or_else(|| panic!("expected inline help for {input:?} at {cursor}"));
        assert_eq!(
            help.text, expected,
            "documented inline help example drifted for {input:?}"
        );
        assert_eq!(help.text(), expected);
    }
}

#[test]
fn docs_and_help_document_inline_help_strip() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme_raw = canonical.as_str();
    let readme = normalize(&readme_raw.to_lowercase());
    for needle in [
        "inline help strip",
        "on or immediately adjacent",
        "recognized command, function, constant, or unit",
        "canonical name/token",
        "signature",
        "concise description",
        "compile-checked example",
        "value, and units",
        "prefixable/unit marker",
        "read-only",
        "never inserts or replaces input",
        "steals focus",
        "submits",
        "disappears",
        "off the token",
        "truncates with an ellipsis",
        "narrow windows",
        "rail",
        "desk",
        "active light/dark/editor color schemes",
        "raw `sage:`",
        "meanings",
        "full contextual help panel",
    ] {
        assert!(
            readme.contains(needle),
            "README missing inline help needle {needle:?}"
        );
    }
    for line in INLINE_HELP_DOC_LINES {
        assert!(
            readme_raw.contains(line),
            "README missing exact inline help example {line:?}"
        );
    }

    let guide_checks: [(&str, &str, &[&str], &[&str]); 4] = [
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            &[
                "inline help strip",
                "on or immediately adjacent",
                "recognized command, function, constant, or unit",
                "signature, concise description, and compile-checked example",
                "value, and units",
                "prefixable/unit marker",
                "read-only",
                "never inserts or replaces input",
                "steals focus",
                "submits",
                "moving the cursor off the token hides it",
                "truncates with an ellipsis",
                "narrow windows",
                "rail",
                "desk",
                "color schemes",
                "f1/help",
                "full contextual help panel",
                "raw `sage:`",
                "meanings",
            ],
            &[
                INLINE_HELP_DOC_LINES[0],
                INLINE_HELP_DOC_LINES[1],
                INLINE_HELP_DOC_LINES[2],
                INLINE_HELP_DOC_LINES[3],
            ],
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
            &[
                "inline help strip",
                "on or immediately adjacent to a recognized constant or unit",
                "canonical token, description, and value with units",
                "prefixable/unit marker",
                "read-only",
                "never inserts text",
                "steals focus",
                "submits",
                "disappears when the cursor moves off the token",
                "truncates with an ellipsis",
                "narrow windows",
                "rail and desk",
                "color schemes",
                "f1/help",
                "full contextual help panel",
                "raw `sage:`",
                "meanings",
                "scipy is unavailable",
            ],
            &[INLINE_HELP_DOC_LINES[2], INLINE_HELP_DOC_LINES[3]],
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
            &[
                "inline help strip",
                "on or immediately adjacent",
                "recognized command, function, constant, or unit",
                "canonical name/token",
                "signature, concise description, and compile-checked example",
                "constant value/units",
                "prefixable marker",
                "truncates with an ellipsis",
                "narrow windows",
                "disappears off-token",
                "never inserts text, steals focus, or submits",
                "inert",
                "f1 or help",
                "full contextual help panel",
                "rail and desk",
                "color schemes",
            ],
            &[
                INLINE_HELP_DOC_LINES[0],
                INLINE_HELP_DOC_LINES[1],
                INLINE_HELP_DOC_LINES[2],
                INLINE_HELP_DOC_LINES[3],
            ],
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
            &[
                "inline help strip",
                "suppresses the inline help strip",
                "never shows the inline help strip",
                "read-only",
            ],
            &[],
        ),
    ];
    for (path, doc_raw, needles, exact_lines) in guide_checks {
        let lower = normalize(&doc_raw.to_lowercase());
        for needle in needles {
            assert!(
                lower.contains(needle),
                "{path} missing inline help needle {needle:?}"
            );
        }
        for line in exact_lines {
            assert!(
                doc_raw.contains(line),
                "{path} missing exact inline help example {line:?}"
            );
        }
    }

    let quick = quick_start();
    let quick_text =
        normalize(&format!("{} {}", quick.summary, quick.note.unwrap_or_default()).to_lowercase());
    for needle in [
        "inline help strip",
        "read-only",
        "single-line",
        "recognized command/function/constant/unit",
        "at the cursor",
        "never inserts text",
        "steals focus",
        "submits",
        "disappears off-token",
        "f1/help",
        "full contextual help panel",
    ] {
        assert!(
            quick_text.contains(needle),
            "quick_start help missing inline help needle {needle:?}"
        );
    }

    let entry_checks: [(&str, &[&str], &[&str]); 3] = [
        (
            "functions",
            &[
                "inline help strip",
                "read-only",
                "never inserts or replaces text",
                "steals focus",
                "submits",
                "disappears when the cursor leaves the token",
                "truncates with an ellipsis",
                "narrow windows",
                "rail and desk",
                "active color schemes",
                "f1/help",
                "full contextual help panel",
            ],
            &[
                INLINE_HELP_DOC_LINES[0],
                INLINE_HELP_DOC_LINES[1],
                INLINE_HELP_DOC_LINES[2],
                INLINE_HELP_DOC_LINES[3],
            ],
        ),
        (
            "units",
            &[
                "inline help strip",
                "read-only",
                "never inserts or replaces text",
                "steals focus",
                "submits",
                "disappears when the cursor leaves the token",
                "truncates with an ellipsis",
                "narrow windows",
                "rail and desk",
                "active color schemes",
                "f1/help",
                "full contextual help panel",
                "prefixable unit",
                "`· unit`",
                "5 m",
                "unit(m)",
            ],
            &[INLINE_HELP_DOC_LINES[3]],
        ),
        (
            "constants",
            &[
                "inline help strip",
                "read-only",
                "never inserts or replaces text",
                "steals focus",
                "submits",
                "disappears when the cursor moves off the token",
                "truncates with an ellipsis",
                "narrow windows",
                "rail and desk",
                "active color schemes",
                "f1/help",
                "full contextual help panel",
                "static sage constants",
                "scipy is unavailable",
            ],
            &[INLINE_HELP_DOC_LINES[2]],
        ),
    ];
    for (key, needles, exact_lines) in entry_checks {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key} help entry"));
        let note = entry.note.unwrap_or_default();
        let text = normalize(&format!("{} {}", entry.summary, note).to_lowercase());
        for needle in needles {
            assert!(
                text.contains(needle),
                "help entry {key} missing inline help needle {needle:?}"
            );
        }
        for line in exact_lines {
            assert!(
                note.contains(line),
                "help entry {key} missing exact inline help example {line:?}"
            );
        }
    }

    let stale_needles = [
        "no inline help",
        "inline help is not implemented",
        "inline help strip is interactive",
        "inline help strip is editable",
        "inline help replaces f1",
        "inline help replaces the help panel",
        "inline help inserts text",
        "clicking the inline help strip inserts",
        "inline help opens a popup",
        "inline help steals focus",
    ];
    let mut docs: Vec<(&str, String)> = vec![
        ("canonical docs", readme_raw.to_string()),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md").to_string(),
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md").to_string(),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md").to_string(),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md").to_string(),
        ),
    ];
    for (path, text) in docs.drain(..) {
        let lower = normalize(&text.to_lowercase());
        for stale in stale_needles {
            assert!(
                !lower.contains(stale),
                "{path} still contains stale inline help wording {stale:?}"
            );
        }
    }
    for key in ["quick_start", "constants", "units", "functions"] {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key} help entry"));
        let text = normalize(
            &format!(
                "{} {} {}",
                entry.summary,
                entry.note.unwrap_or_default(),
                entry.syntax.join(" ")
            )
            .to_lowercase(),
        );
        for stale in stale_needles {
            assert!(
                !text.contains(stale),
                "help entry {key} still contains stale inline help wording {stale:?}"
            );
        }
    }
}

#[test]
fn docs_and_help_document_result_card_next_steps_and_conversion_picker() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme_raw = canonical.as_str();
    let readme = normalize(&readme_raw.to_lowercase());
    for needle in [
        "result-card next steps",
        "next steps",
        "successful `outcome::value` result cards",
        "rail history cards",
        "desk result card",
        "wrapped",
        "derived from the input ast only",
        "no extra worker",
        "must compile",
        "tooltip",
        "show steps",
        "guided tour first, then an open result-card",
        "before the result-card **convert to…** picker",
        "plot(x^2 - 1, x=-5..5)",
        "d/dx (x^2 - 1)",
        "int (x^2 - 1) dx",
        "x^2 - 1 == 0",
        "differentiate",
        "integrate",
        "solve = 0",
        "single-character differential variable",
        "multi-character",
        "convert to…",
        "compatible-unit picker",
        "searchable",
        "grouped by category",
        "dimension-compatible",
        "signature, description,",
        "example hover metadata",
        "escape dismisses the picker",
        "without clearing editor input",
        "diagnostics",
        "assist popup",
        "focus",
        "outside click",
        "toggle",
        "entry invalidation",
        "narrow",
        "rail",
        "desk",
        "color schemes",
        "hidden",
        "pending",
        "cancelled",
        "error",
        "plot",
        "raw `sage:`",
        "no valid",
        "worker error",
        "worker survives",
        "singular",
        "det([1,2;3,4])",
        "inverse([1,2;3,4])",
        "eigenvalues([1,2;3,4])",
        "transpose([1,2;3,4])",
        "transpose([1;2;3])",
        "non-square",
        "square matrices",
        "unit-free",
    ] {
        assert!(
            readme.contains(needle),
            "README missing result-card next-steps needle {needle:?}"
        );
    }

    let guide_checks: [(&str, &str, &[&str]); 7] = [
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            &[
                "next steps",
                "plot",
                "differentiate",
                "integrate",
                "solve = 0",
                "x^2 - 1",
                "convert to…",
                "compatible-unit picker",
                "searchable",
                "grouped by category",
                "hidden",
                "pending/cancelled/error/plot/raw",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "escape",
                "outside click",
                "toggle",
                "entry invalidation",
                "narrow rail and desk",
                "color schemes",
                "show steps",
                "worker survives",
                "worker error",
                "derived from the input ast only",
                "guided tour first, then an open result-card",
                "without clearing editor input or the assist/completion popup",
                "then the assist/completion popup, then clears",
            ],
        ),
        (
            "docs/guide/calculus-and-steps.md",
            include_str!("../../docs/guide/calculus-and-steps.md"),
            &[
                "next steps",
                "wrap",
                "plot",
                "differentiate",
                "integrate",
                "solve = 0",
                "plot(x^2 - 1, x=-5..5)",
                "d/dx (x^2 - 1)",
                "int (x^2 - 1) dx",
                "x^2 - 1 == 0",
                "single-character differential variable",
                "multi-character",
                "derived from the parsed input ast only",
                "must compile",
                "show steps",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "hidden",
                "pending/cancelled/error/plot/raw",
                "worker survives",
                "narrow rail and desk",
                "color schemes",
            ],
        ),
        (
            "docs/guide/algebra-solve-systems.md",
            include_str!("../../docs/guide/algebra-solve-systems.md"),
            &[
                "next steps",
                "solve = 0",
                "expr == 0",
                "x^2 - 1 == 0",
                "exactly one free variable",
                "derived from the input ast only",
                "show no scalar solve action",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "worker survives",
            ],
        ),
        (
            "docs/guide/vectors-matrices.md",
            include_str!("../../docs/guide/vectors-matrices.md"),
            &[
                "next steps",
                "known unit-free shape",
                "square matrices",
                "non-square",
                "det([1,2;3,4])",
                "inverse([1,2;3,4])",
                "eigenvalues([1,2;3,4])",
                "transpose([1,2;3,4])",
                "transpose([1;2;3])",
                "assignment",
                "right-hand side",
                "tooltip",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "worker survives",
                "singular",
                "hidden",
                "wrap",
                "narrow rail and desk",
                "color schemes",
                "show steps",
            ],
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
            &[
                "next steps",
                "convert to…",
                "compatible-unit picker",
                "searchable",
                "grouped by category",
                "dimension-compatible",
                "signature/description/example",
                "escape",
                "without clearing editor input",
                "assist popup",
                "outside click",
                "toggle",
                "entry invalidation",
                "new submission",
                "selection change",
                "narrow",
                "rail and desk",
                "color schemes",
                "unknown dimensions",
                "no compatible",
                "worker survives",
                "editor input",
                "diagnostics",
                "focus",
                "show steps",
                "guided tour first, then an open result-card",
                "without clearing editor input or the editor assist popup",
                "then the assist/completion popup, then clears input",
            ],
        ),
        (
            "docs/guide/plots-and-numerics.md",
            include_str!("../../docs/guide/plots-and-numerics.md"),
            &[
                "next steps",
                "plot",
                "plot(x^2 - 1, x=-5..5)",
                "plot(t^2, t=-5..5)",
                "plot(θ^2 - 1, θ=-5..5)",
                "actual free variable",
                "plot entries themselves",
                "hidden",
                "zero or multiple free variables",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "wrapped",
                "narrow rail and desk",
                "color schemes",
                "worker survives",
                "worker error",
            ],
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
            &[
                "next steps",
                "show steps",
                "convert to…",
                "compatible-unit",
                "searchable",
                "grouped by category",
                "escape",
                "narrow",
                "rail and desk",
                "color schemes",
                "editor input",
                "worker survives",
                "guided tour first, then an open result-card",
                "without clearing editor input or the assist/completion popup",
                "then the assist/completion popup, then clears",
            ],
        ),
    ];
    for (path, doc_raw, needles) in guide_checks {
        let lower = normalize(&doc_raw.to_lowercase());
        for needle in needles {
            assert!(
                lower.contains(needle),
                "{path} missing next-steps documentation needle {needle:?}"
            );
        }
    }

    let help_checks: [(&str, &[&str]); 6] = [
        (
            "quick_start",
            &[
                "result cards",
                "show steps",
                "next steps",
                "convert to…",
                "picker",
                "guided tour first, then an open result-card",
                "without clearing editor input or the assist/completion popup",
                "then the assist/completion popup, then clears input",
            ],
        ),
        (
            "int",
            &[
                "next steps",
                "show steps",
                "plot",
                "differentiate",
                "integrate",
                "solve = 0",
                "single-character differential variable",
                "editor input",
                "worker survives",
                "hidden",
            ],
        ),
        (
            "matrices",
            &[
                "next steps",
                "det",
                "inverse",
                "eigenvalues",
                "transpose",
                "square matrices",
                "non-square",
                "tooltip",
                "editor input",
                "worker survives",
                "narrow",
                "color schemes",
            ],
        ),
        (
            "solve",
            &[
                "solve = 0",
                "next steps",
                "x^2 - 1 == 0",
                "editor input",
                "worker survives",
            ],
        ),
        (
            "plot",
            &[
                "next steps",
                "plot(expr, var=-5..5)",
                "actual free variable",
                "plot outcomes themselves show no",
                "editor input",
                "worker survives",
                "narrow",
            ],
        ),
        (
            "units",
            &[
                "convert to…",
                "compatible-unit picker",
                "searchable",
                "grouped by category",
                "dimension-compatible",
                "escape",
                "editor input",
                "assist popup",
                "outside click",
                "narrow",
                "rail and desk",
                "color schemes",
                "worker survives",
                "show steps",
            ],
        ),
    ];
    for (key, needles) in help_checks {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key} help entry"));
        let text = normalize(
            &format!(
                "{} {} {}",
                entry.summary,
                entry.note.unwrap_or_default(),
                entry.syntax.join(" ")
            )
            .to_lowercase(),
        );
        for needle in needles {
            assert!(
                text.contains(needle),
                "help entry {key} missing next-steps needle {needle:?}"
            );
        }
    }

    for key in ["quick_start", "functions", "constants", "units"] {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key} help entry"));
        let note = normalize(&entry.note.unwrap_or_default().to_lowercase());
        assert!(
            note.contains("open result-card `convert to…` picker"),
            "help entry {key} must document result-card Convert to… picker Esc precedence"
        );
    }

    let stale_needles = [
        "next steps are not implemented",
        "no next steps",
        "next steps replace",
        "next steps clear the editor",
        "show steps replaces the editor",
        "show steps clears the editor",
        "convert picker clears the editor",
        "tour first, then the assist/completion popup",
        "tour, then the assist/completion popup",
        "tour or assist/completion popup first",
        "clears the input (or dismisses the guided tour",
        "before clearing input or a completion popup",
        "dismisses the popup first, then clears input",
        "dismisses the popup first and clears input",
        "dismisses the popup before clearing input",
        "to dismiss the popup before clearing input",
        "dismisses the picker before clearing input",
    ];
    for (path, text) in [
        ("canonical docs", readme_raw.to_string()),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md").to_string(),
        ),
        (
            "docs/guide/calculus-and-steps.md",
            include_str!("../../docs/guide/calculus-and-steps.md").to_string(),
        ),
        (
            "docs/guide/algebra-solve-systems.md",
            include_str!("../../docs/guide/algebra-solve-systems.md").to_string(),
        ),
        (
            "docs/guide/vectors-matrices.md",
            include_str!("../../docs/guide/vectors-matrices.md").to_string(),
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md").to_string(),
        ),
        (
            "docs/guide/plots-and-numerics.md",
            include_str!("../../docs/guide/plots-and-numerics.md").to_string(),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md").to_string(),
        ),
    ] {
        let lower = normalize(&text.to_lowercase());
        for stale in stale_needles {
            assert!(
                !lower.contains(stale),
                "{path} still contains stale next-steps wording {stale:?}"
            );
        }
    }

    for entry in all_entries() {
        let text = format!("{} {}", entry.summary, entry.note.unwrap_or_default());
        let lower = normalize(&text.to_lowercase());
        for stale in stale_needles {
            assert!(
                !lower.contains(stale),
                "help entry {} still contains stale wording {stale:?}",
                entry.key
            );
        }
    }

    // Keep documented labels and derived examples synced to the pure API.
    let mut all_docs = String::new();
    all_docs.push_str(readme_raw);
    for doc in documents() {
        all_docs.push_str(&doc.plain_text());
        all_docs.push('\n');
    }
    let all_docs = normalize(&all_docs.to_lowercase());
    for input in [
        "x^2 - 1",
        "t^2",
        "θ^2 - 1",
        "theta^2 - 1",
        "[1,2;3,4]",
        "[1;2;3]",
        "5 m",
    ] {
        let actions = crate::assist::next_step_actions(input);
        assert!(
            !actions.is_empty(),
            "representative next-step input `{input}` must derive actions"
        );
        for action in actions {
            let label = action.label().to_lowercase();
            assert!(
                all_docs.contains(&label),
                "docs missing documented Next steps label {label:?} for `{input}`"
            );
            if let crate::assist::NextStepAction::Submit { input: derived, .. } = action {
                if matches!(input, "x^2 - 1" | "[1,2;3,4]" | "[1;2;3]") {
                    let derived = normalize(&derived.to_lowercase());
                    assert!(
                        all_docs.contains(&derived),
                        "docs missing derived next-step input {derived:?} for `{input}`"
                    );
                }
            }
        }
    }
    assert!(
        all_docs.contains(&normalize(
            &crate::assist::conversion_input("5 m", "ft").to_lowercase()
        )),
        "docs missing derived conversion input `5 m to ft`"
    );
}

#[test]
fn documented_quick_fix_labels_and_examples_match_pure_helpers_and_compile() {
    crate::help::test_support::assert_documented_quick_fixes_match_helpers();

    // Valid assignments stay untouched even if a stray inline diagnostic is
    // passed to the quick-fix engine.
    let catalog = crate::help::test_support::fixture_catalog();
    let inline_diagnostic = crate::mathlang::diagnostics::Diagnostic {
        span: crate::mathlang::diagnostics::Span::new(0, 1),
        message: "unexpected `=`".to_string(),
        hint: None,
    };
    assert!(
        crate::assist::quick_fixes_for_diagnostics("x = 4", &[inline_diagnostic], &catalog)
            .is_empty(),
        "valid assignment must not get inline quick fixes even with a stray diagnostic"
    );
}

#[test]
fn docs_and_help_document_quick_fixes_and_reject_stale_wording() {
    use super::test_support;

    let canonical = crate::help::test_support::canonical_docs();
    let readme_raw = canonical.as_str();
    let readme = test_support::normalize(&readme_raw.to_lowercase());
    for needle in test_support::README_QUICK_FIX_NEEDLES {
        assert!(
            readme.contains(needle),
            "README missing quick-fix needle {needle:?}"
        );
    }
    for needle in test_support::README_QUICK_FIX_BEHAVIOR_NEEDLES {
        assert!(
            readme.contains(needle),
            "README missing quick-fix behavior needle {needle:?}"
        );
    }

    test_support::assert_guide_quick_fix_needles();

    let help_checks: [(&str, &[&str]); 7] = [
        (
            "quick_start",
            &[
                "quick fixes",
                "inline diagnostic and error-card buttons",
                "copy sage",
                "exact token/span",
                "refresh preview and diagnostics",
                "focus the editor",
                "never auto-evaluate",
                "submit",
                "change history",
                "selection",
                "tooltips",
                "native keyboard-accessible",
                "deterministic",
                "deduplicated",
                "capped at three per rule",
                "no new worker calls",
                "dependencies",
                "narrow windows",
                "rail/desk",
                "color schemes",
                "raw `sage:`",
                "valid assignments",
                "phi = const",
                "explicit `solve(...)`",
                "`unit(fot)`",
                "replace fot with ft",
                "replace simplfy with simplify",
                "replace with #c",
                "add )",
                "use == to solve",
                "replace s with m",
                "solve for x",
                "solve for y",
                "#sped_of_light",
            ],
        ),
        (
            "solve",
            &[
                "quick fixes",
                "use == to solve",
                "x^2 == 4",
                "solve for x",
                "solve for y",
                "solve(x + y == 3, x)",
                "solve(x + y == 3, y)",
                "valid assignments",
                "phi = const",
                "explicit `solve(...)`",
                "zero-unknown",
                "exact token/span",
                "refreshes preview and diagnostics",
                "focuses the editor",
                "does not auto-evaluate",
                "submit",
                "change history",
                "change selection",
                "tooltips",
                "deterministic",
                "deduplicated",
                "capped at three per rule",
                "no new worker calls",
                "dependencies",
                "narrow windows",
                "rail and desk",
                "color schemes",
                "raw `sage:` suppresses all quick fixes",
                "copy sage",
            ],
        ),
        (
            "constants",
            &[
                "quick fixes for constants",
                "replace with #c",
                "#spe",
                "#sped_of_light",
                "active loaded constants catalog",
                "active constants catalog is unavailable",
                "raw `sage:`",
                "exact token/span",
                "refreshes preview and diagnostics",
                "focuses the editor",
                "without auto-evaluating",
                "submitting",
                "changing history",
                "changing selection",
                "hover tooltips",
                "native keyboard-accessible",
                "deterministic",
                "deduplicated",
                "capped at three per rule",
                "no new worker calls",
                "dependencies",
                "narrow windows",
                "rail and desk",
                "color schemes",
                "valid assignments",
                "phi = const",
                "explicit `solve(...)`",
            ],
        ),
        (
            "units",
            &[
                "quick fixes for units and conversions",
                "quick-fix buttons",
                "inline",
                "error result cards",
                "copy sage",
                "replace fot with ft",
                "replace kgg with kg",
                "replace with #c",
                "replace s with m",
                "replace s with km",
                "replace s with cm",
                "dimension-compatible",
                "target span",
                "exact token/span",
                "refreshes preview and diagnostics",
                "focuses the editor",
                "without auto-evaluating",
                "submitting",
                "changing history",
                "changing selection",
                "hover tooltips",
                "native keyboard-accessible",
                "deterministic",
                "deduplicated",
                "capped at three per rule",
                "no new worker calls",
                "dependencies",
                "narrow windows",
                "rail and desk",
                "color schemes",
                "raw `sage:` suppresses all quick fixes",
                "valid assignments",
                "phi = const",
                "explicit `solve(...)`",
            ],
        ),
        (
            "functions",
            &[
                "quick fixes for functions and commands",
                "replace simplfy with simplify",
                "simplfy(x)",
                "simplify(x)",
                "exact function-name span",
                "help command/function registry",
                "deterministic",
                "deduplicated",
                "capped at three per rule",
                "exact token/span",
                "refreshes preview and diagnostics",
                "focuses the editor",
                "without auto-evaluating",
                "submitting",
                "changing history",
                "changing selection",
                "hover tooltip",
                "native keyboard-accessible",
                "narrow windows",
                "rail and desk",
                "color schemes",
                "no new worker calls",
                "dependencies",
                "raw `sage:` suppresses all quick fixes",
                "valid assignments",
            ],
        ),
        (
            "raw_sage",
            &[
                "raw `sage:` input suppresses all quick fixes",
                "inline diagnostic buttons",
                "error-card buttons",
                "inline help strip",
                "replace fot with ft",
                "use == to solve",
                "replace simplfy with simplify",
                "replace s with m",
                "solve for x",
                "replace with #c",
                "exact token/span",
                "refreshes preview and diagnostics",
                "focuses the editor",
                "without auto-evaluating",
                "submitting",
                "changing history",
                "changing selection",
                "hover tooltips",
                "enter or submit",
            ],
        ),
        (
            "assignment",
            &[
                "never touch valid assignments",
                "phi = const",
                "explicit `solve(...)`",
                "use == to solve",
                "x^2 = 4",
                "x^2 == 4",
                "exact token/span",
                "refreshes preview and diagnostics",
                "focuses the editor",
                "does not auto-evaluate",
                "submit",
                "change history",
                "change selection",
                "tooltip",
                "deterministic",
                "deduplicated",
                "capped at three per rule",
                "no new worker calls",
                "dependencies",
                "narrow windows",
                "rail and desk",
                "color schemes",
                "raw `sage:` suppresses all quick fixes",
            ],
        ),
    ];
    for (key, needles) in help_checks {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key} help entry"));
        let text = test_support::normalize(
            &format!(
                "{} {} {}",
                entry.summary,
                entry.note.unwrap_or_default(),
                entry.syntax.join(" ")
            )
            .to_lowercase(),
        );
        for needle in needles {
            assert!(
                text.contains(needle),
                "help entry {key} missing quick-fix needle {needle:?}"
            );
        }
    }

    test_support::assert_no_stale_quick_fix_wording();
}

fn backend_feature_labels(capabilities: &crate::cas::BackendCapabilities) -> Vec<&'static str> {
    crate::cas::BackendFeature::ALL
        .iter()
        .filter(|feature| capabilities.supports(**feature))
        .map(|feature| feature.label())
        .collect()
}

#[test]
fn documented_capability_table_matches_backend_capabilities() {
    use crate::cas::{BackendCapabilities, BackendFeature};

    let readme = include_str!("../../docs/guide/backends.md");
    let heading = "### Capability table\n";
    let start = readme
        .find(heading)
        .expect("README must contain a Capability table section");
    let rest = &readme[start + heading.len()..];
    let end = rest
        .find("\n### ")
        .or_else(|| rest.find("\n## "))
        .unwrap_or(rest.len());
    let body = &rest[..end];

    let sage = BackendCapabilities::sage();
    let sympy = BackendCapabilities::sympy();
    let maxima = BackendCapabilities::maxima();
    let qalculate = BackendCapabilities::qalculate();
    let pari_gp = BackendCapabilities::pari_gp();
    let octave = crate::cas::load_manifest(crate::cas::OCTAVE_MANIFEST_TOML)
        .expect("GNU Octave manifest validates")
        .capabilities
        .to_backend_capabilities(crate::cas::BackendId::custom("octave").expect("octave id"));
    let julia = crate::cas::load_manifest(crate::cas::JULIA_MANIFEST_TOML)
        .expect("Julia manifest validates")
        .capabilities
        .to_backend_capabilities(crate::cas::BackendId::custom("julia").expect("julia id"));
    let mut seen = HashSet::new();
    for line in body.lines() {
        let line = line.trim();
        if !line.starts_with('|') {
            continue;
        }
        if line.contains("---") || line.contains("| Capability |") {
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        assert_eq!(cells.len(), 8, "capability row must have 8 columns: {line}");
        let feature = BackendFeature::ALL
            .iter()
            .copied()
            .find(|feature| feature.label() == cells[0])
            .unwrap_or_else(|| panic!("unknown capability row label: {:?}", cells[0]));
        assert!(seen.insert(feature), "duplicate capability row: {line}");
        assert_eq!(
            cells[1] == "yes",
            sage.supports(feature),
            "SageMath support drifts from BackendCapabilities::sage() for {feature:?}"
        );
        assert_eq!(
            cells[2] == "yes",
            sympy.supports(feature),
            "SymPy support drifts from BackendCapabilities::sympy() for {feature:?}"
        );
        assert_eq!(
            cells[3] == "yes",
            maxima.supports(feature),
            "Maxima support drifts from BackendCapabilities::maxima() for {feature:?}"
        );
        assert_eq!(
            cells[4] == "yes",
            qalculate.supports(feature),
            "Qalculate! support drifts from BackendCapabilities::qalculate() for {feature:?}"
        );
        assert_eq!(
            cells[5] == "yes",
            pari_gp.supports(feature),
            "PARI/GP support drifts from BackendCapabilities::pari_gp() for {feature:?}"
        );
        assert_eq!(
            cells[6] == "yes",
            octave.supports(feature),
            "GNU Octave support drifts from the built-in Octave manifest for {feature:?}"
        );
        assert_eq!(
            cells[7] == "yes",
            julia.supports(feature),
            "Julia support drifts from the built-in Julia manifest for {feature:?}"
        );
        assert!(
            matches!(cells[1], "yes" | "no")
                && matches!(cells[2], "yes" | "no")
                && matches!(cells[3], "yes" | "no")
                && matches!(cells[4], "yes" | "no")
                && matches!(cells[5], "yes" | "no")
                && matches!(cells[6], "yes" | "no")
                && matches!(cells[7], "yes" | "no"),
            "support cells must be yes/no: {line}"
        );
    }
    assert_eq!(
        seen.len(),
        BackendFeature::ALL.len(),
        "README capability table must list every BackendFeature"
    );

    let maxima_start = readme
        .find("### Maxima limitations")
        .expect("README must document Maxima limitations");
    let maxima_body = &readme[maxima_start..];
    let maxima_end = maxima_body.find("\n### ").unwrap_or(maxima_body.len());
    let maxima_limitations = test_support::normalize(&maxima_body[..maxima_end]);
    for feature in BackendFeature::ALL
        .iter()
        .filter(|feature| !maxima.supports(**feature))
    {
        let label = test_support::normalize(feature.label());
        assert!(
            maxima_limitations.contains(&label),
            "README Maxima limitations missing unavailable feature label {:?}",
            feature.label()
        );
    }

    let qalculate_start = readme
        .find("### Qalculate! limitations")
        .expect("README must document Qalculate! limitations");
    let qalculate_body = &readme[qalculate_start..];
    let qalculate_end = qalculate_body
        .find("\n### ")
        .unwrap_or(qalculate_body.len());
    let qalculate_limitations = test_support::normalize(&qalculate_body[..qalculate_end]);
    for feature in BackendFeature::ALL
        .iter()
        .filter(|feature| !qalculate.supports(**feature))
    {
        let label = test_support::normalize(feature.label());
        assert!(
            qalculate_limitations.contains(&label),
            "README Qalculate! limitations missing unavailable feature label {:?}",
            feature.label()
        );
    }

    let pari_start = readme
        .find("### PARI/GP limitations")
        .expect("README must document PARI/GP limitations");
    let pari_body = &readme[pari_start..];
    let pari_end = pari_body.find("\n### ").unwrap_or(pari_body.len());
    let pari_limitations = test_support::normalize(&pari_body[..pari_end]);
    for feature in BackendFeature::ALL
        .iter()
        .filter(|feature| !pari_gp.supports(**feature))
    {
        let label = test_support::normalize(feature.label());
        assert!(
            pari_limitations.contains(&label),
            "README PARI/GP limitations missing unavailable feature label {:?}",
            feature.label()
        );
    }

    let octave_start = readme
        .find("### GNU Octave limitations")
        .expect("README must document GNU Octave limitations");
    let octave_body = &readme[octave_start..];
    let octave_end = octave_body.find("\n### ").unwrap_or(octave_body.len());
    let octave_limitations = test_support::normalize(&octave_body[..octave_end]);
    for feature in BackendFeature::ALL
        .iter()
        .filter(|feature| !octave.supports(**feature))
    {
        let label = test_support::normalize(feature.label());
        assert!(
            octave_limitations.contains(&label),
            "README GNU Octave limitations missing unavailable feature label {:?}",
            feature.label()
        );
    }

    let julia_start = readme
        .find("### Julia limitations")
        .expect("README must document Julia limitations");
    let julia_body = &readme[julia_start..];
    let julia_end = julia_body.find("\n### ").unwrap_or(julia_body.len());
    let julia_limitations = test_support::normalize(&julia_body[..julia_end]);
    for feature in BackendFeature::ALL
        .iter()
        .filter(|feature| !julia.supports(**feature))
    {
        let label = test_support::normalize(feature.label());
        assert!(
            julia_limitations.contains(&label),
            "README Julia limitations missing unavailable feature label {:?}",
            feature.label()
        );
    }

    let guide = include_str!("../../docs/guide/backends.md");
    let parse_list = |prefix: &str| -> Vec<&str> {
        guide
            .lines()
            .find_map(|line| line.strip_prefix(prefix))
            .unwrap_or_else(|| panic!("backends guide missing bullet `{prefix}`"))
            .trim_end_matches('.')
            .split(", ")
            .collect()
    };
    let documented_sage = parse_list("- SageMath supports: ");
    let documented_sympy = parse_list("- SymPy supports: ");
    let documented_sympy_unsupported = parse_list("- SymPy does not support: ");
    let documented_maxima = parse_list("- Maxima supports: ");
    let documented_maxima_unsupported = parse_list("- Maxima does not support: ");
    let documented_qalculate = parse_list("- Qalculate supports: ");
    let documented_qalculate_unsupported = parse_list("- Qalculate does not support: ");
    let documented_pari = parse_list("- PARI/GP supports: ");
    let documented_pari_unsupported = parse_list("- PARI/GP does not support: ");
    let documented_octave = parse_list("- GNU Octave supports: ");
    let documented_octave_unsupported = parse_list("- GNU Octave does not support: ");
    let documented_julia = parse_list("- Julia supports: ");
    let documented_julia_unsupported = parse_list("- Julia does not support: ");
    assert_eq!(
        documented_sage,
        backend_feature_labels(&sage),
        "backends guide SageMath capability list drifts from BackendCapabilities::sage()"
    );
    assert_eq!(
        documented_sympy,
        backend_feature_labels(&sympy),
        "backends guide SymPy capability list drifts from BackendCapabilities::sympy()"
    );
    let expected_unsupported: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| !sympy.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    assert_eq!(
        documented_sympy_unsupported, expected_unsupported,
        "backends guide SymPy unavailable list drifts from BackendCapabilities::sympy()"
    );
    assert_eq!(
        documented_maxima,
        backend_feature_labels(&maxima),
        "backends guide Maxima capability list drifts from BackendCapabilities::maxima()"
    );
    let expected_maxima_unsupported: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| !maxima.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    assert_eq!(
        documented_maxima_unsupported, expected_maxima_unsupported,
        "backends guide Maxima unavailable list drifts from BackendCapabilities::maxima()"
    );
    assert_eq!(
        documented_qalculate,
        backend_feature_labels(&qalculate),
        "backends guide Qalculate! capability list drifts from BackendCapabilities::qalculate()"
    );
    let expected_qalculate_unsupported: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| !qalculate.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    assert_eq!(
        documented_qalculate_unsupported, expected_qalculate_unsupported,
        "backends guide Qalculate! unavailable list drifts from BackendCapabilities::qalculate()"
    );
    assert_eq!(
        documented_pari,
        backend_feature_labels(&pari_gp),
        "backends guide PARI/GP capability list drifts from BackendCapabilities::pari_gp()"
    );
    let expected_pari_unsupported: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| !pari_gp.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    assert_eq!(
        documented_pari_unsupported, expected_pari_unsupported,
        "backends guide PARI/GP unavailable list drifts from BackendCapabilities::pari_gp()"
    );
    assert_eq!(
        documented_octave,
        backend_feature_labels(&octave),
        "backends guide GNU Octave capability list drifts from the built-in Octave manifest"
    );
    let expected_octave_unsupported: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| !octave.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    assert_eq!(
        documented_octave_unsupported, expected_octave_unsupported,
        "backends guide GNU Octave unavailable list drifts from the built-in Octave manifest"
    );
    assert_eq!(
        documented_julia,
        backend_feature_labels(&julia),
        "backends guide Julia capability list drifts from the built-in Julia manifest"
    );
    let expected_julia_unsupported: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| !julia.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    assert_eq!(
        documented_julia_unsupported, expected_julia_unsupported,
        "backends guide Julia unavailable list drifts from the built-in Julia manifest"
    );
    assert!(
        documented_sage.len() > documented_sympy.len(),
        "SageMath must document strictly more support than SymPy"
    );
    assert!(
        documented_sympy.len() > documented_maxima.len(),
        "SymPy must document strictly more support than Maxima"
    );
    assert!(
        documented_qalculate.len() > documented_maxima.len(),
        "Qalculate! must document strictly more support than Maxima"
    );
}

#[test]
fn readme_documents_backends_switching_manifests_and_architecture() {
    let canonical = crate::help::test_support::canonical_docs();
    let readme_raw = canonical.as_str();
    let readme = test_support::normalize(readme_raw);
    for needle in [
        "## CAS backends",
        "is the default and supports every localcas feature",
        "second local backend",
        "third local backend",
        "fourth local backend",
        "fifth local backend",
        "CAS backend",
        "CAS backend dropdown",
        "`label — status`",
        "Checking…",
        "Available",
        "Unavailable",
        "Refresh",
        "Auto-detected at startup; Refresh re-probes; overrides take precedence.",
        "bounded, argv-only, no-shell, offline",
        "stale results are discarded",
        "no probe launches per keystroke",
        "require restart",
        "raw id",
        "SageMath (default)",
        "SymPy Python interpreter",
        "Sage Python interpreter",
        "Maxima executable",
        "Qalculate! executable",
        "probes `import sympy`",
        "import sympy",
        "import sage.all",
        "sage -python",
        "/usr/bin/python",
        "python3",
        "`maxima --version`",
        "`maxima` and `/usr/bin/maxima`",
        "`qalc --version`",
        "`qalc` and `/usr/bin/qalc`",
        "`LOCALCAS_QALC_PATH`",
        "`LOCALCAS_QALC_VERSION`",
        "`qalc_path`",
        "PARI/GP executable",
        "`gp_path`",
        "\"pari_gp\"",
        "`gp --version`",
        "`gp` and `/usr/bin/gp`",
        "`LOCALCAS_GP_PATH`",
        "`LOCALCAS_GP_VERSION`",
        "`LOCALCAS_GP_TIMEOUT_MS`",
        "default `5000` ms",
        "GNU Octave executable",
        "`octave_path`",
        "\"octave\"",
        "`octave-cli --version`",
        "`octave-cli` and `/usr/bin/octave-cli`",
        "`LOCALCAS_OCTAVE_PATH`",
        "`LOCALCAS_OCTAVE_VERSION`",
        "`LOCALCAS_OCTAVE_TIMEOUT_MS`",
        "`GNU Octave 11.3.0`",
        "Qalculate! built-in catalog",
        "5 mathematical",
        "19 physical constants",
        "● SageMath",
        "● SymPy",
        "● Maxima",
        "● Qalculate!",
        "● PARI/GP",
        "● PARI/GP 2.19.1",
        "● GNU Octave",
        "● GNU Octave 11.3.0",
        "Starting…",
        "Restarting…",
        "SageMath not found — check Settings",
        "SymPy not found — check Settings",
        "Maxima not found — check Settings",
        "Qalculate! not found — check Settings",
        "PARI/GP not found — check Settings",
        "SageMath error — check Settings",
        "SymPy error — check Settings",
        "Maxima error — check Settings",
        "Qalculate! error — check Settings",
        "PARI/GP error — check Settings",
        "PARI/GP spawn failures report `PARI/GP error — check Settings`",
        "GNU Octave not found — check Settings",
        "GNU Octave error — check Settings",
        "GNU Octave spawn failures report `GNU Octave error — check Settings`",
        "failed to find a Qalculate! interpreter",
        "failed to find a PARI/GP interpreter",
        "failed to find a GNU Octave interpreter",
        "Active:",
        "Save switches the active backend to",
        "Save",
        "Cancel",
        "settings.json",
        "`backend`",
        "\"sage\"",
        "\"sympy\"",
        "\"maxima\"",
        "\"qalculate\"",
        "`sage_python`",
        "`sympy_python`",
        "`maxima_path`",
        "Legacy settings",
        "valid unknown custom ids remain persisted",
        "shuts down the old worker",
        "Pending entries are marked cancelled",
        "preserved",
        "replay warnings",
        "12 static Sage",
        "re-lowers",
        "fresh namespace",
        "not replayed",
        "stores its producing `backend`",
        "provenance",
        "badge",
        "Copy Sage",
        "Copy SymPy",
        "Copy Maxima",
        "Copy Qalculate",
        "Copy PARI/GP",
        "Copy Octave",
        "SymPy code:",
        "Sage:",
        "Maxima code:",
        "Qalculate! code:",
        "PARI/GP code:",
        "Octave code:",
        "Maxima limitations",
        "What works on Maxima",
        "Maxima supports basic `pi`",
        "Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.",
        "Qalculate! limitations",
        "What works on Qalculate!",
        "Qalculate! supports `pi`",
        "Qalculate! built-in catalog",
        "Units and conversions are supported on SageMath and Qalculate!",
        "PARI/GP limitations",
        "What works on PARI/GP",
        "PARI/GP supports `pi`",
        "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.",
        "GNU Octave limitations",
        "What works on GNU Octave",
        "GNU Octave supports `pi`",
        "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.",
        "GNU Octave not found — check Settings",
        "GNU Octave error — check Settings",
        "Symbolic transcendentals",
        "factor(12)",
        "no stale Sage, SciPy, or Qalculate! rows",
        "plots",
        "raw backend code",
        "advanced Sage-only helpers",
        "probability distributions",
        "integral transforms",
        "x`, `y`, `z`, and `n",
        "approx(...)",
        "factor(...)",
        "phi = const",
        "SciPy is not available in the configured SymPy Python; physical constants are unavailable.",
        "no network access",
        "offline",
        "TOML backend manifests",
        "src/cas/manifest.rs",
        "schema_version = 2",
        "src/cas/manifests/sage.toml",
        "src/cas/manifests/sympy.toml",
        "src/cas/manifests/maxima.toml",
        "src/cas/manifests/qalculate.toml",
        "src/cas/manifests/pari_gp.toml",
        "src/cas/manifests/octave.toml",
        "src/cas/worker/octave_worker.py",
        "control characters in template/command/args/env fields",
        "`./`/`..` script paths",
        "built-in manifest's `[discovery.target]` metadata",
        "`[discovery.target]` manifest metadata",
        "`[discovery.target]` `gp --version` validation",
        "Add a backend with TOML without Rust changes",
        "`$XDG_CONFIG_HOME/localcas/manifests`",
        "lowering = \"manifest\"",
        "External adapter script protocol",
        "no manifest result-normalization rules",
        "per-file errors",
        "argv only (no shell interpolation)",
        "backend_overrides",
        "docs/adr/0001-multiple-cas-backends.md",
        "docs/superpowers/specs/2026-12-18-localcas-design.md",
        "cargo test --offline --features sympy-tests",
        "cargo test --offline --features maxima-tests",
        "cargo test --offline --features qalculate-tests",
        "cargo test --offline --features pari-tests",
        "cargo test --offline --features octave-tests",
        "cargo test --offline --features julia-tests",
        "cargo test --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -D warnings",
        "cargo test --offline --test sympy_backend --features sympy-tests",
        "cargo test --offline --test maxima_backend --features maxima-tests",
        "cargo test --offline --test qalculate_backend --features qalculate-tests",
        "cargo test --offline --test pari_backend --features pari-tests",
        "cargo test --offline --test octave_backend --features octave-tests",
        "cargo test --offline --test julia_backend --features julia-tests",
        "skipping SymPy backend integration tests",
        "skipping Maxima backend integration tests",
        "skipping Qalculate! backend integration tests",
        "skipping PARI/GP backend integration tests",
        "skipping GNU Octave backend integration tests",
        "skipping Julia backend integration tests",
        "never launches `qalc`, `gp`, `octave-cli`, `julia`",
    ] {
        assert!(
            readme.contains(&test_support::normalize(needle)),
            "README missing backend documentation needle {needle:?}"
        );
    }

    let guide = include_str!("../../docs/guide/backends.md");
    let note = quick_start().note.expect("quick_start note");
    let corpus = format!("{}\n{}\n{}", readme_raw, guide, note).to_lowercase();
    for stale in [
        "sympy supports units",
        "sympy supports plots",
        "sympy supports raw",
        "sympy supports ode",
        "sympy supports pde",
        "sympy supports transforms",
        "sympy supports distributions",
        "sympy supports statistics",
        "sympy supports statistical mechanics",
        "sympy supports steps",
        "maxima supports units",
        "maxima supports plots",
        "maxima supports raw",
        "maxima supports ode",
        "maxima supports pde",
        "maxima supports vectors",
        "maxima supports transforms",
        "maxima supports distributions",
        "maxima supports statistics",
        "maxima supports statistical mechanics",
        "maxima supports physical constants",
        "maxima supports steps",
        "maxima supports named sage constants",
        "qalculate supports matrices",
        "qalculate supports plots",
        "qalculate supports raw",
        "qalculate supports ode",
        "qalculate supports pde",
        "qalculate supports vectors",
        "qalculate supports transforms",
        "qalculate supports distributions",
        "qalculate supports statistics",
        "qalculate supports statistical mechanics",
        "qalculate supports steps",
        "qalculate supports approx",
        "qalculate supports factor",
        "qalculate supports limit",
        "qalculate supports taylor",
        "qalculate supports nint",
        "qalculate supports find_root",
        "qalculate supports nsolve",
        "qalculate supports systems",
        "qalculate supports symbolic constant declarations",
        "qalculate supports named sage constants",
        "qalculate is the default backend",
        "qalculate is the only backend",
        "pari/gp supports calculus",
        "pari/gp supports solving equations",
        "pari/gp supports units",
        "pari/gp supports physical constants",
        "pari/gp supports plots",
        "pari/gp supports raw",
        "pari/gp supports ode",
        "pari/gp supports pde",
        "pari/gp supports vectors",
        "pari/gp supports transforms",
        "pari/gp supports distributions",
        "pari/gp supports statistics",
        "pari/gp supports statistical mechanics",
        "pari/gp supports steps",
        "pari/gp supports symbolic constant declarations",
        "pari/gp supports named sage constants",
        "pari/gp is the default backend",
        "pari/gp is the only backend",
        "gnu octave supports symbolic",
        "gnu octave supports exact rationals",
        "gnu octave supports calculus",
        "gnu octave supports solving equations",
        "gnu octave supports ode",
        "gnu octave supports pde",
        "gnu octave supports combinatorics",
        "gnu octave supports distributions",
        "gnu octave supports statistics",
        "gnu octave supports transforms",
        "gnu octave supports units",
        "gnu octave supports physical constants",
        "gnu octave supports plots",
        "gnu octave supports raw",
        "gnu octave supports advanced",
        "gnu octave supports steps",
        "octave supports symbolic",
        "octave supports calculus",
        "octave supports units",
        "octave supports physical constants",
        "octave supports plots",
        "octave supports raw code",
        "gnu octave is the default backend",
        "gnu octave is the only backend",
        "julia supports symbolic",
        "julia supports calculus",
        "julia supports solving equations",
        "julia supports units",
        "julia supports physical constants",
        "julia supports plots",
        "julia supports raw",
        "julia supports ode",
        "julia supports pde",
        "julia supports distributions",
        "julia supports statistics",
        "julia supports transforms",
        "julia supports advanced",
        "julia supports steps",
        "julia is the default backend",
        "julia is the only backend",
        "sympy is the default backend",
        "maxima is the default backend",
        "sagemath is the only backend",
    ] {
        assert!(
            !corpus.contains(stale),
            "backend docs contain unsupported or stale claim {stale:?}"
        );
    }
}

#[test]
fn readme_contributing_guidance_covers_seven_backend_commands() {
    let readme = include_str!("../../docs/guide/development.md");
    let start = readme
        .find("## Contributing and reporting issues")
        .expect("README must contain Contributing and reporting issues");
    let section = test_support::normalize(&readme[start..].to_lowercase());
    for needle in [
        "reporting a bug",
        "for julia `julia --version`",
        "pull requests",
        "cargo test --offline --features sage-tests",
        "cargo test --offline --features sympy-tests",
        "cargo test --offline --features maxima-tests",
        "cargo test --offline --features qalculate-tests",
        "cargo test --offline --features pari-tests",
        "cargo test --offline --features octave-tests",
        "cargo test --offline --features julia-tests",
        "cargo test --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -d warnings",
        "cargo fmt --all -- --check",
    ] {
        let needle = test_support::normalize(needle);
        assert!(
            section.contains(&needle),
            "README contributing section missing needle {needle:?}"
        );
    }
}

#[test]
fn help_quick_start_and_feature_notes_document_backends_and_limits() {
    let quick = quick_start().note.expect("quick_start note");
    for needle in [
        "CAS backend",
        "CAS backend dropdown",
        "Checking…",
        "Available",
        "Unavailable",
        "Refresh",
        "auto-detects at startup and when Settings opens",
        "overrides take precedence",
        "bounded, argv-only, no shell, and offline",
        "require restart",
        "raw ids",
        "SageMath (default)",
        "SymPy",
        "Maxima",
        "Qalculate!",
        "PARI/GP",
        "Maxima executable",
        "Qalculate! executable",
        "PARI/GP executable",
        "GNU Octave",
        "GNU Octave executable",
        "Julia",
        "Julia executable",
        "LOCALCAS_QALC_PATH",
        "LOCALCAS_QALC_VERSION",
        "LOCALCAS_GP_PATH",
        "LOCALCAS_GP_VERSION",
        "LOCALCAS_GP_TIMEOUT_MS",
        "LOCALCAS_OCTAVE_PATH",
        "LOCALCAS_OCTAVE_VERSION",
        "LOCALCAS_OCTAVE_TIMEOUT_MS",
        "LOCALCAS_JULIA_PATH",
        "LOCALCAS_JULIA_VERSION",
        "LOCALCAS_JULIA_TIMEOUT_MS",
        "qalc_path",
        "gp_path",
        "octave_path",
        "julia_path",
        "capability",
        "unavailable",
        "Settings",
        "Maxima has no physical constants",
        "PARI/GP has no physical constants",
        "built-in catalog",
        "Qalculate! built-in catalog",
        "GNU Octave supports a numeric/matrix/vector/complex subset",
        "rejects symbolic evaluation, exact rationals, calculus, solve/equations, ODE/PDE, combinatorics, distributions, statistics, transforms, units/constants, plots, raw code, and advanced helpers",
        "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.",
        "GNU Octave has no physical constants",
        "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.",
        "Julia has no physical constants",
        "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.",
        "GNU Octave — GNU Octave 11.3.0",
        "GNU Octave not found — check Settings",
        "GNU Octave error — check Settings",
        "octave-cli --version",
        "src/cas/worker/octave_worker.py",
        "Julia supports numeric evaluation, exact rationals, matrices",
        "Julia — Julia 1.12.3",
        "Julia not found — check Settings",
        "Julia error — check Settings",
        "julia --version",
        "src/cas/worker/julia_worker.py",
        "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.",
        "x`, `y`, `z`, and `n",
        "symbolic transcendentals",
        "normalized output",
        "src/cas/manifests/pari_gp.toml",
        "src/cas/manifests/octave.toml",
        "src/cas/manifests/julia.toml",
        "schema v2",
        "Switching preserves completed history",
        "replay warnings",
        "12 static Sage mathematical constants",
        "provenance",
        "Copy Sage",
        "Copy SymPy",
        "Copy Maxima",
        "Copy Qalculate",
        "Copy PARI/GP",
        "Copy Octave",
        "Copy Julia",
        "TOML backend manifests",
        "`$XDG_CONFIG_HOME/localcas/manifests`",
        "generic `manifest` lowering",
        "JSON-lines scripts",
        "oneshot_cli",
        "[discovery.target]",
        "version_regex",
        "probe_timeout_secs",
        "startup_error",
        "external `[catalog]` JSON/TOML metadata",
        "transitional `builtin_adapter`",
        "per-file errors",
        "no shell interpolation",
        "no result-normalization rules",
        "no network access",
        "Maxima supports a smaller subset (symbolic/numeric evaluation, exact rationals, calculus, matrices, solve, complex numbers, combinatorics, assignments, and replay)",
        "Qalculate! supports a calculator-focused subset (symbolic/numeric evaluation, exact rationals, calculus `int`/`d/dx`/`sum`/`prod`, single-equation solve, complex numbers, combinatorics, units and conversions, curated physical constants, assignments, and replay)",
        "rejects unavailable families (matrices, vectors, plots, raw code, ODE/PDE, distributions, statistics, transforms, advanced helpers, `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, symbolic constant declarations, solve systems)",
    ] {
        assert!(
            quick.contains(needle),
            "quick_start note missing backend needle {needle:?}"
        );
    }

    let checks: [(&str, &[&str]); 20] = [
        (
            "raw_sage",
            &[
                "requires the SageMath backend",
                "unsupported by SymPy backend",
                "unsupported by Maxima backend",
                "unsupported by Qalculate! backend",
                "unsupported by PARI/GP backend",
                "unsupported by GNU Octave backend",
                "unsupported by Julia backend",
                "PARI/GP has no raw input escape hatch",
                "LOCALCAS_GP_TIMEOUT_MS",
                "LOCALCAS_OCTAVE_TIMEOUT_MS",
                "LOCALCAS_JULIA_TIMEOUT_MS",
                "octave-cli",
                "julia",
                "raw backend code",
            ],
        ),
        (
            "units",
            &[
                "supported on SageMath and Qalculate!",
                "Copy Maxima` on Maxima entries",
                "Copy Qalculate` on Qalculate! entries",
                "Copy PARI/GP` on PARI/GP entries",
                "Copy Octave` on GNU Octave entries",
                "Copy Julia` on Julia entries",
                "unsupported diagnostic",
                "SymPy",
                "SageMath in Settings",
                "Maxima also rejects",
                "Qalculate! supports",
                "PARI/GP rejects",
                "Physical constants are unavailable in the PARI/GP backend",
                "no stale Sage/SciPy/Qalculate! rows",
                "celsius",
                "gauss",
                "5 m to ft",
                "Qalculate! built-in catalog",
                "GNU Octave rejects",
                "Physical constants are unavailable in the GNU Octave backend",
                "Julia rejects",
                "Physical constants are unavailable in the Julia backend",
                "no stale Sage/SciPy/Qalculate! rows",
            ],
        ),
        (
            "plot",
            &[
                "requires the SageMath backend",
                "SymPy backend rejects",
                "Maxima also rejects",
                "hidden on both SymPy and Maxima",
                "SageMath in Settings",
                "Qalculate!",
                "PARI/GP rejects plot input",
                "GNU Octave rejects plot input",
                "Julia rejects plot input",
                "all scalar next steps",
            ],
        ),
        (
            "ode",
            &[
                "requires the SageMath backend",
                "separate SymPy backend rejects",
                "Maxima also rejects",
                "SageMath in Settings",
                "Qalculate!",
                "PARI/GP also rejects",
                "GNU Octave also rejects",
                "Julia also rejects",
            ],
        ),
        (
            "pde",
            &[
                "requires the SageMath backend",
                "separate SymPy backend rejects",
                "Maxima also rejects",
                "SageMath in Settings",
                "Qalculate!",
                "PARI/GP rejects PDE suffix shorthand",
                "GNU Octave also rejects PDE suffix shorthand",
                "Julia also rejects PDE suffix shorthand",
            ],
        ),
        (
            "transforms",
            &[
                "require the SageMath backend",
                "separate SymPy backend rejects",
                "Maxima also rejects",
                "SageMath in Settings",
                "Qalculate!",
                "PARI/GP rejects all four transforms",
                "GNU Octave rejects all four transforms",
                "Julia rejects all four transforms",
            ],
        ),
        (
            "distributions",
            &[
                "require the SageMath backend",
                "separate SymPy backend rejects",
                "Maxima also rejects",
                "SageMath in Settings",
                "Qalculate!",
                "PARI/GP also rejects distribution helpers",
                "GNU Octave rejects distribution helpers",
                "Julia rejects distribution helpers",
            ],
        ),
        (
            "statmech",
            &[
                "require the SageMath backend",
                "separate SymPy backend rejects",
                "Maxima also rejects",
                "advanced Sage-only helpers",
                "Qalculate!",
                "PARI/GP rejects list statistics",
                "GNU Octave rejects list statistics",
                "Julia rejects list statistics",
            ],
        ),
        (
            "int",
            &[
                "work on both SageMath and SymPy",
                "also on Maxima",
                "require the SageMath backend",
                "available on SymPy and Maxima",
                "Qalculate!",
                "PARI/GP has no calculus support",
                "GNU Octave also has no calculus support",
                "Julia also has no calculus support",
                "integrate(x^2, 0, 1, x)",
                "x`, `y`, `z`, and `n",
            ],
        ),
        (
            "numerics",
            &[
                "supported on both SageMath and SymPy",
                "Maxima supports",
                "rejects `nsolve`",
                "require the SageMath backend",
                "Qalculate!",
                "PARI/GP rejects `nint`",
                "GNU Octave rejects `nint`",
                "Julia rejects `nint`",
            ],
        ),
        (
            "constants",
            &[
                "both SageMath and SymPy",
                "Maxima supports only basic",
                "Physical constants are unavailable in the Maxima backend",
                "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.",
                "PARI/GP supports only basic",
                "no stale Sage, SciPy, or Qalculate! rows",
                "no unit metadata",
                "static Sage mathematical constants",
                "Copy SymPy",
                "Copy Maxima",
                "Copy PARI/GP",
                "Qalculate!",
                "Qalculate! built-in catalog",
                "5 mathematical plus 19 physical constants",
                "no Sage or SciPy rows",
                "rejects symbolic constant declarations",
                "GNU Octave has no physical constants",
                "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.",
                "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.",
                "Julia has no physical constants",
                "GNU Octave, and Julia show friendly unavailable notes",
                "`Copy Octave`, or `Copy Julia` by entry backend",
            ],
        ),
        (
            "vectors",
            &[
                "supported on SageMath and SymPy",
                "Maxima rejects vector literals",
                "Qalculate!",
                "PARI/GP likewise rejects vector literals",
                "GNU Octave supports vector literals",
                "Julia supports vector literals",
            ],
        ),
        (
            "matrices",
            &[
                "supported on SageMath, SymPy, and Maxima",
                "Maxima matrices lower to `matrix([...], ...)`",
                "Qalculate!",
                "does not support matrices",
                "PARI/GP supports matrix literals",
                "rref",
                "eigenvectors",
                "GNU Octave supports numeric matrix literals",
                "Julia supports space-separated matrix literals",
                "preserves single-column matrices as 2-D",
            ],
        ),
        (
            "complex",
            &[
                "work on SageMath, SymPy, and Maxima",
                "Maxima, `i`/`I` lowers to `%i`",
                "Qalculate!",
                "PARI/GP supports complex numbers",
                "GNU Octave supports complex numbers and numeric phasors",
                "Julia supports complex numbers and numeric phasors",
                "r*exp(i*theta)",
            ],
        ),
        (
            "combinatorics",
            &[
                "work on SageMath, SymPy, and Maxima",
                "Qalculate!",
                "PARI/GP supports combinatorics",
                "comb",
                "factorial(n)/factorial(n-k)",
                "GNU Octave rejects combinatorics",
                "Julia supports combinatorics",
                "`gamma(x)` remains available",
            ],
        ),
        (
            "solve",
            &[
                "work on SageMath, SymPy, and Maxima",
                "Qalculate!",
                "PARI/GP supports `simplify`",
                "single-equation",
                "systems/equation lists/variable lists",
                "GNU Octave is numeric/matrix/vector/complex only and rejects",
                "Copy Octave` on GNU Octave entries",
                "Copy Julia` on Julia entries",
                "Julia is numeric/exact-rational/matrix/vector/complex/combinatorics focused and rejects",
            ],
        ),
        (
            "taylor",
            &[
                "Maxima requires an explicit expansion variable",
                "rejects `taylor(expr)` without one",
                "Qalculate! rejects `taylor`",
                "PARI/GP has no Taylor",
                "GNU Octave also has no Taylor",
                "Julia also has no Taylor",
            ],
        ),
        (
            "approx",
            &[
                "Maxima supports both `approx(expr)` and `approx(expr, digits)`",
                "Qalculate! rejects `approx(...)`",
                "PARI/GP also rejects `approx(...)`",
                "GNU Octave rejects `approx(...)`",
                "Julia rejects `approx(...)`",
            ],
        ),
        (
            "assignment",
            &[
                "persistent session bindings on SageMath, SymPy, and Maxima",
                "Qalculate!",
                "PARI/GP free identifiers",
                "global namespace",
                "GNU Octave kills/restarts its `octave-cli` child",
                "Julia kills/restarts its base-stdlib `julia` child",
            ],
        ),
        (
            "functions",
            &[
                "shared across backends",
                "rejects named Sage constants",
                "Qalculate!",
                "PARI/GP supports the shared function set",
                "Copy PARI/GP` on PARI/GP entries",
                "normalizes GP output",
                "Copy Octave` on GNU Octave entries",
                "Copy Julia` on Julia entries",
                "GNU Octave supports the shared numeric/constant function set",
                "Julia supports the shared numeric/constant function set",
            ],
        ),
    ];
    for (key, needles) in checks {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key} help entry"));
        let note = entry.note.unwrap_or_default();
        for needle in needles {
            assert!(
                note.contains(needle),
                "help entry {key} missing backend note needle {needle:?}"
            );
        }
    }

    for key in [
        "int",
        "derivative",
        "limit",
        "sum",
        "prod",
        "taylor",
        "numerics",
        "ode",
        "pde",
        "transforms",
        "vectors",
        "matrices",
        "combinatorics",
        "distributions",
        "statmech",
        "complex",
        "solve",
        "constants",
        "simplify",
        "factor",
        "expand",
        "approx",
        "plot",
        "assignment",
        "raw_sage",
        "functions",
        "units",
    ] {
        let entry = entry(key).unwrap_or_else(|| panic!("missing {key} help entry"));
        let text = format!("{} {}", entry.summary, entry.note.unwrap_or_default());
        assert!(
            text.contains("PARI/GP"),
            "help entry {key} must mention PARI/GP availability or limitations"
        );
        assert!(
            text.contains("GNU Octave"),
            "help entry {key} must mention GNU Octave availability or limitations"
        );
        assert!(
            text.contains("Julia"),
            "help entry {key} must mention Julia availability or limitations"
        );
    }
}

#[test]
fn docs_help_readme_and_adr_document_interactive_plot_window() {
    fn plain(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme = plain(&canonical);
    let plot_guide = plain(include_str!("../../docs/guide/plots-and-numerics.md"));
    for (source, text) in [
        ("canonical docs", &readme),
        ("docs/guide/plots-and-numerics.md", &plot_guide),
    ] {
        for needle in [
            "open interactive plot",
            "egui_plot",
            "plot — <input>",
            "native os window",
            "embedded",
            "config_dir()/plot_data/<entry_id>.json",
            "schema version 1",
            "32 mib",
            "data only",
            "corrupt",
            "wrong-version",
            "oversized",
            "pending — updating plot…",
            "plot error: <message>",
            "retry",
            "legacy png fallback",
            "copy summary",
            "copy csv",
            "copy png fallback",
            "series,x,y",
            "a = 2, b = 1",
            "clipboard-only",
            "180 ms",
            "coalesced",
            "generation/token",
            "stale",
            "debounce",
            "slider",
            "-5.0..=5.0",
            "step 0.1",
            "inline validation",
            "last valid",
            "reset all parameters",
            "multi-series",
            "plot([f(x), g(x)], x=-5..5)",
            "shared parameters apply by name",
            "session variable names",
            "reserved math constants",
            "bounds",
            "primary-button drag",
            "plain wheel/trackpad scroll pan",
            "ctrl/cmd+wheel",
            "pinch",
            "secondary-button drag",
            "box zoom",
            "double-click",
            "reset view",
            "auto-fit",
            "equal aspect",
            "grid",
            "nearest visible series point",
            "on/off",
            "focusable",
            "plots = false",
            "custom workers",
            "raw sage: plots",
            "stored png",
            "selection",
            "editor input",
            "mutate history",
            "20,000",
            "16",
            "after restart",
            "not already loaded in memory",
            "rewrites the cache",
            "custom json-lines workers",
            "may optionally emit",
            "changes a parameter value",
            "temporary png",
            "animation",
            "play/pause",
            "parameter sweep playback",
            "save/restore",
            "parameter sets",
            "presets",
            "non-goals",
            "plot evaluation cancelled",
            "plot variable",
            "reset range",
            "symbolic bounds",
            "finite/ordered",
            "color scheme live",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing interactive plot documentation needle {needle:?}"
            );
        }
    }

    for needle in [
        "among built-in backends, structured plot data for the interactive plot window is emitted only by the sagemath worker",
        "built-in non-sage backends have plots unavailable",
        "custom json-lines workers with plots = true may optionally emit structured plot_data",
    ] {
        assert!(
            readme.contains(needle),
            "canonical docs missing structured plot data backend needle {needle:?}"
        );
    }
    assert!(
        !readme.contains("cleanup on completion/error/close/backend switch"),
        "README must not claim temp resample PNG cleanup on window close"
    );
    assert!(
        !readme.contains("only the built-in sagemath worker emits structured plot data"),
        "README must qualify structured plot data support for custom workers"
    );
    let readme_claim = "emitted only by the sagemath worker for friendly plot requests";
    let readme_claim_index = readme
        .find(readme_claim)
        .expect("README must document SageMath structured plot emission");
    assert!(
        readme[..readme_claim_index].ends_with(
            "among built-in backends, structured plot data for the interactive plot window is "
        ),
        "README structured plot data claim must be qualified to built-in backends"
    );
    assert!(
        !readme.contains("non-sage backends have plots unavailable and reject plot input before dispatch; custom workers"),
        "README must distinguish built-in non-Sage backends from custom plot_data workers"
    );

    let adr = plain(include_str!("../../docs/adr/0001-multiple-cas-backends.md"));
    for needle in [
        "issue #78",
        "interactive plot window",
        "egui_plot = \"0.39\"",
        "outcome::plot",
        "plot_params",
        "plot_data",
        "max_plot_series = 16",
        "max_plot_points_per_series = 20_000",
        "plot([f(x), g(x)], x=-5..5)",
        "config_dir()/plot_data/<entry_id>.json",
        "schema version",
        "32 mib",
        "schema version 1",
        "180 ms",
        "generation/token",
        "pending — updating plot…",
        "plot error: <message>",
        "copy summary",
        "copy csv",
        "copy png fallback",
        "series,x,y",
        "a = 2, b = 1",
        "show_viewport_immediate",
        "plot — <input>",
        "native os window",
        "embedded egui window fallback",
        "primary-button drag",
        "ctrl/cmd+wheel",
        "secondary-button drag",
        "plots = false",
        "raw sage:",
        "missing, corrupt",
        "tooltip",
        "after restart",
        "not already loaded in memory",
        "missing/corrupt cache entries on disk load after restart or when that entry's data is not already loaded in memory",
        "rewrites the cache",
        "may optionally emit",
        "changes a parameter value",
        "temporary png",
        "plot variable",
        "reset range",
        "symbolic bounds",
        "finite/ordered",
        "window/plot/card surfaces",
    ] {
        assert!(
            adr.contains(needle),
            "ADR missing interactive plot documentation needle {needle:?}"
        );
    }

    assert!(
        !adr.contains("deleting or corrupting the cache degrades to legacy png result cards,"),
        "ADR must qualify cache deletion/corruption PNG fallback by loaded-memory/restart state"
    );
    assert!(
        !adr.contains("missing/corrupt cache entries never open an empty interactive window"),
        "ADR must qualify missing/corrupt cache gating by restart/loaded-memory state"
    );
    assert!(
        !adr.contains("only the built-in sagemath worker emits structured plot data"),
        "ADR must qualify structured plot data support for custom workers"
    );

    let agents = plain(include_str!("../../AGENTS.md"));
    for needle in [
        "issue #78",
        "egui_plot = \"0.39\"",
        "cargo.lock",
        "outcome::plot",
        "plot_params",
        "plot_data",
        "plot([f(x), g(x)], x=...)",
        "max_plot_series = 16",
        "max_plot_points_per_series = 20_000",
        "config_dir()/plot_data/<entry_id>.json",
        "schema version 1",
        "32 mib",
        "data only",
        "resample_debounce_ms = 180",
        "generation/token",
        "pending — updating plot…",
        "plot error: <message>",
        "copy summary",
        "copy csv",
        "copy png fallback",
        "series,x,y",
        "a = 2, b = 1",
        "show_viewport_immediate",
        "plot — <input>",
        "embedded fallback",
        "primary-drag/plain-scroll",
        "ctrl/cmd+wheel or pinch zoom",
        "secondary-drag box zoom",
        "plots = false",
        "raw sage:",
        "non-sage",
        "active scheme styling",
        "clipboard-only",
        "window params/view are session-local",
        "no color-only state",
        "after restart",
        "loaded in memory",
        "rewrites the cache",
        "may optionally emit",
        "changes a parameter value",
        "temporary png",
        "plot variable",
        "reset range",
        "symbolic bounds",
        "themed",
    ] {
        assert!(
            agents.contains(needle),
            "AGENTS.md missing interactive plot contract needle {needle:?}"
        );
    }

    let plot_entry = entry("plot").expect("plot entry");
    let plot_note = plain(plot_entry.note.expect("plot note"));
    let quick_note = plain(quick_start().note.expect("quick_start note"));
    for (source, text) in [
        ("plot help note", &plot_note),
        ("quick_start help note", &quick_note),
    ] {
        for needle in [
            "open interactive plot",
            "separate per-entry",
            "egui_plot",
            "plot — <input>",
            "embedded",
            "pan",
            "zoom",
            "box zoom",
            "reset view",
            "auto-fit",
            "equal aspect",
            "grid",
            "nearest visible series point",
            "free parameters",
            "session variable",
            "default to 1",
            "slider",
            "-5..=5",
            "0.1",
            "last valid",
            "reset per parameter",
            "shared parameters apply by name",
            "multi-series",
            "180 ms",
            "coalesce",
            "stale",
            "pending — updating plot…",
            "plot error: <message>",
            "retry",
            "copy summary",
            "copy csv",
            "copy png fallback",
            "series,x,y",
            "a = 2, b = 1",
            "clipboard-only",
            "config_dir()/plot_data/<entry_id>.json",
            "schema version 1",
            "data only",
            "plots = false",
            "raw sage: plots",
            "legacy png",
            "history",
            "selection",
            "editor input",
            "animation",
            "play/pause",
            "parameter sweep playback",
            "save/restore",
            "parameter sets",
            "presets",
            "non-goals",
            "plot evaluation cancelled",
            "plot variable",
            "reset range",
            "symbolic",
            "finite/ordered",
            "color scheme live",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing interactive plot help needle {needle:?}"
            );
        }
    }
    assert!(
        plot_note.contains("inline validation"),
        "plot help note must document inline parameter validation"
    );
    for needle in [
        "not already loaded in memory",
        "rewrites the cache",
        "custom json-lines workers",
        "may optionally emit",
    ] {
        assert!(
            plot_note.contains(needle),
            "plot help note missing truthful cache/protocol needle {needle:?}"
        );
    }
    assert!(
        !plot_note.contains("missing/corrupt ignored"),
        "plot help note must qualify cache-ignore behavior"
    );
    assert!(
        quick_note.contains("inline errors"),
        "quick_start note must document inline parameter errors"
    );
}

#[test]
fn readme_help_and_agents_document_cli_and_stdio_protocol() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let quick = normalize(quick_start().note.expect("quick_start note"));
    for needle in [
        "headless cli",
        "localcas eval",
        "backends",
        "check",
        "serve --stdio",
        "protocol v1",
        "cli and stdio protocol guide",
    ] {
        assert!(
            quick.contains(needle),
            "quick_start note missing CLI documentation needle {needle:?}"
        );
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme = normalize(&canonical);
    for needle in [
        "clap = \"=4.6.7\"",
        "default-features = false",
        "error-context",
        "suggestions",
        "running `localcas` with no arguments launches the gui",
        "localcas --version",
        "localcas 0.1.0",
        "localcas eval",
        "localcas backends",
        "localcas check",
        "localcas serve --stdio",
        "--backend",
        "--python",
        "--executable",
        "--timeout-ms",
        "--max-output-bytes",
        "--json",
        "`--stdio` is required",
        "built-in `sage` and `sympy`",
        "defaults to `1048576`",
        "minimum of `1024`",
        "about `613` bytes",
        "`1048576` bytes",
        "exit codes",
        "`0`: success",
        "`1`: evaluation",
        "`2`: usage",
        "`3`: backend unavailable",
        "clap argument errors print human-readable stderr",
        "even when `--json` is present",
        "echoes the requested `--backend` value verbatim",
        "protocol v1",
        "hello",
        "ready",
        "protocol_version",
        "eval",
        "cancel",
        "capabilities",
        "shutdown",
        "eof",
        "extensible",
        "unique among pending",
        "one completion",
        "accepted request receives exactly one completion",
        "duplicate pending id is rejected with a `protocol` error using that duplicate id",
        "while the original pending request still completes normally",
        "preferred discovery candidate",
        "fall back to a declared interpreter",
        "nonexistent or invalid override path can still succeed",
        "built-in python-probe manifests (`sage`, `sympy`) try the override first as the preferred discovery candidate",
        "built-in target-bearing manifests (`maxima`, `qalculate`, `pari_gp`, `octave`, `julia`) validate an explicit override immediately",
        "fail without falling back to declared candidates",
        "`eval` and `serve`, an unavailable backend exits `3`",
        "`backends` still lists unavailable rows and exits `0`",
        "`3`: backend unavailable for `eval` and `serve`",
        "argv-only, never shell-interpolated",
        "worker.startup_timeout_secs",
        "`60` seconds for built-in manifests",
        "across both startup readiness and evaluation",
        "real-sage `worker_protocol` and `sage_bridge` integration tests require sage",
        "fail with a clear message rather than being skipped",
        "18446744073709551615",
        "error kinds",
        "parse",
        "unsupported",
        "backend",
        "timeout",
        "oversized",
        "cancelled",
        "protocol",
        "protocol output only",
        "strict stdout framing",
        "no banners, prompts, progress indicators, ansi escapes, or log lines",
        "never initialize the gui",
        "settings.json",
        "history.json",
        "usage.json",
        "plot_data",
        "network",
        "temporary plot directory",
        "cleaned up on exit",
        "fake worker",
        "cli_stdio",
        "cli_serve",
        "cli_version",
        "install_script",
        "cli_sage",
        "cli_sympy",
        "sage-tests",
        "sympy-tests",
    ] {
        assert!(
            readme.contains(needle),
            "README missing CLI/protocol documentation needle {needle:?}"
        );
    }

    let agents = normalize(include_str!("../../AGENTS.md"));
    for needle in [
        "cli and stdio protocol (issue #100)",
        "src/cli/",
        "clap = \"=4.6.7\"",
        "default-features = false",
        "[\"std\", \"derive\", \"help\", \"usage\", \"error-context\", \"suggestions\"]",
        "localcas --version",
        "exit codes",
        "protocol v1",
        "hello",
        "ready",
        "eval",
        "cancel",
        "capabilities",
        "shutdown",
        "1048576",
        "1024",
        "613",
        "max-output-bytes",
        "preferred first discovery candidate",
        "fallback to declared candidates",
        "invalid override path can still succeed",
        "target-bearing built-ins `maxima`/`qalculate`/`pari_gp`/`octave`/`julia` validate an explicit override immediately",
        "fail without fallback",
        "`eval` and `serve` exit `3` when the backend is unavailable",
        "`backends` exits `0` with unavailable rows",
        "worker.startup_timeout_secs",
        "startup readiness",
        "accepted request gets exactly one completion",
        "duplicate pending id is rejected with a `protocol` error using that id",
        "sage|sympy",
        "never initialize the gui",
        "no network access",
        "temporary plot directories",
        "cli_stdio",
        "cli_serve",
        "cli_version",
        "cli_sage",
        "cli_sympy",
        "sage-tests",
        "sympy-tests",
        "cargo test --offline --test cli_version",
        "cargo test --offline --test cli_stdio",
        "cargo test --offline --test cli_serve",
        "cargo test --offline --test cli_sage --features sage-tests",
        "cargo test --offline --test cli_sympy --features sympy-tests",
        "docs/guide/cli-and-stdio-protocol.md",
        "src/help/tests.rs",
        "src/help/guide_tests.rs",
        "src/app/help_panel_tests.rs",
    ] {
        assert!(
            agents.contains(needle),
            "AGENTS.md missing CLI/protocol documentation needle {needle:?}"
        );
    }

    for (source, text) in [("canonical docs", &readme), ("quick_start note", &quick)] {
        for stale in [
            "minimum of `256`",
            "minimum `256`",
            "serve accepts custom manifests",
            "clap argument errors emit json",
            "clap errors emit json",
            "failure envelope uses the resolved backend id",
            "invalid paths fail cleanly",
            "each request id receives exactly one completion",
            "all discovery candidates (including the override) fail",
            "exit `3` only when all candidates fail",
            "only when all candidates fail",
        ] {
            assert!(
                !text.contains(stale),
                "{source} contains stale or overclaimed CLI wording {stale:?}"
            );
        }
    }
    for stale in [
        "exit `3` only when all candidates fail",
        "only when all candidates fail",
        "all discovery candidates (including the override) fail",
        "`3` backend unavailable (discovery probe",
    ] {
        assert!(
            !agents.contains(stale),
            "AGENTS.md contains stale or overclaimed CLI wording {stale:?}"
        );
    }
}

#[test]
fn readme_and_agents_document_wcag_aa_contrast_and_selected_browser_rows() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme = normalize(&canonical);
    let agents = normalize(include_str!("../../AGENTS.md"));
    for (source, text) in [("canonical docs", &readme), ("AGENTS.md", &agents)] {
        for needle in [
            "wcag aa",
            "at least 4.5:1",
            "weak/hint text",
            "error messages",
            "warnings",
            "accent hyperlink/quick-fix button labels",
            "actual backing",
            "background",
            "surface",
            "input_bg",
            "resting/hovered/active button fills",
            "scheme ids, names, and plot palettes",
            "selected rows in the formulas, constants, and guide browser tabs",
            "selection text color",
            "selection fill",
            "unselected row colors",
            "click/truncation/tooltip behavior",
            "selection-over-hover precedence",
        ] {
            assert!(
                text.contains(needle),
                "{source} missing WCAG AA contrast/selected-row needle {needle:?}"
            );
        }
    }
}
