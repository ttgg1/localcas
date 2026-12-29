use super::*;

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
