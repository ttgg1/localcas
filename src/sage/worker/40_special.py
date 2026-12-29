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

# ---------------------------------------------------------------------------
# Function inspection helper (structured payload for the app Inspect view)
# ---------------------------------------------------------------------------


def _lc_inspect_number(value):
    """Return (is_real_numeric, complex_text, real_value_or_none)."""
    try:
        comp = complex(value)
        real = float(comp.real)
        imag = float(comp.imag)
        if real != real or imag != imag:
            return False, None, None
        if abs(imag) <= 1e-9 * max(1.0, abs(real)):
            return True, "%g" % real, real
        return False, "%.6g%+.6gi" % (real, imag), None
    except Exception:
        return None, None, None


def _lc_inspect_text(value):
    try:
        return str(value)
    except Exception:
        return repr(value)


def _lc_inspect_rhs(entry):
    try:
        if entry.operator() == operator.eq:
            return entry.rhs()
    except Exception:
        pass
    return entry


def _lc_inspect_solve(expr, symbol):
    """Solve expr == 0 for symbol, returning (root, multiplicity) pairs."""
    try:
        if expr.is_polynomial(symbol):
            roots = expr.roots(symbol)
            if roots:
                return list(roots)
    except Exception:
        pass
    try:
        solutions = expr.solve(symbol)
    except Exception:
        solutions = []
    out = []
    for entry in solutions:
        root = _lc_inspect_rhs(entry)
        try:
            if symbol in root.variables():
                continue
        except Exception:
            pass
        out.append((root, None))
    return out


def _lc_inspect_real_numeric_roots(pairs):
    values = []
    for root, _multiplicity in pairs:
        _kind, _text, numeric = _lc_inspect_number(root)
        if numeric is not None:
            if all(abs(numeric - existing) > 1e-7 * max(1.0, abs(existing)) for existing in values):
                values.append(numeric)
    values.sort()
    return values


def _lc_inspect_interval_list(bounds, symbol, deriv, positive, negative):
    intervals = []
    for index in range(len(bounds) - 1):
        lower = bounds[index]
        upper = bounds[index + 1]
        if lower is None and upper is None:
            sample = 0.0
        elif lower is None:
            sample = upper - 1.0
        elif upper is None:
            sample = lower + 1.0
        else:
            sample = (lower + upper) / 2.0
        behavior = "unknown sign"
        try:
            sub = deriv.subs({symbol: sample})
            value = complex(sub)
            if abs(value.imag) <= 1e-8 * max(1.0, abs(value.real)):
                if value.real > 1e-9:
                    behavior = positive
                elif value.real < -1e-9:
                    behavior = negative
        except Exception:
            behavior = "sign unavailable"
        intervals.append(
            {
                "lower": "-inf" if lower is None else _lc_inspect_fmt(lower),
                "upper": "inf" if upper is None else _lc_inspect_fmt(upper),
                "behavior": behavior,
                "note": "Sign determined from a numeric interior sample.",
            }
        )
    return intervals


def _localcas_inspect(expr, var_name=None, point=None, order=3, lower=-5, upper=5):
    """Compose existing Sage operations into one structured inspect payload."""
    try:
        order_int = int(order)
    except Exception:
        raise ValueError("inspect series order must be an integer.")
    if order_int < 0 or order_int > 20:
        raise ValueError("inspect series order must be between 0 and 20.")
    try:
        lower_float = float(lower)
        upper_float = float(upper)
    except Exception:
        raise ValueError("inspect plot range must be numeric.")
    if not (lower_float == lower_float and upper_float == upper_float) or lower_float >= upper_float:
        raise ValueError("inspect plot range lower bound must be less than upper bound.")
    if var_name is None:
        try:
            variables = [
                variable
                for variable in _localcas_filter_unit_variables(expr.variables())
                if str(variable) not in _SYMBOLIC_CONSTANTS
            ]
        except Exception:
            variables = []
        if len(variables) != 1:
            raise ValueError(
                "inspect(expr) needs exactly one free variable; found %d." % len(variables)
            )
        symbol = variables[0]
    else:
        symbol = _sage_SR.var(str(var_name))
    point_expr = _sage_Integer(0) if point is None else point
    point_text = _lc_inspect_text(point_expr)

    data = {
        "var": str(symbol),
        "forms": [],
        "real_roots": [],
        "complex_roots": [],
        "stationary": [],
        "limits": [],
        "asymptotes": [],
        "monotonicity": [],
        "concavity": [],
        "inflection_points": [],
        "symmetry": [],
        "notable_values": [],
        "fixed_points": [],
        "removable_holes": [],
        "warnings": [],
        "assumptions": [
            "Real-valued single-variable analysis unless complex roots are listed.",
            "Equivalent forms are interchangeable only on their matching real domains; check denominators, logarithms, roots, and branch cuts.",
        ],
        "unsupported": [],
        "gaps": [
            "Plot overlays (trace, tangent, normal, secant, shaded-area, and discontinuity-jump) are not computed in Inspect.",
            "Chosen-point evaluation is not implemented; notable values use fixed sample points plus detected roots and stationary points.",
            "Complex poles/residues/branch-cut classification, series convergence radius/remainder estimates, and precision/error estimates beyond display rounding are not computed.",
            "Extended geometry (surface area/volume of revolution, area between curves, inverse existence/expression, curve intersections) and amplitude/phase/vertex/axis/focus family properties are not computed.",
        ],
    }
    unsupported = data["unsupported"]
    original_text = _lc_inspect_text(expr)

    try:
        simplified = expr.simplify()
        simplified_text = _lc_inspect_text(simplified)
        if simplified_text.strip():
            data["simplified"] = simplified_text
        else:
            data["forms"].append(
                {
                    "kind": "simplified",
                    "label": "Simplified form",
                    "status": "error",
                    "reason": "Simplification returned an empty result.",
                }
            )
    except Exception as exc:
        simplified = expr
        data["forms"].append(
            {
                "kind": "simplified",
                "label": "Simplified form",
                "status": "error",
                "reason": "Simplification failed: %s" % exc,
            }
        )
    seen_forms = {original_text, data.get("simplified", original_text)}
    candidates = [
        ("factored", "Factored form", lambda: expr.factor(), None),
        ("expanded", "Expanded form", lambda: expr.expand(), None),
        (
            "partial_fractions",
            "Partial fractions",
            lambda: expr.partial_fraction(symbol),
            "Assumes a nonzero denominator on the original expression's domain.",
        ),
        ("trigonometric", "Trigonometric simplification", lambda: expr.trig_simplify(), None),
    ]
    if hasattr(expr, "canonicalize_radical"):
        candidates.append(
            (
                "rationalized",
                "Rationalized form",
                lambda: expr.canonicalize_radical(),
                "Rationalization may assume a sign or branch for radicals; verify on the original domain.",
            )
        )
    else:
        data["forms"].append(
            {
                "kind": "rationalized",
                "label": "Rationalized form",
                "status": "unsupported",
                "reason": "This SageMath expression does not provide canonicalize_radical().",
            }
        )
    candidates.append(
        (
            "hyperbolic",
            "Hyperbolic simplification",
            lambda: expr.simplify_full().canonicalize_radical(),
            "Hyperbolic form is produced through Sage simplify_full/canonicalize_radical; verify the original domain.",
        )
    )
    for kind, label, compute, caveat in candidates:
        try:
            value = compute()
            text = _lc_inspect_text(value).strip()
        except Exception as exc:
            data["forms"].append(
                {
                    "kind": kind,
                    "label": label,
                    "status": "error",
                    "reason": "Failed: %s" % exc,
                }
            )
            continue
        if not text:
            data["forms"].append(
                {
                    "kind": kind,
                    "label": label,
                    "status": "unsupported",
                    "reason": "The backend returned an empty form.",
                }
            )
            continue
        if text == original_text:
            data["forms"].append(
                {
                    "kind": kind,
                    "label": label,
                    "status": "unsupported",
                    "reason": "The backend returned the original expression unchanged.",
                }
            )
            continue
        if text in seen_forms:
            data["forms"].append(
                {
                    "kind": kind,
                    "label": label,
                    "status": "unsupported",
                    "reason": "The backend returned a form identical to another form above.",
                }
            )
            continue
        seen_forms.add(text)
        entry = {
            "kind": kind,
            "label": label,
            "expression": text,
            "preferred": False,
            "status": "ok",
        }
        if caveat:
            entry["caveat"] = caveat
        data["forms"].append(entry)

    derivatives = []
    d1 = None
    d2 = None
    d3 = None
    try:
        d1 = expr.diff(symbol)
        derivatives.append(d1)
    except Exception as exc:
        unsupported.append({"section": "derivatives", "reason": "First derivative failed: %s" % exc})
    if d1 is not None:
        try:
            d2 = d1.diff(symbol)
            derivatives.append(d2)
        except Exception as exc:
            data["warnings"].append("Second derivative unavailable: %s" % exc)
        try:
            if d2 is not None:
                d3 = d2.diff(symbol)
                derivatives.append(d3)
        except Exception as exc:
            data["warnings"].append("Third derivative unavailable: %s" % exc)
    if derivatives:
        keys = ["derivative1", "derivative2", "derivative3"]
        for index, derivative in enumerate(derivatives):
            data[keys[index]] = _lc_inspect_text(derivative)
            try:
                simplified_deriv = _lc_inspect_text(derivative.simplify())
                if simplified_deriv != data[keys[index]]:
                    data[keys[index] + "_simplified"] = simplified_deriv
            except Exception:
                pass

    try:
        series = expr.taylor(symbol, point_expr, order_int)
        data["taylor"] = {
            "point": point_text,
            "order": order_int,
            "polynomial": _lc_inspect_text(series),
            "remainder_note": "Truncated polynomial through degree n (no big-O remainder shown). Valid where the function is analytic near the expansion point.",
        }
    except Exception as exc:
        unsupported.append({"section": "taylor", "reason": "Series expansion failed: %s" % exc})

    try:
        root_pairs = _lc_inspect_solve(expr, symbol)
        if len(root_pairs) > 64:
            root_pairs = root_pairs[:64]
            data["warnings"].append("Root list truncated to 64 entries.")
        real_entries = []
        complex_entries = []
        for root, multiplicity in root_pairs:
            expression_text = _lc_inspect_text(root)
            kind, text, numeric = _lc_inspect_number(root)
            try:
                is_real = bool(root.is_real())
            except Exception:
                is_real = None
            if is_real is None:
                is_real = kind if kind is not None else False
            entry = {
                "expression": expression_text,
                "approximation": text,
                "multiplicity": int(multiplicity) if multiplicity is not None else None,
            }
            if kind is True:
                entry["numeric"] = numeric
            if is_real is False or kind is False:
                complex_entries.append(entry)
            else:
                real_entries.append(entry)
        real_numerics = sorted(
            entry["numeric"]
            for entry in real_entries
            if entry.get("numeric") is not None
        )
        for entry in real_entries:
            numeric = entry.get("numeric")
            if numeric is not None:
                bracket = _lc_inspect_root_bracket(numeric, real_numerics)
                if bracket:
                    entry["interval"] = bracket
        data["real_roots"] = real_entries
        data["complex_roots"] = complex_entries

        def _lc_inspect_eval_real_side(point):
            try:
                value = complex(expr.subs({symbol: point}))
                if abs(value.imag) > 1e-8 * max(1.0, abs(value.real)):
                    return None
                return value.real
            except Exception:
                return None

        sign_entries = [
            (
                entry["numeric"],
                "%s ≈ %s" % (symbol, _lc_inspect_fmt(entry["numeric"])),
                entry.get("multiplicity"),
            )
            for entry in real_entries
            if entry.get("numeric") is not None
        ]
        data["sign_changes"] = _lc_inspect_sign_changes(
            _lc_inspect_eval_real_side, sign_entries, real_numerics
        )
        if real_numerics:
            data["warnings"].append(
                "Real-root intervals are approximate numeric brackets around computed approximations, not certified exact isolating intervals."
            )
        if not root_pairs:
            data["root_note"] = "No roots returned by the backend solver."
    except Exception as exc:
        unsupported.append({"section": "roots", "reason": "Root solving failed: %s" % exc})

    if d1 is not None:
        try:
            critical_pairs = _lc_inspect_solve(d1, symbol)
            if len(critical_pairs) > 64:
                critical_pairs = critical_pairs[:64]
                data["warnings"].append("Stationary-point list truncated to 64 entries.")
            for root, _multiplicity in critical_pairs:
                root_kind, _root_text, _root_numeric = _lc_inspect_number(root)
                try:
                    root_is_real = bool(root.is_real())
                except Exception:
                    root_is_real = None
                is_real_root = (
                    root_is_real is True
                    or (root_is_real is None and root_kind is True)
                )
                if root_kind is False or root_is_real is False or not is_real_root:
                    continue
                x_text = _lc_inspect_text(root)
                _kind, _approx, x_numeric = _lc_inspect_number(root)
                try:
                    y_value = expr.subs({symbol: root})
                    y_text = _lc_inspect_text(y_value)
                except Exception:
                    y_value = None
                    y_text = "unavailable"
                classification = "critical point (classification unavailable)"
                second_text = None
                note = None
                derivative_checks = []
                for order in range(2, 9):
                    try:
                        derivative_value = expr.diff(symbol, order).subs({symbol: root})
                    except Exception as exc:
                        note = "Derivative %(order)d evaluation failed: %(exc)s" % {
                            "order": order,
                            "exc": exc,
                        }
                        break
                    if order == 2:
                        second_text = _lc_inspect_text(derivative_value)
                    try:
                        is_zero = bool(derivative_value.simplify() == 0)
                    except Exception:
                        try:
                            is_zero = bool(derivative_value == 0)
                        except Exception:
                            is_zero = False
                    _vkind, _vtext, value_numeric = _lc_inspect_number(derivative_value)
                    if value_numeric is None and not is_zero:
                        try:
                            if bool(derivative_value > 0):
                                value_numeric = 1.0
                            elif bool(derivative_value < 0):
                                value_numeric = -1.0
                        except Exception:
                            pass
                    derivative_checks.append((order, is_zero, value_numeric))
                    if not is_zero:
                        break
                if derivative_checks:
                    classification = _lc_inspect_classify_stationary(derivative_checks)
                _y_kind, _y_text, y_numeric = (
                    _lc_inspect_number(y_value) if y_value is not None else (None, None, None)
                )
                entry = {
                    "x": x_text,
                    "y": y_text,
                    "classification": classification,
                    "second_derivative": second_text,
                }
                if x_numeric is not None:
                    entry["x_numeric"] = x_numeric
                if y_numeric is not None:
                    entry["y_numeric"] = y_numeric
                if note:
                    entry["note"] = note
                data["stationary"].append(entry)
        except Exception as exc:
            unsupported.append(
                {"section": "stationary", "reason": "Stationary-point analysis failed: %s" % exc}
            )

    if d1 is not None:
        try:
            d1_pairs = _lc_inspect_solve(d1, symbol)
            numeric_roots = _lc_inspect_real_numeric_roots(d1_pairs)
            data["monotonicity"] = _lc_inspect_interval_list(
                _lc_inspect_bounds(numeric_roots),
                symbol,
                d1,
                "increasing",
                "decreasing",
            )
        except Exception as exc:
            data["warnings"].append("Monotonicity intervals unavailable: %s" % exc)
    if d2 is not None:
        try:
            d2_pairs = _lc_inspect_solve(d2, symbol)
            numeric_roots = _lc_inspect_real_numeric_roots(d2_pairs)
            data["concavity"] = _lc_inspect_interval_list(
                _lc_inspect_bounds(numeric_roots),
                symbol,
                d2,
                "concave up",
                "concave down",
            )
            points = []
            for root in numeric_roots[:32]:
                try:
                    left = complex(d2.subs({symbol: root - 0.25}))
                    right = complex(d2.subs({symbol: root + 0.25}))
                    if abs(left.imag) > 1e-8 or abs(right.imag) > 1e-8:
                        continue
                    if not (left.real * right.real < 0.0):
                        continue
                    y_value = complex(expr.subs({symbol: root}))
                    y_numeric = y_value.real if abs(y_value.imag) < 1e-8 else None
                    stationary = False
                    if d1 is not None:
                        try:
                            stationary = abs(complex(d1.subs({symbol: root}))) < 1e-6
                        except Exception:
                            pass
                    point = {
                        "expression": _lc_inspect_fmt(root),
                        "numeric": root,
                        "classification": "stationary inflection"
                        if stationary
                        else "inflection point",
                    }
                    if y_numeric is not None:
                        point["y"] = y_numeric
                    points.append(point)
                except Exception:
                    continue
            data["inflection_points"] = points
        except Exception as exc:
            data["warnings"].append("Concavity/inflection analysis unavailable: %s" % exc)

    limits = []
    try:
        for target_name, target_value in [("oo", _NS["oo"]), ("-oo", -_NS["oo"])]:
            try:
                value = _NS["limit"](expr, symbol, target_value)
                value_text = _lc_inspect_text(value)
                kind = _lc_inspect_limit_kind_text(value_text)
                limits.append(
                    {
                        "target": target_name,
                        "direction": "",
                        "value": value_text,
                        "kind": kind,
                    }
                )
                if kind == "finite":
                    data["asymptotes"].append(
                        {
                            "kind": "horizontal",
                            "location": "y = %s" % value_text,
                            "detail": "Horizontal asymptote as %s -> %s." % (symbol, target_name),
                            "numeric": _lc_inspect_number(value)[2],
                        }
                    )
                elif kind != "infinite":
                    data["warnings"].append(
                        "Limit as %s -> %s is %s (%s); no horizontal asymptote is reported."
                        % (symbol, target_name, kind, value_text)
                    )
            except Exception as exc:
                data["warnings"].append("Limit at %s unavailable: %s" % (target_name, exc))
        try:
            denominator = expr.denominator()
        except Exception:
            denominator = 1
        if denominator != 1:
            try:
                denom_pairs = _lc_inspect_solve(denominator, symbol)
                for root, _mult in denom_pairs[:24]:
                    _kind, approx, numeric = _lc_inspect_number(root)
                    if numeric is None:
                        continue
                    left_limit = right_limit = None
                    left_error = right_error = None
                    try:
                        left_limit = _NS["limit"](expr, symbol, root, dir="-")
                    except Exception as exc:
                        left_error = str(exc)
                    try:
                        right_limit = _NS["limit"](expr, symbol, root, dir="+")
                    except Exception as exc:
                        right_error = str(exc)
                    left_text = (
                        _lc_inspect_text(left_limit)
                        if left_limit is not None
                        else "unavailable (%s)" % (left_error or "limit failed")
                    )
                    right_text = (
                        _lc_inspect_text(right_limit)
                        if right_limit is not None
                        else "unavailable (%s)" % (right_error or "limit failed")
                    )
                    left_kind = (
                        _lc_inspect_limit_kind_text(left_text)
                        if left_limit is not None
                        else "unevaluated"
                    )
                    right_kind = (
                        _lc_inspect_limit_kind_text(right_text)
                        if right_limit is not None
                        else "unevaluated"
                    )
                    root_label = approx or _lc_inspect_fmt(numeric)
                    limits.append(
                        {
                            "target": root_label,
                            "direction": "-",
                            "value": left_text,
                            "kind": left_kind,
                        }
                    )
                    limits.append(
                        {
                            "target": root_label,
                            "direction": "+",
                            "value": right_text,
                            "kind": right_kind,
                        }
                    )
                    if left_kind == "infinite" or right_kind == "infinite":
                        data["asymptotes"].append(
                            {
                                "kind": "vertical",
                                "location": "%s = %s" % (symbol, root_label),
                                "detail": "One-sided limits: left %s, right %s."
                                % (left_text, right_text),
                                "numeric": numeric,
                            }
                        )
                    elif left_kind == "finite" and right_kind == "finite":
                        data["asymptotes"].append(
                            {
                                "kind": "removable",
                                "location": "%s = %s" % (symbol, root_label),
                                "detail": "Both one-sided limits are finite (%s); removable discontinuity/hole."
                                % left_text,
                                "numeric": numeric,
                            }
                        )
                    elif left_kind != "finite" or right_kind != "finite":
                        data["asymptotes"].append(
                            {
                                "kind": "discontinuity",
                                "location": "%s = %s" % (symbol, root_label),
                                "detail": "One-sided limits are not both finite: left %s (%s), right %s (%s)."
                                % (left_text, left_kind, right_text, right_kind),
                                "numeric": numeric,
                            }
                        )
            except Exception as exc:
                data["warnings"].append("Singularity analysis unavailable: %s" % exc)
        try:
            m = _NS["limit"](expr / symbol, symbol, _NS["oo"])
            m_num = _lc_inspect_number(m)
            if m_num[2] is not None and abs(m_num[2]) > 1e-9:
                b = _NS["limit"](expr - m * symbol, symbol, _NS["oo"])
                b_num = _lc_inspect_number(b)
                if b_num[2] is not None:
                    data["asymptotes"].append(
                        {
                            "kind": "oblique",
                            "location": "y = %s %s + %s"
                            % (
                                _lc_inspect_fmt(m_num[2]),
                                symbol,
                                _lc_inspect_fmt(b_num[2]),
                            ),
                            "detail": "Oblique asymptote as %s -> oo." % symbol,
                        }
                    )
        except Exception:
            pass
        data["limits"] = limits
        at_infinity = [entry for entry in limits if entry.get("direction") == ""]
        if at_infinity:
            if any(entry.get("kind") == "infinite" for entry in at_infinity):
                data["range_note"] = (
                    "Unbounded: at least one limit as %s -> +/-oo is infinite (from computed limits)."
                    % symbol
                )
            elif all(entry.get("kind") == "finite" for entry in at_infinity):
                data["range_note"] = (
                    "Finite limits as %s -> +/-oo; interior extrema may still be local (range not certified)."
                    % symbol
                )
            else:
                data["range_note"] = (
                    "Limit at infinity is non-convergent or unevaluated; global range is not summarized."
                )
        data["continuity"] = (
            "No finite discontinuities or vertical asymptotes detected."
            if not any(
                a.get("kind") in ("vertical", "removable", "discontinuity")
                for a in data["asymptotes"]
            )
            else "Discontinuities/singularities appear in the limits and asymptotes list; endpoint behavior is shown by one-sided limits."
        )
        data["differentiability"] = (
            "Differentiable on its domain away from any listed singularities; verify absolute-value or piecewise corners separately."
        )
    except Exception as exc:
        unsupported.append({"section": "limits", "reason": "Limit analysis failed: %s" % exc})

    domain_notes = []
    try:
        if denominator != 1:
            domain_notes.append("denominator is nonzero")
    except Exception:
        pass
    expr_text = _lc_inspect_text(expr)
    if "log(" in expr_text:
        domain_notes.append("logarithm arguments are positive")
    if "sqrt(" in expr_text:
        domain_notes.append("radicands are non-negative for real values")
    domain_computed = False
    try:
        import sympy as _lc_domain_sympy

        _domain_expr = (
            expr._sympy_()
            if hasattr(expr, "_sympy_")
            else _lc_domain_sympy.sympify(expr_text)
        )
        from sympy.calculus.util import continuous_domain as _lc_continuous_domain

        _domain = _lc_continuous_domain(
            _domain_expr,
            _lc_domain_sympy.Symbol(str(symbol)),
            _lc_domain_sympy.S.Reals,
        )
        data["domain"] = _lc_inspect_text(_domain)
        domain_computed = True
    except Exception:
        pass
    if not domain_computed and domain_notes:
        data["domain"] = "Real domain caveats: " + ", ".join(domain_notes) + "."
    elif domain_notes and domain_computed:
        data["domain"] = "%s (caveats: %s)" % (data["domain"], ", ".join(domain_notes))

    try:
        mirrored = expr.subs({symbol: -symbol})
        if bool((mirrored - expr).simplify() == 0):
            data["symmetry"].append("even")
        elif bool((mirrored + expr).simplify() == 0):
            data["symmetry"].append("odd")
        else:
            data["symmetry"].append("neither even nor odd")
    except Exception:
        pass

    try:
        import sympy as _lc_period_sympy

        _period_expr = (
            expr._sympy_()
            if hasattr(expr, "_sympy_")
            else _lc_period_sympy.sympify(expr_text)
        )
        from sympy.calculus.util import periodicity as _lc_periodicity

        _period = _lc_periodicity(_period_expr, _lc_period_sympy.Symbol(str(symbol)))
        if _period is not None:
            data["periodicity"] = _lc_inspect_text(_period)
    except Exception:
        pass

    try:
        sample_points = [0.0, 1.0, -1.0]
        for entry in data["stationary"][:4]:
            if entry.get("x_numeric") is not None:
                sample_points.append(entry["x_numeric"])
        for entry in data["real_roots"][:4]:
            if entry.get("numeric") is not None:
                sample_points.append(entry["numeric"])
        unique_points = []
        for point in sample_points:
            if all(abs(point - existing) > 1e-7 for existing in unique_points):
                unique_points.append(point)
        for point in unique_points[:10]:
            row = {"x": _lc_inspect_fmt(point)}
            for key, source in [("f", expr), ("f1", d1), ("f2", d2)]:
                if source is None:
                    row[key] = "unavailable"
                    continue
                try:
                    row[key] = _lc_inspect_text(source.subs({symbol: point}).n(digits=12))
                except Exception:
                    row[key] = "unavailable"
            data["notable_values"].append(row)
    except Exception as exc:
        data["warnings"].append("Notable values table unavailable: %s" % exc)

    try:
        anatomy = {
            "kind": "general function",
            "intercepts": [],
            "fixed_points": [],
            "removable_holes": [],
        }
        try:
            if expr.is_polynomial(symbol):
                anatomy["kind"] = "polynomial"
                anatomy["degree"] = int(expr.degree(symbol))
                anatomy["leading"] = _lc_inspect_text(expr.leading_coefficient(symbol))
                anatomy["factorization"] = _lc_inspect_text(expr.factor())
            else:
                denominator_expr = expr.denominator()
                if denominator_expr != 1:
                    anatomy["kind"] = "rational function"
                    anatomy["numerator"] = _lc_inspect_text(expr.numerator())
                    anatomy["denominator"] = _lc_inspect_text(denominator_expr)
                    anatomy["factorization"] = _lc_inspect_text(expr.factor())
        except Exception:
            pass
        try:
            anatomy["intercepts"].append("f(0) = %s" % _lc_inspect_text(expr.subs({symbol: 0})))
        except Exception:
            pass
        try:
            fixed_pairs = _lc_inspect_solve(expr - symbol, symbol)
            data["fixed_points"] = [_lc_inspect_text(root) for root, _m in fixed_pairs[:16]]
            anatomy["fixed_points"] = list(data["fixed_points"])
        except Exception:
            pass
        data["polynomial"] = anatomy
    except Exception as exc:
        data["warnings"].append("Polynomial/rational anatomy unavailable: %s" % exc)

    try:
        antiderivative = expr.integrate(symbol)
        data["antiderivative"] = _lc_inspect_text(antiderivative)
    except Exception:
        pass
    try:
        definite = expr.integrate(symbol, lower_float, upper_float)
        value = definite.n(digits=12)
        data["definite_integral"] = "%s on [%s, %s]" % (
            _lc_inspect_text(value),
            _lc_inspect_fmt(lower_float),
            _lc_inspect_fmt(upper_float),
        )
    except Exception:
        pass
    if d1 is not None and d2 is not None:
        try:
            curvature = abs(d2) / (1 + d1**2) ** (_NS["QQ"](3) / 2)
            data["curvature"] = "k(%s) = %s" % (symbol, _lc_inspect_text(curvature.simplify()))
        except Exception:
            pass
        try:
            arc = _sage_numerical_integral(
                (1 + d1**2) ** 0.5, lower_float, upper_float
            )
            if isinstance(arc, (list, tuple)) and len(arc) >= 1:
                data["arc_length"] = "%s on [%s, %s]" % (
                    _lc_inspect_fmt(float(arc[0])),
                    _lc_inspect_fmt(lower_float),
                    _lc_inspect_fmt(upper_float),
                )
        except Exception:
            pass

    try:
        if _NS.get("plot") is not None:
            graphics = _NS["plot"](expr, (symbol, lower_float, upper_float), legend_label=original_text)
            plot_data = _extract_plot_data(graphics, "plot(%s, %s=%s..%s)" % (original_text, symbol, lower_float, upper_float))
            if plot_data is not None:
                data["plot"] = plot_data
            else:
                unsupported.append(
                    {"section": "plot", "reason": "The Sage plot call returned no usable sampled data."}
                )
        else:
            unsupported.append(
                {"section": "plot", "reason": "The SageMath plot function is unavailable in this environment."}
            )
    except Exception as exc:
        unsupported.append({"section": "plot", "reason": "Plot sampling failed: %s" % exc})

    return {"__localcas_inspect__": True, "data": data}

