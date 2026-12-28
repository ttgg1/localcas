# Getting started with localcas

This quick start tour introduces the friendly calculator input, live typeset preview, persistent local CAS session, and the in-app Guide and reference you are reading. Type a calculation, check the preview, and press Enter to evaluate it locally with the active CAS backend. SageMath is the default backend and supports all localcas features; SymPy is an optional second local backend with a documented subset, Maxima is an optional third local backend with a smaller documented subset, and Qalculate! is an optional fourth local backend with a calculator-focused documented subset (see CAS backends).

## Canonical syntax

- Type single-line friendly math and press `Enter` to evaluate; `Esc` dismisses the guided tour first, then an open result-card **Convert to…** picker without clearing editor input or the assist/completion popup, then the assist/completion popup, then clears the input.
- Implicit multiplication is written by juxtaposition: `2x + 3`, `(x + 1)(x - 1)`, and `x sin(x)`.
- Write integrals as `int x^2 dx`, derivatives as `d/dx (x^3 e^x)`, and equations with explicit `solve(...)` or the top-level `==` shorthand.
- Assign a session value with `name = expression`, for example `ans = 5`; use `ans` later in the same session.
- Declare a symbolic constant with `name = const`, such as `phi = const`; it stays symbolic through calculus.
- Use parentheses freely to control operator precedence and implicit multiplication grouping.
- Open the Examples, Formulas & Constants browser from the header **Examples** button, or use the in-app **Guide** tab for offline reference topics.
- Open **Settings** (`Ctrl+,` or the **Settings** button) to choose **CAS backend** (`SageMath (default)`, `SymPy`, `Maxima`, or `Qalculate!`) and optional **Sage Python interpreter**, **SymPy Python interpreter**, **Maxima executable**, or **Qalculate! executable** overrides. Save switches or restarts the active worker; Cancel discards drafts. The header status pill shows `Starting…`, `Restarting…`, `● SageMath <version>`, `● SymPy <version>`, `● Maxima <version>`, or `● Qalculate! <version>` (for example `● Qalculate! 5.13.1`), `<backend> not found — check Settings`, or `<backend> error — check Settings`. Switching preserves completed history and selection, cancels pending entries, clears replay warnings, resets the constants catalog (Qalculate! uses its built-in catalog with no Sage or SciPy rows), and re-lowers the preview; each history entry keeps its backend provenance badge and `Copy Sage`/`Copy SymPy`/`Copy Maxima`/`Copy Qalculate` label, and old history is not replayed into another backend. Backend discovery, execution, and manifests are offline with no network access.
- Press `F1` (or the **Help** button) for the full contextual Help panel. Typing `#` opens the constants picker; `unit(` and `to `/`-> ` open unit pickers; and explicit `Tab` at a unit position such as `9.81 ` opens the full searchable unit picker grouped by category. Ordinary typing never opens a popup by itself.
- Successful value result cards in both layouts show a wrapped **Next steps** row derived from the input AST: unit-free scalar expressions with one free variable offer **Plot**, **Differentiate**, **Integrate**, and **Solve = 0** (for example `x^2 - 1`), quantity expressions with a known dimension offer **Convert to…** with a searchable compatible-unit picker, and matrices with a known unit-free shape offer `det`/`inverse`/`eigenvalues`/`transpose` for square matrices or `transpose` for non-square matrices. Clicking a next step or choosing a conversion unit submits the derived expression as a new pending, selected history entry without touching editor input, diagnostics, assist popups, or focus; **Show steps** and copy actions stay unchanged, and the row is hidden for pending/cancelled/error/plot/raw outcomes and when no valid action exists.
- A quiet read-only inline help strip appears as a single weak line in the input card whenever the cursor is on or immediately adjacent to a recognized command, function, constant, or unit. It shows the canonical token plus signature, concise description, and compile-checked example for commands/functions (`mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])`, `normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)`), token, description, value, and units for constants (`#c — speed of light in vacuum · 299792458 m s^-1`), or description and prefixable/unit marker for units (`m — length (metre) · prefixable unit`). Hovering or clicking the strip never inserts or replaces input, opens a popup, steals focus, or submits; moving the cursor off the token hides it; a prefix such as `meanings` or raw `sage:` shows nothing. The strip truncates with an ellipsis in narrow windows, works in both REPL + help rail and Calculator desk layouts and active light/dark/editor color schemes, and never replaces F1/Help, which still opens the full contextual Help panel.
- Deterministic quick-fix buttons appear inline next to input diagnostics and on error result cards next to the backend copy action (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries). Inline examples: `unit(fot)` and `5 m to fot` offer `Replace fot with ft` (rewriting to `unit(ft)` and `5 m to ft`), `unit(kgg)` offers `Replace kgg with kg` (rewriting to `unit(kg)`), `#spe` offers `Replace with #c` when the active constants catalog is loaded, `(2 + 3` offers `Add )`, `[1, 2` offers `Add ]`, `2)` offers `Remove )`, `[1, 2]]` offers `Remove ]`, and `x^2 = 4` offers `Use == to solve` (rewriting to `x^2 == 4`). Error-card examples: `simplfy(x)` offers `Replace simplfy with simplify`, `5 m to s` offers compatible targets `Replace s with m`, `Replace s with km`, and `Replace s with cm` (target span only), `x + y == 3` offers `Solve for x` and `Solve for y` (rewriting the trimmed input to `solve(x + y == 3, x)` or `solve(x + y == 3, y)`), and `#sped_of_light` offers `Replace with #c` from the active loaded constants catalog only.
- Clicking a quick-fix button rewrites the editor at the exact token or span, refreshes preview and diagnostics, and focuses the editor; it does not auto-evaluate, submit, change history, or change selection. Hover tooltips state the rewrite and that evaluation waits for Enter or submit; buttons are native keyboard-accessible controls, deterministic, deduplicated, capped at three per rule, compile-checked, and use no new worker calls or dependencies, and they wrap in narrow windows and work in Rail and Desk layouts and active light/dark/editor color schemes without changing popup or keyboard `Esc` precedence. Valid assignments (`x = 4`, `phi = const`), explicit `solve(...)`, and raw `sage:` input show no quick fixes (raw `sage:` suppresses all quick fixes); an unavailable active constants catalog suppresses `#name` constant fixes, and mismatched delimiters such as `(2]`, `foo(x)`/`f(x)`, and compatible conversions such as `5 m to ft` show no fix.
- Suggestion rows show signature, description, and example details and rank contextually: commands first at top level, functions in function contexts, units at unit/conversion positions, and constants after `#`.
- Keyboard model: `Enter` always evaluates; `Up`/`Down` move the highlighted suggestion while a popup is open (otherwise they recall history); `Tab` or a mouse click accepts the highlighted suggestion (Tab opens the popup when none is open); typing filters an open list; and `Esc` dismisses the guided tour first, then an open result-card **Convert to…** picker without clearing editor input or the assist/completion popup, then the assist/completion popup, then clears input.
- In-place pickers and completions are non-blocking and work in both REPL + help rail and Calculator desk layouts, active light/dark/editor color schemes, and narrow windows (clamped horizontally to stay reachable). Result-card **Next steps** rows wrap in narrow Rail and Desk cards; the **Convert to…** compatible-unit picker is searchable, grouped by category, filtered to compatible units, anchored to its button, clamped inside the window, and closes on Escape, outside click, toggling, new submission, selection change, or entry invalidation without touching editor input, diagnostics, assist popups, or focus. Derived next-step actions and conversion choices submit through the normal bridge path; worker errors from derived entries appear in the new history entry while the worker survives.

## Alternatives and assumptions

- Localcas accepts calculator-style friendly syntax and lowers it to the active backend's code: Sage source on SageMath, explicit SymPy calls on SymPy, explicit Maxima expressions on Maxima, or explicit Qalculate! expressions on Qalculate!. Raw lines beginning with `sage:` are passed through on SageMath and rejected as unsupported raw backend code on SymPy, Maxima, and Qalculate!. To use SymPy, Maxima, or Qalculate!, set the CAS backend in Settings, where the capability summary lists supported and unavailable features.
- The separate SymPy backend supports common symbolic/numeric calculus, solve, matrices, vectors, complex numbers, combinatorics, physical constants, assignments, and replay, but not units and conversions, plots, raw `sage:`, ODE/PDE, transforms, distributions, statistics, statistical mechanics, or `steps(...)`. The Maxima backend supports symbolic/numeric evaluation, exact rationals, calculus (with explicit-variable `taylor`), matrices, solve, complex numbers, combinatorics, basic `pi`/`e`/`i`/`inf`, assignments, symbolic constants, and replay, but not ODE/PDE, vectors, distributions, statistics, transforms, units and conversions, physical constants or the constants catalog, plots, raw code, `steps(...)`, `nsolve`, or named Sage constants. The Qalculate! backend supports symbolic/numeric evaluation, exact rationals, calculus (`int`/`d/dx`, `sum`, `prod`), single-equation solve, complex numbers, combinatorics, units and conversions (including affine temperatures and gauss), a curated built-in physical constants catalog, assignments, and replay, but not matrices, vectors, plots, raw code, ODE/PDE, distributions, statistics, transforms, statistical mechanics, `steps(...)`, `nsolve`, `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, symbolic constant declarations, or named Sage constants other than `pi`, `e`, `i`/`I`, `golden_ratio`, `catalan`, and `inf`. Qalculate! free and bound variables are limited to `x`, `y`, `z`, and `n` (assign other names first). Unsupported SymPy, Maxima, or Qalculate! input fails before worker dispatch with a diagnostic naming the feature and SageMath in Settings. ODE, PDE, transform, and `steps(...)` features on SageMath run inside the SageMath worker even when that worker uses SymPy libraries internally.
- Variables do not need declarations on SageMath, SymPy, and Maxima: unbound symbols become symbolic variables automatically, while Qalculate! limits unassigned free and bound variables to `x`, `y`, `z`, and `n` (assign other names first) and previously assigned names keep their values.
- The input is single-line math; use the raw `sage:` escape hatch for multi-statement programs or function definitions on SageMath. SymPy, Maxima, and Qalculate! reject raw backend code.
- The live preview is a parse preview, not a numeric answer; press `Enter` to start evaluation in the background worker.
- Clicking a guide or help example loads it into the editor without auto-running; press `Enter` yourself to evaluate.
- The UI stays responsive while the active backend worker runs; a running calculation can be cancelled and the worker replays recorded state.
- Switching backend cancels pending entries, preserves completed history and selection, clears stale replay warnings, clears and reloads the constants catalog (SageMath and SymPy keep the 12 static Sage mathematical constants while loading; Qalculate! installs its built-in Qalculate! catalog ready with no Sage or SciPy rows; Maxima shows an unavailable note with no rows), and does not replay old history into the new backend.
- The guided tour is first-run onboarding; replay it from **Guided tour** in the Help panel or Settings.
- All guide content is embedded offline in the binary: there is no network access and no runtime documentation file lookup.

## Sage equivalents

- `2x + 3` lowers to `2*x + 3`.
- `ans = 5` lowers to `ans = 5` as a persistent worker assignment.
- `phi = const` lowers to `phi = var('phi')` and records a symbolic constant in the friendly namespace.
- `solve(...)`, `int ...`, `d/dx`, `lim`, `sum`, `prod`, `plot`, and other friendly commands lower to Sage calls on SageMath, shown in the Help panel and available through Copy Sage. On SymPy they lower to explicit SymPy calls available through Copy SymPy; on Maxima supported commands lower to explicit Maxima expressions available through Copy Maxima (for example `int 0..1 x^2 dx` becomes `block([x], integrate(x^2, x, 0, 1))`); on Qalculate! supported commands lower to Qalculate! expressions available through Copy Qalculate (for example `int 0..1 x^2 dx` becomes `integrate(x^2, 0, 1, x)` and `golden_ratio` becomes `golden`).
- Raw `sage: factor(x^2 - 1)` is sent to Sage with Sage preparsing and shares the same session namespace on SageMath; SymPy, Maxima, and Qalculate! have no raw input escape hatch in the app runtime and reject raw backend code.
- The architecture and manifest seam are documented in `docs/adr/0001-multiple-cas-backends.md`; TOML manifests are a pure integration seam, not the default runtime yet, and there is no dynamic backend loading UI (#94). Runtime lowering (`SageLowering`, `SymPyLowering`, `MaximaLowering`, `QalculateLowering`) remains authoritative, and Maxima executable and Qalculate! `qalc` discovery are runtime-only in schema v1.

## Pitfalls and diagnostics

- Precedence matters: `^` binds tighter than unary minus, so `-x^2` means `-(x^2)`; implicit multiplication has the same precedence as `*` and `/` and is left-associative, so `1/2x` means `(1/2)*x`.
- A single `=` at top level assigns a value; `==` at top level auto-solves one equation. Use `solve(...)` for explicit control or systems.
- Malformed input produces positioned parser diagnostics and a friendly preview failure without launching the worker; applicable diagnostics show inline quick-fix buttons and runtime failures show error-card quick-fix buttons next to the entry's backend copy action (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries) (see Canonical syntax for rules and labels). Unsupported SymPy, Maxima, or Qalculate! features produce a positioned diagnostic such as `unsupported by SymPy backend: plots; select SageMath in Settings for plots.`, `unsupported by Maxima backend: plots; select SageMath in Settings for plots.`, or `unsupported by Qalculate! backend: plots; select SageMath in Settings for plots.`
- Interpreter discovery is automatic: SageMath probes the Settings override, `sage -python`, `python3`, `python`, and `/usr/bin/python` for `import sage.all` and Sage preparsing; SymPy probes the Settings override, `python3`, `python`, and `/usr/bin/python` for `import sympy`. Maxima validates the Settings `Maxima executable` override (or `LOCALCAS_MAXIMA_PATH`) or `maxima`/`/usr/bin/maxima` with `maxima --version`, then probes `python3`, `python`, and `/usr/bin/python` for a Python 3 proxy. Qalculate! validates the Settings `Qalculate! executable` override (or `LOCALCAS_QALC_PATH`) or `qalc`/`/usr/bin/qalc` with `qalc --version`, then probes `python3`, `python`, and `/usr/bin/python` for a Python 3 proxy that runs one-shot `qalc` invocations with isolated `HOME`/XDG directories and deterministic flags. Full details appear in the status tooltip and Settings.
- Worker errors are displayed as readable messages and the worker survives for the next calculation.
- Built-in constant names, function and command names, reserved `__` worker names, and `i`/`I` cannot be used as assignment targets or symbolic constant names.
- Raw `sage:` input has no friendly LaTeX preview; results use Sage's LaTeX when available and otherwise plain text or stdout.
- F1 toggles the full help panel; ordinary typing never opens a popup by itself — only the explicit `#`, `unit(`, and `to `/`-> ` triggers or explicit `Tab` at a unit position do; `Enter` always evaluates, `Esc` dismisses the guided tour first, then an open result-card **Convert to…** picker without clearing editor input or the assist/completion popup, then the assist/completion popup, then clears the input, and typing while a popup is open filters it. The inline help strip is read-only and not a popup: it follows the recognized token under the cursor, disappears off-token, and does not affect F1/Help or keyboard behavior.
- If a calculation is cancelled, the active backend worker is killed, restarts, and replays prior assignments (and successful raw Sage state on SageMath) in a strict namespace so failed replay entries are reported and do not silently become symbolic placeholders. Maxima and Qalculate! cancellation use the same kill-and-replay behavior; Qalculate! replays ordered assignment preludes and allows only `x`, `y`, `z`, `n` plus assigned names, lowered functions/constants/units, and numbers.
- Qalculate! limitations: no matrices, vectors, plots, raw code, ODE/PDE, distributions, statistics, transforms, statistical mechanics, `steps(...)`, `nsolve`, `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, or symbolic constant declarations; unsupported forms fail before worker dispatch with a Qalculate! diagnostic naming SageMath in Settings. Its curated built-in catalog lists 5 mathematical and 19 physical constants with `Qalculate! built-in catalog` provenance, no Sage or SciPy rows, and composes physical constants with units; unknown constants such as `#Wien` are rejected.
- **Next steps** actions are derived from the input AST only and require each derived expression to compile; they never alter the editor draft, diagnostics, assist popup, or focus. Clicking one appends a new pending selected history entry through the normal bridge path, and any worker error (for example a singular matrix inverse) is shown in that new entry while the worker survives. The **Convert to…** conversion picker reuses the offline compatible-unit rows and never guesses a wrong category for unknown dimensions.

## Examples

Evaluate a simple arithmetic expression with implicit multiplication:

```localcas
2x + 3
```

Assign a session value, then use it in another calculation:

```localcas
ans = 5
```

```localcas
ans^2
```

Evaluate an indefinite integral:

```localcas
int x^2 dx
```

Solve a quadratic equation explicitly:

```localcas
solve(x^2 - 5x + 6 = 0, x)
```

Approximate a built-in constant to a chosen number of digits:

```localcas
approx(pi, 6)
```

Evaluate a scalar expression whose result card offers Plot, Differentiate, Integrate, and Solve = 0 next steps:

```localcas
x^2 - 1
```
