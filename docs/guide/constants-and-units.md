# Constants and units

Localcas distinguishes built-in Sage mathematical constants, user-declared symbolic constants, runtime SciPy physical constants written with `#name`, and exact offline physical units and conversions.

## Canonical syntax

- Built-in mathematical constants: `pi` or `π`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, and `inf`/`oo`/`infinity`/`∞` for infinity.
- Approximate a constant with `approx(const, digits)`, for example `approx(golden_ratio, 12)`.
- Declare a user symbolic constant with `phi = const` (or any valid non-reserved name); it stays symbolic through calculus and results.
- Write a physical constant with `#` immediately followed by an ASCII name: `#c`, `#hbar`, `#e`, `#m_e`, `#k_B`, `#epsilon_0`, `#g`, and normalized SciPy slugs such as `#speed_of_light_in_vacuum` or `#electron_mass`.
- Compose physical constants with units: `#hbar * #c to eV nm` and `#k_B * 300 K to eV`.
- Units attach to numeric literals: `5 m`, `5m`, `5 m/s^2`, `100 km/h`, `1 eV`, `1 kWh`, `25 °C`, and `50 mph`.
- Convert at the end of an expression with `to` or `->`: `5 m to ft`, `50 mph -> km/h`, `5 ft + 2 in to m`, and `2 eV to base`.
- Use the explicit unit escape `unit(m)` for the quantity 1 m (for example `2 * unit(m)` or `phi * unit(m)`).
- Unit expressions support multiplication, division, parentheses `J/(kg K)`, integer or rational powers `m^2`, `s^-1`, `m^(1/2)`, and attached shorthands `m2` and `s-1`.
- SI prefixes, plurals, long aliases, unicode symbols (`Ω`/`ohm`, `Å`, `µ`/`μ`, `°`, `°C`, `°F`), and common physics units are accepted.
- Open the **Constants tab** of the Examples & Formulas browser for the **Constants catalog**: 12 static Sage mathematical constants plus runtime SciPy physical constants with search, source/category/unit filters, provenance, and copy/insert actions.

## Alternatives and assumptions

- Bare identifiers keep their ordinary variable or constant meaning: `5 m` is five meters after a numeric literal, while `5*m` multiplies by variable `m`; `x m` remains implicit multiplication by variables `x` and `m`.
- A unit is recognized after a numeric literal, inside a conversion target, or inside `unit(...)`; physical constants always require `#` and a single-atom prefix with no whitespace (`#c` works, `# c` is malformed).
- Collision table: bare `c`, `h`, `G`, `k`, `R`, `m_e`, `m_p`, `m_n`, `u`, `alpha`, `sigma`, `eV`, `Planck`, `N_A`, `Wien`, and `Rydberg` remain ordinary variables; bare `e` is Euler's number; bare `i`/`I` is the imaginary unit; use `#e` for elementary charge and `#c` for the speed of light.
- `#name` physical constants are approximate runtime floats lazily resolved from installed `scipy.constants`, with units, uncertainties, and CODATA provenance. Exact mathematical constants remain exact Sage values.
- Unit-bearing physical constants carry their SciPy units (`#c` is `m/s`, `#hbar` is `s J`, `#k_B` is `J/K`); dimensionless physical constants remain ordinary scalars.
- The unit catalog is offline and exact: conversion factors use defined SI factors such as `1 in = 0.0254 m`, `1 eV = 1.602176634e-19 J`, `1 kWh = 3.6 MJ`, and `0 °C = 273.15 K`.
- Base dimensions are length, mass, time, current, temperature, amount, and luminous intensity. Angles (`rad`, `deg`, `°`) are dimensionless factors, so `sin(90 deg)` gives `1`.
- Affine Celsius/Fahrenheit temperatures convert to Kelvin internally for arithmetic: `25 °C` is `298.15 K`; conversion to `°C`/`°F` applies the affine offset, and compound units containing affine temperature units are rejected.
- `to base` converts to SI base units. `to optimal` is deferred and reports a positioned friendly diagnostic suggesting `to base` or an explicit target.
- Symbolic constants such as `phi = const` stay symbolic, compose with units (`phi * unit(m)`), and are excluded from single-argument solve unknown inference and numeric-method variable validation when unresolved.
- The Constants tab searches name, alias, title, description, units, value, and related fields; the source filter offers All, Sage, and SciPy; the category filter offers Mathematical and Physical; a unit text filter and Refresh button are provided. Static Sage entries remain usable offline even if SciPy is unavailable.

## Sage equivalents

- `phi = const` lowers to `phi = var('phi')` and remains a symbolic constant in worker state.
- `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, and `oo` are Sage's own constants; `approx(golden_ratio, 12)` lowers to `N(golden_ratio, digits=12)`.
- `#c` lowers to `__localcas_physical_constant__('c')`, resolved at runtime through `scipy.constants` with unit metadata.
- `5 m to ft` lowers to `__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')`.
- `unit(m)` lowers to `__localcas_unit__('m')`.
- Raw `sage:` input is untouched and does not interpret `#name` constants.

## Pitfalls and diagnostics

- Incompatible dimensions such as `5 m to s` or `5 m + 2 s`, malformed or unknown units, and non-scalar quantities give positioned parser diagnostics or friendly worker errors while the worker survives.
- Attached unit exponents are adjacency-only: `m2` and `s-1` work, but `m 2` and `5 m 2` are not exponent shorthand.
- Transcendental functions such as `exp`, `log`, and `ln` require dimensionless arguments; trig accepts dimensionless or angle arguments.
- `sqrt(9 m^2)` carries dimensions and gives `3 m`; rational powers are supported.
- `#` is a single-atom constant prefix, not a comment or general operator: `#` alone, `##`, non-ASCII names, accidental uppercase or malformed slugs, unknown simple names, and `#i`/`#I` get positioned parser diagnostics.
- Unknown `#foo_bar` slug-like names give a friendly worker error naming the constant, and `#i`/`#I` are rejected because bare `i`/`I` are the imaginary unit.
- If SciPy is missing, `#name` evaluation gives a friendly error while the worker survives and Sage constants remain usable. The SciPy catalog shows an unavailable state with Retry and clears runtime entries on worker generation changes.
- There are no uppercase Sage class aliases such as `GoldenRatio`, no `NaN`, and no `golden`/`phi` aliases; use raw `sage:` as the escape hatch.
- Built-in constants cannot be assigned, declared with `name = const`, or used as binding variables in calculus, solve, plots, numerical methods, ODEs, PDEs, or transforms.
- `approx(const, digits)` works on symbolic constants; use `to base` or an explicit target instead of `to optimal`.
- Result formatting uses canonical ASCII unit ids in text (`16.40419948 ft`, `1.602176634e-19 J`, `77 degF`) and LaTeX unit notation; repeating rational conversions show 10 significant digits, exact terminating decimals where possible, and scientific notation for extreme magnitudes.

## Examples

Declare a symbolic constant:

```localcas
phi = const
```

Differentiate an expression keeping the symbolic constant symbolic:

```localcas
d/dx (phi x^2)
```

Read a built-in Sage mathematical constant:

```localcas
golden_ratio
```

Approximate a built-in constant:

```localcas
approx(golden_ratio, 12)
```

Read a runtime SciPy physical constant with units:

```localcas
#c
```

Compose physical constants with a unit conversion:

```localcas
#hbar * #c to eV nm
```

Convert length to feet:

```localcas
5 m to ft
```

Convert an affine temperature:

```localcas
25 °C to °F
```

Use the unit escape and check square-root dimensions:

```localcas
2 * unit(m)
```

```localcas
sqrt(9 m^2)
```

Evaluate a trig function with an angle unit:

```localcas
sin(90 deg)
```
