# Raw Sage and diagnostics

Raw Sage is the escape hatch for Sage features outside friendly calculator notation. Localcas also provides friendly parser diagnostics, worker errors, and cancellation recovery.

## Canonical syntax

- Start a raw Sage line with `sage:` followed by Sage code, for example `sage: factor(x^2 - 1)`.
- Raw Sage uses Sage's preparser and shares the same session namespace as friendly input and button examples.
- Friendly regular input is parsed and lowered to Sage; raw `sage:` code is sent as written (with only Sage preparsing).
- Friendly parser diagnostics appear inline with source spans; worker errors appear as readable result errors.
- Inline quick-fix buttons appear with the active input diagnostic and hint; error result cards show runtime quick-fix buttons next to **Copy Sage**. Shared click, tooltip, layout, and deterministic local-only behavior is documented in Getting started. Inline examples include unit typos (`unit(fot)` or `5 m to fot` offers `Replace fot with ft`, `unit(kgg)` offers `Replace kgg with kg`, `#spe` offers `Replace with #c` when the catalog is loaded), delimiter repairs (`(2 + 3` offers `Add )`, `[1, 2` offers `Add ]`, `2)` offers `Remove )`, `[1, 2]]` offers `Remove ]`), and the top-level equation operator (`x^2 = 4` offers `Use == to solve` and rewrites to `x^2 == 4`). Error-card examples include `5 m to s` (compatible conversion targets such as `Replace s with m`), `x + y == 3` (`Solve for x` and `Solve for y`), `#sped_of_light` (`Replace with #c` when the SciPy catalog is loaded), and `simplfy(x)` (`Replace simplfy with simplify`).
- Raw `sage:` suppresses all quick fixes, including inline diagnostic and error-card buttons; valid assignments (`x = 4`, `phi = const`), explicit `solve(...)`, compatible conversions such as `5 m to ft`, and unrelated diagnostics show no fixes. Missing SciPy hides `#name` constant fixes.
- Cancellation kills the running worker and restarts it, replaying recorded assignments and successful raw Sage state in order.

## Alternatives and assumptions

- Use friendly notation whenever a construct is supported: arithmetic, calculus, solve, systems, units, vectors, matrices, complex numbers, distributions, stat-mech, plots, ODEs, PDEs, and transforms.
- Raw `sage:` has no friendly LaTeX preview. Results are typeset via Sage's LaTeX when possible, otherwise plain text/stdout is shown.
- Raw statements that produce no value, such as `print(...)` or `rawvar = 2`, show only their stdout rather than a `None` result.
- Raw code can define functions, use multiple statements, create general lists/matrices, inequalities, nonlinear systems, or other Sage features not in friendly notation.
- Friendly input is single-line; raw Sage is the place for multi-statement code, definitions, and general programming.
- Cancellation replay uses a strict namespace so dependencies fail loudly instead of becoming symbolic placeholders. A replay entry that still fails is reported and dropped, affected queued work gets an error outcome, and later calculations continue normally.
- Command/function completion (with signature, description, and example details), the read-only inline help strip for recognized commands/functions/constants/units, and full Help cover friendly constructs; raw `sage:` remains useful for Sage-specific APIs and introspection and suppresses the inline help strip.
- Quick fixes are deterministic and derived only from local parsing, diagnostics, and existing catalogs (unit metadata, Help command/function metadata, and the loaded runtime constants catalog). They are deduplicated, capped at three per rule, compile-checked through the friendly parser, and use no new worker calls, network access, or new dependencies.
- Suggestions are conservative: similarity thresholds skip short queries and unrelated tokens, mismatched delimiters such as `(2]` are never repaired into invalid input, and constant fixes are skipped when the SciPy catalog is unavailable.

## Sage equivalents

- `sage: factor(x^2 - 1)` sends `factor(x^2 - 1)` directly to Sage.
- `sage: 2^10` is preparsed as `2**10` by Sage and evaluates to `1024`.
- Raw code has no friendly lowering; Copy Sage for friendly input shows the compiled lowering, while raw input itself is already Sage code.
- The same Sage namespace holds friendly variables and raw variables; assignments from friendly input are visible to raw `sage:` and vice versa.

## Pitfalls and diagnostics

- Not in friendly notation (use `sage:`): multiple statements, function definitions, general lists/matrices other than vector and matrix literals, inequalities, and nonlinear systems.
- `#` in friendly input is a physical-constant prefix (`#c`), not a comment; raw `sage:` input is untouched and follows Sage's own syntax. Raw `sage:` input never shows the inline help strip.
- Parser diagnostics point to the offending span for malformed operators, equations, primes, suffixes, semicolons, brackets, units, `#name`, and reserved names.
- Quick-fix buttons follow the shared rewrite-and-focus behavior in Getting started: a click rewrites the editor at the exact token or span, places the cursor after the replacement, clears stale popup/history-cursor state, and refreshes preview and diagnostics. Buttons never auto-evaluate, submit, create or change history entries, or change the current session selection; press Enter yourself to evaluate the rewritten input.
- Quick fixes are hidden when no applicable local candidate compiles, for valid assignments and constants, for explicit `solve(...)`, for unrelated diagnostics, for raw `sage:`, and for `#name` constant errors when the SciPy catalog is unavailable.
- Worker errors name the problem in friendly language, for example unsupported integrands, incompatible units, variable mismatches, malformed partition shapes, or unsupported transforms; the worker survives and remains usable.
- Reserved names including `i`/`I` and built-in constants cannot be assigned, declared as constants, or used as bindings; use raw `sage:` or another name such as `j`.
- Errors in one calculation do not kill the worker; a later valid calculation still succeeds.
- Cancellation kills the worker and replays state; replayed failing raw entries are reported and dropped rather than corrupting later calculations.
- Raw `sage:` results have no preview LaTeX but use Sage's `latex()` for output when available; stdout from `print` is captured safely without corrupting protocol frames.

## Examples

Use raw Sage to factor a polynomial:

```localcas
sage: factor(x^2 - 1)
```

Evaluate raw Sage arithmetic with Sage preparsing:

```localcas
sage: 2^10
```

Expand a polynomial with raw Sage:

```localcas
sage: expand((x + 1)^3)
```
