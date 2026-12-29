use super::fake::{FakeConfig, FakeConstants};
use super::manifest::{
    builtin_worker_script, load_manifest, WorkerEntryPoint, JULIA_MANIFEST_TOML,
};
use super::{
    BackendEvent, BackendHandle, BackendId, BackendStatus, CatalogKind, DiscoveryMode,
    WorkerProtocol,
};

const JULIA_WORKER_SCRIPT: &str = include_str!("worker/julia_worker.py");

fn called_identifiers(template: &str) -> Vec<String> {
    let chars: Vec<char> = template.chars().collect();
    let mut names = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_ascii_alphabetic() || chars[index] == '_' {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            let mut next = index;
            while next < chars.len() && chars[next].is_whitespace() {
                next += 1;
            }
            if next < chars.len() && chars[next] == '(' {
                names.push(chars[start..index].iter().collect::<String>());
            }
        } else {
            index += 1;
        }
    }
    names
}

fn bare_identifiers(template: &str) -> Vec<String> {
    let chars: Vec<char> = template.chars().collect();
    let mut names = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_ascii_alphabetic() || chars[index] == '_' {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            let mut next = index;
            while next < chars.len() && chars[next].is_whitespace() {
                next += 1;
            }
            if !(next < chars.len() && chars[next] == '(') {
                names.push(chars[start..index].iter().collect::<String>());
            }
        } else {
            index += 1;
        }
    }
    names
}

fn quoted_strings_in_set(
    text: &str,
    start_marker: &str,
    end_marker: &str,
) -> std::collections::BTreeSet<String> {
    let start = text
        .find(start_marker)
        .unwrap_or_else(|| panic!("missing marker {start_marker:?}"))
        + start_marker.len();
    let rest = &text[start..];
    let end = rest
        .find(end_marker)
        .unwrap_or_else(|| panic!("missing end marker {end_marker:?} for {start_marker:?}"));
    let mut strings = std::collections::BTreeSet::new();
    let mut chars = rest[..end].chars();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            let mut value = String::new();
            while let Some(inner) = chars.next() {
                if inner == '\\' {
                    if let Some(escaped) = chars.next() {
                        value.push(escaped);
                    }
                } else if inner == '"' {
                    break;
                } else {
                    value.push(inner);
                }
            }
            strings.insert(value);
        }
    }
    strings
}

#[test]
fn julia_worker_script_source_manifest_drift_and_security() {
    let script = builtin_worker_script("src/cas/worker/julia_worker.py")
        .expect("Julia embedded script in builtin map");
    assert_eq!(script, JULIA_WORKER_SCRIPT);
    assert!(!script.trim().is_empty());
    assert!(!script.contains("PLACEHOLDER"));

    let manifest = load_manifest(JULIA_MANIFEST_TOML).expect("julia manifest validates");
    assert_eq!(manifest.discovery.mode, DiscoveryMode::PythonProbe);
    assert_eq!(
        manifest.worker.entry_point,
        WorkerEntryPoint::EmbeddedScript("src/cas/worker/julia_worker.py".to_string())
    );
    assert_eq!(manifest.worker.protocol, WorkerProtocol::JsonLines);
    assert_eq!(manifest.worker.startup_timeout_secs, 60);
    assert!(manifest.worker.args.is_empty());
    assert_eq!(
        manifest.catalog.as_ref().map(|catalog| catalog.kind),
        Some(CatalogKind::None)
    );
    let target = manifest
        .discovery
        .target
        .as_ref()
        .expect("julia discovery target");
    assert_eq!(target.program_env.as_deref(), Some("LOCALCAS_JULIA_PATH"));
    assert_eq!(
        target.version_env.as_deref(),
        Some("LOCALCAS_JULIA_VERSION")
    );
    assert_eq!(manifest.backend.override_env, "LOCALCAS_JULIA_PATH");
    assert_eq!(manifest.backend.error_label, "Julia error");
    assert_eq!(manifest.backend.raw_code_label, "raw Julia code");

    for needle in [
        "LOCALCAS_JULIA_PATH",
        "LOCALCAS_JULIA_VERSION",
        "LOCALCAS_JULIA_TIMEOUT_MS",
        "_DEFAULT_TIMEOUT_MS = 5000",
        "_STARTUP_TIMEOUT_SECS = 60.0",
        "PR_SET_PDEATHSIG",
        "ctypes",
        "preexec_fn",
        "os.setsid",
        "killpg",
        "stderr=subprocess.PIPE",
        "\"--startup-file=no\"",
        "\"--history-file=no\"",
        "\"--quiet\"",
        "\"--color=no\"",
        "JULIA_LOAD_PATH",
        "\"@stdlib\"",
        "JULIA_NUM_THREADS",
        "JULIA_PKG_OFFLINE",
        "HOME",
        "PATH",
        "using LinearAlgebra",
        "using Base64",
        "base64decode",
        "Meta.parseall",
        "Core.eval(Main",
        "Irrational",
        "Rational",
        "Complex",
        "AbstractArray",
        "QuoteNode",
        "@@LC|READY|",
        "@@LC|RESP|",
        "julia\\s+version\\s+([0-9][0-9A-Za-z._+-]*)",
        "\"pong\"",
        "\"sage_version\"",
        "\"eval\"",
        "\"constants\"",
        "\"replay\"",
        "UnsupportedCapability",
        "Julia backend",
        "Julia error:",
        "\"JuliaError\"",
        "\"Timeout\"",
        "\"ReplayError\"",
        "raw backend code",
        "\"plots\"",
        "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.",
        "shutil.rmtree",
        "atexit",
        "signal.SIGTERM",
        "lc_validate_expr",
        "LC_ALLOWED_FUNCTIONS",
        "LC_ALLOWED_OPERATORS",
        "LC_ALLOWED_CONSTANTS",
        "LC_SESSION_VARS",
        "endswith(String(ex.head), \"=\")",
        "parenthesized or computed call targets",
        "anonymous functions are not supported",
        "result is too large to return",
    ] {
        assert!(
            script.contains(needle),
            "Julia worker script missing {needle:?}"
        );
    }
    for name in [
        "Base", "Core", "Main", "Pkg", "Meta", "GC", "ENV", "exit", "system", "run", "eval",
        "include", "open", "ccall",
    ] {
        assert!(
            script.contains(&format!("\"{name}\"")),
            "Julia worker script missing dangerous identifier {name:?}"
        );
    }

    // All functions emitted by the canonical manifest lowering must be in the
    // worker's allowlist (quoted string in ALLOWED_FUNCTIONS).
    let mut expected_functions = std::collections::BTreeSet::new();
    for template in manifest.syntax.functions.values() {
        for name in called_identifiers(template.as_str()) {
            expected_functions.insert(name);
        }
    }
    for template in [
        &manifest.syntax.factorial_template,
        &manifest.syntax.cross_template,
    ] {
        for name in called_identifiers(template.as_str()) {
            expected_functions.insert(name);
        }
    }
    for template in manifest.syntax.constants.values() {
        for name in called_identifiers(template.as_str()) {
            expected_functions.insert(name);
        }
    }
    let script_functions = quoted_strings_in_set(script, "ALLOWED_FUNCTIONS = {", "\n}");
    let driver_functions = quoted_strings_in_set(script, "LC_ALLOWED_FUNCTIONS = Set([", "\n])");
    let script_operators = quoted_strings_in_set(script, "ALLOWED_OPERATORS = {", "\n}");
    let driver_operators = quoted_strings_in_set(script, "LC_ALLOWED_OPERATORS = Set([", "\n])");
    let script_constants = quoted_strings_in_set(script, "ALLOWED_CONSTANTS = {", "\n}");
    let driver_constants = quoted_strings_in_set(script, "LC_ALLOWED_CONSTANTS = Set([", "\n])");
    assert_eq!(
        script_functions, driver_functions,
        "Python and Julia driver function allowlists must match"
    );
    assert_eq!(
        script_operators, driver_operators,
        "Python and Julia driver operator allowlists must match"
    );
    assert_eq!(
        script_constants, driver_constants,
        "Python and Julia driver constant allowlists must match"
    );
    for name in expected_functions {
        assert!(
            script_functions.contains(&name),
            "Julia worker allowlist missing manifest function {name:?}"
        );
        assert!(
            driver_functions.contains(&name),
            "Julia driver allowlist missing manifest function {name:?}"
        );
    }
    let expected_operators: std::collections::BTreeSet<String> = [
        manifest.syntax.equation_operator.clone(),
        manifest.syntax.add_operator.clone(),
        manifest.syntax.subtract_operator.clone(),
        manifest.syntax.multiply_operator.clone(),
        manifest.syntax.divide_operator.clone(),
        manifest.syntax.exact_divide_operator.clone(),
        manifest.syntax.power_operator.clone(),
    ]
    .into_iter()
    .collect();
    for operator in expected_operators {
        assert!(
            script_operators.contains(&operator),
            "Julia worker operator allowlist missing manifest operator {operator:?}"
        );
        assert!(
            driver_operators.contains(&operator),
            "Julia driver operator allowlist missing manifest operator {operator:?}"
        );
    }
    let mut expected_constants = std::collections::BTreeSet::new();
    for template in manifest.syntax.constants.values() {
        for name in bare_identifiers(template) {
            expected_constants.insert(name);
        }
    }
    for constant in expected_constants {
        assert!(
            script_constants.contains(&constant),
            "Julia worker constant allowlist missing manifest constant {constant:?}"
        );
        assert!(
            driver_constants.contains(&constant),
            "Julia driver constant allowlist missing manifest constant {constant:?}"
        );
    }
    for value in ["pi", "im", "Inf"] {
        assert!(
            script_constants.contains(value),
            "Julia worker allowlist missing allowed constant {value:?}"
        );
    }

    for forbidden in [
        "PLACEHOLDER",
        "shell=True",
        "os.system",
        "os.popen",
        "subprocess.getoutput",
        "import requests",
        "import urllib",
        "import socket",
        "http://",
        "https://",
        "import sympy",
        "from sympy",
        "sympy.",
        "Pkg.add",
        "Pkg.instantiate",
        "using Pkg",
        "pip install",
    ] {
        assert!(
            !script.contains(forbidden),
            "Julia worker script must not contain {forbidden:?}"
        );
    }
}

#[test]
fn julia_worker_script_chunks_reassemble() {
    let chunks = crate::cas::worker::worker_script_chunks(JULIA_WORKER_SCRIPT);
    assert!(!chunks.is_empty());
    assert_eq!(chunks.concat(), JULIA_WORKER_SCRIPT);
    for chunk in &chunks {
        assert!(!chunk.is_empty());
        assert!(chunk.len() <= crate::cas::worker::WORKER_SCRIPT_CHUNK_BYTES);
    }
}

#[test]
fn julia_worker_script_helpers_self_test_without_launching_julia() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let harness = r##"
import sys
source = sys.stdin.read()
ns = {"__name__": "julia_worker_test"}
exec(compile(source, "julia_worker.py", "exec"), ns)

assert ns["_JULIA_FLAGS"] == [
    "--startup-file=no",
    "--history-file=no",
    "--quiet",
    "--color=no",
]
assert ns["_CONSTANTS_UNAVAILABLE_MESSAGE"] == (
    "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants."
)
assert ns["_STARTUP_TIMEOUT_SECS"] == 60.0
assert "_MAX_ENVELOPE_BYTES" not in source
assert "_TOKEN_TAIL_RE" not in source
assert "LOCALCAS_JULIA_PATH" in source
assert "using LinearAlgebra" in ns["_JULIA_DRIVER_SCRIPT"]
assert "using Base64" in ns["_JULIA_DRIVER_SCRIPT"]
assert "Meta.parseall" in ns["_JULIA_DRIVER_SCRIPT"]
assert "Core.eval(Main" in ns["_JULIA_DRIVER_SCRIPT"]
assert "QuoteNode" in ns["_JULIA_DRIVER_SCRIPT"]
assert "base64decode" in ns["_JULIA_DRIVER_SCRIPT"]
assert "lc_validate_expr" in ns["_JULIA_DRIVER_SCRIPT"]
assert "LC_SESSION_VARS" in ns["_JULIA_DRIVER_SCRIPT"]
assert 'endswith(String(ex.head), "=")' in ns["_JULIA_DRIVER_SCRIPT"]
assert "head === :ncat" in ns["_JULIA_DRIVER_SCRIPT"]
assert "head === :nrow" in ns["_JULIA_DRIVER_SCRIPT"]

_re = ns["re"]
def _driver_quoted_set(name):
    match = _re.search(
        name + r"\s*=\s*Set\(\[(.*?)\]\)",
        ns["_JULIA_DRIVER_SCRIPT"],
        _re.S,
    )
    assert match, name
    return set(_re.findall(r'"([^"]+)"', match.group(1)))

assert _driver_quoted_set("LC_ALLOWED_FUNCTIONS") == set(ns["ALLOWED_FUNCTIONS"])
assert _driver_quoted_set("LC_ALLOWED_OPERATORS") == set(ns["ALLOWED_OPERATORS"])
assert _driver_quoted_set("LC_ALLOWED_CONSTANTS") == set(ns["ALLOWED_CONSTANTS"])

parse_version = ns["_parse_julia_version"]
assert parse_version("julia version 1.12.3\n") == "Julia 1.12.3"
assert parse_version("julia version 1.12.3-rc1\nCopyright") == "Julia 1.12.3-rc1"
assert parse_version("julia version 1.12.3+abc\n") == "Julia 1.12.3+abc"
assert parse_version("not julia\n") is None
assert parse_version("") is None

env = ns["os"].environ
old_version = env.get("LOCALCAS_JULIA_VERSION")
old_path = env.get("LOCALCAS_JULIA_PATH")
old_timeout = env.get("LOCALCAS_JULIA_TIMEOUT_MS")
try:
    env.pop("LOCALCAS_JULIA_PATH", None)
    assert ns["_julia_executable"]()
    env["LOCALCAS_JULIA_PATH"] = "/opt/fake-julia"
    assert ns["_julia_executable"]() == "/opt/fake-julia"
    env["LOCALCAS_JULIA_VERSION"] = "Julia 1.12.3"
    assert ns["_detect_julia_version"]("/nonexistent/julia") == "Julia 1.12.3"
    env["LOCALCAS_JULIA_VERSION"] = "1.12.3"
    assert ns["_detect_julia_version"]("/nonexistent/julia") == "Julia 1.12.3"
    env["LOCALCAS_JULIA_VERSION"] = "julia version 1.12.3"
    assert ns["_detect_julia_version"]("/nonexistent/julia") == "Julia 1.12.3"
    env.pop("LOCALCAS_JULIA_VERSION", None)
    env["LOCALCAS_JULIA_PATH"] = "/nonexistent/julia"
    assert ns["_detect_julia_version"]("/nonexistent/julia") == "Julia"

    env.pop("LOCALCAS_JULIA_TIMEOUT_MS", None)
    assert ns["_timeout_ms"]() == 5000
    env["LOCALCAS_JULIA_TIMEOUT_MS"] = "250"
    assert ns["_timeout_ms"]() == 250
    env["LOCALCAS_JULIA_TIMEOUT_MS"] = "-5"
    assert ns["_timeout_ms"]() == 5000
    env["LOCALCAS_JULIA_TIMEOUT_MS"] = "0"
    assert ns["_timeout_ms"]() == 5000
    env["LOCALCAS_JULIA_TIMEOUT_MS"] = "nope"
    assert ns["_timeout_ms"]() == 5000
    env.pop("LOCALCAS_JULIA_TIMEOUT_MS", None)
finally:
    for key, value in (
        ("LOCALCAS_JULIA_VERSION", old_version),
        ("LOCALCAS_JULIA_PATH", old_path),
        ("LOCALCAS_JULIA_TIMEOUT_MS", old_timeout),
    ):
        if value is None:
            env.pop(key, None)
        else:
            env[key] = value

base_env = {"HOME": "/home/example", "PATH": "/usr/bin:/bin", "JULIA_LOAD_PATH": "bad", "OTHER": "1"}
julia_env = ns["_julia_env"](base_env)
assert julia_env["HOME"] == "/home/example"
assert julia_env["PATH"] == "/usr/bin:/bin"
assert julia_env["OTHER"] == "1"
assert julia_env["JULIA_LOAD_PATH"] == "@stdlib"
assert julia_env["JULIA_NUM_THREADS"] == "1"
assert julia_env["JULIA_PKG_OFFLINE"] == "true"
assert base_env["JULIA_LOAD_PATH"] == "bad"

ns["_setup_worker_env"]()
work_dir = ns["_WORK_DIR"]
driver_path = ns["_DRIVER_PATH"]
assert work_dir and ns["os"].path.isdir(work_dir)
assert ns["os"].listdir(work_dir) == ["driver.jl"]
assert ns["os"].path.isfile(driver_path)
driver_text = open(driver_path, encoding="utf-8").read()
assert "using LinearAlgebra" in driver_text
assert "using Base64" in driver_text
assert "Meta.parseall" in driver_text
assert ns["_WORK_ENV"]["JULIA_LOAD_PATH"] == "@stdlib"
if env.get("HOME"):
    assert ns["_WORK_ENV"]["HOME"] == env["HOME"]
if env.get("PATH"):
    assert ns["_WORK_ENV"]["PATH"] == env["PATH"]
ns["_cleanup_worker_env"]()
assert not ns["os"].path.exists(work_dir)

normalize_float = ns["_normalize_float_text"]
assert normalize_float("2.0") == "2"
assert normalize_float("-0.0") == "0"
assert normalize_float("-0") == "0"
assert normalize_float("1.0e-5") == "1e-5"
assert normalize_float("1.2345678901234567") == "1.2345678901234567"
assert normalize_float("Inf") == "Inf"
assert normalize_float("-Inf") == "-Inf"
assert normalize_float("NaN") == "NaN"

format_value = ns["_format_julia_value"]
assert format_value({"t": "int", "v": "42"}) == ("42", "42")
assert format_value({"t": "bool", "v": True}) == ("true", "\\mathrm{true}")
assert format_value({"t": "bool", "v": False}) == ("false", "\\mathrm{false}")
assert format_value({"t": "rat", "n": "1", "d": "3"}) == ("1/3", "\\frac{1}{3}")
assert format_value({"t": "rat", "n": "-2", "d": "3"}) == ("-2/3", "-\\frac{2}{3}")
assert format_value({"t": "rat", "n": "2", "d": "1"}) == ("2", "2")
assert format_value({"t": "float", "v": "2.0"}) == ("2", "2")
assert format_value({"t": "float", "v": "-0.0"}) == ("0", "0")
assert format_value({"t": "float", "v": "1.0e-5"}) == ("1e-5", "1 \\times 10^{-5}")
assert format_value({"t": "float", "v": "3.141592653589793"}) == ("3.141592653589793", "3.141592653589793")
assert format_value({"t": "float", "v": "Inf"}) == ("Inf", "\\infty")
assert format_value({"t": "float", "v": "-Inf"}) == ("-Inf", "-\\infty")
assert format_value({"t": "float", "v": "NaN"}) == ("NaN", "\\mathrm{NaN}")
assert format_value({"t": "symbol", "v": "pi"}) == ("3.141592653589793", "\\pi")
assert format_value({"t": "vector", "v": [
    {"t": "int", "v": "1"},
    {"t": "int", "v": "2"},
    {"t": "int", "v": "3"},
]}) == ("[1, 2, 3]", "\\begin{pmatrix} 1 \\\\ 2 \\\\ 3 \\end{pmatrix}")
assert format_value({"t": "matrix", "rows": [
    [{"t": "int", "v": "1"}, {"t": "int", "v": "2"}],
    [{"t": "int", "v": "3"}, {"t": "int", "v": "4"}],
]}) == ("[1, 2; 3, 4]", "\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}")
assert format_value({"t": "vector", "v": []}) == ("[]", "\\begin{pmatrix} \\end{pmatrix}")
assert format_value({"t": "matrix", "rows": [[]]}) == ("[]", "\\begin{pmatrix} \\end{pmatrix}")
assert format_value({"t": "matrix", "rows": [[], []]}) == ("[]", "\\begin{pmatrix} \\end{pmatrix}")
try:
    format_value({"t": "matrix", "rows": [[], [{"t": "int", "v": "1"}]]})
except ns["_JuliaFailure"] as exc:
    assert "malformed matrix result" in str(exc)
else:
    raise AssertionError("expected mixed empty/non-empty matrix rejection")
assert format_value({"t": "complex",
    "re": {"t": "int", "v": "3"},
    "im": {"t": "int", "v": "4"},
}) == ("3 + 4i", "3 + 4i")
assert format_value({"t": "complex",
    "re": {"t": "int", "v": "3"},
    "im": {"t": "int", "v": "-4"},
}) == ("3 - 4i", "3 - 4i")
assert format_value({"t": "complex",
    "re": {"t": "bool", "v": False},
    "im": {"t": "bool", "v": True},
}) == ("i", "i")
assert format_value({"t": "complex",
    "re": {"t": "int", "v": "0"},
    "im": {"t": "int", "v": "-1"},
}) == ("-i", "-i")
assert format_value({"t": "complex",
    "re": {"t": "int", "v": "2"},
    "im": {"t": "int", "v": "0"},
}) == ("2", "2")
assert format_value({"t": "complex",
    "re": {"t": "rat", "n": "1", "d": "2"},
    "im": {"t": "rat", "n": "-1", "d": "3"},
}) == ("1/2 - (1/3)i", "\\frac{1}{2} - \\frac{1}{3}i")

clean = ns["_clean_julia_error"]
cleaned = clean("ERROR: DomainError with -1.0:\nsqrt was called with a negative real argument\nStacktrace:\n [1] throw_domainerror\n @ Base.Math")
assert "DomainError with -1.0" in cleaned
assert "sqrt was called" in cleaned
assert "Stacktrace" not in cleaned
assert "[1]" not in cleaned
method_cleaned = clean(
    "MethodError: no method matching factorial(::Rational{BigInt})\n"
    "The function `factorial` exists, but no method is defined for this combination of argument types.\n"
    "\nClosest candidates are:\n  factorial(!Matched::UInt128)\n   @ Base combinatorics.jl:33"
)
assert method_cleaned == "factorial does not accept rational arguments", method_cleaned
assert "::" not in method_cleaned and "{" not in method_cleaned
multi_cleaned = clean(
    "MethodError: no method matching sin(::Int64, ::Int64)\n"
    "The function `sin` exists.\n"
    "\nClosest candidates are:\n  sin(::Real)"
)
assert multi_cleaned == (
    "sin does not accept arguments of type integer, integer"
), multi_cleaned
operator_cleaned = clean(
    "MethodError: no method matching +(::Matrix{Int64}, ::Int64)\n"
    "The function `+` exists, but no method is defined for this combination of argument types.\n"
    "\nClosest candidates are:\n"
    "  +(::Any, ::Any, ::Any, ::Any...)\n"
    "   @ Base operators.jl:596"
)
assert operator_cleaned == (
    "operator + does not accept arguments of type matrix, integer"
), operator_cleaned
assert "::" not in operator_cleaned and "Matrix{" not in operator_cleaned
unary_operator_cleaned = clean(
    "MethodError: no method matching -(::Matrix{Int64})\n"
    "Closest candidates are:\n  -(::Real)"
)
assert unary_operator_cleaned == (
    "operator - does not accept matrix arguments"
), unary_operator_cleaned
assert "::" not in unary_operator_cleaned
parse_cleaned = clean("ParseError:\n# Error @ none:1:3\n1+\n# └ ── premature end of input")
assert "syntax error" in parse_cleaned
assert "premature end of input" in parse_cleaned
assert "# Error" not in parse_cleaned
assert clean("") == "evaluation failed"

validate_code = ns["_validate_code"]
for good in (
    "x^2+1",
    "sin(pi/2)",
    "exp(1)",
    "1//3+2.5",
    "1/((2)*exp(im*(pi/3)))",
    "((2)*cos(pi/3)+im*(2)*sin(pi/3))",
    "factorial(big(5))",
    "binomial(big(5), 2)",
    "[1; 2; 3;;]",
    "[1;;]",
    "big(20)",
    "[1, 2, 3]",
    "[1 2; 3 4]",
    "[1//2 2; 3 -4]",
    "det([1 2; 3 4])",
    "transpose([1 2; 3 4])",
    "inv([1 2; 3 4])",
    "rank([1 2; 3 4])",
    "tr([1 2; 3 4])",
    "eigvals([1 2; 3 4])",
    "dot([1, 2, 3], [4, 5, 6])",
    "cross([1, 2, 3], [4, 5, 6])",
    "norm([3, 4])",
    "conj(3+4*im)",
    "real(3+4*im)",
    "imag(3+4*im)",
    "angle(1+im)",
    "abs(-2)",
    "round(2.5)",
    "floor(2.5)",
    "ceil(2.5)",
    "sign(-2)",
    "sqrt(4)",
    "log(1)",
    "1==1",
    "x+1",
    "y/2",
    "Inf",
    "NaN",
    "pi",
    "im",
):
    validate_code(good, ("x", "y"))
for bad in (
    "",
    "   ",
    "1+\n2",
    "(1+2",
    "[1,2",
    "([)]",
    "1;2",
    "1=2",
    "x = 1",
    "x += 1",
    "x -= 1",
    "x *= 2",
    "x /= 2",
    "x ^= 2",
    "x //= 2",
    "x >>= 1",
    "x <<= 1",
    "x >>>= 1",
    "x >> 2",
    "x << 2",
    "x -> x + 1",
    "(x) -> x + 1",
    "(mktempdir)()",
    "(readlines)()",
    "(getfield)(1, 2)",
    "(sin)(1)",
    "mktempdir",
    "readlines",
    "getfield",
    "unknownvar",
    "1**2",
    "1///2",
    "1+",
    "*2",
    "1:2",
    "x'",
    "\"str\"",
    "# comment",
    "foo(2)",
    "gamma(1)",
    "erf(1)",
    "rref(1)",
    "eigenvectors(1)",
    "charpoly(1)",
    "simplify(1)",
    "system(1)",
    "exit(1)",
    "eval(1)",
    "Base.sin(1)",
    "sin.(1)",
    "a.b",
    "ENV",
    "__x",
    "lc_val",
    "LC_SESSION_VARS",
    "LC_ALLOWED_FUNCTIONS",
    "e",
    "i",
    "I",
    "oo",
    "x" * 5000,
):
    try:
        validate_code(bad, ("x", "y"))
    except ns["_JuliaFailure"] as exc:
        assert str(exc), bad
        assert "Julia" in str(exc), (bad, str(exc))
        if bad in (
            "system(1)", "exit(1)", "eval(1)", "foo(2)", "gamma(1)",
            "erf(1)", "rref(1)", "eigenvectors(1)", "charpoly(1)",
            "simplify(1)", "e", "i", "I", "oo", "mktempdir",
            "readlines", "getfield", "unknownvar",
        ):
            assert "SageMath" in str(exc) and "Settings" in str(exc), (bad, str(exc))
    else:
        raise AssertionError("expected code rejection for %r" % (bad[:30],))

validate_name = ns["_validate_assignment_name"]
for good_name in ("x", "y", "A", "M", "myvar", "x1", "r"):
    validate_name(good_name)
for bad_name in (
    "",
    "1x",
    "a b",
    "x\n",
    "x\t",
    "pi",
    "im",
    "Inf",
    "NaN",
    "sin",
    "big",
    "system",
    "eval",
    "Base",
    "ENV",
    "lc_val",
    "LC_SESSION_VARS",
    "LC_ALLOWED_FUNCTIONS",
    "__x",
    "_",
    "end",
    "while",
    "i",
    "e",
):
    try:
        validate_name(bad_name)
    except ns["_JuliaFailure"] as exc:
        assert "assignment" in str(exc), str(exc)
    else:
        raise AssertionError("expected assignment rejection for %r" % (bad_name,))

response = ns["_constants_response"](7)
assert response == {
    "type": "constants",
    "id": 7,
    "ok": True,
    "available": False,
    "codata": None,
    "entries": [],
    "error": {
        "kind": "UnsupportedCapability",
        "message": "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.",
    },
}
assert "Julia backend" in ns["_unsupported_message"]("plots")
assert "SageMath" in ns["_unsupported_message"]("plots")
assert "Settings" in ns["_unsupported_message"]("plots")
assert ns["_unsupported_message"]("plots") == (
    "unsupported by Julia backend: plots; select SageMath in Settings for plots."
)

encoded = ns["_encode_request"]("M1_2", "sin(pi/2)", "expression", None)
fields = encoded.split("\t")
assert len(fields) == 5
assert fields[0] == "LCREQ"
assert fields[1] == "M1_2"
assert fields[2] == "E"
assert ns["base64"].b64decode(fields[3]) == b""
assert ns["base64"].b64decode(fields[4]) == b"sin(pi/2)"
encoded_assignment = ns["_encode_request"]("M1_3", "4", "assignment", "x")
fields = encoded_assignment.split("\t")
assert fields[2] == "A"
assert ns["base64"].b64decode(fields[3]) == b"x"
assert ns["base64"].b64decode(fields[4]) == b"4"

class FakeSession:
    def __init__(self):
        self.calls = []
        self.recorded = []
        self.history = []
    def evaluate(self, code, kind, name, request_id):
        self.calls.append((code, kind, name, request_id))
        if code == "sqrt(-1)":
            raise ns["_JuliaFailure"]("JuliaError", "Julia error: synthetic failure")
        if code == "3+4*im":
            return {"t": "complex",
                    "re": {"t": "int", "v": "3"},
                    "im": {"t": "int", "v": "4"}}
        return {"t": "int", "v": "2"}
    def record_assignment(self, name, code):
        self.recorded.append((name, code))
        self.history.append((name, code))

session = FakeSession()
handle_eval = ns["_handle_evaluation"]
ok = handle_eval(session, {"id": 1, "kind": "expression", "code": "3+4*im"})
assert ok["ok"] is True and ok["text"] == "3 + 4i" and ok["latex"] == "3 + 4i"
assert ok["id"] == 1
assigned = handle_eval(session, {"id": 2, "kind": "assignment", "code": "2", "name": "x"})
assert assigned["ok"] is True and assigned["text"] == "x = 2" and assigned["latex"] == "x = 2"
assert session.recorded == [("x", "2")]
assert session.history == [("x", "2")]
session_use = handle_eval(session, {"id": 21, "kind": "expression", "code": "x+1"})
assert session_use["ok"] is True
failed = handle_eval(session, {"id": 3, "kind": "expression", "code": "sqrt(-1)"})
assert failed["ok"] is False
assert failed["error"]["kind"] == "JuliaError"
assert "Julia error:" in failed["error"]["message"]
failed_assignment = handle_eval(session, {"id": 4, "kind": "assignment", "code": "sqrt(-1)", "name": "y"})
assert failed_assignment["ok"] is False
assert session.recorded == [("x", "2")]
assert session.history == [("x", "2")]
invalid = handle_eval(session, {"id": 5, "kind": "expression", "code": "system(1)"})
assert invalid["ok"] is False and invalid["error"]["kind"] == "ValueError"
for code in ("mktempdir", "(mktempdir)()", "x >>= 1", "x -> x + 1"):
    calls_before = len(session.calls)
    rejected = handle_eval(session, {"id": 9, "kind": "expression", "code": code})
    assert rejected["ok"] is False
    assert rejected["error"]["kind"] == "ValueError", (code, rejected)
    assert len(session.calls) == calls_before, code
for kind, feature in (("raw", "raw backend code"), ("plot", "plots"), ("weird", "unknown constructs")):
    rejected = handle_eval(session, {"id": 6, "kind": kind, "code": "1+1"})
    assert rejected["ok"] is False
    assert rejected["error"]["kind"] == "UnsupportedCapability"
    assert "Julia" in rejected["error"]["message"]
    assert "SageMath" in rejected["error"]["message"]
    assert feature in rejected["error"]["message"]
for kind in ("raw", "plot", "weird"):
    rejected = handle_eval(session, {"id": 7, "kind": kind, "code": "1+1", "replay": True})
    assert rejected["error"]["kind"] == "UnsupportedCapability"
bad_replay_flag = handle_eval(session, {"id": 8, "kind": "expression", "code": "1+1", "replay": "yes"})
assert bad_replay_flag["error"]["kind"] == "ValueError"

class FakePopen:
    def __init__(self, *args, **kwargs):
        seen.append((args, kwargs))
        raise RuntimeError("stop before spawn")

seen = []
original_popen = ns["subprocess"].Popen
ns["subprocess"].Popen = FakePopen
try:
    try:
        ns["_JuliaProcess"]("/fake/julia", {"X": "1"}, "/fake/cwd", "/fake/driver.jl").start()
    except RuntimeError:
        pass
    else:
        raise AssertionError("expected fake Popen failure")
finally:
    ns["subprocess"].Popen = original_popen
assert len(seen) == 1
args, kwargs = seen[0]
assert args[0] == [
    "/fake/julia",
    "--startup-file=no",
    "--history-file=no",
    "--quiet",
    "--color=no",
    "/fake/driver.jl",
]
assert kwargs.get("shell", False) is False
assert kwargs.get("preexec_fn") is ns["_child_preexec"]
assert kwargs.get("env") == {"X": "1"}
assert kwargs.get("cwd") == "/fake/cwd"
assert kwargs.get("stdin") is not None
assert kwargs.get("stdout") is not None
assert kwargs.get("stderr") is not None

class FakeProc:
    def __init__(self, behavior="ok"):
        self.behavior = behavior
        self.sent = []
        self.closed = False
        self._lines = []
    def send(self, line):
        fields = line.split("\t")
        token = fields[1]
        kind = fields[2]
        name = ns["base64"].b64decode(fields[3]).decode("utf-8")
        code = ns["base64"].b64decode(fields[4]).decode("utf-8")
        self.sent.append((token, kind, name, code))
        if self.behavior in ("timeout", "die"):
            self._lines = []
            return
        if self.behavior == "error":
            self._lines.append(
                "@@LC|RESP|%s|ERR|%s|%s" % (
                    token,
                    ns["base64"].b64encode(b"EvaluationError").decode("ascii"),
                    ns["base64"].b64encode(b"synthetic replay failure").decode("ascii"),
                )
            )
            return
        envelope = {"t": "int", "v": "2" if code == "2" else "1"}
        payload = ns["json"].dumps(envelope).encode("utf-8")
        self._lines.append(
            "@@LC|RESP|%s|OK|%s" % (
                token,
                ns["base64"].b64encode(payload).decode("ascii"),
            )
        )
    def read_line(self, timeout):
        if self.behavior == "timeout":
            raise ns["_JuliaTimeout"]()
        if self.behavior == "die":
            return None
        if not self._lines:
            return None
        return self._lines.pop(0)
    def clear_stderr(self):
        pass
    def stderr_text(self):
        return ""
    def close(self):
        self.closed = True

_JuliaSession = ns["_JuliaSession"]
_JuliaFailure = ns["_JuliaFailure"]

env = ns["os"].environ
env["LOCALCAS_JULIA_TIMEOUT_MS"] = "20"
try:
    timeout_session = _JuliaSession("fake-julia", {})
    timeout_proc = FakeProc("timeout")
    restart_proc = FakeProc("ok")
    spawn_queue = [timeout_proc, restart_proc]
    def spawn_fake():
        return spawn_queue.pop(0)
    timeout_session._spawn_process = spawn_fake
    timeout_session.start()
    timeout_session.record_assignment("x", "1")
    try:
        timeout_session.evaluate("1+1", "expression", None, 1)
    except _JuliaFailure as exc:
        timeout_message = exc.message
        timeout_kind = exc.kind
    else:
        raise AssertionError("expected timeout failure")
    assert timeout_kind == "Timeout", timeout_kind
    assert "Julia error: evaluation timed out after 20 ms" in timeout_message
    assert "restarted and session assignments were replayed" in timeout_message
    assert timeout_proc.closed is True
    assert timeout_session.process is restart_proc
    assert any(
        kind == "A" and name == "x" and code == "1"
        for (_, kind, name, code) in restart_proc.sent
    ), restart_proc.sent
    assert timeout_session.history == [("x", "1")]

    replay_failure_session = _JuliaSession("fake-julia", {})
    replay_failure_session.history = [("x", "1")]
    replay_failure_session.process = FakeProc("ok")
    bad_replay_proc = FakeProc("error")
    clean_proc = FakeProc("ok")
    spawn_queue[:] = [bad_replay_proc, clean_proc]
    replay_failure_session._spawn_process = spawn_fake
    restart_error = replay_failure_session._restart_after_failure()
    assert restart_error is not None
    assert "failed to replay assignment `x = 1`" in restart_error, restart_error
    assert "clean session" in restart_error, restart_error
    assert bad_replay_proc.closed is True
    assert replay_failure_session.process is clean_proc
    assert replay_failure_session.history == []

    death_session = _JuliaSession("fake-julia", {})
    death_proc = FakeProc("die")
    death_restart_proc = FakeProc("ok")
    spawn_queue[:] = [death_proc, death_restart_proc]
    death_session._spawn_process = spawn_fake
    death_session.start()
    death_session.record_assignment("y", "2")
    try:
        death_session.evaluate("1+1", "expression", None, 2)
    except _JuliaFailure as exc:
        death_message = exc.message
    else:
        raise AssertionError("expected unexpected-death failure")
    assert "exited unexpectedly" in death_message, death_message
    assert "restarted and session assignments were replayed" in death_message
    assert death_proc.closed is True
    assert death_session.process is death_restart_proc
    assert any(
        kind == "A" and name == "y" and code == "2"
        for (_, kind, name, code) in death_restart_proc.sent
    )
finally:
    env.pop("LOCALCAS_JULIA_TIMEOUT_MS", None)
"##;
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
        .write_all(JULIA_WORKER_SCRIPT.as_bytes())
        .expect("write worker script");
    let output = child.wait_with_output().expect("python3 self-test");
    assert!(
        output.status.success(),
        "python3 Julia helper self-test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn julia_fake_config_reports_version_and_constants() {
    let (handle, _control) = BackendHandle::fake(
        FakeConfig::julia().with_constants(FakeConstants::unavailable(
            "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.",
        )),
    );
    assert_eq!(handle.id(), BackendId::custom("julia").expect("julia id"));
    assert!(matches!(
        handle
            .events()
            .recv_timeout(std::time::Duration::from_secs(2)),
        Ok(BackendEvent::Status(BackendStatus::Starting))
    ));
    match handle
        .events()
        .recv_timeout(std::time::Duration::from_secs(2))
    {
        Ok(BackendEvent::Status(BackendStatus::Ready { version })) => {
            assert_eq!(version, "Julia 1.12.3");
        }
        other => panic!("expected Ready Julia status, got {other:?}"),
    }
    match handle
        .events()
        .recv_timeout(std::time::Duration::from_secs(2))
    {
        Ok(BackendEvent::ConstantsLoaded { outcome }) => {
            let catalog = outcome.expect("unavailable catalog is Ok");
            assert!(!catalog.available);
            assert_eq!(
                catalog.error.as_deref(),
                Some(
                    "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants."
                )
            );
        }
        other => panic!("expected ConstantsLoaded, got {other:?}"),
    }
}

#[test]
fn julia_manifest_runtime_spec_metadata_without_launching_julia() {
    let manifest = load_manifest(JULIA_MANIFEST_TOML).expect("julia manifest validates");
    let spec = super::manifest_runtime::manifest_runtime_spec(&manifest, None)
        .expect("julia runtime spec compiles");
    let id = BackendId::custom("julia").expect("julia id");
    assert_eq!(spec.id(), id);
    assert_eq!(spec.descriptor().id, id);
    assert_eq!(spec.descriptor().display_name, "Julia");
    assert_eq!(spec.handshake_timeout(), std::time::Duration::from_secs(60));
    let capabilities = spec.capabilities();
    assert!(capabilities.numeric_evaluation);
    assert!(capabilities.exact_rationals);
    assert!(capabilities.matrices);
    assert!(capabilities.vectors);
    assert!(capabilities.complex);
    assert!(capabilities.combinatorics);
    assert!(capabilities.session_assignments);
    assert!(capabilities.replay);
    assert!(!capabilities.symbolic_evaluation);
    assert!(!capabilities.calculus);
    assert!(!capabilities.solve);
    assert!(!capabilities.units_conversions);
    assert!(!capabilities.physical_constants);
    assert!(!capabilities.plots);
    assert!(!capabilities.raw_code);
}
