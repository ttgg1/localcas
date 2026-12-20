def _localcas_unit_sort_key(uid):
    try:
        rank = _LOCALCAS_BASE_SORT_ORDER.index(uid)
    except ValueError:
        rank = len(_LOCALCAS_BASE_SORT_ORDER)
    return (rank, uid)


def _localcas_format_unit_text(units):
    factors = sorted(units.items(), key=lambda item: _localcas_unit_sort_key(item[0]))
    positive = [(uid, exponent) for uid, exponent in factors if exponent > 0]
    negative = [(uid, exponent) for uid, exponent in factors if exponent < 0]

    def atom(uid, exponent):
        if exponent == 1:
            return uid
        if exponent.denominator == 1:
            return "%s^%d" % (uid, exponent.numerator)
        return "%s^(%d/%d)" % (
            uid,
            exponent.numerator,
            exponent.denominator,
        )

    if not positive:
        return " ".join(atom(uid, exponent) for uid, exponent in negative)
    numerator = " ".join(atom(uid, exponent) for uid, exponent in positive)
    if not negative:
        return numerator
    negative_abs = [(uid, -exponent) for uid, exponent in negative]
    denominator = " ".join(atom(uid, exponent) for uid, exponent in negative_abs)
    if len(negative_abs) > 1:
        denominator = "(" + denominator + ")"
    return numerator + "/" + denominator


def _localcas_unit_latex_atom_id(uid):
    if uid == "ohm":
        return "\\Omega"
    if uid == "angstrom":
        return "\\mathring{\\mathrm{A}}"
    if uid == "deg":
        return "{}^\\circ"
    if uid == "degC":
        return "{}^\\circ\\mathrm{C}"
    if uid == "degF":
        return "{}^\\circ\\mathrm{F}"
    if uid == "E_h":
        return "\\mathrm{E}_{\\mathrm{h}}"
    if uid == "C_90":
        return "\\mathrm{C}_{90}"
    if uid == "c":
        return "\\mathrm{c}"
    if uid.startswith("u") and len(uid) > 1:
        rest = uid[1:]
        if rest in _LOCALCAS_PREFIXABLE_UNITS:
            metadata = _localcas_unit_metadata(rest)
            if metadata is not None:
                return "\\mu" + _localcas_unit_latex_atom_id(rest)
    return "\\mathrm{%s}" % uid


def _localcas_format_unit_latex(units):
    factors = sorted(units.items(), key=lambda item: _localcas_unit_sort_key(item[0]))
    positive = [(uid, exponent) for uid, exponent in factors if exponent > 0]
    negative = [(uid, exponent) for uid, exponent in factors if exponent < 0]

    def atom(uid, exponent):
        base = _localcas_unit_latex_atom_id(uid)
        if exponent == 1:
            return base
        if exponent.denominator == 1:
            return "%s^{%d}" % (base, exponent.numerator)
        return "%s^{%d/%d}" % (
            base,
            exponent.numerator,
            exponent.denominator,
        )

    if not positive:
        return "\\,".join(atom(uid, exponent) for uid, exponent in negative)
    numerator = "\\,".join(atom(uid, exponent) for uid, exponent in positive)
    if not negative:
        return numerator
    negative_abs = [(uid, -exponent) for uid, exponent in negative]
    denominator = "\\,".join(
        atom(uid, exponent) for uid, exponent in negative_abs
    )
    if len(negative_abs) > 1:
        denominator = "\\left(" + denominator + "\\right)"
    return numerator + "/" + denominator


def _localcas_rational_value(scalar):
    if isinstance(scalar, _sage_Integer):
        return _sage_QQ(scalar)
    if isinstance(scalar, _SageRational):
        return _sage_QQ(scalar)
    if isinstance(scalar, int) and not isinstance(scalar, bool):
        return _sage_QQ(scalar)
    if isinstance(scalar, float):
        return None
    try:
        if scalar.variables():
            return None
    except (AttributeError, TypeError):
        return None
    try:
        pyobject = scalar.pyobject()
    except Exception:
        pyobject = None
    if isinstance(pyobject, _SageRational):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, _sage_Integer):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, int) and not isinstance(pyobject, bool):
        return _sage_QQ(pyobject)
    return None


def _localcas_scalar_is_one(scalar):
    value = _localcas_rational_value(scalar)
    return value is not None and value == 1


def _localcas_exact_decimal_string(numerator, denominator):
    remainder = denominator
    power_two = 0
    while remainder % 2 == 0:
        remainder //= 2
        power_two += 1
    power_five = 0
    while remainder % 5 == 0:
        remainder //= 5
        power_five += 1
    if remainder != 1:
        return None
    scale = max(power_two, power_five)
    scaled = numerator * (10 ** scale) // denominator
    digits = str(scaled).rjust(scale + 1, "0")
    if scale == 0:
        return str(numerator)
    whole = digits[:-scale]
    fraction = digits[-scale:].rstrip("0")
    if not fraction:
        return whole
    return whole + "." + fraction


def _localcas_scientific_parts(decimal_text):
    if "." in decimal_text:
        whole, fraction = decimal_text.split(".", 1)
    else:
        whole, fraction = decimal_text, ""
    combined = whole + fraction
    stripped = combined.lstrip("0")
    if not stripped:
        return "0", 0
    leading_zeros = len(combined) - len(stripped)
    exponent = len(whole) - leading_zeros - 1
    digits = stripped.rstrip("0")
    if not digits:
        digits = "0"
    mantissa = digits[0] + ("." + digits[1:] if len(digits) > 1 else "")
    return mantissa, exponent


def _localcas_rational_display(value):
    numerator = int(value.numerator())
    denominator = int(value.denominator())
    if numerator == 0:
        return "0", "0"
    negative = numerator < 0
    abs_numerator = abs(numerator)
    sign = "-" if negative else ""
    if denominator == 1:
        text = sign + str(abs_numerator)
        return text, text
    extreme = (
        abs_numerator >= 1000000 * denominator
        or abs_numerator * 10000 < denominator
    )
    decimal_text = _localcas_exact_decimal_string(abs_numerator, denominator)
    if decimal_text is not None:
        if extreme:
            mantissa, exponent = _localcas_scientific_parts(decimal_text)
            text = "%s%se%d" % (sign, mantissa, exponent)
            latex = "%s%s \\times 10^{%d}" % (sign, mantissa, exponent)
            return text, latex
        text = sign + decimal_text
        return text, text
    with localcontext() as context:
        context.prec = 10
        context.rounding = ROUND_HALF_EVEN
        decimal_value = Decimal(abs_numerator) / Decimal(denominator)
    if extreme:
        tup = decimal_value.as_tuple()
        digits = "".join(str(digit) for digit in tup.digits).rstrip("0")
        if not digits:
            digits = "0"
        exponent = tup.exponent + len(tup.digits) - 1
        mantissa = digits[0] + ("." + digits[1:] if len(digits) > 1 else "")
        text = "%s%se%d" % (sign, mantissa, exponent)
        latex = "%s%s \\times 10^{%d}" % (sign, mantissa, exponent)
        return text, latex
    plain = format(decimal_value, "f")
    if "." in plain:
        plain = plain.rstrip("0").rstrip(".")
    text = sign + plain
    return text, text


def _localcas_format_scalar(scalar):
    rational = _localcas_rational_value(scalar)
    if rational is not None:
        text, latex = _localcas_rational_display(rational)
        return text, latex
    try:
        text = str(scalar)
    except Exception:
        text = None
    try:
        rendered = _sage_latex(scalar)
        latex = str(rendered) if rendered is not None else text
    except Exception:
        latex = text
    return text, latex


def _localcas_format_units_quantity_text(scalar, units):
    scalar_text, scalar_latex = _localcas_format_scalar(scalar)
    unit_text = _localcas_format_unit_text(units)
    unit_latex = _localcas_format_unit_latex(units)
    if _localcas_scalar_is_one(scalar):
        return unit_latex, unit_text
    return (
        "%s\\,%s" % (scalar_latex, unit_latex),
        "%s %s" % (scalar_text, unit_text),
    )


def _localcas_validate_non_scalar_unit_value(value):
    if isinstance(value, _SageMatrix):
        kind = "matrix"
        try:
            entries = [entry for row in value.rows() for entry in row]
        except Exception:
            entries = []
    elif isinstance(value, _SageVector):
        kind = "vector"
        try:
            entries = list(value)
        except Exception:
            entries = []
    else:
        return
    if any(_localcas_value_has_unit_material(entry) for entry in entries):
        raise ValueError(
            "unit quantities are not supported in a %s; use scalar quantities "
            "or extract scalar components." % kind
        )


def _localcas_format_unit_value(value):
    if isinstance(value, _LocalcasAffineQuantity):
        return _localcas_format_units_quantity_text(
            value.scalar, {value.uid: Fraction(1)}
        )
    if isinstance(value, (_SageVector, _SageMatrix, list, tuple)):
        return None
    if not _localcas_contains_unit_variables(value):
        return None
    scalar, units = _localcas_decompose_units(value)
    if _localcas_units_have_affine(units):
        raise ValueError(
            "compound units containing affine temperature units are "
            "rejected; convert to kelvin first."
        )
    if not units:
        return None
    return _localcas_format_units_quantity_text(scalar, units)


def _localcas_is_equation(value):
    try:
        return value.operator() == operator.eq
    except Exception:
        return False


def _localcas_value_has_unit_material(value):
    if isinstance(
        value, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)
    ):
        return True
    if _localcas_contains_unit_variables(value):
        return True
    if _localcas_is_equation(value):
        return _localcas_value_has_unit_material(
            value.lhs()
        ) or _localcas_value_has_unit_material(value.rhs())
    if isinstance(value, (list, tuple)) or type(value).__name__ == "Sequence_generic":
        try:
            return any(
                _localcas_value_has_unit_material(item) for item in value
            )
        except Exception:
            return False
    return False


def _localcas_format_expression_text(value):
    formatted = _localcas_format_unit_value(value)
    if formatted is not None:
        return formatted[1]
    try:
        return str(value)
    except Exception:
        return None


def _localcas_format_expression_latex(value):
    formatted = _localcas_format_unit_value(value)
    if formatted is not None:
        return formatted[0]
    try:
        rendered = _sage_latex(value)
    except Exception:
        return None
    return str(rendered) if rendered is not None else None


def _localcas_format_equation_text(equation):
    return "%s = %s" % (
        _localcas_format_expression_text(equation.lhs()),
        _localcas_format_expression_text(equation.rhs()),
    )


def _localcas_format_equation_latex(equation):
    return "%s = %s" % (
        _localcas_format_expression_latex(equation.lhs()),
        _localcas_format_expression_latex(equation.rhs()),
    )


def _localcas_format_unit_equation_value(value):
    if not _localcas_value_has_unit_material(value):
        return None
    if _localcas_is_equation(value):
        return (
            _localcas_format_equation_latex(value),
            _localcas_format_equation_text(value),
        )
    if isinstance(value, (list, tuple)) or type(value).__name__ == "Sequence_generic":
        try:
            items = list(value)
        except Exception:
            return None
        if not items:
            return None
        latex_items = []
        text_items = []
        for item in items:
            if _localcas_is_equation(item):
                latex_items.append(_localcas_format_equation_latex(item))
                text_items.append(_localcas_format_equation_text(item))
            else:
                formatted = _localcas_format_unit_value(item)
                if formatted is not None:
                    latex_items.append(formatted[0])
                    text_items.append(formatted[1])
                else:
                    latex_items.append(
                        _localcas_format_expression_latex(item)
                    )
                    text_items.append(_localcas_format_expression_text(item))
        return (
            "\\left[" + ", ".join(latex_items) + "\\right]",
            "[" + ", ".join(text_items) + "]",
        )
    return None


def _localcas_dimensionless_argument(value, call):
    if not _localcas_contains_unit_variables(value):
        return value
    kind = _localcas_numeric_kind(value)
    if kind is not None:
        raise ValueError(
            "%s(...) expects a dimensionless scalar argument, got %s."
            % (call, kind)
        )
    scalar, units = _localcas_decompose_units(value)
    dimension = _localcas_units_dimension(units)
    if any(component != 0 for component in dimension):
        raise ValueError(
            "%s(...) expects a dimensionless argument, got a quantity with "
            "dimension %s. Remove units or divide by a matching unit."
            % (call, _localcas_dimension_text(dimension))
        )
    return _localcas_units_base_scalar(scalar, units)


def _localcas_make_unit_math_wrapper(name, base_function):
    def wrapper(*args, **kwargs):
        converted_args = tuple(
            _localcas_dimensionless_argument(argument, name)
            for argument in args
        )
        converted_kwargs = {
            key: _localcas_dimensionless_argument(value, name)
            for key, value in kwargs.items()
        }
        return base_function(*converted_args, **converted_kwargs)

    wrapper.__name__ = name
    return wrapper


_LOCALCAS_BASE_N_FUNCTION = _NS["N"]


def _localcas_unit_N(expr, *args, **kwargs):
    if not _localcas_contains_unit_variables(expr):
        return _LOCALCAS_BASE_N_FUNCTION(expr, *args, **kwargs)
    if _localcas_numeric_kind(expr) is not None:
        return _LOCALCAS_BASE_N_FUNCTION(expr, *args, **kwargs)
    scalar, units = _localcas_decompose_units(expr)
    approximated = _LOCALCAS_BASE_N_FUNCTION(scalar, *args, **kwargs)
    if not units:
        return approximated
    return _localcas_attach_units(approximated, units)


_LOCALCAS_UNIT_MATH_WRAPPERS = {
    "N": _localcas_unit_N,
}
for _localcas_math_name in (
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
    "exp",
    "log",
):
    _localcas_base_math = _NS.get(_localcas_math_name)
    if callable(_localcas_base_math):
        _LOCALCAS_UNIT_MATH_WRAPPERS[_localcas_math_name] = (
            _localcas_make_unit_math_wrapper(
                _localcas_math_name, _localcas_base_math
            )
        )
