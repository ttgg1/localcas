# Syntax and operators

Friendly input is whitespace-insensitive single-line math with live typesetting. This topic documents arithmetic operators, operator precedence, implicit multiplication, grouping, names, and unicode input. Parsing and preview are shared across backends; lowering targets the active backend (SageMath default, or SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia in Settings). Unsupported SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia feature families fail before worker dispatch with an unsupported diagnostic naming SageMath in Settings, and raw `sage:` input requires the SageMath backend.

## Canonical syntax

- Binary arithmetic uses `+`, `-`, `*`, `/`, and `^` for powers, with ordinary parentheses `(...)` for grouping.
- Implicit multiplication uses juxtaposition: `2x`, `x sin(x)`, `(x+1)(x-1)`, `2(x+1)`, and `2 pi`.
- Unary signs work as expected: `-x`, `+x`, `-x^2`, and `-sin(x)`.
- Powers are right-associative: `2^3^2` parses as `2^(3^2)`.
- Postfix factorial `n!` is supported and binds tighter than `^`; use `(n!)!` for nested factorials.
- Greek letters such as `θ`, `ω`, `π`, `φ`, and `λ` are accepted and map to their ASCII names for Sage.
- The unicode cross-product operator `×` is accepted between vector literals: `[1,2,3] × [1,0,0]`.
- Function calls use parentheses: `sin(x)`, `ln(x)`, `sqrt(x)`, and `abs(x)`.
- Completion assist opens with `Ctrl+Space` (or the automatic `#`, `unit(`, and `to `/`-> ` triggers); when no popup is open `Tab`/`Shift+Tab` move keyboard focus out of the editor instead of opening or accepting suggestions, while a popup is open `Tab` or a click accepts the highlighted row, `Shift+Tab` selects the previous row, `Up`/`Down` select, `Enter` evaluates, and `Esc` dismisses/clears (gated to the focused editor or an active popup). Accepting compatible completion skeletons inserts canonical friendly forms with the cursor inside the argument position: `int` -> `int  dx` (typing `x^2` yields `int x^2 dx`, and a duplicate `dx` guard avoids adding another `dx` when the suffix already supplies a standalone `dx` token), `d/dx` -> `d/dx `, `solve` -> `solve(, x)`, and `plot` -> `plot(, x=-5..5)`. Existing suffix text after the cursor is preserved, and acceptance never auto-evaluates or submits the input; see Getting started for usage ranking and reset behavior.
- Deterministic quick-fix buttons appear inline with the active input diagnostic and on error result cards; shared click, tooltip, layout, and suppression behavior is documented in Getting started. Delimiter diagnostics offer `Add )`, `Add ]`, `Remove )`, or `Remove ]` where unambiguous (for example `(2 + 3` offers `Add )`, `[1, 2` offers `Add ]`, `2)` offers `Remove )`, and `[1, 2]]` offers `Remove ]`); mismatched delimiters such as `(2]` are never repaired into invalid input. Unit typos such as `unit(fot)` offer `Replace fot with ft` and `unit(kgg)` offer `Replace kgg with kg`, while a top-level single-`=` equation `x^2 = 4` offers `Use == to solve` and rewrites to `x^2 == 4`. Raw `sage:` suppresses all quick fixes; valid assignments (`x = 4`), symbolic constants (`phi = const`), and explicit `solve(...)` show no fixes.

## Alternatives and assumptions

- Implicit multiplication has the same precedence as `*` and `/` and is left-associative, so `1/2x` means `(1/2)*x` and `a/b c` means `(a/b)*c`.
- `^` binds tighter than unary minus, so `-x^2` means `-(x^2)`, while `(-x)^2` squares the negated value.
- `!` binds tighter than `^`, so `-n!` is `-(n!)`, `2n!` is `2*(n!)`, and `n!^2` is `(n!)^2`.
- Whitespace is ignored for arithmetic, but adjacency rules matter for units: attached unit exponents such as `m2` and `s-1` require no whitespace, while `5 m 2` is not exponent shorthand.
- Identifiers may contain letters, digits after the first character, and underscores; on SageMath, SymPy, and Maxima unbound identifiers become symbolic variables automatically. Qalculate! limits free and bound symbolic names to `x`, `y`, `z`, and `n`; free identifiers that collide with Qalculate! units (including prefixed spellings such as `km`), physical constants, or functions (for example `m`, `s`, `c`, `G`, `alpha`, `eV`, or `sin`) are rejected in lowering with a Qalculate! diagnostic before worker dispatch, while `x`/`y`/`z`/`n` and supported math constants remain available. Other non-colliding names must be assigned first (`a = 5`), and assignments share a global namespace, so assigning `x` shadows bound `x` in later calculus. Unknown identifiers are rejected by Qalculate!'s token guard with a structured `QalculateError` before `qalc` can reinterpret them as units. PARI/GP free symbolic variables are ASCII GP identifiers (letters, digits after the first character, and underscores) that cannot collide with GP keywords, functions, worker helpers, or reserved names; unbound names become symbolic GP variables and assignments (`a = 5`) persist in the persistent `gp -f -q` REPL child behind the Python proxy. `gp_path` persists the **PARI/GP executable** override (blank auto-detects `gp`/`/usr/bin/gp`), `LOCALCAS_GP_PATH` is honored when it is blank, and the proxy normalizes output so no GP `Mat(...)`, `~`, `Mod(...)`, `O(...)`, or `***` syntax leaks reach history. GNU Octave is numeric-only: expressions use ordinary numeric arithmetic, matrices, column vectors, complex values, and assigned names (`a = 5` persists in the `octave-cli` session behind the Python proxy), while symbolic variables and constant declarations are unsupported. `octave_path` persists the **GNU Octave executable** override (blank auto-detects `octave-cli`/`/usr/bin/octave-cli`), `LOCALCAS_OCTAVE_PATH` is honored when it is blank, discovery validates `octave-cli --version` (marker `GNU Octave`, shown as `GNU Octave <version>` such as `GNU Octave 11.3.0`), `LOCALCAS_OCTAVE_VERSION` passes the version label, `LOCALCAS_OCTAVE_TIMEOUT_MS` defaults to `5000` ms, and output is normalized to friendly text/LaTeX without Octave syntax leaks. Julia is numeric/exact-rational/matrix/vector/complex/combinatorics oriented: expressions use ordinary numeric and exact arithmetic (statically exact integer/rational `/` lowers to `//`), matrices with space-separated cell literals (`[1 2; 3 4]`), vectors, complex values, combinatorics, and assigned names (`a = 5` persists in the base-stdlib `julia` session behind the Python proxy), while symbolic variables and constant declarations are unsupported. `julia_path` persists the **Julia executable** override (blank auto-detects `julia`/`/usr/bin/julia`), `LOCALCAS_JULIA_PATH` is honored when it is blank, discovery validates `julia --version` (marker `julia`, shown as `Julia <version>` such as `Julia 1.12.3`), `LOCALCAS_JULIA_VERSION` passes the version label, `LOCALCAS_JULIA_TIMEOUT_MS` defaults to `5000` ms, and output is normalized to friendly text/LaTeX without Julia syntax leaks.
- Names are case-sensitive; `pi` and `π` both denote pi, while `x` and `X` are different variables.
- The input is a single line. Use `sage:` for multiple statements, definitions, inequalities, or general programming on SageMath; SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia reject raw backend code and support subsets documented in CAS backends. On Maxima, basic constants `pi`, `e`, `i`/`I`, and `inf` map to `%pi`, `%e`, `%i`, and `inf`, and named Sage constants such as `golden_ratio` are rejected. On Qalculate!, `pi`, `e`, `i`/`I`, `golden_ratio` (lowered to `golden`), `catalan`, and `inf`/`oo`/`infinity` (lowered to `infinity`) are supported, while other named Sage constants are rejected. On PARI/GP, `pi`/`π` lowers to `Pi`, `e` to `exp(1)`, `i`/`I` to `I`, and `inf`/`oo`/`infinity` to `oo`; named Sage constants are rejected, symbolic transcendental calls (`sin(x)` and similar) are rejected in favor of numeric or constant arguments, and lowering uses GP `=` for assignments and `==` for equality metadata. On GNU Octave, `pi`, `e` (`exp(1)`), `i`/`I` (`1i`), and `inf`/`oo`/`infinity` (`Inf`) are mapped; `[1, 2, 3]` lowers to the column vector `transpose([1, 2, 3])`, `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` lower to `[1, 2; 3, 4]`, named Sage constants are not mapped, binary `log(x, base)`/`ln(x, base)` is rejected because Octave `log` is unary, and `eigenvectors`/`charpoly`/`approx`/`simplify`/`factor`/`expand`/vector calculus calls are rejected as unmapped functions. On Julia, `pi`, `e` (`exp(1)`), `i`/`I` (`im`), and `inf`/`oo`/`infinity` (`Inf`) are mapped; `[1, 2, 3]` lowers to `[1, 2, 3]`, `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` lower to `[1 2; 3 4]`, named Sage constants are not mapped, binary `log(x, base)`/`ln(x, base)` is rejected, and `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly`/`approx`/`simplify`/`factor`/`expand`/vector calculus calls are rejected as unmapped functions.

## Sage equivalents

- `2x + 3` lowers to `2*x + 3`.
- `-x^2` lowers to `-(x**2)` because power binds tighter than unary minus.
- `1/2x` lowers to `1/2*x` with left-associative implicit multiplication.
- `2^3^2` lowers to `2**(3**2)`.
- `5!` lowers to `factorial(5)`.
- Greek `θ` lowers to `theta`, and `π` lowers to `pi`; on Maxima, `π`/`pi` lowers to `%pi`, `e` to `%e`, `i`/`I` to `%i`, and `inf`/`oo`/`infinity` to `inf`; on Qalculate!, `π`/`pi` lowers to `pi`, `e` to `e`, `i`/`I` to `i`, `golden_ratio` to `golden`, and `inf`/`oo`/`infinity` to `infinity`; on PARI/GP, `π`/`pi` lowers to `Pi`, `e` to `exp(1)`, `i`/`I` to `I`, `inf`/`oo`/`infinity` to `oo`, `2x + 3` to `2*x+3`, and `factor(x^2 - 1)` to `factor(x^2-1)` (copied with `Copy PARI/GP`); on GNU Octave, `2x + 3` lowers to `2*x+3`, `[1, 2, 3]` lowers to `transpose([1, 2, 3])`, `det([1,2;3,4])` lowers to `det([1, 2; 3, 4])`, `inverse([1,2;3,4])` lowers to `inv([1, 2; 3, 4])`, `eigenvalues([1,2;3,4])` lowers to `eig([1, 2; 3, 4])`, and `polar(2, pi/3)` lowers to `((2)*exp(1i*(pi/3)))` (copied with `Copy Octave`); on Julia, `2x + 3` lowers to `2*x+3`, `1/3` lowers to `1//3`, `[1, 2, 3]` lowers to `[1, 2, 3]`, `det([1,2;3,4])` lowers to `det([1 2; 3 4])`, `inverse([1,2;3,4])` lowers to `inv([1 2; 3 4])`, `eigenvalues([1,2;3,4])` lowers to `eigvals([1 2; 3 4])`, `polar(2, pi/3)` lowers to `((2)*exp(im*(pi/3)))`, and `5!` lowers to `factorial(big(5))` (copied with `Copy Julia`).

## Pitfalls and diagnostics

- `1/2x` is not `1/(2x)`; parenthesize the denominator explicitly when that is intended.
- `-x^2` is not `(-x)^2`; use parentheses to negate before squaring.
- Prefix or lone `!` and double factorial `n!!` are rejected with positioned diagnostics; double factorial is out of scope (use `(n!)!` or `factorial(n)*factorial(n-1)`).
- Semicolons have context-specific meanings: inside `[...]` they separate matrix rows, while inside `(...)` they form the binomial shortcut `(n; k)`.
- Stray or malformed operators produce positioned parser diagnostics rather than being passed to the worker. Unsupported SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia feature families give positioned diagnostics naming the feature and SageMath in Settings, without calling the worker. Qalculate! rejects `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, matrices, vectors, plots, raw code, systems, symbolic constant declarations, and non-`x`/`y`/`z`/`n` bound variables before dispatch. PARI/GP rejects calculus, solve/equations, `approx`, units, physical constants, plots, vectors, raw code, constant declarations, named Sage constants, symbolic transcendentals, and `rref`/`eigenvectors` before dispatch with PARI/GP diagnostics naming SageMath in Settings; numeric/constant transcendentals and supported algebra/matrices/combinatorics work. The PARI/GP proxy owns a persistent `gp -f -q` REPL child, lists `gp_path`/`PARI/GP executable` overrides, and normalizes results (`factor(12)` → `2^2 * 3`) with no GP syntax leaks. GNU Octave rejects symbolic evaluation, exact rationals, calculus, solve/equations, ODE/PDE, combinatorics, distributions, statistics, transforms, units, physical constants, plots, raw code, advanced helpers, symbolic constant declarations, named Sage constants, `eigenvectors`/`charpoly`, vector calculus commands, binary `log`/`ln`, and unmapped functions before dispatch with GNU Octave diagnostics naming SageMath in Settings; its proxy owns a persistent `octave-cli` child, lists `octave_path`/`GNU Octave executable` overrides (`LOCALCAS_OCTAVE_PATH`/`LOCALCAS_OCTAVE_VERSION`, timeout `LOCALCAS_OCTAVE_TIMEOUT_MS` default `5000` ms), and normalizes numeric/matrix/complex output without Octave syntax leaks. Julia rejects symbolic evaluation, calculus, solve/equations, ODE/PDE, distributions, statistics, transforms, units, physical constants, plots, raw code, advanced helpers, symbolic constant declarations, named Sage constants, `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly`, vector calculus commands, binary `log`/`ln`, and unmapped functions before dispatch with Julia diagnostics naming SageMath in Settings; its proxy owns a persistent base-stdlib `julia` child with no package installs or network access, lists `julia_path`/`Julia executable` overrides (`LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION`, timeout `LOCALCAS_JULIA_TIMEOUT_MS` default `5000` ms), and normalizes numeric/exact-rational/matrix/vector/complex/combinatorics output without Julia syntax leaks.
- A leading `name = expression` is a session assignment, and `name = const` is a symbolic constant declaration (rejected on GNU Octave and Julia, which are numeric-focused); use `==` for a top-level equation or `solve(...)` explicitly. The inline `Use == to solve` quick fix is offered only for a top-level single-`=` equation such as `x^2 = 4` and rewrites it to `x^2 == 4`; valid assignments and constant declarations stay untouched.
- Missing closing parentheses or brackets are reported as positioned parser diagnostics. Inline quick fixes append the matching closer (`Add )` for `(2 + 3`, `Add ]` for `[1, 2`) or remove an unambiguous extra closer (`Remove )` for `2)`, `Remove ]` for `[1, 2]]`); every candidate must compile before it is shown, and invalid spans or mismatched delimiters such as `(2]` offer no fix.

## Examples

Check implicit multiplication and division grouping:

```localcas
1/2x
```

Check power precedence over unary minus:

```localcas
-x^2
```

Multiply parenthesized expressions with juxtaposition:

```localcas
(x+1)(x-1)
```

Evaluate a right-associative power:

```localcas
2^3^2
```

Use a Greek variable in a function call:

```localcas
sin(θ)
```
