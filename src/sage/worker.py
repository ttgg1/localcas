"""Long-lived localcas Sage worker.

Reads JSON line requests from stdin and writes JSON line responses to the
saved original stdout. User output is captured separately so `print` calls in
evaluated code cannot corrupt the protocol stream.
"""

import io
import json
import re
import sys

_PROTO_OUT = sys.__stdout__

# Import Sage with stdout/stderr muted so import-time chatter never reaches the
# protocol stream.
_import_out = io.StringIO()
_import_err = io.StringIO()
_saved_out = sys.stdout
_saved_err = sys.stderr
sys.stdout = _import_out
sys.stderr = _import_err
try:
    from sage.all import latex as _sage_latex
    from sage.all import var as _sage_var
    from sage.repl.preparse import preparse as _preparse
    from sage.version import version as _sage_version
finally:
    sys.stdout = _saved_out
    sys.stderr = _saved_err

# Persistent Sage namespace shared by all evaluations.
_NS = {}
exec("from sage.all import *", _NS)

# Names from sage.all that friendly lowering may call or use as constants.
# Other star-imported names (e.g. `n`, `i`, `r`, `beta`) must not shadow
# friendly free variables, which become symbolic `var(...)`s on demand.
_FRIENDLY_SAGE_NAMES = frozenset(
    {
        "sin",
        "cos",
        "tan",
        "cot",
        "sec",
        "csc",
        "arcsin",
        "arccos",
        "arctan",
        "sinh",
        "cosh",
        "tanh",
        "log",
        "exp",
        "sqrt",
        "integrate",
        "diff",
        "limit",
        "sum",
        "product",
        "solve",
        "simplify",
        "factor",
        "expand",
        "plot",
        "N",
        "pi",
        "e",
        "oo",
    }
)
# Names introduced by user assignments (friendly or raw) or auto-created
# symbolic variables; these shadow the friendly Sage defaults above.
_USER_NAMES = set()

_NAME_ERROR = re.compile(r"name '([^']+)' is not defined")
_MAX_AUTOVAR_RETRIES = 32


def _friendly_namespace():
    ns = {"__builtins__": __builtins__}
    for name in _FRIENDLY_SAGE_NAMES:
        if name in _NS:
            ns[name] = _NS[name]
    for name in _USER_NAMES:
        if name in _NS:
            ns[name] = _NS[name]
    return ns


def _sync_friendly_namespace(ns):
    for name, value in ns.items():
        if name == "__builtins__":
            continue
        if name in _FRIENDLY_SAGE_NAMES and name not in _USER_NAMES:
            continue
        if name in _NS and _NS[name] is value:
            continue
        if name.startswith("__"):
            continue
        _NS[name] = value
        _USER_NAMES.add(name)


def _mark_raw_changes(before):
    for name, value in _NS.items():
        if name == "__builtins__" or name.startswith("__"):
            continue
        if name not in before or before[name] is not value:
            _USER_NAMES.add(name)


def _missing_name(exc):
    if not isinstance(exc, NameError):
        return None
    match = _NAME_ERROR.search(str(exc))
    if not match:
        return None
    name = match.group(1)
    if not name.isidentifier():
        return None
    return name


def _eval_with_autovar(code, ns):
    for _ in range(_MAX_AUTOVAR_RETRIES):
        try:
            return eval(code, ns)
        except NameError as exc:
            name = _missing_name(exc)
            if name is None or name in ns:
                raise
            ns[name] = _sage_var(name)
    return eval(code, ns)


def _compile_auto(code):
    try:
        return compile(code, "<sage>", "eval"), "eval"
    except SyntaxError:
        return compile(code, "<sage>", "exec"), "exec"


def _run_auto_with_autovar(code, ns):
    for _ in range(_MAX_AUTOVAR_RETRIES):
        compiled, mode = _compile_auto(code)
        try:
            result = eval(compiled, ns)
            return result if mode == "eval" else None
        except NameError as exc:
            name = _missing_name(exc)
            if name is None or name in ns:
                raise
            ns[name] = _sage_var(name)
    compiled, mode = _compile_auto(code)
    result = eval(compiled, ns)
    return result if mode == "eval" else None


def _format_value(value):
    latex_value = None
    try:
        rendered = _sage_latex(value)
        if rendered is not None:
            latex_value = str(rendered)
    except Exception:
        latex_value = None

    text_value = None
    try:
        text_value = str(value)
    except Exception:
        text_value = None

    return latex_value, text_value


def _handle_eval(request):
    kind = request.get("kind")
    code = request.get("code")
    name = request.get("name")
    plot_path = request.get("plot_path")

    out_buf = io.StringIO()
    err_buf = io.StringIO()
    saved_out = sys.stdout
    saved_err = sys.stderr
    sys.stdout = out_buf
    sys.stderr = err_buf

    response = {
        "type": "result",
        "id": request.get("id"),
        "ok": True,
        "latex": None,
        "text": None,
        "stdout": "",
        "stderr": "",
        "image_path": None,
        "error": None,
    }

    try:
        if not isinstance(code, str):
            raise ValueError("eval request requires string 'code'")

        if kind == "expression":
            ns = _friendly_namespace()
            value = _eval_with_autovar(code, ns)
            _sync_friendly_namespace(ns)
            latex_value, text_value = _format_value(value)
            response["latex"] = latex_value
            response["text"] = text_value
        elif kind == "assignment":
            if not isinstance(name, str) or not name:
                raise ValueError("assignment requires a non-empty 'name'")
            ns = _friendly_namespace()
            value = _eval_with_autovar(code, ns)
            _sync_friendly_namespace(ns)
            _NS[name] = value
            _USER_NAMES.add(name)
            latex_value, text_value = _format_value(value)
            response["latex"] = latex_value
            response["text"] = text_value
        elif kind == "raw":
            prepared = _preparse(code)
            before = dict(_NS)
            try:
                value = _run_auto_with_autovar(prepared, _NS)
            finally:
                _mark_raw_changes(before)
            latex_value, text_value = _format_value(value)
            response["latex"] = latex_value
            response["text"] = text_value
        elif kind == "plot":
            if not isinstance(plot_path, str) or not plot_path:
                raise ValueError("plot requires a non-empty 'plot_path'")
            ns = _friendly_namespace()
            value = _eval_with_autovar(code, ns)
            _sync_friendly_namespace(ns)
            if not hasattr(value, "save"):
                raise TypeError(
                    "plot expression did not return a Sage graphics object"
                )
            value.save(plot_path)
            latex_value, text_value = _format_value(value)
            response["latex"] = latex_value
            response["text"] = text_value
            response["image_path"] = plot_path
        else:
            raise ValueError("unknown eval kind: %r" % (kind,))
    except BaseException as exc:
        response["ok"] = False
        response["error"] = {"kind": type(exc).__name__, "message": str(exc)}
    finally:
        sys.stdout = saved_out
        sys.stderr = saved_err

    response["stdout"] = out_buf.getvalue()
    response["stderr"] = err_buf.getvalue()
    return response


def _write_response(response):
    _PROTO_OUT.write(json.dumps(response) + "\n")
    _PROTO_OUT.flush()


def main():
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
                        "id": raw_id if isinstance(raw_id, int) else 0,
                        "sage_version": _sage_version,
                    }
                )
            elif request_type == "eval":
                response = _handle_eval(request)
                response["id"] = request_id
                _write_response(response)
            else:
                raise ValueError("unknown request type: %r" % (request_type,))
        except BaseException as exc:
            _write_response(
                {
                    "type": "result",
                    "id": request_id,
                    "ok": False,
                    "latex": None,
                    "text": None,
                    "stdout": "",
                    "stderr": "",
                    "image_path": None,
                    "error": {"kind": type(exc).__name__, "message": str(exc)},
                }
            )


if __name__ == "__main__":
    main()
