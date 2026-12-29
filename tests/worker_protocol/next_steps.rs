use crate::support::*;
use localcas::assist::{conversion_input, next_step_actions, NextStepAction, NextStepKind};
use localcas::mathlang::units::UnitDimension;
use localcas::mathlang::CalculationKind;
use localcas::sage::protocol::{EvalKind, Request};

fn submit_action(input: &str, kind: NextStepKind) -> String {
    next_step_actions(input)
        .into_iter()
        .find_map(|action| match action {
            NextStepAction::Submit {
                kind: action_kind,
                input,
                ..
            } if action_kind == kind => Some(input),
            _ => None,
        })
        .unwrap_or_else(|| panic!("`{input}` missing {kind:?} action"))
}

#[test]
fn derived_scalar_actions_compile_and_evaluate() {
    let source = "x^2 - 1";
    let actions = next_step_actions(source);
    assert_eq!(
        actions
            .iter()
            .map(|action| action.label())
            .collect::<Vec<_>>(),
        vec!["Plot", "Differentiate", "Integrate", "Solve = 0"]
    );

    let plot_input = submit_action(source, NextStepKind::Plot);
    let derivative_input = submit_action(source, NextStepKind::Differentiate);
    let integral_input = submit_action(source, NextStepKind::Integrate);
    let solve_input = submit_action(source, NextStepKind::SolveZero);

    let plot_compiled = localcas::mathlang::compile(&plot_input)
        .unwrap_or_else(|errors| panic!("plot action `{plot_input}` must compile: {errors:?}"));
    assert_eq!(plot_compiled.kind, CalculationKind::Plot);

    let mut worker = Worker::spawn();
    let dir = std::env::temp_dir().join(format!("localcas-next-steps-plot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create plot test dir");
    let plot_path = dir.join("next-steps.png");
    let plot = expect_result(worker.send(&Request::Eval {
        id: 21000,
        kind: EvalKind::Plot,
        code: plot_compiled.sage_code,
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style: None,
        plot_params: None,
        replay: false,
    }));
    assert!(plot.ok, "derived plot failed: {:?}", plot.error);
    assert_eq!(
        plot.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    let bytes = std::fs::read(&plot_path).expect("derived plot PNG readable");
    assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    let _ = std::fs::remove_dir_all(&dir);

    let derivative = expect_result(worker.eval(
        21001,
        EvalKind::Expression,
        &friendly_code(&derivative_input),
    ));
    assert!(
        derivative.ok,
        "derived derivative `{derivative_input}` failed: {:?}",
        derivative.error
    );
    assert_eq!(derivative.text.as_deref(), Some("2*x"));
    assert_eq!(derivative.latex.as_deref(), Some(r"2 \, x"));

    let integral =
        expect_result(worker.eval(21002, EvalKind::Expression, &friendly_code(&integral_input)));
    assert!(
        integral.ok,
        "derived integral `{integral_input}` failed: {:?}",
        integral.error
    );
    let integral_text = integral.text.as_deref().unwrap_or("");
    assert!(
        integral_text.contains("x^3/3") || integral_text.contains("1/3*x^3"),
        "unexpected integral text for `{integral_input}`: {integral_text:?}"
    );
    let integral_latex = integral.latex.as_deref().unwrap_or("");
    assert!(
        integral_latex.contains("x^{3}"),
        "unexpected integral latex for `{integral_input}`: {integral_latex:?}"
    );

    let solve =
        expect_result(worker.eval(21003, EvalKind::Expression, &friendly_code(&solve_input)));
    assert!(
        solve.ok,
        "derived solve `{solve_input}` failed: {:?}",
        solve.error
    );
    let solve_text = solve.text.as_deref().unwrap_or("");
    assert!(
        solve_text.contains("x == -1") && solve_text.contains("x == 1"),
        "unexpected solve text for `{solve_input}`: {solve_text:?}"
    );
}

#[test]
fn derived_matrix_actions_evaluate_and_singular_inverse_survives() {
    let mut worker = Worker::spawn();
    let mut next_id = 21100u64;
    let mut eval = |worker: &mut Worker, input: &str| {
        let id = next_id;
        next_id += 1;
        expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
    };

    let square_actions = next_step_actions("[1,2;3,4]");
    assert_eq!(
        square_actions
            .iter()
            .map(|action| action.label())
            .collect::<Vec<_>>(),
        vec!["det", "inverse", "eigenvalues", "transpose"]
    );
    for kind in [
        NextStepKind::Det,
        NextStepKind::Inverse,
        NextStepKind::Eigenvalues,
        NextStepKind::Transpose,
    ] {
        let input = submit_action("[1,2;3,4]", kind);
        let outcome = eval(&mut worker, &input);
        assert!(outcome.ok, "derived `{input}` failed: {:?}", outcome.error);
        assert!(outcome.text.is_some(), "`{input}` missing text");
        assert!(outcome.latex.is_some(), "`{input}` missing latex");
    }

    let non_square_actions = next_step_actions("[1;2;3]");
    assert_eq!(
        non_square_actions
            .iter()
            .map(|action| action.label())
            .collect::<Vec<_>>(),
        vec!["transpose"]
    );
    let transpose_column = submit_action("[1;2;3]", NextStepKind::Transpose);
    let transposed = eval(&mut worker, &transpose_column);
    assert!(
        transposed.ok,
        "derived `{transpose_column}` failed: {:?}",
        transposed.error
    );
    assert_eq!(transposed.text.as_deref(), Some("[[1, 2, 3]]"));

    // A singular matrix offers inverse; it must land as a worker Result error
    // rather than killing the worker.
    let singular_inverse = {
        let actions = next_step_actions("[1,2;2,4]");
        assert!(actions.iter().any(|action| matches!(
            action,
            NextStepAction::Submit {
                kind: NextStepKind::Inverse,
                ..
            }
        )));
        submit_action("[1,2;2,4]", NextStepKind::Inverse)
    };
    let singular = eval(&mut worker, &singular_inverse);
    assert!(
        !singular.ok,
        "singular inverse must report a worker error, got {:?}",
        singular.text
    );
    let error = singular
        .error
        .as_ref()
        .expect("singular inverse must include error details");
    assert_eq!(error.kind, "ValueError");
    let message = error.message.to_lowercase();
    assert!(
        message.contains("singular") || message.contains("nonsingular"),
        "unexpected singular inverse error: {message}"
    );

    let after_error = eval(&mut worker, "2 + 2");
    assert!(
        after_error.ok,
        "worker must survive singular inverse error: {:?}",
        after_error.error
    );
    assert_eq!(after_error.text.as_deref(), Some("4"));
}

#[test]
fn derived_conversion_input_pins_5m_to_ft_result() {
    let actions = next_step_actions("5 m");
    assert_eq!(
        actions,
        vec![NextStepAction::Convert {
            source: "5 m".to_string(),
            dimension: UnitDimension::LENGTH,
        }]
    );
    let derived = conversion_input("5 m", "ft");
    assert_eq!(derived, "5 m to ft");

    let compiled = localcas::mathlang::compile(&derived)
        .unwrap_or_else(|errors| panic!("derived conversion `{derived}` failed: {errors:?}"));
    let mut worker = Worker::spawn();
    let outcome = expect_result(worker.eval(21200, EvalKind::Expression, &compiled.sage_code));
    assert!(
        outcome.ok,
        "derived conversion `{derived}` failed: {:?}",
        outcome.error
    );
    assert_eq!(outcome.text.as_deref(), Some("16.40419948 ft"));
    assert_eq!(outcome.latex.as_deref(), Some(r"16.40419948\,\mathrm{ft}"));
}
