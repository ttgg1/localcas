# Offline exact-factor unit catalog, dimensional analysis, conversions,
# unit-aware math function validation, and unit result formatting.

from decimal import Decimal, localcontext, ROUND_HALF_EVEN
from fractions import Fraction

from sage.rings.rational import Rational as _SageRational


def _localcas_qq_from_fraction(value):
    return _sage_QQ(value.numerator) / _sage_QQ(value.denominator)


def _localcas_qq_text(text):
    return _localcas_qq_from_fraction(Fraction(text))


def _localcas_exact_from_float(value):
    return _localcas_qq_from_fraction(Fraction(repr(float(value))))


def _localcas_pi_factor(numerator, denominator=1):
    return _sage_pi * _localcas_qq_from_fraction(Fraction(numerator, denominator))


def _localcas_dim_vector(
    length=0,
    mass=0,
    time=0,
    current=0,
    temperature=0,
    amount=0,
    luminous=0,
):
    return (
        Fraction(length),
        Fraction(mass),
        Fraction(time),
        Fraction(current),
        Fraction(temperature),
        Fraction(amount),
        Fraction(luminous),
    )


_LOCALCAS_DIMENSIONLESS = _localcas_dim_vector()
_LOCALCAS_DIM_LENGTH = _localcas_dim_vector(length=1)
_LOCALCAS_DIM_MASS = _localcas_dim_vector(mass=1)
_LOCALCAS_DIM_TIME = _localcas_dim_vector(time=1)
_LOCALCAS_DIM_CURRENT = _localcas_dim_vector(current=1)
_LOCALCAS_DIM_TEMPERATURE = _localcas_dim_vector(temperature=1)
_LOCALCAS_DIM_AMOUNT = _localcas_dim_vector(amount=1)
_LOCALCAS_DIM_LUMINOUS = _localcas_dim_vector(luminous=1)
_LOCALCAS_DIM_FREQUENCY = _localcas_dim_vector(time=-1)
_LOCALCAS_DIM_FORCE = _localcas_dim_vector(length=1, mass=1, time=-2)
_LOCALCAS_DIM_PRESSURE = _localcas_dim_vector(length=-1, mass=1, time=-2)
_LOCALCAS_DIM_ENERGY = _localcas_dim_vector(length=2, mass=1, time=-2)
_LOCALCAS_DIM_POWER = _localcas_dim_vector(length=2, mass=1, time=-3)
_LOCALCAS_DIM_CHARGE = _localcas_dim_vector(time=1, current=1)
_LOCALCAS_DIM_VOLTAGE = _localcas_dim_vector(
    length=2, mass=1, time=-3, current=-1
)
_LOCALCAS_DIM_CAPACITANCE = _localcas_dim_vector(
    length=-2, mass=-1, time=4, current=2
)
_LOCALCAS_DIM_RESISTANCE = _localcas_dim_vector(
    length=2, mass=1, time=-3, current=-2
)
_LOCALCAS_DIM_CONDUCTANCE = _localcas_dim_vector(
    length=-2, mass=-1, time=3, current=2
)
_LOCALCAS_DIM_MAGNETIC_FLUX = _localcas_dim_vector(
    length=2, mass=1, time=-2, current=-1
)
_LOCALCAS_DIM_MAGNETIC_FIELD = _localcas_dim_vector(
    mass=1, time=-2, current=-1
)
_LOCALCAS_DIM_INDUCTANCE = _localcas_dim_vector(
    length=2, mass=1, time=-2, current=-2
)
_LOCALCAS_DIM_ILLUMINANCE = _localcas_dim_vector(length=-2, luminous=1)
_LOCALCAS_DIM_DOSE = _localcas_dim_vector(length=2, time=-2)
_LOCALCAS_DIM_CATALYTIC = _localcas_dim_vector(time=-1, amount=1)
_LOCALCAS_DIM_VELOCITY = _localcas_dim_vector(length=1, time=-1)
_LOCALCAS_DIM_ACCELERATION = _localcas_dim_vector(length=1, time=-2)
_LOCALCAS_DIM_VOLUME = _localcas_dim_vector(length=3)
_LOCALCAS_DIM_WAVENUMBER = _localcas_dim_vector(length=-1)
_LOCALCAS_DIM_PERMITTIVITY = _localcas_dim_vector(
    length=-3, mass=-1, time=4, current=2
)

_LOCALCAS_BASE_DISPLAY_DIMENSIONS = (
    ("m", 0),
    ("kg", 1),
    ("s", 2),
    ("A", 3),
    ("K", 4),
    ("mol", 5),
    ("cd", 6),
)
_LOCALCAS_BASE_DIMENSION_NAMES = (
    "length",
    "mass",
    "time",
    "current",
    "temperature",
    "amount",
    "luminous intensity",
)
_LOCALCAS_BASE_SORT_ORDER = ("kg", "m", "s", "A", "K", "mol", "cd")


def _localcas_unit_entry(factor, dim, affine=None):
    return {
        "factor": factor,
        "dim": dim,
        "affine": affine,
    }


def _localcas_build_base_unit_metadata():
    q = _localcas_qq_text
    one = _sage_QQ(1)
    entries = {
        "m": _localcas_unit_entry(one, _LOCALCAS_DIM_LENGTH),
        "kg": _localcas_unit_entry(one, _LOCALCAS_DIM_MASS),
        "g": _localcas_unit_entry(q("0.001"), _LOCALCAS_DIM_MASS),
        "s": _localcas_unit_entry(one, _LOCALCAS_DIM_TIME),
        "A": _localcas_unit_entry(one, _LOCALCAS_DIM_CURRENT),
        "K": _localcas_unit_entry(one, _LOCALCAS_DIM_TEMPERATURE),
        "mol": _localcas_unit_entry(one, _LOCALCAS_DIM_AMOUNT),
        "cd": _localcas_unit_entry(one, _LOCALCAS_DIM_LUMINOUS),
        "Hz": _localcas_unit_entry(one, _LOCALCAS_DIM_FREQUENCY),
        "N": _localcas_unit_entry(one, _LOCALCAS_DIM_FORCE),
        "Pa": _localcas_unit_entry(one, _LOCALCAS_DIM_PRESSURE),
        "J": _localcas_unit_entry(one, _LOCALCAS_DIM_ENERGY),
        "W": _localcas_unit_entry(one, _LOCALCAS_DIM_POWER),
        "C": _localcas_unit_entry(one, _LOCALCAS_DIM_CHARGE),
        "V": _localcas_unit_entry(one, _LOCALCAS_DIM_VOLTAGE),
        "F": _localcas_unit_entry(one, _LOCALCAS_DIM_CAPACITANCE),
        "ohm": _localcas_unit_entry(one, _LOCALCAS_DIM_RESISTANCE),
        "S": _localcas_unit_entry(one, _LOCALCAS_DIM_CONDUCTANCE),
        "Wb": _localcas_unit_entry(one, _LOCALCAS_DIM_MAGNETIC_FLUX),
        "T": _localcas_unit_entry(one, _LOCALCAS_DIM_MAGNETIC_FIELD),
        "H": _localcas_unit_entry(one, _LOCALCAS_DIM_INDUCTANCE),
        "lm": _localcas_unit_entry(one, _LOCALCAS_DIM_LUMINOUS),
        "lx": _localcas_unit_entry(one, _LOCALCAS_DIM_ILLUMINANCE),
        "Bq": _localcas_unit_entry(one, _LOCALCAS_DIM_FREQUENCY),
        "Gy": _localcas_unit_entry(one, _LOCALCAS_DIM_DOSE),
        "Sv": _localcas_unit_entry(one, _LOCALCAS_DIM_DOSE),
        "kat": _localcas_unit_entry(one, _LOCALCAS_DIM_CATALYTIC),
        "rad": _localcas_unit_entry(one, _LOCALCAS_DIMENSIONLESS),
        "sr": _localcas_unit_entry(one, _LOCALCAS_DIMENSIONLESS),
        "deg": _localcas_unit_entry(
            _localcas_pi_factor(1, 180), _LOCALCAS_DIMENSIONLESS
        ),
        "degC": _localcas_unit_entry(
            one,
            _LOCALCAS_DIM_TEMPERATURE,
            affine=(one, q("273.15")),
        ),
        "degF": _localcas_unit_entry(
            q("5/9"),
            _LOCALCAS_DIM_TEMPERATURE,
            affine=(q("5/9"), q("45967/180")),
        ),
        "min": _localcas_unit_entry(q("60"), _LOCALCAS_DIM_TIME),
        "h": _localcas_unit_entry(q("3600"), _LOCALCAS_DIM_TIME),
        "day": _localcas_unit_entry(q("86400"), _LOCALCAS_DIM_TIME),
        "L": _localcas_unit_entry(q("0.001"), _LOCALCAS_DIM_VOLUME),
        "t": _localcas_unit_entry(q("1000"), _LOCALCAS_DIM_MASS),
        "ft": _localcas_unit_entry(q("0.3048"), _LOCALCAS_DIM_LENGTH),
        "in": _localcas_unit_entry(q("0.0254"), _LOCALCAS_DIM_LENGTH),
        "yd": _localcas_unit_entry(q("0.9144"), _LOCALCAS_DIM_LENGTH),
        "mi": _localcas_unit_entry(q("1609.344"), _LOCALCAS_DIM_LENGTH),
        "lb": _localcas_unit_entry(q("0.45359237"), _LOCALCAS_DIM_MASS),
        "eV": _localcas_unit_entry(q("1.602176634e-19"), _LOCALCAS_DIM_ENERGY),
        "angstrom": _localcas_unit_entry(q("1e-10"), _LOCALCAS_DIM_LENGTH),
        "barn": _localcas_unit_entry(
            q("1e-28"), _localcas_dim_vector(length=2)
        ),
        "u": _localcas_unit_entry(q("1.66053906892e-27"), _LOCALCAS_DIM_MASS),
        "au": _localcas_unit_entry(q("149597870700"), _LOCALCAS_DIM_LENGTH),
        "ly": _localcas_unit_entry(q("9460730472580800"), _LOCALCAS_DIM_LENGTH),
        "pc": _localcas_unit_entry(
            q("149597870700") * _sage_QQ(648000) / _sage_pi,
            _LOCALCAS_DIM_LENGTH,
        ),
        "bar": _localcas_unit_entry(q("100000"), _LOCALCAS_DIM_PRESSURE),
        "atm": _localcas_unit_entry(q("101325"), _LOCALCAS_DIM_PRESSURE),
        "torr": _localcas_unit_entry(q("101325/760"), _LOCALCAS_DIM_PRESSURE),
        "mmHg": _localcas_unit_entry(q("133.322387415"), _LOCALCAS_DIM_PRESSURE),
        "cal": _localcas_unit_entry(q("4.184"), _LOCALCAS_DIM_ENERGY),
        "erg": _localcas_unit_entry(q("1e-7"), _LOCALCAS_DIM_ENERGY),
        "dyn": _localcas_unit_entry(q("1e-5"), _LOCALCAS_DIM_FORCE),
        "G": _localcas_unit_entry(q("1e-4"), _LOCALCAS_DIM_MAGNETIC_FIELD),
        "Mx": _localcas_unit_entry(q("1e-8"), _LOCALCAS_DIM_MAGNETIC_FLUX),
        "Oe": _localcas_unit_entry(
            _sage_QQ(1000) / (4 * _sage_pi),
            _localcas_dim_vector(length=-1, current=1),
        ),
        "arcmin": _localcas_unit_entry(
            _localcas_pi_factor(1, 10800), _LOCALCAS_DIMENSIONLESS
        ),
        "arcsec": _localcas_unit_entry(
            _localcas_pi_factor(1, 648000), _LOCALCAS_DIMENSIONLESS
        ),
        "rpm": _localcas_unit_entry(
            _localcas_pi_factor(1, 30), _LOCALCAS_DIM_FREQUENCY
        ),
        "mph": _localcas_unit_entry(q("0.44704"), _LOCALCAS_DIM_VELOCITY),
        "Wh": _localcas_unit_entry(q("3600"), _LOCALCAS_DIM_ENERGY),
        # Worker-only unit atoms used by real SciPy physical_constants strings.
        "c": _localcas_unit_entry(q("299792458"), _LOCALCAS_DIM_VELOCITY),
        "E_h": _localcas_unit_entry(q("4.359744722206e-18"), _LOCALCAS_DIM_ENERGY),
        "C_90": _localcas_unit_entry(one, _LOCALCAS_DIM_CHARGE),
    }
    return entries


_LOCALCAS_UNIT_METADATA = _localcas_build_base_unit_metadata()

_LOCALCAS_PREFIXABLE_UNITS = frozenset(
    {
        "m",
        "g",
        "s",
        "A",
        "K",
        "mol",
        "cd",
        "Hz",
        "N",
        "Pa",
        "J",
        "W",
        "C",
        "V",
        "F",
        "ohm",
        "S",
        "Wb",
        "T",
        "H",
        "lm",
        "lx",
        "Bq",
        "Gy",
        "Sv",
        "kat",
        "rad",
        "sr",
        "L",
        "t",
        "eV",
        "bar",
        "cal",
        "Wh",
    }
)

_LOCALCAS_UNIT_ALIASES = {
    "m": "m",
    "meter": "m",
    "meters": "m",
    "metre": "m",
    "metres": "m",
    "kg": "kg",
    "kilogram": "kg",
    "kilograms": "kg",
    "g": "g",
    "gram": "g",
    "grams": "g",
    "s": "s",
    "sec": "s",
    "secs": "s",
    "second": "s",
    "seconds": "s",
    "A": "A",
    "amp": "A",
    "amps": "A",
    "ampere": "A",
    "amperes": "A",
    "K": "K",
    "kelvin": "K",
    "kelvins": "K",
    "mol": "mol",
    "mole": "mol",
    "moles": "mol",
    "cd": "cd",
    "candela": "cd",
    "candelas": "cd",
    "Hz": "Hz",
    "hertz": "Hz",
    "N": "N",
    "newton": "N",
    "newtons": "N",
    "Pa": "Pa",
    "pascal": "Pa",
    "pascals": "Pa",
    "J": "J",
    "joule": "J",
    "joules": "J",
    "W": "W",
    "watt": "W",
    "watts": "W",
    "C": "C",
    "coulomb": "C",
    "coulombs": "C",
    "V": "V",
    "volt": "V",
    "volts": "V",
    "F": "F",
    "farad": "F",
    "farads": "F",
    "ohm": "ohm",
    "ohms": "ohm",
    "Ohm": "ohm",
    "S": "S",
    "siemens": "S",
    "Wb": "Wb",
    "weber": "Wb",
    "webers": "Wb",
    "T": "T",
    "tesla": "T",
    "teslas": "T",
    "H": "H",
    "henry": "H",
    "henries": "H",
    "lm": "lm",
    "lumen": "lm",
    "lumens": "lm",
    "lx": "lx",
    "lux": "lx",
    "Bq": "Bq",
    "becquerel": "Bq",
    "becquerels": "Bq",
    "Gy": "Gy",
    "gray": "Gy",
    "grays": "Gy",
    "Sv": "Sv",
    "sievert": "Sv",
    "sieverts": "Sv",
    "kat": "kat",
    "katal": "kat",
    "katals": "kat",
    "rad": "rad",
    "radian": "rad",
    "radians": "rad",
    "sr": "sr",
    "steradian": "sr",
    "steradians": "sr",
    "deg": "deg",
    "degree": "deg",
    "degrees": "deg",
    "degC": "degC",
    "celsius": "degC",
    "Celsius": "degC",
    "degF": "degF",
    "fahrenheit": "degF",
    "Fahrenheit": "degF",
    "arcmin": "arcmin",
    "arcminute": "arcmin",
    "arcminutes": "arcmin",
    "arcsec": "arcsec",
    "arcsecond": "arcsec",
    "arcseconds": "arcsec",
    "rpm": "rpm",
    "min": "min",
    "minute": "min",
    "minutes": "min",
    "h": "h",
    "hr": "h",
    "hrs": "h",
    "hour": "h",
    "hours": "h",
    "day": "day",
    "days": "day",
    "L": "L",
    "l": "L",
    "liter": "L",
    "liters": "L",
    "litre": "L",
    "litres": "L",
    "t": "t",
    "tonne": "t",
    "tonnes": "t",
    "ft": "ft",
    "foot": "ft",
    "feet": "ft",
    "in": "in",
    "inch": "in",
    "inches": "in",
    "yd": "yd",
    "yard": "yd",
    "yards": "yd",
    "mi": "mi",
    "mile": "mi",
    "miles": "mi",
    "lb": "lb",
    "lbs": "lb",
    "pound": "lb",
    "pounds": "lb",
    "mph": "mph",
    "Wh": "Wh",
    "watt_hour": "Wh",
    "watt_hours": "Wh",
    "eV": "eV",
    "electronvolt": "eV",
    "electronvolts": "eV",
    "electron_volt": "eV",
    "electron_volts": "eV",
    "angstrom": "angstrom",
    "angstroms": "angstrom",
    "barn": "barn",
    "barns": "barn",
    "u": "u",
    "amu": "u",
    "atomic_mass_unit": "u",
    "au": "au",
    "AU": "au",
    "astronomical_unit": "au",
    "astronomical_units": "au",
    "ly": "ly",
    "lightyear": "ly",
    "lightyears": "ly",
    "light_year": "ly",
    "light_years": "ly",
    "pc": "pc",
    "parsec": "pc",
    "parsecs": "pc",
    "bar": "bar",
    "bars": "bar",
    "atm": "atm",
    "atmosphere": "atm",
    "atmospheres": "atm",
    "torr": "torr",
    "Torr": "torr",
    "mmHg": "mmHg",
    "cal": "cal",
    "calorie": "cal",
    "calories": "cal",
    "erg": "erg",
    "ergs": "erg",
    "dyn": "dyn",
    "dyne": "dyn",
    "dynes": "dyn",
    "G": "G",
    "gauss": "G",
    "Mx": "Mx",
    "maxwell": "Mx",
    "maxwells": "Mx",
    "Oe": "Oe",
    "oersted": "Oe",
    "oersteds": "Oe",
    # Worker-only unit atoms used by SciPy unit strings.
    "c": "c",
    "E_h": "E_h",
    "C_90": "C_90",
}

_LOCALCAS_UNIT_PREFIX_SPELLINGS = (
    ("yocto", "y"),
    ("zepto", "z"),
    ("atto", "a"),
    ("femto", "f"),
    ("pico", "p"),
    ("nano", "n"),
    ("micro", "u"),
    ("milli", "m"),
    ("centi", "c"),
    ("deci", "d"),
    ("deca", "da"),
    ("deka", "da"),
    ("hecto", "h"),
    ("kilo", "k"),
    ("mega", "M"),
    ("giga", "G"),
    ("tera", "T"),
    ("peta", "P"),
    ("exa", "E"),
    ("zetta", "Z"),
    ("yotta", "Y"),
    ("da", "da"),
    ("Y", "Y"),
    ("Z", "Z"),
    ("E", "E"),
    ("P", "P"),
    ("T", "T"),
    ("G", "G"),
    ("M", "M"),
    ("k", "k"),
    ("h", "h"),
    ("d", "d"),
    ("c", "c"),
    ("m", "m"),
    ("u", "u"),
    ("n", "n"),
    ("p", "p"),
    ("f", "f"),
    ("a", "a"),
    ("z", "z"),
    ("y", "y"),
)

_LOCALCAS_PREFIX_EXPONENTS = {
    "Y": 24,
    "Z": 21,
    "E": 18,
    "P": 15,
    "T": 12,
    "G": 9,
    "M": 6,
    "k": 3,
    "h": 2,
    "da": 1,
    "d": -1,
    "c": -2,
    "m": -3,
    "u": -6,
    "n": -9,
    "p": -12,
    "f": -15,
    "a": -18,
    "z": -21,
    "y": -24,
}


def _localcas_prefix_factor(symbol):
    return _localcas_qq_from_fraction(
        Fraction(10) ** _LOCALCAS_PREFIX_EXPONENTS[symbol]
    )


def _localcas_normalize_unit_spelling(raw):
    out = []
    index = 0
    length = len(raw)
    while index < length:
        char = raw[index]
        if char in ("µ", "μ"):
            out.append("u")
            index += 1
        elif char in ("Ω", "Ω"):
            out.append("ohm")
            index += 1
        elif char in ("Å", "å"):
            out.append("angstrom")
            index += 1
        elif char == "°":
            if index + 1 < length and raw[index + 1] == "C":
                out.append("degC")
                index += 2
            elif index + 1 < length and raw[index + 1] == "F":
                out.append("degF")
                index += 2
            else:
                out.append("deg")
                index += 1
        else:
            out.append(char)
            index += 1
    return "".join(out)


def _localcas_canonical_unit_id(raw):
    if not isinstance(raw, str) or not raw:
        return None
    spelling = _localcas_normalize_unit_spelling(raw)
    if spelling in _LOCALCAS_UNIT_ALIASES:
        return _LOCALCAS_UNIT_ALIASES[spelling]
    for prefix_text, prefix_symbol in _LOCALCAS_UNIT_PREFIX_SPELLINGS:
        if not spelling.startswith(prefix_text):
            continue
        rest = spelling[len(prefix_text):]
        if not rest:
            continue
        target = _LOCALCAS_UNIT_ALIASES.get(rest)
        if target is not None and target in _LOCALCAS_PREFIXABLE_UNITS:
            return prefix_symbol + target
    return None


def _localcas_unit_metadata(uid):
    if not isinstance(uid, str) or not uid:
        return None
    metadata = _LOCALCAS_UNIT_METADATA.get(uid)
    if metadata is not None:
        return metadata
    for symbol in sorted(
        _LOCALCAS_PREFIX_EXPONENTS, key=len, reverse=True
    ):
        if not uid.startswith(symbol):
            continue
        rest = uid[len(symbol):]
        if (
            not rest
            or rest not in _LOCALCAS_PREFIXABLE_UNITS
            or rest not in _LOCALCAS_UNIT_METADATA
        ):
            continue
        base = _LOCALCAS_UNIT_METADATA[rest]
        metadata = _localcas_unit_entry(
            _localcas_prefix_factor(symbol) * base["factor"],
            base["dim"],
        )
        _LOCALCAS_UNIT_METADATA[uid] = metadata
        return metadata
    return None

