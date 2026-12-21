def _localcas_solve_auto(equation):
    """Session-aware single-argument friendly solve.

    Requires exactly one free symbolic variable so multivariate equations
    produce a friendly diagnostic instead of Sage's parametric `r1` output.
    Declared symbolic constants and unit variables are excluded from unknowns.
    """
    try:
        variables = [
            variable
            for variable in _localcas_filter_unit_variables(equation.variables())
            if str(variable) not in _SYMBOLIC_CONSTANTS
        ]
    except Exception:
        variables = ()
    if len(variables) != 1:
        names = sorted(str(variable) for variable in variables)
        if names:
            detail = "found %d free variables (%s)" % (
                len(names),
                ", ".join(names),
            )
        else:
            detail = "found no free variables"
        raise ValueError(
            "solve(...) with one argument needs exactly one free variable; "
            "%s. Pass the variable explicitly, e.g. solve(equation, x), or "
            "use solve([equations], [variables]) for a system." % detail
        )
    return _sage_solve(equation, variables[0])


def _localcas_solve_one(*args):
    """Validate the friendly solve(equation, variable) form.

    Rejects assigned vectors/matrices/lists and non-variable second arguments
    with a friendly diagnostic instead of Sage's raw TypeError.
    """
    if len(args) != 2:
        raise ValueError(
            "solve(equation, variable) expects 2 arguments, got %d." % len(args)
        )
    equation, variable = args
    try:
        is_equation = equation.operator() == operator.eq
    except Exception:
        is_equation = False
    if not is_equation:
        raise ValueError(
            "solve(equation, variable) expects an equation with `=` or `==`, e.g. "
            "solve(x^2 = 4, x) or solve([equations], [variables]) for a system."
        )
    if isinstance(variable, _SageVector):
        problem = "a vector"
    elif isinstance(variable, _SageMatrix):
        problem = "a matrix"
    elif isinstance(variable, (list, tuple)):
        problem = "a list"
    elif not _localcas_is_coordinate(variable):
        problem = "a %s value" % type(variable).__name__
    else:
        problem = None
    if problem is not None:
        raise ValueError(
            "solve(equation, variable) expects a single variable, not %s. "
            "Use solve(equation, variable) for one equation or "
            "solve([equations], [variables]) for a system." % problem
        )
    try:
        return _sage_solve(equation, variable)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "solve(equation, variable) could not solve this equation: %s. "
            "Check the equation and variable." % detail
        )


def _localcas_taylor_auto(expr):
    """Session-aware single-argument friendly taylor (Maclaurin, degree 3).

    Requires exactly one free symbolic variable so multivariate expressions
    produce a friendly diagnostic instead of an arbitrary expansion variable.
    """
    try:
        variables = _localcas_filter_unit_variables(expr.variables())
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


def _localcas_numeric_kind(value):
    """Describe non-scalar numeric helper arguments for friendly errors."""
    if isinstance(value, _SageVector):
        return "a vector"
    if isinstance(value, _SageMatrix):
        return "a matrix"
    if isinstance(value, (list, tuple)):
        return "a list"
    try:
        if value.operator() == operator.eq:
            return "an equation"
    except Exception:
        pass
    return None


def _localcas_numerics_operand(value, call, position, allow_equation=False):
    kind = _localcas_numeric_kind(value)
    if kind is None:
        return value
    if allow_equation and kind == "an equation":
        return value
    raise ValueError(
        "%s expects a scalar expression for %s, got %s."
        % (call, position, kind)
    )


def _localcas_gamma(*args):
    """Call Sage's gamma function with friendly arity/type validation."""
    if len(args) != 1:
        raise ValueError("gamma(x) expects 1 argument, got %d." % len(args))
    value = args[0]
    kind = _localcas_numeric_kind(value)
    if kind is not None:
        raise ValueError("gamma(x) expects a scalar argument, got %s." % kind)
    try:
        return _sage_gamma(value)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "gamma(x) could not evaluate this argument: %s. Check that it is a "
            "valid scalar argument." % detail
        ) from exc


def _localcas_multinomial(*parts):
    """Call Sage's multinomial with friendly validation and error messages."""
    if len(parts) < 2:
        raise ValueError(
            "multinomial(...) expects at least 2 parts, got %d." % len(parts)
        )
    for index, part in enumerate(parts, start=1):
        kind = _localcas_numeric_kind(part)
        if kind is not None:
            raise ValueError(
                "multinomial(...) expects scalar parts, but part %d is %s."
                % (index, kind)
            )
    try:
        return _sage_multinomial(*parts)
    except TypeError as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "multinomial(...) could not evaluate these parts: %s. Use numeric "
            "parts (nonnegative integers); for two symbolic parts use binomial "
            "binom(n, k) for a binomial coefficient." % detail
        ) from exc
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "multinomial(...) could not evaluate these parts: %s. Use numeric "
            "parts (nonnegative integers)." % detail
        ) from exc


def _localcas_scalar_argument_error(kind):
    return ValueError(
        "this operation expects scalar arguments, got %s; factorial and "
        "combinatorics helpers accept scalar values." % kind
    )


def _localcas_scalar_callable(name, function):
    """Wrap a Sage combinatorics callable to reject runtime non-scalars."""

    def call(*args):
        for value in args:
            kind = _localcas_numeric_kind(value)
            if kind is not None:
                raise ValueError(
                    "%s(...) expects scalar arguments, got %s." % (name, kind)
                )
        return function(*args)

    return call


def _localcas_var_declaration_names(code):
    """Extract symbolic names declared by `var('name')` calls in code."""
    if not isinstance(code, str):
        return set()
    names = set()
    for call in _VAR_DECLARATION.finditer(code):
        for name in _QUOTED_VARIABLE_NAME.findall(call.group(1)):
            names.add(name)
    return names


def _localcas_symbolic_variable_matches(value, name):
    try:
        return bool(value.is_symbol()) and str(value) == name
    except (AttributeError, TypeError):
        return False


def _localcas_record_var_declarations(code):
    for name in _localcas_var_declaration_names(code):
        value = _NS.get(name)
        if _localcas_symbolic_variable_matches(value, name):
            _SYMBOLIC_CONSTANTS.add(name)


def _localcas_prune_symbolic_constants():
    for name in list(_SYMBOLIC_CONSTANTS):
        value = _NS.get(name)
        if not _localcas_symbolic_variable_matches(value, name):
            _SYMBOLIC_CONSTANTS.discard(name)


def _localcas_numeric_free_variables(value):
    """Free symbolic variables of an expression or both equation sides."""
    variables = []
    try:
        is_equation = value.operator() == operator.eq
    except Exception:
        is_equation = False
    sources = [value.lhs(), value.rhs()] if is_equation else [value]
    for source in sources:
        try:
            source_variables = source.variables()
        except (AttributeError, TypeError):
            source_variables = ()
        for variable in source_variables:
            if _localcas_is_unit_variable(variable):
                continue
            if all(str(variable) != str(existing) for existing in variables):
                variables.append(variable)
    return variables


def _localcas_effective_free_variables(value, variable_name):
    """Free variables excluding declared constants (except the binding itself)."""
    variables = []
    for variable in _localcas_numeric_free_variables(value):
        name = str(variable)
        if name == variable_name or name not in _SYMBOLIC_CONSTANTS:
            variables.append(variable)
    return variables


def _localcas_require_bound_variable(value, variable_name, call, subject, allow_constant):
    variables = _localcas_effective_free_variables(value, variable_name)
    names = sorted(str(variable) for variable in variables)
    if names == [variable_name]:
        return
    if not names and allow_constant:
        return
    if not names:
        raise ValueError(
            "%s(...) declared variable '%s' must appear in the %s, but found "
            "no free variables. Write an expression involving %s, e.g. "
            "%s(..., %s=0.7)."
            % (call, variable_name, subject, variable_name, call, variable_name)
        )
    found = ", ".join(names)
    raise ValueError(
        "%s(...) declared variable '%s' does not match the free variables "
        "found in the %s: found %s. Use the variable that appears in the %s, "
        "e.g. %s(..., x=...)."
        % (call, variable_name, subject, found, subject, call)
    )


def _localcas_require_variable_name(variable_name, call):
    if not isinstance(variable_name, str) or not variable_name.isidentifier():
        raise ValueError(
            "%s(...) expects a variable name string for its declared variable, "
            "e.g. 'x'." % call
        )


def _localcas_nint(*args):
    """Numerical definite integral; returns the value only (error discarded)."""
    if len(args) != 4:
        raise ValueError(
            "nint(expr, x=a..b) expects 4 lowered arguments, got %d."
            % len(args)
        )
    integrand, variable_name, lower, upper = args
    _localcas_require_variable_name(variable_name, "nint")
    _localcas_numerics_operand(integrand, "nint", "the integrand")
    _localcas_numerics_operand(lower, "nint", "the lower bound")
    _localcas_numerics_operand(upper, "nint", "the upper bound")
    _localcas_require_bound_variable(
        integrand, variable_name, "nint", "integrand", allow_constant=True
    )
    try:
        result = _sage_numerical_integral(integrand, lower, upper)
        return result[0]
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "nint(...) could not numerically integrate this expression over "
            "the given bounds: %s. Check that the integrand has exactly one "
            "free variable and that the bounds are numeric (inf/-inf allowed)."
            % detail
        ) from exc


def _localcas_find_root(*args):
    """Bracketed numerical root of an expression or equation."""
    if len(args) != 4:
        raise ValueError(
            "find_root(expr, x=a..b) expects 4 lowered arguments, got %d."
            % len(args)
        )
    expression, variable_name, lower, upper = args
    _localcas_require_variable_name(variable_name, "find_root")
    _localcas_numerics_operand(
        expression, "find_root", "the expression or equation", allow_equation=True
    )
    _localcas_numerics_operand(lower, "find_root", "the lower bound")
    _localcas_numerics_operand(upper, "find_root", "the upper bound")
    _localcas_require_bound_variable(
        expression, variable_name, "find_root", "expression", allow_constant=False
    )
    try:
        return _sage_find_root(expression, lower, upper)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "find_root(...) could not find a root in the given bracket: %s. "
            "Check that the expression changes sign between the bounds and "
            "uses a single free variable." % detail
        ) from exc


def _localcas_nsolve(*args):
    """Numerical equation solve from a starting guess using SymPy's nsolve."""
    if len(args) != 3:
        raise ValueError(
            "nsolve(equation, x=guess) expects 3 lowered arguments, got %d."
            % len(args)
        )
    equation, variable_name, guess = args
    _localcas_require_variable_name(variable_name, "nsolve")
    try:
        is_equation = equation.operator() == operator.eq
    except Exception:
        is_equation = False
    if not is_equation:
        raise ValueError(
            "nsolve(equation, x=guess) expects an equation with `=` or `==`, e.g. "
            "nsolve(cos(x) = x, x=0.7)."
        )
    _localcas_require_bound_variable(
        equation, variable_name, "nsolve", "equation", allow_constant=False
    )
    guess_kind = _localcas_numeric_kind(guess)
    if guess_kind is not None:
        raise ValueError(
            "nsolve(equation, x=guess) expects a numeric starting guess, got %s."
            % guess_kind
        )
    try:
        numeric_guess = float(guess)
    except Exception as exc:
        raise ValueError(
            "nsolve(equation, x=guess) expects a numeric starting guess, e.g. "
            "x=0.7."
        ) from exc
    try:
        import sympy
    except Exception as exc:
        raise ValueError(
            "nsolve(...) requires SymPy, which is not available in this Sage "
            "Python environment: %s" % (str(exc) or type(exc).__name__)
        ) from exc
    try:
        difference = equation.lhs() - equation.rhs()
    except Exception as exc:
        raise ValueError(
            "nsolve(...) could not extract the equation sides: %s"
            % (str(exc) or type(exc).__name__)
        ) from exc
    symbol = sympy.Symbol(variable_name)
    try:
        try:
            sympy_expression = difference._sympy_()
        except Exception:
            sympy_expression = sympy.sympify(
                str(difference), locals={variable_name: symbol}
            )
    except Exception as exc:
        raise ValueError(
            "nsolve(...) could not convert this equation to SymPy: %s. Check "
            "that the equation uses supported functions of %s."
            % (str(exc) or type(exc).__name__, variable_name)
        ) from exc
    try:
        solution = sympy.nsolve(sympy_expression, symbol, numeric_guess)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "nsolve(...) could not find a root starting from %s for %s: %s. "
            "Try a different starting guess or check the equation."
            % (numeric_guess, variable_name, detail)
        ) from exc
    try:
        return _sage_SR(str(solution))
    except Exception as exc:
        raise ValueError(
            "nsolve(...) produced a result that could not be converted to a "
            "Sage numeric value: %s" % (str(exc) or type(exc).__name__)
        ) from exc


