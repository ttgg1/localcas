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
        replay: true,
    });
    let replayed = expect_result(replayed);
    assert!(replayed.ok, "replay failed: {:?}", replayed.error);
    assert_eq!(replayed.text.as_deref(), Some("9"));

    let _ = std::fs::remove_dir_all(&dir);
}
