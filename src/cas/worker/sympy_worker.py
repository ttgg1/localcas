"""Long-lived localcas SymPy worker.

Reads JSON line requests from stdin and writes JSON line responses to the
saved original stdout. Generated expressions are parsed as Python syntax and
evaluated by a small AST walker over an explicit SymPy helper namespace; no
Python eval/exec, imports, attribute access, or arbitrary code execution is
available. User output is captured separately so prints cannot corrupt the
protocol stream.
"""

import ast
import io
import json
import re as _re
import sys

_PROTO_OUT = sys.__stdout__

_import_out = io.StringIO()
_import_err = io.StringIO()
_saved_out = sys.stdout
_saved_err = sys.stderr
sys.stdout = _import_out
sys.stderr = _import_err
try:
    import sympy
    import sympy as _sympy
    try:
        import mpmath
    except Exception:
        mpmath = None
finally:
    sys.stdout = _saved_out
    sys.stderr = _saved_err

_sympy_version = sympy.__version__

# ---------------------------------------------------------------------------
# Unsupported feature and friendly-error helpers
# ---------------------------------------------------------------------------


class _LocalcasUnsupported(Exception):
    pass


class _LocalcasNameError(Exception):
    def __init__(self, name):
        super().__init__(name)
        self.name = name


def _unsupported_message(feature):
    return (
        "unsupported by SymPy backend: %s; select SageMath in Settings for %s."
        % (feature, feature)
    )


def _unsupported(feature):
    return _LocalcasUnsupported(_unsupported_message(feature))


def _unsupported_construct(detail):
    return _LocalcasUnsupported(
        "unsupported by SymPy backend: unknown construct `%s`; select SageMath "
        "in Settings for advanced Sage-only helpers." % detail
    )


# ---------------------------------------------------------------------------
# SciPy physical constants catalog (shared alias/response semantics)
# ---------------------------------------------------------------------------

_PHYSICAL_CONSTANT_ALIASES = {
    "c": "speed of light in vacuum",
    "speed_of_light": "speed of light in vacuum",
    "mu_0": "vacuum mag. permeability",
    "epsilon_0": "vacuum electric permittivity",
    "h": "Planck constant",
    "Planck": "Planck constant",
    "hbar": "reduced Planck constant",
    "G": "Newtonian constant of gravitation",
    "gravitational_constant": "Newtonian constant of gravitation",
    "g": "standard acceleration of gravity",
    "e": "elementary charge",
    "elementary_charge": "elementary charge",
    "eV": "electron volt",
    "electron_volt": "electron volt",
    "R": "molar gas constant",
    "gas_constant": "molar gas constant",
    "alpha": "fine-structure constant",
    "fine_structure": "fine-structure constant",
    "N_A": "Avogadro constant",
    "Avogadro": "Avogadro constant",
    "k": "Boltzmann constant",
    "Boltzmann": "Boltzmann constant",
    "k_B": "Boltzmann constant",
    "sigma": "Stefan-Boltzmann constant",
    "Stefan_Boltzmann": "Stefan-Boltzmann constant",
    "Wien": "Wien wavelength displacement law constant",
    "Rydberg": "Rydberg constant",
    "m_e": "electron mass",
    "electron_mass": "electron mass",
    "m_p": "proton mass",
    "proton_mass": "proton mass",
    "m_n": "neutron mass",
    "neutron_mass": "neutron mass",
    "u": "atomic mass constant",
    "atomic_mass": "atomic mass constant",
}

_PHYSICAL_CONSTANT_SLUG_RE = _re.compile(r"^[a-z0-9]+(?:_[a-z0-9]+)+$")
_PHYSICAL_CONSTANT_HIDE_SCIPY_ENV = "LOCALCAS_TEST_HIDE_SCIPY"


def _localcas_import_scipy_constants():
    import os

    if os.environ.get(_PHYSICAL_CONSTANT_HIDE_SCIPY_ENV) == "1":
        raise ImportError("SciPy is hidden by %s" % _PHYSICAL_CONSTANT_HIDE_SCIPY_ENV)
    import scipy.constants as scipy_constants

    return scipy_constants


def _localcas_scipy_constants():
    try:
        module = _localcas_import_scipy_constants()
        table = module.physical_constants
    except Exception as exc:
        raise ValueError(
            "physical constants are unavailable because SciPy (scipy.constants) "
            "could not be imported: %s" % exc
        )
    return module, table


def _localcas_physical_constant_slug(key):
    return _re.sub(r"[^a-z0-9]+", "_", key.lower()).strip("_")


def _localcas_physical_constant_key(name, table):
    if name in _PHYSICAL_CONSTANT_ALIASES:
        key = _PHYSICAL_CONSTANT_ALIASES[name]
        if key not in table:
            raise ValueError(
                "physical constant `#%s` is unavailable in this SciPy version "
                "(missing key %r)" % (name, key)
            )
        return key
    if not _PHYSICAL_CONSTANT_SLUG_RE.match(name):
        raise ValueError(
            "unknown physical constant `#%s`; use a supported alias such as "
            "`#c` or a lowercase SciPy slug such as `#electron_mass`" % name
        )
    for key in table:
        if _localcas_physical_constant_slug(key) == name:
            return key
    raise ValueError(
        "unknown physical constant `#%s`; see the Constants catalog for "
        "supported #name constants" % name
    )


def _localcas_physical_constant_resolve(name, table=None):
    if table is None:
        _module, table = _localcas_scipy_constants()
    key = _localcas_physical_constant_key(name, table)
    value, unit, uncertainty = table[key]
    return key, float(value), unit, uncertainty


def __localcas_physical_constant__(name):
    if not isinstance(name, str):
        raise ValueError("physical constant name must be a string")
    _key, value, _unit, _uncertainty = _localcas_physical_constant_resolve(name)
    return _sympy.Float(str(value))


_LOCALCAS_CONSTANTS_UNAVAILABLE_MESSAGE = (
    "SciPy is not available in the configured SymPy Python; "
    "physical constants are unavailable."
)


def _localcas_physical_constant_aliases_by_key():
    by_key = {}
    for alias, key in _PHYSICAL_CONSTANT_ALIASES.items():
        by_key.setdefault(key, []).append(alias)
    return by_key


def _localcas_constants_unavailable_response():
    return {
        "type": "constants",
        "id": 0,
        "ok": True,
        "available": False,
        "codata": None,
        "entries": [],
        "error": {
            "kind": "ImportError",
            "message": _LOCALCAS_CONSTANTS_UNAVAILABLE_MESSAGE,
        },
    }


def _localcas_physical_constants_catalog():
    try:
        module = _localcas_import_scipy_constants()
        table = module.physical_constants
    except Exception:
        return _localcas_constants_unavailable_response()
    try:
        codata = module._codata._current_codata
        if not isinstance(codata, str) or not codata.strip():
            raise ValueError("SciPy did not report a CODATA provenance version")
        aliases_by_key = _localcas_physical_constant_aliases_by_key()
        for key in aliases_by_key:
            if key not in table:
                raise ValueError(
                    "SciPy physical_constants is missing key %r referenced "
                    "by a named constant alias" % key
                )
        entries = []
        for key in sorted(table):
            value, unit, uncertainty = table[key]
            entries.append(
                {
                    "name": _localcas_physical_constant_slug(key),
                    "title": key,
                    "aliases": list(aliases_by_key.get(key, ())),
                    "scipy_key": key,
                    "value": repr(float(value)),
                    "unit": str(unit),
                    "uncertainty": repr(float(uncertainty)),
                    "relative_uncertainty": repr(float(module.precision(key))),
                }
            )
        return {
            "type": "constants",
            "id": 0,
            "ok": True,
            "available": True,
            "codata": codata,
            "entries": entries,
            "error": None,
        }
    except Exception as exc:
        return {
            "type": "constants",
            "id": 0,
            "ok": False,
            "available": False,
            "codata": None,
            "entries": [],
            "error": {"kind": type(exc).__name__, "message": str(exc)},
        }


# ---------------------------------------------------------------------------
# Explicit safe SymPy helper namespace
# ---------------------------------------------------------------------------

_NS = {}
_SYMBOLIC_CONSTANTS = set()
_MISSING = object()
_MATRIX_BASE = _sympy.MatrixBase


def _named_constant(name, symbol_name):
    try:
        return _sympy.Float(str(getattr(mpmath, name)), 30)
    except Exception:
        return _sympy.Symbol(symbol_name)


pi = _sympy.pi
e = _sympy.E
oo = _sympy.oo
I = _sympy.I
golden_ratio = _sympy.GoldenRatio
euler_gamma = _sympy.EulerGamma
catalan = _sympy.Catalan
log2 = _sympy.log(2)
khinchin = _named_constant("khinchin", "khinchin")
glaisher = _named_constant("glaisher", "glaisher")
twinprime = _named_constant("twinprime", "twinprime")
mertens = _named_constant("mertens", "mertens")


def _require_scalar(value, call):
    if isinstance(value, (_MATRIX_BASE, list, tuple)):
        raise ValueError("%s expects a scalar expression." % call)
    return value


def _require_symbol(value, call):
    if not isinstance(value, _sympy.Symbol):
        raise ValueError(
            "%s expects a variable name, e.g. x." % call
        )
    return value


def _require_matrix(value, call):
    if not isinstance(value, _MATRIX_BASE):
        raise ValueError(
            "%s expects a matrix; write a matrix literal such as [[1, 2], [3, 4]]."
            % call
        )
    return value


def _require_square(value, call):
    matrix = _require_matrix(value, call)
    if matrix.rows != matrix.cols:
        raise ValueError(
            "%s expects a square matrix, got %d x %d."
            % (call, matrix.rows, matrix.cols)
        )
    return matrix


def _require_vector(value, call, position):
    if not isinstance(value, _MATRIX_BASE) or not (
        value.rows == 1 or value.cols == 1
    ):
        raise ValueError(
            "%s expects a vector for %s, got %s. "
            "Use a vector literal such as [1, 2, 3]."
            % (call, position, type(value).__name__)
        )
    return list(value)


def _infer_variables(value):
    symbols = set()
    try:
        if isinstance(value, _MATRIX_BASE):
            for component in value:
                symbols.update(getattr(component, "free_symbols", set()))
        else:
            symbols.update(getattr(value, "free_symbols", set()))
    except Exception:
        return []
    names = sorted(
        (symbol for symbol in symbols if str(symbol) not in _SYMBOLIC_CONSTANTS),
        key=str,
    )
    return names


def _is_equation(value):
    return bool(getattr(value, "is_Equality", False))


def _equation_difference(value):
    if _is_equation(value):
        return value.lhs - value.rhs
    return value


def _sorted_solutions(solutions):
    try:
        return sorted(list(solutions), key=_sympy.default_sort_key)
    except Exception:
        return list(solutions)


def _solve_auto(equation):
    variables = _infer_variables(equation)
    if len(variables) != 1:
        if variables:
            detail = "found %d free variables (%s)" % (
                len(variables),
                ", ".join(str(variable) for variable in variables),
            )
        else:
            detail = "found no free variables"
        raise ValueError(
            "solve(...) with one argument needs exactly one free variable; "
            "%s. Pass the variable explicitly, e.g. solve(equation, x), or "
            "use solve([equations], [variables]) for a system." % detail
        )
    variable = variables[0]
    try:
        return _sorted_solutions(
            _sympy.solve(_equation_difference(equation), variable)
        )
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "solve(...) could not solve this equation: %s. "
            "Check the equation and variable." % detail
        )


def _solve_one(equation, variable):
    _require_symbol(variable, "solve(equation, variable)")
    if not _is_equation(equation):
        raise ValueError(
            "solve(equation, variable) expects an equation with `=` or `==`, "
            "e.g. solve(x^2 = 4, x) or solve([equations], [variables]) for a "
            "system."
        )
    try:
        return _sorted_solutions(
            _sympy.solve(_equation_difference(equation), variable)
        )
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "solve(equation, variable) could not solve this equation: %s. "
            "Check the equation and variable." % detail
        )


def _solve_system(equations, variables=_MISSING):
    if not isinstance(equations, (list, tuple)) or not equations:
        raise ValueError(
            "solve(...) expects a non-empty list of equations and optionally a "
            "variable list."
        )
    expressions = []
    for equation in equations:
        if not _is_equation(equation):
            raise ValueError(
                "solve(...) equation list entries must be equations with `=` or `==`."
            )
        expressions.append(equation.lhs - equation.rhs)
    if variables is _MISSING:
        variable_list = _infer_variables(_sympy.Tuple(*expressions))
    else:
        if not isinstance(variables, (list, tuple)) or not variables:
            raise ValueError(
                "solve([equations], [variables]) expects a non-empty variable list."
            )
        variable_list = [
            _require_symbol(variable, "solve([equations], [variables])")
            for variable in variables
        ]
    if not variable_list:
        raise ValueError(
            "solve(...) needs at least one variable; pass a variable list or "
            "include free variables in the equations."
        )
    try:
        solutions = _sympy.solve(expressions, variable_list, dict=True)
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "solve(...) could not solve this system: %s. Check the equations "
            "and variable list." % detail
        )
    if not solutions:
        raise ValueError(
            "solve(...) found no solution for this system; check that the "
            "equations are consistent and the variable list is correct."
        )
    requested_names = {str(variable) for variable in variable_list}
    normalized = []
    for solution in solutions:
        if not isinstance(solution, dict):
            raise ValueError(
                "solve(...) could not format the system solution; try a "
                "simpler linear system."
            )
        by_name = {str(key): value for key, value in solution.items()}
        for variable in variable_list:
            if str(variable) not in by_name:
                raise ValueError(
                    "solve(...) did not determine %s; the system may be "
                    "underdetermined or the variable list may be wrong."
                    % variable
                )
        for value in by_name.values():
            for free in getattr(value, "free_symbols", set()):
                if str(free) not in requested_names:
                    raise ValueError(
                        "solve(...) expected a determined system with a unique "
                        "solution; this system is underdetermined. Add "
                        "equations or reduce the variables."
                    )
        normalized.append(
            {variable: by_name[str(variable)] for variable in variable_list}
        )
    try:
        normalized.sort(
            key=lambda item: tuple(
                _sympy.sstr(item[variable]) for variable in variable_list
            )
        )
    except Exception:
        pass
    return normalized


def N(expr, digits=_MISSING):
    if digits is _MISSING:
        return _sympy.N(expr)
    try:
        digit_count = int(digits)
    except Exception:
        raise ValueError(
            "approx(expr, digits) expects an integer number of digits, e.g. "
            "approx(pi, 10)."
        )
    if digit_count <= 0:
        raise ValueError("approx(expr, digits) expects a positive digit count.")
    return _sympy.N(expr, digit_count)


def var(name):
    if not isinstance(name, str) or not name:
        raise ValueError("var(name) expects a non-empty variable name string.")
    return _sympy.Symbol(name)


def integrate(expr, symbol=_MISSING, lower=_MISSING, upper=_MISSING):
    if symbol is _MISSING:
        raise ValueError("integrate(expr, x) expects an integration variable.")
    _require_symbol(symbol, "integrate")
    if lower is _MISSING and upper is _MISSING:
        return _sympy.integrate(expr, symbol)
    if lower is not _MISSING and upper is not _MISSING:
        return _sympy.integrate(expr, (symbol, lower, upper))
    raise ValueError(
        "integrate(expr, x, lower, upper) expects both bounds or neither."
    )


def diff(expr, symbol, *orders):
    _require_symbol(symbol, "diff")
    rendered_orders = []
    for order in orders:
        try:
            rendered_orders.append(int(order))
        except Exception:
            raise ValueError("diff order must be a non-negative integer.")
    return _sympy.diff(expr, symbol, *rendered_orders)


def limit(expr, symbol, target):
    _require_symbol(symbol, "limit")
    return _sympy.limit(expr, symbol, target)


def sum(expr, symbol, lower, upper):
    _require_symbol(symbol, "sum")
    return _sympy.Sum(expr, (symbol, lower, upper)).doit()


def product(expr, symbol, lower, upper):
    _require_symbol(symbol, "product")
    return _sympy.Product(expr, (symbol, lower, upper)).doit()


def __localcas_taylor__(expr, symbol, point, order):
    _require_symbol(symbol, "__localcas_taylor__")
    try:
        order_int = int(order)
    except Exception:
        raise ValueError("taylor(...) order must be a non-negative integer.")
    if order_int < 0:
        raise ValueError("taylor(...) order must be a non-negative integer.")
    return _sympy.series(expr, symbol, point, order_int + 1).removeO()


def __localcas_taylor_auto__(expr):
    variables = _infer_variables(expr)
    if len(variables) != 1:
        if variables:
            detail = "found %d free variables" % len(variables)
        else:
            detail = "found no free variables"
        raise ValueError(
            "taylor(expr) needs exactly one free variable to infer the expansion "
            "variable; %s. Pass it explicitly, e.g. taylor(expr, x=0)." % detail
        )
    return __localcas_taylor__(expr, variables[0], _sympy.Integer(0), 3)


def __localcas_nint__(expr, symbol, lower, upper):
    _require_symbol(symbol, "nint")
    try:
        result = _sympy.Integral(expr, (symbol, lower, upper)).evalf()
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "nint(...) could not numerically integrate this expression over "
            "the given bounds: %s. Check that the integrand has exactly one "
            "free variable and that the bounds are numeric (inf/-inf allowed)."
            % detail
        )
    if getattr(result, "free_symbols", set()):
        raise ValueError(
            "nint(...) could not evaluate to a numeric value; check the bounds "
            "and integrand."
        )
    return result


def __localcas_find_root__(expr, symbol, lower, upper):
    _require_symbol(symbol, "find_root")
    expression = _equation_difference(expr)
    try:
        return _sympy.nsolve(expression, symbol, (lower, upper))
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "find_root(...) could not find a root in the given bracket: %s. "
            "Check that the expression changes sign between the bounds and "
            "uses a single free variable." % detail
        )


def __localcas_nsolve__(equation, symbol, guess):
    _require_symbol(symbol, "nsolve")
    if not _is_equation(equation):
        raise ValueError(
            "nsolve(equation, x=guess) expects an equation with `=` or `==`, "
            "e.g. nsolve(cos(x) = x, x=0.7)."
        )
    try:
        numeric_guess = float(_sympy.N(guess))
    except Exception:
        raise ValueError(
            "nsolve(equation, x=guess) expects a numeric starting guess, e.g. "
            "x=0.7."
        )
    try:
        return _sympy.nsolve(
            equation.lhs - equation.rhs, symbol, numeric_guess
        )
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "nsolve(...) could not find a root starting from %s: %s. Try a "
            "different starting guess or check the equation."
            % (numeric_guess, detail)
        )


def matrix(rows):
    if not isinstance(rows, (list, tuple)) or not rows:
        raise ValueError(
            "matrix(...) expects non-empty rows such as [[1, 2], [3, 4]]."
        )
    converted = []
    columns = None
    for row in rows:
        if not isinstance(row, (list, tuple)) or not row:
            raise ValueError(
                "matrix(...) expects non-empty rows such as [[1, 2], [3, 4]]."
            )
        for entry in row:
            if isinstance(entry, (_MATRIX_BASE, list, tuple)):
                raise ValueError(
                    "matrix entries must be scalar expressions; nested matrices "
                    "are not supported."
                )
        if columns is None:
            columns = len(row)
        elif len(row) != columns:
            raise ValueError(
                "matrix rows must all have the same number of columns."
            )
        converted.append(list(row))
    return _sympy.Matrix(converted)


def vector(items):
    if not isinstance(items, (list, tuple)) or not items:
        raise ValueError("vector(...) expects a non-empty list of components.")
    for item in items:
        if isinstance(item, (_MATRIX_BASE, list, tuple)):
            raise ValueError(
                "vector components must be scalar expressions; nested vectors "
                "are not supported."
            )
    return _sympy.Matrix(list(items))


def det(matrix):
    return _require_square(matrix, "det(M)").det()


def transpose(matrix):
    return _require_matrix(matrix, "transpose(M)").T


def inverse(matrix):
    checked = _require_square(matrix, "inverse(M)")
    if checked.det() == 0:
        raise ValueError(
            "inverse(M) requires a nonsingular matrix; this matrix is "
            "singular (its determinant is 0)."
        )
    try:
        return checked.inv()
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "inverse(M) could not invert this matrix: %s. Check that it is "
            "square and nonsingular." % detail
        )


def rank(matrix):
    return _require_matrix(matrix, "rank(M)").rank()


def trace(matrix):
    return _require_square(matrix, "trace(M)").trace()


def rref(matrix):
    return _require_matrix(matrix, "rref(M)").rref()[0]


def eigenvalues(matrix):
    checked = _require_square(matrix, "eigenvalues(M)")
    try:
        return _sorted_solutions(checked.eigenvals(multiple=True))
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "eigenvalues(M) could not compute the eigenvalues: %s." % detail
        )


def eigenvectors(matrix):
    checked = _require_square(matrix, "eigenvectors(M)")
    try:
        entries = []
        for value, multiplicity, vectors in sorted(
            checked.eigenvects(), key=lambda item: _sympy.default_sort_key(item[0])
        ):
            entries.append(
                (
                    value,
                    multiplicity,
                    [_sympy.Matrix(vector) for vector in vectors],
                )
            )
        return entries
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "eigenvectors(M) could not compute the eigenvectors: %s." % detail
        )


def charpoly(matrix):
    checked = _require_square(matrix, "charpoly(M)")
    try:
        return checked.charpoly().as_expr()
    except Exception as exc:
        detail = str(exc) or type(exc).__name__
        raise ValueError(
            "charpoly(M) could not compute the characteristic polynomial: %s."
            % detail
        )


def _coordinates(coords, call, inferred, vector_length=None):
    if coords is _MISSING or coords is None:
        if len(inferred) != 1:
            if inferred:
                detail = "found %d free variables" % len(inferred)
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
        return list(inferred)
    if isinstance(coords, _MATRIX_BASE):
        components = list(coords)
    elif isinstance(coords, (list, tuple)):
        components = list(coords)
    else:
        raise ValueError(
            "%s expects coordinates as a list such as [x, y, z], got %s."
            % (call, type(coords).__name__)
        )
    if not components:
        raise ValueError(
            "%s expects at least one coordinate, e.g. [x, y, z]." % call
        )
    for component in components:
        if not isinstance(component, _sympy.Symbol):
            raise ValueError(
                "%s expects coordinates to be variable names such as [x, y, z]."
                % call
            )
    if vector_length is not None and len(components) != vector_length:
        raise ValueError(
            "%s expects %d coordinates matching the vector length, got %d. "
            "Pass a coordinate list such as [x, y, z]."
            % (call, vector_length, len(components))
        )
    return components


def dot(u, v):
    left = _require_vector(u, "dot(u, v)", "the first argument")
    right = _require_vector(v, "dot(u, v)", "the second argument")
    if len(left) != len(right):
        raise ValueError(
            "dot(u, v) expects vectors of the same length, got lengths %d and %d."
            % (len(left), len(right))
        )
    return _sympy.Add(*[a * b for a, b in zip(left, right)])


def cross(u, v):
    left = _require_vector(u, "cross(u, v)", "the first argument")
    right = _require_vector(v, "cross(u, v)", "the second argument")
    if len(left) != 3 or len(right) != 3:
        raise ValueError(
            "cross(u, v) expects two 3-dimensional vectors, got lengths %d and %d."
            % (len(left), len(right))
        )
    return _sympy.Matrix(
        [
            left[1] * right[2] - left[2] * right[1],
            left[2] * right[0] - left[0] * right[2],
            left[0] * right[1] - left[1] * right[0],
        ]
    )


def norm(u):
    components = _require_vector(u, "norm(u)", "its argument")
    return _sympy.sqrt(
        _sympy.Add(*[component * _sympy.conjugate(component) for component in components])
    )


def grad(f, coords=_MISSING):
    _require_scalar(f, "grad(f, [x, y, z])")
    coordinates = _coordinates(coords, "grad", _infer_variables(f))
    return _sympy.Matrix([_sympy.diff(f, coordinate) for coordinate in coordinates])


def div(field, coords=_MISSING):
    components = _require_vector(field, "div(F, [x, y, z])", "its argument")
    inferred = _infer_variables(_sympy.Matrix(components))
    coordinates = _coordinates(
        coords, "div", inferred, len(components)
    )
    return _sympy.Add(
        *[
            _sympy.diff(component, coordinate)
            for component, coordinate in zip(components, coordinates)
        ]
    )


def curl(field, coords=_MISSING):
    components = _require_vector(field, "curl(F, [x, y, z])", "its argument")
    if len(components) != 3:
        raise ValueError(
            "curl(F, [x, y, z]) expects a 3-dimensional vector field, got length %d."
            % len(components)
        )
    inferred = _infer_variables(_sympy.Matrix(components))
    coordinates = _coordinates(coords, "curl", inferred, 3)
    x, y, z = coordinates
    f1, f2, f3 = components
    return _sympy.Matrix(
        [
            _sympy.diff(f3, y) - _sympy.diff(f2, z),
            _sympy.diff(f1, z) - _sympy.diff(f3, x),
            _sympy.diff(f2, x) - _sympy.diff(f1, y),
        ]
    )


def laplacian(f, coords=_MISSING):
    _require_scalar(f, "laplacian(f, [x, y, z])")
    coordinates = _coordinates(coords, "laplacian", _infer_variables(f))
    return _sympy.Add(
        *[_sympy.diff(f, coordinate, 2) for coordinate in coordinates]
    )


def polar(radius, theta):
    _require_scalar(radius, "polar(r, theta)")
    _require_scalar(theta, "polar(r, theta)")
    return radius * _sympy.exp(_sympy.I * theta)


def rect(radius, theta):
    _require_scalar(radius, "rect(r, theta)")
    _require_scalar(theta, "rect(r, theta)")
    return radius * _sympy.cos(theta) + _sympy.I * radius * _sympy.sin(theta)


def abs(value):
    return _sympy.Abs(value)


def conjugate(value):
    return _sympy.conjugate(value)


def re(value):
    return _sympy.re(value)


def im(value):
    return _sympy.im(value)


def arg(value):
    return _sympy.arg(value)


def binomial(n, k):
    return _sympy.binomial(n, k)


def factorial(value):
    return _sympy.factorial(value)


def falling_factorial(n, k):
    return _sympy.ff(n, k)


def rising_factorial(n, k):
    return _sympy.rf(n, k)


def multinomial(*parts):
    if len(parts) < 2:
        raise ValueError(
            "multinomial(...) expects at least 2 parts, got %d." % len(parts)
        )
    total = _sympy.Add(*parts)
    denominator = _sympy.Mul(*[_sympy.factorial(part) for part in parts])
    return _sympy.factorial(total) / denominator


def __localcas_gamma__(value):
    return _sympy.gamma(value)


def __localcas_eq__(lhs, rhs):
    return _sympy.Eq(lhs, rhs)


def __localcas_solve_auto__(equation):
    return _solve_auto(equation)


def __localcas_solve_one__(equation, variable):
    return _solve_one(equation, variable)


def __localcas_solve_system__(*args):
    if len(args) == 1:
        return _solve_system(args[0])
    if len(args) == 2:
        return _solve_system(args[0], args[1])
    raise ValueError(
        "solve(...) expects a list of equations and optionally a variable list."
    )




# ---------------------------------------------------------------------------
# Function inspection helper (backend-neutral structured payload)
# ---------------------------------------------------------------------------


def _lc_inspect_number(value):
    """Return (is_real_numeric, real_or_complex_text, real_value_or_none)."""
    try:
        approx = _sympy.N(value, 15)
        real = float(_sympy.re(approx))
        imag = float(_sympy.im(approx))
        if real != real or imag != imag:
            return False, None, None
        if abs(imag) <= 1e-9 * max(1.0, abs(real)):
            return True, "%g" % real, real
        return False, "%.6g%+.6gi" % (real, imag), None
    except Exception:
        return None, None, None


def _lc_inspect_solve(expr, symbol):
    """Solve expr == 0 for symbol, returning (root, multiplicity) pairs."""
    try:
        if expr.is_polynomial(symbol):
            roots = _sympy.roots(expr, symbol)
            if roots:
                return list(roots.items())
    except Exception:
        pass
    solutions = _sympy.solve(expr, symbol)
    if isinstance(solutions, dict):
        return list(solutions.items())
    if not isinstance(solutions, (list, tuple, set)):
        solutions = [solutions]
    out = []
    for root in solutions:
        try:
            if symbol in getattr(root, "free_symbols", set()):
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
            sub = _sympy.N(deriv.subs(symbol, _sympy.Float(sample, 15)), 12)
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


def _lc_inspect_plain_text(value):
    try:
        return _sympy.sstr(value)
    except Exception:
        return str(value)


def __localcas_inspect__(expr, var_name=None, point=None, order=3, lower=-5, upper=5):
    """Compose existing SymPy operations into one structured inspect payload."""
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
        variables = sorted(expr.free_symbols, key=str)
        if len(variables) != 1:
            raise ValueError(
                "inspect(expr) needs exactly one free variable; found %d." % len(variables)
            )
        symbol = variables[0]
    else:
        symbol = _sympy.Symbol(str(var_name))
    point_expr = _sympy.Integer(0) if point is None else point
    point_text = _lc_inspect_plain_text(point_expr)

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

    original_text = _lc_inspect_plain_text(expr)
    try:
        simplified = _sympy.simplify(expr)
        simplified_text = _lc_inspect_plain_text(simplified)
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
    form_candidates = [
        ("factored", "Factored form", lambda: _sympy.factor(expr), None),
        ("expanded", "Expanded form", lambda: _sympy.expand(expr), None),
        (
            "partial_fractions",
            "Partial fractions",
            lambda: _sympy.apart(expr, symbol),
            "Assumes a nonzero denominator on the original expression's domain.",
        ),
        (
            "rationalized",
            "Rationalized form",
            lambda: _sympy.radsimp(expr),
            "Rationalization may assume a sign or branch for radicals; verify on the original domain.",
        ),
        ("trigonometric", "Trigonometric simplification", lambda: _sympy.trigsimp(expr), None),
    ]
    if hasattr(_sympy, "hypersimp"):
        form_candidates.append(
            ("hyperbolic", "Hyperbolic simplification", lambda: _sympy.hypersimp(expr), None)
        )
    else:
        data["forms"].append(
            {
                "kind": "hyperbolic",
                "label": "Hyperbolic simplification",
                "status": "unsupported",
                "reason": "This SymPy installation does not provide hyperbolic simplification (hypersimp).",
            }
        )
    for kind, label, compute, caveat in form_candidates:
        try:
            value = compute()
            text = _lc_inspect_plain_text(value).strip()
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

    # Derivatives (first three orders, each guarded independently).
    derivatives = []
    d1 = None
    d2 = None
    d3 = None
    try:
        d1 = _sympy.diff(expr, symbol)
        derivatives.append(d1)
    except Exception as exc:
        unsupported.append({"section": "derivatives", "reason": "First derivative failed: %s" % exc})
    if d1 is not None:
        try:
            d2 = _sympy.diff(d1, symbol)
            derivatives.append(d2)
        except Exception as exc:
            data["warnings"].append("Second derivative unavailable: %s" % exc)
        try:
            d3 = _sympy.diff(d2, symbol) if d2 is not None else None
            if d3 is not None:
                derivatives.append(d3)
        except Exception as exc:
            data["warnings"].append("Third derivative unavailable: %s" % exc)
    if derivatives:
        keys = ["derivative1", "derivative2", "derivative3"]
        for index, derivative in enumerate(derivatives):
            data[keys[index]] = _lc_inspect_plain_text(derivative)
            try:
                simplified_deriv = _lc_inspect_plain_text(_sympy.simplify(derivative))
                if simplified_deriv != data[keys[index]]:
                    data[keys[index] + "_simplified"] = simplified_deriv
            except Exception:
                pass

    # Taylor / Maclaurin expansion.
    try:
        series = _sympy.series(expr, symbol, point_expr, order_int + 1).removeO()
        data["taylor"] = {
            "point": point_text,
            "order": order_int,
            "polynomial": _lc_inspect_plain_text(series),
            "remainder_note": "Truncated polynomial through degree n (no big-O remainder shown). Valid where the function is analytic near the expansion point.",
        }
    except Exception as exc:
        unsupported.append({"section": "taylor", "reason": "Series expansion failed: %s" % exc})

    # Roots (real first, complex separately, with multiplicity when available).
    try:
        root_pairs = _lc_inspect_solve(expr, symbol)
        if len(root_pairs) > 64:
            root_pairs = root_pairs[:64]
            data["warnings"].append("Root list truncated to 64 entries.")
        real_entries = []
        complex_entries = []
        for root, multiplicity in root_pairs:
            expression_text = _lc_inspect_plain_text(root)
            kind, text, numeric = _lc_inspect_number(root)
            try:
                is_real = root.is_real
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
                value = complex(
                    _sympy.N(expr.subs(symbol, _sympy.Float(point, 15)), 12)
                )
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

    # Stationary points and classification (real roots only).
    if d1 is not None:
        try:
            critical_pairs = _lc_inspect_solve(d1, symbol)
            if len(critical_pairs) > 64:
                critical_pairs = critical_pairs[:64]
                data["warnings"].append("Stationary-point list truncated to 64 entries.")
            for root, _multiplicity in critical_pairs:
                root_kind, _root_text, root_numeric = _lc_inspect_number(root)
                try:
                    root_is_real = root.is_real
                except Exception:
                    root_is_real = None
                is_real_root = (
                    root_is_real is True
                    or (root_is_real is None and root_kind is True)
                )
                if root_kind is False or root_is_real is False or not is_real_root:
                    continue
                x_text = _lc_inspect_plain_text(root)
                kind, approx_text, x_numeric = _lc_inspect_number(root)
                try:
                    y_value = expr.subs(symbol, root)
                    y_text = _lc_inspect_plain_text(y_value)
                except Exception:
                    y_value = None
                    y_text = "unavailable"
                classification = "critical point (classification unavailable)"
                second_text = None
                note = None
                derivative_checks = []
                for order in range(2, 9):
                    try:
                        derivative_value = _sympy.diff(expr, symbol, order).subs(symbol, root)
                    except Exception as exc:
                        note = "Derivative %(order)d evaluation failed: %(exc)s" % {
                            "order": order,
                            "exc": exc,
                        }
                        break
                    if order == 2:
                        second_text = _lc_inspect_plain_text(derivative_value)
                    try:
                        is_zero = bool(_sympy.simplify(derivative_value) == 0)
                    except Exception:
                        try:
                            is_zero = bool(derivative_value == 0)
                        except Exception:
                            is_zero = False
                    _vkind, _vtext, value_numeric = _lc_inspect_number(derivative_value)
                    if value_numeric is None and not is_zero:
                        try:
                            if derivative_value.is_positive:
                                value_numeric = 1.0
                            elif derivative_value.is_negative:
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
            unsupported.append({"section": "stationary", "reason": "Stationary-point analysis failed: %s" % exc})

    # Monotonicity, concavity, and inflection intervals.
    if d1 is not None:
        try:
            d1_roots = _lc_inspect_solve(d1, symbol)
            numeric_roots = _lc_inspect_real_numeric_roots(d1_roots)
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
            d2_roots = _lc_inspect_solve(d2, symbol)
            numeric_roots = _lc_inspect_real_numeric_roots(d2_roots)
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
                    left = complex(_sympy.N(d2.subs(symbol, _sympy.Float(root - 0.25, 15)), 12))
                    right = complex(_sympy.N(d2.subs(symbol, _sympy.Float(root + 0.25, 15)), 12))
                    if left.imag != 0.0 or right.imag != 0.0:
                        continue
                    if not (left.real * right.real < 0.0):
                        continue
                    y_value = complex(_sympy.N(expr.subs(symbol, _sympy.Float(root, 15)), 12))
                    y_numeric = y_value.real if abs(y_value.imag) < 1e-8 else None
                    stationary = False
                    if d1 is not None:
                        try:
                            d1_value = complex(
                                _sympy.N(d1.subs(symbol, _sympy.Float(root, 15)), 12)
                            )
                            stationary = abs(d1_value) < 1e-6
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

    # Limits, asymptotes, continuity and domain.
    try:
        limits = []
        for target_name, target_value in [("oo", _sympy.oo), ("-oo", -_sympy.oo)]:
            try:
                value = _sympy.limit(expr, symbol, target_value)
                value_text = _lc_inspect_plain_text(value)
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
            denominator = _sympy.denom(_sympy.together(expr))
            if denominator != 1:
                denom_pairs = _lc_inspect_solve(denominator, symbol)
                for root, _mult in denom_pairs[:24]:
                    _kind, approx, numeric = _lc_inspect_number(root)
                    if numeric is None:
                        continue
                    left_limit = right_limit = None
                    left_error = right_error = None
                    try:
                        left_limit = _sympy.limit(expr, symbol, root, "-")
                    except Exception as exc:
                        left_error = str(exc)
                    try:
                        right_limit = _sympy.limit(expr, symbol, root, "+")
                    except Exception as exc:
                        right_error = str(exc)
                    left_text = (
                        _lc_inspect_plain_text(left_limit)
                        if left_limit is not None
                        else "unavailable (%s)" % (left_error or "limit failed")
                    )
                    right_text = (
                        _lc_inspect_plain_text(right_limit)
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
        # Oblique asymptotes when a finite linear asymptote exists at infinity.
        try:
            m = _sympy.limit(expr / symbol, symbol, _sympy.oo)
            m_num = _lc_inspect_number(m)
            if m_num[2] is not None and abs(m_num[2]) > 1e-9:
                b = _sympy.limit(expr - m * symbol, symbol, _sympy.oo)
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

    # Domain via SymPy calculus utilities when available.
    try:
        from sympy.calculus.util import continuous_domain

        domain = continuous_domain(expr, symbol, _sympy.S.Reals)
        data["domain"] = _lc_inspect_plain_text(domain)
    except Exception:
        pass

    # Symmetry and periodicity.
    try:
        mirrored = expr.subs(symbol, -symbol)
        even = _sympy.simplify(mirrored - expr) == 0
        odd = _sympy.simplify(mirrored + expr) == 0
        if even:
            data["symmetry"].append("even")
        elif odd:
            data["symmetry"].append("odd")
        else:
            data["symmetry"].append("neither even nor odd")
    except Exception:
        pass
    try:
        from sympy.calculus.util import periodicity as _lc_periodicity

        period = _lc_periodicity(expr, symbol)
        if period is not None:
            data["periodicity"] = _lc_inspect_plain_text(period)
    except Exception:
        pass

    # Notable values table.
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
            x_expr = _sympy.Float(point, 15)
            row = {"x": _lc_inspect_fmt(point)}
            for key, source in [("f", expr), ("f1", d1), ("f2", d2)]:
                if source is None:
                    row[key] = "unavailable"
                    continue
                try:
                    row[key] = _lc_inspect_plain_text(_sympy.N(source.subs(symbol, x_expr), 12))
                except Exception:
                    row[key] = "unavailable"
            data["notable_values"].append(row)
    except Exception as exc:
        data["warnings"].append("Notable values table unavailable: %s" % exc)

    # Polynomial / rational anatomy and fixed points.
    try:
        anatomy = {"kind": "general function", "intercepts": [], "fixed_points": [], "removable_holes": []}
        try:
            poly = _sympy.Poly(expr, symbol)
            anatomy["kind"] = "polynomial"
            anatomy["degree"] = int(poly.degree())
            anatomy["leading"] = _lc_inspect_plain_text(poly.LC())
            anatomy["factorization"] = _lc_inspect_plain_text(_sympy.factor(expr))
        except Exception:
            numerator, denominator = _sympy.fraction(_sympy.together(expr))
            if denominator != 1:
                anatomy["kind"] = "rational function"
                anatomy["numerator"] = _lc_inspect_plain_text(numerator)
                anatomy["denominator"] = _lc_inspect_plain_text(denominator)
                anatomy["factorization"] = _lc_inspect_plain_text(_sympy.factor(expr))
                try:
                    common = _sympy.gcd(_sympy.Poly(numerator, symbol), _sympy.Poly(denominator, symbol))
                    if common.degree() > 0:
                        anatomy["removable_holes"] = [
                            _lc_inspect_plain_text(root)
                            for root, _m in _sympy.roots(common.as_expr(), symbol).items()
                        ]
                except Exception:
                    pass
        try:
            intercept = _sympy.N(expr.subs(symbol, 0), 12)
            anatomy["intercepts"].append("f(0) = %s" % _lc_inspect_plain_text(intercept))
        except Exception:
            pass
        try:
            fixed_pairs = _lc_inspect_solve(expr - symbol, symbol)
            data["fixed_points"] = [_lc_inspect_plain_text(root) for root, _m in fixed_pairs[:16]]
            anatomy["fixed_points"] = list(data["fixed_points"])
        except Exception:
            pass
        data["polynomial"] = anatomy
    except Exception as exc:
        data["warnings"].append("Polynomial/rational anatomy unavailable: %s" % exc)
        data["removable_holes"] = []

    # Optional extras: antiderivative, definite integral, curvature/arc length.
    try:
        antiderivative = _sympy.integrate(expr, symbol)
        data["antiderivative"] = _lc_inspect_plain_text(antiderivative)
    except Exception:
        pass
    try:
        definite = _sympy.integrate(expr, (symbol, _sympy.Float(lower_float), _sympy.Float(upper_float)))
        value = _sympy.N(definite, 12)
        if not getattr(value, "free_symbols", set()):
            data["definite_integral"] = "%s on [%s, %s]" % (
                _lc_inspect_plain_text(value),
                _lc_inspect_fmt(lower_float),
                _lc_inspect_fmt(upper_float),
            )
    except Exception:
        pass
    if d1 is not None and d2 is not None:
        try:
            curvature = _sympy.simplify(_sympy.Abs(d2) / (1 + d1**2) ** _sympy.Rational(3, 2))
            data["curvature"] = "k(%s) = %s" % (symbol, _lc_inspect_plain_text(curvature))
        except Exception:
            pass
        try:
            arc_integrand = _sympy.sqrt(1 + d1**2)
            arc = _sympy.Integral(arc_integrand, (symbol, _sympy.Float(lower_float), _sympy.Float(upper_float)))
            arc_value = _sympy.N(arc, 10)
            if not getattr(arc_value, "free_symbols", set()):
                data["arc_length"] = "%s on [%s, %s]" % (
                    _lc_inspect_plain_text(arc_value),
                    _lc_inspect_fmt(lower_float),
                    _lc_inspect_fmt(upper_float),
                )
        except Exception:
            pass

    unsupported.append(
        {
            "section": "plot",
            "reason": "Plots require the SageMath backend; select SageMath in Settings to view the function graph.",
        }
    )
    return {"__localcas_inspect__": True, "data": data}


def sin(value):
    return _sympy.sin(value)


def cos(value):
    return _sympy.cos(value)


def tan(value):
    return _sympy.tan(value)


def cot(value):
    return _sympy.cot(value)


def sec(value):
    return _sympy.sec(value)


def csc(value):
    return _sympy.csc(value)


def asin(value):
    return _sympy.asin(value)


def acos(value):
    return _sympy.acos(value)


def atan(value):
    return _sympy.atan(value)


def sinh(value):
    return _sympy.sinh(value)


def cosh(value):
    return _sympy.cosh(value)


def tanh(value):
    return _sympy.tanh(value)


def log(value, base=_MISSING):
    if base is _MISSING:
        return _sympy.log(value)
    return _sympy.log(value, base)


def exp(value):
    return _sympy.exp(value)


def sqrt(value):
    return _sympy.sqrt(value)


def simplify(value):
    return _sympy.simplify(value)


def factor(value):
    return _sympy.factor(value)


def expand(value):
    return _sympy.expand(value)


_HELPERS = {
    "pi": pi,
    "e": e,
    "oo": oo,
    "I": I,
    "golden_ratio": golden_ratio,
    "euler_gamma": euler_gamma,
    "catalan": catalan,
    "log2": log2,
    "khinchin": khinchin,
    "glaisher": glaisher,
    "twinprime": twinprime,
    "mertens": mertens,
    "N": N,
    "var": var,
    "integrate": integrate,
    "diff": diff,
    "limit": limit,
    "sum": sum,
    "product": product,
    "__localcas_taylor__": __localcas_taylor__,
    "__localcas_taylor_auto__": __localcas_taylor_auto__,
    "__localcas_nint__": __localcas_nint__,
    "__localcas_find_root__": __localcas_find_root__,
    "__localcas_nsolve__": __localcas_nsolve__,
    "__localcas_solve_auto__": __localcas_solve_auto__,
    "__localcas_solve_one__": __localcas_solve_one__,
    "__localcas_solve_system__": __localcas_solve_system__,
    "__localcas_gamma__": __localcas_gamma__,
    "__localcas_eq__": __localcas_eq__,
    "__localcas_inspect__": __localcas_inspect__,
    "__localcas_physical_constant__": __localcas_physical_constant__,
    "matrix": matrix,
    "vector": vector,
    "det": det,
    "transpose": transpose,
    "inverse": inverse,
    "rank": rank,
    "trace": trace,
    "rref": rref,
    "eigenvalues": eigenvalues,
    "eigenvectors": eigenvectors,
    "charpoly": charpoly,
    "dot": dot,
    "cross": cross,
    "norm": norm,
    "grad": grad,
    "div": div,
    "curl": curl,
    "laplacian": laplacian,
    "polar": polar,
    "rect": rect,
    "abs": abs,
    "conjugate": conjugate,
    "re": re,
    "im": im,
    "arg": arg,
    "binomial": binomial,
    "factorial": factorial,
    "falling_factorial": falling_factorial,
    "rising_factorial": rising_factorial,
    "multinomial": multinomial,
    "sin": sin,
    "cos": cos,
    "tan": tan,
    "cot": cot,
    "sec": sec,
    "csc": csc,
    "asin": asin,
    "acos": acos,
    "atan": atan,
    "sinh": sinh,
    "cosh": cosh,
    "tanh": tanh,
    "log": log,
    "exp": exp,
    "sqrt": sqrt,
    "simplify": simplify,
    "factor": factor,
    "expand": expand,
}
_CALLABLE_NAMES = frozenset(
    name for name, value in _HELPERS.items() if callable(value)
)


# ---------------------------------------------------------------------------
# Safe generated-expression AST evaluation (no Python eval/exec)
# ---------------------------------------------------------------------------


def _exact_zero(value):
    if isinstance(value, bool):
        return False
    if isinstance(value, (int, float)):
        return value == 0
    try:
        return bool(value.is_zero)
    except Exception:
        return False


_STRING_LITERAL_HELPERS = frozenset(("var", "__localcas_physical_constant__", "__localcas_inspect__"))


def _contains_string(value):
    if isinstance(value, str):
        return True
    if isinstance(value, (list, tuple)):
        return any(_contains_string(item) for item in value)
    if isinstance(value, dict):
        return any(
            _contains_string(key) or _contains_string(item)
            for key, item in value.items()
        )
    return False


class _Evaluator:
    def __init__(self, env):
        self.env = env

    def evaluate(self, node):
        if isinstance(node, ast.Expression):
            return self.evaluate(node.body)
        if isinstance(node, ast.Constant):
            value = node.value
            if isinstance(value, str):
                raise _unsupported_construct("string literal")
            if isinstance(value, bool):
                return _sympy.true if value else _sympy.false
            if isinstance(value, int):
                return _sympy.Integer(value)
            if isinstance(value, float):
                return _sympy.Float(str(value))
            if value is None:
                return None
            raise _unsupported_construct(type(value).__name__)
        if isinstance(node, ast.Name):
            if node.id in self.env:
                return self.env[node.id]
            raise _LocalcasNameError(node.id)
        if isinstance(node, ast.BinOp):
            left = self.evaluate(node.left)
            right = self.evaluate(node.right)
            if isinstance(node.op, ast.Add):
                return left + right
            if isinstance(node.op, ast.Sub):
                return left - right
            if isinstance(node.op, ast.Mult):
                return left * right
            if isinstance(node.op, ast.Div):
                if _exact_zero(right):
                    raise ZeroDivisionError("division by zero")
                return left / right
            if isinstance(node.op, ast.Pow):
                return left**right
            raise _unsupported_construct(type(node.op).__name__)
        if isinstance(node, ast.UnaryOp):
            operand = self.evaluate(node.operand)
            if isinstance(node.op, ast.USub):
                return -operand
            if isinstance(node.op, ast.UAdd):
                return +operand
            raise _unsupported_construct(type(node.op).__name__)
        if isinstance(node, ast.Call):
            if node.keywords or not isinstance(node.func, ast.Name):
                raise _unsupported_construct("call")
            name = node.func.id
            if name not in _CALLABLE_NAMES:
                raise _unsupported_construct(name)
            function = self.env.get(name)
            if not callable(function):
                raise _unsupported_construct(name)
            arguments = []
            for argument in node.args:
                if (
                    name in _STRING_LITERAL_HELPERS
                    and isinstance(argument, ast.Constant)
                    and isinstance(argument.value, str)
                ):
                    arguments.append(argument.value)
                else:
                    arguments.append(self.evaluate(argument))
            if name not in _STRING_LITERAL_HELPERS and any(
                _contains_string(argument) for argument in arguments
            ):
                raise _unsupported_construct("string argument")
            result = function(*arguments)
            if _is_inspect_payload(result):
                return result
            if _contains_string(result):
                raise _unsupported_construct("string result")
            return result
        if isinstance(node, ast.List):
            return [self.evaluate(element) for element in node.elts]
        if isinstance(node, ast.Tuple):
            return tuple(self.evaluate(element) for element in node.elts)
        raise _unsupported_construct(type(node).__name__)


_MAX_AUTOVAR_RETRIES = 32


def _parse_generated(code):
    try:
        return ast.parse(code, "<localcas-sympy>", "eval")
    except SyntaxError as exc:
        message = exc.msg or str(exc)
        raise ValueError("invalid expression syntax: %s" % message)


def _is_inspect_payload(value):
    return isinstance(value, dict) and value.get("__localcas_inspect__") is True


def _eval_code(code, strict):
    tree = _parse_generated(code)
    created = []
    for _ in range(_MAX_AUTOVAR_RETRIES):
        env = dict(_HELPERS)
        for name, value in _NS.items():
            if name not in _HELPERS:
                env[name] = value
        try:
            value = _Evaluator(env).evaluate(tree)
            if _is_inspect_payload(value):
                return value, created
            if _contains_string(value):
                raise _unsupported_construct("string result")
            return value, created
        except _LocalcasNameError as exc:
            name = exc.name
            if (
                strict
                or name in _HELPERS
                or name.startswith("__")
                or not name.isidentifier()
            ):
                raise
            symbol = _sympy.Symbol(name)
            _NS[name] = symbol
            created.append(name)
    raise _LocalcasNameError(name)


# ---------------------------------------------------------------------------
# Request handling
# ---------------------------------------------------------------------------


def _format_value(value):
    if value is None:
        return None, None
    latex_value = None
    text_value = None
    try:
        rendered = _sympy.latex(value)
        if rendered is not None:
            latex_value = str(rendered)
    except Exception:
        latex_value = None
    try:
        rendered = _sympy.sstr(value)
        if rendered is not None:
            text_value = str(rendered)
    except Exception:
        try:
            text_value = str(value)
        except Exception:
            text_value = None
    return latex_value, text_value


def _friendly_exception(exc):
    if isinstance(exc, _LocalcasUnsupported):
        return "UnsupportedCapability", str(exc)
    if isinstance(exc, _LocalcasNameError):
        return "NameError", "name '%s' is not defined" % exc.name
    message = str(exc) or type(exc).__name__
    return type(exc).__name__, message


def _handle_evaluation(request):
    kind = request.get("kind")
    code = request.get("code")
    name = request.get("name")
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
            value, _created = _eval_code(code, strict=replay)
            if _is_inspect_payload(value):
                data = value.get("data") or {}
                if not isinstance(data, dict):
                    raise ValueError("inspect helper returned malformed data")
                response["inspect_data"] = data
                response["text"] = "Inspect analysis ready for %s" % data.get("var", "x")
            else:
                latex_value, text_value = _format_value(value)
                response["latex"] = latex_value
                response["text"] = text_value
        elif kind == "assignment":
            if not isinstance(name, str) or not name:
                raise ValueError("assignment requires a non-empty 'name'")
            if (
                not name.isidentifier()
                or name.startswith("__")
                or name in _HELPERS
            ):
                raise ValueError("invalid assignment name `%s`" % name)
            value, _created = _eval_code(code, strict=replay)
            _NS[name] = value
            if isinstance(value, _sympy.Symbol) and str(value) == name:
                _SYMBOLIC_CONSTANTS.add(name)
            else:
                _SYMBOLIC_CONSTANTS.discard(name)
            latex_value, text_value = _format_value(value)
            response["latex"] = latex_value
            response["text"] = text_value
        elif kind == "raw":
            raise _unsupported("raw backend code")
        elif kind == "plot":
            raise _unsupported("plots")
        else:
            raise _unsupported("unknown constructs")
    except BaseException as exc:
        response["ok"] = False
        error_kind, message = _friendly_exception(exc)
        response["error"] = {"kind": error_kind, "message": message}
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
                        "sage_version": _sympy_version,
                    }
                )
            elif request_type == "eval":
                response = _handle_evaluation(request)
                response["id"] = request_id
                _write_response(response)
            elif request_type == "constants":
                response = _localcas_physical_constants_catalog()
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
