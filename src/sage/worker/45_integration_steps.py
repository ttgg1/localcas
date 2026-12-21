_LOCALCAS_STEPS_MAX_STEPS = 20
_LOCALCAS_STEPS_MAX_DEPTH = 6


class _LocalcasStepsUnsupported(Exception):
    pass


class _LocalcasStepsBoundsError(Exception):
    pass


class _LocalcasIntegrationSteps:
    def __init__(self, text, latex):
        self.text = text
        self.latex = latex

    def __str__(self):
        return self.text

    def to_latex(self):
        return self.latex


def _localcas_steps_latex_escape(text):
    replacements = (
        ("\\", "\\textbackslash{}"),
        ("&", "\\&"),
        ("%", "\\%"),
        ("$", "\\$"),
        ("#", "\\#"),
        ("_", "\\_"),
        ("{", "\\{"),
        ("}", "\\}"),
        ("~", "\\textasciitilde{}"),
        ("^", "\\textasciicircum{}"),
    )
    rendered = str(text)
    for old, new in replacements:
        rendered = rendered.replace(old, new)
    return rendered


def _localcas_steps_display_expr(expr, sympy):
    if expr is None:
        return None
    try:
        internal_u = sympy.Symbol("_u")
        if expr.has(internal_u):
            return expr.xreplace({internal_u: sympy.Symbol("u")})
    except Exception:
        pass
    return expr


def _localcas_steps_expression_text(expr, sympy):
    if expr is None:
        return ""
    display = _localcas_steps_display_expr(expr, sympy)
    try:
        text = sympy.sstr(display, order="none")
    except Exception:
        try:
            text = str(expr)
        except Exception:
            text = ""
    text = text.replace("**", "^")
    text = re.sub(r"\batan\(", "arctan(", text)
    text = re.sub(r"\basin\(", "arcsin(", text)
    text = re.sub(r"\bacos\(", "arccos(", text)
    text = re.sub(r"(?<![A-Za-z0-9_])_u(?![A-Za-z0-9_])", "u", text)
    return text


def _localcas_steps_expression_latex(expr, sympy):
    if expr is None:
        return ""
    display = _localcas_steps_display_expr(expr, sympy)
    try:
        sage_expression = _localcas_sympy_to_sage(display, sympy)
        rendered = _localcas_format_expression_latex(sage_expression)
        if rendered:
            return rendered
    except Exception:
        pass
    try:
        return str(sympy.latex(display))
    except Exception:
        return _localcas_steps_latex_escape(_localcas_steps_expression_text(expr, sympy))


def _localcas_steps_variable_latex(symbol, fallback_name):
    name = str(symbol) if symbol is not None else fallback_name
    if name == "_u":
        name = "u"
    try:
        rendered = _localcas_format_expression_latex(_sage_SR.symbol(name))
        if rendered:
            return rendered
    except Exception:
        pass
    try:
        rendered = _sage_latex(_sage_SR.symbol(name))
        if rendered is not None:
            return str(rendered)
    except Exception:
        pass
    return _localcas_steps_latex_escape(name)


def _localcas_steps_human_rule(class_name):
    base = class_name
    if base.endswith("Rule"):
        base = base[:-4]
    spaced = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", " ", base).replace("_", " ")
    spaced = spaced.strip()
    if not spaced:
        return "Integration rule"
    return spaced[:1].upper() + spaced[1:].lower() + " rule"


def _localcas_steps_rule_meta(rule, class_name, sympy):
    def fmt(expr):
        return _localcas_steps_expression_text(expr, sympy)

    if class_name == "ConstantRule":
        return "Constant rule", ""
    if class_name == "ConstantTimesRule":
        constant = getattr(rule, "constant", None)
        return "Pull out constant", "constant = %s" % fmt(constant)
    if class_name == "AddRule":
        substeps = list(getattr(rule, "substeps", []) or [])
        return "Split the sum", "%d terms" % len(substeps)
    if class_name == "PowerRule":
        exponent = getattr(rule, "exp", None)
        return "Power rule", "n = %s" % fmt(exponent)
    if class_name == "ReciprocalRule":
        return "Reciprocal rule", ""
    if class_name == "SinRule":
        return "Sine rule", ""
    if class_name == "CosRule":
        return "Cosine rule", ""
    if class_name == "SecTanRule":
        return "Secant-tangent rule", ""
    if class_name == "CscCotRule":
        return "Cosecant-cotangent rule", ""
    if class_name == "Sec2Rule":
        return "Secant-squared rule", ""
    if class_name == "Csc2Rule":
        return "Cosecant-squared rule", ""
    if class_name == "ExpRule":
        return "Exponential rule", ""
    if class_name == "ArcsinRule":
        return "Arcsine rule", ""
    if class_name == "ArcsinhRule":
        return "Inverse hyperbolic sine rule", ""
    if class_name == "ArctanRule":
        return "Arctan rule", ""
    if class_name == "ErfRule":
        return "Error function rule", ""
    if class_name == "SinhRule":
        return "Hyperbolic sine rule", ""
    if class_name == "CoshRule":
        return "Hyperbolic cosine rule", ""
    if class_name == "URule":
        u_func = getattr(rule, "u_func", None)
        return "Substitution", "u = %s" % fmt(u_func)
    if class_name == "RewriteRule":
        rewritten = getattr(rule, "rewritten", None)
        return "Rewrite", "rewrite as %s" % fmt(rewritten)
    if class_name == "PartsRule":
        u_value = getattr(rule, "u", None)
        dv_value = getattr(rule, "dv", None)
        return (
            "Integration by parts",
            "u = %s, dv = %s" % (fmt(u_value), fmt(dv_value)),
        )
    if class_name == "CyclicPartsRule":
        parts_rules = list(getattr(rule, "parts_rules", []) or [])
        if parts_rules:
            first = parts_rules[0]
            detail = "u = %s, dv = %s" % (
                fmt(getattr(first, "u", None)),
                fmt(getattr(first, "dv", None)),
            )
            return "Integration by parts (cyclic)", detail
        return "Integration by parts (cyclic)", ""
    return _localcas_steps_human_rule(class_name), ""


def _localcas_steps_rule_eval(rule):
    try:
        return rule.eval()
    except Exception:
        return None


def _localcas_steps_collect(rule, sympy, depth=0):
    class_name = type(rule).__name__
    if class_name == "DontKnowRule":
        raise _LocalcasStepsUnsupported(getattr(rule, "integrand", None))
    if class_name == "AlternativeRule":
        for alternative in getattr(rule, "alternatives", []) or []:
            try:
                return _localcas_steps_collect(alternative, sympy, depth)
            except _LocalcasStepsUnsupported:
                continue
        raise _LocalcasStepsUnsupported(getattr(rule, "integrand", None))
    if class_name == "PiecewiseRule":
        subfunctions = list(getattr(rule, "subfunctions", []) or [])
        chosen = None
        for subrule, condition in subfunctions:
            if (
                condition is True
                or getattr(condition, "is_BooleanTrue", False)
                or str(condition) == "True"
            ):
                chosen = subrule
                break
        if chosen is None and subfunctions:
            chosen = subfunctions[-1][0]
        if chosen is None:
            raise _LocalcasStepsUnsupported(getattr(rule, "integrand", None))
        return _localcas_steps_collect(chosen, sympy, depth)

    if depth > _LOCALCAS_STEPS_MAX_DEPTH:
        return []

    label, detail = _localcas_steps_rule_meta(rule, class_name, sympy)
    integrand = getattr(rule, "integrand", None)
    antiderivative = _localcas_steps_rule_eval(rule)
    step = {
        "label": label,
        "detail": detail,
        "integrand": integrand,
        "antiderivative": antiderivative,
        "variable": getattr(rule, "variable", None),
    }
    steps = [step]

    if class_name in ("URule", "ConstantTimesRule", "RewriteRule"):
        substep = getattr(rule, "substep", None)
        if substep is not None:
            steps.extend(_localcas_steps_collect(substep, sympy, depth + 1))
    elif class_name == "AddRule":
        for substep in getattr(rule, "substeps", []) or []:
            steps.extend(_localcas_steps_collect(substep, sympy, depth + 1))
    elif class_name == "PartsRule":
        for attribute in ("v_step", "second_step"):
            substep = getattr(rule, attribute, None)
            if substep is not None:
                steps.extend(_localcas_steps_collect(substep, sympy, depth + 1))
    return steps


def _localcas_steps_has_unevaluated(expression, sympy):
    if expression is None:
        return True
    try:
        if isinstance(expression, (sympy.Integral, sympy.Limit)):
            return True
        if expression.has(sympy.Integral, sympy.Derivative):
            return True
    except Exception:
        pass
    return False


def _localcas_steps_at_bound(antiderivative, symbol, bound, sympy):
    try:
        if bound in (sympy.oo, -sympy.oo, sympy.zoo):
            value = sympy.limit(antiderivative, symbol, bound)
        else:
            value = antiderivative.subs({symbol: bound})
            bad = False
            try:
                bad = (
                    value is sympy.nan
                    or value is sympy.zoo
                    or value.has(sympy.nan, sympy.zoo)
                    or isinstance(value, sympy.Limit)
                )
            except Exception:
                bad = False
            if bad:
                value = sympy.limit(antiderivative, symbol, bound)
        return sympy.simplify(value)
    except Exception as exc:
        raise _LocalcasStepsBoundsError(
            str(exc).strip() or type(exc).__name__
        ) from exc


def _localcas_steps_bad_definite_result(result, sympy):
    if result is None:
        return True
    try:
        if result is sympy.nan or result is sympy.zoo:
            return True
        if result in (sympy.oo, -sympy.oo):
            return True
        if result.has(sympy.oo, -sympy.oo, sympy.zoo, sympy.nan, sympy.Integral, sympy.Limit):
            return True
        if result is sympy.S.NaN:
            return True
    except Exception:
        pass
    return False


def _localcas_steps_has_units(value):
    if value is None:
        return False
    if isinstance(value, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)):
        return True
    try:
        if _localcas_contains_unit_variables(value):
            return True
    except Exception:
        pass
    try:
        variables = value.variables()
    except (AttributeError, TypeError):
        variables = ()
    for variable in variables:
        if str(variable).startswith("__localcas_unit_"):
            return True
    return False


def _localcas_steps_scalar(value, role):
    kind = _localcas_numeric_kind(value)
    if kind is not None:
        raise ValueError(
            "steps(...) expects a scalar %s, got %s." % (role, kind)
        )


def _localcas_steps_convert(value, what, sympy):
    try:
        if hasattr(value, "_sympy_"):
            return value._sympy_()
        return sympy.sympify(value)
    except Exception as exc:
        detail = str(exc).strip() or type(exc).__name__
        raise ValueError(
            "steps(...) could not convert the %s to a SymPy expression: %s."
            % (what, detail)
        ) from exc


def _localcas_steps_build_text(
    integrand, variable_name, lower, upper, steps, result, sympy
):
    integrand_text = _localcas_steps_expression_text(integrand, sympy)
    definite = lower is not None and upper is not None
    lines = []
    if definite:
        lines.append(
            "Step-by-step definite integral of %s with respect to %s from %s to %s"
            % (
                integrand_text,
                variable_name,
                _localcas_steps_expression_text(lower, sympy),
                _localcas_steps_expression_text(upper, sympy),
            )
        )
    else:
        lines.append(
            "Step-by-step integration of %s with respect to %s"
            % (integrand_text, variable_name)
        )
    lines.append("")
    for index, step in enumerate(steps, start=1):
        lines.append("Step %d: %s" % (index, step["label"]))
        if step["detail"]:
            lines.append("  %s" % step["detail"])
        if step["integrand"] is not None:
            lines.append(
                "  Integrand: %s"
                % _localcas_steps_expression_text(step["integrand"], sympy)
            )
        if step["antiderivative"] is not None:
            lines.append(
                "  Antiderivative: %s"
                % _localcas_steps_expression_text(
                    step["antiderivative"], sympy
                )
            )
        lines.append("")
    result_text = _localcas_steps_expression_text(result, sympy)
    if definite:
        lines.append("Step %d: Evaluate at the bounds" % (len(steps) + 1))
        lines.append(
            "  F(%s) - F(%s) = %s"
            % (
                _localcas_steps_expression_text(upper, sympy),
                _localcas_steps_expression_text(lower, sympy),
                result_text,
            )
        )
        lines.append("")
        lines.append("Result: %s" % result_text)
    else:
        lines.append("Result: %s + C" % result_text)
    return "\n".join(lines)


def _localcas_steps_build_latex(
    integrand, variable_name, lower, upper, steps, result, sympy
):
    rows = []
    for index, step in enumerate(steps, start=1):
        rows.append(
            "\\text{%s}"
            % _localcas_steps_latex_escape(
                "Step %d: %s" % (index, step["label"])
            )
        )
        if step["detail"]:
            rows.append(
                "\\text{%s}"
                % _localcas_steps_latex_escape(step["detail"])
            )
        if step["integrand"] is not None and step["antiderivative"] is not None:
            integrand_latex = _localcas_steps_expression_latex(
                step["integrand"], sympy
            )
            antiderivative_latex = _localcas_steps_expression_latex(
                step["antiderivative"], sympy
            )
            variable_latex = _localcas_steps_variable_latex(
                step["variable"], variable_name
            )
            rows.append(
                "\\int %s\\,d%s &= %s"
                % (integrand_latex, variable_latex, antiderivative_latex)
            )
    result_latex = _localcas_steps_expression_latex(result, sympy)
    definite = lower is not None and upper is not None
    if definite:
        rows.append(
            "\\text{%s}"
            % _localcas_steps_latex_escape(
                "Step %d: Evaluate at the bounds" % (len(steps) + 1)
            )
        )
        rows.append(
            "\\text{%s} &= %s"
            % (
                _localcas_steps_latex_escape(
                    "F(%s) - F(%s)"
                    % (
                        _localcas_steps_expression_text(upper, sympy),
                        _localcas_steps_expression_text(lower, sympy),
                    )
                ),
                result_latex,
            )
        )
        rows.append(
            "\\text{Result: } %s" % result_latex
        )
    else:
        rows.append(
            "\\text{Result: } %s + C" % result_latex
        )
    return "\\begin{aligned}\n%s\n\\end{aligned}" % (
        " \\\\\n".join(rows)
    )


def _localcas_integration_steps(*args):
    if len(args) != 4:
        raise ValueError(
            "steps(...) expects 4 lowered arguments (integrand, variable, "
            "lower, upper), got %d." % len(args)
        )
    integrand, variable_name, lower, upper = args
    if not isinstance(variable_name, str) or not variable_name.isidentifier():
        raise ValueError(
            "steps(...) expects a variable name string for its integration "
            "variable, e.g. 'x'."
        )
    if variable_name in ("i", "I"):
        raise ValueError(
            "steps(...) cannot use the imaginary unit `%s` as its integration "
            "variable; choose another variable name such as `x`." % variable_name
        )
    if (
        variable_name.startswith("__")
        or variable_name == "const"
        or variable_name in _FRIENDLY_SAGE_NAMES
    ):
        raise ValueError(
            "steps(...) cannot use reserved name `%s` as its integration "
            "variable; choose another variable name such as `x`."
            % variable_name
        )

    _localcas_steps_scalar(integrand, "integrand")
    if lower is not None:
        _localcas_steps_scalar(lower, "lower bound")
    if upper is not None:
        _localcas_steps_scalar(upper, "upper bound")
    for value, role in (
        (integrand, "integrand"),
        (lower, "lower bound"),
        (upper, "upper bound"),
    ):
        if _localcas_steps_has_units(value):
            raise ValueError(
                "steps(...) does not support unit-bearing expressions or "
                "internal unit symbols in the %s; pass a scalar expression "
                "without units." % role
            )

    try:
        import sympy
        from sympy.integrals.manualintegrate import (
            integral_steps,
            manualintegrate,
        )
    except Exception as exc:
        detail = str(exc).strip() or type(exc).__name__
        raise ValueError(
            "steps(...) requires SymPy's manualintegrate, which is not "
            "available in this Sage Python environment: %s." % detail
        ) from exc

    expression = _localcas_steps_convert(integrand, "integrand", sympy)
    lower_expr = (
        None
        if lower is None
        else _localcas_steps_convert(lower, "lower bound", sympy)
    )
    upper_expr = (
        None
        if upper is None
        else _localcas_steps_convert(upper, "upper bound", sympy)
    )
    symbol = sympy.Symbol(variable_name)
    expression_text = _localcas_steps_expression_text(expression, sympy)

    try:
        rule = integral_steps(expression, symbol)
    except Exception as exc:
        detail = str(exc).strip() or type(exc).__name__
        raise ValueError(
            "steps(...) could not find an antiderivative for %s; try int(...) "
            "or simplify the expression (%s)." % (expression_text, detail)
        ) from exc

    try:
        steps = _localcas_steps_collect(rule, sympy)
    except _LocalcasStepsUnsupported as exc:
        failed_expr = exc.args[0] if exc.args else None
        detail = _localcas_steps_expression_text(failed_expr, sympy)
        raise ValueError(
            "steps(...) could not find an antiderivative for %s; try int(...) "
            "or simplify the expression." % (detail or expression_text)
        ) from exc
    except Exception as exc:
        detail = str(exc).strip() or type(exc).__name__
        raise ValueError(
            "steps(...) could not walk the manualintegrate rules for %s; try "
            "int(...) or simplify the expression (%s)."
            % (expression_text, detail)
        ) from exc

    if not steps:
        raise ValueError(
            "steps(...) could not find an antiderivative for %s; try int(...) "
            "or simplify the expression." % expression_text
        )
    steps = steps[:_LOCALCAS_STEPS_MAX_STEPS]

    antiderivative = _localcas_steps_rule_eval(rule)
    if _localcas_steps_has_unevaluated(antiderivative, sympy):
        try:
            antiderivative = manualintegrate(expression, symbol)
        except Exception as exc:
            detail = str(exc).strip() or type(exc).__name__
            raise ValueError(
                "steps(...) could not find an antiderivative for %s; try "
                "int(...) or simplify the expression (%s)."
                % (expression_text, detail)
            ) from exc
    if _localcas_steps_has_unevaluated(antiderivative, sympy):
        raise ValueError(
            "steps(...) could not find an antiderivative for %s; try int(...) "
            "or simplify the expression." % expression_text
        )
    try:
        antiderivative = sympy.simplify(antiderivative)
    except Exception:
        pass

    definite = lower_expr is not None and upper_expr is not None
    if definite:
        try:
            upper_value = _localcas_steps_at_bound(
                antiderivative, symbol, upper_expr, sympy
            )
            lower_value = _localcas_steps_at_bound(
                antiderivative, symbol, lower_expr, sympy
            )
            result = sympy.simplify(upper_value - lower_value)
        except _LocalcasStepsBoundsError as exc:
            raise ValueError(
                "steps(...) could not evaluate this definite integral at the "
                "given bounds; it may be divergent or the bounds may be "
                "unsupported. Try int(...) or simplify the integrand (%s)."
                % exc
            ) from exc
        except Exception as exc:
            detail = str(exc).strip() or type(exc).__name__
            raise ValueError(
                "steps(...) could not evaluate this definite integral at the "
                "given bounds; it may be divergent or the bounds may be "
                "unsupported. Try int(...) or simplify the integrand (%s)."
                % detail
            ) from exc
        if _localcas_steps_bad_definite_result(result, sympy):
            raise ValueError(
                "steps(...) could not evaluate this definite integral at the "
                "given bounds; it may be divergent or the bounds may be "
                "unsupported. Try int(...) or simplify the integrand."
            )
    else:
        result = antiderivative

    text = _localcas_steps_build_text(
        expression,
        variable_name,
        lower_expr if definite else None,
        upper_expr if definite else None,
        steps,
        result,
        sympy,
    )
    latex = _localcas_steps_build_latex(
        expression,
        variable_name,
        lower_expr if definite else None,
        upper_expr if definite else None,
        steps,
        result,
        sympy,
    )
    return _LocalcasIntegrationSteps(text, latex)
