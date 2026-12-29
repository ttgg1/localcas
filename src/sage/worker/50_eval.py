def _friendly_namespace():
    ns = {
        "__builtins__": __builtins__,
        "__localcas_solve_auto__": _localcas_solve_auto,
        "__localcas_solve_one__": _localcas_solve_one,
        "__localcas_ode__": _localcas_ode,
        "__localcas_pde__": _localcas_pde,
        "__localcas_laplace__": _localcas_laplace,
        "__localcas_inverse_laplace__": _localcas_inverse_laplace,
        "__localcas_fourier__": _localcas_fourier,
        "__localcas_inverse_fourier__": _localcas_inverse_fourier,
        "__localcas_add__": _localcas_add,
        "__localcas_sub__": _localcas_sub,
        "__localcas_taylor_auto__": _localcas_taylor_auto,
        "__localcas_nint__": _localcas_nint,
        "__localcas_find_root__": _localcas_find_root,
        "__localcas_nsolve__": _localcas_nsolve,
        "__localcas_dot__": _localcas_dot,
        "__localcas_cross__": _localcas_cross,
        "__localcas_norm__": _localcas_norm,
        "__localcas_grad__": _localcas_grad,
        "__localcas_div__": _localcas_div,
        "__localcas_curl__": _localcas_curl,
        "__localcas_laplacian__": _localcas_laplacian,
        "__localcas_solve_system__": _localcas_solve_system,
        "__localcas_det__": _localcas_det,
        "__localcas_transpose__": _localcas_transpose,
        "__localcas_inverse__": _localcas_inverse,
        "__localcas_rank__": _localcas_rank,
        "__localcas_trace__": _localcas_trace,
        "__localcas_rref__": _localcas_rref,
        "__localcas_eigenvalues__": _localcas_eigenvalues,
        "__localcas_eigenvectors__": _localcas_eigenvectors,
        "__localcas_charpoly__": _localcas_charpoly,
        "__localcas_polar__": _localcas_polar,
        "__localcas_rect__": _localcas_rect,
        "__localcas_multinomial__": _localcas_multinomial,
        "__localcas_gamma__": _localcas_gamma,
        "__localcas_physical_constant__": _localcas_physical_constant__,
        "__localcas_quantity__": __localcas_quantity__,
        "__localcas_unit__": __localcas_unit__,
        "__localcas_convert__": __localcas_convert__,
        "__localcas_integration_steps__": _localcas_integration_steps,
        "__localcas_inspect__": _localcas_inspect,
    }
    for dist_name, dist_helper in _LOCALCAS_DISTRIBUTION_HELPERS.items():
        ns["__localcas_dist_%s__" % dist_name] = dist_helper
    for stats_name, stats_helper in _LOCALCAS_STATISTICS_HELPERS.items():
        ns["__localcas_stats_%s__" % stats_name] = stats_helper
    for statmech_name, statmech_helper in _LOCALCAS_STATMECH_HELPERS.items():
        ns["__localcas_statmech_%s__" % statmech_name] = statmech_helper
    for name, symbol in _ode_marker_symbols().items():
        ns[name] = symbol
    for name in _FRIENDLY_SAGE_NAMES:
        if name in _NS:
            ns[name] = _NS[name]
    for name, wrapper in _LOCALCAS_UNIT_MATH_WRAPPERS.items():
        if name not in _USER_NAMES:
            ns[name] = wrapper
    for name in _SCALAR_COMBINATORICS_SAGE_NAMES:
        if name in _NS:
            ns[name] = _localcas_scalar_callable(name, _NS[name])
    ns["matrix"] = _localcas_matrix
    ns["SR"] = _sage_SR
    ns["conjugate"] = _localcas_conjugate
    ns["real_part"] = _localcas_real_part
    ns["imag_part"] = _localcas_imag_part
    ns["arg"] = _localcas_arg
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


_LOCALCAS_ARITHMETIC_HELPERS = {
    ast.Add: "__localcas_add__",
    ast.Sub: "__localcas_sub__",
}


class _LocalcasArithmeticTransformer(ast.NodeTransformer):
    """Validate matrix +/- operands before Sage's scalar diagonal shift."""

    def visit_BinOp(self, node):
        self.generic_visit(node)
        helper = _LOCALCAS_ARITHMETIC_HELPERS.get(type(node.op))
        if helper is None:
            return node
        call = ast.Call(
            func=ast.Name(id=helper, ctx=ast.Load()),
            args=[node.left, node.right],
            keywords=[],
        )
        return ast.copy_location(call, node)


def _compile_friendly(code):
    """Preparse friendly code for exact rationals and wrap matrix arithmetic."""
    prepared = _preparse(code)
    tree = ast.parse(prepared, "<sage>", "eval")
    tree = _LocalcasArithmeticTransformer().visit(tree)
    ast.fix_missing_locations(tree)
    return compile(tree, "<sage>", "eval")


def _eval_with_autovar(code, ns):
    compiled = _compile_friendly(code)
    for _ in range(_MAX_AUTOVAR_RETRIES):
        try:
            return eval(compiled, ns)
        except NameError as exc:
            name = _missing_name(exc)
            if name is None or name in ns:
                raise
            ns[name] = _sage_var(name)
    return eval(compiled, ns)


def _eval_strict(code, ns):
    """Evaluate without creating symbolic variables on NameError."""
    return eval(_compile_friendly(code), ns)


_ODE_MARKER_NAMES = (
    "__localcas_ode_y0__",
    "__localcas_ode_y1__",
    "__localcas_ode_y2__",
)
_ODE_MARKER_SYMBOLS = {}


def _ode_marker_symbols():
    if not _ODE_MARKER_SYMBOLS:
        for name in _ODE_MARKER_NAMES:
            _ODE_MARKER_SYMBOLS[name] = _sage_var(name)
    return _ODE_MARKER_SYMBOLS


def _eval_replay(code, ns):
    """Evaluate replay code, resolving differential-equation markers and parameters.

    ODE lowering references seeded `__localcas_ode_*__` markers plus free
    symbols from the equation/ICs, which are symbolic parameters by design.
    PDE lowering references `__localcas_pde_*__` markers, and transform
    lowering references free parameter symbols; both are auto-created in replay
    alongside free parameters. Other replay code stays strict and fails loudly
    on missing names.
    """
    is_ode = "__localcas_ode__(" in code
    is_pde = "__localcas_pde__(" in code
    is_transform = any(
        marker in code
        for marker in (
            "__localcas_laplace__(",
            "__localcas_inverse_laplace__(",
            "__localcas_fourier__(",
            "__localcas_inverse_fourier__(",
        )
    )
    is_steps = "__localcas_integration_steps__(" in code
    if not is_ode and not is_pde and not is_transform and not is_steps:
        return _eval_strict(code, ns)
    compiled = _compile_friendly(code)
    for _ in range(_MAX_AUTOVAR_RETRIES):
        try:
            return eval(compiled, ns)
        except NameError as exc:
            name = _missing_name(exc)
            if name is None or name in ns:
                raise
            if name.startswith("__"):
                is_pde_marker = (
                    is_pde
                    and name.startswith("__localcas_pde_")
                    and name != "__localcas_pde__"
                )
                if not is_pde_marker:
                    raise
            ns[name] = _sage_var(name)
    return eval(compiled, ns)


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


def _matrix_latex(value):
    try:
        rows = value.rows()
    except Exception:
        return None
    if not rows:
        return None
    rendered_rows = []
    for row in rows:
        entries = []
        for entry in row:
            try:
                rendered = _sage_latex(entry)
            except Exception:
                return None
            if rendered is None:
                return None
            entries.append(str(rendered))
        rendered_rows.append(" & ".join(entries))
    return "\\begin{pmatrix} " + " \\\\ ".join(rendered_rows) + " \\end{pmatrix}"


def _matrix_text(value):
    try:
        rows = value.rows()
    except Exception:
        return str(value)
    return "[" + ", ".join(
        "[" + ", ".join(str(entry) for entry in row) + "]"
        for row in rows
    ) + "]"


def _friendly_exception(exc):
    message = str(exc)
    if isinstance(exc, TypeError) and "cannot coerce arguments" in message:
        lowered = message.lower()
        if "ambient free module" in lowered or "free module" in lowered:
            kind = "a vector"
        elif "matrixspace" in lowered or "matrix" in lowered:
            kind = "a matrix"
        elif "list" in lowered:
            kind = "a list"
        else:
            kind = "a non-scalar value"
        return _localcas_scalar_argument_error(kind)
    if isinstance(exc, AttributeError) and (
        "FreeModule" in message
        or "MatrixSpace" in message
        or "free module" in message.lower()
    ):
        kind = "a matrix" if "matrix" in message.lower() else "a vector"
        return _localcas_scalar_argument_error(kind)
    if isinstance(exc, NotImplementedError) and not message.strip():
        return ValueError(
            "this operation is not supported for these operands; for vectors "
            "use norm(u), dot(u, u), or extract components."
        )
    if isinstance(exc, TypeError):
        if "MatrixSpace" in message or "matrix" in message.lower():
            if "unsupported operand" in message:
                if " for *:" in message or " for **:" in message:
                    return ValueError(
                        "matrix multiplication requires compatible shapes: "
                        "the number of columns in the left matrix must match "
                        "the rows of the right matrix, or the length of a "
                        "vector operand. Use matrix +/- matrix for elementwise "
                        "addition, or * for scaling."
                    )
                if " for +:" in message or " for -:" in message:
                    return ValueError(
                        "matrix addition and subtraction require matrices "
                        "with the same shape (same number of rows and columns)."
                    )
                return ValueError(
                    "this matrix operation is not supported for these "
                    "operands; check that the shapes and types are compatible."
                )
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
    if isinstance(value, _LocalcasOdeSolution):
        return value.to_latex(), str(value)
    if isinstance(value, _LocalcasPdeSolution):
        return value.to_latex(), str(value)
    if isinstance(value, _LocalcasEigenvalues):
        return value.to_latex(), str(value)
    if isinstance(value, _LocalcasEigenvectors):
        return value.to_latex(), str(value)
    if isinstance(value, _LocalcasSolutions):
        return value.to_latex(), str(value)
    if isinstance(value, _LocalcasIntegrationSteps):
        return value.to_latex(), str(value)

    _localcas_validate_non_scalar_unit_value(value)

    latex_value = None
    text_value = None
    if isinstance(value, _SageMatrix):
        latex_value = _matrix_latex(value)
        if latex_value is None:
            try:
                rendered = _sage_latex(value)
                if rendered is not None:
                    latex_value = str(rendered)
            except Exception:
                latex_value = None
        text_value = _matrix_text(value)
    elif isinstance(value, _SageVector):
        latex_value = _vector_latex(value)
        if latex_value is None:
            try:
                rendered = _sage_latex(value)
                if rendered is not None:
                    latex_value = str(rendered)
            except Exception:
                latex_value = None
        try:
            text_value = str(value)
        except Exception:
            text_value = None
    else:
        equation_formatted = _localcas_format_unit_equation_value(value)
        if equation_formatted is not None:
            return equation_formatted
        unit_formatted = _localcas_format_unit_value(value)
        if unit_formatted is not None:
            return unit_formatted
        try:
            rendered = _sage_latex(value)
            if rendered is not None:
                latex_value = str(rendered)
        except Exception:
            latex_value = None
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


_MAX_PLOT_SERIES = 16
_MAX_PLOT_POINTS = 20000


def _plot_params(request):
    raw = request.get("plot_params")
    if raw is None:
        return {}
    if not isinstance(raw, dict):
        raise ValueError("plot_params must be an object mapping names to numbers")
    params = {}
    for name, value in raw.items():
        if (
            not isinstance(name, str)
            or not name.isidentifier()
            or name.startswith("__")
            or name == "plot"
        ):
            raise ValueError("plot_params key %r is not a valid parameter name" % (name,))
        if (
            isinstance(value, bool)
            or not isinstance(value, (int, float))
            or not math.isfinite(float(value))
        ):
            raise ValueError("plot_params.%s must be a finite number" % name)
        params[name] = float(value)
    return params


def _plot_call_node(code):
    try:
        tree = ast.parse(code, "<sage>", "eval")
    except SyntaxError:
        return None
    node = tree.body
    if (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and node.func.id == "plot"
    ):
        return node
    return None


def _plot_var_from_code(code):
    node = _plot_call_node(code)
    if node is not None:
        for arg in node.args:
            if (
                isinstance(arg, ast.Tuple)
                and len(arg.elts) == 3
                and isinstance(arg.elts[0], ast.Name)
            ):
                return arg.elts[0].id
    return "x"


def _plot_label_from_code(code):
    node = _plot_call_node(code)
    if node is None or not node.args:
        return ""
    try:
        segment = ast.get_source_segment(code, node.args[0])
    except Exception:
        segment = None
    return segment.strip() if isinstance(segment, str) else ""


def _plot_elements(value):
    if value is None:
        return []
    if hasattr(value, "xdata") and hasattr(value, "ydata"):
        return [value]
    if isinstance(value, (list, tuple)):
        elements = []
        for item in value:
            elements.extend(_plot_elements(item))
        return elements
    try:
        items = list(value)
    except Exception:
        return []
    elements = []
    for item in items:
        if hasattr(item, "xdata") and hasattr(item, "ydata"):
            elements.append(item)
        elif hasattr(item, "xdata") or hasattr(item, "ydata"):
            continue
    return elements


def _element_legend_label(element):
    try:
        options = element.options()
    except Exception:
        return ""
    if isinstance(options, dict):
        label = options.get("legend_label")
        if isinstance(label, str):
            return label
    return ""


def _plot_series_points(element):
    try:
        xs = list(getattr(element, "xdata"))
        ys = list(getattr(element, "ydata"))
    except Exception:
        return []
    if len(xs) != len(ys):
        return []
    points = []
    for x, y in zip(xs, ys):
        if isinstance(x, (list, tuple, complex)) or isinstance(
            y, (list, tuple, complex)
        ):
            continue
        try:
            fx = float(x)
            fy = float(y)
        except (TypeError, ValueError, OverflowError):
            continue
        if math.isfinite(fx) and math.isfinite(fy):
            points.append([fx, fy])
    if not points:
        return []
    if len(points) > _MAX_PLOT_POINTS:
        last = len(points) - 1
        points = [
            points[index * last // (_MAX_PLOT_POINTS - 1)]
            for index in range(_MAX_PLOT_POINTS)
        ]
    return points


def _plot_x_range(value, series):
    try:
        bounds = value.get_minmax_data()
    except Exception:
        bounds = None
    if isinstance(bounds, dict):
        xmin = bounds.get("xmin")
        xmax = bounds.get("xmax")
        if isinstance(xmin, (int, float)) and isinstance(xmax, (int, float)):
            if not isinstance(xmin, bool) and not isinstance(xmax, bool):
                fx = float(xmin)
                fy = float(xmax)
                if math.isfinite(fx) and math.isfinite(fy) and fx <= fy:
                    return [fx, fy]
    xs = [point[0] for curve in series for point in curve["points"]]
    if not xs:
        return None
    return [min(xs), max(xs)]


def _extract_plot_data(value, code):
    elements = _plot_elements(value)
    series = []
    for element in elements:
        if len(series) >= _MAX_PLOT_SERIES:
            break
        points = _plot_series_points(element)
        if not points:
            continue
        series.append(
            {
                "label": _element_legend_label(element),
                "points": points,
            }
        )
    if not series:
        return None
    if len(series) == 1 and not series[0]["label"]:
        series[0]["label"] = _plot_label_from_code(code)
    data = {
        "var": _plot_var_from_code(code),
        "series": series,
    }
    x_range = _plot_x_range(value, series)
    if x_range is not None:
        data["x_range"] = x_range
    return data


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
        "plot_data": None,
        "error": None,
    }

    try:
        if not isinstance(code, str):
            raise ValueError("eval request requires string 'code'")

        if kind == "expression":
            ns = _friendly_namespace()
            value = _eval_replay(code, ns) if replay else _eval_with_autovar(code, ns)
            _sync_friendly_namespace(ns)
            if isinstance(value, dict) and value.get("__localcas_inspect__") is True:
                data = value.get("data")
                if not isinstance(data, dict):
                    raise ValueError("inspect helper returned malformed data")
                response["inspect_data"] = data
                response["text"] = "Inspect analysis ready for %s" % data.get("var", "x")
            else:
                _set_formatted_result(response, value)
        elif kind == "assignment":
            if not isinstance(name, str) or not name:
                raise ValueError("assignment requires a non-empty 'name'")
            ns = _friendly_namespace()
            value = _eval_replay(code, ns) if replay else _eval_with_autovar(code, ns)
            _sync_friendly_namespace(ns)
            _NS[name] = value
            _USER_NAMES.add(name)
            declared = _localcas_var_declaration_names(code)
            if name in declared and _localcas_symbolic_variable_matches(value, name):
                _SYMBOLIC_CONSTANTS.add(name)
            else:
                _SYMBOLIC_CONSTANTS.discard(name)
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
            _localcas_record_var_declarations(code)
            _localcas_prune_symbolic_constants()
            _set_formatted_result(response, value)
        elif kind == "plot":
            if not isinstance(plot_path, str) or not plot_path:
                raise ValueError("plot requires a non-empty 'plot_path'")
            if plot_style is not None and not isinstance(plot_style, dict):
                raise ValueError("plot_style must be an object")
            params = _plot_params(request)
            ns = _friendly_namespace()
            for param_name, param_value in params.items():
                ns[param_name] = param_value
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
            response["plot_data"] = _extract_plot_data(value, code)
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


