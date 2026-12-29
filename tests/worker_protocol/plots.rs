use std::collections::BTreeMap;

use crate::support::*;
use localcas::app::scheme::{plot_style, scheme_by_id};
use localcas::mathlang::CalculationKind;
use localcas::sage::protocol::{EvalKind, Request};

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
    assert_eq!(single_data.series.len(), 1);
    assert_eq!(single_data.series[0].label, "sin(x)");
    assert!(single_data.series[0].points.len() > 10);
    assert!(single_data
        .series
        .iter()
        .flat_map(|series| &series.points)
        .all(|point| point.x.is_finite() && point.y.is_finite()));

    let multi = localcas::mathlang::compile("plot([sin(x), cos(x)], x=-5..5)").unwrap();
    let multi_out = send_plot_with_params(
        &mut worker,
        2101,
        &multi.sage_code,
        &dir.join("multi.png"),
        None,
    );
    let multi_data = multi_out.plot_data.expect("multi structured plot data");
    assert_eq!(multi_data.series.len(), 2);
    assert_eq!(multi_data.series[0].label, "sin(x)");
    assert_eq!(multi_data.series[1].label, "cos(x)");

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

    // Override did not mutate the session assignment.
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

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn prefix_plot_shorthand_renders_ranges_with_style_and_replays() {
    let mut worker = Worker::spawn();
    let dir = std::env::temp_dir().join(format!("localcas-prefix-plots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);

    let space = localcas::mathlang::compile("plot x^2 0 2").unwrap();
    assert_eq!(space.sage_code, "plot(x**2, (x, 0, 2))");
    assert_eq!(space.kind, CalculationKind::Plot);
    let dotdot = localcas::mathlang::compile("plot x^2 0..2").unwrap();
    assert_eq!(dotdot.sage_code, "plot(x**2, (x, 0, 2))");
    assert_eq!(dotdot.kind, CalculationKind::Plot);
    let inferred = localcas::mathlang::compile("plot sin(t)^2 -pi pi").unwrap();
    assert_eq!(inferred.sage_code, "plot(sin(t)**2, (t, -pi, pi))");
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
