use crate::support::*;
use localcas::app::scheme::{plot_style, scheme_by_id};
use localcas::sage::protocol::{EvalKind, Request, Response};

#[test]
fn protocol_json_shapes_roundtrip() {
    let ping = Request::Ping { id: 1 };
    assert_eq!(
        serde_json::to_string(&ping).unwrap(),
        r#"{"type":"ping","id":1}"#
    );

    let eval = Request::Eval {
        id: 2,
        kind: EvalKind::Expression,
        code: "integrate(1/(1+x**2), x)".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        replay: false,
    };
    assert_eq!(
        serde_json::to_string(&eval).unwrap(),
        r#"{"type":"eval","id":2,"kind":"expression","code":"integrate(1/(1+x**2), x)","name":null,"plot_path":null}"#
    );

    // Styled eval carries plot_style as data; requests without it still parse.
    let style = plot_style(&scheme_by_id("dark_laboratory"));
    let styled = Request::Eval {
        id: 3,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some("/tmp/plot.png".into()),
        plot_style: Some(style),
        replay: false,
    };
    let styled_json = serde_json::to_string(&styled).unwrap();
    assert!(styled_json.contains("\"plot_style\""));
    let parsed: Request = serde_json::from_str(&styled_json).unwrap();
    assert_eq!(parsed, styled);

    let legacy: Request = serde_json::from_str(
        r#"{"type":"eval","id":4,"kind":"plot","code":"plot(sin(x), (x, -5, 5))","name":null,"plot_path":null}"#,
    )
    .unwrap();
    assert_eq!(
        legacy,
        Request::Eval {
            id: 4,
            kind: EvalKind::Plot,
            code: "plot(sin(x), (x, -5, 5))".into(),
            name: None,
            plot_path: None,
            plot_style: None,
            replay: false,
        }
    );

    let pong: Response =
        serde_json::from_str(r#"{"type":"pong","id":1,"sage_version":"10.10"}"#).unwrap();
    assert_eq!(
        pong,
        Response::Pong {
            id: 1,
            sage_version: "10.10".into()
        }
    );

    for (kind, json) in [
        (EvalKind::Expression, r#""expression""#),
        (EvalKind::Assignment, r#""assignment""#),
        (EvalKind::Plot, r#""plot""#),
        (EvalKind::Raw, r#""raw""#),
    ] {
        assert_eq!(serde_json::to_string(&kind).unwrap(), json);
    }
}

#[test]
fn handshake_latex_plot_raw_error_and_stdout() {
    let mut worker = Worker::spawn();

    // ping -> ok Pong with non-empty sage_version
    match worker.send(&Request::Ping { id: 1 }) {
        Response::Pong { id, sage_version } => {
            assert_eq!(id, 1);
            assert!(!sage_version.is_empty(), "sage_version must be non-empty");
        }
        other => panic!("expected Pong, got {other:?}"),
    }

    // eval expression code "integrate(1/(1+x**2), x)" -> ok, latex == Some(r"\arctan\left(x\right)")
    let r = expect_result(worker.eval(2, EvalKind::Expression, "integrate(1/(1+x**2), x)"));
    assert_eq!(r.id, 2);
    assert!(r.ok, "integrate should succeed, error: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some(r"\arctan\left(x\right)"));

    // eval assignment code "5" name Some("a") -> ok; then expression code "a**2" -> latex == Some("25")
    let response = worker.send(&Request::Eval {
        id: 3,
        kind: EvalKind::Assignment,
        code: "5".into(),
        name: Some("a".into()),
        plot_path: None,
        plot_style: None,
        replay: false,
    });
    let r = expect_result(response);
    assert_eq!(r.id, 3);
    assert!(r.ok, "assignment should succeed, error: {:?}", r.error);

    let r = expect_result(worker.eval(4, EvalKind::Expression, "a**2"));
    assert_eq!(r.id, 4);
    assert!(
        r.ok,
        "expression using assigned name should succeed, error: {:?}",
        r.error
    );
    assert_eq!(r.latex.as_deref(), Some("25"));

    // eval raw code "factor(x^2 - 1)" -> ok, latex is Some
    let r = expect_result(worker.eval(5, EvalKind::Raw, "factor(x^2 - 1)"));
    assert_eq!(r.id, 5);
    assert!(r.ok, "raw factor should succeed, error: {:?}", r.error);
    assert!(r.latex.is_some(), "raw factor should produce LaTeX");

    // eval plot code "plot(sin(x), (x, -5, 5))" with temp plot_path -> ok, image_path is Some and file starts with PNG magic bytes
    let plot_path =
        std::env::temp_dir().join(format!("localcas-worker-test-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&plot_path);
    let response = worker.send(&Request::Eval {
        id: 6,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style: None,
        replay: false,
    });
    let r = expect_result(response);
    assert_eq!(r.id, 6);
    assert!(r.ok, "plot should succeed, error: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    let bytes = std::fs::read(&plot_path).expect("plot file should exist");
    assert!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "plot file should start with PNG magic bytes"
    );
    let _ = std::fs::remove_file(&plot_path);

    // eval raw code "print(\"hello\")" -> ok, stdout contains "hello"
    let r = expect_result(worker.eval(7, EvalKind::Raw, "print(\"hello\")"));
    assert_eq!(r.id, 7);
    assert!(r.ok, "raw print should succeed, error: {:?}", r.error);
    assert!(
        r.stdout.contains("hello"),
        "captured stdout was {:?}",
        r.stdout
    );
    assert!(
        r.latex.is_none() && r.text.is_none(),
        "raw statements returning None must not render a result: latex={:?} text={:?}",
        r.latex,
        r.text
    );

    // Raw assignments are statements too: no `None` result, only the namespace change.
    let r = expect_result(worker.eval(70, EvalKind::Raw, "raw_none_probe = 7"));
    assert!(r.ok, "raw assignment failed: {:?}", r.error);
    assert!(
        r.latex.is_none() && r.text.is_none(),
        "raw assignment must not show None as a result: latex={:?} text={:?}",
        r.latex,
        r.text
    );
    let r = expect_result(worker.eval(71, EvalKind::Expression, "raw_none_probe**2"));
    assert!(r.ok, "rawvar lookup failed: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("49"));

    // eval expression code "1/0" -> ok == false, error.kind == "ZeroDivisionError"
    let r = expect_result(worker.eval(8, EvalKind::Expression, "1/0"));
    assert_eq!(r.id, 8);
    assert!(!r.ok, "1/0 should fail");
    let error = r.error.expect("failed eval must include error");
    assert_eq!(error.kind, "ZeroDivisionError");

    // follow-up expression code "2+2" -> ok, latex == Some("4") // worker survived error
    let r = expect_result(worker.eval(9, EvalKind::Expression, "2+2"));
    assert_eq!(r.id, 9);
    assert!(r.ok, "worker should survive errors, error: {:?}", r.error);
    assert_eq!(r.latex.as_deref(), Some("4"));
}
