class _LocalcasSolutions:
    def __init__(self, solutions):
        self.solutions = list(solutions)

    def __iter__(self):
        return iter(self.solutions)

    def __len__(self):
        return len(self.solutions)

    def __getitem__(self, index):
        return self.solutions[index]

    def __str__(self):
        rendered = [
            ", ".join(
                "%s = %s"
                % (variable, _localcas_format_expression_text(value))
                for variable, value in pairs
            )
            for pairs in self.solutions
        ]
        if len(rendered) == 1:
            return rendered[0]
        return "{" + "; ".join(rendered) + "}"

    def to_latex(self):
        rendered = [
            ",\\ ".join(
                "%s = %s"
                % (
                    _sage_latex(variable),
                    _localcas_format_expression_latex(value),
                )
                for variable, value in pairs
            )
            for pairs in self.solutions
        ]
        if len(rendered) == 1:
            return rendered[0]
        return "\\left\\{" + ";\\ ".join(rendered) + "\\right\\}"


def _localcas_equation_variables(equations):
    variables = []
    for equation in equations:
        try:
            equation_variables = list(equation.variables())
        except Exception:
            equation_variables = []
        for variable in equation_variables:
            if _localcas_is_unit_variable(variable):
                continue
            if all(str(variable) != str(existing) for existing in variables):
                variables.append(variable)
    return variables


def _localcas_validate_equations(equations):
    if isinstance(equations, (_SageVector, _SageMatrix)):
        raise ValueError(
            "solve(...) expects a list of equations such as "
            "[x + y = 3, x - y = 1], not a vector or matrix."
        )
    if not isinstance(equations, (list, tuple)) or not equations:
        raise ValueError(
            "solve(...) expects a non-empty list of equations such as "
            "[x + y = 3, x - y = 1]."
        )
    for equation in equations:
        try:
            is_equation = equation.operator() == operator.eq
        except Exception:
            is_equation = False
        if not is_equation:
            raise ValueError(
                "solve(...) expects a list of equations with `=` or `==`, such as "
                "[x + y = 3, x - y = 1]."
            )
    return list(equations)


def _localcas_system_variables(variables, equations):
    if variables is None:
        inferred = _localcas_equation_variables(equations)
        if not inferred:
            raise ValueError(
                "solve(...) could not infer the system variables because "
                "the equations have no free variables; pass them explicitly, "
                "e.g. solve([x + y = 3, x - y = 1], [x, y])."
            )
        inferred.sort(key=lambda variable: str(variable))
        return inferred
    if isinstance(variables, _SageVector):
        raw_variables = list(variables)
    elif isinstance(variables, (list, tuple)):
        raw_variables = list(variables)
    elif _localcas_is_coordinate(variables):
        raw_variables = [variables]
    else:
        raise ValueError(
            "solve(...) expects the variables as a list such as [x, y], "
            "got %s." % type(variables).__name__
        )
    if not raw_variables:
        raise ValueError(
            "solve(...) expects at least one variable, e.g. [x, y]."
        )
    seen = set()
    for variable in raw_variables:
        if not _localcas_is_coordinate(variable):
            raise ValueError(
                "solve(...) expects variable names in the list such as "
                "[x, y], got %s." % type(variable).__name__
            )
        name = str(variable)
        if name in seen:
            raise ValueError(
                "solve(...) variables must be distinct; %s is repeated." % name
            )
        seen.add(name)
    mentioned = {
        str(variable) for variable in _localcas_equation_variables(equations)
    }
    for variable in raw_variables:
        name = str(variable)
        if name not in mentioned:
            raise ValueError(
                "solve(...) variable %s does not appear in the equations; "
                "use variables that occur in the system, e.g. [x, y]." % name
            )
    return raw_variables


def _localcas_solve_system(*args):
    if len(args) not in (1, 2):
        raise ValueError(
            "solve(...) expects a list of equations and optionally a "
            "variable list, got %d arguments." % len(args)
        )
    equations = _localcas_validate_equations(args[0])
    variables_arg = args[1] if len(args) == 2 else None
    variable_list = _localcas_system_variables(variables_arg, equations)
    try:
        solutions = _sage_solve(
            equations, variable_list, solution_dict=True
        )
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "solve(...) could not solve this system: %s. Check the "
            "equations and variable list." % detail
        )
    if not solutions:
        raise ValueError(
            "solve(...) found no solution for this system; check that the "
            "equations are consistent and the variable list is correct."
        )
    original_names = {
        str(variable) for variable in _localcas_equation_variables(equations)
    }
    requested_names = {str(variable) for variable in variable_list}
    rendered_solutions = []
    for solution in solutions:
        if not isinstance(solution, dict):
            raise ValueError(
                "solve(...) could not format the system solution; try a "
                "simpler linear system."
            )
        by_name = {str(key): value for key, value in solution.items()}
        for variable in variable_list:
            name = str(variable)
            if name not in by_name:
                raise ValueError(
                    "solve(...) did not determine %s; the system may be "
                    "underdetermined or the variable list may be wrong."
                    % name
                )
        for value in by_name.values():
            for free in _localcas_variables(value):
                free_name = str(free)
                if (
                    free_name not in requested_names
                    and free_name not in original_names
                ):
                    raise ValueError(
                        "solve(...) expected a determined system with a "
                        "unique solution; this system is underdetermined. "
                        "Add equations or reduce the variables."
                    )
        pairs = []
        for variable in variable_list:
            pairs.append((variable, by_name[str(variable)]))
        rendered_solutions.append(pairs)
    return _LocalcasSolutions(rendered_solutions)


def _localcas_complex_unary(name, func, args):
    if len(args) != 1:
        raise ValueError(
            "%s(...) expects exactly 1 argument, found %d." % (name, len(args))
        )
    value = args[0]
    if isinstance(value, (_SageVector, _SageMatrix)):
        raise ValueError(
            "%s(...) expects a scalar expression, not a vector or matrix." % name
        )
    try:
        return func(value)
    except TypeError as exc:
        raise ValueError(
            "%s(...) expects a scalar expression; check the argument type." % name
        ) from exc


def _localcas_conjugate(*args):
    return _localcas_complex_unary("conjugate", _NS["conjugate"], args)


def _localcas_real_part(*args):
    return _localcas_complex_unary("real_part", _NS["real_part"], args)


def _localcas_imag_part(*args):
    return _localcas_complex_unary("imag_part", _NS["imag_part"], args)


def _localcas_arg(*args):
    return _localcas_complex_unary("arg", _NS["arg"], args)


def _localcas_phasor_operand(value, call, position):
    if isinstance(value, _SageVector):
        kind = "a vector"
    elif isinstance(value, _SageMatrix):
        kind = "a matrix"
    elif isinstance(value, (list, tuple)):
        kind = "a list"
    else:
        kind = None
        try:
            if value.operator() == operator.eq:
                kind = "an equation"
        except Exception:
            pass
    if kind is not None:
        raise ValueError(
            "%s(...) expects scalar arguments; %s must be a scalar, not %s."
            % (call, position, kind)
        )
    return value


def _localcas_polar(*args):
    if len(args) != 2:
        raise ValueError(
            "polar(r, theta) expects exactly 2 arguments, found %d." % len(args)
        )
    r, theta = args
    _localcas_phasor_operand(r, "polar", "the radius (first argument)")
    _localcas_phasor_operand(theta, "polar", "the angle (second argument)")
    try:
        return r * _NS["exp"](_NS["I"] * theta)
    except TypeError as exc:
        raise ValueError(
            "polar(...) expects scalar arguments; check the radius and angle types."
        ) from exc


def _localcas_rect(*args):
    if len(args) != 2:
        raise ValueError(
            "rect(r, theta) expects exactly 2 arguments, found %d." % len(args)
        )
    r, theta = args
    _localcas_phasor_operand(r, "rect", "the radius (first argument)")
    _localcas_phasor_operand(theta, "rect", "the angle (second argument)")
    try:
        return r * _NS["cos"](theta) + _NS["I"] * r * _NS["sin"](theta)
    except TypeError as exc:
        raise ValueError(
            "rect(...) expects scalar arguments; check the radius and angle types."
        ) from exc


class _LocalcasOdeSolution:
    def __init__(self, dependent, independent, value):
        self.dependent = dependent
        self.independent = independent
        self.value = value

    def __str__(self):
        return "%s(%s) = %s" % (
            self.dependent,
            self.independent,
            self.value,
        )

    def to_latex(self):
        dep_tex = _sage_latex(_sage_SR.symbol(self.dependent))
        indep_tex = _sage_latex(_sage_SR.symbol(self.independent))
        return "%s\\left(%s\\right) = %s" % (
            dep_tex,
            indep_tex,
            _sage_latex(self.value),
        )


def _localcas_ode_sympy_value(value, sympy, what):
    try:
        if hasattr(value, "_sympy_"):
            return value._sympy_()
        return sympy.sympify(value)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "ode(...) could not convert the %s to SymPy: %s. Check that "
            "the ODE uses supported functions and scalar expressions." % (what, detail)
        ) from exc


def _localcas_sympy_to_sage(expression, sympy):
    replacements = {}
    keyword_names = {}
    for index, symbol in enumerate(
        sorted(expression.free_symbols, key=lambda item: str(item))
    ):
        name = str(symbol)
        if keyword.iskeyword(name):
            temp_name = "__localcas_ode_keyword_%d__" % index
            replacements[symbol] = sympy.Symbol(temp_name)
            keyword_names[temp_name] = name
    prepared = expression.xreplace(replacements) if replacements else expression
    sage_expression = prepared._sage_()
    if keyword_names:
        subs_map = {}
        for temp_name, original in keyword_names.items():
            subs_map[_sage_SR.symbol(temp_name)] = _sage_SR.symbol(original)
        sage_expression = sage_expression.subs(subs_map)
    return sage_expression


def _localcas_ode(*args):
    """Solve a first-order or linear constant-coefficient second-order ODE."""
    if len(args) != 6:
        raise ValueError(
            "ode(...) expects 6 lowered arguments (equation sides, dependent, "
            "independent, order, initial conditions), got %d." % len(args)
        )
    lhs_value, rhs_value, dependent, independent, order, conditions = args
    _localcas_require_variable_name(dependent, "ode")
    _localcas_require_variable_name(independent, "ode")
    if keyword.iskeyword(dependent) or keyword.iskeyword(independent):
        raise ValueError(
            "ode(...) expects ordinary variable names for the dependent and "
            "independent variables, not a Python keyword."
        )
    try:
        order_int = int(order)
    except Exception as exc:
        raise ValueError(
            "ode(...) order must be 1 or 2, got %r." % (order,)
        ) from exc
    if order != order_int or order_int not in (1, 2):
        raise ValueError(
            "ode(...) supports only first- and second-order ODEs; got order %s."
            % (order,)
        )
    if not isinstance(conditions, (list, tuple)):
        raise ValueError(
            "ode(...) initial conditions must be a list of (order, point, value) "
            "entries, got %s." % type(conditions).__name__
        )
    condition_entries = []
    for entry in conditions:
        if not isinstance(entry, (list, tuple)) or len(entry) != 3:
            raise ValueError(
                "ode(...) initial conditions must be (order, point, value) "
                "triples; got %r." % (entry,)
            )
        condition_entries.append(tuple(entry))
    if condition_entries and len(condition_entries) != order_int:
        ordinal = "first" if order_int == 1 else "second"
        raise ValueError(
            "ode(...) expects %d initial condition%s for a %s-order ODE, found %d."
            % (
                order_int,
                "" if order_int == 1 else "s",
                ordinal,
                len(condition_entries),
            )
        )
    seen_derivative_orders = set()
    for entry in condition_entries:
        raw_order = entry[0]
        try:
            ic_order = int(raw_order)
        except Exception as exc:
            raise ValueError(
                "ode(...) initial condition derivative order must be an integer, "
                "got %r." % (raw_order,)
            ) from exc
        if raw_order != ic_order or ic_order < 0 or ic_order >= order_int:
            raise ValueError(
                "ode(...) initial condition derivative order must be lower than "
                "the ODE order %d; got %r." % (order_int, raw_order)
            )
        if ic_order in seen_derivative_orders:
            raise ValueError(
                "ode(...) initial conditions must include one condition for each "
                "derivative order below %d; derivative order %d is repeated."
                % (order_int, ic_order)
            )
        seen_derivative_orders.add(ic_order)
    if condition_entries and seen_derivative_orders != set(range(order_int)):
        raise ValueError(
            "ode(...) initial conditions for a %d-order ODE must include one "
            "condition for each derivative order 0..%d."
            % (order_int, order_int - 1)
        )

    try:
        import sympy
    except Exception as exc:
        raise ValueError(
            "ode(...) requires SymPy, which is not available in this Sage Python "
            "environment: %s" % (str(exc) or type(exc).__name__)
        ) from exc

    lhs = _localcas_ode_sympy_value(lhs_value, sympy, "equation")
    rhs = _localcas_ode_sympy_value(rhs_value, sympy, "equation")
    marker0 = sympy.Symbol("__localcas_ode_y0__")
    marker1 = sympy.Symbol("__localcas_ode_y1__")
    marker2 = sympy.Symbol("__localcas_ode_y2__")
    expression = sympy.expand(lhs - rhs)
    try:
        poly = sympy.Poly(expression, marker0, marker1, marker2)
    except Exception as exc:
        raise ValueError(
            "ode(...) only supports linear ODEs: nonlinear terms in the "
            "dependent function or its derivatives are not supported. "
            "Supported: first-order linear ODEs and linear constant-coefficient "
            "second-order ODEs."
        ) from exc
    if poly.total_degree() > 1:
        raise ValueError(
            "ode(...) only supports linear ODEs: nonlinear terms in the "
            "dependent function or its derivatives are not supported. "
            "Supported: first-order linear ODEs and linear constant-coefficient "
            "second-order ODEs."
        )
    independent_symbol = sympy.Symbol(independent)
    if order_int == 2:
        for marker, label in (
            (marker2, "y''"),
            (marker1, "y'"),
            (marker0, "y"),
        ):
            try:
                coefficient = sympy.simplify(poly.coeff_monomial(marker))
            except Exception:
                coefficient = 0
            if coefficient != 0 and coefficient.has(independent_symbol):
                raise ValueError(
                    "ode(...) only supports linear constant-coefficient "
                    "second-order ODEs; the coefficient of %s depends on `%s`."
                    % (label, independent)
                )

    dependent_function = sympy.Function(dependent)(independent_symbol)
    derivative1 = sympy.diff(dependent_function, independent_symbol)
    derivative2 = sympy.diff(dependent_function, independent_symbol, 2)
    substitutions = {
        marker0: dependent_function,
        marker1: derivative1,
        marker2: derivative2,
    }
    lhs_sympy = lhs.subs(substitutions)
    rhs_sympy = rhs.subs(substitutions)
    equation = sympy.Eq(lhs_sympy, rhs_sympy)
    ics = {}
    for ic_order, point, value in condition_entries:
        point_sympy = _localcas_ode_sympy_value(point, sympy, "initial-condition point")
        value_sympy = _localcas_ode_sympy_value(value, sympy, "initial-condition value")
        if ic_order == 0:
            key = dependent_function.subs(independent_symbol, point_sympy)
        else:
            key = derivative1.subs(independent_symbol, point_sympy)
        if key in ics:
            raise ValueError(
                "ode(...) has duplicate initial conditions for the same point and "
                "derivative order."
            )
        ics[key] = value_sympy

    try:
        if ics:
            solution = sympy.dsolve(equation, dependent_function, ics=ics)
        else:
            solution = sympy.dsolve(equation, dependent_function)
    except Exception as exc:
        detail = str(exc).strip() or type(exc).__name__
        raise ValueError(
            "ode(...) could not solve this differential equation: %s. Supported: "
            "first-order linear ODEs and linear constant-coefficient second-order "
            "ODEs (order 1 or 2). Check the equation and initial conditions."
            % detail
        ) from exc
    if isinstance(solution, (list, tuple)):
        if len(solution) != 1:
            raise ValueError(
                "ode(...) did not produce a single differential equation solution."
            )
        solution = solution[0]
    if isinstance(solution, sympy.Eq):
        rhs_sympy = solution.rhs
    else:
        rhs_sympy = solution
    try:
        rhs_sympy = sympy.simplify(rhs_sympy)
    except Exception:
        pass
    if rhs_sympy.has(sympy.I):
        try:
            trig = sympy.trigsimp(rhs_sympy.rewrite(sympy.cos))
            if (
                not trig.has(sympy.I)
                and not trig.has(sympy.sinh)
                and not trig.has(sympy.cosh)
            ):
                rhs_sympy = sympy.simplify(trig)
        except Exception:
            pass
    try:
        sage_rhs = _localcas_sympy_to_sage(rhs_sympy, sympy)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "ode(...) produced a solution that could not be converted to Sage: %s."
            % detail
        ) from exc
    return _LocalcasOdeSolution(dependent, independent, sage_rhs)


_PDE_DOCS_URL = "https://docs.sympy.org/latest/modules/solvers/pde.html"


class _LocalcasPdeSolution:
    def __init__(self, text, latex):
        self.text = text
        self.latex = latex

    def __str__(self):
        return self.text

    def to_latex(self):
        return self.latex


def _localcas_pde_first_order_error(detail=None):
    message = (
        "pde(...) could not solve this PDE: only first-order PDEs are currently "
        "supported. SymPy's pdsolve handles first-order PDEs in two independent "
        "variables; nonlinear or otherwise unsupported equations, higher-order "
        "PDEs, and initial/boundary-value problems are not solved. See %s for the "
        "supported scope, or use raw `sage:` for unsupported forms." % _PDE_DOCS_URL
    )
    if detail:
        message += " " + detail
    return ValueError(message)


def _localcas_pde_sympy_value(value, sympy, what):
    try:
        if hasattr(value, "_sympy_"):
            return value._sympy_()
        return sympy.sympify(value)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "pde(...) could not convert the %s to SymPy: %s. Check that "
            "the PDE uses supported functions and scalar expressions."
            % (what, detail)
        ) from exc


def _localcas_pde_marker_suffix(symbol_name, dependent):
    prefix = "__localcas_pde_"
    if not symbol_name.startswith(prefix):
        return None
    if not symbol_name.endswith("__") or len(symbol_name) <= len(prefix) + 2:
        raise ValueError(
            "pde(...) equation contains an invalid internal marker `%s`."
            % symbol_name
        )
    inner = symbol_name[len(prefix) : -2]
    if inner == dependent:
        return ""
    dep_prefix = dependent + "_"
    if inner.startswith(dep_prefix):
        suffix = inner[len(dep_prefix) :]
        if suffix and all(ch in ("x", "y", "z", "t") for ch in suffix):
            return suffix
    raise ValueError(
        "pde(...) equation references `%s`, but the dependent field is `%s`."
        % (inner, dependent)
    )


def _localcas_pde(*args):
    """Solve a first-order PDE using SymPy's pdsolve."""
    if len(args) != 5:
        raise ValueError(
            "pde(...) expects 5 lowered arguments (left side, right side, "
            "dependent field, independent variables, order), got %d." % len(args)
        )
    lhs_value, rhs_value, dependent, independent, raw_order = args
    if not isinstance(dependent, str) or not dependent.isidentifier():
        raise ValueError(
            "pde(...) expects a dependent field name string such as 'u'."
        )
    if "_" in dependent:
        raise ValueError(
            "pde(...) expects an ordinary dependent field name without `_`, "
            "such as 'u'."
        )
    if not isinstance(independent, (list, tuple)):
        raise ValueError(
            "pde(...) expects independent variables as a list such as "
            "['x', 't'], got %s." % type(independent).__name__
        )
    variables = []
    for variable in independent:
        if not isinstance(variable, str) or not variable.isidentifier():
            raise ValueError(
                "pde(...) expects independent variable names as strings such as "
                "'x'; got %r." % (variable,)
            )
        if variable not in ("x", "y", "z", "t"):
            raise ValueError(
                "pde(...) independent variables must be among x, y, z, t; "
                "got %r." % (variable,)
            )
        variables.append(variable)
    if not variables:
        raise ValueError(
            "pde(...) expects at least one independent variable in its list, "
            "e.g. ['x', 't']."
        )
    if len(set(variables)) != len(variables):
        raise ValueError(
            "pde(...) independent variables must be unique; got %r." % (variables,)
        )
    canonical = [variable for variable in ("x", "y", "z", "t") if variable in variables]
    if variables != canonical:
        raise ValueError(
            "pde(...) independent variables must be in canonical order x, y, z, t; "
            "got %r." % (variables,)
        )
    try:
        order = int(raw_order)
    except Exception as exc:
        raise ValueError(
            "pde(...) total derivative order must be a positive integer, got %r."
            % (raw_order,)
        ) from exc
    if raw_order != order or order < 1:
        raise ValueError(
            "pde(...) total derivative order must be a positive integer, got %r."
            % (raw_order,)
        )

    try:
        import sympy
    except Exception as exc:
        raise ValueError(
            "pde(...) requires SymPy, which is not available in this Sage Python "
            "environment: %s" % (str(exc) or type(exc).__name__)
        ) from exc

    lhs = _localcas_pde_sympy_value(lhs_value, sympy, "left side")
    rhs = _localcas_pde_sympy_value(rhs_value, sympy, "right side")
    symbols = {name: sympy.Symbol(name) for name in variables}
    dependent_function = sympy.Function(dependent)(
        *[symbols[name] for name in variables]
    )
    substitutions = {}
    derivative_orders = []
    for expression in (lhs, rhs):
        for symbol in expression.free_symbols:
            name = str(symbol)
            if not name.startswith("__localcas_pde_"):
                continue
            suffix = _localcas_pde_marker_suffix(name, dependent)
            if suffix == "":
                substitutions[symbol] = dependent_function
                continue
            unknown = [ch for ch in suffix if ch not in symbols]
            if unknown:
                raise ValueError(
                    "pde(...) derivative `%s` uses variable `%s`, which is not in "
                    "the independent variables %r." % (name, unknown[0], variables)
                )
            substitutions[symbol] = sympy.diff(
                dependent_function, *[symbols[ch] for ch in suffix]
            )
            derivative_orders.append(len(suffix))
    if not derivative_orders:
        raise ValueError(
            "pde(...) equation must contain at least one partial derivative "
            "term such as `%s_t`." % dependent
        )
    computed_order = max(derivative_orders)
    if order != computed_order:
        raise ValueError(
            "pde(...) order %s does not match the derivative order %s in the "
            "equation." % (raw_order, computed_order)
        )
    if computed_order >= 2:
        raise _localcas_pde_first_order_error(
            "The equation has derivative order %d." % computed_order
        )

    equation = sympy.Eq(lhs.xreplace(substitutions), rhs.xreplace(substitutions))
    try:
        solution = sympy.pdsolve(equation)
    except Exception as exc:
        raise _localcas_pde_first_order_error() from exc
    if solution is None:
        raise _localcas_pde_first_order_error()
    if isinstance(solution, (list, tuple)):
        if len(solution) != 1:
            raise _localcas_pde_first_order_error(
                "SymPy did not produce a single general solution."
            )
        solution = solution[0]
    if isinstance(solution, sympy.Eq):
        if solution.rhs.has(sympy.Derivative) or solution.rhs.has(dependent_function):
            raise _localcas_pde_first_order_error()
        equation_solution = solution
    else:
        if solution.has(sympy.Derivative) or solution.has(dependent_function):
            raise _localcas_pde_first_order_error()
        equation_solution = sympy.Eq(dependent_function, solution)
    try:
        text_rhs = sympy.sstr(equation_solution.rhs, order="none")
        text = "%s(%s) = %s" % (dependent, ", ".join(variables), text_rhs)
        latex = sympy.latex(equation_solution, order="none")
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "pde(...) produced a solution that could not be formatted: %s." % detail
        ) from exc
    return _LocalcasPdeSolution(text, latex)


_TRANSFORM_COMMANDS = frozenset(
    ("laplace", "inverse_laplace", "fourier", "inverse_fourier")
)
_TRANSFORM_UNEVALUATED_NAMES = (
    "LaplaceTransform",
    "InverseLaplaceTransform",
    "FourierTransform",
    "InverseFourierTransform",
    "IntegralTransform",
    "Integral",
)


def _localcas_transform_validate_variable(name, call, role):
    if not isinstance(name, str) or not name.isidentifier():
        raise ValueError(
            "%s(...) expects an identifier string for its %s variable, got %r."
            % (call, role, name)
        )
    if name in ("i", "I"):
        raise ValueError(
            "%s(...) cannot use the imaginary unit `%s` as its %s variable; "
            "choose another variable name such as `j` or `t`."
            % (call, name, role)
        )
    if (
        name.startswith("__")
        or name == "const"
        or name in _FRIENDLY_SAGE_NAMES
        or name in _TRANSFORM_COMMANDS
    ):
        raise ValueError(
            "%s(...) cannot use reserved name `%s` as its %s variable; "
            "choose an ordinary variable name such as `t`."
            % (call, name, role)
        )
    if name in _SYMBOLIC_CONSTANTS:
        raise ValueError(
            "%s(...) cannot use declared symbolic constant `%s` as its %s "
            "variable; choose an ordinary variable name such as `t` or `s`."
            % (call, name, role)
        )


def _localcas_transform_simplify(expression, sympy):
    try:
        return sympy.simplify(expression)
    except Exception:
        return expression


def _localcas_strip_causal_heaviside(expression, variable, sympy):
    try:
        heaviside = sympy.Heaviside(variable)
        if expression.has(heaviside):
            expression = expression.subs(heaviside, 1)
            try:
                expression = sympy.simplify(expression)
            except Exception:
                pass
    except Exception:
        pass
    return expression


def _localcas_transform_unevaluated_name(result, sympy):
    if result is None:
        return "None"
    names = []
    for name in _TRANSFORM_UNEVALUATED_NAMES:
        cls = getattr(sympy, name, None)
        if cls is None:
            continue
        try:
            if isinstance(result, cls) or result.has(cls):
                names.append(name)
        except Exception:
            continue
    return ", ".join(names)


def _localcas_transform(call, args):
    if len(args) != 3:
        raise ValueError(
            "%s(...) expects 3 arguments (expr, source, target), got %d."
            % (call, len(args))
        )
    value, source, target = args
    _localcas_transform_validate_variable(source, call, "source")
    _localcas_transform_validate_variable(target, call, "target")
    if source == target:
        raise ValueError(
            "%s(...) source and target variables must be distinct, got `%s` "
            "for both. Choose different variables, e.g. %s(expr, t, s)."
            % (call, source, call)
        )
    try:
        import sympy
    except Exception as exc:
        raise ValueError(
            "%s(...) requires SymPy, which is not available in this Sage Python "
            "environment: %s" % (call, str(exc) or type(exc).__name__)
        ) from exc

    kind = _localcas_numeric_kind(value)
    if kind is not None:
        raise ValueError(
            "%s(...) expects a scalar expression as its first argument, got %s."
            % (call, kind)
        )
    try:
        if hasattr(value, "_sympy_"):
            expression = value._sympy_()
        else:
            expression = sympy.sympify(value)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "%s(...) could not convert the input to a supported scalar "
            "expression: %s." % (call, detail)
        ) from exc

    source_symbol = sympy.Symbol(source)
    target_symbol = sympy.Symbol(target)
    try:
        free_symbols = expression.free_symbols
    except Exception:
        free_symbols = set()
    if target_symbol in free_symbols:
        raise ValueError(
            "%s(...) target variable `%s` must be fresh; it appears in the "
            "input expression. Choose a different target variable."
            % (call, target)
        )

    if call not in _TRANSFORM_COMMANDS:
        raise ValueError("unknown transform: %r" % (call,))
    try:
        if call == "laplace":
            result = sympy.laplace_transform(
                expression, source_symbol, target_symbol, noconds=True
            )
        elif call == "inverse_laplace":
            result = sympy.inverse_laplace_transform(
                expression, source_symbol, target_symbol
            )
            result = _localcas_strip_causal_heaviside(
                result, target_symbol, sympy
            )
        elif call == "fourier":
            result = sympy.fourier_transform(
                expression, source_symbol, target_symbol / (2 * sympy.pi)
            )
            result = _localcas_transform_simplify(result, sympy)
        else:
            result = (
                sympy.inverse_fourier_transform(
                    expression, source_symbol, target_symbol / (2 * sympy.pi)
                )
                / (2 * sympy.pi)
            )
            result = _localcas_transform_simplify(result, sympy)
    except Exception as exc:
        detail = str(exc).strip() or type(exc).__name__
        raise ValueError(
            "%s(...) could not compute this transform: %s. The form may be "
            "unsupported; try another scalar expression or use raw `sage:` for "
            "advanced cases." % (call, detail)
        ) from exc

    unevaluated = _localcas_transform_unevaluated_name(result, sympy)
    if unevaluated:
        raise ValueError(
            "%s(...) could not compute this transform: the result is "
            "unsupported or unevaluated (%s). Try a simpler scalar expression "
            "or use raw `sage:` for advanced cases." % (call, unevaluated)
        )

    try:
        return _localcas_sympy_to_sage(result, sympy)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "%s(...) produced a result that could not be converted to a Sage "
            "expression: %s." % (call, detail)
        ) from exc


def _localcas_laplace(*args):
    return _localcas_transform("laplace", args)


def _localcas_inverse_laplace(*args):
    return _localcas_transform("inverse_laplace", args)


def _localcas_fourier(*args):
    return _localcas_transform("fourier", args)


def _localcas_inverse_fourier(*args):
    return _localcas_transform("inverse_fourier", args)


