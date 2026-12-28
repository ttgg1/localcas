"""Long-lived localcas PARI/GP proxy worker.

Reads JSON line requests from stdin and writes JSON line responses to the saved
original stdout. A single persistent ``gp -f -q`` child process owns the session
namespace. Because GP does not speak the localcas protocol, evaluations are
framed with unique marker lines and guarded inside GP with ``iferr`` so errors
become structured results without killing the session. A reader thread and wall
clock deadline provide timeouts; on timeout or unexpected child exit the proxy
kills ``gp``, starts a fresh child, replays successful assignments, and returns
a structured error while staying alive.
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

GP_PATH_ENV = "LOCALCAS_GP_PATH"
GP_VERSION_ENV = "LOCALCAS_GP_VERSION"
GP_TIMEOUT_ENV = "LOCALCAS_GP_TIMEOUT_MS"

_DEFAULT_TIMEOUT_MS = 5000
_MAX_CODE_LENGTH = 4096
_MARKER_PREFIX = "@@LC|"

_CONSTANTS_UNAVAILABLE_MESSAGE = "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants."

_IDENTIFIER_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\Z")
_TOKEN_SCAN_RE = re.compile(
    r"[A-Za-z_][A-Za-z0-9_]*|(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
)

_ALLOWED_CODE_CHARS = set(
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_"
    " +-*/^!=()[],;."
)

ALLOWED_FUNCTIONS = {
    "Mod",
    "abs",
    "acos",
    "acosh",
    "arg",
    "asin",
    "asinh",
    "atan",
    "atanh",
    "binomial",
    "ceil",
    "charpoly",
    "conj",
    "cos",
    "cosh",
    "eulerphi",
    "exp",
    "factor",
    "floor",
    "gamma",
    "gcd",
    "imag",
    "isprime",
    "lcm",
    "lift",
    "log",
    "matdet",
    "matrank",
    "mattranspose",
    "moebius",
    "nextprime",
    "numdiv",
    "polcoeff",
    "poldegree",
    "pollead",
    "polresultant",
    "polroots",
    "precprime",
    "prime",
    "primepi",
    "prod",
    "real",
    "round",
    "sign",
    "simplify",
    "sin",
    "sinh",
    "sqrt",
    "subst",
    "tan",
    "tanh",
    "trace",
    "valuation",
}

ALLOWED_CONSTANTS = {"Pi", "I", "oo"}

_NAMED_SAGE_CONSTANTS = {
    "golden_ratio",
    "euler_gamma",
    "catalan",
    "log2",
    "khinchin",
    "glaisher",
    "twinprime",
    "mertens",
}

_GP_RESERVED_KEYWORDS = {
    "alias",
    "alarm",
    "allocatemem",
    "break",
    "breakpoint",
    "catch",
    "component",
    "const",
    "default",
    "error",
    "eval",
    "evalstr",
    "extern",
    "fileopen",
    "for",
    "forcomposite",
    "fordiv",
    "forell",
    "forfactored",
    "forinv",
    "forpart",
    "forprime",
    "forqfvec",
    "forstep",
    "forsubgroup",
    "forsquarefree",
    "forvec",
    "getenv",
    "gettime",
    "gp_read_str",
    "if",
    "iferr",
    "install",
    "kill",
    "my",
    "next",
    "print",
    "quit",
    "read",
    "readstr",
    "readvec",
    "return",
    "self",
    "setbinop",
    "setdebug",
    "setdump",
    "setrand",
    "Str",
    "system",
    "timer",
    "trap",
    "uninstall",
    "until",
    "while",
    "write",
    "write1",
    "writebin",
    "writeexport",
    "writefile",
    "writetex",
}

_GP_FUNCTION_NAMES = {
    "abs",
    "acos",
    "acosh",
    "arg",
    "arrangements",
    "asin",
    "asinh",
    "atan",
    "atanh",
    "approx",
    "binom",
    "boltzmann",
    "binomial",
    "bose_einstein",
    "charpoly",
    "choose",
    "conj",
    "conjugate",
    "cos",
    "cosh",
    "cot",
    "cross",
    "csc",
    "curl",
    "det",
    "diff",
    "div",
    "eigenvalues",
    "eigenvectors",
    "erf",
    "eulerphi",
    "exp",
    "expand",
    "factor",
    "factorial",
    "Factorial",
    "falling_factorial",
    "fermi_dirac",
    "find_root",
    "floor",
    "fourier",
    "gamma",
    "gaussian",
    "gcd",
    "grad",
    "im",
    "imag_part",
    "integrate",
    "inverse",
    "inverse_fourier",
    "inverse_laplace",
    "isprime",
    "laplacian",
    "laplace",
    "lcm",
    "limit",
    "ln",
    "log",
    "matdet",
    "matrank",
    "maxwell_boltzmann",
    "mean",
    "mod",
    "moebius",
    "multinomial",
    "nextprime",
    "nint",
    "norm",
    "normal",
    "nsolve",
    "numdiv",
    "ode",
    "partition",
    "perm",
    "physical_constant",
    "physical_constants",
    "pde",
    "plot",
    "polar",
    "polcoeff",
    "poldegree",
    "pollead",
    "polresultant",
    "polroots",
    "precprime",
    "prime",
    "primepi",
    "prod",
    "product",
    "rank",
    "re",
    "real",
    "real_part",
    "rect",
    "rising_factorial",
    "round",
    "rref",
    "sgn",
    "sign",
    "simplify",
    "sin",
    "sinh",
    "solve",
    "sqrt",
    "stddev",
    "steps",
    "subst",
    "sum",
    "tan",
    "tanh",
    "taylor",
    "trace",
    "transpose",
    "unit",
    "valuation",
    "variance",
    "vector",
}

_ASSIGNMENT_RESERVED = (
    _NAMED_SAGE_CONSTANTS
    | {
        "const",
        "pi",
        "e",
        "i",
        "I",
        "inf",
        "infinity",
        "oo",
        "Pi",
        "Euler",
        "Catalan",
    }
)

_DANGEROUS_IDENTIFIERS = _GP_RESERVED_KEYWORDS | {
    "Str",
    "system",
    "extern",
    "install",
    "default",
    "read",
    "write",
    "fileopen",
    "getenv",
    "alarm",
    "trap",
    "kill",
    "break",
    "return",
    "quit",
    "error",
    "eval",
    "evalstr",
    "print",
    "printf",
    "print1",
    "printp",
    "printtex",
    "write1",
    "fileopen",
    "readstr",
    "readvec",
    "iferr",
    "if",
    "for",
    "while",
    "until",
    "catch",
    "my",
}

_MARKER_TAIL_RE = re.compile(r"[A-Za-z0-9_]+\Z")
_DECIMAL_RE = re.compile(
    r"(?<![A-Za-z0-9_.])(\d+\.\d*|\.\d+)(?:\s*[eE]\s*([+-]?\d+))?(?![A-Za-z0-9_])"
)
_TINY_IMAG_RE = re.compile(
    r"(?:\s*[+-]\s*)?(?:0(?:\.0*)?(?:[eE][+-]?\d+)?)\s*\*\s*I(?![A-Za-z0-9_])"
)
_MOD_OUTPUT_RE = re.compile(r"Mod\(([^(),]+),\s*([^()]+)\)")

_WORK_DIR = None
_WORK_ENV = None
_SHUTDOWN = threading.Event()
_EVAL_ACTIVE = False


class _ShutdownRequested(BaseException):
    """Raised inside an active evaluation when worker stdin reaches EOF."""


class _PariGpFailure(Exception):
    def __init__(self, kind, message):
        super().__init__(message)
        self.kind = kind
        self.message = message


class _GpTimeout(Exception):
    pass


class _GpDied(Exception):
    pass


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


def _pari_gp_executable():
    configured = os.environ.get(GP_PATH_ENV, "").strip()
    return configured or "gp"


def _timeout_ms():
    raw = os.environ.get(GP_TIMEOUT_ENV, "").strip()
    if raw:
        try:
            value = int(raw)
            if value > 0:
                return value
        except ValueError:
            pass
    return _DEFAULT_TIMEOUT_MS


def _detect_pari_gp_version(executable):
    version = os.environ.get(GP_VERSION_ENV, "").strip()
    if version:
        if version.startswith("PARI/GP"):
            return version
        return "PARI/GP %s" % version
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
        return "PARI/GP"
    match = re.search(
        r"GP/PARI CALCULATOR Version\s+([0-9][^\s]*)", output or ""
    )
    if match:
        return "PARI/GP %s" % match.group(1)
    return "PARI/GP"


def _setup_worker_env():
    global _WORK_DIR, _WORK_ENV
    _WORK_DIR = tempfile.mkdtemp(prefix="localcas-pari-gp-")
    home = os.path.join(_WORK_DIR, "home")
    os.makedirs(home, exist_ok=True)
    env = os.environ.copy()
    env.update(
        {
            "HOME": home,
            "LC_ALL": "C",
            "LANG": "C",
        }
    )
    _WORK_ENV = env
    atexit.register(_cleanup_worker_env)


def _cleanup_worker_env():
    global _WORK_DIR
    work_dir = _WORK_DIR
    _WORK_DIR = None
    if work_dir:
        shutil.rmtree(work_dir, ignore_errors=True)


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
        "unsupported by PARI/GP backend: %s; select SageMath in Settings for %s."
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
            "kind": "UnsupportedCapability",
            "message": _CONSTANTS_UNAVAILABLE_MESSAGE,
        },
    }


def _is_reserved_identifier(name):
    return (
        name in _DANGEROUS_IDENTIFIERS
        or name in _GP_FUNCTION_NAMES
        or name in _GP_RESERVED_KEYWORDS
        or name in {"Pi", "Euler", "Catalan", "oo"}
        or name.startswith("lc_")
        or name.startswith("__")
        or name.startswith("print")
        or name.startswith("write")
    )


def _validate_assignment_name(name):
    if (
        not isinstance(name, str)
        or not _IDENTIFIER_RE.fullmatch(name)
        or any(ord(ch) < 32 or ord(ch) == 127 for ch in name)
    ):
        raise _PariGpFailure(
            "ValueError", "invalid assignment name %r" % (name,)
        )
    if (
        name in _ASSIGNMENT_RESERVED
        or _is_reserved_identifier(name)
        or name in ALLOWED_CONSTANTS
        or name in ALLOWED_FUNCTIONS
    ):
        raise _PariGpFailure(
            "ValueError",
            "unsupported by PARI/GP backend: reserved assignment name `%s`; choose another name or select SageMath in Settings."
            % (name,),
        )
    return name


def _validate_tokens(code):
    for match in _TOKEN_SCAN_RE.finditer(code):
        token = match.group(0)
        if token[0].isdigit() or token[0] == ".":
            continue
        rest = code[match.end() :]
        stripped = rest.lstrip()
        is_call = stripped.startswith("(")
        if is_call:
            if token in _DANGEROUS_IDENTIFIERS:
                raise _PariGpFailure(
                    "ValueError",
                    "unsupported by PARI/GP backend: dangerous function `%s` cannot be called; select SageMath in Settings for this operation."
                    % (token,),
                )
            if token not in ALLOWED_FUNCTIONS:
                raise _PariGpFailure(
                    "ValueError",
                    "unknown function call `%s` for PARI/GP backend" % (token,),
                )
            continue
        if token in ALLOWED_CONSTANTS:
            continue
        if token.startswith("lc_") or token.startswith("__"):
            raise _PariGpFailure(
                "ValueError",
                "unsupported by PARI/GP backend: reserved identifier `%s` cannot be used"
                % (token,),
            )
        if token in ALLOWED_FUNCTIONS or _is_reserved_identifier(token):
            raise _PariGpFailure(
                "ValueError",
                "unsupported by PARI/GP backend: reserved identifier `%s` cannot be used as a variable; choose another name or select SageMath in Settings."
                % (token,),
            )


def _validate_code(code):
    if not isinstance(code, str) or not code.strip():
        raise _PariGpFailure(
            "ValueError", "PARI/GP requires a non-empty expression"
        )
    if "\n" in code or "\r" in code:
        raise _PariGpFailure(
            "ValueError", "PARI/GP code must be a single line"
        )
    if len(code) > _MAX_CODE_LENGTH:
        raise _PariGpFailure(
            "ValueError",
            "PARI/GP code is too long (maximum %d characters)"
            % (_MAX_CODE_LENGTH,),
        )
    paren_depth = 0
    bracket_depth = 0
    for ch in code:
        if ch not in _ALLOWED_CODE_CHARS:
            raise _PariGpFailure(
                "ValueError",
                "PARI/GP code contains unsupported character %r" % (ch,),
            )
        if ch == "(":
            paren_depth += 1
        elif ch == ")":
            paren_depth -= 1
            if paren_depth < 0:
                raise _PariGpFailure(
                    "ValueError", "PARI/GP code has unmatched ')'"
                )
        elif ch == "[":
            bracket_depth += 1
        elif ch == "]":
            bracket_depth -= 1
            if bracket_depth < 0:
                raise _PariGpFailure(
                    "ValueError", "PARI/GP code has unmatched ']'"
                )
        elif ch == ";":
            if bracket_depth == 0:
                raise _PariGpFailure(
                    "ValueError",
                    "PARI/GP code must not contain ';' outside matrix literals",
                )
    if paren_depth != 0:
        raise _PariGpFailure(
            "ValueError", "PARI/GP code has unbalanced parentheses"
        )
    if bracket_depth != 0:
        raise _PariGpFailure(
            "ValueError", "PARI/GP code has unbalanced brackets"
        )
    _validate_tokens(code)


def _clean_gp_stderr(text):
    detail = []
    for raw in (text or "").splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("***"):
            line = line[3:].strip()
        if not line:
            continue
        if line.startswith("at top-level"):
            continue
        if line.startswith("^") or line.startswith("--") or "---" in line:
            continue
        if line.startswith("?"):
            line = line[1:].strip()
        if line.startswith("syntax error") and ": " in line:
            line = line.split(": ", 1)[0].strip()
        if any(
            marker in line
            for marker in ("@@LC|", "lc_val", "iferr(", "print(")
        ):
            continue
        if line:
            detail.append(line)
    return detail


def _strip_error_wrapper(message):
    text = (message or "").strip()
    if "\n" in text:
        text = " ".join(part.strip() for part in text.splitlines() if part.strip())
    match = re.match(r'^error\("(.*)"\)$', text, re.DOTALL)
    if match:
        text = match.group(1).replace('\\"', '"')
    elif text.startswith("error(") and text.endswith(")"):
        text = text[len("error(") : -1]
    text = text.replace("***", "").strip()
    return text


def _format_gp_error(tag, message):
    tag = (tag or "").strip() or "e_MISC"
    message = _strip_error_wrapper(message)
    if not message:
        message = "evaluation failed"
    return "PARI/GP error (%s): %s" % (tag, message)


def _strip_mat_wrappers(text):
    previous = None
    current = text
    while previous != current:
        previous = current
        current = re.sub(r"Mat\((\[[^\]]*\])\)", r"\1", current)
    return current


def _strip_series_terms(text):
    previous = None
    current = text
    while previous != current:
        previous = current
        current = re.sub(r"\s*[+-]\s*O\([^()]*\)", "", current)
        current = re.sub(r"O\([^()]*\)", "", current)
    return current.strip()


def _drop_tiny_imaginary(text):
    return _TINY_IMAG_RE.sub("", text)


def _normalize_mod_output(text):
    previous = None
    current = text
    while previous != current:
        previous = current
        current = _MOD_OUTPUT_RE.sub(
            lambda match: "%s mod %s"
            % (match.group(1).strip(), match.group(2).strip()),
            current,
        )
    return current


def _needs_factor_parens(base):
    stripped = base.strip()
    if stripped.startswith("(") and stripped.endswith(")"):
        return False
    if stripped in ("-1", "0", "1"):
        return False
    has_inner_sign = any(
        ch in "+-" for ch in stripped[1:]
    )
    return has_inner_sign


def _format_factor_term(base, exponent):
    base = base.strip()
    exponent = exponent.strip()
    if base == "0":
        return "0"
    if _needs_factor_parens(base):
        base = "(%s)" % (base,)
    if exponent == "1":
        return base
    return "%s^%s" % (base, exponent)


def _normalize_factor_matrix(text):
    stripped = text.strip()
    if stripped == "0":
        return "0"
    if re.fullmatch(r"matrix\(\s*0\s*,\s*2\s*\)", stripped):
        return "1"
    if not (stripped.startswith("[") and stripped.endswith("]")):
        return None
    inner = stripped[1:-1]
    rows = [row.strip() for row in inner.split(";") if row.strip()]
    if not rows:
        return "1"
    terms = []
    for row in rows:
        cells = [cell.strip() for cell in row.split(",")]
        if len(cells) != 2:
            return None
        base, exponent = cells
        if base == "0":
            return "0"
        terms.append(_format_factor_term(base, exponent))
    if not terms:
        return "1"
    return " * ".join(terms)


def _is_direct_factor_call(code):
    text = code.strip()
    if not text.startswith("factor("):
        return False
    depth = 0
    for index, ch in enumerate(text):
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth < 0:
                return False
            if depth == 0:
                return index == len(text) - 1
    return False


def _format_decimal(match):
    mantissa = match.group(1)
    exponent = match.group(2)
    raw = mantissa + (("E" + exponent) if exponent else "")
    try:
        value = float(raw)
    except ValueError:
        return match.group(0)
    if value == 0:
        return "0"
    text = format(value, ".15g")
    if text.endswith(".0"):
        text = text[:-2]
    return text


def _normalize_numbers(text):
    return _DECIMAL_RE.sub(_format_decimal, text)


def _normalize_text(value, is_factor=False):
    if value is None:
        return value
    text = value.strip()
    if not text:
        return text
    text = _strip_mat_wrappers(text)
    text = _strip_series_terms(text)
    text = _drop_tiny_imaginary(text)
    text = _normalize_mod_output(text)
    if is_factor:
        factor_text = _normalize_factor_matrix(text)
        if factor_text is not None:
            text = factor_text
    text = text.replace("~", "")
    text = _normalize_numbers(text)
    if not text.strip():
        text = "0"
    return text.strip()


class _GpProcess:
    def __init__(self, executable, env, cwd):
        self.executable = executable
        self.env = env
        self.cwd = cwd
        self.proc = None
        self._lines = queue.Queue()
        self._stderr_lines = []
        self._stderr_lock = threading.Lock()

    def start(self):
        self.proc = subprocess.Popen(
            [self.executable, "-f", "-q"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
            env=self.env,
            cwd=self.cwd,
            preexec_fn=_child_preexec,
        )
        threading.Thread(
            target=self._read_stdout,
            args=(self.proc.stdout,),
            name="localcas-pari-gp-stdout",
            daemon=True,
        ).start()
        threading.Thread(
            target=self._read_stderr,
            args=(self.proc.stderr,),
            name="localcas-pari-gp-stderr",
            daemon=True,
        ).start()

    def _read_stdout(self, stream):
        try:
            for line in stream:
                self._lines.put(line.rstrip("\r\n"))
        except Exception:
            pass
        finally:
            self._lines.put(None)

    def _read_stderr(self, stream):
        try:
            for line in stream:
                with self._stderr_lock:
                    self._stderr_lines.append(line.rstrip("\r\n"))
        except Exception:
            pass

    def send(self, line):
        proc = self.proc
        if proc is None or proc.poll() is not None:
            raise _GpDied("PARI/GP process is not running")
        try:
            proc.stdin.write(line + "\n")
            proc.stdin.flush()
        except Exception as exc:
            raise _GpDied("PARI/GP process closed input: %s" % (exc,))

    def read_line(self, timeout):
        try:
            return self._lines.get(timeout=timeout)
        except queue.Empty:
            raise _GpTimeout()

    def clear_stderr(self):
        with self._stderr_lock:
            self._stderr_lines = []

    def stderr_text(self):
        with self._stderr_lock:
            return "\n".join(self._stderr_lines)

    def close(self):
        proc = self.proc
        self.proc = None
        if proc is None:
            return
        try:
            if proc.stdin is not None:
                proc.stdin.close()
        except Exception:
            pass
        try:
            proc.wait(timeout=0.5)
            return
        except Exception:
            pass
        try:
            proc.terminate()
            proc.wait(timeout=0.5)
            return
        except Exception:
            pass
        try:
            proc.kill()
            proc.wait(timeout=0.5)
        except Exception:
            pass


class _GpSession:
    def __init__(self, executable, env):
        self.executable = executable
        self.env = env
        self.process = None
        self.history = []
        self._counter = 0

    def _startup_timeout(self):
        return max(2.0, _timeout_ms() / 1000.0)

    def _wait_for_marker(self, proc, marker, timeout):
        deadline = time.monotonic() + timeout
        while True:
            if _SHUTDOWN.is_set():
                raise _ShutdownRequested()
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise _GpTimeout()
            try:
                line = proc.read_line(min(remaining, 0.05))
            except _GpTimeout:
                continue
            if line is None:
                raise _GpDied("PARI/GP process closed output")
            if line.strip() == marker:
                return

    def _spawn_process(self):
        proc = _GpProcess(self.executable, self.env, _WORK_DIR)
        proc.start()
        try:
            proc.send('print("@@LC|READY|");')
            self._wait_for_marker(proc, "@@LC|READY|", self._startup_timeout())
        except Exception:
            proc.close()
            raise
        return proc

    def _replay_history(self, proc):
        for name, code in self.history:
            self._replay_assignment(proc, name, code)

    def _replay_assignment(self, proc, name, code):
        marker = self._next_marker(0)
        prefix = _MARKER_PREFIX + marker + "|"
        timeout = max(2.0, _timeout_ms() / 1000.0)
        deadline = time.monotonic() + timeout
        proc.clear_stderr()
        try:
            proc.send('print("@@LC|%s|BEGIN");' % (marker,))
            ok_body = (
                "lc_val = (%s); %s = lc_val; print(\"@@LC|%s|OK\")"
                % (code, name, marker)
            )
            err_body = (
                'print("@@LC|%s|ERR"); print(errname(E)); print(Str(E))'
                % (marker,)
            )
            proc.send("iferr(%s, E, %s);" % (ok_body, err_body))
            proc.send('print("@@LC|%s|END");' % (marker,))
        except _GpDied as exc:
            raise _PariGpFailure(
                "ReplayError",
                "PARI/GP process closed while replaying assignment `%s = %s`: %s"
                % (name, code, exc),
            )
        saw_ok = False
        saw_error = False
        saw_end = False
        current_tag = None
        err_lines = []
        while True:
            if _SHUTDOWN.is_set():
                raise _ShutdownRequested()
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise _PariGpFailure(
                    "ReplayError",
                    "PARI/GP replay of assignment `%s = %s` timed out after %d ms"
                    % (name, code, int(timeout * 1000)),
                )
            try:
                line = proc.read_line(min(remaining, 0.05))
            except _GpTimeout:
                continue
            if line is None:
                raise _PariGpFailure(
                    "ReplayError",
                    "PARI/GP process closed output while replaying assignment `%s = %s`"
                    % (name, code),
                )
            line = line.rstrip("\r\n")
            if line.startswith(prefix):
                rest = line[len(prefix) :]
                if rest == "BEGIN":
                    continue
                if rest == "OK":
                    saw_ok = True
                    current_tag = "OK"
                    continue
                if rest == "ERR":
                    saw_error = True
                    current_tag = "ERR"
                    continue
                if rest == "END":
                    saw_end = True
                    break
                continue
            if current_tag == "ERR":
                err_lines.append(line)
        if saw_ok and saw_end and not saw_error:
            return
        if saw_error:
            tag = err_lines[0].strip() if err_lines else "e_MISC"
            message = "\n".join(err_lines[1:]) if len(err_lines) > 1 else ""
            detail = _format_gp_error(tag, message)
            raise _PariGpFailure(
                "ReplayError",
                "PARI/GP failed to replay assignment `%s = %s`: %s"
                % (name, code, detail),
            )
        if saw_end:
            detail = _clean_gp_stderr(proc.stderr_text())
            if detail:
                message = "PARI/GP syntax error: %s" % (" ".join(detail[:2]),)
            else:
                message = "PARI/GP syntax error: gp could not parse the replayed assignment"
            raise _PariGpFailure(
                "ReplayError",
                "PARI/GP failed to replay assignment `%s = %s`: %s"
                % (name, code, message),
            )
        raise _PariGpFailure(
            "ReplayError",
            "PARI/GP failed to replay assignment `%s = %s`: no result"
            % (name, code),
        )

    def start(self):
        self.process = self._spawn_process()

    def _restart_after_failure(self):
        old = self.process
        self.process = None
        if old is not None:
            old.close()
        try:
            proc = self._spawn_process()
            self.process = proc
            if self.history:
                self._replay_history(proc)
            return None
        except _ShutdownRequested:
            raise
        except Exception as exc:
            if self.process is not None:
                self.process.close()
                self.process = None
            if isinstance(exc, _PariGpFailure):
                return "%s: %s" % (exc.kind, exc.message)
            return str(exc)

    def _ensure_process(self):
        if self.process is None:
            err = self._restart_after_failure()
            if err is not None:
                raise _PariGpFailure(
                    "PariGpError",
                    "failed to start PARI/GP process with session replay: %s"
                    % (err,),
                )
        return self.process

    def _next_marker(self, request_id):
        self._counter += 1
        marker = "M%d_%d" % (self._counter, request_id)
        if not _MARKER_TAIL_RE.fullmatch(marker):
            marker = "M%d" % (self._counter,)
        return marker

    def evaluate(self, code, kind, name, request_id):
        proc = self._ensure_process()
        timeout_ms = _timeout_ms()
        marker = self._next_marker(request_id)
        prefix = _MARKER_PREFIX + marker + "|"
        proc.clear_stderr()
        try:
            proc.send('print("@@LC|%s|BEGIN");' % (marker,))
            if kind == "assignment":
                ok_body = (
                    "lc_val = (%s); %s = lc_val; "
                    'print("@@LC|%s|OK"); print(Str(lc_val))'
                    % (code, name, marker)
                )
            else:
                ok_body = (
                    "lc_val = (%s); "
                    'print("@@LC|%s|OK"); print(Str(lc_val))'
                    % (code, marker)
                )
            err_body = (
                'print("@@LC|%s|ERR"); print(errname(E)); print(Str(E))'
                % (marker,)
            )
            proc.send("iferr(%s, E, %s);" % (ok_body, err_body))
            proc.send('print("@@LC|%s|END");' % (marker,))
        except _GpDied as exc:
            restart_err = self._restart_after_failure()
            if restart_err is not None:
                raise _PariGpFailure(
                    "PariGpError",
                    "PARI/GP process exited unexpectedly and failed to restart with session replay: %s"
                    % (restart_err,),
                )
            raise _PariGpFailure(
                "PariGpError",
                "PARI/GP process exited unexpectedly; gp was restarted and session assignments were replayed.",
            )

        deadline = time.monotonic() + timeout_ms / 1000.0
        saw_ok = False
        saw_error = False
        saw_end = False
        current_tag = None
        ok_lines = []
        err_lines = []
        while True:
            if _SHUTDOWN.is_set():
                raise _ShutdownRequested()
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                restart_err = self._restart_after_failure()
                if restart_err is not None:
                    raise _PariGpFailure(
                        "PariGpError",
                        "PARI/GP evaluation timed out after %d ms; gp failed to restart with session replay: %s"
                        % (timeout_ms, restart_err),
                    )
                raise _PariGpFailure(
                    "Timeout",
                    "PARI/GP evaluation timed out after %d ms; gp was restarted and session assignments were replayed."
                    % (timeout_ms,),
                )
            try:
                line = proc.read_line(min(remaining, 0.05))
            except _GpTimeout:
                continue
            if line is None:
                restart_err = self._restart_after_failure()
                if restart_err is not None:
                    raise _PariGpFailure(
                        "PariGpError",
                        "PARI/GP process exited unexpectedly and failed to restart with session replay: %s"
                        % (restart_err,),
                    )
                raise _PariGpFailure(
                    "PariGpError",
                    "PARI/GP process exited unexpectedly; gp was restarted and session assignments were replayed.",
                )
            line = line.rstrip("\r\n")
            if line.startswith(prefix):
                rest = line[len(prefix) :]
                if rest == "BEGIN":
                    continue
                if rest == "OK":
                    saw_ok = True
                    current_tag = "OK"
                    continue
                if rest == "ERR":
                    saw_error = True
                    current_tag = "ERR"
                    continue
                if rest == "END":
                    saw_end = True
                    break
                continue
            if current_tag == "OK":
                ok_lines.append(line)
            elif current_tag == "ERR":
                err_lines.append(line)

        if saw_end and saw_ok and not saw_error:
            raw_value = "\n".join(ok_lines)
            # Normalize direct factor(...) expressions only. Assignments keep
            # the GP matrix text so display and later variable reads match.
            is_factor = kind == "expression" and _is_direct_factor_call(code)
            return _normalize_text(raw_value, is_factor=is_factor)
        if saw_error:
            tag = err_lines[0].strip() if err_lines else "e_MISC"
            message = "\n".join(err_lines[1:]) if len(err_lines) > 1 else ""
            raise _PariGpFailure("PariGpError", _format_gp_error(tag, message))
        if saw_end:
            detail = _clean_gp_stderr(proc.stderr_text())
            if detail:
                text = " ".join(detail[:2])
                raise _PariGpFailure(
                    "SyntaxError", "PARI/GP syntax error: %s" % (text,)
                )
            raise _PariGpFailure(
                "SyntaxError",
                "PARI/GP syntax error: gp could not parse the expression",
            )
        raise _PariGpFailure(
            "PariGpError", "PARI/GP evaluation failed without a result"
        )

    def close(self):
        proc = self.process
        self.process = None
        if proc is not None:
            proc.close()


def _handle_evaluation(session, request):
    raw_id = request.get("id")
    request_id = (
        raw_id if isinstance(raw_id, int) and not isinstance(raw_id, bool) else 0
    )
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
    try:
        _validate_code(code)
        if kind == "assignment":
            _validate_assignment_name(name)
        text = session.evaluate(code, kind, name, request_id)
    except _PariGpFailure as exc:
        return _error_result(request_id, exc.kind, exc.message)
    except Exception as exc:
        return _error_result(request_id, type(exc).__name__, str(exc))
    response = _base_result(request_id)
    response["ok"] = True
    response["text"] = text
    response["latex"] = None
    if kind == "assignment":
        session.history.append((name, code))
    return response


def _write_response(response):
    _PROTO_OUT.write(json.dumps(response) + "\n")
    _PROTO_OUT.flush()


def _handle_signal(_signum, _frame):
    try:
        _cleanup_worker_env()
    finally:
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
        if _EVAL_ACTIVE:
            _SHUTDOWN.set()
        lines.put(None)


def main():
    global _EVAL_ACTIVE
    _set_pdeathsig()
    _setup_worker_env()
    try:
        signal.signal(signal.SIGTERM, _handle_signal)
    except Exception:
        pass
    executable = _pari_gp_executable()
    version = _detect_pari_gp_version(executable)
    session = _GpSession(executable, _WORK_ENV)
    try:
        session.start()
    except Exception as exc:
        sys.stderr.write(
            "failed to start PARI/GP worker process: %s\n" % (exc,)
        )
        sys.stderr.flush()
        session.close()
        _cleanup_worker_env()
        return 1
    requests = queue.Queue()
    threading.Thread(
        target=_stdin_reader,
        args=(requests,),
        name="localcas-pari-gp-stdin",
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
                    _EVAL_ACTIVE = True
                    try:
                        response = _handle_evaluation(session, request)
                    finally:
                        _EVAL_ACTIVE = False
                    response["id"] = request_id
                    _write_response(response)
                elif request_type == "constants":
                    _write_response(_constants_response(request_id))
                else:
                    raise ValueError(
                        "unknown request type: %r" % (request_type,)
                    )
            except (_ShutdownRequested, BrokenPipeError, KeyboardInterrupt):
                raise
            except Exception as exc:
                _write_response(
                    _error_result(request_id, type(exc).__name__, str(exc))
                )
    except (_ShutdownRequested, BrokenPipeError, KeyboardInterrupt):
        pass
    finally:
        _SHUTDOWN.set()
        session.close()
        _cleanup_worker_env()
    return 0


if __name__ == "__main__":
    sys.exit(main())
