"""Long-lived localcas Sage worker.

Reads JSON line requests from stdin and writes JSON line responses to the
saved original stdout. User output is captured separately so `print` calls in
evaluated code cannot corrupt the protocol stream.
"""

import ast
import io
import json
import keyword
import operator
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
    from sage.all import QQ as _sage_QQ
    from sage.all import diff as _sage_diff
    from sage.all import find_root as _sage_find_root
    from sage.all import gamma as _sage_gamma
    from sage.all import latex as _sage_latex
    from sage.all import matrix as _sage_matrix
    from sage.all import multinomial as _sage_multinomial
    from sage.all import numerical_integral as _sage_numerical_integral
    from sage.all import solve as _sage_solve
    from sage.all import var as _sage_var
    from sage.all import vector as _sage_vector
    from sage.modules.free_module_element import FreeModuleElement as _SageVector
    from sage.repl.preparse import preparse as _preparse
    from sage.structure.element import Matrix as _SageMatrix
    from sage.version import version as _sage_version
finally:
    sys.stdout = _saved_out
    sys.stderr = _saved_err

# Persistent Sage namespace shared by all evaluations.
_NS = {}
exec("from sage.all import *", _NS)

# Combinatorics Sage calls wrapped to reject runtime non-scalars.
_SCALAR_COMBINATORICS_SAGE_NAMES = (
    "binomial",
    "factorial",
    "falling_factorial",
    "rising_factorial",
)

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
        "matrix",
        "SR",
        "Integer",
        "RealNumber",
        "pi",
        "e",
        "oo",
        "I",
        "conjugate",
        "real_part",
        "imag_part",
        "arg",
        *_SCALAR_COMBINATORICS_SAGE_NAMES,
    }
)
# Names introduced by user assignments (friendly or raw) or auto-created
# symbolic variables; these shadow the friendly Sage defaults above.
_USER_NAMES = set()

# Symbolic constants declared through `name = const` (lowered to
# `var('name')`) or raw `var('name')`. They stay symbols but are known
# parameters, so bound-variable validation does not mistake them for
# mismatched integration/root variables.
_SYMBOLIC_CONSTANTS = set()

_NAME_ERROR = re.compile(r"name '([^']+)' is not defined")
_VAR_DECLARATION = re.compile(r"\bvar\s*\(([^)]*)\)")
_QUOTED_VARIABLE_NAME = re.compile(r"['\"]([A-Za-z_][A-Za-z0-9_]*)['\"]")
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
            "solve(equation, variable) expects an equation with `=`, e.g. "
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
            "nsolve(equation, x=guess) expects an equation with `=`, e.g. "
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


def _localcas_matrix_add_sub(lhs, rhs, op):
    lhs_is_matrix = isinstance(lhs, _SageMatrix)
    rhs_is_matrix = isinstance(rhs, _SageMatrix)
    if not (lhs_is_matrix or rhs_is_matrix):
        return lhs + rhs if op == "add" else lhs - rhs
    verb = "add" if op == "add" else "subtract"
    if not (lhs_is_matrix and rhs_is_matrix):
        other = rhs if lhs_is_matrix else lhs
        if isinstance(other, _SageVector):
            kind = "a vector"
        elif isinstance(other, (list, tuple)):
            kind = "a list"
        else:
            kind = "a scalar or non-matrix expression"
        raise ValueError(
            "matrix addition and subtraction require two matrices with the same "
            "shape; cannot %s a matrix and %s. Use matrix +/- matrix, or `*` "
            "for scalar scaling." % (verb, kind)
        )
    if lhs.nrows() != rhs.nrows() or lhs.ncols() != rhs.ncols():
        raise ValueError(
            "matrix addition and subtraction require matrices with the same "
            "shape, got %d x %d and %d x %d."
            % (lhs.nrows(), lhs.ncols(), rhs.nrows(), rhs.ncols())
        )
    return lhs + rhs if op == "add" else lhs - rhs


def _localcas_add(lhs, rhs):
    return _localcas_matrix_add_sub(lhs, rhs, "add")


def _localcas_sub(lhs, rhs):
    return _localcas_matrix_add_sub(lhs, rhs, "sub")


def _localcas_exact_matrix_entry(entry):
    if type(entry) is float:
        try:
            return _sage_QQ(entry)
        except Exception:
            return entry
    return entry


def _localcas_matrix(*args):
    if len(args) != 2:
        raise ValueError(
            "matrix(SR, rows) expects 2 arguments, got %d." % len(args)
        )
    ring, rows = args
    try:
        converted = [
            [_localcas_exact_matrix_entry(entry) for entry in row]
            for row in rows
        ]
    except TypeError:
        converted = rows
    return _sage_matrix(ring, converted)


def _localcas_require_matrix(value, call):
    if not isinstance(value, _SageMatrix):
        if isinstance(value, _SageVector):
            kind = "a vector"
        else:
            kind = type(value).__name__
        raise ValueError(
            "%s expects a matrix, got %s. Write a matrix literal such as "
            "[[1, 2], [3, 4]]." % (call, kind)
        )
    return value


def _localcas_require_square(value, call):
    if value.nrows() != value.ncols():
        raise ValueError(
            "%s expects a square matrix, got %d x %d."
            % (call, value.nrows(), value.ncols())
        )
    return value


def _localcas_one_matrix(args, call, square=False):
    if len(args) != 1:
        raise ValueError(
            "%s expects 1 argument, got %d." % (call, len(args))
        )
    matrix = _localcas_require_matrix(args[0], call)
    if square:
        _localcas_require_square(matrix, call)
    return matrix


def _localcas_det(*args):
    matrix = _localcas_one_matrix(args, "det(M)", square=True)
    return matrix.det()


def _localcas_transpose(*args):
    matrix = _localcas_one_matrix(args, "transpose(M)")
    return matrix.transpose()


def _localcas_inverse(*args):
    matrix = _localcas_one_matrix(args, "inverse(M)", square=True)
    try:
        return matrix.inverse()
    except ZeroDivisionError:
        raise ValueError(
            "inverse(M) requires a nonsingular matrix; this matrix is "
            "singular (its determinant is 0)."
        )
    except ValueError as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "inverse(M) could not invert this matrix: %s. Check that it is "
            "square and nonsingular." % detail
        )


def _localcas_rank(*args):
    matrix = _localcas_one_matrix(args, "rank(M)")
    return matrix.rank()


def _localcas_trace(*args):
    matrix = _localcas_one_matrix(args, "trace(M)", square=True)
    return matrix.trace()


def _localcas_rref(*args):
    matrix = _localcas_one_matrix(args, "rref(M)")
    return matrix.rref()


def _localcas_charpoly(*args):
    matrix = _localcas_one_matrix(args, "charpoly(M)", square=True)
    return matrix.charpoly()


def _localcas_sorted(items, key=lambda item: item):
    try:
        return sorted(items, key=key)
    except Exception:
        try:
            return sorted(items, key=lambda item: str(key(item)))
        except Exception:
            return list(items)


class _LocalcasEigenvalues:
    def __init__(self, values):
        self.values = list(values)

    def __iter__(self):
        return iter(self.values)

    def __len__(self):
        return len(self.values)

    def __getitem__(self, index):
        return self.values[index]

    def __str__(self):
        return "{" + ", ".join(str(value) for value in self.values) + "}"

    def to_latex(self):
        entries = ", ".join(
            str(_sage_latex(value)) for value in self.values
        )
        return "\\left\\{" + entries + "\\right\\}"


def _localcas_eigenvalues(*args):
    matrix = _localcas_one_matrix(args, "eigenvalues(M)", square=True)
    try:
        values = matrix.eigenvalues()
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "eigenvalues(M) could not compute the eigenvalues: %s." % detail
        )
    return _LocalcasEigenvalues(_localcas_sorted(values))


class _LocalcasEigenvectors:
    def __init__(self, entries):
        self.entries = list(entries)

    def __iter__(self):
        return iter(self.entries)

    def __len__(self):
        return len(self.entries)

    def __getitem__(self, index):
        return self.entries[index]

    def __str__(self):
        parts = []
        for eigenvalue, vectors, multiplicity in self.entries:
            rendered = "[" + ", ".join(str(vector) for vector in vectors) + "]"
            part = "lambda = %s: %s" % (eigenvalue, rendered)
            if multiplicity != 1:
                part += " (algebraic multiplicity %s)" % multiplicity
            parts.append(part)
        return "; ".join(parts)

    def to_latex(self):
        parts = []
        for eigenvalue, vectors, multiplicity in self.entries:
            eigenvalue_tex = str(_sage_latex(eigenvalue))
            rendered_vectors = []
            for vector in vectors:
                rendered = _vector_latex(vector)
                if rendered is None:
                    rendered = str(_sage_latex(vector))
                rendered_vectors.append(rendered)
            part = "\\lambda = %s:\\ \\left[%s\\right]" % (
                eigenvalue_tex,
                ",\\ ".join(rendered_vectors),
            )
            if multiplicity != 1:
                part += "\\ (\\text{algebraic multiplicity } %s)" % multiplicity
            parts.append(part)
        return "\\left\\{ " + ";\\ ".join(parts) + " \\right\\}"


def _localcas_eigenvectors(*args):
    matrix = _localcas_one_matrix(args, "eigenvectors(M)", square=True)
    try:
        entries = matrix.eigenvectors_right()
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "eigenvectors(M) could not compute the eigenvectors: %s." % detail
        )
    return _LocalcasEigenvectors(
        _localcas_sorted(entries, key=lambda entry: entry[0])
    )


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
            ", ".join("%s = %s" % (variable, value) for variable, value in pairs)
            for pairs in self.solutions
        ]
        if len(rendered) == 1:
            return rendered[0]
        return "{" + "; ".join(rendered) + "}"

    def to_latex(self):
        rendered = [
            ",\\ ".join(
                "%s = %s" % (_sage_latex(variable), _sage_latex(value))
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
                "solve(...) expects a list of equations with `=`, such as "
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
    }
    for name, symbol in _ode_marker_symbols().items():
        ns[name] = symbol
    for name in _FRIENDLY_SAGE_NAMES:
        if name in _NS:
            ns[name] = _NS[name]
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
    if not is_ode and not is_pde and not is_transform:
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
            value = _eval_replay(code, ns) if replay else _eval_with_autovar(code, ns)
            _sync_friendly_namespace(ns)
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
