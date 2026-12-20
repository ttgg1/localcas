class _LocalcasDistributionValidationError(ValueError):
    """Internal marker for intentional friendly distribution argument errors."""


def _localcas_dist_sr(value):
    return _sage_SR(value)


def _localcas_dist_free_names(values):
    names = set()
    for value in values:
        try:
            variables = value.variables()
        except Exception:
            variables = ()
        for variable in variables:
            if _localcas_is_unit_variable(variable):
                continue
            names.add(str(variable))
    return names


def _localcas_dist_fresh_sum_symbol(*values):
    used = _localcas_dist_free_names(values)
    candidate = "j"
    suffix = 0
    while candidate in used:
        candidate = "j%d" % suffix
        suffix += 1
    return _sage_SR.symbol(candidate)


def _localcas_dist_discrete_bound(value, helper):
    """Resolve a discrete CDF bound: concrete nonnegative integer or symbolic."""
    try:
        variables = tuple(value.variables())
    except Exception:
        variables = ()
    if variables:
        return None
    if isinstance(value, (int, _sage_Integer)):
        if value < 0:
            raise _LocalcasDistributionValidationError(
                "%s expects k to be a nonnegative integer, got %s."
                % (helper, value)
            )
        return int(value)
    raise _LocalcasDistributionValidationError(
        "%s expects k to be a nonnegative integer, got %s." % (helper, value)
    )


def _localcas_dist_normal_pdf(mu, sigma, x):
    mu = _localcas_dist_sr(mu)
    sigma = _localcas_dist_sr(sigma)
    x = _localcas_dist_sr(x)
    return _sage_exp(-((x - mu) ** 2) / (2 * sigma**2)) / (
        _sage_sqrt(2 * _sage_pi) * sigma
    )


def _localcas_dist_normal_cdf(mu, sigma, x):
    mu = _localcas_dist_sr(mu)
    sigma = _localcas_dist_sr(sigma)
    x = _localcas_dist_sr(x)
    return (1 + _sage_erf((x - mu) / (_sage_sqrt(2) * sigma))) / 2


def _localcas_dist_normal_mean(mu, sigma):
    return _localcas_dist_sr(mu)


def _localcas_dist_normal_variance(mu, sigma):
    return _localcas_dist_sr(sigma) ** 2


def _localcas_dist_normal_stddev(mu, sigma):
    return _localcas_dist_sr(sigma)


def _localcas_dist_binomial_pmf(n, p, k):
    p_sr = _localcas_dist_sr(p)
    return _sage_binomial(n, k) * p_sr**k * (1 - p_sr) ** (n - k)


def _localcas_dist_binomial_cdf(n, p, k):
    p_sr = _localcas_dist_sr(p)
    bound = _localcas_dist_discrete_bound(k, "binomial_cdf")
    if bound is None:
        j = _localcas_dist_fresh_sum_symbol(n, p_sr, k)
        return _sage_sum(
            _sage_binomial(n, j) * p_sr**j * (1 - p_sr) ** (n - j),
            j,
            0,
            k,
        )
    total = _localcas_dist_sr(0)
    for j in range(0, bound + 1):
        total += _sage_binomial(n, j) * p_sr**j * (1 - p_sr) ** (n - j)
    return total


def _localcas_dist_binomial_mean(n, p):
    return n * _localcas_dist_sr(p)


def _localcas_dist_binomial_variance(n, p):
    p_sr = _localcas_dist_sr(p)
    return n * p_sr * (1 - p_sr)


def _localcas_dist_binomial_stddev(n, p):
    p_sr = _localcas_dist_sr(p)
    return _sage_sqrt(n * p_sr * (1 - p_sr))


def _localcas_dist_poisson_pmf(lam, k):
    lam_sr = _localcas_dist_sr(lam)
    return lam_sr**k * _sage_exp(-lam_sr) / _sage_factorial(k)


def _localcas_dist_poisson_cdf(lam, k):
    lam_sr = _localcas_dist_sr(lam)
    bound = _localcas_dist_discrete_bound(k, "poisson_cdf")
    if bound is None:
        j = _localcas_dist_fresh_sum_symbol(lam_sr, k)
        return _sage_sum(
            lam_sr**j * _sage_exp(-lam_sr) / _sage_factorial(j),
            j,
            0,
            k,
        )
    total = _localcas_dist_sr(0)
    for j in range(0, bound + 1):
        total += lam_sr**j * _sage_exp(-lam_sr) / _sage_factorial(j)
    return total


def _localcas_dist_poisson_mean(lam):
    return _localcas_dist_sr(lam)


def _localcas_dist_poisson_variance(lam):
    return _localcas_dist_sr(lam)


def _localcas_dist_poisson_stddev(lam):
    return _sage_sqrt(_localcas_dist_sr(lam))


def _localcas_dist_exponential_pdf(lam, x):
    lam_sr = _localcas_dist_sr(lam)
    x_sr = _localcas_dist_sr(x)
    return lam_sr * _sage_exp(-lam_sr * x_sr)


def _localcas_dist_exponential_cdf(lam, x):
    lam_sr = _localcas_dist_sr(lam)
    x_sr = _localcas_dist_sr(x)
    return 1 - _sage_exp(-lam_sr * x_sr)


def _localcas_dist_exponential_mean(lam):
    return 1 / _localcas_dist_sr(lam)


def _localcas_dist_exponential_variance(lam):
    return 1 / _localcas_dist_sr(lam) ** 2


def _localcas_dist_exponential_stddev(lam):
    return 1 / _localcas_dist_sr(lam)


def _localcas_dist_uniform_pdf(a, b, x):
    a_sr = _localcas_dist_sr(a)
    b_sr = _localcas_dist_sr(b)
    return 1 / (b_sr - a_sr)


def _localcas_dist_uniform_cdf(a, b, x):
    a_sr = _localcas_dist_sr(a)
    b_sr = _localcas_dist_sr(b)
    x_sr = _localcas_dist_sr(x)
    return (x_sr - a_sr) / (b_sr - a_sr)


def _localcas_dist_uniform_mean(a, b):
    return (_localcas_dist_sr(a) + _localcas_dist_sr(b)) / 2


def _localcas_dist_uniform_variance(a, b):
    return (_localcas_dist_sr(b) - _localcas_dist_sr(a)) ** 2 / 12


def _localcas_dist_uniform_stddev(a, b):
    return (_localcas_dist_sr(b) - _localcas_dist_sr(a)) / _sage_sqrt(12)


def _localcas_dist_geometric_pmf(p, k):
    p_sr = _localcas_dist_sr(p)
    return p_sr * (1 - p_sr) ** (k - 1)


def _localcas_dist_geometric_cdf(p, k):
    p_sr = _localcas_dist_sr(p)
    return 1 - (1 - p_sr) ** k


def _localcas_dist_geometric_mean(p):
    return 1 / _localcas_dist_sr(p)


def _localcas_dist_geometric_variance(p):
    p_sr = _localcas_dist_sr(p)
    return (1 - p_sr) / p_sr**2


def _localcas_dist_geometric_stddev(p):
    p_sr = _localcas_dist_sr(p)
    return _sage_sqrt(1 - p_sr) / p_sr


def _localcas_dist_make(helper, signatures, arg_names, compute):
    def call(*args):
        if len(args) != len(arg_names):
            plural = "" if len(arg_names) == 1 else "s"
            raise ValueError(
                "%s expects %d argument%s, got %d; write `%s`."
                % (helper, len(arg_names), plural, len(args), signatures)
            )
        for name, value in zip(arg_names, args):
            kind = _localcas_numeric_kind(value)
            if kind is not None:
                raise ValueError(
                    "%s expects scalar arguments, but %s is %s."
                    % (helper, name, kind)
                )
        try:
            return compute(*args)
        except _LocalcasDistributionValidationError as exc:
            raise ValueError(str(exc)) from exc
        except Exception as exc:
            detail = str(exc) or type(exc).__name__
            raise ValueError(
                "%s could not evaluate these arguments: %s" % (helper, detail)
            ) from exc

    return call


_LOCALCAS_DISTRIBUTION_HELPERS = {
    "normal": _localcas_dist_make(
        "normal",
        "normal(mu, sigma, x)",
        ("mu", "sigma", "x"),
        _localcas_dist_normal_pdf,
    ),
    "normal_cdf": _localcas_dist_make(
        "normal_cdf",
        "normal_cdf(mu, sigma, x)",
        ("mu", "sigma", "x"),
        _localcas_dist_normal_cdf,
    ),
    "normal_mean": _localcas_dist_make(
        "normal_mean",
        "normal_mean(mu, sigma)",
        ("mu", "sigma"),
        _localcas_dist_normal_mean,
    ),
    "normal_variance": _localcas_dist_make(
        "normal_variance",
        "normal_variance(mu, sigma)",
        ("mu", "sigma"),
        _localcas_dist_normal_variance,
    ),
    "normal_stddev": _localcas_dist_make(
        "normal_stddev",
        "normal_stddev(mu, sigma)",
        ("mu", "sigma"),
        _localcas_dist_normal_stddev,
    ),
    "binomial": _localcas_dist_make(
        "binomial",
        "binomial(n, p, k)",
        ("n", "p", "k"),
        _localcas_dist_binomial_pmf,
    ),
    "binomial_cdf": _localcas_dist_make(
        "binomial_cdf",
        "binomial_cdf(n, p, k)",
        ("n", "p", "k"),
        _localcas_dist_binomial_cdf,
    ),
    "binomial_mean": _localcas_dist_make(
        "binomial_mean",
        "binomial_mean(n, p)",
        ("n", "p"),
        _localcas_dist_binomial_mean,
    ),
    "binomial_variance": _localcas_dist_make(
        "binomial_variance",
        "binomial_variance(n, p)",
        ("n", "p"),
        _localcas_dist_binomial_variance,
    ),
    "binomial_stddev": _localcas_dist_make(
        "binomial_stddev",
        "binomial_stddev(n, p)",
        ("n", "p"),
        _localcas_dist_binomial_stddev,
    ),
    "poisson": _localcas_dist_make(
        "poisson",
        "poisson(lambda, k)",
        ("lambda", "k"),
        _localcas_dist_poisson_pmf,
    ),
    "poisson_cdf": _localcas_dist_make(
        "poisson_cdf",
        "poisson_cdf(lambda, k)",
        ("lambda", "k"),
        _localcas_dist_poisson_cdf,
    ),
    "poisson_mean": _localcas_dist_make(
        "poisson_mean",
        "poisson_mean(lambda)",
        ("lambda",),
        _localcas_dist_poisson_mean,
    ),
    "poisson_variance": _localcas_dist_make(
        "poisson_variance",
        "poisson_variance(lambda)",
        ("lambda",),
        _localcas_dist_poisson_variance,
    ),
    "poisson_stddev": _localcas_dist_make(
        "poisson_stddev",
        "poisson_stddev(lambda)",
        ("lambda",),
        _localcas_dist_poisson_stddev,
    ),
    "exponential": _localcas_dist_make(
        "exponential",
        "exponential(lambda, x)",
        ("lambda", "x"),
        _localcas_dist_exponential_pdf,
    ),
    "exponential_cdf": _localcas_dist_make(
        "exponential_cdf",
        "exponential_cdf(lambda, x)",
        ("lambda", "x"),
        _localcas_dist_exponential_cdf,
    ),
    "exponential_mean": _localcas_dist_make(
        "exponential_mean",
        "exponential_mean(lambda)",
        ("lambda",),
        _localcas_dist_exponential_mean,
    ),
    "exponential_variance": _localcas_dist_make(
        "exponential_variance",
        "exponential_variance(lambda)",
        ("lambda",),
        _localcas_dist_exponential_variance,
    ),
    "exponential_stddev": _localcas_dist_make(
        "exponential_stddev",
        "exponential_stddev(lambda)",
        ("lambda",),
        _localcas_dist_exponential_stddev,
    ),
    "uniform": _localcas_dist_make(
        "uniform",
        "uniform(a, b, x)",
        ("a", "b", "x"),
        _localcas_dist_uniform_pdf,
    ),
    "uniform_cdf": _localcas_dist_make(
        "uniform_cdf",
        "uniform_cdf(a, b, x)",
        ("a", "b", "x"),
        _localcas_dist_uniform_cdf,
    ),
    "uniform_mean": _localcas_dist_make(
        "uniform_mean",
        "uniform_mean(a, b)",
        ("a", "b"),
        _localcas_dist_uniform_mean,
    ),
    "uniform_variance": _localcas_dist_make(
        "uniform_variance",
        "uniform_variance(a, b)",
        ("a", "b"),
        _localcas_dist_uniform_variance,
    ),
    "uniform_stddev": _localcas_dist_make(
        "uniform_stddev",
        "uniform_stddev(a, b)",
        ("a", "b"),
        _localcas_dist_uniform_stddev,
    ),
    "geometric": _localcas_dist_make(
        "geometric",
        "geometric(p, k)",
        ("p", "k"),
        _localcas_dist_geometric_pmf,
    ),
    "geometric_cdf": _localcas_dist_make(
        "geometric_cdf",
        "geometric_cdf(p, k)",
        ("p", "k"),
        _localcas_dist_geometric_cdf,
    ),
    "geometric_mean": _localcas_dist_make(
        "geometric_mean",
        "geometric_mean(p)",
        ("p",),
        _localcas_dist_geometric_mean,
    ),
    "geometric_variance": _localcas_dist_make(
        "geometric_variance",
        "geometric_variance(p)",
        ("p",),
        _localcas_dist_geometric_variance,
    ),
    "geometric_stddev": _localcas_dist_make(
        "geometric_stddev",
        "geometric_stddev(p)",
        ("p",),
        _localcas_dist_geometric_stddev,
    ),
}
