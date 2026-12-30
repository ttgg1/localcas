# Calculus and steps

Localcas covers definite and indefinite integrals, derivatives, limits, sums and products, Taylor expansions, and step-by-step integration walkthroughs. Ordinary integrals, derivatives, limits, sums/products, and Taylor expansions work on SageMath, SymPy, and Maxima; on Maxima, `taylor` requires an explicit expansion variable (for example `taylor(sin(x), x=0)`). Qalculate! supports indefinite and definite integrals (`int`/`integrate`), derivatives (`d/dx`/`diff`), and finite sums/products (`sum`/`prod`) with bound variables limited to `x`, `y`, `z`, and `n`, while infinite sums return an unevaluated symbolic sum; it rejects `limit`, `taylor`, `nint`, `find_root`, and `nsolve` with Qalculate! diagnostics naming SageMath in Settings. PARI/GP has no calculus support and rejects `int`/`diff`/`lim`/`sum`/`prod`/`taylor`/`nint`/`find_root` and `steps(...)` before worker dispatch with PARI/GP diagnostics naming SageMath in Settings; its all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) are hidden while matrix actions remain. GNU Octave also has no calculus support (or symbolic evaluation/solve/plots) and rejects `int`/`diff`/`lim`/`sum`/`prod`/`taylor`/`nint`/`find_root`/`approx` and `steps(...)` before worker dispatch with GNU Octave diagnostics naming SageMath in Settings; all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) are hidden while matrix actions remain. Julia also has no calculus support (or symbolic evaluation/solve/plots) and rejects `int`/`diff`/`lim`/`sum`/`prod`/`taylor`/`nint`/`find_root`/`approx` and `steps(...)` before worker dispatch with Julia diagnostics naming SageMath in Settings; all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) are hidden while matrix actions remain. `steps(...)` walkthroughs and the **Show steps** button require the SageMath backend (advanced Sage-only helpers); SymPy rejects `steps(...)` and hides Show steps, and Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia also reject `steps(...)` and hide Show steps.

## Canonical syntax

- Indefinite integral: `int x^2 dx` and `int x^2 sin(x) dx`.
- Definite integral with comma bounds: `int x^2 dx, x=0..pi` or `int 1/(1+x^2) dx, x=-inf..inf`.
- Definite integral with leading bounds: `int 0..pi sin(x) dx`.
- Derivative: `d/dx (x^3 e^x)`, `d/dθ sin(θ)`.
- Limit: `lim x->0 sin(x)/x`, `lim x->-inf 1/x`, and `lim x->(pi/2) sin(x)`.
- Sum: `sum 1/n^2, n=1..inf` or unicode `Σ 1/n^2, n=1..inf`.
- Product: `prod n, n=1..5` or unicode `∏ n, n=1..5`.
- Taylor series: `taylor(sin(x))`, `taylor(ln(x), x=1)`, and `taylor(exp(x), x=0, 5)`.
- Step-by-step integration: `steps(int x^2 dx)`, `steps(int x^2 dx, x=0..1)`, and `steps(int 0..1 x^2 dx)`. On Maxima, `taylor` accepts explicit `x=a` bounds (for example `taylor(sin(x), x=0)`), and `int`, `d/dx`, `lim`, `sum`, `prod`, `nint`, and `find_root` work through Maxima's calculus commands. On Qalculate!, `int`, `d/dx`, `sum`, and `prod` work with `x`/`y`/`z`/`n` bound variables, while `lim`, `taylor`, `nint`, `find_root`, `nsolve`, and `steps(...)` are rejected before worker dispatch. On PARI/GP, GNU Octave, and Julia, all calculus commands and `steps(...)` are rejected before worker dispatch with their own diagnostics naming SageMath in Settings; GNU Octave's and Julia's worker proxies are numeric-focused and have no SymPy shelling.
- Function **Inspect**: type `inspect(expr)` and press Enter, or click **Inspect** on a suitable completed scalar result card, to open the themed Inspect window for one single-variable function. Pressing Enter or clicking Inspect submits one explicit analysis request (typing or editing controls never auto-submits), and the window shows an output-first overview, original/simplified/equivalent forms with per-form status/reasons and caveats, a shared interactive plot, derivatives, Taylor series, real/complex roots with approximate brackets/sign changes, real stationary points/extrema, domain/limits/asymptotes (only finite limits become asymptotes), intervals, additional analysis, explicit Not computed gaps, and per-result CAS provenance with **Copy**/parse-validated **Insert** actions and **Update range** / **Update series** reruns. Formulas in the Inspect view and its full plot window are typeset through the shared math renderer (unparseable or unrasterizable formulas fall back to monospace) while Copy/Insert actions remain. The window and its full plot window use a framed header and styled grouped section cards. SageMath returns the richest analysis; SymPy returns the symbolic subset (numeric approximations/integrals labelled numeric) and marks plots unsupported; Maxima, Qalculate!, PARI/GP, GNU Octave, Julia, and custom backends show explicit per-section unsupported notes and never false numeric provenance. Results cache in bounded in-memory storage cleared on session/backend changes; the Inspect view never creates history entries automatically, ignores stale/cancelled responses, closes with Esc or **Close Inspect** (restoring editor focus), and follows the active color scheme live.
- Successful top-level integral results show a **Show steps** button in the shared result action row.
- Successful scalar unit-free result cards with one free variable show a wrapped **Next steps** row offering **Plot**, **Differentiate**, **Integrate**, and **Solve = 0** in that order, with each button's tooltip showing the derived expression (for example `x^2 - 1` derives `plot(x^2 - 1, x=-5..5)`, `d/dx (x^2 - 1)`, `int (x^2 - 1) dx`, and `x^2 - 1 == 0`).

## Alternatives and assumptions

- Leading integral bounds and limit targets must be bound atoms: a number, identifier/constant, signed atom, or parenthesized expression such as `int 0..(2*pi) x dx` or `lim x->(pi/2) sin(x)`. In the comma form `int f dx, x=a..b`, bounds may be any expressions.
- Taylor defaults are `a=0` (Maclaurin) and `n=3`; terms through degree `n` are returned truncated without an `O(...)` remainder, and `n` must be a non-negative integer.
- With one Taylor argument, the expansion variable is inferred only when the expression has exactly one free symbol; otherwise pass it explicitly, for example `taylor(x*y, x=0)`. Maxima requires an explicit expansion variable and rejects `taylor(expr)` without one; use `taylor(expr, x=0)` or select SageMath for inferred-variable Taylor input.
- Declared symbolic constants such as `phi = const` stay symbolic in derivatives, integrals, limits, sums/products, Taylor expansions, and steps.
- `steps(...)` wraps exactly one integral argument in any of the three `int` forms. It runs SymPy's `manualintegrate` rule tree and lists each rule label, sub-integrand, and intermediate antiderivative.
- Step rules include constant, Power, reciprocal, trig/exp, arctan, and erf rules plus substitution (`u = ...`), rewrite, and integration by parts or cyclic parts. Alternative rules pick the first viable branch.
- Indefinite step results end in `+ C`; definite step results evaluate the antiderivative at the bounds (including numeric and symbolic bounds) and include the evaluation step.
- Step results render as multi-line plain text and as LaTeX in an `aligned` environment with escaped descriptions and typeset equations. Desk result cards render `Outcome::Value` math (including multi-line `steps(...)` output) at normal result text size without a plot-height cap, while Rail history cards keep the height-bounded math preview so fixed-height rows stay constrained.
- **Show steps** submits the wrapped `steps(...)` walkthrough as a new pending history entry without clearing or replacing the current editor input. It is hidden for non-integral results, entries already using `steps(...)`, pending/cancelled/plot/raw entries, and errors. It remains separate from the wrapped **Next steps** row and works exactly as before.
- **Next steps** actions are derived from the parsed input AST only (no extra worker calls), and each derived expression must compile through the friendly parser. **Plot** derives `plot(expr, var=-5..5)` using the expression's actual free variable (for example `plot(t^2, t=-5..5)` for `t^2`); **Differentiate** derives `d/dvar (expr)` and **Integrate** derives `int (expr) dvar`, with both offered only when the free variable is a single-character differential variable (one ASCII letter or Greek letter; multi-character names such as `theta` keep **Plot** and **Solve = 0** only); **Solve = 0** derives `expr == 0`. Expressions with zero or multiple free variables, unit-bearing expressions, physical constants, matrices/vectors/equations, and control forms such as `solve(...)`, `steps(...)`, `plot(...)`, ODE/PDE shorthand, and transforms do not offer scalar actions. On SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia the **Plot** action is hidden because plots require SageMath; **Differentiate**, **Integrate**, and **Solve = 0** remain when supported (on PARI/GP, GNU Octave, and Julia all four scalar actions are hidden because calculus and solving are disabled, while matrix next steps remain).
- `steps(...)` and **Show steps** require the SageMath backend (advanced Sage-only helpers). On SymPy, `steps(...)` fails before worker dispatch with `unsupported by SymPy backend: advanced Sage-only helpers; select SageMath in Settings for advanced Sage-only helpers.`; Maxima rejects it with `unsupported by Maxima backend: advanced Sage-only helpers; select SageMath in Settings for advanced Sage-only helpers.`, Qalculate! rejects it with `unsupported by Qalculate! backend: advanced Sage-only helpers; select SageMath in Settings for advanced Sage-only helpers.`, and PARI/GP rejects it with `unsupported by PARI/GP backend: advanced Sage-only helpers; select SageMath in Settings for advanced Sage-only helpers.`, GNU Octave rejects it with `unsupported by GNU Octave backend: advanced Sage-only helpers; select SageMath in Settings for advanced Sage-only helpers.`, and Julia rejects it with `unsupported by Julia backend: advanced Sage-only helpers; select SageMath in Settings for advanced Sage-only helpers.` Show steps is hidden on all six. Qalculate! rejects `limit`, `taylor`, `nint`, `find_root`, and `nsolve` before worker dispatch with Qalculate! diagnostics naming SageMath in Settings; its bound variables in derivatives, integrals, sums/products, and solve are limited to `x`, `y`, `z`, and `n`. PARI/GP, GNU Octave, and Julia reject all calculus (`int`/`diff`/`lim`/`sum`/`prod`/`taylor`/`nint`/`find_root`) and solving (`solve`/`nsolve`) before dispatch with their own diagnostics naming SageMath in Settings.
- Clicking a **Next steps** button submits the derived expression as a new pending, selected history entry through the normal bridge path without clearing or replacing editor input, diagnostics, assist popups, or focus; worker errors from the derived calculation appear in that new entry while the worker survives. The row is hidden for pending/cancelled/error/plot/raw entries and when no valid action exists, wraps in narrow Rail and Desk windows, and works in active color schemes.
- **Inspect** is offered on suitable completed scalar result cards alongside the **Next steps** row (unit-free expressions or assignment right-hand sides with one free variable; `i`/`I` are filtered as imaginary units consistently with the command) and via the explicit accessible command entry `inspect(expr)`. Both paths open the same dedicated non-modal Inspect window without pointer-only access and never auto-run while typing. The analysis is one explicit request through the normal lowering/worker path with pending/progress/cancel, retry, and stale-response handling, and completed results use a bounded in-memory cache cleared on session/backend changes. Expression cards/rows offer **Copy** and, only when friendly-parseable, **Insert** (editor only, no auto-evaluation); tables/summaries offer Copy/CSV/text actions; **Update range**, **Update series** (defaults a=0, n=3), **Open interactive plot window**, **Copy CSV**, and **Copy summary** actions are explicit and never mutate history or selection. The plot card and separate plot window reuse the shared `egui_plot` renderer with Reset view, Auto-fit, Equal aspect, Grid, series visibility, Reset range, hover/pan/zoom, and shape/line-style-coded markers linked bidirectionally between canvas, marker list, and root/stationary/inflection cards (not color alone). Inspect shows preferred simplified forms alongside the preserved original with per-form ok/unsupported/error status and equivalence/domain caveats without dropping failed forms; real roots before complex roots with approximate brackets and sampled sign changes; only real stationary points classified by first nonzero derivative (flat extrema like `x^4` included); only finite limits as asymptotes; per-result exact/numeric/structural/unsupported/not-computed provenance with assumptions/warnings/unsupported reasons; explicit Not computed gaps for plot overlays, chosen-point control, complex residues/branch cuts, convergence radius/precision, geometry extras, family properties, and a multivariable analysis card that states its limitation honestly. Unavailable sections stay visible with actionable notes (naming SageMath or SymPy in Settings where appropriate); never guessed or stale data is shown. The view wraps in narrow Rail/Desk windows and follows all active color schemes live.
- Inspect backend support: SageMath computes the richest set (forms, derivatives, intervals, series, real/complex roots, extrema, limits/asymptotes, domain caveats, polynomial/rational anatomy, notable values, antiderivative/definite integral/curvature/arc length, symmetry, and structured plot data). SymPy supports the symbolic subset (forms, derivatives, series, roots, extrema, intervals, limits/asymptotes, anatomy, notable values, optional extras) and reports the plot as unsupported with a SageMath note. Maxima, Qalculate!, PARI/GP, GNU Octave, Julia, and custom backends show the local overview plus explicit unsupported section notes without sending a worker request. Unknown or failed backend responses surface an error with Retry and are discarded when stale, after close, or after a backend switch.
- The scalar **Next steps** row applies only to unit-free expressions; quantity result cards instead offer **Convert to…** (see Constants and units), and matrix result cards offer matrix actions (see Vectors and matrices).
- Copy Sage for steps lowers to `__localcas_integration_steps__(integrand, 'var', lower_or_None, upper_or_None)` where indefinite bounds are `None`.

## Sage equivalents

- `int x^2 dx` lowers to `integrate(x**2, x)`; `int 0..pi sin(x) dx` lowers to `integrate(sin(x), (x, 0, pi))`. On Maxima, `int 0..1 x^2 dx` lowers to `block([x], integrate(x^2, x, 0, 1))` and bound variables are localized with `block` so session assignments do not leak in. On Qalculate!, `int x^2 dx` lowers to `integrate(x^2)`, `int 0..1 x^2 dx` lowers to `integrate(x^2, 0, 1, x)`, and `d/dx (x^3 e^x)` lowers to `diff(x^3*exp(x), x)`. PARI/GP, GNU Octave, and Julia reject all of these calculus forms before worker dispatch with their own diagnostics naming SageMath in Settings.
- `d/dx (x^3 e^x)` lowers to `diff(x**3*e**x, x)`.
- `lim x->0 sin(x)/x` lowers to `limit(sin(x)/x, x=0)`; Qalculate! rejects `limit` before worker dispatch.
- `sum 1/n^2, n=1..inf` lowers to `sum(1/n**2, n, 1, oo)`; on Qalculate! it lowers to `sum(1/n^2, 1, infinity, n)` and Qalculate! returns the unevaluated symbolic sum `sum(1/n^2,1,+infinity)` rather than a numeric value. Finite sums and products evaluate on Qalculate!.
- `integrate(...)`, `sum(...)`, and `prod(...)` accept friendly `(expr, var, lower, upper)` and Qalculate! `(expr, lower, upper, var)` orders; if both the second and fourth arguments are allowed bound variables (`x`/`y`/`z`/`n`), lowering rejects the form as ambiguous with a Qalculate! diagnostic instead of guessing.
- `prod n, n=1..5` lowers to `product(n, n, 1, 5)`; on Qalculate! it lowers to `product(n, 1, 5, n)`.
- `taylor(expr, x=a, n)` lowers to `f.taylor(x, a, n)`; Qalculate! rejects `taylor` before worker dispatch.
- `steps(int x^2 dx)` lowers to `__localcas_integration_steps__(x**2, 'x', None, None)`.
- `steps(int 0..1 x^2 dx)` lowers to `__localcas_integration_steps__(x**2, 'x', 0, 1)`.
- **Next steps** buttons submit their derived friendly expressions through the normal lowering path, for example `plot(x^2 - 1, x=-5..5)`, `d/dx (x^2 - 1)`, `int (x^2 - 1) dx`, and `x^2 - 1 == 0` (`__localcas_solve_auto__(x**2-1==0)`).

## Pitfalls and diagnostics

- `int 0..pi x dx` uses the leading-bound form; write `int x dx, x=0..pi` for comma bounds, and parenthesize compound leading bounds or limit targets.
- Precedence follows normal arithmetic rules: `^` binds tighter than unary minus, so `-x^2` is `-(x^2)`, and `d/dx` differentiates the following expression, so parenthesize products as in `d/dx (x^3 e^x)`.
- Reserved names, built-in constants, and `i`/`I` cannot be used as integration, derivative, limit, sum/product, or Taylor binding variables; use another name such as `j` or raw `sage:`.
- Unit-bearing expressions and non-scalar integrands are rejected by `steps(...)` with friendly errors, and the worker survives.
- Wrong-arity, non-integral, or nested `steps(...)` calls give positioned parser diagnostics; ordinary `int ...` behavior is unchanged.
- Unsupported step integrands give a friendly error suggesting `try int(...) or simplify`; divergent or unevaluable definite bounds also give a friendly error.
- Taylor output is truncated polynomial form without a remainder term; if an expression has multiple free symbols, pass the expansion variable explicitly.
- `sum` and `prod` use comma-separated ranges `<var>=<lower>..<upper>`; use `inf` or `∞` for infinite limits. On Qalculate!, infinite sums remain symbolic rather than numerically evaluating; use SageMath to evaluate symbolic series.
- Copy Sage for steps includes `lower_or_None` and `upper_or_None` bounds; indefinite results are `None`.
- Raw `sage:` remains the escape hatch on SageMath for integration features outside friendly notation or SymPy `manualintegrate`; SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia reject raw backend code, and all six reject `steps(...)`. Maxima rejects `taylor(expr)` without an explicit variable; pass `x=...` or use SageMath. Qalculate! rejects `limit`, `taylor`, `nint`, `find_root`, and `nsolve` with Qalculate! diagnostics and limits bound variables to `x`, `y`, `z`, and `n`; its `Differentiate`/`Integrate`/`Solve = 0` next steps remain while the **Plot** next step is hidden. PARI/GP, GNU Octave, and Julia reject all calculus and steps with their own diagnostics naming SageMath in Settings and hide all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) while keeping matrix actions; select SageMath for calculus. GNU Octave also has no symbolic evaluation, exact rationals, solve, plots, units, constants catalog, combinatorics, distributions, statistics, transforms, or raw input escape hatch. Julia supports numeric evaluation, exact rationals, matrices, vectors, complex numbers, combinatorics, assignments, and replay, but has no symbolic evaluation, calculus, solve, plots, units, constants catalog, distributions, statistics, transforms, or raw input escape hatch.
- **Next steps** buttons are hidden for pending, cancelled, error, plot, and raw `sage:` entries, parse failures, constant declarations, and inputs with no valid derived action; `Show steps` and copy actions are unchanged. Clicking a next-step action never replaces the editor draft: it appends a new pending selected history entry, and any worker error from that derived entry (for example a singular inverse or an unsupported integral) is shown in the new entry while the worker survives.

## Examples

Evaluate an indefinite integral:

```localcas
int x^2 dx
```

Evaluate a definite integral with leading bounds:

```localcas
int 0..pi sin(x) dx
```

Differentiate a product with exponential notation:

```localcas
d/dx (x^3 e^x)
```

Evaluate a limit:

```localcas
lim x->0 sin(x)/x
```

Enter an infinite sum (symbolic on Qalculate!):

```localcas
sum 1/n^2, n=1..inf
```

Evaluate a finite product:

```localcas
prod n, n=1..5
```

Expand a Taylor series with defaults:

```localcas
taylor(sin(x))
```

Expand a Maclaurin series through degree 5:

```localcas
taylor(exp(x), x=0, 5)
```

Walk through an indefinite integral:

```localcas
steps(int x^2 dx)
```

Walk through a definite integral:

```localcas
steps(int 0..1 x^2 dx)
```

Walk through integration by parts:

```localcas
steps(int x*exp(x) dx)
```

Evaluate a scalar expression whose result card offers Plot, Differentiate, Integrate, and Solve = 0 next steps:

```localcas
x^2 - 1
```

Open the Inspect view for a scalar function:

```localcas
inspect(x^3 - 3*x)
```
