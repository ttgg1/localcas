# SciPy physical constants (`#name`) alias metadata, slug normalization, and
# runtime resolution. Values are never hardcoded here: everything is resolved
# lazily from the installed scipy.constants at evaluation time.

import os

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

_PHYSICAL_CONSTANT_SLUG_RE = re.compile(r"^[a-z0-9]+(?:_[a-z0-9]+)+$")
_PHYSICAL_CONSTANT_HIDE_SCIPY_ENV = "LOCALCAS_TEST_HIDE_SCIPY"


def _localcas_import_scipy_constants():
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
    return re.sub(r"[^a-z0-9]+", "_", key.lower()).strip("_")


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


def _localcas_physical_constant__(name):
    if not isinstance(name, str):
        raise ValueError("physical constant name must be a string")
    _key, value, unit, _uncertainty = _localcas_physical_constant_resolve(name)
    unit_text = unit.strip() if isinstance(unit, str) else ""
    if not unit_text:
        return _sage_SR(value)
    exact = _localcas_exact_from_float(value)
    units = _localcas_parse_unit_expr(unit_text)
    if not units:
        return _sage_SR(value)
    return _localcas_attach_units(exact, units)


_LOCALCAS_CONSTANTS_UNAVAILABLE_MESSAGE = (
    "SciPy is not available in the configured Sage Python; "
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

