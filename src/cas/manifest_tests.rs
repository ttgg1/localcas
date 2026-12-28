use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::cas::worker::{WorkerSpec, HANDSHAKE_TIMEOUT_SECS};
use crate::cas::BackendLowering;
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendFeature, BackendId, CancellationStrategy,
};
use crate::mathlang::CalculationKind;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn toy_manifest_toml(id: &str) -> String {
    r#"schema_version = 1

[backend]
id = "__ID__"
display_name = "Toy CAS"
raw_code_label = "raw toy"
thread_prefix = "toy"

[discovery]
probe = "import toy"
missing_interpreter_error = "no interpreter able to import toy was found; tried: {failures}"
discovery_error = "failed to find a Toy CAS interpreter: {err}"

[[discovery.candidates]]
program = "toy-python"
args = ["-I"]

[[discovery.candidates]]
program = "python3"

[worker]
protocol = "json_lines"
embedded_script = "toy/worker.py"
startup_timeout_secs = 5
args = ["--stdio"]

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = true
calculus = false
matrices = false
solve = true
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = false
plots = false
raw_code = true
session_assignments = true
replay = true
advanced_helpers = false

[syntax]
raw_prefix = "toy:"
assignment_template = "{name} := {value}"
constant_template = "symbol('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]
pi = "PI"

[syntax.functions]
sin = "sin"
add_pair = "pair({0}, {1})"
solve = "solve({args})"
"#
    .replace("__ID__", id)
}

fn errors_for(source: &str) -> Vec<ManifestError> {
    load_manifest(source).expect_err("manifest should be rejected")
}

fn error_at<'a>(errors: &'a [ManifestError], path: &str) -> &'a ManifestError {
    errors
        .iter()
        .find(|error| error.path == path)
        .unwrap_or_else(|| panic!("expected error at {path}, got {errors:#?}"))
}

fn assert_worker_spec_drift(manifest: &BackendManifest, spec: &WorkerSpec) {
    assert_eq!(manifest.schema_version, SCHEMA_VERSION);
    assert_eq!(manifest.backend_id(), Some(spec.id));
    assert_eq!(manifest.backend.display_name, spec.id.display_name());
    assert_eq!(manifest.backend.raw_code_label, spec.raw_code_label);
    assert_eq!(manifest.backend.thread_prefix, spec.thread_prefix);

    assert_eq!(manifest.discovery.probe, spec.probe_code);
    let expected_candidates: Vec<ManifestCandidate> = spec
        .default_candidates
        .iter()
        .map(|candidate| ManifestCandidate {
            program: candidate.program.to_string(),
            args: candidate
                .prefix_args
                .iter()
                .map(|arg| (*arg).to_string())
                .collect(),
        })
        .collect();
    assert_eq!(manifest.discovery.candidates, expected_candidates);

    assert_eq!(
        manifest
            .discovery
            .missing_interpreter_error
            .render(&[("failures", "python3: probe failed")]),
        Some((spec.missing_interpreter_error)("python3: probe failed"))
    );
    assert_eq!(
        manifest
            .discovery
            .discovery_error
            .render(&[("err", "detail")]),
        Some((spec.discovery_error)("detail"))
    );

    assert_eq!(
        manifest.capabilities.cancellation_strategy,
        spec.capabilities.cancellation_strategy
    );
    for feature in BackendFeature::ALL {
        assert_eq!(
            manifest.capabilities.supports(feature),
            spec.capabilities.supports(feature),
            "capability drift for {feature:?}"
        );
    }
    assert!(manifest.capabilities.matches(&spec.capabilities));
    assert_eq!(
        manifest.capabilities.to_backend_capabilities(spec.id),
        spec.capabilities
    );

    let descriptor = spec.descriptor();
    assert_eq!(descriptor.id, spec.id);
    assert!(manifest.descriptor_matches(&descriptor));

    assert_eq!(manifest.worker.protocol, WorkerProtocol::JsonLines);
    assert_eq!(manifest.worker.startup_timeout_secs, HANDSHAKE_TIMEOUT_SECS);
    assert!(manifest.worker.args.is_empty());
    match &manifest.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => {
            let full = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
            assert!(
                full.is_file(),
                "embedded script path does not exist: {}",
                full.display()
            );
        }
        other => panic!("expected embedded script entry point, got {other:?}"),
    }
}

#[test]
fn builtin_manifests_match_runtime_specs_descriptors_and_protocol() {
    let manifests = builtin_manifests().expect("built-in manifests must validate");
    assert_eq!(manifests.len(), 5);
    assert_eq!(manifests[0].backend.id, "sage");
    assert_eq!(manifests[1].backend.id, "sympy");
    assert_eq!(manifests[2].backend.id, "maxima");
    assert_eq!(manifests[3].backend.id, "qalculate");
    assert_eq!(manifests[4].backend.id, "pari_gp");

    let sage = load_manifest(SAGE_MANIFEST_TOML).expect("sage manifest");
    let sympy = load_manifest(SYMPY_MANIFEST_TOML).expect("sympy manifest");
    let maxima = load_manifest(MAXIMA_MANIFEST_TOML).expect("maxima manifest");
    let qalculate = load_manifest(QALCULATE_MANIFEST_TOML).expect("qalculate manifest");
    let pari_gp = load_manifest(PARI_GP_MANIFEST_TOML).expect("pari_gp manifest");
    assert_worker_spec_drift(&sage, &crate::sage::interpreter::SAGE_WORKER_SPEC);
    assert_worker_spec_drift(&sympy, &crate::cas::sympy::SYMPY_WORKER_SPEC);
    assert_worker_spec_drift(&maxima, &crate::cas::maxima::MAXIMA_WORKER_SPEC);
    assert_worker_spec_drift(&qalculate, &crate::cas::qalculate::QALCULATE_WORKER_SPEC);
    assert_worker_spec_drift(&pari_gp, &crate::cas::pari_gp::PARI_GP_WORKER_SPEC);

    assert_eq!(
        sage.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/sage/worker/60_main.py".to_string())
    );
    assert_eq!(
        sympy.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/sympy_worker.py".to_string())
    );
    assert_eq!(
        maxima.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/maxima_worker.py".to_string())
    );
    assert_eq!(
        qalculate.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/qalculate_worker.py".to_string())
    );
    assert_eq!(
        pari_gp.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/pari_gp_worker.py".to_string())
    );
    let maxima_script_path = match &maxima.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => path,
        other => panic!("expected embedded script entry point, got {other:?}"),
    };
    let maxima_script_source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(maxima_script_path))
            .expect("read Maxima embedded worker script");
    assert_eq!(maxima_script_source, crate::cas::maxima::WORKER_SCRIPT);
    assert_eq!(
        maxima.discovery.probe,
        crate::cas::maxima::MAXIMA_WORKER_SPEC.probe_code
    );
    let qalculate_script_path = match &qalculate.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => path,
        other => panic!("expected embedded script entry point, got {other:?}"),
    };
    let qalculate_script_source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(qalculate_script_path))
            .expect("read Qalculate! embedded worker script");
    assert_eq!(
        qalculate_script_source,
        crate::cas::qalculate::WORKER_SCRIPT
    );
    assert_eq!(
        qalculate.discovery.probe,
        crate::cas::qalculate::QALCULATE_WORKER_SPEC.probe_code
    );
    let pari_gp_script_path = match &pari_gp.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => path,
        other => panic!("expected embedded script entry point, got {other:?}"),
    };
    let pari_gp_script_source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(pari_gp_script_path))
            .expect("read PARI/GP embedded worker script");
    assert_eq!(pari_gp_script_source, crate::cas::pari_gp::WORKER_SCRIPT);
    assert_eq!(
        pari_gp.discovery.probe,
        crate::cas::pari_gp::PARI_GP_WORKER_SPEC.probe_code
    );
    assert_eq!(pari_gp.worker.startup_timeout_secs, HANDSHAKE_TIMEOUT_SECS);
    assert_eq!(pari_gp.worker.startup_timeout_secs, 60);
    assert!(pari_gp.worker.args.is_empty());
    assert_eq!(pari_gp.worker.protocol, WorkerProtocol::JsonLines);

    assert!(sage.descriptor_matches(&BackendDescriptor::sage()));
    assert!(sympy.descriptor_matches(&BackendDescriptor::sympy()));
    assert!(maxima.descriptor_matches(&BackendDescriptor::maxima()));
    assert!(qalculate.descriptor_matches(&BackendDescriptor::qalculate()));
    assert!(pari_gp.descriptor_matches(&BackendDescriptor::pari_gp()));
    assert_eq!(
        sympy.capabilities.to_backend_capabilities(BackendId::SymPy),
        BackendCapabilities::sympy()
    );
    assert_eq!(
        maxima
            .capabilities
            .to_backend_capabilities(BackendId::Maxima),
        BackendCapabilities::maxima()
    );
    assert_eq!(
        qalculate
            .capabilities
            .to_backend_capabilities(BackendId::Qalculate),
        BackendCapabilities::qalculate()
    );
    assert_eq!(
        pari_gp
            .capabilities
            .to_backend_capabilities(BackendId::PariGp),
        BackendCapabilities::pari_gp()
    );
    assert!(pari_gp
        .capabilities
        .matches(&BackendCapabilities::pari_gp()));
    assert!(maxima.descriptor_matches(&BackendId::Maxima.descriptor()));
    assert!(qalculate.descriptor_matches(&BackendId::Qalculate.descriptor()));
    assert_eq!(
        qalculate.capabilities.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    assert!(!sympy.capabilities.supports(BackendFeature::RawCode));
    assert!(!maxima.capabilities.supports(BackendFeature::Plots));
    assert!(!maxima
        .capabilities
        .supports(BackendFeature::PhysicalConstants));
    assert!(!qalculate.capabilities.supports(BackendFeature::RawCode));
    assert!(!qalculate.capabilities.supports(BackendFeature::Plots));
    assert!(!qalculate.capabilities.supports(BackendFeature::Matrices));
    assert!(!qalculate.capabilities.supports(BackendFeature::Vectors));
    assert!(qalculate
        .capabilities
        .supports(BackendFeature::UnitsConversions));
    assert!(qalculate
        .capabilities
        .supports(BackendFeature::PhysicalConstants));
    assert_eq!(
        pari_gp.capabilities.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    for feature in [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::NumericEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Matrices,
        BackendFeature::Complex,
        BackendFeature::Combinatorics,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
    ] {
        assert!(
            pari_gp.capabilities.supports(feature),
            "PARI/GP manifest must support {feature:?}"
        );
    }
    for feature in [
        BackendFeature::Calculus,
        BackendFeature::Solve,
        BackendFeature::Odes,
        BackendFeature::Pdes,
        BackendFeature::Vectors,
        BackendFeature::Distributions,
        BackendFeature::Statistics,
        BackendFeature::Transforms,
        BackendFeature::UnitsConversions,
        BackendFeature::PhysicalConstants,
        BackendFeature::Plots,
        BackendFeature::RawCode,
        BackendFeature::AdvancedHelpers,
    ] {
        assert!(
            !pari_gp.capabilities.supports(feature),
            "PARI/GP manifest must not support {feature:?}"
        );
    }
    assert_eq!(sympy.discovery.candidates.len(), 3);
    assert_eq!(maxima.discovery.candidates.len(), 3);
    assert_eq!(qalculate.discovery.candidates.len(), 3);
    assert_eq!(pari_gp.discovery.candidates.len(), 3);
    assert_eq!(sage.discovery.candidates.len(), 4);
    assert_eq!(sage.syntax.raw_prefix, "sage:");
    assert_eq!(sympy.syntax.raw_prefix, "sympy:");
    assert_eq!(maxima.syntax.raw_prefix, "maxima:");
    assert_eq!(qalculate.syntax.raw_prefix, "qalculate:");
    assert_eq!(pari_gp.syntax.raw_prefix, "pari_gp:");
    assert_eq!(pari_gp.syntax.equation_operator, "==");
    assert_eq!(
        pari_gp.syntax.assignment_template.as_str(),
        "{name} = {value}"
    );
    assert_eq!(pari_gp.syntax.factorial_template.as_str(), "({expr})!");
}

#[test]
fn builtin_manifests_are_canonical_syntax_examples_for_lowering() {
    let sage = ManifestLowering::new(load_manifest(SAGE_MANIFEST_TOML).expect("sage"));
    assert_eq!(sage.backend_id(), Some(BackendId::Sage));
    let expr = sage.lower("  x^2 + 1  ").expect("sage expression");
    assert_eq!(expr.input, "x^2 + 1");
    assert_eq!(expr.display, "x^2+1");
    assert_eq!(expr.code, "x^2+1");
    assert_eq!(expr.kind, CalculationKind::Expression);
    assert!(expr.latex.is_some());
    let assignment = sage.lower("x = 4").expect("sage assignment");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    let constant = sage.lower("phi = const").expect("sage constant");
    assert_eq!(constant.display, "phi = var('phi')");
    assert_eq!(constant.code, "var('phi')");

    let sympy = ManifestLowering::new(load_manifest(SYMPY_MANIFEST_TOML).expect("sympy"));
    assert_eq!(sympy.backend_id(), Some(BackendId::SymPy));
    assert_eq!(sympy.lower("x^2 + 1").expect("expr").code, "x**2+1");
    assert_eq!(sympy.lower("ln(x)").expect("ln").code, "log(x)");
    assert_eq!(sympy.lower("sin(x)").expect("sin").code, "sin(x)");
    assert_eq!(sympy.lower("i^2").expect("complex").code, "I**2");
    assert_eq!(sympy.lower("inf").expect("constant").code, "oo");

    let errors = sympy
        .lower("sympy: 1 + 1")
        .expect_err("SymPy manifest has raw_code disabled");
    assert!(errors[0].message.contains("SymPy backend"));
    assert!(errors[0].message.contains("raw backend code"));

    let maxima = ManifestLowering::new(load_manifest(MAXIMA_MANIFEST_TOML).expect("maxima"));
    assert_eq!(maxima.backend_id(), Some(BackendId::Maxima));
    assert_eq!(maxima.lower("x^2 + 1").expect("expr").code, "x^2+1");
    assert_eq!(maxima.lower("ln(x)").expect("ln").code, "log(x)");
    assert_eq!(
        maxima.lower("simplify(x + x)").expect("simplify").code,
        "lc_simplify(x+x)"
    );
    assert_eq!(maxima.lower("i^2").expect("complex").code, "%i^2");
    assert_eq!(maxima.lower("inf").expect("constant").code, "inf");
    assert_eq!(
        maxima.lower("polar(2, pi/3)").expect("polar").code,
        "polarform(2*%e^(%i*(%pi/3)))"
    );
    assert_eq!(
        maxima.lower("x = sin(x)").expect("assignment").display,
        "x = sin(x)"
    );
    assert_eq!(
        maxima
            .lower("phi = const")
            .expect("constant declaration")
            .code,
        "'phi"
    );
    let errors = maxima
        .lower("maxima: 1 + 1")
        .expect_err("Maxima manifest has raw_code disabled");
    assert!(errors[0].message.contains("Maxima backend"));
    assert!(errors[0].message.contains("raw backend code"));

    let qalculate =
        ManifestLowering::new(load_manifest(QALCULATE_MANIFEST_TOML).expect("qalculate manifest"));
    assert_eq!(qalculate.backend_id(), Some(BackendId::Qalculate));
    assert_eq!(qalculate.lower("x^2 + 1").expect("expr").code, "x^2+1");
    assert_eq!(qalculate.lower("3/4").expect("rational").code, "3/4");
    assert_eq!(qalculate.lower("pi").expect("pi").code, "pi");
    assert_eq!(qalculate.lower("i^2").expect("complex").code, "i^2");
    assert_eq!(qalculate.lower("inf").expect("infinity").code, "infinity");
    assert_eq!(
        qalculate.lower("golden_ratio").expect("golden").code,
        "golden"
    );
    assert_eq!(qalculate.lower("sin(x)").expect("sin").code, "sin(x)");
    assert_eq!(qalculate.lower("ln(x)").expect("ln").code, "ln(x)");
    assert_eq!(qalculate.lower("log(x)").expect("log").code, "ln(x)");
    assert_eq!(
        qalculate.lower("polar(2, pi/3)").expect("polar").code,
        "2*exp(i*pi/3)"
    );
    assert_eq!(
        qalculate.lower("rect(2, pi/3)").expect("rect").code,
        "2*cos(pi/3)+i*2*sin(pi/3)"
    );
    assert_eq!(
        qalculate.lower("binom(5, 2)").expect("binom").code,
        "comb(5, 2)"
    );
    assert_eq!(
        qalculate
            .lower("falling_factorial(n, k)")
            .expect("falling factorial")
            .code,
        "factorial(n)/factorial(n-k)"
    );
    assert_eq!(
        qalculate
            .lower("rising_factorial(n, k)")
            .expect("rising factorial")
            .code,
        "gamma(n+k)/gamma(n)"
    );
    assert_eq!(
        qalculate
            .lower("multinomial(3, 1, 2)")
            .expect("multinomial")
            .code,
        "factorial(3+1+2)/(factorial(3)*factorial(1)*factorial(2))"
    );
    assert_eq!(
        qalculate.lower("simplify(x + x)").expect("simplify").code,
        "x+x"
    );
    assert_eq!(
        qalculate.lower("expand((x+1)^2)").expect("expand").code,
        "(x+1)^2"
    );
    assert_eq!(
        qalculate.lower("solve(x^2 = 4, x)").expect("solve").code,
        "solve(x^2=4, x)"
    );
    assert_eq!(qalculate.lower("#c").expect("physical constant").code, "c");
    let errors = qalculate
        .lower("qalculate: 1 + 1")
        .expect_err("Qalculate! manifest has raw_code disabled");
    assert!(errors[0].message.contains("Qalculate! backend"));
    assert!(errors[0].message.contains("raw backend code"));

    // Unit lowering and physical-constant aliasing are authoritative in the
    // pure Qalculate! lowering; the manifest schema has no unit table.
    let runtime = crate::cas::QalculateLowering::new();
    assert_eq!(
        runtime.lower("5 m to ft").expect("runtime units").code,
        "5 m to ft"
    );
    assert_eq!(
        runtime
            .lower("#speed_of_light_in_vacuum")
            .expect("runtime constant")
            .code,
        "c"
    );
    assert_eq!(
        runtime.lower("25 °C").expect("runtime temperature").code,
        "25 celsius"
    );
    let manifest_units = qalculate
        .lower("5 m to ft")
        .expect_err("manifest schema does not lower units");
    assert!(manifest_units[0].message.contains("Qalculate! backend"));
}

#[test]
fn qalculate_manifest_syntax_metadata_documents_schema_v1_limitations() {
    let manifest = load_manifest(QALCULATE_MANIFEST_TOML).expect("qalculate manifest");
    let manifest_lowering = ManifestLowering::new(manifest);
    let runtime = crate::cas::QalculateLowering::new();

    // Schema v1 requires `constant_template`, but Qalculate! runtime lowering
    // rejects constant declarations; the manifest value is a required
    // metadata placeholder rather than a runtime claim.
    let constant = manifest_lowering
        .lower("phi = const")
        .expect("schema v1 constant_template renders");
    assert_eq!(constant.code, "const('phi')");
    assert_eq!(
        constant.kind,
        CalculationKind::Constant { name: "phi".into() }
    );
    let runtime_constant = runtime
        .lower("phi = const")
        .expect_err("runtime lowering rejects constant declarations");
    assert!(runtime_constant[0]
        .message
        .contains("constant declaration `phi = const`"));
    assert!(runtime_constant[0].message.contains("Qalculate!"));
    assert!(runtime_constant[0].message.contains("SageMath"));
    assert!(runtime_constant[0].message.contains("Settings"));

    // Schema v1 has one template per function name. The manifest records only
    // the unary log form and rejects the binary form; runtime lowering is
    // authoritative for `log(x, base)`.
    assert_eq!(
        manifest_lowering.lower("log(x)").expect("unary log").code,
        "ln(x)"
    );
    let manifest_binary_log = manifest_lowering
        .lower("log(x, 2)")
        .expect_err("schema v1 log template does not claim binary form");
    assert!(
        manifest_binary_log[0]
            .message
            .contains("expects 1 argument(s)"),
        "{manifest_binary_log:?}"
    );
    assert_eq!(
        runtime.lower("log(x, 2)").expect("runtime binary log").code,
        "ln(x)/ln(2)"
    );

    // Schema v1 cannot express variadic multinomial expansion. The manifest
    // records only the canonical 3-argument formula and rejects other arities
    // instead of mis-lowering them; runtime lowering accepts 2+ arguments.
    assert_eq!(
        manifest_lowering
            .lower("multinomial(3, 1, 2)")
            .expect("canonical 3-argument multinomial")
            .code,
        "factorial(3+1+2)/(factorial(3)*factorial(1)*factorial(2))"
    );
    let manifest_two_arg_multinomial = manifest_lowering
        .lower("multinomial(1, 2)")
        .expect_err("schema v1 multinomial template requires 3 arguments");
    assert!(
        manifest_two_arg_multinomial[0]
            .message
            .contains("requires argument 2"),
        "{manifest_two_arg_multinomial:?}"
    );
    let manifest_four_arg_multinomial = manifest_lowering
        .lower("multinomial(1, 2, 3, 4)")
        .expect_err("schema v1 multinomial template rejects extra arguments");
    assert!(
        manifest_four_arg_multinomial[0]
            .message
            .contains("expects 3 argument(s)"),
        "{manifest_four_arg_multinomial:?}"
    );
    assert_eq!(
        runtime
            .lower("multinomial(1, 2)")
            .expect("runtime 2-argument multinomial")
            .code,
        "factorial(1+2)/(factorial(1)*factorial(2))"
    );
    assert_eq!(
        runtime
            .lower("multinomial(1, 2, 3, 4)")
            .expect("runtime 4-argument multinomial")
            .code,
        "factorial(1+2+3+4)/(factorial(1)*factorial(2)*factorial(3)*factorial(4))"
    );
}

#[test]
fn pari_gp_manifest_syntax_metadata_and_lowering_match_verified_subset() {
    let manifest = load_manifest(PARI_GP_MANIFEST_TOML).expect("pari_gp manifest");
    let manifest_lowering = ManifestLowering::new(manifest);
    assert_eq!(manifest_lowering.backend_id(), Some(BackendId::PariGp));

    assert_eq!(manifest_lowering.lower("2 + 2").expect("sum").code, "2+2");
    assert_eq!(manifest_lowering.lower("x^2").expect("power").code, "x^2");
    assert_eq!(manifest_lowering.lower("pi").expect("pi").code, "Pi");
    assert_eq!(manifest_lowering.lower("I").expect("I").code, "I");
    assert_eq!(manifest_lowering.lower("i").expect("i").code, "I");
    assert_eq!(manifest_lowering.lower("e").expect("e").code, "exp(1)");
    assert_eq!(manifest_lowering.lower("inf").expect("inf").code, "oo");
    assert_eq!(
        manifest_lowering.lower("infinity").expect("infinity").code,
        "oo"
    );
    assert_eq!(
        manifest_lowering.lower("sin(x)").expect("sin").code,
        "sin(x)"
    );
    assert_eq!(
        manifest_lowering.lower("5!").expect("factorial").code,
        "(5)!"
    );
    assert_eq!(
        manifest_lowering
            .lower("factorial(5)")
            .expect("factorial call")
            .code,
        "(5)!"
    );
    assert_eq!(
        manifest_lowering.lower("mod(17, 5)").expect("mod").code,
        "lift(Mod(17, 5))"
    );
    assert_eq!(
        manifest_lowering
            .lower("my_symbol")
            .expect("free identifier stays symbolic")
            .code,
        "my_symbol"
    );

    let assignment = manifest_lowering
        .lower("x = 4")
        .expect("assignment template");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );

    // Schema v1 requires constant_template even though runtime lowering
    // rejects constant declarations; the manifest value is a metadata
    // placeholder rather than a runtime claim.
    let constant = manifest_lowering
        .lower("phi = const")
        .expect("schema v1 constant_template renders");
    assert_eq!(constant.code, "const('phi')");

    let raw = manifest_lowering
        .lower("pari_gp: 1 + 1")
        .expect_err("PARI/GP manifest has raw_code disabled");
    assert!(
        raw[0].message.contains("PARI/GP backend"),
        "{:?}",
        raw[0].message
    );
    assert!(
        raw[0].message.contains("raw backend code"),
        "{:?}",
        raw[0].message
    );

    let integral = manifest_lowering
        .lower("int x dx")
        .expect_err("manifest schema does not map integrals");
    assert!(
        integral[0]
            .message
            .contains("unsupported by PARI/GP backend"),
        "{:?}",
        integral[0].message
    );
    assert!(
        integral[0].message.contains("integrals"),
        "{:?}",
        integral[0].message
    );

    let unmapped = manifest_lowering
        .lower("solve(x = 2)")
        .expect_err("solve is not a supported PARI/GP manifest function");
    assert!(
        unmapped[0]
            .message
            .contains("unsupported by PARI/GP backend"),
        "{:?}",
        unmapped[0].message
    );
    assert!(
        unmapped[0].message.contains("function `solve`"),
        "{:?}",
        unmapped[0].message
    );

    for unsupported_function in ["cot(x)", "sec(x)", "csc(x)", "erf(x)"] {
        let errors = manifest_lowering
            .lower(unsupported_function)
            .expect_err("unsupported function must not be mapped");
        assert!(
            errors[0].message.contains("unsupported by PARI/GP backend"),
            "{unsupported_function}: {:?}",
            errors[0].message
        );
    }
}

#[test]
fn pari_gp_manifest_and_runtime_lowering_agree_on_gp_equation_syntax() {
    let manifest = load_manifest(PARI_GP_MANIFEST_TOML).expect("pari_gp manifest");
    assert_eq!(manifest.syntax.equation_operator, "==");
    assert_eq!(
        manifest.syntax.assignment_template.as_str(),
        "{name} = {value}"
    );
    let manifest_lowering = ManifestLowering::new(manifest);

    // Canonical manifest deliberately does not map solve; map it in a test-only
    // manifest variant to exercise the manifest's own Expr::Equation rendering.
    let probe_source = PARI_GP_MANIFEST_TOML.replace(
        "[syntax.functions]\n",
        "[syntax.functions]\nsolve = \"solve({args})\"\n",
    );
    let probe_manifest =
        ManifestLowering::new(load_manifest(&probe_source).expect("probe manifest validates"));
    let manifest_call = probe_manifest
        .lower("solve(x = 2)")
        .expect("manifest equation inside mapped call");
    assert_eq!(manifest_call.code, "solve(x==2)");
    assert!(manifest_call.code.contains("=="));
    assert!(!manifest_call.code.contains(" = "));

    // Canonical manifest still rejects solve.
    let rejected = manifest_lowering
        .lower("solve(x = 2)")
        .expect_err("canonical manifest does not map solve");
    assert!(rejected[0].message.contains("function `solve`"));

    let crate::mathlang::ast::Calculation::Expression(crate::mathlang::ast::Expr::Call {
        args,
        ..
    }) = crate::mathlang::parse("solve(x = 2)").expect("parse equation call")
    else {
        panic!("expected solve call");
    };
    assert_eq!(args.len(), 1);
    let runtime_equation =
        crate::mathlang::pari_gp::expr_to_pari_gp(&args[0]).expect("runtime equation lowering");
    assert_eq!(runtime_equation, "x == 2");
    assert_eq!(
        manifest_call.code,
        format!("solve({})", runtime_equation.replace(' ', ""))
    );

    // Assignment syntax keeps single `=` in both manifest and runtime lowering.
    let manifest_assignment = manifest_lowering
        .lower("x = 2")
        .expect("manifest assignment");
    let runtime_assignment = crate::cas::PariGpLowering::new()
        .lower("x = 2")
        .expect("runtime assignment");
    assert_eq!(manifest_assignment.display, "x = 2");
    assert_eq!(runtime_assignment.display, "x = 2");
    assert_eq!(manifest_assignment.code, "2");
    assert_eq!(runtime_assignment.code, "2");
    assert_eq!(
        manifest_assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );
    assert_eq!(manifest_assignment.kind, runtime_assignment.kind);
}

#[test]
fn pari_gp_manifest_validation_errors_carry_paths_and_spans() {
    let unknown_key = errors_for(&PARI_GP_MANIFEST_TOML.replace(
        "thread_prefix = \"pari_gp\"",
        "thread_prefix = \"pari_gp\"\nextra = true",
    ));
    let error = error_at(&unknown_key, "backend.extra");
    assert!(error.message.contains("unknown key"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_strategy = errors_for(&PARI_GP_MANIFEST_TOML.replace(
        "cancellation_strategy = \"kill_and_replay\"",
        "cancellation_strategy = \"restart\"",
    ));
    let error = error_at(&invalid_strategy, "capabilities.cancellation_strategy");
    assert!(error.message.contains("invalid cancellation_strategy"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let missing_capability = errors_for(&PARI_GP_MANIFEST_TOML.replace("matrices = true\n", ""));
    let error = error_at(&missing_capability, "capabilities.matrices");
    assert!(error.message.contains("missing required key"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let missing_worker_script = errors_for(&PARI_GP_MANIFEST_TOML.replace(
        "embedded_script = \"src/cas/worker/pari_gp_worker.py\"\n",
        "",
    ));
    let error = error_at(&missing_worker_script, "worker");
    assert!(error.message.contains("missing worker entry point"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_operator = errors_for(
        &PARI_GP_MANIFEST_TOML.replace("power_operator = \"^\"", "power_operator = \"pow\""),
    );
    let error = error_at(&invalid_operator, "syntax.power_operator");
    assert!(error.message.contains("invalid operator"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_template = errors_for(&PARI_GP_MANIFEST_TOML.replace(
        "factorial_template = \"({expr})!\"",
        "factorial_template = \"({value})!\"",
    ));
    let error = error_at(&invalid_template, "syntax.factorial_template");
    assert!(error.message.contains("unknown template placeholder"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());
}

#[test]
fn maxima_manifest_validation_errors_carry_paths_and_spans() {
    let invalid_strategy = errors_for(&MAXIMA_MANIFEST_TOML.replace(
        "cancellation_strategy = \"kill_and_replay\"",
        "cancellation_strategy = \"restart\"",
    ));
    let error = error_at(&invalid_strategy, "capabilities.cancellation_strategy");
    assert!(error.message.contains("invalid cancellation_strategy"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let missing_capability =
        errors_for(&MAXIMA_MANIFEST_TOML.replace("physical_constants = false\n", ""));
    let error = error_at(&missing_capability, "capabilities.physical_constants");
    assert!(error.message.contains("missing required key"));

    let unknown_key = errors_for(&MAXIMA_MANIFEST_TOML.replace(
        "thread_prefix = \"maxima\"",
        "thread_prefix = \"maxima\"\nextra = true",
    ));
    let error = error_at(&unknown_key, "backend.extra");
    assert!(error.message.contains("unknown key"));

    let empty_probe = errors_for(&MAXIMA_MANIFEST_TOML.replace(
        "probe = \"import subprocess, sys; sys.exit(0 if sys.version_info[0] >= 3 else 1)\"",
        "probe = \"\"",
    ));
    let error = error_at(&empty_probe, "discovery.probe");
    assert!(error.message.contains("must not be empty"));

    let missing_worker_script = errors_for(&MAXIMA_MANIFEST_TOML.replace(
        "embedded_script = \"src/cas/worker/maxima_worker.py\"\n",
        "",
    ));
    let error = error_at(&missing_worker_script, "worker");
    assert!(error.message.contains("missing worker entry point"));
}

#[test]
fn qalculate_manifest_validation_errors_carry_paths_and_spans() {
    let unknown_key = errors_for(&QALCULATE_MANIFEST_TOML.replace(
        "thread_prefix = \"qalculate\"",
        "thread_prefix = \"qalculate\"\nextra = true",
    ));
    let error = error_at(&unknown_key, "backend.extra");
    assert!(error.message.contains("unknown key"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let unsupported_schema =
        errors_for(&QALCULATE_MANIFEST_TOML.replace("schema_version = 1", "schema_version = 2"));
    let error = error_at(&unsupported_schema, "schema_version");
    assert!(error.message.contains("unsupported schema_version 2"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_strategy = errors_for(&QALCULATE_MANIFEST_TOML.replace(
        "cancellation_strategy = \"kill_and_replay\"",
        "cancellation_strategy = \"restart\"",
    ));
    let error = error_at(&invalid_strategy, "capabilities.cancellation_strategy");
    assert!(error.message.contains("invalid cancellation_strategy"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_capability =
        errors_for(&QALCULATE_MANIFEST_TOML.replace("matrices = false", "matrices = \"no\""));
    let error = error_at(&invalid_capability, "capabilities.matrices");
    assert!(error
        .message
        .contains("expected `matrices` to be a boolean"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let missing_capability =
        errors_for(&QALCULATE_MANIFEST_TOML.replace("units_conversions = true\n", ""));
    let error = error_at(&missing_capability, "capabilities.units_conversions");
    assert!(error.message.contains("missing required key"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_protocol = errors_for(&QALCULATE_MANIFEST_TOML.replace(
        "protocol = \"json_lines\"",
        "protocol = \"length_prefixed\"",
    ));
    let error = error_at(&invalid_protocol, "worker.protocol");
    assert!(error.message.contains("unsupported worker protocol"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let zero_timeout = errors_for(
        &QALCULATE_MANIFEST_TOML.replace("startup_timeout_secs = 60", "startup_timeout_secs = 0"),
    );
    let error = error_at(&zero_timeout, "worker.startup_timeout_secs");
    assert!(error.message.contains("positive integer"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let missing_worker_script = errors_for(&QALCULATE_MANIFEST_TOML.replace(
        "embedded_script = \"src/cas/worker/qalculate_worker.py\"\n",
        "",
    ));
    let error = error_at(&missing_worker_script, "worker");
    assert!(error.message.contains("missing worker entry point"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_operator = errors_for(
        &QALCULATE_MANIFEST_TOML.replace("power_operator = \"^\"", "power_operator = \"pow\""),
    );
    let error = error_at(&invalid_operator, "syntax.power_operator");
    assert!(error.message.contains("invalid operator"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_template = errors_for(&QALCULATE_MANIFEST_TOML.replace(
        "call_template = \"{name}({args})\"",
        "call_template = \"{name}({arguments})\"",
    ));
    let error = error_at(&invalid_template, "syntax.call_template");
    assert!(error.message.contains("unknown template placeholder"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let invalid_function = errors_for(
        &QALCULATE_MANIFEST_TOML.replace("sin = \"sin({args})\"", "sin = \"sin({arg})\""),
    );
    let error = error_at(&invalid_function, "syntax.functions.sin");
    assert!(error.message.contains("unknown template placeholder"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());
}

#[test]
fn malformed_toml_reports_line_and_column() {
    let errors = errors_for("schema_version = 1\n[backend\nid = \"toy\"\n");
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("malformed TOML"));
    assert!(errors[0].line.is_some());
    assert!(errors[0].column.is_some());
    assert!(!errors[0].to_string().is_empty());
}

#[test]
fn rejects_unsupported_schema_version_unknown_and_missing_keys() {
    let version =
        errors_for(&toy_manifest_toml("toy").replace("schema_version = 1", "schema_version = 2"));
    let error = error_at(&version, "schema_version");
    assert!(error.message.contains("unsupported schema_version 2"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let top_level = errors_for(
        &toy_manifest_toml("toy").replace("schema_version = 1", "schema_version = 1\ntypo = true"),
    );
    let error = error_at(&top_level, "typo");
    assert!(error.message.contains("unknown key"));

    let backend_extra = errors_for(&toy_manifest_toml("toy").replace(
        "raw_code_label = \"raw toy\"",
        "raw_code_label = \"raw toy\"\nextra = true",
    ));
    let error = error_at(&backend_extra, "backend.extra");
    assert!(error.message.contains("unknown key"));

    let missing_backend_key =
        errors_for(&toy_manifest_toml("toy").replace("thread_prefix = \"toy\"\n", ""));
    let error = error_at(&missing_backend_key, "backend.thread_prefix");
    assert!(error.message.contains("missing required key"));

    let unknown_capability = errors_for(&toy_manifest_toml("toy").replace(
        "advanced_helpers = false",
        "advanced_helpers = false\nbogus_feature = true",
    ));
    let error = error_at(&unknown_capability, "capabilities.bogus_feature");
    assert!(error.message.contains("unknown key"));
}

#[test]
fn rejects_invalid_metadata_operators_capabilities_protocol_and_candidates() {
    let invalid_id = errors_for(&toy_manifest_toml("Bad ID"));
    let error = error_at(&invalid_id, "backend.id");
    assert!(error.message.contains("lowercase slug"));

    let invalid_prefix = errors_for(
        &toy_manifest_toml("toy")
            .replace("thread_prefix = \"toy\"", "thread_prefix = \"bad prefix\""),
    );
    assert!(error_at(&invalid_prefix, "backend.thread_prefix")
        .message
        .contains("invalid thread_prefix"));

    let invalid_operator = errors_for(
        &toy_manifest_toml("toy").replace("power_operator = \"^\"", "power_operator = \"pow\""),
    );
    let error = error_at(&invalid_operator, "syntax.power_operator");
    assert!(error.message.contains("invalid operator"));

    let empty_operator = errors_for(
        &toy_manifest_toml("toy").replace("add_operator = \"+\"", "add_operator = \"\""),
    );
    assert!(error_at(&empty_operator, "syntax.add_operator")
        .message
        .contains("must not be empty"));

    let invalid_strategy = errors_for(&toy_manifest_toml("toy").replace(
        "cancellation_strategy = \"none\"",
        "cancellation_strategy = \"restart\"",
    ));
    let error = error_at(&invalid_strategy, "capabilities.cancellation_strategy");
    assert!(error.message.contains("invalid cancellation_strategy"));

    let non_bool =
        errors_for(&toy_manifest_toml("toy").replace("calculus = false", "calculus = \"no\""));
    let error = error_at(&non_bool, "capabilities.calculus");
    assert!(error
        .message
        .contains("expected `calculus` to be a boolean"));

    let missing_feature = errors_for(&toy_manifest_toml("toy").replace("calculus = false\n", ""));
    let error = error_at(&missing_feature, "capabilities.calculus");
    assert!(error.message.contains("missing required key"));

    let invalid_protocol = errors_for(&toy_manifest_toml("toy").replace(
        "protocol = \"json_lines\"",
        "protocol = \"length_prefixed\"",
    ));
    let error = error_at(&invalid_protocol, "worker.protocol");
    assert!(error.message.contains("unsupported worker protocol"));

    let zero_timeout = errors_for(
        &toy_manifest_toml("toy").replace("startup_timeout_secs = 5", "startup_timeout_secs = 0"),
    );
    let error = error_at(&zero_timeout, "worker.startup_timeout_secs");
    assert!(error.message.contains("positive integer"));

    let missing_entry =
        errors_for(&toy_manifest_toml("toy").replace("embedded_script = \"toy/worker.py\"\n", ""));
    let error = error_at(&missing_entry, "worker");
    assert!(error.message.contains("missing worker entry point"));

    let ambiguous_entry = errors_for(&toy_manifest_toml("toy").replace(
        "embedded_script = \"toy/worker.py\"",
        "embedded_script = \"toy/worker.py\"\nexternal_script = \"toy/other.py\"",
    ));
    let error = error_at(&ambiguous_entry, "worker");
    assert!(error.message.contains("ambiguous worker entry point"));

    let absolute_embedded = errors_for(&toy_manifest_toml("toy").replace(
        "embedded_script = \"toy/worker.py\"",
        "embedded_script = \"/tmp/worker.py\"",
    ));
    let error = error_at(&absolute_embedded, "worker.embedded_script");
    assert!(error.message.contains("relative path"));

    let curdir_embedded = errors_for(&toy_manifest_toml("toy").replace(
        "embedded_script = \"toy/worker.py\"",
        "embedded_script = \"./toy/worker.py\"",
    ));
    let error = error_at(&curdir_embedded, "worker.embedded_script");
    assert!(error.message.contains("current, parent, or root"));

    let control_template = errors_for(&toy_manifest_toml("toy").replace(
        "assignment_template = \"{name} := {value}\"",
        "assignment_template = \"{name} :=\\t {value}\"",
    ));
    let error = error_at(&control_template, "syntax.assignment_template");
    assert!(error.message.contains("control characters"));

    let empty_command = errors_for(
        &toy_manifest_toml("toy").replace("embedded_script = \"toy/worker.py\"", "command = []"),
    );
    let error = error_at(&empty_command, "worker.command");
    assert!(error.message.contains("at least one argument"));

    let duplicate_candidate = errors_for(&toy_manifest_toml("toy").replace(
        "program = \"python3\"",
        "program = \"toy-python\"\nargs = [\"-I\"]",
    ));
    let error = error_at(&duplicate_candidate, "discovery.candidates[1]");
    assert!(error.message.contains("duplicate interpreter candidate"));

    let bad_candidate_program =
        errors_for(&toy_manifest_toml("toy").replace("program = \"toy-python\"", "program = \"\""));
    assert!(
        error_at(&bad_candidate_program, "discovery.candidates[0].program")
            .message
            .contains("must not be empty")
    );
}

#[test]
fn rejects_bad_templates_and_duplicate_mapping_keys() {
    let missing_required = errors_for(&toy_manifest_toml("toy").replace(
        "assignment_template = \"{name} := {value}\"",
        "assignment_template = \"{name} :=\"",
    ));
    let error = error_at(&missing_required, "syntax.assignment_template");
    assert!(error
        .message
        .contains("missing required placeholder `{value}`"));

    let unknown_placeholder = errors_for(&toy_manifest_toml("toy").replace(
        "call_template = \"{name}({args})\"",
        "call_template = \"{name}({arguments})\"",
    ));
    let error = error_at(&unknown_placeholder, "syntax.call_template");
    assert!(error.message.contains("unknown template placeholder"));

    let unterminated = errors_for(&toy_manifest_toml("toy").replace(
        "factorial_template = \"fact({expr})\"",
        "factorial_template = \"fact({expr\"",
    ));
    let error = error_at(&unterminated, "syntax.factorial_template");
    assert!(error.message.contains("unterminated template placeholder"));

    let unmatched = errors_for(&toy_manifest_toml("toy").replace(
        "cross_template = \"cross({lhs}, {rhs})\"",
        "cross_template = \"cross({lhs}, {rhs}})\"",
    ));
    let error = error_at(&unmatched, "syntax.cross_template");
    assert!(error.message.contains("unmatched `}`"));

    let unknown_function_placeholder =
        errors_for(&toy_manifest_toml("toy").replace("sin = \"sin\"", "sin = \"sin({arg})\""));
    let error = error_at(&unknown_function_placeholder, "syntax.functions.sin");
    assert!(error.message.contains("unknown template placeholder"));

    let mixed_function_template = errors_for(&toy_manifest_toml("toy").replace(
        "add_pair = \"pair({0}, {1})\"",
        "add_pair = \"pair({args}, {0})\"",
    ));
    let error = error_at(&mixed_function_template, "syntax.functions.add_pair");
    assert!(error.message.contains("cannot mix"));

    let invalid_function_template =
        errors_for(&toy_manifest_toml("toy").replace("sin = \"sin\"", "sin = \"not valid\""));
    let error = error_at(&invalid_function_template, "syntax.functions.sin");
    assert!(error.message.contains("bare callee identifier"));

    let invalid_identifier =
        errors_for(&toy_manifest_toml("toy").replace("sin = \"sin\"", "\"bad-name\" = \"sin\""));
    let error = error_at(&invalid_identifier, "syntax.functions.bad-name");
    assert!(error.message.contains("invalid friendly identifier"));

    let empty_constant = errors_for(&toy_manifest_toml("toy").replace("pi = \"PI\"", "pi = \"\""));
    let error = error_at(&empty_constant, "syntax.constants.pi");
    assert!(error.message.contains("must not be empty"));

    let duplicate_map = errors_for(
        &toy_manifest_toml("toy").replace("sin = \"sin\"", "sin = \"sin\"\nsin = \"cos\""),
    );
    assert_eq!(duplicate_map.len(), 1);
    assert!(duplicate_map[0].message.contains("malformed TOML"));
    assert!(duplicate_map[0].line.is_some());
    assert!(duplicate_map[0].column.is_some());
}

#[test]
fn validation_errors_are_deterministic_and_collected() {
    let source = toy_manifest_toml("toy")
        .replace(
            "raw_code_label = \"raw toy\"",
            "raw_code_label = \"raw toy\"\nextra = true",
        )
        .replace("power_operator = \"^\"", "power_operator = \"pow\"");
    let first = errors_for(&source);
    let second = errors_for(&source);
    assert_eq!(first, second);
    assert!(first.len() >= 2);
    assert!(first.iter().any(|error| error.path == "backend.extra"));
    assert!(first
        .iter()
        .any(|error| error.path == "syntax.power_operator"));
}

#[test]
fn toy_manifest_lowers_core_constructs_and_reports_unmapped_constructs() {
    let manifest = load_manifest(&toy_manifest_toml("toy")).expect("toy manifest");
    assert_eq!(manifest.schema_version, SCHEMA_VERSION);
    assert_eq!(manifest.backend_id(), None);
    assert_eq!(
        manifest.capabilities.cancellation_strategy,
        CancellationStrategy::None
    );
    assert!(manifest
        .capabilities
        .supports(BackendFeature::SymbolicEvaluation));
    assert!(!manifest.capabilities.supports(BackendFeature::Calculus));
    assert_eq!(manifest.worker.protocol, WorkerProtocol::JsonLines);
    assert_eq!(
        manifest.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("toy/worker.py".to_string())
    );
    let lowering = ManifestLowering::new(manifest);

    let expr = lowering.lower("1 + 2*3").expect("arithmetic");
    assert_eq!(expr.code, "1+2*3");
    assert_eq!(expr.display, "1+2*3");
    assert_eq!(expr.kind, CalculationKind::Expression);

    assert_eq!(lowering.lower("(1 + 2)*3").expect("parens").code, "(1+2)*3");
    assert_eq!(
        lowering.lower("1 - (2 - 3)").expect("right assoc").code,
        "1-(2-3)"
    );
    assert_eq!(lowering.lower("2^3").expect("power").code, "2^3");
    assert_eq!(lowering.lower("3!").expect("factorial").code, "fact(3)");
    assert_eq!(
        lowering.lower("#c").expect("physical constant").code,
        "const('c')"
    );

    let call = lowering.lower("sin(x) + pi").expect("bare callee call");
    assert_eq!(call.code, "sin(x)+PI");
    let positional = lowering
        .lower("add_pair(x, y)")
        .expect("positional template");
    assert_eq!(positional.code, "pair(x, y)");
    let equation_call = lowering.lower("solve(x = 2)").expect("equation");
    assert_eq!(equation_call.code, "solve(x==2)");

    let assignment = lowering.lower("  x = sin(x)  ").expect("assignment");
    assert_eq!(assignment.input, "x = sin(x)");
    assert_eq!(assignment.display, "x := sin(x)");
    assert_eq!(assignment.code, "sin(x)");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );

    let constant = lowering.lower("phi = const").expect("constant declaration");
    assert_eq!(constant.display, "phi := symbol('phi')");
    assert_eq!(constant.code, "symbol('phi')");
    assert_eq!(
        constant.kind,
        CalculationKind::Constant { name: "phi".into() }
    );

    let raw = lowering.lower("  toy: 1 + 2  ").expect("raw prefix");
    assert_eq!(raw.input, "toy: 1 + 2");
    assert_eq!(raw.latex, None);
    assert_eq!(raw.display, "1 + 2");
    assert_eq!(raw.code, "1 + 2");
    assert_eq!(raw.kind, CalculationKind::RawSage);

    let unmapped = lowering
        .lower("foo(x)")
        .expect_err("unmapped function must fail");
    assert_eq!(unmapped.len(), 1);
    assert!(unmapped[0]
        .message
        .contains("unsupported by Toy CAS backend"));
    assert!(unmapped[0].message.contains("function `foo`"));
    assert!(unmapped[0].message.contains("backend manifest"));
    assert!(unmapped[0].span.end > unmapped[0].span.start);

    let integral = lowering
        .lower("int x dx")
        .expect_err("unsupported integral");
    assert!(integral[0]
        .message
        .contains("unsupported by Toy CAS backend"));
    assert!(integral[0].message.contains("integrals"));
    let plot = lowering
        .lower("plot x^2 0 2")
        .expect_err("unsupported plot");
    assert!(plot[0].message.contains("plots"));

    let wrong_prefix = lowering
        .lower("sage: 1 + 1")
        .expect_err("prefix mismatch must fail");
    assert!(wrong_prefix[0].message.contains("raw_prefix `toy:`"));

    let arity = lowering
        .lower("add_pair(x)")
        .expect_err("positional arity error");
    assert!(arity[0]
        .message
        .contains("backend manifest error for Toy CAS"));
    assert!(arity[0].message.contains("requires argument 1"));
    let extra_arity = lowering
        .lower("add_pair(x, y, z)")
        .expect_err("positional extra arity error");
    assert!(
        extra_arity[0].message.contains("expects 2 argument(s)"),
        "{:?}",
        extra_arity[0]
    );
}

#[test]
fn directory_loader_is_sorted_ignores_non_toml_and_reports_per_file_errors() {
    let dir = fresh_dir("directory");
    std::fs::write(dir.join("b.toml"), toy_manifest_toml("toy-b")).unwrap();
    std::fs::write(dir.join("a.toml"), toy_manifest_toml("toy-a")).unwrap();
    std::fs::write(dir.join("c.toml"), toy_manifest_toml("Bad ID")).unwrap();
    std::fs::write(dir.join("d.toml"), "schema_version = ").unwrap();
    std::fs::write(dir.join("notes.txt"), "not a manifest").unwrap();
    std::fs::write(dir.join("README.md"), "not a manifest").unwrap();
    std::fs::create_dir(dir.join("subdir.toml")).unwrap();

    let loaded = load_manifests_from_dir(&dir);
    let manifest_files: Vec<String> = loaded
        .manifests
        .iter()
        .map(|loaded| {
            loaded
                .file
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(manifest_files, vec!["a.toml", "b.toml"]);
    let ids: Vec<&str> = loaded
        .manifests
        .iter()
        .map(|loaded| loaded.manifest.backend.id.as_str())
        .collect();
    assert_eq!(ids, vec!["toy-a", "toy-b"]);

    let error_files: Vec<String> = loaded
        .errors
        .iter()
        .map(|error| {
            error
                .file
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(error_files, vec!["c.toml", "d.toml"]);
    assert!(error_at(&loaded.errors[0].errors, "backend.id")
        .line
        .is_some());
    assert!(loaded.errors[1].errors[0]
        .message
        .contains("malformed TOML"));
    assert!(loaded.errors[1].errors[0].line.is_some());

    let again = load_manifests_from_dir(&dir);
    assert_eq!(loaded, again);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn directory_loader_reports_duplicate_ids_and_unreadable_directory() {
    let dir = fresh_dir("duplicate");
    std::fs::write(dir.join("a.toml"), toy_manifest_toml("toy-same")).unwrap();
    std::fs::write(dir.join("b.toml"), toy_manifest_toml("toy-same")).unwrap();
    let loaded = load_manifests_from_dir(&dir);
    assert_eq!(loaded.manifests.len(), 1);
    assert_eq!(
        loaded.manifests[0]
            .file
            .file_name()
            .unwrap()
            .to_string_lossy(),
        "a.toml"
    );
    assert_eq!(loaded.errors.len(), 1);
    assert_eq!(
        loaded.errors[0].file.file_name().unwrap().to_string_lossy(),
        "b.toml"
    );
    let error = error_at(&loaded.errors[0].errors, "backend.id");
    assert!(error.message.contains("duplicate backend id `toy-same`"));
    let _ = std::fs::remove_dir_all(&dir);

    let missing = dir.join("does-not-exist");
    let missing_loaded = load_manifests_from_dir(&missing);
    assert!(missing_loaded.manifests.is_empty());
    assert_eq!(missing_loaded.errors.len(), 1);
    assert!(missing_loaded.errors[0].errors[0]
        .message
        .contains("failed to read manifest directory"));
}

#[test]
fn load_manifest_file_reports_read_errors_without_panicking() {
    let dir = fresh_dir("missing-file");
    let file = dir.join("missing.toml");
    let error = load_manifest_file(&file).expect_err("missing file must error");
    assert_eq!(error.file, file);
    assert_eq!(error.errors.len(), 1);
    assert!(error.errors[0]
        .message
        .contains("failed to read manifest file"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn fresh_dir(label: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "localcas-manifest-test-{}-{n}-{label}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}
