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
        "golden_ratio",
        "euler_gamma",
        "catalan",
        "log2",
        "khinchin",
        "glaisher",
        "twinprime",
        "mertens",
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


