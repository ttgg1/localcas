use super::*;
use crate::cas::protocol::{PlotDataWire, PlotSeriesWire};
use crate::cas::{BackendCapabilities, BackendId};

fn base_wire() -> InspectWire {
    InspectWire {
        var: "x".to_string(),
        simplified: Some("x^3 - 3*x".to_string()),
        derivative1: Some("3*x^2 - 3".to_string()),
        derivative2: Some("6*x".to_string()),
        derivative3: Some("6".to_string()),
        taylor: Some(InspectTaylorWire {
            point: "0".to_string(),
            order: 3,
            polynomial: "x^3 - 3*x".to_string(),
            remainder_note: Some("truncated".to_string()),
        }),
        real_roots: vec![
            InspectRootWire {
                expression: "sqrt(3)".to_string(),
                numeric: Some(1.7320508),
                approximation: Some("1.73205".to_string()),
                multiplicity: Some(1),
                interval: Some("(1, 2)".to_string()),
            },
            InspectRootWire {
                expression: "0".to_string(),
                numeric: Some(0.0),
                approximation: Some("0".to_string()),
                multiplicity: Some(1),
                interval: None,
            },
        ],
        complex_roots: vec![InspectRootWire {
            expression: "1 + i".to_string(),
            numeric: None,
            approximation: Some("1+1i".to_string()),
            multiplicity: Some(1),
            interval: None,
        }],
        stationary: vec![InspectStationaryWire {
            x: "-1".to_string(),
            x_numeric: Some(-1.0),
            y: "2".to_string(),
            y_numeric: Some(2.0),
            classification: "local maximum".to_string(),
            second_derivative: Some("-6".to_string()),
            note: None,
        }],
        inflection_points: vec![InspectPointWire {
            expression: "0".to_string(),
            numeric: Some(0.0),
            y: Some(0.0),
            classification: "inflection point".to_string(),
        }],
        asymptotes: vec![
            InspectAsymptoteWire {
                kind: "vertical".to_string(),
                location: "x = 1".to_string(),
                detail: "pole".to_string(),
                numeric: Some(1.0),
            },
            InspectAsymptoteWire {
                kind: "horizontal".to_string(),
                location: "y = 0".to_string(),
                detail: "end behavior".to_string(),
                numeric: Some(0.0),
            },
        ],
        limits: vec![InspectLimitWire {
            target: "oo".to_string(),
            direction: String::new(),
            value: "oo".to_string(),
            kind: "infinite".to_string(),
        }],
        monotonicity: vec![InspectIntervalWire {
            lower: "-inf".to_string(),
            upper: "1".to_string(),
            behavior: "increasing".to_string(),
            note: None,
        }],
        concavity: vec![InspectIntervalWire {
            lower: "-inf".to_string(),
            upper: "0".to_string(),
            behavior: "concave down".to_string(),
            note: None,
        }],
        symmetry: vec!["odd".to_string()],
        domain: Some("Reals".to_string()),
        continuity: Some("Continuous".to_string()),
        differentiability: Some("Differentiable".to_string()),
        notable_values: vec![InspectNotableValueWire {
            x: "0".to_string(),
            f: "0".to_string(),
            f1: "-3".to_string(),
            f2: "0".to_string(),
        }],
        polynomial: Some(InspectPolynomialWire {
            kind: "polynomial".to_string(),
            degree: Some(3),
            leading: Some("1".to_string()),
            numerator: None,
            denominator: None,
            factorization: Some("(x^2 - 3)*x".to_string()),
            intercepts: vec!["f(0) = 0".to_string()],
            fixed_points: vec!["-2".to_string(), "2".to_string(), "0".to_string()],
            removable_holes: vec![],
        }),
        plot: Some(PlotDataWire {
            var: "x".to_string(),
            x_range: Some([-5.0, 5.0]),
            series: vec![PlotSeriesWire {
                label: "x^3 - 3*x".to_string(),
                expression: "x^3 - 3*x".to_string(),
                points: vec![[-2.0, -2.0], [0.0, 0.0], [2.0, 2.0]],
            }],
        }),
        assumptions: vec!["real analysis".to_string()],
        warnings: vec!["sample warning".to_string()],
        ..Default::default()
    }
}

fn target() -> InspectTarget {
    InspectTarget {
        source: "x^3 - 3*x".to_string(),
        variable: "x".to_string(),
    }
}

#[test]
fn parse_inspect_command_accepts_function_and_rejects_bad_forms() {
    let parsed = parse_inspect_command("inspect(x^3 - 3*x)")
        .unwrap()
        .unwrap();
    assert_eq!(parsed.source, "x^3 - 3*x");
    assert_eq!(parsed.variable, "x");
    assert!(parse_inspect_command("x^3 - 3*x").unwrap().is_none());
    assert!(parse_inspect_command("inspection(x)").unwrap().is_none());
    let err = parse_inspect_command("inspect(x + y)").unwrap_err();
    assert!(err[0].message.contains("exactly one free variable"));
    let err = parse_inspect_command("inspect()").unwrap_err();
    assert!(!err.is_empty());
    let err = parse_inspect_command("inspect(5)").unwrap_err();
    assert!(err[0].message.contains("free variable"));
    let err = parse_inspect_command("inspect(5 m)").unwrap_err();
    assert!(err[0].message.contains("scalar function"));
    let err = parse_inspect_command("inspect(int x^2 dx)").unwrap_err();
    assert!(err[0].message.contains("scalar function"));
}

#[test]
fn target_for_input_accepts_scalar_expression_and_assignment_rhs_only() {
    let expr = target_for_input("x^2 - 1").unwrap();
    assert_eq!(expr.source, "x^2 - 1");
    assert_eq!(expr.variable, "x");
    let assignment = target_for_input("f = t^2").unwrap();
    assert_eq!(assignment.source, "t^2");
    assert_eq!(assignment.variable, "t");
    for invalid in [
        "x + y",
        "5",
        "[1,2;3,4]",
        "5 m",
        "plot(x^2)",
        "solve(x^2 = 1, x)",
        "int x^2 dx",
        "d/dx sin(x)",
        "lim x->0 sin(x)/x",
        "f = const",
        "sage: x",
    ] {
        assert!(target_for_input(invalid).is_none(), "{invalid}");
    }
}

#[test]
fn analysis_from_wire_exposes_all_sections_markers_and_csv() {
    let wire = base_wire();
    let analysis = analysis_from_wire(
        &target(),
        BackendId::Sage,
        "SageMath",
        &BackendCapabilities::sage(),
        [-5.0, 5.0],
        "0",
        3,
        Some(42),
        7,
        wire,
    );
    assert_eq!(analysis.status, InspectStatus::Ready);
    let Section::Ready(overview) = &analysis.overview else {
        panic!("overview ready");
    };
    assert_eq!(overview.parity.as_deref(), Some("odd"));
    assert!(overview.family.contains("polynomial of degree 3"));
    assert_eq!(overview.simplified.as_deref(), Some("x^3 - 3*x"));

    let Section::Ready(forms) = &analysis.forms else {
        panic!("forms ready");
    };
    assert_eq!(forms.original, "x^3 - 3*x");
    assert_eq!(forms.forms[0].label, "Simplified form");
    assert!(forms.forms[0].preferred);

    let Section::Ready(plot) = &analysis.plot else {
        panic!("plot ready");
    };
    assert_eq!(plot.data.series.len(), 1);
    let kinds: Vec<MarkerKind> = plot.markers.iter().map(|marker| marker.kind).collect();
    assert!(kinds.contains(&MarkerKind::Root));
    assert!(kinds.contains(&MarkerKind::Maximum));
    assert!(kinds.contains(&MarkerKind::Inflection));
    assert!(kinds.contains(&MarkerKind::VerticalAsymptote));
    assert!(kinds.contains(&MarkerKind::HorizontalAsymptote));
    // Non-color glyphs exist for every marker kind.
    for kind in [
        MarkerKind::Root,
        MarkerKind::Minimum,
        MarkerKind::Maximum,
        MarkerKind::StationaryInflection,
        MarkerKind::Inflection,
        MarkerKind::Saddle,
        MarkerKind::CriticalPoint,
        MarkerKind::VerticalAsymptote,
        MarkerKind::HorizontalAsymptote,
        MarkerKind::Discontinuity,
    ] {
        assert!(!kind.glyph().is_empty());
        assert!(!kind.label().is_empty());
    }

    let Section::Ready(derivatives) = &analysis.derivatives else {
        panic!("derivatives ready");
    };
    assert_eq!(derivatives.derivatives.len(), 3);
    assert_eq!(derivatives.monotonicity[0].behavior, "increasing");
    assert_eq!(derivatives.concavity[0].behavior, "concave down");
    assert_eq!(derivatives.inflection_points.len(), 1);

    let Section::Ready(series) = &analysis.series else {
        panic!("series ready");
    };
    assert_eq!(series.order, 3);
    assert_eq!(series.point, "0");

    let Section::Ready(roots) = &analysis.roots else {
        panic!("roots ready");
    };
    assert_eq!(roots.real.len(), 2);
    assert_eq!(roots.real[0].numeric, Some(0.0));
    assert_eq!(roots.complex.len(), 1);
    let csv = roots_csv(roots, "x");
    assert!(csv.starts_with("x,kind,expression"));
    assert!(csv.contains("complex"));

    let Section::Ready(stationary) = &analysis.stationary else {
        panic!("stationary ready");
    };
    assert_eq!(stationary.points[0].classification, "local maximum");
    assert!(stationary_csv(&stationary.points).contains("local maximum"));

    let Section::Ready(limits) = &analysis.limits else {
        panic!("limits ready");
    };
    assert_eq!(limits.asymptotes.len(), 2);

    let Section::Ready(intervals) = &analysis.intervals else {
        panic!("intervals ready");
    };
    assert_eq!(intervals.symmetry, vec!["odd".to_string()]);

    let Section::Ready(additional) = &analysis.additional else {
        panic!("additional ready");
    };
    assert_eq!(additional.polynomial.as_ref().unwrap().degree, Some(3));
    assert!(notable_values_csv(&additional.notable_values, "x").starts_with("x,f,f',f''"));

    let Section::Ready(provenance) = &analysis.provenance else {
        panic!("provenance ready");
    };
    assert!(provenance.exact);
    assert_eq!(provenance.warnings, vec!["sample warning".to_string()]);
    assert!(matches!(
        analysis.multivariable,
        Section::Unsupported(ref reason) if reason.contains("Multivariable")
    ));
}

#[test]
fn sympy_wire_reports_plot_unsupported_honestly() {
    let mut wire = base_wire();
    wire.plot = None;
    wire.unsupported.push(InspectUnsupportedWire {
        section: "plot".to_string(),
        reason: "Plots require the SageMath backend; select SageMath in Settings.".to_string(),
    });
    let analysis = analysis_from_wire(
        &target(),
        BackendId::SymPy,
        "SymPy",
        &BackendCapabilities::sympy(),
        [-5.0, 5.0],
        "0",
        3,
        None,
        1,
        wire,
    );
    assert!(
        matches!(analysis.plot, Section::Unsupported(ref reason) if reason.contains("Plots require the SageMath backend")),
        "{:?}",
        analysis.plot
    );
    assert!(analysis.forms.is_ready());
    assert!(analysis.derivatives.is_ready());
    assert!(analysis.series.is_ready());
    assert!(analysis.roots.is_ready());
    assert!(analysis.stationary.is_ready());
}

#[test]
fn unsupported_backend_shows_overview_and_explicit_unsupported_sections() {
    let analysis = unsupported_analysis(
        &target(),
        BackendId::Maxima,
        "Maxima",
        &BackendCapabilities::maxima(),
        [-5.0, 5.0],
        "0",
        3,
        1,
    );
    assert_eq!(analysis.status, InspectStatus::Ready);
    assert!(analysis.overview.is_ready());
    assert!(matches!(
        analysis.forms,
        Section::Unsupported(ref reason) if reason.contains("SageMath or SymPy")
    ));
    assert!(matches!(
        analysis.plot,
        Section::Unsupported(ref reason) if reason.contains("SageMath or SymPy")
    ));
    assert!(matches!(
        analysis.provenance,
        Section::Ready(ref section) if !section.exact && !section.warnings.is_empty()
    ));
}

#[test]
fn structural_summary_and_friendly_conversion_are_deterministic() {
    let (family, parity) = structural_summary("x^3 - 3*x", "x");
    assert!(family.contains("polynomial of degree 3"));
    assert_eq!(parity.as_deref(), Some("odd"));
    let (family, parity) = structural_summary("x^2 + 1", "x");
    assert!(family.contains("polynomial of degree 2"));
    assert_eq!(parity.as_deref(), Some("even"));
    let (family, parity) = structural_summary("sin(x)", "x");
    assert!(family.contains("trigonometric"));
    assert_eq!(parity.as_deref(), Some("odd"));
    let (family, _parity) = structural_summary("1/x", "x");
    assert!(family.contains("rational"));
    assert_eq!(friendly_expression("x**2 - 3*x"), "x^2 - 3*x");
    assert_eq!(friendly_expression("Abs(x) + E**x"), "abs(x) + e^x");
}

#[test]
fn wire_json_roundtrips_with_defaults() {
    let wire = base_wire();
    let json = serde_json::to_string(&wire).unwrap();
    let parsed: InspectWire = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, wire);
    let minimal: InspectWire = serde_json::from_str("{}").unwrap();
    assert_eq!(minimal, InspectWire::default());
}
