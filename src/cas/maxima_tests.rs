use super::*;
use crate::cas::{BackendCapabilities, BackendDescriptor, BackendFeature, BackendId};

#[test]
fn maxima_discovery_spec_version_parse_and_error_messages() {
    assert_eq!(MAXIMA_WORKER_SPEC.id, BackendId::Maxima);
    assert_eq!(
        MAXIMA_WORKER_SPEC.capabilities,
        BackendCapabilities::maxima()
    );
    assert_eq!(MAXIMA_WORKER_SPEC.thread_prefix, "maxima");
    assert_eq!(MAXIMA_WORKER_SPEC.descriptor(), BackendDescriptor::maxima());
    assert_eq!(
        parse_maxima_version(";;; Loading foo\nMaxima 5.50.0\n"),
        Some("Maxima 5.50.0".to_string())
    );
    assert_eq!(parse_maxima_version("not maxima"), None);

    let missing = (MAXIMA_WORKER_SPEC.missing_interpreter_error)("maxima: not found");
    assert!(missing.contains("Maxima"), "{missing}");
    assert!(missing.contains("install Maxima"), "{missing}");
    assert!(missing.contains("Settings"), "{missing}");
    assert!(missing.contains("maxima: not found"), "{missing}");

    let discovery = (MAXIMA_WORKER_SPEC.discovery_error)(&missing);
    assert!(
        discovery.contains("failed to find a Maxima interpreter"),
        "{discovery}"
    );
    assert!(discovery.contains("Maxima"), "{discovery}");

    let invalid = discover_maxima_interpreter(Some("/nonexistent/localcas-maxima-override"));
    let err = invalid.expect_err("invalid override must fail");
    assert!(err.contains("Maxima"), "{err}");
    assert!(err.contains("Settings"), "{err}");
    assert!(
        err.contains("failed to find") || err.contains("interpreter"),
        "{err}"
    );
    assert!(
        err.contains("install Maxima") || err.contains("override path in Settings"),
        "{err}"
    );
}

#[test]
fn maxima_worker_script_declares_proxy_protocol_helpers_and_pdeathsig() {
    let script = WORKER_SCRIPT;
    assert!(!script.trim().is_empty());
    for needle in [
        "LOCALCAS_MAXIMA_PATH",
        "--very-quiet",
        "--disable-readline",
        "PR_SET_PDEATHSIG",
        "ctypes",
        "stderr=subprocess.STDOUT",
        "\"pong\"",
        "\"sage_version\"",
        "\"eval\"",
        "\"constants\"",
        "\"replay\"",
        "display2d:false",
        "linel:100000",
        "simpsum:true",
        "lc_trace",
        "lc_rref",
        "lc_falling",
        "lc_rising",
        "lc_multinomial",
        "lc_simplify",
        "lc_nint",
        "quad_qagi",
        "quad_qags",
        "member(a, [inf, minf, -inf, -minf])",
        "member(b, [inf, minf, -inf, -minf])",
        "_normalize_maxima_text",
        "_normalize_maxima_latex",
        "_expand_bigfloat",
        "_MAXIMA_PMATRIX_START",
        "lc_charpoly",
        "Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.",
        "raw backend code",
        "plots",
        "UnsupportedCapability",
        "errcatch",
        "tex1",
        "@@LC|",
        "lc_eval_result",
        "|START~%",
        "|OK~%",
        "|TEXT|~a~%",
        "|TEX|~a~%",
        "|ERR~%",
        "|END~%",
    ] {
        assert!(
            script.contains(needle),
            "Maxima worker script missing {needle:?}"
        );
    }
    assert!(!script.contains("import requests"));
    assert!(!script.contains("http://"));
    assert!(!script.contains("https://"));
}

#[test]
fn maxima_worker_script_chunks_reassemble() {
    let chunks = crate::cas::worker::worker_script_chunks(WORKER_SCRIPT);
    assert!(!chunks.is_empty());
    assert_eq!(chunks.concat(), WORKER_SCRIPT);
    for chunk in &chunks {
        assert!(!chunk.is_empty());
        assert!(chunk.len() <= crate::cas::worker::WORKER_SCRIPT_CHUNK_BYTES);
    }
}

#[test]
fn maxima_descriptor_and_capabilities_cover_contract() {
    let descriptor = BackendDescriptor::maxima();
    assert_eq!(descriptor.id, BackendId::Maxima);
    assert_eq!(descriptor.display_name, "Maxima");
    assert_eq!(descriptor.capabilities, BackendCapabilities::maxima());
    for feature in [
        BackendFeature::SymbolicEvaluation,
        BackendFeature::NumericEvaluation,
        BackendFeature::ExactRationals,
        BackendFeature::Calculus,
        BackendFeature::Matrices,
        BackendFeature::Solve,
        BackendFeature::Complex,
        BackendFeature::Combinatorics,
        BackendFeature::SessionAssignments,
        BackendFeature::Replay,
    ] {
        assert!(
            BackendCapabilities::maxima().supports(feature),
            "{feature:?}"
        );
    }
    for feature in [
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
            !BackendCapabilities::maxima().supports(feature),
            "{feature:?}"
        );
    }
}

#[test]
fn maxima_worker_script_normalizes_bigfloats_and_matrix_latex() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let harness = r#"
import sys
source = sys.stdin.read()
ns = {"__name__": "maxima_worker_test"}
exec(compile(source, "maxima_worker.py", "exec"), ns)
normalize_text = ns["_normalize_maxima_text"]
normalize_latex = ns["_normalize_maxima_latex"]

assert normalize_text("3.1415927b0") == "3.1415927"
assert normalize_text("3.333333333b-1") == "0.3333333333"
assert normalize_text("-3.1415927b0") == "-3.1415927"
assert normalize_text("3.141592654b20") == "314159265400000000000"
assert normalize_text("matrix([3.141592654b0,3.333333333b-1])") == "matrix([3.141592654,0.3333333333])"
assert normalize_text("x^2+1") == "x^2+1"

assert normalize_latex("3.1415927_B \\times 10^{0}") == "3.1415927"
assert normalize_latex("3.333333333_B \\times 10^{-1}") == "0.3333333333"
assert normalize_latex("-3.1415927_B \\times 10^{0}") == "-3.1415927"
matrix_tex = (
    "\\ifx\\endpmatrix\\undefined\\pmatrix{\\else\\begin{pmatrix}\\fi "
    "1&2\\cr 3&4\\cr "
    "\\ifx\\endpmatrix\\undefined}\\else\\end{pmatrix}\\fi  "
)
matrix_latex = normalize_latex(matrix_tex)
assert matrix_latex == "\\begin{pmatrix} 1&2\\\\ 3&4 \\end{pmatrix}", matrix_latex
assert "\\ifx" not in matrix_latex
assert "\\cr" not in matrix_latex
matrix_bigfloat_tex = (
    "\\ifx\\endpmatrix\\undefined\\pmatrix{\\else\\begin{pmatrix}\\fi "
    "3.141592654_B \\times 10^{0}&3.333333333_B \\times 10^{-1}\\cr "
    "\\ifx\\endpmatrix\\undefined}\\else\\end{pmatrix}\\fi  "
)
assert normalize_latex(matrix_bigfloat_tex) == "\\begin{pmatrix} 3.141592654&0.3333333333 \\end{pmatrix}"
assert normalize_latex("x^{2} + 1") == "x^{2} + 1"
assert any("quad_qagi" in line and "quad_qags" in line for line in ns["_INIT_LINES"])
"#;
    let mut child = match Command::new("python3")
        .args(["-c", harness])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
        Err(err) => panic!("failed to launch python3 self-test: {err}"),
    };
    child
        .stdin
        .take()
        .expect("python3 stdin")
        .write_all(WORKER_SCRIPT.as_bytes())
        .expect("write worker script");
    let output = child.wait_with_output().expect("python3 self-test");
    assert!(
        output.status.success(),
        "python3 normalization self-test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
