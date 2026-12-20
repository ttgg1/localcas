use crate::app::scheme::{plot_style, scheme_by_id};
use crate::sage::protocol::{ConstantEntry, EvalKind, Request, Response};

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
fn constants_protocol_json_shapes_roundtrip_and_pin_optional_error() {
    let request = Request::Constants { id: 7 };
    assert_eq!(
        serde_json::to_string(&request).unwrap(),
        r#"{"type":"constants","id":7}"#
    );
    assert_eq!(
        serde_json::from_str::<Request>(r#"{"type":"constants","id":7}"#).unwrap(),
        request
    );

    let available = Response::Constants {
        id: 7,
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
    let available_json = r#"{"type":"constants","id":7,"ok":true,"available":true,"codata":"CODATA 2022","entries":[{"name":"speed_of_light_in_vacuum","title":"speed of light in vacuum","aliases":["c","speed_of_light"],"scipy_key":"speed of light in vacuum","value":"299792458.0","unit":"m s^-1","uncertainty":"0.0","relative_uncertainty":"0.0"}],"error":null}"#;
    assert_eq!(serde_json::to_string(&available).unwrap(), available_json);
    assert_eq!(
        serde_json::from_str::<Response>(available_json).unwrap(),
        available
    );

    let unavailable = Response::Constants {
        id: 8,
        ok: true,
        available: false,
        codata: None,
        entries: vec![],
        error: Some(crate::sage::protocol::ErrorInfo {
            kind: "ImportError".into(),
            message: "SciPy is not available in the configured Sage Python; physical constants are unavailable.".into(),
        }),
    };
    let unavailable_json = r#"{"type":"constants","id":8,"ok":true,"available":false,"codata":null,"entries":[],"error":{"kind":"ImportError","message":"SciPy is not available in the configured Sage Python; physical constants are unavailable."}}"#;
    assert_eq!(
        serde_json::to_string(&unavailable).unwrap(),
        unavailable_json
    );
    assert_eq!(
        serde_json::from_str::<Response>(unavailable_json).unwrap(),
        unavailable
    );

    // Optional/default error parses as None and omitted list fields default.
    let defaulted: Response = serde_json::from_str(
        r#"{"type":"constants","id":9,"ok":true,"available":false,"codata":null,"entries":[]}"#,
    )
    .unwrap();
    assert_eq!(
        defaulted,
        Response::Constants {
            id: 9,
            ok: true,
            available: false,
            codata: None,
            entries: vec![],
            error: None,
        }
    );
    let defaulted_entry: Response = serde_json::from_str(
        r#"{"type":"constants","id":10,"ok":false,"available":false,"entries":[{"name":"x_y","title":"X Y","scipy_key":"X Y","value":"1.0"}]}"#,
    )
    .unwrap();
    match defaulted_entry {
        Response::Constants {
            ok,
            available,
            codata,
            entries,
            error,
            ..
        } => {
            assert!(!ok);
            assert!(!available);
            assert_eq!(codata, None);
            assert_eq!(error, None);
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].aliases, Vec::<String>::new());
            assert_eq!(entries[0].unit, "");
            assert_eq!(entries[0].uncertainty, "");
            assert_eq!(entries[0].relative_uncertainty, "");
        }
        other => panic!("expected constants response, got {other:?}"),
    }
}
