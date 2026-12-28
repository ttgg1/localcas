"""Long-lived localcas GNU Octave manifest proxy worker.

Reads JSON line requests from stdin and writes JSON line responses to the saved
original stdout. A single persistent ``octave-cli`` child process (spawned with
quiet, no-init-file-equivalent, no-history, and no-line-editing flags) owns the
session namespace. Evaluations are framed with unique marker lines and guarded
inside Octave with ``try``/``catch`` so runtime and syntax errors become
structured results without killing the session. Result values are transported
through a ``mat2str``-then-``jsonencode`` envelope, which preserves matrices,
vectors, complex values, Inf, and NaN without relying on ``jsonencode`` for
Octave numeric values. A wall-clock deadline and reader thread bound evaluation
time; on timeout or unexpected child exit the proxy kills the process group,
starts a fresh child, replays successful assignments, and returns a structured
error while staying alive.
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

OCTAVE_PATH_ENV = "LOCALCAS_OCTAVE_PATH"
OCTAVE_VERSION_ENV = "LOCALCAS_OCTAVE_VERSION"
OCTAVE_TIMEOUT_ENV = "LOCALCAS_OCTAVE_TIMEOUT_MS"

_DEFAULT_TIMEOUT_MS = 5000
_MAX_CODE_LENGTH = 4096
_MARKER_PREFIX = "@@LC|"

_OCTAVE_FLAGS = [
    "--quiet",
    "--no-init-all",
    "--no-history",
    "--no-line-editing",
]

_CONSTANTS_UNAVAILABLE_MESSAGE = "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants."

_IDENTIFIER_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*\Z")
_MARKER_TAIL_RE = re.compile(r"^[A-Za-z0-9_]+\Z")
_NUMBER_RE = re.compile(r"^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$")
_SCI_RE = re.compile(r"^([+-]?(?:\d+(?:\.\d*)?|\.\d+))[eE]([+-]?\d+)$")
_COMPLEX_CALL_RE = re.compile(r"^complex\((.*),(.*)\)$")

_ALLOWED_CODE_CHARS = set(
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_"
    " +-*/^=()[],;."
)

_TOKEN_SCAN_RE = re.compile(
    r"[A-Za-z_][A-Za-z0-9_]*|(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
)

# Lowered function targets produced by src/cas/manifests/octave.toml.
ALLOWED_FUNCTIONS = {
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "asin",
    "acos",
    "atan",
    "sinh",
    "cosh",
    "tanh",
    "asinh",
    "acosh",
    "atanh",
    "log",
    "exp",
    "sqrt",
    "abs",
    "round",
    "floor",
    "ceil",
    "sign",
    "erf",
    "gamma",
    "conj",
    "real",
    "imag",
    "arg",
    "det",
    "transpose",
    "inv",
    "rank",
    "trace",
    "rref",
    "eig",
    "dot",
    "cross",
    "norm",
    "factorial",
}

ALLOWED_CONSTANTS = {
    "pi",
    "i",
    "I",
    "j",
    "J",
    "Inf",
    "inf",
    "NaN",
    "nan",
    "eps",
    "true",
    "false",
    "e",
}

_OCTAVE_KEYWORDS = {
    "break",
    "case",
    "catch",
    "classdef",
    "continue",
    "do",
    "else",
    "elseif",
    "end",
    "end_try_catch",
    "end_unwind_protect",
    "endclassdef",
    "endenumeration",
    "endevents",
    "endfor",
    "endfunction",
    "endif",
    "endmethods",
    "endparfor",
    "endproperties",
    "endswitch",
    "endwhile",
    "enumeration",
    "events",
    "for",
    "function",
    "global",
    "if",
    "methods",
    "otherwise",
    "parfor",
    "persistent",
    "properties",
    "return",
    "switch",
    "try",
    "unwind_protect",
    "until",
    "while",
}

_DANGEROUS_IDENTIFIERS = {
    "access",
    "alarm",
    "assignin",
    "builtin",
    "cd",
    "chdir",
    "chmod",
    "clear",
    "clearvars",
    "close",
    "computer",
    "copyfile",
    "dbstack",
    "dbstop",
    "delete",
    "diary",
    "dir",
    "disp",
    "dos",
    "error",
    "eval",
    "evalc",
    "evalin",
    "exit",
    "fclose",
    "feval",
    "fdisp",
    "figure",
    "fopen",
    "fprintf",
    "fputs",
    "fread",
    "fwrite",
    "getenv",
    "getpid",
    "glob",
    "history",
    "hold",
    "input",
    "ispc",
    "ismac",
    "isunix",
    "keyboard",
    "kill",
    "load",
    "ls",
    "lstat",
    "mkdir",
    "more",
    "movefile",
    "now",
    "pack",
    "page_screen_output",
    "pclose",
    "plot",
    "popen",
    "print",
    "printf",
    "print_usage",
    "profile",
    "putenv",
    "puts",
    "quit",
    "rand",
    "randi",
    "randn",
    "readdir",
    "readline",
    "rename",
    "rmdir",
    "run",
    "save",
    "setenv",
    "shell_cmd",
    "signal",
    "source",
    "stat",
    "system",
    "tic",
    "toc",
    "unix",
    "unlink",
    "version",
    "warning",
}

_RESERVED_ASSIGNMENT_NAMES = (
    ALLOWED_FUNCTIONS
    | ALLOWED_CONSTANTS
    | _OCTAVE_KEYWORDS
    | _DANGEROUS_IDENTIFIERS
    | {
        "ans",
        "nargin",
        "nargout",
        "varargin",
        "varargout",
        "realmax",
        "realmin",
        "intmax",
        "intmin",
        "flintmax",
        "NA",
    }
)

_WORK_DIR = None
_WORK_ENV = None
_SHUTDOWN = threading.Event()
_EVAL_ACTIVE = False
_ACTIVE_SESSION = None


class _OctaveFailure(Exception):
    def __init__(self, kind, message):
        super().__init__(message)
        self.kind = kind
        self.message = message


class _OctaveTimeout(Exception):
    pass


class _OctaveDied(Exception):
    pass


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
    try:
        os.setsid()
    except Exception:
        pass
    _set_pdeathsig()


def _octave_executable():
    configured = os.environ.get(OCTAVE_PATH_ENV, "").strip()
    return configured or "octave-cli"


def _timeout_ms():
    raw = os.environ.get(OCTAVE_TIMEOUT_ENV, "").strip()
    if raw:
        try:
            value = int(raw)
            if value > 0:
                return value
        except ValueError:
            pass
    return _DEFAULT_TIMEOUT_MS


def _parse_octave_version(output):
    for line in (output or "").splitlines():
        trimmed = line.strip()
        if "GNU Octave" not in trimmed:
            continue
        match = re.search(r"\bversion\s+([0-9][0-9A-Za-z._+-]*)", trimmed)
        if match:
            token = match.group(1).rstrip(".,;)]}")
            if token:
                return "GNU Octave %s" % (token,)
        for raw in trimmed.split():
            token = raw.strip("()[]{}.,;")
            if re.fullmatch(r"[0-9][0-9A-Za-z._+-]*", token):
                return "GNU Octave %s" % (token,)
    return None


def _detect_octave_version(executable):
    configured = os.environ.get(OCTAVE_VERSION_ENV, "").strip()
    if configured:
        parsed = _parse_octave_version(configured)
        if parsed:
            return parsed
        if configured.startswith("GNU Octave"):
            return configured
        return "GNU Octave %s" % (configured,)
    try:
        result = subprocess.run(
            [executable, "--version"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            timeout=15,
        )
        output = result.stdout or ""
    except Exception:
        return "GNU Octave"
    return _parse_octave_version(output) or "GNU Octave"


def _setup_worker_env():
    global _WORK_DIR, _WORK_ENV
    _WORK_DIR = tempfile.mkdtemp(prefix="localcas-octave-")
    home = os.path.join(_WORK_DIR, "home")
    tmp = os.path.join(_WORK_DIR, "tmp")
    config = os.path.join(_WORK_DIR, "config")
    data = os.path.join(_WORK_DIR, "data")
    for path in (home, tmp, config, data):
        os.makedirs(path, exist_ok=True)
    env = os.environ.copy()
    env.update(
        {
            "HOME": home,
            "TMPDIR": tmp,
            "XDG_CONFIG_HOME": config,
            "XDG_DATA_HOME": data,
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
        "unsupported by GNU Octave backend: %s; select SageMath in Settings "
        "for %s." % (feature, feature)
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


def _validate_assignment_name(name):
    if (
        not isinstance(name, str)
        or not _IDENTIFIER_RE.fullmatch(name)
        or len(name) > 63
        or any(ord(ch) < 32 or ord(ch) == 127 for ch in name)
    ):
        raise _OctaveFailure(
            "ValueError", "invalid assignment name %r" % (name,)
        )
    if (
        name in _RESERVED_ASSIGNMENT_NAMES
        or name.startswith("lc_")
        or name.startswith("__")
    ):
        raise _OctaveFailure(
            "ValueError",
            "unsupported by GNU Octave backend: reserved assignment name "
            "`%s`; choose another name or select SageMath in Settings." % (name,),
        )
    return name


def _validate_code(code):
    if not isinstance(code, str) or not code.strip():
        raise _OctaveFailure(
            "ValueError", "GNU Octave requires a non-empty expression"
        )
    if "\n" in code or "\r" in code:
        raise _OctaveFailure(
            "ValueError", "GNU Octave code must be a single line"
        )
    if len(code) > _MAX_CODE_LENGTH:
        raise _OctaveFailure(
            "ValueError",
            "GNU Octave code is too long (maximum %d characters)"
            % (_MAX_CODE_LENGTH,),
        )
    paren_depth = 0
    bracket_depth = 0
    index = 0
    while index < len(code):
        ch = code[index]
        if ch not in _ALLOWED_CODE_CHARS:
            raise _OctaveFailure(
                "ValueError",
                "GNU Octave code contains unsupported character %r" % (ch,),
            )
        if ch == "(":
            paren_depth += 1
        elif ch == ")":
            paren_depth -= 1
            if paren_depth < 0:
                raise _OctaveFailure(
                    "ValueError", "GNU Octave code has unmatched ')'"
                )
        elif ch == "[":
            bracket_depth += 1
        elif ch == "]":
            bracket_depth -= 1
            if bracket_depth < 0:
                raise _OctaveFailure(
                    "ValueError", "GNU Octave code has unmatched ']'"
                )
        elif ch == ";":
            if bracket_depth == 0:
                raise _OctaveFailure(
                    "ValueError",
                    "GNU Octave code must not contain ';' outside matrix literals",
                )
        elif ch == "=":
            if index + 1 >= len(code) or code[index + 1] != "=":
                if index == 0 or code[index - 1] != "=":
                    raise _OctaveFailure(
                        "ValueError",
                        "GNU Octave code must not contain assignment; use '==' for equality",
                    )
            else:
                index += 1
        index += 1
    if paren_depth != 0:
        raise _OctaveFailure(
            "ValueError", "GNU Octave code has unbalanced parentheses"
        )
    if bracket_depth != 0:
        raise _OctaveFailure(
            "ValueError", "GNU Octave code has unbalanced brackets"
        )

    for match in _TOKEN_SCAN_RE.finditer(code):
        token = match.group(0)
        if token[0].isdigit() or token[0] == ".":
            continue
        rest = code[match.end() :]
        stripped = rest.lstrip()
        is_call = stripped.startswith("(")
        if is_call:
            if token in _DANGEROUS_IDENTIFIERS:
                raise _OctaveFailure(
                    "ValueError",
                    "unsupported by GNU Octave backend: dangerous function "
                    "`%s` cannot be called; select SageMath in Settings for "
                    "this operation." % (token,),
                )
            if token not in ALLOWED_FUNCTIONS:
                raise _OctaveFailure(
                    "ValueError",
                    "unknown function call `%s` for GNU Octave backend" % (token,),
                )
            continue
        if token in ALLOWED_CONSTANTS:
            continue
        if token.startswith("lc_") or token.startswith("__"):
            raise _OctaveFailure(
                "ValueError",
                "unsupported by GNU Octave backend: reserved identifier `%s` "
                "cannot be used" % (token,),
            )
        if (
            token in _DANGEROUS_IDENTIFIERS
            or token in _OCTAVE_KEYWORDS
            or token in ALLOWED_FUNCTIONS
        ):
            raise _OctaveFailure(
                "ValueError",
                "unsupported by GNU Octave backend: reserved identifier `%s` "
                "cannot be used as a variable; choose another name or select "
                "SageMath in Settings." % (token,),
            )
    return code


def _octave_string_literal(text):
    return "'" + text.replace("'", "''") + "'"


def _build_eval_commands(marker, code, kind, name):
    escaped = _octave_string_literal(code)
    commands = [
        'printf("@@LC|%s|BEGIN\\n");' % (marker,),
        "try;",
        "  lc_val = eval(%s);" % (escaped,),
    ]
    if kind == "assignment":
        commands.append("  %s = lc_val;" % (name,))
    commands.extend(
        [
            '  printf("@@LC|%s|OK\\n");' % (marker,),
            '  printf("@@LC|%s|VALUE|%%s\\n", '
            'jsonencode(struct("mat2str", mat2str(lc_val))));' % (marker,),
            "catch lc_err;",
            '  printf("@@LC|%s|ERR\\n");' % (marker,),
            '  printf("%s\\n", lc_err.message);',
            "end_try_catch",
            'printf("@@LC|%s|END\\n");' % (marker,),
        ]
    )
    return commands


def _parse_mat2str_envelope(raw):
    try:
        data = json.loads(raw)
    except Exception:
        raise _OctaveFailure("OctaveError", "malformed result envelope")
    if not isinstance(data, dict) or not isinstance(data.get("mat2str"), str):
        raise _OctaveFailure("OctaveError", "malformed result envelope")
    return data["mat2str"]


def _clean_octave_stderr(text):
    lines = []
    for raw in (text or "").splitlines():
        line = raw.strip()
        if not line:
            continue
        if "@@LC|" in line or ">>>" in line:
            continue
        if line and set(line) <= set(" ^~"):
            continue
        if line.startswith("error: "):
            line = line[len("error: ") :].strip()
            if not line:
                continue
        lines.append(line)
    return lines


def _friendly_error_detail(message, stderr_text=""):
    text = (message or "").strip()
    if text:
        lines = [line.strip() for line in text.splitlines()]
        first = lines[0] if lines else ""
        source = None
        for line in lines[1:]:
            if line.startswith(">>> "):
                source = line[4:].strip()
                break
        if first:
            if source:
                return "%s: %s" % (first, source)
            useful = [
                line
                for line in lines
                if line and not line.startswith(">>>") and not set(line) <= set(" ^~")
            ]
            return "; ".join(useful) if useful else first
    cleaned = _clean_octave_stderr(stderr_text)
    if cleaned:
        return cleaned[-1]
    return "evaluation failed"


def _clean_octave_error(message, stderr_text=""):
    return "GNU Octave error: %s" % (
        _friendly_error_detail(message, stderr_text),
    )


def _is_number(text):
    return bool(_NUMBER_RE.fullmatch(text))


def _normalize_real(text):
    value = text.strip()
    if value.startswith("+"):
        value = value[1:]
    if value in ("-0", "+0", ""):
        return "0"
    return value


def _latex_real(text):
    value = _normalize_real(text)
    if value == "Inf":
        return "\\infty"
    if value == "-Inf":
        return "-\\infty"
    if value in ("NaN", "nan"):
        return "\\mathrm{NaN}"
    if value in ("true", "false"):
        return "\\mathrm{%s}" % (value,)
    match = _SCI_RE.fullmatch(value)
    if match:
        return "%s \\times 10^{%d}" % (match.group(1), int(match.group(2)))
    return value


def _split_complex_body(body):
    split_index = None
    for index, ch in enumerate(body):
        if index == 0 or ch not in "+-":
            continue
        if body[index - 1] in "eE":
            continue
        split_index = index
    if split_index is None:
        return "0", body
    return body[:split_index], body[split_index:]


def _parse_complex_pair(raw):
    match = _COMPLEX_CALL_RE.fullmatch(raw)
    if match:
        real = match.group(1).strip()
        imag = match.group(2).strip()
        if _is_number(real) or real in ("Inf", "-Inf", "NaN", "nan"):
            if _is_number(imag) or imag in ("Inf", "-Inf", "NaN", "nan"):
                return real, imag
        return None
    if not raw.endswith("i"):
        return None
    body = raw[:-1]
    if body == "":
        return "0", "1"
    if body == "-":
        return "0", "-1"
    if body == "+":
        return "0", "1"
    real, imag = _split_complex_body(body)
    real = real or "0"
    imag = imag or "0"
    if imag in ("+", "-"):
        imag += "1"
    if _is_number(real) and _is_number(imag):
        return real, imag
    return None


def _imag_text(coef):
    value = _normalize_real(coef)
    if value == "1":
        return "i"
    if value == "-1":
        return "-i"
    if value.startswith("-"):
        return "-" + _imag_text(value[1:])
    if value in ("Inf", "NaN", "nan"):
        return "%s i" % (value,)
    return "%si" % (value,)


def _imag_latex(coef):
    value = _normalize_real(coef)
    if value == "1":
        return "i"
    if value == "-1":
        return "-i"
    if value.startswith("-"):
        return "-" + _imag_latex(value[1:])
    if value == "Inf":
        return "\\infty i"
    if value in ("NaN", "nan"):
        return "\\mathrm{NaN} i"
    return "%si" % (value,)


def _format_complex(real, imag):
    real_text = _normalize_real(real)
    imag_coef = _normalize_real(imag)
    if imag_coef in ("0", "-0", "+0"):
        return real_text, _latex_real(real_text)
    if real_text in ("0", "-0", "+0"):
        return _imag_text(imag_coef), _imag_latex(imag_coef)
    if imag_coef.startswith("-"):
        text = "%s - %s" % (real_text, _imag_text(imag_coef[1:]))
        latex = "%s - %s" % (_latex_real(real_text), _imag_latex(imag_coef[1:]))
    else:
        text = "%s + %s" % (real_text, _imag_text(imag_coef))
        latex = "%s + %s" % (_latex_real(real_text), _imag_latex(imag_coef))
    return text, latex


def _format_scalar(raw):
    raw = raw.strip()
    if raw in ("true", "false"):
        return raw, "\\mathrm{%s}" % (raw,)
    if raw in ("Inf", "-Inf", "NaN", "nan"):
        normalized = "NaN" if raw == "nan" else raw
        return normalized, _latex_real(normalized)
    if _is_number(raw):
        value = _normalize_real(raw)
        return value, _latex_real(value)
    pair = _parse_complex_pair(raw)
    if pair is not None:
        return _format_complex(pair[0], pair[1])
    return raw, None


def _split_matrix_rows(inner):
    rows = []
    current = []
    depth = 0
    for ch in inner:
        if ch == "(":
            depth += 1
            current.append(ch)
        elif ch == ")":
            depth = max(0, depth - 1)
            current.append(ch)
        elif depth == 0 and ch == ";":
            rows.append("".join(current))
            current = []
        else:
            current.append(ch)
    rows.append("".join(current))
    return rows


def _split_row_entries(row):
    entries = []
    current = []
    depth = 0
    for ch in row:
        if ch == "(":
            depth += 1
            current.append(ch)
        elif ch == ")":
            depth = max(0, depth - 1)
            current.append(ch)
        elif depth == 0 and (ch.isspace() or ch == ","):
            if current:
                entries.append("".join(current))
                current = []
        else:
            current.append(ch)
    if current:
        entries.append("".join(current))
    return entries


def _format_octave_value(mat2str):
    raw = (mat2str or "").strip()
    if not raw:
        return "", None
    if raw.startswith("[") and raw.endswith("]"):
        inner = raw[1:-1].strip()
        if not inner:
            return "[]", "\\begin{pmatrix} \\end{pmatrix}"
        raw_rows = _split_matrix_rows(inner)
        rows_text = []
        rows_latex = []
        for row in raw_rows:
            entries = _split_row_entries(row)
            if not entries:
                return raw, None
            texts = []
            latexs = []
            for entry in entries:
                text, latex = _format_scalar(entry)
                texts.append(text)
                latexs.append(text if latex is None else latex)
            rows_text.append(", ".join(texts))
            rows_latex.append(" & ".join(latexs))
        text = "[" + "; ".join(rows_text) + "]"
        latex = "\\begin{pmatrix} " + " \\\\ ".join(rows_latex) + " \\end{pmatrix}"
        return text, latex
    return _format_scalar(raw)


def _run_marker_block(proc, marker, commands, timeout):
    prefix = _MARKER_PREFIX + marker + "|"
    deadline = time.monotonic() + timeout
    proc.clear_stderr()
    for command in commands:
        proc.send(command)
    saw_begin = False
    saw_ok = False
    saw_error = False
    saw_end = False
    value_envelope = None
    current_tag = None
    err_lines = []
    extra_lines = []
    while True:
        if _SHUTDOWN.is_set():
            raise _ShutdownRequested()
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise _OctaveTimeout()
        try:
            line = proc.read_line(min(remaining, 0.05))
        except _OctaveTimeout:
            continue
        if line is None:
            raise _OctaveDied("GNU Octave process closed output")
        line = line.rstrip("\r\n")
        stripped = line.strip()
        if stripped.startswith(prefix):
            rest = stripped[len(prefix) :]
            if rest == "BEGIN":
                saw_begin = True
                current_tag = None
            elif rest == "OK":
                saw_ok = True
                current_tag = "OK"
            elif rest == "ERR":
                saw_error = True
                current_tag = "ERR"
            elif rest == "END":
                saw_end = True
                break
            elif rest.startswith("VALUE|"):
                value_envelope = rest[len("VALUE|") :]
                current_tag = "VALUE"
            continue
        if not stripped:
            continue
        if current_tag == "ERR":
            err_lines.append(stripped)
        elif current_tag in ("OK", "BEGIN", None):
            extra_lines.append(stripped)
    if saw_end and saw_ok and not saw_error:
        if not saw_begin:
            raise _OctaveFailure("OctaveError", "incomplete response framing")
        if value_envelope is None:
            raise _OctaveFailure("OctaveError", "missing result envelope")
        mat2str = _parse_mat2str_envelope(value_envelope)
        return {
            "mat2str": mat2str,
            "stdout": "\n".join(extra_lines),
            "stderr": "\n".join(_clean_octave_stderr(proc.stderr_text())),
        }
    if saw_error:
        detail = _friendly_error_detail(
            "\n".join(err_lines), proc.stderr_text()
        )
        raise _OctaveFailure("OctaveError", detail)
    detail = _friendly_error_detail("", proc.stderr_text())
    raise _OctaveFailure("OctaveError", detail)


class _OctaveProcess:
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
            [self.executable] + _OCTAVE_FLAGS,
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
            name="localcas-octave-stdout",
            daemon=True,
        ).start()
        threading.Thread(
            target=self._read_stderr,
            args=(self.proc.stderr,),
            name="localcas-octave-stderr",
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
            raise _OctaveDied("GNU Octave process is not running")
        try:
            proc.stdin.write(line + "\n")
            proc.stdin.flush()
        except Exception as exc:
            raise _OctaveDied("GNU Octave process closed input: %s" % (exc,))

    def read_line(self, timeout):
        try:
            return self._lines.get(timeout=timeout)
        except queue.Empty:
            raise _OctaveTimeout()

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
            os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        except Exception:
            try:
                proc.terminate()
            except Exception:
                pass
        try:
            proc.wait(timeout=0.5)
            return
        except Exception:
            pass
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
        except Exception:
            try:
                proc.kill()
            except Exception:
                pass
        try:
            proc.wait(timeout=0.5)
        except Exception:
            pass


class _OctaveSession:
    def __init__(self, executable, env):
        self.executable = executable
        self.env = env
        self.process = None
        self.history = []
        self._counter = 0

    def _startup_timeout(self):
        return max(5.0, _timeout_ms() / 1000.0)

    def _wait_for_marker(self, proc, marker, timeout):
        deadline = time.monotonic() + timeout
        while True:
            if _SHUTDOWN.is_set():
                raise _ShutdownRequested()
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise _OctaveTimeout()
            try:
                line = proc.read_line(min(remaining, 0.05))
            except _OctaveTimeout:
                continue
            if line is None:
                raise _OctaveDied("GNU Octave process closed output")
            if line.strip() == marker:
                return

    def _spawn_process(self):
        proc = _OctaveProcess(self.executable, self.env, _WORK_DIR)
        proc.start()
        try:
            proc.send('printf("@@LC|READY|\\n");')
            self._wait_for_marker(proc, "@@LC|READY|", self._startup_timeout())
        except Exception:
            proc.close()
            raise
        return proc

    def start(self):
        self.process = self._spawn_process()

    def _next_marker(self, request_id):
        self._counter += 1
        marker = "M%d_%d" % (self._counter, request_id)
        if not _MARKER_TAIL_RE.fullmatch(marker):
            marker = "M%d" % (self._counter,)
        return marker

    def record_assignment(self, name, code):
        self.history.append((name, code))

    def _replay_assignment(self, proc, name, code):
        marker = self._next_marker(0)
        commands = _build_eval_commands(marker, code, "assignment", name)
        timeout = max(2.0, _timeout_ms() / 1000.0)
        try:
            _run_marker_block(proc, marker, commands, timeout)
        except _OctaveTimeout:
            raise _OctaveFailure(
                "ReplayError",
                "GNU Octave error: replay of assignment `%s = %s` timed out "
                "after %d ms" % (name, code, int(timeout * 1000)),
            )
        except _OctaveDied as exc:
            raise _OctaveFailure(
                "ReplayError",
                "GNU Octave error: Octave process closed while replaying "
                "assignment `%s = %s`: %s" % (name, code, exc),
            )
        except _OctaveFailure as exc:
            raise _OctaveFailure(
                "ReplayError",
                "GNU Octave error: failed to replay assignment `%s = %s`: %s"
                % (name, code, exc.message),
            )

    def _restart_after_failure(self):
        old = self.process
        self.process = None
        if old is not None:
            old.close()
        had_history = bool(self.history)
        try:
            proc = self._spawn_process()
            self.process = proc
            for name, code in list(self.history):
                self._replay_assignment(proc, name, code)
            return None
        except _ShutdownRequested:
            raise
        except Exception as exc:
            if self.process is not None:
                self.process.close()
                self.process = None
            detail = str(exc) or type(exc).__name__
            if not had_history:
                return detail
            # A failed replay must not wedge the session: start clean so the
            # worker stays usable, and report that session state was cleared.
            self.history = []
            try:
                proc = self._spawn_process()
                self.process = proc
                return "%s; Octave was restarted with a clean session" % (detail,)
            except _ShutdownRequested:
                raise
            except Exception as fresh_exc:
                return "%s; failed to start a clean GNU Octave process: %s" % (
                    detail,
                    fresh_exc,
                )

    def _ensure_process(self):
        if self.process is None:
            err = self._restart_after_failure()
            if err is not None:
                raise _OctaveFailure(
                    "OctaveError",
                    "GNU Octave error: failed to start GNU Octave process "
                    "with session replay: %s" % (err,),
                )
        return self.process

    def evaluate(self, code, kind, name, request_id):
        proc = self._ensure_process()
        timeout_ms = _timeout_ms()
        marker = self._next_marker(request_id)
        commands = _build_eval_commands(marker, code, kind, name)
        try:
            result = _run_marker_block(
                proc, marker, commands, timeout_ms / 1000.0
            )
        except _OctaveFailure as exc:
            raise _OctaveFailure(
                "OctaveError", "GNU Octave error: %s" % (exc.message,)
            )
        except _OctaveTimeout:
            restart_err = self._restart_after_failure()
            if restart_err is not None:
                raise _OctaveFailure(
                    "Timeout",
                    "GNU Octave error: evaluation timed out after %d ms; "
                    "Octave failed to restart with session replay: %s"
                    % (timeout_ms, restart_err),
                )
            raise _OctaveFailure(
                "Timeout",
                "GNU Octave error: evaluation timed out after %d ms; Octave "
                "was restarted and session assignments were replayed."
                % (timeout_ms,),
            )
        except _OctaveDied as exc:
            restart_err = self._restart_after_failure()
            if restart_err is not None:
                raise _OctaveFailure(
                    "OctaveError",
                    "GNU Octave error: Octave process exited unexpectedly and "
                    "failed to restart with session replay: %s"
                    % (restart_err,),
                )
            raise _OctaveFailure(
                "OctaveError",
                "GNU Octave error: Octave process exited unexpectedly (%s); "
                "Octave was restarted and session assignments were replayed."
                % (exc,),
            )
        return result["mat2str"]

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
        mat2str = session.evaluate(code, kind, name, request_id)
        text, latex = _format_octave_value(mat2str)
        if kind == "assignment":
            text = "%s = %s" % (name, text)
            if latex is not None:
                latex = "%s = %s" % (name, latex)
            session.record_assignment(name, code)
    except _OctaveFailure as exc:
        return _error_result(request_id, exc.kind, exc.message)
    except Exception as exc:
        return _error_result(request_id, type(exc).__name__, str(exc))
    response = _base_result(request_id)
    response["ok"] = True
    response["text"] = text
    response["latex"] = latex
    return response


def _write_response(response):
    _PROTO_OUT.write(json.dumps(response) + "\n")
    _PROTO_OUT.flush()


def _handle_signal(_signum, _frame):
    session = _ACTIVE_SESSION
    if session is not None:
        try:
            session.close()
        except Exception:
            pass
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
    global _EVAL_ACTIVE, _ACTIVE_SESSION
    _set_pdeathsig()
    _setup_worker_env()
    try:
        signal.signal(signal.SIGTERM, _handle_signal)
        signal.signal(signal.SIGINT, _handle_signal)
    except Exception:
        pass
    executable = _octave_executable()
    version = _detect_octave_version(executable)
    session = _OctaveSession(executable, _WORK_ENV)
    _ACTIVE_SESSION = session
    try:
        session.start()
    except Exception as exc:
        sys.stderr.write(
            "failed to start GNU Octave worker process: %s\n" % (exc,)
        )
        sys.stderr.flush()
        session.close()
        _ACTIVE_SESSION = None
        _cleanup_worker_env()
        return 1
    requests = queue.Queue()
    threading.Thread(
        target=_stdin_reader,
        args=(requests,),
        name="localcas-octave-stdin",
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
        _ACTIVE_SESSION = None
        _cleanup_worker_env()
    return 0


if __name__ == "__main__":
    sys.exit(main())
