"""Long-lived localcas Maxima proxy worker.

Reads JSON line requests from stdin and writes JSON line responses to the saved
original stdout. A single persistent Maxima child process (spawned with
``--very-quiet --disable-readline``) provides the session namespace. Maxima's
combined stdout/stderr is framed with unique marker lines so evaluation values,
TeX output, and errcatch error text can be separated safely from protocol
traffic. Errors are caught inside Maxima with ``errcatch`` and reported as
structured results; the Maxima process survives and the session remains usable.
"""

import ctypes
import json
import os
import re
import signal
import subprocess
import sys
import time

_PROTO_OUT = sys.__stdout__

MAXIMA_PATH_ENV = "LOCALCAS_MAXIMA_PATH"
MAXIMA_VERSION_ENV = "LOCALCAS_MAXIMA_VERSION"

_IDENTIFIER_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
_MARKER_PREFIX = "@@LC|"

_BIGFLOAT_TEXT_RE = re.compile(
    r"(?<![A-Za-z0-9_.])(?P<mantissa>(?:\d+(?:\.\d*)?|\.\d+))b(?P<exponent>[+-]?\d+)(?![A-Za-z0-9_])"
)
_BIGFLOAT_TEX_RE = re.compile(
    r"(?<![\d.])(?P<mantissa>(?:\d+(?:\.\d*)?|\.\d+))_B\s*\\times\s*10\^\{(?P<exponent>[+-]?\d+)\}"
)
_MAXIMA_PMATRIX_START = (
    r"\ifx\endpmatrix\undefined\pmatrix{\else\begin{pmatrix}\fi"
)
_MAXIMA_PMATRIX_END = r"\ifx\endpmatrix\undefined}\else\end{pmatrix}\fi"
_MAXIMA_CR_RE = re.compile(r"\\cr[ \t]*")
_MAXIMA_TRAILING_CR_RE = re.compile(r"\\cr[ \t]*(\\end\{pmatrix\})")

_CONSTANTS_UNAVAILABLE_MESSAGE = "Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants."

_INIT_LINES = [
    "display2d:false$",
    "linel:100000$",
    "simpsum:true$",
    "lc_trace(M) := block([n: length(M), s: 0], for i:1 thru n do s: s + M[i,i], s)$",
    (
        "lc_rref(M) := block([A: M, n: length(M), m: length(M[1]), r: 1, piv], "
        "if not matrixp(M) then error(\"lc_rref expects a matrix\"), "
        "for c:1 thru m do (if r <= n then (piv: false, "
        "for i:r thru n do (if not piv and A[i,c] # 0 then (piv: i, true)), "
        "if piv # false then (if piv # r then A: rowswap(A, r, piv), "
        "A: rowop(A, r, r, 1 - 1/A[r,c]), "
        "for i:1 thru n do (if i # r then A: rowop(A, i, r, A[i,c])), "
        "r: r + 1))), A)$"
    ),
    (
        "lc_falling(n, k) := block([r: 1], "
        "if integerp(k) then (if k < 0 then 0 else if k = 0 then 1 else "
        "product(n - j, j, 0, k - 1)) else gamma(n + 1)/gamma(n - k + 1))$"
    ),
    (
        "lc_rising(x, k) := block([r: 1], "
        "if integerp(k) then (if k < 0 then 0 else if k = 0 then 1 else "
        "product(x + j, j, 0, k - 1)) else gamma(x + k)/gamma(x))$"
    ),
    (
        "lc_multinomial([args]) := block([s: apply(\"+\", args), d: 1], "
        "for a in args do d: d * a!, s!/d)$"
    ),
    "lc_simplify(e) := radcan(e)$",
    (
        "lc_nint(e, v, a, b) := block([r: false], "
        "if member(a, [inf, minf, -inf, -minf]) or "
        "member(b, [inf, minf, -inf, -minf]) "
        "then r: quad_qagi(e, v, a, b, limit=200) "
        "else r: quad_qags(e, v, a, b, limit=200), "
        "if length(r) >= 4 and r[4] = 0 then r[1] else error(\"nint failed\"))$"
    ),
    "lc_charpoly(M) := block([x], charpoly(M, x))$",
    'printf(true, "@@LC|READY|~%")$',
]


class _MaximaDied(RuntimeError):
    pass


class _MaximaProcess:
    def __init__(self, executable):
        self.executable = executable
        self.proc = None

    def start(self):
        self.proc = subprocess.Popen(
            [self.executable, "--very-quiet", "--disable-readline"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            bufsize=1,
            preexec_fn=_child_preexec,
        )
        batch = "\n".join(_INIT_LINES) + "\n"
        self.proc.stdin.write(batch)
        self.proc.stdin.flush()
        # Drain ECL loading lines and startup chatter until the ready marker.
        while True:
            line = self._read_line()
            if line.strip() == "@@LC|READY|":
                return

    def send(self, line):
        try:
            self.proc.stdin.write(line + "\n")
            self.proc.stdin.flush()
        except Exception as exc:
            raise _MaximaDied("Maxima process closed input: %s" % exc)

    def _read_line(self):
        line = self.proc.stdout.readline()
        if line == "":
            raise _MaximaDied("Maxima process closed output")
        return line.rstrip("\r\n")

    def close(self):
        if self.proc is None:
            return
        proc = self.proc
        self.proc = None
        try:
            if proc.stdin is not None:
                proc.stdin.close()
        except Exception:
            pass
        try:
            proc.wait(timeout=1.0)
            return
        except Exception:
            pass
        try:
            proc.terminate()
            proc.wait(timeout=1.0)
            return
        except Exception:
            pass
        try:
            proc.kill()
            proc.wait(timeout=1.0)
        except Exception:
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


def _detect_maxima_version(executable):
    version = os.environ.get(MAXIMA_VERSION_ENV, "").strip()
    if version:
        return version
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
        return "Maxima"
    match = re.search(r"Maxima\s+([0-9][^\s]*)", output or "")
    if match:
        return "Maxima %s" % match.group(1)
    return "Maxima"


def _maxima_executable():
    configured = os.environ.get(MAXIMA_PATH_ENV, "").strip()
    return configured or "maxima"


def _unsupported_message(feature):
    return (
        "unsupported by Maxima backend: %s; select SageMath in Settings for %s."
        % (feature, feature)
    )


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


def _expand_bigfloat(mantissa, exponent):
    exp = int(exponent)
    if "." in mantissa:
        int_part, frac_part = mantissa.split(".", 1)
    else:
        int_part, frac_part = mantissa, ""
    digits = int_part + frac_part
    point = len(int_part) + exp
    if point <= 0:
        return "0." + "0" * (-point) + digits
    if point >= len(digits):
        return digits + "0" * (point - len(digits))
    return digits[:point] + "." + digits[point:]


def _normalize_maxima_text(value):
    if not value:
        return value
    return _BIGFLOAT_TEXT_RE.sub(
        lambda match: _expand_bigfloat(
            match.group("mantissa"), match.group("exponent")
        ),
        value,
    )


def _normalize_maxima_latex(value):
    if not value:
        return value
    value = _BIGFLOAT_TEX_RE.sub(
        lambda match: _expand_bigfloat(
            match.group("mantissa"), match.group("exponent")
        ),
        value,
    )
    if _MAXIMA_PMATRIX_START in value or _MAXIMA_PMATRIX_END in value:
        value = value.replace(_MAXIMA_PMATRIX_START, "\\begin{pmatrix}")
        value = value.replace(_MAXIMA_PMATRIX_END, "\\end{pmatrix}")
    if "\\begin{pmatrix}" in value:
        value = _MAXIMA_TRAILING_CR_RE.sub(lambda match: " " + match.group(1), value)
        value = _MAXIMA_CR_RE.sub(lambda _match: "\\\\ ", value)
    return value.strip()


_MAXIMA_COUNTER = 0


def _next_marker(request_id):
    global _MAXIMA_COUNTER
    _MAXIMA_COUNTER += 1
    return "M%d_%d" % (_MAXIMA_COUNTER, request_id)


def _evaluate(maxima, code, kind, name, request_id):
    response = _base_result(request_id)
    marker = _next_marker(request_id)
    prefix = _MARKER_PREFIX + marker + "|"

    maxima.send("lc_eval_result: []$")
    maxima.send(
        'printf(true, "@@LC|' + marker + '|START~%")$'
    )
    maxima.send("lc_eval_result: errcatch(" + code + ")$")
    if kind == "assignment":
        ok_branch = (
            "(lc_eval_value: lc_eval_result[1], "
            + name
            + ": lc_eval_value, "
            + 'printf(true, "@@LC|'
            + marker
            + '|OK~%"), '
            + 'printf(true, "@@LC|'
            + marker
            + '|TEXT|~a~%", lc_eval_value), '
            + 'printf(true, "@@LC|'
            + marker
            + '|TEX|~a~%", tex1(lc_eval_value)))$'
        )
    else:
        ok_branch = (
            "(lc_eval_value: lc_eval_result[1], "
            + 'printf(true, "@@LC|'
            + marker
            + '|OK~%"), '
            + 'printf(true, "@@LC|'
            + marker
            + '|TEXT|~a~%", lc_eval_value), '
            + 'printf(true, "@@LC|'
            + marker
            + '|TEX|~a~%", tex1(lc_eval_value)))$'
        )
    maxima.send(
        "if length(lc_eval_result) = 0 then "
        + 'printf(true, "@@LC|'
        + marker
        + '|ERR~%") else '
        + ok_branch
    )
    maxima.send('printf(true, "@@LC|' + marker + '|END~%")$')

    saw_ok = False
    saw_error = False
    saw_end = False
    text_value = None
    tex_value = None
    captured = []
    while True:
        line = maxima._read_line()
        if line.startswith(prefix):
            rest = line[len(prefix) :]
            tag, separator, value = rest.partition("|")
            if tag == "OK":
                saw_ok = True
            elif tag == "ERR":
                saw_error = True
            elif tag == "END":
                saw_end = True
                break
            elif tag == "TEXT":
                text_value = value.strip()
            elif tag == "TEX":
                tex_value = value.strip()
            continue
        if line.strip():
            captured.append(line.rstrip())

    captured_text = "\n".join(captured).strip()
    if saw_ok and saw_end and not saw_error:
        response["ok"] = True
        response["text"] = _normalize_maxima_text(text_value)
        response["latex"] = _normalize_maxima_latex(tex_value)
        response["stderr"] = captured_text
    else:
        message = captured_text or "Maxima evaluation failed"
        response["ok"] = False
        response["text"] = None
        response["latex"] = None
        response["stdout"] = ""
        response["stderr"] = message
        response["error"] = {"kind": "MaximaError", "message": message}
    return response


def _handle_evaluation(maxima, request):
    raw_id = request.get("id")
    request_id = raw_id if isinstance(raw_id, int) and not isinstance(raw_id, bool) else 0
    kind = request.get("kind")
    code = request.get("code")
    name = request.get("name")
    # Strict replay requests are generated by the Rust supervisor for
    # previously successful assignments only, in original order. Maxima has no
    # auto-created variable declarations; replaying the assignment RHS in the
    # fresh namespace restores the same persistent bindings, and any failure is
    # surfaced as a structured error so the supervisor can warn and drop it.
    replay = request.get("replay") is True
    if replay and kind not in ("expression", "assignment"):
        response = _base_result(request_id)
        response["error"] = {
            "kind": "UnsupportedCapability",
            "message": _unsupported_message("unknown constructs"),
        }
        return response

    if kind in ("plot", "raw"):
        feature = "plots" if kind == "plot" else "raw backend code"
        response = _base_result(request_id)
        response["error"] = {
            "kind": "UnsupportedCapability",
            "message": _unsupported_message(feature),
        }
        return response

    if kind not in ("expression", "assignment"):
        response = _base_result(request_id)
        response["error"] = {
            "kind": "UnsupportedCapability",
            "message": _unsupported_message("unknown constructs"),
        }
        return response

    response = _base_result(request_id)
    if not isinstance(code, str) or not code.strip():
        response["error"] = {
            "kind": "ValueError",
            "message": "eval request requires non-empty string 'code'",
        }
        return response
    if "\n" in code or "\r" in code:
        response["error"] = {
            "kind": "ValueError",
            "message": "Maxima code must be a single line",
        }
        return response
    if kind == "assignment":
        if not isinstance(name, str) or not _IDENTIFIER_RE.match(name):
            response["error"] = {
                "kind": "ValueError",
                "message": "invalid assignment name `%s`" % (name,),
            }
            return response
        try:
            return _evaluate(maxima, code, kind, name, request_id)
        except _MaximaDied:
            raise
        except Exception as exc:
            response["error"] = {"kind": type(exc).__name__, "message": str(exc)}
            return response

    try:
        return _evaluate(maxima, code, kind, None, request_id)
    except _MaximaDied:
        raise
    except Exception as exc:
        response["error"] = {"kind": type(exc).__name__, "message": str(exc)}
        return response


def _write_response(response):
    _PROTO_OUT.write(json.dumps(response) + "\n")
    _PROTO_OUT.flush()


def main():
    _set_pdeathsig()
    maxima = _MaximaProcess(_maxima_executable())
    version = _detect_maxima_version(maxima.executable)
    try:
        maxima.start()
    except Exception as exc:
        sys.stderr.write("failed to start Maxima worker process: %s\n" % exc)
        sys.stderr.flush()
        maxima.close()
        return 1

    try:
        while True:
            line = sys.stdin.readline()
            if not line:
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
                    response = _handle_evaluation(maxima, request)
                    response["id"] = request_id
                    _write_response(response)
                elif request_type == "constants":
                    response = _constants_response(request_id)
                    _write_response(response)
                else:
                    raise ValueError("unknown request type: %r" % (request_type,))
            except _MaximaDied:
                raise
            except BaseException as exc:
                response = _base_result(request_id)
                response["error"] = {
                    "kind": type(exc).__name__,
                    "message": str(exc),
                }
                _write_response(response)
    except (BrokenPipeError, KeyboardInterrupt):
        pass
    except _MaximaDied as exc:
        sys.stderr.write("Maxima worker process ended: %s\n" % exc)
        sys.stderr.flush()
        return 1
    finally:
        maxima.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
