use crate::constants::ConstantsCatalog;
use crate::help::{all_entries, GUIDE_SOURCES};

pub(super) struct GuideQuickFixDocCheck {
    pub path: &'static str,
    pub markdown: &'static str,
    pub needles: &'static [&'static str],
}

pub(super) const GUIDE_QUICK_FIX_CHECKS: &[GuideQuickFixDocCheck] = &[
    GuideQuickFixDocCheck {
        path: "docs/guide/getting-started.md",
        markdown: include_str!("../../docs/guide/getting-started.md"),
        needles: &[
            "quick-fix buttons",
            "inline next to input diagnostics",
            "error result cards",
            "copy sage",
            "exact token or span",
            "refreshes preview and diagnostics",
            "focuses the editor",
            "does not auto-evaluate",
            "submit",
            "change history",
            "change selection",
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
            "replace fot with ft",
            "replace kgg with kg",
            "replace with #c",
            "add )",
            "add ]",
            "remove )",
            "remove ]",
            "use == to solve",
            "replace s with m",
            "replace s with km",
            "replace s with cm",
            "solve for x",
            "solve for y",
            "x^2 == 4",
            "solve(x + y == 3, x)",
            "solve(x + y == 3, y)",
            "#spe",
            "#sped_of_light",
            "scipy",
            "`(2 + 3`",
            "`[1, 2`",
            "`2)`",
            "`[1, 2]]`",
            "`(2]`",
            "`unit(fot)`",
            "`unit(ft)`",
            "`5 m to fot`",
            "`unit(kgg)`",
            "`unit(kg)`",
            "`5 m to ft`",
            "`foo(x)`",
            "`f(x)`",
        ],
    },
    GuideQuickFixDocCheck {
        path: "docs/guide/raw-sage-and-diagnostics.md",
        markdown: include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        needles: &[
            "quick-fix buttons",
            "inline",
            "error result cards",
            "copy sage",
            "getting started",
            "replace fot with ft",
            "replace kgg with kg",
            "`unit(fot)`",
            "`5 m to fot`",
            "`unit(kgg)`",
            "replace with #c",
            "add )",
            "add ]",
            "remove )",
            "remove ]",
            "use == to solve",
            "x^2 == 4",
            "replace simplfy with simplify",
            "replace s with m",
            "solve for x",
            "solve for y",
            "raw `sage:` suppresses all quick fixes",
            "valid assignments",
            "phi = const",
            "explicit `solve(...)`",
            "`5 m to ft`",
            "`(2]`",
            "`#spe`",
            "`#sped_of_light`",
            "scipy",
            "unavailable",
            "deterministic",
            "deduplicated",
            "capped at three per rule",
            "no new worker calls",
            "dependencies",
            "compile-checked",
            "never auto-evaluate",
            "submit",
            "change history",
            "selection",
        ],
    },
    GuideQuickFixDocCheck {
        path: "docs/guide/constants-and-units.md",
        markdown: include_str!("../../docs/guide/constants-and-units.md"),
        needles: &[
            "quick fixes for units and constants",
            "getting started",
            "unit(fot)",
            "5 m to fot",
            "replace fot with ft",
            "unit(ft)",
            "unit(kgg)",
            "replace kgg with kg",
            "unit(kg)",
            "replace with #c",
            "#spe",
            "#sped_of_light",
            "scipy",
            "unavailable",
            "raw `sage:` suppresses all quick fixes",
            "valid assignments",
            "phi = const",
            "explicit `solve(...)`",
            "5 m to s",
            "dimension-compatible",
            "replace s with m",
            "replace s with km",
            "replace s with cm",
            "5 m to m",
            "5 m to km",
            "5 m to cm",
            "target span",
            "compatible conversions",
            "5 m to ft",
            "unknown source dimensions",
            "short queries",
            "loose lookalikes",
            "help command/function registry",
            "replace simplfy with simplify",
            "simplfy(x)",
        ],
    },
    GuideQuickFixDocCheck {
        path: "docs/guide/algebra-solve-systems.md",
        markdown: include_str!("../../docs/guide/algebra-solve-systems.md"),
        needles: &[
            "quick fix",
            "getting started",
            "use == to solve",
            "x^2 = 4",
            "x^2 == 4",
            "without auto-evaluating",
            "valid assignments",
            "phi = const",
            "explicit `solve(...)`",
            "solve for x",
            "solve for y",
            "solve(x + y == 3, x)",
            "solve(x + y == 3, y)",
            "zero-unknown",
            "raw `sage:` suppresses all quick fixes",
            "copy sage",
        ],
    },
    GuideQuickFixDocCheck {
        path: "docs/guide/syntax-and-operators.md",
        markdown: include_str!("../../docs/guide/syntax-and-operators.md"),
        needles: &[
            "quick-fix buttons",
            "error result cards",
            "getting started",
            "add )",
            "add ]",
            "remove )",
            "remove ]",
            "`(2 + 3`",
            "`[1, 2`",
            "`2)`",
            "`[1, 2]]`",
            "`(2]`",
            "mismatched delimiters",
            "every candidate must compile",
            "replace fot with ft",
            "replace kgg with kg",
            "`unit(fot)`",
            "`unit(kgg)`",
            "use == to solve",
            "x^2 = 4",
            "x^2 == 4",
            "raw `sage:` suppresses all quick fixes",
            "valid assignments",
            "phi = const",
            "explicit `solve(...)`",
        ],
    },
    GuideQuickFixDocCheck {
        path: "docs/guide/browser-settings-export.md",
        markdown: include_str!("../../docs/guide/browser-settings-export.md"),
        needles: &[
            "quick-fix buttons",
            "inline next to input diagnostics",
            "error result cards",
            "copy sage",
            "getting started",
            "replace fot with ft",
            "replace kgg with kg",
            "add )",
            "add ]",
            "remove )",
            "remove ]",
            "use == to solve",
            "x^2 = 4",
            "x^2 == 4",
            "replace simplfy with simplify",
            "replace s with m",
            "solve for x",
            "solve for y",
            "replace with #c",
            "`(2]`",
            "`5 m to ft`",
            "`foo(x)`",
            "`f(x)`",
            "raw `sage:` input suppresses all quick fixes",
            "valid assignments",
            "phi = const",
            "explicit `solve(...)`",
            "scipy",
            "ordinary buttons",
            "autocompletion rows",
            "esc",
        ],
    },
];

pub(super) const README_QUICK_FIX_NEEDLES: &[&str] = &[
    "quick-fix buttons",
    "inline",
    "error result cards",
    "copy sage",
    "exact token or span",
    "focuses the editor",
    "submit",
    "change history",
    "change selection",
    "hover tooltip",
    "native",
    "keyboard-accessible",
    "deterministic",
    "deduplicated",
    "capped at three per rule",
    "no extra worker calls",
    "dependencies",
    "narrow windows",
    "rail and desk",
    "color schemes",
    "raw `sage:` suppresses all quick fixes",
    "valid assignments",
    "phi = const",
    "explicit `solve(...)`",
    "replace fot with ft",
    "replace kgg with kg",
    "`unit(fot)`",
    "`unit(kgg)`",
    "replace with #c",
    "replace simplfy with simplify",
    "add )",
    "add ]",
    "remove )",
    "remove ]",
    "use == to solve",
    "replace s with m",
    "replace s with km",
    "replace s with cm",
    "solve for x",
    "solve for y",
    "x^2 == 4",
    "solve(x + y == 3, x)",
    "solve(x + y == 3, y)",
    "#spe",
    "#sped_of_light",
    "`(2 + 3`",
    "`[1, 2`",
    "`2)`",
    "`[1, 2]]`",
];

pub(super) const README_QUICK_FIX_BEHAVIOR_NEEDLES: &[&str] = &[
    "never evaluates",
    "will not be evaluated until",
    "refreshes the live preview and diagnostics",
    "no extra worker calls",
    "scipy",
    "unavailable",
];

pub(super) const QUICK_FIX_STALE_NEEDLES: &[&str] = &[
    "quick fixes are not implemented",
    "quick-fix buttons are not implemented",
    "quick fixes auto-evaluate",
    "quick fixes evaluate automatically",
    "quick fixes submit automatically",
    "clicking a quick fix evaluates",
    "clicking a quick fix submits",
    "clicking a quick fix auto-evaluates",
    "quick fixes change history",
    "quick fixes alter history",
    "quick fixes change the selection",
    "quick fixes are shown for raw `sage:`",
    "quick fixes apply to raw `sage:`",
    "quick fixes use a worker call",
    "quick fixes require a worker call",
    "quick fixes rewrite the whole document",
    "quick fixes clear the editor",
    "quick fixes replace the input and run it",
];

pub(super) const DIAGNOSTIC_CASES: &[(&str, &str, &str)] = &[
    ("unit(fot)", "Replace fot with ft", "unit(ft)"),
    ("5 m to fot", "Replace fot with ft", "5 m to ft"),
    ("unit(kgg)", "Replace kgg with kg", "unit(kg)"),
    ("#spe", "Replace with #c", "#c"),
    ("(2 + 3", "Add )", "(2 + 3)"),
    ("[1, 2", "Add ]", "[1, 2]"),
    ("2)", "Remove )", "2"),
    ("[1, 2]]", "Remove ]", "[1, 2]"),
    ("x^2 = 4", "Use == to solve", "x^2 == 4"),
];

pub(super) const ERROR_CASES: &[(&str, &[(&str, &str)])] = &[
    (
        "5 m to s",
        &[
            ("Replace s with m", "5 m to m"),
            ("Replace s with km", "5 m to km"),
            ("Replace s with cm", "5 m to cm"),
        ],
    ),
    (
        "x + y == 3",
        &[
            ("Solve for x", "solve(x + y == 3, x)"),
            ("Solve for y", "solve(x + y == 3, y)"),
        ],
    ),
    (
        "simplfy(x)",
        &[("Replace simplfy with simplify", "simplify(x)")],
    ),
    ("#sped_of_light", &[("Replace with #c", "#c")]),
];

pub(super) fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn fixture_catalog() -> ConstantsCatalog {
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
    ConstantsCatalog::from_response(response).expect("fixture catalog")
}

pub(super) fn unavailable_catalog() -> ConstantsCatalog {
    use crate::sage::protocol::{ErrorInfo, Response};
    let response = Response::Constants {
        id: 2,
        ok: true,
        available: false,
        codata: None,
        entries: Vec::new(),
        error: Some(ErrorInfo {
            kind: "ImportError".into(),
            message: "SciPy missing for test".into(),
        }),
    };
    ConstantsCatalog::from_response(response).expect("unavailable fixture catalog")
}

/// Concatenation of the project README and every canonical guide source.
///
/// Doc needle tests use this so behavior truth can live in the topical
/// `docs/guide/` reference files while the README stays a concise overview.
pub(super) fn canonical_docs() -> String {
    let mut docs = String::from(include_str!("../../README.md"));
    for source in GUIDE_SOURCES {
        docs.push('\n');
        docs.push_str(source.markdown);
    }
    docs
}

pub(super) fn documented_corpus() -> String {
    let mut all_docs = String::new();
    all_docs.push_str(include_str!("../../README.md"));
    for source in GUIDE_SOURCES {
        all_docs.push_str(source.markdown);
        all_docs.push('\n');
    }
    for entry in all_entries() {
        all_docs.push_str(entry.summary);
        all_docs.push('\n');
        all_docs.push_str(&entry.syntax.join(" "));
        all_docs.push('\n');
        if let Some(note) = entry.note {
            all_docs.push_str(note);
            all_docs.push('\n');
        }
    }
    normalize(&all_docs)
}

pub(super) fn assert_guide_quick_fix_needles() {
    for check in GUIDE_QUICK_FIX_CHECKS {
        let lower = normalize(&check.markdown.to_lowercase());
        for needle in check.needles {
            assert!(
                lower.contains(needle),
                "{} missing quick-fix documentation needle {needle:?}",
                check.path
            );
        }
    }
}

pub(super) fn assert_documented_quick_fixes_match_helpers() {
    let catalog = fixture_catalog();
    let unavailable = unavailable_catalog();
    let all_docs = documented_corpus();

    for (input, expected_label, expected_new_input) in DIAGNOSTIC_CASES {
        let diagnostics = crate::mathlang::compile(input)
            .err()
            .unwrap_or_else(|| panic!("`{input}` must produce a parser diagnostic"));
        let fixes = crate::assist::quick_fixes_for_diagnostics(input, &diagnostics, &catalog);
        assert_eq!(fixes.len(), 1, "`{input}`: {fixes:?}");
        let fix = &fixes[0];
        assert_eq!(fix.label, *expected_label, "documented label for `{input}`");
        assert_eq!(
            fix.new_input, *expected_new_input,
            "documented new input for `{input}`"
        );
        assert!(
            all_docs.contains(expected_label),
            "docs/Help missing documented quick-fix label {expected_label:?}"
        );
        assert!(
            all_docs.contains(expected_new_input),
            "docs/Help missing documented quick-fix new input {expected_new_input:?}"
        );
        let compiled = crate::mathlang::compile(&fix.new_input).unwrap_or_else(|diags| {
            panic!(
                "documented quick-fix rewrite `{}` for `{input}` failed to compile: {diags:?}",
                fix.new_input
            )
        });
        assert!(
            !compiled.sage_code.trim().is_empty(),
            "documented quick-fix rewrite `{}` compiled to empty Sage",
            fix.new_input
        );
        let tooltip = fix.tooltip.to_lowercase();
        assert!(
            tooltip.contains("enter") && tooltip.contains("submit"),
            "quick-fix tooltip must mention Enter/submit: {}",
            fix.tooltip
        );
    }

    for (input, expected) in ERROR_CASES {
        let fixes = crate::assist::quick_fixes_for_error(input, &catalog, &[]);
        assert_eq!(
            fixes.len(),
            expected.len(),
            "`{input}` error quick fixes: {fixes:?}"
        );
        for (fix, (expected_label, expected_new_input)) in fixes.iter().zip(*expected) {
            assert_eq!(fix.label, *expected_label, "documented label for `{input}`");
            assert_eq!(
                fix.new_input, *expected_new_input,
                "documented new input for `{input}`"
            );
            assert!(
                all_docs.contains(expected_label),
                "docs/Help missing documented quick-fix label {expected_label:?}"
            );
            assert!(
                all_docs.contains(expected_new_input),
                "docs/Help missing documented quick-fix new input {expected_new_input:?}"
            );
            let edit =
                crate::assist::replace_span(input, fix.span, &fix.replacement).expect("valid span");
            assert_eq!(fix.new_input, edit.input, "span rewrite for `{input}`");
            assert_eq!(
                fix.cursor, edit.cursor,
                "cursor after rewrite for `{input}`"
            );
            let compiled = crate::mathlang::compile(&fix.new_input).unwrap_or_else(|diags| {
                panic!(
                    "documented error quick-fix rewrite `{}` for `{input}` failed to compile: {diags:?}",
                    fix.new_input
                )
            });
            assert!(
                !compiled.sage_code.trim().is_empty(),
                "documented error quick-fix rewrite `{}` compiled to empty Sage",
                fix.new_input
            );
            let tooltip = fix.tooltip.to_lowercase();
            assert!(
                tooltip.contains("enter") && tooltip.contains("submit"),
                "error quick-fix tooltip must mention Enter/submit: {}",
                fix.tooltip
            );
        }
    }

    // Documented skipped cases: valid inputs, raw `sage:`, lookalikes,
    // mismatched delimiters, and compatible conversions.
    for valid in [
        "x = 4",
        "a = 5",
        "phi = const",
        "solve(x^2 = 4, x)",
        "solve(x + y == 3, x)",
    ] {
        assert!(
            crate::assist::quick_fixes_for_error(valid, &catalog, &[]).is_empty(),
            "valid input `{valid}` must not get error quick fixes"
        );
    }
    for raw in [
        "sage: simplfy(x)",
        "sage: x + y == 3",
        "sage: #sped_of_light",
        "sage: 5 m to s",
    ] {
        assert!(
            crate::assist::quick_fixes_for_error(raw, &catalog, &[]).is_empty(),
            "raw input `{raw}` must suppress quick fixes"
        );
    }
    let raw_diagnostic = crate::mathlang::diagnostics::Diagnostic {
        span: crate::mathlang::diagnostics::Span::new(6, 9),
        message: "unknown unit `fot`".to_string(),
        hint: None,
    };
    assert!(
        crate::assist::quick_fixes_for_diagnostics("sage: fot", &[raw_diagnostic], &catalog)
            .is_empty(),
        "raw `sage:` input must suppress inline quick fixes"
    );
    for input in ["foo(x)", "f(x)"] {
        assert!(
            crate::assist::quick_fixes_for_error(input, &catalog, &[]).is_empty(),
            "unknown function `{input}` must not get error quick fixes"
        );
        if let Err(diagnostics) = crate::mathlang::compile(input) {
            assert!(
                crate::assist::quick_fixes_for_diagnostics(input, &diagnostics, &catalog)
                    .is_empty(),
                "unknown function `{input}` must not get inline quick fixes"
            );
        }
    }
    let mismatched = crate::mathlang::compile("(2]").expect_err("mismatched `(2]`");
    assert!(
        crate::assist::quick_fixes_for_diagnostics("(2]", &mismatched, &catalog).is_empty(),
        "mismatched delimiters must not get inline quick fixes"
    );
    assert!(
        crate::assist::quick_fixes_for_error("(2]", &catalog, &[]).is_empty(),
        "mismatched delimiters must not get error quick fixes"
    );
    assert!(
        crate::assist::quick_fixes_for_error("5 m to ft", &catalog, &[]).is_empty(),
        "compatible conversions must not get error quick fixes"
    );

    // Unavailable SciPy catalog hides physical-constant quick fixes.
    let unavailable_diagnostics = crate::mathlang::compile("#spe").expect_err("unknown #spe");
    assert!(
        crate::assist::quick_fixes_for_diagnostics("#spe", &unavailable_diagnostics, &unavailable)
            .is_empty(),
        "constant quick fix must be hidden when SciPy is unavailable"
    );
    assert!(
        crate::assist::quick_fixes_for_error("#sped_of_light", &unavailable, &[]).is_empty(),
        "error-card constant quick fix must be hidden when SciPy is unavailable"
    );
}

pub(super) fn assert_no_stale_quick_fix_wording() {
    let mut docs: Vec<(&str, String)> = vec![("README.md", include_str!("../../README.md").into())];
    docs.extend(
        GUIDE_SOURCES
            .iter()
            .map(|source| (source.path, source.markdown.to_string())),
    );
    for (path, text) in docs {
        let lower = normalize(&text.to_lowercase());
        for stale in QUICK_FIX_STALE_NEEDLES {
            assert!(
                !lower.contains(stale),
                "{path} still contains stale quick-fix wording {stale:?}"
            );
        }
    }
    for entry in all_entries() {
        let text = normalize(
            &format!(
                "{} {} {}",
                entry.summary,
                entry.note.unwrap_or_default(),
                entry.syntax.join(" ")
            )
            .to_lowercase(),
        );
        for stale in QUICK_FIX_STALE_NEEDLES {
            assert!(
                !text.contains(stale),
                "help entry {} still contains stale quick-fix wording {stale:?}",
                entry.key
            );
        }
    }
}
