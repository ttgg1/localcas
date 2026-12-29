use std::collections::BTreeMap;
use std::io::{BufRead, Write};

use crate::support::*;
use localcas::app::scheme::{plot_style, scheme_by_id};
use localcas::mathlang::CalculationKind;
use localcas::sage::protocol::{EvalKind, Request, Response};

fn send_plot(
    worker: &mut Worker,
    id: u64,
    code: &str,
    plot_path: &std::path::Path,
    plot_style: Option<localcas::app::scheme::PlotStyle>,
    replay: bool,
) -> Outcome {
    let _ = std::fs::remove_file(plot_path);
    let response = worker.send(&Request::Eval {
        id,
        kind: EvalKind::Plot,
        code: code.to_string(),
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style,
        plot_params: None,
        replay,
    });
    let outcome = expect_result(response);
    assert!(outcome.ok, "plot {code:?} failed: {:?}", outcome.error);
    assert_eq!(
        outcome.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    assert!(plot_path.is_file(), "plot image was not written");
    let bytes = std::fs::read(plot_path).expect("plot file readable");
    assert!(
        bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        "plot file should start with PNG magic bytes"
    );
    outcome
}

fn send_raw_request(worker: &mut Worker, line: &str) -> Response {
    writeln!(worker.stdin, "{line}").expect("write raw request");
    worker.stdin.flush().expect("flush raw request");
    let mut response_line = String::new();
    let read = worker
        .stdout
        .read_line(&mut response_line)
        .expect("read raw response");
    assert!(read > 0, "worker closed stdout before responding");
    serde_json::from_str(response_line.trim_end())
        .unwrap_or_else(|err| panic!("invalid raw response line {response_line:?}: {err}"))
}

fn send_plot_with_params(
    worker: &mut Worker,
    id: u64,
    code: &str,
    plot_path: &std::path::Path,
    plot_params: Option<BTreeMap<String, f64>>,
) -> Outcome {
    let _ = std::fs::remove_file(plot_path);
    let response = worker.send(&Request::Eval {
        id,
        kind: EvalKind::Plot,
        code: code.to_string(),
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style: None,
        plot_params,
        replay: false,
    });
    let outcome = expect_result(response);
    assert!(outcome.ok, "plot {code:?} failed: {:?}", outcome.error);
    assert_eq!(
        outcome.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    assert!(plot_path.is_file(), "structured plot image was not written");
    let bytes = std::fs::read(plot_path).expect("structured plot file readable");
    assert!(
        bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        "structured plot file should start with PNG magic bytes"
    );
    outcome
}

#[test]
fn structured_plot_data_single_multi_params_and_session_isolation() {
    let mut worker = Worker::spawn();
    let dir =
        std::env::temp_dir().join(format!("localcas-structured-plots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    let single = localcas::mathlang::compile("plot(sin(x), x=-5..5)").unwrap();
    let single_out = send_plot_with_params(
        &mut worker,
        2100,
        &single.sage_code,
        &dir.join("single.png"),
        None,
    );
    let single_data = single_out.plot_data.expect("single structured plot data");
    assert_eq!(single_data.var, "x");
    assert!(single_data.series.len() <= localcas::plot::MAX_PLOT_SERIES);
    assert_eq!(single_data.series.len(), 1);
    assert_eq!(single_data.series[0].label, "sin(x)");
    assert!(single_data.series[0].points.len() > 10);
    assert!(single_data.series[0].points.len() <= localcas::plot::MAX_PLOT_POINTS_PER_SERIES);
    assert!(single_data
        .series
        .iter()
        .flat_map(|series| &series.points)
        .all(|point| point.x.is_finite() && point.y.is_finite()));
    let range = single_data.x_range.expect("single plot x_range");
    assert!(range[0].is_finite() && range[1].is_finite() && range[0] <= range[1]);
    assert!(range[0] <= -5.0 && range[1] >= 5.0);

    let squared = localcas::mathlang::compile("plot(x^2, x=-5..5)").unwrap();
    assert_eq!(
        squared.sage_code,
        r#"plot(x**2, (x, -5, 5), legend_label="x^2")"#
    );
    let squared_out = send_plot_with_params(
        &mut worker,
        2108,
        &squared.sage_code,
        &dir.join("squared.png"),
        None,
    );
    let squared_data = squared_out.plot_data.expect("squared plot data");
    assert_eq!(squared_data.series[0].label, "x^2");

    let multi = localcas::mathlang::compile("plot([sin(x), cos(x)], x=-5..5)").unwrap();
    let multi_out = send_plot_with_params(
        &mut worker,
        2101,
        &multi.sage_code,
        &dir.join("multi.png"),
        None,
    );
    let multi_data = multi_out.plot_data.expect("multi structured plot data");
    assert_eq!(multi_data.var, "x");
    assert_eq!(multi_data.series.len(), 2);
    assert!(multi_data.series.len() <= localcas::plot::MAX_PLOT_SERIES);
    assert_eq!(multi_data.series[0].label, "sin(x)");
    assert_eq!(multi_data.series[1].label, "cos(x)");
    for series in &multi_data.series {
        assert!(series.points.len() > 10);
        assert!(series.points.len() <= localcas::plot::MAX_PLOT_POINTS_PER_SERIES);
        assert!(series
            .points
            .iter()
            .all(|point| point.x.is_finite() && point.y.is_finite()));
    }
    let near_zero = |series: &localcas::plot::PlotSeries| {
        series
            .points
            .iter()
            .min_by(|a, b| a.x.abs().total_cmp(&b.x.abs()))
            .expect("series has points")
            .y
    };
    assert!(
        near_zero(&multi_data.series[0]).abs() < 0.25,
        "sin(x) near x=0 should be near 0"
    );
    assert!(
        (near_zero(&multi_data.series[1]) - 1.0).abs() < 0.25,
        "cos(x) near x=0 should be near 1"
    );

    // Session assignment remains visible to plots without overrides.
    let assignment = worker.send(&Request::Eval {
        id: 2102,
        kind: EvalKind::Assignment,
        code: friendly_code("a = 5"),
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    assert!(expect_result(assignment).ok);

    let scaled = localcas::mathlang::compile("plot(a*x, x=-5..5)").unwrap();
    let default_out = send_plot_with_params(
        &mut worker,
        2103,
        &scaled.sage_code,
        &dir.join("default.png"),
        None,
    );
    let default_data = default_out.plot_data.expect("default plot data");
    let last_y = default_data.series[0].points.last().unwrap().y;
    assert!((last_y - 25.0).abs() < 0.5, "default last y {last_y}");

    let mut override_params = BTreeMap::new();
    override_params.insert("a".to_string(), 2.0);
    let override_out = send_plot_with_params(
        &mut worker,
        2104,
        &scaled.sage_code,
        &dir.join("override.png"),
        Some(override_params),
    );
    let override_data = override_out.plot_data.expect("override plot data");
    let override_last_y = override_data.series[0].points.last().unwrap().y;
    assert!(
        (override_last_y - 10.0).abs() < 0.5,
        "override last y {override_last_y}"
    );

    // Resampling with a different parameter value updates only the curve data.
    let mut resample_params = BTreeMap::new();
    resample_params.insert("a".to_string(), -3.0);
    let resample_out = send_plot_with_params(
        &mut worker,
        2109,
        &scaled.sage_code,
        &dir.join("resample.png"),
        Some(resample_params),
    );
    let resample_data = resample_out.plot_data.expect("resample plot data");
    let resample_last_y = resample_data.series[0].points.last().unwrap().y;
    assert!(
        (resample_last_y + 15.0).abs() < 0.5,
        "resample last y {resample_last_y}"
    );
    assert_ne!(
        default_data.series[0].points, resample_data.series[0].points,
        "resample curve should differ from default curve"
    );

    // Overrides did not mutate the session assignment, including under replay.
    let after = worker.send(&Request::Eval {
        id: 2105,
        kind: EvalKind::Expression,
        code: "a".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    assert_eq!(expect_result(after).text.as_deref(), Some("5"));
    let replayed = worker.send(&Request::Eval {
        id: 2110,
        kind: EvalKind::Expression,
        code: "a".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    });
    assert_eq!(expect_result(replayed).text.as_deref(), Some("5"));

    // Overriding an unbound parameter does not create a session variable.
    let mut b_params = BTreeMap::new();
    b_params.insert("b".to_string(), 3.0);
    let free = localcas::mathlang::compile("plot(b*x, x=-5..5)").unwrap();
    let free_out = send_plot_with_params(
        &mut worker,
        2106,
        &free.sage_code,
        &dir.join("free.png"),
        Some(b_params),
    );
    let free_data = free_out.plot_data.expect("free param plot data");
    let free_last_y = free_data.series[0].points.last().unwrap().y;
    assert!(
        (free_last_y - 15.0).abs() < 0.5,
        "free param last y {free_last_y}"
    );
    let leaked = worker.send(&Request::Eval {
        id: 2107,
        kind: EvalKind::Raw,
        code: "'b' in globals()".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let leaked = expect_result(leaked);
    assert!(leaked.ok, "raw leak check failed: {:?}", leaked.error);
    assert_eq!(leaked.text.as_deref(), Some("False"));

    // Invalid plot_params payloads are rejected cleanly without killing the worker.
    let invalid_plot_path = dir.join("invalid.png").to_string_lossy().into_owned();
    for (index, plot_params) in [
        r#"[]"#,
        r#"{"bad-name": 1}"#,
        r#"{"__secret": 1}"#,
        r#"{"plot": 1}"#,
        r#"{"1x": 1}"#,
        r#"{"a": true}"#,
        r#"{"a": "2"}"#,
        r#"{"a": null}"#,
        r#"{"a": 1e999}"#,
    ]
    .into_iter()
    .enumerate()
    {
        let line = format!(
            r#"{{"type":"eval","id":{},"kind":"plot","code":"plot(x**2, (x, -5, 5))","plot_path":{invalid_plot_path:?},"plot_params":{plot_params}}}"#,
            2200 + index
        );
        let response = send_raw_request(&mut worker, &line);
        let outcome = expect_result(response);
        assert!(!outcome.ok, "invalid plot_params {plot_params} should fail");
        assert!(
            outcome.plot_data.is_none(),
            "invalid plot_params {plot_params} must not return plot_data"
        );
        assert!(
            !dir.join("invalid.png").exists(),
            "invalid plot_params {plot_params} must not write a PNG"
        );
        let message = outcome
            .error
            .as_ref()
            .map(|error| error.message.as_str())
            .unwrap_or("");
        assert!(
            message.contains("plot_params"),
            "invalid plot_params {plot_params} error should mention plot_params: {message:?}"
        );
    }
    let alive = worker.send(&Request::Eval {
        id: 2299,
        kind: EvalKind::Expression,
        code: "1 + 1".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let alive = expect_result(alive);
    assert!(alive.ok, "worker should survive invalid plot_params");
    assert_eq!(alive.text.as_deref(), Some("2"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn prefix_plot_shorthand_renders_ranges_with_style_and_replays() {
    let mut worker = Worker::spawn();
    let dir = std::env::temp_dir().join(format!("localcas-prefix-plots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    let space = localcas::mathlang::compile("plot x^2 0 2").unwrap();
    assert_eq!(
        space.sage_code,
        r#"plot(x**2, (x, 0, 2), legend_label="x^2")"#
    );
    assert_eq!(space.kind, CalculationKind::Plot);
    let dotdot = localcas::mathlang::compile("plot x^2 0..2").unwrap();
    assert_eq!(
        dotdot.sage_code,
        r#"plot(x**2, (x, 0, 2), legend_label="x^2")"#
    );
    assert_eq!(dotdot.kind, CalculationKind::Plot);
    let inferred = localcas::mathlang::compile("plot sin(t)^2 -pi pi").unwrap();
    assert_eq!(
        inferred.sage_code,
        r#"plot(sin(t)**2, (t, -pi, pi), legend_label="sin(t)^2")"#
    );
    assert_eq!(inferred.kind, CalculationKind::Plot);

    let space_path = dir.join("prefix-space.png");
    send_plot(
        &mut worker,
        2000,
        &space.sage_code,
        &space_path,
        None,
        false,
    );

    let range_path = dir.join("prefix-dotdot.png");
    send_plot(
        &mut worker,
        2001,
        &dotdot.sage_code,
        &range_path,
        None,
        false,
    );
    let inferred_path = dir.join("prefix-inferred.png");
    send_plot(
        &mut worker,
        2002,
        &inferred.sage_code,
        &inferred_path,
        None,
        false,
    );

    // Styled workers keep working with prefix-lowered plot code.
    let styled_path = dir.join("prefix-styled.png");
    let style = plot_style(&scheme_by_id("dark_laboratory"));
    send_plot(
        &mut worker,
        2003,
        &space.sage_code,
        &styled_path,
        Some(style),
        false,
    );
    let styled_bytes = std::fs::read(&styled_path).expect("styled plot readable");
    let plain_bytes = std::fs::read(&space_path).expect("plain plot readable");
    assert_ne!(
        styled_bytes, plain_bytes,
        "styled plot should differ from the unstyled plot"
    );

    // A plot request with replay enabled remains accepted.
    let replay_path = dir.join("prefix-replay.png");
    send_plot(
        &mut worker,
        2004,
        &space.sage_code,
        &replay_path,
        None,
        true,
    );

    // A bad plot expression yields a friendly error and the worker survives;
    // a subsequent prefix-lowered plot still succeeds.
    let bad = worker.eval(2005, EvalKind::Plot, "plot(x**2, (x, 0, 2)");
    let bad = expect_result(bad);
    assert!(!bad.ok, "malformed worker plot code should fail");
    assert!(bad.error.is_some(), "plot error must include details");

    let after_error_path = dir.join("prefix-after-error.png");
    let compiled = localcas::mathlang::compile("plot exp(-x^2) -3 3").unwrap();
    send_plot(
        &mut worker,
        2006,
        &compiled.sage_code,
        &after_error_path,
        None,
        false,
    );

    // Session replay remains unchanged after plotting.
    let assignment = worker.send(&Request::Eval {
        id: 2007,
        kind: EvalKind::Assignment,
        code: friendly_code("a = 3"),
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    });
    let assignment = expect_result(assignment);
    assert!(assignment.ok, "assignment failed: {:?}", assignment.error);
    let replayed = worker.send(&Request::Eval {
        id: 2008,
        kind: EvalKind::Expression,
        code: "a**2".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: true,
    });
    let replayed = expect_result(replayed);
    assert!(replayed.ok, "replay failed: {:?}", replayed.error);
    assert_eq!(replayed.text.as_deref(), Some("9"));

    let _ = std::fs::remove_dir_all(&dir);
}
