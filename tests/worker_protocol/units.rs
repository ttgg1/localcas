use crate::support::*;
use localcas::mathlang::units::{canonicalize_unit_spelling, CANONICAL_UNITS, UNIT_ALIASES};
use localcas::sage::protocol::{EvalKind, Request, Response};

struct Session {
    worker: Worker,
    next_id: u64,
}

impl Session {
    fn new(start: u64) -> Self {
        Self {
            worker: Worker::spawn(),
            next_id: start,
        }
    }

    fn next(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn eval(&mut self, input: &str) -> Outcome {
        let id = self.next();
        eval_input(&mut self.worker, id, input)
    }

    fn eval_code(&mut self, code: &str) -> Outcome {
        let id = self.next();
        eval_code(&mut self.worker, id, code)
    }

    fn eval_raw(&mut self, code: &str) -> Outcome {
        let id = self.next();
        expect_result(self.worker.eval(id, EvalKind::Raw, code))
    }

    fn replay(&mut self, input: &str) -> Outcome {
        let id = self.next();
        expect_result(self.worker.send(&Request::Eval {
            id,
            kind: EvalKind::Expression,
            code: friendly_code(input),
            name: None,
            plot_path: None,
            plot_style: None,
            plot_params: None,
            replay: true,
        }))
    }

    fn assign(&mut self, input: &str, name: &str) -> Outcome {
        let id = self.next();
        assign_friendly(&mut self.worker, id, input, name)
    }
}

fn eval_input(worker: &mut Worker, id: u64, input: &str) -> Outcome {
    expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
}

fn eval_code(worker: &mut Worker, id: u64, code: &str) -> Outcome {
    expect_result(worker.eval(id, EvalKind::Expression, code))
}

fn assert_quantity(
    session: &mut Session,
    input: &str,
    expected: f64,
    tolerance: f64,
    unit: &str,
) -> Outcome {
    let outcome = session.eval(input);
    assert_unit_quantity(&outcome, input, expected, tolerance, unit);
    outcome
}

fn assert_exact(session: &mut Session, input: &str, text: &str, latex: &str) -> Outcome {
    let outcome = session.eval(input);
    assert!(outcome.ok, "{input} failed: {:?}", outcome.error);
    assert_eq!(outcome.text.as_deref(), Some(text), "{input} text");
    assert_eq!(outcome.latex.as_deref(), Some(latex), "{input} latex");
    outcome
}

fn assert_value_error<'a>(outcome: &'a Outcome, input: &str) -> &'a str {
    assert!(!outcome.ok, "{input} should fail");
    let error = outcome
        .error
        .as_ref()
        .unwrap_or_else(|| panic!("{input}: missing error"));
    assert_eq!(error.kind, "ValueError", "{input}: {error:?}");
    error.message.as_str()
}

#[test]
fn unit_acceptance_examples_and_pinned_formatting() {
    let mut s = Session::new(20000);

    // Pinned exact text/LaTeX formatting from the Task 47 brief/spec.
    for (input, text, latex) in [
        ("5 m", "5 m", r"5\,\mathrm{m}"),
        (
            "9.81 m/s^2",
            "9.81 m/s^2",
            r"9.81\,\mathrm{m}/\mathrm{s}^{2}",
        ),
        ("5 m to ft", "16.40419948 ft", r"16.40419948\,\mathrm{ft}"),
        ("5 ft + 2 in to m", "1.5748 m", r"1.5748\,\mathrm{m}"),
        (
            "50 mph -> km/h",
            "80.4672 km/h",
            r"80.4672\,\mathrm{km}/\mathrm{h}",
        ),
        (
            "100 km/h -> m/s",
            "27.77777778 m/s",
            r"27.77777778\,\mathrm{m}/\mathrm{s}",
        ),
        ("9.81 m/s^2 * 2 kg to N", "19.62 N", r"19.62\,\mathrm{N}"),
        (
            "1 eV to J",
            "1.602176634e-19 J",
            r"1.602176634 \times 10^{-19}\,\mathrm{J}",
        ),
        ("25 °C to °F", "77 degF", r"77\,{}^\circ\mathrm{F}"),
        ("298.15 K to °C", "25 degC", r"25\,{}^\circ\mathrm{C}"),
        ("unit(ohm)", "ohm", r"\Omega"),
        ("unit(angstrom)", "angstrom", r"\mathring{\mathrm{A}}"),
        ("unit(µm)", "um", r"\mu\mathrm{m}"),
        ("1 kWh to MJ", "3.6 MJ", r"3.6\,\mathrm{MJ}"),
        ("25 °C", "298.15 K", r"298.15\,\mathrm{K}"),
        ("unit(m/s^2)", "m/s^2", r"\mathrm{m}/\mathrm{s}^{2}"),
        ("unit(m)", "m", r"\mathrm{m}"),
        ("1 km to m", "1000 m", r"1000\,\mathrm{m}"),
        ("250 cm to m", "2.5 m", r"2.5\,\mathrm{m}"),
        ("1 Wh to J", "3600 J", r"3600\,\mathrm{J}"),
        ("5 m2 to cm^2", "50000 cm^2", r"50000\,\mathrm{cm}^{2}"),
        ("5 s-1 to Hz", "5 Hz", r"5\,\mathrm{Hz}"),
        ("sqrt(9 m^2)", "3 m", r"3\,\mathrm{m}"),
        ("1 m^(1/2)", "m^(1/2)", r"\mathrm{m}^{1/2}"),
        ("unit(m^(-3/2))", "m^(-3/2)", r"\mathrm{m}^{-3/2}"),
        ("sin(90 deg)", "1", "1"),
        ("tan(45 deg)", "1", "1"),
        (
            "1 J/(kg K)",
            "J/(kg K)",
            r"\mathrm{J}/\left(\mathrm{kg}\,\mathrm{K}\right)",
        ),
        (
            "unit(kg m/s^2)",
            "kg m/s^2",
            r"\mathrm{kg}\,\mathrm{m}/\mathrm{s}^{2}",
        ),
        ("2 * unit(m)", "2 m", r"2\,\mathrm{m}"),
        ("1 Å to m", "1e-10 m", r"1 \times 10^{-10}\,\mathrm{m}"),
        ("1 µm to m", "1e-6 m", r"1 \times 10^{-6}\,\mathrm{m}"),
        ("2 Ω to ohm", "2 ohm", r"2\,\Omega"),
        ("180 deg to rad", "pi rad", r"\pi\,\mathrm{rad}"),
        ("unit((m/s)^2)", "m^2/s^2", r"\mathrm{m}^{2}/\mathrm{s}^{2}"),
        ("5 m * s", "5 m s", r"5\,\mathrm{m}\,\mathrm{s}"),
        ("2 kg * 3 m", "6 kg m", r"6\,\mathrm{kg}\,\mathrm{m}"),
        ("(5 m)^2", "25 m^2", r"25\,\mathrm{m}^{2}"),
        (
            "2 eV to base",
            "3.204353268e-19 kg m^2/s^2",
            r"3.204353268 \times 10^{-19}\,\mathrm{kg}\,\mathrm{m}^{2}/\mathrm{s}^{2}",
        ),
        (
            "1 N to base",
            "kg m/s^2",
            r"\mathrm{kg}\,\mathrm{m}/\mathrm{s}^{2}",
        ),
    ] {
        assert_exact(&mut s, input, text, latex);
    }

    // Numeric coefficient/unit checks for values with repeating or unit-only forms.
    for (input, expected, tolerance, unit) in [
        ("5 m to ft", 16.404199475065617, 1e-8, "ft"),
        ("5 ft + 2 in to m", 1.5748, 1e-8, "m"),
        ("50 mph -> km/h", 80.4672, 1e-8, "km/h"),
        ("100 km/h -> m/s", 27.77777777777778, 1e-8, "m/s"),
    ] {
        assert_quantity(&mut s, input, expected, tolerance, unit);
    }

    // Unicode/alias/shorthand conversions.
    assert_quantity(&mut s, "1 μm to m", 1e-6, 1e-12, "m");
    assert_quantity(&mut s, "1 um to m", 1e-6, 1e-12, "m");
    assert_quantity(&mut s, "1 meters to cm", 100.0, 1e-12, "cm");
    assert_quantity(&mut s, "1 feet to in", 12.0, 1e-12, "in");
    assert_quantity(&mut s, "2 hours to min", 120.0, 1e-12, "min");
    assert_quantity(&mut s, "1 liters to cm^3", 1000.0, 1e-12, "cm^3");
    assert_quantity(&mut s, "1 atm to Pa", 101325.0, 1e-12, "Pa");
    assert_quantity(&mut s, "1 bar to Pa", 100000.0, 1e-12, "Pa");
    assert_quantity(&mut s, "1 cal to J", 4.184, 1e-12, "J");
    assert_quantity(&mut s, "1 kWh to Wh", 1000.0, 1e-12, "Wh");
    assert_quantity(&mut s, "1 °C", 274.15, 1e-12, "K");
    assert_quantity(&mut s, "1 °F", (-31.0 * 5.0 / 9.0) + 273.15, 1e-9, "K");
}

#[test]
fn symbolic_units_composition_and_authored_unit_forms() {
    let mut s = Session::new(21000);

    let r = s.eval("phi * unit(m)");
    assert!(r.ok, "phi * unit(m) failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.contains("phi") && text.ends_with(" m"), "{text:?}");
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(
        latex.contains(r"\phi") && latex.contains(r"\mathrm{m}"),
        "{latex:?}"
    );

    let r = s.eval("2 pi unit(m)");
    assert!(r.ok, "2 pi unit(m) failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.contains("pi") && text.ends_with(" m"), "{text:?}");
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(
        latex.contains(r"\pi") && latex.contains(r"\mathrm{m}"),
        "{latex:?}"
    );

    assert_exact(&mut s, "2 * unit(m)", "2 m", r"2\,\mathrm{m}");
    assert_exact(&mut s, "unit(m)", "m", r"\mathrm{m}");
    assert_exact(&mut s, "unit(m/s*s)", "m", r"\mathrm{m}");
    assert_exact(&mut s, "unit(((m/s)))", "m/s", r"\mathrm{m}/\mathrm{s}");

    // `unit(m)` is the explicit escape while `m` remains an ordinary variable
    // in `5*m`; both coexist in the same worker session.
    let r = s.eval("5*m");
    assert!(r.ok, "5*m failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.contains('m') && !text.contains('/'), "{text:?}");
    assert_eq!(r.text.as_deref(), Some("5*m"));

    let assignment = s.assign("m = 3", "m");
    assert!(assignment.ok, "m = 3 failed: {:?}", assignment.error);
    assert_exact(&mut s, "m^2", "9", "9");
    assert_exact(&mut s, "5 m", "5 m", r"5\,\mathrm{m}");
}

#[test]
fn invalid_units_and_dimensions_are_friendly_and_survive() {
    let mut s = Session::new(22000);

    for (input, need_terms) in [
        ("5 m + 2 s", &["dimension", "length", "time"][..]),
        ("5 m - 2 s", &["dimension", "length", "time"][..]),
        ("5 m + 2", &["dimension", "length"][..]),
        ("5 m to s", &["dimension", "to", "s"][..]),
        ("exp(2 m)", &["dimensionless"][..]),
        ("ln(2 m)", &["dimensionless"][..]),
        ("sin(2 m)", &["dimensionless"][..]),
    ] {
        let r = s.eval(input);
        let message = assert_value_error(&r, input).to_lowercase();
        for term in need_terms {
            assert!(
                message.contains(term),
                "{input}: message {message:?} missing {term:?}"
            );
        }
        assert_exact(&mut s, "2 + 2", "4", "4");
    }

    // Unknown/malformed friendly syntax is a positioned parser diagnostic.
    for (input, needle) in [
        ("5 m to foo", "unknown unit"),
        ("unit(foo)", "unknown unit"),
    ] {
        let diagnostics = localcas::mathlang::compile(input).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.to_lowercase().contains(needle)),
            "{input}: {diagnostics:?}"
        );
    }

    // Direct worker helper validation errors are friendly ValueErrors.
    for (code, needle) in [
        ("__localcas_unit__('')", "unit"),
        ("__localcas_unit__('m/')", "unit"),
        ("__localcas_unit__('bogus')", "bogus"),
        ("__localcas_quantity__(5, 'degC m')", "affine"),
        ("__localcas_quantity__(5, 'degC^2')", "affine"),
        ("__localcas_quantity__(vector([1, 2]), 'm')", "scalar"),
        (
            "__localcas_convert__(__localcas_quantity__(5, 'm'), 'bogus')",
            "bogus",
        ),
        (
            "__localcas_convert__(__localcas_quantity__(5, 'm'), '')",
            "unit",
        ),
        ("__localcas_convert__(vector([1, 2]), 'm')", "scalar"),
        (
            "__localcas_convert__(__localcas_quantity__(5, 'm'), 'degC')",
            "dimension",
        ),
    ] {
        let r = s.eval_code(code);
        let message = assert_value_error(&r, code).to_lowercase();
        assert!(
            message.contains(needle),
            "{code}: message {message:?} missing {needle:?}"
        );
        assert_exact(&mut s, "2 + 3", "5", "5");
    }

    // A raw Sage expression with units trapped inside a nonlinear function is
    // rejected by formatting with a friendly error and the worker survives.
    assert_exact(&mut s, "5 m", "5 m", r"5\,\mathrm{m}");
    let raw = s.eval_raw("exp(2*SR.var('__localcas_unit_m__', domain='positive'))");
    let message = assert_value_error(&raw, "raw exp(2 unit)").to_lowercase();
    assert!(
        message.contains("unit") || message.contains("dimension"),
        "raw nonlinear error: {message:?}"
    );
    assert_exact(&mut s, "2 + 4", "6", "6");
    let pong = s.worker.send(&Request::Ping { id: 22999 });
    assert!(matches!(pong, Response::Pong { id: 22999, .. }));
}

#[test]
fn physical_constants_carry_units_and_compose_with_conversions() {
    let mut s = Session::new(23000);

    let c = s.eval("#c");
    assert!(c.ok, "#c failed: {:?}", c.error);
    let text = c.text.as_deref().unwrap_or("");
    assert!(
        text.contains("299792458") && text.contains("m/s"),
        "#c text: {text:?}"
    );
    assert_eq!(text, "299792458 m/s");
    assert_eq!(
        c.latex.as_deref(),
        Some(r"299792458\,\mathrm{m}/\mathrm{s}")
    );

    for (input, expected, unit) in [
        ("#hbar", 1.0545718176461565e-34, "s J"),
        ("#k_B", 1.380649e-23, "J/K"),
        ("#m_e", 9.1093837139e-31, "kg"),
        ("#eV", 1.602176634e-19, "J"),
    ] {
        let r = assert_quantity(&mut s, input, expected, 1e-12, unit);
        assert!(r.latex.as_deref().is_some_and(|v| v.contains(r"\mathrm")));
    }

    let alpha = assert_quantity(&mut s, "#alpha", 0.0072973525643, 1e-12, "");
    let alpha_text = alpha.text.as_deref().unwrap_or("");
    assert!(
        !alpha_text.contains("J") && alpha_text.split_whitespace().count() == 1,
        "#alpha should be scalar: {alpha_text:?}"
    );

    // Atomic-unit and conventional-unit tokens in SciPy unit strings render.
    let r = s.eval("#G");
    assert!(r.ok, "#G failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(
        text.contains("m^3") && text.contains("kg") && text.contains("s^2"),
        "#G text: {text:?}"
    );
    let r = s.eval("#faraday_constant_for_conventional_electric_current");
    assert!(r.ok, "Faraday constant failed: {:?}", r.error);
    assert!(
        r.text.as_deref().unwrap_or("").contains("C_90"),
        "{:?}",
        r.text
    );

    let hbar_c = 1.0545718176461565e-34 * 299792458.0;
    let ev = 1.602176634e-19;
    let r = s.eval("#hbar * #c to eV nm");
    assert!(r.ok, "#hbar * #c to eV nm failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    let (coefficient, unit) = coefficient_and_unit(text);
    assert_relative(coefficient, hbar_c / (ev * 1e-9), 1e-9, "#hbar*c eV nm");
    assert_eq!(unit, "eV nm");
    assert!(
        r.latex
            .as_deref()
            .is_some_and(|v| v.contains(r"\mathrm{eV}\,\mathrm{nm}")),
        "{:?}",
        r.latex
    );

    let r = s.eval("#k_B * 300 K to eV");
    assert!(r.ok, "#k_B * 300 K to eV failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    let (coefficient, unit) = coefficient_and_unit(text);
    assert_relative(
        coefficient,
        1.380649e-23 * 300.0 / ev,
        1e-9,
        "#k_B*300 K eV",
    );
    assert_eq!(unit, "eV");

    assert_quantity(&mut s, "#c to km/s", 299792.458, 1e-12, "km/s");
    assert_quantity(&mut s, "#c * 1 s to m", 299792458.0, 0.0, "m");
    assert_quantity(&mut s, "#eV to J", 1.602176634e-19, 0.0, "J");

    let r = s.eval("simplify(#c/#c)");
    assert!(r.ok, "simplify(#c/#c) failed: {:?}", r.error);
    assert_quantity(&mut s, "#c/#c", 1.0, 1e-12, "");
}

#[test]
fn approx_preserves_units_and_scalar_behavior() {
    let mut s = Session::new(24000);

    let r = s.eval("approx(pi, 12)");
    assert!(r.ok, "approx(pi, 12) failed: {:?}", r.error);
    assert!(
        r.text.as_deref().unwrap_or("").starts_with("3.14159265359"),
        "{:?}",
        r.text
    );

    let r = s.eval("approx(#c, 12)");
    assert!(r.ok, "approx(#c, 12) failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    let (coefficient, unit) = coefficient_and_unit(text);
    assert_relative(coefficient, 299792458.0, 1e-12, "approx #c");
    assert_eq!(unit, "m/s");
    assert!(
        r.latex
            .as_deref()
            .is_some_and(|v| v.contains(r"\mathrm{m}/\mathrm{s}")),
        "{:?}",
        r.latex
    );

    let r = s.eval("approx(sqrt(2) * unit(m), 10)");
    assert!(r.ok, "approx sqrt2 m failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    let (coefficient, unit) = coefficient_and_unit(text);
    assert_relative(
        coefficient,
        std::f64::consts::SQRT_2,
        1e-9,
        "approx sqrt2 m",
    );
    assert_eq!(unit, "m");

    let r = s.eval_code("N(__localcas_quantity__(5, 'm'), digits=4)");
    assert!(r.ok, "direct N(5 m) failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    let (coefficient, unit) = coefficient_and_unit(text);
    assert_relative(coefficient, 5.0, 0.0, "direct N 5 m");
    assert_eq!(unit, "m");

    let r = s.eval_code(
        "N(__localcas_physical_constant__('hbar') * __localcas_physical_constant__('c'), digits=8)",
    );
    assert!(r.ok, "N(hbar*c) failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    let (coefficient, unit) = coefficient_and_unit(text);
    assert_relative(
        coefficient,
        1.0545718176461565e-34 * 299792458.0,
        1e-7,
        "N hbar*c",
    );
    assert_eq!(unit, "m J");
}

#[test]
fn assignments_replay_calculus_and_namespace_remain_intact() {
    let mut s = Session::new(25000);

    let assignment = s.assign("d = 5 m", "d");
    assert!(assignment.ok, "d = 5 m failed: {:?}", assignment.error);
    assert_eq!(assignment.text.as_deref(), Some("5 m"));

    let r = s.eval("d to ft");
    assert!(r.ok, "d to ft failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("16.40419948 ft"));
    assert_eq!(r.latex.as_deref(), Some(r"16.40419948\,\mathrm{ft}"));

    assert_exact(&mut s, "d^2", "25 m^2", r"25\,\mathrm{m}^{2}");
    assert_exact(&mut s, "d + 2 d", "15 m", r"15\,\mathrm{m}");

    let replayed = s.replay("d to ft");
    assert!(replayed.ok, "replay d to ft failed: {:?}", replayed.error);
    assert_eq!(replayed.text.as_deref(), Some("16.40419948 ft"));

    let replayed = s.replay("5 m to ft");
    assert!(replayed.ok, "replay 5 m to ft failed: {:?}", replayed.error);
    assert_eq!(replayed.text.as_deref(), Some("16.40419948 ft"));

    // `to` remains usable as a variable name in the worker session.
    let assigned_to = s.assign("to = 5", "to");
    assert!(assigned_to.ok, "to = 5 failed: {:?}", assigned_to.error);
    assert_exact(&mut s, "to + 1", "6", "6");

    // Unit symbols do not create user-visible Sage variables/autovars.
    let raw = s.eval_raw(
        "import sys; mod = sys.modules['__main__']; leaked = [n for n in mod._NS if n.startswith('__localcas_unit_')] + [n for n in mod._USER_NAMES if n.startswith('__localcas_unit_')]; assert not leaked, leaked; print('NO_UNIT_AUTOVARS')",
    );
    assert!(raw.ok, "namespace leak check failed: {:?}", raw.error);
    assert!(raw.stdout.contains("NO_UNIT_AUTOVARS"));

    // Friendly inference helpers ignore internal unit symbols.
    let r = s.eval("solve(x^2 = 4)");
    assert!(r.ok, "solve(x^2 = 4) after units failed: {:?}", r.error);
    let r = s.eval("d/dx (x^2 * unit(m))");
    assert!(r.ok, "derivative with units failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.contains('x') && text.contains('m'), "{text:?}");
    let r = s.eval("int unit(m) dx");
    assert!(r.ok, "integral with units failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(text.contains('x') && text.contains('m'), "{text:?}");

    // Raw Sage remains untouched.
    let raw = s.eval_raw("factor(x^2 - 1)");
    assert!(raw.ok, "raw factor failed: {:?}", raw.error);
    assert_eq!(
        raw.latex.as_deref(),
        Some(r"{\left(x + 1\right)} {\left(x - 1\right)}")
    );
    let raw = s.eval_raw("2 + 2");
    assert!(raw.ok, "raw arithmetic failed: {:?}", raw.error);
    assert_eq!(raw.text.as_deref(), Some("4"));
}

#[test]
fn worker_unit_catalog_matches_rust_and_parses_all_scipy_units() {
    let mut s = Session::new(26000);

    let canonical = CANONICAL_UNITS
        .iter()
        .map(|id| serde_json::to_string(id).expect("serialize canonical id"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut alias_cases = Vec::new();
    for (alias, expected) in UNIT_ALIASES {
        alias_cases.push((
            serde_json::to_string(alias).expect("serialize alias"),
            serde_json::to_string(expected).expect("serialize target"),
        ));
    }
    for raw in [
        "km",
        "mm",
        "cm",
        "um",
        "µm",
        "μm",
        "nm",
        "MeV",
        "GeV",
        "kPa",
        "ns",
        "kWh",
        "kcal",
        "kilometers",
        "millimeters",
        "micrometers",
        "microseconds",
        "nanoseconds",
        "meters",
        "feet",
        "seconds",
        "minutes",
        "hours",
        "liters",
        "mmHg",
        "min",
        "ms",
        "mbar",
        "dam",
        "dm",
        "Mm",
        "°C",
        "°F",
        "Ω",
        "Å",
    ] {
        if let Some(expected) = canonicalize_unit_spelling(raw) {
            alias_cases.push((
                serde_json::to_string(raw).expect("serialize spelling"),
                serde_json::to_string(&expected).expect("serialize expected id"),
            ));
        }
    }
    let alias_cases_python = alias_cases
        .iter()
        .map(|(raw, expected)| format!("({raw}, {expected})"))
        .collect::<Vec<_>>()
        .join(", ");
    let script = format!(
        "import sys\nmod = sys.modules['__main__']\ncanonical = [{canonical}]\nfor uid in canonical:\n    assert mod._localcas_unit_metadata(uid) is not None, uid\ncases = [{alias_cases_python}]\nfor raw, expected in cases:\n    got = mod._localcas_canonical_unit_id(raw)\n    assert got == expected, (raw, got, expected)\nprint('DRIFT_OK', len(canonical), len(cases))\n"
    );
    let drift = s.eval_raw(&script);
    assert!(drift.ok, "unit catalog drift failed: {:?}", drift.error);
    assert!(
        drift.stdout.contains(&format!(
            "DRIFT_OK {} {}",
            CANONICAL_UNITS.len(),
            alias_cases.len()
        )),
        "stdout was {:?}",
        drift.stdout
    );

    // Every real SciPy physical_constants unit string resolves offline.
    let all_constants = s.eval_raw(
        "import sys\nmod = sys.modules['__main__']\ntable = mod._localcas_scipy_constants()[1]\nfor key in sorted(table):\n    slug = mod._localcas_physical_constant_slug(key)\n    mod._localcas_physical_constant__(slug)\nprint('ALL_CONSTANTS_OK', len(table))\n",
    );
    assert!(
        all_constants.ok,
        "all SciPy constants failed: {:?}",
        all_constants.error
    );
    let stdout = all_constants.stdout.trim();
    let count = stdout
        .strip_prefix("ALL_CONSTANTS_OK ")
        .and_then(|count| count.trim().parse::<usize>().ok())
        .unwrap_or_else(|| panic!("unexpected stdout {stdout:?}"));
    assert!(
        count > 0,
        "expected at least one SciPy constant: {stdout:?}"
    );
}

#[test]
fn non_scalar_unit_quantities_are_rejected_without_symbol_leakage() {
    let mut s = Session::new(27500);

    for (input, kind_word) in [
        ("[1 m, 2 m]", "vector"),
        ("[[1 m]]", "matrix"),
        ("unit(m) * [1, 2]", "vector"),
    ] {
        let r = s.eval(input);
        assert!(!r.ok, "{input} should fail");
        let error = r
            .error
            .as_ref()
            .unwrap_or_else(|| panic!("{input}: missing error"));
        assert_eq!(error.kind, "ValueError", "{input}: {error:?}");
        let message = error.message.to_lowercase();
        assert!(
            message.contains("unit"),
            "{input}: message {message:?} should mention units"
        );
        assert!(
            message.contains(kind_word),
            "{input}: message {message:?} should mention {kind_word}"
        );
        for payload in [
            r.text.as_deref(),
            r.latex.as_deref(),
            Some(error.message.as_str()),
        ]
        .into_iter()
        .flatten()
        {
            assert!(
                !payload.contains("__localcas_unit_"),
                "{input}: leaked internal unit symbols in {payload:?}"
            );
        }
        assert_exact(&mut s, "2 + 2", "4", "4");
    }
}

#[test]
fn zero_valued_linear_quantities_preserve_units() {
    let mut s = Session::new(28000);

    assert_exact(&mut s, "0 m", "0 m", r"0\,\mathrm{m}");
    assert_exact(&mut s, "0 m to ft", "0 ft", r"0\,\mathrm{ft}");
    assert_exact(&mut s, "0 m + 5 m", "5 m", r"5\,\mathrm{m}");
    assert_exact(&mut s, "5 m - 5 m", "0 m", r"0\,\mathrm{m}");
    assert_exact(&mut s, "0 m to base", "0 m", r"0\,\mathrm{m}");
    assert_exact(&mut s, "0 m * 2 s", "0 m s", r"0\,\mathrm{m}\,\mathrm{s}");
    assert_exact(&mut s, "2 s * 0 m", "0 m s", r"0\,\mathrm{m}\,\mathrm{s}");
    assert_exact(&mut s, "0 m / 2 s", "0 m/s", r"0\,\mathrm{m}/\mathrm{s}");
    assert_exact(&mut s, "(0 m)^2", "0 m^2", r"0\,\mathrm{m}^{2}");
    assert_exact(
        &mut s,
        "0 K to °C",
        "-273.15 degC",
        r"-273.15\,{}^\circ\mathrm{C}",
    );
    let r = s.eval("0 m + 2 s");
    let message = assert_value_error(&r, "0 m + 2 s").to_lowercase();
    assert!(
        message.contains("dimension") && message.contains("length") && message.contains("time"),
        "0 m + 2 s error: {message:?}"
    );
    assert_exact(&mut s, "2 + 2", "4", "4");
}

#[test]
fn affine_conversion_results_normalize_and_reject_compounds() {
    let mut s = Session::new(29000);

    let assignment = s.assign("tf = 25 °C to °F", "tf");
    assert!(
        assignment.ok,
        "tf = 25 °C to °F failed: {:?}",
        assignment.error
    );
    assert_eq!(assignment.text.as_deref(), Some("77 degF"));
    assert_exact(&mut s, "tf", "77 degF", r"77\,{}^\circ\mathrm{F}");

    // Arithmetic normalizes the affine display quantity back to Kelvin.
    assert_exact(&mut s, "tf * 2", "596.3 K", r"596.3\,\mathrm{K}");
    assert_exact(&mut s, "2 * tf", "596.3 K", r"596.3\,\mathrm{K}");
    assert_exact(&mut s, "tf / 2", "149.075 K", r"149.075\,\mathrm{K}");
    assert_exact(
        &mut s,
        "tf^2",
        "88893.4225 K^2",
        r"88893.4225\,\mathrm{K}^{2}",
    );
    assert_exact(
        &mut s,
        "tf * unit(m)",
        "298.15 m K",
        r"298.15\,\mathrm{m}\,\mathrm{K}",
    );
    assert_exact(&mut s, "tf + 5 K", "303.15 K", r"303.15\,\mathrm{K}");
    assert_exact(&mut s, "tf to °C", "25 degC", r"25\,{}^\circ\mathrm{C}");

    // Raw compound affine monomials are rejected rather than formatted.
    for raw_code in [
        "SR.var('__localcas_unit_degF__', domain='positive') * SR.var('__localcas_unit_m__', domain='positive')",
        "SR.var('__localcas_unit_degF__', domain='positive')**2",
    ] {
        let raw = s.eval_raw(raw_code);
        let message = assert_value_error(&raw, raw_code).to_lowercase();
        assert!(
            message.contains("affine") || message.contains("temperature"),
            "compound affine error: {message:?}"
        );
        assert_exact(&mut s, "2 + 2", "4", "4");
    }
}

#[test]
fn solve_results_with_units_do_not_leak_internal_symbols() {
    let mut s = Session::new(29500);

    let r = s.eval("solve(#c*x = 1, x)");
    assert!(r.ok, "solve(#c*x = 1, x) failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(
        !text.contains("__localcas_unit_") && !latex.contains("__localcas_unit_"),
        "solve output leaked internal unit symbols: text={text:?} latex={latex:?}"
    );
    assert!(text.contains("x ="), "solve text: {text:?}");
    assert!(latex.contains("x ="), "solve latex: {latex:?}");
    assert!(
        text.contains("s/m") || text.contains("s / m"),
        "solve text should carry units: {text:?}"
    );
    assert!(
        latex.contains(r"\mathrm{s}/\mathrm{m}"),
        "solve latex should carry units: {latex:?}"
    );

    let system = s.eval("solve([x * unit(m) = 5 J], [x])");
    assert!(system.ok, "unit system solve failed: {:?}", system.error);
    let system_text = system.text.as_deref().unwrap_or("");
    let system_latex = system.latex.as_deref().unwrap_or("");
    assert!(
        !system_text.contains("__localcas_unit_") && !system_latex.contains("__localcas_unit_"),
        "system solve leaked internal symbols: {system_text:?} / {system_latex:?}"
    );
    assert!(
        system_text.contains("x ="),
        "system solve text: {system_text:?}"
    );
    assert!(
        system_latex.contains(r"\mathrm{J}/\mathrm{m}"),
        "system solve latex should carry units: {system_latex:?}"
    );
    assert_exact(&mut s, "2 + 2", "4", "4");
}

#[test]
fn conversion_helper_handles_symbolic_coefficients_and_ignores_raw_sage_units() {
    let mut s = Session::new(27000);

    let assignment = s.assign("x = const", "x");
    assert!(assignment.ok, "x = const failed: {:?}", assignment.error);
    let r = s.eval("x * unit(m) to ft");
    assert!(r.ok, "x * unit(m) to ft failed: {:?}", r.error);
    let text = r.text.as_deref().unwrap_or("");
    assert!(
        text.contains('x') && text.ends_with(" ft"),
        "symbolic conversion text: {text:?}"
    );
    let latex = r.latex.as_deref().unwrap_or("");
    assert!(
        latex.contains('x') && latex.contains(r"\mathrm{ft}"),
        "symbolic conversion latex: {latex:?}"
    );

    // Empty/malformed unit target strings fail in the helper, not silently.
    let r = s.eval_code("__localcas_convert__(__localcas_quantity__(5, 'm'), 'm/')");
    let message = assert_value_error(&r, "malformed conversion target").to_lowercase();
    assert!(
        message.contains("unit") || message.contains("target"),
        "{message:?}"
    );
    assert_exact(&mut s, "2 * 3", "6", "6");
}
