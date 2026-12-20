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


def _localcas_dim_add(left, right, sign=1):
    return tuple(
        a + sign * b for a, b in zip(left, right)
    )


def _localcas_dim_scale(dim, exponent):
    return tuple(component * exponent for component in dim)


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


def _localcas_unit_tokenize(text):
    tokens = []
    index = 0
    length = len(text)
    while index < length:
        char = text[index]
        if char.isspace():
            index += 1
            continue
        if char in "*/^()+-":
            tokens.append((char, char, index, index + 1))
            index += 1
            continue
        if char.isdigit():
            start = index
            while index < length and text[index].isdigit():
                index += 1
            tokens.append(("number", text[start:index], start, index))
            continue
        if char.isalpha() or char == "_":
            start = index
            while index < length and (text[index].isalpha() or text[index] == "_"):
                index += 1
                if text[index - 1] == "_":
                    while index < length and (
                        text[index].isalnum() or text[index] == "_"
                    ):
                        index += 1
            tokens.append(("id", text[start:index], start, index))
            continue
        raise ValueError(
            "malformed unit expression: unexpected character %r" % char
        )
    return tokens


class _LocalcasUnitParser:
    def __init__(self, text):
        self.text = text
        self.tokens = _localcas_unit_tokenize(text)
        self.position = 0
        self.last_end = 0

    def peek(self):
        if self.position < len(self.tokens):
            return self.tokens[self.position]
        return None

    def consume(self):
        token = self.tokens[self.position]
        self.position += 1
        self.last_end = token[3]
        return token

    def parse(self):
        if not self.tokens:
            raise ValueError("malformed unit expression: expected a unit")
        result = self.parse_product()
        if self.peek() is not None:
            raise ValueError(
                "malformed unit expression: unexpected %r" % self.peek()[1]
            )
        return result

    def parse_product(self):
        result = self.parse_factor()
        while True:
            token = self.peek()
            if token is None:
                break
            if token[0] == "*":
                self.consume()
                result = self.multiply(result, self.parse_factor())
            elif token[0] == "/":
                self.consume()
                result = self.divide(result, self.parse_factor())
            elif token[0] in ("id", "("):
                result = self.multiply(result, self.parse_factor())
            else:
                break
        return result

    def parse_factor(self):
        token = self.peek()
        if token is None:
            raise ValueError("malformed unit expression: expected a unit")
        if token[0] == "(":
            self.consume()
            result = self.parse_product()
            closing = self.peek()
            if closing is None or closing[0] != ")":
                raise ValueError(
                    "malformed unit expression: missing closing parenthesis"
                )
            self.consume()
        elif token[0] == "id":
            self.consume()
            uid = _localcas_canonical_unit_id(token[1])
            if uid is None or _localcas_unit_metadata(uid) is None:
                raise ValueError("unknown unit `%s`" % token[1])
            result = {uid: Fraction(1)}
        else:
            raise ValueError(
                "malformed unit expression: expected a unit, got %r" % token[1]
            )
        exponent = self.parse_factor_exponent()
        if exponent is not None:
            result = self.raise_units(result, exponent)
        return result

    def parse_factor_exponent(self):
        token = self.peek()
        if token is None:
            return None
        if token[0] == "^":
            self.consume()
            return self.parse_caret_exponent()
        if token[0] == "number" and token[2] == self.last_end:
            self.consume()
            return Fraction(int(token[1]))
        if (
            token[0] in ("-", "+")
            and token[2] == self.last_end
            and self.position + 1 < len(self.tokens)
            and self.tokens[self.position + 1][0] == "number"
            and self.tokens[self.position + 1][2] == token[3]
        ):
            sign = self.consume()[0]
            number = self.consume()
            value = int(number[1])
            return Fraction(-value if sign == "-" else value)
        return None

    def parse_caret_exponent(self):
        token = self.peek()
        if token is None:
            raise ValueError(
                "malformed unit expression: expected an exponent after `^`"
            )
        if token[0] == "(":
            self.consume()
            sign = 1
            sign_token = self.peek()
            if sign_token is not None and sign_token[0] in ("+", "-"):
                if self.consume()[0] == "-":
                    sign = -1
            numerator_token = self.peek()
            if numerator_token is None or numerator_token[0] != "number":
                raise ValueError(
                    "malformed unit expression: expected a numeric exponent"
                )
            self.consume()
            denominator = 1
            slash = self.peek()
            if slash is not None and slash[0] == "/":
                self.consume()
                denominator_token = self.peek()
                if denominator_token is None or denominator_token[0] != "number":
                    raise ValueError(
                        "malformed unit expression: expected a rational exponent"
                    )
                self.consume()
                denominator = int(denominator_token[1])
                if denominator == 0:
                    raise ValueError(
                        "malformed unit expression: zero exponent denominator"
                    )
            closing = self.peek()
            if closing is None or closing[0] != ")":
                raise ValueError(
                    "malformed unit expression: missing closing parenthesis in exponent"
                )
            self.consume()
            return Fraction(sign * int(numerator_token[1]), denominator)
        sign = 1
        if token[0] in ("+", "-"):
            if self.consume()[0] == "-":
                sign = -1
            token = self.peek()
        if token is None or token[0] != "number":
            raise ValueError(
                "malformed unit expression: expected a numeric exponent after `^`"
            )
        self.consume()
        return Fraction(sign * int(token[1]))

    @staticmethod
    def multiply(left, right):
        result = dict(left)
        for uid, exponent in right.items():
            combined = result.get(uid, Fraction(0)) + exponent
            if combined:
                result[uid] = combined
            elif uid in result:
                del result[uid]
        return result

    @staticmethod
    def divide(left, right):
        result = dict(left)
        for uid, exponent in right.items():
            combined = result.get(uid, Fraction(0)) - exponent
            if combined:
                result[uid] = combined
            elif uid in result:
                del result[uid]
        return result

    @staticmethod
    def raise_units(units, exponent):
        result = {}
        for uid, power in units.items():
            combined = power * exponent
            if combined:
                result[uid] = combined
        return result


def _localcas_parse_unit_expr(text):
    if not isinstance(text, str):
        raise ValueError("unit expression must be a string")
    normalized = _localcas_normalize_unit_spelling(text)
    if not normalized.strip():
        raise ValueError("expected a non-empty unit expression")
    return _LocalcasUnitParser(normalized).parse()


def _localcas_unit_symbol_cache():
    return _localcas_unit_symbol_state


_localcas_unit_symbol_state = {
    "symbols": {},
    "symbol_ids": {},
}


def _localcas_unit_symbol(uid):
    metadata = _localcas_unit_metadata(uid)
    if metadata is None:
        raise ValueError("unknown unit `%s`" % uid)
    symbols = _localcas_unit_symbol_state["symbols"]
    if uid not in symbols:
        name = "__localcas_unit_%s__" % uid
        symbol = _sage_SR.var(name, domain="positive")
        symbols[uid] = symbol
        _localcas_unit_symbol_state["symbol_ids"][name] = uid
    return symbols[uid]


def _localcas_unit_variable_id(variable):
    try:
        name = str(variable)
    except Exception:
        return None
    if not name.startswith("__localcas_unit_") or not name.endswith("__"):
        return None
    uid = name[len("__localcas_unit_"):-2]
    if _localcas_unit_metadata(uid) is not None:
        _localcas_unit_symbol_state["symbol_ids"][name] = uid
        return uid
    return None


def _localcas_is_unit_variable(variable):
    return _localcas_unit_variable_id(variable) is not None


def _localcas_filter_unit_variables(variables):
    return tuple(
        variable
        for variable in variables
        if not _localcas_is_unit_variable(variable)
    )


def _localcas_scalar_is_zero(scalar):
    if isinstance(scalar, bool):
        return False
    try:
        comparison = scalar == 0
    except Exception:
        return False
    if isinstance(comparison, bool):
        return comparison
    try:
        return bool(comparison)
    except Exception:
        return False


def _localcas_units_have_affine(units):
    return any(
        _localcas_unit_metadata(uid)["affine"] is not None
        for uid in units
    )


class _LocalcasZeroQuantity:
    """Scalar-zero quantity carrying unit exponents.

    Sage simplifies `0 * unit_symbol` to `0`, so zeros are represented
    explicitly to preserve dimension information through conversion/addition.
    """

    def __init__(self, units):
        self.units = {
            uid: Fraction(exponent)
            for uid, exponent in units.items()
            if exponent
        }

    def _zero_with_units(self, units):
        if not units:
            return _sage_QQ(0)
        return _LocalcasZeroQuantity(units)

    @staticmethod
    def _other_units_and_scalar(other):
        if isinstance(other, _LocalcasZeroQuantity):
            return _sage_QQ(0), dict(other.units)
        if isinstance(other, _LocalcasAffineQuantity):
            return _sage_QQ(0), {"K": Fraction(1)}
        kind = _localcas_numeric_kind(other)
        if kind is not None:
            raise ValueError(
                "unit arithmetic expects scalar operands, got %s." % kind
            )
        if _localcas_contains_unit_variables(other):
            scalar, units = _localcas_decompose_units(other)
            return scalar, units
        return other, {}

    def __mul__(self, other):
        _other_scalar, other_units = self._other_units_and_scalar(other)
        return self._zero_with_units(
            _localcas_units_map_add(self.units, other_units, 1)
        )

    def __rmul__(self, other):
        return self.__mul__(other)

    def __truediv__(self, other):
        if isinstance(other, _LocalcasZeroQuantity):
            raise ValueError("division by a zero quantity is not defined.")
        if isinstance(other, _LocalcasAffineQuantity):
            other_scalar = other.kelvin()
            other_units = {"K": Fraction(1)}
        else:
            kind = _localcas_numeric_kind(other)
            if kind is not None:
                raise ValueError(
                    "unit arithmetic expects scalar operands, got %s." % kind
                )
            if _localcas_contains_unit_variables(other):
                other_scalar, other_units = _localcas_decompose_units(other)
            else:
                other_scalar, other_units = other, {}
        if _localcas_scalar_is_zero(other_scalar):
            raise ValueError("division by a zero quantity is not defined.")
        return self._zero_with_units(
            _localcas_units_map_add(self.units, other_units, -1)
        )

    def __rtruediv__(self, other):
        raise ValueError("division by a zero quantity is not defined.")

    def __pow__(self, exponent):
        if isinstance(exponent, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)):
            raise ValueError("unit exponents must be rational numbers")
        if _localcas_contains_unit_variables(exponent):
            raise ValueError("unit exponents must be rational numbers")
        exponent_qq = _localcas_rational_exponent(exponent)
        if exponent_qq == 0:
            return _sage_QQ(1)
        if exponent_qq < 0:
            raise ValueError(
                "cannot raise a zero quantity to a negative power."
            )
        exponent_fraction = Fraction(
            int(exponent_qq.numerator()), int(exponent_qq.denominator())
        )
        return self._zero_with_units(
            {
                uid: power * exponent_fraction
                for uid, power in self.units.items()
                if power * exponent_fraction
            }
        )

    def __neg__(self):
        return _LocalcasZeroQuantity(self.units)

    def __add__(self, other):
        return _localcas_unit_add_sub(self, other, "add")

    def __radd__(self, other):
        return _localcas_unit_add_sub(other, self, "add")

    def __sub__(self, other):
        return _localcas_unit_add_sub(self, other, "sub")

    def __rsub__(self, other):
        return _localcas_unit_add_sub(other, self, "sub")

    def __str__(self):
        return _localcas_format_units_quantity_text(
            _sage_QQ(0), self.units
        )[1]

    __repr__ = __str__


class _LocalcasAffineQuantity:
    """Absolute temperature conversion result in an affine display unit.

    Stores the value in the requested display unit (°C/°F) and normalizes to
    Kelvin for multiplication, division, powers, addition, and conversion.
    """

    def __init__(self, scalar, uid):
        metadata = _localcas_unit_metadata(uid)
        if metadata is None or metadata["affine"] is None:
            raise ValueError("unknown affine temperature unit `%s`" % uid)
        self.scalar = scalar
        self.uid = uid

    def kelvin(self):
        scale, offset = _localcas_unit_metadata(self.uid)["affine"]
        return self.scalar * scale + offset

    @staticmethod
    def _other_units_and_scalar(other):
        if isinstance(other, _LocalcasAffineQuantity):
            return other.kelvin(), {"K": Fraction(1)}
        if isinstance(other, _LocalcasZeroQuantity):
            return _sage_QQ(0), dict(other.units)
        kind = _localcas_numeric_kind(other)
        if kind is not None:
            raise ValueError(
                "unit arithmetic expects scalar operands, got %s." % kind
            )
        if _localcas_contains_unit_variables(other):
            scalar, units = _localcas_decompose_units(other)
            return scalar, units
        return other, {}

    def __mul__(self, other):
        other_scalar, other_units = self._other_units_and_scalar(other)
        result_scalar = self.kelvin() * other_scalar
        result_units = _localcas_units_map_add(
            {"K": Fraction(1)}, other_units, 1
        )
        return _localcas_attach_units(result_scalar, result_units)

    def __rmul__(self, other):
        return self.__mul__(other)

    def __truediv__(self, other):
        other_scalar, other_units = self._other_units_and_scalar(other)
        if _localcas_scalar_is_zero(other_scalar):
            raise ValueError("division by zero in unit arithmetic.")
        result_scalar = self.kelvin() / other_scalar
        result_units = _localcas_units_map_add(
            {"K": Fraction(1)}, other_units, -1
        )
        return _localcas_attach_units(result_scalar, result_units)

    def __rtruediv__(self, other):
        other_scalar, other_units = self._other_units_and_scalar(other)
        base = self.kelvin()
        if _localcas_scalar_is_zero(base):
            raise ValueError("division by a zero temperature quantity.")
        result_scalar = other_scalar / base
        result_units = _localcas_units_map_add(
            other_units, {"K": Fraction(1)}, -1
        )
        return _localcas_attach_units(result_scalar, result_units)

    def __pow__(self, exponent):
        if isinstance(exponent, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)):
            raise ValueError("unit exponents must be rational numbers")
        if _localcas_contains_unit_variables(exponent):
            raise ValueError("unit exponents must be rational numbers")
        exponent_qq = _localcas_rational_exponent(exponent)
        exponent_fraction = Fraction(
            int(exponent_qq.numerator()), int(exponent_qq.denominator())
        )
        if not exponent_fraction:
            return _sage_QQ(1)
        base = self.kelvin()
        if exponent_fraction < 0 and _localcas_scalar_is_zero(base):
            raise ValueError(
                "cannot raise a zero temperature quantity to a negative power."
            )
        scalar = _sage_SR(base) ** exponent_qq
        return _localcas_attach_units(scalar, {"K": exponent_fraction})

    def __neg__(self):
        return _localcas_attach_units(
            -self.kelvin(), {"K": Fraction(1)}
        )

    def __add__(self, other):
        return _localcas_unit_add_sub(self, other, "add")

    def __radd__(self, other):
        return _localcas_unit_add_sub(other, self, "add")

    def __sub__(self, other):
        return _localcas_unit_add_sub(self, other, "sub")

    def __rsub__(self, other):
        return _localcas_unit_add_sub(other, self, "sub")

    def __str__(self):
        return _localcas_format_units_quantity_text(
            self.scalar, {self.uid: Fraction(1)}
        )[1]

    __repr__ = __str__


def _localcas_contains_unit_variables(value):
    if isinstance(
        value, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)
    ):
        return True
    try:
        variables = value.variables()
    except (AttributeError, TypeError):
        return False
    for variable in variables:
        if _localcas_is_unit_variable(variable):
            return True
    return False


def _localcas_units_dimension(units):
    dimension = [Fraction(0)] * 7
    for uid, exponent in units.items():
        metadata = _localcas_unit_metadata(uid)
        if metadata is None:
            raise ValueError("unknown unit `%s`" % uid)
        for index, component in enumerate(metadata["dim"]):
            if component:
                dimension[index] += component * exponent
    return tuple(dimension)


def _localcas_dimension_text(dimension):
    parts = []
    for index, component in enumerate(dimension):
        if not component:
            continue
        name = _LOCALCAS_BASE_DIMENSION_NAMES[index]
        if component == 1:
            parts.append(name)
        elif component.denominator == 1:
            parts.append("%s^%d" % (name, component.numerator))
        else:
            parts.append(
                "%s^(%d/%d)"
                % (name, component.numerator, component.denominator)
            )
    return " ".join(parts) if parts else "dimensionless"


def _localcas_base_units_for_dimension(dimension):
    units = {}
    for uid, index in _LOCALCAS_BASE_DISPLAY_DIMENSIONS:
        if dimension[index] != 0:
            units[uid] = dimension[index]
    return units


def _localcas_units_base_factor(units):
    factor = _sage_QQ(1)
    for uid, exponent in units.items():
        metadata = _localcas_unit_metadata(uid)
        if metadata is None:
            raise ValueError("unknown unit `%s`" % uid)
        if metadata["affine"] is not None:
            raise ValueError(
                "affine temperature units cannot be combined with other units"
            )
        unit_factor = metadata["factor"]
        if exponent.denominator == 1:
            factor = factor * (unit_factor ** int(exponent.numerator))
        else:
            factor = factor * (
                _sage_SR(unit_factor) ** _localcas_qq_from_fraction(exponent)
            )
    return factor


def _localcas_units_base_scalar(scalar, units):
    affine_entries = [
        (uid, exponent)
        for uid, exponent in units.items()
        if _localcas_unit_metadata(uid)["affine"] is not None
    ]
    if affine_entries:
        if len(units) != 1 or affine_entries[0][1] != 1:
            raise ValueError(
                "affine temperature units cannot be combined with other units "
                "or raised to a power"
            )
        uid, _exponent = affine_entries[0]
        scale, offset = _localcas_unit_metadata(uid)["affine"]
        return scalar * scale + offset
    return scalar * _localcas_units_base_factor(units)


def _localcas_units_map_add(left, right, sign=1):
    result = dict(left)
    for uid, exponent in right.items():
        combined = result.get(uid, Fraction(0)) + sign * exponent
        if combined:
            result[uid] = combined
        elif uid in result:
            del result[uid]
    return result


def _localcas_operator_name(expr):
    try:
        operator_function = expr.operator()
    except Exception:
        return None
    if operator_function is None:
        return None
    name = getattr(operator_function, "__name__", None)
    if name:
        return name
    return str(operator_function)


def _localcas_rational_exponent(expr):
    if isinstance(expr, _sage_Integer):
        return _sage_QQ(expr)
    if isinstance(expr, _SageRational):
        return _sage_QQ(expr)
    try:
        if expr.variables():
            raise ValueError("unit exponents must be rational numbers")
    except AttributeError:
        pass
    except TypeError:
        pass
    try:
        pyobject = expr.pyobject()
    except Exception:
        pyobject = expr
    if isinstance(pyobject, _SageRational):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, _sage_Integer):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, int) and not isinstance(pyobject, bool):
        return _sage_QQ(pyobject)
    raise ValueError("unit exponents must be rational numbers")


def _localcas_decompose_units(expr):
    if isinstance(expr, _LocalcasZeroQuantity):
        return _sage_QQ(0), dict(expr.units)
    if isinstance(expr, _LocalcasAffineQuantity):
        return expr.scalar, {expr.uid: Fraction(1)}
    if not _localcas_contains_unit_variables(expr):
        return expr, {}
    if isinstance(expr, (_SageVector, _SageMatrix, list, tuple)):
        raise ValueError(
            "unit operations expect a scalar expression, not a vector or matrix"
        )
    uid = _localcas_unit_variable_id(expr)
    if uid is not None:
        return _sage_QQ(1), {uid: Fraction(1)}
    opname = _localcas_operator_name(expr)
    if opname is None:
        raise ValueError(
            "could not interpret a unit expression containing unit symbols"
        )
    operands = list(expr.operands())
    if opname in ("add_vararg", "add"):
        terms = [_localcas_decompose_units(operand) for operand in operands]
        dimension = None
        total = _sage_QQ(0)
        for scalar, units in terms:
            term_dimension = _localcas_units_dimension(units)
            if dimension is None:
                dimension = term_dimension
            elif term_dimension != dimension:
                raise ValueError(
                    "cannot combine terms with incompatible dimensions (%s vs %s)"
                    % (
                        _localcas_dimension_text(dimension),
                        _localcas_dimension_text(term_dimension),
                    )
                )
            total = total + _localcas_units_base_scalar(scalar, units)
        return total, _localcas_base_units_for_dimension(dimension)
    if opname in ("mul_vararg", "mul"):
        scalar = _sage_QQ(1)
        units = {}
        for operand in operands:
            operand_scalar, operand_units = _localcas_decompose_units(operand)
            if _localcas_units_have_affine(operand_units):
                raise ValueError(
                    "affine temperature units cannot be multiplied or "
                    "divided; convert to kelvin first."
                )
            scalar = scalar * operand_scalar
            units = _localcas_units_map_add(units, operand_units, 1)
        if _localcas_units_have_affine(units):
            raise ValueError(
                "compound units containing affine temperature units are "
                "rejected; convert to kelvin first."
            )
        return scalar, units
    if opname == "neg":
        scalar, units = _localcas_decompose_units(operands[0])
        if _localcas_units_have_affine(units):
            raise ValueError(
                "affine temperature units cannot be negated; convert to "
                "kelvin first."
            )
        return -scalar, units
    if opname == "pow":
        base_scalar, base_units = _localcas_decompose_units(operands[0])
        exponent_qq = _localcas_rational_exponent(operands[1])
        exponent = Fraction(int(exponent_qq.numerator()), int(exponent_qq.denominator()))
        if base_units and _localcas_units_have_affine(base_units):
            raise ValueError(
                "affine temperature units cannot be raised to a power; "
                "convert to kelvin first."
            )
        if base_units:
            scalar = _sage_SR(base_scalar) ** exponent_qq
            units = {
                uid: power * exponent
                for uid, power in base_units.items()
                if power * exponent
            }
            if _localcas_units_have_affine(units):
                raise ValueError(
                    "compound units containing affine temperature units are "
                    "rejected; convert to kelvin first."
                )
            return scalar, units
        return _sage_SR(base_scalar) ** exponent_qq, {}
    raise ValueError(
        "units are only supported in products, quotients, powers, and "
        "compatible sums; cannot apply `%s` with a unit-bearing operand"
        % opname
    )


def _localcas_unit_monomial(units):
    result = _sage_QQ(1)
    for uid in sorted(units, key=_localcas_unit_sort_key):
        exponent = units[uid]
        symbol = _localcas_unit_symbol(uid)
        if exponent == 1:
            result = result * symbol
        elif exponent.denominator == 1:
            result = result * (symbol ** int(exponent.numerator))
        else:
            result = result * (
                symbol ** _localcas_qq_from_fraction(exponent)
            )
    return result


def _localcas_attach_units(scalar, units):
    if not units:
        return scalar
    affine_id = _localcas_validate_affine_units(units, "a quantity")
    if affine_id is not None:
        return _LocalcasAffineQuantity(scalar, affine_id)
    if _localcas_scalar_is_zero(scalar):
        return _LocalcasZeroQuantity(units)
    return scalar * _localcas_unit_monomial(units)


def _localcas_scalar_is_exact_value(value):
    kind = _localcas_numeric_kind(value)
    if kind is not None:
        raise ValueError("expected a scalar value, got %s" % kind)
    if isinstance(value, str):
        raise ValueError("expected a scalar value, got a string")
    return value


def _localcas_exact_scalar(value):
    if isinstance(value, _sage_Integer):
        return _sage_QQ(value)
    if isinstance(value, _SageRational):
        return _sage_QQ(value)
    if isinstance(value, int) and not isinstance(value, bool):
        return _sage_QQ(value)
    if isinstance(value, float):
        return _localcas_exact_from_float(value)
    try:
        variables = value.variables()
    except (AttributeError, TypeError):
        variables = ()
    if variables:
        return value
    try:
        pyobject = value.pyobject()
    except Exception:
        pyobject = value
    if isinstance(pyobject, _SageRational):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, _sage_Integer):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, int) and not isinstance(pyobject, bool):
        return _sage_QQ(pyobject)
    try:
        if getattr(value, "is_real", lambda: False)():
            return _localcas_qq_from_fraction(Fraction(str(value)))
    except Exception:
        pass
    try:
        if getattr(value, "is_numeric", lambda: False)():
            return _sage_QQ(value)
    except Exception:
        pass
    return value


def _localcas_validate_affine_units(units, context):
    affine_ids = [
        uid
        for uid in units
        if _localcas_unit_metadata(uid)["affine"] is not None
    ]
    if not affine_ids:
        return None
    if len(units) != 1 or units[affine_ids[0]] != 1:
        raise ValueError(
            "affine temperature units cannot be combined with other units or "
            "raised to a power in %s; use a single °C or °F temperature."
            % context
        )
    return affine_ids[0]


def __localcas_quantity__(value, unit):
    _localcas_scalar_is_exact_value(value)
    if not isinstance(unit, str):
        raise ValueError("unit must be a string unit expression")
    units = _localcas_parse_unit_expr(unit)
    if not units:
        raise ValueError("expected a non-empty unit expression")
    affine_id = _localcas_validate_affine_units(units, "a quantity")
    if affine_id is not None:
        exact = _localcas_exact_scalar(value)
        scale, offset = _localcas_unit_metadata(affine_id)["affine"]
        kelvin = exact * scale + offset
        return _localcas_attach_units(kelvin, {"K": Fraction(1)})
    exact = _localcas_exact_scalar(value)
    return _localcas_attach_units(exact, units)


def __localcas_unit__(unit):
    if not isinstance(unit, str):
        raise ValueError("unit must be a string unit expression")
    return __localcas_quantity__(_sage_Integer(1), unit)


def _localcas_quantity_description_text(scalar, units):
    if not units:
        scalar_text, _latex = _localcas_format_scalar(scalar)
        return scalar_text
    if _localcas_scalar_is_one(scalar):
        return _localcas_format_unit_text(units)
    scalar_text, _latex = _localcas_format_scalar(scalar)
    return "%s %s" % (scalar_text, _localcas_format_unit_text(units))


def __localcas_convert__(expr, target):
    _localcas_scalar_is_exact_value(expr)
    if not isinstance(target, str) or not target.strip():
        raise ValueError(
            "conversion target must be a non-empty unit expression or `base`"
        )
    target_text = target.strip()
    scalar, units = _localcas_decompose_units(expr)
    source_dimension = _localcas_units_dimension(units)
    source_base = _localcas_units_base_scalar(scalar, units)
    if target_text == "base":
        base_units = _localcas_base_units_for_dimension(source_dimension)
        return _localcas_attach_units(source_base, base_units)
    target_units = _localcas_parse_unit_expr(target_text)
    if not target_units:
        raise ValueError(
            "conversion target must name a unit expression or `base`"
        )
    affine_id = _localcas_validate_affine_units(
        target_units, "a conversion target"
    )
    target_dimension = _localcas_units_dimension(target_units)
    if target_dimension != source_dimension:
        raise ValueError(
            "cannot convert %s to %s: incompatible dimensions (%s vs %s)."
            % (
                _localcas_quantity_description_text(scalar, units),
                target_text,
                _localcas_dimension_text(source_dimension),
                _localcas_dimension_text(target_dimension),
            )
        )
    if affine_id is not None:
        scale, offset = _localcas_unit_metadata(affine_id)["affine"]
        coefficient = (source_base - offset) / scale
        return _LocalcasAffineQuantity(coefficient, affine_id)
    target_factor = _localcas_units_base_factor(target_units)
    coefficient = source_base / target_factor
    return _localcas_attach_units(coefficient, target_units)


def _localcas_unit_add_sub(lhs, rhs, op):
    if not (
        _localcas_contains_unit_variables(lhs)
        or _localcas_contains_unit_variables(rhs)
    ):
        return lhs + rhs if op == "add" else lhs - rhs
    for value, side in ((lhs, "first"), (rhs, "second")):
        kind = _localcas_numeric_kind(value)
        if kind is not None:
            raise ValueError(
                "addition/subtraction with units expects scalar quantities, "
                "got %s for the %s argument." % (kind, side)
            )
    lhs_scalar, lhs_units = _localcas_decompose_units(lhs)
    rhs_scalar, rhs_units = _localcas_decompose_units(rhs)
    lhs_dimension = _localcas_units_dimension(lhs_units)
    rhs_dimension = _localcas_units_dimension(rhs_units)
    if lhs_dimension != rhs_dimension:
        verb = "add" if op == "add" else "subtract"
        raise ValueError(
            "cannot %s %s and %s: incompatible dimensions (%s vs %s)."
            % (
                verb,
                _localcas_quantity_description_text(lhs_scalar, lhs_units),
                _localcas_quantity_description_text(rhs_scalar, rhs_units),
                _localcas_dimension_text(lhs_dimension),
                _localcas_dimension_text(rhs_dimension),
            )
        )
    lhs_base = _localcas_units_base_scalar(lhs_scalar, lhs_units)
    rhs_base = _localcas_units_base_scalar(rhs_scalar, rhs_units)
    result = lhs_base + rhs_base if op == "add" else lhs_base - rhs_base
    base_units = _localcas_base_units_for_dimension(lhs_dimension)
    return _localcas_attach_units(result, base_units)


def _localcas_unit_sort_key(uid):
    try:
        rank = _LOCALCAS_BASE_SORT_ORDER.index(uid)
    except ValueError:
        rank = len(_LOCALCAS_BASE_SORT_ORDER)
    return (rank, uid)


def _localcas_format_unit_text(units):
    factors = sorted(units.items(), key=lambda item: _localcas_unit_sort_key(item[0]))
    positive = [(uid, exponent) for uid, exponent in factors if exponent > 0]
    negative = [(uid, exponent) for uid, exponent in factors if exponent < 0]

    def atom(uid, exponent):
        if exponent == 1:
            return uid
        if exponent.denominator == 1:
            return "%s^%d" % (uid, exponent.numerator)
        return "%s^(%d/%d)" % (
            uid,
            exponent.numerator,
            exponent.denominator,
        )

    if not positive:
        return " ".join(atom(uid, exponent) for uid, exponent in negative)
    numerator = " ".join(atom(uid, exponent) for uid, exponent in positive)
    if not negative:
        return numerator
    negative_abs = [(uid, -exponent) for uid, exponent in negative]
    denominator = " ".join(atom(uid, exponent) for uid, exponent in negative_abs)
    if len(negative_abs) > 1:
        denominator = "(" + denominator + ")"
    return numerator + "/" + denominator


def _localcas_unit_latex_atom_id(uid):
    if uid == "ohm":
        return "\\Omega"
    if uid == "angstrom":
        return "\\mathring{\\mathrm{A}}"
    if uid == "deg":
        return "{}^\\circ"
    if uid == "degC":
        return "{}^\\circ\\mathrm{C}"
    if uid == "degF":
        return "{}^\\circ\\mathrm{F}"
    if uid == "E_h":
        return "\\mathrm{E}_{\\mathrm{h}}"
    if uid == "C_90":
        return "\\mathrm{C}_{90}"
    if uid == "c":
        return "\\mathrm{c}"
    if uid.startswith("u") and len(uid) > 1:
        rest = uid[1:]
        if rest in _LOCALCAS_PREFIXABLE_UNITS:
            metadata = _localcas_unit_metadata(rest)
            if metadata is not None:
                return "\\mu" + _localcas_unit_latex_atom_id(rest)
    return "\\mathrm{%s}" % uid


def _localcas_format_unit_latex(units):
    factors = sorted(units.items(), key=lambda item: _localcas_unit_sort_key(item[0]))
    positive = [(uid, exponent) for uid, exponent in factors if exponent > 0]
    negative = [(uid, exponent) for uid, exponent in factors if exponent < 0]

    def atom(uid, exponent):
        base = _localcas_unit_latex_atom_id(uid)
        if exponent == 1:
            return base
        if exponent.denominator == 1:
            return "%s^{%d}" % (base, exponent.numerator)
        return "%s^{%d/%d}" % (
            base,
            exponent.numerator,
            exponent.denominator,
        )

    if not positive:
        return "\\,".join(atom(uid, exponent) for uid, exponent in negative)
    numerator = "\\,".join(atom(uid, exponent) for uid, exponent in positive)
    if not negative:
        return numerator
    negative_abs = [(uid, -exponent) for uid, exponent in negative]
    denominator = "\\,".join(
        atom(uid, exponent) for uid, exponent in negative_abs
    )
    if len(negative_abs) > 1:
        denominator = "\\left(" + denominator + "\\right)"
    return numerator + "/" + denominator


def _localcas_rational_value(scalar):
    if isinstance(scalar, _sage_Integer):
        return _sage_QQ(scalar)
    if isinstance(scalar, _SageRational):
        return _sage_QQ(scalar)
    if isinstance(scalar, int) and not isinstance(scalar, bool):
        return _sage_QQ(scalar)
    if isinstance(scalar, float):
        return None
    try:
        if scalar.variables():
            return None
    except (AttributeError, TypeError):
        return None
    try:
        pyobject = scalar.pyobject()
    except Exception:
        pyobject = None
    if isinstance(pyobject, _SageRational):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, _sage_Integer):
        return _sage_QQ(pyobject)
    if isinstance(pyobject, int) and not isinstance(pyobject, bool):
        return _sage_QQ(pyobject)
    return None


def _localcas_scalar_is_one(scalar):
    value = _localcas_rational_value(scalar)
    return value is not None and value == 1


def _localcas_exact_decimal_string(numerator, denominator):
    remainder = denominator
    power_two = 0
    while remainder % 2 == 0:
        remainder //= 2
        power_two += 1
    power_five = 0
    while remainder % 5 == 0:
        remainder //= 5
        power_five += 1
    if remainder != 1:
        return None
    scale = max(power_two, power_five)
    scaled = numerator * (10 ** scale) // denominator
    digits = str(scaled).rjust(scale + 1, "0")
    if scale == 0:
        return str(numerator)
    whole = digits[:-scale]
    fraction = digits[-scale:].rstrip("0")
    if not fraction:
        return whole
    return whole + "." + fraction


def _localcas_scientific_parts(decimal_text):
    if "." in decimal_text:
        whole, fraction = decimal_text.split(".", 1)
    else:
        whole, fraction = decimal_text, ""
    combined = whole + fraction
    stripped = combined.lstrip("0")
    if not stripped:
        return "0", 0
    leading_zeros = len(combined) - len(stripped)
    exponent = len(whole) - leading_zeros - 1
    digits = stripped.rstrip("0")
    if not digits:
        digits = "0"
    mantissa = digits[0] + ("." + digits[1:] if len(digits) > 1 else "")
    return mantissa, exponent


def _localcas_rational_display(value):
    numerator = int(value.numerator())
    denominator = int(value.denominator())
    if numerator == 0:
        return "0", "0"
    negative = numerator < 0
    abs_numerator = abs(numerator)
    sign = "-" if negative else ""
    if denominator == 1:
        text = sign + str(abs_numerator)
        return text, text
    extreme = (
        abs_numerator >= 1000000 * denominator
        or abs_numerator * 10000 < denominator
    )
    decimal_text = _localcas_exact_decimal_string(abs_numerator, denominator)
    if decimal_text is not None:
        if extreme:
            mantissa, exponent = _localcas_scientific_parts(decimal_text)
            text = "%s%se%d" % (sign, mantissa, exponent)
            latex = "%s%s \\times 10^{%d}" % (sign, mantissa, exponent)
            return text, latex
        text = sign + decimal_text
        return text, text
    with localcontext() as context:
        context.prec = 10
        context.rounding = ROUND_HALF_EVEN
        decimal_value = Decimal(abs_numerator) / Decimal(denominator)
    if extreme:
        tup = decimal_value.as_tuple()
        digits = "".join(str(digit) for digit in tup.digits).rstrip("0")
        if not digits:
            digits = "0"
        exponent = tup.exponent + len(tup.digits) - 1
        mantissa = digits[0] + ("." + digits[1:] if len(digits) > 1 else "")
        text = "%s%se%d" % (sign, mantissa, exponent)
        latex = "%s%s \\times 10^{%d}" % (sign, mantissa, exponent)
        return text, latex
    plain = format(decimal_value, "f")
    if "." in plain:
        plain = plain.rstrip("0").rstrip(".")
    text = sign + plain
    return text, text


def _localcas_format_scalar(scalar):
    rational = _localcas_rational_value(scalar)
    if rational is not None:
        text, latex = _localcas_rational_display(rational)
        return text, latex
    try:
        text = str(scalar)
    except Exception:
        text = None
    try:
        rendered = _sage_latex(scalar)
        latex = str(rendered) if rendered is not None else text
    except Exception:
        latex = text
    return text, latex


def _localcas_format_units_quantity_text(scalar, units):
    scalar_text, scalar_latex = _localcas_format_scalar(scalar)
    unit_text = _localcas_format_unit_text(units)
    unit_latex = _localcas_format_unit_latex(units)
    if _localcas_scalar_is_one(scalar):
        return unit_latex, unit_text
    return (
        "%s\\,%s" % (scalar_latex, unit_latex),
        "%s %s" % (scalar_text, unit_text),
    )


def _localcas_format_unit_value(value):
    if isinstance(value, _LocalcasAffineQuantity):
        return _localcas_format_units_quantity_text(
            value.scalar, {value.uid: Fraction(1)}
        )
    if isinstance(value, (_SageVector, _SageMatrix, list, tuple)):
        return None
    if not _localcas_contains_unit_variables(value):
        return None
    scalar, units = _localcas_decompose_units(value)
    if _localcas_units_have_affine(units):
        raise ValueError(
            "compound units containing affine temperature units are "
            "rejected; convert to kelvin first."
        )
    if not units:
        return None
    return _localcas_format_units_quantity_text(scalar, units)


def _localcas_is_equation(value):
    try:
        return value.operator() == operator.eq
    except Exception:
        return False


def _localcas_value_has_unit_material(value):
    if isinstance(
        value, (_LocalcasZeroQuantity, _LocalcasAffineQuantity)
    ):
        return True
    if _localcas_contains_unit_variables(value):
        return True
    if _localcas_is_equation(value):
        return _localcas_value_has_unit_material(
            value.lhs()
        ) or _localcas_value_has_unit_material(value.rhs())
    if isinstance(value, (list, tuple)) or type(value).__name__ == "Sequence_generic":
        try:
            return any(
                _localcas_value_has_unit_material(item) for item in value
            )
        except Exception:
            return False
    return False


def _localcas_format_expression_text(value):
    formatted = _localcas_format_unit_value(value)
    if formatted is not None:
        return formatted[1]
    try:
        return str(value)
    except Exception:
        return None


def _localcas_format_expression_latex(value):
    formatted = _localcas_format_unit_value(value)
    if formatted is not None:
        return formatted[0]
    try:
        rendered = _sage_latex(value)
    except Exception:
        return None
    return str(rendered) if rendered is not None else None


def _localcas_format_equation_text(equation):
    return "%s = %s" % (
        _localcas_format_expression_text(equation.lhs()),
        _localcas_format_expression_text(equation.rhs()),
    )


def _localcas_format_equation_latex(equation):
    return "%s = %s" % (
        _localcas_format_expression_latex(equation.lhs()),
        _localcas_format_expression_latex(equation.rhs()),
    )


def _localcas_format_unit_equation_value(value):
    if not _localcas_value_has_unit_material(value):
        return None
    if _localcas_is_equation(value):
        return (
            _localcas_format_equation_latex(value),
            _localcas_format_equation_text(value),
        )
    if isinstance(value, (list, tuple)) or type(value).__name__ == "Sequence_generic":
        try:
            items = list(value)
        except Exception:
            return None
        if not items:
            return None
        latex_items = []
        text_items = []
        for item in items:
            if _localcas_is_equation(item):
                latex_items.append(_localcas_format_equation_latex(item))
                text_items.append(_localcas_format_equation_text(item))
            else:
                formatted = _localcas_format_unit_value(item)
                if formatted is not None:
                    latex_items.append(formatted[0])
                    text_items.append(formatted[1])
                else:
                    latex_items.append(
                        _localcas_format_expression_latex(item)
                    )
                    text_items.append(_localcas_format_expression_text(item))
        return (
            "\\left[" + ", ".join(latex_items) + "\\right]",
            "[" + ", ".join(text_items) + "]",
        )
    return None


def _localcas_dimensionless_argument(value, call):
    if not _localcas_contains_unit_variables(value):
        return value
    kind = _localcas_numeric_kind(value)
    if kind is not None:
        raise ValueError(
            "%s(...) expects a dimensionless scalar argument, got %s."
            % (call, kind)
        )
    scalar, units = _localcas_decompose_units(value)
    dimension = _localcas_units_dimension(units)
    if any(component != 0 for component in dimension):
        raise ValueError(
            "%s(...) expects a dimensionless argument, got a quantity with "
            "dimension %s. Remove units or divide by a matching unit."
            % (call, _localcas_dimension_text(dimension))
        )
    return _localcas_units_base_scalar(scalar, units)


def _localcas_make_unit_math_wrapper(name, base_function):
    def wrapper(*args, **kwargs):
        converted_args = tuple(
            _localcas_dimensionless_argument(argument, name)
            for argument in args
        )
        converted_kwargs = {
            key: _localcas_dimensionless_argument(value, name)
            for key, value in kwargs.items()
        }
        return base_function(*converted_args, **converted_kwargs)

    wrapper.__name__ = name
    return wrapper


_LOCALCAS_BASE_N_FUNCTION = _NS["N"]


def _localcas_unit_N(expr, *args, **kwargs):
    if not _localcas_contains_unit_variables(expr):
        return _LOCALCAS_BASE_N_FUNCTION(expr, *args, **kwargs)
    if _localcas_numeric_kind(expr) is not None:
        return _LOCALCAS_BASE_N_FUNCTION(expr, *args, **kwargs)
    scalar, units = _localcas_decompose_units(expr)
    approximated = _LOCALCAS_BASE_N_FUNCTION(scalar, *args, **kwargs)
    if not units:
        return approximated
    return _localcas_attach_units(approximated, units)


_LOCALCAS_UNIT_MATH_WRAPPERS = {
    "N": _localcas_unit_N,
}
for _localcas_math_name in (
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
    "exp",
    "log",
):
    _localcas_base_math = _NS.get(_localcas_math_name)
    if callable(_localcas_base_math):
        _LOCALCAS_UNIT_MATH_WRAPPERS[_localcas_math_name] = (
            _localcas_make_unit_math_wrapper(
                _localcas_math_name, _localcas_base_math
            )
        )
