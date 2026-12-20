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
import os
import re
import sys

# When launched from a temporary script file (see interpreter.rs), unlink it
# after Python has read and compiled it so worker spawns leave no files behind.
_worker_file = globals().get("__file__")
if isinstance(_worker_file, str) and os.path.basename(_worker_file).startswith(
    "localcas-worker-"
):
    try:
        os.remove(_worker_file)
    except OSError:
        pass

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
    from sage.all import Integer as _sage_Integer
    from sage.all import binomial as _sage_binomial
    from sage.all import diff as _sage_diff
    from sage.all import erf as _sage_erf
    from sage.all import exp as _sage_exp
    from sage.all import factorial as _sage_factorial
    from sage.all import find_root as _sage_find_root
    from sage.all import gamma as _sage_gamma
    from sage.all import latex as _sage_latex
    from sage.all import matrix as _sage_matrix
    from sage.all import multinomial as _sage_multinomial
    from sage.all import numerical_integral as _sage_numerical_integral
    from sage.all import pi as _sage_pi
    from sage.all import solve as _sage_solve
    from sage.all import sqrt as _sage_sqrt
    from sage.all import sum as _sage_sum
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

