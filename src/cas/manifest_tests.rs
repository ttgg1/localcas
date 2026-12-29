use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::cas::registry::BackendRegistry;
use crate::cas::worker::{WorkerSpec, HANDSHAKE_TIMEOUT_SECS};
use crate::cas::BackendLowering;
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendFeature, BackendId, CancellationStrategy,
};
use crate::mathlang::CalculationKind;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn toy_manifest_toml(id: &str) -> String {
    r#"schema_version = 2

[backend]
id = "__ID__"
display_name = "Toy CAS"
code_label = "Toy"
error_label = "Toy error"
raw_code_label = "raw toy"
thread_prefix = "toy"
override_key = "toy_override"
override_env = "TOY_OVERRIDE"

[discovery]
mode = "python_probe"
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

[worker.env]
TOY_MODE = "strict"

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = true
exact_rationals = true
calculus = false
matrices = false
solve = true
odes = false
pdes = false
vectors = false
complex = false
combinatorics = true
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = true
plots = false
raw_code = true
session_assignments = true
replay = true
advanced_helpers = true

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

fn with_target_for_validation() -> String {
    let target_block = r#"[discovery.target]
program_candidates = ["toy"]
version_args = ["--version"]
program_env = "TOY_PATH"
missing_error = "failed to find Toy: {failures}"
"#;
    toy_manifest_toml("toy")
        .replace(
            "override_env = \"TOY_OVERRIDE\"",
            "override_env = \"TOY_PATH\"",
        )
        .replace("[worker]\n", &format!("{target_block}\n[worker]\n"))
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

    assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
    assert_eq!(manifest.discovery.probe.as_deref(), Some(spec.probe_code));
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
            .as_ref()
            .expect("python probe missing error template")
            .render(&[("failures", "python3: probe failed")]),
        Some((spec.missing_interpreter_error)("python3: probe failed"))
    );
    assert_eq!(
        manifest
            .discovery
            .discovery_error
            .as_ref()
            .expect("python probe discovery error template")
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
            assert!(
                builtin_worker_script(path).is_some(),
                "embedded script missing from builtin script map: {path}"
            );
        }
        WorkerEntryPoint::EmbeddedScripts(paths) => {
            assert!(!paths.is_empty());
            for path in paths {
                let full = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
                assert!(
                    full.is_file(),
                    "embedded script path does not exist: {}",
                    full.display()
                );
                assert!(
                    builtin_worker_script(path).is_some(),
                    "embedded script missing from builtin script map: {path}"
                );
            }
        }
        other => panic!("expected embedded script entry point, got {other:?}"),
    }
}

#[test]
fn builtin_manifests_match_runtime_specs_descriptors_and_protocol() {
    let manifests = builtin_manifests().expect("built-in manifests must validate");
    assert_eq!(manifests.len(), 7);
    assert_eq!(manifests[0].backend.id, "sage");
    assert_eq!(manifests[1].backend.id, "sympy");
    assert_eq!(manifests[2].backend.id, "maxima");
    assert_eq!(manifests[3].backend.id, "qalculate");
    assert_eq!(manifests[4].backend.id, "pari_gp");
    assert_eq!(manifests[5].backend.id, "octave");
    assert_eq!(manifests[6].backend.id, "julia");

    let sage = load_manifest(SAGE_MANIFEST_TOML).expect("sage manifest");
    let sympy = load_manifest(SYMPY_MANIFEST_TOML).expect("sympy manifest");
    let maxima = load_manifest(MAXIMA_MANIFEST_TOML).expect("maxima manifest");
    let qalculate = load_manifest(QALCULATE_MANIFEST_TOML).expect("qalculate manifest");
    let pari_gp = load_manifest(PARI_GP_MANIFEST_TOML).expect("pari_gp manifest");
    let octave = load_manifest(OCTAVE_MANIFEST_TOML).expect("octave manifest");
    let julia = load_manifest(JULIA_MANIFEST_TOML).expect("julia manifest");
    assert_worker_spec_drift(&sage, &crate::sage::interpreter::SAGE_WORKER_SPEC);
    assert_worker_spec_drift(&sympy, &crate::cas::sympy::SYMPY_WORKER_SPEC);
    assert_worker_spec_drift(&maxima, &crate::cas::maxima::MAXIMA_WORKER_SPEC);
    assert_worker_spec_drift(&qalculate, &crate::cas::qalculate::QALCULATE_WORKER_SPEC);
    assert_worker_spec_drift(&pari_gp, &crate::cas::pari_gp::PARI_GP_WORKER_SPEC);

    let sage_chunks = vec![
        "src/sage/worker/00_prelude.py",
        "src/sage/worker/10_names.py",
        "src/sage/worker/20_validation.py",
        "src/sage/worker/25_distributions.py",
        "src/sage/worker/27_statistics.py",
        "src/sage/worker/28_constants.py",
        "src/sage/worker/29_units_catalog.py",
        "src/sage/worker/29_units_engine.py",
        "src/sage/worker/29_units_format.py",
        "src/sage/worker/30_helpers.py",
        "src/cas/worker/inspect_common.py",
        "src/sage/worker/40_special.py",
        "src/sage/worker/45_integration_steps.py",
        "src/sage/worker/50_eval.py",
        "src/sage/worker/60_main.py",
    ];
    assert_eq!(
        sage.worker.entry_point,
        WorkerEntryPoint::EmbeddedScripts(
            sage_chunks.iter().map(|path| (*path).to_string()).collect()
        )
    );
    let sage_combined: String = sage_chunks
        .iter()
        .map(|path| builtin_worker_script(path).expect("sage chunk in builtin map"))
        .collect();
    assert_eq!(sage_combined, crate::sage::WORKER_SCRIPT);
    assert_eq!(
        sympy.worker.entry_point,
        WorkerEntryPoint::EmbeddedScripts(vec![
            "src/cas/worker/inspect_common.py".to_string(),
            "src/cas/worker/sympy_worker.py".to_string(),
        ])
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
    assert_eq!(
        octave.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/octave_worker.py".to_string())
    );
    let octave_script_source = builtin_worker_script("src/cas/worker/octave_worker.py")
        .expect("octave embedded script in builtin map");
    let octave_script_path = match &octave.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => path,
        other => panic!("expected embedded script entry point, got {other:?}"),
    };
    assert_eq!(
        octave_script_source,
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(octave_script_path))
            .expect("read GNU Octave embedded worker script")
    );
    assert_eq!(
        julia.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/julia_worker.py".to_string())
    );
    let julia_script_source = builtin_worker_script("src/cas/worker/julia_worker.py")
        .expect("julia embedded script in builtin map");
    let julia_script_path = match &julia.worker.entry_point {
        WorkerEntryPoint::EmbeddedScript(path) => path,
        other => panic!("expected embedded script entry point, got {other:?}"),
    };
    assert_eq!(
        julia_script_source,
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(julia_script_path))
            .expect("read Julia embedded worker script")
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
        maxima.discovery.probe.as_deref(),
        Some(crate::cas::maxima::MAXIMA_WORKER_SPEC.probe_code)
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
        qalculate.discovery.probe.as_deref(),
        Some(crate::cas::qalculate::QALCULATE_WORKER_SPEC.probe_code)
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
        pari_gp.discovery.probe.as_deref(),
        Some(crate::cas::pari_gp::PARI_GP_WORKER_SPEC.probe_code)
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

    let octave_id = BackendId::custom("octave").expect("octave custom id");
    assert!(!octave_id.is_builtin());
    assert_eq!(octave.backend_id(), Some(octave_id));
    assert_eq!(octave.schema_version, SCHEMA_VERSION);
    assert_eq!(octave.backend.display_name, "GNU Octave");
    assert_eq!(octave.backend.code_label, "Octave");
    assert_eq!(octave.backend.error_label, "GNU Octave error");
    assert_eq!(octave.backend.raw_code_label, "raw Octave code");
    assert_eq!(octave.backend.thread_prefix, "octave");
    assert_eq!(octave.backend.override_key, "octave_path");
    assert_eq!(octave.backend.override_env, "LOCALCAS_OCTAVE_PATH");
    assert_eq!(octave.worker.protocol, WorkerProtocol::JsonLines);
    assert_eq!(octave.worker.startup_timeout_secs, 60);
    assert_eq!(octave.worker.startup_timeout_secs, HANDSHAKE_TIMEOUT_SECS);
    assert!(octave.worker.args.is_empty());
    assert_eq!(octave.discovery.mode, DiscoveryMode::PythonProbe);
    assert_eq!(octave.discovery.candidates.len(), 3);
    assert_eq!(
        octave.discovery.candidates,
        vec![
            ManifestCandidate {
                program: "python3".to_string(),
                args: Vec::new(),
            },
            ManifestCandidate {
                program: "python".to_string(),
                args: Vec::new(),
            },
            ManifestCandidate {
                program: "/usr/bin/python".to_string(),
                args: Vec::new(),
            },
        ]
    );
    let octave_discovery = octave.descriptor().expect("octave manifest descriptor");
    assert_eq!(octave_discovery.id, octave_id);
    assert_eq!(octave_discovery.display_name, "GNU Octave");
    assert!(octave.descriptor_matches(&octave_discovery));
    assert_eq!(
        octave.capabilities.to_backend_capabilities(octave_id),
        octave_discovery.capabilities
    );
    assert_eq!(
        octave.capabilities.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    assert_eq!(
        octave.catalog.as_ref().map(|catalog| catalog.kind),
        Some(CatalogKind::None)
    );
    assert_eq!(octave.syntax.lowering, LoweringKind::Manifest);
    assert_eq!(octave.syntax.adapter, None);
    assert_eq!(octave.syntax.raw_prefix, "octave:");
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
    assert_eq!(octave.syntax.equation_operator, "==");
    assert_eq!(
        octave.syntax.assignment_template.as_str(),
        "{name} = {value}"
    );
    assert_eq!(
        octave.syntax.vector_template.as_ref().map(Template::as_str),
        Some("transpose([{args}])")
    );
    assert_eq!(
        octave.syntax.matrix_template.as_ref().map(Template::as_str),
        Some("[{rows}]")
    );
    assert_eq!(
        octave
            .syntax
            .matrix_row_template
            .as_ref()
            .map(Template::as_str),
        Some("{cells}")
    );
    assert_eq!(octave.syntax.matrix_row_separator, "; ");
    assert_eq!(octave.syntax.matrix_cell_separator, ", ");

    let julia_id = BackendId::custom("julia").expect("julia custom id");
    assert!(!julia_id.is_builtin());
    assert_eq!(julia.backend_id(), Some(julia_id));
    assert_eq!(julia.schema_version, SCHEMA_VERSION);
    assert_eq!(julia.backend.display_name, "Julia");
    assert_eq!(julia.backend.code_label, "Julia");
    assert_eq!(julia.backend.error_label, "Julia error");
    assert_eq!(julia.backend.raw_code_label, "raw Julia code");
    assert_eq!(julia.backend.thread_prefix, "julia");
    assert_eq!(julia.backend.override_key, "julia_path");
    assert_eq!(julia.backend.override_env, "LOCALCAS_JULIA_PATH");
    assert_eq!(julia.worker.protocol, WorkerProtocol::JsonLines);
    assert_eq!(julia.worker.startup_timeout_secs, 60);
    assert_eq!(julia.worker.startup_timeout_secs, HANDSHAKE_TIMEOUT_SECS);
    assert!(julia.worker.args.is_empty());
    assert_eq!(julia.discovery.mode, DiscoveryMode::PythonProbe);
    assert_eq!(julia.discovery.candidates.len(), 3);
    let julia_discovery = julia.descriptor().expect("julia manifest descriptor");
    assert_eq!(julia_discovery.id, julia_id);
    assert_eq!(julia_discovery.display_name, "Julia");
    assert!(julia.descriptor_matches(&julia_discovery));
    assert_eq!(
        julia.capabilities.to_backend_capabilities(julia_id),
        julia_discovery.capabilities
    );
    assert_eq!(
        julia.capabilities.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    assert_eq!(
        julia.catalog.as_ref().map(|catalog| catalog.kind),
        Some(CatalogKind::None)
    );
    assert_eq!(julia.syntax.lowering, LoweringKind::Manifest);
    assert_eq!(julia.syntax.adapter, None);
    assert_eq!(julia.syntax.raw_prefix, "julia:");
    assert_eq!(julia.syntax.exact_divide_operator, "//");
    assert_eq!(julia.syntax.equation_operator, "==");
    assert_eq!(
        julia.syntax.assignment_template.as_str(),
        "{name} = {value}"
    );
    assert_eq!(
        julia.syntax.vector_template.as_ref().map(Template::as_str),
        Some("[{args}]")
    );
    assert_eq!(
        julia.syntax.matrix_template.as_ref().map(Template::as_str),
        Some("[{rows}]")
    );
    assert_eq!(
        julia
            .syntax
            .matrix_column_template
            .as_ref()
            .map(Template::as_str),
        Some("[{rows};;]")
    );
    assert_eq!(
        julia
            .syntax
            .matrix_row_template
            .as_ref()
            .map(Template::as_str),
        Some("{cells}")
    );
    assert_eq!(julia.syntax.matrix_row_separator, "; ");
    assert_eq!(julia.syntax.matrix_cell_separator, " ");

    // Schema v2 UI metadata, catalog kinds, lowering adapters, and targets.
    assert_eq!(sage.backend.code_label, "Sage");
    assert_eq!(sage.backend.error_label, "Sage error");
    assert_eq!(sage.backend.override_key, "sage_python");
    assert_eq!(sage.backend.override_env, "");
    assert_eq!(sympy.backend.code_label, "SymPy");
    assert_eq!(sympy.backend.error_label, "SymPy error");
    assert_eq!(sympy.backend.override_key, "sympy_python");
    assert_eq!(sympy.backend.override_env, "");
    assert_eq!(maxima.backend.code_label, "Maxima");
    assert_eq!(maxima.backend.error_label, "Maxima error");
    assert_eq!(maxima.backend.override_key, "maxima_path");
    assert_eq!(
        maxima.backend.override_env,
        crate::cas::maxima::MAXIMA_PATH_ENV
    );
    assert_eq!(qalculate.backend.code_label, "Qalculate");
    assert_eq!(qalculate.backend.error_label, "Qalculate! error");
    assert_eq!(qalculate.backend.override_key, "qalc_path");
    assert_eq!(
        qalculate.backend.override_env,
        crate::cas::qalculate::QALCULATE_PATH_ENV
    );
    assert_eq!(pari_gp.backend.code_label, "PARI/GP");
    assert_eq!(pari_gp.backend.error_label, "PARI/GP error");
    assert_eq!(pari_gp.backend.override_key, "gp_path");
    assert_eq!(
        pari_gp.backend.override_env,
        crate::cas::pari_gp::PARI_GP_PATH_ENV
    );
    assert_eq!(octave.backend.code_label, "Octave");
    assert_eq!(octave.backend.error_label, "GNU Octave error");
    assert_eq!(octave.backend.raw_code_label, "raw Octave code");
    assert_eq!(octave.backend.override_key, "octave_path");
    assert_eq!(octave.backend.override_env, "LOCALCAS_OCTAVE_PATH");
    assert_eq!(julia.backend.code_label, "Julia");
    assert_eq!(julia.backend.error_label, "Julia error");
    assert_eq!(julia.backend.raw_code_label, "raw Julia code");
    assert_eq!(julia.backend.override_key, "julia_path");
    assert_eq!(julia.backend.override_env, "LOCALCAS_JULIA_PATH");

    assert_eq!(
        sage.catalog.as_ref().map(|c| c.kind),
        Some(CatalogKind::Worker)
    );
    assert_eq!(
        sympy.catalog.as_ref().map(|c| c.kind),
        Some(CatalogKind::Worker)
    );
    assert_eq!(
        maxima.catalog.as_ref().map(|c| c.kind),
        Some(CatalogKind::None)
    );
    assert_eq!(
        qalculate.catalog.as_ref().map(|c| c.kind),
        Some(CatalogKind::Qalculate)
    );
    assert_eq!(
        pari_gp.catalog.as_ref().map(|c| c.kind),
        Some(CatalogKind::None)
    );
    assert_eq!(
        octave.catalog.as_ref().map(|c| c.kind),
        Some(CatalogKind::None)
    );
    assert_eq!(
        julia.catalog.as_ref().map(|c| c.kind),
        Some(CatalogKind::None)
    );
    for (manifest, adapter) in [
        (&sage, BuiltinAdapter::Sage),
        (&sympy, BuiltinAdapter::SymPy),
        (&maxima, BuiltinAdapter::Maxima),
        (&qalculate, BuiltinAdapter::Qalculate),
        (&pari_gp, BuiltinAdapter::PariGp),
    ] {
        assert_eq!(manifest.syntax.lowering, LoweringKind::BuiltinAdapter);
        assert_eq!(manifest.syntax.adapter, Some(adapter));
        assert_eq!(adapter.as_str(), manifest.backend.id);
    }

    assert!(sage.discovery.target.is_none());
    assert!(sympy.discovery.target.is_none());
    let maxima_target = maxima
        .discovery
        .target
        .as_ref()
        .expect("Maxima discovery target");
    assert_eq!(
        maxima_target.program_candidates,
        vec!["maxima", "/usr/bin/maxima"]
    );
    assert_eq!(maxima_target.version_args, vec!["--version"]);
    assert_eq!(maxima_target.version_marker.as_deref(), Some("Maxima"));
    assert_eq!(maxima_target.version_regex, None);
    assert_eq!(maxima_target.version_source, VersionSource::Both);
    assert_eq!(maxima_target.startup_error, None);
    assert_eq!(maxima_target.probe_timeout_secs, 5);
    assert_eq!(
        maxima_target.program_env.as_deref(),
        Some(crate::cas::maxima::MAXIMA_PATH_ENV)
    );
    assert_eq!(
        maxima_target.version_env.as_deref(),
        Some(crate::cas::maxima::MAXIMA_VERSION_ENV)
    );
    assert_eq!(
        maxima_target.missing_error.render(&[("failures", "x")]),
        Some(
            "no Maxima interpreter was found; install Maxima (for example the maxima package) or set an override path in Settings (Maxima executable); tried: x"
                .to_string()
        )
    );
    assert_eq!(maxima_target.command_label.as_deref(), Some("maxima"));
    assert_eq!(
        maxima_target.override_error.as_ref().expect("override_error").render(&[
            ("path", "/bad/maxima"),
            ("err", "nope"),
        ]),
        Some(
            "failed to find a valid Maxima interpreter at `/bad/maxima`: nope; install Maxima or set a valid override path in Settings (Maxima executable)"
                .to_string()
        )
    );
    let qalc_target = qalculate
        .discovery
        .target
        .as_ref()
        .expect("Qalculate! discovery target");
    assert_eq!(
        qalc_target.program_candidates,
        vec!["qalc", "/usr/bin/qalc"]
    );
    assert_eq!(qalc_target.version_args, vec!["--version"]);
    assert_eq!(qalc_target.version_marker.as_deref(), Some("Qalculate!"));
    assert_eq!(qalc_target.version_regex, None);
    assert_eq!(qalc_target.version_source, VersionSource::Both);
    assert_eq!(qalc_target.startup_error, None);
    assert_eq!(qalc_target.probe_timeout_secs, 5);
    assert_eq!(
        qalc_target.program_env.as_deref(),
        Some(crate::cas::qalculate::QALCULATE_PATH_ENV)
    );
    assert_eq!(
        qalc_target.version_env.as_deref(),
        Some(crate::cas::qalculate::QALCULATE_VERSION_ENV)
    );
    assert_eq!(
        qalc_target.missing_error.render(&[("failures", "x")]),
        Some(
            "no Qalculate! interpreter was found; install Qalculate! (for example the qalc package) or set an override path in Settings (Qalculate! executable); tried: x"
                .to_string()
        )
    );
    assert_eq!(qalc_target.command_label.as_deref(), Some("qalc"));
    assert_eq!(
        qalc_target.override_error.as_ref().expect("override_error").render(&[
            ("path", "/bad/qalc"),
            ("err", "nope"),
        ]),
        Some(
            "failed to find a Qalculate! interpreter at `/bad/qalc`: nope; install Qalculate! (for example the qalc package) or set a valid override path in Settings (Qalculate! executable)"
                .to_string()
        )
    );
    let pari_target = pari_gp
        .discovery
        .target
        .as_ref()
        .expect("PARI/GP discovery target");
    assert_eq!(pari_target.program_candidates, vec!["gp", "/usr/bin/gp"]);
    assert_eq!(pari_target.version_args, vec!["--version"]);
    assert_eq!(
        pari_target.version_marker.as_deref(),
        Some("GP/PARI CALCULATOR Version")
    );
    assert_eq!(pari_target.version_regex, None);
    assert_eq!(pari_target.version_source, VersionSource::Stderr);
    assert_eq!(pari_target.startup_error, None);
    assert_eq!(pari_target.probe_timeout_secs, 5);
    assert_eq!(
        pari_target.program_env.as_deref(),
        Some(crate::cas::pari_gp::PARI_GP_PATH_ENV)
    );
    assert_eq!(
        pari_target.version_env.as_deref(),
        Some(crate::cas::pari_gp::PARI_GP_VERSION_ENV)
    );
    assert_eq!(
        pari_target.missing_error.render(&[("failures", "x")]),
        Some(
            "failed to find a PARI/GP interpreter: no PARI/GP interpreter was found; install PARI/GP (for example the pari-gp package) or set an override path in Settings (PARI/GP executable); tried: x"
                .to_string()
        )
    );
    assert_eq!(pari_target.command_label.as_deref(), Some("gp"));
    assert_eq!(
        pari_target.override_error.as_ref().expect("override_error").render(&[
            ("path", "/bad/gp"),
            ("err", "nope"),
        ]),
        Some(
            "failed to find a PARI/GP interpreter at `/bad/gp`: nope; install PARI/GP (for example the pari-gp package) or set a valid override path in Settings (PARI/GP executable)"
                .to_string()
        )
    );
    let octave_target = octave
        .discovery
        .target
        .as_ref()
        .expect("GNU Octave discovery target");
    assert_eq!(
        octave_target.program_candidates,
        vec!["octave-cli", "/usr/bin/octave-cli"]
    );
    assert_eq!(octave_target.version_args, vec!["--version"]);
    assert_eq!(octave_target.version_marker.as_deref(), Some("GNU Octave"));
    assert_eq!(octave_target.version_regex, None);
    assert_eq!(octave_target.version_source, VersionSource::Stdout);
    assert_eq!(octave_target.startup_error, None);
    assert_eq!(octave_target.probe_timeout_secs, 5);
    assert_eq!(
        octave_target.program_env.as_deref(),
        Some("LOCALCAS_OCTAVE_PATH")
    );
    assert_eq!(
        octave_target.version_env.as_deref(),
        Some("LOCALCAS_OCTAVE_VERSION")
    );
    let octave_missing = octave_target
        .missing_error
        .render(&[("failures", "x")])
        .expect("octave missing_error renders");
    assert!(
        octave_missing.contains("failed to find a GNU Octave interpreter"),
        "{octave_missing}"
    );
    assert!(
        octave_missing.contains("GNU Octave not found — check Settings"),
        "{octave_missing}"
    );
    assert!(octave_missing.contains("tried: x"), "{octave_missing}");
    assert_eq!(octave_target.command_label.as_deref(), Some("octave-cli"));
    let octave_override = octave_target
        .override_error
        .as_ref()
        .expect("octave override_error")
        .render(&[("path", "/bad/octave-cli"), ("err", "nope")])
        .expect("octave override_error renders");
    assert!(
        octave_override.contains("failed to find a GNU Octave interpreter at `/bad/octave-cli`"),
        "{octave_override}"
    );
    assert!(
        octave_override.contains("GNU Octave not found — check Settings"),
        "{octave_override}"
    );
    assert!(octave_override.contains("nope"), "{octave_override}");
    let julia_target = julia
        .discovery
        .target
        .as_ref()
        .expect("Julia discovery target");
    assert_eq!(
        julia_target.program_candidates,
        vec!["julia", "/usr/bin/julia"]
    );
    assert_eq!(julia_target.version_args, vec!["--version"]);
    assert_eq!(julia_target.version_marker.as_deref(), Some("julia"));
    assert_eq!(julia_target.version_source, VersionSource::Stdout);
    assert_eq!(julia_target.probe_timeout_secs, 5);
    assert_eq!(
        julia_target.program_env.as_deref(),
        Some("LOCALCAS_JULIA_PATH")
    );
    assert_eq!(
        julia_target.version_env.as_deref(),
        Some("LOCALCAS_JULIA_VERSION")
    );
    assert_eq!(julia_target.command_label.as_deref(), Some("julia"));
    assert!(julia
        .discovery
        .missing_interpreter_error
        .as_ref()
        .unwrap()
        .render(&[("failures", "x")])
        .unwrap()
        .contains("Julia proxy"));

    for (manifest, literal_prefix, literal_suffix) in [
        (
            &sage,
            "failed to spawn worker with ",
            "",
        ),
        (
            &sympy,
            "failed to spawn worker with ",
            "",
        ),
        (
            &maxima,
            "failed to spawn worker with ",
            "",
        ),
        (
            &qalculate,
            "failed to start Qalculate! proxy worker: failed to spawn worker with ",
            "; install Python 3 or check the Qalculate! executable override in Settings (Qalculate! executable)",
        ),
        (
            &pari_gp,
            "failed to start PARI/GP proxy worker: could not launch worker with ",
            "; install Python 3 or check the PARI/GP executable override in Settings (PARI/GP executable)",
        ),
        (
            &octave,
            "failed to start GNU Octave proxy worker: failed to spawn worker with ",
            "; install Python 3 or check the GNU Octave executable override in Settings (GNU Octave executable)",
        ),
        (
            &julia,
            "failed to start Julia proxy worker: failed to spawn worker with ",
            "; install Python 3 or check the Julia executable override in Settings (Julia executable)",
        ),
    ] {
        let spawn_error = manifest
            .worker
            .spawn_error
            .as_ref()
            .unwrap_or_else(|| panic!("{} manifest needs spawn_error", manifest.backend.id));
        let rendered = spawn_error
            .render(&[("program", "python3"), ("err", "boom")])
            .expect("spawn_error template renders");
        let expected = format!("{literal_prefix}python3: boom{literal_suffix}");
        assert_eq!(rendered, expected, "{} spawn_error", manifest.backend.id);
    }
}

#[test]
fn builtin_manifests_are_canonical_syntax_examples_for_lowering() {
    let sage = ManifestLowering::new(load_manifest(SAGE_MANIFEST_TOML).expect("sage"));
    assert_eq!(sage.backend_id(), Some(BackendId::Sage));
    let expr = sage.lower("  x^2 + 1  ").expect("sage expression");
    assert_eq!(expr.input, "x^2 + 1");
    assert_eq!(expr.display, "x**2+1");
    assert_eq!(expr.code, "x**2+1");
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
        "((2)*exp(i*(pi/3)))"
    );
    assert_eq!(
        qalculate.lower("rect(2, pi/3)").expect("rect").code,
        "((2)*cos(pi/3)+i*(2)*sin(pi/3))"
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
fn octave_manifest_capabilities_catalog_descriptor_and_discovery_drift() {
    let manifest = load_manifest(OCTAVE_MANIFEST_TOML).expect("octave manifest");
    let id = BackendId::custom("octave").expect("octave id");
    assert_eq!(manifest.schema_version, SCHEMA_VERSION);
    assert_eq!(manifest.backend_id(), Some(id));
    assert!(!id.is_builtin());
    assert!(!BackendId::ALL.contains(&id));
    assert_eq!(BackendId::ALL.len(), 5);
    assert_eq!(manifest.backend.id, "octave");
    assert_eq!(manifest.backend.display_name, "GNU Octave");
    assert_eq!(manifest.backend.code_label, "Octave");
    assert_eq!(manifest.backend.error_label, "GNU Octave error");
    assert_eq!(manifest.backend.raw_code_label, "raw Octave code");
    assert_eq!(manifest.backend.thread_prefix, "octave");
    assert_eq!(manifest.backend.override_key, "octave_path");
    assert_eq!(manifest.backend.override_env, "LOCALCAS_OCTAVE_PATH");
    assert_eq!(
        manifest.catalog.as_ref().map(|catalog| catalog.kind),
        Some(CatalogKind::None)
    );
    assert_eq!(manifest.syntax.lowering, LoweringKind::Manifest);
    assert_eq!(manifest.syntax.adapter, None);
    assert_eq!(manifest.syntax.raw_prefix, "octave:");

    for feature in [
        BackendFeature::NumericEvaluation,
        BackendFeature::Matrices,
        BackendFeature::Vectors,
        BackendFeature::Complex,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
    ] {
        assert!(
            manifest.capabilities.supports(feature),
            "GNU Octave manifest must support {feature:?}"
        );
    }
    for feature in [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Calculus,
        BackendFeature::Solve,
        BackendFeature::Odes,
        BackendFeature::Pdes,
        BackendFeature::Combinatorics,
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
            !manifest.capabilities.supports(feature),
            "GNU Octave manifest must not support {feature:?}"
        );
    }
    assert_eq!(
        manifest.capabilities.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    assert_eq!(
        manifest.capabilities.to_backend_capabilities(id),
        BackendCapabilities {
            backend: id,
            symbolic_evaluation: false,
            numeric_evaluation: true,
            exact_rationals: false,
            calculus: false,
            matrices: true,
            solve: false,
            odes: false,
            pdes: false,
            vectors: true,
            complex: true,
            combinatorics: false,
            distributions: false,
            statistics: false,
            transforms: false,
            units_conversions: false,
            physical_constants: false,
            plots: false,
            raw_code: false,
            session_assignments: true,
            replay: true,
            advanced_helpers: false,
            cancellation_strategy: CancellationStrategy::KillAndReplay,
        }
    );
    let descriptor = manifest.descriptor().expect("octave descriptor");
    assert_eq!(descriptor.id, id);
    assert_eq!(descriptor.display_name, "GNU Octave");
    assert!(manifest.descriptor_matches(&descriptor));
    assert!(manifest.capabilities.matches(&descriptor.capabilities));

    assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
    assert_eq!(manifest.discovery.candidates.len(), 3);
    let target = manifest
        .discovery
        .target
        .as_ref()
        .expect("octave discovery target");
    assert_eq!(
        target.program_candidates,
        vec!["octave-cli", "/usr/bin/octave-cli"]
    );
    assert_eq!(target.version_args, vec!["--version"]);
    assert_eq!(target.version_marker.as_deref(), Some("GNU Octave"));
    assert_eq!(target.version_regex, None);
    assert_eq!(target.version_source, VersionSource::Stdout);
    assert_eq!(target.probe_timeout_secs, 5);
    assert_eq!(target.program_env.as_deref(), Some("LOCALCAS_OCTAVE_PATH"));
    assert_eq!(
        target.version_env.as_deref(),
        Some("LOCALCAS_OCTAVE_VERSION")
    );
    assert_eq!(target.command_label.as_deref(), Some("octave-cli"));
    assert_eq!(manifest.worker.protocol, WorkerProtocol::JsonLines);
    assert_eq!(manifest.worker.startup_timeout_secs, 60);
    assert!(manifest.worker.args.is_empty());
    assert_eq!(
        manifest.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/octave_worker.py".to_string())
    );
    assert!(builtin_worker_script("src/cas/worker/octave_worker.py").is_some());
    let script_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/cas/worker/octave_worker.py");
    assert!(script_path.is_file(), "{}", script_path.display());
}

#[test]
fn octave_manifest_lowers_numeric_arithmetic_assignments_constants_and_functions() {
    let manifest = load_manifest(OCTAVE_MANIFEST_TOML).expect("octave manifest");
    let lowering = ManifestLowering::new(manifest);
    assert_eq!(
        lowering.backend_id(),
        Some(BackendId::custom("octave").expect("octave id"))
    );

    for (input, expected) in [
        ("1 + 2*3", "1+2*3"),
        ("(1 + 2)*3", "(1+2)*3"),
        ("1 - (2 - 3)", "1-(2-3)"),
        ("2^3", "2^3"),
        ("-2 + 5", "-2+5"),
        ("1.50", "1.50"),
        ("3/4", "3/4"),
        ("2x + 1", "2*x+1"),
        ("pi", "pi"),
        ("e", "exp(1)"),
        ("i", "1i"),
        ("I", "1i"),
        ("i^2", "1i^2"),
        ("inf", "Inf"),
        ("oo", "Inf"),
        ("infinity", "Inf"),
        ("sin(x)", "sin(x)"),
        ("cos(x)", "cos(x)"),
        ("tan(x)", "tan(x)"),
        ("cot(x)", "cot(x)"),
        ("sec(x)", "sec(x)"),
        ("csc(x)", "csc(x)"),
        ("asin(x)", "asin(x)"),
        ("arcsin(x)", "asin(x)"),
        ("acos(x)", "acos(x)"),
        ("arccos(x)", "acos(x)"),
        ("atan(x)", "atan(x)"),
        ("arctan(x)", "atan(x)"),
        ("sinh(x)", "sinh(x)"),
        ("cosh(x)", "cosh(x)"),
        ("tanh(x)", "tanh(x)"),
        ("asinh(1)", "asinh(1)"),
        ("acosh(2)", "acosh(2)"),
        ("atanh(1/2)", "atanh(1/2)"),
        ("ln(x)", "log(x)"),
        ("log(x)", "log(x)"),
        ("exp(x)", "exp(x)"),
        ("sqrt(x)", "sqrt(x)"),
        ("abs(x)", "abs(x)"),
        ("round(2.5)", "round(2.5)"),
        ("floor(2.5)", "floor(2.5)"),
        ("ceil(2.5)", "ceil(2.5)"),
        ("sign(-2)", "sign(-2)"),
        ("sgn(-2)", "sign(-2)"),
        ("erf(1)", "erf(1)"),
        ("gamma(x)", "gamma(x)"),
    ] {
        let lowered = lowering
            .lower(input)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        assert_eq!(lowered.code, expected, "{input}");
        assert_eq!(lowered.display, expected, "{input} display");
        assert_eq!(lowered.kind, CalculationKind::Expression, "{input}");
        assert!(lowered.latex.is_some(), "{input} latex");
    }

    let assignment = lowering.lower("x = 4").expect("assignment");
    assert_eq!(assignment.input, "x = 4");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );
    let dependent = lowering.lower("y = x + 1").expect("dependent assignment");
    assert_eq!(dependent.display, "y = x+1");
    assert_eq!(dependent.code, "x+1");
    assert_eq!(
        dependent.kind,
        CalculationKind::Assignment { name: "y".into() }
    );

    // Unary log/ln reject the binary form instead of mis-lowering it.
    for input in ["log(x, 2)", "ln(x, 2)"] {
        let binary_log = lowering
            .lower(input)
            .expect_err("binary log/ln must be rejected");
        assert!(
            binary_log[0]
                .message
                .contains("backend manifest error for GNU Octave"),
            "{input}: {binary_log:?}"
        );
        assert!(
            binary_log[0].message.contains("expects 1 argument(s)"),
            "{input}: {binary_log:?}"
        );
        assert!(binary_log[0].message.contains("GNU Octave"), "{input}");
        assert!(binary_log[0].message.contains("SageMath"), "{input}");
        assert!(binary_log[0].message.contains("Settings"), "{input}");
    }
}

#[test]
fn octave_manifest_lowers_vectors_matrices_complex_and_linear_algebra() {
    let lowering = ManifestLowering::new(load_manifest(OCTAVE_MANIFEST_TOML).expect("octave"));

    for (input, expected) in [
        ("[1, 2, 3]", "transpose([1, 2, 3])"),
        ("[x, y]", "transpose([x, y])"),
        ("[[1, 2], [3, 4]]", "[1, 2; 3, 4]"),
        ("[1, 2; 3, 4]", "[1, 2; 3, 4]"),
        ("[1; 2; 3]", "[1; 2; 3]"),
        ("conjugate(3 + 4i)", "conj(3+4*1i)"),
        ("conj(2 + i)", "conj(2+1i)"),
        ("real_part(3 + 4i)", "real(3+4*1i)"),
        ("re(3 + 4i)", "real(3+4*1i)"),
        ("imag_part(3 + 4i)", "imag(3+4*1i)"),
        ("im(3 + 4i)", "imag(3+4*1i)"),
        ("arg(1 + i)", "arg(1+1i)"),
        ("polar(2, pi/3)", "((2)*exp(1i*(pi/3)))"),
        ("rect(2, pi/3)", "((2)*cos(pi/3)+1i*(2)*sin(pi/3))"),
        // Compound templates are parenthesized so they compose as atoms.
        ("1/polar(2, pi/3)", "1/((2)*exp(1i*(pi/3)))"),
        ("polar(2, pi/3)^2", "((2)*exp(1i*(pi/3)))^2"),
        ("1/rect(2, pi/3)", "1/((2)*cos(pi/3)+1i*(2)*sin(pi/3))"),
        ("rect(2, pi/3)^2", "((2)*cos(pi/3)+1i*(2)*sin(pi/3))^2"),
        // Compound operands keep their own grouping in the templates.
        ("polar(1 + 2, pi/3)", "((1+2)*exp(1i*(pi/3)))"),
        ("rect(1 + 1, 0)", "((1+1)*cos(0)+1i*(1+1)*sin(0))"),
        ("polar(2, pi/6 + pi/6)", "((2)*exp(1i*(pi/6+pi/6)))"),
        (
            "rect(2, pi/6 + pi/6)",
            "((2)*cos(pi/6+pi/6)+1i*(2)*sin(pi/6+pi/6))",
        ),
        ("det([[1, 2], [3, 4]])", "det([1, 2; 3, 4])"),
        ("transpose([[1, 2], [3, 4]])", "transpose([1, 2; 3, 4])"),
        ("inverse([[1, 2], [3, 4]])", "inv([1, 2; 3, 4])"),
        ("rank([[1, 2], [3, 4]])", "rank([1, 2; 3, 4])"),
        ("trace([[1, 2], [3, 4]])", "trace([1, 2; 3, 4])"),
        ("rref([[1, 2], [3, 4]])", "rref([1, 2; 3, 4])"),
        ("eigenvalues([[1, 2], [3, 4]])", "eig([1, 2; 3, 4])"),
        (
            "dot([1, 2, 3], [4, 5, 6])",
            "dot(transpose([1, 2, 3]), transpose([4, 5, 6]))",
        ),
        (
            "cross([1, 2, 3], [4, 5, 6])",
            "cross(transpose([1, 2, 3]), transpose([4, 5, 6]))",
        ),
        (
            "[1, 2, 3] × [4, 5, 6]",
            "cross(transpose([1, 2, 3]), transpose([4, 5, 6]))",
        ),
        ("norm([3, 4])", "norm(transpose([3, 4]))"),
    ] {
        let lowered = lowering
            .lower(input)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        assert_eq!(lowered.code, expected, "{input}");
        assert_eq!(lowered.kind, CalculationKind::Expression, "{input}");
    }
}

#[test]
fn octave_manifest_rejects_unsupported_constructs_with_friendly_diagnostics() {
    let lowering = ManifestLowering::new(load_manifest(OCTAVE_MANIFEST_TOML).expect("octave"));

    for (input, expected_label) in [
        ("phi = const", "symbolic evaluation"),
        ("int x dx", "calculus"),
        ("int 0..1 x dx", "calculus"),
        ("d/dx sin(x)", "calculus"),
        ("lim x->0 sin(x)/x", "calculus"),
        ("sum 1/n^2, n=1..2", "calculus"),
        ("prod 1/n, n=1..2", "calculus"),
        ("taylor(exp(x), x=0, 3)", "calculus"),
        ("nint(sin(x), x=0..pi)", "calculus"),
        ("find_root(x^2 - 2, x=0..2)", "solving equations"),
        ("nsolve(cos(x) = x, x=0.7)", "solving equations"),
        ("solve(x^2 = 4, x)", "solving equations"),
        ("solve([x+y=3, x-y=1], [x,y])", "solving equations"),
        ("y' == k*y", "ODE solving"),
        ("u_t + c*u_x == 0", "PDE solving"),
        ("5 m", "units and conversions"),
        ("5 m to ft", "units and conversions"),
        ("unit(m)", "units and conversions"),
        ("#c", "physical constants catalog"),
        ("octave: 1 + 1", "raw backend code"),
        ("plot(sin(x), x=-5..5)", "plots"),
        ("plot x^2 0 2", "plots"),
        ("5!", "combinatorics"),
        ("factorial(5)", "combinatorics"),
        ("steps(int x dx)", "advanced Sage-only helpers"),
    ] {
        let errors = lowering
            .lower(input)
            .expect_err(&format!("{input} must be rejected"));
        let message = &errors[0].message;
        assert!(
            message.contains("unsupported by GNU Octave backend"),
            "{input}: {message}"
        );
        assert!(
            message.contains(expected_label),
            "{input}: expected `{expected_label}` in {message}"
        );
        assert!(
            message.contains("SageMath") && message.contains("Settings"),
            "{input}: missing remediation in {message}"
        );
        assert!(
            errors[0].span.end > errors[0].span.start,
            "{input}: empty span"
        );
    }

    for (input, function) in [
        ("eigenvectors([[1, 2], [3, 4]])", "eigenvectors"),
        ("charpoly([[1, 2], [3, 4]])", "charpoly"),
        ("approx(pi, 8)", "approx"),
        ("simplify(x + 1)", "simplify"),
        ("factor(x^2 - 1)", "factor"),
        ("expand((x + 1)^2)", "expand"),
        ("foo(x)", "foo"),
    ] {
        let errors = lowering
            .lower(input)
            .expect_err(&format!("{input} must be rejected"));
        let message = &errors[0].message;
        assert!(
            message.contains("unsupported by GNU Octave backend"),
            "{input}: {message}"
        );
        assert!(
            message.contains(&format!("function `{function}` is not mapped")),
            "{input}: {message}"
        );
        assert!(
            message.contains("SageMath") && message.contains("Settings"),
            "{input}: missing remediation in {message}"
        );
    }

    let wrong_prefix = lowering
        .lower("sage: 1 + 1")
        .expect_err("Sage prefix must be rejected");
    let message = &wrong_prefix[0].message;
    assert!(message.contains("GNU Octave backend"), "{message}");
    assert!(message.contains("raw_prefix `octave:`"), "{message}");
    assert!(message.contains("SageMath"), "{message}");
    assert!(message.contains("Settings"), "{message}");
}

#[test]
fn octave_manifest_capability_mismatch_diagnostics_and_classifier_agree() {
    let base = OCTAVE_MANIFEST_TOML;
    let octave_id = BackendId::custom("octave").expect("octave id");
    let octave_caps = load_manifest(base)
        .expect("octave manifest")
        .capabilities
        .to_backend_capabilities(octave_id);

    for input in [
        "1 + 2*3",
        "3/4",
        "1.5",
        "x = 4",
        "pi",
        "sin(pi/2)",
        "round(2.5)",
        "erf(1)",
        "asinh(1)",
        "2x + 1",
        "[1, 2, 3]",
        "[[1, 2], [3, 4]]",
        "i^2",
        "conjugate(3 + 4i)",
        "polar(2, pi/3)",
        "rect(2, pi/3)",
        "det([[1, 2], [3, 4]])",
        "inverse([[1, 2], [3, 4]])",
        "eigenvalues([[1, 2], [3, 4]])",
        "dot([1, 2, 3], [4, 5, 6])",
        "norm([3, 4])",
    ] {
        let required = crate::cas::required_features_for_capabilities(input, &octave_caps)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        let missing = crate::cas::missing_features(&octave_caps, &required);
        assert!(
            missing.is_empty(),
            "{input}: GNU Octave capabilities reject supported input {missing:?} ({required:?})"
        );
    }

    for (input, expected) in [
        ("int x dx", BackendFeature::Calculus),
        ("solve(x^2 = 4, x)", BackendFeature::Solve),
        ("y' == k*y", BackendFeature::Odes),
        ("u_t + c*u_x == 0", BackendFeature::Pdes),
        ("5 m", BackendFeature::UnitsConversions),
        ("#c", BackendFeature::PhysicalConstants),
        ("plot x^2 0 2", BackendFeature::Plots),
        ("sage: 1 + 1", BackendFeature::RawCode),
        ("phi = const", BackendFeature::SymbolicEvaluation),
        ("5!", BackendFeature::Combinatorics),
    ] {
        let required = crate::cas::required_features_for_capabilities(input, &octave_caps)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        let missing = crate::cas::missing_features(&octave_caps, &required);
        assert!(
            missing.contains(&expected),
            "{input}: expected missing {expected:?} in {missing:?} ({required:?})"
        );
        let message = octave_caps.unsupported_message_with_backend_name(expected, "GNU Octave");
        assert!(message.contains("GNU Octave"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }

    for (needle, replacement, input, expected_label) in [
        (
            "matrices = true",
            "matrices = false",
            "[[1, 2], [3, 4]]",
            "matrices",
        ),
        ("vectors = true", "vectors = false", "[1, 2, 3]", "vectors"),
        (
            "complex = true",
            "complex = false",
            "i^2",
            "complex numbers",
        ),
        (
            "session_assignments = true",
            "session_assignments = false",
            "x = 4",
            "session assignments",
        ),
        (
            "numeric_evaluation = true",
            "numeric_evaluation = false",
            "1 + 1",
            "symbolic evaluation",
        ),
    ] {
        let source = base.replace(needle, replacement);
        assert_ne!(source, base, "missing fixture line {needle}");
        let manifest = load_manifest(&source).expect("modified octave manifest validates");
        let errors = ManifestLowering::new(manifest)
            .lower(input)
            .expect_err("capability mismatch must reject");
        assert!(
            errors[0].message.contains("GNU Octave backend"),
            "{input}: {}",
            errors[0].message
        );
        assert!(
            errors[0].message.contains(expected_label),
            "{input}: expected {expected_label} in {}",
            errors[0].message
        );
        assert!(errors[0].message.contains("SageMath"));
        assert!(errors[0].message.contains("Settings"));
    }
}

#[test]
fn julia_manifest_capabilities_catalog_descriptor_and_discovery_drift() {
    let manifest = load_manifest(JULIA_MANIFEST_TOML).expect("julia manifest");
    let id = BackendId::custom("julia").expect("julia id");
    assert_eq!(manifest.schema_version, SCHEMA_VERSION);
    assert_eq!(manifest.backend_id(), Some(id));
    assert!(!id.is_builtin());
    assert!(!BackendId::ALL.contains(&id));
    assert_eq!(BackendId::ALL.len(), 5);
    assert_eq!(manifest.backend.id, "julia");
    assert_eq!(manifest.backend.display_name, "Julia");
    assert_eq!(manifest.backend.code_label, "Julia");
    assert_eq!(manifest.backend.error_label, "Julia error");
    assert_eq!(manifest.backend.raw_code_label, "raw Julia code");
    assert_eq!(manifest.backend.thread_prefix, "julia");
    assert_eq!(manifest.backend.override_key, "julia_path");
    assert_eq!(manifest.backend.override_env, "LOCALCAS_JULIA_PATH");
    assert_eq!(
        manifest.catalog.as_ref().map(|catalog| catalog.kind),
        Some(CatalogKind::None)
    );
    assert_eq!(manifest.syntax.lowering, LoweringKind::Manifest);
    assert_eq!(manifest.syntax.adapter, None);
    assert_eq!(manifest.syntax.raw_prefix, "julia:");
    assert_eq!(manifest.syntax.exact_divide_operator, "//");
    assert_eq!(manifest.syntax.equation_operator, "==");
    assert_eq!(
        manifest.syntax.assignment_template.as_str(),
        "{name} = {value}"
    );
    assert_eq!(manifest.syntax.constant_template.as_str(), "const({name})");
    assert_eq!(
        manifest
            .syntax
            .vector_template
            .as_ref()
            .map(Template::as_str),
        Some("[{args}]")
    );
    assert_eq!(
        manifest
            .syntax
            .matrix_template
            .as_ref()
            .map(Template::as_str),
        Some("[{rows}]")
    );
    assert_eq!(
        manifest
            .syntax
            .matrix_column_template
            .as_ref()
            .map(Template::as_str),
        Some("[{rows};;]")
    );
    assert_eq!(
        manifest
            .syntax
            .matrix_row_template
            .as_ref()
            .map(Template::as_str),
        Some("{cells}")
    );
    assert_eq!(manifest.syntax.matrix_row_separator, "; ");
    assert_eq!(manifest.syntax.matrix_cell_separator, " ");
    assert_eq!(
        manifest.syntax.factorial_template.as_str(),
        "factorial(big({expr}))"
    );
    assert!(manifest.syntax.units.is_empty());
    assert!(manifest.syntax.unit_aliases.is_empty());

    for feature in [
        BackendFeature::NumericEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Matrices,
        BackendFeature::Vectors,
        BackendFeature::Complex,
        BackendFeature::Combinatorics,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
    ] {
        assert!(
            manifest.capabilities.supports(feature),
            "Julia manifest must support {feature:?}"
        );
    }
    for feature in [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::Calculus,
        BackendFeature::Solve,
        BackendFeature::Odes,
        BackendFeature::Pdes,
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
            !manifest.capabilities.supports(feature),
            "Julia manifest must not support {feature:?}"
        );
    }
    assert_eq!(
        manifest.capabilities.cancellation_strategy,
        CancellationStrategy::KillAndReplay
    );
    assert_eq!(
        manifest.capabilities.to_backend_capabilities(id),
        BackendCapabilities {
            backend: id,
            symbolic_evaluation: false,
            numeric_evaluation: true,
            exact_rationals: true,
            calculus: false,
            matrices: true,
            solve: false,
            odes: false,
            pdes: false,
            vectors: true,
            complex: true,
            combinatorics: true,
            distributions: false,
            statistics: false,
            transforms: false,
            units_conversions: false,
            physical_constants: false,
            plots: false,
            raw_code: false,
            session_assignments: true,
            replay: true,
            advanced_helpers: false,
            cancellation_strategy: CancellationStrategy::KillAndReplay,
        }
    );
    let descriptor = manifest.descriptor().expect("julia descriptor");
    assert_eq!(descriptor.id, id);
    assert_eq!(descriptor.display_name, "Julia");
    assert!(manifest.descriptor_matches(&descriptor));
    assert!(manifest.capabilities.matches(&descriptor.capabilities));

    assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
    assert_eq!(manifest.discovery.candidates.len(), 3);
    assert_eq!(
        manifest.discovery.candidates,
        vec![
            ManifestCandidate {
                program: "python3".to_string(),
                args: Vec::new(),
            },
            ManifestCandidate {
                program: "python".to_string(),
                args: Vec::new(),
            },
            ManifestCandidate {
                program: "/usr/bin/python".to_string(),
                args: Vec::new(),
            },
        ]
    );
    let target = manifest
        .discovery
        .target
        .as_ref()
        .expect("julia discovery target");
    assert_eq!(target.program_candidates, vec!["julia", "/usr/bin/julia"]);
    assert_eq!(target.version_args, vec!["--version"]);
    assert_eq!(target.version_marker.as_deref(), Some("julia"));
    assert_eq!(target.version_regex, None);
    assert_eq!(target.version_source, VersionSource::Stdout);
    assert_eq!(target.probe_timeout_secs, 5);
    assert_eq!(target.program_env.as_deref(), Some("LOCALCAS_JULIA_PATH"));
    assert_eq!(
        target.version_env.as_deref(),
        Some("LOCALCAS_JULIA_VERSION")
    );
    assert_eq!(target.command_label.as_deref(), Some("julia"));
    let missing = target
        .missing_error
        .render(&[("failures", "julia: missing")])
        .expect("julia missing_error renders");
    assert!(
        missing.contains("failed to find a Julia interpreter"),
        "{missing}"
    );
    assert!(
        missing.contains("Julia not found — check Settings (Julia executable)"),
        "{missing}"
    );
    assert!(missing.contains("juliaup"), "{missing}");
    assert!(missing.contains("tried: julia: missing"), "{missing}");
    let override_error = target
        .override_error
        .as_ref()
        .expect("julia override_error")
        .render(&[("path", "/bad/julia"), ("err", "nope")])
        .expect("julia override_error renders");
    assert!(
        override_error.contains("failed to find a Julia interpreter at `/bad/julia`"),
        "{override_error}"
    );
    assert!(
        override_error.contains("Julia not found — check Settings (Julia executable)"),
        "{override_error}"
    );
    assert!(override_error.contains("nope"), "{override_error}");
    let probe_missing = manifest
        .discovery
        .missing_interpreter_error
        .as_ref()
        .expect("julia probe missing error")
        .render(&[("failures", "python3: missing")])
        .expect("julia probe missing error renders");
    assert!(
        probe_missing.contains("no Python 3 interpreter able to launch the Julia proxy was found"),
        "{probe_missing}"
    );
    assert_eq!(manifest.worker.protocol, WorkerProtocol::JsonLines);
    assert_eq!(manifest.worker.startup_timeout_secs, 60);
    assert_eq!(manifest.worker.startup_timeout_secs, HANDSHAKE_TIMEOUT_SECS);
    assert!(manifest.worker.args.is_empty());
    assert_eq!(
        manifest.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/julia_worker.py".to_string())
    );
    assert!(builtin_worker_script("src/cas/worker/julia_worker.py").is_some());
    let script_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/cas/worker/julia_worker.py");
    assert!(script_path.is_file(), "{}", script_path.display());
    assert_eq!(
        builtin_worker_script("src/cas/worker/julia_worker.py").expect("julia script"),
        std::fs::read_to_string(&script_path).expect("read julia script")
    );
    let spawn_error = manifest
        .worker
        .spawn_error
        .as_ref()
        .expect("julia spawn_error")
        .render(&[("program", "python3"), ("err", "boom")])
        .expect("julia spawn_error renders");
    assert_eq!(
        spawn_error,
        "failed to start Julia proxy worker: failed to spawn worker with python3: boom; install Python 3 or check the Julia executable override in Settings (Julia executable)"
    );
}

#[test]
fn julia_manifest_lowers_numeric_exact_arithmetic_assignments_constants_and_functions() {
    let manifest = load_manifest(JULIA_MANIFEST_TOML).expect("julia manifest");
    let lowering = ManifestLowering::new(manifest);
    assert_eq!(
        lowering.backend_id(),
        Some(BackendId::custom("julia").expect("julia id"))
    );

    for (input, expected) in [
        ("1 + 2*3", "1+2*3"),
        ("(1 + 2)*3", "(1+2)*3"),
        ("1 - (2 - 3)", "1-(2-3)"),
        ("2^3", "2^3"),
        ("-2 + 5", "-2+5"),
        ("1.50", "1.50"),
        ("1/3", "1//3"),
        ("2/3", "2//3"),
        ("7/2", "7//2"),
        ("1/2 + 1/3", "1//2+1//3"),
        ("(1/2)/3", "1//2//3"),
        ("3/(1/2)", "3//(1//2)"),
        ("(1 + 2)/3", "(1+2)//3"),
        ("1/2^2", "1//2^2"),
        ("2^3/2", "2^3//2"),
        ("1.5/2", "1.5/2"),
        ("1/2.0", "1/2.0"),
        ("1.5/2.5", "1.5/2.5"),
        ("x/2", "x/2"),
        ("2/x", "2/x"),
        ("sin(1)/2", "sin(1)/2"),
        ("pi/2", "pi/2"),
        ("2x + 1", "2*x+1"),
        ("pi", "pi"),
        ("e", "exp(1)"),
        ("i", "im"),
        ("I", "im"),
        ("i^2", "im^2"),
        ("inf", "Inf"),
        ("oo", "Inf"),
        ("infinity", "Inf"),
        ("sin(x)", "sin(x)"),
        ("cos(x)", "cos(x)"),
        ("tan(x)", "tan(x)"),
        ("cot(x)", "cot(x)"),
        ("sec(x)", "sec(x)"),
        ("csc(x)", "csc(x)"),
        ("asin(x)", "asin(x)"),
        ("arcsin(x)", "asin(x)"),
        ("acos(x)", "acos(x)"),
        ("arccos(x)", "acos(x)"),
        ("atan(x)", "atan(x)"),
        ("arctan(x)", "atan(x)"),
        ("sinh(x)", "sinh(x)"),
        ("cosh(x)", "cosh(x)"),
        ("tanh(x)", "tanh(x)"),
        ("asinh(1)", "asinh(1)"),
        ("acosh(2)", "acosh(2)"),
        ("atanh(1/2)", "atanh(1//2)"),
        ("ln(x)", "log(x)"),
        ("log(x)", "log(x)"),
        ("exp(x)", "exp(x)"),
        ("sqrt(x)", "sqrt(x)"),
        ("abs(x)", "abs(x)"),
        ("round(2.5)", "round(2.5)"),
        ("floor(2.5)", "floor(2.5)"),
        ("ceil(2.5)", "ceil(2.5)"),
        ("sign(-2)", "sign(-2)"),
        ("sgn(-2)", "sign(-2)"),
        ("factorial(5)", "factorial(big(5))"),
        ("5!", "factorial(big(5))"),
        ("binom(5, 2)", "binomial(big(5), 2)"),
        ("choose(5, 2)", "binomial(big(5), 2)"),
    ] {
        let lowered = lowering
            .lower(input)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        assert_eq!(lowered.code, expected, "{input}");
        assert_eq!(lowered.display, expected, "{input} display");
        assert_eq!(lowered.kind, CalculationKind::Expression, "{input}");
        assert!(lowered.latex.is_some(), "{input} latex");
    }

    let assignment = lowering.lower("x = 4").expect("assignment");
    assert_eq!(assignment.input, "x = 4");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );
    let dependent = lowering.lower("y = x/2").expect("dependent assignment");
    assert_eq!(dependent.display, "y = x/2");
    assert_eq!(dependent.code, "x/2");
    assert_eq!(
        dependent.kind,
        CalculationKind::Assignment { name: "y".into() }
    );
    let exact_assignment = lowering.lower("r = 1/3").expect("exact assignment");
    assert_eq!(exact_assignment.display, "r = 1//3");
    assert_eq!(exact_assignment.code, "1//3");

    // Unary log/ln reject the binary form instead of reversing Julia's
    // `log(base, x)` argument order.
    for input in ["log(x, 2)", "ln(x, 2)"] {
        let binary_log = lowering
            .lower(input)
            .expect_err("binary log/ln must be rejected");
        assert!(
            binary_log[0]
                .message
                .contains("backend manifest error for Julia"),
            "{input}: {binary_log:?}"
        );
        assert!(
            binary_log[0].message.contains("expects 1 argument(s)"),
            "{input}: {binary_log:?}"
        );
        assert!(binary_log[0].message.contains("Julia"), "{input}");
        assert!(binary_log[0].message.contains("SageMath"), "{input}");
        assert!(binary_log[0].message.contains("Settings"), "{input}");
    }
}

#[test]
fn julia_manifest_lowers_vectors_matrices_complex_and_linear_algebra() {
    let lowering = ManifestLowering::new(load_manifest(JULIA_MANIFEST_TOML).expect("julia"));

    for (input, expected) in [
        ("[1, 2, 3]", "[1, 2, 3]"),
        ("[x, y]", "[x, y]"),
        ("[[1, 2], [3, 4]]", "[1 2; 3 4]"),
        ("[1, 2; 3, 4]", "[1 2; 3 4]"),
        ("[1, 2; 3, -4]", "[1 2; 3 -4]"),
        ("[1/2, 2; 3, 4]", "[1//2 2; 3 4]"),
        ("[1; 2; 3]", "[1; 2; 3;;]"),
        ("[[1]]", "[1;;]"),
        ("det([[1]])", "det([1;;])"),
        ("inverse([[1]])", "inv([1;;])"),
        ("transpose([1; 2; 3])", "transpose([1; 2; 3;;])"),
        ("conjugate(3 + 4i)", "conj(3+4*im)"),
        ("conj(2 + i)", "conj(2+im)"),
        ("real_part(3 + 4i)", "real(3+4*im)"),
        ("re(3 + 4i)", "real(3+4*im)"),
        ("imag_part(3 + 4i)", "imag(3+4*im)"),
        ("im(3 + 4i)", "imag(3+4*im)"),
        ("arg(1 + i)", "angle(1+im)"),
        ("polar(2, pi/3)", "((2)*exp(im*(pi/3)))"),
        ("rect(2, pi/3)", "((2)*cos(pi/3)+im*(2)*sin(pi/3))"),
        ("1/polar(2, pi/3)", "1/((2)*exp(im*(pi/3)))"),
        ("polar(2, pi/3)^2", "((2)*exp(im*(pi/3)))^2"),
        ("1/rect(2, pi/3)", "1/((2)*cos(pi/3)+im*(2)*sin(pi/3))"),
        ("rect(2, pi/3)^2", "((2)*cos(pi/3)+im*(2)*sin(pi/3))^2"),
        ("polar(1 + 2, pi/3)", "((1+2)*exp(im*(pi/3)))"),
        ("rect(1 + 1, 0)", "((1+1)*cos(0)+im*(1+1)*sin(0))"),
        ("polar(2, pi/6 + pi/6)", "((2)*exp(im*(pi/6+pi/6)))"),
        (
            "rect(2, pi/6 + pi/6)",
            "((2)*cos(pi/6+pi/6)+im*(2)*sin(pi/6+pi/6))",
        ),
        ("det([[1, 2], [3, 4]])", "det([1 2; 3 4])"),
        ("transpose([[1, 2], [3, 4]])", "transpose([1 2; 3 4])"),
        ("inverse([[1, 2], [3, 4]])", "inv([1 2; 3 4])"),
        ("rank([[1, 2], [3, 4]])", "rank([1 2; 3 4])"),
        ("trace([[1, 2], [3, 4]])", "tr([1 2; 3 4])"),
        ("eigenvalues([[1, 2], [3, 4]])", "eigvals([1 2; 3 4])"),
        ("dot([1, 2, 3], [4, 5, 6])", "dot([1, 2, 3], [4, 5, 6])"),
        ("cross([1, 2, 3], [4, 5, 6])", "cross([1, 2, 3], [4, 5, 6])"),
        ("[1, 2, 3] × [4, 5, 6]", "cross([1, 2, 3], [4, 5, 6])"),
        ("norm([3, 4])", "norm([3, 4])"),
    ] {
        let lowered = lowering
            .lower(input)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        assert_eq!(lowered.code, expected, "{input}");
        assert_eq!(lowered.kind, CalculationKind::Expression, "{input}");
    }
}

#[test]
fn julia_manifest_rejects_unsupported_constructs_with_friendly_diagnostics() {
    let lowering = ManifestLowering::new(load_manifest(JULIA_MANIFEST_TOML).expect("julia"));

    for (input, expected_label) in [
        ("phi = const", "symbolic evaluation"),
        ("int x dx", "calculus"),
        ("int 0..1 x dx", "calculus"),
        ("d/dx sin(x)", "calculus"),
        ("lim x->0 sin(x)/x", "calculus"),
        ("sum 1/n^2, n=1..2", "calculus"),
        ("prod 1/n, n=1..2", "calculus"),
        ("taylor(exp(x), x=0, 3)", "calculus"),
        ("nint(sin(x), x=0..pi)", "calculus"),
        ("find_root(x^2 - 2, x=0..2)", "solving equations"),
        ("nsolve(cos(x) = x, x=0.7)", "solving equations"),
        ("solve(x^2 = 4, x)", "solving equations"),
        ("solve([x+y=3, x-y=1], [x,y])", "solving equations"),
        ("y' == k*y", "ODE solving"),
        ("u_t + c*u_x == 0", "PDE solving"),
        ("normal(0, 1, x)", "probability distributions"),
        ("mean([1, 2])", "statistics"),
        ("laplace(1, t, s)", "integral transforms"),
        ("5 m", "units and conversions"),
        ("5 m to ft", "units and conversions"),
        ("unit(m)", "units and conversions"),
        ("#c", "physical constants catalog"),
        ("julia: 1 + 1", "raw backend code"),
        ("plot(sin(x), x=-5..5)", "plots"),
        ("plot x^2 0 2", "plots"),
        ("steps(int x dx)", "advanced Sage-only helpers"),
    ] {
        let errors = lowering
            .lower(input)
            .expect_err(&format!("{input} must be rejected"));
        let message = &errors[0].message;
        assert!(
            message.contains("unsupported by Julia backend"),
            "{input}: {message}"
        );
        assert!(
            message.contains(expected_label),
            "{input}: expected `{expected_label}` in {message}"
        );
        assert!(
            message.contains("SageMath") && message.contains("Settings"),
            "{input}: missing remediation in {message}"
        );
        assert!(
            errors[0].span.end > errors[0].span.start,
            "{input}: empty span"
        );
    }

    for (input, function) in [
        ("gamma(x)", "gamma"),
        ("erf(1)", "erf"),
        ("rref([[1, 2], [3, 4]])", "rref"),
        ("eigenvectors([[1, 2], [3, 4]])", "eigenvectors"),
        ("charpoly([[1, 2], [3, 4]])", "charpoly"),
        ("approx(pi, 8)", "approx"),
        ("simplify(x + 1)", "simplify"),
        ("factor(x^2 - 1)", "factor"),
        ("expand((x + 1)^2)", "expand"),
        ("grad(x^2*y, [x, y])", "grad"),
        ("foo(x)", "foo"),
    ] {
        let errors = lowering
            .lower(input)
            .expect_err(&format!("{input} must be rejected"));
        let message = &errors[0].message;
        assert!(
            message.contains("unsupported by Julia backend"),
            "{input}: {message}"
        );
        assert!(
            message.contains(&format!("function `{function}` is not mapped")),
            "{input}: {message}"
        );
        assert!(
            message.contains("SageMath") && message.contains("Settings"),
            "{input}: missing remediation in {message}"
        );
    }

    let wrong_prefix = lowering
        .lower("sage: 1 + 1")
        .expect_err("Sage prefix must be rejected");
    let message = &wrong_prefix[0].message;
    assert!(message.contains("Julia backend"), "{message}");
    assert!(message.contains("raw_prefix `julia:`"), "{message}");
    assert!(message.contains("SageMath"), "{message}");
    assert!(message.contains("Settings"), "{message}");
}

#[test]
fn julia_manifest_capability_mismatch_diagnostics_and_classifier_agree() {
    let base = JULIA_MANIFEST_TOML;
    let julia_id = BackendId::custom("julia").expect("julia id");
    let julia_caps = load_manifest(base)
        .expect("julia manifest")
        .capabilities
        .to_backend_capabilities(julia_id);

    for input in [
        "1 + 2*3",
        "1/3",
        "1.5",
        "x = 4",
        "r = 1/3",
        "pi",
        "e",
        "i^2",
        "sin(pi/2)",
        "log(x)",
        "ln(x)",
        "round(2.5)",
        "floor(2.5)",
        "ceil(2.5)",
        "sign(-2)",
        "sgn(-2)",
        "asinh(1)",
        "acosh(2)",
        "atanh(1/2)",
        "conjugate(3 + 4i)",
        "polar(2, pi/3)",
        "rect(2, pi/3)",
        "[1, 2, 3]",
        "[[1, 2], [3, 4]]",
        "det([[1, 2], [3, 4]])",
        "transpose([[1, 2], [3, 4]])",
        "inverse([[1, 2], [3, 4]])",
        "rank([[1, 2], [3, 4]])",
        "trace([[1, 2], [3, 4]])",
        "eigenvalues([[1, 2], [3, 4]])",
        "dot([1, 2, 3], [4, 5, 6])",
        "cross([1, 2, 3], [4, 5, 6])",
        "norm([3, 4])",
        "5!",
        "factorial(5)",
        "binom(5, 2)",
        "choose(5, 2)",
    ] {
        let required = crate::cas::required_features_for_capabilities(input, &julia_caps)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        let missing = crate::cas::missing_features(&julia_caps, &required);
        assert!(
            missing.is_empty(),
            "{input}: Julia capabilities reject supported input {missing:?} ({required:?})"
        );
    }

    for (input, expected) in [
        ("phi = const", BackendFeature::SymbolicEvaluation),
        ("int x dx", BackendFeature::Calculus),
        ("solve(x^2 = 4, x)", BackendFeature::Solve),
        ("y' == k*y", BackendFeature::Odes),
        ("u_t + c*u_x == 0", BackendFeature::Pdes),
        ("normal(0, 1, x)", BackendFeature::Distributions),
        ("mean([1, 2])", BackendFeature::Statistics),
        ("laplace(1, t, s)", BackendFeature::Transforms),
        ("5 m", BackendFeature::UnitsConversions),
        ("#c", BackendFeature::PhysicalConstants),
        ("plot x^2 0 2", BackendFeature::Plots),
        ("sage: 1 + 1", BackendFeature::RawCode),
        ("steps(int x dx)", BackendFeature::AdvancedHelpers),
        ("foo(x)", BackendFeature::AdvancedHelpers),
    ] {
        let required = crate::cas::required_features_for_capabilities(input, &julia_caps)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        let missing = crate::cas::missing_features(&julia_caps, &required);
        assert!(
            missing.contains(&expected),
            "{input}: expected missing {expected:?} in {missing:?} ({required:?})"
        );
        let message = julia_caps.unsupported_message_with_backend_name(expected, "Julia");
        assert!(message.contains("Julia"), "{message}");
        assert!(message.contains("SageMath"), "{message}");
        assert!(message.contains("Settings"), "{message}");
    }

    for (needle, replacement, input, expected_label) in [
        (
            "matrices = true",
            "matrices = false",
            "[[1, 2], [3, 4]]",
            "matrices",
        ),
        ("vectors = true", "vectors = false", "[1, 2, 3]", "vectors"),
        (
            "complex = true",
            "complex = false",
            "i^2",
            "complex numbers",
        ),
        (
            "combinatorics = true",
            "combinatorics = false",
            "5!",
            "combinatorics",
        ),
        (
            "session_assignments = true",
            "session_assignments = false",
            "x = 4",
            "session assignments",
        ),
        (
            "numeric_evaluation = true",
            "numeric_evaluation = false",
            "1 + 1",
            "symbolic evaluation",
        ),
    ] {
        let source = base.replace(needle, replacement);
        assert_ne!(source, base, "missing fixture line {needle}");
        let manifest = load_manifest(&source).expect("modified julia manifest validates");
        let errors = ManifestLowering::new(manifest)
            .lower(input)
            .expect_err("capability mismatch must reject");
        assert!(
            errors[0].message.contains("Julia backend"),
            "{input}: {}",
            errors[0].message
        );
        assert!(
            errors[0].message.contains(expected_label),
            "{input}: expected {expected_label} in {}",
            errors[0].message
        );
        assert!(errors[0].message.contains("SageMath"));
        assert!(errors[0].message.contains("Settings"));
    }

    let exact_off = base.replace("exact_rationals = true", "exact_rationals = false");
    let exact_off_manifest = load_manifest(&exact_off).expect("julia exact-off manifest");
    let exact_off_lowering = ManifestLowering::new(exact_off_manifest);
    assert_eq!(
        exact_off_lowering
            .lower("1/3")
            .expect("float division")
            .code,
        "1/3"
    );
    assert_eq!(
        exact_off_lowering
            .lower("1/2 + 1/3")
            .expect("float division")
            .code,
        "1/2+1/3"
    );
}

#[test]
fn schema_v2_exact_divide_operator_defaults_validates_and_lowers_exact_rationals() {
    let base = toy_manifest_toml("toy");
    let default = load_manifest(&base).expect("default manifest validates");
    assert_eq!(default.syntax.divide_operator, "/");
    assert_eq!(default.syntax.exact_divide_operator, "/");
    assert_eq!(
        ManifestLowering::new(default)
            .lower("1/3")
            .expect("default division")
            .code,
        "1/3"
    );

    let exact = base.replace(
        "divide_operator = \"/\"",
        "divide_operator = \"/\"\nexact_divide_operator = \"//\"",
    );
    assert_ne!(exact, base);
    let exact_manifest = load_manifest(&exact).expect("exact divide manifest validates");
    assert_eq!(exact_manifest.syntax.divide_operator, "/");
    assert_eq!(exact_manifest.syntax.exact_divide_operator, "//");
    let lowering = ManifestLowering::new(exact_manifest);
    for (input, expected) in [
        ("1/3", "1//3"),
        ("2/3", "2//3"),
        ("7/2", "7//2"),
        ("1/2 + 1/3", "1//2+1//3"),
        ("(1/2)/3", "1//2//3"),
        ("3/(1/2)", "3//(1//2)"),
        ("(1 + 2)/3", "(1+2)//3"),
        ("1/(2 + 1)", "1//(2+1)"),
        ("1/2^2", "1//2^2"),
        ("2^3/2", "2^3//2"),
        ("-1/2", "-1//2"),
        ("1.5/2", "1.5/2"),
        ("1/2.0", "1/2.0"),
        ("x/2", "x/2"),
        ("2/x", "2/x"),
        ("sin(1)/2", "sin(1)/2"),
        ("1/sin(1)", "1/sin(1)"),
        ("pi/2", "PI/2"),
    ] {
        let lowered = lowering
            .lower(input)
            .unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
        assert_eq!(lowered.code, expected, "{input}");
    }

    let exact_off = exact.replace("exact_rationals = true", "exact_rationals = false");
    let exact_off_manifest = load_manifest(&exact_off).expect("exact-off manifest validates");
    let exact_off_lowering = ManifestLowering::new(exact_off_manifest);
    assert_eq!(exact_off_lowering.lower("1/3").expect("slash").code, "1/3");
    assert_eq!(
        exact_off_lowering.lower("1/2 + 1/3").expect("slash").code,
        "1/2+1/3"
    );

    let symbolic_off = exact.replace("symbolic_evaluation = true", "symbolic_evaluation = false");
    let symbolic_off_manifest =
        load_manifest(&symbolic_off).expect("numeric-only exact manifest validates");
    let numeric_lowering = ManifestLowering::new(symbolic_off_manifest);
    assert_eq!(
        numeric_lowering.lower("1/3").expect("exact division").code,
        "1//3"
    );
    assert_eq!(
        numeric_lowering
            .lower("1.5/2")
            .expect("float division")
            .code,
        "1.5/2"
    );

    for (replacement, expected) in [
        ("exact_divide_operator = \"\"", "must not be empty"),
        ("exact_divide_operator = \"div\"", "invalid operator"),
        ("exact_divide_operator = \"//\\t\"", "invalid operator"),
        ("exact_divide_operator = \"(/)\"", "invalid operator"),
    ] {
        let invalid = base.replace(
            "divide_operator = \"/\"",
            &format!("divide_operator = \"/\"\n{replacement}"),
        );
        let errors = errors_for(&invalid);
        let error = error_at(&errors, "syntax.exact_divide_operator");
        assert!(
            error.message.contains(expected),
            "{replacement}: {}",
            error.message
        );
        assert!(error.line.is_some(), "{replacement}: missing line");
        assert!(error.column.is_some(), "{replacement}: missing column");
    }

    let unknown_key = exact.replace(
        "exact_divide_operator = \"//\"",
        "exact_divide_operator = \"//\"\nexact_divide_typo = \"/\"",
    );
    let errors = errors_for(&unknown_key);
    let error = error_at(&errors, "syntax.exact_divide_typo");
    assert!(error.message.contains("unknown key"), "{}", error.message);

    // Existing built-in manifests omit the optional key and keep their prior
    // division spelling for strict integer/rational division.
    for (toml, expected) in [
        (SAGE_MANIFEST_TOML, "1/2"),
        (SYMPY_MANIFEST_TOML, "1/2"),
        (MAXIMA_MANIFEST_TOML, "1/2"),
        (QALCULATE_MANIFEST_TOML, "1/2"),
        (PARI_GP_MANIFEST_TOML, "1/2"),
        (OCTAVE_MANIFEST_TOML, "1/2"),
    ] {
        let manifest = load_manifest(toml).expect("builtin manifest validates");
        assert_eq!(manifest.syntax.exact_divide_operator, "/");
        assert_eq!(
            ManifestLowering::new(manifest)
                .lower("1/2")
                .expect("builtin division")
                .code,
            expected
        );
    }
    assert_eq!(
        ManifestLowering::new(load_manifest(JULIA_MANIFEST_TOML).expect("julia"))
            .lower("1/2")
            .expect("julia exact division")
            .code,
        "1//2"
    );
}

#[test]
fn schema_v2_matrix_separators_allow_space_cells_and_reject_empty_or_control() {
    let base = rich_lowering_manifest_toml("rich");
    let spaced = base.replace(
        "raw_prefix = \"rich:\"",
        "raw_prefix = \"rich:\"\nmatrix_row_separator = \"; \"\nmatrix_cell_separator = \" \"",
    );
    let manifest = load_manifest(&spaced).expect("space matrix cell separator validates");
    assert_eq!(manifest.syntax.matrix_row_separator, "; ");
    assert_eq!(manifest.syntax.matrix_cell_separator, " ");
    assert_eq!(
        ManifestLowering::new(manifest)
            .lower("[1, 2; 3, 4]")
            .expect("matrix lowers")
            .code,
        "mat([1 2]; [3 4])"
    );

    for (line, expected) in [
        ("matrix_cell_separator = \"\"", "must not be empty"),
        ("matrix_row_separator = \"\"", "must not be empty"),
        ("matrix_cell_separator = \"\\t\"", "control characters"),
        ("matrix_row_separator = \"\\n\"", "control characters"),
    ] {
        let source = base.replace(
            "raw_prefix = \"rich:\"",
            &format!("raw_prefix = \"rich:\"\n{line}"),
        );
        let errors = errors_for(&source);
        let path = if line.starts_with("matrix_cell") {
            "syntax.matrix_cell_separator"
        } else {
            "syntax.matrix_row_separator"
        };
        let error = error_at(&errors, path);
        assert!(
            error.message.contains(expected),
            "{line}: {}",
            error.message
        );
    }
}

#[test]
fn schema_v2_matrix_column_template_handles_single_column_matrices() {
    let base = rich_lowering_manifest_toml("rich");
    let with_column = base.replace(
        "matrix_template = \"mat({rows})\"",
        "matrix_template = \"mat({rows})\"\nmatrix_column_template = \"col({rows})\"",
    );
    let manifest = load_manifest(&with_column).expect("matrix column template validates");
    assert_eq!(
        manifest
            .syntax
            .matrix_column_template
            .as_ref()
            .map(Template::as_str),
        Some("col({rows})")
    );
    let lowering = ManifestLowering::new(manifest);
    assert_eq!(
        lowering.lower("[1, 2; 3, 4]").expect("2x2 matrix").code,
        "mat([1, 2], [3, 4])"
    );
    assert_eq!(
        lowering.lower("[1; 2; 3]").expect("column matrix").code,
        "col([1], [2], [3])"
    );
    assert_eq!(
        lowering.lower("[[1]]").expect("1x1 matrix").code,
        "col([1])"
    );

    let invalid = base.replace(
        "matrix_template = \"mat({rows})\"",
        "matrix_template = \"mat({rows})\"\nmatrix_column_template = \"col({cells})\"",
    );
    let errors = errors_for(&invalid);
    let error = error_at(&errors, "syntax.matrix_column_template");
    assert!(
        error
            .message
            .contains("unknown template placeholder `{cells}`"),
        "{}",
        error.message
    );
}

#[test]
fn julia_fake_config_reports_version_and_custom_backend_identity() {
    use crate::cas::fake::FakeConfig;

    let config = FakeConfig::julia();
    let julia = BackendId::custom("julia").expect("julia id");
    assert_eq!(config.id, julia);
    assert_eq!(config.version, "Julia 1.12.3");
    let (handle, _control) = crate::cas::BackendHandle::fake(config);
    assert_eq!(handle.id(), julia);
}

#[test]
fn qalculate_manifest_syntax_metadata_documents_schema_v2_limitations() {
    let manifest = load_manifest(QALCULATE_MANIFEST_TOML).expect("qalculate manifest");
    let manifest_lowering = ManifestLowering::new(manifest);
    let runtime = crate::cas::QalculateLowering::new();

    // Schema v2 requires `constant_template`, but Qalculate! runtime lowering
    // rejects constant declarations; the manifest value is a required
    // metadata placeholder rather than a runtime claim.
    let constant = manifest_lowering
        .lower("phi = const")
        .expect("schema v2 constant_template renders");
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

    // Schema v2 has one template per function name. The manifest records only
    // the unary log form and rejects the binary form; runtime lowering is
    // authoritative for `log(x, base)`.
    assert_eq!(
        manifest_lowering.lower("log(x)").expect("unary log").code,
        "ln(x)"
    );
    let manifest_binary_log = manifest_lowering
        .lower("log(x, 2)")
        .expect_err("schema v2 log template does not claim binary form");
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

    // Schema v2 cannot express variadic multinomial expansion. The manifest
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
        .expect_err("schema v2 multinomial template requires 3 arguments");
    assert!(
        manifest_two_arg_multinomial[0]
            .message
            .contains("requires argument 2"),
        "{manifest_two_arg_multinomial:?}"
    );
    let manifest_four_arg_multinomial = manifest_lowering
        .lower("multinomial(1, 2, 3, 4)")
        .expect_err("schema v2 multinomial template rejects extra arguments");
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

    // Schema v2 requires constant_template even though runtime lowering
    // rejects constant declarations; the manifest value is a metadata
    // placeholder rather than a runtime claim.
    let constant = manifest_lowering
        .lower("phi = const")
        .expect("schema v2 constant_template renders");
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
    let probe_source = PARI_GP_MANIFEST_TOML
        .replace("solve = false", "solve = true")
        .replace(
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
        errors_for(&QALCULATE_MANIFEST_TOML.replace("schema_version = 2", "schema_version = 3"));
    let error = error_at(&unsupported_schema, "schema_version");
    assert!(error.message.contains("unsupported schema_version 3"));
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
    let errors = errors_for("schema_version = 2\n[backend\nid = \"toy\"\n");
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("malformed TOML"));
    assert!(errors[0].line.is_some());
    assert!(errors[0].column.is_some());
    assert!(!errors[0].to_string().is_empty());
}

#[test]
fn rejects_unsupported_schema_version_unknown_and_missing_keys() {
    let version =
        errors_for(&toy_manifest_toml("toy").replace("schema_version = 2", "schema_version = 3"));
    let error = error_at(&version, "schema_version");
    assert!(error.message.contains("unsupported schema_version 3"));
    assert!(error.line.is_some());
    assert!(error.column.is_some());

    let top_level = errors_for(
        &toy_manifest_toml("toy").replace("schema_version = 2", "schema_version = 2\ntypo = true"),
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
        "advanced_helpers = true",
        "advanced_helpers = true\nbogus_feature = true",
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
    assert_eq!(manifest.backend_id(), BackendId::custom("toy"));
    assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
    assert_eq!(
        manifest.worker.env.get("TOY_MODE").map(String::as_str),
        Some("strict")
    );
    assert_eq!(manifest.syntax.lowering, LoweringKind::Manifest);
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
    std::fs::write(dir.join("b.toml"), toy_manifest_toml("toy_b")).unwrap();
    std::fs::write(dir.join("a.toml"), toy_manifest_toml("toy_a")).unwrap();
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
    assert_eq!(ids, vec!["toy_a", "toy_b"]);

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
    std::fs::write(dir.join("a.toml"), toy_manifest_toml("toy_same")).unwrap();
    std::fs::write(dir.join("b.toml"), toy_manifest_toml("toy_same")).unwrap();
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
    assert!(error.message.contains("duplicate backend id `toy_same`"));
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

#[test]
fn builtin_worker_script_map_covers_all_embedded_worker_files() {
    for (path, expected) in [
        (
            "src/cas/worker/julia_worker.py",
            include_str!("worker/julia_worker.py"),
        ),
        (
            "src/cas/worker/maxima_worker.py",
            crate::cas::maxima::WORKER_SCRIPT,
        ),
        (
            "src/cas/worker/octave_worker.py",
            builtin_worker_script("src/cas/worker/octave_worker.py")
                .expect("octave embedded script exists"),
        ),
        (
            "src/cas/worker/pari_gp_worker.py",
            crate::cas::pari_gp::WORKER_SCRIPT,
        ),
        (
            "src/cas/worker/qalculate_worker.py",
            crate::cas::qalculate::WORKER_SCRIPT,
        ),
        (
            "src/cas/worker/inspect_common.py",
            builtin_worker_script("src/cas/worker/inspect_common.py").expect("common script"),
        ),
        (
            "src/cas/worker/sympy_worker.py",
            builtin_worker_script("src/cas/worker/sympy_worker.py").expect("sympy script"),
        ),
    ] {
        assert_eq!(builtin_worker_script(path), Some(expected));
    }
    for chunk in [
        "00_prelude.py",
        "10_names.py",
        "20_validation.py",
        "25_distributions.py",
        "27_statistics.py",
        "28_constants.py",
        "29_units_catalog.py",
        "29_units_engine.py",
        "29_units_format.py",
        "30_helpers.py",
        "40_special.py",
        "45_integration_steps.py",
        "50_eval.py",
        "60_main.py",
    ] {
        let path = format!("src/sage/worker/{chunk}");
        let source = builtin_worker_script(&path).expect("sage chunk in map");
        let full = Path::new(env!("CARGO_MANIFEST_DIR")).join(&path);
        assert_eq!(source, std::fs::read_to_string(full).unwrap());
    }
    let common = builtin_worker_script("src/cas/worker/inspect_common.py").expect("common in map");
    let sympy_script =
        builtin_worker_script("src/cas/worker/sympy_worker.py").expect("sympy in map");
    assert_eq!(
        format!("{common}{sympy_script}"),
        crate::cas::sympy::WORKER_SCRIPT
    );
    assert!(builtin_worker_script("src/cas/worker/missing.py").is_none());
}

fn with_catalog(source: &str, catalog_block: &str) -> String {
    source.replace("\n[syntax]\n", &format!("\n{catalog_block}\n\n[syntax]\n"))
}

fn direct_toy_manifest_toml(id: &str) -> String {
    let source = toy_manifest_toml(id)
        .replace("override_env = \"TOY_OVERRIDE\"", "override_env = \"\"")
        .replace(
            "embedded_script = \"toy/worker.py\"",
            "external_script = \"toy/worker.py\"",
        );
    let (before, rest) = source
        .split_once("[discovery]\n")
        .expect("toy discovery table");
    let (_, after) = rest.split_once("[worker]\n").expect("toy worker table");
    format!("{before}[discovery]\nmode = \"direct\"\n\n[worker]\n{after}")
}

#[test]
fn schema_v2_backend_metadata_validation_covers_every_field() {
    let base = toy_manifest_toml("toy");
    for (field, source) in [
        (
            "backend.code_label",
            base.replace("code_label = \"Toy\"\n", ""),
        ),
        (
            "backend.error_label",
            base.replace("error_label = \"Toy error\"\n", ""),
        ),
        (
            "backend.override_key",
            base.replace("override_key = \"toy_override\"\n", ""),
        ),
    ] {
        let errors = errors_for(&source);
        let error = error_at(&errors, field);
        assert!(error.message.contains("missing required key"), "{error:?}");
    }
    let empty_label = errors_for(&base.replace("code_label = \"Toy\"", "code_label = \"\""));
    assert!(error_at(&empty_label, "backend.code_label")
        .message
        .contains("must not be empty"));
    let bad_key = errors_for(&base.replace(
        "override_key = \"toy_override\"",
        "override_key = \"Bad-Key\"",
    ));
    assert!(error_at(&bad_key, "backend.override_key")
        .message
        .contains("invalid override_key"));
    for value in ["BAD-NAME", "A=B", "1BAD"] {
        let source = base.replace(
            "override_env = \"TOY_OVERRIDE\"",
            &format!("override_env = \"{value}\""),
        );
        let errors = errors_for(&source);
        assert!(
            errors
                .iter()
                .any(|error| error.path == "backend.override_env"),
            "{value}: {errors:?}"
        );
    }
    // override_env may be empty.
    let empty_env =
        load_manifest(&base.replace("override_env = \"TOY_OVERRIDE\"", "override_env = \"\""))
            .expect("empty override_env is allowed");
    assert_eq!(empty_env.backend.override_env, "");
    // python_probe without a target honors override_env as a Python fallback.
    assert_eq!(
        load_manifest(&base)
            .expect("python_probe override_env")
            .backend
            .override_env,
        "TOY_OVERRIDE"
    );
    // Direct discovery without a target has no executable override env.
    let direct_env = errors_for(
        &direct_toy_manifest_toml("toy_direct_env")
            .replace("override_env = \"\"", "override_env = \"TOY_OVERRIDE\""),
    );
    assert!(error_at(&direct_env, "backend.override_env")
        .message
        .contains("direct discovery without a target"));
    // With a target, override_env must match target.program_env.
    let mismatch = errors_for(&with_target_for_validation().replace(
        "override_env = \"TOY_PATH\"",
        "override_env = \"OTHER_PATH\"",
    ));
    assert!(error_at(&mismatch, "backend.override_env")
        .message
        .contains("discovery.target.program_env"));
    let missing_program_env =
        errors_for(&with_target_for_validation().replace("program_env = \"TOY_PATH\"\n", ""));
    assert!(error_at(&missing_program_env, "backend.override_env")
        .message
        .contains("requires `discovery.target.program_env`"));

    let hyphen_id = errors_for(&toy_manifest_toml("toy-a"));
    assert!(error_at(&hyphen_id, "backend.id")
        .message
        .contains("lowercase slug"));
    let max_id = "a".repeat(48);
    let too_long = "a".repeat(49);
    assert!(load_manifest(&toy_manifest_toml(&max_id)).is_ok());
    let long_errors = errors_for(&toy_manifest_toml(&too_long));
    assert!(error_at(&long_errors, "backend.id")
        .message
        .contains("1-48"));
    let underscore_id = load_manifest(&toy_manifest_toml("toy_2")).expect("underscore/digit ok");
    assert_eq!(underscore_id.backend_id(), BackendId::custom("toy_2"));
}

#[test]
fn discovery_mode_conditional_rules_and_target_validation() {
    let direct = load_manifest(&direct_toy_manifest_toml("toy_direct"))
        .expect("direct discovery manifest validates");
    assert_eq!(direct.discovery.mode, DiscoveryMode::Direct);
    assert_eq!(direct.discovery.probe, None);
    assert!(direct.discovery.candidates.is_empty());
    assert_eq!(direct.discovery.missing_interpreter_error, None);
    assert_eq!(direct.discovery.discovery_error, None);
    assert_eq!(direct.discovery.target, None);

    let invalid_mode = errors_for(
        &toy_manifest_toml("toy").replace("mode = \"python_probe\"", "mode = \"probe\""),
    );
    assert!(error_at(&invalid_mode, "discovery.mode")
        .message
        .contains("unsupported discovery mode"));

    let direct_with_fields = errors_for(
        &toy_manifest_toml("toy").replace("mode = \"python_probe\"", "mode = \"direct\""),
    );
    for path in [
        "discovery.probe",
        "discovery.candidates",
        "discovery.missing_interpreter_error",
        "discovery.discovery_error",
    ] {
        let error = error_at(&direct_with_fields, path);
        assert!(error.message.contains("not allowed"), "{path}: {error:?}");
    }
    // Direct discovery cannot launch embedded Python scripts.
    for (entry, key) in [
        (
            "embedded_script = \"toy/worker.py\"",
            "worker.embedded_script",
        ),
        (
            "embedded_scripts = [\"toy/a.py\", \"toy/b.py\"]",
            "worker.embedded_scripts",
        ),
    ] {
        let source = direct_toy_manifest_toml("toy_direct_embedded")
            .replace("external_script = \"toy/worker.py\"", entry);
        let errors = errors_for(&source);
        let error = error_at(&errors, key);
        assert!(error.message.contains("python_probe"), "{key}: {error:?}");
        assert!(
            error.message.contains("direct discovery"),
            "{key}: {error:?}"
        );
    }
    // Direct discovery still accepts external scripts and argv commands.
    let direct_command = direct_toy_manifest_toml("toy_direct_command").replace(
        "external_script = \"toy/worker.py\"",
        "command = [\"/bin/true\"]",
    );
    load_manifest(&direct_command).expect("direct command manifest validates");
    let direct_source = direct_toy_manifest_toml("toy_direct");
    let direct_with_target = load_manifest(&direct_source.replace(
        "[worker]\n",
        "[discovery.target]\nprogram_candidates = [\"toy\"]\nversion_args = [\"--version\"]\nmissing_error = \"{failures}\"\n\n[worker]\n",
    ))
    .expect("direct discovery allows optional target metadata");
    let direct_target = direct_with_target
        .discovery
        .target
        .expect("direct discovery target parsed");
    assert_eq!(direct_target.program_candidates, vec!["toy"]);
    assert_eq!(direct_target.probe_timeout_secs, 5);

    let missing_probe =
        errors_for(&toy_manifest_toml("toy").replace("probe = \"import toy\"\n", ""));
    assert!(error_at(&missing_probe, "discovery.probe")
        .message
        .contains("missing required key"));

    let target_block = r#"[discovery.target]
program_candidates = ["toy"]
version_args = ["--version"]
version_marker = "Toy"
version_source = "stdout"
program_env = "TOY_PATH"
version_env = "TOY_VERSION"
missing_error = "failed to find Toy: {failures}"
command_label = "toycmd"
override_error = "bad override `{path}`: {err}"
"#;
    let with_target = toy_manifest_toml("toy")
        .replace(
            "override_env = \"TOY_OVERRIDE\"",
            "override_env = \"TOY_PATH\"",
        )
        .replace("[worker]\n", &format!("{target_block}\n[worker]\n"));
    let manifest = load_manifest(&with_target).expect("target manifest validates");
    let target = manifest.discovery.target.expect("target parsed");
    assert_eq!(target.program_candidates, vec!["toy"]);
    assert_eq!(target.version_args, vec!["--version"]);
    assert_eq!(target.version_marker.as_deref(), Some("Toy"));
    assert_eq!(target.version_source, VersionSource::Stdout);
    assert_eq!(target.program_env.as_deref(), Some("TOY_PATH"));
    assert_eq!(target.version_env.as_deref(), Some("TOY_VERSION"));
    assert_eq!(
        target.missing_error.render(&[("failures", "toy: missing")]),
        Some("failed to find Toy: toy: missing".to_string())
    );
    assert_eq!(target.command_label.as_deref(), Some("toycmd"));
    assert_eq!(
        target
            .override_error
            .as_ref()
            .expect("override_error template")
            .render(&[("path", "/bad/toy"), ("err", "boom")]),
        Some("bad override `/bad/toy`: boom".to_string())
    );
    let default_source = load_manifest(&with_target.replace("version_source = \"stdout\"\n", ""))
        .expect("default version_source");
    assert_eq!(
        default_source.discovery.target.unwrap().version_source,
        VersionSource::Both
    );

    for (needle, replacement, path, message) in [
        (
            "program_candidates = [\"toy\"]",
            "",
            "discovery.target.program_candidates",
            "missing required key",
        ),
        (
            "program_candidates = [\"toy\"]",
            "program_candidates = []",
            "discovery.target.program_candidates",
            "at least one target program candidate",
        ),
        (
            "version_args = [\"--version\"]",
            "",
            "discovery.target.version_args",
            "missing required key",
        ),
        (
            "version_source = \"stdout\"",
            "version_source = \"stderr_and_stdout\"",
            "discovery.target.version_source",
            "invalid version_source",
        ),
        (
            "version_marker = \"Toy\"",
            "version_marker = \"\"",
            "discovery.target.version_marker",
            "must not be empty",
        ),
        (
            "program_env = \"TOY_PATH\"",
            "program_env = \"BAD-ENV\"",
            "discovery.target.program_env",
            "invalid environment variable name",
        ),
        (
            "version_env = \"TOY_VERSION\"",
            "version_env = \"BAD ENV\"",
            "discovery.target.version_env",
            "invalid environment variable name",
        ),
        (
            "missing_error = \"failed to find Toy: {failures}\"",
            "",
            "discovery.target.missing_error",
            "missing required key",
        ),
        (
            "missing_error = \"failed to find Toy: {failures}\"",
            "missing_error = \"failed to find Toy\"",
            "discovery.target.missing_error",
            "missing required placeholder",
        ),
        (
            "command_label = \"toycmd\"",
            "command_label = \"\"",
            "discovery.target.command_label",
            "must not be empty",
        ),
        (
            "override_error = \"bad override `{path}`: {err}\"",
            "override_error = \"bad override `{path}`\"",
            "discovery.target.override_error",
            "missing required placeholder",
        ),
        (
            "override_error = \"bad override `{path}`: {err}\"",
            "override_error = \"bad override `{path}`: {nope}\"",
            "discovery.target.override_error",
            "unknown template placeholder",
        ),
        (
            "version_marker = \"Toy\"",
            "version_marker = \"Toy\"\nversion_regex = \"(unclosed\"",
            "discovery.target.version_regex",
            "unclosed",
        ),
        (
            "version_marker = \"Toy\"",
            "version_marker = \"Toy\"\nstartup_error = \"bad {path}\"",
            "discovery.target.startup_error",
            "missing required placeholder",
        ),
        (
            "version_marker = \"Toy\"",
            "version_marker = \"Toy\"\nprobe_timeout_secs = 0",
            "discovery.target.probe_timeout_secs",
            "positive integer",
        ),
    ] {
        let source = with_target.replace(needle, replacement);
        let errors = errors_for(&source);
        let error = error_at(&errors, path);
        assert!(
            error.message.contains(message),
            "{path}: got {:?}",
            error.message
        );
    }
    let unknown_target_key = errors_for(&with_target.replace(
        "version_marker = \"Toy\"",
        "version_marker = \"Toy\"\nextra = true",
    ));
    assert!(error_at(&unknown_target_key, "discovery.target.extra")
        .message
        .contains("unknown key"));
    let target_not_table = errors_for(&toy_manifest_toml("toy").replace(
        "discovery_error = \"failed to find a Toy CAS interpreter: {err}\"",
        "discovery_error = \"failed to find a Toy CAS interpreter: {err}\"\ntarget = \"bad\"",
    ));
    assert!(error_at(&target_not_table, "discovery.target")
        .message
        .contains("expected `target` to be a table"));
}

#[test]
fn worker_v2_entrypoints_paths_env_command_and_timeout_validation() {
    let base = toy_manifest_toml("toy");
    let no_args = load_manifest(&base.replace("args = [\"--stdio\"]\n", ""))
        .expect("worker args default empty");
    assert!(no_args.worker.args.is_empty());

    let with_spawn_error = load_manifest(&base.replace(
        "args = [\"--stdio\"]\n",
        "args = [\"--stdio\"]\nspawn_error = \"launch {program}: {err}\"\n",
    ))
    .expect("worker spawn_error template");
    assert_eq!(
        with_spawn_error
            .worker
            .spawn_error
            .as_ref()
            .expect("spawn_error")
            .render(&[("program", "toy"), ("err", "boom")]),
        Some("launch toy: boom".to_string())
    );
    let bad_spawn_error = errors_for(&base.replace(
        "args = [\"--stdio\"]\n",
        "args = [\"--stdio\"]\nspawn_error = \"launch {program}\"\n",
    ));
    assert!(error_at(&bad_spawn_error, "worker.spawn_error")
        .message
        .contains("missing required placeholder"));

    let list = load_manifest(&base.replace(
        "embedded_script = \"toy/worker.py\"",
        "embedded_scripts = [\"toy/a.py\", \"toy/b.py\"]",
    ))
    .expect("embedded_scripts entrypoint");
    assert_eq!(
        list.worker.entry_point,
        WorkerEntryPoint::EmbeddedScripts(vec!["toy/a.py".to_string(), "toy/b.py".to_string()])
    );

    for (replacement, path, message) in [
        (
            "embedded_scripts = []",
            "worker.embedded_scripts",
            "at least one script path",
        ),
        (
            "embedded_scripts = [\"/tmp/a.py\"]",
            "worker.embedded_scripts[0]",
            "relative path",
        ),
        (
            "embedded_scripts = [\"../a.py\"]",
            "worker.embedded_scripts[0]",
            "parent, or root",
        ),
        (
            "embedded_scripts = [\"./a.py\"]",
            "worker.embedded_scripts[0]",
            "parent, or root",
        ),
        (
            "external_script = \"/tmp/a.py\"",
            "worker.external_script",
            "relative path",
        ),
        (
            "external_script = \"../escape.py\"",
            "worker.external_script",
            "parent, or root",
        ),
        (
            "external_script = \"./escape.py\"",
            "worker.external_script",
            "parent, or root",
        ),
        (
            "embedded_script = \"../escape.py\"",
            "worker.embedded_script",
            "parent, or root",
        ),
    ] {
        let source = base.replace("embedded_script = \"toy/worker.py\"", replacement);
        let errors = errors_for(&source);
        let error = error_at(&errors, path);
        assert!(
            error.message.contains(message),
            "{path}: got {:?}",
            error.message
        );
    }

    let exclusive = errors_for(&base.replace(
        "embedded_script = \"toy/worker.py\"",
        "embedded_scripts = [\"toy/a.py\"]\ncommand = [\"toy\"]",
    ));
    assert!(error_at(&exclusive, "worker")
        .message
        .contains("ambiguous worker entry point"));

    for (command, path, message) in [
        (
            "command = [\".\", \"x\"]",
            "worker.command[0]",
            "must not be `.` or `..`",
        ),
        (
            "command = [\"..\"]",
            "worker.command[0]",
            "must not be `.` or `..`",
        ),
        (
            "command = [\"toy\", \"\"]",
            "worker.command[1]",
            "non-empty string without control characters",
        ),
        (
            "command = [\"toy\", \"bad\\u0007arg\"]",
            "worker.command[1]",
            "non-empty string without control characters",
        ),
    ] {
        let source = base.replace("embedded_script = \"toy/worker.py\"", command);
        let errors = errors_for(&source);
        let error = error_at(&errors, path);
        assert!(
            error.message.contains(message),
            "{command}: got {:?}",
            error.message
        );
    }
    let valid_command = load_manifest(&base.replace(
        "embedded_script = \"toy/worker.py\"",
        "command = [\"/usr/bin/env\", \"toy-worker\"]",
    ))
    .expect("command entrypoint validates");
    assert_eq!(
        valid_command.worker.entry_point,
        WorkerEntryPoint::Command(vec!["/usr/bin/env".to_string(), "toy-worker".to_string()])
    );

    let env_not_table =
        errors_for(&base.replace("[worker.env]\nTOY_MODE = \"strict\"", "env = \"bad\""));
    assert!(error_at(&env_not_table, "worker.env")
        .message
        .contains("expected a table"));
    let bad_env_key =
        errors_for(&base.replace("TOY_MODE = \"strict\"", "\"BAD-KEY\" = \"strict\""));
    assert!(error_at(&bad_env_key, "worker.env.BAD-KEY")
        .message
        .contains("invalid environment variable name"));
    let bad_env_value =
        errors_for(&base.replace("TOY_MODE = \"strict\"", "TOY_MODE = \"bad\\u0007value\""));
    assert!(error_at(&bad_env_value, "worker.env.TOY_MODE")
        .message
        .contains("control characters"));
    let non_string_env_value = errors_for(&base.replace("TOY_MODE = \"strict\"", "TOY_MODE = 3"));
    assert!(error_at(&non_string_env_value, "worker.env.TOY_MODE")
        .message
        .contains("expected a string value"));

    for timeout in ["0", "-1"] {
        let source = base.replace(
            "startup_timeout_secs = 5",
            &format!("startup_timeout_secs = {timeout}"),
        );
        let errors = errors_for(&source);
        assert!(error_at(&errors, "worker.startup_timeout_secs")
            .message
            .contains("positive integer"));
    }
    assert!(
        load_manifest(&base.replace("startup_timeout_secs = 5", "startup_timeout_secs = 1"))
            .is_ok()
    );
}

#[test]
fn catalog_v2_kinds_inline_entries_and_validation() {
    let base = toy_manifest_toml("toy");
    let no_catalog = load_manifest(&base).expect("catalog omitted");
    assert_eq!(no_catalog.catalog, None);

    let inline = r##"[catalog]
kind = "inline"

[[catalog.constants]]
slug = "c"
token = "#c"
title = "Speed of light"
description = "Speed of light in vacuum"
value = "299792458"
units = "m s^-1"
physical = true
aliases = ["speed_of_light"]
latex = "c"
provenance = "Toy catalog"

[[catalog.constants]]
slug = "golden_ratio"
token = "golden_ratio"
title = "Golden ratio"
description = "Golden ratio"
value = "1.618033988749895"
aliases = []
"##;
    let manifest = load_manifest(&with_catalog(&base, inline)).expect("inline catalog");
    let catalog = manifest.catalog.expect("catalog parsed");
    assert_eq!(catalog.kind, CatalogKind::Inline);
    assert_eq!(catalog.constants.len(), 2);
    let c = &catalog.constants[0];
    assert_eq!(c.slug, "c");
    assert_eq!(c.token, "#c");
    assert_eq!(c.title, "Speed of light");
    assert_eq!(c.description, "Speed of light in vacuum");
    assert_eq!(c.value, "299792458");
    assert_eq!(c.units.as_deref(), Some("m s^-1"));
    assert!(c.physical);
    assert_eq!(c.aliases, vec!["speed_of_light"]);
    assert_eq!(c.latex.as_deref(), Some("c"));
    assert_eq!(c.provenance.as_deref(), Some("Toy catalog"));
    let second = &catalog.constants[1];
    assert!(!second.physical);
    assert_eq!(second.units, None);
    assert_eq!(second.latex, None);
    assert_eq!(second.provenance, None);
    assert!(second.aliases.is_empty());

    for kind in ["worker", "none", "qalculate"] {
        let block = format!("[catalog]\nkind = \"{kind}\"");
        let manifest = load_manifest(&with_catalog(&base, &block)).expect("catalog kind");
        assert_eq!(manifest.catalog.expect("catalog").kind, {
            match kind {
                "worker" => CatalogKind::Worker,
                "none" => CatalogKind::None,
                _ => CatalogKind::Qalculate,
            }
        });
    }

    let missing_kind = errors_for(&with_catalog(&base, "[catalog]\nkind = \"\""));
    assert!(error_at(&missing_kind, "catalog.kind")
        .message
        .contains("unsupported catalog kind"));
    let unsupported_kind = errors_for(&with_catalog(&base, "[catalog]\nkind = \"scipy\""));
    assert!(error_at(&unsupported_kind, "catalog.kind")
        .message
        .contains("unsupported catalog kind"));
    let non_inline_constants = errors_for(&with_catalog(
        &base,
        "[catalog]\nkind = \"worker\"\n\n[[catalog.constants]]\nslug = \"c\"",
    ));
    assert!(error_at(&non_inline_constants, "catalog.constants")
        .message
        .contains("only allowed when catalog.kind = \"inline\""));
    let unknown_catalog_key = errors_for(&with_catalog(
        &base,
        "[catalog]\nkind = \"none\"\nextra = true",
    ));
    assert!(error_at(&unknown_catalog_key, "catalog.extra")
        .message
        .contains("unknown key"));

    let inline_missing_constants = errors_for(&with_catalog(&base, "[catalog]\nkind = \"inline\""));
    assert!(error_at(&inline_missing_constants, "catalog.constants")
        .message
        .contains("missing required key"));
    let inline_empty_constants = errors_for(&with_catalog(
        &base,
        "[catalog]\nkind = \"inline\"\nconstants = []",
    ));
    assert!(error_at(&inline_empty_constants, "catalog.constants")
        .message
        .contains("expected an array of tables"));
    let inline_zero_entries = errors_for(&with_catalog(
        &base,
        "[catalog]\nkind = \"inline\"\n\n[[catalog.constants]]\n",
    ));
    assert!(!inline_zero_entries.is_empty());

    for (old, new, path, message) in [
        (
            "slug = \"c\"",
            "",
            "catalog.constants[0].slug",
            "missing required key",
        ),
        (
            "slug = \"c\"",
            "slug = \"Bad-Slug\"",
            "catalog.constants[0].slug",
            "invalid catalog slug",
        ),
        (
            "token = \"#c\"",
            "",
            "catalog.constants[0].token",
            "missing required key",
        ),
        (
            "title = \"Speed of light\"",
            "title = \"\"",
            "catalog.constants[0].title",
            "must not be empty",
        ),
        (
            "description = \"Speed of light in vacuum\"",
            "",
            "catalog.constants[0].description",
            "missing required key",
        ),
        (
            "value = \"299792458\"",
            "",
            "catalog.constants[0].value",
            "missing required key",
        ),
        (
            "units = \"m s^-1\"",
            "units = \"\"",
            "catalog.constants[0].units",
            "must not be empty",
        ),
        (
            "physical = true",
            "physical = \"yes\"",
            "catalog.constants[0].physical",
            "expected `physical` to be a boolean",
        ),
        (
            "aliases = [\"speed_of_light\"]",
            "aliases = \"speed_of_light\"",
            "catalog.constants[0].aliases",
            "expected `aliases` to be an array of strings",
        ),
        (
            "aliases = [\"speed_of_light\"]",
            "",
            "catalog.constants[0].aliases",
            "missing required key",
        ),
        (
            "latex = \"c\"",
            "latex = \"\"",
            "catalog.constants[0].latex",
            "must not be empty",
        ),
        (
            "provenance = \"Toy catalog\"",
            "provenance = \"\"",
            "catalog.constants[0].provenance",
            "must not be empty",
        ),
    ] {
        let source = with_catalog(&base, inline).replace(old, new);
        let errors = errors_for(&source);
        let error = error_at(&errors, path);
        assert!(
            error.message.contains(message),
            "{path}: got {:?}",
            error.message
        );
    }
    let unknown_constant_key = errors_for(&with_catalog(&base, inline).replace(
        "title = \"Speed of light\"",
        "title = \"Speed of light\"\nextra = true",
    ));
    assert!(
        error_at(&unknown_constant_key, "catalog.constants[0].extra")
            .message
            .contains("unknown key")
    );
    let duplicate_slug =
        errors_for(&with_catalog(&base, inline).replace("slug = \"golden_ratio\"", "slug = \"c\""));
    assert!(error_at(&duplicate_slug, "catalog.constants[1].slug")
        .message
        .contains("duplicate catalog constant slug `c`"));

    let many_inline_entries = (0..=MAX_EXTERNAL_CATALOG_ENTRIES)
        .map(|index| {
            format!(
                "[[catalog.constants]]\nslug = \"c{index}\"\ntoken = \"t{index}\"\ntitle = \"T\"\ndescription = \"D\"\nvalue = \"1\"\naliases = []\n"
            )
        })
        .collect::<String>();
    let many_inline = format!("[catalog]\nkind = \"inline\"\n\n{many_inline_entries}");
    let loaded = load_manifest(&with_catalog(&base, &many_inline))
        .expect("inline catalogs keep their prior uncapped behavior");
    assert_eq!(
        loaded.catalog.expect("catalog").constants.len(),
        MAX_EXTERNAL_CATALOG_ENTRIES + 1
    );
}

#[test]
fn syntax_lowering_and_adapter_validation() {
    let base = toy_manifest_toml("toy");
    let default = load_manifest(&base).expect("default lowering");
    assert_eq!(default.syntax.lowering, LoweringKind::Manifest);
    assert_eq!(default.syntax.adapter, None);

    let invalid_lowering =
        errors_for(&base.replace("[syntax]\n", "[syntax]\nlowering = \"runtime\"\n"));
    assert!(error_at(&invalid_lowering, "syntax.lowering")
        .message
        .contains("unsupported lowering"));

    let missing_adapter =
        errors_for(&base.replace("[syntax]\n", "[syntax]\nlowering = \"builtin_adapter\"\n"));
    assert!(error_at(&missing_adapter, "syntax.adapter")
        .message
        .contains("missing required key `adapter`"));

    let invalid_adapter = errors_for(&base.replace(
        "[syntax]\n",
        "[syntax]\nlowering = \"builtin_adapter\"\nadapter = \"toy\"\n",
    ));
    assert!(error_at(&invalid_adapter, "syntax.adapter")
        .message
        .contains("invalid built-in lowering adapter"));

    let adapter_with_manifest =
        errors_for(&base.replace("[syntax]\n", "[syntax]\nadapter = \"sage\"\n"));
    assert!(error_at(&adapter_with_manifest, "syntax.adapter")
        .message
        .contains("only allowed when lowering"));

    let custom_builtin_adapter = errors_for(&base.replace(
        "[syntax]\n",
        "[syntax]\nlowering = \"builtin_adapter\"\nadapter = \"sage\"\n",
    ));
    assert!(error_at(&custom_builtin_adapter, "syntax.lowering")
        .message
        .contains("only built-in manifests"));

    let mismatched = errors_for(
        &QALCULATE_MANIFEST_TOML.replace("adapter = \"qalculate\"", "adapter = \"sage\""),
    );
    assert!(error_at(&mismatched, "syntax.adapter")
        .message
        .contains("does not match built-in backend id"));
}

fn write_user_manifest(config_dir: &Path, file: &str, source: &str) -> PathBuf {
    let dir = config_dir.join("manifests");
    std::fs::create_dir_all(&dir).expect("create manifests dir");
    let path = dir.join(file);
    std::fs::write(&path, source).expect("write user manifest");
    path
}

#[test]
fn registry_loads_builtins_descriptors_capabilities_metadata_and_sources() {
    let registry = BackendRegistry::builtins().expect("builtins registry");
    assert_eq!(registry.len(), 7);
    assert!(!registry.is_empty());
    assert!(registry.user_errors().is_empty());
    let manifests = registry.manifests();
    let ids: Vec<&str> = manifests.iter().map(|m| m.backend.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "sage",
            "sympy",
            "maxima",
            "qalculate",
            "pari_gp",
            "octave",
            "julia"
        ]
    );
    for (id, expected_descriptor) in [
        (BackendId::Sage, BackendDescriptor::sage()),
        (BackendId::SymPy, BackendDescriptor::sympy()),
        (BackendId::Maxima, BackendDescriptor::maxima()),
        (BackendId::Qalculate, BackendDescriptor::qalculate()),
        (BackendId::PariGp, BackendDescriptor::pari_gp()),
    ] {
        let manifest = registry.get(id).expect("builtin manifest");
        assert_eq!(registry.descriptor(id), Some(expected_descriptor.clone()));
        assert_eq!(
            registry.capabilities(id),
            Some(expected_descriptor.capabilities)
        );
        assert_eq!(
            registry.metadata(id).map(|meta| meta.id.as_str()),
            Some(id.as_str())
        );
        assert_eq!(registry.manifest_source(id), None);
        assert!(manifest.descriptor_matches(&expected_descriptor));
    }
    let octave = BackendId::custom("octave").expect("octave id");
    let octave_manifest = registry.get(octave).expect("octave builtin manifest");
    assert_eq!(octave_manifest.backend.display_name, "GNU Octave");
    let octave_descriptor = registry.descriptor(octave).expect("octave descriptor");
    assert_eq!(octave_descriptor.id, octave);
    assert_eq!(octave_descriptor.display_name, "GNU Octave");
    assert!(octave_manifest.descriptor_matches(&octave_descriptor));
    assert_eq!(
        registry.capabilities(octave),
        Some(octave_descriptor.capabilities)
    );
    assert_eq!(
        registry.metadata(octave).map(|meta| meta.id.as_str()),
        Some("octave")
    );
    assert_eq!(
        registry
            .metadata(octave)
            .map(|meta| meta.code_label.as_str()),
        Some("Octave")
    );
    assert_eq!(registry.manifest_source(octave), None);
    let julia = BackendId::custom("julia").expect("julia id");
    let julia_manifest = registry.get(julia).expect("julia builtin manifest");
    assert_eq!(julia_manifest.backend.display_name, "Julia");
    let julia_descriptor = registry.descriptor(julia).expect("julia descriptor");
    assert_eq!(julia_descriptor.id, julia);
    assert_eq!(julia_descriptor.display_name, "Julia");
    assert!(julia_manifest.descriptor_matches(&julia_descriptor));
    assert_eq!(
        registry.capabilities(julia),
        Some(julia_descriptor.capabilities)
    );
    assert_eq!(
        registry.metadata(julia).map(|meta| meta.id.as_str()),
        Some("julia")
    );
    assert_eq!(
        registry
            .metadata(julia)
            .map(|meta| meta.code_label.as_str()),
        Some("Julia")
    );
    assert_eq!(registry.manifest_source(julia), None);
    let custom = BackendId::custom("custom_missing").unwrap();
    assert_eq!(registry.get(custom), None);
    assert_eq!(registry.descriptor(custom), None);
    assert_eq!(registry.capabilities(custom), None);
    assert_eq!(registry.metadata(custom), None);
    assert_eq!(registry.manifest_source(custom), None);

    let missing_config = fresh_dir("registry-missing-config");
    let empty = BackendRegistry::load_from_config_dir(&missing_config).expect("missing dir ok");
    assert_eq!(empty.len(), 7);
    assert!(empty.user_errors().is_empty());
    drop(std::fs::remove_dir_all(&missing_config));
}

#[test]
fn registry_loads_custom_manifests_sorted_with_descriptor_and_source() {
    let config = fresh_dir("registry-custom");
    let b_path = write_user_manifest(
        &config,
        "b.toml",
        &toy_manifest_toml("custom_b").replace("toy_override", "custom_b_override"),
    );
    let a_path = write_user_manifest(
        &config,
        "a.toml",
        &toy_manifest_toml("custom_a").replace("toy_override", "custom_a_override"),
    );
    let registry = BackendRegistry::load_from_config_dir(&config).expect("load registry");
    assert!(
        registry.user_errors().is_empty(),
        "{:?}",
        registry.user_errors()
    );
    assert_eq!(registry.len(), 9);
    let ids: Vec<&str> = registry
        .manifests()
        .iter()
        .map(|manifest| manifest.backend.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec![
            "sage",
            "sympy",
            "maxima",
            "qalculate",
            "pari_gp",
            "octave",
            "julia",
            "custom_a",
            "custom_b"
        ]
    );
    let custom_a = BackendId::custom("custom_a").unwrap();
    let manifest = registry.get(custom_a).expect("custom_a loaded");
    assert_eq!(manifest.backend.display_name, "Toy CAS");
    let descriptor = registry.descriptor(custom_a).expect("custom descriptor");
    assert_eq!(descriptor.id, custom_a);
    assert_eq!(descriptor.display_name, "Toy CAS");
    assert!(manifest.descriptor_matches(&descriptor));
    assert_eq!(
        registry.capabilities(custom_a),
        Some(descriptor.capabilities)
    );
    assert_eq!(registry.manifest_source(custom_a), Some(a_path.as_path()));
    assert_eq!(
        registry.manifest_source(BackendId::custom("custom_b").unwrap()),
        Some(b_path.as_path())
    );
    assert_eq!(registry.metadata(custom_a).unwrap().code_label, "Toy");
    assert!(registry.manifest_source(BackendId::Sage).is_none());

    // Without manifest metadata, custom BackendId/descriptor fallback is
    // conservative and never panics.
    let fallback_descriptor = custom_a.descriptor();
    assert_eq!(fallback_descriptor.id, custom_a);
    assert_eq!(fallback_descriptor.display_name, "custom_a");
    let fallback_caps = BackendCapabilities::for_backend(custom_a);
    assert!(!fallback_caps.backend.is_builtin());
    assert_eq!(
        fallback_caps.cancellation_strategy,
        CancellationStrategy::None
    );
    for feature in BackendFeature::ALL {
        assert!(!fallback_caps.supports(feature));
    }
    assert_eq!(custom_a.display_name(), "custom_a");
    assert_eq!(custom_a.code_label(), "custom_a");
    assert_eq!(custom_a.as_str(), "custom_a");

    let again = BackendRegistry::load_from_config_dir(&config).expect("reload registry");
    assert_eq!(registry, again);
    let _ = std::fs::remove_dir_all(&config);
}

#[test]
fn registry_reports_reserved_duplicate_override_invalid_and_per_file_errors() {
    let config = fresh_dir("registry-errors");
    let reserved = write_user_manifest(
        &config,
        "a_reserved.toml",
        &toy_manifest_toml("sage").replace("toy_override", "reserved_override"),
    );
    let first = write_user_manifest(
        &config,
        "b_first.toml",
        &toy_manifest_toml("custom_dup").replace("toy_override", "dup_key_one"),
    );
    let duplicate = write_user_manifest(
        &config,
        "c_duplicate.toml",
        &toy_manifest_toml("custom_dup").replace("toy_override", "dup_key_two"),
    );
    let invalid = write_user_manifest(&config, "d_invalid.toml", &toy_manifest_toml("Bad ID"));
    let override_dup = write_user_manifest(
        &config,
        "e_override.toml",
        &toy_manifest_toml("custom_other").replace("toy_override", "dup_key_one"),
    );
    let valid = write_user_manifest(
        &config,
        "f_valid.toml",
        &toy_manifest_toml("custom_valid").replace("toy_override", "valid_override"),
    );

    let registry = BackendRegistry::load_from_config_dir(&config).expect("load registry");
    assert_eq!(registry.len(), 9);
    assert!(registry
        .get(BackendId::custom("custom_dup").unwrap())
        .is_some());
    assert!(registry
        .get(BackendId::custom("custom_valid").unwrap())
        .is_some());
    assert!(registry
        .get(BackendId::custom("custom_other").unwrap())
        .is_none());
    assert_eq!(
        registry.manifest_source(BackendId::custom("custom_valid").unwrap()),
        Some(valid.as_path())
    );

    let error_files: Vec<PathBuf> = registry
        .user_errors()
        .iter()
        .map(|error| error.file.clone())
        .collect();
    assert_eq!(
        error_files,
        vec![reserved, duplicate, invalid, override_dup]
    );
    assert!(registry.user_errors()[0]
        .errors
        .iter()
        .any(|error| error.path == "backend.id"
            && error.message.contains("reserved by a built-in manifest")));
    assert!(registry.user_errors()[1]
        .errors
        .iter()
        .any(|error| error.path == "backend.id"
            && error.message.contains("duplicate backend id `custom_dup`")));
    assert!(registry.user_errors()[2]
        .errors
        .iter()
        .any(|error| error.path == "backend.id"));
    assert!(registry.user_errors()[3]
        .errors
        .iter()
        .any(|error| error.path == "backend.override_key"
            && error
                .message
                .contains("override_key `dup_key_one` is already used")));
    assert_eq!(
        registry.manifest_source(BackendId::custom("custom_dup").unwrap()),
        Some(first.as_path())
    );

    let again = BackendRegistry::load_from_config_dir(&config).expect("reload registry");
    assert_eq!(registry, again);
    let _ = std::fs::remove_dir_all(&config);
}

#[test]
fn registry_reserves_all_builtin_manifest_ids_including_octave() {
    let config = fresh_dir("registry-reserved-octave");
    let reserved = write_user_manifest(
        &config,
        "octave.toml",
        &toy_manifest_toml("octave").replace("toy_override", "user_octave_override"),
    );
    let registry = BackendRegistry::load_from_config_dir(&config).expect("load registry");
    assert_eq!(registry.len(), 7);
    assert_eq!(
        registry
            .get(BackendId::custom("octave").unwrap())
            .expect("builtin octave stays loaded")
            .backend
            .id,
        "octave"
    );
    assert_eq!(
        registry.manifest_source(BackendId::custom("octave").unwrap()),
        None
    );
    assert_eq!(registry.user_errors().len(), 1);
    assert_eq!(registry.user_errors()[0].file, reserved);
    assert!(registry.user_errors()[0]
        .errors
        .iter()
        .any(|error| error.path == "backend.id"
            && error.message.contains("reserved by a built-in manifest")));
    let _ = std::fs::remove_dir_all(&config);
}

#[test]
fn registry_reserves_builtin_julia_manifest_id() {
    let config = fresh_dir("registry-reserved-julia");
    let reserved = write_user_manifest(
        &config,
        "julia.toml",
        &toy_manifest_toml("julia").replace("toy_override", "user_julia_override"),
    );
    let registry = BackendRegistry::load_from_config_dir(&config).expect("load registry");
    assert_eq!(registry.len(), 7);
    assert_eq!(
        registry
            .get(BackendId::custom("julia").unwrap())
            .expect("builtin julia stays loaded")
            .backend
            .id,
        "julia"
    );
    assert_eq!(
        registry.manifest_source(BackendId::custom("julia").unwrap()),
        None
    );
    assert_eq!(registry.user_errors().len(), 1);
    assert_eq!(registry.user_errors()[0].file, reserved);
    assert!(registry.user_errors()[0]
        .errors
        .iter()
        .any(|error| error.path == "backend.id"
            && error.message.contains("reserved by a built-in manifest")));
    let _ = std::fs::remove_dir_all(&config);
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

fn rich_lowering_manifest_toml(id: &str) -> String {
    r#"schema_version = 2

[backend]
id = "__ID__"
display_name = "Rich CAS"
code_label = "Rich"
error_label = "Rich error"
raw_code_label = "raw rich"
thread_prefix = "rich"
override_key = "rich_override"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "json_lines"
command = ["/bin/true"]
startup_timeout_secs = 5

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = true
exact_rationals = true
calculus = true
matrices = true
solve = true
odes = true
pdes = true
vectors = true
complex = true
combinatorics = true
distributions = true
statistics = true
transforms = true
units_conversions = true
physical_constants = true
plots = true
raw_code = true
session_assignments = true
replay = true
advanced_helpers = true

[syntax]
raw_prefix = "rich:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "phys('{name}')"
derivative_template = "diff({expr}, {var})"
integral_indefinite_template = "integrate({expr}, {var})"
integral_definite_template = "integrate({expr}, {var}, {lower}, {upper})"
limit_template = "limit({expr}, {var}, {target})"
sum_template = "sum({expr}, {var}, {lower}, {upper})"
product_template = "prod({expr}, {var}, {lower}, {upper})"
taylor_template = "taylor({expr}, {var}, {point}, {order})"
nint_template = "nint({expr}, {var}, {lower}, {upper})"
find_root_template = "find_root({expr}, {var}, {lower}, {upper})"
nsolve_template = "nsolve({expr}, {var}, {guess})"
plot_template = "plot({expr}, {var}, {lower}, {upper})"
vector_template = "vec({args})"
matrix_template = "mat({rows})"
matrix_row_template = "[{cells}]"
equation_list_template = "eqs({equations})"
quantity_template = "q({value}, {unit})"
unit_quantity_template = "uq({unit})"
conversion_template = "conv({expr}, {target})"
conversion_base_template = "base({expr})"
prime_template = "prime({name}, {order}, {arg})"
ode_template = "ode({lhs}, {rhs}, {dependent}, {independent}, {order}, {conditions})"
pde_template = "pde({lhs}, {rhs}, {dependent}, {independents}, {order})"
transform_template = "{kind}({expr}, {source}, {target})"

[syntax.constants]
pi = "PI"
e = "E"

[syntax.functions]
sin = "sin({args})"
cos = "cos({args})"
exp = "exp({args})"
solve = "solve({args})"
mul2 = "mul({0}, {1})"
normal = "normal({args})"
mean = "mean({args})"
steps = "steps({args})"

[syntax.units]
m = "meter"
s = "second"
ft = "foot"
km = "kilometer"
celsius = "celsius"

[syntax.unit_aliases]
degC = "celsius"
"#
    .replace("__ID__", id)
}

fn parse_rich_manifest(id: &str) -> BackendManifest {
    load_manifest(&rich_lowering_manifest_toml(id)).expect("rich manifest validates")
}

#[test]
fn rich_manifest_lowers_numbers_operators_functions_constants_and_assignments() {
    let manifest = parse_rich_manifest("rich");
    assert_eq!(manifest.syntax.lowering, LoweringKind::Manifest);
    let lowering = ManifestLowering::new(manifest);

    assert_eq!(lowering.lower("1 + 2*3").expect("precedence").code, "1+2*3");
    assert_eq!(lowering.lower("(1 + 2)*3").expect("parens").code, "(1+2)*3");
    assert_eq!(
        lowering.lower("1 - (2 - 3)").expect("right assoc").code,
        "1-(2-3)"
    );
    assert_eq!(lowering.lower("2^3").expect("power").code, "2^3");
    assert_eq!(lowering.lower("x + pi").expect("constant").code, "x+PI");
    assert_eq!(lowering.lower("1.50").expect("decimal").code, "1.50");
    assert_eq!(lowering.lower("1/2").expect("division").code, "1/2");
    assert_eq!(lowering.lower("sin(x)").expect("function").code, "sin(x)");
    assert_eq!(
        lowering
            .lower("mul2(1, x)")
            .expect("positional function")
            .code,
        "mul(1, x)"
    );
    assert_eq!(
        lowering.lower("solve(x = 2)").expect("equation call").code,
        "solve(x==2)"
    );
    assert_eq!(lowering.lower("3!").expect("factorial").code, "fact(3)");
    assert_eq!(
        lowering.lower("#c").expect("physical constant").code,
        "phys('c')"
    );

    let assignment = lowering.lower("  x = sin(x)  ").expect("assignment");
    assert_eq!(assignment.input, "x = sin(x)");
    assert_eq!(assignment.display, "x := sin(x)");
    assert_eq!(assignment.code, "sin(x)");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );

    let constant = lowering.lower("phi = const").expect("constant declaration");
    assert_eq!(constant.display, "phi := const('phi')");
    assert_eq!(constant.code, "const('phi')");
    assert_eq!(
        constant.kind,
        CalculationKind::Constant { name: "phi".into() }
    );
}

#[test]
fn rich_manifest_lowers_calculus_solve_matrices_vectors_units_and_raw() {
    let lowering = ManifestLowering::new(parse_rich_manifest("rich"));

    for (input, expected) in [
        ("int x^2 dx", "integrate(x^2, x)"),
        ("int 0..1 x^2 dx", "integrate(x^2, x, 0, 1)"),
        ("d/dx sin(x)", "diff(sin(x), x)"),
        ("lim x->0 sin(x)/x", "limit(sin(x)/x, x, 0)"),
        ("sum 1/n^2, n=1..2", "sum(1/n^2, n, 1, 2)"),
        ("prod 1/n, n=1..2", "prod(1/n, n, 1, 2)"),
        ("taylor(exp(x), x=0, 3)", "taylor(exp(x), x, 0, 3)"),
        ("nint(sin(x), x=0..pi)", "nint(sin(x), x, 0, PI)"),
        ("find_root(x^2 - 2, x=0..2)", "find_root(x^2-2, x, 0, 2)"),
        ("nsolve(cos(x) = x, x=0.7)", "nsolve(cos(x)==x, x, 0.7)"),
        ("plot(sin(x), x=-5..5)", "plot(sin(x), x, -5, 5)"),
        ("[1, 2, 3]", "vec(1, 2, 3)"),
        ("[[1, 2], [3, 4]]", "mat([1, 2], [3, 4])"),
        (
            "solve([x+y=3, x-y=1], [x,y])",
            "solve(eqs(x+y==3, x-y==1), [x, y])",
        ),
        ("5 m", "q(5, meter)"),
        ("unit(ft)", "uq(foot)"),
        ("5 m to ft", "conv(q(5, meter), foot)"),
        ("5 m to base", "base(q(5, meter))"),
        ("25 °C", "q(25, celsius)"),
        ("5 km", "q(5, kilometer)"),
        ("[1, 2, 3] × [4, 5, 6]", "cross(vec(1, 2, 3), vec(4, 5, 6))"),
        ("laplace(exp(-a*t), t, s)", "laplace(exp(-a*t), t, s)"),
    ] {
        let lowered = lowering
            .lower(input)
            .unwrap_or_else(|diagnostics| panic!("{input}: {diagnostics:?}"));
        assert_eq!(lowered.code, expected, "{input}");
    }

    let plot = lowering
        .lower("plot(sin(x), x=-5..5)")
        .expect("plot lowers");
    assert_eq!(plot.code, "plot(sin(x), x, -5, 5)");
    assert_eq!(plot.kind, CalculationKind::Plot);

    let raw = lowering.lower("  rich: 1 + 2  ").expect("raw prefix");
    assert_eq!(raw.input, "rich: 1 + 2");
    assert_eq!(raw.latex, None);
    assert_eq!(raw.display, "1 + 2");
    assert_eq!(raw.code, "1 + 2");
    assert_eq!(raw.kind, CalculationKind::RawSage);
}

#[test]
fn rich_manifest_function_arity_errors_and_positioned_spans() {
    let lowering = ManifestLowering::new(parse_rich_manifest("rich"));

    let missing = lowering
        .lower("1 + mul2(2)")
        .expect_err("missing positional argument");
    assert!(missing[0]
        .message
        .contains("backend manifest error for Rich CAS"));
    assert!(missing[0].message.contains("requires argument 1"));
    let start = "1 + mul2(2)".find("mul2").unwrap();
    assert_eq!(missing[0].span.start, start);
    assert!(missing[0].span.end > start);

    let extra = lowering
        .lower("mul2(1, 2, 3)")
        .expect_err("extra positional argument");
    assert!(extra[0].message.contains("expects 2 argument(s)"));

    let unknown = lowering.lower("foo(x)").expect_err("unknown function");
    assert!(unknown[0]
        .message
        .contains("unsupported by Rich CAS backend"));
    assert!(unknown[0].message.contains("function `foo`"));
    assert_eq!(unknown[0].span, Span::new(0, "foo(x)".len()));

    let wrong_prefix = lowering
        .lower("sage: 1 + 1")
        .expect_err("mismatched raw prefix");
    assert!(wrong_prefix[0].message.contains("raw_prefix `rich:`"));
    assert_eq!(wrong_prefix[0].span, Span::new(0, "sage: 1 + 1".len()));
}

#[test]
fn rich_manifest_capability_disabled_diagnostics_precede_lowering() {
    let base = rich_lowering_manifest_toml("rich");
    let cases = [
        ("numeric_evaluation", "1.5", "numeric evaluation"),
        ("calculus", "int x dx", "calculus"),
        ("matrices", "[[1, 2], [3, 4]]", "matrices"),
        ("solve", "solve(x = 2)", "solving equations"),
        ("odes", "y' == k*y", "ODE solving"),
        ("pdes", "u_t + c*u_x == 0", "PDE solving"),
        ("vectors", "[1, 2, 3]", "vectors"),
        ("complex", "i^2", "complex numbers"),
        ("combinatorics", "3!", "combinatorics"),
        (
            "distributions",
            "normal(0, 1, x)",
            "probability distributions",
        ),
        ("statistics", "mean([1, 2])", "statistics"),
        ("transforms", "laplace(1, t, s)", "integral transforms"),
        ("units_conversions", "5 m", "units and conversions"),
        ("physical_constants", "#c", "physical constants catalog"),
        ("plots", "plot(sin(x), x=-5..5)", "plots"),
        ("raw_code", "rich: 1 + 1", "raw backend code"),
        ("session_assignments", "x = 4", "session assignments"),
        (
            "advanced_helpers",
            "steps(int x dx)",
            "advanced Sage-only helpers",
        ),
    ];

    for (capability, input, expected_label) in cases {
        let source = base.replace(
            &format!("{capability} = true"),
            &format!("{capability} = false"),
        );
        assert_ne!(source, base, "capability line not found: {capability}");
        let manifest = load_manifest(&source).expect("disabled-capability manifest validates");
        let lowering = ManifestLowering::new(manifest);
        let diagnostics = lowering
            .lower(input)
            .expect_err(&format!("{input} must be rejected with {capability}=false"));
        let diagnostic = &diagnostics[0];
        assert!(
            diagnostic
                .message
                .contains("unsupported by Rich CAS backend"),
            "{capability}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains(expected_label),
            "{capability}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("SageMath") && diagnostic.message.contains("Settings"),
            "{capability}: {}",
            diagnostic.message
        );
        assert!(
            diagnostic.span.end > diagnostic.span.start,
            "{capability}: {:?}",
            diagnostic.span
        );
    }

    // Expressions and assignments accept numeric_evaluation when symbolic
    // evaluation is disabled, and integer/division syntax accepts
    // numeric_evaluation when exact rationals are disabled.
    let numeric_only = base
        .replace("symbolic_evaluation = true", "symbolic_evaluation = false")
        .replace("exact_rationals = true", "exact_rationals = false");
    let numeric_lowering = ManifestLowering::new(
        load_manifest(&numeric_only).expect("numeric-only manifest validates"),
    );
    for (input, expected) in [
        ("1 + 2*3", "1+2*3"),
        ("3/4", "3/4"),
        ("1.5", "1.5"),
        ("x = 4", "4"),
        ("sin(pi/2)", "sin(PI/2)"),
    ] {
        assert_eq!(
            numeric_lowering
                .lower(input)
                .unwrap_or_else(|errors| panic!("{input}: {errors:?}"))
                .code,
            expected,
            "{input}"
        );
    }
    let constant = numeric_lowering
        .lower("phi = const")
        .expect_err("constant declarations still require symbolic_evaluation");
    assert!(constant[0]
        .message
        .contains("unsupported by Rich CAS backend"));
    assert!(constant[0].message.contains("symbolic evaluation"));
    assert!(constant[0].message.contains("SageMath"));
    assert!(constant[0].message.contains("Settings"));

    let no_evaluation = base
        .replace("symbolic_evaluation = true", "symbolic_evaluation = false")
        .replace("numeric_evaluation = true", "numeric_evaluation = false");
    let no_evaluation_lowering = ManifestLowering::new(
        load_manifest(&no_evaluation).expect("no-evaluation manifest validates"),
    );
    for input in ["x + 1", "x = 4"] {
        let errors = no_evaluation_lowering
            .lower(input)
            .expect_err("expression/assignment require an evaluation capability");
        assert!(errors[0]
            .message
            .contains("unsupported by Rich CAS backend"));
        assert!(
            errors[0].message.contains("symbolic evaluation"),
            "{input}: {:?}",
            errors[0].message
        );
        assert!(errors[0].message.contains("SageMath"));
        assert!(errors[0].message.contains("Settings"));
    }

    let no_exact_or_numeric = base
        .replace("numeric_evaluation = true", "numeric_evaluation = false")
        .replace("exact_rationals = true", "exact_rationals = false");
    let no_exact_lowering = ManifestLowering::new(
        load_manifest(&no_exact_or_numeric).expect("no-exact-or-numeric manifest validates"),
    );
    for input in ["1/2", "42"] {
        let errors = no_exact_lowering
            .lower(input)
            .expect_err("integer/division require exact or numeric capability");
        assert!(errors[0]
            .message
            .contains("unsupported by Rich CAS backend"));
        assert!(
            errors[0].message.contains("exact rationals"),
            "{input}: {:?}",
            errors[0].message
        );
        assert!(errors[0].message.contains("SageMath"));
        assert!(errors[0].message.contains("Settings"));
    }
    assert_eq!(
        no_exact_lowering
            .lower("x + y")
            .expect("symbolic evaluation still allows expressions")
            .code,
        "x+y"
    );
}

#[test]
fn rich_manifest_missing_templates_and_unknown_units_fail_cleanly() {
    let base = rich_lowering_manifest_toml("rich");
    for (field, input, construct) in [
        (
            "derivative_template = \"diff({expr}, {var})\"\n",
            "d/dx sin(x)",
            "derivatives",
        ),
        (
            "integral_indefinite_template = \"integrate({expr}, {var})\"\n",
            "int x dx",
            "indefinite integrals",
        ),
        (
            "integral_definite_template = \"integrate({expr}, {var}, {lower}, {upper})\"\n",
            "int 0..1 x dx",
            "definite integrals",
        ),
        ("vector_template = \"vec({args})\"\n", "[1, 2]", "vectors"),
        (
            "matrix_template = \"mat({rows})\"\n",
            "[[1, 2], [3, 4]]",
            "matrices",
        ),
        (
            "quantity_template = \"q({value}, {unit})\"\n",
            "5 m",
            "units and quantities",
        ),
        (
            "conversion_template = \"conv({expr}, {target})\"\n",
            "5 m to ft",
            "unit conversions",
        ),
    ] {
        assert!(base.contains(field), "missing fixture line: {field}");
        let source = base.replace(field, "");
        let manifest =
            load_manifest(&source).expect("manifest without optional template validates");
        let lowering = ManifestLowering::new(manifest);
        let diagnostics = lowering
            .lower(input)
            .expect_err("missing template must reject");
        assert!(
            diagnostics[0]
                .message
                .contains("unsupported by Rich CAS backend"),
            "{input}: {:?}",
            diagnostics[0]
        );
        assert!(
            diagnostics[0].message.contains(construct),
            "{input}: {:?}",
            diagnostics[0]
        );
        assert!(
            diagnostics[0].message.contains("backend manifest"),
            "{input}: {:?}",
            diagnostics[0]
        );
        assert!(diagnostics[0].span.end > diagnostics[0].span.start);
    }

    let without_meter = base.replace("m = \"meter\"\n", "");
    let manifest = load_manifest(&without_meter).expect("manifest without m mapping validates");
    let diagnostics = ManifestLowering::new(manifest)
        .lower("5 m")
        .expect_err("unmapped unit must reject");
    assert!(diagnostics[0]
        .message
        .contains("unit `m` is not mapped in the backend manifest"));
    assert!(diagnostics[0].message.contains("Rich CAS backend"));
}

#[test]
fn new_syntax_templates_and_unit_tables_validate_with_paths_and_spans() {
    let base = rich_lowering_manifest_toml("rich");

    for (needle, replacement, path, expected) in [
        (
            "derivative_template = \"diff({expr}, {var})\"",
            "derivative_template = \"diff({expr}, {wrong})\"",
            "syntax.derivative_template",
            "unknown template placeholder `{wrong}`",
        ),
        (
            "integral_definite_template = \"integrate({expr}, {var}, {lower}, {upper})\"",
            "integral_definite_template = \"integrate({expr}, {var}, {lower})\"",
            "syntax.integral_definite_template",
            "missing required placeholder `{upper}`",
        ),
        (
            "limit_template = \"limit({expr}, {var}, {target})\"",
            "limit_template = \"limit({expr}, {var}, {target})\\n\"",
            "syntax.limit_template",
            "control characters",
        ),
        (
            "taylor_template = \"taylor({expr}, {var}, {point}, {order})\"",
            "taylor_template = \"taylor({expr}, {var}, {point}, {order}, {extra})\"",
            "syntax.taylor_template",
            "unknown template placeholder `{extra}`",
        ),
        (
            "matrix_template = \"mat({rows})\"",
            "matrix_template = \"mat({cells})\"",
            "syntax.matrix_template",
            "unknown template placeholder `{cells}`",
        ),
        (
            "vector_template = \"vec({args})\"",
            "vector_template = \"vec({0})\"",
            "syntax.vector_template",
            "positional placeholder `{0}` is only allowed in function templates",
        ),
        (
            "m = \"meter\"",
            "\"bad unit\" = \"meter\"",
            "syntax.units.bad unit",
            "invalid unit token",
        ),
        (
            "m = \"meter\"",
            "m = \"\"",
            "syntax.units.m",
            "must not be empty",
        ),
        (
            "degC = \"celsius\"",
            "degC = \"bad unit\"",
            "syntax.unit_aliases.degC",
            "invalid unit token",
        ),
        (
            "[syntax.unit_aliases]",
            "[syntax.unit_prefixes]\nk = \"bad prefix\"\n\n[syntax.unit_aliases]",
            "syntax.unit_prefixes.k",
            "invalid unit token",
        ),
    ] {
        assert!(base.contains(needle), "fixture line missing: {needle}");
        let source = base.replace(needle, replacement);
        let errors = errors_for(&source);
        let error = error_at(&errors, path);
        assert!(
            error.message.contains(expected),
            "{path}: {}",
            error.message
        );
        assert!(error.line.is_some(), "{path}: missing line");
        assert!(error.column.is_some(), "{path}: missing column");
    }

    let units_block = "[syntax.units]\nm = \"meter\"\ns = \"second\"\nft = \"foot\"\nkm = \"kilometer\"\ncelsius = \"celsius\"\n";
    let aliases_block = "[syntax.unit_aliases]\ndegC = \"celsius\"\n";
    let without_unit_tables = base.replace(units_block, "").replace(aliases_block, "");
    assert_ne!(without_unit_tables, base);
    let not_table = errors_for(&without_unit_tables.replace(
        "raw_prefix = \"rich:\"",
        "raw_prefix = \"rich:\"\nunits = \"bad\"",
    ));
    let error = error_at(&not_table, "syntax.units");
    assert!(error.message.contains("expected `units` to be a table"));
    assert!(error.line.is_some());

    let alias_not_table = errors_for(&without_unit_tables.replace(
        "raw_prefix = \"rich:\"",
        "raw_prefix = \"rich:\"\nunit_aliases = \"bad\"",
    ));
    let error = error_at(&alias_not_table, "syntax.unit_aliases");
    assert!(error
        .message
        .contains("expected `unit_aliases` to be a table"));
    assert!(error.line.is_some());
}

#[test]
fn builtin_manifest_adapters_drive_production_lowering_dispatch() {
    let manifests = builtin_manifests().expect("builtins validate");
    assert_eq!(manifests.len(), 7);
    for manifest in &manifests {
        let id = manifest.backend_id().expect("builtin id");
        match manifest.syntax.lowering {
            LoweringKind::BuiltinAdapter => {
                let adapter = manifest.syntax.adapter.expect("builtin adapter");
                assert!(id.is_builtin());
                assert_eq!(adapter.backend_id(), id);
                assert_eq!(adapter.as_str(), manifest.backend.id);
                assert!(manifest
                    .capabilities
                    .matches(&BackendCapabilities::for_backend(id)));
                assert_eq!(
                    crate::cas::lower_with_adapter(adapter, "x^2 + 1")
                        .expect("adapter lowers")
                        .code,
                    crate::cas::lower_with_manifest(manifest, "x^2 + 1")
                        .expect("manifest dispatch lowers")
                        .code
                );
                assert_eq!(
                    crate::cas::lower_with_adapter(adapter, "x +")
                        .expect_err("adapter rejects invalid input")
                        .len(),
                    crate::cas::lower_with_manifest(manifest, "x +")
                        .expect_err("manifest dispatch rejects invalid input")
                        .len()
                );
            }
            LoweringKind::Manifest => {
                assert!(
                    id == BackendId::custom("octave").expect("octave id")
                        || id == BackendId::custom("julia").expect("julia id")
                );
                assert_eq!(manifest.syntax.adapter, None);
                assert!(!id.is_builtin());
                let descriptor = manifest.descriptor().expect("manifest descriptor");
                assert!(manifest.descriptor_matches(&descriptor));
                assert_eq!(
                    crate::cas::lower_with_manifest(manifest, "x^2 + 1")
                        .expect("manifest lowering works")
                        .code,
                    "x^2+1"
                );
                assert!(!crate::cas::lower_with_manifest(manifest, "x +")
                    .expect_err("manifest lowering rejects invalid input")
                    .is_empty());
                let errors = crate::cas::lower_with_manifest(manifest, "int x dx")
                    .expect_err("manifest capability diagnostics apply");
                assert!(errors[0]
                    .message
                    .contains(&format!("{} backend", manifest.backend.display_name)));
                assert!(errors[0].message.contains("SageMath"));
                assert!(errors[0].message.contains("Settings"));
            }
        }
    }

    let mut missing_adapter = load_manifest(SAGE_MANIFEST_TOML).expect("sage");
    missing_adapter.syntax.adapter = None;
    let diagnostics = crate::cas::lower_with_manifest(&missing_adapter, "1 + 1")
        .expect_err("missing adapter must fail cleanly");
    assert!(diagnostics[0]
        .message
        .contains("requires an `adapter` value"));
    assert!(diagnostics[0].message.contains("SageMath"));

    let mut mismatched = load_manifest(SAGE_MANIFEST_TOML).expect("sage");
    mismatched.syntax.adapter = Some(BuiltinAdapter::SymPy);
    let diagnostics = crate::cas::lower_with_manifest(&mismatched, "1 + 1")
        .expect_err("mismatched adapter must fail cleanly");
    assert!(diagnostics[0]
        .message
        .contains("does not match backend id `sage`"));
}

#[test]
fn builtin_manifest_core_lowering_parity_matches_runtime_adapters() {
    for manifest in builtin_manifests().expect("builtins validate") {
        let id = manifest.backend_id().expect("builtin id");
        let Some(adapter) = manifest.syntax.adapter else {
            assert_eq!(manifest.syntax.lowering, LoweringKind::Manifest);
            assert!(
                id == BackendId::custom("octave").expect("octave id")
                    || id == BackendId::custom("julia").expect("julia id")
            );
            continue;
        };
        assert_eq!(manifest.syntax.lowering, LoweringKind::BuiltinAdapter);
        let manifest_lowering = ManifestLowering::new(manifest.clone());
        let core_inputs = [
            "1 + 2*3",
            "(1 + 2)*3",
            "1 - (2 - 3)",
            "2^3",
            "sin(1)",
            "pi",
            "x = 4",
        ];
        for input in core_inputs {
            let from_manifest = manifest_lowering
                .lower(input)
                .unwrap_or_else(|errors| panic!("{id:?} {input}: {errors:?}"));
            let from_adapter = crate::cas::lower_with_adapter(adapter, input)
                .unwrap_or_else(|errors| panic!("{id:?} {input}: {errors:?}"));
            assert_eq!(from_manifest, from_adapter, "{id:?} parity for {input}");
        }
        if !matches!(id, BackendId::Qalculate | BackendId::PariGp) {
            let input = "phi = const";
            let from_manifest = manifest_lowering
                .lower(input)
                .unwrap_or_else(|errors| panic!("{id:?} {input}: {errors:?}"));
            let from_adapter = crate::cas::lower_with_adapter(adapter, input)
                .unwrap_or_else(|errors| panic!("{id:?} {input}: {errors:?}"));
            assert_eq!(from_manifest, from_adapter, "{id:?} parity for {input}");
        }
    }
}

#[test]
fn system_solve_variable_list_does_not_require_vectors_capability() {
    let source = rich_lowering_manifest_toml("rich").replace("vectors = true", "vectors = false");
    let manifest = load_manifest(&source).expect("vectors-disabled manifest validates");
    let lowering = ManifestLowering::new(manifest);

    let lowered = lowering
        .lower("solve([x+y=3, x-y=1], [x,y])")
        .expect("system solve variable list is syntax, not vector arithmetic");
    assert_eq!(lowered.code, "solve(eqs(x+y==3, x-y==1), [x, y])");

    let vector = lowering
        .lower("[1, 2, 3]")
        .expect_err("actual vector literals still require vectors capability");
    assert!(vector[0]
        .message
        .contains("unsupported by Rich CAS backend"));
    assert!(vector[0].message.contains("vectors"));

    let required = crate::cas::required_features_for_backend(
        "solve([x+y=3, x-y=1], [x,y])",
        BackendId::custom("rich").unwrap(),
    )
    .expect("classifier parses system solve");
    assert!(required.contains(&BackendFeature::Solve));
    assert!(!required.contains(&BackendFeature::Vectors));
}

#[test]
fn ode_and_pde_lowering_require_solve_capability_like_classifier() {
    let source = rich_lowering_manifest_toml("rich").replace("solve = true", "solve = false");
    let manifest = load_manifest(&source).expect("solve-disabled manifest validates");
    let lowering = ManifestLowering::new(manifest);
    let id = BackendId::custom("rich").unwrap();

    for input in ["y' == k*y", "y' == k*y, y(0) == 1", "u_t + c*u_x == 0"] {
        let diagnostics = lowering
            .lower(input)
            .expect_err("ODE/PDE equations require solve capability");
        assert!(
            diagnostics[0]
                .message
                .contains("unsupported by Rich CAS backend"),
            "{input}: {:?}",
            diagnostics[0]
        );
        assert!(
            diagnostics[0].message.contains("solving equations"),
            "{input}: {:?}",
            diagnostics[0]
        );
        let required = crate::cas::required_features_for_backend(input, id)
            .unwrap_or_else(|diags| panic!("{input}: {diags:?}"));
        assert!(
            required.contains(&BackendFeature::Solve),
            "{input}: classifier must require Solve, got {required:?}"
        );
    }
}

#[test]
fn ode_initial_conditions_are_capability_classified() {
    let required = crate::cas::required_features("y' == k*y, y(0.5) == 1")
        .expect("ODE with decimal initial condition parses");
    assert!(required.contains(&BackendFeature::Odes));
    assert!(required.contains(&BackendFeature::Solve));
    assert!(required.contains(&BackendFeature::NumericEvaluation));
}

#[test]
fn mapped_custom_function_requires_advanced_helpers_like_classifier() {
    let source = rich_lowering_manifest_toml("rich")
        .replace("advanced_helpers = true", "advanced_helpers = false");
    let manifest = load_manifest(&source).expect("advanced-disabled manifest validates");
    let id = manifest.backend_id().expect("custom id");
    let lowering = ManifestLowering::new(manifest);

    let diagnostics = lowering
        .lower("mul2(1, 2)")
        .expect_err("mapped non-family function requires advanced helpers");
    assert!(diagnostics[0]
        .message
        .contains("unsupported by Rich CAS backend"));
    assert!(diagnostics[0]
        .message
        .contains("advanced Sage-only helpers"));
    let required = crate::cas::required_features_for_backend("mul2(1, 2)", id)
        .expect("classifier parses mapped custom call");
    assert!(
        required.contains(&BackendFeature::AdvancedHelpers),
        "classifier must agree on AdvancedHelpers: {required:?}"
    );
}

#[test]
fn nsolve_capability_policy_matches_classifier() {
    // Custom manifests use Solve + NumericEvaluation.
    let source = rich_lowering_manifest_toml("rich").replace("solve = true", "solve = false");
    let manifest = load_manifest(&source).expect("solve-disabled manifest validates");
    let lowering = ManifestLowering::new(manifest);
    let diagnostics = lowering
        .lower("nsolve(cos(x) = x, x=0.7)")
        .expect_err("custom nsolve requires solve capability");
    assert!(diagnostics[0].message.contains("solving equations"));
    let custom_required = crate::cas::required_features_for_backend(
        "nsolve(cos(x) = x, x=0.7)",
        BackendId::custom("rich").unwrap(),
    )
    .expect("classifier parses custom nsolve");
    assert!(custom_required.contains(&BackendFeature::Solve));
    assert!(custom_required.contains(&BackendFeature::NumericEvaluation));

    // Maxima/Qalculate!/PARI/GP nsolve is classified as an advanced helper.
    for (toml, id) in [
        (MAXIMA_MANIFEST_TOML, BackendId::Maxima),
        (QALCULATE_MANIFEST_TOML, BackendId::Qalculate),
        (PARI_GP_MANIFEST_TOML, BackendId::PariGp),
    ] {
        let manifest = load_manifest(toml).expect("built-in manifest validates");
        let diagnostics = ManifestLowering::new(manifest)
            .lower("nsolve(cos(x) = x, x=0.7)")
            .expect_err("built-in nsolve advanced helper must be rejected");
        assert!(
            diagnostics[0]
                .message
                .contains("advanced Sage-only helpers"),
            "{id:?}: {:?}",
            diagnostics[0]
        );
        let required = crate::cas::required_features_for_backend("nsolve(cos(x) = x, x=0.7)", id)
            .expect("classifier parses builtin nsolve");
        assert!(
            required.contains(&BackendFeature::AdvancedHelpers),
            "{id:?}: {required:?}"
        );
    }
}

#[test]
fn unit_prefix_fallback_requires_safe_prefix_mapping_or_symbolic_base() {
    let base = rich_lowering_manifest_toml("rich");
    assert!(base.contains("km = \"kilometer\"\n"));

    // Without an explicit `km` mapping and without a prefix mapping, a mapped
    // word target ("meter") must not concatenate into nonsense (`cmeter`).
    let without_km = base.replace("km = \"kilometer\"\n", "");
    let manifest = load_manifest(&without_km).expect("manifest without km validates");
    let diagnostics = ManifestLowering::new(manifest)
        .lower("5 km")
        .expect_err("unsafe prefix concatenation must be rejected");
    assert!(diagnostics[0]
        .message
        .contains("unit `km` is not mapped in the backend manifest"));
    assert!(!diagnostics[0].message.contains("kmeter"));

    // Explicit prefix metadata maps symbol prefix -> target prefix.
    let with_prefixes = without_km.replace(
        "[syntax.unit_aliases]\ndegC = \"celsius\"\n",
        "[syntax.unit_aliases]\ndegC = \"celsius\"\n\n[syntax.unit_prefixes]\nk = \"kilo\"\nc = \"centi\"\n",
    );
    let manifest = load_manifest(&with_prefixes).expect("prefix manifest validates");
    let lowering = ManifestLowering::new(manifest);
    assert_eq!(
        lowering.lower("5 km").expect("kilo prefix fallback").code,
        "q(5, kilometer)"
    );
    assert_eq!(
        lowering.lower("5 cm").expect("centi prefix fallback").code,
        "q(5, centimeter)"
    );

    // Symbolic unit targets (`m` -> `m`) keep direct SI prefix concatenation
    // working without an extra prefix table.
    let symbolic = with_prefixes
        .replace("m = \"meter\"\n", "m = \"m\"\n")
        .replace("k = \"kilo\"\nc = \"centi\"\n", "");
    let manifest = load_manifest(&symbolic).expect("symbolic unit manifest validates");
    assert_eq!(
        ManifestLowering::new(manifest)
            .lower("5 cm")
            .expect("symbolic prefix fallback")
            .code,
        "q(5, cm)"
    );
}

fn oneshot_manifest_toml(id: &str, worker_extra: &str) -> String {
    format!(
        r#"schema_version = 2

[backend]
id = "{id}"
display_name = "Toy Oneshot"
code_label = "ToyOS"
error_label = "Toy Oneshot error"
raw_code_label = "raw toy oneshot"
thread_prefix = "toyos"
override_key = "{id}_override"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "oneshot_cli"
startup_timeout_secs = 5
external_script = "worker.sh"
{worker_extra}

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = true
exact_rationals = true
calculus = false
matrices = false
solve = false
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
raw_code = false
session_assignments = false
replay = false
advanced_helpers = false

[syntax]
raw_prefix = "toyos:"
assignment_template = "{{name}} := {{value}}"
constant_template = "const('{{name}}')"
call_template = "{{name}}({{args}})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({{lhs}}, {{rhs}})"
factorial_template = "fact({{expr}})"
physical_constant_template = "const('{{name}}')"

[syntax.constants]

[syntax.functions]
"#
    )
}

#[test]
fn oneshot_cli_manifest_parses_validated_declarative_config() {
    let extra = r#"input = "arg"
args = ["--batch"]
args_template = ["--eval", "{input}"]
timeout_secs = 7
working_dir = "work"
prelude = ["base = 10", "scale = 2"]
prelude_args = ["--prelude", "{prelude_file}"]
line_endings = "crlf"
output_framing = "markers"
begin_marker = "<<<"
end_marker = ">>>"
stderr_is_error = false
error_exit_codes = [1, 2]

[[worker.output_rules]]
kind = "trim"

[[worker.output_rules]]
kind = "strip_prefix"
pattern = "ans:"

[[worker.output_rules]]
kind = "strip_suffix"
pattern = ";"

[[worker.output_rules]]
kind = "replace"
pattern = "px"
replacement = "pt"

[[worker.output_rules]]
kind = "regex_replace"
pattern = "([0-9]+)pt"
replacement = "$1 unit"
"#;
    let manifest = load_manifest(&oneshot_manifest_toml("toy_oneshot", extra))
        .expect("valid oneshot manifest");
    assert_eq!(manifest.worker.protocol, WorkerProtocol::OneshotCli);
    let oneshot = manifest.worker.oneshot.expect("oneshot parsed");
    assert_eq!(oneshot.input, OneshotInputMode::Arg);
    assert_eq!(
        oneshot.args_template.as_deref(),
        Some(&["--eval".to_string(), "{input}".to_string()][..])
    );
    assert_eq!(oneshot.timeout_secs, 7);
    assert_eq!(oneshot.working_dir.as_deref(), Some("work"));
    assert_eq!(oneshot.prelude, vec!["base = 10", "scale = 2"]);
    assert_eq!(
        oneshot.prelude_args.as_deref(),
        Some(&["--prelude".to_string(), "{prelude_file}".to_string()][..])
    );
    assert_eq!(oneshot.line_endings, OneshotLineEndings::Crlf);
    assert_eq!(
        oneshot.output_framing,
        OutputFraming::Markers {
            begin: "<<<".to_string(),
            end: ">>>".to_string()
        }
    );
    assert!(!oneshot.stderr_is_error);
    assert_eq!(oneshot.error_exit_codes, vec![1, 2]);
    assert_eq!(
        oneshot.output_rules,
        vec![
            NormalizationRule::Trim,
            NormalizationRule::StripPrefix("ans:".to_string()),
            NormalizationRule::StripSuffix(";".to_string()),
            NormalizationRule::Replace {
                pattern: "px".to_string(),
                replacement: "pt".to_string()
            },
            NormalizationRule::RegexReplace {
                pattern: "([0-9]+)pt".to_string(),
                replacement: "$1 unit".to_string()
            },
        ]
    );

    let stdin_default = load_manifest(&oneshot_manifest_toml(
        "toy_oneshot_stdin",
        "input = \"stdin\"\n",
    ))
    .expect("stdin defaults");
    let config = stdin_default.worker.oneshot.expect("oneshot parsed");
    assert_eq!(config.input, OneshotInputMode::Stdin);
    assert_eq!(config.timeout_secs, 30);
    assert_eq!(config.line_endings, OneshotLineEndings::Lf);
    assert_eq!(config.output_framing, OutputFraming::WholeStdout);
    assert!(config.stderr_is_error);
    assert!(config.error_exit_codes.is_empty());
    assert!(config.output_rules.is_empty());
    assert!(config.args_template.is_none());
}

#[test]
fn oneshot_cli_validation_rejects_unsafe_or_conflicting_fields_with_spans() {
    let cases: Vec<(String, &str, &str)> = vec![
        (
            oneshot_manifest_toml("toy_oneshot_missing_input", ""),
            "worker.input",
            "missing required key",
        ),
        (
            oneshot_manifest_toml("toy_oneshot_bad_input", "input = \"file\"\n"),
            "worker.input",
            "unsupported oneshot input mode",
        ),
        (
            oneshot_manifest_toml("toy_oneshot_arg_missing_template", "input = \"arg\"\n"),
            "worker.args_template",
            "requires `args_template`",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_arg_no_placeholder",
                "input = \"arg\"\nargs_template = [\"--eval\", \"2+2\"]\n",
            ),
            "worker.args_template",
            "exactly once",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_arg_two_placeholders",
                "input = \"arg\"\nargs_template = [\"{input}\", \"{input}\"]\n",
            ),
            "worker.args_template",
            "exactly once",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_unknown_placeholder",
                "input = \"arg\"\nargs_template = [\"--{expr}\"]\n",
            ),
            "worker.args_template[0]",
            "unknown template placeholder",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_shell_interpolation",
                "input = \"arg\"\nargs_template = [\"$(echo {input})\"]\n",
            ),
            "worker.args_template[0]",
            "shell interpolation",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_empty_template",
                "input = \"arg\"\nargs_template = [\"\"]\n",
            ),
            "worker.args_template[0]",
            "must not be empty",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_stdin_template",
                "input = \"stdin\"\nargs_template = [\"{input}\"]\n",
            ),
            "worker.args_template",
            "only allowed when worker.input = \"arg\"",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_timeout_zero",
                "input = \"stdin\"\ntimeout_secs = 0\n",
            ),
            "worker.timeout_secs",
            "positive integer",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_timeout_negative",
                "input = \"stdin\"\ntimeout_secs = -3\n",
            ),
            "worker.timeout_secs",
            "positive integer",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_abs_dir",
                "input = \"stdin\"\nworking_dir = \"/tmp\"\n",
            ),
            "worker.working_dir",
            "relative to the manifest directory",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_parent_dir",
                "input = \"stdin\"\nworking_dir = \"../outside\"\n",
            ),
            "worker.working_dir",
            "parent, or root",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_cur_dir",
                "input = \"stdin\"\nworking_dir = \"./sub\"\n",
            ),
            "worker.working_dir",
            "parent, or root",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_prelude_args_no_prelude",
                "input = \"stdin\"\nprelude_args = [\"--prelude\", \"{prelude_file}\"]\n",
            ),
            "worker.prelude_args",
            "requires a non-empty `prelude`",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_prelude_args_missing_placeholder",
                "input = \"stdin\"\nprelude = [\"x = 1\"]\nprelude_args = [\"--prelude\"]\n",
            ),
            "worker.prelude_args",
            "exactly once",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_bad_line_endings",
                "input = \"stdin\"\nline_endings = \"cr\"\n",
            ),
            "worker.line_endings",
            "unsupported line_endings",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_bad_framing",
                "input = \"stdin\"\noutput_framing = \"tail\"\n",
            ),
            "worker.output_framing",
            "unsupported output_framing",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_markers_missing",
                "input = \"stdin\"\noutput_framing = \"markers\"\nbegin_marker = \"BEGIN\"\n",
            ),
            "worker.output_framing",
            "requires both",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_markers_same",
                "input = \"stdin\"\noutput_framing = \"markers\"\nbegin_marker = \"X\"\nend_marker = \"X\"\n",
            ),
            "worker.output_framing",
            "must differ",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_marker_with_whole",
                "input = \"stdin\"\nbegin_marker = \"BEGIN\"\n",
            ),
            "worker.begin_marker",
            "only allowed when worker.output_framing = \"markers\"",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_bad_stderr_bool",
                "input = \"stdin\"\nstderr_is_error = \"yes\"\n",
            ),
            "worker.stderr_is_error",
            "expected `stderr_is_error` to be a boolean",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_exit_not_array",
                "input = \"stdin\"\nerror_exit_codes = 1\n",
            ),
            "worker.error_exit_codes",
            "array of integers",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_exit_zero",
                "input = \"stdin\"\nerror_exit_codes = [0]\n",
            ),
            "worker.error_exit_codes[0]",
            "between 1 and 255",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_exit_large",
                "input = \"stdin\"\nerror_exit_codes = [256]\n",
            ),
            "worker.error_exit_codes[0]",
            "between 1 and 255",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_exit_dup",
                "input = \"stdin\"\nerror_exit_codes = [2, 2]\n",
            ),
            "worker.error_exit_codes[1]",
            "duplicate error exit code",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_bad_rule",
                "input = \"stdin\"\n\n[[worker.output_rules]]\nkind = \"explode\"\n",
            ),
            "worker.output_rules[0].kind",
            "unsupported output rule kind",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_rule_missing_pattern",
                "input = \"stdin\"\n\n[[worker.output_rules]]\nkind = \"strip_prefix\"\n",
            ),
            "worker.output_rules[0].pattern",
            "requires `pattern`",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_rule_bad_regex",
                "input = \"stdin\"\n\n[[worker.output_rules]]\nkind = \"regex_replace\"\npattern = \"(bad\"\n",
            ),
            "worker.output_rules[0].pattern",
            "unclosed",
        ),
        (
            oneshot_manifest_toml(
                "toy_oneshot_rule_extra_field",
                "input = \"stdin\"\n\n[[worker.output_rules]]\nkind = \"trim\"\npattern = \"x\"\n",
            ),
            "worker.output_rules[0].pattern",
            "not allowed for kind = \"trim\"",
        ),
    ];
    for (source, path, message) in cases {
        let errors = errors_for(&source);
        let error = error_at(&errors, path);
        assert!(
            error.message.contains(message),
            "{path}: expected {:?}, got {:?}",
            message,
            error.message
        );
        assert!(
            error.line.is_some() && error.column.is_some(),
            "{path}: missing source span: {error:?}"
        );
    }

    let embedded = oneshot_manifest_toml("toy_oneshot_embedded", "input = \"stdin\"\n").replace(
        "external_script = \"worker.sh\"\n",
        "embedded_script = \"worker.py\"\n",
    );
    let errors = errors_for(&embedded);
    assert!(error_at(&errors, "worker.embedded_script")
        .message
        .contains("not supported when worker.protocol = \"oneshot_cli\""));

    let both = oneshot_manifest_toml("toy_oneshot_both", "input = \"stdin\"\n").replace(
        "external_script = \"worker.sh\"\n",
        "external_script = \"worker.sh\"\ncommand = [\"/bin/true\"]\n",
    );
    let errors = errors_for(&both);
    assert!(error_at(&errors, "worker")
        .message
        .contains("ambiguous worker entry point"));

    let no_entry = oneshot_manifest_toml("toy_oneshot_no_entry", "input = \"stdin\"\n")
        .replace("external_script = \"worker.sh\"\n", "");
    let errors = errors_for(&no_entry);
    assert!(error_at(&errors, "worker")
        .message
        .contains("missing worker entry point"));

    let json_with_oneshot_field = toy_manifest_toml("toy_oneshot_field_on_json").replace(
        "args = [\"--stdio\"]\n",
        "args = [\"--stdio\"]\ninput = \"stdin\"\n",
    );
    let errors = errors_for(&json_with_oneshot_field);
    assert!(error_at(&errors, "worker.input")
        .message
        .contains("only allowed when worker.protocol = \"oneshot_cli\""));
}

#[test]
fn oneshot_cli_rejects_dishonest_capability_and_catalog_configuration() {
    let base = oneshot_manifest_toml("toy_oneshot_caps", "input = \"stdin\"\n");
    let assignment_source =
        base.replace("session_assignments = false", "session_assignments = true");
    let errors = errors_for(&assignment_source);
    assert!(error_at(&errors, "capabilities.session_assignments")
        .message
        .contains("must be false for the stateless oneshot_cli"));
    let replay_source = base.replace("replay = false", "replay = true");
    let errors = errors_for(&replay_source);
    assert!(error_at(&errors, "capabilities.replay")
        .message
        .contains("must be false for the stateless oneshot_cli"));
    let cancel_source = base.replace(
        "cancellation_strategy = \"none\"",
        "cancellation_strategy = \"kill_and_replay\"",
    );
    let errors = errors_for(&cancel_source);
    assert!(error_at(&errors, "capabilities.cancellation_strategy")
        .message
        .contains("must be \"none\" for the stateless oneshot_cli"));
    let worker_catalog = with_catalog(&base, "[catalog]\nkind = \"worker\"");
    let errors = errors_for(&worker_catalog);
    assert!(error_at(&errors, "catalog.kind")
        .message
        .contains("not supported with worker.protocol = \"oneshot_cli\""));

    // Inline/external catalogs remain allowed for oneshot manifests.
    let inline = load_manifest(&with_catalog(
        &base,
        "[catalog]\nkind = \"inline\"\n\n[[catalog.constants]]\nslug = \"c\"\ntoken = \"#c\"\ntitle = \"C\"\ndescription = \"Speed\"\nvalue = \"299\"\naliases = []\n",
    ))
    .expect("oneshot inline catalog");
    assert_eq!(inline.catalog.unwrap().kind, CatalogKind::Inline);
}

#[test]
fn catalog_external_manifest_validation_and_loading_are_safe() {
    let base = toy_manifest_toml("toy_external");
    let manifest = load_manifest(&with_catalog(
        &base,
        "[catalog]\nkind = \"external\"\npath = \"data/constants.json\"",
    ))
    .expect("external path syntax validates without file access");
    let catalog = manifest.catalog.expect("catalog parsed");
    assert_eq!(catalog.kind, CatalogKind::External);
    assert_eq!(catalog.path.as_deref(), Some("data/constants.json"));
    assert!(catalog.constants.is_empty());

    for (block, path, message) in [
        (
            "[catalog]\nkind = \"external\"",
            "catalog.path",
            "missing required key",
        ),
        (
            "[catalog]\nkind = \"external\"\npath = \"/tmp/constants.json\"",
            "catalog.path",
            "relative to the manifest directory",
        ),
        (
            "[catalog]\nkind = \"external\"\npath = \"../constants.json\"",
            "catalog.path",
            "parent, or root",
        ),
        (
            "[catalog]\nkind = \"external\"\npath = \"./constants.json\"",
            "catalog.path",
            "parent, or root",
        ),
        (
            "[catalog]\nkind = \"external\"\npath = \"constants.txt\"",
            "catalog.path",
            "must end with `.toml` or `.json`",
        ),
    ] {
        let errors = errors_for(&with_catalog(&base, block));
        let error = error_at(&errors, path);
        assert!(
            error.message.contains(message),
            "{path}: expected {message:?}, got {:?}",
            error.message
        );
        assert!(error.line.is_some() && error.column.is_some());
    }
    let constants_on_external = errors_for(&with_catalog(
        &base,
        "[catalog]\nkind = \"external\"\npath = \"constants.json\"\n\n[[catalog.constants]]\nslug = \"c\"",
    ));
    assert!(error_at(&constants_on_external, "catalog.constants")
        .message
        .contains("only allowed when catalog.kind = \"inline\""));
    let path_on_inline = errors_for(&with_catalog(
        &base,
        "[catalog]\nkind = \"inline\"\npath = \"constants.json\"",
    ));
    assert!(error_at(&path_on_inline, "catalog.path")
        .message
        .contains("only allowed when catalog.kind = \"external\""));

    let dir = fresh_dir("external-catalog");
    std::fs::create_dir_all(dir.join("data")).expect("create data dir");
    let manifest_path = dir.join("toy.toml");
    std::fs::write(
        &manifest_path,
        with_catalog(
            &base,
            "[catalog]\nkind = \"external\"\npath = \"data/constants.json\"",
        ),
    )
    .expect("write manifest");
    let json = r##"{
      "constants": [
        {
          "slug": "c",
          "token": "#c",
          "title": "Speed of light",
          "description": "Speed of light in vacuum",
          "value": "299792458",
          "units": "m s^-1",
          "aliases": ["speed_of_light"],
          "physical": true,
          "category": "physical",
          "latex": "c",
          "provenance": "JSON catalog"
        },
        {
          "slug": "golden_ratio",
          "token": "golden_ratio",
          "title": "Golden ratio",
          "description": "Golden ratio",
          "value": "1.618",
          "aliases": [],
          "physical": false,
          "category": "mathematical"
        }
      ]
    }"##;
    std::fs::write(dir.join("data/constants.json"), json).expect("write json catalog");
    let loaded =
        crate::cas::manifest::load_manifest_file(&manifest_path).expect("json catalog loads");
    let catalog = loaded.catalog.expect("catalog");
    assert_eq!(catalog.constants.len(), 2);
    assert_eq!(catalog.constants[0].slug, "c");
    assert!(catalog.constants[0].physical);
    assert_eq!(catalog.constants[0].category.as_deref(), Some("physical"));
    assert_eq!(catalog.constants[0].units.as_deref(), Some("m s^-1"));
    assert_eq!(
        catalog.constants[0].provenance.as_deref(),
        Some("JSON catalog")
    );
    assert_eq!(catalog.constants[1].slug, "golden_ratio");
    assert_eq!(
        catalog.constants[1].category.as_deref(),
        Some("mathematical")
    );

    // TOML external metadata uses the same entry schema and validation.
    std::fs::write(
        dir.join("data/constants.toml"),
        r#"[[constants]]
slug = "h"
token = "h"
title = "Planck"
description = "Planck constant"
value = "6.626"
units = "J s"
physical = true
category = "physical"
aliases = ["planck"]
provenance = "TOML catalog"
"#,
    )
    .expect("write toml catalog");
    let toml_manifest = with_catalog(
        &base
            .replace("toy_external", "toy_external_toml")
            .replace("toy_override", "toy_external_toml_override"),
        "[catalog]\nkind = \"external\"\npath = \"data/constants.toml\"",
    );
    let toml_path = dir.join("toy_toml.toml");
    std::fs::write(&toml_path, toml_manifest).expect("write toml manifest");
    let loaded = crate::cas::manifest::load_manifest_file(&toml_path).expect("toml catalog loads");
    assert_eq!(loaded.catalog.unwrap().constants[0].slug, "h");

    // Missing, malformed, invalid entry, oversized, and traversal files fail
    // per manifest with catalog.path diagnostics and never execute anything.
    let missing_path = dir.join("missing.toml");
    std::fs::write(
        &missing_path,
        with_catalog(
            &base
                .replace("toy_external", "toy_missing")
                .replace("toy_override", "toy_missing_override"),
            "[catalog]\nkind = \"external\"\npath = \"data/nope.json\"",
        ),
    )
    .expect("write missing manifest");
    let err = crate::cas::manifest::load_manifest_file(&missing_path).expect_err("missing file");
    assert_eq!(err.errors[0].path, "catalog.path");
    assert!(err.errors[0].message.contains("cannot be resolved"));

    let bad_json_path = dir.join("bad_json.toml");
    std::fs::write(
        &bad_json_path,
        with_catalog(
            &base
                .replace("toy_external", "toy_bad")
                .replace("toy_override", "toy_bad_override"),
            "[catalog]\nkind = \"external\"\npath = \"data/bad.json\"",
        ),
    )
    .expect("write bad json manifest");
    std::fs::write(dir.join("data/bad.json"), "{ not json").expect("write bad json");
    let err = crate::cas::manifest::load_manifest_file(&bad_json_path).expect_err("malformed json");
    assert_eq!(err.errors[0].path, "catalog.path");
    assert!(err.errors[0].message.contains("malformed JSON"));

    std::fs::write(
        dir.join("data/bad.json"),
        r#"{"constants":[{"slug":"bad slug","token":"x","title":"T","description":"D","value":"1","aliases":[],"unknown":true}]}"#,
    )
    .expect("write invalid entry json");
    let err =
        crate::cas::manifest::load_manifest_file(&bad_json_path).expect_err("invalid json entry");
    assert!(err.errors.iter().all(|error| error.path == "catalog.path"));
    assert!(err
        .errors
        .iter()
        .any(|error| error.message.contains("slug")));
    assert!(err
        .errors
        .iter()
        .any(|error| error.message.contains("unknown key")));

    let oversized = format!(
        "{{\"constants\":[]}}//{}",
        "x".repeat(MAX_EXTERNAL_CATALOG_BYTES as usize)
    );
    std::fs::write(dir.join("data/oversized.json"), oversized).expect("write oversized");
    let oversized_path = dir.join("oversized.toml");
    std::fs::write(
        &oversized_path,
        with_catalog(
            &base
                .replace("toy_external", "toy_big")
                .replace("toy_override", "toy_big_override"),
            "[catalog]\nkind = \"external\"\npath = \"data/oversized.json\"",
        ),
    )
    .expect("write oversized manifest");
    let err = crate::cas::manifest::load_manifest_file(&oversized_path).expect_err("oversized");
    assert!(err.errors[0].message.contains("maximum is"));

    #[cfg(unix)]
    {
        let outside_dir = fresh_dir("external-catalog-outside");
        let outside = outside_dir.join("outside.json");
        std::fs::write(&outside, json).expect("write outside catalog");
        std::os::unix::fs::symlink(&outside, dir.join("data/link.json")).expect("symlink");
        let link_manifest = dir.join("link.toml");
        std::fs::write(
            &link_manifest,
            with_catalog(
                &base
                    .replace("toy_external", "toy_link")
                    .replace("toy_override", "toy_link_override"),
                "[catalog]\nkind = \"external\"\npath = \"data/link.json\"",
            ),
        )
        .expect("write symlink manifest");
        let err =
            crate::cas::manifest::load_manifest_file(&link_manifest).expect_err("symlink escape");
        assert!(err.errors[0]
            .message
            .contains("escapes the manifest directory"));
        let _ = std::fs::remove_dir_all(&outside_dir);
    }

    let too_many_entries = (0..=MAX_EXTERNAL_CATALOG_ENTRIES)
        .map(|index| {
            format!(
                "{{\"slug\":\"c{index}\",\"token\":\"t{index}\",\"title\":\"T\",\"description\":\"D\",\"value\":\"1\",\"aliases\":[]}}"
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let too_many = format!("{{\"constants\":[{too_many_entries}]}}");
    std::fs::write(dir.join("data/many.json"), too_many).expect("write many");
    let many_path = dir.join("many.toml");
    std::fs::write(
        &many_path,
        with_catalog(
            &base
                .replace("toy_external", "toy_many")
                .replace("toy_override", "toy_many_override"),
            "[catalog]\nkind = \"external\"\npath = \"data/many.json\"",
        ),
    )
    .expect("write many manifest");
    let err = crate::cas::manifest::load_manifest_file(&many_path).expect_err("too many");
    assert!(err.errors[0].message.contains("maximum is"));

    let too_many_toml = (0..=MAX_EXTERNAL_CATALOG_ENTRIES)
        .map(|index| {
            format!(
                "[[constants]]\nslug = \"t{index}\"\ntoken = \"t{index}\"\ntitle = \"T\"\ndescription = \"D\"\nvalue = \"1\"\naliases = []\n"
            )
        })
        .collect::<String>();
    std::fs::write(dir.join("data/many.toml"), too_many_toml).expect("write many toml");
    let many_toml_path = dir.join("many_toml.toml");
    std::fs::write(
        &many_toml_path,
        with_catalog(
            &base
                .replace("toy_external", "toy_many_toml")
                .replace("toy_override", "toy_many_toml_override"),
            "[catalog]\nkind = \"external\"\npath = \"data/many.toml\"",
        ),
    )
    .expect("write many toml manifest");
    let err = crate::cas::manifest::load_manifest_file(&many_toml_path)
        .expect_err("too many toml entries");
    assert!(err.errors[0].message.contains("maximum is"));

    // Registry surfaces a bad external metadata file as a per-file error while
    // keeping other valid user manifests and built-ins loaded.
    let config = dir.join("config");
    let manifests = config.join("manifests");
    std::fs::create_dir_all(&manifests).expect("create manifests dir");
    std::fs::copy(&bad_json_path, manifests.join("a_bad.toml")).expect("copy bad manifest");
    std::fs::write(
        manifests.join("b_good.toml"),
        with_catalog(
            &base
                .replace("toy_external", "toy_good")
                .replace("toy_override", "toy_good_override"),
            "[catalog]\nkind = \"external\"\npath = \"data/constants.json\"",
        ),
    )
    .expect("write good manifest");
    std::fs::create_dir_all(manifests.join("data")).expect("create data under manifests");
    std::fs::write(manifests.join("data/bad.json"), "{ not json").expect("write bad json copy");
    std::fs::copy(
        dir.join("data/constants.json"),
        manifests.join("data/constants.json"),
    )
    .expect("copy good json");
    let registry = BackendRegistry::load_from_config_dir(&config).expect("registry");
    assert!(registry
        .get(BackendId::custom("toy_good").unwrap())
        .is_some());
    assert!(registry
        .user_errors()
        .iter()
        .any(|error| error.file.ends_with("a_bad.toml")));
    assert!(registry.user_errors().iter().any(|error| error
        .errors
        .iter()
        .any(|inner| inner.path == "catalog.path")));
    let _ = std::fs::remove_dir_all(&dir);
}
