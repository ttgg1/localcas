# Getting started with localcas

This quick start tour introduces the friendly calculator input, live typeset preview, persistent local CAS session, and the in-app Guide and reference you are reading. Type a calculation, check the preview, and press Enter to evaluate it locally with the active CAS backend. SageMath is the default backend and supports all localcas features; SymPy is an optional second local backend with a documented subset, Maxima is an optional third local backend with a smaller documented subset, Qalculate! is an optional fourth local backend with a calculator-focused documented subset, PARI/GP is an optional fifth local backend with an exact-arithmetic and algebraic documented subset, GNU Octave is an optional sixth local backend declared by the built-in manifest engine with a numeric/matrix/vector/complex documented subset, and Julia is an optional seventh local backend declared by the built-in manifest engine with a numeric/exact-rational/matrix/vector/complex/combinatorics documented subset (see CAS backends).

## Canonical syntax

- Type single-line friendly math and press `Enter` to evaluate; `Esc` dismisses the guided tour first, then an open result-card **Convert to…** picker without clearing editor input or the assist/completion popup, then the assist/completion popup, then clears the input (Escape handling is gated to the focused editor or an active popup).
- Implicit multiplication is written by juxtaposition: `2x + 3`, `(x + 1)(x - 1)`, and `x sin(x)`.
- Write integrals as `int x^2 dx`, derivatives as `d/dx (x^3 e^x)`, and equations with explicit `solve(...)` or the top-level `==` shorthand.
- Assign a session value with `name = expression`, for example `ans = 5`; use `ans` later in the same session.
- Repeating an identical pure expression reuses a bounded in-memory result cache as a new history entry without another worker request; assignments, symbolic constant declarations, raw `sage:` input, backend switches, errors, cancellations/restarts, replay warnings, and effective backend override changes clear the cache. The selected backend worker starts early during startup while history and browser state load, and once ready a queued evaluation runs before the automatic constants catalog fetch.
- Declare a symbolic constant with `name = const`, such as `phi = const`; it stays symbolic through calculus.
- Use parentheses freely to control operator precedence and implicit multiplication grouping.
- Open the Examples, Formulas & Constants browser from the header **Examples** button, or use the in-app **Guide** tab for offline reference topics.
- Open **Settings** (`Ctrl+,` or the **Settings** button) to choose **CAS backend** from the **CAS backend dropdown** (`SageMath (default)`, `SymPy`, `Maxima`, `Qalculate!`, `PARI/GP`, `GNU Octave`, `Julia`, or a custom backend loaded from `$XDG_CONFIG_HOME/localcas/manifests`) and optional **Sage Python interpreter**, **SymPy Python interpreter**, **Maxima executable**, **Qalculate! executable**, **PARI/GP executable**, **GNU Octave executable**, **Julia executable**, or custom manifest override fields. The dropdown shows `label — status` options (`Checking…`, `Available`, discovered version, or `Unavailable`), full detail/error tooltips, a selected detail line, and **Refresh**; availability auto-detects at startup, when Settings opens, and on **Refresh**; overrides take precedence; probes are bounded, argv-only, no-shell, offline checks that discard stale results and never spawn workers or launch per keystroke. Unavailable and unknown custom entries remain selectable/persisted with clean errors and readable raw ids; unknown custom ids stay readable in history. The manifest registry loads at startup only: newly added or edited manifests require restart (Refresh re-probes existing entries only). Save switches or restarts the active worker; Cancel discards drafts. The header status pill shows `Starting…`, `Restarting…`, `● SageMath <version>`, `● SymPy <version>`, `● Maxima <version>`, `● Qalculate! <version>`, `● PARI/GP <version>`, `● GNU Octave <version>`, or `● Julia <version>` (for example `● Qalculate! 5.13.1`, `● PARI/GP 2.19.1`, `● GNU Octave 11.3.0`, or `● Julia 1.12.3`), `<backend> not found — check Settings`, or `<backend> error — check Settings`. Error status pills are focusable/clickable (`Role::Button`) with the visible focus stroke and open Settings by click, Enter, or Space with full detail in tooltip and accessibility description; non-error pills remain non-actionable `Role::Status` text. Header settings errors, `Manifest errors (N)` with per-file error details, and replay warnings render wrapped in a notice area below the top row (narrow windows wrap the header actions so buttons stay in-window); replay warnings show `⚠ Warning:` severity, `Session state partially restored`, wrapped warning detail, and a focusable **Dismiss** button (tooltip `Dismiss replay warning`) that clears the warning. Switching preserves completed history and selection, cancels pending entries, clears replay warnings, resets the constants catalog (Qalculate! uses its built-in catalog with no Sage or SciPy rows; Maxima, PARI/GP, GNU Octave, and Julia show unavailable notes with no rows), and re-lowers the preview; each history entry keeps its backend provenance badge and `Copy Sage`/`Copy SymPy`/`Copy Maxima`/`Copy Qalculate`/`Copy PARI/GP`/`Copy Octave`/`Copy Julia` label, and old history is not replayed into another backend. Backend discovery, execution, and manifests are offline with no network access. GNU Octave uses built-in manifest `src/cas/manifests/octave.toml` with embedded proxy `src/cas/worker/octave_worker.py`, override key `octave_path` (env `LOCALCAS_OCTAVE_PATH`/`LOCALCAS_OCTAVE_VERSION`, timeout env `LOCALCAS_OCTAVE_TIMEOUT_MS` default `5000` ms), and discovery `octave-cli --version` showing `GNU Octave 11.3.0`. Julia uses built-in manifest `src/cas/manifests/julia.toml` with embedded base-stdlib proxy `src/cas/worker/julia_worker.py`, override key `julia_path` (env `LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION`, timeout env `LOCALCAS_JULIA_TIMEOUT_MS` default `5000` ms), `lowering = "manifest"`, and discovery `julia --version` showing `Julia 1.12.3`.
- Press `F1` (or the **Help** button) for the full contextual Help panel. It opens compact in both Rail and Desk: entry title, one concise `Category · Backend` meta line, a wrapped summary, primary actions (**Guided tour** plus up to two contextual example buttons), and one native **Details** disclosure collapsed by default. Expand **Details** by click, or focus its header and press Enter/Space (visible focus ring and accessible expanded state), to read full syntax, Sage equivalent, remaining examples, notes, **Browse examples**, **Formula collection**, **Constants catalog**, **Guide & reference**, template chips, and readable backend capability limits; there is no duplicate capability note outside **Details**. **Details** resets collapsed on first open, when the contextual entry changes, and when Help closes and reopens, while expanded state is preserved for the same entry across redraws and Rail/Desk layout switches; F1 entry selection and example/template/Guided tour actions are unchanged. Help wraps in narrow windows and follows active light/dark/editor color schemes; narrow Help opens as a drawer with a Close Help button below 900 px, keeping a 360 px minimum Desk center column, while wide Help stays docked. Typing `#` opens the constants picker; `unit(` and `to `/`-> ` open unit pickers; and `Ctrl+Space` at a unit position such as `9.81 ` opens the full searchable unit picker grouped by category. Ordinary typing never opens a popup by itself.
- Successful value result cards in both layouts show a wrapped **Next steps** row derived from the input AST: unit-free scalar expressions with one free variable offer **Plot**, **Differentiate**, **Integrate**, and **Solve = 0** (for example `x^2 - 1`), quantity expressions with a known dimension offer **Convert to…** with a searchable compatible-unit picker, and matrices with a known unit-free shape offer `det`/`inverse`/`eigenvalues`/`transpose` for square matrices or `transpose` for non-square matrices. Clicking a next step or choosing a conversion unit submits the derived expression as a new pending, selected history entry without touching editor input, diagnostics, or assist popups (editor focus is restored on close); **Show steps** and copy actions stay unchanged, and the row is hidden for pending/cancelled/error/plot/raw outcomes and when no valid action exists. Opening **Convert to…** focuses its search field with a persistent accessible name and description, so typing filters, `Up`/`Down` move and scroll the highlighted row into view, `Enter` accepts it, and selected-row metadata stays visible outside the scrolling list. Desk result cards render value math (including multi-line `steps(...)` output) at normal result text size without a plot-height cap, while Rail history cards keep the height-bounded math preview so fixed-height rows stay bounded.
- Successful scalar result cards also show **Inspect** (and the explicit `inspect(expr)` command entry opens the same view without a pointer) next to the **Next steps** row. Inspect opens a themed non-modal window with an output-first overview, per-form status/caveats for simplified/equivalent forms, a shared interactive `egui_plot` canvas and window with view/series/range controls and shape-coded markers, derivatives/intervals, Taylor series, real/complex roots with approximate brackets/sign changes, real stationary points/extrema classified by derivative order, finite limits/asymptotes (non-convergent limits stay explicit), symmetry/periodicity where supported, polynomial anatomy, notable values, and per-result provenance; **Copy** and parse-validated **Insert** (editor only) actions, **Update range**/**Update series**, and plot open/copy actions are explicit with confirmations in both the main and plot windows, and unsupported sections or Not computed gaps stay visible with actionable notes. Formulas in the Inspect view and its full plot window are typeset through the shared math renderer (unparseable or unrasterizable formulas fall back to monospace) while Copy/Insert actions remain, and the Inspect window and its full plot window use a framed header and styled grouped section cards. Esc or **Close Inspect** closes the view and restores editor focus; the view follows the active color scheme live and wraps in narrow Rail/Desk windows.
- Successful plot result cards also show **Open interactive plot** when structured plot data or a valid cache entry is available (built-in SageMath structured plots; pending/cancelled/error, raw `sage:`, legacy/custom raster-only plots, and missing/corrupt cache entries after restart or when not already loaded in memory never open an empty window). Opening or raising the separate per-entry interactive `egui_plot` plot window (`Plot — <input>`, native OS window with embedded fallback in headless contexts) never submits a worker request or changes history, selection, or editor input. It provides pan (primary drag or plain scroll), zoom (Ctrl/Cmd+wheel or pinch), box zoom (secondary drag), double-click and **Reset view**, **Auto-fit**, **Equal aspect**, **Grid**, hover coordinate/nearest-series readouts, per-series visibility toggles, a read-only plot variable display, and a parameter panel. Discovered free parameters (expression and bounds, excluding the plot variable, reserved constants/functions, and current session variable names) default to `1`, use a `-5..=5` step `0.1` slider that expands for out-of-range finite values, and accept finite numeric text with inline validation that preserves the last valid curve; **Reset <name>** and **Reset all parameters** restore defaults, and shared parameters apply by name across multi-series plots such as `plot([sin(x), cos(x)], x=-5..5)`. Numeric default or explicit x-range bounds are editable lower/upper bound fields with finite, ordered validation and **Reset range**; blank, invalid, reversed, or non-finite input preserves the last valid curve, and symbolic bounds stay read-only with a note to edit the expression. Valid edits (parameters or bounds) debounce about `180 ms`, coalesce to one latest resample (no kill/replay, no new history entries), discard stale responses, show `Pending — updating plot…`, and on backend error hide the failed/stale curve while showing `Plot error: <message>` with **Retry** and **Reset** (**Reset** reschedules only when it changes a parameter value). **Copy summary** copies the current expression with sorted substitutions, **Copy CSV** copies visible finite points with a `series,x,y` header, and **Copy PNG fallback** copies the legacy PNG path; copy actions are clipboard-only. The separate interactive plot window uses a framed header and styled grouped section cards for the range, parameter, series, view, and copy controls while keeping controls focusable and readable in narrow windows. Open windows follow the active color scheme live across window/plot/card surfaces, controls, validation/status text, and hover readouts, while stored history PNGs/exports and **Copy Sage** are unchanged; structured data is cached atomically at `config_dir()/plot_data/<entry_id>.json`, and after restart (or when not already loaded in memory) missing/corrupt files fall back to the legacy PNG card while loaded data stays in memory and a successful resample rewrites the cache. Closing a window ignores late responses and drops pending route state, though a worker finishing after close may leave its temporary resample PNG behind.
- Result-card plot pictures in both layouts also have a bottom-right drag-resize handle with a visible grip, resize cursor, tooltip, and accessible `Resize plot image` label: dragging or focused arrow keys resize while preserving aspect ratio and clamping minimum/maximum and column width in narrow layouts, and **Reset plot size** (or double-click/Enter/Home/Space) restores the default. Resize state is session-local per entry and never changes history, selection, editor input, exports, stored PNGs, or the worker, and the separate interactive window keeps native OS window resizing.
- A quiet read-only inline help strip appears as a single weak line in the input card whenever the cursor is on or immediately adjacent to a recognized command, function, constant, or unit. It shows the canonical token plus signature, concise description, and compile-checked example for commands/functions (`mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])`, `normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)`), token, description, value, and units for constants (`#c — speed of light in vacuum · 299792458 m s^-1`), or description and prefixable/unit marker for units (`m — length (metre) · prefixable unit`). Hovering or clicking the strip never inserts or replaces input, opens a popup, steals focus, or submits; moving the cursor off the token hides it; a prefix such as `meanings` or raw `sage:` shows nothing. The strip truncates with an ellipsis in narrow windows while its full help text remains available through its hover tooltip and accessibility description, stays inert and single-row (at most 24 px), works in both REPL + help rail and Calculator desk layouts and active light/dark/editor color schemes, and never replaces F1/Help, which still opens the full contextual Help panel.
- Deterministic quick-fix buttons appear inline next to input diagnostics and on error result cards next to the backend copy action (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries, **Copy PARI/GP** on PARI/GP entries, **Copy Octave** on GNU Octave entries, **Copy Julia** on Julia entries). Inline examples: `unit(fot)` and `5 m to fot` offer `Replace fot with ft` (rewriting to `unit(ft)` and `5 m to ft`), `unit(kgg)` offers `Replace kgg with kg` (rewriting to `unit(kg)`), `#spe` offers `Replace with #c` when the active constants catalog is loaded, `(2 + 3` offers `Add )`, `[1, 2` offers `Add ]`, `2)` offers `Remove )`, `[1, 2]]` offers `Remove ]`, and `x^2 = 4` offers `Use == to solve` (rewriting to `x^2 == 4`). Error-card examples: `simplfy(x)` offers `Replace simplfy with simplify`, `5 m to s` offers compatible targets `Replace s with m`, `Replace s with km`, and `Replace s with cm` (target span only), `x + y == 3` offers `Solve for x` and `Solve for y` (rewriting the trimmed input to `solve(x + y == 3, x)` or `solve(x + y == 3, y)`), and `#sped_of_light` offers `Replace with #c` from the active loaded constants catalog only.
- Clicking a quick-fix button rewrites the editor at the exact token or span, refreshes preview and diagnostics, and focuses the editor; it does not auto-evaluate, submit, change history, or change selection. Hover tooltips state the rewrite and that evaluation waits for Enter or submit; buttons are native keyboard-accessible controls, deterministic, deduplicated, capped at three per rule, compile-checked, and use no new worker calls or dependencies, and they wrap in narrow windows and work in Rail and Desk layouts and active light/dark/editor color schemes without changing popup or keyboard `Esc` precedence. Valid assignments (`x = 4`, `phi = const`), explicit `solve(...)`, and raw `sage:` input show no quick fixes (raw `sage:` suppresses all quick fixes); an unavailable active constants catalog suppresses `#name` constant fixes, and mismatched delimiters such as `(2]`, `foo(x)`/`f(x)`, and compatible conversions such as `5 m to ft` show no fix.
- Suggestion rows show signature, description, and example details and rank contextually: common supported commands (`int`, `d/dx`, `solve`, `simplify`, `plot`) come first at empty/top-level positions, followed by other commands, functions, session variables, units, and constants; functions come first in function contexts; units come first at unit/conversion positions; session variables and constants come first inside call arguments; functions and mathematical constants come first after operators/operands; and constants come first after `#`.
- Usage-ranked completion scoring is learned only from accepted suggestions (`Tab` while a popup is open or click acceptance, never highlighting or merely opening a popup), stored atomically in `$XDG_CONFIG_HOME/localcas/usage.json` (missing, corrupt, or version-mismatched files load empty), and scored deterministically from bounded frequency plus recency buckets (within one minute, hour, day, week, month, or older). Usage reorders rows only within the same context tier, never across tiers or past capability filtering, and ties keep stable registry/catalog order; suggestion ranking makes no worker or network calls.
- Completion rows are capability-filtered by the active backend's capability table and built-in manifest syntax metadata, so unsupported commands, functions, constants, and units are withheld while unknown/unclassified entries stay visible; learned usage never restores an unsupported row, and dedicated `#` and unit/conversion pickers keep their capability-aware rows with no stale or unsupported entries.
- Accepting compatible command suggestions applies Help template skeletons: `int` inserts `int  dx` with the cursor between the two spaces (typing `x^2` produces `int x^2 dx`), and the duplicate `dx` guard inserts `int ` with the cursor after the space when the suffix already supplies a standalone `dx` token with optional leading whitespace; `d/dx` inserts `d/dx `, `solve` inserts `solve(, x)`, and `plot` inserts `plot(, x=-5..5)`. Acceptance replaces only the active trigger span, preserves post-cursor suffix text, falls back to plain text insertion for rows without a template, and only edits input, cursor, and focus; it never auto-evaluates, submits to the worker, changes history, or uses the network.
- Open **Settings** (`Ctrl+,`) and use the keyboard-accessible **Reset completion usage** button (tooltip `Clear learned completion usage counters and remove usage.json`) to clear learned completion counters, remove `usage.json`, show `Completion usage reset.`, and refresh any open completion popup immediately; editor input, history, selection, and saved settings stay unchanged.
- Keyboard model: `Enter` always evaluates; `Ctrl+Space` opens the ranked assist popup when the editor is focused and no popup is open; while a popup is open, `Tab` or a mouse click accepts the highlighted suggestion, `Shift+Tab` selects the previous row, `Up`/`Down` move the selection, and typing filters the open list; with no popup open, `Tab`/`Shift+Tab` move keyboard focus out of the editor through native controls and `Up`/`Down` recall history; while the guided tour is active, `Alt+Left`/`Alt+Right` go back/next (`Alt+Right` finishes on the last step) and `Alt+T` activates Try it on the demo step without intercepting typing or `Enter`; and `Esc` dismisses the guided tour first (restoring editor focus), then an open result-card **Convert to…** picker without clearing editor input or the assist/completion popup (restoring editor focus), then the assist/completion popup, then clears input, with Escape handling gated to the focused editor or an active popup. The result-card **Convert to…** picker opens with its search field focused (persistent accessible name and description): typing filters, `Up`/`Down` move and scroll the highlighted row into view, `Enter` accepts it, and closing restores editor focus; editor popups also keep the highlighted row scrolled into view with metadata visible outside the scrolling list. Custom Desk history rows and browser Examples/Formulas/Constants/Guide rows are actionable, keyboard-focusable controls that activate with Space/Enter, pointer click, or AccessKit Click; they expose actionable AccessKit roles with full untruncated labels and descriptions, visual child labels under a hidden accessibility subtree, and explicit selected state for selectable rows (Examples rows are load buttons), set text clicks to not select labels, and paint a scheme-aware focus stroke when keyboard-focused.
- Outcome status and truncation: Desk result header and Desk history rows use distinct non-color-only monospace glyphs (`…` Pending, `●` Result, `▲` Plot, `×` Error, `○` Cancelled) with scheme colors, and Desk and Rail expose AccessKit `Role::Status` label/detail (including `Error: <message>`); Desk history row descriptions include `Status: <detail>` and Rail outcome cards expose accessible status/detail only. Long content wraps or truncates deliberately with full tooltip and accessibility text: Desk result header input (one line, backend badge kept visible) and long custom badges, raw Sage previews and code/no-LaTeX fallbacks, Rail history input and raw Sage display, the inert one-row inline help strip, fixed-height Examples rows with `Load →` kept in-row, and one-row compact Rail `Copy Typst failed: <message>` (Desk wraps). Existing tooltip strings stay unchanged, and Rail compact height reservations and Help compact layout stay unchanged. Result, error, and plot card copy actions show a brief inline `Copied …` confirmation exposed as AccessKit `Role::Status`, replacing the previous confirmation, clearing automatically after about 2.5 seconds, and leaving focus, history, and selection unchanged.
- In-place pickers and completions are non-blocking and work in both REPL + help rail and Calculator desk layouts, active light/dark/editor color schemes, and narrow windows (clamped horizontally to stay reachable). Result-card **Next steps** rows wrap in narrow Rail and Desk cards; the **Convert to…** compatible-unit picker is searchable, grouped by category, filtered to compatible units, anchored to its button, clamped inside the window, focuses its search field on open, scrolls keyboard-selected rows into view with metadata outside the scrolling list, and closes on Escape, outside click, toggling, new submission, selection change, or entry invalidation without touching editor input, diagnostics, or assist popups (restoring editor focus on close). Derived next-step actions and conversion choices submit through the normal bridge path; worker errors from derived entries appear in the new history entry while the worker survives.

## Alternatives and assumptions

- Localcas accepts calculator-style friendly syntax and lowers it to the active backend's code: Sage source on SageMath, explicit SymPy calls on SymPy, explicit Maxima expressions on Maxima, explicit Qalculate! expressions on Qalculate!, explicit PARI/GP expressions on PARI/GP, or Octave/Julia expressions on GNU Octave/Julia through the generic manifest engine. Raw lines beginning with `sage:` are passed through on SageMath and rejected as unsupported raw backend code on SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia. To use SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia, set the CAS backend in Settings, where the capability summary lists supported and unavailable features.
- The separate SymPy backend supports common symbolic/numeric calculus, solve, matrices, vectors, complex numbers, combinatorics, physical constants, assignments, and replay, but not units and conversions, plots, raw `sage:`, ODE/PDE, transforms, distributions, statistics, statistical mechanics, or `steps(...)`. The Maxima backend supports symbolic/numeric evaluation, exact rationals, calculus (with explicit-variable `taylor`), matrices, solve, complex numbers, combinatorics, basic `pi`/`e`/`i`/`inf`, assignments, symbolic constants, and replay, but not ODE/PDE, vectors, distributions, statistics, transforms, units and conversions, physical constants or the constants catalog, plots, raw code, `steps(...)`, `nsolve`, or named Sage constants. The Qalculate! backend supports symbolic/numeric evaluation, exact rationals, calculus (`int`/`d/dx`, `sum`, `prod`), single-equation solve, complex numbers, combinatorics, units and conversions (including affine temperatures and gauss), a curated built-in physical constants catalog, assignments, and replay, but not matrices, vectors, plots, raw code, ODE/PDE, distributions, statistics, transforms, statistical mechanics, `steps(...)`, `nsolve`, `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, symbolic constant declarations, or named Sage constants other than `pi`, `e`, `i`/`I`, `golden_ratio`, `catalan`, and `inf`. Qalculate! free and bound variables are limited to `x`, `y`, `z`, and `n` (assign other names first). The PARI/GP backend supports symbolic polynomial/rational algebra, exact rationals, factor and number theory, numeric evaluation, matrices (`det`/`inverse`/`eigenvalues`/`transpose`/`rank`/`trace`/`charpoly`), complex numbers, combinatorics, basic `pi`/`e`/`i`/`inf`, assignments, and replay, but not calculus, solving equations, ODE/PDE, vectors, distributions, statistics, transforms, units and conversions, physical constants or the constants catalog, plots, raw code, advanced helpers, symbolic constant declarations, named Sage constants, symbolic transcendental calls, or `rref`/`eigenvectors`. The GNU Octave backend supports numeric evaluation, matrices (`det`/`transpose`/`inverse`/`rank`/`trace`/`rref`/`eigenvalues`), column vectors with `dot(u, v)`/`cross`/`norm`, complex numbers and phasors, assignments, and replay, but not symbolic evaluation, exact rationals, calculus, solving equations, ODE/PDE, combinatorics, distributions, statistics, transforms, units and conversions, physical constants or the constants catalog, plots, raw code, advanced helpers, symbolic constant declarations, named Sage constants, `eigenvectors`/`charpoly`, or vector calculus commands; binary `log`/`ln` is rejected as unary. The Julia backend supports numeric evaluation, exact rationals (statically exact integer/rational division lowers to `//`), matrices (space-separated Julia cell literals), vectors, complex numbers and phasors, combinatorics (`factorial(big(...))`/`binomial(big(...), ...)`), assignments, and replay, but not symbolic evaluation, calculus, solving equations, ODE/PDE, distributions, statistics, transforms, units and conversions, physical constants or the constants catalog, plots, raw code (`julia:` prefix reserved but rejected), advanced helpers, symbolic constant declarations, named Sage constants, or `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly`; unsupported Julia input fails before worker dispatch with a Julia diagnostic naming SageMath in Settings. Unsupported SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia input fails before worker dispatch with a diagnostic naming the feature and SageMath in Settings. ODE, PDE, transform, and `steps(...)` features on SageMath run inside the SageMath worker even when that worker uses SymPy libraries internally.
- Variables do not need declarations on SageMath, SymPy, Maxima, and PARI/GP: unbound symbols become symbolic variables automatically (PARI/GP free identifiers must be ASCII GP identifiers that do not collide with GP keywords, functions, or helpers), while Qalculate! limits unassigned free and bound variables to `x`, `y`, `z`, and `n` (assign other names first) and previously assigned names keep their values. GNU Octave is numeric-only and evaluates Octave expressions over assigned names, basic constants, matrices, vectors, and complex numbers; Julia is numeric/exact-rational-only and evaluates Julia expressions over assigned names, basic constants, matrices, vectors, complex numbers, and combinatorics; unknown names produce worker errors rather than symbolic values.
- The input is single-line math; use the raw `sage:` escape hatch for multi-statement programs or function definitions on SageMath. SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia reject raw backend code (GNU Octave reserves the `octave:` prefix and Julia reserves the `julia:` prefix, but both reject raw input).
- The live preview is a parse preview, not a numeric answer; press `Enter` to start evaluation in the background worker.
- Clicking a guide or help example loads it into the editor without auto-running; press `Enter` yourself to evaluate.
- The UI stays responsive while the active backend worker runs; a running calculation can be cancelled and the worker replays recorded state.
- Switching backend cancels pending entries, preserves completed history and selection, clears stale replay warnings, clears and reloads the constants catalog (SageMath and SymPy keep the 12 static Sage mathematical constants while loading; Qalculate! installs its built-in Qalculate! catalog ready with no Sage or SciPy rows; Maxima, PARI/GP, GNU Octave, and Julia show unavailable notes with no rows), and does not replay old history into the new backend.
- **Inspect** is an explicit view, not per-keystroke analysis: `inspect(expr)` or the result-card **Inspect** button submits one explicit analysis request through the existing parser/lowering/worker/session path with pending/cancel/retry/stale-response handling, no history entry, and no editor/selection mutation; completed results are cached in bounded in-memory storage keyed by backend/session state/expression/range/series controls and cleared on session or backend changes. SageMath offers the richest analysis, SymPy the symbolic subset (plot unsupported with a SageMath note; numeric approximations/integrals labelled numeric), and Maxima, Qalculate!, PARI/GP, GNU Octave, Julia, and custom backends show the overview plus explicit unsupported notes and no numeric provenance. Forms show per-form ok/unsupported/error status and domain caveats; stationary points include only real roots and classify flat extrema by the first nonzero derivative; only finite limits become asymptotes; root brackets are approximate numeric brackets with sampled sign changes; provenance is per result and extended analyses that are not implemented are listed explicitly as Not computed gaps; unavailable forms/sections are never guessed or stale.
- The guided tour is first-run onboarding; replay it from **Guided tour** in the Help panel or Settings. Its callout is an accessible region with a status-role step/progress label (`Step <n> of 8: <title>`) and visible-focus native buttons; `Alt+Left`/`Alt+Right` move back/forward (`Alt+Right` finishes on the last step), `Alt+T` activates Try it on the demo step, and `Esc` skips, while ordinary typing and `Enter` still reach the editor. Navigating, finishing, skipping, or pressing `Esc` restores editor focus. The plots step points out that successful plot cards offer **Open interactive plot** for the separate window with navigation, parameters, visibility, and copy actions.
- Interactive plot windows are window-local display state: parameter edits, view changes, visibility toggles, and resamples never mutate history, editor input, selection, or stored PNG/export snapshots; resamples never create history entries and do not use worker kill/replay cancellation. Parameter overrides evaluate in an isolated worker scope so session assignments are unchanged and no session variable is created by an override. Successful resample data updates the cache, but window parameter/view state is not persisted, so reopening a historical plot uses default parameter widgets with the cached curve. Switching backends cancels pending resamples and cleans temporary PNGs; among built-in backends structured plot data is emitted only by the SageMath worker and built-in non-Sage backends reject plot input (`plots = false`), while custom JSON-lines workers with `plots = true` may optionally emit `plot_data` (otherwise they fall back to legacy PNG result cards).
- All guide content is embedded offline in the binary: there is no network access and no runtime documentation file lookup.

## Sage equivalents

- `2x + 3` lowers to `2*x + 3`.
- `ans = 5` lowers to `ans = 5` as a persistent worker assignment.
- `phi = const` lowers to `phi = var('phi')` and records a symbolic constant in the friendly namespace.
- `solve(...)`, `int ...`, `d/dx`, `lim`, `sum`, `prod`, `plot`, and other friendly commands lower to Sage calls on SageMath, shown in the Help panel and available through Copy Sage. On SymPy they lower to explicit SymPy calls available through Copy SymPy; on Maxima supported commands lower to explicit Maxima expressions available through Copy Maxima (for example `int 0..1 x^2 dx` becomes `block([x], integrate(x^2, x, 0, 1))`); on Qalculate! supported commands lower to Qalculate! expressions available through Copy Qalculate (for example `int 0..1 x^2 dx` becomes `integrate(x^2, 0, 1, x)` and `golden_ratio` becomes `golden`); on PARI/GP supported commands lower to explicit GP expressions available through Copy PARI/GP (for example `factor(x^2 - 1)` becomes `factor(x^2-1)` and `det([1,2;3,4])` becomes `matdet([1, 2; 3, 4])`); on GNU Octave supported numeric/matrix/vector/complex input lowers through the generic manifest engine and is available through Copy Octave (for example `2x + 3` becomes `2*x+3`, `[1, 2, 3]` becomes `transpose([1, 2, 3])`, `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` become `[1, 2; 3, 4]`, `det([1,2;3,4])` becomes `det([1, 2; 3, 4])`, and `polar(2, pi/3)` becomes `((2)*exp(1i*(pi/3)))`); on Julia supported numeric/exact/matrix/vector/complex/combinatorics input lowers through the generic manifest engine and is available through Copy Julia (for example `2x + 3` becomes `2*x+3`, `1/3` becomes `1//3`, `[1, 2, 3]` becomes `[1, 2, 3]`, `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` become `[1 2; 3 4]`, `det([1,2;3,4])` becomes `det([1 2; 3 4])`, `polar(2, pi/3)` becomes `((2)*exp(im*(pi/3)))`, and `factorial(5)`/`5!` becomes `factorial(big(5))`).
- Raw `sage: factor(x^2 - 1)` is sent to Sage with Sage preparsing and shares the same session namespace on SageMath; SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia have no raw input escape hatch in the app runtime and reject raw backend code.
- The architecture and manifest runtime are documented in `docs/adr/0001-multiple-cas-backends.md` and the CAS backends guide. TOML manifests (`schema_version = 2`) drive built-ins (including the GNU Octave manifest `src/cas/manifests/octave.toml` with embedded proxy `src/cas/worker/octave_worker.py` and the Julia manifest `src/cas/manifests/julia.toml` with embedded proxy `src/cas/worker/julia_worker.py`) and user backends from `$XDG_CONFIG_HOME/localcas/manifests`; the registry loads at startup (new or edited manifests require restart; Refresh re-probes existing loaded entries only and does not reload manifests). Custom backends and the built-in GNU Octave and Julia manifests use the generic `manifest` lowering engine with JSON-lines external/embedded/command adapter scripts or declarative `oneshot_cli` workers (argv-only one process per evaluation, optional framing/prelude/timeout/output rules; stateless), while the five core built-ins use the transitional `builtin_adapter` lowering escape hatch. Schema v2 `[discovery.target]` metadata declares Maxima/Qalculate!/PARI/GP/GNU Octave executable validation (`octave-cli --version` marker `GNU Octave`, override `octave_path`, env `LOCALCAS_OCTAVE_PATH`/`LOCALCAS_OCTAVE_VERSION`) and Julia executable validation (`julia --version` marker `julia`, override `julia_path`, env `LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION`) and is allowed in direct mode with optional version regex/probe timeout/startup error templates; `[catalog] kind = "external"` loads bounded JSON/TOML constants metadata confined to the manifest directory purely at file load. Strict validation rejects unknown keys, control characters, unsafe paths/commands, and dishonest one-shot capability settings with per-file errors. Loading never executes scripts, and only trusted user manifests should be installed because selecting one can run its declared local script/command.

## Pitfalls and diagnostics

- Precedence matters: `^` binds tighter than unary minus, so `-x^2` means `-(x^2)`; implicit multiplication has the same precedence as `*` and `/` and is left-associative, so `1/2x` means `(1/2)*x`.
- A single `=` at top level assigns a value; `==` at top level auto-solves one equation. Use `solve(...)` for explicit control or systems.
- Malformed input produces positioned parser diagnostics and a friendly preview failure without launching the worker; applicable diagnostics show inline quick-fix buttons and runtime failures show error-card quick-fix buttons next to the entry's backend copy action (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries, **Copy PARI/GP** on PARI/GP entries, **Copy Octave** on GNU Octave entries, **Copy Julia** on Julia entries) (see Canonical syntax for rules and labels). Unsupported SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia features produce a positioned diagnostic such as `unsupported by SymPy backend: plots; select SageMath in Settings for plots.`, `unsupported by Maxima backend: plots; select SageMath in Settings for plots.`, `unsupported by Qalculate! backend: plots; select SageMath in Settings for plots.`, `unsupported by PARI/GP backend: plots; select SageMath in Settings for plots.`, or `unsupported by GNU Octave backend: plots; select SageMath in Settings for plots.`, or `unsupported by Julia backend: plots; select SageMath in Settings for plots.`
- Interpreter discovery is automatic, bounded, argv-only, no-shell, and offline: it runs at startup, when Settings opens, and on **Refresh**, never spawns a worker or mutates history/selection, discards stale results, and probes on the latest override at the next Settings open/Refresh instead of per keystroke. Settings overrides take precedence over environment fallbacks and default candidates. SageMath probes the Settings override, `sage -python`, `python3`, `python`, and `/usr/bin/python` for `import sage.all` and Sage preparsing; SymPy probes the Settings override, `python3`, `python`, and `/usr/bin/python` for `import sympy`. Maxima validates the Settings `Maxima executable` override (or `LOCALCAS_MAXIMA_PATH`) or `maxima`/`/usr/bin/maxima` with `maxima --version`, then probes `python3`, `python`, and `/usr/bin/python` for a Python 3 proxy. Qalculate! validates the Settings `Qalculate! executable` override (or `LOCALCAS_QALC_PATH`) or `qalc`/`/usr/bin/qalc` with `qalc --version`, then probes `python3`, `python`, and `/usr/bin/python` for a Python 3 proxy that runs one-shot `qalc` invocations with isolated `HOME`/XDG directories and deterministic flags. PARI/GP validates the Settings `PARI/GP executable` override (or `LOCALCAS_GP_PATH`) or `gp`/`/usr/bin/gp` with `gp --version`, then probes `python3`, `python`, and `/usr/bin/python` for a Python 3 proxy that owns a persistent `gp -f -q` REPL child in a temporary `HOME` (`LC_ALL=C`) and enforces `LOCALCAS_GP_TIMEOUT_MS` (default `5000` ms). GNU Octave validates the Settings `GNU Octave executable` override (`octave_path`, or `LOCALCAS_OCTAVE_PATH`) or `octave-cli`/`/usr/bin/octave-cli` with `octave-cli --version` (marker `GNU Octave`, shown as `GNU Octave <version>` such as `GNU Octave 11.3.0`), then probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy that owns a persistent `octave-cli --quiet --no-init-all --no-history --no-line-editing` child process, passes `LOCALCAS_OCTAVE_VERSION`, and enforces `LOCALCAS_OCTAVE_TIMEOUT_MS` (default `5000` ms); missing discovery includes `failed to find a GNU Octave interpreter` and reports `GNU Octave not found — check Settings` (spawn failures report `GNU Octave error — check Settings`). Julia validates the Settings `Julia executable` override (`julia_path`, or `LOCALCAS_JULIA_PATH`) or `julia`/`/usr/bin/julia` with `julia --version` (marker `julia`, shown as `Julia <version>` such as `Julia 1.12.3`), then probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy that owns a persistent `julia --startup-file=no --history-file=no --quiet --color=no` child process using base Julia stdlib only, passes `LOCALCAS_JULIA_VERSION`, and enforces `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000` ms); missing discovery includes `failed to find a Julia interpreter` and reports `Julia not found — check Settings` (spawn failures report `Julia error — check Settings`). Full details appear in the status tooltip, the **CAS backend dropdown** detail line, and Settings.
- Worker errors are displayed as readable messages and the worker survives for the next calculation.
- Built-in constant names, function and command names, reserved `__` worker names, and `i`/`I` cannot be used as assignment targets or symbolic constant names.
- Raw `sage:` input has no friendly LaTeX preview; results use Sage's LaTeX when available and otherwise plain text or stdout.
- F1 toggles the compact full help panel (with **Details** resetting collapsed on close/reopen; below 900 px an explicit open uses a non-modal overlay drawer with a focusable Close Help control); inside Help, Tab reaches the **Details** header and Enter/Space toggles it. Ordinary typing never opens a popup by itself — only the explicit `#`, `unit(`, and `to `/`-> ` triggers or `Ctrl+Space` at a unit position do; while a popup is open `Tab`/click accept and `Shift+Tab` selects the previous row, while with no popup open `Tab`/`Shift+Tab` move keyboard focus out of the editor; `Enter` always evaluates, `Esc` dismisses the guided tour first, then an open result-card **Convert to…** picker without clearing editor input or the assist/completion popup, then the assist/completion popup, then clears the input (Escape is gated to the focused editor or an active popup), and typing while a popup is open filters it. The inline help strip is read-only and not a popup: it follows the recognized token under the cursor, disappears off-token, and does not affect F1/Help or keyboard behavior.
- If a calculation is cancelled, the active backend worker is killed, restarts, and replays prior assignments (and successful raw Sage state on SageMath) in a strict namespace so failed replay entries are reported and do not silently become symbolic placeholders. Maxima and Qalculate! cancellation use the same kill-and-replay behavior; Qalculate! replays ordered assignment preludes and allows only `x`, `y`, `z`, `n` plus assigned names, lowered functions/constants/units, and numbers. PARI/GP cancellation and timeout kill and restart `gp` through the persistent proxy and replay successful assignments in order. GNU Octave cancellation, timeout (`LOCALCAS_OCTAVE_TIMEOUT_MS`, default `5000` ms), or unexpected `octave-cli` exit kills and restarts the process group and replays successful assignments in order with no Octave syntax leaks. Julia cancellation, timeout (`LOCALCAS_JULIA_TIMEOUT_MS`, default `5000` ms), or unexpected `julia` exit kills and restarts the process group, starts a fresh base-stdlib Julia process, and replays successful assignments in order with no Julia syntax leaks.
- Qalculate! limitations: no matrices, vectors, plots, raw code, ODE/PDE, distributions, statistics, transforms, statistical mechanics, `steps(...)`, `nsolve`, `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, or symbolic constant declarations; unsupported forms fail before worker dispatch with a Qalculate! diagnostic naming SageMath in Settings. Its curated built-in catalog lists 5 mathematical and 19 physical constants with `Qalculate! built-in catalog` provenance, no Sage or SciPy rows, and composes physical constants with units; unknown constants such as `#Wien` are rejected.
- PARI/GP limitations: supports symbolic polynomial/rational algebra, exact rationals, factor and number theory, numeric evaluation, matrices (except `rref`/`eigenvectors`), complex numbers, combinatorics, basic `pi`/`e`/`i`/`inf`, assignments, and replay; rejects calculus, solving equations, ODE/PDE, vectors, distributions, statistics, transforms, units and conversions, physical constants or the constants catalog, plots, raw code, advanced helpers, symbolic constant declarations, named Sage constants, symbolic transcendentals (use numeric or constant arguments), and `rref`/`eigenvectors` with PARI/GP diagnostics naming SageMath in Settings. `#name` constants are unavailable (catalog shows an unavailable note with no rows). Output is normalized without GP syntax leaks (for example `factor(12)` → `2^2 * 3`). `gp_path` (or `PARI/GP executable`/`LOCALCAS_GP_PATH`) overrides the executable; `LOCALCAS_GP_TIMEOUT_MS` defaults to `5000` ms.
- GNU Octave limitations: supports numeric evaluation, matrices (`det`/`transpose`/`inverse`/`rank`/`trace`/`rref`/`eigenvalues`), column vectors with `dot(u, v)`/`cross`/`norm`, complex numbers and phasors, assignments, and replay; rejects symbolic evaluation (`phi = const`), exact rationals, calculus, solving equations, ODE/PDE, combinatorics, distributions, statistics, transforms, units and conversions, physical constants or the constants catalog (`#name`), plots, raw code (`octave:` prefix reserved but rejected), advanced helpers, named Sage constants, `eigenvectors`/`charpoly`, and vector calculus commands with GNU Octave diagnostics naming SageMath in Settings. `octave_path` (or `GNU Octave executable`/`LOCALCAS_OCTAVE_PATH`) overrides `octave-cli`; `LOCALCAS_OCTAVE_VERSION` passes `GNU Octave 11.3.0`-style versions; `LOCALCAS_OCTAVE_TIMEOUT_MS` defaults to `5000` ms; manifest `src/cas/manifests/octave.toml` and embedded proxy `src/cas/worker/octave_worker.py` run through the generic manifest engine, and Constants shows `Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.` with no stale rows. Matrix next steps remain while all scalar next steps and **Convert to…** are hidden.
- Julia limitations: supports numeric evaluation, exact rationals, matrices (space-separated cell literals; `det`/`transpose`/`inverse`/`rank`/`trace`/`eigenvalues`), vectors with `dot`/`cross`/`norm`, complex numbers and phasors, combinatorics (`factorial(5)`/`5!` and `binom`/`choose`), assignments, and replay; rejects symbolic evaluation (`phi = const`), calculus, solving equations, ODE/PDE, distributions, statistics, transforms, units and conversions, physical constants or the constants catalog (`#name`), plots, raw code (`julia:` prefix reserved but rejected), advanced helpers, named Sage constants, `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly`, and vector calculus commands with Julia diagnostics naming SageMath in Settings. `julia_path` (or `Julia executable`/`LOCALCAS_JULIA_PATH`) overrides `julia`; `LOCALCAS_JULIA_VERSION` passes `Julia 1.12.3`-style versions; `LOCALCAS_JULIA_TIMEOUT_MS` defaults to `5000` ms; manifest `src/cas/manifests/julia.toml` and embedded base-stdlib proxy `src/cas/worker/julia_worker.py` run through the generic manifest engine, and Constants shows `Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.` with no stale rows. Matrix next steps remain while all scalar next steps and **Convert to…** are hidden.
- **Next steps** actions are derived from the input AST only and require each derived expression to compile; they never alter the editor draft, diagnostics, assist popup, or focus. Clicking one appends a new pending selected history entry through the normal bridge path, and any worker error (for example a singular matrix inverse) is shown in that new entry while the worker survives. The **Convert to…** conversion picker reuses the offline compatible-unit rows, keeps keyboard-selected rows scrolled into view with metadata outside the scrolling list, focuses its search field on open, and never guesses a wrong category for unknown dimensions.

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

## Features

- **Friendly math input with live preview**: integrals, derivatives, limits,
  Taylor series, numerical methods, ODEs and first-order PDEs, Laplace/Fourier
  transforms, top-level `==` equation auto-solve shorthand, sums/products,
  solve, algebra, combinatorics and factorials,
  probability distributions, statistics and statistical mechanics, units and
  conversions, vectors and vector calculus, matrices and linear systems,
  complex numbers and phasors, plots, assignments, symbolic constants,
  and a raw `sage:` escape hatch.
- **Local CAS engines (SageMath default, optional SymPy, optional Maxima, optional Qalculate!, optional PARI/GP, optional GNU Octave, optional Julia)**:
  SageMath is the default backend and supports every localcas feature; SymPy
  is a second local backend with a documented capability subset (common
  symbolic/numeric calculus, solve, matrices, vectors, complex numbers,
  combinatorics, physical constants, and replay); Maxima is a third local
  backend with a smaller documented subset (symbolic/numeric evaluation, exact
  rationals, calculus, matrices, solve, complex numbers, combinatorics,
  session assignments, and replay); Qalculate! is a fourth local backend with a
  calculator-focused subset (symbolic/numeric evaluation, exact rationals,
  calculus, single-equation solve, complex numbers, combinatorics, units and
  conversions, a curated built-in physical-constants catalog, session
  assignments, and replay); PARI/GP is a fifth local backend with an
  exact-arithmetic and algebraic subset (symbolic polynomial/rational
  evaluation, numeric evaluation, exact rationals, factor and number theory,
  matrices, complex numbers, combinatorics, assignments, and replay); GNU
  Octave is a sixth local backend declared by the built-in manifest engine with
  a numeric/matrix/vector/complex subset (numeric evaluation, matrices, column
  vectors, complex numbers, assignments, and replay) and rejects unavailable
  families before worker dispatch; Julia is a seventh local backend declared
  by the built-in manifest engine with a numeric/exact-rational/matrix/vector/
  complex/combinatorics subset (numeric evaluation, exact rationals, matrices,
  vectors, complex numbers, combinatorics, assignments, and replay) and rejects
  unavailable families before worker dispatch. Julia uses only base Julia
  stdlib with no package installs and no network access.
  Local backends can also be defined by TOML manifests (`schema_version = 2`)
  in `$XDG_CONFIG_HOME/localcas/manifests` plus an optional JSON-lines adapter
  script or command; registry loading, Settings selection, lowering,
  capabilities, catalogs, provenance, and runtime launch all read the loaded
  manifest.
  Calculations run in the active backend's
  installed local process in a persistent session, with cancellation and
  worker recovery that replay prior assignments. Selecting a backend or editing
  an interpreter, Maxima executable, Qalculate! executable, PARI/GP executable,
  GNU Octave executable, or Julia executable override happens in Settings through the **CAS backend dropdown**,
  which auto-detects availability and discovered versions for loaded backend
  manifests. localcas
  itself uses no network connection at runtime (optional export tools such as
  Typst may consult their own package caches if you supply a custom template
  that imports packages). See [CAS backends](backends.md).
- **Typeset results and contextual help**: RaTeX-rendered LaTeX previews and
  results, diagnostics, a compact cursor-aware help panel (entry title,
  concise `Category · Backend` meta line, wrapped summary, **Guided tour**,
  and up to two contextual example buttons) with one native **Details**
  disclosure collapsed by default for full syntax, Sage equivalent, remaining examples,
  notes, collections, template chips, and readable backend capability limits,
  a guided first-run tour, backend provenance badges, and shared result-card
  actions (**Show steps** and a wrapped **Next steps** row with derived actions
  and a compatible-unit **Convert to…** picker).
- **Accessible rows, outcome status, and deliberate truncation**: Desk history
  rows and browser Examples/Formulas/Constants/Guide rows expose actionable
  AccessKit roles with full untruncated labels and descriptions, explicit
  selected state for selectable rows, visual child labels under a hidden
  accessibility subtree, Space/Enter, pointer, and AccessKit Click activation,
  text-click non-selection, and the shared scheme-aware focus stroke. Desk
  result header and Desk history rows use distinct non-color-only monospace
  glyphs (`…` Pending, `●` Result, `▲` Plot, `×` Error, `○` Cancelled) with
  scheme colors, and Desk and Rail expose AccessKit `Role::Status`
  status/detail (`Error: <message>`). Long content wraps or truncates deliberately
  with full tooltip and accessibility text: Desk result header input and
  custom badge, raw Sage previews, Rail history input/raw display, the inert
  one-row inline help strip, fixed-height Examples rows with `Load →` kept
  in-row, and one-row compact Rail `Copy Typst failed: <message>` (Desk
  wraps). Header settings/manifest/replay notices wrap in a notice area below
  the top row, replay warnings show `⚠ Warning:` severity and a focusable
  `Dismiss` button, and error status pills are focusable/clickable and open
  Settings with full detail in tooltip/accessibility description.
- **In-place assist and pickers**: a quiet read-only inline help strip shows
  the recognized command, function, constant, or unit under the cursor (for
  example `mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])`,
  `#c — speed of light in vacuum · 299792458 m s^-1`, or
  `m — length (metre) · prefixable unit`) without inserting text or stealing
  focus; deterministic quick-fix buttons appear inline with input
  diagnostics and on error result cards, rewriting the editor without
  evaluating or submitting; typing `#` opens a searchable constants picker;
  `unit(` and `to `/`-> ` open unit/conversion pickers with
  dimension-compatible filtering for conversions, and `Ctrl+Space` opens the
  ranked assist popup (`Ctrl+Space` at a unit position such as `9.81 ` opens
  the full searchable unit picker). While a popup is open, `Tab` or a mouse
  click accepts the highlighted suggestion and `Shift+Tab` selects the
  previous row; with no popup open, `Tab`/`Shift+Tab` move keyboard focus out
  of the editor through native controls. Enriched completions show signature,
  description, and example details with contextual ranking, local
  accepted-usage frequency/recency ranking (within the same context tier),
  capability filtering, and insertion skeletons such as `int` -> `int  dx`
  (cursor before `dx`); F1 or Help still opens the full contextual Help
  panel.
- **Interactive plot windows with parameters (SageMath)**: successful plot
  result cards with structured plot data show **Open interactive plot** to open
  or raise a separate per-entry `egui_plot` window (native OS window with an
  embedded fallback in headless contexts) without touching history, selection,
  editor input, or stored PNG/export snapshots. Windows offer pan (primary drag
  or plain scroll), zoom (Ctrl/Cmd+wheel or pinch), box zoom (secondary drag),
  double-click/**Reset view**, **Auto-fit**, **Equal aspect**, **Grid**, hover
  coordinate/nearest-series readouts, series visibility toggles, and a
  parameter panel for discovered free parameters (expression and bounds
  defaults `1`, expanding `-5..=5` step `0.1` slider plus validated finite
  numeric text, per-parameter/all reset, shared across multi-series
  `plot([f(x), g(x)], ...)` plots). Valid edits debounce about `180 ms`,
  coalesce to one latest resample, discard stale responses, hide stale
  geometry on backend error, and never add history entries; **Copy summary**,
  **Copy CSV**, and **Copy PNG fallback** are clipboard-only. Windows follow
  the active color scheme live; structured data is cached atomically at
  `config_dir()/plot_data/<entry_id>.json`. Missing/corrupt cache entries after
  restart (or before their data is loaded into memory), legacy/custom workers
  without `plot_data`, and raw `sage:` plots keep the legacy PNG-only result
  card.
- **Examples & Formulas browser**: curated friendly examples (including units
  and conversions on SageMath), 500+ independently written standard physics and
  math formulas, and a Constants catalog: SageMath and SymPy list 12 static
  Sage mathematical constants plus runtime SciPy physical constants loaded from
  the active backend's Python, Qalculate! lists its built-in `Qalculate!`
  catalog of 5 mathematical plus 19 physical constants with no Sage or SciPy
  rows, Maxima, PARI/GP, GNU Octave, and Julia show a friendly unavailable
  note with no rows, and custom manifests with `[catalog] kind = "inline"`
  provide their own static
  manifest catalog; search, filters, favorites, recent items, and user-added
  custom formulas are included.
- **Calculation history export**: one shared-header **Export** button in both
  layouts for the current session history — as PDF (default, rendered through
  Typst), Typst, or LaTeX — with Settings-controlled format, optional Typst
  template/LaTeX preamble overrides, a bundled grape-suite-inspired template,
  and a **Clean export (typeset only)** option.
- **Two layouts and polished desktop integration**: REPL + help rail and
  Calculator desk layouts, curated color schemes, copy as LaTeX/Typst/backend
  code (`Copy Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, or `Copy Julia`), keyboard shortcuts,
  persistent history/settings with per-entry backend provenance, desktop
  entry, and SVG icon.


## Layouts, help, and shortcuts

Two layouts share the same session; switch them in **Settings** or with
`Ctrl+Shift+L`. Switching keeps the input buffer, preview, history, selection,
pending work, and help state.

- **REPL + help rail** (default): scrollback of calculations with the input
  card and live preview at the bottom, plus a contextual help rail on the
  right.
- **Calculator desk**: selectable history sidebar on the left, large live
  preview and input line in the center, template buttons
  (`∫`, `d/dx`, `lim`, `Σ`, `solve`, `simplify`, `factor`, `expand`, `approx`,
  `plot`), a result card with **Copy LaTeX** / **Copy Typst** / **Copy Sage**
  or **Copy SymPy** or **Copy Maxima** or **Copy Qalculate** or **Copy PARI/GP**
  **Copy Octave** / **Copy Julia** / **Copy text** buttons (Copy Typst appears when the result has LaTeX; the
  code copy label follows the entry's backend), **Show steps**
  and the wrapped **Next steps** row (with **Convert to…** compatible-unit
  picker) when applicable and supported by the active backend, and a
  help panel (docked when wide, a non-modal overlay drawer below 900 px when
  explicitly opened, with a focusable Close Help control). The same result-card action rows and backend
  provenance badges render in the REPL + help rail history cards. Successful
  plot result cards add **Open interactive plot** beside **Copy Sage** when
  structured data or a valid cache entry is available.
  Plot pictures also expose a bottom-right drag-resize handle (aspect-locked,
  clamped in narrow layouts, with **Reset plot size** and keyboard resizing);
  resizing is session-local and never mutates stored PNGs, history, or exports.


### In-place assist and completion

- **Triggers**: typing `#` opens the searchable constants picker; `unit(`
  opens the unit picker; `to ` and `-> ` (with trailing whitespace) open a
  conversion target picker; and `Ctrl+Space` while the editor is focused opens
  the explicit assist popup (ranked completions, or the full searchable unit
  picker grouped by category at a unit position such as `9.81 `). Ordinary
  typing never opens a popup by itself, and plain identifiers are never
  auto-completed.
- **Filtering and closing**: typing while a popup is open filters its list;
  deleting the trigger, moving the cursor away, or losing focus closes it.
- **Enriched completions**: suggestion rows show signature, description, and
  example details and rank by context first. At empty/top-level positions,
  common supported commands (`int`, `d/dx`, `solve`, `simplify`, `plot`) come
  first, then other commands, functions, session variables, units, and
  constants; inside call arguments, session variables and constants come
  before functions, units, and commands; after an operator or operand,
  functions and mathematical constants come before variables, units, and
  commands; functions come first in function contexts; units come first at
  unit positions and conversion targets; and constants come first in the
  dedicated `#` picker.
- **Usage-ranked suggestions**: only accepted suggestions (`Tab` while a
  popup is open or click acceptance, never highlighting or merely opening a
  popup) record local usage counters keyed by suggestion kind and insertion
  text. Ranking is
  deterministic and local: bounded frequency plus recency buckets (within one
  minute, hour, day, week, month, or older) reorder rows only within the same
  context tier, and ties fall back to stable registry/catalog order. Usage
  never overrides context tiers or capability filtering, and scoring makes no
  worker, result-text, or network calls.
- **Capability filtering**: suggestion rows follow the active backend's
  capability table and built-in manifest syntax metadata, so unsupported
  commands, functions, constants, and units are withheld (for example
  calculus rows on PARI/GP, GNU Octave, and Julia, or plots on non-SageMath
  backends). Unknown/unclassified entries stay visible, dedicated `#` and
  unit/conversion pickers keep their capability-aware stale-free rows, and
  learned usage never restores an unsupported row. Switching backends
  refreshes suggestions for the new backend.
- **Insertion skeletons**: accepting a supported command row applies its Help
  template skeleton. `int` inserts `int  dx` with the cursor between the two
  spaces (offset 4), so typing `x^2` produces `int x^2 dx`; when the suffix
  after the replacement already supplies a standalone `dx` token (with or
  without leading whitespace), the duplicate `dx` guard inserts `int ` with
  the cursor after the space and preserves the existing suffix. `d/dx`
  inserts `d/dx `, `solve` inserts `solve(, x)`, and `plot` inserts
  `plot(, x=-5..5)` with the cursor inside the arguments. Acceptance replaces
  only the active trigger span, preserves text after the cursor, falls back
  to plain insertion for rows without a template, and only edits input,
  cursor, and focus. It never auto-evaluates, submits to the worker, changes
  history, or calls the network.
- **Usage storage and reset**: accepted usage persists atomically in
  `$XDG_CONFIG_HOME/localcas/usage.json` (respecting XDG fallback); missing,
  corrupt, or version-mismatched files load as an empty store without error.
  Settings has a keyboard-accessible **Reset completion usage** button
  (tooltip `Clear learned completion usage counters and remove usage.json`)
  that clears in-memory usage, removes `usage.json`, shows `Completion usage
  reset.`, and refreshes any open completion popup while leaving editor input,
  history, selection, Settings drafts, and saved settings untouched.
- **Inline help strip**: when the cursor is on or immediately adjacent to a
  recognized command, function, constant, or unit in friendly input, the shared
  input card renders a quiet read-only single-line strip with a weak label. It
  shows the canonical name/token plus the signature, concise description, and
  compile-checked example for commands and functions; the canonical token,
  description, value, and units for constants; or the description and
  prefixable/unit marker for units. It is inert: hovering or clicking never
  inserts or replaces input, opens a popup, steals focus, or submits. Moving
  the cursor off the token (onto whitespace, operators, an unrelated token, raw
  `sage:`, an assignment target, or an ordinary variable) hides it, and
  recognized names match exactly (`meanings` does not trigger `mean`). It never
  replaces the full Help panel: F1 or the Help button still opens the full
  contextual Help panel, with syntax, examples, and templates in its
  **Details** disclosure. The strip stays
  on one line and truncates with an ellipsis in narrow windows while the full
  help text remains available through its hover tooltip and accessibility
  description, and works in both the REPL + help rail and Calculator desk
  layouts and active light/dark/editor color schemes.
- **Quick fixes**: deterministic quick-fix buttons appear inline with input
  diagnostics and on error result cards next to the backend copy action
  (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries,
  **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries,
  **Copy PARI/GP** on PARI/GP entries, **Copy Octave** on GNU Octave entries, **Copy Julia** on Julia entries);
  see
  **Inline and error-card quick fixes** above for rule details, exact labels,
  click behavior, and suppression cases. Examples include `Replace fot with ft`,
  `Replace kgg with kg`, `Add )`, `Use == to solve`, `Replace simplfy with
  simplify`, `Replace s with m`, `Solve for x`, and `Replace with #c`; valid
  assignments (`x = 4`, `phi = const`), explicit `solve(...)`, and raw `sage:`
  show no fixes.
- **Unified keyboard model**: `Enter` always evaluates (queued if busy);
  `Ctrl+Space` opens the ranked assist popup when the editor is focused and no
  popup is open; while a popup is open, `Tab` or a mouse click accepts the
  highlighted suggestion, `Shift+Tab` selects the previous row, `Up`/`Down`
  move the selection and scroll the highlighted row into view, and typing
  filters the open list. Selected-row metadata renders outside the scrolling
  rows so it stays visible in long lists and narrow windows. With no popup
  open, `Tab` and `Shift+Tab` move keyboard focus out of the editor through the
  native egui traversal order, and `Up`/`Down` recall history. `Esc` dismisses
  the guided tour first, then an open result-card **Convert to…** picker
  without clearing editor input or the assist/completion popup, then the
  assist/completion popup, then clears editor input; Escape handling is gated
  to the focused editor or an active popup so pressing it on another focused
  control never clears or steals editor focus. The result-card **Convert to…**
  picker is separate: opening focuses its search field (persistent accessible
  name and description), typing filters, `Up`/`Down` move and scroll the
  highlighted compatible row into view, `Enter` accepts it, `Esc` closes it
  without clearing editor input or disturbing the assist popup and restores
  editor focus, and outside click or toggling closes it. Popups work in both
  layouts, active color schemes, and narrow windows. Quick-fix buttons are
  ordinary clickable controls, not autocompletion rows or popups, so they
  never change this `Esc` precedence or keyboard selection behavior.
- **Layout and display**: popups are non-blocking and work in both the REPL +
  help rail and Calculator desk layouts, active light/dark/editor color
  schemes, and narrow windows (clamped horizontally inside the window so rows
  stay reachable). Result-card **Next steps** rows wrap onto multiple lines in
  narrow Rail and Desk cards and remain clickable without clipping; the
  **Convert to…** picker is anchored to its button, clamped inside the window,
  uses the shared compatible-unit rows, and closes on Escape, outside click,
  toggling, new submission, selection change, or entry invalidation. In both
  editor popups and the **Convert to…** picker, keyboard selection keeps the
  highlighted row scrolled into view and its metadata remains visible outside
  the scrolling list; the Convert picker search accepts keyboard input on open
  with a persistent accessible name and description. Clicking next-step actions
  or selecting a conversion unit preserves editor input, diagnostics, inline
  help, and assist popups, and restores editor focus on close; derived entries
  submit through the normal bridge path and display worker errors in the new
  history entry while the worker survives.

When the cursor is on or immediately adjacent to a recognized token, the inline
help strip reads, for example:

```text
mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])
normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)
#c — speed of light in vacuum · 299792458 m s^-1
m — length (metre) · prefixable unit
```

### Guided tour (first-run onboarding)

On a fresh install (or any launch where `tour_completed` is not `true` in
settings), localcas automatically starts a short guided tour after the window
opens. The tour has 8 steps in both layouts (REPL + help rail and Calculator
desk), walking through the header/status/logo, the input card and live typeset
preview, Enter evaluation with `#`/unit pickers, `Ctrl+Space` assist opening,
and Tab-accepted suggestions while the assist popup is open,
results and copy actions (the guided-tour text currently lists **Copy Sage**;
actual result-card copy labels follow each entry's backend: **Copy Sage**,
**Copy SymPy**, **Copy Maxima**, **Copy Qalculate**, **Copy PARI/GP**,
**Copy Octave**, or **Copy Julia**, while
**Copy LaTeX** and **Copy Typst** stay available), contextual help
and clickable
examples and templates, session variables and symbolic constants (`a = 5`,
`phi = const`), Settings (layout switch, color schemes, **CAS backend dropdown**
with availability discovery/Refresh, and
Sage/SymPy/Maxima/Qalculate!/PARI/GP/GNU Octave/Julia/Pandoc interpreter and tool overrides) and the
Examples/formulas/constants browser, and plots/raw Sage (the plots step notes
that plot commands render scheme-styled plots in history or the result card
and successful plot cards offer **Open interactive plot** for a separate
window with pan/zoom navigation, parameter sliders, series visibility, and
copy actions before mentioning raw `sage:` input). The callout shows
progress (for example `2 / 8`) and **Back** / **Next** / **Skip** / **Finish**
controls; **Finish** appears on the last step, and **Esc** dismisses the tour
first (before the result-card **Convert to…** picker, the assist/completion popup,
or clearing input). The callout is an accessible region whose progress is
exposed as `Step <n> of 8: <title>` with a status role, and its native buttons
are keyboard-focusable with a visible focus ring. While the tour is active,
`Alt+Left` goes back, `Alt+Right` advances (and finishes on the last step),
`Alt+T` activates **Try it** on the demo step, and `Esc` skips; these
shortcuts do not intercept ordinary typing or `Enter`.

The **Try it** button on the input step loads `int 1/(1+x^2) dx` into the
editor and focuses it without auto-running the calculation. The dimmed backdrop
and highlighted target are painted as non-interactable shapes, so underlying
controls — including a running calculation's **Cancel** button — remain
usable, and the callout never traps keyboard focus. Enter, `Ctrl+Space`,
typing, and `Tab` while an assist popup is open continue to work in the editor
while the tour is open; with no popup open, `Tab`/`Shift+Tab` move keyboard
focus through the window and tour controls. Navigating, finishing, skipping,
or pressing Esc on the tour restores editor focus (unless Settings is open).
When a step's target is absent, off-screen, or hidden (for example the
help panel when it is auto-collapsed), the callout falls back to a centered
card with no highlight. On very narrow viewports (under 480 px) the callout is
centered as well, though visible targets can still be highlighted; callout
positions are always clamped inside the window.

Finishing, skipping, or pressing Esc on the tour sets `tour_completed: true`
and persists settings best-effort; save errors surface through the existing
settings error message. Closing, skipping, or replaying the tour preserves
session history, the input buffer, history selection, pending calculations, the
open browser window, and help state. **Try it** intentionally replaces the
editor text with `int 1/(1+x^2) dx` and focuses the editor without running it. You can replay it at any time from **Guided tour** in the help
panel or in **Settings**; replay starts at step 1 without resetting session
state. Changing layout mid-tour switches to that layout's steps and targets
and clamps the step index safely; changing color scheme re-themes the callout.

### Keyboard shortcuts

| Key | Action |
|---|---|
| `Enter` | Evaluate input (queued if another calculation is running); always evaluates even while a popup is open; while the result-card **Convert to…** picker is open (its search field takes focus on open), accepts the highlighted compatible unit |
| `Esc` | Close Settings (also via backdrop click) and return focus to the editor if Settings is open; otherwise dismiss the guided tour if active (persists completion and restores editor focus); otherwise dismiss the result-card **Convert to…** picker if open (without clearing editor input or the assist popup, restoring editor focus); otherwise dismiss the assist/completion popup if open; otherwise clear input when the editor is focused (Escape from other focused controls does not clear or steal editor focus) |
| `Alt+Left` / `Alt+Right` | While the guided tour is active, go to the previous / next step; `Alt+Right` finishes on the last step |
| `Alt+T` | While the guided tour is active on the **Try it** step, load the demo input without running it |
| `Up` / `Down` | Move the highlighted suggestion (scrolling it into view) while a popup is open; in the focused result-card **Convert to…** search move and scroll the highlighted compatible row; otherwise recall previous/next history input |
| `Ctrl+Space` | Open the completion/unit assist popup when the editor is focused and no popup is open (at a unit position such as `9.81 ` opens the full searchable unit picker); does not duplicate an open popup |
| `Tab` | When Settings is open, move focus to the next dialog control (wrapping within the dialog); when the assist/completion popup is open, accept the highlighted suggestion (clicking a row also accepts it); when no popup is open, move keyboard focus to the next native control |
| `Shift+Tab` | When Settings is open, move focus to the previous dialog control (wrapping within the dialog); when the assist/completion popup is open, select the previous suggestion row; when no popup is open, move keyboard focus to the previous native control |
| `F1` or the **Help** button | Toggle the help panel (collapses automatically below 900 px; explicit narrow opens use a non-modal overlay drawer with a focusable Close Help control); opening starts with **Details** collapsed, and closing resets it |
| `Enter` / `Space` on focused **Details** | Expand or collapse the Help panel's **Details** disclosure |
| `Ctrl+,` or the **Settings** button | Open Settings |
| `Ctrl+Shift+L` | Switch layout (REPL + help rail / Calculator desk) |

Typing plain identifiers never opens or accepts the completion popup: automatic
popups open only for `#`, `unit(`, and `to `/`-> ` with trailing whitespace,
and `Ctrl+Space` opens explicit assist at a unit position such as `9.81 `.
Typing while a popup is open filters it; moving away, deleting the trigger, or
losing focus closes it. `Enter` always evaluates, `Up`/`Down` move the
highlighted suggestion instead of recalling history while the popup is open,
`Tab` or a mouse click accepts the highlighted suggestion while a popup is open
(`Shift+Tab` selects the previous row), and with no popup open `Tab`/`Shift+Tab`
move keyboard focus out of the editor. `Esc` dismisses the guided tour first,
then an open result-card **Convert to…** picker without clearing editor input
or the assist/completion popup, then the assist/completion popup before
clearing input on a second press (Escape handling is gated to the focused
editor or an active popup). Popups work in both layouts, active color schemes,
and narrow windows. The inline help strip described above follows the cursor while typing;
it is read-only and non-blocking (hovering or clicking it never inserts text,
steals focus, or submits), disappears when the cursor leaves the token,
truncates with an ellipsis in narrow windows, works in both layouts and active
color schemes, and never replaces the full contextual Help panel opened by
`F1` or the Help button. Result-card **Next steps** buttons are ordinary
clickable actions (not editor completions): clicking one submits its derived
expression as a new pending selected history entry without changing the editor
input, diagnostics, assist popup, or focus, and its hover tooltip shows the
derived input. **Convert to…** opens the result-card compatible-unit picker
(searchable, grouped, dimension-filtered, narrow-safe, Rail/Desk and scheme
aware), whose selected row submits `<source> to <unit>` the same way.
Inline and error-card quick-fix buttons are ordinary buttons (not popups or
autocompletion rows), so `Enter`, `Up`/`Down`, `Tab`, and `Esc` precedence
above stay unchanged; see **Inline and error-card quick fixes** above for
click, rewrite, and focus behavior.


Open the Inspect view for a single-variable function:

```localcas
inspect(x^3 - 3*x)
```
