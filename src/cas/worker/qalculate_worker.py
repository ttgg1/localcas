"""Long-lived localcas Qalculate! proxy worker.

Reads JSON line requests from stdin and writes JSON line responses to the saved
original stdout. Qalculate! does not speak the localcas protocol, so each
evaluation runs one-shot ``qalc`` invocations with deterministic settings,
isolated temporary HOME/XDG directories, and ordered silent assignment preludes
loaded through ``-f``. A token guard rejects unknown identifiers before qalc can
silently interpret them as units, and structured errors keep the proxy alive.
"""

import atexit
import ctypes
import json
import os
import queue
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

_PROTO_OUT = sys.__stdout__

QALC_PATH_ENV = "LOCALCAS_QALC_PATH"
QALC_VERSION_ENV = "LOCALCAS_QALC_VERSION"
QALC_TIMEOUT_ENV = "LOCALCAS_QALC_TIMEOUT_MS"

BUILTIN_CONSTANTS_CATALOG = "Qalculate! built-in catalog"
_CONSTANTS_MESSAGE = "Qalculate! uses its built-in constants catalog; runtime SciPy physical constants are unavailable; select SageMath in Settings for runtime SciPy constants."

_IDENTIFIER_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
_TOKEN_SCAN_RE = re.compile(
    r"[A-Za-z_][A-Za-z0-9_]*|(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
)

_DEFAULT_TIMEOUT_MS = 5000

# Canonical unit ids from src/mathlang/units.rs plus qalc-specific aliases.
_CANONICAL_UNITS = {
    "m", "kg", "g", "s", "A", "K", "mol", "cd", "Hz", "N", "Pa", "J", "W",
    "C", "V", "F", "ohm", "S", "Wb", "T", "H", "lm", "lx", "Bq", "Gy", "Sv",
    "kat", "rad", "sr", "deg", "degC", "degF", "min", "h", "day", "L", "t",
    "ft", "in", "yd", "mi", "lb", "eV", "angstrom", "barn", "u", "au", "ly",
    "pc", "bar", "atm", "torr", "mmHg", "cal", "erg", "dyn", "G", "Mx", "Oe",
    "arcmin", "arcsec", "rpm", "mph", "Wh",
}

_PREFIXABLE_UNITS = {
    "m", "g", "s", "A", "K", "mol", "cd", "Hz", "N", "Pa", "J", "W", "C",
    "V", "F", "ohm", "S", "Wb", "T", "H", "lm", "lx", "Bq", "Gy", "Sv", "kat",
    "rad", "sr", "L", "t", "eV", "bar", "cal", "Wh",
}

_UNIT_PREFIX_SYMBOLS = {
    "y", "z", "a", "f", "p", "n", "u", "m", "c", "d", "da", "h", "k",
    "M", "G", "T", "P", "E", "Z", "Y",
}

_SPECIAL_UNIT_TOKENS = {"celsius", "fahrenheit", "gauss"}

ALLOWED_UNIT_TOKENS = (
    _CANONICAL_UNITS
    | _SPECIAL_UNIT_TOKENS
    | {
        prefix + unit
        for prefix in _UNIT_PREFIX_SYMBOLS
        for unit in _PREFIXABLE_UNITS
    }
)

# Lowered Qalculate! function targets (lowercase matching also accepts uppercase
# spellings in the token guard).
ALLOWED_FUNCTIONS = {
    "sin", "cos", "tan", "cot", "sec", "csc",
    "asin", "acos", "atan", "sinh", "cosh", "tanh",
    "asinh", "acosh", "atanh",
    "ln", "exp", "sqrt", "abs", "round", "floor", "ceil", "sgn",
    "gcd", "lcm", "mod", "gamma", "erf",
    "conj", "re", "im", "arg",
    "comb", "perm", "factorial",
    "solve", "diff", "integrate", "sum", "product",
}

# Curated Qalculate! constant names shared with lowering and catalog metadata.
ALLOWED_CONSTANTS = {
    "pi", "e", "i", "golden", "catalan", "infinity",
    "c", "Planck", "hbar", "G", "g_0", "e_charge", "eV", "gas_constant",
    "alpha", "avogadro", "k_B", "sigma", "Rydberg", "m_e", "m_p", "m_n",
    "u", "epsilon_0", "mu_0",
}

_SYMBOLIC_TOKENS = {"x", "y", "z", "n"}
_KEYWORD_TOKENS = {"to", "base"}

_QALC_OPTIONS = [
    "autocalc false",
    "decimal comma off",
    "ignore locale",
    "unicode off",
    "color off",
    "vertical space off",
    "spacious off",
    "short multiplication off",
    "multiplication sign 0",
    "division sign 0",
    "unicode exponents off",
    "fractions exact",
    "autoconversion none",
    "save definitions no",
    "save mode no",
]

_ASSIGNMENT_HISTORY = []
_WORK_ENV = None
_WORK_DIR = None
_ACTIVE_PROC = None
_SHUTDOWN = threading.Event()


class _QalculateFailure(Exception):
    def __init__(self, kind, message):
        super().__init__(message)
        self.kind = kind
        self.message = message


class _ShutdownRequested(BaseException):
    """Raised inside an active evaluation when worker stdin reaches EOF."""


def _set_pdeathsig():
    if not sys.platform.startswith("linux"):
        return
    try:
        libc = ctypes.CDLL(None, use_errno=True)
        PR_SET_PDEATHSIG = 1
        libc.prctl(PR_SET_PDEATHSIG, signal.SIGKILL, 0, 0, 0)
    except Exception:
        pass


def _child_preexec():
    _set_pdeathsig()


def _qalculate_executable():
    configured = os.environ.get(QALC_PATH_ENV, "").strip()
    return configured or "qalc"


def _timeout_ms():
    raw = os.environ.get(QALC_TIMEOUT_ENV, "").strip()
    if raw:
        try:
            value = int(raw)
            if value > 0:
                return value
        except ValueError:
            pass
    return _DEFAULT_TIMEOUT_MS


def _detect_qalculate_version(executable):
    version = os.environ.get(QALC_VERSION_ENV, "").strip()
    if version:
        if version.startswith("Qalculate!"):
            return version
        return "Qalculate! %s" % version
    try:
        output = subprocess.run(
            [executable, "--version"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            timeout=15,
        ).stdout
    except Exception:
        return "Qalculate!"
    for line in (output or "").splitlines():
        text = line.strip()
        if text.startswith("Qalculate!"):
            text = text[len("Qalculate!") :].strip()
        token = text.split()[0] if text.split() else ""
        if token and token[0].isdigit():
            return "Qalculate! %s" % token
    return "Qalculate!"


def _setup_worker_dirs():
    global _WORK_DIR, _WORK_ENV
    _WORK_DIR = tempfile.mkdtemp(prefix="localcas-qalculate-")
    home = os.path.join(_WORK_DIR, "home")
    config = os.path.join(_WORK_DIR, "config")
    data = os.path.join(_WORK_DIR, "data")
    state = os.path.join(_WORK_DIR, "state")
    cache = os.path.join(_WORK_DIR, "cache")
    for path in (home, config, data, state, cache):
        os.makedirs(path, exist_ok=True)
    env = os.environ.copy()
    env.update(
        {
            "HOME": home,
            "XDG_CONFIG_HOME": config,
            "XDG_DATA_HOME": data,
            "XDG_STATE_HOME": state,
            "XDG_CACHE_HOME": cache,
            "LC_ALL": "C",
            "LANG": "C",
        }
    )
    _WORK_ENV = env
    atexit.register(_cleanup_worker_dirs)


def _cleanup_worker_dirs():
    global _WORK_DIR
    _kill_active_proc()
    work_dir = _WORK_DIR
    _WORK_DIR = None
    if work_dir:
        shutil.rmtree(work_dir, ignore_errors=True)


def _kill_active_proc():
    global _ACTIVE_PROC
    proc = _ACTIVE_PROC
    _ACTIVE_PROC = None
    if proc is None:
        return
    try:
        if proc.poll() is None:
            proc.kill()
        proc.wait(timeout=1.0)
    except Exception:
        pass


def _base_result(request_id):
    return {
        "type": "result",
        "id": request_id,
        "ok": False,
        "latex": None,
        "text": None,
        "stdout": "",
        "stderr": "",
        "image_path": None,
        "error": None,
    }


def _error_result(request_id, kind, message):
    response = _base_result(request_id)
    response["stderr"] = message
    response["error"] = {"kind": kind, "message": message}
    return response


def _unsupported_message(feature):
    return (
        "unsupported by Qalculate! backend: %s; select SageMath in Settings for %s."
        % (feature, feature)
    )


def _constants_response(request_id):
    return {
        "type": "constants",
        "id": request_id,
        "ok": True,
        "available": False,
        "codata": None,
        "entries": [],
        "error": {
            "kind": "StaticCatalog",
            "message": _CONSTANTS_MESSAGE,
        },
    }


def _validate_syntax(code):
    stripped = code.strip()
    if not stripped:
        raise _QalculateFailure(
            "QalculateError", "Qalculate! requires a non-empty expression"
        )
    if re.search(r"[+\-*/^]\s*$", stripped) or re.search(r"\bto\s*$", stripped):
        raise _QalculateFailure(
            "QalculateError",
            "Qalculate! syntax error: expression ends with an operator",
        )
    if stripped.count("(") != stripped.count(")") or stripped.count(
        "["
    ) != stripped.count("]"):
        raise _QalculateFailure(
            "QalculateError", "Qalculate! syntax error: unbalanced parentheses or brackets"
        )
    if re.search(r"[A-Za-z_][A-Za-z0-9_]*\s*\(\s*\)", stripped):
        raise _QalculateFailure(
            "QalculateError",
            "Qalculate! syntax error: function call is missing arguments",
        )


def _validate_tokens(code, assigned_names):
    for match in _TOKEN_SCAN_RE.finditer(code):
        token = match.group(0)
        if token[0].isdigit() or token[0] == ".":
            continue
        if token in assigned_names:
            continue
        if token.lower() in ALLOWED_FUNCTIONS:
            continue
        if token in ALLOWED_CONSTANTS:
            continue
        if token in ALLOWED_UNIT_TOKENS:
            continue
        if token in _SYMBOLIC_TOKENS:
            continue
        if token in _KEYWORD_TOKENS:
            continue
        raise _QalculateFailure(
            "QalculateError",
            "unknown identifier `%s` for Qalculate!; assign it first, use x/y/z/n, or use a supported function, unit, or curated constant"
            % (token,),
        )


def _prelude_text(assignments):
    return "".join("%s := %s\n" % (name, code) for name, code in assignments)


def _run_qalc(expression, latex, prelude, timeout_ms):
    global _ACTIVE_PROC
    exe = _qalculate_executable()
    prelude_fd, prelude_path = tempfile.mkstemp(
        prefix="prelude-", suffix=".qalc", dir=_WORK_DIR, text=True
    )
    try:
        with os.fdopen(prelude_fd, "w") as handle:
            handle.write(_prelude_text(prelude))
        args = [exe, "-t"]
        if latex:
            args.append("-latex")
        args.extend(["-m", str(timeout_ms)])
        for option in _QALC_OPTIONS:
            args.extend(["-s", option])
        args.extend(["-f", prelude_path, "--", expression])
        env = _WORK_ENV if _WORK_ENV is not None else os.environ.copy()
        try:
            proc = subprocess.Popen(
                args,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                env=env,
                preexec_fn=_child_preexec,
            )
        except Exception as exc:
            raise _QalculateFailure(
                "QalculateError",
                "failed to start Qalculate! executable `%s`: %s" % (exe, exc),
            )
        _ACTIVE_PROC = proc
        try:
            deadline = time.monotonic() + (timeout_ms / 1000.0) + 1.0
            while True:
                if _SHUTDOWN.is_set():
                    proc.kill()
                    try:
                        proc.communicate(timeout=1.0)
                    except Exception:
                        pass
                    raise _ShutdownRequested()
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    proc.kill()
                    try:
                        proc.communicate(timeout=1.0)
                    except Exception:
                        pass
                    raise _QalculateFailure(
                        "Timeout",
                        "Qalculate! evaluation timed out after %d ms (aborted)"
                        % (timeout_ms,),
                    )
                try:
                    stdout, stderr = proc.communicate(timeout=min(0.02, remaining))
                    return proc.returncode, stdout, stderr
                except subprocess.TimeoutExpired:
                    continue
        finally:
            _ACTIVE_PROC = None
            try:
                if proc.poll() is None:
                    proc.kill()
            except Exception:
                pass
    finally:
        try:
            os.unlink(prelude_path)
        except OSError:
            pass


def _normalize_text(value):
    if value is None:
        return value
    text = value.strip()
    text = text.replace("\u00b0C", "degC").replace("\u00b0F", "degF")
    text = re.sub(r"(?<![A-Za-z])oC(?![A-Za-z])", "degC", text)
    text = re.sub(r"(?<![A-Za-z])oF(?![A-Za-z])", "degF", text)
    # Render qalc's raw E notation (for example 1.267650600E30) as readable
    # scientific text while leaving exact fractions and identifiers untouched.
    text = re.sub(
        r"(?<![A-Za-z0-9_.])([+-]?(?:\d+(?:\.\d*)?|\.\d+))[eE]([+-]?\d+)(?![A-Za-z0-9_])",
        lambda match: "%s \u00d7 10^%d" % (match.group(1), int(match.group(2))),
        text,
    )
    return text


def _compact_expression(value):
    return re.sub(r"\s+", "", value)


def _looks_like_echoed_unsupported(code, output):
    compact_input = _compact_expression(code)
    compact_output = _compact_expression(output)
    if compact_input != compact_output:
        return False
    return bool(
        re.search(
            r"(?i)\b(solve|diff|integrate|sum|product)\s*\(",
            code,
        )
    )


def _validate_text_output(code, output, returncode, stderr, timeout_ms):
    text = _normalize_text(output)
    raw_stderr = (stderr or "").strip()
    lower = text.lower()
    if "aborted" in lower or "aborted" in raw_stderr.lower():
        raise _QalculateFailure(
            "Timeout",
            "Qalculate! evaluation timed out after %d ms (aborted)" % (timeout_ms,),
        )
    if returncode != 0:
        detail = text or raw_stderr or ("exit status %d" % (returncode,))
        raise _QalculateFailure(
            "QalculateError",
            "Qalculate! could not evaluate input: %s" % (detail,),
        )
    if not text:
        raise _QalculateFailure(
            "QalculateError", "Qalculate! returned an empty result"
        )
    lines = [line for line in text.splitlines() if line.strip()]
    if len(lines) > 1:
        raise _QalculateFailure(
            "QalculateError",
            "Qalculate! returned unexpected multiline output: %s"
            % (" | ".join(lines),),
        )
    if "undefined" in lower:
        raise _QalculateFailure(
            "QalculateError", "Qalculate! result is undefined: %s" % (text,)
        )
    if re.search(r"/\s*0(?![0-9.])", text) or re.search(
        r"\(\s*0\s*/\s*0\s*\)", text
    ):
        raise _QalculateFailure(
            "QalculateError", "Qalculate! division by zero: %s" % (text,)
        )
    if re.search(r"[A-Za-z_][A-Za-z0-9_]*\s*\(\s*\)", text):
        raise _QalculateFailure(
            "QalculateError",
            "Qalculate! could not parse a function call: %s" % (text,),
        )
    if _looks_like_echoed_unsupported(code, text):
        raise _QalculateFailure(
            "QalculateError",
            "Qalculate! could not evaluate the expression: %s" % (text,),
        )
    return text


def _read_brace_group(text, start):
    if start >= len(text) or text[start] != "{":
        return None, start
    depth = 0
    index = start
    while index < len(text):
        ch = text[index]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return text[start + 1 : index], index + 1
        index += 1
    return None, start


def _skip_optional_brackets(text, start):
    if start < len(text) and text[start] == "[":
        depth = 0
        index = start
        while index < len(text):
            ch = text[index]
            if ch == "[":
                depth += 1
            elif ch == "]":
                depth -= 1
                if depth == 0:
                    return index + 1
            index += 1
    return start


def _normalize_siunitx_number(raw):
    trimmed = raw.strip()
    match = re.match(
        r"^([+-]?(?:\d+(?:\.\d*)?|\.\d+))[eE]([+-]?\d+)$", trimmed
    )
    if match:
        return "%s \\times 10^{%s}" % (
            match.group(1),
            int(match.group(2)),
        )
    return trimmed


def _normalize_siunitx_fragment(text):
    for _ in range(8):
        index = text.find("\\qty")
        if index == -1:
            break
        cursor = index + len("\\qty")
        cursor = _skip_optional_brackets(text, cursor)
        value, cursor = _read_brace_group(text, cursor)
        unit, cursor = _read_brace_group(text, cursor)
        if value is None or unit is None:
            break
        replacement = "%s\\ \\mathrm{%s}" % (value, unit)
        text = text[:index] + replacement + text[cursor:]
    for _ in range(8):
        match = re.search(r"\\num\s*\{", text)
        if not match:
            break
        value, end = _read_brace_group(text, match.end() - 1)
        if value is None:
            break
        text = (
            text[: match.start()]
            + _normalize_siunitx_number(value)
            + text[end:]
        )
    for _ in range(8):
        match = re.search(r"\\ang\s*\{", text)
        if not match:
            break
        value, end = _read_brace_group(text, match.end() - 1)
        if value is None:
            break
        text = (
            text[: match.start()]
            + value
            + "^{\\circ}"
            + text[end:]
        )
    return text


_LATEX_SAFE_MACROS = {
    "frac", "dfrac", "tfrac", "sqrt", "times", "cdot", "div", "pm", "mp",
    "le", "leq", "ge", "geq", "ne", "neq", "approx", "equiv", "sim",
    "propto", "to", "rightarrow", "leftarrow", "Rightarrow", "Leftarrow",
    "leftrightarrow", "mapsto", "infty", "partial", "nabla", "int", "sum",
    "prod", "lim", "log", "ln", "sin", "cos", "tan", "cot", "sec", "csc",
    "asin", "acos", "atan", "sinh", "cosh", "tanh", "exp", "abs", "mod",
    "gcd", "lcm", "det", "degree", "circ", "prime", "ldots", "dots", "quad",
    "qquad", "left", "right", "overline", "underline", "hat", "vec", "bar",
    "mathrm", "mathbf", "mathit", "mathsf", "mathbb", "text", "operatorname",
    "begin", "end", "bmatrix", "pmatrix", "matrix", "array", "binom", "choose",
    "pi", "alpha", "beta", "gamma", "delta", "epsilon", "varepsilon", "zeta",
    "eta", "theta", "vartheta", "iota", "kappa", "lambda", "mu", "nu", "xi",
    "omicron", "rho", "varrho", "sigma", "varsigma", "tau", "upsilon", "phi",
    "varphi", "chi", "psi", "omega", "Gamma", "Delta", "Theta", "Lambda", "Xi",
    "Pi", "Sigma", "Upsilon", "Phi", "Psi", "Omega",
}


def _has_unsupported_latex_macros(text):
    for match in re.finditer(r"\\([A-Za-z]+)", text):
        if match.group(1) not in _LATEX_SAFE_MACROS:
            return True
    return False


def _normalize_latex(value):
    if not value:
        return None
    text = value.strip()
    while text.startswith("$") and text.endswith("$") and len(text) >= 2:
        text = text[1:-1].strip()
    text = re.sub(r"^(?:\\displaystyle\s*)+", "", text).strip()
    text = _normalize_siunitx_fragment(text)
    replacements = [
        ("\\per", "/"),
        ("\\squared", "^2"),
        ("\\cubed", "^3"),
        ("\\degreeCelsius", "\\mathrm{degC}"),
        ("\\degreeFahrenheit", "\\mathrm{degF}"),
        ("\\celsius", "\\mathrm{degC}"),
        ("\\fahrenheit", "\\mathrm{degF}"),
        ("\\ohm", "\\Omega"),
        ("\\micro", "\\mu"),
        ("\\kilo", "k"),
        ("\\milli", "m"),
        ("\\centi", "c"),
        ("\\mega", "M"),
        ("\\giga", "G"),
        ("\u00b0C", "\\mathrm{degC}"),
        ("\u00b0F", "\\mathrm{degF}"),
    ]
    for needle, replacement in replacements:
        text = text.replace(needle, replacement)
    text = re.sub(r"/\s+", "/", text)
    text = re.sub(r"(?<![A-Za-z])oC(?![A-Za-z])", "degC", text)
    text = re.sub(r"(?<![A-Za-z])oF(?![A-Za-z])", "degF", text)
    text = text.strip()
    if not text:
        return None
    for forbidden in (
        "\\qty", "\\num", "\\si{", "\\unit{", "\\siunitx", "\\per",
        "\\squared", "\\cubed", "\\degreeCelsius", "\\degreeFahrenheit",
        "\\celsius", "\\fahrenheit",
    ):
        if forbidden in text:
            return None
    if _has_unsupported_latex_macros(text):
        return None
    return text


def _evaluate_qalc(code, kind, name, request_id):
    timeout_ms = _timeout_ms()
    assigned_names = {entry_name for entry_name, _ in _ASSIGNMENT_HISTORY}
    _validate_syntax(code)
    _validate_tokens(code, assigned_names)
    if kind == "assignment":
        expression = "%s := %s" % (name, code)
    else:
        expression = code

    prelude = list(_ASSIGNMENT_HISTORY)
    returncode, stdout, stderr = _run_qalc(
        expression, False, prelude, timeout_ms
    )
    text = _validate_text_output(code, stdout, returncode, stderr, timeout_ms)

    latex = None
    try:
        latex_code, latex_out, latex_err = _run_qalc(
            expression, True, prelude, timeout_ms
        )
        if latex_code == 0:
            latex = _normalize_latex(latex_out)
    except _QalculateFailure:
        latex = None

    response = _base_result(request_id)
    response["ok"] = True
    response["text"] = text
    response["latex"] = latex
    response["stderr"] = (stderr or "").strip()
    if kind == "assignment":
        _ASSIGNMENT_HISTORY.append((name, code))
    return response


def _handle_evaluation(request):
    raw_id = request.get("id")
    request_id = raw_id if isinstance(raw_id, int) and not isinstance(raw_id, bool) else 0
    kind = request.get("kind")
    code = request.get("code")
    name = request.get("name")
    replay_raw = request.get("replay", False)
    if not isinstance(replay_raw, bool):
        return _error_result(
            request_id, "ValueError", "request replay flag must be a boolean"
        )
    replay = replay_raw

    if replay and kind not in ("expression", "assignment"):
        return _error_result(
            request_id,
            "UnsupportedCapability",
            _unsupported_message("unknown constructs"),
        )
    if kind in ("plot", "raw"):
        feature = "plots" if kind == "plot" else "raw backend code"
        return _error_result(
            request_id,
            "UnsupportedCapability",
            _unsupported_message(feature),
        )
    if kind not in ("expression", "assignment"):
        return _error_result(
            request_id,
            "UnsupportedCapability",
            _unsupported_message("unknown constructs"),
        )

    if not isinstance(code, str) or not code.strip():
        return _error_result(
            request_id,
            "ValueError",
            "eval request requires non-empty string 'code'",
        )
    if "\n" in code or "\r" in code:
        return _error_result(
            request_id,
            "ValueError",
            "Qalculate! code must be a single line",
        )
    if "#" in code:
        return _error_result(
            request_id,
            "ValueError",
            "Qalculate! code must not contain '#' tokens",
        )
    if kind == "assignment":
        if not isinstance(name, str) or not _IDENTIFIER_RE.match(name):
            return _error_result(
                request_id,
                "ValueError",
                "invalid assignment name `%s`" % (name,),
            )
        try:
            return _evaluate_qalc(code, kind, name, request_id)
        except _QalculateFailure as exc:
            return _error_result(request_id, exc.kind, exc.message)
        except Exception as exc:
            return _error_result(request_id, type(exc).__name__, str(exc))

    try:
        return _evaluate_qalc(code, kind, None, request_id)
    except _QalculateFailure as exc:
        return _error_result(request_id, exc.kind, exc.message)
    except Exception as exc:
        return _error_result(request_id, type(exc).__name__, str(exc))


def _write_response(response):
    _PROTO_OUT.write(json.dumps(response) + "\n")
    _PROTO_OUT.flush()


def _handle_signal(signum, _frame):
    _SHUTDOWN.set()
    _cleanup_worker_dirs()
    os._exit(0)


def _stdin_reader(lines):
    try:
        while True:
            line = sys.stdin.readline()
            if not line:
                break
            lines.put(line)
    except Exception:
        pass
    finally:
        _SHUTDOWN.set()
        lines.put(None)


def main():
    _set_pdeathsig()
    _setup_worker_dirs()
    try:
        signal.signal(signal.SIGTERM, _handle_signal)
    except Exception:
        pass
    executable = _qalculate_executable()
    version = _detect_qalculate_version(executable)
    requests = queue.Queue()
    threading.Thread(
        target=_stdin_reader,
        args=(requests,),
        name="localcas-qalculate-stdin",
        daemon=True,
    ).start()
    try:
        while True:
            line = requests.get()
            if line is None:
                break
            line = line.strip()
            if not line:
                continue
            request_id = 0
            try:
                request = json.loads(line)
                if not isinstance(request, dict):
                    raise ValueError("request must be a JSON object")
                raw_id = request.get("id")
                if isinstance(raw_id, int) and not isinstance(raw_id, bool):
                    request_id = raw_id
                request_type = request.get("type")
                if request_type == "ping":
                    _write_response(
                        {
                            "type": "pong",
                            "id": request_id,
                            "sage_version": version,
                        }
                    )
                elif request_type == "eval":
                    response = _handle_evaluation(request)
                    response["id"] = request_id
                    _write_response(response)
                elif request_type == "constants":
                    _write_response(_constants_response(request_id))
                else:
                    raise ValueError("unknown request type: %r" % (request_type,))
            except _ShutdownRequested:
                raise
            except (BrokenPipeError, KeyboardInterrupt):
                raise
            except BaseException as exc:
                _write_response(
                    _error_result(request_id, type(exc).__name__, str(exc))
                )
    except (_ShutdownRequested, BrokenPipeError, KeyboardInterrupt):
        pass
    finally:
        _SHUTDOWN.set()
        _cleanup_worker_dirs()
    return 0


if __name__ == "__main__":
    sys.exit(main())
