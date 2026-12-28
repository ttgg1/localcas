# Raw Sage and diagnostics

Raw Sage is the escape hatch for Sage features outside friendly calculator notation. It requires the default SageMath backend; the SymPy, Maxima, and Qalculate! backends reject raw backend code with an unsupported diagnostic. Localcas also provides friendly parser diagnostics, worker errors, and cancellation recovery.

## Canonical syntax

- Start a raw Sage line with `sage:` followed by Sage code, for example `sage: factor(x^2 - 1)`. Raw backend code is supported on SageMath; on SymPy, `sage:` input fails with `unsupported by SymPy backend: raw backend code; select SageMath in Settings for raw backend code.`, on Maxima it fails with `unsupported by Maxima backend: raw backend code; select SageMath in Settings for raw backend code.`, and on Qalculate! it fails with `unsupported by Qalculate! backend: raw backend code; select SageMath in Settings for raw backend code.` before any worker call.
- Raw Sage uses Sage's preparser and shares the same session namespace as friendly input and button examples on SageMath.
- Friendly regular input is parsed once and lowered to the active backend's code (Sage calls on SageMath, explicit SymPy calls on SymPy, explicit Maxima expressions on Maxima, explicit Qalculate! expressions on Qalculate!); raw `sage:` code is sent as written (with only Sage preparsing) on SageMath.
- Friendly parser diagnostics appear inline with source spans; worker errors appear as readable result errors.
- Inline quick-fix buttons appear with the active input diagnostic and hint; error result cards show runtime quick-fix buttons next to the entry's backend copy action (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries). Shared click, tooltip, layout, and deterministic local-only behavior is documented in Getting started. Inline examples include unit typos (`unit(fot)` or `5 m to fot` offers `Replace fot with ft`, `unit(kgg)` offers `Replace kgg with kg`, `#spe` offers `Replace with #c` when the catalog is loaded), delimiter repairs (`(2 + 3` offers `Add )`, `[1, 2` offers `Add ]`, `2)` offers `Remove )`, `[1, 2]]` offers `Remove ]`), and the top-level equation operator (`x^2 = 4` offers `Use == to solve` and rewrites to `x^2 == 4`). Error-card examples include `5 m to s` (compatible conversion targets such as `Replace s with m`), `x + y == 3` (`Solve for x` and `Solve for y`), `#sped_of_light` (`Replace with #c` when the active constants catalog is loaded), and `simplfy(x)` (`Replace simplfy with simplify`).
- Raw `sage:` suppresses all quick fixes, including inline diagnostic and error-card buttons; valid assignments (`x = 4`, `phi = const`), explicit `solve(...)`, compatible conversions such as `5 m to ft`, and unrelated diagnostics show no fixes. An unavailable active constants catalog hides `#name` constant fixes.
- Cancellation kills the running active-backend worker and restarts it, replaying recorded assignments and successful raw state in order on SageMath and SymPy (SymPy has no raw state because raw code is unavailable), and replaying recorded assignments in order on Maxima and Qalculate! (both use the same kill-and-replay cancellation and have no raw state; Qalculate! replays ordered silent assignment preludes and allows only `x`/`y`/`z`/`n` plus assigned names and lowered tokens).
- Backend switching is separate from cancellation replay: switching shuts down the old worker, marks pending entries cancelled while preserving completed history and selection, clears stale replay warnings, resets the constants catalog (SageMath and SymPy keep the 12 static Sage mathematical constants while reloading; Qalculate! installs its built-in catalog ready with no Sage or SciPy rows; Maxima shows its friendly unavailable note with no rows), and does not replay old history into the new backend. Each history entry keeps its backend provenance badge and `Copy Sage`/`Copy SymPy`/`Copy Maxima`/`Copy Qalculate` label.

## Alternatives and assumptions

- Use friendly notation whenever a construct is supported: arithmetic, calculus, solve, systems, units, vectors, matrices, complex numbers, distributions, stat-mech, plots, ODEs, PDEs, and transforms. Units and conversions require SageMath or Qalculate!. Distributions, stat-mech, plots, ODEs, PDEs, transforms, and `steps(...)` require the SageMath backend; SymPy supports common symbolic/numeric calculus, solve, matrices, vectors, complex numbers, combinatorics, physical constants, assignments, and replay; Maxima supports symbolic/numeric evaluation, exact rationals, calculus, matrices, solve, complex numbers, combinatorics, basic constants, assignments, and replay; Qalculate! supports symbolic/numeric evaluation, exact rationals, calculus (`int`/`d/dx`, `sum`, `prod`), single-equation solve, complex numbers, combinatorics, units and conversions, a curated built-in physical-constants catalog, assignments, and replay, with free/bound variables limited to `x`, `y`, `z`, and `n`. See the CAS backends topic for the full capability list.
- Unsupported SymPy, Maxima, or Qalculate! constructs fail during lowering with a positioned diagnostic such as `unsupported by SymPy backend: plots; select SageMath in Settings for plots.`, `unsupported by Maxima backend: plots; select SageMath in Settings for plots.`, `unsupported by Qalculate! backend: matrices; select SageMath in Settings for matrices.`, or `unsupported by Maxima backend: ODE solving; select SageMath in Settings for ODE solving.` and never call that worker.
- Raw `sage:` has no friendly LaTeX preview. Results are typeset via Sage's LaTeX when possible, otherwise plain text/stdout is shown.
- Raw statements that produce no value, such as `print(...)` or `rawvar = 2`, show only their stdout rather than a `None` result.
- Raw code can define functions, use multiple statements, create general lists/matrices, inequalities, nonlinear systems, or other Sage features not in friendly notation.
- Friendly input is single-line; raw Sage is the place for multi-statement code, definitions, and general programming.
- Cancellation replay uses a strict namespace so dependencies fail loudly instead of becoming symbolic placeholders. A replay entry that still fails is reported and dropped, affected queued work gets an error outcome, and later calculations continue normally.
- Command/function completion (with signature, description, and example details), the read-only inline help strip for recognized commands/functions/constants/units, and full Help cover friendly constructs; raw `sage:` remains useful for Sage-specific APIs and introspection and suppresses the inline help strip.
- Quick fixes are deterministic and derived only from local parsing, diagnostics, and existing catalogs (unit metadata, Help command/function metadata, and the active loaded constants catalog, SciPy runtime on SageMath/SymPy or the built-in Qalculate! catalog on Qalculate!). They are deduplicated, capped at three per rule, compile-checked through the friendly parser, and use no new worker calls, network access, or new dependencies.
- Suggestions are conservative: similarity thresholds skip short queries and unrelated tokens, mismatched delimiters such as `(2]` are never repaired into invalid input, and constant fixes are skipped when the active constants catalog is unavailable.

## Sage equivalents

- `sage: factor(x^2 - 1)` sends `factor(x^2 - 1)` directly to Sage.
- `sage: 2^10` is preparsed as `2**10` by Sage and evaluates to `1024`.
- Raw code has no friendly lowering; Copy Sage for friendly SageMath input shows the compiled Sage lowering, while raw input itself is already Sage code. SymPy entries use `Copy SymPy` for their explicit SymPy lowering, Maxima entries use `Copy Maxima` for their explicit Maxima lowering, and Qalculate! entries use `Copy Qalculate` for their explicit Qalculate! lowering.
- On SageMath, the same Sage namespace holds friendly variables and raw variables; assignments from friendly input are visible to raw `sage:` and vice versa. On SymPy, Maxima, and Qalculate! there is no raw input escape hatch in the app runtime.

## Pitfalls and diagnostics

- Not in friendly notation (use `sage:`): multiple statements, function definitions, general lists/matrices other than vector and matrix literals, inequalities, and nonlinear systems.
- `#` in friendly input is a physical-constant prefix (`#c`), not a comment; raw `sage:` input is untouched and follows Sage's own syntax. Raw `sage:` input never shows the inline help strip.
- Parser diagnostics point to the offending span for malformed operators, equations, primes, suffixes, semicolons, brackets, units, `#name`, and reserved names.
- Quick-fix buttons follow the shared rewrite-and-focus behavior in Getting started: a click rewrites the editor at the exact token or span, places the cursor after the replacement, clears stale popup/history-cursor state, and refreshes preview and diagnostics. Buttons never auto-evaluate, submit, create or change history entries, or change the current session selection; press Enter yourself to evaluate the rewritten input.
- Quick fixes are hidden when no applicable local candidate compiles, for valid assignments and constants, for explicit `solve(...)`, for unrelated diagnostics, for raw `sage:`, and for `#name` constant errors when the active constants catalog is unavailable.
- Worker errors name the problem in friendly language, for example unsupported integrands, incompatible units, variable mismatches, malformed partition shapes, or unsupported transforms; the worker survives and remains usable.
- Status errors show `<backend> not found — check Settings` for discovery/spawn failures and `<backend> error — check Settings` for other errors, with full details in the status tooltip and Settings. Backend discovery, execution, manifests, and constants loading are offline with no network access. Qalculate! missing-executable errors include `failed to find a Qalculate! interpreter` so the pill shows `Qalculate! not found — check Settings`.
- TOML backend manifests (`src/cas/manifest.rs`, `src/cas/manifests/{sage,sympy,maxima,qalculate}.toml`) are a pure schema/lowering seam, not the default runtime yet; there is no dynamic backend loading UI (#94). Manifest validation rejects control characters in template sources and `./` embedded-script paths, and schema v1 discovery cannot express Maxima's separate executable validation or Qalculate!'s `qalc --version` validation (runtime discovery remains authoritative). The SymPy manifest's `raw_prefix = "sympy:"`, Maxima manifest's `raw_prefix = "maxima:"`, and Qalculate! manifest's `raw_prefix = "qalculate:"` are metadata only; runtime raw code remains disabled on all three. Qalculate!'s lowering rejects raw code, `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, matrices, vectors, plots, systems, constant declarations, and non-`x`/`y`/`z`/`n` bound variables before worker dispatch with Qalculate! diagnostics; Qalculate! uses exact rational output (`fractions exact`) and its built-in constants catalog.
- Reserved names including `i`/`I` and built-in constants cannot be assigned, declared as constants, or used as bindings; use raw `sage:` on SageMath or another name such as `j`.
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
