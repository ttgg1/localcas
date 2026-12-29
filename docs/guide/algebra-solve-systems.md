# Algebra, solve, and systems

Friendly algebraic manipulation covers simplification, factoring, expansion, approximation, explicit single-equation solve, top-level `==` auto-solve shorthand, and linear systems. These operations are supported on SageMath, SymPy, and Maxima, except that `sage:`-based fallbacks require the SageMath backend (SymPy, Maxima, Qalculate!, and PARI/GP reject raw backend code). On Maxima, `approx` supports one argument or an explicit digit count and basic mathematical constants `pi`/`e`/`i`/`inf` are available, while named Sage constants such as `golden_ratio` are rejected. Qalculate! supports `simplify`/`expand` (lowered to the expression because Qalculate auto-simplifies/expands), single-equation `solve` and top-level `==` auto-solve with one unknown, and value assignments, but rejects `factor(...)`, `approx(...)`, systems/equation lists/variable lists, named Sage constants other than `pi`/`e`/`i`/`golden_ratio`/`catalan`/`inf`, and symbolic constant declarations (`name = const`) with Qalculate! diagnostics naming SageMath in Settings; its free and bound variables are limited to `x`, `y`, `z`, and `n`. PARI/GP supports `simplify`, `expand` (GP auto-expands), `factor` with normalized product output, `subst`, polynomial/number-theory helpers, value assignments, and exact rationals, but rejects `approx(...)`, `solve`, `nsolve`, top-level `==` equations/auto-solve, systems, symbolic constant declarations, and named Sage constants with PARI/GP diagnostics naming SageMath in Settings; symbolic transcendentals are rejected in favor of numeric or constant arguments. GNU Octave is numeric/matrix/vector/complex only: it supports numeric evaluation and value assignments, but rejects `simplify`, `factor`, `expand`, `approx`, `solve`, `nsolve`, top-level `==` equations/auto-solve, systems, symbolic constant declarations, quadratic/rational exact arithmetic, and named Sage constants with GNU Octave diagnostics naming SageMath in Settings (unmapped functions report `function ... is not mapped`). Julia supports numeric evaluation, exact rationals (statically exact integer/rational division lowers to `//`), matrices, vectors, complex numbers, combinatorics, and value assignments, but rejects `simplify`, `factor`, `expand`, `approx`, `solve`, `nsolve`, top-level `==` equations/auto-solve, systems, symbolic constant declarations, and named Sage constants with Julia diagnostics naming SageMath in Settings (for example `unsupported by Julia backend: ...; select SageMath in Settings for ...`; unmapped functions report `function ... is not mapped`, and binary `log`/`ln` is rejected).

## Canonical syntax

- Simplify: `simplify(expr)`, for example `simplify(x + x)`.
- Factor: `factor(expr)`, for example `factor(x^2 - 1)`.
- Expand: `expand(expr)`, for example `expand((x+1)^2)`.
- Approximate a symbolic or exact value: `approx(expr)` or `approx(expr, digits)`, such as `approx(pi, 10)`.
- Explicit single equation: `solve(x^2 - 5x + 6 = 0, x)`; equations accept `=` or `==`.
- Single-argument solve: `solve(x^2 = 4)` or `solve(x^2 == 4)` infers the single free unknown.
- Top-level equation auto-solve shorthand: `x^2 - 5x + 6 == 0`, `x^2 == -1`, and `a*x^2 == 4`.
- Linear systems: `solve([x + y == 3, x - y == 1], [x, y])` or `solve([x + y = 3, x - y = 1], [x, y])`.
- Assignments use a single `=`: `a = 5` stores a session value, while `name = const` declares a symbolic constant.
- Top-level single-`=` equation quick fix: `x^2 = 4` shows the inline button `Use == to solve`, which rewrites the editor at the `=` span to `x^2 == 4` without auto-evaluating or submitting. Valid assignments (`x = 4`, `a = 5`), symbolic constants (`phi = const`), explicit `solve(...)` calls, and nested equals never get this quick fix.
- Error-card auto-solve quick fixes: a top-level `==` equation with two or more free unknowns after filtering session names and constants, such as `x + y == 3`, shows `Solve for x` and `Solve for y` next to the entry's backend copy action (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries, **Copy PARI/GP** on PARI/GP entries, **Copy Octave** on GNU Octave entries, **Copy Julia** on Julia entries). `Solve for x` rewrites the whole trimmed input to `solve(x + y == 3, x)`, and `Solve for y` rewrites it to `solve(x + y == 3, y)`; zero-unknown and single-unknown auto-solve equations show no solve quick fix, and explicit `solve(...)` or assignments stay untouched.
- Quick-fix buttons share the click, tooltip, layout, and suppression behavior in Getting started; raw `sage:` suppresses all quick fixes.
- Successful scalar unit-free result cards with one free variable offer a **Solve = 0** next step deriving `expr == 0` (for example `x^2 - 1` derives `x^2 - 1 == 0`, which submits through the top-level auto-solve path).

## Alternatives and assumptions

- A top-level equation with `==` (no assignment `=`, no ODE prime shorthand, no PDE suffix shorthand) auto-solves through the existing single-argument solve machinery. Its source stays in the input, the preview uses normal solve-call typesetting, and Copy Sage uses `__localcas_solve_auto__(lhs==rhs)`.
- A single `=` at top level remains an assignment or symbolic constant declaration; `solve(...)` equations accept both `=` and `==`.
- `solve(equation)` infers the variable only when exactly one free symbol remains. Assigned names count as values, unit variables are handled, and declared symbolic constants are excluded from unknowns: after `a = const`, `x^2 == a` solves for `x`.
- Explicit `solve(equation, variable)` requires one variable; solve systems take lists of equations and variables. Symbolic parameters and declared constants stay symbolic when the variable list is passed explicitly.
- The omitted-variable-list system form infers all free symbols, including declared constants; pass `[x, y]` for parameterized systems.
- Consistent redundant overdetermined systems are accepted; inconsistent, underdetermined, or malformed systems return friendly errors.
- Results flow through existing solve solution typesetting (for example `x = 2, y = 1` or a list of roots); Copy Sage, plain text, replay, worker errors, and worker survival behave like existing `solve(...)`.
- Non-linear systems and general algebraic structures outside this scope can use raw `sage:` on SageMath; the SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject raw backend code and some advanced call forms with an unsupported diagnostic naming SageMath in Settings. Qalculate! rejects solve systems, equation lists, and variable lists with a Qalculate! diagnostic and supports only one equation/free unknown; its symbolic constant declarations are rejected. PARI/GP supports `simplify`/`expand`/`factor`/`subst` and number-theory functions but rejects solve systems, top-level `==` equations, `solve`, `approx`, and symbolic constant declarations with PARI/GP diagnostics; GP equality metadata uses `==` while `=` is assignment. GNU Octave rejects algebra simplification/factoring/expansion/`approx`, `solve`, top-level `==` equations, systems, and symbolic constant declarations with GNU Octave diagnostics naming SageMath in Settings. Julia rejects algebra simplification/factoring/expansion/`approx`, `solve`, top-level `==` equations, systems, and symbolic constant declarations with `unsupported by Julia backend: ...; select SageMath in Settings for ...` diagnostics while numeric/exact arithmetic, matrices, vectors, complex numbers, combinatorics, and assignments work.
- Backend provenance is kept per entry: SageMath entries use `Copy Sage`, SymPy entries use `Copy SymPy`, Maxima entries use `Copy Maxima`, Qalculate! entries use `Copy Qalculate`, PARI/GP entries use `Copy PARI/GP`, GNU Octave entries use `Copy Octave`, and Julia entries use `Copy Julia`; switching backends preserves completed history and selection, cancels pending entries, clears stale replay warnings, resets the constants catalog (Qalculate! installs its built-in catalog ready with no Sage/SciPy rows; Maxima, PARI/GP, GNU Octave, and Julia show unavailable notes with no rows), and does not replay old history into the new backend.
- Result-card **Next steps** are derived from the input AST only and never add worker calls. The **Solve = 0** action appears only for scalar unit-free expressions with exactly one free variable and is offered alongside **Plot**, **Differentiate**, and **Integrate** in that order; expression inputs and assignment right-hand sides can offer actions, while existing equation inputs (`x^2 - 5x + 6 == 0`), multi-variable expressions, matrices/vectors, constant declarations, raw `sage:`, and non-value outcomes show no scalar solve action. Clicking **Solve = 0** submits the derived equation as a new pending, selected history entry without clearing or replacing the editor input, diagnostics, assist popups, or focus.

## Sage equivalents

- `simplify(x + x)` lowers to `simplify(x + x)`; on Qalculate! `simplify` and `expand` lower to the inner expression; on PARI/GP `simplify` lowers to `simplify(...)` and `expand` is a GP expression (GP auto-expands); GNU Octave rejects `simplify`, `factor`, `expand`, and `approx` as unmapped functions; Julia rejects them as unmapped functions too.
- `factor(x^2 - 1)` lowers to `factor(x**2 - 1)`; Qalculate! rejects `factor(...)` before worker dispatch; PARI/GP lowers to `factor(x^2-1)` and normalizes direct `factor(...)` output to a product without matrix syntax (factor assignments keep GP matrix display so later variable reads match); GNU Octave and Julia reject it as unmapped.
- `expand((x+1)^2)` lowers to `expand((x + 1)**2)`; PARI/GP lowers to `((x+1)^2)` (GP expands automatically); GNU Octave and Julia reject it as unmapped.
- `approx(pi, 10)` lowers to `N(pi, digits=10)`; Qalculate! and PARI/GP reject `approx(...)` before worker dispatch (PARI/GP uses fixed display precision), GNU Octave and Julia reject it as unmapped functions.
- `solve(x^2 - 5x + 6 = 0, x)` lowers to `solve(x**2 - 5*x + 6 == 0, x)`; on Maxima it lowers to `block([x], solve(x^2-5*x+6 = 0, x))`; on Qalculate! it lowers to `solve(x^2-5*x+6 = 0, x)` (single equation, single unknown); PARI/GP, GNU Octave, and Julia reject solve before worker dispatch.
- Top-level `x^2 == -1` lowers to `__localcas_solve_auto__(x**2==-1)` on SageMath; Maxima lowers the same equation through `solve`, and Qalculate! lowers a single-unknown top-level equation through `solve`; PARI/GP, GNU Octave, and Julia reject top-level equations/auto-solve with a solving-equations diagnostic.
- Systems lower to `solve([...], [...], solution_dict=True)`; Qalculate!, PARI/GP, GNU Octave, and Julia reject system, equation-list, and variable-list forms before worker dispatch.

## Pitfalls and diagnostics

- Writing `=` at top level when you meant an equation assigns a value or declares a constant; use `==` for top-level auto-solve or call `solve(...)` explicitly. Valid assignments and constant declarations are left alone.
- Malformed, mixed, or extra equation operators give positioned diagnostics; `a = 5` remains an assignment.
- Zero or multiple free unknowns in a single-argument solve or top-level `==` equation give a friendly error naming the variable(s) and suggesting `solve(equation, x)` or `solve([equations], [variables])`. A two-or-more-unknown top-level `==` equation such as `x + y == 3` gets `Solve for x` and `Solve for y` error-card buttons; a zero-unknown equation such as `1 + 2 == 3` gets no solve button.
- An equation containing only declared symbolic constants has zero unknowns and is rejected with that friendly diagnostic.
- Single-equation `solve` rejects vector variable lists (including assigned vectors or matrices); use equation/variable lists for systems.
- Reserved names, including `i`/`I`, are rejected as solve variables.
- Matrix-valued commands and equations are not accepted as solve equations; keep expressions scalar unless using documented matrix operations.
- `approx` controls decimal digits on symbolic values; use `nint`/`nsolve` for numeric integrals and root finding (`nsolve` is available on SageMath and SymPy, not Maxima, Qalculate!, or PARI/GP). Qalculate! rejects `approx(...)`, `factor(...)`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, systems, and symbolic constant declarations (`phi = const`) with Qalculate! diagnostics naming SageMath in Settings; its free and bound variables are limited to `x`, `y`, `z`, and `n`. On Maxima, `nsolve` is rejected as an advanced Sage-only helper; use `find_root` for bracketed roots. PARI/GP rejects `approx(...)`, `solve`, `nsolve`, `limit`/`taylor`/`nint`/`find_root` (calculus), systems, top-level `==` equations, and symbolic constant declarations with PARI/GP diagnostics naming SageMath in Settings, while `simplify`/`expand`/`factor`/polynomial and number-theory helpers work; symbolic transcendentals are rejected and output is normalized without GP syntax leaks. GNU Octave rejects `simplify`/`factor`/`expand`/`approx` (unmapped functions), `solve`, `nsolve`, systems, top-level `==` equations, and symbolic constant declarations with GNU Octave diagnostics naming SageMath in Settings; numeric arithmetic, matrices, column vectors, complex numbers, assignments, and replay work. Julia rejects `simplify`/`factor`/`expand`/`approx` (unmapped functions), `solve`, `nsolve`, systems, top-level `==` equations, and symbolic constant declarations with `unsupported by Julia backend: ...; select SageMath in Settings for ...` diagnostics; exact rationals, matrices, vectors, complex numbers, combinatorics, assignments, and replay work.
- A derived **Solve = 0** action (such as `x^2 - 1 == 0` from `x^2 - 1`) still needs exactly one free unknown; expressions with several free variables do not show the scalar solve action, and any worker error from a derived solve is shown in the new history entry while the worker survives.

## Examples

Simplify an expression:

```localcas
simplify(x + x)
```

Factor a polynomial:

```localcas
factor(x^2 - 1)
```

Expand a square:

```localcas
expand((x+1)^2)
```

Solve a quadratic explicitly:

```localcas
solve(x^2 - 5x + 6 = 0, x)
```

Solve with inferred variable:

```localcas
solve(x^2 = 4)
```

Let a top-level `==` equation auto-solve:

```localcas
x^2 - 5x + 6 == 0
```

Solve a complex-root equation with the shorthand:

```localcas
x^2 == -1
```

Solve a linear system with `==` equations:

```localcas
solve([x + y == 3, x - y == 1], [x, y])
```

Solve the same linear system with `=` equations:

```localcas
solve([x + y = 3, x - y = 1], [x, y])
```

Approximate pi to 10 digits:

```localcas
approx(pi, 10)
```
