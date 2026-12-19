use std::collections::HashSet;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

pub mod store;

pub use store::{atomic_write, validate_formula, FormulaStore, ValidationError, RECENT_CAP};

pub const GRADUATE_SUBJECT: &str = "Graduate Particle & High-Energy Physics";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormulaVariable {
    pub symbol: String,
    pub meaning: String,
    pub units: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formula {
    pub id: String,
    pub title: String,
    pub subject: String,
    pub topic: String,
    pub tags: Vec<String>,
    pub level: String,
    pub latex: String,
    pub description: String,
    pub variables: Vec<FormulaVariable>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub alternate_forms: Vec<String>,
    #[serde(default)]
    pub constants: Vec<String>,
    #[serde(default)]
    pub friendly_example: Option<String>,
    #[serde(default)]
    pub sage_equivalent: Option<String>,
}

impl Default for Formula {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            subject: String::new(),
            topic: String::new(),
            tags: Vec::new(),
            level: "Introductory".to_string(),
            latex: String::new(),
            description: String::new(),
            variables: Vec::new(),
            assumptions: Vec::new(),
            notes: Vec::new(),
            alternate_forms: Vec::new(),
            constants: Vec::new(),
            friendly_example: None,
            sage_equivalent: None,
        }
    }
}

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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormulaFilter {
    pub subject: Option<String>,
    pub topic: Option<String>,
    pub level: Option<String>,
    pub favorites_only: bool,
}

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

fn formula_haystack(formula: &Formula) -> String {
    let mut out = String::new();
    out.push_str(&formula.id);
    out.push(' ');
    out.push_str(&formula.title);
    out.push(' ');
    out.push_str(&formula.subject);
    out.push(' ');
    out.push_str(&formula.topic);
    out.push(' ');
    out.push_str(&formula.level);
    out.push(' ');
    out.push_str(&formula.description);
    out.push(' ');
    out.push_str(&formula.latex);
    for tag in &formula.tags {
        out.push(' ');
        out.push_str(tag);
    }
    for variable in &formula.variables {
        out.push(' ');
        out.push_str(&variable.symbol);
        out.push(' ');
        out.push_str(&variable.meaning);
        out.push(' ');
        out.push_str(&variable.units);
    }
    for item in formula
        .assumptions
        .iter()
        .chain(formula.notes.iter())
        .chain(formula.alternate_forms.iter())
        .chain(formula.constants.iter())
    {
        out.push(' ');
        out.push_str(item);
    }
    if let Some(example) = &formula.friendly_example {
        out.push(' ');
        out.push_str(example);
    }
    if let Some(sage) = &formula.sage_equivalent {
        out.push(' ');
        out.push_str(sage);
    }
    out.to_lowercase()
}

pub fn formula_matches(
    formula: &Formula,
    query: &str,
    filter: &FormulaFilter,
    favorites: &HashSet<String>,
) -> bool {
    if let Some(subject) = &filter.subject {
        if formula.subject != *subject {
            return false;
        }
    }
    if let Some(topic) = &filter.topic {
        if formula.topic != *topic {
            return false;
        }
    }
    if let Some(level) = &filter.level {
        if formula.level != *level {
            return false;
        }
    }
    if filter.favorites_only && !favorites.contains(&formula.id) {
        return false;
    }
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|token| token.to_lowercase())
        .collect();
    if tokens.is_empty() {
        return true;
    }
    let haystack = formula_haystack(formula);
    tokens.iter().all(|token| haystack.contains(token))
}

pub fn search_formulas<'a, I>(
    formulas: I,
    query: &str,
    filter: &FormulaFilter,
    favorites: &HashSet<String>,
) -> Vec<&'a Formula>
where
    I: IntoIterator<Item = &'a Formula>,
{
    formulas
        .into_iter()
        .filter(|formula| formula_matches(formula, query, filter, favorites))
        .collect()
}

/// Input loaded when the user presses Insert for a formula.
///
/// A friendly example is preferred; otherwise `sage: <equivalent>` is used.
/// Returns `None` when neither is available.
pub fn formula_insert_input(formula: &Formula) -> Option<String> {
    if let Some(example) = &formula.friendly_example {
        let trimmed = example.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if let Some(sage) = &formula.sage_equivalent {
        let trimmed = sage.trim();
        if !trimmed.is_empty() {
            return Some(format!("sage: {trimmed}"));
        }
    }
    None
}

pub fn recent_formulas<'a>(formulas: &'a [Formula], recent: &[String]) -> Vec<&'a Formula> {
    recent
        .iter()
        .filter_map(|id| formulas.iter().find(|formula| formula.id == *id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{rasterize_latex, MathStyle};
    use std::collections::{HashMap, HashSet};

    #[test]
    fn builtin_catalog_has_at_least_320_unique_valid_formulas() {
        let formulas = builtin_formulas();
        assert!(
            formulas.len() >= 320,
            "expected at least 320 built-in formulas, found {}",
            formulas.len()
        );
        let mut ids = HashSet::new();
        for formula in formulas {
            assert!(
                ids.insert(formula.id.clone()),
                "duplicate id {}",
                formula.id
            );
            assert!(!formula.id.trim().is_empty());
            assert!(!formula.title.trim().is_empty(), "{} title", formula.id);
            assert!(!formula.subject.trim().is_empty(), "{} subject", formula.id);
            assert!(!formula.topic.trim().is_empty(), "{} topic", formula.id);
            assert!(!formula.level.trim().is_empty(), "{} level", formula.id);
            assert!(
                LEVELS.contains(&formula.level.as_str()),
                "{} has unknown level {:?}",
                formula.id,
                formula.level
            );
            assert!(!formula.latex.trim().is_empty(), "{} latex", formula.id);
            assert!(
                !formula.description.trim().is_empty(),
                "{} description",
                formula.id
            );
            assert!(!formula.tags.is_empty(), "{} tags", formula.id);
            assert!(
                formula.tags.iter().all(|tag| !tag.trim().is_empty()),
                "{} empty tag",
                formula.id
            );
            assert!(!formula.variables.is_empty(), "{} variables", formula.id);
            for variable in &formula.variables {
                assert!(
                    !variable.symbol.trim().is_empty()
                        && !variable.meaning.trim().is_empty()
                        && !variable.units.trim().is_empty(),
                    "{} has incomplete variable row: {variable:?}",
                    formula.id
                );
            }
            assert!(
                !formula.assumptions.is_empty(),
                "{} should document assumptions",
                formula.id
            );
            assert!(
                !formula.notes.is_empty(),
                "{} should include a note",
                formula.id
            );
            assert!(
                crate::render::validate_latex(&formula.latex).is_ok(),
                "{} has invalid LaTeX: {}",
                formula.id,
                formula.latex
            );
            if let Some(example) = &formula.friendly_example {
                assert!(!example.trim().is_empty(), "{} blank example", formula.id);
                let compiled = crate::mathlang::compile(example).unwrap_or_else(|diags| {
                    panic!(
                        "{} friendly example `{example}` failed to compile: {diags:?}",
                        formula.id
                    )
                });
                assert!(
                    !compiled.sage_code.trim().is_empty(),
                    "{} example compiled to empty Sage",
                    formula.id
                );
            }
            if let Some(sage) = &formula.sage_equivalent {
                assert!(!sage.trim().is_empty(), "{} blank sage", formula.id);
            }
            for alternative in &formula.alternate_forms {
                assert!(
                    !alternative.trim().is_empty(),
                    "{} has a blank alternate form",
                    formula.id
                );
                assert!(
                    crate::render::validate_latex(alternative).is_ok(),
                    "{} alternate form has invalid LaTeX: {alternative}",
                    formula.id
                );
            }
        }
    }

    #[test]
    fn graduate_formulas_document_units_metric_and_sign_conventions() {
        let mut graduate_count = 0usize;
        let mut graduate_with_alternates = 0usize;
        for formula in builtin_formulas() {
            let convention_text = formula
                .assumptions
                .iter()
                .chain(formula.notes.iter())
                .cloned()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            let generic_note = formula
                .notes
                .iter()
                .any(|note| note == "Standard textbook relation; SI units unless noted.");
            let has_gev_units = formula
                .variables
                .iter()
                .any(|variable| variable.units.to_lowercase().contains("gev"));
            let documents_natural = convention_text.contains("natural units")
                && (convention_text.contains("hbar = c = 1")
                    || convention_text.contains("ℏ = c = 1"));
            let documents_si = convention_text.contains("si units");

            if formula.subject == GRADUATE_SUBJECT {
                graduate_count += 1;
                assert!(
                    !generic_note,
                    "{} still carries the generic SI template note",
                    formula.id
                );
                assert!(
                    documents_natural || documents_si,
                    "{} must document natural units (hbar = c = 1) or SI units in assumptions/notes",
                    formula.id
                );
                assert!(
                    !formula.assumptions.is_empty() && !formula.notes.is_empty(),
                    "{} must have per-entry assumptions and notes",
                    formula.id
                );
                if matches!(
                    formula.topic.as_str(),
                    "Standard Model" | "QED" | "QCD" | "QFT"
                ) {
                    assert!(
                        documents_natural && convention_text.contains("metric"),
                        "{} must state natural units and metric conventions",
                        formula.id
                    );
                }
                if formula.topic == "Accelerator Physics" {
                    assert!(
                        documents_si,
                        "{} accelerator entry must state SI conventions",
                        formula.id
                    );
                }
                if !formula.alternate_forms.is_empty() {
                    graduate_with_alternates += 1;
                }
            }

            if has_gev_units {
                assert!(
                    convention_text.contains("gev"),
                    "{} has GeV variables but does not explain GeV conventions",
                    formula.id
                );
                assert!(
                    documents_natural || documents_si,
                    "{} has GeV variables without an explicit natural-units or SI convention statement",
                    formula.id
                );
            }
        }
        assert!(graduate_count >= 70, "graduate formulas: {graduate_count}");
        assert!(
            graduate_with_alternates >= 8,
            "expected at least 8 graduate entries with documented alternate forms, found {graduate_with_alternates}"
        );
    }

    #[test]
    fn corrected_formula_and_convention_invariants_hold() {
        let get = |id: &str| {
            builtin_formulas()
                .iter()
                .find(|formula| formula.id == id)
                .unwrap_or_else(|| panic!("missing formula {id}"))
        };

        // Deep inelastic scattering longitudinal term has coefficient -y^2/2.
        let dis = get("hep-qcd-dis-cross-section");
        assert!(
            dis.latex.contains(r"- \frac{y^{2}}{2}F_{L}"),
            "unexpected DIS latex: {}",
            dis.latex
        );
        assert!(!dis.latex.contains(r"- y^{2}F_{L}"));

        // Thin-film constructive reflection with one phase flip.
        let thin_film = get("wav-thin-film");
        assert!(thin_film.latex.contains(r"m + \frac{1}{2}"));
        assert!(thin_film.assumptions[0].contains("one reflection"));
        assert!(thin_film.notes.iter().any(|note| {
            note.contains("two reflection phase flips") && note.contains("2 n t = m lambda")
        }));
        assert!(thin_film
            .alternate_forms
            .iter()
            .any(|form| form.contains(r"2 n t = m\lambda")));

        // External work sign convention is consistent with the potential integral.
        let potential = get("em-potential-work");
        assert!(potential
            .latex
            .contains(r"\Delta V = \frac{W_{\mathrm{ext}}}{q}"));
        assert!(!potential.latex.contains(r"-\frac{W_{\mathrm{ext}}}{q}"));
        assert!(potential
            .latex
            .contains(r"-\int_{A}^{B} \vec{E}\cdot d\vec{r}"));

        // Kepler third-law example uses a physically sensible GM value.
        let kepler = get("mech-kepler-third");
        let example = kepler
            .friendly_example
            .as_deref()
            .expect("kepler friendly example");
        assert!(example.contains("3.986"), "example: {example}");
        assert!(!example.contains("9.81"));

        // Inclined normal-force duplicate removed in favour of a distinct Newton's-law entry.
        assert!(builtin_formulas()
            .iter()
            .all(|formula| formula.id != "mech-newton-friction-normal"));
        let apparent_weight = get("mech-newton-apparent-weight");
        assert!(apparent_weight.latex.contains(r"g + a"));
        assert!(apparent_weight.friendly_example.is_some());
    }

    #[test]
    fn final_review_data_cleanup_invariants_hold() {
        let get = |id: &str| {
            builtin_formulas()
                .iter()
                .find(|formula| formula.id == id)
                .unwrap_or_else(|| panic!("missing formula {id}"))
        };

        // Thin-film two-flip example names a valid two-flip geometry.
        let thin_film = get("wav-thin-film");
        let thin_notes = thin_film.notes.join(" ");
        assert!(
            thin_notes.contains("n_above < n_film < n_substrate"),
            "thin-film note must give a valid two-flip example: {thin_notes}"
        );
        assert!(
            !thin_notes.contains("low-index film between higher-index media"),
            "low-index film between higher-index media is only one flip: {thin_notes}"
        );
        assert!(thin_notes.contains("2 n t = m lambda"));

        // Forward-backward asymmetry integrates the forward and backward
        // hemispheres with separate explicit limits.
        let afb = get("hep-coll-z-afb");
        assert!(
            afb.latex.contains(r"\sigma_{F} = \int_{0}^{1}"),
            "AFB latex missing forward integral: {}",
            afb.latex
        );
        assert!(
            afb.latex.contains(r"\sigma_{B} = \int_{-1}^{0}"),
            "AFB latex missing backward integral: {}",
            afb.latex
        );
        assert!(!afb.latex.contains(r"\sigma_{F,B}"));
        assert!(!afb.latex.contains(r"\pm 1}"));
        assert!(afb.description.contains("forward"));
        assert!(afb.description.contains("backward"));

        // Momentum fraction x is dimensionless.
        let parton_luminosity = get("hep-qcd-parton-luminosity");
        let x_variable = parton_luminosity
            .variables
            .iter()
            .find(|variable| variable.symbol == "x")
            .expect("parton luminosity x variable");
        assert_eq!(x_variable.units, "dimensionless");

        // SI luminosity/beam-size/pileup relations must not claim natural units
        // in their assumptions, and beam size only needs SI length/emittance.
        for id in [
            "hep-coll-luminosity-event-rate",
            "hep-coll-beam-sigma",
            "hep-coll-pileup",
        ] {
            let formula = get(id);
            let assumptions = formula.assumptions.join(" ").to_lowercase();
            assert!(
                !assumptions.contains("natural units")
                    && !assumptions.contains("hbar = c = 1")
                    && !assumptions.contains("ℏ = c = 1"),
                "{id} assumptions still claim natural units: {assumptions}"
            );
            assert!(
                assumptions.contains("si units"),
                "{id} assumptions should state SI units: {assumptions}"
            );
        }
        let beam_sigma = get("hep-coll-beam-sigma");
        let beam_assumptions = beam_sigma.assumptions.join(" ").to_lowercase();
        assert!(!beam_assumptions.contains("luminosity"));
        assert!(!beam_assumptions.contains("cross section"));

        // Variable legends cover critical/alternate-form symbols.
        for (id, symbol) in [
            ("hep-acc-critical-energy", "omega_c"),
            ("hep-acc-critical-energy", "epsilon_c"),
            ("hep-acc-synchrotron-radiation-power", "r_e"),
            ("hep-acc-synchrotron-radiation-power", "m_e"),
            ("hep-acc-synchrotron-energy-loss", "r_e"),
            ("hep-acc-synchrotron-energy-loss", "m_e"),
            ("hep-acc-synchrotron-energy-loss", "c"),
            ("hep-coll-z-peak", "Br"),
            ("em-faraday-law", "N"),
            ("hep-sm-fermi-constant", "hbar"),
            ("hep-sm-fermi-constant", "c"),
        ] {
            let formula = get(id);
            assert!(
                formula.variables.iter().any(|v| v.symbol == symbol),
                "{id} legend missing {symbol}"
            );
        }
        for formula in builtin_formulas() {
            let all_latex = std::iter::once(formula.latex.as_str())
                .chain(formula.alternate_forms.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(" ");
            let symbols: HashSet<&str> = formula
                .variables
                .iter()
                .map(|variable| variable.symbol.as_str())
                .collect();
            for (token, symbol) in [
                (r"\omega_{c}", "omega_c"),
                (r"r_{e}", "r_e"),
                (r"m_{e}", "m_e"),
                (r"\mathrm{Br}", "Br"),
                (r"\hbar", "hbar"),
            ] {
                if all_latex.contains(token) {
                    assert!(
                        symbols.contains(symbol),
                        "{} uses {token} but legend lacks {symbol}",
                        formula.id
                    );
                }
            }
            if formula.id == "em-faraday-law" {
                assert!(all_latex.contains(r"-N\frac"));
                assert!(symbols.contains("N"));
            }
        }

        // README claim matches the catalog: radian units/convention are noted
        // in legends or prose rather than claimed for every angular formula.
        let readme = include_str!("../../README.md");
        let readme_normalized = readme.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(readme_normalized.contains(
            "angular quantities carry `rad` units in variable legends or state the radian convention"
        ));
        assert!(!readme_normalized
            .contains("dimensionless angular formulas state the radian convention"));
    }

    #[test]
    fn coverage_checklist_topics_are_all_represented_with_minimums() {
        let formulas = builtin_formulas();
        let mut counts: HashMap<(&str, &str), usize> = HashMap::new();
        for formula in formulas {
            *counts
                .entry((formula.subject.as_str(), formula.topic.as_str()))
                .or_default() += 1;
        }
        assert!(COVERAGE_TOPICS.len() >= 78, "coverage checklist too small");
        for (subject, topic, minimum) in COVERAGE_TOPICS {
            let count = counts.get(&(*subject, *topic)).copied().unwrap_or(0);
            assert!(
                count >= *minimum,
                "topic {subject} / {topic} has {count} formulas, need at least {minimum}"
            );
        }
        let graduate: usize = COVERAGE_TOPICS
            .iter()
            .filter(|(subject, _, _)| *subject == GRADUATE_SUBJECT)
            .map(|(subject, topic, _)| counts.get(&(*subject, *topic)).copied().unwrap_or(0))
            .sum();
        assert!(
            graduate >= 70,
            "expected at least 70 graduate particle/HEP formulas, found {graduate}"
        );
        for (_, topic, _) in COVERAGE_TOPICS
            .iter()
            .filter(|(subject, _, _)| *subject == GRADUATE_SUBJECT)
        {
            let count = counts
                .get(&(GRADUATE_SUBJECT, *topic))
                .copied()
                .unwrap_or(0);
            assert!(
                count >= 10,
                "graduate topic {topic} has {count} formulas, need at least 10"
            );
        }
        // Every catalog entry belongs to a documented checklist topic.
        for formula in formulas {
            assert!(
                COVERAGE_TOPICS
                    .iter()
                    .any(|(subject, topic, _)| *subject == formula.subject
                        && *topic == formula.topic),
                "{} uses undocumented subject/topic {} / {}",
                formula.id,
                formula.subject,
                formula.topic
            );
        }
        let subjects = subjects();
        assert_eq!(subjects.len(), 6);
        assert_eq!(subjects[0], "Mechanics");
        assert_eq!(subjects[5], GRADUATE_SUBJECT);
        assert!(topics_for_subject("Mechanics").contains(&"Fluid Dynamics"));
        assert!(topics_for_subject(GRADUATE_SUBJECT).contains(&"QCD"));
        assert!(topics_for_subject(GRADUATE_SUBJECT).contains(&"QFT"));
        assert!(topics_for_subject("Unknown").is_empty());
        assert!(LEVELS.contains(&"Graduate"));
    }

    #[test]
    fn every_builtin_latex_rasterizes_via_ratex() {
        let style = MathStyle {
            font_size: 10,
            color: [255, 255, 255, 255],
            scale_percent: 100,
        };
        let mut failures = Vec::new();
        for formula in builtin_formulas() {
            match rasterize_latex(&formula.latex, &style) {
                Ok(image) => {
                    assert!(image.width > 0 && image.height > 0, "{}", formula.id);
                    assert_eq!(
                        image.rgba.len(),
                        (image.width * image.height * 4) as usize,
                        "{}",
                        formula.id
                    );
                }
                Err(error) => failures.push(format!("{}: {error} [{}]", formula.id, formula.latex)),
            }
            for alternative in &formula.alternate_forms {
                match rasterize_latex(alternative, &style) {
                    Ok(image) => {
                        assert!(
                            image.width > 0 && image.height > 0,
                            "{} alternate",
                            formula.id
                        );
                    }
                    Err(error) => {
                        failures.push(format!("{} alternate: {error} [{alternative}]", formula.id))
                    }
                }
            }
        }
        assert!(
            failures.is_empty(),
            "{} built-in formulas failed to rasterize:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    #[test]
    fn search_filters_tokens_subject_topic_level_and_favorites() {
        let formulas = builtin_formulas().to_vec();
        let favorites = HashSet::from([
            "mech-kinematics-v".to_string(),
            "thermo-ideal-gas-law".to_string(),
        ]);
        let all = search_formulas(&formulas, "", &FormulaFilter::default(), &favorites);
        assert_eq!(all.len(), formulas.len());

        let kinematics = search_formulas(
            &formulas,
            "KINEMATICS",
            &FormulaFilter::default(),
            &favorites,
        );
        assert!(!kinematics.is_empty());
        assert!(kinematics.iter().any(|f| f.id == "mech-kinematics-v"));

        let by_subject = search_formulas(
            &formulas,
            "",
            &FormulaFilter {
                subject: Some("Mechanics".to_string()),
                ..Default::default()
            },
            &favorites,
        );
        assert!(by_subject.len() >= 50);
        assert!(by_subject.iter().all(|f| f.subject == "Mechanics"));

        let by_topic = search_formulas(
            &formulas,
            "kinetic",
            &FormulaFilter {
                topic: Some("Kinetic Theory".to_string()),
                ..Default::default()
            },
            &favorites,
        );
        assert!(!by_topic.is_empty());
        assert!(by_topic.iter().all(|f| f.topic == "Kinetic Theory"));

        let advanced = search_formulas(
            &formulas,
            "",
            &FormulaFilter {
                level: Some("Advanced".to_string()),
                ..Default::default()
            },
            &favorites,
        );
        assert!(!advanced.is_empty());
        assert!(advanced.iter().all(|f| f.level == "Advanced"));

        let favs = search_formulas(
            &formulas,
            "",
            &FormulaFilter {
                favorites_only: true,
                ..Default::default()
            },
            &favorites,
        );
        assert_eq!(favs.len(), 2);
        assert!(favs.iter().all(|f| favorites.contains(&f.id)));

        // Searches description/LaTeX/variable meaning/notes/assumptions/tags too.
        let by_variable = search_formulas(
            &formulas,
            "Boltzmann constant",
            &FormulaFilter::default(),
            &favorites,
        );
        assert!(!by_variable.is_empty());
        let by_latex = search_formulas(&formulas, "\\frac", &FormulaFilter::default(), &favorites);
        assert!(!by_latex.is_empty());
        let missing = search_formulas(
            &formulas,
            "zzzz-no-formula-matches-this",
            &FormulaFilter::default(),
            &favorites,
        );
        assert!(missing.is_empty());

        let graduate = search_formulas(
            &formulas,
            "asymptotic freedom",
            &FormulaFilter {
                subject: Some(GRADUATE_SUBJECT.to_string()),
                topic: Some("QCD".to_string()),
                level: Some("Graduate".to_string()),
                ..Default::default()
            },
            &favorites,
        );
        assert!(!graduate.is_empty());
        assert!(graduate
            .iter()
            .all(|f| f.subject == GRADUATE_SUBJECT && f.topic == "QCD" && f.level == "Graduate"));
        let hep = search_formulas(
            &formulas,
            "luminosity",
            &FormulaFilter::default(),
            &favorites,
        );
        assert!(hep.iter().any(|f| f.subject == GRADUATE_SUBJECT));
    }

    #[test]
    fn insert_input_prefers_friendly_example_then_sage_fallback() {
        let mut formula = Formula {
            id: "test".into(),
            title: "Test".into(),
            friendly_example: Some("  1/2*9.81*3^2  ".into()),
            sage_equivalent: Some("g*3**2/2".into()),
            ..Default::default()
        };
        assert_eq!(
            formula_insert_input(&formula),
            Some("1/2*9.81*3^2".to_string())
        );
        formula.friendly_example = Some("   ".into());
        assert_eq!(
            formula_insert_input(&formula),
            Some("sage: g*3**2/2".to_string())
        );
        formula.sage_equivalent = None;
        assert_eq!(formula_insert_input(&formula), None);
        formula.friendly_example = None;
        formula.sage_equivalent = Some("".into());
        assert_eq!(formula_insert_input(&formula), None);
    }

    #[test]
    fn recent_formulas_returns_known_ids_in_recent_order() {
        let formulas = vec![
            Formula {
                id: "a".into(),
                ..Default::default()
            },
            Formula {
                id: "b".into(),
                ..Default::default()
            },
        ];
        let recent = vec!["b".to_string(), "missing".to_string(), "a".to_string()];
        let ids: Vec<&str> = recent_formulas(&formulas, &recent)
            .into_iter()
            .map(|f| f.id.as_str())
            .collect();
        assert_eq!(ids, vec!["b", "a"]);
    }
}
