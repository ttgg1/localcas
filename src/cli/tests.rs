use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};

use super::args::{
    BackendsArgs, CheckArgs, Cli, Command, EvalArgs, OverrideArgs, ServeArgs, DEFAULT_TIMEOUT_MS,
};
use super::backend::{
    effective_override_exe, format_backend_entry, list_backend_entries, BackendAvailabilityStatus,
};
use super::error::{CliError, CliErrorKind, EXIT_BACKEND_UNAVAILABLE, EXIT_FAILURE, EXIT_USAGE};
use super::one_shot::{choose_result_text, format_diagnostics};
use crate::cas::{
    classify_lowering_failure, eval_target, lower_input_for_backend, request_from_compiled,
    request_from_lowered, BackendCapabilities, BackendId, BackendRegistry, BackendResult, EvalKind,
    LoweredCalculation, LoweringFailureKind, ManifestProbe, PlotStyle,
};
use crate::mathlang::diagnostics::{Diagnostic, Span};
use crate::mathlang::CalculationKind;

fn eval_args(expression: &str) -> EvalArgs {
    EvalArgs {
        expression: expression.to_string(),
        backend: "sage".to_string(),
        overrides: OverrideArgs::default(),
        timeout_ms: DEFAULT_TIMEOUT_MS,
        json: false,
    }
}

#[test]
fn clap_parses_eval_defaults_and_flags() {
    let cli = Cli::try_parse_from(["localcas", "eval", "1 + 1"]).expect("eval defaults parse");
    assert_eq!(cli.command, Some(Command::Eval(eval_args("1 + 1"))));

    let cli = Cli::try_parse_from([
        "localcas",
        "eval",
        "x^2",
        "--backend",
        "sympy",
        "--python",
        "/tmp/python",
        "--timeout-ms",
        "500",
        "--json",
    ])
    .expect("eval flags parse");
    assert_eq!(
        cli.command,
        Some(Command::Eval(EvalArgs {
            expression: "x^2".to_string(),
            backend: "sympy".to_string(),
            overrides: OverrideArgs {
                python: Some("/tmp/python".to_string()),
                executable: None,
            },
            timeout_ms: 500,
            json: true,
        }))
    );

    let cli = Cli::try_parse_from([
        "localcas",
        "eval",
        "-1 + 1",
        "--executable",
        "/tmp/exec",
        "--json",
    ])
    .expect("negative-leading expression and --executable parse");
    let Some(Command::Eval(args)) = cli.command else {
        panic!("expected eval command");
    };
    assert_eq!(args.expression, "-1 + 1");
    assert_eq!(args.overrides.override_exe(), Some("/tmp/exec"));
    assert!(args.json);
}

#[test]
fn clap_rejects_python_executable_conflict_and_invalid_timeout() {
    let err = Cli::try_parse_from([
        "localcas",
        "eval",
        "1 + 1",
        "--python",
        "/tmp/py",
        "--executable",
        "/tmp/exec",
    ])
    .expect_err("--python and --executable conflict");
    assert_eq!(err.kind(), ErrorKind::ArgumentConflict);
    assert_eq!(err.exit_code(), 2);

    for bad in ["0", "not-a-number", "-5"] {
        let err = Cli::try_parse_from(["localcas", "eval", "1 + 1", "--timeout-ms", bad])
            .expect_err("invalid timeout rejected");
        assert_eq!(
            err.exit_code(),
            2,
            "timeout `{bad}` should be a usage error"
        );
    }

    let err = Cli::try_parse_from(["localcas", "eval"]).expect_err("missing expression");
    assert_eq!(err.exit_code(), 2);
}

#[test]
fn clap_parses_backends_and_check_commands() {
    let cli = Cli::try_parse_from([
        "localcas",
        "backends",
        "--backend",
        "sage",
        "--python",
        "/tmp/py",
        "--json",
    ])
    .expect("backends args parse");
    assert_eq!(
        cli.command,
        Some(Command::Backends(BackendsArgs {
            backend: Some("sage".to_string()),
            overrides: OverrideArgs {
                python: Some("/tmp/py".to_string()),
                executable: None,
            },
            json: true,
        }))
    );

    let cli = Cli::try_parse_from(["localcas", "check", "int x dx", "--backend", "sympy"])
        .expect("check args parse");
    assert_eq!(
        cli.command,
        Some(Command::Check(CheckArgs {
            expression: "int x dx".to_string(),
            backend: "sympy".to_string(),
            json: false,
        }))
    );
}

#[test]
fn clap_parses_serve_stdio_defaults_and_validates_limits() {
    let cli = Cli::try_parse_from(["localcas", "serve", "--stdio"]).expect("serve defaults parse");
    assert_eq!(
        cli.command,
        Some(Command::Serve(ServeArgs {
            stdio: true,
            backend: "sage".to_string(),
            overrides: OverrideArgs::default(),
            timeout_ms: DEFAULT_TIMEOUT_MS,
            max_output_bytes: super::protocol::DEFAULT_MAX_OUTPUT_BYTES,
        }))
    );

    let cli = Cli::try_parse_from([
        "localcas",
        "serve",
        "--stdio",
        "--backend",
        "sympy",
        "--python",
        "/tmp/py",
        "--timeout-ms",
        "250",
        "--max-output-bytes",
        "1024",
    ])
    .expect("serve flags parse");
    let Some(Command::Serve(args)) = cli.command else {
        panic!("expected serve command");
    };
    assert!(args.stdio);
    assert_eq!(args.backend, "sympy");
    assert_eq!(args.overrides.override_exe(), Some("/tmp/py"));
    assert_eq!(args.timeout_ms, 250);
    assert_eq!(args.max_output_bytes, 1024);

    for bad in ["0", "100", "255", "1023", "nope"] {
        let err = Cli::try_parse_from(["localcas", "serve", "--stdio", "--max-output-bytes", bad])
            .expect_err("invalid max output bytes rejected");
        assert_eq!(err.exit_code(), 2);
    }
    let err = Cli::try_parse_from(["localcas", "serve", "--stdio", "--timeout-ms", "0"])
        .expect_err("invalid serve timeout rejected");
    assert_eq!(err.exit_code(), 2);

    let err = Cli::try_parse_from(["localcas", "serve"]).expect_err("--stdio is required");
    assert_eq!(err.exit_code(), 2);
    assert!(err.to_string().contains("--stdio"), "{err}");
}

#[test]
fn clap_version_flags_match_existing_exact_output() {
    Cli::command().debug_assert();
    let expected = format!("localcas {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        let err = Cli::try_parse_from(["localcas", flag]).expect_err("version flag exits");
        assert_eq!(err.kind(), ErrorKind::DisplayVersion);
        assert_eq!(err.exit_code(), 0);
        let rendered = err.render().to_string();
        assert_eq!(rendered, expected, "version output for {flag}");
    }
}

#[test]
fn shared_lowering_classification_distinguishes_parse_and_unsupported() {
    assert_eq!(classify_lowering_failure("x +"), LoweringFailureKind::Parse);
    assert_eq!(
        classify_lowering_failure("1 + 1"),
        LoweringFailureKind::Unsupported
    );

    let registry = BackendRegistry::builtins().expect("builtins");
    let sympy = registry.get(BackendId::SymPy).expect("sympy manifest");
    let diagnostics = lower_input_for_backend(BackendId::SymPy, Some(sympy), "sage: 1 + 1")
        .expect_err("raw Sage is unsupported by SymPy");
    assert!(!diagnostics.is_empty());
    assert_eq!(
        classify_lowering_failure("sage: 1 + 1"),
        LoweringFailureKind::Unsupported
    );

    let sage = registry.get(BackendId::Sage).expect("sage manifest");
    let lowered = lower_input_for_backend(BackendId::Sage, Some(sage), "  x + 1  ")
        .expect("sage lowering succeeds");
    assert_eq!(lowered.input, "x + 1");
    assert_eq!(lowered.kind, CalculationKind::Expression);
}

#[test]
fn shared_request_mapping_matches_all_calculation_kinds() {
    assert_eq!(
        eval_target(&CalculationKind::Expression),
        (EvalKind::Expression, None)
    );
    assert_eq!(
        eval_target(&CalculationKind::Assignment { name: "a".into() }),
        (EvalKind::Assignment, Some("a".into()))
    );
    assert_eq!(
        eval_target(&CalculationKind::Constant { name: "phi".into() }),
        (EvalKind::Assignment, Some("phi".into()))
    );
    assert_eq!(eval_target(&CalculationKind::Plot), (EvalKind::Plot, None));
    assert_eq!(
        eval_target(&CalculationKind::RawSage),
        (EvalKind::Raw, None)
    );

    let lowered = LoweredCalculation {
        input: "a = 4".to_string(),
        latex: Some("a = 4".to_string()),
        display: "a = 4".to_string(),
        code: "4".to_string(),
        kind: CalculationKind::Assignment { name: "a".into() },
    };
    let style = PlotStyle {
        background: [1, 2, 3],
        curve: [4, 5, 6],
        axes: [7, 8, 9],
        axes_label: [10, 11, 12],
        tick_label: [13, 14, 15],
        grid: [16, 17, 18],
        grid_width: 1,
        axes_width: 2,
    };
    let request =
        request_from_lowered(7, &lowered, Some("/tmp/plot.png".into()), Some(style), None);
    assert_eq!(request.id, 7);
    assert_eq!(request.kind, EvalKind::Assignment);
    assert_eq!(request.name.as_deref(), Some("a"));
    assert_eq!(request.code, "4");
    assert_eq!(request.plot_path.as_deref(), Some("/tmp/plot.png"));
    assert_eq!(request.plot_style, Some(style));

    let compiled = crate::cas::compiled_from_lowered(lowered);
    let compiled_request = request_from_compiled(8, &compiled, None, None, None);
    assert_eq!(compiled_request.id, 8);
    assert_eq!(compiled_request.kind, EvalKind::Assignment);
    assert_eq!(compiled_request.name.as_deref(), Some("a"));
    assert_eq!(compiled_request.code, "4");
}

#[test]
fn shared_diagnostic_formatting_and_result_fallback_are_clear() {
    let diagnostics = vec![
        Diagnostic {
            span: Span::new(0, 1),
            message: "bad token".to_string(),
            hint: Some("try a number".to_string()),
        },
        Diagnostic {
            span: Span::new(2, 3),
            message: "second problem".to_string(),
            hint: None,
        },
    ];
    let formatted = format_diagnostics(&diagnostics);
    assert!(formatted.contains("bad token"));
    assert!(formatted.contains("hint: try a number"));
    assert!(formatted.contains("second problem"));
    assert_eq!(format_diagnostics(&[]), "invalid input");

    let base = BackendResult {
        ok: true,
        latex: Some("2".to_string()),
        text: Some("two".to_string()),
        stdout: "out".to_string(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    };
    assert_eq!(choose_result_text(&base), "two");
    let mut latex_only = base.clone();
    latex_only.text = Some("   ".to_string());
    assert_eq!(choose_result_text(&latex_only), "2");
    let mut stdout_only = latex_only.clone();
    stdout_only.latex = None;
    assert_eq!(choose_result_text(&stdout_only), "out");
}

#[test]
fn backend_listing_serializes_availability_capabilities_and_errors() {
    let registry = BackendRegistry::builtins().expect("builtins");
    let entries = list_backend_entries(&registry, Some("sage"), None, |manifest, override_exe| {
        assert_eq!(manifest.backend.id, "sage");
        assert_eq!(override_exe, None);
        Ok(ManifestProbe {
            version: Some("SageMath 10.10".to_string()),
            detail: Some("ready".to_string()),
        })
    })
    .expect("sage listing");
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.id, "sage");
    assert_eq!(entry.display_name, "SageMath");
    assert_eq!(entry.availability, BackendAvailabilityStatus::Available);
    assert_eq!(entry.version.as_deref(), Some("SageMath 10.10"));
    assert_eq!(entry.detail.as_deref(), Some("ready"));
    assert_eq!(entry.error, None);
    assert!(entry.capabilities.symbolic_evaluation);
    assert_eq!(entry.capabilities, BackendCapabilities::sage());

    let value = serde_json::to_value(entry).expect("entry serializes");
    assert_eq!(value["id"], "sage");
    assert_eq!(value["display_name"], "SageMath");
    assert_eq!(value["availability"], "available");
    assert_eq!(value["version"], "SageMath 10.10");
    assert_eq!(value["capabilities"]["backend"], "sage");
    assert_eq!(value["capabilities"]["symbolic_evaluation"], true);
    assert_eq!(
        value["capabilities"]["cancellation_strategy"],
        "kill_and_replay"
    );

    let unavailable = list_backend_entries(&registry, Some("sympy"), None, |_, _| {
        Err("missing interpreter".to_string())
    })
    .expect("unavailable listing succeeds");
    assert_eq!(unavailable.len(), 1);
    let unavailable = &unavailable[0];
    assert_eq!(
        unavailable.availability,
        BackendAvailabilityStatus::Unavailable
    );
    assert_eq!(unavailable.error.as_deref(), Some("missing interpreter"));
    let value = serde_json::to_value(unavailable).expect("unavailable serializes");
    assert_eq!(value["availability"], "unavailable");
    assert_eq!(value["error"], "missing interpreter");

    let human = format_backend_entry(entry);
    assert!(human.contains("SageMath (sage): available"));
    assert!(human.contains("version: SageMath 10.10"));
    assert!(human.contains("capabilities: symbolic evaluation"));
    assert!(human.contains("limits: none"));

    let failure = list_backend_entries(&registry, Some("does_not_exist"), None, |_, _| {
        unreachable!("unknown filter should fail before probing")
    })
    .expect_err("unknown filter rejected");
    assert_eq!(failure.exit_code, EXIT_USAGE);
    assert_eq!(failure.error.kind, CliErrorKind::Backend);
    assert!(failure.error.message.contains("unknown backend"));
}

#[test]
fn override_resolution_trims_and_respects_manifest_eligibility() {
    let registry = BackendRegistry::builtins().expect("builtins");
    let sage = registry.get(BackendId::Sage).expect("sage manifest");
    assert_eq!(
        effective_override_exe(sage, Some("  /tmp/python  ")).as_deref(),
        Some("/tmp/python")
    );
    assert_eq!(effective_override_exe(sage, Some("   ")), None);
    assert_eq!(effective_override_exe(sage, None), None);
}

#[test]
fn error_types_serialize_stable_lowercase_kinds() {
    let error = CliError::new(CliErrorKind::Timeout, "slow");
    let value = serde_json::to_value(&error).expect("error serializes");
    assert_eq!(value["kind"], "timeout");
    assert_eq!(value["message"], "slow");
    assert_eq!(error.to_string(), "timeout: slow");

    assert_eq!(EXIT_FAILURE, 1);
    assert_eq!(EXIT_USAGE, 2);
    assert_eq!(EXIT_BACKEND_UNAVAILABLE, 3);
}
