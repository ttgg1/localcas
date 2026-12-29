use super::*;
use crate::cas::{BackendCapabilities, BackendDescriptor, BackendId};

#[test]
fn sympy_worker_script_declares_protocol_version_output_and_constants() {
    let script = WORKER_SCRIPT;
    assert!(!script.trim().is_empty());
    for needle in [
        "sympy.__version__",
        "\"sage_version\"",
        "_sympy.latex",
        "_sympy.sstr",
        "\"pong\"",
        "\"eval\"",
        "\"constants\"",
        "\"replay\"",
        "LOCALCAS_TEST_HIDE_SCIPY",
        "speed of light in vacuum",
        "elementary charge",
        "physical constants are unavailable",
        "_localcas_physical_constants_catalog",
    ] {
        assert!(
            script.contains(needle),
            "SymPy worker script missing {needle:?}"
        );
    }
}

#[test]
fn sympy_worker_script_is_self_contained_offline_and_has_no_arbitrary_execution() {
    let script = WORKER_SCRIPT;
    for forbidden in [
        "eval(",
        "exec(",
        "import subprocess",
        "urllib",
        "import requests",
        "socket",
        "http://",
        "https://",
    ] {
        assert!(
            !script.contains(forbidden),
            "SymPy worker script must not contain {forbidden:?}"
        );
    }
    assert!(script.contains("ast.parse"));
    assert!(script.contains("_Evaluator"));
    assert!(!script.contains("__builtins__"));
    assert!(script.contains("string literal"));
    assert!(script.contains("_STRING_LITERAL_HELPERS"));
    assert!(script.contains("raw backend code"));
    assert!(script.contains("plots"));
}

#[test]
fn sympy_worker_script_exposes_every_lowering_helper_target() {
    let script = WORKER_SCRIPT;
    for helper in [
        "var",
        "N",
        "integrate",
        "diff",
        "limit",
        "sum",
        "product",
        "__localcas_taylor__",
        "__localcas_taylor_auto__",
        "__localcas_nint__",
        "__localcas_find_root__",
        "__localcas_nsolve__",
        "__localcas_solve_auto__",
        "__localcas_solve_one__",
        "__localcas_solve_system__",
        "__localcas_gamma__",
        "__localcas_eq__",
        "__localcas_inspect__",
        "__localcas_physical_constant__",
        "matrix",
        "vector",
        "det",
        "transpose",
        "inverse",
        "rank",
        "trace",
        "rref",
        "eigenvalues",
        "eigenvectors",
        "charpoly",
        "dot",
        "cross",
        "norm",
        "grad",
        "div",
        "curl",
        "laplacian",
        "polar",
        "rect",
        "abs",
        "conjugate",
        "re",
        "im",
        "arg",
        "binomial",
        "factorial",
        "falling_factorial",
        "rising_factorial",
        "multinomial",
        "sin",
        "cos",
        "tan",
        "cot",
        "sec",
        "csc",
        "asin",
        "acos",
        "atan",
        "sinh",
        "cosh",
        "tanh",
        "log",
        "exp",
        "sqrt",
        "simplify",
        "factor",
        "expand",
    ] {
        assert!(
            script.contains(&format!("\"{helper}\":")),
            "SymPy worker script missing helper entry {helper:?}"
        );
    }
}

#[test]
fn sympy_discovery_spec_and_actionable_error_message() {
    assert_eq!(SYMPY_WORKER_SPEC.id, BackendId::SymPy);
    assert_eq!(SYMPY_WORKER_SPEC.capabilities, BackendCapabilities::sympy());
    assert_eq!(SYMPY_WORKER_SPEC.probe_code, "import sympy");
    assert_eq!(SYMPY_WORKER_SPEC.thread_prefix, "sympy");
    assert_eq!(
        SYMPY_WORKER_SPEC
            .default_candidates
            .iter()
            .map(|candidate| candidate.program)
            .collect::<Vec<_>>(),
        vec!["python3", "python", "/usr/bin/python"]
    );
    let error = (SYMPY_WORKER_SPEC.missing_interpreter_error)("python3: import sympy failed");
    assert!(
        error.contains("install sympy or set the SymPy Python path in Settings"),
        "{error}"
    );
    assert!(error.contains("python3: import sympy failed"), "{error}");
    let discovery = (SYMPY_WORKER_SPEC.discovery_error)(&error);
    assert!(
        discovery.contains("SymPy-capable Python interpreter"),
        "{discovery}"
    );
    assert_eq!(SYMPY_WORKER_SPEC.descriptor(), BackendDescriptor::sympy());
}

#[test]
fn sympy_worker_script_chunks_reassemble() {
    let chunks = crate::cas::worker::worker_script_chunks(WORKER_SCRIPT);
    assert!(!chunks.is_empty());
    assert_eq!(chunks.concat(), WORKER_SCRIPT);
    for chunk in chunks {
        assert!(!chunk.is_empty());
        assert!(chunk.len() <= crate::cas::worker::WORKER_SCRIPT_CHUNK_BYTES);
    }
}
