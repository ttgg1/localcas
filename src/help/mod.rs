pub mod examples;
mod registry;

use std::collections::HashSet;

pub use registry::{all_entries, entry, quick_start, templates};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpExample {
    pub input: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpEntry {
    pub key: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub syntax: &'static [&'static str],
    pub examples: &'static [HelpExample],
    pub sage_equivalent: &'static str,
    pub note: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    pub label: &'static str,
    pub before: &'static str,
    pub after: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub text: String,
    pub detail: &'static str,
}

/// Resolve which help entry best matches the input and cursor position.
///
/// The cursor is a byte offset. Out-of-range or inside-character offsets are
/// clamped forward to a character boundary so slicing/scanning never panics.
pub fn context_key(input: &str, cursor_byte: usize) -> &'static str {
    if input.trim_start().starts_with("sage:") {
        return "raw_sage";
    }
    if top_level_constant_declaration(input).is_some() {
        return "constants";
    }

    let cursor = clamp_cursor(input, cursor_byte);
    let scan = scan_input(input);
    let assignment = top_level_assignment(input);

    if let Some(hit) = scan
        .constructs
        .iter()
        .find(|hit| hit.start <= cursor && cursor < hit.end)
    {
        return hit.key;
    }
    if let Some((start, end)) = assignment {
        if start <= cursor && cursor < end {
            return "assignment";
        }
    }
    if scan
        .functions
        .iter()
        .any(|&(start, end)| start <= cursor && cursor < end)
    {
        return "functions";
    }
    if let Some(hit) = scan.constructs.first() {
        return hit.key;
    }
    if assignment.is_some() {
        return "assignment";
    }
    "quick_start"
}

pub fn completions(prefix: &str, session_vars: &[String]) -> Vec<Completion> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for &(text, detail) in registry::COMMANDS {
        if text.starts_with(prefix) && seen.insert(text.to_string()) {
            out.push(Completion {
                text: text.to_string(),
                detail,
            });
        }
    }
    for &(text, detail) in registry::FUNCTIONS {
        if text.starts_with(prefix) && seen.insert(text.to_string()) {
            out.push(Completion {
                text: text.to_string(),
                detail,
            });
        }
    }
    for var in session_vars {
        if !var.is_empty() && var.starts_with(prefix) && seen.insert(var.clone()) {
            out.push(Completion {
                text: var.clone(),
                detail: "Session variable",
            });
        }
    }

    out
}

#[derive(Debug, Clone, Copy)]
struct ConstructHit {
    start: usize,
    end: usize,
    key: &'static str,
}

#[derive(Debug, Default)]
struct ScanResult {
    constructs: Vec<ConstructHit>,
    functions: Vec<(usize, usize)>,
}

fn clamp_cursor(input: &str, cursor_byte: usize) -> usize {
    let mut cursor = cursor_byte.min(input.len());
    while cursor < input.len() && !input.is_char_boundary(cursor) {
        cursor += 1;
    }
    cursor
}

fn scan_input(input: &str) -> ScanResult {
    let mut constructs = scan_vector_literals(input);
    if let Some(hit) = pde_equation_hit(input) {
        constructs.push(hit);
    }
    let mut result = ScanResult {
        constructs,
        functions: Vec::new(),
    };
    let mut i = 0;

    while i < input.len() {
        let ch = input[i..].chars().next().expect("index is within input");
        if !is_ident_start(ch) {
            i += ch.len_utf8();
            continue;
        }

        if let Some(end) = match_derivative(input, i) {
            result.constructs.push(ConstructHit {
                start: i,
                end,
                key: "derivative",
            });
            i = end;
            continue;
        }

        let start = i;
        let mut end = i + ch.len_utf8();
        while end < input.len() {
            let next = input[end..].chars().next().expect("index is within input");
            if is_ident_continue(next) {
                end += next.len_utf8();
            } else {
                break;
            }
        }

        let normalized = normalize_word(&input[start..end]);
        let mut prime_end = end;
        while input[prime_end..].starts_with('\'') {
            prime_end += 1;
        }
        if prime_end > end {
            result.constructs.push(ConstructHit {
                start,
                end: prime_end,
                key: "ode",
            });
            i = prime_end;
            continue;
        }
        if normalized == "solve" {
            if let Some(system_end) = system_solve_end(input, end) {
                result.constructs.push(ConstructHit {
                    start,
                    end: system_end,
                    key: "matrices",
                });
                i = end;
                continue;
            }
        }
        if let Some(key) = construct_key(&normalized) {
            result.constructs.push(ConstructHit { start, end, key });
        } else if is_function_word(&normalized) {
            result.functions.push((start, end));
        }

        i = end;
    }

    result.constructs.sort_by_key(|hit| (hit.start, hit.end));
    result
}

fn pde_equation_hit(input: &str) -> Option<ConstructHit> {
    let leading = input.len() - input.trim_start().len();
    let mut depth = 0usize;
    let mut i = 0;
    let mut has_double_equals = false;
    let mut has_prime = false;
    while i < input.len() {
        let ch = input[i..].chars().next().expect("index is within input");
        match ch {
            '(' | '[' => {
                depth += 1;
                i += ch.len_utf8();
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                i += ch.len_utf8();
            }
            '\'' if depth == 0 => {
                has_prime = true;
                i += 1;
            }
            '=' if depth == 0 && input[i..].starts_with("==") => {
                has_double_equals = true;
                i += 2;
            }
            _ => i += ch.len_utf8(),
        }
    }
    if !has_double_equals || has_prime {
        return None;
    }
    let mut i = 0;
    while i < input.len() {
        let ch = input[i..].chars().next().expect("index is within input");
        if !is_ident_start(ch) {
            i += ch.len_utf8();
            continue;
        }
        let start = i;
        i += ch.len_utf8();
        while i < input.len() {
            let next = input[i..].chars().next().expect("index is within input");
            if is_ident_continue(next) {
                i += next.len_utf8();
            } else {
                break;
            }
        }
        let normalized = normalize_word(&input[start..i]);
        if let Some((base, suffix)) = normalized.split_once('_') {
            if !base.is_empty()
                && !base.contains('_')
                && !suffix.is_empty()
                && suffix
                    .chars()
                    .all(|letter| matches!(letter, 'x' | 'y' | 'z' | 't'))
            {
                return Some(ConstructHit {
                    start: leading,
                    end: input.len().saturating_add(1),
                    key: "pde",
                });
            }
        }
    }
    None
}

fn scan_vector_literals(input: &str) -> Vec<ConstructHit> {
    let mut hits = Vec::new();
    let mut stack = Vec::new();
    for (idx, ch) in input.char_indices() {
        match ch {
            '[' => stack.push(idx),
            ']' => {
                if let Some(start) = stack.pop() {
                    let key = if bracket_is_matrix(input, start, idx) {
                        "matrices"
                    } else {
                        "vectors"
                    };
                    hits.push(ConstructHit {
                        start,
                        end: idx + ch.len_utf8(),
                        key,
                    });
                }
            }
            _ => {}
        }
    }
    // While editing, an unmatched `[` still counts as a vector/matrix literal
    // through the end of the input (inclusive of a cursor at EOF).
    let open_end = input.len().saturating_add(1);
    for start in stack {
        let key = if input[start + 1..].trim_start().starts_with('[') {
            "matrices"
        } else {
            "vectors"
        };
        hits.push(ConstructHit {
            start,
            end: open_end,
            key,
        });
    }
    hits
}

fn bracket_is_matrix(input: &str, start: usize, close: usize) -> bool {
    input[start + 1..close].trim_start().starts_with('[')
}

fn system_solve_end(input: &str, word_end: usize) -> Option<usize> {
    let mut chars = input[word_end..].char_indices().peekable();
    while let Some(&(_, ch)) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
        } else {
            break;
        }
    }
    let (paren_offset, ch) = chars.next()?;
    if ch != '(' {
        return None;
    }
    let open_paren = word_end + paren_offset;
    let mut rest = input[open_paren + 1..].chars().peekable();
    while let Some(&ch) = rest.peek() {
        if ch.is_whitespace() {
            rest.next();
        } else {
            break;
        }
    }
    if rest.peek() != Some(&'[') {
        return None;
    }
    let mut depth = 0usize;
    for (offset, ch) in input[open_paren..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open_paren + offset + ch.len_utf8());
                }
            }
            _ => {}
        }
    }
    Some(input.len().saturating_add(1))
}

fn top_level_constant_declaration(input: &str) -> Option<(usize, usize)> {
    let trimmed = input.trim_start();
    let leading = input.len() - trimmed.len();
    let trimmed_end = input.trim_end().len();

    let mut chars = trimmed.char_indices();
    let (_, first) = chars.next()?;
    if !is_ident_start(first) {
        return None;
    }

    let mut name_end = first.len_utf8();
    for (idx, ch) in chars {
        if is_ident_continue(ch) {
            name_end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    let after = trimmed[name_end..].trim_start();
    let rest = after.strip_prefix('=')?;
    if rest.trim() == "const" {
        Some((leading, trimmed_end))
    } else {
        None
    }
}

fn top_level_assignment(input: &str) -> Option<(usize, usize)> {
    let trimmed = input.trim_start();
    let leading = input.len() - trimmed.len();

    let mut chars = trimmed.char_indices();
    let (_, first) = chars.next()?;
    if !is_ident_start(first) {
        return None;
    }

    let mut name_end = first.len_utf8();
    for (idx, ch) in chars {
        if is_ident_continue(ch) {
            name_end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    let after = trimmed[name_end..].trim_start();
    if after.starts_with('=') {
        Some((leading, leading + name_end))
    } else {
        None
    }
}

fn match_derivative(input: &str, start: usize) -> Option<usize> {
    if input[..start]
        .chars()
        .next_back()
        .is_some_and(is_ident_continue)
    {
        return None;
    }
    let rest = input.get(start..)?;
    let after = rest.strip_prefix("d/d")?;

    match after.chars().next() {
        None => Some(start + 3),
        Some(ch) if is_differential_var_char(ch) => {
            let end = start + 3 + ch.len_utf8();
            if input[end..].chars().next().is_some_and(is_ident_continue) {
                None
            } else {
                Some(end)
            }
        }
        Some(ch) if is_ident_continue(ch) => None,
        Some(_) => Some(start + 3),
    }
}

fn is_differential_var_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, 'α'..='ω')
}

fn construct_key(normalized: &str) -> Option<&'static str> {
    match normalized {
        "int" => Some("int"),
        "lim" => Some("limit"),
        "sum" => Some("sum"),
        "prod" => Some("prod"),
        "taylor" => Some("taylor"),
        "solve" => Some("solve"),
        "simplify" => Some("simplify"),
        "factor" => Some("factor"),
        "expand" => Some("expand"),
        "approx" => Some("approx"),
        "plot" => Some("plot"),
        "nint" | "find_root" | "nsolve" => Some("numerics"),
        "ode" => Some("ode"),
        "pde" => Some("pde"),
        "laplace" | "inverse_laplace" | "fourier" | "inverse_fourier" => Some("transforms"),
        "dot" | "cross" | "norm" | "grad" | "div" | "curl" | "laplacian" => Some("vectors"),
        "det" | "transpose" | "inverse" | "rank" | "trace" | "rref" | "eigenvalues"
        | "eigenvectors" | "charpoly" => Some("matrices"),
        "conjugate" | "conj" | "real_part" | "re" | "imag_part" | "im" | "arg" | "polar"
        | "rect" | "i" | "I" => Some("complex"),
        "binom" | "choose" | "factorial" | "multinomial" | "perm" | "arrangements"
        | "falling_factorial" | "rising_factorial" | "gamma" => Some("combinatorics"),
        _ => None,
    }
}

fn is_function_word(normalized: &str) -> bool {
    registry::FUNCTIONS
        .iter()
        .any(|(name, _)| *name == normalized)
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || is_ident_greek(ch)
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || is_ident_greek(ch)
}

fn is_ident_greek(ch: char) -> bool {
    matches!(ch, 'α'..='ω' | 'Σ' | '∏' | '∞')
}

fn normalize_word(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for ch in word.chars() {
        match ch {
            'α' => out.push_str("alpha"),
            'β' => out.push_str("beta"),
            'γ' => out.push_str("gamma"),
            'δ' => out.push_str("delta"),
            'ε' => out.push_str("epsilon"),
            'ζ' => out.push_str("zeta"),
            'η' => out.push_str("eta"),
            'θ' => out.push_str("theta"),
            'ι' => out.push_str("iota"),
            'κ' => out.push_str("kappa"),
            'λ' => out.push_str("lambda"),
            'μ' => out.push_str("mu"),
            'ν' => out.push_str("nu"),
            'ξ' => out.push_str("xi"),
            'ο' => out.push_str("omicron"),
            'π' => out.push_str("pi"),
            'ρ' => out.push_str("rho"),
            'σ' | 'ς' => out.push_str("sigma"),
            'τ' => out.push_str("tau"),
            'υ' => out.push_str("upsilon"),
            'φ' => out.push_str("phi"),
            'χ' => out.push_str("chi"),
            'ψ' => out.push_str("psi"),
            'ω' => out.push_str("omega"),
            'Σ' => out.push_str("sum"),
            '∏' => out.push_str("prod"),
            '∞' => out.push_str("inf"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const REQUIRED_KEYS: &[&str] = &[
        "quick_start",
        "int",
        "derivative",
        "limit",
        "sum",
        "prod",
        "solve",
        "simplify",
        "taylor",
        "factor",
        "expand",
        "approx",
        "plot",
        "assignment",
        "constants",
        "raw_sage",
        "functions",
        "vectors",
        "matrices",
        "complex",
        "numerics",
        "ode",
        "pde",
        "transforms",
        "combinatorics",
    ];

    #[test]
    fn registry_covers_all_constructs() {
        for key in REQUIRED_KEYS {
            let e = entry(key).unwrap_or_else(|| panic!("missing {key}"));
            assert_eq!(e.key, *key);
            assert!(!e.title.is_empty(), "{key} title empty");
            assert!(!e.category.is_empty(), "{key} category empty");
            assert!(!e.summary.is_empty(), "{key} summary empty");
            assert!(!e.sage_equivalent.is_empty(), "{key} sage empty");
            assert!(
                (1..=4).contains(&e.syntax.len()),
                "{key} needs 1-4 syntax forms"
            );
            let max_examples = match *key {
                "vectors" => 9,
                "quick_start" | "complex" => 7,
                "ode" => 6,
                "int" | "constants" | "functions" | "matrices" | "numerics" | "pde"
                | "transforms" | "combinatorics" => 5,
                "derivative" | "limit" | "sum" | "prod" | "solve" | "simplify" | "factor"
                | "expand" | "approx" | "plot" | "assignment" | "raw_sage" => 4,
                _ => 3,
            };
            assert!(
                (1..=max_examples).contains(&e.examples.len()),
                "{key} needs 1-{max_examples} examples"
            );
            assert!(e.syntax.iter().all(|s| !s.is_empty()));
            assert!(e.examples.iter().all(|ex| !ex.input.is_empty()));

            for example in e.examples {
                let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                    panic!(
                        "{key} example {:?} failed to compile: {diags:?}",
                        example.input
                    )
                });
                assert!(
                    !compiled.sage_code.trim().is_empty(),
                    "{key} example {:?} compiled to empty Sage",
                    example.input
                );
            }
        }
        assert!(entry("does_not_exist").is_none());
        assert_eq!(all_entries().len(), REQUIRED_KEYS.len());
        let mut seen = HashSet::new();
        for e in all_entries() {
            assert!(seen.insert(e.key), "duplicate registry key {}", e.key);
        }
        assert_eq!(quick_start().key, "quick_start");
        assert_eq!(entry("quick_start").map(|e| e.key), Some("quick_start"));
        assert_eq!(templates().len(), 10);
        assert_eq!(
            (
                templates()[0].label,
                templates()[0].before,
                templates()[0].after
            ),
            ("∫", "int ", " dx")
        );
    }

    #[test]
    fn quick_start_has_varied_compilable_examples() {
        let entry = entry("quick_start").expect("quick_start help entry");
        assert!(
            entry.examples.len() >= 5,
            "Quick Start needs at least 5 varied examples"
        );
        let inputs: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        for needle in ["2x + 3", "int ", "solve(", "= const", "plot(", "sage:"] {
            assert!(
                inputs.iter().any(|input| input.contains(needle)),
                "Quick Start examples missing `{needle}`: {inputs:?}"
            );
        }
        for example in entry.examples {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!(
                    "quick_start example {:?} failed to compile: {diags:?}",
                    example.input
                )
            });
            assert!(!compiled.sage_code.trim().is_empty());
        }
    }

    #[test]
    fn help_registry_entries_offer_richer_example_sets() {
        for key in [
            "int",
            "derivative",
            "limit",
            "sum",
            "prod",
            "solve",
            "constants",
            "simplify",
            "factor",
            "expand",
            "approx",
            "plot",
            "assignment",
            "raw_sage",
            "functions",
        ] {
            let entry = entry(key).unwrap_or_else(|| panic!("missing {key}"));
            assert!(
                (4..=5).contains(&entry.examples.len()),
                "{key} should have 4-5 examples, has {}",
                entry.examples.len()
            );
        }
    }

    #[test]
    fn templates_match_spec_and_order() {
        let expected = [
            ("∫", "int ", " dx"),
            ("d/dx", "d/dx ", ""),
            ("lim", "lim x->", " "),
            ("Σ", "sum ", ", n=1.."),
            ("solve", "solve(", ", x)"),
            ("simplify", "simplify(", ")"),
            ("factor", "factor(", ")"),
            ("expand", "expand(", ")"),
            ("approx", "approx(", ")"),
            ("plot", "plot(", ", x=-5..5)"),
        ];
        let actual = templates();
        assert_eq!(actual.len(), expected.len());
        for (i, (label, before, after)) in expected.iter().enumerate() {
            let t = &actual[i];
            assert_eq!((t.label, t.before, t.after), (*label, *before, *after));
        }
    }

    #[test]
    fn symbolic_constants_help_entry_context_and_completions() {
        let entry = entry("constants").expect("constants help entry");
        assert_eq!(entry.title, "Symbolic constants");
        assert_eq!(entry.category, "Algebra");
        assert_eq!(entry.syntax, &["<name> = const"]);
        assert_eq!(entry.sage_equivalent, "phi = var('phi')");
        assert_eq!(entry.examples.len(), 5);
        for example in entry.examples {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("constants example {:?} failed: {diags:?}", example.input)
            });
            assert!(!compiled.sage_code.trim().is_empty());
        }
        let note = entry.note.expect("constants note");
        assert!(note.contains("symbolic") || note.contains("Symbolic"));
        assert!(note.contains("built-in"));
        assert!(note.contains("value"));

        assert_eq!(context_key("phi = const", 0), "constants");
        assert_eq!(context_key("phi = const", 5), "constants");
        assert_eq!(context_key("phi = const", 11), "constants");
        assert_eq!(context_key("φ = const", 0), "constants");
        assert_eq!(context_key("φ = const", 2), "constants");
        assert_eq!(context_key("a = 5", 0), "assignment");
        assert_eq!(context_key("phi = 2", 0), "assignment");
    }

    #[test]
    fn context_follows_cursor_and_constructs() {
        assert_eq!(context_key("", 0), "quick_start");
        assert_eq!(context_key("   ", 0), "quick_start");
        assert_eq!(context_key("x + 1", 2), "quick_start");
        assert_eq!(context_key("int x^2 dx", 2), "int");
        assert_eq!(context_key("int x^2 dx", 9), "int");
        assert_eq!(context_key("solve(x^2 = 4, x)", 1), "solve");
        assert_eq!(context_key("sin(x)", 0), "functions");
        assert_eq!(context_key("sin(x)", 2), "functions");
        assert_eq!(context_key("a = 5", 0), "assignment");
        assert_eq!(context_key("sage: factor(x^2 - 1)", 0), "raw_sage");

        assert_eq!(context_key("d/dx (x^3 e^x)", 0), "derivative");
        assert_eq!(context_key("d/dx (x^3 e^x)", 2), "derivative");
        assert_eq!(context_key("d/dx (x^3 e^x)", 3), "derivative");
        assert_eq!(context_key("d/dx (x^3 e^x)", 10), "functions");
        assert_eq!(context_key("lim x->0 sin(x)/x", 1), "limit");
        assert_eq!(context_key("sum 1/n^2, n=1..inf", 0), "sum");
        assert_eq!(context_key("Σ 1/n^2, n=1..inf", 0), "sum");
        assert_eq!(context_key("prod n, n=1..5", 0), "prod");
        assert_eq!(context_key("∏ n, n=1..5", 0), "prod");
        assert_eq!(context_key("simplify(x + x)", 0), "simplify");
        assert_eq!(context_key("factor(x^2 - 1)", 0), "factor");
        assert_eq!(context_key("expand((x+1)^2)", 0), "expand");
        assert_eq!(context_key("approx(pi)", 0), "approx");
        assert_eq!(context_key("plot(sin(x))", 0), "plot");
        // Function identifier under the cursor inside a construct.
        assert_eq!(context_key("plot(sin(x))", 5), "functions");
        assert_eq!(context_key("int x^2 sin(x) dx", 8), "functions");
    }

    #[test]
    fn context_matches_word_boundaries_and_special_forms() {
        assert_eq!(context_key("sine(x)", 0), "quick_start");
        assert_eq!(context_key("sine(x)", 2), "quick_start");
        assert_eq!(context_key("integer", 0), "quick_start");
        assert_eq!(context_key("xxint", 0), "quick_start");
        assert_eq!(context_key("intx", 0), "quick_start");
        assert_eq!(context_key("x + sinx", 0), "quick_start");
        assert_eq!(context_key("ad/dx", 0), "quick_start");
        assert_eq!(context_key("d/dxy", 0), "quick_start");

        assert_eq!(context_key("  sage: int x dx", 0), "raw_sage");
        assert_eq!(context_key("sage: int x dx", 6), "raw_sage");
        assert_eq!(context_key("  a = 5", 2), "assignment");
        assert_eq!(context_key("a = 5", 2), "assignment");
        assert_eq!(context_key("a = sin(x)", 0), "assignment");
        assert_eq!(context_key("a = sin(x)", 4), "functions");
        assert_eq!(context_key("a=5", 0), "assignment");
        assert_eq!(context_key("solve(x = 2, x)", 0), "solve");
    }

    #[test]
    fn context_clamps_invalid_utf8_offsets_without_panicking() {
        let _ = context_key("π + x", 1); // inside multi-byte char: no panic
        assert_eq!(context_key("π + x", 1), "quick_start");
        assert_eq!(context_key("π + x", 0), "functions");
        let _ = context_key("π + x", 2);
        assert_eq!(context_key("π + x", 999), "quick_start");
        assert_eq!(context_key("int x^2 dx", 999), "int");
        assert_eq!(context_key("d/dθ x", 3), "derivative");
        let _ = context_key("d/dθ x", 4);
        assert_eq!(context_key("d/dθ x", 4), "derivative");
        assert_eq!(context_key("迷", 1), "quick_start");
        let _ = context_key("迷", 2);
        let _ = context_key("迷 + 1", usize::MAX);
    }

    #[test]
    fn taylor_help_entry_context_and_completions() {
        let entry = entry("taylor").expect("taylor help entry");
        assert_eq!(entry.title, "Taylor expansions");
        assert_eq!(entry.category, "Calculus");
        assert_eq!(
            entry.syntax,
            &["taylor(expr)", "taylor(expr, x=a)", "taylor(expr, x=a, n)",]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "taylor(sin(x))",
                "taylor(ln(x), x=1)",
                "taylor(exp(x), x=0, 5)",
            ]
        );
        for example in entry.examples {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("taylor example {:?} failed: {diags:?}", example.input)
            });
            assert!(!compiled.sage_code.trim().is_empty());
        }
        assert_eq!(entry.sage_equivalent, "f.taylor(x, a, n)");
        let note = entry.note.expect("taylor note");
        assert!(note.contains("a=0"), "note: {note}");
        assert!(note.contains("n=3"), "note: {note}");
        assert!(
            note.to_lowercase().contains("truncated") || note.contains("degree"),
            "note: {note}"
        );

        assert_eq!(context_key("taylor(sin(x))", 0), "taylor");
        assert_eq!(context_key("taylor(sin(x))", 4), "taylor");
        assert_eq!(context_key("taylor(sin(x))", 8), "functions");
        assert_eq!(context_key("2 * taylor(exp(x))", 0), "taylor");
        assert_eq!(context_key("solve(taylor(x) = 0, x)", 6), "taylor");

        let c = completions("ta", &[]);
        assert!(c.iter().any(|x| x.text == "taylor" && !x.detail.is_empty()));
        assert!(completions("", &[]).iter().any(|x| x.text == "taylor"));
    }

    #[test]
    fn context_vector_scanner_orders_constructs_and_handles_unclosed_literals() {
        assert_eq!(context_key("taylor(sin(x)) + [1,2,3]", 15), "taylor");
        assert_eq!(context_key("solve(x = 1, x) + [1,2,3]", 16), "solve");
        assert_eq!(context_key("[1, 2, 3", 0), "vectors");
        assert_eq!(context_key("[1, 2, 3", 5), "vectors");
        assert_eq!(context_key("[1, 2, 3", 8), "vectors");
        assert_eq!(context_key("[", 1), "vectors");
        assert_eq!(context_key("sin([1,2,3])", 0), "functions");
        assert_eq!(context_key("sin([1,2,3])", 5), "vectors");
    }

    #[test]
    fn help_vocabulary_stays_within_shared_reserved_names() {
        use crate::mathlang::names;

        let help_names: HashSet<&str> = registry::FUNCTIONS
            .iter()
            .map(|(name, _)| *name)
            .chain(registry::COMMANDS.iter().map(|(name, _)| *name))
            .collect();
        for (name, detail) in registry::FUNCTIONS {
            if *name == "gamma" {
                // Greek γ normalizes to `gamma`; the call helper is internal,
                // so `gamma` must stay an ordinary variable name for context
                // and completion only.
                assert!(
                    !names::is_reserved_constant_name("gamma"),
                    "help function `gamma` must stay unreserved"
                );
                continue;
            }
            assert!(
                names::is_reserved_constant_name(name),
                "help function `{name}` ({detail}) is missing from the reserved vocabulary"
            );
        }
        for (name, detail) in registry::COMMANDS {
            if *name == "d/dx" || name.starts_with("sage:") {
                continue;
            }
            assert!(
                names::is_reserved_constant_name(name),
                "help command `{name}` ({detail}) is missing from the reserved vocabulary"
            );
        }
        for name in names::FRIENDLY_FUNCTIONS {
            assert!(
                help_names.contains(name),
                "shared friendly function `{name}` is missing from the help registry"
            );
        }
        for name in names::FRIENDLY_COMMANDS {
            assert!(
                help_names.contains(name),
                "shared friendly command `{name}` is missing from the help registry"
            );
            assert!(
                construct_key(name).is_some(),
                "help context scanner is missing command `{name}`"
            );
        }
        for name in ["pi", "e", "inf"] {
            assert!(
                help_names.contains(name),
                "help registry is missing constant `{name}`"
            );
        }
    }

    #[test]
    fn vectors_help_entry_context_and_completions() {
        let entry = entry("vectors").expect("vectors help entry");
        assert_eq!(entry.title, "Vectors & vector calculus");
        assert_eq!(entry.category, "Calculus");
        assert_eq!(
            entry.syntax,
            &[
                "[a, b, c]",
                "dot(u, v), cross(u, v), norm(u), u * v, u x v, u×v",
                "grad(f, coords), div(F, coords), curl(F, coords), laplacian(f, coords)",
                "grad(f), laplacian(f) (coords inferred when one free variable)",
            ]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "[1,2,3]*[1,2,3]",
                "[1,2,3] x [1,2,3]",
                "dot([1,2,3], [x,y,z])",
                "cross([x,y,z], [1,2,3])",
                "norm([1,2,3])",
                "grad(x^2*y + z^3, [x,y,z])",
                "div([x^2*y, y*z, z^2], [x,y,z])",
                "curl([x^2*y, y*z, z^2], [x,y,z])",
                "laplacian(x^2*y + z^3, [x,y,z])",
            ]
        );
        for example in entry.examples {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("vectors example {:?} failed: {diags:?}", example.input)
            });
            assert!(
                !compiled.sage_code.trim().is_empty(),
                "vectors example {:?} compiled to empty Sage",
                example.input
            );
        }
        assert_eq!(
            entry.sage_equivalent,
            "vector([...]), u.dot_product(v), u.cross_product(v), u.norm(), f.gradient(coords), F.div(coords), F.curl(coords), sum(diff(f, v, 2) for v in coords)"
        );
        let note = entry.note.expect("vectors note");
        assert!(note.contains("cross-product shortcut"), "note: {note}");
        assert!(note.contains("ordinary variable"), "note: {note}");
        assert!(note.contains("`div(...)`"), "note: {note}");
        assert!(note.contains("`/`"), "note: {note}");
        assert!(note.contains("free symbol"), "note: {note}");
        assert!(note.contains("count as free symbols"), "note: {note}");
        assert!(note.contains("match the vector length"), "note: {note}");

        for (input, cursor) in [
            ("[1,2,3]", 0),
            ("[1,2,3]", 3),
            ("[1,2,3]*[1,2,3]", 0),
            ("[1,2,3]*[1,2,3]", 8),
            ("[1,2,3] x [1,2,3]", 8),
            ("dot([1,2,3], [x,y,z])", 0),
            ("dot([1,2,3], [x,y,z])", 1),
            ("dot([1,2,3], [x,y,z])", 12),
            ("cross([x,y,z], [1,2,3])", 0),
            ("norm([1,2,3])", 0),
            ("grad(x^2*y + z^3, [x,y,z])", 0),
            ("grad(x^2*y + z^3, [x,y,z])", 5),
            ("div([x^2*y, y*z, z^2], [x,y,z])", 0),
            ("curl([x^2*y, y*z, z^2], [x,y,z])", 0),
            ("laplacian(x^2*y + z^3, [x,y,z])", 0),
            ("v = [1,2,3]", 6),
        ] {
            assert_eq!(context_key(input, cursor), "vectors", "{input} at {cursor}");
        }
        assert_eq!(context_key("x^2", 0), "quick_start");
        assert_eq!(context_key("v = [1,2,3]", 0), "assignment");
        assert_eq!(context_key("sin([1,2,3])", 0), "functions");

        for (prefix, expected) in [
            ("d", &["dot", "div"][..]),
            ("c", &["cross", "curl"][..]),
            ("n", &["norm"][..]),
            ("g", &["grad"][..]),
            ("l", &["laplacian"][..]),
        ] {
            let c = completions(prefix, &[]);
            for name in expected {
                assert!(
                    c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                    "missing completion {name} for prefix {prefix}"
                );
            }
        }
        let all = completions("", &[]);
        for name in ["dot", "cross", "norm", "grad", "div", "curl", "laplacian"] {
            assert!(
                all.iter().any(|x| x.text == name && !x.detail.is_empty()),
                "missing completion {name}"
            );
        }
    }

    #[test]
    fn matrices_help_entry_context_and_completions() {
        let entry = entry("matrices").expect("matrices help entry");
        assert_eq!(entry.title, "Matrices & linear systems");
        assert_eq!(entry.category, "Algebra");
        assert_eq!(
            entry.syntax,
            &[
                "[[a, b], [c, d]]",
                "det(M), transpose(M), inverse(M), rank(M), trace(M), rref(M)",
                "eigenvalues(M), eigenvectors(M), charpoly(M)",
                "solve([eq1, eq2], [x, y])",
            ]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "[[1, 2], [3, 4]]",
                "det([[1, 2], [3, 4]])",
                "inverse([[1, 2], [3, 4]])",
                "eigenvalues([[2, -1], [-1, 2]])",
                "solve([x + y = 3, x - y = 1], [x, y])",
            ]
        );
        for example in entry.examples {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("matrices example {:?} failed: {diags:?}", example.input)
            });
            assert!(
                !compiled.sage_code.trim().is_empty(),
                "matrices example {:?} compiled to empty Sage",
                example.input
            );
        }
        assert_eq!(
            entry.sage_equivalent,
            "matrix(SR, [[...], [...]]), M.det(), M.transpose(), M.inverse(), M.rank(), M.trace(), M.rref(), M.eigenvalues(), M.eigenvectors_right(), M.charpoly(), solve([...], [...], solution_dict=True)"
        );
        let note = entry.note.expect("matrices note");
        assert!(note.contains("square"), "note: {note}");
        assert!(note.contains("shape"), "note: {note}");
        assert!(note.contains("`div(...)`"), "note: {note}");
        assert!(note.contains("divergence"), "note: {note}");
        assert!(note.contains("system"), "note: {note}");
        assert!(note.contains("explicit"), "note: {note}");
        assert!(note.contains("infer"), "note: {note}");

        for (input, cursor) in [
            ("[[1,2],[3,4]]", 0),
            ("[[1,2],[3,4]]", 2),
            ("[[1,2],[3,4]]", 5),
            ("[[1,2],[3,4]]", 8),
            ("[[1,2],[3,4]]", 12),
            ("[[x, y], [1, phi]]", 3),
            ("[[1,2],[3,4]", 5),
            ("[[1,2]", 2),
            ("det([[1,2],[3,4]])", 0),
            ("det([[1,2],[3,4]])", 5),
            ("transpose([[1,2],[3,4]])", 0),
            ("inverse([[1,2],[3,4]])", 0),
            ("rank([[1,2],[3,4]])", 0),
            ("trace([[1,2],[3,4]])", 0),
            ("rref([[1,2],[3,4]])", 0),
            ("eigenvalues([[2,-1],[-1,2]])", 0),
            ("eigenvectors([[2,-1],[-1,2]])", 0),
            ("charpoly([[2,-1],[-1,2]])", 0),
            ("solve([x+y=3, x-y=1], [x,y])", 0),
            ("solve([x+y=3, x-y=1], [x,y])", 8),
            ("solve([x+y=3, x-y=1], [x,y])", 24),
        ] {
            assert_eq!(
                context_key(input, cursor),
                "matrices",
                "{input} at {cursor}"
            );
        }
        assert_eq!(context_key("M = [[1,2],[3,4]]", 0), "assignment");
        assert_eq!(context_key("M = [[1,2],[3,4]]", 5), "matrices");
        assert_eq!(context_key("[1,2,3]", 2), "vectors");
        assert_eq!(context_key("solve(x = 1, x)", 0), "solve");
        assert_eq!(context_key("solve(x = 1, x)", 8), "solve");
        assert_eq!(context_key("x^2", 0), "quick_start");

        for (prefix, expected) in [
            ("de", &["det"][..]),
            ("tr", &["transpose", "trace"][..]),
            ("in", &["int", "inverse"][..]),
            ("ra", &["rank"][..]),
            ("rr", &["rref"][..]),
            ("eig", &["eigenvalues", "eigenvectors"][..]),
            ("ch", &["charpoly"][..]),
        ] {
            let c = completions(prefix, &[]);
            for name in expected {
                assert!(
                    c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                    "missing completion {name} for prefix {prefix}"
                );
            }
        }
        let all = completions("", &[]);
        for name in [
            "det",
            "transpose",
            "inverse",
            "rank",
            "trace",
            "rref",
            "eigenvalues",
            "eigenvectors",
            "charpoly",
        ] {
            assert!(
                all.iter().any(|x| x.text == name && !x.detail.is_empty()),
                "missing completion {name}"
            );
        }
    }

    #[test]
    fn completions_include_commands_functions_and_vars() {
        let c = completions("si", &[]);
        assert!(c
            .iter()
            .any(|x| x.text == "simplify" && !x.detail.is_empty()));
        assert!(c.iter().any(|x| x.text == "sin"));
        assert!(completions("in", &[]).iter().any(|x| x.text == "int"));
        assert!(completions("al", &["alpha".into()])
            .iter()
            .any(|x| x.text == "alpha"));
    }

    #[test]
    fn completions_order_dedup_and_details() {
        let c = completions(
            "",
            &["sin".into(), "alpha".into(), "alpha".into(), "int".into()],
        );
        assert!(!c.is_empty());
        let pos = |text: &str| {
            c.iter()
                .position(|x| x.text == text)
                .unwrap_or_else(|| panic!("missing {text}"))
        };
        let commands = [
            "int",
            "d/dx",
            "lim",
            "sum",
            "prod",
            "taylor",
            "solve",
            "simplify",
            "factor",
            "expand",
            "approx",
            "nint",
            "find_root",
            "nsolve",
            "ode",
            "pde",
            "plot",
            "dot",
            "cross",
            "norm",
            "grad",
            "div",
            "curl",
            "laplacian",
            "det",
            "transpose",
            "inverse",
            "rank",
            "trace",
            "rref",
            "eigenvalues",
            "eigenvectors",
            "charpoly",
        ];
        for pair in commands.windows(2) {
            assert!(pos(pair[0]) < pos(pair[1]), "command order: {pair:?}");
        }
        let first_function = c
            .iter()
            .position(|x| x.text == "sin")
            .expect("sin completion");
        assert!(commands.iter().all(|cmd| pos(cmd) < first_function));
        assert!(pos("sin") < pos("alpha"));
        assert_eq!(c.iter().filter(|x| x.text == "sin").count(), 1);
        assert_eq!(c.iter().filter(|x| x.text == "int").count(), 1);
        assert_eq!(c.iter().filter(|x| x.text == "alpha").count(), 1);
        assert!(c.iter().all(|x| !x.detail.is_empty()));
        assert!(c
            .iter()
            .any(|x| x.text == "alpha" && x.detail == "Session variable"));
        let mut seen = HashSet::new();
        for comp in &c {
            assert!(seen.insert(comp.text.clone()), "duplicate {}", comp.text);
        }
    }

    #[test]
    fn completions_are_case_sensitive_and_prefix_only() {
        assert!(completions("SI", &[]).is_empty());
        assert!(completions("Int", &[]).is_empty());
        assert!(completions("zz", &[]).is_empty());
        let empty = completions("", &[]);
        assert!(empty.iter().any(|x| x.text == "int"));
        assert!(empty.iter().all(|x| !x.detail.is_empty()));
        assert!(empty.iter().any(|x| x.text == "pi"));
        assert!(empty.iter().any(|x| x.text == "sqrt"));
        let vars = completions("", &["w".into()]);
        assert_eq!(vars.last().expect("vars last").text, "w");
        assert_eq!(vars.last().expect("vars last").detail, "Session variable");
    }

    #[test]
    fn complex_help_entry_context_and_completions() {
        let entry = entry("complex").expect("complex help entry");
        assert_eq!(entry.title, "Complex numbers & phasors");
        assert_eq!(entry.category, "Algebra");
        assert_eq!(
            entry.syntax,
            &[
                "i, I (imaginary unit); a + b i",
                "abs(z), arg(z), conjugate(z), conj(z), real_part(z), re(z), imag_part(z), im(z)",
                "polar(r, theta) → r e^{i theta}",
                "rect(r, theta) → r cos(theta) + i r sin(theta)",
            ]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "(1 + 2i) * (3 - i)",
                "abs(3 + 4i)",
                "exp(i*pi)",
                "arg(i)",
                "conjugate(3 + 4i)",
                "polar(2, pi/3)",
                "rect(2, pi/3)",
            ]
        );
        for (example, sage_code) in entry.examples.iter().zip([
            "(1+2*I)*(3-I)",
            "abs(3+4*I)",
            "exp(I*pi)",
            "arg(I)",
            "conjugate(3+4*I)",
            "__localcas_polar__(2, pi/3)",
            "__localcas_rect__(2, pi/3)",
        ]) {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("complex example {:?} failed: {diags:?}", example.input)
            });
            assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
            assert!(compiled.latex.is_some(), "{:?}", example.input);
        }
        assert_eq!(
            entry.sage_equivalent,
            "conjugate(z), real_part(z), imag_part(z), arg(z), r*exp(I*theta), r*cos(theta) + I*r*sin(theta)"
        );
        let note = entry.note.expect("complex note");
        assert!(note.contains("imaginary unit"), "note: {note}");
        assert!(note.contains("reserved"), "note: {note}");
        assert!(note.contains("`j`"), "note: {note}");
        assert!(note.contains("var('i')"), "note: {note}");
        assert!(note.contains("sage:"), "note: {note}");
        assert!(note.contains("polar"), "note: {note}");
        assert!(note.contains("rect"), "note: {note}");
        assert!(note.contains("scalar"), "note: {note}");
        assert!(note.contains("phi = const"), "note: {note}");
        assert!(note.contains("friendly error"), "note: {note}");

        for (input, cursor) in [
            ("(1 + 2i) * (3 - i)", 0),
            ("2i + 1", 0),
            ("conjugate(3 + 4i)", 0),
            ("conj(3 + 4i)", 0),
            ("real_part(3 + 4i)", 0),
            ("re(3 + 4i)", 0),
            ("imag_part(3 + 4i)", 0),
            ("im(3 + 4i)", 0),
            ("arg(i)", 0),
            ("polar(2, pi/3)", 0),
            ("rect(2, pi/3)", 0),
            ("exp(i*pi)", 4),
            ("abs(3 + 4i)", 9),
        ] {
            assert_eq!(context_key(input, cursor), "complex", "{input} at {cursor}");
        }
        assert_eq!(context_key("exp(i*pi)", 0), "functions");
        assert_eq!(context_key("abs(3 + 4i)", 0), "functions");
        assert_eq!(context_key("j + 1", 0), "quick_start");
        assert_eq!(context_key("sin(x)", 0), "functions");

        for (prefix, expected) in [
            ("con", &["conjugate", "conj"][..]),
            ("real", &["real_part"][..]),
            ("re", &["real_part", "re", "rect"][..]),
            ("imag", &["imag_part"][..]),
            ("im", &["imag_part", "im"][..]),
            ("arg", &["arg"][..]),
            ("pol", &["polar"][..]),
            ("rec", &["rect"][..]),
        ] {
            let c = completions(prefix, &[]);
            for name in expected {
                assert!(
                    c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                    "missing completion {name} for prefix {prefix}"
                );
            }
        }
        {
            let all = completions("", &[]);
            for name in [
                "conjugate",
                "conj",
                "real_part",
                "re",
                "imag_part",
                "im",
                "arg",
                "polar",
                "rect",
            ] {
                assert!(
                    all.iter().any(|x| x.text == name && !x.detail.is_empty()),
                    "missing completion {name}"
                );
            }
        }
    }

    #[test]
    fn numerics_help_entry_context_and_completions() {
        let entry = entry("numerics").expect("numerics help entry");
        assert_eq!(entry.title, "Numerical methods");
        assert_eq!(entry.category, "Calculus");
        assert_eq!(
            entry.syntax,
            &[
                "nint(expr, x=a..b)",
                "nint <integrand> <a>..<b>",
                "find_root(expr-or-equation, x=a..b)",
                "nsolve(equation, x=guess)",
            ]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "nint(sin(x), x=0..pi)",
                "nint x^2 0..4",
                "nint(exp(-x^2), x=-inf..inf)",
                "find_root(x^2 = 4, x=0..3)",
                "nsolve(cos(x) = x, x=0.7)",
            ]
        );
        for (example, sage_code) in entry.examples.iter().zip([
            "__localcas_nint__(sin(x), 'x', 0, pi)",
            "__localcas_nint__(x**2, 'x', 0, 4)",
            "__localcas_nint__(exp(-x**2), 'x', -oo, oo)",
            "__localcas_find_root__(x**2==4, 'x', 0, 3)",
            "__localcas_nsolve__(cos(x)==x, 'x', 0.7)",
        ]) {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("numerics example {:?} failed: {diags:?}", example.input)
            });
            assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
            assert!(compiled.latex.is_some(), "{:?}", example.input);
        }
        assert_eq!(
            entry.sage_equivalent,
            "numerical_integral(expr, a, b)[0]; find_root(expr-or-equation, a, b); sympy.nsolve(lhs-rhs, Symbol(var), guess)"
        );
        let note = entry.note.expect("numerics note");
        for needle in [
            "nint",
            "find_root",
            "nsolve",
            "inf",
            "SymPy",
            "sign change",
            "precision",
            "not",
            "reserved",
            "match",
            "free variable",
            "constant integrand",
            "symbolic constant",
            "shorthand",
        ] {
            assert!(note.contains(needle), "note missing {needle:?}: {note}");
        }

        for (input, cursor) in [
            ("nint(sin(x), x=0..pi)", 0),
            ("nint(sin(x), x=0..pi)", 2),
            ("nint x^2 0..4", 0),
            ("nint x^2 0..4", 7),
            ("find_root(cos(x) = x, x=0..1)", 0),
            ("find_root(cos(x) = x, x=0..1)", 5),
            ("nsolve(cos(x) = x, x=0.7)", 0),
            ("nsolve(cos(x) = x, x=0.7)", 2),
            ("2 * nint(sin(x), x=0..pi)", 0),
            ("x + nsolve(cos(x) = x, x=0.7)", 4),
            ("solve(find_root(x^2 = 4, x=0..3) = 0, x)", 8),
        ] {
            assert_eq!(
                context_key(input, cursor),
                "numerics",
                "{input} at {cursor}"
            );
        }
        assert_eq!(context_key("nint(sin(x), x=0..pi)", 6), "functions");
        assert_eq!(
            context_key("find_root(cos(x) = x, x=0..1)", 11),
            "functions"
        );
        assert_eq!(context_key("nsolve(cos(x) = x, x=0.7)", 8), "functions");
        assert_eq!(context_key("x^2", 0), "quick_start");

        for prefix in ["ni", "nint", "find", "find_", "ns", "nsolve"] {
            let c = completions(prefix, &[]);
            let expected = match prefix {
                "ni" | "nint" => "nint",
                "find" | "find_" => "find_root",
                _ => "nsolve",
            };
            assert!(
                c.iter().any(|x| x.text == expected && !x.detail.is_empty()),
                "missing completion {expected} for prefix {prefix}"
            );
        }
        let all = completions("", &[]);
        for name in ["nint", "find_root", "nsolve"] {
            assert!(
                all.iter().any(|x| x.text == name && !x.detail.is_empty()),
                "missing completion {name}"
            );
        }
    }

    #[test]
    fn ode_help_entry_context_and_completions() {
        let entry = entry("ode").expect("ode help entry");
        assert_eq!(entry.title, "Differential equations");
        assert_eq!(entry.category, "Calculus");
        assert_eq!(
            entry.syntax,
            &[
                "y' == k*y  (prime shorthand; y'' for second order)",
                "y' == k*y, y(0) == 1",
                "y'(t) == -lambda*y(t)  (explicit independent variable)",
                "ode(equation, y, x, ics...)  (equation uses = or ==)",
            ]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "y' == k*y",
                "y'' + omega^2 y == 0",
                "y' == k*y, y(0) == 1",
                "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0",
                "y'(t) == -lambda*y(t)",
                "ode(y' = k*y, y, x)",
            ]
        );
        for (example, sage_code) in entry.examples.iter().zip([
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])",
            "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [])",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [[0, 0, 1]])",
            "__localcas_ode__(__localcas_ode_y2__+omega**2*__localcas_ode_y0__, 0, 'y', 'x', 2, [[0, 0, 1], [1, 0, 0]])",
            "__localcas_ode__(__localcas_ode_y1__, -SR.symbol('lambda')*__localcas_ode_y0__, 'y', 't', 1, [])",
            "__localcas_ode__(__localcas_ode_y1__, k*__localcas_ode_y0__, 'y', 'x', 1, [])",
        ]) {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("ode example {:?} failed: {diags:?}", example.input)
            });
            assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
            assert!(compiled.latex.is_some(), "{:?}", example.input);
        }
        assert!(
            entry.sage_equivalent.contains("dsolve") && entry.sage_equivalent.contains("desolve"),
            "sage equivalent: {}",
            entry.sage_equivalent
        );
        let note = entry.note.expect("ode note");
        for needle in [
            "prime",
            "initial condition",
            "symbolic",
            "parameter",
            "order",
            "nonlinear",
            "SymPy",
            "desolve",
            "phi = const",
            "default",
            "factorial",
        ] {
            assert!(note.contains(needle), "note missing {needle:?}: {note}");
        }
        assert!(
            !note.contains("factorials are not implemented"),
            "ode note still has stale factorial text: {note}"
        );

        for (input, cursor) in [
            ("y' == k*y", 0),
            ("y' == k*y", 1),
            ("y' == k*y", 5),
            ("y'' + omega^2 y == 0", 0),
            ("y'' + omega^2 y == 0", 10),
            ("y' == k*y, y(0) == 1", 0),
            ("y' == k*y, y(0) == 1", 16),
            ("y'(t) == -lambda*y(t)", 0),
            ("y'(t) == -lambda*y(t)", 9),
            ("ode(y' = k*y, y, x)", 0),
            ("ode(y' = k*y, y, x)", 4),
            ("ode(y' = k*y, y, x)", 15),
        ] {
            assert_eq!(context_key(input, cursor), "ode", "{input} at {cursor}");
        }
        assert_eq!(context_key("phi = const", 0), "constants");
        assert_eq!(context_key("x^2", 0), "quick_start");
        assert_eq!(context_key("d/dx x", 0), "derivative");

        for prefix in ["od", "ode"] {
            let c = completions(prefix, &[]);
            assert!(
                c.iter().any(|x| x.text == "ode" && !x.detail.is_empty()),
                "missing completion ode for prefix {prefix}"
            );
        }
        let all = completions("", &[]);
        assert!(all.iter().any(|x| x.text == "ode" && !x.detail.is_empty()));
    }

    #[test]
    fn pde_help_entry_context_and_completions() {
        let entry = entry("pde").expect("pde help entry");
        assert_eq!(entry.title, "Partial differential equations");
        assert_eq!(entry.category, "Calculus");
        assert_eq!(
            entry.syntax,
            &[
                "u_t + c*u_x == 0  (suffix shorthand in a top-level == equation)",
                "u_tt, u_xx, u_xy  (repeated/mixed suffixes for higher/mixed partials)",
                "u_t == alpha*u_xx  (parses and previews; higher-order solve fails)",
                "u(x, t)  (dependent function; variables inferred from suffixes)",
            ]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "u_t + c*u_x == 0",
                "u_t == a*u_x",
                "u_x + u_y == 0",
                "u_t == 0",
                "u_t == alpha*u_xx",
            ]
        );
        for (example, sage_code) in entry.examples.iter().zip([
            "__localcas_pde__(__localcas_pde_u_t__+c*__localcas_pde_u_x__, 0, 'u', ['x', 't'], 1)",
            "__localcas_pde__(__localcas_pde_u_t__, a*__localcas_pde_u_x__, 'u', ['x', 't'], 1)",
            "__localcas_pde__(__localcas_pde_u_x__+__localcas_pde_u_y__, 0, 'u', ['x', 'y'], 1)",
            "__localcas_pde__(__localcas_pde_u_t__, 0, 'u', ['x', 't'], 1)",
            "__localcas_pde__(__localcas_pde_u_t__, alpha*__localcas_pde_u_xx__, 'u', ['x', 't'], 2)",
        ]) {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("pde example {:?} failed: {diags:?}", example.input)
            });
            assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
            assert!(compiled.latex.is_some(), "{:?}", example.input);
        }
        assert!(
            entry.sage_equivalent.contains("pdsolve")
                && entry.sage_equivalent.contains("Function")
                && entry.sage_equivalent.contains("Derivative"),
            "sage equivalent: {}",
            entry.sage_equivalent
        );
        let note = entry.note.expect("pde note");
        for needle in [
            "suffix",
            "u_t",
            "u_xx",
            "canonical",
            "x, y, z, t",
            "top-level",
            "==",
            "v_0",
            "T_1",
            "x_max",
            "symbolic",
            "phi = const",
            "first-order",
            "only first-order PDEs are currently supported",
            "https://docs.sympy.org/latest/modules/solvers/pde.html",
            "initial",
            "boundary",
            "not supported",
            "sage:",
            "pdsolve",
            "alpha*u_xx",
        ] {
            assert!(note.contains(needle), "note missing {needle:?}: {note}");
        }

        for (input, cursor) in [
            ("u_t + c*u_x == 0", 0),
            ("u_t + c*u_x == 0", 5),
            ("u_t + c*u_x == 0", 15),
            ("u_t == a*u_x", 0),
            ("u_t == a*u_x", 4),
            ("u_x + u_y == 0", 3),
            ("u_t == 0", 2),
            ("u_t == alpha*u_xx", 9),
            ("  u_t + c*u_x == 0  ", 2),
            ("φ_t + c*φ_x == 0", 0),
        ] {
            assert_eq!(context_key(input, cursor), "pde", "{input} at {cursor}");
        }
        assert_eq!(context_key("u_t + c*u_x", 0), "quick_start");
        assert_eq!(context_key("u_t = 5", 0), "assignment");
        assert_eq!(context_key("v_0 + 1", 0), "quick_start");
        assert_eq!(context_key("y' == k*y", 0), "ode");
        assert_eq!(context_key("ode(y' = k*y, y, x)", 0), "ode");
        assert_eq!(context_key("solve(x = 2, x)", 0), "solve");
        assert_eq!(context_key("sage: u_t == 0", 0), "raw_sage");
        assert_eq!(context_key("x^2", 0), "quick_start");

        for prefix in ["pd", "pde"] {
            let c = completions(prefix, &[]);
            assert!(
                c.iter().any(|x| x.text == "pde" && !x.detail.is_empty()),
                "missing completion pde for prefix {prefix}"
            );
        }
        let all = completions("", &[]);
        assert!(all.iter().any(|x| x.text == "pde" && !x.detail.is_empty()));
    }

    #[test]
    fn transforms_help_entry_context_and_completions() {
        let entry = entry("transforms").expect("transforms help entry");
        assert_eq!(entry.title, "Laplace & Fourier transforms");
        assert_eq!(entry.category, "Calculus");
        assert_eq!(
            entry.syntax,
            &[
                "laplace(expr, t, s)",
                "inverse_laplace(expr, s, t)",
                "fourier(expr, x, k)",
                "inverse_fourier(expr, k, x)",
            ]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "laplace(1, t, s)",
                "laplace(exp(-a*t), t, s)",
                "inverse_laplace(1/(s + a), s, t)",
                "fourier(exp(-x^2), x, k)",
                "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
            ]
        );
        for (example, sage_code) in entry.examples.iter().zip([
            "__localcas_laplace__(1, 't', 's')",
            "__localcas_laplace__(exp(-a*t), 't', 's')",
            "__localcas_inverse_laplace__(1/(s+a), 's', 't')",
            "__localcas_fourier__(exp(-x**2), 'x', 'k')",
            "__localcas_inverse_fourier__(sqrt(pi)*exp(-k**2/4), 'k', 'x')",
        ]) {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!("transforms example {:?} failed: {diags:?}", example.input)
            });
            assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
            assert!(compiled.latex.is_some(), "{:?}", example.input);
        }
        for needle in [
            "laplace_transform",
            "inverse_laplace_transform",
            "fourier_transform",
            "inverse_fourier_transform",
            "Sage",
            "laplace(expr, t, s)",
        ] {
            assert!(
                entry.sage_equivalent.contains(needle),
                "sage equivalent missing {needle:?}: {}",
                entry.sage_equivalent
            );
        }
        let note = entry.note.expect("transforms note");
        for needle in [
            "laplace",
            "inverse_laplace",
            "fourier",
            "inverse_fourier",
            "one-sided",
            "causal",
            "t >= 0",
            "Heaviside",
            "physics",
            "non-unitary",
            "angular-frequency",
            "F(k)",
            "e^{-ikx}",
            "2π",
            "fresh",
            "target",
            "source",
            "declared symbolic constant",
            "phi = const",
            "scalar",
            "equation",
            "vector",
            "matrices",
            "list",
            "reserved",
            "`i`/`I`",
            "positioned",
            "SymPy 1.14",
            "Sage 10.10",
            "laplace_transform",
            "inverse_laplace_transform",
            "fourier_transform",
            "inverse_fourier_transform",
            "unsupported",
            "unevaluated",
            "first cut",
            "sage:",
        ] {
            assert!(note.contains(needle), "note missing {needle:?}: {note}");
        }

        for (input, cursor) in [
            ("laplace(1, t, s)", 0),
            ("laplace(1, t, s)", 2),
            ("laplace(1, t, s)", 15),
            ("laplace(exp(-a*t), t, s)", 0),
            ("inverse_laplace(1/(s + a), s, t)", 0),
            ("inverse_laplace(1/(s + a), s, t)", 4),
            ("fourier(exp(-x^2), x, k)", 0),
            ("fourier(exp(-x^2), x, k)", 5),
            ("inverse_fourier(F, k, x)", 0),
            ("inverse_fourier(F, k, x)", 10),
            ("1 + laplace(t, t, s)", 5),
            ("2*inverse_fourier(F, k, x)", 4),
            ("fourier(exp(-θ*x^2), x, ω)", 0),
            ("  laplace(1, t, s)  ", 2),
        ] {
            assert_eq!(
                context_key(input, cursor),
                "transforms",
                "{input} at {cursor}"
            );
        }
        assert_eq!(context_key("laplace(sin(x), t, s)", 9), "functions");
        assert_eq!(context_key("sage: laplace(1, t, s)", 0), "raw_sage");
        assert_eq!(context_key("x^2", 0), "quick_start");

        for (prefix, expected) in [
            ("lap", &["laplace"][..]),
            ("laplace", &["laplace"][..]),
            ("inv", &["inverse_laplace", "inverse_fourier"][..]),
            ("inverse_l", &["inverse_laplace"][..]),
            ("fou", &["fourier"][..]),
            ("inverse_f", &["inverse_fourier"][..]),
        ] {
            let c = completions(prefix, &[]);
            for name in expected {
                assert!(
                    c.iter().any(|x| x.text == *name && !x.detail.is_empty()),
                    "missing completion {name} for prefix {prefix}"
                );
            }
        }
        let all = completions("", &[]);
        for name in ["laplace", "inverse_laplace", "fourier", "inverse_fourier"] {
            assert!(
                all.iter().any(|x| x.text == name && !x.detail.is_empty()),
                "missing completion {name}"
            );
        }
    }

    #[test]
    fn combinatorics_help_entry_context_and_completions() {
        let entry = entry("combinatorics").expect("combinatorics help entry");
        assert_eq!(entry.title, "Combinatorics and factorials");
        assert_eq!(entry.category, "Algebra");
        assert_eq!(
            entry.syntax,
            &[
                "binom(n, k), choose(n, k), (n; k)",
                "factorial(n), n!",
                "multinomial(k1, k2, ...)",
                "perm(n, k), arrangements(n, k), falling_factorial(n, k), rising_factorial(n, k), gamma(x)",
            ]
        );
        let examples: Vec<&str> = entry.examples.iter().map(|ex| ex.input).collect();
        assert_eq!(
            examples,
            vec![
                "binom(5, 2)",
                "(5; 2)",
                "5!",
                "multinomial(3, 1, 2)",
                "perm(5, 2)",
            ]
        );
        for (example, (latex, sage_code)) in entry.examples.iter().zip([
            (r"\binom{5}{2}", "binomial(5, 2)"),
            (r"\binom{5}{2}", "binomial(5, 2)"),
            ("5!", "factorial(5)"),
            (
                r"\operatorname{multinomial}\left(3,\ 1,\ 2\right)",
                "__localcas_multinomial__(3, 1, 2)",
            ),
            (
                r"\operatorname{perm}\left(5,\ 2\right)",
                "falling_factorial(5, 2)",
            ),
        ]) {
            let compiled = crate::mathlang::compile(example.input).unwrap_or_else(|diags| {
                panic!(
                    "combinatorics example {:?} failed: {diags:?}",
                    example.input
                )
            });
            assert_eq!(
                compiled.latex.as_deref(),
                Some(latex),
                "{:?}",
                example.input
            );
            assert_eq!(compiled.sage_code, sage_code, "{:?}", example.input);
        }
        for needle in [
            "binomial",
            "factorial",
            "multinomial",
            "falling_factorial",
            "rising_factorial",
            "gamma",
        ] {
            assert!(
                entry.sage_equivalent.contains(needle),
                "sage equivalent missing {needle:?}: {}",
                entry.sage_equivalent
            );
        }
        let note = entry.note.expect("combinatorics note");
        for needle in [
            "precedence",
            "binds tighter",
            "generalized",
            "exact",
            "symbolic",
            "multinomial",
            "numeric",
            "gamma",
            "Greek",
            "γ",
            "double factorial",
            "out of scope",
            "binom",
            "choose",
            "(n; k)",
            "perm",
            "arrangements",
            "factorial",
        ] {
            assert!(note.contains(needle), "note missing {needle:?}: {note}");
        }

        for (input, cursor) in [
            ("binom(5, 2)", 0),
            ("binom(5, 2)", 2),
            ("choose(5, 2)", 0),
            ("factorial(5)", 0),
            ("multinomial(3, 1, 2)", 0),
            ("perm(5, 2)", 0),
            ("arrangements(5, 2)", 0),
            ("falling_factorial(5, 2)", 0),
            ("rising_factorial(5, 2)", 0),
            ("gamma(5)", 0),
            ("γ(5)", 0),
            ("2 * binom(5, 2)", 4),
        ] {
            assert_eq!(
                context_key(input, cursor),
                "combinatorics",
                "{input} at {cursor}"
            );
        }
        assert_eq!(context_key("sin(x)", 0), "functions");
        assert_eq!(context_key("x^2", 0), "quick_start");

        for (prefix, expected) in [
            ("bi", "binom"),
            ("cho", "choose"),
            ("fact", "factorial"),
            ("mult", "multinomial"),
            ("perm", "perm"),
            ("arr", "arrangements"),
            ("fall", "falling_factorial"),
            ("rising", "rising_factorial"),
            ("gam", "gamma"),
        ] {
            let c = completions(prefix, &[]);
            assert!(
                c.iter().any(|x| x.text == expected && !x.detail.is_empty()),
                "missing completion {expected} for prefix {prefix}"
            );
        }
        let all = completions("", &[]);
        for name in [
            "binom",
            "choose",
            "factorial",
            "multinomial",
            "perm",
            "arrangements",
            "falling_factorial",
            "rising_factorial",
            "gamma",
        ] {
            assert!(
                all.iter().any(|x| x.text == name && !x.detail.is_empty()),
                "missing completion {name}"
            );
        }
    }

    #[test]
    fn readme_documents_combinatorics_and_factorials() {
        let readme = include_str!("../../README.md");
        for needle in [
            "Combinatorics and factorials",
            "binom(5, 2)",
            "(5; 2)",
            "5!",
            "multinomial(3, 1, 2)",
            "perm(5, 2)",
            "falling_factorial",
            "rising_factorial",
            "gamma",
            "double factorial",
            "out of scope",
            "generalized",
            "exact",
            "binds tighter than",
            "precedence",
            "γ",
        ] {
            assert!(
                readme.contains(needle),
                "README missing combinatorics needle {needle:?}"
            );
        }
        assert!(
            !readme.contains("factorials are not implemented"),
            "README still has stale factorial note"
        );
    }

    #[test]
    fn readme_documents_examples_and_formulas_browser() {
        let readme = include_str!("../../README.md");
        for needle in [
            "Examples & Formulas browser",
            "Examples tab",
            "Formulas tab",
            "header\n**Examples** button",
            "Browse examples",
            "Formula collection",
            "500+ independently written standard",
            "Graduate Particle & High-Energy Physics",
            "Standard Model",
            "QED",
            "QCD",
            "QFT",
            "Accelerator Physics",
            "Collider & HEP Phenomenology",
            "Add formula",
            "Edit",
            "Delete",
            "Copy LaTeX",
            "Copy Sage",
            "Copy Typst",
            "Insert into input",
            "does **not** auto-run",
            "replaces the current input text",
            "formulas.json",
            "formula_meta.json",
            "atomic",
            "built-in formulas",
            "read-only",
            "cannot be edited or deleted",
            "RaTeX",
        ] {
            assert!(
                readme.contains(needle),
                "README missing examples/formulas documentation needle {needle:?}"
            );
        }
    }

    #[test]
    fn readme_documents_transform_conventions_and_caveats() {
        let readme = include_str!("../../README.md");
        for needle in [
            "Laplace and Fourier transforms",
            "laplace(1, t, s)",
            "laplace(exp(-a*t), t, s)",
            "inverse_laplace(1/(s + a), s, t)",
            "fourier(exp(-x^2), x, k)",
            "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
            "one-sided",
            "causal",
            "Heaviside",
            "physics",
            "non-unitary",
            "F(k)",
            "2π",
            "fresh",
            "declared symbolic constant",
            "SymPy",
            "Sage 10.10",
            "unsupported",
            "unevaluated",
            "sage:",
        ] {
            assert!(
                readme.contains(needle),
                "README missing transforms needle {needle:?}"
            );
        }
    }

    #[test]
    fn readme_documents_pde_shortcut_and_first_order_limit() {
        let readme = include_str!("../../README.md");
        for needle in [
            "Partial differential equations",
            "u_t + c*u_x == 0",
            "u_t == alpha*u_xx",
            "u_xx + u_yy == 0",
            "canonical",
            "x, y, z, t",
            "top-level",
            "v_0",
            "symbolic",
            "first-order",
            "only first-order PDEs are currently supported",
            "https://docs.sympy.org/latest/modules/solvers/pde.html",
        ] {
            assert!(
                readme.contains(needle),
                "README missing PDE documentation needle {needle:?}"
            );
        }
    }
}
