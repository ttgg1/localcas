use super::{parse_and_preview, BackendLowering, SageLowering};
use crate::cas::BackendId;
use crate::mathlang::{CalculationKind, CompiledCalculation};

fn assert_matches_compile(input: &str) {
    let compiled = crate::mathlang::compile(input).expect("baseline compile");
    let lowered = SageLowering::new()
        .lower(input)
        .expect("sage lowering should succeed");
    assert_eq!(
        lowered,
        super::LoweredCalculation::from_compiled(CompiledCalculation {
            input: compiled.input,
            latex: compiled.latex,
            sage_display: compiled.sage_display,
            sage_code: compiled.sage_code,
            kind: compiled.kind,
        })
    );
}

#[test]
fn sage_lowering_reports_sage_and_preserves_compiled_outputs() {
    let lowering = SageLowering::new();
    assert_eq!(lowering.id(), BackendId::Sage);

    for input in [
        "x^2 + 1",
        "x = 4",
        "phi = const",
        "sage: 1 + 1",
        "plot x^2 0 2",
    ] {
        assert_matches_compile(input);
    }

    let assignment = lowering.lower("  x = 4  ").expect("assignment lowers");
    assert_eq!(assignment.input, "x = 4");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );
    assert!(assignment.latex.is_some());

    let raw = lowering
        .lower("sage: 1 + 1")
        .expect("raw Sage input lowers");
    assert_eq!(raw.code, "1 + 1");
    assert_eq!(raw.display, "1 + 1");
    assert_eq!(raw.latex, None);
    assert_eq!(raw.kind, CalculationKind::RawSage);
}

#[test]
fn shared_parse_and_preview_keeps_trimmed_input_latex_and_diagnostics() {
    let (calculation, latex, input) = parse_and_preview("  x^2 + 1  ").expect("valid input");
    assert_eq!(input, "x^2 + 1");
    assert_eq!(latex, Some("x^{2} + 1".to_string()));
    assert_eq!(
        crate::mathlang::latex::calculation_to_latex(&calculation),
        latex
    );

    let error = parse_and_preview("x +").expect_err("invalid input");
    assert!(error
        .iter()
        .any(|diagnostic| !diagnostic.message.is_empty()));
}

#[test]
fn sage_lowering_propagates_parse_diagnostics() {
    let error = SageLowering
        .lower("x +")
        .expect_err("invalid input should fail with diagnostics");
    assert!(error
        .iter()
        .any(|diagnostic| !diagnostic.message.is_empty()));
}
