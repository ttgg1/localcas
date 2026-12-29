use super::*;
use std::collections::BTreeMap;

fn series(label: &str, points: &[(f64, f64)]) -> PlotSeries {
    PlotSeries::new(
        label,
        label,
        points.iter().map(|&(x, y)| PlotPoint { x, y }).collect(),
    )
}

#[test]
fn point_requires_finite_coordinates() {
    assert_eq!(PlotPoint::new(1.0, 2.0), Some(PlotPoint { x: 1.0, y: 2.0 }));
    assert_eq!(PlotPoint::new(f64::NAN, 0.0), None);
    assert_eq!(PlotPoint::new(0.0, f64::INFINITY), None);
    assert_eq!(PlotPoint::new(f64::NEG_INFINITY, 0.0), None);
    assert_eq!(
        PlotPoint::from_array([3.0, 4.0]).unwrap().into_array(),
        [3.0, 4.0]
    );
}

#[test]
fn series_normalization_filters_sorts_and_caps() {
    let mut raw = vec![
        PlotPoint { x: 2.0, y: 4.0 },
        PlotPoint {
            x: f64::NAN,
            y: 1.0,
        },
        PlotPoint { x: 1.0, y: 1.0 },
        PlotPoint {
            x: 3.0,
            y: f64::INFINITY,
        },
        PlotPoint { x: 0.0, y: 0.0 },
    ];
    raw.reverse();
    let normalized = PlotSeries::new("curve", "x^2", raw).normalized().unwrap();
    assert_eq!(
        normalized.points,
        vec![
            PlotPoint { x: 0.0, y: 0.0 },
            PlotPoint { x: 1.0, y: 1.0 },
            PlotPoint { x: 2.0, y: 4.0 },
        ]
    );
    assert_eq!(normalized.expression, "x^2");
    assert!(normalized.validate(0).is_ok());

    let too_many: Vec<PlotPoint> = (0..MAX_PLOT_POINTS_PER_SERIES + 50)
        .map(|i| PlotPoint {
            x: i as f64,
            y: 0.0,
        })
        .collect();
    assert!(PlotSeries::new("huge", "", too_many.clone())
        .validate(0)
        .is_err());
    let capped = PlotSeries::new("huge", "", too_many).normalized().unwrap();
    assert_eq!(capped.points.len(), MAX_PLOT_POINTS_PER_SERIES);
    assert_eq!(capped.points.first().unwrap().x, 0.0);
    assert_eq!(
        capped.points.last().unwrap().x,
        (MAX_PLOT_POINTS_PER_SERIES + 49) as f64
    );
    assert!(capped.validate(0).is_ok());
}

#[test]
fn data_normalization_caps_series_and_range() {
    let many = (0..MAX_PLOT_SERIES + 3)
        .map(|i| series(&format!("s{i}"), &[(0.0, i as f64), (1.0, i as f64)]))
        .collect();
    let normalized = PlotData::new(" ", Some([5.0, -5.0]), many)
        .normalized()
        .unwrap();
    assert_eq!(normalized.var, "x");
    assert_eq!(normalized.x_range, Some([-5.0, 5.0]));
    assert_eq!(normalized.series.len(), MAX_PLOT_SERIES);
    assert!(normalized.validate().is_ok());

    let non_finite_range =
        PlotData::new("x", Some([f64::NAN, 5.0]), vec![series("a", &[(0.0, 0.0)])])
            .normalized()
            .unwrap();
    assert_eq!(non_finite_range.x_range, None);

    let empty = PlotData::new(
        "x",
        Some([-1.0, 1.0]),
        vec![series("nan", &[(f64::NAN, 1.0)])],
    )
    .normalized();
    assert_eq!(empty, None);
}

#[test]
fn data_normalization_discards_invalid_series_before_capping() {
    let mut raw = vec![
        series("empty", &[]),
        series("nonfinite", &[(f64::NAN, 1.0)]),
    ];
    for index in 0..MAX_PLOT_SERIES {
        raw.push(series(
            &format!("s{index}"),
            &[(0.0, index as f64), (1.0, index as f64)],
        ));
    }
    let normalized = PlotData::new("x", None, raw).normalized().unwrap();
    assert_eq!(normalized.series.len(), MAX_PLOT_SERIES);
    assert_eq!(normalized.series[0].label, "s0");
    assert_eq!(
        normalized.series[MAX_PLOT_SERIES - 1].label,
        format!("s{}", MAX_PLOT_SERIES - 1)
    );
    assert!(normalized.validate().is_ok());
}

#[test]
fn data_validation_reports_shape_errors() {
    assert_eq!(
        PlotData::new("", None, vec![series("a", &[(0.0, 0.0)])]).validate(),
        Err(PlotDataError::EmptyVar)
    );
    assert_eq!(
        PlotData::new("x", Some([1.0, -1.0]), vec![series("a", &[(0.0, 0.0)])]).validate(),
        Err(PlotDataError::InvalidRange)
    );
    assert_eq!(
        PlotData::new("x", None, vec![]).validate(),
        Err(PlotDataError::NoSeries)
    );
    assert_eq!(
        PlotData::new("x", None, vec![series("a", &[])]).validate(),
        Err(PlotDataError::EmptySeries { series: 0 })
    );
    assert_eq!(
        PlotData::new("x", None, vec![series("a", &[(f64::NAN, 0.0)])]).validate(),
        Err(PlotDataError::NonFinitePoint {
            series: 0,
            point: 0
        })
    );
}

#[test]
fn sage_worker_exposes_structured_plot_hooks() {
    let worker = include_str!("../sage/worker/50_eval.py");
    for needle in [
        "plot_params",
        "plot_data",
        "xdata",
        "ydata",
        "_MAX_PLOT_SERIES",
        "_MAX_PLOT_POINTS",
        "_extract_plot_data",
        "math.isfinite",
    ] {
        assert!(worker.contains(needle), "worker must contain {needle}");
    }
}

#[test]
fn sage_worker_validates_plot_params_payloads() {
    let worker = include_str!("../sage/worker/50_eval.py");
    for needle in [
        "plot_params must be an object mapping names to numbers",
        "not name.isidentifier()",
        "name.startswith(\"__\")",
        "name == \"plot\"",
        "isinstance(value, bool)",
        "not math.isfinite(float(value))",
        "plot_params.%s must be a finite number",
    ] {
        assert!(
            worker.contains(needle),
            "worker must reject invalid params via {needle}"
        );
    }
}

#[test]
fn pure_model_serde_roundtrip() {
    let data = PlotData::new(
        "x",
        Some([-5.0, 5.0]),
        vec![PlotSeries::new(
            "sin(x)",
            "sin(x)",
            vec![
                PlotPoint { x: -5.0, y: 0.9589 },
                PlotPoint { x: 0.0, y: 0.0 },
            ],
        )],
    );
    let json = serde_json::to_string(&data).unwrap();
    assert_eq!(serde_json::from_str::<PlotData>(&json).unwrap(), data);
    assert!(data.validate().is_ok());
}

#[test]
fn plot_spec_single_series_and_default_bounds() {
    let spec = plot_spec_from_input("plot(sin(x), x=-5..5)", &[]).unwrap();
    assert_eq!(spec.input, "plot(sin(x), x=-5..5)");
    assert_eq!(spec.var, "x");
    assert_eq!(spec.lower.as_deref(), Some("-5"));
    assert_eq!(spec.upper.as_deref(), Some("5"));
    assert_eq!(
        spec.series,
        vec![PlotSeriesSpec {
            expression: "sin(x)".to_string(),
            label: "sin(x)".to_string(),
        }]
    );
    assert!(spec.parameters.is_empty());

    let default_range = plot_spec_from_input("plot(x^2)", &[]).unwrap();
    assert_eq!(default_range.var, "x");
    assert_eq!(default_range.lower, None);
    assert_eq!(default_range.upper, None);
    assert_eq!(default_range.series[0].label, "x^2");

    let prefix = plot_spec_from_input("plot x^2 0 2", &[]).unwrap();
    assert_eq!(prefix.series[0].expression, "x^2");
    assert_eq!(prefix.lower.as_deref(), Some("0"));
    assert_eq!(prefix.upper.as_deref(), Some("2"));

    let other_var = plot_spec_from_input("plot(sin(t), t=-pi..pi)", &[]).unwrap();
    assert_eq!(other_var.var, "t");
    assert_eq!(other_var.lower.as_deref(), Some("-pi"));
    assert_eq!(other_var.upper.as_deref(), Some("pi"));
}

#[test]
fn plot_spec_multi_series_vector_literal_preserves_order_and_labels() {
    let spec = plot_spec_from_input("plot([sin(x), cos(x)], x=-5..5)", &[]).unwrap();
    assert_eq!(spec.var, "x");
    assert_eq!(
        spec.series,
        vec![
            PlotSeriesSpec {
                expression: "sin(x)".to_string(),
                label: "sin(x)".to_string(),
            },
            PlotSeriesSpec {
                expression: "cos(x)".to_string(),
                label: "cos(x)".to_string(),
            },
        ]
    );

    let compiled = crate::mathlang::compile("plot([sin(x), cos(x)], x=-5..5)").unwrap();
    assert!(compiled
        .sage_code
        .contains(r#"legend_label=["sin(x)", "cos(x)"]"#));
    assert_eq!(
        spec.series
            .iter()
            .map(|series| series.label.as_str())
            .collect::<Vec<_>>(),
        vec!["sin(x)", "cos(x)"]
    );
}

#[test]
fn plot_spec_discovers_expression_and_bound_parameters() {
    let spec = plot_spec_from_input("plot(a*sin(b*x), x=-c..c)", &[]).unwrap();
    assert_eq!(
        spec.parameter_names(),
        vec!["a", "b", "c"],
        "expression and bound free variables should be parameters"
    );
    assert_eq!(
        spec.parameter_names(),
        discover_parameters_from_input("plot(a*sin(b*x), x=-c..c)", &[]).unwrap()
    );
    let crate::mathlang::ast::Calculation::Expression(parsed_plot) =
        crate::mathlang::parse("plot(a*sin(b*x), x=-c..c)").unwrap()
    else {
        panic!("expected parsed plot");
    };
    assert_eq!(discover_parameters(&parsed_plot, &[]), vec!["a", "b", "c"]);

    let shared = plot_spec_from_input("plot([a*x, a*b*x], x=-b..b)", &[]).unwrap();
    assert_eq!(shared.parameter_names(), vec!["a", "b"]);

    let session = vec!["c".to_string()];
    let filtered = plot_spec_from_input("plot(a*sin(b*x), x=-c..c)", &session).unwrap();
    assert_eq!(filtered.parameter_names(), vec!["a", "b"]);
}

#[test]
fn plot_spec_excludes_constants_functions_imaginary_and_session_names() {
    let spec = plot_spec_from_input("plot(a*sin(x) + pi + e + i*x + #c, x=-1..1)", &[]).unwrap();
    assert_eq!(spec.parameter_names(), vec!["a"]);

    let session = vec!["a".to_string(), "b".to_string()];
    let excluded = plot_spec_from_input("plot(a*x + b*x, x=-1..1)", &session).unwrap();
    assert!(excluded.parameters.is_empty());

    let only_constants = plot_spec_from_input("plot(sin(x) + cos(x) + pi, x=-1..1)", &[]).unwrap();
    assert!(only_constants.parameters.is_empty());
}

#[test]
fn plot_parameter_defaults_reset_and_expanded_slider_bounds() {
    let mut parameter = PlotParameter::new("a");
    assert_eq!(parameter.value, 1.0);
    assert_eq!(parameter.default, 1.0);
    assert_eq!(parameter.min, -5.0);
    assert_eq!(parameter.max, 5.0);
    assert_eq!(parameter.step, 0.1);
    assert!(parameter.is_default());
    assert_eq!(parameter.slider_bounds(), (-5.0, 5.0));

    assert_eq!(parameter.set_value(10.0).unwrap(), 10.0);
    assert_eq!(parameter.slider_bounds(), (-5.0, 10.0));
    assert_eq!(parameter.set_value(-8.5).unwrap(), -8.5);
    assert_eq!(parameter.slider_bounds(), (-8.5, 5.0));
    assert!(!parameter.is_default());
    parameter.reset();
    assert_eq!(parameter.value, 1.0);
    assert_eq!(parameter.slider_bounds(), (-5.0, 5.0));

    let mut parameters = vec![PlotParameter::new("a"), PlotParameter::new("b")];
    parameters[0].set_value(3.0).unwrap();
    parameters[1].set_value(-4.0).unwrap();
    reset_parameters(&mut parameters);
    assert!(parameters.iter().all(PlotParameter::is_default));

    assert_eq!(expand_slider_bounds(0.0, 1.0, 2.0), (0.0, 2.0));
    assert_eq!(expand_slider_bounds(0.0, 1.0, -0.5), (-0.5, 1.0));
}

#[test]
fn parameter_validation_accepts_finite_values_and_rejects_invalid_text() {
    assert_eq!(parse_parameter_text(" 2 ").unwrap(), 2.0);
    assert_eq!(parse_parameter_text("-1.5").unwrap(), -1.5);
    assert_eq!(parse_parameter_text("1e3").unwrap(), 1000.0);
    assert_eq!(parse_parameter_text(".5").unwrap(), 0.5);
    assert_eq!(parse_parameter_text("42").unwrap(), 42.0);
    assert_eq!(parse_parameter_text("100").unwrap(), 100.0);

    assert_eq!(parse_parameter_text(""), Err(ParameterValueError::Blank));
    assert_eq!(parse_parameter_text("   "), Err(ParameterValueError::Blank));
    assert_eq!(
        parse_parameter_text("abc"),
        Err(ParameterValueError::InvalidNumber)
    );
    assert_eq!(
        parse_parameter_text("1,5"),
        Err(ParameterValueError::InvalidNumber)
    );
    assert_eq!(
        parse_parameter_text("NaN"),
        Err(ParameterValueError::NonFinite)
    );
    assert_eq!(
        parse_parameter_text("inf"),
        Err(ParameterValueError::NonFinite)
    );
    assert_eq!(
        parse_parameter_text("-infinity"),
        Err(ParameterValueError::NonFinite)
    );

    assert_eq!(validate_parameter_value(3.25), Ok(3.25));
    assert_eq!(
        validate_parameter_value(f64::NAN),
        Err(ParameterValueError::NonFinite)
    );
    assert_eq!(
        validate_parameter_value(f64::INFINITY),
        Err(ParameterValueError::NonFinite)
    );
    assert_eq!(
        validate_parameter_value(f64::NEG_INFINITY),
        Err(ParameterValueError::NonFinite)
    );
    assert_eq!(validate_parameter_value(-0.0), Ok(0.0));

    let mut parameter = PlotParameter::new("a");
    parameter.set_text("100").unwrap();
    assert_eq!(parameter.value, 100.0);
    assert_eq!(
        parameter.set_text("NaN"),
        Err(ParameterValueError::NonFinite)
    );
    assert_eq!(parameter.value, 100.0, "invalid text preserves last value");
    assert_eq!(
        parameter.set_value(f64::INFINITY),
        Err(ParameterValueError::NonFinite)
    );
    assert_eq!(parameter.value, 100.0);
}

#[test]
fn parameter_percent_and_step_helpers() {
    let parameter = PlotParameter::new("a");
    assert_eq!(parameter.effective_step(), 0.1);
    assert!((parameter.snap_to_step(2.34) - 2.3).abs() < 1e-12);
    assert_eq!(parameter.snap_to_step(-0.04), 0.0);
    assert!(parameter.snap_to_step(f64::NAN).is_nan());

    assert_eq!(parameter.slider_percent(-5.0), 0.0);
    assert_eq!(parameter.slider_percent(0.0), 50.0);
    assert_eq!(parameter.slider_percent(5.0), 100.0);
    assert_eq!(parameter.slider_percent(20.0), 100.0);
    assert!((parameter.value_from_percent(50.0) - 0.0).abs() < 1e-12);
    assert_eq!(parameter.value_from_percent(0.0), -5.0);
    assert_eq!(parameter.value_from_percent(100.0), 5.0);

    let mut invalid = PlotParameter::new("a");
    invalid.step = 0.0;
    assert_eq!(invalid.effective_step(), DEFAULT_PARAMETER_STEP);
    invalid.step = f64::NAN;
    assert_eq!(invalid.effective_step(), DEFAULT_PARAMETER_STEP);

    let mut outside = PlotParameter::new("a");
    outside.set_value(10.0).unwrap();
    assert_eq!(outside.slider_bounds(), (-5.0, 10.0));
    assert_eq!(outside.slider_percent(10.0), 100.0);
    assert_eq!(outside.slider_percent(2.5), 50.0);
    assert_eq!(outside.value_from_percent(50.0), 2.5);
}

#[test]
fn parameter_substitutions_are_sorted_and_locale_independent() {
    let mut a = PlotParameter::new("a");
    let mut b = PlotParameter::new("b");
    a.set_value(2.0).unwrap();
    b.set_value(0.5).unwrap();
    assert_eq!(
        format_parameter_substitutions(&[b.clone(), a.clone()]),
        "a = 2, b = 0.5"
    );
    assert_eq!(format_parameter_substitutions(&[]), "");
    assert_eq!(format_parameter_value(2.0), "2");
    assert_eq!(format_parameter_value(1.5), "1.5");
    assert_eq!(format_parameter_value(0.1), "0.1");
    assert_eq!(format_parameter_value(-0.0), "0");
    assert!(!format_parameter_value(1.5).contains(','));

    let mut values = BTreeMap::new();
    values.insert("b".to_string(), 1.0);
    values.insert("a".to_string(), 2.0);
    assert_eq!(format_parameter_map_substitutions(&values), "a = 2, b = 1");

    let spec = plot_spec_from_input("plot(a*sin(b*x), x=-5..5)", &[]).unwrap();
    let mut parameters = spec.parameters.clone();
    parameters[0].set_value(2.0).unwrap();
    assert_eq!(
        format_plot_summary(&spec, &parameters),
        "plot(a*sin(b*x), x=-5..5) (a = 2, b = 1)"
    );
    assert_eq!(
        spec.summary_with_parameters(&parameters),
        "plot(a*sin(b*x), x=-5..5) (a = 2, b = 1)"
    );
    assert_eq!(format_plot_summary(&spec, &[]), "plot(a*sin(b*x), x=-5..5)");
}

#[test]
fn csv_serializer_includes_labels_headers_and_visibility() {
    let data = PlotData::new(
        "x",
        Some([-1.0, 1.0]),
        vec![
            PlotSeries::new(
                "a,b",
                "a,b",
                vec![PlotPoint { x: -1.0, y: 0.5 }, PlotPoint { x: 1.0, y: -0.0 }],
            ),
            PlotSeries::new("say \"hi\"", "", vec![PlotPoint { x: 0.0, y: 2.0 }]),
            PlotSeries::new("", "x^2", vec![PlotPoint { x: 2.0, y: 4.0 }]),
        ],
    );
    let csv = plot_data_to_csv(&data);
    assert_eq!(
        csv,
        "series,x,y\n\"a,b\",-1,0.5\n\"a,b\",1,0\n\"say \"\"hi\"\"\",0,2\nx^2,2,4\n"
    );
    assert!(csv.lines().next().unwrap() == "series,x,y");

    let visible = plot_data_to_csv_visible(&data, &[false, true]);
    assert_eq!(visible, "series,x,y\n\"say \"\"hi\"\"\",0,2\nx^2,2,4\n");
    assert_eq!(
        plot_data_to_csv_visible(&data, &[false, false, false]),
        "series,x,y\n"
    );
}

#[test]
fn series_visibility_helpers_default_visible_and_toggle() {
    assert!(is_series_visible(&[], 0));
    assert!(!is_series_visible(&[false], 0));
    assert!(is_series_visible(&[false], 1));
    assert_eq!(
        normalize_series_visibility(3, &[false]),
        vec![false, true, true]
    );
    assert_eq!(normalize_series_visibility(1, &[true, false]), vec![true]);

    let mut visibility = vec![false];
    toggle_series_visibility(&mut visibility, 3, 1);
    assert_eq!(visibility, vec![false, false, true]);
    toggle_series_visibility(&mut visibility, 3, 1);
    assert_eq!(visibility, vec![false, true, true]);
    toggle_series_visibility(&mut visibility, 3, 9);
    assert_eq!(visibility, vec![false, true, true]);
    toggle_series_visibility(&mut visibility, 2, 2);
    assert_eq!(visibility, vec![false, true]);
}

#[test]
fn nearest_point_lookup_reports_coordinates_distance_and_label() {
    let data = PlotData::new(
        "x",
        None,
        vec![
            PlotSeries::new(
                "first",
                "",
                vec![PlotPoint { x: 0.0, y: 0.0 }, PlotPoint { x: 1.0, y: 1.0 }],
            ),
            PlotSeries::new("second", "", vec![PlotPoint { x: 3.0, y: 4.0 }]),
        ],
    );
    let hit = nearest_plot_point(&data, &[], [0.9, 1.2]).unwrap();
    assert_eq!(hit.series_index, 0);
    assert_eq!(hit.point_index, 1);
    assert_eq!(hit.label, "first");
    assert_eq!((hit.x, hit.y), (1.0, 1.0));
    assert!((hit.distance - 0.1_f64.hypot(0.2)).abs() < 1e-12);

    let second_hit = nearest_plot_point(&data, &[], [3.0, 4.0]).unwrap();
    assert_eq!(second_hit.series_index, 1);
    assert_eq!(second_hit.label, "second");
    assert_eq!(second_hit.distance, 0.0);

    assert_eq!(
        nearest_plot_point(&data, &[false, true], [0.0, 0.0])
            .unwrap()
            .series_index,
        1
    );
    assert_eq!(nearest_plot_point(&data, &[false, false], [0.0, 0.0]), None);
    assert_eq!(nearest_plot_point(&data, &[], [f64::NAN, 0.0]), None);

    let tie = PlotData::new(
        "x",
        None,
        vec![
            PlotSeries::new("a", "", vec![PlotPoint { x: -1.0, y: 0.0 }]),
            PlotSeries::new("b", "", vec![PlotPoint { x: 1.0, y: 0.0 }]),
        ],
    );
    assert_eq!(
        nearest_plot_point(&tie, &[], [0.0, 0.0]).unwrap().label,
        "a"
    );

    let fallback = PlotData::new(
        "x",
        None,
        vec![PlotSeries::new("", "", vec![PlotPoint { x: 0.0, y: 0.0 }])],
    );
    assert_eq!(
        nearest_plot_point(&fallback, &[], [0.0, 0.0])
            .unwrap()
            .label,
        "series 1"
    );
}

#[test]
fn normalize_plot_data_for_spec_fills_missing_labels() {
    let spec = plot_spec_from_input("plot([sin(x), cos(x)], x=-5..5)", &[]).unwrap();
    let data = PlotData::new(
        "x",
        None,
        vec![
            PlotSeries::new("", "", vec![PlotPoint { x: 1.0, y: 0.0 }]),
            PlotSeries::new("cos(x)", "", vec![PlotPoint { x: 0.0, y: 1.0 }]),
            PlotSeries::new("", "", vec![PlotPoint { x: 2.0, y: 0.0 }]),
        ],
    );
    let normalized = normalize_plot_data_for_spec(data, &spec).unwrap();
    assert_eq!(normalized.series[0].label, "sin(x)");
    assert_eq!(normalized.series[0].expression, "sin(x)");
    assert_eq!(normalized.series[1].label, "cos(x)");
    assert_eq!(normalized.series[1].expression, "cos(x)");
    assert_eq!(normalized.series[2].label, "series 3");
    assert_eq!(normalized.series[2].expression, "series 3");
}

#[test]
fn plot_spec_validation_errors_for_unsupported_and_legacy_inputs() {
    assert_eq!(
        plot_spec_from_input("", &[]),
        Err(PlotSpecError::EmptyInput)
    );
    assert_eq!(
        plot_spec_from_input("   ", &[]),
        Err(PlotSpecError::EmptyInput)
    );
    assert!(matches!(
        plot_spec_from_input("plot(sin(x)", &[]),
        Err(PlotSpecError::Parse(_))
    ));
    assert_eq!(
        plot_spec_from_input("sage: plot(sin(x))", &[]),
        Err(PlotSpecError::LegacyRawSage)
    );
    assert_eq!(
        plot_spec_from_input("1 + 1", &[]),
        Err(PlotSpecError::NotAPlot)
    );
    assert_eq!(
        plot_spec_from_input("a = plot(sin(x))", &[]),
        Err(PlotSpecError::NotAPlot)
    );
    assert_eq!(
        plot_spec_from_input("phi = const", &[]),
        Err(PlotSpecError::NotAPlot)
    );
    assert!(matches!(
        plot_spec_from_input("plot([], x=-1..1)", &[]),
        Err(PlotSpecError::Parse(_))
    ));
    assert_eq!(
        plot_spec_from_input("plot([[1,2],[3,4]], x=-1..1)", &[]),
        Err(PlotSpecError::UnsupportedAst {
            detail: "series 1 is a matrix".to_string()
        })
    );

    let too_many_items = vec!["x"; MAX_PLOT_SERIES + 1].join(", ");
    let too_many = format!("plot([{too_many_items}], x=-1..1)");
    assert_eq!(
        plot_spec_from_input(&too_many, &[]),
        Err(PlotSpecError::TooManySeries {
            count: MAX_PLOT_SERIES + 1
        })
    );
    assert!(matches!(
        discover_parameters_from_input("sage: plot(x)", &[]),
        Err(PlotSpecError::LegacyRawSage)
    ));
}
