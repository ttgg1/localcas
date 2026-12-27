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
        "lc_charpoly",
        "Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.",
        "raw backend code",
        "plots",
        "UnsupportedCapability",
        "errcatch",
        "tex1",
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
