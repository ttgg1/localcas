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
    from sage.all import SR as _sage_SR
    from sage.all import diff as _sage_diff
    from sage.all import latex as _sage_latex
    from sage.all import solve as _sage_solve
    from sage.all import var as _sage_var
    from sage.all import vector as _sage_vector
    from sage.modules.free_module_element import FreeModuleElement as _SageVector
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
        "var",
        "vector",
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


def _localcas_solve_auto(equation):
    """Session-aware single-argument friendly solve.

    Requires exactly one free symbolic variable so multivariate equations
    produce a friendly diagnostic instead of Sage's parametric `r1` output.
    """
    try:
        variables = tuple(equation.variables())
    except Exception:
        variables = ()
    if len(variables) != 1:
        detail = (
            "found %d free variables" % len(variables)
            if variables
            else "found no free variables"
        )
        raise ValueError(
            "solve(...) with one argument needs exactly one free variable; "
            "%s. Pass the variable explicitly, e.g. solve(equation, x)." % detail
        )
    return _sage_solve(equation, variables[0])


def _localcas_taylor_auto(expr):
    """Session-aware single-argument friendly taylor (Maclaurin, degree 3).

    Requires exactly one free symbolic variable so multivariate expressions
    produce a friendly diagnostic instead of an arbitrary expansion variable.
    """
    try:
        variables = tuple(expr.variables())
    except Exception:
        variables = ()
    if len(variables) != 1:
        detail = (
            "found %d free variables" % len(variables)
            if variables
            else "found no free variables"
        )
        raise ValueError(
            "taylor(expr) needs exactly one free variable to infer the expansion variable; "
            "%s. Pass it explicitly, e.g. taylor(expr, x=0)." % detail
        )
    return expr.taylor(variables[0], 0, 3)


def _localcas_variables(value):
    try:
        return tuple(value.variables())
    except (AttributeError, TypeError):
        return ()


def _localcas_vector_variables(value):
    variables = []
    for component in list(value):
        for variable in _localcas_variables(component):
            if variable not in variables:
                variables.append(variable)
    return tuple(variables)


def _localcas_is_coordinate(value):
    try:
        return bool(value.is_symbol())
    except (AttributeError, TypeError):
        return False


def _localcas_require_vector(value, call, position):
    if not isinstance(value, _SageVector):
        raise ValueError(
            "%s expects a vector for %s, got %s. "
            "Use a vector literal such as [1, 2, 3]."
            % (call, position, type(value).__name__)
        )
    return value


def _localcas_require_scalar(value, call):
    if isinstance(value, _SageVector):
        raise ValueError(
            "%s expects a scalar expression, got a vector." % call
        )
    return value


def _localcas_coordinates(coords, call, inferred_variables, vector_length=None):
    if coords is None:
        if len(inferred_variables) != 1:
            if inferred_variables:
                detail = "found %d free variables" % len(inferred_variables)
            else:
                detail = "found no free variables"
            raise ValueError(
                "%s needs coordinates when the expression has exactly one free "
                "variable; %s. Pass a coordinate list explicitly, e.g. "
                "%s(..., [x, y, z])." % (call, detail, call)
            )
        if vector_length is not None and vector_length != 1:
            raise ValueError(
                "%s could not infer %d coordinates from the expression; pass a "
                "coordinate list explicitly, e.g. %s(F, [x, y, z])."
                % (call, vector_length, call)
            )
        return [inferred_variables[0]]
    if isinstance(coords, _SageVector):
        coordinate_list = list(coords)
    elif isinstance(coords, (list, tuple)):
        coordinate_list = list(coords)
    else:
        raise ValueError(
            "%s expects coordinates as a list such as [x, y, z], got %s."
            % (call, type(coords).__name__)
        )
    if not coordinate_list:
        raise ValueError(
            "%s expects at least one coordinate, e.g. [x, y, z]." % call
        )
    for coordinate in coordinate_list:
        if not _localcas_is_coordinate(coordinate):
            raise ValueError(
                "%s expects coordinates to be variable names such as [x, y, z]."
                % call
            )
    if vector_length is not None and len(coordinate_list) != vector_length:
        raise ValueError(
            "%s expects %d coordinates matching the vector length, got %d. "
            "Pass a coordinate list such as [x, y, z]."
            % (call, vector_length, len(coordinate_list))
        )
    return coordinate_list


def _localcas_dot(u, v):
    _localcas_require_vector(u, "dot(u, v)", "the first argument")
    _localcas_require_vector(v, "dot(u, v)", "the second argument")
    if len(u) != len(v):
        raise ValueError(
            "dot(u, v) expects vectors of the same length, got lengths %d and %d."
            % (len(u), len(v))
        )
    return u.dot_product(v)


def _localcas_cross(u, v):
    _localcas_require_vector(u, "cross(u, v)", "the first argument")
    _localcas_require_vector(v, "cross(u, v)", "the second argument")
    if len(u) != 3 or len(v) != 3:
        raise ValueError(
            "cross(u, v) expects two 3-dimensional vectors, got lengths %d and %d."
            % (len(u), len(v))
        )
    return u.cross_product(v)


def _localcas_norm(u):
    _localcas_require_vector(u, "norm(u)", "its argument")
    return u.norm()


def _localcas_grad(f, coords=None):
    _localcas_require_scalar(f, "grad(f, [x, y, z])")
    coordinate_list = _localcas_coordinates(
        coords, "grad", _localcas_variables(f)
    )
    try:
        return f.gradient(coordinate_list)
    except AttributeError:
        raise ValueError(
            "grad(f, [x, y, z]) expects a scalar symbolic expression, got %s."
            % type(f).__name__
        )


def _localcas_symbolic_vector(value, call):
    """Coerce vector components into Sage's symbolic ring.

    Numeric Sage vectors live in non-symbolic rings whose elements lack
    derivative methods; symbolic coercion makes constant numeric fields work
    with ``.div``/``.curl`` and gives uniform symbolic results.
    """
    try:
        return _sage_vector([_sage_SR(component) for component in value])
    except Exception:
        raise ValueError(
            "%s could not convert the vector field to symbolic components; "
            "use symbolic or numeric components such as [x^2, y, z]." % call
        )


def _localcas_div(F, coords=None):
    _localcas_require_vector(F, "div(F, [x, y, z])", "its argument")
    coordinate_list = _localcas_coordinates(
        coords, "div", _localcas_vector_variables(F), len(F)
    )
    symbolic_field = _localcas_symbolic_vector(F, "div")
    try:
        return symbolic_field.div(coordinate_list)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "div(F, [x, y, z]) could not compute the divergence: %s. "
            "Check that the vector field components are differentiable in "
            "the coordinates." % detail
        )


def _localcas_curl(F, coords=None):
    _localcas_require_vector(F, "curl(F, [x, y, z])", "its argument")
    if len(F) != 3:
        raise ValueError(
            "curl(F, [x, y, z]) expects a 3-dimensional vector field, got length %d."
            % len(F)
        )
    coordinate_list = _localcas_coordinates(
        coords, "curl", _localcas_vector_variables(F), len(F)
    )
    symbolic_field = _localcas_symbolic_vector(F, "curl")
    try:
        return symbolic_field.curl(coordinate_list)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "curl(F, [x, y, z]) could not compute the curl: %s. "
            "Check that the vector field components are differentiable in "
            "the coordinates." % detail
        )


def _localcas_laplacian(f, coords=None):
    _localcas_require_scalar(f, "laplacian(f, [x, y, z])")
    coordinate_list = _localcas_coordinates(
        coords, "laplacian", _localcas_variables(f)
    )
    return sum(_sage_diff(f, variable, 2) for variable in coordinate_list)


def _friendly_namespace():
    ns = {
        "__builtins__": __builtins__,
        "__localcas_solve_auto__": _localcas_solve_auto,
        "__localcas_taylor_auto__": _localcas_taylor_auto,
        "__localcas_dot__": _localcas_dot,
        "__localcas_cross__": _localcas_cross,
        "__localcas_norm__": _localcas_norm,
        "__localcas_grad__": _localcas_grad,
        "__localcas_div__": _localcas_div,
        "__localcas_curl__": _localcas_curl,
        "__localcas_laplacian__": _localcas_laplacian,
    }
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


def _eval_strict(code, ns):
    """Evaluate without creating symbolic variables on NameError."""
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


def _run_auto_strict(code, ns):
    """Run code in strict namespace mode during replay (no autovars)."""
    compiled, mode = _compile_auto(code)
    result = eval(compiled, ns)
    return result if mode == "eval" else None


def _set_formatted_result(response, value):
    if value is None:
        # Statements such as `print(...)` or raw assignments return None;
        # suppress the meaningless `\mathrm{None}` result while keeping stdout.
        return
    latex_value, text_value = _format_value(value)
    response["latex"] = latex_value
    response["text"] = text_value


def _vector_latex(value):
    try:
        components = list(value)
    except Exception:
        return None
    if not components:
        return None
    entries = []
    for component in components:
        try:
            rendered = _sage_latex(component)
        except Exception:
            return None
        if rendered is None:
            return None
        entries.append(str(rendered))
    return "\\begin{pmatrix} " + " \\\\ ".join(entries) + " \\end{pmatrix}"


def _friendly_exception(exc):
    message = str(exc)
    if isinstance(exc, NotImplementedError) and not message.strip():
        return ValueError(
            "this operation is not supported for these operands; for vectors "
            "use norm(u), dot(u, u), or extract components."
        )
    if isinstance(exc, TypeError):
        if "unsupported operand" in message and (
            "Ambient free module" in message or "vector" in message.lower()
        ):
            return ValueError(
                "cannot combine a vector and a scalar with `+`/`-`; use matching "
                "vectors such as [1, 2, 3] + [4, 5, 6], or `*` for scalar multiplication."
            )
        if "unable to find a common ring for all elements" in message:
            return ValueError(
                "vector components must be scalar expressions; nested vectors are not supported."
            )
    return exc


def _format_value(value):
    latex_value = None
    if isinstance(value, _SageVector):
        latex_value = _vector_latex(value)
        if latex_value is None:
            try:
                rendered = _sage_latex(value)
                if rendered is not None:
                    latex_value = str(rendered)
            except Exception:
                latex_value = None
    else:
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


def _plot_style_color(style, key):
    value = style.get(key)
    if (
        not isinstance(value, (list, tuple))
        or len(value) != 3
        or any(
            isinstance(channel, bool)
            or not isinstance(channel, int)
            or not 0 <= channel <= 255
            for channel in value
        )
    ):
        raise ValueError("plot_style.%s must be an RGB triple" % key)
    return tuple(value)


def _plot_style_width(style, key, default):
    value = style.get(key, default)
    if isinstance(value, bool) or not isinstance(value, (int, float)) or value <= 0:
        raise ValueError("plot_style.%s must be a positive number" % key)
    return float(value)


def _hex_color(rgb):
    return "#%02x%02x%02x" % tuple(rgb)


def _styled_plot_function(base_plot, style):
    curve = _plot_style_color(style, "curve")
    grid = _plot_style_color(style, "grid")
    grid_width = _plot_style_width(style, "grid_width", 1)

    def styled_plot(*args, **kwargs):
        kwargs["color"] = _hex_color(curve)
        kwargs.setdefault("frame", True)
        kwargs.setdefault("gridlines", True)
        kwargs["gridlinesstyle"] = {
            "color": _hex_color(grid),
            "linewidth": grid_width,
        }
        kwargs.setdefault("figsize", (6.0, 4.0))
        kwargs.setdefault("dpi", 100)
        return base_plot(*args, **kwargs)

    return styled_plot


def _apply_graphics_style(graphics, style):
    background = _plot_style_color(style, "background")
    axes = _plot_style_color(style, "axes")
    axes_label = _plot_style_color(style, "axes_label")
    tick_label = _plot_style_color(style, "tick_label")
    axes_width = _plot_style_width(style, "axes_width", 2)
    graphics.axes_color(_hex_color(axes))
    graphics.axes_label_color(_hex_color(axes_label))
    graphics.tick_label_color(_hex_color(tick_label))
    graphics.axes_width(axes_width)
    return background


def _composite_plot_background(path, background):
    try:
        from PIL import Image
    except Exception:
        # Without Pillow the transparent PNG is left as-is; the app
        # composites it onto the stored plot background.
        return
    image = Image.open(path).convert("RGBA")
    surface = Image.new("RGB", image.size, tuple(background))
    surface.paste(image, (0, 0), image)
    surface.save(path, format="PNG")


def _handle_eval(request):
    kind = request.get("kind")
    code = request.get("code")
    name = request.get("name")
    plot_path = request.get("plot_path")
    plot_style = request.get("plot_style")
    replay = request.get("replay") is True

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
            value = _eval_strict(code, ns) if replay else _eval_with_autovar(code, ns)
            _sync_friendly_namespace(ns)
            _set_formatted_result(response, value)
        elif kind == "assignment":
            if not isinstance(name, str) or not name:
                raise ValueError("assignment requires a non-empty 'name'")
            ns = _friendly_namespace()
            value = _eval_strict(code, ns) if replay else _eval_with_autovar(code, ns)
            _sync_friendly_namespace(ns)
            _NS[name] = value
            _USER_NAMES.add(name)
            _set_formatted_result(response, value)
        elif kind == "raw":
            prepared = _preparse(code)
            before = dict(_NS)
            try:
                if replay:
                    value = _run_auto_strict(prepared, _NS)
                else:
                    value = _run_auto_with_autovar(prepared, _NS)
            finally:
                _mark_raw_changes(before)
            _set_formatted_result(response, value)
        elif kind == "plot":
            if not isinstance(plot_path, str) or not plot_path:
                raise ValueError("plot requires a non-empty 'plot_path'")
            if plot_style is not None and not isinstance(plot_style, dict):
                raise ValueError("plot_style must be an object")
            ns = _friendly_namespace()
            original_plot = ns.get("plot", _NS.get("plot"))
            if plot_style is not None:
                base_plot = ns.get("plot", _NS.get("plot"))
                if not callable(base_plot):
                    raise TypeError("plot is not callable")
                ns["plot"] = _styled_plot_function(base_plot, plot_style)
            try:
                value = _eval_with_autovar(code, ns)
            finally:
                if original_plot is not None:
                    ns["plot"] = original_plot
                else:
                    ns.pop("plot", None)
            _sync_friendly_namespace(ns)
            if not hasattr(value, "save"):
                raise TypeError(
                    "plot expression did not return a Sage graphics object"
                )
            if plot_style is None:
                value.save(plot_path)
            else:
                background = _apply_graphics_style(value, plot_style)
                value.save(plot_path, transparent=True)
                _composite_plot_background(plot_path, background)
            _set_formatted_result(response, value)
            response["image_path"] = plot_path
        else:
            raise ValueError("unknown eval kind: %r" % (kind,))
    except BaseException as exc:
        response["ok"] = False
        friendly = _friendly_exception(exc)
        response["error"] = {"kind": type(friendly).__name__, "message": str(friendly)}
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
