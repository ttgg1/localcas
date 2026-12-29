use std::collections::BTreeMap;

use crate::app::scheme::{plot_style, scheme_by_id};
use crate::plot::{PlotData, PlotPoint, PlotSeries};
use crate::sage::protocol::{
    ConstantEntry, EvalKind, PlotDataWire, PlotSeriesWire, Request, Response,
};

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
        plot_params: None,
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
        plot_params: None,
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
            plot_params: None,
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
fn optional_plot_params_request_roundtrip_and_legacy_compatibility() {
    let mut params = BTreeMap::new();
    params.insert("b".to_string(), -1.5);
    params.insert("a".to_string(), 2.0);
    let request = Request::Eval {
        id: 12,
        kind: EvalKind::Plot,
        code: "plot(a*sin(b*x), (x, -5, 5))".into(),
        name: None,
        plot_path: Some("/tmp/plot.png".into()),
        plot_style: None,
        plot_params: Some(params),
        replay: false,
    };
    let json = serde_json::to_string(&request).unwrap();
    assert!(json.contains(r#""plot_params":{"a":2.0,"b":-1.5}"#));
    assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);

    // Requests without plot_params stay unchanged and parse with None.
    let legacy = Request::Eval {
        id: 13,
        kind: EvalKind::Plot,
        code: "plot(sin(x), (x, -5, 5))".into(),
        name: None,
        plot_path: None,
        plot_style: None,
        plot_params: None,
        replay: false,
    };
    let legacy_json = serde_json::to_string(&legacy).unwrap();
    assert!(!legacy_json.contains("plot_params"));
    assert_eq!(
        serde_json::from_str::<Request>(&legacy_json).unwrap(),
        legacy
    );
}

#[test]
fn optional_plot_data_response_roundtrip_and_legacy_compatibility() {
    let legacy: Response =
        serde_json::from_str(r#"{"type":"result","id":5,"ok":true,"text":"x"}"#).unwrap();
    match &legacy {
        Response::Result { plot_data, .. } => assert!(plot_data.is_none()),
        other => panic!("expected result, got {other:?}"),
    }
    let legacy_json = serde_json::to_string(&legacy).unwrap();
    assert!(!legacy_json.contains("plot_data"));

    let plot_data = PlotData::new(
        "x",
        Some([-5.0, 5.0]),
        vec![
            PlotSeries::new(
                "sin(x)",
                "sin(x)",
                vec![
                    PlotPoint { x: -5.0, y: 0.9589 },
                    PlotPoint { x: 0.0, y: 0.0 },
                ],
            ),
            PlotSeries::new("cos(x)", "cos(x)", vec![PlotPoint { x: 0.0, y: 1.0 }]),
        ],
    );
    let wire = PlotDataWire::from_model(&plot_data);
    let response = Response::Result {
        id: 6,
        ok: true,
        latex: None,
        text: None,
        stdout: String::new(),
        stderr: String::new(),
        image_path: Some("/tmp/plot.png".into()),
        plot_data: Some(wire.clone()),
        inspect_data: None,
        error: None,
    };
    let json = serde_json::to_string(&response).unwrap();
    assert!(json.contains(
        r#""plot_data":{"var":"x","x_range":[-5.0,5.0],"series":[{"label":"sin(x)","expression":"sin(x)","points":[[-5.0,0.9589],[0.0,0.0]]},{"label":"cos(x)","expression":"cos(x)","points":[[0.0,1.0]]}]}"#
    ));
    let parsed: Response = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, response);
    let parsed_wire = match parsed {
        Response::Result { plot_data, .. } => plot_data.expect("structured plot data"),
        other => panic!("expected result, got {other:?}"),
    };
    assert_eq!(parsed_wire.into_model(), Some(plot_data));

    // Wire data is sanitized: non-finite cannot be represented in JSON, but
    // invalid ranges/empty series are cleaned or rejected.
    let sanitized = PlotDataWire {
        var: "x".into(),
        x_range: Some([3.0, -3.0]),
        series: vec![
            PlotSeriesWire {
                label: "bad".into(),
                expression: String::new(),
                points: vec![[f64::NAN, 1.0], [1.0, 2.0]],
            },
            PlotSeriesWire {
                label: "empty".into(),
                expression: String::new(),
                points: vec![],
            },
        ],
    };
    let model = sanitized.into_model().expect("one valid point remains");
    assert_eq!(model.x_range, Some([-3.0, 3.0]));
    assert_eq!(model.series.len(), 1);
    assert_eq!(model.series[0].points, vec![PlotPoint { x: 1.0, y: 2.0 }]);
    assert!(PlotDataWire {
        var: "x".into(),
        x_range: None,
        series: vec![],
    }
    .into_model()
    .is_none());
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
