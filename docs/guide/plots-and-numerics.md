# Plots, numerics, and Taylor expansions

Localcas draws plots with Sage on the SageMath backend, computes numerical integrals and roots on SageMath and SymPy (and `nint`/`find_root` on Maxima, while `nsolve` is unavailable on Maxima; Qalculate! rejects `nint`, `find_root`, `nsolve`, `approx`, and `taylor`; PARI/GP rejects all of `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor`; GNU Octave rejects all of `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor`; Julia rejects all of `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor`), and expands Taylor series. All plotting works without a display window because plot images are rendered to files by the worker. Successful plot results with structured plot data also open in a separate interactive `egui_plot` window with pan/zoom navigation, hover readouts, series visibility toggles, and a parameter panel; legacy raster-only plots keep the PNG-only result card. Among built-in backends, plots require the SageMath backend: SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia reject plot call and prefix plot shorthand before worker dispatch with `unsupported by SymPy backend: plots; select SageMath in Settings for plots.`, `unsupported by Maxima backend: plots; select SageMath in Settings for plots.`, `unsupported by Qalculate! backend: plots; select SageMath in Settings for plots.`, `unsupported by PARI/GP backend: plots; select SageMath in Settings for plots.`, `unsupported by GNU Octave backend: plots; select SageMath in Settings for plots.`, or `unsupported by Julia backend: plots; select SageMath in Settings for plots.` and hide the result-card **Plot** next step.

## Canonical syntax

- Plot call syntax: `plot(sin(x))` uses the default range; `plot(sin(x), x=-5..5)` sets explicit bounds; `plot([sin(x), cos(x)], x=-5..5)` draws a vector literal of multiple series with labels derived from each expression.
- Paren-free prefix plot shorthand at top level: `plot x^2 0 2`, `plot x^2 0..2`, and `plot sin(t)^2 -pi pi`.
- Successful plot result cards in Rail and Desk offer **Open interactive plot** (enabled only for a completed friendly plot with structured data or cached data). It opens or raises a separate per-entry plot window titled `Plot — <input>` without submitting a worker request or changing history, selection, or editor input; pending, cancelled, error, raw `sage:` plot, and legacy raster-only entries cannot open an interactive window.
- Interactive plot navigation: drag with the primary button to pan, scroll the wheel/trackpad to pan, use Ctrl/Cmd+wheel or pinch to zoom, drag with the secondary button to box zoom, or double-click to reset the view; **Reset view**, **Auto-fit**, **Equal aspect**, and **Grid** buttons sit above the plot with explicit `On`/`Off` state. The plot axes label the plot variable and `y`; hovering readouts coordinates and the nearest visible series point; themed grouped controls wrap in narrow windows. The interactive plot window uses a framed header, styled section headings, and grouped framed section cards for the plot variable/range, parameters, series, view, and copy controls, while keeping controls focusable and readable in narrow windows.
- Interactive parameter panel: discovered free parameters default to `1`, show a labeled slider in `-5..=5` step `0.1` that expands outward for out-of-range finite values, and accept any finite numeric text with inline validation; **Reset <name>** and **Reset all parameters** restore defaults. The independent plot variable is displayed read-only, while numeric default or explicit x-range bounds have lower/upper bound controls with finite/ordered validation, **Reset range**, and read-only display for symbolic bounds such as `-pi..pi` or `-c..c`; valid bound edits rewrite the explicit plot input and resample. Each series has a visibility checkbox; shared parameters apply by name across all series. Read-only **Copy summary**, **Copy CSV**, and **Copy PNG fallback** buttons sit below the controls.
- Structured plot data is cached per history entry at `config_dir()/plot_data/<entry_id>.json` (for example `$XDG_CONFIG_HOME/localcas/plot_data/12.json`) with a schema version; after restart (or when that entry's data is not already loaded in memory), a missing or corrupt cache disables **Open interactive plot** with a tooltip reason while the legacy PNG result card remains usable, whereas loaded data stays in memory and a successful resample rewrites the cache.
- Numerical integration call: `nint(sin(x), x=0..pi)`; prefix shorthand: `nint x^2 0..4` and `nint sin(x) 0..pi`.
- Root finding by bracket: `find_root(x^2 - 4, x=0..3)` and `find_root(x^2 == 4, x=0..3)`.
- Numeric equation solve: `nsolve(cos(x) = x, x=0.7)` and `nsolve(cos(x) == x, x=0.7)`.
- Approximation: `approx(expr)` or `approx(expr, digits)`, for example `approx(pi, 10)`.
- Taylor expansions: `taylor(expr)`, `taylor(expr, x=a)`, and `taylor(expr, x=a, n)`, for example `taylor(exp(x), x=0, 4)`.
- Function **Inspect** plot card: `inspect(expr)` or the result-card **Inspect** button opens the Inspect window with an inline canvas using the same shared `egui_plot` renderer, scheme theming, navigation, hover readout, and view/range/series controls as history interactive plot windows (Reset view, Auto-fit, Equal aspect, Grid, series visibility, Reset range; explicit **Update range**, no typing auto-run), plus **Open interactive plot window** which opens or raises/focuses the shared `Plot — inspect(...)` viewport with the same controls and copy confirmations in both windows, **Copy CSV** (visible series), and **Copy summary**. Markers use distinct shapes and line styles plus a text marker list (roots `◆`, extrema `▲`/`▼`, inflections `■`, asymptotes `┊`/`┄`, discontinuities `┆`) and are bidirectionally selectable between canvas clicks, the list, and linked root/stationary/inflection cards; markers are never conveyed by color alone. The same Inspect view shows simplified/equivalent forms with per-form status and caveats, derivatives and series, real/complex roots with approximate brackets and sign changes, real stationary points/extrema, per-result provenance, explicit Not computed gaps, and Copy/parse-validated Insert actions; formulas are typeset through the shared math renderer (with monospace fallback) while Copy/Insert remain, and the Inspect window and full plot window use framed headers and styled grouped section cards. It follows the active color scheme, closes with Esc restoring focus without stale output, caches results in memory keyed by backend/session state, and the Inspect plot is separate from history plot entries and never creates or mutates history, selection, editor input, or the plot cache.
- Result-card **Next steps**: successful scalar unit-free expressions with exactly one free variable offer a **Plot** action deriving `plot(expr, var=-5..5)` using that actual free variable (for example `x^2 - 1` derives `plot(x^2 - 1, x=-5..5)`, `t^2` derives `plot(t^2, t=-5..5)`, and `θ^2 - 1` derives `plot(θ^2 - 1, θ=-5..5)` preserving the Greek variable).

## Alternatives and assumptions

- The prefix plot shorthand is whole-input top-level syntax: `plot <expr> <lower> <upper>` or `plot <expr> <lower>..<upper>`. Each bound is a bound atom (optional unary `+`/`-` on a number, identifier/built-in constant, physical constant, or parenthesized scalar expression such as `(2*pi)`).
- The prefix plot expression must be scalar and have exactly one free variable after excluding built-in constants and reserved names. Zero or multiple free variables produce a friendly diagnostic pointing to the explicit `plot(expr, x=lower..upper)` form.
- Prefix plot bounds must be scalar and dimensionless; unit-bearing quantities and structural vectors/matrices/lists are rejected with positioned diagnostics. Whitespace-separated bounds are split deterministically so implicit multiplication cannot swallow them.
- Existing `plot(expr)` default-range and `plot(expr, x=a..b)` call forms are unchanged. Use call syntax when embedding a plot inside assignments or other expressions.
- **Separate interactive plot window**: **Open interactive plot** opens an eframe/egui immediate viewport with a unique stable viewport id per history entry (native OS window on desktop backends, embedded egui window fallback in headless contexts) and a live title derived from the plot input. Multiple plot windows stay independent; reopening an open entry raises/focuses it. Closing a window, opening a window, and all window copy actions leave history entries, selection, editor input, and stored PNG/export snapshots untouched. Window styling follows the active color scheme live (curves from the scheme's curve ramp with a deterministic high-contrast fallback palette, window/panel and section card surfaces, framed header, styled grouped section headings, plot background, grid, axes, labels, text, controls, validation/status colors, and hover readout); the active app theme is re-applied to every open window without stale colors, and history PNG plots keep the styling they were generated with. The separate window does not replace the legacy PNG result card, **Copy Sage**, history export, or stored plot background.
- **Navigation and accessibility**: primary-button drag and plain wheel/trackpad scroll pan; Ctrl/Cmd+wheel or pinch zooms; secondary-button drag box zooms; double-click and **Reset view** restore data bounds and re-enable auto-fit; **Auto-fit** refits to the current data when enabled; **Equal aspect** and **Grid** toggle plotting behavior. Grouped range, parameter, series, view, and copy cards wrap in narrow windows; sliders, numeric range-bound and parameter inputs, series checkboxes, and buttons are native focusable controls with persistent accessible labels/tooltips; sliders use arrow-key stepping (`0.1`), checkboxes toggle with Space and expose their checked state, and toggle buttons show `On`/`Off` text so state is never conveyed by color alone. Pending and error messages remain readable non-color-only text.
- **Parameter discovery and validation**: free symbolic parameters are collected from the plot expression and bounds as free variables minus the plot variable, reserved math constants (`pi`, `e`, `i`/`I`, `inf`/`oo`/`infinity`), known functions/commands, and current session variable names (session variables assigned before the entry are excluded); raw `sage:` plots have no discovery and stay legacy raster-only. Each parameter defaults to `1.0`, has compact slider bounds `-5.0..=5.0` with step `0.1`, and expands the slider range outward when a finite text value lies outside it. Numeric text accepts any finite locale-independent decimal/scientific value; blank, invalid, `NaN`, or infinite text shows inline validation and preserves the last valid parameter value and curve until corrected. Per-parameter reset and **Reset all parameters** restore `1.0`. The independent **Plot variable** is shown read-only (edit it in the plot expression). Numeric default or explicit bounds are exposed as **Plot variable** range lower/upper bound controls with inline validation, non-color-only errors, and **Reset range**; valid edits must be finite and ordered, while blank, invalid, reversed, or non-finite bounds preserve the last valid bounds and curve. Symbolic bounds (`x=-pi..pi` or `x=-c..c`) display read-only with a note to edit the plot expression. Valid numeric bound edits rewrite the plot's explicit numeric range through the existing spec input (no extra protocol field) and share the same debounce/resample path. Animation, play/pause, parameter sweep playback, and save/restore of parameter sets or presets are optional non-goals and are not implemented.
- **Multi-series**: `plot([f(x), g(x)], x=-5..5)` (including nested vectors) creates multiple series with labels derived from each series expression or the worker's `legend_label`; shared parameters apply by name across series. Series visibility toggles hide/show individual series without resampling and with readable non-color-only labels. Structured plot data caps series at 16 and points per series at 20,000, drops non-finite points, and sorts points by x.
- **Resampling and errors**: valid parameter or numeric range-bound edits update window display state and enqueue a debounced resample after about `180 ms`; edits are coalesced so only the latest request is sent after any in-flight one, each edit bumps a generation/token, and stale/older responses are discarded. Routine parameter/range edits never use worker kill/replay and never add history entries. While waiting or in flight the window shows `Pending — updating plot…` with a contrast-safe scheme status color. A backend error, cancelled request, or response without usable data keeps the window and current parameters open, shows `Plot error: <message>`, clears/hides the failed curve geometry so no stale curve is misleading, and offers **Retry** and **Reset**. Closing a window ignores late responses and drops pending route state, but a resample whose worker finishes after close may still write its temporary PNG after cleanup and leave it behind; switching backends cancels pending resamples, hiding that window's stale curve geometry with `Plot error: plot evaluation cancelled` while preserving the window and parameters. A successful resample updates the window data and cache while leaving the original history entry PNG/export intact; window parameters, numeric range edits, and view state are session-local and are not persisted to the cache.
- **Copy actions and fallback**: the window header shows the read-only current expression (including edited numeric bounds) with sorted, locale-independent substitutions such as `a = 2, b = 1`. **Copy summary** copies that expression plus substitutions; **Copy CSV** copies visible finite sampled points with a `series,x,y` header and CSV-escaped labels (hidden series omitted; disabled while error/no data); **Copy PNG fallback** copies the path of the legacy PNG plot when available. The `Legacy PNG fallback` line shows the stored PNG path or an unavailable reason. Copy actions are clipboard-only and never evaluate, submit, or mutate history/selection/editor state.
- **Structured data cache and protocol**: `src/plot/` holds the pure plot model, specification/parameter helpers, window state, resampling scheduler, and atomic cache helpers. Structured plot data stores the plot variable, optional x range, and series labels/expressions/finite points (data only; not window parameters) in `<config_dir>/plot_data/<entry_id>.json` with schema version `1`; writes are atomic, files over 32 MiB are rejected, and missing, corrupt, wrong-version, or oversized files are ignored. On disk load (after restart or when that entry's data is not already loaded in memory), a cache miss or corruption disables **Open interactive plot** with a readable tooltip and degrades to the legacy PNG result card; structured data already loaded in memory stays usable, and a successful resample rewrites the cache. `Outcome::Plot` and persisted history remain PNG/background snapshots with their existing `Copy Sage` and export behavior. The JSON-lines protocol accepts optional request `plot_params` (`BTreeMap<String, f64>`) and optional response `plot_data`; older/custom workers may omit both, and custom JSON-lines workers with `plots = true` may optionally emit `plot_data`. Parameter overrides apply only inside the plot's isolated evaluation scope and never leak into session assignments or replay (for example `a = 5; plot(a*x)` keeps `a = 5`, and overriding `plot(b*x)` does not create a session `b`).
- **Backend support**: among built-in backends, only the SageMath worker emits structured plot data for friendly plot requests; built-in non-Sage backends have `plots = false` and reject plot input before dispatch. Custom JSON-lines workers with `plots = true` may optionally emit `plot_data`; custom workers that omit optional `plot_data` still produce legacy PNG result cards and never open an empty interactive window. Raw `sage:` plot results remain legacy raster-only.
- `nint(expr, x=a..b)` computes a numerical definite integral through Sage and returns only the numeric value, discarding the error estimate. The range is required; the prefix `nint` form infers the integration variable when the integrand has exactly one free variable. On SymPy, `nint`, `find_root`, and `nsolve` lower to explicit SymPy/mpmath helpers and work on supported scalar inputs. On Maxima, `nint` and `find_root` lower to Maxima numerical helpers, `approx` and `taylor` work (`taylor` needs an explicit expansion variable), and `nsolve` is rejected as an advanced Sage-only helper. On Qalculate!, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are rejected before worker dispatch with Qalculate! diagnostics naming SageMath in Settings (Qalculate! uses fixed display precision and has no configurable approximation or Taylor command). On PARI/GP, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are rejected before worker dispatch with PARI/GP diagnostics naming SageMath in Settings (PARI/GP has no plots, calculus, equation solving, or configurable approximation; symbolic transcendentals are also rejected). On GNU Octave, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are rejected before worker dispatch with GNU Octave diagnostics naming SageMath in Settings (`approx` as an unmapped function; GNU Octave has no plots, calculus, equation solving, or configurable approximation, and its worker never shells out to SymPy). On Julia, `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor` are rejected before worker dispatch with Julia diagnostics naming SageMath in Settings (`plot` as plots, `approx` as an unmapped function, `nint`/`taylor` as calculus, and `find_root`/`nsolve` as solving equations; Julia has no plots, calculus, or equation solving, and its base-stdlib worker never shells out to SymPy).
- `find_root(expr-or-equation, x=a..b)` requires a sign-change bracket; both `=` and `==` equations are accepted. `nsolve(equation, x=guess)` requires an equation with `=` or `==` and a numeric starting guess and uses SymPy's `nsolve`.
- Inspect plots require SageMath for structured plot data; SymPy and the other built-in backends report the Inspect plot card as unsupported with an actionable note naming SageMath, while their supported symbolic Inspect sections stay available (SymPy) or show explicit unsupported notes (other backends).
- Plots require SageMath; `plot(...)` also uses the active SageMath color scheme and headless PNG rendering. Taylor expansions, `approx`, and numerical methods work on both SageMath and SymPy, and `nint`, `find_root`, `approx`, and explicit-variable `taylor` also work on Maxima (`nsolve` is unavailable on Maxima). Qalculate! supports none of `plot`, `taylor`, `approx`, `nint`, `find_root`, or `nsolve`; it supports indefinite and definite calculus `int`/`d/dx` and single-unknown `solve` instead. PARI/GP supports none of `plot`, `taylor`, `approx`, `nint`, `find_root`, or `nsolve`, and has no calculus or solve fallback; use its exact arithmetic, algebra, factor/number theory, matrices, complex, and combinatorics instead. GNU Octave also supports none of `plot`, `taylor`, `approx`, `nint`, `find_root`, or `nsolve`, and has no calculus or solve fallback; use its numeric arithmetic, matrices, column vectors, complex numbers, assignments, and replay instead. Julia also supports none of `plot`, `taylor`, `approx`, `nint`, `find_root`, or `nsolve`, and has no calculus or solve fallback; use its exact rationals, matrices, vectors, complex numbers, combinatorics, assignments, and replay instead.
- Declared symbolic constants such as `phi = const` are treated as constants during variable validation, but numeric methods still need them to resolve to numbers; reassigning to a number (`phi = 2`) makes them usable.
- `nint` accepts constant integrands with no free variable (`nint(1, x=0..1)`), while `find_root` and `nsolve` require the declared variable to appear.
- Taylor defaults are `a=0` and `n=3`, with terms through degree `n` returned truncated without `O(...)`; with one argument the variable is inferred only for a single free symbol.
- Plot results are saved as PNG images and styled with the active color scheme; the worker generates them headlessly. A completed friendly plot result also carries structured series data in the separate versioned cache so its interactive window can open and resample without extra discovery calls; the stored PNG/background and export behavior are unchanged.
- The **Open interactive plot** action is offered on successful plot result cards in Rail and Desk only when structured data (or a valid cached file) is available and the entry is a completed friendly plot. It is disabled with a tooltip reason for raw `sage:` plots, custom/legacy workers without structured data, and missing/corrupt cache entries on disk load after restart or when that entry's data is not already loaded in memory (loaded data stays in memory and a successful resample rewrites the cache), while pending/cancelled/error plot entries never show an enabled open action.
- **Drag-resizable plot pictures**: result-card plot images in Rail and Desk (legacy PNG and structured cards alike) carry a visible bottom-right corner drag-resize handle with a diagonal grip, resize cursor, tooltip, and accessible `Role::Button` labelled `Resize plot image` whose description reports the current size and keyboard/reset instructions. Dragging preserves the image aspect ratio and clamps to sensible minimum/maximum dimensions (`96 × 64` minimum unless the default is smaller, `960 × 640` maximum) and the current column width, so narrow layouts stay readable and `720 × 520` or narrower windows clamp responsively without losing the session-local requested width. With the handle focused, arrow keys resize in `32` px steps, and double-click, Enter, Home, Space, or the visible **Reset plot size** action (shown only after resizing) restores the default size. Handle hover/focus uses the active scheme accent focus stroke and a visible grip/tooltip/reset action rather than color-only state. Resizing is session-local per history entry (not persisted), never calls a worker or network, and never mutates history, selection, editor input, stored PNG/background, exports, structured cache, or the legacy PNG rendering path. The separate interactive plot window is resized via its normal native OS window frame; no extra canvas handle is added and pan/zoom behavior is unchanged.
- The **Plot** next step is derived from the input AST only (no extra worker calls) and appears in the wrapped **Next steps** row alongside **Differentiate**, **Integrate**, and **Solve = 0** where available. Clicking it submits `plot(expr, var=-5..5)` as a new pending, selected history entry through the normal bridge path without clearing or replacing editor input, diagnostics, assist popups, or focus; the button tooltip shows the derived plot input. Plot entries themselves are not successful value results and show no **Next steps** row. The action is hidden for expressions with zero or multiple free variables, unit-bearing expressions, physical constants, matrices/vectors/equations, plot inputs, and non-value outcomes; the row wraps in narrow Rail and Desk windows and works in active color schemes.

## Sage equivalents

- `plot(sin(x), x=-5..5)` lowers to `plot(sin(x), (x, -5, 5), legend_label="sin(x)")`.
- `plot([sin(x), cos(x)], x=-5..5)` lowers to `plot([sin(x), cos(x)], (x, -5, 5), legend_label=["sin(x)", "cos(x)"])`; parameterized plots pass optional `plot_params` overrides in an isolated worker evaluation scope.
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
- Plot failures and malformed plot expressions give friendly errors while the worker survives. A failed parameter resample keeps the interactive window open with its parameters, shows `Plot error: <message>`, and hides the stale curve until **Retry** succeeds or a reset/edit that changes a parameter value triggers a new resample (**Reset** with values already at defaults does not reschedule, so the error remains until Retry or an edit). Passing non-plot data, invalid `plot_params`, non-finite points, excessive series/points, or unsupported plot expressions is sanitized or rejected cleanly; legacy/custom workers without `plot_data` degrade to the PNG-only result card.
- Missing or corrupt structured plot cache files never fail startup or history loading. On load after restart (or when that entry's data is not already loaded in memory), they disable **Open interactive plot** with a readable tooltip reason and leave the legacy PNG result card, Copy Sage, and history export usable; deleting `config_dir()/plot_data/<entry_id>.json` returns that entry to PNG-only behavior only after restart or when its data is not already loaded in memory, because loaded data stays in memory and a successful resample rewrites the cache.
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

Plot a multi-series vector literal with shared parameters:

```localcas
plot([sin(x), cos(x)], x=-5..5)
```

Plot with free parameters that appear in the expression and bounds:

```localcas
plot(a*x + b, x=-5..5)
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

### Interactive plot window

Successful plot result cards on the SageMath backend carry
structured plot data and show **Open interactive plot** next to **Copy Sage**.
The action is enabled only for a completed friendly plot with structured data
or a valid cached file; pending, cancelled, error, raw `sage:` plot,
custom/legacy worker without `plot_data`, and missing/corrupt cache entries
(after restart or when not already loaded in memory) never open an empty
interactive window and keep the legacy PNG result card (disabled action shows
a tooltip reason). Opening or raising a window never
submits a bridge request or mutates history, selection, or editor input.

Each open plot has its own immediate viewport (`Context::show_viewport_immediate`)
with a unique stable viewport id per history entry and title `Plot — <input>`;
on desktop backends this is a native OS window, with an embedded egui window
fallback in headless contexts. Multiple plot windows keep independent state,
and reopening an already-open entry focuses/raises it. Closing a window leaves
history, selection, and editor untouched. Window styling follows the active
color scheme live for curve colors (scheme curve ramp with a deterministic
high-contrast fallback palette), background, grid, axes, labels, text, and
hover readout; the window header and grouped range/parameter/series/view/copy
sections use framed styled cards and headings. The stored history PNG, its
background, **Copy Sage**, and history export remain unchanged.

Navigation and accessibility: primary-button drag and plain wheel/trackpad
scroll pan; Ctrl/Cmd+wheel or pinch zooms; secondary-button drag box-zooms;
double-click and **Reset view** restore data bounds and re-enable auto-fit;
**Auto-fit**, **Equal aspect**, and **Grid** toggle plotting behavior with
explicit `On`/`Off` text so state is not color-only. Axes label the plot
variable and `y`; hovering reads out coordinates and the nearest visible
series point. Controls wrap in narrow windows and are native focusable
controls with labels/tooltips; sliders step `0.1` with arrow keys, numeric
parameter fields are focusable text inputs with accessible names, and series
checkboxes toggle with Space and expose their checked state.

Parameter discovery and validation: free symbolic parameters come from the plot
expression and bounds as free variables minus the plot variable, reserved math
constants (`pi`, `e`, `i`/`I`, `inf`/`oo`/`infinity`), known functions/commands,
and current session variable names (session variables assigned before the
entry are excluded); raw `sage:` plots have no discovery and stay raster-only.
Parameters default to `1.0`, show a labeled slider in `-5.0..=5.0` with step
`0.1` that expands outward to include finite values outside that range, and
accept any finite locale-independent decimal/scientific text. Blank, invalid,
`NaN`, or infinite text shows inline validation and preserves the last valid
parameter value and curve until corrected. **Reset <name>** resets one
parameter and **Reset all parameters** restores every parameter to `1.0`.
Multi-series syntax `plot([f(x), g(x)], x=-5..5)` (including nested vectors)
derives labels from each series expression/worker `legend_label`; shared
parameters apply by name across series, and per-series checkboxes toggle
visibility without resampling. Structured data is capped at 16 series and
20,000 points per series, sorts points by x, and filters non-finite points.

Resampling and errors: valid parameter edits update window-local display state
and schedule a debounced resample after about `180 ms`. Edits are coalesced so
only the latest request is sent after any in-flight one; each edit bumps a
generation/token and stale or older responses are discarded. Routine edits
never use worker kill/replay cancellation and never create history entries,
move selection, or mutate editor input. The window shows `Pending — updating
plot…` while debouncing/in flight. A backend error, cancellation, or response
without usable data keeps the window and current parameters open, shows
`Plot error: <message>`, hides the failed/stale curve geometry so no
misleading old curve remains, and offers **Retry** and **Reset**; **Reset**
reschedules only when it changes a parameter value. Closing a window ignores
late responses and cleans up pending route state, but a resample whose worker
finishes after close is ignored and may leave its temporary PNG behind;
switching backends cancels pending resamples, hides the pending window's stale
curve geometry with `Plot error: plot evaluation cancelled`, and preserves open
windows and parameters.
Successful resamples update window data and the structured cache only; the
original history PNG/export stays intact, and window parameter/view state is
session-local (not persisted), so reopening a historical entry uses default
parameter widgets with the cached curve. Parameter overrides evaluate in an
isolated worker scope that never leaks into session assignments or replay
(`a = 5; plot(a*x)` keeps `a = 5`, and overriding `plot(b*x)` creates no
session `b`).

Copy and fallback: the header shows a read-only summary with sorted,
locale-independent substitutions such as `plot(a*x + b, x=-5..5) (a = 2, b = 1)`.
**Copy summary** copies that expression plus substitutions; **Copy CSV**
copies visible finite sampled series with a `series,x,y` header and
CSV-escaped labels (hidden series omitted; disabled when there is no usable
data or a backend error is showing); **Copy PNG fallback** copies the legacy
PNG file path when available (disabled otherwise). The `Legacy PNG fallback`
status line shows the stored PNG path or unavailable reason. Copy actions are
clipboard-only and never evaluate, submit, or mutate history, selection, or
editor state. Existing PNG rendering, history `Outcome::Plot`, **Copy Sage**,
and PDF/Typst/LaTeX/PNG export remain unchanged.

Cache and limits: structured plot data is stored atomically per history entry
at `config_dir()/plot_data/<entry_id>.json` (standard
`$XDG_CONFIG_HOME/localcas/plot_data/<entry_id>.json`) using JSON schema
version `1`, with a 32 MiB size cap and data-only contents (plot variable,
optional x range, series labels/expressions/finite points; no window params).
Missing, corrupt, wrong-version, or oversized cache files are ignored. On disk
load (after restart or when that entry's data is not already loaded in
memory), a cache miss or corruption disables **Open interactive plot** with a
tooltip and degrades that entry to the legacy PNG result card; structured data
already loaded in memory stays usable, and a successful resample rewrites the
cache. Among built-in backends, only the SageMath worker emits structured plot
data for friendly plot requests; built-in non-Sage backends have `plots =
false` and reject plot input before dispatch, while custom JSON-lines workers
with `plots = true` may optionally emit `plot_data` (custom workers that omit
`plot_data` fall back to legacy PNG result cards), and raw `sage:` plots stay
legacy PNG-only. The optional protocol fields are backward-compatible:
`plot_params` on eval requests and `plot_data` on result responses.

Animation, play/pause, parameter sweep playback, and save/restore of parameter sets or presets are optional non-goals and are not implemented.

The help panel shows the construct currently under the cursor (or Quick Start
when the input is empty) in the same shared renderer for the REPL + help rail
and Calculator desk. It opens compact: the entry title, one concise
`Category · Backend` meta line (for example `Calculus · SageMath` or
`Getting started · SymPy`), a wrapped summary (normal readable text, never
truncated), primary actions (**Guided tour** plus up to two contextual example
buttons, wrapping at narrow widths; examples load into the input without
running), and one native **Details** disclosure collapsed by default. Expanding
**Details** (click, or focus its header with Tab and press Enter/Space; the
focused header has a visible focus ring/stroke and accessible expanded state)
reveals the full syntax forms, the Sage equivalent, any remaining
example buttons (each example appears exactly once), the entry note,
**Browse examples**, **Formula collection**, **Constants catalog**, and
**Guide & reference** buttons that open the Examples & Formulas browser (the
Constants catalog button opens the Constants tab, and Guide & reference opens
the Guide tab), template chips that insert a snippet with the cursor in the
first blank, and the full readable backend capability limits plus manifest
notes. The expanded support text names SageMath as supporting all localcas
features, or lists unavailable feature families for SymPy, Maxima,
Qalculate!, PARI/GP, GNU Octave, Julia, and custom manifests and points to
SageMath in Settings; there is no duplicate capability paragraph outside
**Details**.
**Details** starts collapsed on first open, resets collapsed whenever the
contextual entry key changes and whenever Help closes and reopens, and stays
expanded for the same entry across frames and Rail/Desk layout switches. F1
entry selection, example/template actions, **Guided tour**, and Esc behavior
are unchanged. Existing Sage-oriented help content stays available on all
seven backends, text wraps in narrow windows and follows active light/dark/
editor color schemes; narrow Help opens as a drawer with a Close Help button below 900 px, keeping a 360 px minimum Desk center column, while wide Help stays docked. A quiet read-only inline help strip in the input card previews
recognized command/function/constant/unit metadata while you type, while F1 or
the Help button still opens this full contextual Help panel.


Inspect a function and its interactive plot, derivatives, series, roots, and extrema:

```localcas
inspect(x^3 - 3*x)
```
