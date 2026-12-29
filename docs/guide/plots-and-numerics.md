# Plots, numerics, and Taylor expansions

Localcas draws plots with Sage on the SageMath backend, computes numerical integrals and roots on SageMath and SymPy (and `nint`/`find_root` on Maxima, while `nsolve` is unavailable on Maxima; Qalculate! rejects `nint`, `find_root`, `nsolve`, `approx`, and `taylor`; PARI/GP rejects all of `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor`; GNU Octave rejects all of `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor`; Julia rejects all of `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor`), and expands Taylor series. All plotting works without a display window because plot images are rendered to files by the worker. Plots require the SageMath backend: SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia reject plot call and prefix plot shorthand before worker dispatch with `unsupported by SymPy backend: plots; select SageMath in Settings for plots.`, `unsupported by Maxima backend: plots; select SageMath in Settings for plots.`, `unsupported by Qalculate! backend: plots; select SageMath in Settings for plots.`, `unsupported by PARI/GP backend: plots; select SageMath in Settings for plots.`, `unsupported by GNU Octave backend: plots; select SageMath in Settings for plots.`, or `unsupported by Julia backend: plots; select SageMath in Settings for plots.` and hide the result-card **Plot** next step.

## Canonical syntax

- Plot call syntax: `plot(sin(x))` uses the default range; `plot(sin(x), x=-5..5)` sets explicit bounds.
- Paren-free prefix plot shorthand at top level: `plot x^2 0 2`, `plot x^2 0..2`, and `plot sin(t)^2 -pi pi`.
- Numerical integration call: `nint(sin(x), x=0..pi)`; prefix shorthand: `nint x^2 0..4` and `nint sin(x) 0..pi`.
- Root finding by bracket: `find_root(x^2 - 4, x=0..3)` and `find_root(x^2 == 4, x=0..3)`.
- Numeric equation solve: `nsolve(cos(x) = x, x=0.7)` and `nsolve(cos(x) == x, x=0.7)`.
- Approximation: `approx(expr)` or `approx(expr, digits)`, for example `approx(pi, 10)`.
- Taylor expansions: `taylor(expr)`, `taylor(expr, x=a)`, and `taylor(expr, x=a, n)`, for example `taylor(exp(x), x=0, 4)`.
- Result-card **Next steps**: successful scalar unit-free expressions with exactly one free variable offer a **Plot** action deriving `plot(expr, var=-5..5)` using that actual free variable (for example `x^2 - 1` derives `plot(x^2 - 1, x=-5..5)`, `t^2` derives `plot(t^2, t=-5..5)`, and `θ^2 - 1` derives `plot(θ^2 - 1, θ=-5..5)` preserving the Greek variable).

## Alternatives and assumptions

- The prefix plot shorthand is whole-input top-level syntax: `plot <expr> <lower> <upper>` or `plot <expr> <lower>..<upper>`. Each bound is a bound atom (optional unary `+`/`-` on a number, identifier/built-in constant, physical constant, or parenthesized scalar expression such as `(2*pi)`).
- The prefix plot expression must be scalar and have exactly one free variable after excluding built-in constants and reserved names. Zero or multiple free variables produce a friendly diagnostic pointing to the explicit `plot(expr, x=lower..upper)` form.
- Prefix plot bounds must be scalar and dimensionless; unit-bearing quantities and structural vectors/matrices/lists are rejected with positioned diagnostics. Whitespace-separated bounds are split deterministically so implicit multiplication cannot swallow them.
- Existing `plot(expr)` default-range and `plot(expr, x=a..b)` call forms are unchanged. Use call syntax when embedding a plot inside assignments or other expressions.
- `nint(expr, x=a..b)` computes a numerical definite integral through Sage and returns only the numeric value, discarding the error estimate. The range is required; the prefix `nint` form infers the integration variable when the integrand has exactly one free variable. On SymPy, `nint`, `find_root`, and `nsolve` lower to explicit SymPy/mpmath helpers and work on supported scalar inputs. On Maxima, `nint` and `find_root` lower to Maxima numerical helpers, `approx` and `taylor` work (`taylor` needs an explicit expansion variable), and `nsolve` is rejected as an advanced Sage-only helper. On Qalculate!, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are rejected before worker dispatch with Qalculate! diagnostics naming SageMath in Settings (Qalculate! uses fixed display precision and has no configurable approximation or Taylor command). On PARI/GP, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are rejected before worker dispatch with PARI/GP diagnostics naming SageMath in Settings (PARI/GP has no plots, calculus, equation solving, or configurable approximation; symbolic transcendentals are also rejected). On GNU Octave, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are rejected before worker dispatch with GNU Octave diagnostics naming SageMath in Settings (`approx` as an unmapped function; GNU Octave has no plots, calculus, equation solving, or configurable approximation, and its worker never shells out to SymPy). On Julia, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are rejected before worker dispatch with Julia diagnostics naming SageMath in Settings (`plot` as plots, `approx` as an unmapped function, `nint`/`taylor` as calculus, and `find_root`/`nsolve` as solving equations; Julia has no plots, calculus, or equation solving, and its base-stdlib worker never shells out to SymPy).
- `find_root(expr-or-equation, x=a..b)` requires a sign-change bracket; both `=` and `==` equations are accepted. `nsolve(equation, x=guess)` requires an equation with `=` or `==` and a numeric starting guess and uses SymPy's `nsolve`.
- Plots require SageMath; `plot(...)` also uses the active SageMath color scheme and headless PNG rendering. Taylor expansions, `approx`, and numerical methods work on both SageMath and SymPy, and `nint`, `find_root`, `approx`, and explicit-variable `taylor` also work on Maxima (`nsolve` is unavailable on Maxima). Qalculate! supports none of `plot`, `taylor`, `approx`, `nint`, `find_root`, or `nsolve`; it supports indefinite and definite calculus `int`/`d/dx` and single-unknown `solve` instead. PARI/GP supports none of `plot`, `taylor`, `approx`, `nint`, `find_root`, or `nsolve`, and has no calculus or solve fallback; use its exact arithmetic, algebra, factor/number theory, matrices, complex, and combinatorics instead. GNU Octave also supports none of `plot`, `taylor`, `approx`, `nint`, `find_root`, or `nsolve`, and has no calculus or solve fallback; use its numeric arithmetic, matrices, column vectors, complex numbers, assignments, and replay instead. Julia also supports none of `plot`, `taylor`, `approx`, `nint`, `find_root`, or `nsolve`, and has no calculus or solve fallback; use its exact rationals, matrices, vectors, complex numbers, combinatorics, assignments, and replay instead.
- Declared symbolic constants such as `phi = const` are treated as constants during variable validation, but numeric methods still need them to resolve to numbers; reassigning to a number (`phi = 2`) makes them usable.
- `nint` accepts constant integrands with no free variable (`nint(1, x=0..1)`), while `find_root` and `nsolve` require the declared variable to appear.
- Taylor defaults are `a=0` and `n=3`, with terms through degree `n` returned truncated without `O(...)`; with one argument the variable is inferred only for a single free symbol.
- Plot results are saved as PNG images and styled with the active color scheme; the worker generates them headlessly.
- The **Plot** next step is derived from the input AST only (no extra worker calls) and appears in the wrapped **Next steps** row alongside **Differentiate**, **Integrate**, and **Solve = 0** where available. Clicking it submits `plot(expr, var=-5..5)` as a new pending, selected history entry through the normal bridge path without clearing or replacing editor input, diagnostics, assist popups, or focus; the button tooltip shows the derived plot input. Plot entries themselves are not successful value results and show no **Next steps** row. The action is hidden for expressions with zero or multiple free variables, unit-bearing expressions, physical constants, matrices/vectors/equations, plot inputs, and non-value outcomes; the row wraps in narrow Rail and Desk windows and works in active color schemes.

## Sage equivalents

- `plot(sin(x), x=-5..5)` lowers to `plot(sin(x), (x, -5, 5), legend_label="sin(x)")`.
- Prefix `plot x^2 0 2` lowers to `plot(x**2, (x, 0, 2), legend_label="x^2")`.
- `nint(sin(x), x=0..pi)` lowers to `__localcas_nint__(sin(x), 'x', 0, pi)` using Sage `numerical_integral`.
- `find_root(x^2 == 4, x=0..3)` lowers to `__localcas_find_root__(x**2==4, 'x', 0, 3)` using Sage `find_root`.
- `nsolve(cos(x) == x, x=0.7)` lowers to `__localcas_nsolve__(cos(x)==x, 'x', 0.7)` using `sympy.nsolve`; Maxima rejects `nsolve` before worker dispatch, and Qalculate! rejects `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` before worker dispatch with Qalculate! diagnostics; PARI/GP rejects the same forms with PARI/GP diagnostics naming SageMath in Settings, GNU Octave rejects `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` with GNU Octave diagnostics naming SageMath in Settings (unmapped `approx`), and Julia rejects the same forms with Julia diagnostics naming SageMath in Settings (`plot` as plots, `approx` as an unmapped function, `nint`/`taylor` as calculus, and `find_root`/`nsolve` as solving equations). On Maxima, `nint` lowers to `lc_nint`/quadrature helpers, `find_root` to Maxima `find_root`, and `approx(pi, 10)` to a localized `block([fpprec: 10], bfloat(%pi))`.
- `approx(pi, 10)` lowers to `N(pi, digits=10)`.
- `taylor(exp(x), x=0, 4)` lowers to `f.taylor(x, a, n)` style expansion.

## Pitfalls and diagnostics

- Prefix plot is not embeddable: use `plot(expr, x=lower..upper)` inside assignments or larger expressions.
- Malformed prefix bounds such as `plot x^2`, `plot x^2 0`, `plot x^2 0..`, extra trailing tokens, or adjacent atoms like `2pi` get positioned diagnostics; write `plot x^2 0 (2*pi)` or `plot(x^2, x=0..2*pi)` when bounds are expressions.
- Bound units such as `plot x^2 0 m` and structural bounds are rejected because prefix bounds must be scalar and dimensionless.
- `nint(x, t=0..2)` and `find_root(x^2 - 4, t=0..3)` report a friendly variable mismatch naming the declared variable and found free variables.
- `find_root` without a sign change gives a friendly error; `nsolve` non-convergence or an invalid guess gives a friendly error suggesting another guess.
- `nsolve(x^2 = 4, y=2)` is rejected before SymPy runs because the declared variable must appear; numeric methods reject reserved names including `i`/`I`. On Maxima, `nsolve` itself is rejected as an advanced Sage-only helper, while `nint` and `find_root` run with localized bound variables. On Qalculate!, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are all rejected before worker dispatch with Qalculate! diagnostics naming SageMath in Settings; Qalculate! bound variables elsewhere are limited to `x`, `y`, `z`, and `n`. On PARI/GP, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are all rejected before worker dispatch with PARI/GP diagnostics naming SageMath in Settings; its output is normalized without GP syntax leaks, and `rref`/`eigenvectors` are the only other explicitly unimplemented matrix features. On GNU Octave, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are all rejected before worker dispatch with GNU Octave diagnostics naming SageMath in Settings; its output is normalized without Octave syntax leaks, and `eigenvectors`/`charpoly` and vector calculus commands are unmapped. On Julia, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are all rejected before worker dispatch with Julia diagnostics naming SageMath in Settings; its output is normalized without Julia syntax leaks, and `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly` and vector calculus commands are unmapped.
- `nint` prefix needs both bounds and has no default range; leading bounds and explicit bounds accept `inf`/`-inf`.
- Numeric method results are floating approximations shown at full precision; optional precision/digits for numeric methods is not supported in this first cut (use `approx` on a symbolic integral for decimal control).
- Unresolved symbolic constants in numeric methods give a friendly error; reassign them to numeric values first.
- Plot failures and malformed plot expressions give friendly errors while the worker survives.
- A **Plot** next step uses the expression's single free variable rather than always assuming `x`, and derives the explicit call form `plot(expr, var=-5..5)`; derived plot actions submit normal history entries, and any worker error appears in that new entry while the worker survives. On the SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends the **Plot** action is filtered out (capability note lists plots as unavailable), while supported **Differentiate**, **Integrate**, and **Solve = 0** actions remain (PARI/GP, GNU Octave, and Julia hide all four scalar actions because calculus, plots, and solving are disabled, while matrix actions remain).
- SymPy rejects plot input before worker dispatch with an unsupported diagnostic naming SageMath in Settings; `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are supported on SymPy. Maxima rejects plot input with the corresponding Maxima diagnostic; `nint`, `find_root`, `approx`, and explicit-variable `taylor` are supported on Maxima, while `nsolve` and inferred-variable `taylor` are not. Qalculate! rejects plot input, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` before worker dispatch with Qalculate! diagnostics naming SageMath in Settings; its **Plot** next step is hidden while **Differentiate**, **Integrate**, and **Solve = 0** remain available for supported scalar expressions. PARI/GP rejects plot input, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` before worker dispatch with PARI/GP diagnostics naming SageMath in Settings; all scalar next steps and **Convert to…** are hidden while matrix next steps remain. GNU Octave rejects plot input, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` before worker dispatch with GNU Octave diagnostics naming SageMath in Settings; all scalar next steps and **Convert to…** are hidden while matrix next steps remain. Julia rejects plot input, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` before worker dispatch with Julia diagnostics naming SageMath in Settings; all scalar next steps and **Convert to…** are hidden while matrix next steps remain.

## Examples

Plot with the default range:

```localcas
plot(sin(x))
```

Plot with explicit call bounds:

```localcas
plot(sin(x), x=-5..5)
```

Plot with the prefix shorthand and whitespace bounds:

```localcas
plot x^2 0 2
```

Plot with the prefix shorthand and range dots:

```localcas
plot x^2 0..2
```

Plot with negative symbolic bounds:

```localcas
plot sin(t)^2 -pi pi
```

Plot a Gaussian expression:

```localcas
plot(exp(-x^2), x=-3..3)
```

Numerically integrate with call syntax:

```localcas
nint(sin(x), x=0..pi)
```

Numerically integrate with prefix shorthand:

```localcas
nint x^2 0..4
```

Numerically integrate over infinite bounds:

```localcas
nint(exp(-x^2), x=-inf..inf)
```

Bracket a root:

```localcas
find_root(x^2 - 4, x=0..3)
```

Bracket a root using an `==` equation:

```localcas
find_root(x^2 == 4, x=0..3)
```

Solve numerically with SymPy nsolve:

```localcas
nsolve(cos(x) = x, x=0.7)
```

Approximate pi to 10 digits:

```localcas
approx(pi, 10)
```

Expand a Taylor series through degree 4:

```localcas
taylor(exp(x), x=0, 4)
```
