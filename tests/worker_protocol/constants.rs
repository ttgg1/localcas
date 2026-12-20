use std::io::BufReader;

use crate::support::*;
use localcas::sage::interpreter::discover_interpreter;
use localcas::sage::protocol::Response;
use localcas::sage::protocol::{EvalKind, Request};

const ALIASES: &[&str] = &[
    "c",
    "speed_of_light",
    "mu_0",
    "epsilon_0",
    "h",
    "Planck",
    "hbar",
    "G",
    "gravitational_constant",
    "g",
    "e",
    "elementary_charge",
    "eV",
    "electron_volt",
    "R",
    "gas_constant",
    "alpha",
    "fine_structure",
    "N_A",
    "Avogadro",
    "k",
    "Boltzmann",
    "k_B",
    "sigma",
    "Stefan_Boltzmann",
    "Wien",
    "Rydberg",
    "m_e",
    "electron_mass",
    "m_p",
    "proton_mass",
    "m_n",
    "neutron_mass",
    "u",
    "atomic_mass",
];

fn spawn_worker_with_env(envs: &[(&str, &str)]) -> Worker {
    let interp = discover_interpreter(None).unwrap_or_else(|err| {
        panic!("Sage-capable Python interpreter not found (Sage is expected here): {err}")
    });
    let mut child = localcas::sage::interpreter::spawn_worker_with_env(&interp, envs)
        .unwrap_or_else(|err| panic!("failed to spawn worker with env overrides: {err}"));
    let stdin = child.stdin.take().expect("worker stdin is piped");
    let stdout = BufReader::new(child.stdout.take().expect("worker stdout is piped"));
    Worker {
        child,
        stdin,
        stdout,
    }
}

fn eval_input(worker: &mut Worker, id: u64, input: &str) -> Outcome {
    expect_result(worker.eval(id, EvalKind::Expression, &friendly_code(input)))
}

fn assert_relative(actual: f64, expected: f64, tolerance: f64, label: &str) {
    let scale = expected.abs().max(f64::MIN_POSITIVE);
    let relative = (actual - expected).abs() / scale;
    assert!(
        relative <= tolerance,
        "{label}: got {actual:?}, expected {expected:?} (relative error {relative:e})"
    );
}

fn coefficient_and_unit(text: &str) -> (f64, &str) {
    let trimmed = text.trim();
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let coefficient = parts
        .next()
        .unwrap_or("")
        .parse::<f64>()
        .unwrap_or_else(|err| panic!("expected numeric coefficient in {text:?}: {err}"));
    (coefficient, parts.next().unwrap_or("").trim())
}

fn assert_unit_quantity(outcome: &Outcome, input: &str, expected: f64, tolerance: f64, unit: &str) {
    assert!(outcome.ok, "{input} failed: {:?}", outcome.error);
    let text = outcome
        .text
        .as_deref()
        .unwrap_or_else(|| panic!("{input}: missing text"));
    let (actual, actual_unit) = coefficient_and_unit(text);
    assert_eq!(actual_unit, unit, "{input}: full text {text:?}");
    if tolerance == 0.0 {
        assert_eq!(actual, expected, "{input}");
    } else {
        assert_relative(actual, expected, tolerance, input);
    }
}

#[test]
fn builtin_sage_constants_evaluate_latex_approx_and_calculus() {
    let mut worker = Worker::spawn();
    let next_id = std::cell::Cell::new(10000u64);
    let eval = |worker: &mut Worker, input: &str| {
        let id = next_id.get();
        next_id.set(id + 1);
        eval_input(worker, id, input)
    };

    for (input, latex, text) in [
        ("pi", r"\pi", "pi"),
        ("e", "e", "e"),
        ("golden_ratio", r"\phi", "golden_ratio"),
        ("euler_gamma", r"\gamma_E", "euler_gamma"),
        ("catalan", "G", "catalan"),
        ("log2", r"\log(2)", "log2"),
        ("khinchin", "khinchin", "khinchin"),
        ("glaisher", "glaisher", "glaisher"),
        ("twinprime", "twinprime", "twinprime"),
        ("mertens", "mertens", "mertens"),
        ("inf", r"+\infty", "+Infinity"),
        ("infinity", r"+\infty", "+Infinity"),
        ("oo", r"+\infty", "+Infinity"),
        ("-infinity", r"-\infty", "-Infinity"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(r.latex.as_deref(), Some(latex), "{input}");
        assert_eq!(r.text.as_deref(), Some(text), "{input}");
    }

    for (input, expected_prefix) in [
        ("approx(pi, 12)", "3.14159265359"),
        ("approx(e, 12)", "2.71828182846"),
        ("approx(golden_ratio, 12)", "1.61803398875"),
        ("approx(euler_gamma, 12)", "0.577215664902"),
        ("approx(catalan, 12)", "0.915965594177"),
        ("approx(log2, 12)", "0.693147180560"),
        ("approx(khinchin, 12)", "2.68545200107"),
        ("approx(glaisher, 12)", "1.28242712910"),
        ("approx(twinprime, 12)", "0.660161815847"),
        ("approx(mertens, 12)", "0.261497212848"),
    ] {
        let r = eval(&mut worker, input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        let text = r.text.as_deref().unwrap_or("");
        assert!(
            text.starts_with(expected_prefix),
            "{input}: {text:?} does not start with {expected_prefix:?}"
        );
    }

    // Built-in constants work with calculus/simplify/solve/taylor.
    for constant in [
        "pi",
        "e",
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
    ] {
        for template in [
            "d/dx ({c}*x)",
            "int {c} dx",
            "lim x->0 ({c}*x)/x",
            "simplify({c}*x + {c}*x)",
            "solve({c}*x = 1, x)",
            "taylor(sin({c}*x), x=0, 3)",
        ] {
            let input = template.replace("{c}", constant);
            let r = eval(&mut worker, &input);
            assert!(r.ok, "{input} failed: {:?}", r.error);
        }
    }

    let r = eval(&mut worker, "d/dx (golden_ratio x)");
    assert!(r.ok, "diff golden_ratio failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("golden_ratio"));
    assert_eq!(r.latex.as_deref(), Some(r"\phi"));

    let r = eval(&mut worker, "d/dx (euler_gamma*x)");
    assert!(r.ok, "diff euler_gamma failed: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("euler_gamma"));
    assert_eq!(r.latex.as_deref(), Some(r"\gamma_E"));

    let r = eval(&mut worker, "int golden_ratio dx");
    assert!(r.ok, "integrate golden_ratio failed: {:?}", r.error);
    assert!(r.text.as_deref().unwrap_or("").contains('x'));

    let r = eval(&mut worker, "lim x->0 (golden_ratio x)/x");
    assert!(r.ok, "limit golden_ratio failed: {:?}", r.error);
    let r = eval(&mut worker, "approx(lim x->0 (golden_ratio x)/x, 12)");
    assert!(r.ok, "approx limit golden_ratio failed: {:?}", r.error);
    assert!(
        r.text.as_deref().unwrap_or("").starts_with("1.61803398875"),
        "{:?}",
        r.text
    );

    let r = eval(&mut worker, "simplify(golden_ratio + golden_ratio)");
    assert!(r.ok, "simplify golden_ratio failed: {:?}", r.error);
    let r = eval(
        &mut worker,
        "approx(simplify(golden_ratio + golden_ratio), 12)",
    );
    assert!(r.ok, "approx simplify golden_ratio failed: {:?}", r.error);
    let doubled = numeric_text(r.text.as_deref()).expect("simplify golden_ratio numeric");
    assert_relative(
        doubled,
        2.0 * std::f64::consts::GOLDEN_RATIO,
        1e-10,
        "2 golden_ratio",
    );

    let r = eval(&mut worker, "solve(golden_ratio*x = 1, x)");
    assert!(r.ok, "solve golden_ratio failed: {:?}", r.error);
    assert!(
        r.latex.as_deref().unwrap_or("").contains("x ="),
        "{:?}",
        r.latex
    );

    let r = eval(&mut worker, "taylor(sin(golden_ratio*x), x=0, 3)");
    assert!(r.ok, "taylor golden_ratio failed: {:?}", r.error);
    assert!(r.latex.is_some());

    // Built-in constants compose with declared symbolic constants.
    let r = assign_friendly(&mut worker, next_id.get(), "phi = const", "phi");
    next_id.set(next_id.get() + 1);
    assert!(r.ok, "assign phi failed: {:?}", r.error);
    let r = assign_friendly(&mut worker, next_id.get(), "g = golden_ratio", "g");
    next_id.set(next_id.get() + 1);
    assert!(r.ok, "assign g=golden_ratio failed: {:?}", r.error);
    let r = eval(&mut worker, "phi + golden_ratio");
    assert!(r.ok, "phi + golden_ratio failed: {:?}", r.error);
    let combined = r.text.as_deref().unwrap_or("");
    assert!(combined.contains("phi"), "{combined:?}");
    let r = eval(&mut worker, "g*x");
    assert!(r.ok, "g*x failed: {:?}", r.error);
    assert!(r.text.as_deref().unwrap_or("").contains('x'));
    let r = assign_friendly(&mut worker, next_id.get(), "2", "phi");
    next_id.set(next_id.get() + 1);
    assert!(r.ok, "reassign phi = 2 failed: {:?}", r.error);
    let r = eval(&mut worker, "phi*x + golden_ratio*x");
    assert!(r.ok, "phi reassigned expression failed: {:?}", r.error);
    assert!(r.text.as_deref().unwrap_or("").contains("x"));

    // Strict session replay resolves built-in constants without autovars.
    let replayed = expect_result(worker.send(&Request::Eval {
        id: next_id.get(),
        kind: EvalKind::Expression,
        code: friendly_code("golden_ratio + 1"),
        name: None,
        plot_path: None,
        plot_style: None,
        replay: true,
    }));
    next_id.set(next_id.get() + 1);
    assert!(
        replayed.ok,
        "replay golden_ratio failed: {:?}",
        replayed.error
    );

    let dir = std::env::temp_dir().join(format!("localcas-constants-plot-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let plot_path = dir.join("golden_ratio.png");
    let _ = std::fs::remove_file(&plot_path);
    let response = worker.send(&Request::Eval {
        id: next_id.get(),
        kind: EvalKind::Plot,
        code: friendly_code("plot(golden_ratio*x, x=0..1)"),
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "plot golden_ratio failed: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    assert!(plot_path.is_file(), "plot image was not written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn physical_constant_aliases_slugs_arithmetic_calculus_plot_and_replay() {
    let mut worker = Worker::spawn();
    let next_id = std::cell::Cell::new(11000u64);
    let eval = |worker: &mut Worker, input: &str| {
        let id = next_id.get();
        next_id.set(id + 1);
        eval_input(worker, id, input)
    };

    let mut alias_text = std::collections::HashMap::new();
    for alias in ALIASES {
        let input = format!("#{alias}");
        let r = eval(&mut worker, &input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        let text = r.text.clone().unwrap_or_default();
        assert!(!text.is_empty(), "{input} returned empty text");
        alias_text.insert(*alias, text);
    }
    assert_eq!(alias_text["c"], alias_text["speed_of_light"]);
    assert_eq!(alias_text["h"], alias_text["Planck"]);
    assert_eq!(alias_text["G"], alias_text["gravitational_constant"]);
    assert_eq!(alias_text["e"], alias_text["elementary_charge"]);
    assert_eq!(alias_text["eV"], alias_text["electron_volt"]);
    assert_eq!(alias_text["R"], alias_text["gas_constant"]);
    assert_eq!(alias_text["alpha"], alias_text["fine_structure"]);
    assert_eq!(alias_text["N_A"], alias_text["Avogadro"]);
    assert_eq!(alias_text["k"], alias_text["Boltzmann"]);
    assert_eq!(alias_text["k"], alias_text["k_B"]);
    assert_eq!(alias_text["sigma"], alias_text["Stefan_Boltzmann"]);
    assert_eq!(alias_text["m_e"], alias_text["electron_mass"]);
    assert_eq!(alias_text["m_p"], alias_text["proton_mass"]);
    assert_eq!(alias_text["m_n"], alias_text["neutron_mass"]);
    assert_eq!(alias_text["u"], alias_text["atomic_mass"]);

    for (input, expected, tolerance, unit) in [
        ("#c", 299792458.0, 0.0, "m/s"),
        ("#hbar", 1.0545718176461565e-34, 1e-12, "s J"),
        ("#epsilon_0", 8.8541878188e-12, 1e-12, "F/m"),
        ("#m_e", 9.1093837139e-31, 1e-12, "kg"),
        ("#k_B", 1.380649e-23, 0.0, "J/K"),
        ("#eV", 1.602176634e-19, 0.0, "J"),
    ] {
        let r = eval(&mut worker, input);
        assert_unit_quantity(&r, input, expected, tolerance, unit);
    }
    let c_outcome = eval(&mut worker, "#c");
    assert!(
        c_outcome
            .text
            .as_deref()
            .is_some_and(|text| text.contains("299792458") && text.contains("m/s")),
        "#c text: {:?}",
        c_outcome.text
    );
    assert!(
        c_outcome.latex.as_deref().is_some_and(
            |latex| latex.contains("299792458") && latex.contains(r"\mathrm{m}/\mathrm{s}")
        ),
        "#c latex: {:?}",
        c_outcome.latex
    );
    let alpha = eval(&mut worker, "#alpha");
    assert!(alpha.ok, "#alpha failed: {:?}", alpha.error);
    let alpha_text = alpha.text.as_deref().unwrap_or("");
    let (alpha_coefficient, alpha_unit) = coefficient_and_unit(alpha_text);
    assert_eq!(
        alpha_unit, "",
        "#alpha should be dimensionless: {alpha_text:?}"
    );
    assert_relative(alpha_coefficient, 0.0072973525643, 1e-12, "#alpha");

    // Lowercase slug lookups resolve against scipy.constants.physical_constants.
    for (slug, alias) in [
        ("speed_of_light_in_vacuum", "c"),
        ("electron_mass", "m_e"),
        ("boltzmann_constant", "k_B"),
        ("planck_constant", "h"),
    ] {
        let input = format!("#{slug}");
        let r = eval(&mut worker, &input);
        assert!(r.ok, "{input} failed: {:?}", r.error);
        assert_eq!(
            r.text.as_deref(),
            Some(alias_text[alias].as_str()),
            "{input}"
        );
    }
    let digit_leading = eval(&mut worker, "#220_lattice_spacing_of_silicon");
    assert_unit_quantity(
        &digit_leading,
        "digit-leading slug",
        1.920155714e-10,
        1e-12,
        "m",
    );

    // Arithmetic, powers, approx, calculus, and session replay.
    let hbar = 1.0545718176461565e-34_f64;
    let c = 299792458.0_f64;
    let e_charge = 1.602176634e-19_f64;
    let m_e = 9.1093837139e-31_f64;
    for (input, expected, unit) in [
        ("2 #hbar", 2.0 * hbar, "s J"),
        ("#hbar * #c", hbar * c, "m J"),
        ("#c^2", c * c, "m^2/s^2"),
        ("#e / #m_e", e_charge / m_e, "C/kg"),
    ] {
        let r = eval(&mut worker, input);
        assert_unit_quantity(&r, input, expected, 1e-8, unit);
    }
    let r = eval(&mut worker, "approx(#c, 12)");
    assert!(r.ok, "approx(#c, 12) failed: {:?}", r.error);
    assert_unit_quantity(&r, "approx(#c, 12)", c, 1e-12, "m/s");
    assert!(
        r.latex
            .as_deref()
            .is_some_and(|latex| latex.contains(r"\mathrm{m}/\mathrm{s}")),
        "approx #c latex: {:?}",
        r.latex
    );

    let r = eval(&mut worker, "d/dx (#hbar*x^2)");
    assert!(r.ok, "diff #hbar failed: {:?}", r.error);
    assert!(
        r.text.as_deref().unwrap_or("").contains('x'),
        "{:?}",
        r.text
    );
    let r = eval(&mut worker, "int #c dx");
    assert!(r.ok, "integrate #c failed: {:?}", r.error);
    assert!(
        r.text.as_deref().unwrap_or("").contains('x'),
        "{:?}",
        r.text
    );
    let r = eval(&mut worker, "solve(#c*x = 1, x)");
    assert!(r.ok, "solve #c failed: {:?}", r.error);
    assert!(
        r.latex.as_deref().unwrap_or("").contains("x ="),
        "{:?}",
        r.latex
    );
    assert!(
        !r.latex
            .as_deref()
            .unwrap_or("")
            .contains("__localcas_unit_")
            && !r.text.as_deref().unwrap_or("").contains("__localcas_unit_"),
        "solve #c leaked internal unit symbols: {:?} / {:?}",
        r.latex,
        r.text
    );
    let r = eval(&mut worker, "simplify(#c/#c)");
    assert!(r.ok, "simplify #c failed: {:?}", r.error);
    let ratio = numeric_text(r.text.as_deref()).expect("simplify #c/#c numeric");
    assert_relative(ratio, 1.0, 1e-12, "simplify #c/#c");

    let replayed = expect_result(worker.send(&Request::Eval {
        id: next_id.get(),
        kind: EvalKind::Expression,
        code: friendly_code("#c"),
        name: None,
        plot_path: None,
        plot_style: None,
        replay: true,
    }));
    next_id.set(next_id.get() + 1);
    assert!(replayed.ok, "replay #c failed: {:?}", replayed.error);
    assert_eq!(replayed.text.as_deref(), Some(alias_text["c"].as_str()));

    // Unit-bearing physical constants compose with unit conversions.
    let hbar_c = hbar * c;
    let r = eval(&mut worker, "#hbar * #c to eV nm");
    assert_unit_quantity(
        &r,
        "#hbar * #c to eV nm",
        hbar_c / (e_charge * 1e-9),
        1e-9,
        "eV nm",
    );
    assert!(
        r.latex
            .as_deref()
            .is_some_and(|latex| latex.contains(r"\mathrm{eV}\,\mathrm{nm}")),
        "#hbar*c latex: {:?}",
        r.latex
    );
    let r = eval(&mut worker, "#k_B * 300 K to eV");
    assert_unit_quantity(
        &r,
        "#k_B * 300 K to eV",
        1.380649e-23 * 300.0 / e_charge,
        1e-9,
        "eV",
    );
    assert!(
        r.latex
            .as_deref()
            .is_some_and(|latex| latex.contains(r"\mathrm{eV}")),
        "#k_B*300 K latex: {:?}",
        r.latex
    );

    let dir = std::env::temp_dir().join(format!(
        "localcas-constants-phys-plot-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let plot_path = dir.join("alpha.png");
    let _ = std::fs::remove_file(&plot_path);
    let response = worker.send(&Request::Eval {
        id: next_id.get(),
        kind: EvalKind::Plot,
        code: friendly_code("plot(#alpha*x, x=0..1)"),
        name: None,
        plot_path: Some(plot_path.to_string_lossy().into_owned()),
        plot_style: None,
        replay: false,
    });
    let r = expect_result(response);
    assert!(r.ok, "plot #alpha failed: {:?}", r.error);
    assert_eq!(
        r.image_path.as_deref(),
        Some(plot_path.to_string_lossy().as_ref())
    );
    assert!(plot_path.is_file(), "plot image was not written");
    let _ = std::fs::remove_dir_all(&dir);

    // Raw `sage:` code is untouched and evaluates in the shared Sage namespace.
    let raw = expect_result(worker.eval(next_id.get(), EvalKind::Raw, "golden_ratio"));
    next_id.set(next_id.get() + 1);
    assert!(raw.ok, "raw sage failed: {:?}", raw.error);
    assert_eq!(raw.text.as_deref(), Some("golden_ratio"));
    let raw_hash = expect_result(worker.eval(next_id.get(), EvalKind::Raw, "#c"));
    assert!(raw_hash.ok, "raw comment failed: {:?}", raw_hash.error);
}

#[test]
fn physical_constant_errors_and_missing_scipy_are_friendly_and_survive() {
    let mut worker = Worker::spawn();
    let r = expect_result(worker.eval(12000, EvalKind::Expression, &friendly_code("#foo_bar")));
    assert!(!r.ok, "unknown slug should fail");
    let err = r.error.expect("unknown slug error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    assert!(
        err.message.contains("foo_bar") && err.message.to_lowercase().contains("physical constant"),
        "unexpected unknown slug error: {:?}",
        err.message
    );
    // Worker survives an unknown slug.
    let r = expect_result(worker.eval(12001, EvalKind::Expression, &friendly_code("#c")));
    assert!(r.ok, "worker did not survive unknown slug: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("299792458 m/s"));

    // Deterministic missing-SciPy hook: friendly ValueError, Sage constants
    // still work, and the worker stays alive.
    let mut hidden = spawn_worker_with_env(&[("LOCALCAS_TEST_HIDE_SCIPY", "1")]);
    let r = expect_result(hidden.eval(12100, EvalKind::Expression, &friendly_code("#c")));
    assert!(!r.ok, "hidden SciPy should fail #c");
    let err = r.error.expect("missing SciPy error");
    assert_eq!(err.kind, "ValueError", "{err:?}");
    let lower = err.message.to_lowercase();
    assert!(
        lower.contains("scipy") && (lower.contains("unavailable") || lower.contains("could not")),
        "unexpected missing SciPy error: {:?}",
        err.message
    );
    let r = expect_result(hidden.eval(12101, EvalKind::Expression, &friendly_code("golden_ratio")));
    assert!(r.ok, "hidden SciPy broke Sage constants: {:?}", r.error);
    assert_eq!(r.text.as_deref(), Some("golden_ratio"));
    let r = expect_result(hidden.eval(12102, EvalKind::Expression, &friendly_code("#c")));
    assert!(!r.ok, "hidden SciPy should still fail #c after other eval");
    assert_eq!(
        r.error.expect("second missing SciPy error").kind,
        "ValueError"
    );
    // Worker still answers protocol pings after the missing-SciPy errors.
    let pong = hidden.send(&Request::Ping { id: 12103 });
    assert!(matches!(pong, Response::Pong { id: 12103, .. }));
}

fn is_physical_slug(name: &str) -> bool {
    let mut segments = name.split('_');
    let Some(first) = segments.next() else {
        return false;
    };
    if first.is_empty()
        || !first
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
    {
        return false;
    }
    let mut saw_separator = false;
    for segment in segments {
        saw_separator = true;
        if segment.is_empty()
            || !segment
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
        {
            return false;
        }
    }
    saw_separator
}

#[test]
fn constants_catalog_reports_real_runtime_scipy_metadata() {
    let mut worker = Worker::spawn();
    let response = worker.send(&Request::Constants { id: 13000 });
    let (id, ok, available, codata, entries, error) = match response {
        Response::Constants {
            id,
            ok,
            available,
            codata,
            entries,
            error,
        } => (id, ok, available, codata, entries, error),
        other => panic!("expected constants response, got {other:?}"),
    };
    assert_eq!(id, 13000);
    assert!(ok, "constants catalog request should succeed");
    assert!(
        available,
        "real SciPy should be available in this environment"
    );
    assert_eq!(codata.as_deref(), Some("CODATA 2022"));
    assert!(
        error.is_none(),
        "available catalog must have no error: {error:?}"
    );
    assert_eq!(entries.len(), 445, "SciPy physical_constants entry count");

    let mut names = std::collections::HashSet::new();
    let mut titles = std::collections::HashSet::new();
    let mut alias_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for entry in &entries {
        assert!(is_physical_slug(&entry.name), "bad slug {:?}", entry.name);
        assert!(
            names.insert(entry.name.as_str()),
            "duplicate slug {:?}",
            entry.name
        );
        assert!(
            !entry.title.is_empty() && titles.insert(entry.title.as_str()),
            "bad/duplicate title {:?}",
            entry.title
        );
        assert_eq!(entry.scipy_key, entry.title);
        assert!(
            entry.value.parse::<f64>().is_ok(),
            "value not numeric for {:?}: {:?}",
            entry.title,
            entry.value
        );
        assert!(
            entry.uncertainty.parse::<f64>().is_ok(),
            "uncertainty not numeric for {:?}: {:?}",
            entry.title,
            entry.uncertainty
        );
        assert!(
            entry.relative_uncertainty.parse::<f64>().is_ok(),
            "relative uncertainty not numeric for {:?}: {:?}",
            entry.title,
            entry.relative_uncertainty
        );
        for alias in &entry.aliases {
            *alias_counts.entry(alias.as_str()).or_default() += 1;
        }
    }
    assert_eq!(names.len(), 445);
    for window in entries.windows(2) {
        assert!(
            window[0].title <= window[1].title,
            "entries must be sorted by title: {:?} then {:?}",
            window[0].title,
            window[1].title
        );
    }

    let light = entries
        .iter()
        .find(|entry| entry.title == "speed of light in vacuum")
        .expect("speed of light entry");
    assert_eq!(light.name, "speed_of_light_in_vacuum");
    assert_eq!(light.value, "299792458.0");
    assert_eq!(light.unit, "m s^-1");
    assert_eq!(light.uncertainty, "0.0");
    assert_eq!(light.relative_uncertainty, "0.0");
    assert_eq!(light.aliases, vec!["c", "speed_of_light"]);

    let electron = entries
        .iter()
        .find(|entry| entry.title == "electron mass")
        .expect("electron mass entry");
    assert_eq!(electron.name, "electron_mass");
    assert!(electron.value.parse::<f64>().unwrap() > 0.0);
    assert!(!electron.unit.is_empty());
    assert!(electron.uncertainty.parse::<f64>().unwrap() >= 0.0);
    assert!(electron.relative_uncertainty.parse::<f64>().unwrap() > 0.0);
    assert_eq!(electron.aliases, vec!["m_e", "electron_mass"]);

    // Every named alias from the Task 43 metadata table is attached exactly
    // once and to an existing `#name`-resolvable SciPy key.
    for alias in ALIASES {
        assert_eq!(
            alias_counts.get(alias).copied().unwrap_or(0),
            1,
            "alias #{alias} should be attached to exactly one catalog entry"
        );
    }

    // Resolver check covers every runtime slug and every named alias.
    let validator = r#"
import sys
mod = sys.modules['__main__']
table = mod._localcas_scipy_constants()[1]
resolved = 0
for key, (value, unit, uncertainty) in table.items():
    slug = mod._localcas_physical_constant_slug(key)
    resolved_key, resolved_value, _unit, _uncertainty = (
        mod._localcas_physical_constant_resolve(slug, table)
    )
    assert resolved_key == key
    assert resolved_value == float(value)
    resolved += 1
for alias in mod._PHYSICAL_CONSTANT_ALIASES:
    resolved_key, _value, _unit, _uncertainty = (
        mod._localcas_physical_constant_resolve(alias, table)
    )
    assert resolved_key in table
    resolved += 1
print("RESOLVED", resolved)
"#;
    let resolved = expect_result(worker.eval(13001, EvalKind::Raw, validator));
    assert!(
        resolved.ok,
        "resolver validation failed: {:?}",
        resolved.error
    );
    let expected_resolved = 445 + ALIASES.len();
    assert!(
        resolved
            .stdout
            .contains(&format!("RESOLVED {expected_resolved}")),
        "expected {expected_resolved} slugs + aliases resolved, stdout was {:?}",
        resolved.stdout
    );
}

#[test]
fn constants_catalog_missing_scipy_is_unavailable_and_worker_survives() {
    let mut hidden = spawn_worker_with_env(&[("LOCALCAS_TEST_HIDE_SCIPY", "1")]);
    let response = hidden.send(&Request::Constants { id: 13100 });
    match response {
        Response::Constants {
            id,
            ok,
            available,
            codata,
            entries,
            error,
        } => {
            assert_eq!(id, 13100);
            assert!(ok, "unavailable catalog is still a successful request");
            assert!(!available);
            assert_eq!(codata, None);
            assert!(entries.is_empty());
            let error = error.expect("unavailable catalog must carry a reason");
            assert_eq!(error.kind, "ImportError");
            assert_eq!(
                error.message,
                "SciPy is not available in the configured Sage Python; physical constants are unavailable."
            );
        }
        other => panic!("expected constants response, got {other:?}"),
    }

    // Missing SciPy does not break catalog re-requests or Sage constants.
    let again = hidden.send(&Request::Constants { id: 13101 });
    match again {
        Response::Constants {
            id,
            ok,
            available,
            error,
            ..
        } => {
            assert_eq!(id, 13101);
            assert!(ok);
            assert!(!available);
            assert_eq!(error.expect("reason on repeat").kind, "ImportError");
        }
        other => panic!("expected constants response, got {other:?}"),
    }
    let sage =
        expect_result(hidden.eval(13102, EvalKind::Expression, &friendly_code("golden_ratio")));
    assert!(
        sage.ok,
        "Sage constants broken when SciPy is hidden: {:?}",
        sage.error
    );
    assert_eq!(sage.text.as_deref(), Some("golden_ratio"));
    let pong = hidden.send(&Request::Ping { id: 13103 });
    assert!(matches!(pong, Response::Pong { id: 13103, .. }));
}
