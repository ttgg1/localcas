use super::{
    parse_and_preview, BackendLowering, MaximaLowering, QalculateLowering, SageLowering,
    SymPyLowering,
};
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

#[test]
fn sympy_lowering_reports_sympy_and_generates_explicit_code() {
    let lowering = SymPyLowering::new();
    assert_eq!(lowering.id(), BackendId::SymPy);

    let expr = lowering.lower("  x^2 + 1  ").expect("expression lowers");
    assert_eq!(expr.input, "x^2 + 1");
    assert_eq!(expr.display, "x**2+1");
    assert_eq!(expr.code, "x**2+1");
    assert_eq!(expr.kind, CalculationKind::Expression);
    assert_eq!(expr.latex, Some("x^{2} + 1".to_string()));

    let assignment = lowering.lower("  x = 4  ").expect("assignment lowers");
    assert_eq!(assignment.input, "x = 4");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );
    assert!(assignment.latex.is_some());

    let constant = lowering
        .lower("phi = const")
        .expect("constant declaration lowers");
    assert_eq!(constant.display, "phi = var('phi')");
    assert_eq!(constant.code, "var('phi')");
    assert_eq!(
        constant.kind,
        CalculationKind::Constant { name: "phi".into() }
    );
}

#[test]
fn sympy_lowering_rejects_raw_sage_and_unsupported_constructs_with_diagnostics() {
    let lowering = SymPyLowering::new();
    for input in [
        "sage: 1 + 1",
        "5 m",
        "plot x^2 0 2",
        "y' == k*y",
        "u_t + c*u_x == 0",
        "laplace(1, t, s)",
        "normal(0, 1, x)",
        "mean([1, 2])",
        "boltzmann(E, T)",
        "steps(int x^2 dx)",
    ] {
        let diagnostics = lowering
            .lower(input)
            .expect_err(&format!("{input} must be unsupported"));
        assert!(!diagnostics.is_empty());
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("unsupported by SymPy backend"),
                "{input}: {}",
                diagnostic.message
            );
            assert!(
                diagnostic.message.contains("SageMath") && diagnostic.message.contains("Settings"),
                "{input}: {}",
                diagnostic.message
            );
        }
    }
}

#[test]
fn sympy_lowering_propagates_parse_diagnostics() {
    let error = SymPyLowering
        .lower("x +")
        .expect_err("invalid input should fail with diagnostics");
    assert!(error
        .iter()
        .any(|diagnostic| !diagnostic.message.is_empty()));
}

#[test]
fn sympy_lowering_keeps_shared_latex_preview_for_supported_input() {
    let sage = SageLowering.lower("int 0..1 x^2 dx").unwrap();
    let sympy = SymPyLowering.lower("int 0..1 x^2 dx").unwrap();
    assert_eq!(sage.latex, sympy.latex);
    assert_eq!(sympy.code, "integrate(x**2, var('x'), 0, 1)");
    assert_eq!(sympy.kind, CalculationKind::Expression);
    assert_eq!(sympy.kind, sage.kind);
}

#[test]
fn maxima_lowering_reports_maxima_and_generates_explicit_code() {
    let lowering = MaximaLowering::new();
    assert_eq!(lowering.id(), BackendId::Maxima);

    let expr = lowering.lower("  x^2 + 1  ").expect("expression lowers");
    assert_eq!(expr.input, "x^2 + 1");
    assert_eq!(expr.display, "x^2+1");
    assert_eq!(expr.code, "x^2+1");
    assert_eq!(expr.kind, CalculationKind::Expression);
    assert_eq!(expr.latex, Some("x^{2} + 1".to_string()));

    let assignment = lowering.lower("  x = 4  ").expect("assignment lowers");
    assert_eq!(assignment.input, "x = 4");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );
    assert!(assignment.latex.is_some());

    let constant = lowering
        .lower("phi = const")
        .expect("constant declaration lowers");
    assert_eq!(constant.display, "phi = 'phi");
    assert_eq!(constant.code, "'phi");
    assert_eq!(
        constant.kind,
        CalculationKind::Constant { name: "phi".into() }
    );
}

#[test]
fn maxima_lowering_rejects_raw_sage_and_unsupported_constructs_with_diagnostics() {
    let lowering = MaximaLowering::new();
    for input in [
        "sage: 1 + 1",
        "5 m",
        "plot x^2 0 2",
        "y' == k*y",
        "u_t + c*u_x == 0",
        "laplace(1, t, s)",
        "normal(0, 1, x)",
        "mean([1, 2])",
        "boltzmann(E, T)",
        "steps(int x^2 dx)",
        "nsolve(cos(x) = x, x=0.7)",
    ] {
        let diagnostics = lowering
            .lower(input)
            .expect_err(&format!("{input} must be unsupported"));
        assert!(!diagnostics.is_empty());
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("unsupported by Maxima backend"),
                "{input}: {}",
                diagnostic.message
            );
            assert!(
                diagnostic.message.contains("SageMath") && diagnostic.message.contains("Settings"),
                "{input}: {}",
                diagnostic.message
            );
        }
    }
}

#[test]
fn maxima_lowering_propagates_parse_diagnostics_and_keeps_shared_latex() {
    let error = MaximaLowering
        .lower("x +")
        .expect_err("invalid input should fail with diagnostics");
    assert!(error
        .iter()
        .any(|diagnostic| !diagnostic.message.is_empty()));

    let sage = SageLowering.lower("int 0..1 x^2 dx").unwrap();
    let maxima = MaximaLowering.lower("int 0..1 x^2 dx").unwrap();
    assert_eq!(sage.latex, maxima.latex);
    assert_eq!(maxima.code, "block([x], integrate(x^2, x, 0, 1))");
    assert_eq!(maxima.kind, CalculationKind::Expression);
}

#[test]
fn qalculate_lowering_reports_qalculate_and_generates_explicit_code() {
    let lowering = QalculateLowering::new();
    assert_eq!(lowering.id(), BackendId::Qalculate);

    let expr = lowering.lower("  x^2 + 1  ").expect("expression lowers");
    assert_eq!(expr.input, "x^2 + 1");
    assert_eq!(expr.display, "x^2+1");
    assert_eq!(expr.code, "x^2+1");
    assert_eq!(expr.kind, CalculationKind::Expression);
    assert_eq!(expr.latex, Some("x^{2} + 1".to_string()));

    let assignment = lowering.lower("  x = 4  ").expect("assignment lowers");
    assert_eq!(assignment.input, "x = 4");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );
    assert!(assignment.latex.is_some());

    let units = lowering.lower("5 m to ft").expect("units lower");
    assert_eq!(units.code, "5 m to ft");
    assert_eq!(units.display, "5 m to ft");
    assert_eq!(units.kind, CalculationKind::Expression);
    assert!(units.latex.is_some());

    let constant = lowering
        .lower("#speed_of_light_in_vacuum")
        .expect("physical constant lowers");
    assert_eq!(constant.code, "c");
    let pi = lowering.lower("pi").expect("math constant lowers");
    assert_eq!(pi.code, "pi");
}

#[test]
fn qalculate_lowering_rejects_raw_and_unsupported_constructs_with_diagnostics() {
    let lowering = QalculateLowering::new();
    for input in [
        "sage: 1 + 1",
        "phi = const",
        "plot x^2 0 2",
        "y' == k*y",
        "u_t + c*u_x == 0",
        "laplace(1, t, s)",
        "normal(0, 1, x)",
        "mean([1, 2])",
        "boltzmann(E, T)",
        "steps(int x^2 dx)",
        "nsolve(cos(x) = x, x=0.7)",
        "det([[1,2],[3,4]])",
        "[1,2,3]",
        "limit(sin(x)/x, x, 0)",
        "taylor(exp(x), x=0, 3)",
        "factor(x^2 - 1)",
        "approx(pi, 5)",
        "5 m to s",
    ] {
        let diagnostics = lowering
            .lower(input)
            .expect_err(&format!("{input} must be unsupported"));
        assert!(!diagnostics.is_empty());
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("Qalculate! backend")
                    || diagnostic.message.contains("Qalculate!"),
                "{input}: {}",
                diagnostic.message
            );
        }
    }
}

#[test]
fn qalculate_lowering_propagates_parse_diagnostics_and_keeps_shared_latex() {
    let error = QalculateLowering
        .lower("x +")
        .expect_err("invalid input should fail with diagnostics");
    assert!(error
        .iter()
        .any(|diagnostic| !diagnostic.message.is_empty()));

    let sage = SageLowering.lower("int 0..1 x^2 dx").unwrap();
    let qalculate = QalculateLowering.lower("int 0..1 x^2 dx").unwrap();
    assert_eq!(sage.latex, qalculate.latex);
    assert_eq!(qalculate.code, "integrate(x^2, 0, 1, x)");
    assert_eq!(qalculate.kind, CalculationKind::Expression);
}

#[test]
fn pari_gp_lowering_reports_pari_gp_and_generates_explicit_code() {
    let lowering = super::PariGpLowering::new();
    assert_eq!(lowering.id(), BackendId::PariGp);

    let expr = lowering.lower("  x^2 + 1  ").expect("expression lowers");
    assert_eq!(expr.input, "x^2 + 1");
    assert_eq!(expr.display, "x^2+1");
    assert_eq!(expr.code, "x^2+1");
    assert_eq!(expr.kind, CalculationKind::Expression);
    assert_eq!(expr.latex, Some("x^{2} + 1".to_string()));

    let assignment = lowering.lower("  x = 4  ").expect("assignment lowers");
    assert_eq!(assignment.input, "x = 4");
    assert_eq!(assignment.display, "x = 4");
    assert_eq!(assignment.code, "4");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );
    assert!(assignment.latex.is_some());

    let factorial = lowering.lower("factorial(5)").expect("factorial lowers");
    assert_eq!(factorial.code, "(5)!");
    let matrix = lowering.lower("det([1, 2; 3, 4])").expect("matrix lowers");
    assert_eq!(matrix.code, "matdet([1, 2; 3, 4])");
    let pi = lowering.lower("pi").expect("pi lowers");
    assert_eq!(pi.code, "Pi");
}

#[test]
fn pari_gp_lowering_rejects_raw_and_unsupported_constructs_with_diagnostics() {
    let lowering = super::PariGpLowering::new();
    for input in [
        "sage: 1 + 1",
        "phi = const",
        "5 m",
        "plot x^2 0 2",
        "y' == k*y",
        "u_t + c*u_x == 0",
        "laplace(1, t, s)",
        "normal(0, 1, x)",
        "mean([1, 2])",
        "boltzmann(E, T)",
        "steps(int x^2 dx)",
        "nsolve(cos(x) = x, x=0.7)",
        "rref([[1, 2], [3, 4]])",
        "eigenvectors([[1, 2], [3, 4]])",
        "sin(x)",
    ] {
        let diagnostics = lowering
            .lower(input)
            .expect_err(&format!("{input} must be unsupported"));
        assert!(!diagnostics.is_empty());
        for diagnostic in diagnostics {
            assert!(
                diagnostic.message.contains("PARI/GP"),
                "{input}: {}",
                diagnostic.message
            );
            assert!(
                diagnostic.message.contains("SageMath") && diagnostic.message.contains("Settings"),
                "{input}: {}",
                diagnostic.message
            );
        }
    }
}

#[test]
fn pari_gp_lowering_propagates_parse_diagnostics_and_keeps_shared_latex() {
    let error = super::PariGpLowering
        .lower("x +")
        .expect_err("invalid input should fail with diagnostics");
    assert!(error
        .iter()
        .any(|diagnostic| !diagnostic.message.is_empty()));

    let sage = SageLowering.lower("x^2 + 1").unwrap();
    let pari_gp = super::PariGpLowering.lower("x^2 + 1").unwrap();
    assert_eq!(sage.latex, pari_gp.latex);
    assert_eq!(pari_gp.code, "x^2+1");
    assert_eq!(pari_gp.kind, CalculationKind::Expression);
}

fn custom_manifest_toml() -> &'static str {
    r#"schema_version = 2

[backend]
id = "nord_cas"
display_name = "Nord CAS"
code_label = "Nord"
error_label = "Nord error"
raw_code_label = "raw nord"
thread_prefix = "nord"
override_key = "nord_path"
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
odes = false
pdes = false
vectors = true
complex = false
combinatorics = true
distributions = false
statistics = false
transforms = false
units_conversions = true
physical_constants = false
plots = false
raw_code = false
session_assignments = true
replay = true
advanced_helpers = false

[syntax]
raw_prefix = "nord:"
assignment_template = "{name} = {value}"
constant_template = "symbol({name})"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const({name})"
integral_indefinite_template = "integrate({expr}, {var})"
vector_template = "vector({args})"
quantity_template = "quantity({value}, {unit})"
conversion_template = "convert({expr}, {target})"

[syntax.constants]
pi = "pi"

[syntax.functions]
sin = "sin({args})"
solve = "solve({args})"

[syntax.units]
m = "meter"
ft = "foot"
"#
}

#[test]
fn production_dispatch_uses_manifest_lowering_for_custom_manifest() {
    let manifest = crate::cas::load_manifest(custom_manifest_toml()).expect("custom manifest");
    let id = manifest.backend_id().expect("custom backend id");
    assert_eq!(id, BackendId::custom("nord_cas").unwrap());
    assert_eq!(manifest.syntax.lowering, crate::cas::LoweringKind::Manifest);

    let lowered = crate::cas::lower_with_manifest(&manifest, "2 + 3*4").expect("lower");
    assert_eq!(lowered.code, "2+3*4");
    assert_eq!(lowered.display, "2+3*4");
    assert_eq!(lowered.input, "2 + 3*4");
    assert_eq!(lowered.kind, CalculationKind::Expression);
    assert!(lowered.latex.is_some());

    let assignment = crate::cas::lower_with_manifest(&manifest, "x = sin(pi)").expect("assign");
    assert_eq!(assignment.code, "sin(pi)");
    assert_eq!(assignment.display, "x = sin(pi)");
    assert_eq!(
        assignment.kind,
        CalculationKind::Assignment { name: "x".into() }
    );

    let integral = crate::cas::lower_with_manifest(&manifest, "int x dx").expect("integral");
    assert_eq!(integral.code, "integrate(x, x)");

    let units = crate::cas::lower_with_manifest(&manifest, "5 m to ft").expect("units");
    assert_eq!(units.code, "convert(quantity(5, meter), foot)");

    let unsupported = crate::cas::lower_with_manifest(&manifest, "#c")
        .expect_err("disabled capability diagnostic");
    assert!(unsupported[0]
        .message
        .contains("unsupported by Nord CAS backend"));
    assert!(unsupported[0].message.contains("SageMath"));
    assert!(unsupported[0].message.contains("Settings"));
    assert!(unsupported[0].span.end > unsupported[0].span.start);

    let raw = crate::cas::lower_with_manifest(&manifest, "nord: 1 + 1")
        .expect_err("disabled raw capability diagnostic");
    assert!(raw[0].message.contains("raw backend code"));
}

#[test]
fn production_dispatch_fails_cleanly_for_missing_or_unknown_adapters() {
    let mut manifest =
        crate::cas::load_manifest(crate::cas::SAGE_MANIFEST_TOML).expect("sage manifest");
    assert_eq!(
        crate::cas::lower_with_manifest(&manifest, "1 + 1")
            .expect("builtin adapter dispatch")
            .code,
        SageLowering.lower("1 + 1").expect("direct sage").code
    );

    manifest.syntax.adapter = None;
    let missing = crate::cas::lower_with_manifest(&manifest, "1 + 1")
        .expect_err("missing adapter must fail cleanly");
    assert!(missing[0].message.contains("SageMath"));
    assert!(missing[0].message.contains("requires an `adapter` value"));
    assert_eq!(
        missing[0].span,
        crate::mathlang::diagnostics::Span::new(0, 5)
    );

    manifest.syntax.adapter = Some(crate::cas::BuiltinAdapter::PariGp);
    let mismatch = crate::cas::lower_with_manifest(&manifest, "1 + 1")
        .expect_err("mismatched adapter must fail cleanly");
    assert!(mismatch[0]
        .message
        .contains("does not match backend id `sage`"));

    let invalid_adapter = crate::cas::load_manifest(
        &crate::cas::SAGE_MANIFEST_TOML.replace("adapter = \"sage\"", "adapter = \"bogus\""),
    )
    .expect_err("unknown adapter is rejected during validation");
    assert!(invalid_adapter
        .iter()
        .any(|error| error.path == "syntax.adapter"
            && error.message.contains("invalid built-in lowering adapter")));
}
