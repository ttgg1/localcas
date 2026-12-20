class _LocalcasStatisticsValidationError(ValueError):
    """Internal marker for intentional friendly statistics/statmech errors."""


def _localcas_statmech_kind(value):
    if isinstance(value, str):
        return "a string"
    kind = _localcas_numeric_kind(value)
    if kind is not None:
        return kind
    if isinstance(value, dict):
        return "a dict"
    if isinstance(value, (set, frozenset)):
        return "a set"
    if value is None:
        return "a None value"
    return None


def _localcas_stats_values(value, helper):
    if isinstance(value, _SageVector):
        entries = list(value)
    elif isinstance(value, (list, tuple)):
        entries = list(value)
    else:
        kind = _localcas_statmech_kind(value)
        if kind is None:
            kind = "a scalar value"
        raise _LocalcasStatisticsValidationError(
            "%s expects a vector or list of scalar values, got %s."
            % (helper, kind)
        )
    if not entries:
        raise _LocalcasStatisticsValidationError(
            "%s expects a non-empty vector or list of scalar values, got an "
            "empty one." % helper
        )
    values = []
    for index, entry in enumerate(entries, start=1):
        kind = _localcas_statmech_kind(entry)
        if kind is not None:
            raise _LocalcasStatisticsValidationError(
                "%s expects scalar list entries, but entry %d is %s."
                % (helper, index, kind)
            )
        values.append(_sage_SR(entry))
    return values


def _localcas_stats_mean(value):
    values = _localcas_stats_values(value, "mean")
    total = _sage_SR(0)
    for entry in values:
        total += entry
    return total / len(values)


def _localcas_stats_population_variance(helper, value):
    values = _localcas_stats_values(value, helper)
    count = len(values)
    total = _sage_SR(0)
    for entry in values:
        total += entry
    mean = total / count
    squares = _sage_SR(0)
    for entry in values:
        squares += (entry - mean) ** 2
    return squares / count


def _localcas_stats_variance(value):
    return _localcas_stats_population_variance("variance", value)


def _localcas_stats_stddev(value):
    return _sage_sqrt(_localcas_stats_population_variance("stddev", value))


def _localcas_stats_make(helper, signature, compute):
    def call(*args):
        if len(args) != 1:
            raise ValueError(
                "%s expects 1 argument, got %d; write `%s`."
                % (helper, len(args), signature)
            )
        try:
            return compute(*args)
        except _LocalcasStatisticsValidationError as exc:
            raise ValueError(str(exc)) from exc
        except Exception as exc:
            detail = str(exc) or type(exc).__name__
            raise ValueError(
                "%s could not evaluate these arguments: %s" % (helper, detail)
            ) from exc

    return call


def _localcas_statmech_scalar(value, helper, name):
    kind = _localcas_statmech_kind(value)
    if kind is not None:
        raise _LocalcasStatisticsValidationError(
            "%s expects scalar arguments, but %s is %s."
            % (helper, name, kind)
        )
    return _sage_SR(value)


def _localcas_statmech_positive(value, helper, name, label):
    scalar = _localcas_statmech_scalar(value, helper, name)
    try:
        variables = _localcas_filter_unit_variables(scalar.variables())
    except Exception:
        variables = ()
    if variables:
        return scalar
    try:
        nonpositive = bool(scalar <= 0)
    except Exception:
        return scalar
    if nonpositive:
        raise _LocalcasStatisticsValidationError(
            "%s expects %s to be positive (> 0), got %s."
            % (helper, label, scalar)
        )
    return scalar


def _localcas_statmech_boltzmann(energy, temperature):
    energy_sr = _localcas_statmech_scalar(energy, "boltzmann", "E")
    temperature_sr = _localcas_statmech_positive(
        temperature, "boltzmann", "T", "temperature scale T"
    )
    return _sage_exp(-energy_sr / temperature_sr)


def _localcas_statmech_fermi_dirac(energy, chemical, temperature):
    energy_sr = _localcas_statmech_scalar(energy, "fermi_dirac", "E")
    chemical_sr = _localcas_statmech_scalar(chemical, "fermi_dirac", "mu")
    temperature_sr = _localcas_statmech_positive(
        temperature, "fermi_dirac", "T", "temperature scale T"
    )
    return 1 / (_sage_exp((energy_sr - chemical_sr) / temperature_sr) + 1)


def _localcas_statmech_bose_einstein(energy, chemical, temperature):
    energy_sr = _localcas_statmech_scalar(energy, "bose_einstein", "E")
    chemical_sr = _localcas_statmech_scalar(chemical, "bose_einstein", "mu")
    temperature_sr = _localcas_statmech_positive(
        temperature, "bose_einstein", "T", "temperature scale T"
    )
    return 1 / (_sage_exp((energy_sr - chemical_sr) / temperature_sr) - 1)


def _localcas_statmech_maxwell_boltzmann(mass, temperature, speed):
    helper = "maxwell_boltzmann"
    mass_sr = _localcas_statmech_positive(mass, helper, "m", "mass m")
    temperature_sr = _localcas_statmech_positive(
        temperature, helper, "T", "temperature scale T"
    )
    speed_sr = _localcas_statmech_scalar(speed, helper, "v")
    return (
        _sage_sqrt(2 / _sage_pi)
        * (mass_sr / temperature_sr) ** (_sage_SR(3) / 2)
        * speed_sr**2
        * _sage_exp(-mass_sr * speed_sr**2 / (2 * temperature_sr))
    )


def _localcas_statmech_partition(levels, temperature):
    if not isinstance(levels, _SageMatrix):
        kind = _localcas_statmech_kind(levels)
        if kind is None:
            kind = "a scalar value"
        raise _LocalcasStatisticsValidationError(
            "partition expects levels to be a matrix of [energy, degeneracy] "
            "rows, got %s." % kind
        )
    rows = tuple(levels.rows())
    if not rows:
        raise _LocalcasStatisticsValidationError(
            "partition expects levels to have at least one [energy, degeneracy] "
            "row, got an empty matrix."
        )
    for index, row in enumerate(rows, start=1):
        if len(row) != 2:
            word = "entry" if len(row) == 1 else "entries"
            raise _LocalcasStatisticsValidationError(
                "partition expects each levels row [energy, degeneracy] to have "
                "exactly 2 entries, but row %d has %d %s."
                % (index, len(row), word)
            )
        for column, cell in enumerate(row, start=1):
            kind = _localcas_statmech_kind(cell)
            if kind is not None:
                raise _LocalcasStatisticsValidationError(
                    "partition expects scalar [energy, degeneracy] entries, but "
                    "row %d column %d is %s." % (index, column, kind)
                )
    temperature_sr = _localcas_statmech_positive(
        temperature, "partition", "T", "temperature scale T"
    )
    total = _sage_SR(0)
    for energy, degeneracy in rows:
        total += _sage_SR(degeneracy) * _sage_exp(
            -_sage_SR(energy) / temperature_sr
        )
    return total


def _localcas_statmech_make(helper, signature, arg_names, compute):
    def call(*args):
        if len(args) != len(arg_names):
            plural = "" if len(arg_names) == 1 else "s"
            raise ValueError(
                "%s expects %d argument%s, got %d; write `%s`."
                % (helper, len(arg_names), plural, len(args), signature)
            )
        try:
            return compute(*args)
        except _LocalcasStatisticsValidationError as exc:
            raise ValueError(str(exc)) from exc
        except Exception as exc:
            detail = str(exc) or type(exc).__name__
            raise ValueError(
                "%s could not evaluate these arguments: %s" % (helper, detail)
            ) from exc

    return call


_LOCALCAS_STATISTICS_HELPERS = {
    "mean": _localcas_stats_make(
        "mean",
        "mean(v)",
        _localcas_stats_mean,
    ),
    "variance": _localcas_stats_make(
        "variance",
        "variance(v)",
        _localcas_stats_variance,
    ),
    "stddev": _localcas_stats_make(
        "stddev",
        "stddev(v)",
        _localcas_stats_stddev,
    ),
}

_LOCALCAS_STATMECH_HELPERS = {
    "boltzmann": _localcas_statmech_make(
        "boltzmann",
        "boltzmann(E, T)",
        ("E", "T"),
        _localcas_statmech_boltzmann,
    ),
    "fermi_dirac": _localcas_statmech_make(
        "fermi_dirac",
        "fermi_dirac(E, mu, T)",
        ("E", "mu", "T"),
        _localcas_statmech_fermi_dirac,
    ),
    "bose_einstein": _localcas_statmech_make(
        "bose_einstein",
        "bose_einstein(E, mu, T)",
        ("E", "mu", "T"),
        _localcas_statmech_bose_einstein,
    ),
    "maxwell_boltzmann": _localcas_statmech_make(
        "maxwell_boltzmann",
        "maxwell_boltzmann(m, T, v)",
        ("m", "T", "v"),
        _localcas_statmech_maxwell_boltzmann,
    ),
    "partition": _localcas_statmech_make(
        "partition",
        "partition(levels, T)",
        ("levels", "T"),
        _localcas_statmech_partition,
    ),
}
