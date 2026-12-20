use std::sync::LazyLock;

use super::model::Formula;

pub const GRADUATE_SUBJECT: &str = "Graduate Particle & High-Energy Physics";

/// Explicit coverage checklist: `(subject, topic, minimum entries)`.
///
/// Every topic named in issue #29 is represented here; tests guarantee each
/// topic has at least the listed minimum number of built-in formulas.
pub const COVERAGE_TOPICS: &[(&str, &str, usize)] = &[
    ("Mechanics", "Kinematics", 2),
    ("Mechanics", "Newton's Laws", 2),
    ("Mechanics", "Friction & Inclined Planes", 2),
    ("Mechanics", "Circular Motion", 2),
    ("Mechanics", "Work & Energy", 2),
    ("Mechanics", "Momentum & Impulse", 2),
    ("Mechanics", "Collisions", 2),
    ("Mechanics", "Rotational Dynamics", 2),
    ("Mechanics", "Torque & Angular Momentum", 2),
    ("Mechanics", "Moments of Inertia", 2),
    ("Mechanics", "Gravitation, Orbits & Kepler", 2),
    ("Mechanics", "Oscillations (SHM)", 2),
    ("Mechanics", "Damped & Driven Oscillations", 2),
    ("Mechanics", "Wave Mechanics", 2),
    ("Mechanics", "Fluid Statics", 2),
    ("Mechanics", "Fluid Dynamics", 2),
    (
        "Thermodynamics & Statistical Mechanics",
        "Temperature Scales",
        2,
    ),
    (
        "Thermodynamics & Statistical Mechanics",
        "Thermal Expansion",
        2,
    ),
    (
        "Thermodynamics & Statistical Mechanics",
        "Calorimetry & Latent Heat",
        2,
    ),
    ("Thermodynamics & Statistical Mechanics", "Heat Transfer", 2),
    (
        "Thermodynamics & Statistical Mechanics",
        "Ideal Gas Laws",
        2,
    ),
    (
        "Thermodynamics & Statistical Mechanics",
        "Kinetic Theory",
        2,
    ),
    (
        "Thermodynamics & Statistical Mechanics",
        "Thermodynamic Processes",
        2,
    ),
    (
        "Thermodynamics & Statistical Mechanics",
        "First & Second Law",
        2,
    ),
    (
        "Thermodynamics & Statistical Mechanics",
        "Heat Engines & Carnot",
        2,
    ),
    ("Thermodynamics & Statistical Mechanics", "Entropy", 2),
    (
        "Thermodynamics & Statistical Mechanics",
        "Thermodynamic Potentials",
        2,
    ),
    (
        "Thermodynamics & Statistical Mechanics",
        "Statistical Distributions",
        2,
    ),
    (
        "Thermodynamics & Statistical Mechanics",
        "Partition Functions",
        2,
    ),
    ("Electromagnetism & Circuits", "Coulomb's Law", 2),
    (
        "Electromagnetism & Circuits",
        "Electric Field & Potential",
        2,
    ),
    ("Electromagnetism & Circuits", "Gauss's Law", 2),
    ("Electromagnetism & Circuits", "Dipoles", 2),
    (
        "Electromagnetism & Circuits",
        "Capacitance & Dielectrics",
        2,
    ),
    ("Electromagnetism & Circuits", "DC Circuits", 2),
    ("Electromagnetism & Circuits", "RC Circuits", 2),
    ("Electromagnetism & Circuits", "Biot-Savart & Ampere", 2),
    ("Electromagnetism & Circuits", "Lorentz Force", 2),
    ("Electromagnetism & Circuits", "Charged Particle Motion", 2),
    ("Electromagnetism & Circuits", "Induction & Faraday", 2),
    ("Electromagnetism & Circuits", "Inductance & RL", 2),
    ("Electromagnetism & Circuits", "AC Circuits & Phasors", 2),
    ("Electromagnetism & Circuits", "Resonance", 2),
    ("Electromagnetism & Circuits", "Maxwell's Equations", 2),
    ("Electromagnetism & Circuits", "EM Waves & Poynting", 2),
    ("Waves, Optics & Modern Physics", "Wave Equation", 2),
    ("Waves, Optics & Modern Physics", "Sound & Doppler", 2),
    (
        "Waves, Optics & Modern Physics",
        "Superposition & Standing Waves",
        2,
    ),
    (
        "Waves, Optics & Modern Physics",
        "Reflection & Refraction",
        2,
    ),
    ("Waves, Optics & Modern Physics", "Mirrors & Lenses", 2),
    (
        "Waves, Optics & Modern Physics",
        "Interference & Diffraction",
        2,
    ),
    ("Waves, Optics & Modern Physics", "Gratings & Rayleigh", 2),
    ("Waves, Optics & Modern Physics", "Polarization", 2),
    ("Waves, Optics & Modern Physics", "Photoelectric Effect", 2),
    ("Waves, Optics & Modern Physics", "Compton Scattering", 2),
    (
        "Waves, Optics & Modern Physics",
        "de Broglie & Matter Waves",
        2,
    ),
    ("Waves, Optics & Modern Physics", "Bohr Model & Hydrogen", 2),
    ("Waves, Optics & Modern Physics", "Quantum Bound States", 2),
    (
        "Waves, Optics & Modern Physics",
        "Uncertainty & Quantum Numbers",
        2,
    ),
    ("Waves, Optics & Modern Physics", "Spin & Zeeman", 2),
    ("Waves, Optics & Modern Physics", "Radioactivity & Decay", 2),
    (
        "Waves, Optics & Modern Physics",
        "Nuclear Binding & Mass-Energy",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Lorentz Transformations",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Time Dilation & Length Contraction",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Relativistic Momentum & Energy",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Relativistic Doppler",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Astrophysics",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Constants & Unit Conversions",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Trigonometric Identities",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Derivatives",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Integrals",
        2,
    ),
    (
        "Relativity, Astrophysics & Mathematical Toolbox",
        "Approximations",
        2,
    ),
    (GRADUATE_SUBJECT, "Standard Model", 10),
    (GRADUATE_SUBJECT, "QED", 10),
    (GRADUATE_SUBJECT, "QCD", 10),
    (GRADUATE_SUBJECT, "QFT", 10),
    (GRADUATE_SUBJECT, "Accelerator Physics", 10),
    (GRADUATE_SUBJECT, "Collider & HEP Phenomenology", 10),
];

pub const LEVELS: &[&str] = &["Introductory", "Intermediate", "Advanced", "Graduate"];

const MECHANICS_JSON: &str = include_str!("data/mechanics.json");
const THERMO_JSON: &str = include_str!("data/thermo.json");
const ELECTROMAGNETISM_JSON: &str = include_str!("data/electromagnetism.json");
const WAVES_MODERN_JSON: &str = include_str!("data/waves_modern.json");
const RELATIVITY_MATH_JSON: &str = include_str!("data/relativity_math.json");
const PARTICLE_HEP_JSON: &str = include_str!("data/particle_hep.json");

static BUILTINS: LazyLock<Vec<Formula>> = LazyLock::new(|| {
    let mut formulas = Vec::new();
    for (name, json) in [
        ("mechanics.json", MECHANICS_JSON),
        ("thermo.json", THERMO_JSON),
        ("electromagnetism.json", ELECTROMAGNETISM_JSON),
        ("waves_modern.json", WAVES_MODERN_JSON),
        ("relativity_math.json", RELATIVITY_MATH_JSON),
        ("particle_hep.json", PARTICLE_HEP_JSON),
    ] {
        let parsed: Vec<Formula> = serde_json::from_str(json)
            .unwrap_or_else(|error| panic!("embedded formula data {name} is invalid: {error}"));
        formulas.extend(parsed);
    }
    formulas
});

pub fn builtin_formulas() -> &'static [Formula] {
    &BUILTINS
}

pub fn subjects() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for (subject, _, _) in COVERAGE_TOPICS {
        if !out.contains(subject) {
            out.push(subject);
        }
    }
    out
}

pub fn topics_for_subject(subject: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for (subj, topic, _) in COVERAGE_TOPICS {
        if *subj == subject && !out.contains(topic) {
            out.push(topic);
        }
    }
    out
}

pub fn all_topics() -> Vec<&'static str> {
    let mut out = Vec::new();
    for (_, topic, _) in COVERAGE_TOPICS {
        if !out.contains(topic) {
            out.push(topic);
        }
    }
    out
}
