def _localcas_variables(value):
    try:
        return _localcas_filter_unit_variables(value.variables())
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
        return _localcas_unit_add_sub(lhs, rhs, op)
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


