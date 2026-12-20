def _localcas_unit_tokenize(text):
    tokens = []
    index = 0
    length = len(text)
    while index < length:
        char = text[index]
        if char.isspace():
            index += 1
            continue
        if char in "*/^()+-":
            tokens.append((char, char, index, index + 1))
            index += 1
            continue
        if char.isdigit():
            start = index
            while index < length and text[index].isdigit():
                index += 1
            tokens.append(("number", text[start:index], start, index))
            continue
        if char.isalpha() or char == "_":
            start = index
            while index < length and (text[index].isalpha() or text[index] == "_"):
                index += 1
                if text[index - 1] == "_":
                    while index < length and (
                        text[index].isalnum() or text[index] == "_"
                    ):
                        index += 1
            tokens.append(("id", text[start:index], start, index))
            continue
        raise ValueError(
            "malformed unit expression: unexpected character %r" % char
        )
    return tokens


class _LocalcasUnitParser:
    def __init__(self, text):
        self.text = text
        self.tokens = _localcas_unit_tokenize(text)
        self.position = 0
        self.last_end = 0

    def peek(self):
        if self.position < len(self.tokens):
            return self.tokens[self.position]
        return None

    def consume(self):
        token = self.tokens[self.position]
        self.position += 1
        self.last_end = token[3]
        return token

    def parse(self):
        if not self.tokens:
            raise ValueError("malformed unit expression: expected a unit")
        result = self.parse_product()
        if self.peek() is not None:
            raise ValueError(
                "malformed unit expression: unexpected %r" % self.peek()[1]
            )
        return result

    def parse_product(self):
        result = self.parse_factor()
        while True:
            token = self.peek()
            if token is None:
                break
            if token[0] == "*":
                self.consume()
                result = self.multiply(result, self.parse_factor())
            elif token[0] == "/":
                self.consume()
                result = self.divide(result, self.parse_factor())
            elif token[0] in ("id", "("):
                result = self.multiply(result, self.parse_factor())
            else:
                break
        return result

    def parse_factor(self):
        token = self.peek()
        if token is None:
            raise ValueError("malformed unit expression: expected a unit")
        if token[0] == "(":
            self.consume()
            result = self.parse_product()
            closing = self.peek()
            if closing is None or closing[0] != ")":
                raise ValueError(
                    "malformed unit expression: missing closing parenthesis"
                )
            self.consume()
        elif token[0] == "id":
            self.consume()
            uid = _localcas_canonical_unit_id(token[1])
            if uid is None or _localcas_unit_metadata(uid) is None:
                raise ValueError("unknown unit `%s`" % token[1])
            result = {uid: Fraction(1)}
        else:
            raise ValueError(
                "malformed unit expression: expected a unit, got %r" % token[1]
            )
        exponent = self.parse_factor_exponent()
        if exponent is not None:
            result = self.raise_units(result, exponent)
        return result

    def parse_factor_exponent(self):
        token = self.peek()
        if token is None:
            return None
        if token[0] == "^":
            self.consume()
            return self.parse_caret_exponent()
        if token[0] == "number" and token[2] == self.last_end:
            self.consume()
            return Fraction(int(token[1]))
        if (
            token[0] in ("-", "+")
            and token[2] == self.last_end
            and self.position + 1 < len(self.tokens)
            and self.tokens[self.position + 1][0] == "number"
            and self.tokens[self.position + 1][2] == token[3]
        ):
            sign = self.consume()[0]
            number = self.consume()
            value = int(number[1])
            return Fraction(-value if sign == "-" else value)
        return None

    def parse_caret_exponent(self):
        token = self.peek()
        if token is None:
            raise ValueError(
                "malformed unit expression: expected an exponent after `^`"
            )
        if token[0] == "(":
            self.consume()
            sign = 1
            sign_token = self.peek()
            if sign_token is not None and sign_token[0] in ("+", "-"):
                if self.consume()[0] == "-":
                    sign = -1
            numerator_token = self.peek()
            if numerator_token is None or numerator_token[0] != "number":
                raise ValueError(
                    "malformed unit expression: expected a numeric exponent"
                )
            self.consume()
            denominator = 1
            slash = self.peek()
            if slash is not None and slash[0] == "/":
                self.consume()
                denominator_token = self.peek()
                if denominator_token is None or denominator_token[0] != "number":
                    raise ValueError(
                        "malformed unit expression: expected a rational exponent"
                    )
                self.consume()
                denominator = int(denominator_token[1])
                if denominator == 0:
                    raise ValueError(
                        "malformed unit expression: zero exponent denominator"
                    )
            closing = self.peek()
            if closing is None or closing[0] != ")":
                raise ValueError(
                    "malformed unit expression: missing closing parenthesis in exponent"
                )
            self.consume()
            return Fraction(sign * int(numerator_token[1]), denominator)
        sign = 1
        if token[0] in ("+", "-"):
            if self.consume()[0] == "-":
                sign = -1
            token = self.peek()
        if token is None or token[0] != "number":
            raise ValueError(
                "malformed unit expression: expected a numeric exponent after `^`"
            )
        self.consume()
        return Fraction(sign * int(token[1]))

    @staticmethod
    def multiply(left, right):
        result = dict(left)
        for uid, exponent in right.items():
            combined = result.get(uid, Fraction(0)) + exponent
            if combined:
                result[uid] = combined
            elif uid in result:
                del result[uid]
        return result

    @staticmethod
    def divide(left, right):
        result = dict(left)
        for uid, exponent in right.items():
            combined = result.get(uid, Fraction(0)) - exponent
            if combined:
                result[uid] = combined
            elif uid in result:
                del result[uid]
        return result

    @staticmethod
    def raise_units(units, exponent):
        result = {}
        for uid, power in units.items():
            combined = power * exponent
            if combined:
                result[uid] = combined
        return result


def _localcas_parse_unit_expr(text):
    if not isinstance(text, str):
        raise ValueError("unit expression must be a string")
    normalized = _localcas_normalize_unit_spelling(text)
    if not normalized.strip():
        raise ValueError("expected a non-empty unit expression")
    return _LocalcasUnitParser(normalized).parse()


_localcas_unit_symbol_state = {
    "symbols": {},
    "symbol_ids": {},
}


def _localcas_unit_symbol(uid):
    metadata = _localcas_unit_metadata(uid)
    if metadata is None:
        raise ValueError("unknown unit `%s`" % uid)
    symbols = _localcas_unit_symbol_state["symbols"]
    if uid not in symbols:
        name = "__localcas_unit_%s__" % uid
        symbol = _sage_SR.var(name, domain="positive")
        symbols[uid] = symbol
        _localcas_unit_symbol_state["symbol_ids"][name] = uid
    return symbols[uid]


def _localcas_unit_variable_id(variable):
    try:
        name = str(variable)
    except Exception:
        return None
    if not name.startswith("__localcas_unit_") or not name.endswith("__"):
        return None
    uid = name[len("__localcas_unit_"):-2]
    if _localcas_unit_metadata(uid) is not None:
        _localcas_unit_symbol_state["symbol_ids"][name] = uid
        return uid
    return None


def _localcas_is_unit_variable(variable):
    return _localcas_unit_variable_id(variable) is not None


def _localcas_filter_unit_variables(variables):
    return tuple(
        variable
        for variable in variables
        if not _localcas_is_unit_variable(variable)
    )


def _localcas_scalar_is_zero(scalar):
    if isinstance(scalar, bool):
        return False
    try:
        comparison = scalar == 0
    except Exception:
        return False
    if isinstance(comparison, bool):
        return comparison
    try:
        return bool(comparison)
    except Exception:
        return False


def _localcas_units_have_affine(units):
    return any(
        _localcas_unit_metadata(uid)["affine"] is not None
        for uid in units
    )


class _LocalcasZeroQuantity:
    """Scalar-zero quantity carrying unit exponents.

    Sage simplifies `0 * unit_symbol` to `0`, so zeros are represented
    explicitly to preserve dimension information through conversion/addition.
    """

    def __init__(self, units):
        self.units = {
            uid: Fraction(exponent)
            for uid, exponent in units.items()
            if exponent
        }

    def _zero_with_units(self, units):
        if not units:
            return _sage_QQ(0)
        return _LocalcasZeroQuantity(units)

    @staticmethod
    def _other_units_and_scalar(other):
        if isinstance(other, _LocalcasZeroQuantity):
            return _sage_QQ(0), dict(other.units)
        if isinstance(other, _LocalcasAffineQuantity):
            return _sage_QQ(0), {"K": Fraction(1)}
        kind = _localcas_numeric_kind(other)
        if kind is not None:
            raise ValueError(
                "unit arithmetic expects scalar operands, got %s." % kind
            )
        if _localcas_contains_unit_variables(other):
            scalar, units = _localcas_decompose_units(other)
            return scalar, units
        return other, {}

    def __mul__(self, other):
        _other_scalar, other_units = self._other_units_and_scalar(other)
        return self._zero_with_units(
            _localcas_units_map_add(self.units, other_units, 1)
        )

    def __rmul__(self, other):
        return self.__mul__(other)

    def __truediv__(self, other):
        if isinstance(other, _LocalcasZeroQuantity):
            raise ValueError("division by a zero quantity is not defined.")
        if isinstance(other, _LocalcasAffineQuantity):
            other_scalar = other.kelvin()
            other_units = {"K": Fraction(1)}
        else:
            kind = _localcas_numeric_kind(other)
            if kind is not None:
                raise ValueError(
                    "unit arithmetic expects scalar operands, got %s." % kind
                )
            if _localcas_contains_unit_variables(other):
                other_scalar, other_units = _localcas_decompose_units(other)
            else:
                other_scalar, other_units = other, {}
        if _localcas_scalar_is_zero(other_scalar):
            raise ValueError("division by a zero quantity is not defined.")
        return self._zero_with_units(
            _localcas_units_map_add(self.units, other_units, -1)
        )

    def __rtruediv__(self, other):
        raise ValueError("division by a zero quantity is not defined.")

    def __pow__(self, exponent):
        if isinstance(exponent, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)):
            raise ValueError("unit exponents must be rational numbers")
        if _localcas_contains_unit_variables(exponent):
            raise ValueError("unit exponents must be rational numbers")
        exponent_qq = _localcas_rational_exponent(exponent)
        if exponent_qq == 0:
            return _sage_QQ(1)
        if exponent_qq < 0:
            raise ValueError(
                "cannot raise a zero quantity to a negative power."
            )
        exponent_fraction = Fraction(
            int(exponent_qq.numerator()), int(exponent_qq.denominator())
        )
        return self._zero_with_units(
            {
                uid: power * exponent_fraction
                for uid, power in self.units.items()
                if power * exponent_fraction
            }
        )

    def __neg__(self):
        return _LocalcasZeroQuantity(self.units)

    def __add__(self, other):
        return _localcas_unit_add_sub(self, other, "add")

    def __radd__(self, other):
        return _localcas_unit_add_sub(other, self, "add")

    def __sub__(self, other):
        return _localcas_unit_add_sub(self, other, "sub")

    def __rsub__(self, other):
        return _localcas_unit_add_sub(other, self, "sub")

    def __str__(self):
        return _localcas_format_units_quantity_text(
            _sage_QQ(0), self.units
        )[1]

    __repr__ = __str__


class _LocalcasAffineQuantity:
    """Absolute temperature conversion result in an affine display unit.

    Stores the value in the requested display unit (°C/°F) and normalizes to
    Kelvin for multiplication, division, powers, addition, and conversion.
    """

    def __init__(self, scalar, uid):
        metadata = _localcas_unit_metadata(uid)
        if metadata is None or metadata["affine"] is None:
            raise ValueError("unknown affine temperature unit `%s`" % uid)
        self.scalar = scalar
        self.uid = uid

    def kelvin(self):
        scale, offset = _localcas_unit_metadata(self.uid)["affine"]
        return self.scalar * scale + offset

    @staticmethod
    def _other_units_and_scalar(other):
        if isinstance(other, _LocalcasAffineQuantity):
            return other.kelvin(), {"K": Fraction(1)}
        if isinstance(other, _LocalcasZeroQuantity):
            return _sage_QQ(0), dict(other.units)
        kind = _localcas_numeric_kind(other)
        if kind is not None:
            raise ValueError(
                "unit arithmetic expects scalar operands, got %s." % kind
            )
        if _localcas_contains_unit_variables(other):
            scalar, units = _localcas_decompose_units(other)
            return scalar, units
        return other, {}

    def __mul__(self, other):
        other_scalar, other_units = self._other_units_and_scalar(other)
        result_scalar = self.kelvin() * other_scalar
        result_units = _localcas_units_map_add(
            {"K": Fraction(1)}, other_units, 1
        )
        return _localcas_attach_units(result_scalar, result_units)

    def __rmul__(self, other):
        return self.__mul__(other)

    def __truediv__(self, other):
        other_scalar, other_units = self._other_units_and_scalar(other)
        if _localcas_scalar_is_zero(other_scalar):
            raise ValueError("division by zero in unit arithmetic.")
        result_scalar = self.kelvin() / other_scalar
        result_units = _localcas_units_map_add(
            {"K": Fraction(1)}, other_units, -1
        )
        return _localcas_attach_units(result_scalar, result_units)

    def __rtruediv__(self, other):
        other_scalar, other_units = self._other_units_and_scalar(other)
        base = self.kelvin()
        if _localcas_scalar_is_zero(base):
            raise ValueError("division by a zero temperature quantity.")
        result_scalar = other_scalar / base
        result_units = _localcas_units_map_add(
            other_units, {"K": Fraction(1)}, -1
        )
        return _localcas_attach_units(result_scalar, result_units)

    def __pow__(self, exponent):
        if isinstance(exponent, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)):
            raise ValueError("unit exponents must be rational numbers")
        if _localcas_contains_unit_variables(exponent):
            raise ValueError("unit exponents must be rational numbers")
        exponent_qq = _localcas_rational_exponent(exponent)
        exponent_fraction = Fraction(
            int(exponent_qq.numerator()), int(exponent_qq.denominator())
        )
        if not exponent_fraction:
            return _sage_QQ(1)
        base = self.kelvin()
        if exponent_fraction < 0 and _localcas_scalar_is_zero(base):
            raise ValueError(
                "cannot raise a zero temperature quantity to a negative power."
            )
        scalar = _sage_SR(base) ** exponent_qq
        return _localcas_attach_units(scalar, {"K": exponent_fraction})

    def __neg__(self):
        return _localcas_attach_units(
            -self.kelvin(), {"K": Fraction(1)}
        )

    def __add__(self, other):
        return _localcas_unit_add_sub(self, other, "add")

    def __radd__(self, other):
        return _localcas_unit_add_sub(other, self, "add")

    def __sub__(self, other):
        return _localcas_unit_add_sub(self, other, "sub")

    def __rsub__(self, other):
        return _localcas_unit_add_sub(other, self, "sub")

    def __str__(self):
        return _localcas_format_units_quantity_text(
            self.scalar, {self.uid: Fraction(1)}
        )[1]

    __repr__ = __str__


def _localcas_contains_unit_variables(value):
    if isinstance(
        value, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)
    ):
        return True
    try:
        variables = value.variables()
    except (AttributeError, TypeError):
        return False
    for variable in variables:
        if _localcas_is_unit_variable(variable):
            return True
    return False


def _localcas_units_dimension(units):
    dimension = [Fraction(0)] * 7
    for uid, exponent in units.items():
        metadata = _localcas_unit_metadata(uid)
        if metadata is None:
            raise ValueError("unknown unit `%s`" % uid)
        for index, component in enumerate(metadata["dim"]):
            if component:
                dimension[index] += component * exponent
    return tuple(dimension)


def _localcas_dimension_text(dimension):
    parts = []
    for index, component in enumerate(dimension):
        if not component:
            continue
        name = _LOCALCAS_BASE_DIMENSION_NAMES[index]
        if component == 1:
            parts.append(name)
        elif component.denominator == 1:
            parts.append("%s^%d" % (name, component.numerator))
        else:
            parts.append(
                "%s^(%d/%d)"
                % (name, component.numerator, component.denominator)
            )
    return " ".join(parts) if parts else "dimensionless"


def _localcas_base_units_for_dimension(dimension):
    units = {}
    for uid, index in _LOCALCAS_BASE_DISPLAY_DIMENSIONS:
        if dimension[index] != 0:
            units[uid] = dimension[index]
    return units


def _localcas_units_base_factor(units):
    factor = _sage_QQ(1)
    for uid, exponent in units.items():
        metadata = _localcas_unit_metadata(uid)
        if metadata is None:
            raise ValueError("unknown unit `%s`" % uid)
        if metadata["affine"] is not None:
            raise ValueError(
                "affine temperature units cannot be combined with other units"
            )
        unit_factor = metadata["factor"]
        if exponent.denominator == 1:
            factor = factor * (unit_factor ** int(exponent.numerator))
        else:
            factor = factor * (
                _sage_SR(unit_factor) ** _localcas_qq_from_fraction(exponent)
            )
    return factor


def _localcas_units_base_scalar(scalar, units):
    affine_entries = [
        (uid, exponent)
        for uid, exponent in units.items()
        if _localcas_unit_metadata(uid)["affine"] is not None
    ]
    if affine_entries:
        if len(units) != 1 or affine_entries[0][1] != 1:
            raise ValueError(
                "affine temperature units cannot be combined with other units "
                "or raised to a power"
            )
        uid, _exponent = affine_entries[0]
        scale, offset = _localcas_unit_metadata(uid)["affine"]
        return scalar * scale + offset
    return scalar * _localcas_units_base_factor(units)


def _localcas_units_map_add(left, right, sign=1):
    result = dict(left)
    for uid, exponent in right.items():
        combined = result.get(uid, Fraction(0)) + sign * exponent
        if combined:
            result[uid] = combined
        elif uid in result:
            del result[uid]
    return result


def _localcas_operator_name(expr):
    try:
        operator_function = expr.operator()
    except Exception:
        return None
    if operator_function is None:
        return None
    name = getattr(operator_function, "__name__", None)
    if name:
        return name
    return str(operator_function)


def _localcas_rational_exponent(expr):
    if isinstance(expr, _sage_Integer):
        return _sage_QQ(expr)
    if isinstance(expr, _SageRational):
        return _sage_QQ(expr)
    try:
        if expr.variables():
            raise ValueError("unit exponents must be rational numbers")
    except AttributeError:
        pass
    except TypeError:
        pass
    try:
        pyobject = expr.pyobject()
    except Exception:
        pyobject = expr
    if isinstance(pyobject, _SageRational):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, _sage_Integer):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, int) and not isinstance(pyobject, bool):
        return _sage_QQ(pyobject)
    raise ValueError("unit exponents must be rational numbers")


def _localcas_decompose_units(expr):
    if isinstance(expr, _LocalcasZeroQuantity):
        return _sage_QQ(0), dict(expr.units)
    if isinstance(expr, _LocalcasAffineQuantity):
        return expr.scalar, {expr.uid: Fraction(1)}
    if not _localcas_contains_unit_variables(expr):
        return expr, {}
    if isinstance(expr, (_SageVector, _SageMatrix, list, tuple)):
        raise ValueError(
            "unit operations expect a scalar expression, not a vector or matrix"
        )
    uid = _localcas_unit_variable_id(expr)
    if uid is not None:
        return _sage_QQ(1), {uid: Fraction(1)}
    opname = _localcas_operator_name(expr)
    if opname is None:
        raise ValueError(
            "could not interpret a unit expression containing unit symbols"
        )
    operands = list(expr.operands())
    if opname in ("add_vararg", "add"):
        terms = [_localcas_decompose_units(operand) for operand in operands]
        dimension = None
        total = _sage_QQ(0)
        for scalar, units in terms:
            term_dimension = _localcas_units_dimension(units)
            if dimension is None:
                dimension = term_dimension
            elif term_dimension != dimension:
                raise ValueError(
                    "cannot combine terms with incompatible dimensions (%s vs %s)"
                    % (
                        _localcas_dimension_text(dimension),
                        _localcas_dimension_text(term_dimension),
                    )
                )
            total = total + _localcas_units_base_scalar(scalar, units)
        return total, _localcas_base_units_for_dimension(dimension)
    if opname in ("mul_vararg", "mul"):
        scalar = _sage_QQ(1)
        units = {}
        for operand in operands:
            operand_scalar, operand_units = _localcas_decompose_units(operand)
            if _localcas_units_have_affine(operand_units):
                raise ValueError(
                    "affine temperature units cannot be multiplied or "
                    "divided; convert to kelvin first."
                )
            scalar = scalar * operand_scalar
            units = _localcas_units_map_add(units, operand_units, 1)
        if _localcas_units_have_affine(units):
            raise ValueError(
                "compound units containing affine temperature units are "
                "rejected; convert to kelvin first."
            )
        return scalar, units
    if opname == "neg":
        scalar, units = _localcas_decompose_units(operands[0])
        if _localcas_units_have_affine(units):
            raise ValueError(
                "affine temperature units cannot be negated; convert to "
                "kelvin first."
            )
        return -scalar, units
    if opname == "pow":
        base_scalar, base_units = _localcas_decompose_units(operands[0])
        exponent_qq = _localcas_rational_exponent(operands[1])
        exponent = Fraction(int(exponent_qq.numerator()), int(exponent_qq.denominator()))
        if base_units and _localcas_units_have_affine(base_units):
            raise ValueError(
                "affine temperature units cannot be raised to a power; "
                "convert to kelvin first."
            )
        if base_units:
            scalar = _sage_SR(base_scalar) ** exponent_qq
            units = {
                uid: power * exponent
                for uid, power in base_units.items()
                if power * exponent
            }
            if _localcas_units_have_affine(units):
                raise ValueError(
                    "compound units containing affine temperature units are "
                    "rejected; convert to kelvin first."
                )
            return scalar, units
        return _sage_SR(base_scalar) ** exponent_qq, {}
    raise ValueError(
        "units are only supported in products, quotients, powers, and "
        "compatible sums; cannot apply `%s` with a unit-bearing operand"
        % opname
    )


def _localcas_unit_monomial(units):
    result = _sage_QQ(1)
    for uid in sorted(units, key=_localcas_unit_sort_key):
        exponent = units[uid]
        symbol = _localcas_unit_symbol(uid)
        if exponent == 1:
            result = result * symbol
        elif exponent.denominator == 1:
            result = result * (symbol ** int(exponent.numerator))
        else:
            result = result * (
                symbol ** _localcas_qq_from_fraction(exponent)
            )
    return result


def _localcas_attach_units(scalar, units):
    if not units:
        return scalar
    affine_id = _localcas_validate_affine_units(units, "a quantity")
    if affine_id is not None:
        return _LocalcasAffineQuantity(scalar, affine_id)
    if _localcas_scalar_is_zero(scalar):
        return _LocalcasZeroQuantity(units)
    return scalar * _localcas_unit_monomial(units)


def _localcas_scalar_is_exact_value(value):
    kind = _localcas_numeric_kind(value)
    if kind is not None:
        raise ValueError("expected a scalar value, got %s" % kind)
    if isinstance(value, str):
        raise ValueError("expected a scalar value, got a string")
    return value


def _localcas_exact_scalar(value):
    if isinstance(value, _sage_Integer):
        return _sage_QQ(value)
    if isinstance(value, _SageRational):
        return _sage_QQ(value)
    if isinstance(value, int) and not isinstance(value, bool):
        return _sage_QQ(value)
    if isinstance(value, float):
        return _localcas_exact_from_float(value)
    try:
        variables = value.variables()
    except (AttributeError, TypeError):
        variables = ()
    if variables:
        return value
    try:
        pyobject = value.pyobject()
    except Exception:
        pyobject = value
    if isinstance(pyobject, _SageRational):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, _sage_Integer):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, int) and not isinstance(pyobject, bool):
        return _sage_QQ(pyobject)
    try:
        if getattr(value, "is_real", lambda: False)():
            return _localcas_qq_from_fraction(Fraction(str(value)))
    except Exception:
        pass
    try:
        if getattr(value, "is_numeric", lambda: False)():
            return _sage_QQ(value)
    except Exception:
        pass
    return value


def _localcas_validate_affine_units(units, context):
    affine_ids = [
        uid
        for uid in units
        if _localcas_unit_metadata(uid)["affine"] is not None
    ]
    if not affine_ids:
        return None
    if len(units) != 1 or units[affine_ids[0]] != 1:
        raise ValueError(
            "affine temperature units cannot be combined with other units or "
            "raised to a power in %s; use a single °C or °F temperature."
            % context
        )
    return affine_ids[0]


def __localcas_quantity__(value, unit):
    _localcas_scalar_is_exact_value(value)
    if not isinstance(unit, str):
        raise ValueError("unit must be a string unit expression")
    units = _localcas_parse_unit_expr(unit)
    if not units:
        raise ValueError("expected a non-empty unit expression")
    affine_id = _localcas_validate_affine_units(units, "a quantity")
    if affine_id is not None:
        exact = _localcas_exact_scalar(value)
        scale, offset = _localcas_unit_metadata(affine_id)["affine"]
        kelvin = exact * scale + offset
        return _localcas_attach_units(kelvin, {"K": Fraction(1)})
    exact = _localcas_exact_scalar(value)
    return _localcas_attach_units(exact, units)


def __localcas_unit__(unit):
    if not isinstance(unit, str):
        raise ValueError("unit must be a string unit expression")
    return __localcas_quantity__(_sage_Integer(1), unit)


def _localcas_quantity_description_text(scalar, units):
    if not units:
        scalar_text, _latex = _localcas_format_scalar(scalar)
        return scalar_text
    if _localcas_scalar_is_one(scalar):
        return _localcas_format_unit_text(units)
    scalar_text, _latex = _localcas_format_scalar(scalar)
    return "%s %s" % (scalar_text, _localcas_format_unit_text(units))


def __localcas_convert__(expr, target):
    _localcas_scalar_is_exact_value(expr)
    if not isinstance(target, str) or not target.strip():
        raise ValueError(
            "conversion target must be a non-empty unit expression or `base`"
        )
    target_text = target.strip()
    scalar, units = _localcas_decompose_units(expr)
    source_dimension = _localcas_units_dimension(units)
    source_base = _localcas_units_base_scalar(scalar, units)
    if target_text == "base":
        base_units = _localcas_base_units_for_dimension(source_dimension)
        return _localcas_attach_units(source_base, base_units)
    target_units = _localcas_parse_unit_expr(target_text)
    if not target_units:
        raise ValueError(
            "conversion target must name a unit expression or `base`"
        )
    affine_id = _localcas_validate_affine_units(
        target_units, "a conversion target"
    )
    target_dimension = _localcas_units_dimension(target_units)
    if target_dimension != source_dimension:
        raise ValueError(
            "cannot convert %s to %s: incompatible dimensions (%s vs %s)."
            % (
                _localcas_quantity_description_text(scalar, units),
                target_text,
                _localcas_dimension_text(source_dimension),
                _localcas_dimension_text(target_dimension),
            )
        )
    if affine_id is not None:
        scale, offset = _localcas_unit_metadata(affine_id)["affine"]
        coefficient = (source_base - offset) / scale
        return _LocalcasAffineQuantity(coefficient, affine_id)
    target_factor = _localcas_units_base_factor(target_units)
    coefficient = source_base / target_factor
    return _localcas_attach_units(coefficient, target_units)


def _localcas_unit_add_sub(lhs, rhs, op):
    if not (
        _localcas_contains_unit_variables(lhs)
        or _localcas_contains_unit_variables(rhs)
    ):
        return lhs + rhs if op == "add" else lhs - rhs
    for value, side in ((lhs, "first"), (rhs, "second")):
        kind = _localcas_numeric_kind(value)
        if kind is not None:
            raise ValueError(
                "addition/subtraction with units expects scalar quantities, "
                "got %s for the %s argument." % (kind, side)
            )
    lhs_scalar, lhs_units = _localcas_decompose_units(lhs)
    rhs_scalar, rhs_units = _localcas_decompose_units(rhs)
    lhs_dimension = _localcas_units_dimension(lhs_units)
    rhs_dimension = _localcas_units_dimension(rhs_units)
    if lhs_dimension != rhs_dimension:
        verb = "add" if op == "add" else "subtract"
        raise ValueError(
            "cannot %s %s and %s: incompatible dimensions (%s vs %s)."
            % (
                verb,
                _localcas_quantity_description_text(lhs_scalar, lhs_units),
                _localcas_quantity_description_text(rhs_scalar, rhs_units),
                _localcas_dimension_text(lhs_dimension),
                _localcas_dimension_text(rhs_dimension),
            )
        )
    lhs_base = _localcas_units_base_scalar(lhs_scalar, lhs_units)
    rhs_base = _localcas_units_base_scalar(rhs_scalar, rhs_units)
    result = lhs_base + rhs_base if op == "add" else lhs_base - rhs_base
    base_units = _localcas_base_units_for_dimension(lhs_dimension)
    return _localcas_attach_units(result, base_units)

