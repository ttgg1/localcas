use crate::app::scheme::{plot_style, scheme_by_id};
use crate::sage::protocol::{EvalKind, Request, Response};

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
