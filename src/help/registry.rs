use super::{HelpEntry, HelpExample, Template};

pub(super) static ENTRIES: &[HelpEntry] = &[
    HelpEntry {
        key: "quick_start",
        title: "Quick Start",
        category: "Getting started",
        summary: "Type math and press Enter; result cards show Show steps and Next steps with a Convert to… picker; #/unit( open pickers; Ctrl+Space opens usage-ranked assist and skeletons; Tab or click accepts while open, and Tab/Shift+Tab move focus when assist is closed; F1 opens help; successful plot cards offer Open interactive plot with parameters, range controls, and copy actions and a drag-resize plot picture handle with Reset plot size; completed scalar cards offer Inspect (and the explicit `inspect(expr)` command opens the same analysis view); CAS backends include SageMath, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia.",
        syntax: &[
            "<expression>",
            "name = <expression>",
            "name = const",
            "sage: <Sage code>",
        ],
        examples: &[
            HelpExample { input: "2x + 3" },
            HelpExample { input: "int x^2 dx" },
            HelpExample {
                input: "solve(x^2 - 4 = 0, x)",
            },
            HelpExample {
                input: "x^2 - 5x + 6 == 0",
            },
            HelpExample { input: "phi = const" },
            HelpExample { input: "plot(sin(x))" },
            HelpExample { input: "plot x^2 0 2" },
            HelpExample { input: "a = 5" },
            HelpExample {
                input: "sage: factor(x^2 - 1)",
            },
        ],
        sage_equivalent: "2*x + 3",
        note: Some(
            "SageMath structured plot result cards show `Open interactive plot` beside `Copy Sage`: a separate per-entry `egui_plot` window (`Plot — <input>` native OS or embedded fallback in headless contexts) with primary-drag/plain-scroll pan, Ctrl/Cmd+wheel or pinch zoom, secondary-drag box zoom, double-click/`Reset view` reset, `Auto-fit`, `Equal aspect`, and `Grid` toggles with explicit `On`/`Off` state, hover coordinate/nearest visible series point readouts, series visibility checkboxes, and a parameter panel. Free parameters discovered from the expression and bounds (excluding plot variable, reserved math constants/functions/commands, and current session variables) default to `1`, use an expanding `-5..=5` step `0.1` slider plus validated finite numeric text with inline errors preserving the last valid curve, and reset per parameter or all; shared parameters apply by name across multi-series `plot([f(x), g(x)], ...)` plots. A read-only plot variable label and numeric lower/upper range-bound fields with finite/ordered validation, non-color-only errors, `Reset range`, and a read-only symbolic-bound note map bound edits through the existing explicit plot input and share the same debounce path; grouped themed cards and window/plot/control surfaces follow the active app color scheme live. Valid edits debounce about `180 ms`, coalesce to one latest resample (no kill/replay or new history entries), discard stale responses, show `Pending — updating plot…`, and on error hide stale geometry while keeping window/params open and showing `Plot error: <message>` with `Retry`/`Reset`; switching backends cancels pending resamples and hides stale geometry with `Plot error: plot evaluation cancelled`. Animation, play/pause, parameter sweep playback, and save/restore of parameter sets or presets are optional non-goals, not implemented. Read-only `Copy summary` copies sorted substitutions e.g. `a = 2, b = 1`, `Copy CSV` copies visible finite points with a `series,x,y` header, and `Copy PNG fallback` copies the legacy PNG path; copy actions are clipboard-only and never mutate history/selection/editor. Result-card plot pictures in Rail and Desk have a bottom-right drag-resize corner handle (`Resize plot image`) that preserves aspect ratio, clamps minimum/maximum and narrow column widths, supports focused arrow-key resizing and double-click/Enter/Home/Space or visible `Reset plot size` reset, follows the active scheme focus stroke, and updates only session-local per-entry state without changing history, selection, exports, stored PNGs, or worker state (the interactive window resizes via its native OS frame). Open windows follow the active color scheme live while stored history PNGs/exports and `Copy Sage` stay unchanged; structured data is cached atomically at `config_dir()/plot_data/<entry_id>.json` (schema version 1, data only, 32 MiB cap; missing/corrupt/wrong-version/oversized files are ignored on disk load after restart or when not already loaded in memory, while loaded data stays in memory and a successful resample rewrites the cache), and missing/corrupt cache entries without loaded data, legacy/custom workers that omit `plot_data`, and raw `sage:` plots fall back to PNG-only result cards. Pending/cancelled/error plot entries never open an interactive window; raw `sage:` plots stay legacy raster-only, built-in non-Sage backends reject plot input (`plots = false`), and custom JSON-lines workers with `plots = true` may optionally emit structured `plot_data`. Implicit multiplication has the same precedence as * and / and is left-associative: 1/2x means (1/2)*x, and -x^2 means -(x^2). A top-level equation using `==` (for example `x^2 - 5x + 6 == 0`) auto-solves for its single unknown, while a single `=` is an assignment. A top-level prefix plot such as `plot x^2 0 2` or `plot x^2 0..2` plots a scalar expression with one inferred free variable over two bounds. Help panel: opens compact in Rail and Desk with the entry title, a concise `Category · Backend` meta line, wrapped summary (normal readable size), primary actions (`Guided tour` plus up to two contextual example buttons in a wrapping row), and one native **Details** disclosure collapsed by default; **Details** holds full syntax, the Sage equivalent, remaining examples, entry notes, Collections buttons, template chips, readable backend capability limits, and manifest notes, with no duplicate capability paragraph outside **Details**. **Details** resets collapsed on first open, contextual entry change, and close/reopen, preserves expanded state for the same entry across redraws and Rail/Desk layout switches, and toggles by click or by focusing it and pressing Enter/Space with visible focus treatment and accessible expanded state; F1 entry selection and example/template/Guided tour actions are unchanged, text wraps in narrow windows and follows active light/dark/editor color schemes, and narrow Help opens as a drawer with a Close Help button. Header Examples/help Collections buttons open the Examples, Formulas & Constants browser with curated examples, 500+ formulas (with inline Formula workbench inputs, units, and Calculate/Insert into input), and static Sage plus runtime SciPy constants on SageMath/SymPy (Qalculate! shows its built-in Qalculate! catalog; Maxima, PARI/GP, GNU Octave, and Julia show friendly unavailable constants notes). The offline Guide tab (Help panel Guide & reference) embeds docs/guide topics and clickable examples that load without running. Header Export writes PDF, Typst, or LaTeX history with Settings overrides: custom Typst templates need `// LOCALCAS_HISTORY_BODY`; a custom LaTeX preamble precedes `\\begin{document}`. PDF needs pandoc and typst, Typst needs pandoc, and LaTeX writes `.tex` without invoking a compiler (validate with pdflatex). Entries run oldest to newest: direct results use =, relational outcomes use `\\Rightarrow`, raw `sage:` is escaped safely, and plots composite over background with a missing-image placeholder. Clean export (typeset only) emits typeset inputs/results and available plots, omitting raw Sage code, stdout, text fallbacks, labels, errors, cancelled/pending entries, and missing images. While an export runs, the header notice offers Cancel, reports Export cancelled. cleanly, and re-enables Export. Exports save atomically under XDG_DOWNLOAD_DIR or ~/Downloads; imported Typst packages may use typst's package cache. In-place assist: `#` opens a searchable constants picker with preferred short aliases (`#c`, `#hbar`, `#k_B`, `#N_A`), specific alias rows, fallback `#slug`, and static Sage constants with a friendly unavailable note if SciPy is absent. Unit pickers open after `unit(` and after `to ` / `-> ` with trailing whitespace; `Ctrl+Space` at a unit position such as `9.81 ` opens full searchable picker grouped by category. Conversion pickers are dimension-compatible when reliably inferrable (`5 m to ` length including `ft`/`in`/`km`, `100 km/h to ` speed, temperature); unknown dimensions show all grouped units searchable. Completions show signature, description, and example with contextual ranking by input context: common supported commands (`int`, `d/dx`, `solve`, `simplify`, `plot`) first at empty/top-level positions, then other commands, functions, session variables, units, and constants; session variables and constants first inside call arguments; functions and mathematical constants first after operators/operands; functions first in function contexts; units first at unit positions and conversion targets; and constants first in the `#` picker. Usage-ranked completions learn only from accepted suggestions (`Tab` while a popup is open or click, not highlighting or popup open) and persist deterministic bounded frequency plus recency-bucket counters atomically in `$XDG_CONFIG_HOME/localcas/usage.json` (missing, corrupt, or wrong-version files load empty); usage reorders rows only within the same context tier, ties keep stable registry/catalog order, and ranking makes no worker or network calls. Capability filtering withholds unsupported commands, functions, constants, and units using the active backend's capabilities and manifest syntax metadata while keeping unknown entries visible; learned usage never restores hidden rows or overrides context tiers, and dedicated `#`/unit/conversion pickers remain capability-aware and stale-free. Accepting compatible command rows applies Help template skeletons: `int` inserts `int  dx` with the cursor between the two spaces (typing `x^2` yields `int x^2 dx`), and the duplicate `dx` guard uses `int ` with the cursor after the space and preserves an existing standalone `dx` suffix with optional leading whitespace; `d/dx` inserts `d/dx `, `solve` inserts `solve(, x)`, and `plot` inserts `plot(, x=-5..5)`. Acceptance replaces only the trigger span, preserves suffix text, falls back to plain insertion for rows without a template, and only edits input/cursor/focus without auto-evaluating, submitting, changing history, or calling a worker or the network. Settings has a keyboard-accessible **Reset completion usage** button that clears learned counters, removes `usage.json`, shows `Completion usage reset.`, and refreshes any open completion popup while preserving editor input, history, selection, and saved settings. Opening Settings focuses the **CAS backend dropdown** and traps `Tab`/`Shift+Tab` within the dialog controls (wrapping at both ends); `Esc`, backdrop click, **Save**, **Cancel**, or **Guided tour** closes Settings and returns focus to the editor, and the dialog exposes the accessible name `Settings` with native control labels including the visible `CAS backend` label for the dropdown. The guided tour callout exposes an accessible region with a status-role step/progress label (`Step <n> of 8: <title>`) and visible-focus native buttons; while the tour is active, `Alt+Left`/`Alt+Right` move back/next (`Alt+Right` finishes on the last step), `Alt+T` activates Try it on the demo step, and `Esc` skips, while ordinary typing and `Enter` still reach the editor; navigating, finishing, skipping, or pressing `Esc` restores editor focus. Keyboard model: `Enter` always evaluates; `Ctrl+Space` opens assist when the editor is focused and no popup is open; while open, `Tab` or a mouse click accepts the highlighted suggestion, `Shift+Tab` selects previous, `Up`/`Down` move selection and scroll the highlighted row into view, and typing filters, with selected-row metadata outside the scrolling list so it stays visible in long lists and narrow windows; with no popup open, `Tab`/`Shift+Tab` move keyboard focus out of the editor and `Up`/`Down` recall history; `Esc` dismisses the guided tour first, then an open result-card `Convert to…` picker without clearing editor input or the assist/completion popup (restoring editor focus), then the assist/completion popup, then clears input, gated to the focused editor or an active popup; ordinary typing never auto-opens a popup. The result-card `Convert to…` picker opens with its search field focused (persistent accessible name and description), typing filters, `Up`/`Down` move and scroll the highlighted compatible row into view, `Enter` accepts it, and closing restores editor focus. Popups work in Rail and Desk layouts, active color schemes, and narrow windows. Custom Desk history and browser rows expose actionable AccessKit roles with full labels/descriptions, visual child labels under a hidden accessibility subtree, selected state, Space/Enter activation, text-click non-selection, and scheme-aware focus strokes. Desk result header and Desk history rows show distinct non-color-only glyphs (`…` Pending, `●` Result, `▲` Plot, `×` Error, `○` Cancelled) with scheme colors, and Desk and Rail expose accessible `Role::Status` detail (`Error: <message>`, `Status: <detail>` on Desk history rows). Long content wraps or truncates with full tooltip/accessibility text (including `Copy Typst failed: <message>` in compact Rail and the inert one-row (at most 24 px) inline help strip). Result-card copy actions show brief accessible confirmation without changing focus, history, or selection. Header notices wrap; replay warnings show `⚠ Warning:` with a focusable `Dismiss` button (tooltip `Dismiss replay warning`), and error status pills open Settings by click/Enter/Space with full detail; Rail compact reservations and Help compact layout stay unchanged. Inline help strip: a read-only single-line preview of the recognized command/function/constant/unit at the cursor; it never inserts text, steals focus, or submits, disappears off-token, truncates with an ellipsis while keeping its full help text available through its hover tooltip and accessibility description, and F1/Help still opens this full contextual Help panel. Quick fixes: inline diagnostic and error-card buttons by the backend copy action (Copy Sage on SageMath entries, Copy SymPy on SymPy entries, Copy Maxima on Maxima entries, Copy Qalculate on Qalculate! entries, Copy PARI/GP on PARI/GP entries, Copy Octave on GNU Octave entries, Copy Julia on Julia entries; `unit(fot)` -> `Replace fot with ft`, `simplfy(x)` -> `Replace simplfy with simplify`, `#sped_of_light` -> `Replace with #c`, `(2 + 3` -> `Add )`, `x^2 = 4` -> `Use == to solve`, `5 m to s` -> `Replace s with m`, `x + y == 3` -> `Solve for x`/`Solve for y`) rewrite at exact token/span, refresh preview and diagnostics, focus the editor, and never auto-evaluate, submit, or change history/selection (tooltips note Enter/submit). Raw `sage:`, valid assignments (`x = 4`, `phi = const`), and explicit `solve(...)` show no fixes. Buttons are native keyboard-accessible, deterministic, deduplicated, capped at three per rule, wrap in narrow windows, work in Rail/Desk layouts/color schemes, with no new worker calls or dependencies. CAS backends: Settings has a **CAS backend dropdown** (`SageMath (default)` or a loaded backend) with `Checking…`, `Available`, discovered version, or `Unavailable` statuses, **Refresh**, and details; discovery auto-detects at startup and when Settings opens, overrides take precedence, probes are bounded, argv-only, no shell, and offline, and new manifests require restart; unavailable/unknown custom entries stay selectable/persisted with readable raw ids. Settings shows active status/errors and a capability summary, and sets Sage Python/SymPy Python/Maxima executable/Qalculate! executable/PARI/GP executable/GNU Octave executable/Julia executable overrides (with `qalc_path`/`gp_path`/`octave_path`/`julia_path`; `LOCALCAS_QALC_PATH`/`LOCALCAS_QALC_VERSION`, `LOCALCAS_GP_PATH`/`LOCALCAS_GP_VERSION`, `LOCALCAS_GP_TIMEOUT_MS`, `LOCALCAS_OCTAVE_PATH`/`LOCALCAS_OCTAVE_VERSION`, `LOCALCAS_OCTAVE_TIMEOUT_MS`, `LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION`, and `LOCALCAS_JULIA_TIMEOUT_MS` default `5000` ms supported); Save switches/restarts the worker and Cancel discards drafts. SageMath supports all localcas features; SymPy supports a documented subset; Maxima supports a smaller subset (symbolic/numeric evaluation, exact rationals, calculus, matrices, solve, complex numbers, combinatorics, assignments, and replay); Qalculate! supports a calculator-focused subset (symbolic/numeric evaluation, exact rationals, calculus `int`/`d/dx`/`sum`/`prod`, single-equation solve, complex numbers, combinatorics, units and conversions, curated physical constants, assignments, and replay) with free/bound variables limited to `x`, `y`, `z`, and `n` and rejects unavailable families (matrices, vectors, plots, raw code, ODE/PDE, distributions, statistics, transforms, advanced helpers, `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, symbolic constant declarations, solve systems) with diagnostics naming SageMath in Settings; PARI/GP supports algebra, matrices, complex, combinatorics, assignments, and replay with normalized output; rejects calculus, solve/equations, units/constants, plots, raw code, symbolic transcendentals, and other unavailable families naming SageMath in Settings; GNU Octave supports a numeric/matrix/vector/complex subset (numeric evaluation, matrices, vectors, complex numbers, assignments, and replay) and rejects symbolic evaluation, exact rationals, calculus, solve/equations, ODE/PDE, combinatorics, distributions, statistics, transforms, units/constants, plots, raw code, and advanced helpers with GNU Octave diagnostics naming SageMath in Settings, with `GNU Octave — GNU Octave 11.3.0`-style discovery from `octave-cli --version` and `GNU Octave not found — check Settings` / `GNU Octave error — check Settings` statuses; Julia supports numeric evaluation, exact rationals, matrices (space-separated cell literals), vectors, complex numbers, combinatorics, assignments, and replay and rejects symbolic evaluation, calculus, solve/equations, ODE/PDE, distributions, statistics, transforms, units/constants, plots, raw code, and advanced helpers with Julia diagnostics naming SageMath in Settings, with `Julia — Julia 1.12.3`-style discovery from `julia --version` and `Julia not found — check Settings` / `Julia error — check Settings` statuses; the Help panel shows active-backend capability notes and the Guide includes CAS backends. Maxima has no physical constants or constants catalog and its `#` picker is empty with a capability note. Qalculate! uses its built-in catalog (5 mathematical plus 19 physical constants, provenance `Qalculate! built-in catalog`, no Sage or SciPy rows) with unit composition and rejects unsupported constants such as `#Wien`. PARI/GP has no physical constants (`Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.`) or stale rows. GNU Octave has no physical constants either: its Constants tab shows `Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, its `#` picker stays empty with the capability note, and `#name` is rejected before worker dispatch. Julia has no physical constants: its Constants tab shows `Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, its `#` picker stays empty with the capability note, and `#name` is rejected before worker dispatch. Switching preserves completed history and selection, cancels pending entries, clears replay warnings, resets the 12 static Sage mathematical constants while reloading SciPy constants on SageMath/SymPy, installs the built-in Qalculate! catalog ready on Qalculate!, shows Maxima, PARI/GP, GNU Octave, and Julia unavailable notes, and re-lowers the preview; history keeps provenance badges and Copy Sage/Copy SymPy/Copy Maxima/Copy Qalculate/Copy PARI/GP/Copy Octave/Copy Julia labels (`Octave code:` and `Julia code:` tooltips) and is not replayed into another backend. TOML backend manifests (schema v2) load `$XDG_CONFIG_HOME/localcas/manifests`; custom manifests and built-in GNU Octave and Julia use generic `manifest` lowering with JSON-lines scripts (no result-normalization rules) or `oneshot_cli`, direct `[discovery.target]` (`version_regex`/`probe_timeout_secs`/`startup_error`), or external `[catalog]` JSON/TOML metadata; the five core built-ins use transitional `builtin_adapter`; invalid manifests report per-file errors; launch uses argv, no shell interpolation, confined scripts; `src/cas/manifests/pari_gp.toml`, `src/cas/manifests/octave.toml` (embedded proxy `src/cas/worker/octave_worker.py`, `lowering = \"manifest\"`, `[catalog] kind = \"none\"`, `raw_prefix = \"octave:\"` rejected), and `src/cas/manifests/julia.toml` (embedded base-stdlib proxy `src/cas/worker/julia_worker.py`, `lowering = \"manifest\"`, `exact_divide_operator = \"//\"`, `[catalog] kind = \"none\"`, `raw_prefix = \"julia:\"` rejected); offline with no network access. Headless CLI: `localcas eval`, `backends`, `check`, and `serve --stdio` use protocol v1 (see the CLI and stdio protocol guide).",
        ),
    },
    HelpEntry {
        key: "int",
        title: "Integral",
        category: "Calculus",
        summary: "Integrate an expression with respect to a variable, optionally over bounds, or walk through SymPy manualintegrate steps with steps(...); Qalculate! supports ordinary integrals with x/y/z/n bound variables, while PARI/GP, GNU Octave, and Julia reject integrals and calculus.",
        syntax: &[
            "int <integrand> d<var>",
            "int <integrand> d<var>, <var>=<lower>..<upper>",
            "int <lower>..<upper> <integrand> d<var>",
            "steps(int <integrand> d<var>, <var>=<lower>..<upper>)  (all three integral forms inside steps(...))",
        ],
        examples: &[
            HelpExample { input: "int x^2 dx" },
            HelpExample {
                input: "int x^2 sin(x) dx, x=0..pi",
            },
            HelpExample {
                input: "int 1/(1+x^2) dx, x=-inf..inf",
            },
            HelpExample {
                input: "int 0..pi sin(x) dx",
            },
            HelpExample {
                input: "int exp(-x^2) dx",
            },
            HelpExample {
                input: "steps(int x^2 dx)",
            },
            HelpExample {
                input: "steps(int 0..1 x^2 dx)",
            },
        ],
        sage_equivalent: "integrate(x**2*sin(x), (x, 0, pi)); steps(...) lowers to __localcas_integration_steps__(integrand, 'var', lower_or_None, upper_or_None)",
        note: Some(
            "Leading bounds must be bound atoms (number, constant or identifier, signed atom, or parenthesized expression), e.g. `int 0..(2*pi) x dx`. In the comma form, bounds may be any expression. `int` takes the following expression as its integrand up to the differential. `steps(...)` takes exactly one integral argument in any of the same three forms, e.g. `steps(int x^2 dx)` or `steps(int 0..1 x^2 dx)`, and renders a SymPy `manualintegrate` walkthrough listing each rule, sub-integrand, and intermediate antiderivative: power, constant, reciprocal, trig/exp, arctan, and erf rules plus substitution, rewrite, and integration by parts (including cyclic parts). Indefinite results end in `+ C`; definite results evaluate the antiderivative at the bounds and include the evaluation step. Unsupported integrands and divergent or unevaluable bounds give a friendly error suggesting `int(...)` or simplify, non-integral/wrong-arity/nested `steps(...)` calls give positioned parser diagnostics, and unit-bearing expressions are rejected; the worker survives errors. Results typeset in LaTeX with an `\\begin{aligned}...\\end{aligned}` environment and multi-line plain text; Desk result cards render multi-line `steps(...)`/Value math at normal result text size without a plot-height cap, while Rail history cards keep the height-bounded math preview; the shared result card also shows a `Show steps` button for completed successful top-level integral results such as `int x^2 dx`, which submits the wrapped `steps(...)` walkthrough as a new pending history entry without clearing or replacing the editor input; it is hidden for inputs already using `steps(...)`, non-integral results, pending/plot/raw/error/cancelled entries. Copy Sage lowers `steps(...)` to `__localcas_integration_steps__(integrand, 'var', lower_or_None, upper_or_None)` (indefinite bounds are `None`). The wrapped `Next steps` row rendered after the copy and `Show steps` actions derives scalar actions from the input AST only for successful scalar unit-free expressions with one free variable: `Plot` (`plot(expr, var=-5..5)`), `Differentiate` (`d/dvar (expr)`) and `Integrate` (`int (expr) dvar`) only for a single-character differential variable, and `Solve = 0` (`expr == 0`), in that order, with the derived input shown in each tooltip. Clicking a Next steps action (like `Show steps` and conversion selection) submits it as a new pending, selected history entry through the normal bridge path without clearing or replacing editor input, diagnostics, assist popups, or focus; worker errors from derived entries appear in the new entry while the worker survives. `Next steps` is hidden for pending/cancelled/error/plot/raw entries, parse failures, constant declarations, and when no action compiles or applies; `Show steps` and copy actions are unchanged. Ordinary `int` integrals work on both SageMath and SymPy and also on Maxima and Qalculate!; `steps(...)` walkthroughs and the `Show steps` button require the SageMath backend (advanced Sage-only helpers are unavailable on SymPy and Maxima, and on Qalculate! and PARI/GP). Qalculate! lowers `int x^2 dx` to `integrate(x^2)` and `int 0..1 x^2 dx` to `integrate(x^2, 0, 1, x)`, limits bound variables to `x`, `y`, `z`, and `n`, distinguishes friendly and Qalculate! `integrate(...)` argument orders using allowed bound variables and rejects ambiguous orders where both the second and fourth arguments are bound variables, and rejects `limit`, `taylor`, `nint`, `find_root`, `nsolve`, and `approx` with Qalculate! diagnostics naming SageMath in Settings. PARI/GP has no calculus support and rejects `int`, `integrate`, `d/dx`, `diff`, `limit`, `sum`, `prod`, `taylor`, `nint`, and `find_root` before worker dispatch with PARI/GP diagnostics naming SageMath in Settings; its scalar next steps (Plot, Differentiate, Integrate, Solve = 0) are hidden while matrix actions remain. GNU Octave also has no calculus support (no symbolic evaluation or solve) and rejects `int`, `integrate`, `d/dx`, `diff`, `limit`, `sum`, `prod`, `taylor`, `nint`, and `find_root` before worker dispatch with GNU Octave diagnostics naming SageMath in Settings; all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) are hidden while matrix actions remain. Julia also has no calculus support (no symbolic evaluation or solve) and rejects `int`, `integrate`, `d/dx`, `diff`, `limit`, `sum`, `prod`, `taylor`, `nint`, and `find_root` before worker dispatch with Julia diagnostics naming SageMath in Settings; all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) are hidden while matrix actions remain.",
        ),
    },
    HelpEntry {
        key: "derivative",
        title: "Derivative",
        category: "Calculus",
        summary: "Differentiate an expression with respect to a variable; Qalculate! supports derivatives with x/y/z/n bound variables, while PARI/GP, GNU Octave, and Julia reject derivatives.",
        syntax: &["d/d<var> <expression>"],
        examples: &[
            HelpExample {
                input: "d/dx (x^3 e^x)",
            },
            HelpExample { input: "d/dx sin(x)" },
            HelpExample {
                input: "d/dx (sin(x) cos(x))",
            },
            HelpExample { input: "d/dx ln(x)" },
        ],
        sage_equivalent: "diff(x**3*e**x, x)",
        note: Some(
            "Greek variables work too, e.g. `d/dθ sin(θ)`. `d/d` takes the following expression as its operand. Derivatives work on SageMath, SymPy, Maxima, and Qalculate!; Qalculate! lowers `d/dx sin(x)` to `diff(sin(x), x)` and limits bound variables to `x`, `y`, `z`, and `n` (other bound variables get a Qalculate! diagnostic naming SageMath in Settings). PARI/GP has no symbolic calculus and rejects `d/dx`/`diff` before worker dispatch with a PARI/GP diagnostic naming SageMath in Settings. GNU Octave also has no symbolic calculus and rejects `d/dx`/`diff` before worker dispatch with a GNU Octave diagnostic naming SageMath in Settings. Julia also has no symbolic calculus and rejects `d/dx`/`diff` before worker dispatch with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "limit",
        title: "Limit",
        category: "Calculus",
        summary: "Take the limit of an expression as a variable approaches a value.",
        syntax: &["lim <var>-><target> <expression>"],
        examples: &[
            HelpExample {
                input: "lim x->0 sin(x)/x",
            },
            HelpExample { input: "lim x->-inf 1/x" },
            HelpExample {
                input: "lim x->inf (1 + 1/x)^x",
            },
            HelpExample {
                input: "lim x->(pi/2) sin(x)",
            },
        ],
        sage_equivalent: "limit(sin(x)/x, x=0)",
        note: Some(
            "The target must be a bound atom; parenthesize expressions such as `lim x->(pi/2) sin(x)`. Limits are unsupported on Qalculate!, which rejects `limit` before worker dispatch with a Qalculate! diagnostic naming SageMath in Settings. PARI/GP also has no limit/calculus support and rejects `limit`/`lim` before worker dispatch with a PARI/GP diagnostic naming SageMath in Settings. GNU Octave also has no limit/calculus support and rejects `limit`/`lim` before worker dispatch with a GNU Octave diagnostic naming SageMath in Settings. Julia also has no limit/calculus support and rejects `limit`/`lim` before worker dispatch with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "sum",
        title: "Sum",
        category: "Calculus",
        summary: "Sum a term over an integer range; `Σ` is accepted as an alias; Qalculate! supports sums with x/y/z/n bound variables, while PARI/GP, GNU Octave, and Julia reject sums as calculus.",
        syntax: &[
            "sum <expr>, <var>=<lower>..<upper>",
            "Σ <expr>, <var>=<lower>..<upper>",
        ],
        examples: &[
            HelpExample {
                input: "sum 1/n^2, n=1..inf",
            },
            HelpExample { input: "sum n, n=1..10" },
            HelpExample {
                input: "sum n^2, n=1..10",
            },
            HelpExample {
                input: "sum 1/n^2, n=1..20",
            },
        ],
        sage_equivalent: "sum(1/n**2, n, 1, oo)",
        note: Some("`inf` or `∞` may be used for an infinite upper limit. Sums work on SageMath, SymPy, Maxima, and Qalculate!; finite sums evaluate on Qalculate!, while `sum 1/n^2, n=1..inf` lowers to `sum(1/n^2, 1, infinity, n)` and Qalculate! returns the unevaluated symbolic sum `sum(1/n^2,1,+infinity)` rather than a numeric value. Qalculate! limits bound variables to `x`, `y`, `z`, and `n`, and rejects ambiguous call forms such as `sum(x, n, a, x)` where both the second and fourth arguments are allowed bound variables. PARI/GP has no calculus support and rejects `sum` before worker dispatch with a PARI/GP diagnostic naming SageMath in Settings. GNU Octave also has no calculus support and rejects `sum` before worker dispatch with a GNU Octave diagnostic naming SageMath in Settings. Julia also has no calculus support and rejects `sum` before worker dispatch with a Julia diagnostic naming SageMath in Settings."),
    },
    HelpEntry {
        key: "prod",
        title: "Product",
        category: "Calculus",
        summary: "Multiply a term over a range; `∏` is accepted as an alias; Qalculate! supports products with x/y/z/n bound variables, while PARI/GP, GNU Octave, and Julia reject products as calculus.",
        syntax: &[
            "prod <expr>, <var>=<lower>..<upper>",
            "∏ <expr>, <var>=<lower>..<upper>",
        ],
        examples: &[
            HelpExample { input: "prod n, n=1..5" },
            HelpExample {
                input: "prod 1/n^2, n=1..10",
            },
            HelpExample {
                input: "prod n^2, n=1..4",
            },
            HelpExample {
                input: "prod (1 + 1/n), n=1..10",
            },
        ],
        sage_equivalent: "product(n, n, 1, 5)",
        note: Some(
            "`inf` or `∞` may be used for an infinite upper limit. Products work on SageMath, SymPy, Maxima, and Qalculate!; Qalculate! lowers `prod n, n=1..5` to `product(n, 1, 5, n)` and limits bound variables to `x`, `y`, `z`, and `n`. PARI/GP has no calculus support and rejects `prod`/`product` before worker dispatch with a PARI/GP diagnostic naming SageMath in Settings. GNU Octave also has no calculus support and rejects `prod`/`product` before worker dispatch with a GNU Octave diagnostic naming SageMath in Settings. Julia also has no calculus support and rejects `prod`/`product` before worker dispatch with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "taylor",
        title: "Taylor expansions",
        category: "Calculus",
        summary: "Expand an expression as a truncated Taylor polynomial about a point (Maclaurin by default); Qalculate!, PARI/GP, GNU Octave, and Julia reject Taylor expansions.",
        syntax: &[
            "taylor(expr)",
            "taylor(expr, x=a)",
            "taylor(expr, x=a, n)",
        ],
        examples: &[
            HelpExample {
                input: "taylor(sin(x))",
            },
            HelpExample {
                input: "taylor(ln(x), x=1)",
            },
            HelpExample {
                input: "taylor(exp(x), x=0, 5)",
            },
        ],
        sage_equivalent: "f.taylor(x, a, n)",
        note: Some(
            "Defaults are a=0 (Maclaurin) and n=3, keeping terms through degree n as a truncated polynomial (no big-O remainder). With one argument, the expansion variable is inferred only when the expression has exactly one free symbol; otherwise pass it explicitly, e.g. `taylor(x*y, x=0)`. Maxima requires an explicit expansion variable and rejects `taylor(expr)` without one; use `taylor(expr, x=0)` or SageMath for inferred-variable Taylor input. Qalculate! rejects `taylor` with a Qalculate! diagnostic naming SageMath in Settings. PARI/GP has no Taylor/calculus support and rejects `taylor` before worker dispatch with a PARI/GP diagnostic naming SageMath in Settings. GNU Octave also has no Taylor/calculus support and rejects `taylor` before worker dispatch with a GNU Octave diagnostic naming SageMath in Settings. Julia also has no Taylor/calculus support and rejects `taylor` before worker dispatch with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "inspect",
        title: "Function Inspect",
        category: "Calculus",
        summary: "Inspect a single-variable function in one explicit analysis: output-first overview, simplified/equivalent forms, typeset formulas with copy/insert actions, shared interactive plot with shape-coded markers, derivatives and sign/concavity intervals, Taylor/Maclaurin series, roots, real stationary points/extrema, finite limits/asymptotes, symmetry, polynomial anatomy, notable values, per-result provenance, explicit not-computed gaps, honest unsupported notes, and framed grouped section cards.",
        syntax: &[
            "inspect(expr)",
            "Inspect button on a completed scalar result card",
        ],
        examples: &[
            HelpExample { input: "inspect(x^3 - 3*x)" },
            HelpExample { input: "inspect(sin(x)/x)" },
            HelpExample { input: "inspect(1/(x^2 - 1))" },
        ],
        sage_equivalent: "__localcas_inspect__(x**3 - 3*x, 'x', 0, 3, -5, 5)",
        note: Some(
            "`inspect(expr)` is an explicit command entry point; it opens the same Inspect view as the visible **Inspect** button on suitable completed scalar result cards (unit-free single-variable expressions or assignment right-hand sides, with `i`/`I` treated as imaginary units). Pressing Enter or clicking Inspect submits one explicit analysis request through the normal lowering/worker path; typing or editing range/point/order controls never submits automatically. SageMath returns the richest analysis (including structured plot data on the shared `egui_plot` canvas/renderer with range controls, Reset view, Auto-fit, Equal aspect, Grid, series visibility, Reset range, shape/line-style-coded markers, and optional antiderivative/arc-length/curvature); SymPy returns the symbolic calculus subset (forms, derivatives, series, real/complex roots, real stationary points, finite limits, polynomial anatomy, notable values) and reports the plot as unsupported with a note naming SageMath. Maxima, Qalculate!, PARI/GP, GNU Octave, Julia, and custom backends show the overview plus clear per-section unsupported reasons rather than stale or guessed values. Stationary points include only real roots and classify flat/higher-order extrema by the first nonzero derivative (`x^4` is a local minimum); only finite limits become asymptotes (oscillatory/non-convergent limits such as `AccumBounds`/`ind` and unevaluated limits stay explicit limits). Provenance is per result (`exact / symbolic`, `numeric`, `structural (from parsed input)`, `unsupported / not computed`, or `not computed`); numeric approximations, sampled intervals/plots, notable values, definite integrals, and arc lengths are labelled numeric, and unsupported backends never render as numeric. Equivalent forms show per-form ok/unsupported/error status, explicit reasons, and domain caveats without silently dropping failed forms. Real-root intervals are approximate brackets (numeric) with sampled sign changes. Extended analyses that are not implemented are listed explicitly as Not computed gaps (plot overlays, chosen-point evaluation control, complex poles/residues/branch cuts, convergence radius/precision estimates, surface/volume/area-between-curves/inverse/intersection geometry, amplitude/phase/vertex/axis/focus family properties, and multivariable inspection). The Inspect view opens as a themed non-modal window in Rail and Desk layouts and narrow windows, exposes accessible names/status/errors, closes with Esc or **Close Inspect** and restores editor focus, and follows the active app color scheme live; its formulas and full plot window are typeset with the shared math renderer (unparseable or unrasterizable formulas fall back to monospace) while **Copy** and (when friendly-parseable) **Insert** actions remain (insert edits the input only, never auto-evaluates), table/section actions copy text/CSV, **Update range** / **Update series** rerun explicitly with the chosen range or Taylor point/order (defaults a=0, n=3), and plot **Open interactive plot window** opens or raises the shared styled plot window with a framed header and grouped section cards, **Copy CSV**, **Copy summary**, and copy confirmations in both windows without creating history entries. Inspect results cache in bounded in-memory storage keyed by backend/session state/expression/range/series controls and clear on session/backend changes; stale/cancelled responses after close or backend switch are ignored, and unsupported/error sections stay visible without being hidden.",
        ),
    },
    HelpEntry {
        key: "numerics",
        title: "Numerical methods",
        category: "Calculus",
        summary: "Numerically integrate a definite integral, find a bracketed root, or solve an equation from a starting guess; Qalculate!, PARI/GP, GNU Octave, and Julia reject these numerical methods.",
        syntax: &[
            "nint(expr, x=a..b)",
            "nint <integrand> <a>..<b>",
            "find_root(expr-or-equation, x=a..b)",
            "nsolve(equation, x=guess)",
        ],
        examples: &[
            HelpExample {
                input: "nint(sin(x), x=0..pi)",
            },
            HelpExample {
                input: "nint x^2 0..4",
            },
            HelpExample {
                input: "nint(exp(-x^2), x=-inf..inf)",
            },
            HelpExample {
                input: "find_root(x^2 = 4, x=0..3)",
            },
            HelpExample {
                input: "nsolve(cos(x) = x, x=0.7)",
            },
        ],
        sage_equivalent: "numerical_integral(expr, a, b)[0]; find_root(expr-or-equation, a, b); sympy.nsolve(lhs-rhs, Symbol(var), guess)",
        note: Some(
            "All three commands require an explicit range or guess: `nint` and `find_root` take `x=a..b` (bounds are expressions and may use `inf`/`-inf`), while `nsolve` takes `x=guess` with a single scalar starting guess (not a `..` range). `nint` computes a numerical definite integral through Sage's `numerical_integral` and returns only the numeric value (error estimate discarded): `nint(sin(x), x=0..pi)` → `2.0` and `nint(exp(-x^2), x=-inf..inf)` → `1.7724538509055139`. The prefix shorthand `nint <integrand> <a>..<b>` (for example `nint x^2 0..4` or `nint sin(x) 0..pi`) infers the integration variable when the integrand has exactly one free variable; otherwise it reports a friendly diagnostic pointing to the explicit call form `nint(expr, x=a..b)`. `find_root` accepts either an expression or an equation and needs a sign change over the bracket, e.g. `find_root(x^2 = 4, x=0..3)` and `find_root(x^2 - 4, x=0..3)` → `2.0`; no sign change or an invalid bracket gives a friendly error. `nsolve` requires an equation with `=` or `==` and a numeric guess and uses SymPy's `nsolve` (Sage 10.10 has no global `nsolve`), e.g. `nsolve(cos(x) = x, x=0.7)` → `0.739085133215161`; non-convergence gives a friendly error suggesting another starting guess. Results are floating-point approximations shown at full precision; optional precision/digits is not supported in this first cut (use `approx` on a symbolic result for decimal control). Variable bindings are validated names and reserved names, including `i`/`I`, are rejected. The declared variable must match the expression's free variable(s); a mismatch gives a friendly error naming the declared variable and found free variables. `nint` accepts constant integrands with no free variables such as `nint(1, x=0..1)`, while `find_root` and `nsolve` require the declared variable to appear. Declared symbolic constants such as `phi = const` count as constants during this validation rather than mismatches, but numeric methods still need them to resolve to numbers (an unresolved symbolic constant gives a friendly error). Top-level `lhs == rhs` equations auto-solve for a single unknown; inside `solve(...)`, `ode(...)`, `find_root(...)`, and `nsolve(...)`, equations use `=` or `==`. Numerical methods (`nint`, `find_root`, `nsolve`), `approx`, and `taylor` are supported on both SageMath and SymPy; ODEs and PDEs require the SageMath backend because the separate SymPy backend disables ODE and PDE solving. Maxima supports `nint`, `find_root`, `approx`, and explicit-variable `taylor`; Maxima rejects `nsolve` as advanced Sage-only helpers and also disables ODE and PDE solving. Qalculate! rejects `nint`, `find_root`, `nsolve`, `approx`, and `taylor` (and `plot`) before worker dispatch with Qalculate! diagnostics naming SageMath in Settings; its bound variables elsewhere are limited to `x`, `y`, `z`, and `n`. PARI/GP rejects `nint`, `find_root`, `nsolve`, `approx`, and `taylor` (and `plot`) before worker dispatch with PARI/GP diagnostics naming SageMath in Settings; it has no calculus or equation-solving support, and its scalar next steps are hidden. GNU Octave rejects `nint`, `find_root`, `nsolve`, `approx`, and `taylor` (and `plot`) before worker dispatch with GNU Octave diagnostics naming SageMath in Settings; it has no calculus or equation-solving support, and its scalar next steps are hidden while matrix actions remain. Julia rejects `nint`, `find_root`, `nsolve`, `approx`, and `taylor` (and `plot`) before worker dispatch with Julia diagnostics naming SageMath in Settings; it has no calculus or equation-solving support, and its scalar next steps are hidden while matrix actions remain.",
        ),
    },
    HelpEntry {
        key: "ode",
        title: "Differential equations",
        category: "Calculus",
        summary: "Solve first-order linear ODEs and linear constant-coefficient second-order ODEs with prime shorthand or the explicit ode(...) form.",
        syntax: &[
            "y' == k*y  (prime shorthand; y'' for second order)",
            "y' == k*y, y(0) == 1",
            "y'(t) == -lambda*y(t)  (explicit independent variable)",
            "ode(equation, y, x, ics...)  (equation uses = or ==)",
        ],
        examples: &[
            HelpExample {
                input: "y' == k*y",
            },
            HelpExample {
                input: "y'' + omega^2 y == 0",
            },
            HelpExample {
                input: "y' == k*y, y(0) == 1",
            },
            HelpExample {
                input: "y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0",
            },
            HelpExample {
                input: "y'(t) == -lambda*y(t)",
            },
            HelpExample {
                input: "ode(y' = k*y, y, x)",
            },
        ],
        sage_equivalent: "sympy.dsolve(Eq(Function('y')(x).diff(x), k*Function('y')(x)), Function('y')(x)); Sage desolve reference: desolve(diff(y(x), x) == k*y(x), y(x))",
        note: Some(
            "Prime notation is a postfix derivative on the dependent name: `y'` is the first derivative with respect to the default independent variable `x`, `y''` is second order, and `y'(t)`/`y''(t)` name an explicit independent variable `t`. The prime is distinct from factorial `!` (postfix factorial is supported; see Combinatorics and factorials). At the top level, a differential equation with `==` auto-solves: `y' == k*y`, `y'(t) == -lambda*y(t)`, `y'' + omega^2 y == 0`; optional comma-separated initial conditions also use `==`, e.g. `y' == k*y, y(0) == 1` or `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0`. Initial conditions are `y(point) == value` or `y'(point) == value`; when supplied, their count and derivative orders must match the ODE order (one for first order, `y` and `y'` for second order). The explicit form `ode(equation, y, x)` accepts the equation with `=` or `==` (do not mix the two) and optional initial conditions such as `ode(y' = k*y, y, x, y(0) = 1)`; use it for disambiguation and embedded use. Supported scope is first-order linear ODEs and linear constant-coefficient second-order ODEs, homogeneous or with simple forcing; higher-order equations, systems, nonlinear equations, malformed primes, conflicting independent variables, and reserved or imaginary bindings (`i`/`I`) are rejected with friendly diagnostics. Algebraic equations with `==` and no derivative are handled by the top-level equation auto-solve shorthand for a single unknown (use solve(equation, variable) or solve([equations], [variables]) for explicit control). Non-dependent symbols such as `k`, `omega`, and `lambda`, and declared symbolic constants such as `phi = const`, remain symbolic parameters. Localcas solves ODEs with SymPy's `dsolve` because Sage 10.10's `desolve` is brittle for unconstrained second-order parameters; for reference, the equivalent Sage command is `desolve(diff(y(x), x) == k*y(x), y(x))`. General solutions keep arbitrary constants (`C1`, `C2`) and harmonic families may display in exponential or trigonometric form; with initial conditions results simplify, e.g. `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0` gives `y(x) = cos(omega*x)`. ODE solving requires the SageMath backend; the separate SymPy backend rejects `y' == ...` and `ode(...)` with an unsupported diagnostic naming SageMath in Settings. Maxima also rejects `y' == ...` and `ode(...)` under ODE solving with a diagnostic naming SageMath in Settings. Qalculate! also rejects `y' == ...` and `ode(...)` under ODE solving with a Qalculate! diagnostic naming SageMath in Settings. PARI/GP also rejects `y' == ...` and `ode(...)` under ODE solving with a PARI/GP diagnostic naming SageMath in Settings. GNU Octave also rejects `y' == ...` and `ode(...)` under ODE solving with a GNU Octave diagnostic naming SageMath in Settings. Julia also rejects `y' == ...` and `ode(...)` under ODE solving with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "pde",
        title: "Partial differential equations",
        category: "Calculus",
        summary: "Solve first-order PDEs with textbook suffix shorthand in a top-level == equation; higher-order and unsupported PDEs explain the first-order-only limit.",
        syntax: &[
            "u_t + c*u_x == 0  (suffix shorthand in a top-level == equation)",
            "u_tt, u_xx, u_xy  (repeated/mixed suffixes for higher/mixed partials)",
            "u_t == alpha*u_xx  (parses and previews; higher-order solve fails)",
            "u(x, t)  (dependent function; variables inferred from suffixes)",
        ],
        examples: &[
            HelpExample {
                input: "u_t + c*u_x == 0",
            },
            HelpExample {
                input: "u_t == a*u_x",
            },
            HelpExample {
                input: "u_x + u_y == 0",
            },
            HelpExample {
                input: "u_t == 0",
            },
            HelpExample {
                input: "u_t == alpha*u_xx",
            },
        ],
        sage_equivalent: "sympy.pdsolve(Eq(Derivative(Function('u')(x, t), t) + c*Derivative(Function('u')(x, t), x), 0), Function('u')(x, t))",
        note: Some(
            "Physics-textbook suffix notation is contextual shorthand inside top-level `==` PDE equations: `u_t` is ∂u/∂t, `u_x` is ∂u/∂x, repeated or mixed suffix letters mean higher or mixed partial derivatives (`u_tt`, `u_xx`, `u_xy`), and bare `u` in the same equation refers to the dependent function. The base name is the dependent field (`u`) and independent variables are inferred from the suffix letters present in canonical order `x, y, z, t` filtered to those present (e.g. `u_t + c*u_x == 0` uses `u(x, t)` and `u_x + u_y == 0` uses `u(x, y)`; a lone time derivative `u_t == 0` also uses `u(x, t)` so the general solution is `F(x)`). Suffix interpretation applies only to top-level `==` equations containing at least one `base_<suffix>` identifier whose suffix uses only the letters x, y, z, t; ordinary identifiers such as `v_0`, `T_1`, and `x_max`, uses outside such PDE equations, assignments (`u_t = 5`), `solve(...)`, ODE prime shorthand (`y' == ...`), and raw `sage:` keep their existing meaning. Reserved names and `i`/`I` bases are rejected with positioned parser diagnostics; malformed or inconsistent suffixes, multiple dependent fields, and implicit initial/boundary conditions (not supported in this first cut) get positioned diagnostics. Symbolic parameters such as `c`, `a`, and `alpha` and declared symbolic constants such as `phi = const` remain symbolic. Localcas solves PDEs with SymPy 1.14's `pdsolve`, which only supports first-order PDEs in two independent variables: `u_t + c*u_x == 0` returns `u(x, t) = F(x - c*t)` and `u_t == 0` returns `u(x, t) = F(x)` with general arbitrary function `F`. Higher-order PDEs such as heat `u_t == alpha*u_xx`, wave `u_tt == c^2*u_xx`, and Laplace `u_xx + u_yy == 0`, plus nonlinear or otherwise unsupported/failed `pdsolve` cases, parse and preview normally but fail at solve time with a friendly error stating that only first-order PDEs are currently supported (see https://docs.sympy.org/latest/modules/solvers/pde.html); raw `sage:` remains the escape hatch on SageMath. PDE solving requires the SageMath backend; the separate SymPy backend rejects PDE suffix shorthand with an unsupported diagnostic naming SageMath in Settings. Maxima also rejects PDE suffix shorthand under PDE solving with a diagnostic naming SageMath in Settings. Qalculate! rejects PDE suffix shorthand under PDE solving with a Qalculate! diagnostic naming SageMath in Settings. PARI/GP rejects PDE suffix shorthand and `pde(...)` under PDE solving with a PARI/GP diagnostic naming SageMath in Settings. GNU Octave also rejects PDE suffix shorthand and `pde(...)` under PDE solving with a GNU Octave diagnostic naming SageMath in Settings. Julia also rejects PDE suffix shorthand and `pde(...)` under PDE solving with a Julia diagnostic naming SageMath in Settings. Initial and boundary value problems are out of scope.",
        ),
    },
    HelpEntry {
        key: "transforms",
        title: "Laplace & Fourier transforms",
        category: "Calculus",
        summary: "Compute symbolic Laplace, inverse Laplace, Fourier, and inverse Fourier transforms with explicit source and target variables.",
        syntax: &[
            "laplace(expr, t, s)",
            "inverse_laplace(expr, s, t)",
            "fourier(expr, x, k)",
            "inverse_fourier(expr, k, x)",
        ],
        examples: &[
            HelpExample {
                input: "laplace(1, t, s)",
            },
            HelpExample {
                input: "laplace(exp(-a*t), t, s)",
            },
            HelpExample {
                input: "inverse_laplace(1/(s + a), s, t)",
            },
            HelpExample {
                input: "fourier(exp(-x^2), x, k)",
            },
            HelpExample {
                input: "inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)",
            },
        ],
        sage_equivalent: "sympy.laplace_transform(expr, t, s, noconds=True); sympy.inverse_laplace_transform(F, s, t); sympy.fourier_transform(f, x, k/(2*pi)); sympy.inverse_fourier_transform(F, k, x/(2*pi))/(2*pi); Sage reference: laplace(expr, t, s) and inverse_laplace(F, s, t) (Sage 10.10 inverse_laplace is partial; Sage has no symbolic fourier)",
        note: Some(
            "Four three-argument transform commands are available: `laplace(expr, t, s)`, `inverse_laplace(expr, s, t)`, `fourier(expr, x, k)`, and `inverse_fourier(expr, k, x)`. The first argument must be a scalar expression: equations, vectors, matrices, and lists are rejected at parse time with positioned diagnostics, while runtime non-scalars (such as an assigned vector) give a friendly worker error. The next two arguments are plain identifier variable bindings, must be distinct, and cannot be reserved names or `i`/`I`; malformed, missing, or extra arguments get positioned diagnostics. The source variable may be absent from a constant input such as `laplace(1, t, s)`, but the target variable must be fresh: it cannot appear free in the input expression or be a declared symbolic constant, and declared symbolic constants also cannot be used as source or target variables. Other free symbols (parameters) and declared symbolic constants such as `phi = const` stay symbolic. Laplace uses the standard one-sided transform `∫_0^∞ f(t) e^{-st} dt` via SymPy `laplace_transform(expr, t, s, noconds=True)`: `laplace(1, t, s)` → `1/s`, `laplace(exp(-a*t), t, s)` → `1/(a + s)`, `laplace(t^2, t, s)` → `2/s^3`, and `laplace(sin(omega*t), t, s)` → `omega/(omega^2 + s^2)`. Inverse Laplace uses the causal convention on the domain `t >= 0`: a pure `Heaviside(t)` factor from SymPy's `inverse_laplace_transform(F, s, t)` result is stripped, so `inverse_laplace(1/(s + a), s, t)` → `exp(-a*t)`, `inverse_laplace(1/s, s, t)` → `1`, and `inverse_laplace(s/(s^2 + omega^2), s, t)` → `cos(omega*t)`. Fourier uses the physics angular-frequency non-unitary convention `F(k) = ∫ f(x) e^{-ikx} dx` with inverse `f(x) = (1/(2π)) ∫ F(k) e^{ikx} dk`, implemented with SymPy `fourier_transform` and the `2π` variable scaling: `fourier(exp(-x^2), x, k)` → `sqrt(pi)*exp(-k^2/4)` and `inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)` → `exp(-x^2)`. Localcas evaluates all four transforms with SymPy 1.14 (Sage 10.10 has only a partial `laplace`/`inverse_laplace` and no symbolic `fourier`), then formats results as Sage expressions/LaTeX; equivalent SymPy calls are `laplace_transform`, `inverse_laplace_transform`, `fourier_transform(f, x, k/(2*pi))`, and `inverse_fourier_transform(F, k, x/(2*pi))/(2*pi)`. Unsupported or unevaluated transform objects (`LaplaceTransform`, `InverseLaplaceTransform`, `FourierTransform`, `InverseFourierTransform`, or unevaluated integrals) and SymPy failures return a friendly error naming the command and unsupported form rather than a traceback, and the worker survives; raw `sage:` remains the escape hatch. This first cut covers basic SymPy-evaluable scalar forms; general piecewise, distributional, or assumption-dependent forms may be unsupported. Transform commands require the SageMath backend; the separate SymPy backend rejects `laplace`, `inverse_laplace`, `fourier`, and `inverse_fourier` with an unsupported diagnostic naming SageMath in Settings. Maxima also rejects all four transforms under integral transforms with a diagnostic naming SageMath in Settings. Qalculate! rejects all four transforms under integral transforms with a Qalculate! diagnostic naming SageMath in Settings. PARI/GP rejects all four transforms under integral transforms with a PARI/GP diagnostic naming SageMath in Settings. GNU Octave rejects all four transforms under integral transforms with a GNU Octave diagnostic naming SageMath in Settings. Julia rejects all four transforms under integral transforms with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "vectors",
        title: "Vectors & vector calculus",
        category: "Calculus",
        summary: "Create vectors with brackets, use dot and cross products, and compute norm, gradient, divergence, curl, and Laplacian.",
        syntax: &[
            "[a, b, c]",
            "dot(u, v), cross(u, v), norm(u), u * v, u x v, u×v",
            "grad(f, coords), div(F, coords), curl(F, coords), laplacian(f, coords)",
            "grad(f), laplacian(f) (coords inferred when one free variable)",
        ],
        examples: &[
            HelpExample {
                input: "[1,2,3]*[1,2,3]",
            },
            HelpExample {
                input: "[1,2,3] x [1,2,3]",
            },
            HelpExample {
                input: "dot([1,2,3], [x,y,z])",
            },
            HelpExample {
                input: "cross([x,y,z], [1,2,3])",
            },
            HelpExample {
                input: "norm([1,2,3])",
            },
            HelpExample {
                input: "grad(x^2*y + z^3, [x,y,z])",
            },
            HelpExample {
                input: "div([x^2*y, y*z, z^2], [x,y,z])",
            },
            HelpExample {
                input: "curl([x^2*y, y*z, z^2], [x,y,z])",
            },
            HelpExample {
                input: "laplacian(x^2*y + z^3, [x,y,z])",
            },
        ],
        sage_equivalent: "vector([...]), u.dot_product(v), u.cross_product(v), u.norm(), f.gradient(coords), F.div(coords), F.curl(coords), sum(diff(f, v, 2) for v in coords)",
        note: Some(
            "Vector literals use brackets: `[1, 2, 3]`. A single-bracket literal with top-level semicolons such as `[1; 2; 3]` creates a matrix instead (see Matrices & linear systems), while `[1, 2, 3]` stays a vector. `*` between vectors is the dot product (scalar scaling works on either side), and `x` (or `×`) is the cross-product shortcut only between vector literals: `[1,2,3] x [1,2,3]`; elsewhere `x` stays an ordinary variable, so use `cross(u, v)` for vector variables and `*` for scalar multiplication. Vector components must be scalar expressions (nested vectors are rejected), and vector powers are not supported. `dot`, `cross`, `norm`, `grad`, `div`, `curl`, and `laplacian` are function calls: `div(...)` is a function and `/` remains division. The coordinate list may be omitted for `grad` and `laplacian` (and single-variable vector fields) when the expression has exactly one free symbol; declared symbolic constants count as free symbols, and `div`/`curl` require the coordinate count to match the vector length (so pass `[x, y, z]` explicitly for 3-component fields). Symbolic constants declared with `name = const` stay symbolic. Vectors and vector calculus are supported on SageMath and SymPy; Maxima rejects vector literals and vector commands with `unsupported by Maxima backend: vectors; select SageMath in Settings for vectors.` Qalculate! also rejects vector literals and vector commands with `unsupported by Qalculate! backend: vectors; select SageMath in Settings for vectors.` PARI/GP likewise rejects vector literals, vector calculus, and cross/dot/norm/grad/div/curl/laplacian with `unsupported by PARI/GP backend: vectors; select SageMath in Settings for vectors.` while matrices remain supported. GNU Octave supports vector literals (`[1, 2, 3]` lowers to `transpose([1, 2, 3])`) with `dot(u, v)`, `cross`, and `norm` (`dot(u, v)` is required because Octave `u * v` differs in semantics); its vector calculus commands (`grad`, `div`, `curl`, `laplacian`) are unmapped and rejected in lowering with GNU Octave diagnostics naming SageMath in Settings, and all scalar next steps remain hidden while matrix actions work. Julia supports vector literals (`[1, 2, 3]` stays `[1, 2, 3]`) with `dot`, `cross`, and `norm`; its vector calculus commands (`grad`, `div`, `curl`, `laplacian`) are unmapped and rejected in lowering with Julia diagnostics naming SageMath in Settings, and all scalar next steps remain hidden while matrix actions work.",
        ),
    },
    HelpEntry {
        key: "matrices",
        title: "Matrices & linear systems",
        category: "Algebra",
        summary: "Create matrices with semicolon rows or double brackets, compute determinants and matrix commands, and solve linear systems; Qalculate! rejects matrices and solve systems, while PARI/GP supports matrices except rref/eigenvectors and rejects solve systems, GNU Octave supports numeric matrices and matrix commands except eigenvectors/charpoly and rejects solve systems, and Julia supports numeric/exact matrices and matrix commands except rref/eigenvectors/charpoly and rejects solve systems.",
        syntax: &[
            "[a, b; c, d] or [[a, b], [c, d]]",
            "det(M), transpose(M), inverse(M), rank(M), trace(M), rref(M)",
            "eigenvalues(M), eigenvectors(M), charpoly(M)",
            "solve([eq1, eq2], [x, y])",
        ],
        examples: &[
            HelpExample {
                input: "[[1, 2], [3, 4]]",
            },
            HelpExample {
                input: "[1, 2; 3, 4]",
            },
            HelpExample {
                input: "[1; 2; 3]",
            },
            HelpExample {
                input: "[1, 0; 0, 1] * [x; y]",
            },
            HelpExample {
                input: "det([1, 2; 3, 4])",
            },
            HelpExample {
                input: "inverse([[1, 2], [3, 4]])",
            },
            HelpExample {
                input: "eigenvalues([[2, -1], [-1, 2]])",
            },
            HelpExample {
                input: "solve([x + y = 3, x - y = 1], [x, y])",
            },
        ],
        sage_equivalent: "matrix(SR, [[...], [...]]), M.det(), M.transpose(), M.inverse(), M.rank(), M.trace(), M.rref(), M.eigenvalues(), M.eigenvectors_right(), M.charpoly(), solve([...], [...], solution_dict=True)",
        note: Some(
            "Matrix literals use semicolon-separated rows in single brackets or double brackets: `[1, 2; 3, 4]` and `[[1, 2], [3, 4]]` are the same 2x2 matrix, `[1; 2; 3]` is a 3x1 column matrix, and `[1,0,0;0,1,0;0,0,1]` is the 3x3 identity. In semicolon literals commas separate entries within a row and top-level semicolons separate rows; rows must be non-empty and the same length, entries must be scalar expressions, and leading/trailing/double semicolons, empty entries, ragged rows, and nested vectors/matrices are rejected with positioned diagnostics. `[1, 2, 3]` stays a vector literal, and semicolons inside parentheses remain the binomial shortcut `(n; k)`, so `(5; 2)` and `[1; 2]` coexist unambiguously. For nested-bracket literals `[[1, 2], [3, 4]]`, every row must be non-empty, bracket-delimited, and the same length, and entries must be scalar expressions (nested vectors, matrices, and matrix-valued commands are rejected). Matrix `+`/`-` is elementwise only between matrices with the same shape; mixing a matrix with a scalar or vector gives a friendly error, and scalar scaling works on either side (`2*M`, `M*2`). `*` is shape-aware via Sage: matrix × vector yields a vector, matrix × matrix is matrix multiplication, while vector × vector remains the dot product. Integer division and rational entries stay exact, while decimal literals stay approximate. `det`, `inverse`, `trace`, `eigenvalues`, `eigenvectors`, and `charpoly` require square matrices; `inverse` also requires a nonsingular matrix, while `transpose`, `rank`, and `rref` accept rectangular matrices. Mismatched shapes and wrong types give friendly errors. `det`, `transpose`, `inverse`, `rank`, `trace`, `rref`, `eigenvalues`, `eigenvectors`, and `charpoly` are function calls; `div(...)` is divergence and unrelated to determinants or division (`/` remains division). Solve linear systems with a list of equations and a list of variables, e.g. `solve([x + y = 3, x - y = 1], [x, y])`, returning assignments such as `x = 2, y = 1`. Single equations use `solve(equation, variable)` with one variable and reject vector variable lists. When a system contains symbolic parameters or constants, pass the variable list explicitly; omitting it infers variables from all free symbols in the equations (including constants). Symbolic parameters/constants otherwise stay symbolic. Inconsistent, underdetermined, or malformed systems give friendly errors; consistent redundant overdetermined equations are accepted. Successful matrix result cards with a known unit-free shape show a wrapped `Next steps` row derived from the input AST (or assignment RHS): `det`, `inverse`, `eigenvalues`, and `transpose` for square matrices, and `transpose` only for non-square matrices, for example `[1,2;3,4]` derives `det([1,2;3,4])`, `inverse([1,2;3,4])`, `eigenvalues([1,2;3,4])`, and `transpose([1,2;3,4])`. Unknown/mismatched shapes, unit-bearing entries, vectors, and `det`/`eigenvalue` results show no matrix actions; buttons show derived-input tooltips and submit `command(source)` as a new pending selected history entry without touching editor input, diagnostics, assist popups, or focus. Worker errors from derived actions (such as singular `inverse(...)`) appear in the new entry while the worker survives; the row wraps in narrow Rail and Desk cards and works in active color schemes. Matrices and linear systems are supported on SageMath, SymPy, and Maxima; on Maxima matrices lower to `matrix([...], ...)`, `det` to `determinant`, `inverse` to `invert`, `trace` to `lc_trace`, `rref` to `lc_rref`, and `charpoly` to `lc_charpoly`, while vector literals and vector calculus are rejected there. Qalculate! does not support matrices, matrix commands, or solve systems and rejects them before worker dispatch with Qalculate! diagnostics naming SageMath in Settings; Qalculate! supports only single-equation solve with one unknown. PARI/GP supports matrix literals and `det`, `transpose`, `inverse`, `rank`, `trace`, `charpoly`, and `eigenvalues` lowered to GP `matdet`, `mattranspose`, `([...])^-1`, `matrank`, `trace`, `charpoly`, and `polroots(charpoly(...))`, with normalized output (no `Mat(...)`/`~`/`0.E-...*I` leaks); `rref` and `eigenvectors` are rejected as not implemented, solve systems are rejected with a PARI/GP solving-equations diagnostic, matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`) work, and scalar next steps are hidden. GNU Octave supports numeric matrix literals (`[1, 2; 3, 4]` and `[[1, 2], [3, 4]]` both lower to `[1, 2; 3, 4]`), matrix multiplication, `det`, `transpose`, `inverse` (`inv`), `rank`, `trace`, `rref`, and `eigenvalues` (`eig`) with normalized output and matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`); `eigenvectors`/`charpoly` are unmapped and rejected in lowering, solve systems are rejected with a GNU Octave solving-equations diagnostic, all scalar next steps and **Convert to…** are hidden, and symbolic/exact matrix entries are unsupported. Julia supports space-separated matrix literals (`[1 2; 3 4]`), preserves single-column matrices as 2-D (`[1; 2; 3]` lowers to `[1; 2; 3;;]`, `[[1]]` to `[1;;]`), and supports `det`, `transpose`, `inverse` (`inv`), `rank`, `trace` (`tr`), and `eigenvalues` (`eigvals`) with matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`); `rref`/`eigenvectors`/`charpoly` are unmapped and rejected in lowering, solve systems are rejected with a Julia solving-equations diagnostic, all scalar next steps and **Convert to…** are hidden, and output is normalized without Julia syntax leaks.",
        ),
    },
    HelpEntry {
        key: "combinatorics",
        title: "Combinatorics and factorials",
        category: "Algebra",
        summary: "Compute binomial coefficients, factorials, multinomials, falling/rising factorials, and gamma values with friendly aliases; Qalculate! supports combinatorics helpers with x/y/z/n variables, PARI/GP supports the same helpers with normalized GP output, GNU Octave rejects combinatorics/factorials (gamma remains available), and Julia supports arbitrary-precision factorial/binomial helpers while gamma is unmapped.",
        syntax: &[
            "binom(n, k), choose(n, k), (n; k)",
            "factorial(n), n!",
            "multinomial(k1, k2, ...)",
            "perm(n, k), arrangements(n, k), falling_factorial(n, k), rising_factorial(n, k), gamma(x)",
        ],
        examples: &[
            HelpExample {
                input: "binom(5, 2)",
            },
            HelpExample { input: "(5; 2)" },
            HelpExample { input: "5!" },
            HelpExample {
                input: "multinomial(3, 1, 2)",
            },
            HelpExample { input: "perm(5, 2)" },
        ],
        sage_equivalent: "binomial(n, k), factorial(n), multinomial(k1, k2, ...), falling_factorial(n, k), rising_factorial(n, k), gamma(x)",
        note: Some(
            "Combinatorics helpers accept scalar arguments and reject structure literals (vectors, matrices, lists, equations) with positioned diagnostics; runtime non-scalars give friendly worker errors. `binom(n, k)` and `choose(n, k)` are aliases for Sage `binomial(n, k)`, and `(n; k)` is the parenthesized binomial shortcut: exactly two comma-free expressions separated by one `;`, whitespace-insensitive, with nested expressions allowed, e.g. `(n + 1; 2)` and `(5; 2 + 1)`; ordinary `(expr)` is unchanged. The generalized and negative binomial coefficients stay exact: `binom(-3, 2)` gives `6`, `binom(5, -1)` gives `0`, and `binom(-1/2, k)` remains an exact rational symbolic coefficient (no float contamination) and previews as `\\binom{-\\frac{1}{2}}{k}`. Factorial precedence: postfix `!` binds tighter than `^`, so `-n!` is `-(n!)`, `2n!` is `2*(n!)`, `n!^2` is `(n!)^2`, and `(n!)!` is allowed. Prefix or lone `!` and double factorial `n!!` are rejected with positioned diagnostics; double factorial is out of scope for this cut (use `(n!)!` or `factorial(n)*factorial(n-1)`). `multinomial(k1, k2, ...)` takes comma-separated parts (at least two) and matches Sage `multinomial`; symbolic/invalid parts give a friendly worker error suggesting numeric parts or `binom(n, k)` for two symbolic parts. `perm(n, k)` and `arrangements(n, k)` alias `falling_factorial(n, k)`; `falling_factorial`, `rising_factorial`, and `gamma` are also available. `gamma(x)` calls Sage's gamma function internally; `gamma` itself is not reserved because Greek `γ` normalizes to the identifier `gamma`, so `γ = 2` and `gamma*x` remain ordinary variables and do not collide with the `gamma(...)` helper. Stirling numbers and double factorial are out of scope for this cut. Combinatorics helpers work on SageMath, SymPy, and Maxima; Maxima lowers `binom`/`choose` to `binomial`, `perm`/`falling_factorial` to `lc_falling`, `rising_factorial` to `lc_rising`, and `multinomial` to `lc_multinomial`. Qalculate! also supports these helpers, lowering `binom`/`choose`/`(n; k)` to `comb`, `perm`/`arrangements` to `perm`, `factorial`/postfix `!` to `factorial`, `falling_factorial(n, j)` to `factorial(n)/factorial(n-j)`, `rising_factorial(n, j)` to `gamma(n+j)/gamma(n)`, and `multinomial` to factorial formulas; the generic `factorial(n)/factorial(n-k)` and `gamma(n+k)/gamma(n)` shapes use the same formulas with non-reserved variable names. Qalculate! rejects non-scalar structure arguments, limits free/bound names to `x`, `y`, `z`, and `n` (so assign an ordinary name such as `j` or use concrete arguments, because bare `k` collides with a reserved Qalculate! physical-constant alias), and rejects free identifiers colliding with Qalculate! units, constants, or functions before dispatch. PARI/GP supports combinatorics, factorials, and `gamma` (lowering `binom`/`choose`/`(n; k)` to `binomial`, postfix/factorial to GP `n!`, permutations/falling/rising to product or ratio formulas, `multinomial` to a factorial formula, and `gamma` to GP `gamma`), rejects non-scalar structure arguments, and normalizes output without GP syntax leaks; probability distributions remain unsupported there. GNU Octave rejects combinatorics, factorials (`5!`, `factorial(5)`), and binomial helpers under combinatorics before worker dispatch with a GNU Octave diagnostic naming SageMath in Settings; `gamma(x)` remains available and lowers to Octave `gamma`, while probability distributions are also unsupported there. Julia supports combinatorics (`factorial(5)`/`5!` lower to `factorial(big(5))`, `binom`/`choose` to `binomial(big(n), k)`), while `gamma`/`erf`/`perm`/`multinomial` and probability distributions are rejected in lowering with Julia diagnostics naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "distributions",
        title: "Probability distributions",
        category: "Statistics",
        summary: "Evaluate probability densities and masses with companion CDF, mean, variance, and standard deviation helpers.",
        syntax: &[
            "normal(mu, sigma, x), gaussian(mu, sigma, x), binomial(n, p, k), poisson(lambda, k)",
            "exponential(lambda, x), uniform(a, b, x), geometric(p, k)",
            "<family>_cdf(...), <family>_mean(...), <family>_variance(...), <family>_stddev(...)",
            "gaussian is a PDF alias; companions use normal_* (no gaussian_* names)",
        ],
        examples: &[
            HelpExample {
                input: "normal(0, 1, x)",
            },
            HelpExample {
                input: "gaussian(0, sigma, 0)",
            },
            HelpExample {
                input: "binomial(10, 1/2, 5)",
            },
            HelpExample { input: "poisson(2, 3)" },
            HelpExample {
                input: "exponential(2, x)",
            },
            HelpExample {
                input: "uniform(0, 2, 1)",
            },
            HelpExample {
                input: "geometric(1/2, 3)",
            },
            HelpExample {
                input: "binomial_cdf(10, 1/2, 5)",
            },
            HelpExample {
                input: "normal_cdf(0, 1, 0)",
            },
            HelpExample {
                input: "normal_mean(0, sigma)",
            },
            HelpExample {
                input: "normal_variance(0, sigma)",
            },
            HelpExample {
                input: "normal_stddev(0, sigma)",
            },
        ],
        sage_equivalent: "normal PDF exp(-((x-mu)^2)/(2*sigma^2))/(sqrt(2*pi)*sigma), CDF (1+erf((x-mu)/(sqrt(2)*sigma)))/2, mean mu, variance sigma^2, stddev sigma; binomial PMF binomial(n,k)*p^k*(1-p)^(n-k), CDF sum(binomial(n,j)*p^j*(1-p)^(n-j), j, 0, k), mean n*p, variance n*p*(1-p), stddev sqrt(n*p*(1-p)); poisson PMF lambda^k*exp(-lambda)/factorial(k), CDF sum(lambda^j*exp(-lambda)/factorial(j), j, 0, k), mean lambda, variance lambda, stddev sqrt(lambda); exponential PDF lambda*exp(-lambda*x), CDF 1-exp(-lambda*x), mean 1/lambda, variance 1/lambda^2, stddev 1/lambda; uniform PDF 1/(b-a), CDF (x-a)/(b-a), mean (a+b)/2, variance (b-a)^2/12, stddev (b-a)/sqrt(12); geometric PMF p*(1-p)^(k-1), CDF 1-(1-p)^k, mean 1/p, variance (1-p)/p^2, stddev sqrt(1-p)/p",
        note: Some(
            "Probability distributions are direct scalar PDF/PMF helpers with companion `<family>_cdf`, `<family>_mean`, `<family>_variance`, and `<family>_stddev` functions (no distribution objects). `gaussian(mu, sigma, x)` is a PDF alias for `normal`; companion helpers use the `normal_*` names and there are no `gaussian_*` companions. `binomial(n, p, k)` is the 3-argument PMF; the 2-argument `binom(n, k)` and `choose(n, k)` remain binomial coefficients, and wrong-arity `binomial` points to them. Supports are algebraic on their documented domains without Piecewise truncation: exponential support x >= 0, uniform support a <= x <= b, geometric support k >= 1, and binomial and Poisson support k >= 0. Discrete CDFs (`binomial_cdf`, `poisson_cdf`) use an exact finite sum for concrete nonnegative integer k and a symbolic Sage sum(...) for symbolic k; concrete negative or non-integer k gives a friendly error. Parameters may be symbolic, including lambda or Greek λ (lowered as the Sage symbol lambda); exact rationals stay exact, and approx/N and plots work on returned expressions. All arguments are scalar: vectors, matrices, lists, and equations are rejected with positioned parser diagnostics or friendly worker errors, and the worker survives errors. sampling/rvs is deferred (out of scope in v1). Probability distribution helpers require the SageMath backend; the separate SymPy backend rejects them with an unsupported diagnostic naming SageMath in Settings. Maxima also rejects distribution helpers under probability distributions with a diagnostic naming SageMath in Settings. Qalculate! rejects distribution helpers under probability distributions with a Qalculate! diagnostic naming SageMath in Settings. PARI/GP also rejects distribution helpers under probability distributions with a PARI/GP diagnostic naming SageMath in Settings; its combinatorics helpers remain available. GNU Octave rejects distribution helpers under probability distributions with a GNU Octave diagnostic naming SageMath in Settings. Julia rejects distribution helpers under probability distributions with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "statmech",
        title: "Statistics and statistical mechanics",
        category: "Statistics",
        summary: "Compute list statistics and statistical-mechanics factors, speed distributions, and partition functions.",
        syntax: &[
            "mean(v), variance(v), stddev(v)  (population variance 1/n)",
            "boltzmann(E, T), fermi_dirac(E, mu, T), bose_einstein(E, mu, T)",
            "maxwell_boltzmann(m, T, v)  (m > 0, T > 0)",
            "partition(levels, T)  (levels = [[E_1, g_1], ...], T > 0)",
        ],
        examples: &[
            HelpExample {
                input: "mean([1, 2, 3, 4])",
            },
            HelpExample {
                input: "variance([1, 2, 3, 4])",
            },
            HelpExample {
                input: "stddev([1, 2, 3, 4])",
            },
            HelpExample {
                input: "mean([x, y, z])",
            },
            HelpExample {
                input: "boltzmann(E, T)",
            },
            HelpExample {
                input: "fermi_dirac(0, 0, T)",
            },
            HelpExample {
                input: "bose_einstein(E, mu, T)",
            },
            HelpExample {
                input: "maxwell_boltzmann(m, T, v)",
            },
            HelpExample {
                input: "partition([[0, 1], [1, 3]], T)",
            },
            HelpExample {
                input: "T^2*d/dT ln(partition([[0, 1], [1, 3]], T))",
            },
            HelpExample {
                input: "phi = const",
            },
            HelpExample {
                input: "mean([phi, 1])",
            },
        ],
        sage_equivalent: "mean(v) = (1/n)*sum_i v_i, population variance = (1/n)*sum_i (v_i - mean)^2, stddev = sqrt(variance); boltzmann exp(-E/T); fermi_dirac 1/(exp((E-mu)/T)+1); bose_einstein 1/(exp((E-mu)/T)-1) (E > mu); maxwell_boltzmann sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T)) (m > 0, T > 0); partition levels rows [energy, degeneracy]: sum_i g_i*exp(-E_i/T); k_B = 1 convention, T = k_B*T_physical; canonical average energy U = T^2*d/dT ln Z",
        note: Some(
            "Statistics helpers `mean(v)`, `variance(v)`, and `stddev(v)` take one vector/list argument of scalar values and use the population convention 1/n: exact rationals and symbolic expressions stay exact/symbolic, and non-vector, empty, matrix, string, or non-scalar entries give friendly worker ValueErrors while the worker survives (no distribution objects; distribution families keep their own mean/variance/stddev companions). Statistical-mechanics helpers use the k_B = 1 energy scale convention where T denotes k_B * T_physical (no k_B constant is added): `boltzmann(E, T) = exp(-E/T)`, `fermi_dirac(E, mu, T) = 1/(exp((E-mu)/T)+1)`, `bose_einstein(E, mu, T) = 1/(exp((E-mu)/T)-1)` with support E > mu, `maxwell_boltzmann(m, T, v) = sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T))` with m > 0 and T > 0, and `partition(levels, T)` where levels is a bracket matrix literal of [energy, degeneracy] rows (at least one row, exactly two columns) summing to Z(T) = sum_i g_i*exp(-E_i/T). All arguments are scalar except the partition levels matrix, which is structurally validated in the parser; runtime non-scalars, malformed partition shapes, and concrete T <= 0 (or mass m <= 0 for maxwell_boltzmann) give friendly ValueError messages and the worker survives, while symbolic T/m stay symbolic. symbolic constants such as phi = const remain symbolic, and approx/N and plot compose with returned expressions. Sampling, maxwell_speed, mean_energy, and expectation are deferred in v1. The canonical average energy relation in this convention is U = T^2 * d/dT ln Z, e.g. T^2*d/dT ln(partition([[0, 1], [1, 3]], T)). List statistics and statistical-mechanics helpers require the SageMath backend; the separate SymPy backend rejects `mean`/`variance`/`stddev` as statistics and `boltzmann`/`fermi_dirac`/`bose_einstein`/`maxwell_boltzmann`/`partition` as advanced Sage-only helpers with diagnostics naming SageMath in Settings. Maxima also rejects list statistics under statistics (and lacks vectors for list arguments) and statistical-mechanics helpers under advanced Sage-only helpers, naming SageMath in Settings. Qalculate! rejects statistics helpers under statistics and statistical-mechanics helpers under advanced Sage-only helpers, and lists/vectors are unsupported there, all with Qalculate! diagnostics naming SageMath in Settings. PARI/GP rejects list statistics under statistics, statistical-mechanics helpers under advanced Sage-only helpers, and list/vector inputs under vectors, all before worker dispatch with PARI/GP diagnostics naming SageMath in Settings; its formula collection remains available. Built-in Formula workbench entries carry optional `expression`/`output_symbol` metadata or an explicit `workbench_unavailable` reason; old/custom files stay valid with a clear unavailable note. The workbench shows an output-first substituted expression preview/result strip, one numeric input per non-output variable with persistent symbol/meaning/unit labels, searchable dimension-compatible unit pickers, explicit Calculate (or Enter in a field) through the normal parser/lowering/worker path with synthetic request ids (no per-keystroke eval, no history/selection/editor mutation, stale responses discarded), and Insert into input for the substituted expression. It converts input units to canonical units and can convert output units (including affine degC/degF where supported), reports finite/dimension/backend errors inline while preserving rows, gates unit-bearing formulas with an actionable Settings message when `units_conversions` is unsupported, and stays keyboard/accessibility-friendly with wrapping at 1280x800 and 720x440 across schemes. GNU Octave rejects list statistics under statistics and statistical-mechanics helpers under advanced Sage-only helpers before worker dispatch with GNU Octave diagnostics naming SageMath in Settings while keeping its numeric matrices and vectors. Julia rejects list statistics under statistics and statistical-mechanics helpers under advanced Sage-only helpers before worker dispatch with Julia diagnostics naming SageMath in Settings while keeping its numeric/exact matrices and vectors.",
        ),
    },
    HelpEntry {
        key: "complex",
        title: "Complex numbers & phasors",
        category: "Algebra",
        summary: "Work with complex numbers using i or I, conjugate/real/imaginary parts, argument, and polar/rectangular phasor helpers; Qalculate!, PARI/GP, GNU Octave, and Julia support complex numbers and numeric phasors.",
        syntax: &[
            "i, I (imaginary unit); a + b i",
            "abs(z), arg(z), conjugate(z), conj(z), real_part(z), re(z), imag_part(z), im(z)",
            "polar(r, theta) → r e^{i theta}",
            "rect(r, theta) → r cos(theta) + i r sin(theta)",
        ],
        examples: &[
            HelpExample {
                input: "(1 + 2i) * (3 - i)",
            },
            HelpExample {
                input: "abs(3 + 4i)",
            },
            HelpExample {
                input: "exp(i*pi)",
            },
            HelpExample {
                input: "arg(i)",
            },
            HelpExample {
                input: "conjugate(3 + 4i)",
            },
            HelpExample {
                input: "polar(2, pi/3)",
            },
            HelpExample {
                input: "rect(2, pi/3)",
            },
        ],
        sage_equivalent: "conjugate(z), real_part(z), imag_part(z), arg(z), r*exp(I*theta), r*cos(theta) + I*r*sin(theta)",
        note: Some(
            "`i` and `I` denote the imaginary unit and are reserved: they cannot be assignment targets, symbolic constants, or variable names in integrals, derivatives, limits, sums/products, taylor, plot, solve, nint, find_root, or nsolve (use another variable such as `j`, or raw `sage: var('i')` to create a literal symbolic variable named `i`). `j` stays an ordinary variable. Complex helpers lower to Sage builtins: `conjugate`/`conj`, `real_part`/`re`, `imag_part`/`im`, and `arg`; these unary helpers reject non-scalar operands with a friendly error from the worker. Phasor helpers `polar(r, theta)` and `rect(r, theta)` evaluate to `r*exp(I*theta)` and `r*cos(theta) + I*r*sin(theta)` after checking that both operands are scalar: vector/matrix literals are rejected at parse time and non-scalar runtime values (vectors, matrices, lists, or equations) give a friendly error from the worker. `exp(i*pi)` simplifies to `-1` while `exp(i*theta)` stays symbolic; declared symbolic constants such as `phi = const` stay symbolic in complex expressions. `abs` remains Sage's built-in absolute value, so non-scalar `abs` arguments report Sage's usual error. Wrong arity gives a friendly parser error. Complex numbers and phasors work on SageMath, SymPy, and Maxima; on Maxima, `i`/`I` lowers to `%i`, `real_part`/`imag_part` map to `realpart`/`imagpart`, `arg` maps to `carg`, and `polar`/`rect` map to `polarform`/`rectform` of `r*%e^(%i*(theta))`. Qalculate! also supports complex numbers and phasors: `i`/`I` lowers to `i`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `re`, `imag_part`/`im` to `im`, `arg` to `arg`, `polar(r, theta)` to `r*exp(i*theta)`, and `rect(r, theta)` to `r*cos(theta)+i*r*sin(theta)`; Qalculate! rejects raw backend code, named Sage constants other than `pi`/`e`/`i`/`golden_ratio`/`catalan`/`inf`, and free/bound names outside `x`/`y`/`z`/`n` (assign other names first). PARI/GP supports complex numbers and numeric phasors: `i`/`I` lowers to `I`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `arg`, and numeric `polar`/`rect` to `exp`/`cos`/`sin` formulas; PARI/GP rejects raw code, named Sage constants, symbolic transcendental calls such as symbolic `exp(i*theta)`/`polar`, and GP-reserved identifiers, and normalizes output without GP syntax leaks. GNU Octave supports complex numbers and numeric phasors: `i`/`I` lowers to `1i`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `arg`, and `polar`/`rect` to parenthesized `((r)*exp(1i*(theta)))`/`((r)*cos(theta)+1i*(r)*sin(theta))` with parenthesized operands; GNU Octave rejects raw code, named Sage constants, symbolic evaluation, and unsupported families with GNU Octave diagnostics naming SageMath in Settings, and normalizes output without Octave syntax leaks. Julia supports complex numbers and numeric phasors (`i`/`I` lower to `im`, `conjugate`/`conj` to `conj`, `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `angle`, `polar`/`rect` to parenthesized `((r)*exp(im*(theta)))`/`((r)*cos(theta)+im*(r)*sin(theta))`); Julia rejects raw code, named Sage constants, symbolic evaluation, and unsupported families with Julia diagnostics naming SageMath in Settings, and normalizes output without Julia syntax leaks.",
        ),
    },
    HelpEntry {
        key: "solve",
        title: "Solve",
        category: "Algebra",
        summary: "Solve an equation for a variable or a linear system from equation and variable lists; write equations with `=` or `==` inside solve, or use a top-level `==` equation to auto-solve; Qalculate! supports single-equation solve only.",
        syntax: &[
            "solve(<equation>, <var>)",
            "solve(<equation>)",
            "solve([eq1, eq2], [x, y])",
            "<lhs> == <rhs>  (top-level single-unknown auto-solve)",
        ],
        examples: &[
            HelpExample {
                input: "solve(x^2 - 5x + 6 = 0, x)",
            },
            HelpExample { input: "solve(x^2 = 4, x)" },
            HelpExample { input: "solve(2x + 3 = 7, x)" },
            HelpExample {
                input: "solve(x^3 - 1 = 0, x)",
            },
            HelpExample {
                input: "x^2 - 5x + 6 == 0",
            },
        ],
        sage_equivalent: "solve(x**2-5*x+6==0, x)",
        note: Some(
            "Equations inside `solve(...)`, `ode(...)`, `find_root(...)`, and `nsolve(...)` accept `=` or `==`, e.g. `solve(x^2 == -1, x)` and `solve([x + y == 3, x - y == 1], [x, y])`; a leading `name = value` remains a session assignment (`a = 5`), and `name = const` declares a symbolic constant. A top-level `lhs == rhs` equation (no `solve(...)` call and no ODE/PDE shorthand) auto-solves for its single unknown using the same solve machinery: `x^2 - 5x + 6 == 0` gives the quadratic roots and `x^2 == -1` gives complex roots; after `a = const`, `x^2 == a` solves for `x`. Unknown inference excludes assigned values, unit variables, and declared symbolic constants; zero or multiple free unknowns produce a friendly error naming the variables and suggesting `solve(equation, x)` or `solve([equations], [variables])`. With one argument, `solve(equation)` infers the variable only when exactly one free symbol remains (assigned names count as values); otherwise pass the variable, e.g. `solve(x + y = 1, x)`. For linear systems, pass a list of equations and a list of variables: `solve([x + y = 3, x - y = 1], [x, y])`; pass the variable list explicitly when the system contains symbolic parameters or constants (omitting it infers all free symbols in the equations). Single equations take one variable and reject vector variable lists. `=` and `==` remain distinct tokens with positioned diagnostics for malformed, mixed, or extra equation operators. Successful scalar unit-free result cards with exactly one free variable show a `Solve = 0` next step (for example `x^2 - 1` derives `x^2 - 1 == 0` and submits through the top-level auto-solve path) in the wrapped `Next steps` row alongside Plot, Differentiate, and Integrate; existing equation inputs and multi-variable expressions show no scalar solve action, and clicking `Solve = 0` appends a new pending selected history entry without clearing or replacing editor input, diagnostics, assist popups, or focus; worker errors from derived entries appear in the new entry while the worker survives. Quick fixes: a top-level single-`=` equation such as `x^2 = 4` shows the inline button `Use == to solve`, which rewrites the `=` span to `x^2 == 4`; valid assignments (`x = 4`, `a = 5`), symbolic constants (`phi = const`), explicit `solve(...)` calls, and nested equals never get this fix. An error-card auto-solve equation with two or more free unknowns after filtering session names and constants, such as `x + y == 3`, shows `Solve for x` and `Solve for y` next to the backend copy action (`Copy Sage` on SageMath entries, `Copy SymPy` on SymPy entries, `Copy Maxima` on Maxima entries, `Copy Qalculate` on Qalculate! entries, `Copy PARI/GP` on PARI/GP entries, `Copy Octave` on GNU Octave entries, `Copy Julia` on Julia entries); clicking `Solve for x` rewrites the whole trimmed input to `solve(x + y == 3, x)` and `Solve for y` rewrites it to `solve(x + y == 3, y)`. Zero-unknown equations (`1 + 2 == 3`) and single-unknown auto-solve equations show no solve quick fix, and explicit `solve(...)` or assignments stay untouched. Clicking a quick-fix button rewrites the editor at the exact token/span, refreshes preview and diagnostics, and focuses the editor; it does not auto-evaluate, submit, change history, or change selection, and tooltips say evaluation waits for Enter or submit. Suggestions are deterministic, deduplicated, capped at three per rule, use no new worker calls or dependencies, wrap in narrow windows, and work in Rail and Desk layouts and active light/dark/editor color schemes; raw `sage:` suppresses all quick fixes. See Matrices & linear systems for details. Simplification, factoring, expansion, `approx`, and `solve` work on SageMath, SymPy, and Maxima; Maxima supports `solve(equation)`, `solve(equation, x)`, and `solve([equations], [variables])` with localized bound variables and rejects raw backend code and named Sage constants such as `golden_ratio`. Qalculate! supports `simplify`/`expand` (lowered to the expression), single-equation `solve` and single-unknown top-level `==` auto-solve with free/bound variables limited to `x`, `y`, `z`, and `n`, and rejects systems/equation lists/variable lists, `factor(...)`, `approx(...)`, raw backend code, symbolic constant declarations, and named Sage constants other than `pi`/`e`/`i`/`golden_ratio`/`catalan`/`inf` with Qalculate! diagnostics naming SageMath in Settings. PARI/GP supports `simplify`, `expand`, `factor`, `subst`, polynomial/number-theory helpers, and value assignments, but rejects `solve`, `nsolve`, top-level `==` equations/auto-solve, equation lists/systems, `approx(...)`, raw code, symbolic constant declarations, named Sage constants, symbolic transcendentals, and GP-reserved/non-ASCII identifiers with PARI/GP diagnostics naming SageMath in Settings; GP equality metadata uses `==` while assignment uses `=`, and output is normalized without GP syntax leaks. GNU Octave is numeric/matrix/vector/complex only and rejects `solve`, `nsolve`, top-level `==` equations/auto-solve, systems, symbolic constant declarations, `approx`, `simplify`, `factor`, `expand`, calculus, units/constants, plots, and raw code with GNU Octave diagnostics naming SageMath in Settings. Julia is numeric/exact-rational/matrix/vector/complex/combinatorics focused and rejects `solve`, `nsolve`, top-level `==` equations/auto-solve, systems, symbolic constant declarations, `approx`, `simplify`, `factor`, `expand`, calculus, units/constants, plots, and raw code with Julia diagnostics naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "constants",
        title: "Constants",
        category: "Algebra",
        summary: "Use built-in math constants, declare symbolic constants with name = const, evaluate physical constants with #name (SciPy on SageMath/SymPy, the built-in Qalculate! catalog on Qalculate!), discover them with the # constants picker, and preview recognized constants with a read-only inline help strip; Maxima, PARI/GP, GNU Octave, and Julia have no physical constants catalog.",
        syntax: &[
            "<name> = const",
            "<built-in constant>",
            "#<physical_constant>",
            "#<alias> or #<scipy_slug>",
        ],
        examples: &[
            HelpExample { input: "phi = const" },
            HelpExample {
                input: "d/dx (phi x^2)",
            },
            HelpExample { input: "int phi x dx" },
            HelpExample {
                input: "taylor(sin(phi x), x=0, 3)",
            },
            HelpExample {
                input: "golden_ratio",
            },
            HelpExample {
                input: "approx(golden_ratio, 12)",
            },
            HelpExample {
                input: "euler_gamma",
            },
            HelpExample { input: "#c" },
            HelpExample { input: "#hbar * #c" },
            HelpExample { input: "#e / #m_e" },
        ],
        sage_equivalent: "phi = var('phi'); pi; e; golden_ratio; euler_gamma; infinity = oo; physical constants are resolved from scipy.constants at runtime and shown in result/copy Sage",
        note: Some(
            r#"Symbolic constants declared with `name = const` (for example `phi = const`) stay symbolic through differentiation, integration, limits, Taylor expansions, and results instead of becoming values. `phi` is an ordinary variable, so `phi = const` coexists with the built-in Sage constant `golden_ratio`; built-in names (`pi`, `e`, `golden_ratio`, functions, commands) cannot be assigned or declared as constants. Built-in Sage constants are evaluated exactly/symbolically by Sage itself (no hardcoded approximations in localcas): `pi` -> \pi, `e`, `golden_ratio` -> \phi, `euler_gamma` -> \gamma_E, `catalan` -> G, `log2` -> \log(2), `khinchin` -> K_0, `glaisher` -> A, `twinprime` -> C_2, `mertens` -> B_1, `inf`/`oo`/`infinity`/`∞` -> \infty, plus imaginary `i`/`I`. Use `approx(const, digits)` for decimal approximations, e.g. `approx(golden_ratio, 12)`. `#name` physical constants come from SciPy `scipy.constants` as approximate runtime floats on SageMath and SymPy, and from the curated built-in Qalculate! catalog on Qalculate! (exact mathematical constants remain bare/Sage). The `#` is required and is not a comment or general operator: it must be immediately followed by an ASCII name with no whitespace (`#c` works, `# c` is malformed). Collision table (collisions with ordinary variables): on SageMath, SymPy, and Maxima, bare `c`, `h`, `G`, `k`, `R`, `m_e`, `alpha`, `sigma`, `u`, `eV`, `Planck`, `N_A`, etc. stay ordinary variables/parameters, while Qalculate! rejects free identifiers that collide with its units, physical constants, or functions (including prefixed unit spellings) in lowering before worker dispatch and requires the `#` prefix for curated physical constants; bare `e` is Euler's number, not elementary charge (`#e` is elementary charge); bare `i`/`I` are the imaginary unit and `#i`/`#I` are rejected (use bare i/I); bare `pi`/`π` remain pi. Named aliases are `#c`/`#speed_of_light`, `#mu_0`, `#epsilon_0`, `#h`/`#Planck`, `#hbar`, `#G`/`#gravitational_constant`, `#g`, `#e`/`#elementary_charge`, `#eV`/`#electron_volt`, `#R`/`#gas_constant`, `#alpha`/`#fine_structure`, `#N_A`/`#Avogadro`, `#k`/`#Boltzmann`/`#k_B`, `#sigma`/`#Stefan_Boltzmann`, `#Wien`, `#Rydberg`, `#m_e`/`#electron_mass`, `#m_p`/`#proton_mass`, `#m_n`/`#neutron_mass`, `#u`/`#atomic_mass`; other names are case-sensitive lowercase normalized slugs of SciPy `physical_constants` keys (single underscores), such as `#electron_mass` or `#speed_of_light_in_vacuum`. Slugs with no underscore are rejected at parse time; unknown `#foo_bar` slugs give a friendly worker error naming the constant. No uppercase aliases such as `#GoldenRatio`, no `NaN`, and no sampling/rvs helpers are provided (use raw `sage:` as the escape hatch). Typing `#` opens an in-place searchable constants picker that filters aliases, titles, slugs, symbols, values, and descriptions as you type; selecting a physical constant inserts its preferred conventional short alias (`#c`, `#hbar`, `#k_B`, `#N_A`, ...), selecting a specific alias row inserts that exact alias, and constants without a preferred alias use the fallback `#slug`. On SageMath and SymPy, static Sage constants remain available when SciPy is absent, with a friendly unavailable note for physical constants (Maxima keeps the picker empty with a capability note), and the picker stays non-blocking in both layouts, active color schemes, and narrow windows. Typing while the picker is open filters it; deleting the trigger, moving away, or losing focus closes it. `Enter` always evaluates, `Up`/`Down` move the highlighted row, `Tab` or a click accepts it while the popup is open, `Shift+Tab` selects the previous row, `Ctrl+Space` opens the explicit picker when the editor is focused and no popup is open, and with no popup open `Tab`/`Shift+Tab` move keyboard focus out of the editor; `Esc` dismisses an open result-card `Convert to…` picker first without clearing editor input or the editor assist popup, otherwise dismisses this picker before clearing input on a second press (Escape is gated to the focused editor or an active popup); the result-card `Convert to…` picker opens with its search field focused (persistent accessible name and description) and scrolls its keyboard-selected row into view with metadata outside the scrolling list, restoring editor focus on close. The Constants catalog in the Examples, Formulas & Constants browser (Constants tab, also opened from the Help panel Constants catalog button) lists the active constants catalog: static Sage mathematical constants and runtime SciPy physical constants on SageMath and SymPy, or the curated built-in Qalculate! catalog (5 mathematical plus 19 physical constants with `Qalculate! built-in catalog` provenance and no Sage or SciPy rows) on Qalculate!, with values, units or dimensionless status, uncertainty/relative precision, and CODATA provenance; SciPy values come from the installed SciPy runtime catalog. The Constants tab offers search, source/category/unit filters (All and Sage, plus SciPy on SageMath/SymPy or Qalculate! when its built-in catalog is loaded), a virtualized list, a live async RaTeX preview of the typeset value with units, Copy name, Copy value, Copy units, Copy LaTeX, Copy Sage, and Copy Python actions, Refresh/Retry states, and Insert into input (loads the expression into the input and focuses it without auto-running); Qalculate! detail panes label the token action Copy insertion, label the token field `Qalculate! token` and provenance `Catalog provenance`, and hide Sage/SciPy-only actions and fields. PARI/GP has no physical-constants catalog: its Constants tab shows `Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, its `#` picker stays empty with the capability note, and inline `#name` help names the limitation. The catalog loads automatically per worker generation; on restart SciPy entries are reloaded while static Sage entries remain usable; missing SciPy shows an unavailable warning with Retry. If SciPy is missing, `#name` evaluation gives a friendly error and the worker survives while Sage constants remain usable; unknown names and malformed `#` forms also produce friendly diagnostics and the worker stays alive. Unit-bearing `#name` physical constants carry units from SciPy (`#c` is `m/s`, `#hbar` is `s J`, `#k_B` is `J/K`), so they compose with friendly unit conversions such as `#hbar * #c to eV nm` and `#k_B * 300 K to eV`; dimensionless constants remain ordinary scalars. Inline help strip: with the cursor on or immediately adjacent to a recognized constant token, the input card shows a quiet read-only single-line preview such as `#c — speed of light in vacuum · 299792458 m s^-1`; static Sage constants likewise show their canonical token and description. Hovering or clicking the strip never inserts or replaces text, opens a popup, steals focus, or submits; it disappears when the cursor moves off the token, truncates with an ellipsis in narrow windows while its full help text remains available through its hover tooltip and accessibility description, stays inert and single-row (at most 24 px), works in Rail and Desk layouts and active color schemes, and never replaces F1/Help, which still opens the full contextual Help panel. When SciPy is unavailable, `#...` physical constants show no inline strip while static Sage constants still do. Quick fixes for constants: an inline unknown simple physical constant such as `#spe` or a runtime error-card unknown `#slug` such as `#sped_of_light` offers `Replace with #c` (rewriting to `#c`) from the active loaded constants catalog only (SciPy runtime on SageMath/SymPy or the built-in Qalculate! catalog on Qalculate!), rewriting the exact `#token` span; candidates are compile-checked, deterministic, deduplicated, and capped at three per rule. If the active constants catalog is unavailable, raw `sage:` is used, or no candidate passes the similarity threshold, no constant quick fix is shown. Valid assignments and symbolic constants (`x = 4`, `phi = const`), explicit `solve(...)`, and unrelated diagnostics show no quick fixes. CAS backends: both SageMath and SymPy support the friendly built-in mathematical constants (SymPy maps SymPy constants and uses mpmath values at default precision where available for `khinchin`, `glaisher`, `twinprime`, and `mertens`); Maxima supports only basic `pi`, `e`, `i`/`I`, and `inf` (lowered to `%pi`, `%e`, `%i`, and `inf`) and rejects named Sage constants; `#name` physical constants use SciPy from the active SageMath or SymPy backend's Python, are scalar approximate floats with no unit metadata on SymPy, and compose with units on SageMath and Qalculate! (with Qalculate!'s curated built-in catalog). Maxima has no physical constants: `#name` is rejected before worker dispatch, inline help and the `#` picker show the capability note, and the Constants catalog shows `Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.` with no rows. PARI/GP also has no physical constants or constants catalog: `#name` is rejected before worker dispatch, the `#` picker stays empty with the capability note, and the Constants catalog shows `Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows. PARI/GP supports only basic `pi`/`π`, `e`, `i`/`I`, and `inf`/`oo`/`infinity`, rejects named Sage constants and symbolic constant declarations (`phi = const`), and has no units support. On a backend switch the active constants catalog resets: the runtime SciPy catalog clears and reloads from the new backend while the 12 static Sage mathematical constants remain available on SageMath and SymPy, Qalculate! installs its built-in catalog ready, and Maxima, PARI/GP, GNU Octave, and Julia show friendly unavailable notes; missing SciPy shows an unavailable state with Retry naming the active Python. Result-card copy actions are `Copy Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, or `Copy Julia` by entry backend. GNU Octave has no physical constants or constants catalog: `#name` is rejected before worker dispatch, the Constants catalog shows `Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, its `#` picker stays empty with the capability note, and only basic constants `pi`, `e` (`exp(1)`), `i`/`I` (`1i`), and `inf`/`oo`/`infinity` (`Inf`) are mapped (named Sage constants are not mapped). Julia has no physical constants or constants catalog: `#name` is rejected before worker dispatch, the Constants catalog shows `Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, its `#` picker stays empty with the capability note, and only basic constants `pi`, `e` (`exp(1)`), `i`/`I` (`im`), and `inf`/`oo`/`infinity` (`Inf`) are mapped (named Sage constants are not mapped). Qalculate! uses its curated built-in catalog (5 mathematical plus 19 physical constants) derived from the same metadata table as lowering, with static values, units, aliases, and `Qalculate! built-in catalog` provenance; it has no Sage or SciPy rows and needs no runtime SciPy load. Qalculate! supports `pi`, `e`, `i`/`I`, `golden_ratio`, `catalan`, and `inf`/`oo`/`infinity`, rejects other named Sage constants, rejects symbolic constant declarations (`phi = const`), and rejects `#Wien` or unknown constants before worker dispatch with Qalculate! diagnostics naming SageMath in Settings. Clicking a quick-fix button rewrites the editor at the exact token/span, refreshes preview and diagnostics, and focuses the editor without auto-evaluating, submitting, changing history, or changing selection; hover tooltips describe the rewrite and state that the input will not be evaluated until Enter or submit. Quick-fix rows are native keyboard-accessible egui controls that wrap in narrow windows and work in Rail and Desk layouts and active light/dark/editor color schemes, with no new worker calls or dependencies. See the Units and conversions entry for unit syntax and conversion rules."#,
        ),
    },
    HelpEntry {
        key: "simplify",
        title: "Simplify",
        category: "Algebra",
        summary: "Simplify an algebraic or trigonometric expression.",
        syntax: &["simplify(<expression>)"],
        examples: &[
            HelpExample { input: "simplify(x + x)" },
            HelpExample {
                input: "simplify(sin(x)^2 + cos(x)^2)",
            },
            HelpExample {
                input: "simplify((x^2 - 1)/(x - 1))",
            },
            HelpExample {
                input: "simplify(cos(x)^2 - sin(x)^2)",
            },
        ],
        sage_equivalent: "simplify(x+x)",
        note: Some(
            "Qalculate! lowers `simplify(expr)` to the expression because Qalculate simplifies automatically; `simplify` works on SageMath, SymPy, Maxima, Qalculate!, and PARI/GP (GP `simplify(...)` with normalized output and no GP syntax leaks). GNU Octave rejects `simplify` as an unmapped function with a GNU Octave diagnostic naming SageMath in Settings. Julia rejects `simplify` as an unmapped function with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "factor",
        title: "Factor",
        category: "Algebra",
        summary: "Factor a polynomial or expression over the rationals.",
        syntax: &["factor(<expression>)"],
        examples: &[
            HelpExample { input: "factor(x^2 - 1)" },
            HelpExample {
                input: "factor(x^2 - 5x + 6)",
            },
            HelpExample { input: "factor(x^3 - 1)" },
            HelpExample {
                input: "factor(x^2 + 5x + 6)",
            },
        ],
        sage_equivalent: "factor(x**2-1)",
        note: Some(
            "Qalculate! rejects `factor(...)` before worker dispatch because qalc returns factor vectors rather than the expected product; select SageMath in Settings for symbolic factorization, or use `simplify`/`expand` on Qalculate!. PARI/GP supports `factor(...)` and normalizes direct `factor(...)` expressions to products (for example `factor(12)` → `2^2 * 3`, `factor(1)` → `1`, and polynomial factors as `(x - 1) * (x + 1)`), while factor assignments keep GP matrix display so later variable reads match, with no `Mat(...)`/matrix leaks; it also supports polynomial/number-theory helpers, while symbolic transcendentals are rejected. GNU Octave rejects `factor(...)` as an unmapped function with a GNU Octave diagnostic naming SageMath in Settings. Julia rejects `factor(...)` as an unmapped function with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "expand",
        title: "Expand",
        category: "Algebra",
        summary: "Expand products and powers of an expression.",
        syntax: &["expand(<expression>)"],
        examples: &[
            HelpExample {
                input: "expand((x+1)^2)",
            },
            HelpExample {
                input: "expand((x+1)(x-1))",
            },
            HelpExample {
                input: "expand((x+1)^3)",
            },
            HelpExample {
                input: "expand((x - 1)(x + 1))",
            },
        ],
        sage_equivalent: "expand((x+1)**2)",
        note: Some(
            "Qalculate! lowers `expand(expr)` to the expression because Qalculate expands automatically; `expand` works on SageMath, SymPy, Maxima, Qalculate!, and PARI/GP (GP expression, since GP expands products automatically). GNU Octave rejects `expand` as an unmapped function with a GNU Octave diagnostic naming SageMath in Settings. Julia rejects `expand` as an unmapped function with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "approx",
        title: "Approximate",
        category: "Algebra",
        summary: "Numerically approximate an expression, optionally to a number of significant digits.",
        syntax: &["approx(<expression>)", "approx(<expression>, <digits>)"],
        examples: &[
            HelpExample { input: "approx(pi)" },
            HelpExample { input: "approx(pi, 10)" },
            HelpExample {
                input: "approx(sqrt(2), 20)",
            },
            HelpExample { input: "approx(e)" },
        ],
        sage_equivalent: "N(pi, digits=10)",
        note: Some(
            "The second argument is the number of significant digits; `approx(pi, 10)` lowers to `N(pi, digits=10)`. Maxima supports both `approx(expr)` and `approx(expr, digits)`; `approx` works on SageMath, SymPy, and Maxima. Qalculate! rejects `approx(...)` (one- and two-argument forms) before worker dispatch because it uses fixed display precision; select SageMath in Settings for configurable numeric approximation. PARI/GP also rejects `approx(...)` before worker dispatch with a PARI/GP diagnostic naming SageMath in Settings (fixed display precision). GNU Octave rejects `approx(...)` as an unmapped function with a GNU Octave diagnostic naming SageMath in Settings. Julia rejects `approx(...)` as an unmapped function with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "plot",
        title: "Plot",
        category: "Plotting",
        summary: "Plot an expression over a variable range, with call syntax, a paren-free prefix shorthand, multi-series vector plots, an interactive plot window with parameters and range controls, and a drag-resize plot picture handle with Reset plot size on SageMath; the default range is x from -5 to 5.",
        syntax: &[
            "plot(<expression>)",
            "plot(<expression>, <var>=<lower>..<upper>)",
            "plot <expr> <lower> <upper>",
            "plot <expr> <lower>..<upper>",
        ],
        examples: &[
            HelpExample { input: "plot(sin(x))" },
            HelpExample { input: "plot(x^2, x=-5..5)" },
            HelpExample {
                input: "plot(exp(-x^2), x=-3..3)",
            },
            HelpExample {
                input: "plot(sin(x), x=0..6)",
            },
            HelpExample { input: "plot x^2 0 2" },
        ],
        sage_equivalent: "plot(sin(x), (x, -5, 5), legend_label=\"sin(x)\"); plot x^2 0 2 lowers to plot(x**2, (x, 0, 2), legend_label=\"x^2\")",
        note: Some(
            "Plot supports multi-series vector literals such as `plot([sin(x), cos(x)], x=-5..5)` with labels derived from each expression. Successful plot result cards on SageMath with structured plot data show `Open interactive plot` to open or raise a separate per-entry interactive `egui_plot` window (`Plot — <input>` native OS window with embedded fallback in headless contexts) without submitting a worker request or touching history, selection, or editor input; pending/cancelled/error entries, raw `sage:` plots, custom/legacy workers without `plot_data`, and missing/corrupt cache entries (after restart or when not already loaded in memory) never open a window and stay legacy PNG-only. Navigation is primary-drag/plain-scroll pan, Ctrl/Cmd+wheel or pinch zoom, secondary-drag box zoom, double-click/`Reset view` reset, plus `Auto-fit`, `Equal aspect`, and `Grid` toggles with `On`/`Off` state; hover shows coordinates and the nearest visible series point. Free parameters discovered from the expression and bounds (excluding the plot variable, reserved math constants/functions/commands, and current session variables) default to `1`, show an expanding `-5..=5` step `0.1` slider and finite numeric text with inline validation preserving the last valid curve, reset per parameter or all, shared parameters apply by name across series, and never mutate history/editor/selection/PNG. A read-only plot variable label and numeric lower/upper range-bound fields with finite/ordered validation, non-color-only errors, `Reset range`, and a read-only symbolic-bound note map bound edits through the existing explicit plot input and share the same debounce path; grouped range/parameter/series/view/copy cards and window/plot/control surfaces follow the active app color scheme live; the window uses a framed header and styled grouped section cards/headings while keeping controls focusable and readable in narrow windows. Valid edits debounce about `180 ms`, coalesce to one latest resample, discard stale responses, show `Pending — updating plot…`, and on backend error hide stale geometry while preserving window/params and showing `Plot error: <message>` with `Retry`/`Reset` (`Reset` reschedules only when it changes a parameter value); successful resamples update the cache only and do not add history entries. Switching backends cancels pending resamples and hides stale geometry with `Plot error: plot evaluation cancelled`. Series visibility checkboxes toggle without resampling. Animation, play/pause, parameter sweep playback, and save/restore of parameter sets or presets are optional non-goals and are not implemented. `Copy summary` copies read-only expression substitutions sorted like `a = 2, b = 1`, `Copy CSV` copies visible finite points (`series,x,y` header), and `Copy PNG fallback` copies the legacy PNG path; copy actions are clipboard-only. Result-card plot pictures in Rail and Desk have a bottom-right drag-resize corner handle (`Resize plot image`) with a visible grip, resize cursor, tooltip, accessible button label/description, aspect-locked clamped sizing (`96 × 64` minimum unless default is smaller, `960 × 640` maximum and current-column width), responsive narrow clamp without losing the session-local requested width, focused arrow-key resizing (`32` px steps), and double-click/Enter/Home/Space or visible `Reset plot size` reset; resizing updates only session-local per-entry state, never calls a worker or network, and never changes history, selection, editor input, exports, stored PNGs/backgrounds, structured cache, or legacy PNG rendering, while the interactive window resizes via its native OS window frame. The window follows the active color scheme live while stored PNG/export/`Copy Sage` behavior is unchanged. Structured data is cached at `config_dir()/plot_data/<entry_id>.json` (schema version 1, 32 MiB cap, data only; missing/corrupt/wrong-version/oversized files are ignored on disk load after restart or when not already loaded in memory, while loaded data stays in memory and a successful resample rewrites the cache). Among built-in backends, only the SageMath backend emits structured plot data; built-in non-Sage backends reject plot input (`plots = false`), custom JSON-lines workers with `plots = true` may optionally emit `plot_data`, and custom workers without `plot_data` fall back to legacy PNG. Without a range, plot uses `x` over `-5..5`. The paren-free prefix shorthand `plot <expr> <lower> <upper>` or `plot <expr> <lower>..<upper>` (for example `plot x^2 0 2` or `plot sin(t)^2 -pi pi`) infers the plot variable when the scalar expression has exactly one free variable excluding built-in constants and reserved names; zero or multiple free variables report a friendly diagnostic pointing to `plot(expr, x=lower..upper)`. Each bound must be a bound atom: optional unary `+`/`-` applied to a number, identifier/constant (`inf`, `pi`, etc.), physical constant, or parenthesized scalar expression such as `(2*pi)`. Bounds must be scalar and dimensionless; unit quantities and structural non-scalars are rejected. Whitespace-separated bounds are split deterministically so they are not swallowed by implicit multiplication. Prefix plot is whole-input top-level shorthand; use call syntax when embedding it in assignments or other expressions. Successful scalar unit-free result cards with one free variable also show a `Plot` next step in the wrapped `Next steps` row deriving `plot(expr, var=-5..5)` with that actual free variable (for example `x^2 - 1` derives `plot(x^2 - 1, x=-5..5)` and `t^2` derives `plot(t^2, t=-5..5)`); the button tooltip shows the derived plot input, clicking submits it as a new pending selected history entry without touching editor input, diagnostics, assist popups, or focus, and plot outcomes themselves show no `Next steps` row. The action is hidden for zero/multiple free variables, unit-bearing expressions, physical constants, matrices/vectors/equations, plot inputs, and non-value outcomes, wraps in narrow Rail and Desk cards, and shows any worker error from the derived plot in the new history entry while the worker survives. Plotting requires the SageMath backend; the SymPy backend rejects plot input and prefix plot shorthand with an unsupported diagnostic naming SageMath in Settings, and Maxima also rejects plot input and prefix plot shorthand with a diagnostic naming SageMath in Settings; the Plot next step is hidden on both SymPy and Maxima, Qalculate! also rejects plot input and prefix plot shorthand with a Qalculate! diagnostic naming SageMath in Settings and hides the Plot next step while supported next steps remain, and PARI/GP rejects plot input and prefix plot shorthand with a PARI/GP diagnostic naming SageMath in Settings and hides all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) while matrix actions remain. GNU Octave rejects plot input and prefix plot shorthand with a GNU Octave diagnostic naming SageMath in Settings and hides all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) while matrix actions remain. Julia rejects plot input and prefix plot shorthand with a Julia diagnostic naming SageMath in Settings and hides all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) while matrix actions remain.",
        ),
    },
    HelpEntry {
        key: "assignment",
        title: "Assignment",
        category: "Getting started",
        summary: "Bind a name to a value or expression in the current session.",
        syntax: &["<name> = <expression>"],
        examples: &[
            HelpExample { input: "a = 5" },
            HelpExample { input: "v_0 = 2 pi" },
            HelpExample { input: "x = 2 + 3" },
            HelpExample { input: "n = 10" },
        ],
        sage_equivalent: "a = 5",
        note: Some(
            "Use `solve(...)` for equations or a top-level `lhs == rhs` equation to auto-solve its single unknown; a leading `name =` is an assignment. Built-in, command, and reserved `__` names cannot be assigned. Quick fixes never touch valid assignments or symbolic constants (`x = 4`, `a = 5`, `phi = const`) and never touch explicit `solve(...)` calls: the inline `Use == to solve` button is offered only for a top-level single-`=` equation such as `x^2 = 4` and rewrites the `=` span to `x^2 == 4`. Assignment inputs and raw `sage:` input show no quick fixes (raw `sage:` suppresses all quick fixes). Clicking a quick-fix button only rewrites the editor at the exact token/span, refreshes preview and diagnostics, and focuses the editor; it does not auto-evaluate, submit, change history, or change selection (press Enter or submit to evaluate), and its hover tooltip states that evaluation waits for Enter or submit. Quick-fix rows are deterministic, deduplicated, capped at three per rule, use no new worker calls or dependencies, wrap in narrow windows, and work in Rail and Desk layouts and active light/dark/editor color schemes. Assignments are persistent session bindings on SageMath, SymPy, and Maxima and on Qalculate!, PARI/GP, and GNU Octave; cancellation kills and restarts the active worker and replays recorded assignments (Maxima uses kill-and-replay with localized bound variables; Qalculate! replays ordered silent assignment preludes and rejects symbolic constant declarations (`phi = const`) with a Qalculate! diagnostic naming SageMath in Settings; PARI/GP kills/restarts its `gp -f -q` REPL child through the Python proxy on cancellation or timeout, with `LOCALCAS_GP_TIMEOUT_MS` defaulting to `5000` ms, replays recorded successful assignments in order, and rejects `phi = const` with a PARI/GP diagnostic naming SageMath in Settings; GNU Octave kills/restarts its `octave-cli` child through the Python proxy on cancellation or timeout, with `LOCALCAS_OCTAVE_TIMEOUT_MS` defaulting to `5000` ms, replays recorded successful assignments in order, and rejects `phi = const` with a GNU Octave diagnostic naming SageMath in Settings). Qalculate! allows free/bound variables only for `x`, `y`, `z`, and `n` (assign other names first), and assignments share a global namespace, so assigning `x` shadows bound `x` in later calculus. PARI/GP free identifiers are ASCII GP identifiers that cannot collide with GP keywords, functions, helpers, or reserved names; assignments use GP `=` and output is normalized without GP syntax leaks. Qalculate! code copies with `Copy Qalculate`, PARI/GP code copies with `Copy PARI/GP`, GNU Octave code copies with `Copy Octave`, and Julia code copies with `Copy Julia`; labels follow entry provenance. Julia kills/restarts its base-stdlib `julia` child through the Python proxy on cancellation or timeout, with `LOCALCAS_JULIA_TIMEOUT_MS` defaulting to `5000` ms, replays recorded successful assignments in order, and rejects `phi = const` with a Julia diagnostic naming SageMath in Settings.",
        ),
    },
    HelpEntry {
        key: "raw_sage",
        title: "Raw Sage",
        category: "Advanced",
        summary: "Send Sage code directly by starting the input with `sage:`; Raw backend code requires SageMath and is rejected on SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia.",
        syntax: &["sage: <Sage code>"],
        examples: &[
            HelpExample {
                input: "sage: factor(x^2 - 1)",
            },
            HelpExample {
                input: "sage: matrix([[1,2],[3,4]]).det()",
            },
            HelpExample {
                input: "sage: integrate(x^2, x)",
            },
            HelpExample {
                input: "sage: expand((x + 1)^3)",
            },
        ],
        sage_equivalent: "factor(x^2 - 1)",
        note: Some(
            "Raw Sage bypasses friendly parsing, LaTeX preview, and construct-specific help. Raw Sage previews and Rail raw Sage history displays truncate to one row with the full source available in the hover tooltip and accessibility description. Desk result header and Desk history rows use distinct non-color-only monospace glyphs (`…` Pending, `●` Result, `▲` Plot, `×` Error, `○` Cancelled) with scheme colors, and Desk and Rail expose accessible `Role::Status` status/detail. Header settings/manifest/replay notices wrap below the top row; replay warnings show `⚠ Warning:` severity with wrapped detail and a focusable **Dismiss** button, and error status pills are focusable/clickable and open Settings with full detail in tooltip and accessibility description. Raw `sage:` input suppresses all quick fixes (both inline diagnostic buttons and error-card buttons), suppresses the inline help strip, and never shows quick-fix buttons; use friendly notation if you want deterministic quick-fix suggestions such as `Replace fot with ft`, `Add )`, `Use == to solve`, `Replace simplfy with simplify`, `Replace s with m`, `Solve for x`, or `Replace with #c`. Clicking a quick-fix button rewrites the editor at the exact token/span, refreshes preview and diagnostics, and focuses the editor without auto-evaluating, submitting, changing history, or changing selection; hover tooltips state that evaluation waits for Enter or submit. Raw backend code requires the SageMath backend; the SymPy backend rejects `sage:` input with `unsupported by SymPy backend: raw backend code; select SageMath in Settings for raw backend code.` Maxima also rejects `sage:` input with `unsupported by Maxima backend: raw backend code; select SageMath in Settings for raw backend code.` Qalculate! also rejects `sage:` input with `unsupported by Qalculate! backend: raw backend code; select SageMath in Settings for raw backend code.` Qalculate! has no raw input escape hatch and shows friendly capability diagnostics for unsupported features. PARI/GP also rejects `sage:` input with `unsupported by PARI/GP backend: raw backend code; select SageMath in Settings for raw backend code.` PARI/GP has no raw input escape hatch, rejects unsupported features with PARI/GP diagnostics naming SageMath in Settings, normalizes GP output without `Mat(...)`/`~`/`Mod(...)`/`O(...)` leaks, and enforces `LOCALCAS_GP_TIMEOUT_MS` (default `5000` ms) with replay in its persistent `gp -f -q` proxy. GNU Octave also rejects `sage:` input with `unsupported by GNU Octave backend: raw backend code; select SageMath in Settings for raw backend code.`; its reserved `octave:` prefix is likewise rejected for raw code, its proxy has no raw escape hatch, it rejects unsupported features with GNU Octave diagnostics naming SageMath in Settings, normalizes output without Octave syntax leaks, and enforces `LOCALCAS_OCTAVE_TIMEOUT_MS` (default `5000` ms) with replay in its persistent `octave-cli` proxy. Julia also rejects `sage:` input with `unsupported by Julia backend: raw backend code; select SageMath in Settings for raw backend code.`; its reserved `julia:` prefix is likewise rejected for raw code, its proxy has no raw escape hatch, it rejects unsupported features with Julia diagnostics naming SageMath in Settings, uses only base Julia stdlib with no package installs or network access, normalizes output without Julia syntax leaks, and enforces `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000` ms) with replay in its persistent `julia` proxy.",
        ),
    },
    HelpEntry {
        key: "functions",
        title: "Functions and constants",
        category: "Reference",
        summary: "Curated function and constant names; `ln` lowers to Sage `log`, `asin`/`arcsin`, `inf`/`∞`, and `pi`/`π` are accepted, with enriched usage-ranked completions showing signature, description, and example details, context-tier ranking, capability filtering, insertion skeletons, a read-only inline help strip previewing recognized tokens under the cursor, and quick fixes for unknown command/function typos such as `simplfy(x)` suggesting `simplify`.",
        syntax: &["<function>(<argument>)", "<function>(<arg1>, <arg2>, ...)"],
        examples: &[
            HelpExample { input: "sin(x)" },
            HelpExample { input: "sqrt(x^2 + 1)" },
            HelpExample { input: "ln(e)" },
            HelpExample { input: "tan(pi/4)" },
            HelpExample { input: "atan(1)" },
        ],
        sage_equivalent: "sin(x), log(x), oo",
        note: Some(
            "Functions: sin, cos, tan, cot, sec, csc, asin/arcsin, acos/arccos, atan/arctan, sinh, cosh, tanh, ln/log, exp, sqrt, abs. Constants: pi/π, e, inf/∞. Precedence: `-x^2 = -(x^2)`, `2^3^2 = 2^(3^2)`, `1/2x = (1/2)*x`. Completion rows show signature, description, and example details and rank contextually by context tier first: commands first at top level (common supported commands `int`, `d/dx`, `solve`, `simplify`, and `plot` first, then other commands, functions, session variables, units, and constants), functions first in function contexts, units first at unit positions and conversion targets, session variables and mathematical constants first inside call arguments, functions and mathematical constants first after operators/operands, and constants after `#`. Usage-ranked completions record only accepted suggestions (`Tab` while a popup is open or click acceptance, never highlight or popup open) in local bounded frequency plus recency-bucket counters persisted atomically at `$XDG_CONFIG_HOME/localcas/usage.json` (missing, corrupt, or wrong-version files load empty); deterministic scoring reorders rows only within the same context tier with stable registry/catalog fallback ties and makes no worker or network calls. Capability filtering derives from the active backend's capabilities and manifest syntax metadata: unsupported commands, functions, constants, and units are withheld while unknown entries stay visible, learned usage never restores unsupported rows or crosses context tiers, and dedicated `#`/unit/conversion pickers remain capability-aware and stale-free. Accepting compatible command rows applies Help template skeletons: `int` inserts `int  dx` with the cursor between the two spaces and a duplicate `dx` guard that preserves an existing standalone `dx` suffix (with optional leading whitespace), `d/dx` inserts `d/dx `, `solve` inserts `solve(, x)`, and `plot` inserts `plot(, x=-5..5)`; suffix text is preserved and acceptance only edits input/cursor/focus without auto-evaluating, submitting, or changing history. Settings has **Reset completion usage** to clear learned counters and remove `usage.json` immediately, refreshing any open popup while preserving editor input, history, selection, and saved settings. Custom Desk history rows and browser rows expose actionable AccessKit roles with full untruncated labels/descriptions, explicit selected state for selectable rows, visual child labels under a hidden accessibility subtree, Space/Enter/pointer/AccessKit Click activation, text-click non-selection, and paint a scheme-aware focus stroke when focused. Ordinary typing never opens a popup by itself; press `Ctrl+Space` to open the ranked assist popup when the editor is focused and no popup is open, and while a popup is open press `Tab` or click to accept the highlighted row, `Shift+Tab` to select the previous row, or `Up`/`Down` to move the highlight; with no popup open `Tab`/`Shift+Tab` move keyboard focus out of the editor and `Up`/`Down` recall history; type to filter an open list, press `Enter` to always evaluate, and press `Esc` to dismiss an open result-card `Convert to…` picker first without clearing editor input or the assist/completion popup, otherwise dismisses this popup before clearing input on a second press (Escape is gated to the focused editor or an active popup). Popups work in both Rail and Desk layouts, active color schemes, and narrow windows. Keyboard navigation keeps the highlighted assist/unit row scrolled into view when selection or filtering changes, and selected-row metadata renders outside the scrolling list so it stays visible in long lists and narrow windows; the result-card `Convert to…` picker opens with its search field focused (persistent accessible name and description), filters as you type, scrolls its highlighted row into view, accepts with `Enter`, and restores editor focus on close without changing editor input. Inline help strip: with the cursor on or immediately adjacent to a recognized command, function, constant, or unit, the shared input card shows a quiet read-only single-line preview such as `mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])`, `normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)`, `#c — speed of light in vacuum · 299792458 m s^-1`, or `m — length (metre) · prefixable unit`. Hovering or clicking it never inserts or replaces text, opens a popup, steals focus, or submits; it disappears when the cursor leaves the token, truncates with an ellipsis in narrow windows while its full help text remains available through its hover tooltip and accessibility description, stays inert and single-row (at most 24 px), works in Rail and Desk layouts and active color schemes, and never replaces F1/Help, which still opens the full contextual Help panel. Quick fixes for functions and commands: an unknown command/function error such as `simplfy(x)` shows `Replace simplfy with simplify` on the error result card next to the backend copy action (`Copy Sage` on SageMath entries, `Copy SymPy` on SymPy entries, `Copy Maxima` on Maxima entries, `Copy Qalculate` on Qalculate! entries, `Copy PARI/GP` on PARI/GP entries, `Copy Octave` on GNU Octave entries, `Copy Julia` on Julia entries) and rewrites the exact function-name span to `simplify(x)`; candidates come only from the Help command/function registry using case-insensitive deterministic similarity, must pass the threshold and compile, are deduplicated and capped at three per rule, and skip tokens that are likely session variables or unrelated unknown expressions (for example `foo(x)` and `f(x)` show no fix). Clicking a quick-fix button rewrites the editor at the exact token/span, refreshes preview and diagnostics, and focuses the editor without auto-evaluating, submitting, changing history, or changing selection; the hover tooltip describes the rewrite and states that the input will not be evaluated until Enter or submit. Valid assignments, constants, explicit known calls, and raw `sage:` show no quick fixes (raw `sage:` suppresses all quick fixes); quick-fix rows are native keyboard-accessible egui controls that wrap in narrow windows, work in Rail and Desk layouts and active light/dark/editor color schemes, and use no new worker calls or dependencies. Basic functions and constants are shared across backends; Maxima maps `pi`, `e`, `i`/`I`, and `inf` to `%pi`, `%e`, `%i`, and `inf`, and rejects named Sage constants. Qalculate! supports the shared function set plus units/curated constants with `x`/`y`/`z`/`n` free/bound variables, lowers `golden_ratio` to `golden`, `inf`/`oo`/`infinity` to `infinity`, and rejects named Sage constants other than `pi`/`e`/`i`/`golden_ratio`/`catalan`/`inf`, plus `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, matrices, vectors, plots, raw code, systems, and symbolic constant declarations with Qalculate! diagnostics naming SageMath in Settings. PARI/GP supports the shared function set with numeric/constant arguments (symbolic transcendentals such as `sin(x)`/`exp(x)`/`log(x)`/`sqrt(x)` are rejected because GP returns truncated series; `cot`/`sec`/`csc`/`erf` are unavailable), maps `pi`/`π` to `Pi`, `e` to `exp(1)`, `i`/`I` to `I`, and `inf`/`oo`/`infinity` to `oo`, rejects named Sage constants, symbolic constant declarations, `approx`, calculus, solve/equations, units, physical constants, plots, vectors, raw code, and arbitrary GP functions/identifiers, and normalizes GP output without syntax leaks. GNU Octave supports the shared numeric/constant function set plus `round`/`floor`/`ceil`/`sign`/`sgn`/`erf`/`gamma`, maps `pi`/`e`/`i`/`I`/`inf` to `pi`/`exp(1)`/`1i`/`1i`/`Inf`, rejects named Sage constants, symbolic constant declarations, `approx`, `simplify`, `factor`, `expand`, calculus, solve/equations, units/constants, plots, raw code, and unmapped functions (including binary `log`/`ln`), and normalizes output without Octave syntax leaks. Julia supports the shared numeric/constant function set plus `round`/`floor`/`ceil`/`sign`/`sgn` and arbitrary-precision `big` combinatorics (`factorial(big(...))`/`binomial(big(...), ...)`), maps `pi`/`e`/`i`/`I`/`inf` to `pi`/`exp(1)`/`im`/`im`/`Inf`, rejects named Sage constants, symbolic constant declarations, `approx`, `simplify`, `factor`, `expand`, calculus, solve/equations, units/constants, plots, raw code, and unmapped functions (including `gamma`/`erf`/`rref` and binary `log`/`ln`), and normalizes output without Julia syntax leaks.",
        ),
    },
    HelpEntry {
        key: "units",
        title: "Units and conversions",
        category: "Physics",
        summary: "Evaluate physical quantities with units, convert with `to`/`->`, combine units with physical constants and symbolic expressions, discover units with dimension-aware in-place pickers, and preview the recognized unit with a read-only inline help strip; SageMath and Qalculate! support units and Qalculate! uses its curated constants catalog, while Maxima, PARI/GP, GNU Octave, and Julia reject units and physical constants.",
        syntax: &[
            "<number> <unit expression>  (e.g. `5 m`, `5 m/s^2`, `100 km/h`)",
            "expr to <unit>  or  expr -> <unit>  (`to base` for SI base units)",
            "unit(<unit expression>)  (explicit unit quantity, e.g. `unit(m)`, `phi * unit(m)`)",
            "m^2, m2, s^-1, m^(1/2), J/(kg K)  (powers, shorthand, groups, Unicode units)",
        ],
        examples: &[
            HelpExample {
                input: "5 m to ft",
            },
            HelpExample {
                input: "50 mph -> km/h",
            },
            HelpExample {
                input: "5 ft + 2 in to m",
            },
            HelpExample {
                input: "#g * 2 kg to N",
            },
            HelpExample {
                input: "1 eV to J",
            },
            HelpExample {
                input: "25 °C to °F",
            },
            HelpExample {
                input: "1 kWh to MJ",
            },
            HelpExample {
                input: "sqrt(9 m^2)",
            },
            HelpExample {
                input: "sin(90 deg)",
            },
            HelpExample {
                input: "#hbar * #c to eV nm",
            },
            HelpExample {
                input: "#k_B * 300 K to eV",
            },
            HelpExample {
                input: "phi * unit(m)",
            },
        ],
        sage_equivalent: "`5 m` lowers to `__localcas_quantity__(5, 'm')`; `unit(m)` lowers to `__localcas_unit__('m')`; `5 m to ft` lowers to `__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')`; `to base` lowers to target `'base'`; raw `sage:` is untouched.",
        note: Some(
            r#"Unit quantities and conversions are an offline first-class feature. The collision rule: on SageMath, SymPy, and Maxima, bare identifiers keep their ordinary variable/constant meaning (`m`, `s`, `G`, `phi`, etc.; `i`/`I` remain imaginary units), while Qalculate! rejects free identifiers that collide with its units (including prefixed spellings), physical constants, or functions in lowering before worker dispatch; a unit is recognized only (a) as a suffix immediately after a numeric literal, (b) inside a conversion target, or (c) inside the explicit `unit(...)` escape. Thus on SageMath, SymPy, and Maxima, `5 m` is five meters while `5*m` multiplies by variable `m` and `x m` stays implicit variable multiplication; on Qalculate!, free identifiers colliding with its units, constants, or functions (such as `m`) are rejected in lowering before dispatch, so use quantity forms such as `5 m`/`unit(m)` and assigned non-colliding names for symbols. `unit(m)` is the quantity 1 m, so `2 * unit(m)` and `phi * unit(m)` stay symbolic while carrying units. `to` is recognized as the conversion keyword only after a complete expression when followed by a unit target, `base`, or `optimal`; assignments and variable uses such as `to = 5` or `to(2)` are unaffected. Unit expressions support implicit or `*` multiplication, `/` division, parentheses (`J/(kg K)`), integer or rational powers (`m^2`, `s^-1`, `m^(1/2)`), and attached exponent shorthands (`m2`, `s-1`) whose exponent must be adjacent to its unit with no whitespace (`m 2` and `5 m 2` are not exponent shorthand); whitespace between unit factors, operators, and parentheses is otherwise ignored. Immediate SI prefixes (`km`, `mm`, `cm`, `µm`/`μm`/`um`, `nm`, `MeV`, `GeV`, `kPa`, `ns`, `kWh`, `kcal`, ...), plural/long aliases (`meters`, `feet`, `seconds`, ...), and common non-SI/physics units are included in the offline exact-factor catalog: SI base and derived units plus `min`, `h`, `day`, `L`, `t`, `ft`, `in`, `yd`, `mi`, `lb`, `eV` family, `Å`/`angstrom`, `fm`, `barn`, `u`/`amu`, `au`, `ly`, `pc`, `bar`, `atm`, `torr`/`mmHg`, `cal`/`kcal`, `erg`, `dyn`, `G`/`gauss`, `Mx`, `Oe`, `deg`/`rad`/`arcmin`/`arcsec`, `sr`, `rpm`, `mph`, and `kWh`. Unicode symbols are accepted: `Ω`/`ohm`, `Å`, `µ`/`μ` micro prefixes, `°`, `°C`, and `°F`. Conversions use `to` or `->` at the end of an expression (`5 m to ft`, `50 mph -> km/h`); the target is a unit expression, `base` (SI base units), or `optimal` (deferred: `to optimal` is not implemented yet and gives a positioned friendly diagnostic suggesting `to base` or an explicit unit). Conversion and arithmetic require matching dimensions: incompatible dimensions (`5 m to s`), incompatible arithmetic (`5 m + 2 s`), malformed or unknown units, and non-scalar quantities give positioned parser diagnostics or friendly worker errors while the worker survives. Base dimensions are length, mass, time, current, temperature, amount, and luminous intensity; angles (`rad`, `deg`, `°`) are dimensionless factors (`sin(90 deg)` gives 1), trig accepts dimensionless/angle arguments, and `exp`/`log`/`ln` and other transcendentals require dimensionless arguments. `sqrt` and powers carry dimensions (`sqrt(9 m^2)` gives 3 m; rational exponents are supported). Affine Celsius/Fahrenheit literals convert to Kelvin internally for arithmetic (`25 °C` is `298.15 K`); conversions to/from `°C`/`°F` apply the affine offset (`25 °C to °F` gives `77 degF`), and compound units containing affine temperature units are rejected. Results without an explicit `to` display SI base units after addition/dimension normalization by default; explicit conversions display the requested target unit. Results format in text with ASCII canonical unit ids and LaTeX with typeset units (for example `16.40419948 ft`, `1.602176634e-19 J`, `77 degF`, and `77\,{}^\circ\mathrm{F}`), using exact terminating decimals where possible, scientific notation for extreme magnitudes, and 10 significant digits for repeating rational conversions; `approx`/`N` preserve units while approximating the numeric coefficient. Symbolic Sage constants compose with units, and `#name` physical constants carry runtime SciPy unit metadata (`#c` is `m/s`, `#g` is `m/s^2`, `#hbar` is `s J`, `#k_B` is `J/K`) so `#g * 2 kg to N`, `#hbar * #c to eV nm`, and `#k_B * 300 K to eV` work; dimensionless `#name` constants stay ordinary scalars. Composition and formatting follow the standard dimensional rules above. The copy Sage output lowers quantities/conversions to the internal `__localcas_quantity__`, `__localcas_unit__`, and `__localcas_convert__` helpers, while raw `sage:` is untouched. Provenance is offline with no network: the worker owns an exact-factor unit catalog using exact SI definitions and defined conversion factors (e.g. `1 in = 0.0254 m`, `1 eV = 1.602176634e-19 J`, `1 kWh = 3.6 MJ`, `0 °C = 273.15 K`), while `#name` physical constants are approximate runtime values with CODATA provenance from the installed SciPy `scipy.constants` database. In-place unit picker: suggestions open automatically after `unit(` and after `to ` / `-> ` with trailing whitespace; `Ctrl+Space` at a unit position such as `9.81 ` opens the full searchable unit picker grouped by category, and typing while it is open continues filtering. Conversion targets filter to dimension-compatible units only when the left-hand dimension is reliably inferrable (`5 m to ` shows length units including `ft`, `in`, and `km`; `100 km/h to ` shows speed; temperature shows temperature units); otherwise all units are shown grouped by category and searchable, never guessed to a wrong category. Rows show signature, description, and example details; `Up`/`Down` move the highlighted row and scroll it into view, `Tab` or a click accepts it while open, `Shift+Tab` selects the previous row, selected-row metadata renders outside the scrolling list so it stays visible in long lists and narrow windows, with no popup open `Tab`/`Shift+Tab` move keyboard focus out of the editor, `Enter` always evaluates, `Esc` dismisses an open result-card `Convert to…` picker first without clearing editor input or the assist/completion popup, otherwise dismisses this popup before clearing input on a second press (Escape is gated to the focused editor or an active popup), and moving away, deleting the trigger, or focus loss closes it. Popups are non-blocking and work in both layouts, active color schemes, and narrow windows. Inline help strip: with the cursor on or immediately adjacent to a recognized unit in a recognized position (such as `5 m`, `unit(m)`, a conversion target, or a standalone recognized unit like `m`), the input card shows a quiet read-only single-line preview such as `m — length (metre) · prefixable unit`; canonical prefixable base units show `· prefixable unit`, while prefixed, compound, or non-prefixable units show `· unit`. Hovering or clicking it never inserts or replaces text, opens a popup, steals focus, or submits; it disappears when the cursor leaves the token, truncates with an ellipsis in narrow windows while its full help text remains available through its hover tooltip and accessibility description, stays inert and single-row (at most 24 px), works in Rail and Desk layouts and active color schemes, and never replaces F1/Help, which still opens the full contextual Help panel. Result-card Convert picker: successful quantity result cards with a known dimension and compatible units show a `Convert to…` button in the wrapped `Next steps` row (for example `5 m`, or the inner `5 m` of `5 m to ft`). Clicking it opens an app-level compatible-unit picker anchored at the button (clicking again toggles it closed) with a search field and rows that reuse the offline unit picker metadata, grouped by category, filtered to dimension-compatible units only, searchable, and showing signature/description/example hover metadata and selected-row details; the search field takes focus on open with a persistent accessible name and description, typing filters, `Up`/`Down` move and scroll the highlighted compatible row into view, `Enter` accepts it, and selected-row metadata renders outside the scrolling list so it stays visible in long lists and narrow windows; choosing a row submits `<source> to <unit>` (for example `5 m to ft`) as a new pending, selected history entry through the normal bridge path while leaving editor input, diagnostics, and assist popups untouched and restoring editor focus on close. Escape dismisses the picker without clearing editor input or disturbing the editor assist popup; an outside click, new submission, selection change, or entry invalidation (entry removed, non-value outcome, raw/plot kind, action mismatch, or no compatible rows) also closes it. The picker is clamped inside narrow windows and works in Rail and Desk layouts and active light/dark/editor color schemes; unit-free scalar results show scalar next steps (Plot, Differentiate, Integrate, Solve = 0) instead, and unknown dimensions or dimensions without compatible units show no `Convert to…` action. Worker errors from derived conversions appear in the new history entry while the worker survives; `Show steps` and copy actions remain unchanged. Quick fixes for units and conversions: deterministic quick-fix buttons appear inline with input diagnostics and on error result cards next to the backend copy action (`Copy Sage` on SageMath entries, `Copy SymPy` on SymPy entries, `Copy Maxima` on Maxima entries, `Copy Qalculate` on Qalculate! entries, `Copy PARI/GP` on PARI/GP entries, `Copy Octave` on GNU Octave entries, `Copy Julia` on Julia entries). Unknown unit typos use unit metadata/aliases only: `unit(fot)` or `5 m to fot` offers `Replace fot with ft`, and `unit(kgg)` offers `Replace kgg with kg`; `#spe` offers `Replace with #c` when the active constants catalog is loaded. A conversion dimension mismatch error card such as `5 m to s` offers only dimension-compatible target units (`Replace s with m` rewriting to `5 m to m`, `Replace s with km` rewriting to `5 m to km`, and `Replace s with cm` rewriting to `5 m to cm`) and rewrites only the target span; compatible conversions, unknown source dimensions, and unrelated diagnostics show no conversion quick fix. Clicking a quick-fix button rewrites the editor at the exact token/span, refreshes preview and diagnostics, and focuses the editor without auto-evaluating, submitting, changing history, or changing selection; hover tooltips describe the rewrite and state that the input will not be evaluated until Enter or submit. Quick-fix rows use native keyboard-accessible egui controls, are compile-checked, deterministic, deduplicated, capped at three per rule, use no new worker calls or dependencies, wrap in narrow windows, and work in Rail and Desk layouts and active light/dark/editor color schemes. Valid assignments (`x = 4`, `phi = const`), explicit `solve(...)`, and raw `sage:` input show no quick fixes (raw `sage:` suppresses all quick fixes). The inline Formula workbench reuses this unit catalog and conversion syntax for per-input canonical conversions and output unit conversions (including affine degC/degF where supported), validating finite numbers and dimension compatibility inline and showing a Settings capability message when the active backend lacks `units_conversions`. Units and conversions are supported on SageMath and Qalculate!; on SymPy, unit quantities, `unit(...)`, conversions, and unit-bearing physical-constant composition are rejected before worker dispatch with an unsupported diagnostic naming SageMath in Settings, unit picker rows are withheld with a capability note, the Convert to… next step is omitted, conversion quick fixes are filtered, and inline help appends the capability note for a recognized unit. Maxima also rejects unit quantities, `unit(...)`, conversions, and physical constants, with the same capability-note treatment and an empty unit/constants picker; select SageMath or Qalculate! for units and physical constants. PARI/GP rejects unit quantities, `unit(...)`, conversions, and physical constants with PARI/GP diagnostics naming SageMath in Settings, with the same capability-note treatment, no stale Sage/SciPy/Qalculate! rows, and `Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.` in the Constants tab and `#` picker; it rejects `approx`, calculus, solve/equations, symbolic constant declarations, named Sage constants, vectors, raw code, plots, and symbolic transcendentals, while supporting the algebraic/matrix/combinatorics subset with normalized output. Qalculate! supports unit quantities, `unit(...)`, conversions (`to`/`->`, `to base`), affine `degC`/`degF` temperatures (lowered to `celsius`/`fahrenheit`), and unit gauss `G` (lowered to `gauss`, while physical `#G` maps to Qalculate `G`), along with unit pickers and the `Convert to…` next step; it uses exact rational output (`fractions exact`), so `5 m to ft` renders `(6250/381) ft`, and rejects dimension mismatches such as `5 m to s` with Qalculate! diagnostics before worker dispatch. Qalculate! also supports its curated built-in physical-constants catalog (provenance `Qalculate! built-in catalog`, with no Sage or SciPy rows and 5 mathematical plus 19 physical constants) with unit composition (`#hbar * #c to eV nm`, `#k_B * 300 K to eV`), rejects unsupported constants such as `#Wien` in lowering, rejects free identifiers colliding with Qalculate! units, constants, or functions before dispatch, and limits free/bound variables to `x`, `y`, `z`, and `n` (assign other non-colliding names first). It rejects `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, matrices, vectors, plots, raw code, systems, and symbolic constant declarations; select SageMath in Settings for those features. PARI/GP also rejects `approx`, calculus, solve/equations, symbolic constant declarations, named Sage constants, vectors, raw code, plots, and symbolic transcendentals, while supporting its algebraic/matrix/combinatorics subset with normalized output. GNU Octave rejects unit quantities, `unit(...)`, conversions, and physical constants (`#name`) with GNU Octave diagnostics naming SageMath in Settings, with the same capability-note treatment, no stale Sage/SciPy/Qalculate! rows, and `Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.` in the Constants tab and `#` picker; it also rejects `approx`, calculus, solve/equations, symbolic constant declarations, named Sage constants, plots, raw code, combinatorics, distributions, statistics, transforms, and advanced helpers while supporting numeric arithmetic, matrices, column vectors, complex numbers, assignments, and replay with normalized output. Julia rejects unit quantities, `unit(...)`, conversions, and physical constants (`#name`) with Julia diagnostics naming SageMath in Settings, with the same capability-note treatment, no stale Sage/SciPy/Qalculate! rows, and `Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.` in the Constants tab and `#` picker; Julia also supports exact rationals, combinatorics, and matrices with normalized output while rejecting calculus, solve/equations, symbolic constant declarations, named Sage constants, plots, raw code, distributions, statistics, transforms, and advanced helpers."#,
        ),
    },
];

pub(super) static TEMPLATES: &[Template] = &[
    Template {
        label: "∫",
        before: "int ",
        after: " dx",
    },
    Template {
        label: "d/dx",
        before: "d/dx ",
        after: "",
    },
    Template {
        label: "lim",
        before: "lim x->",
        after: " ",
    },
    Template {
        label: "Σ",
        before: "sum ",
        after: ", n=1..",
    },
    Template {
        label: "solve",
        before: "solve(",
        after: ", x)",
    },
    Template {
        label: "simplify",
        before: "simplify(",
        after: ")",
    },
    Template {
        label: "factor",
        before: "factor(",
        after: ")",
    },
    Template {
        label: "expand",
        before: "expand(",
        after: ")",
    },
    Template {
        label: "approx",
        before: "approx(",
        after: ")",
    },
    Template {
        label: "plot",
        before: "plot(",
        after: ", x=-5..5)",
    },
];

pub(super) static COMMANDS: &[(&str, &str)] = &[
    (
        "int",
        "Command int <integrand> d<var> (definite or indefinite integral)",
    ),
    ("d/dx", "Command d/dx <expression> (symbolic derivative)"),
    (
        "lim",
        "Command lim <var>-><target> <expression> (symbolic limit)",
    ),
    (
        "sum",
        "Command sum <expr>, <var>=<lower>..<upper> (symbolic summation)",
    ),
    (
        "prod",
        "Command prod <expr>, <var>=<lower>..<upper> (symbolic product)",
    ),
    (
        "taylor",
        "Command taylor(expr) (Taylor polynomial expansion)",
    ),
    (
        "solve",
        "Command solve(equation, variable) (solve equations or linear systems)",
    ),
    (
        "simplify",
        "Command simplify(expression) (simplify an expression)",
    ),
    (
        "factor",
        "Command factor(expression) (factor a polynomial or expression)",
    ),
    (
        "expand",
        "Command expand(expression) (expand products and powers)",
    ),
    (
        "inspect",
        "Command inspect(expr) (function inspection view: plot, derivatives, series, roots, extrema)",
    ),
    (
        "approx",
        "Command approx(expression, digits) (numeric approximation)",
    ),
    (
        "nint",
        "Command nint(expr, x=a..b) (numerical definite integral)",
    ),
    (
        "find_root",
        "Command find_root(expr-or-equation, x=a..b) (numerical bracketed root)",
    ),
    (
        "nsolve",
        "Command nsolve(equation, x=guess) (numerical equation solver)",
    ),
    (
        "ode",
        "Command ode(equation, y, x, ics...) (ODE solver or derivative shorthand)",
    ),
    (
        "pde",
        "Command pde (first-order PDE equation with suffix shorthand)",
    ),
    ("laplace", "Command laplace(expr, t, s) (Laplace transform)"),
    (
        "inverse_laplace",
        "Command inverse_laplace(F, s, t) (inverse Laplace transform)",
    ),
    ("fourier", "Command fourier(f, x, k) (Fourier transform)"),
    (
        "inverse_fourier",
        "Command inverse_fourier(F, k, x) (inverse Fourier transform)",
    ),
    (
        "plot",
        "Command plot(expr) (plot an expression; prefix plot <expr> <a> <b> supported)",
    ),
    ("dot", "Command dot(u, v) (dot product of two vectors)"),
    (
        "cross",
        "Command cross(u, v) (cross product of two vectors)",
    ),
    ("norm", "Command norm(u) (Euclidean norm of a vector)"),
    (
        "grad",
        "Command grad(f, coords?) (gradient of a scalar field)",
    ),
    (
        "div",
        "Command div(F, coords?) (divergence of a vector field)",
    ),
    ("curl", "Command curl(F, coords?) (curl of a vector field)"),
    (
        "laplacian",
        "Command laplacian(f, coords?) (Laplacian of a scalar field)",
    ),
    ("det", "Command det(M) (matrix determinant)"),
    ("transpose", "Command transpose(M) (matrix transpose)"),
    ("inverse", "Command inverse(M) (matrix inverse)"),
    ("rank", "Command rank(M) (matrix rank)"),
    ("trace", "Command trace(M) (matrix trace)"),
    ("rref", "Command rref(M) (reduced row echelon form)"),
    ("eigenvalues", "Command eigenvalues(M) (matrix eigenvalues)"),
    (
        "eigenvectors",
        "Command eigenvectors(M) (matrix eigenvectors)",
    ),
    (
        "charpoly",
        "Command charpoly(M) (characteristic polynomial)",
    ),
    ("sage:", "Command sage: <Sage code> (raw Sage input)"),
];

pub(super) static FUNCTIONS: &[(&str, &str)] = &[
    ("sin", "Function sin(x) (sine)"),
    ("cos", "Function cos(x) (cosine)"),
    ("tan", "Function tan(x) (tangent)"),
    ("cot", "Function cot(x) (cotangent)"),
    ("sec", "Function sec(x) (secant)"),
    ("csc", "Function csc(x) (cosecant)"),
    ("asin", "Function asin(x) (inverse sine)"),
    ("arcsin", "Function arcsin(x) (inverse sine; alias of asin)"),
    ("acos", "Function acos(x) (inverse cosine)"),
    (
        "arccos",
        "Function arccos(x) (inverse cosine; alias of acos)",
    ),
    ("atan", "Function atan(x) (inverse tangent)"),
    (
        "arctan",
        "Function arctan(x) (inverse tangent; alias of atan)",
    ),
    ("sinh", "Function sinh(x) (hyperbolic sine)"),
    ("cosh", "Function cosh(x) (hyperbolic cosine)"),
    ("tanh", "Function tanh(x) (hyperbolic tangent)"),
    ("ln", "Function ln(x) (natural logarithm)"),
    ("log", "Function log(x) (natural logarithm, Sage log)"),
    ("exp", "Function exp(x) (exponential function)"),
    ("sqrt", "Function sqrt(x) (square root)"),
    ("abs", "Function abs(x) (absolute value)"),
    ("conjugate", "Function conjugate(z) (complex conjugate)"),
    (
        "conj",
        "Function conj(z) (complex conjugate; alias of conjugate)",
    ),
    ("real_part", "Function real_part(z) (real part)"),
    ("re", "Function re(z) (real part; alias of real_part)"),
    ("imag_part", "Function imag_part(z) (imaginary part)"),
    ("im", "Function im(z) (imaginary part; alias of imag_part)"),
    ("arg", "Function arg(z) (complex argument)"),
    (
        "polar",
        "Function polar(r, theta) (polar-form complex number)",
    ),
    (
        "rect",
        "Function rect(r, theta) (rectangular-form complex number)",
    ),
    ("binom", "Function binom(n, k) (binomial coefficient)"),
    (
        "choose",
        "Function choose(n, k) (binomial coefficient; alias of binom)",
    ),
    ("factorial", "Function factorial(n) or n! (factorial)"),
    (
        "multinomial",
        "Function multinomial(k1, k2, ...) (multinomial coefficient)",
    ),
    (
        "perm",
        "Function perm(n, k) (falling factorial or permutations)",
    ),
    (
        "arrangements",
        "Function arrangements(n, k) (falling factorial; alias of perm)",
    ),
    (
        "falling_factorial",
        "Function falling_factorial(n, k) (falling factorial)",
    ),
    (
        "rising_factorial",
        "Function rising_factorial(n, k) (rising factorial)",
    ),
    (
        "gamma",
        "Function gamma(x) (Euler gamma function; Greek γ stays a variable)",
    ),
    (
        "steps",
        "Function steps(int ...) (step-by-step integration walkthrough)",
    ),
    (
        "normal",
        "Function normal(mu, sigma, x) (normal probability density)",
    ),
    (
        "gaussian",
        "Function gaussian(mu, sigma, x) (normal probability density; alias of normal)",
    ),
    (
        "normal_cdf",
        "Function normal_cdf(mu, sigma, x) (normal cumulative distribution)",
    ),
    (
        "normal_mean",
        "Function normal_mean(mu, sigma) (normal mean)",
    ),
    (
        "normal_variance",
        "Function normal_variance(mu, sigma) (normal variance)",
    ),
    (
        "normal_stddev",
        "Function normal_stddev(mu, sigma) (normal standard deviation)",
    ),
    (
        "binomial",
        "Function binomial(n, p, k) (binomial probability mass)",
    ),
    (
        "binomial_cdf",
        "Function binomial_cdf(n, p, k) (binomial cumulative distribution)",
    ),
    (
        "binomial_mean",
        "Function binomial_mean(n, p) (binomial mean)",
    ),
    (
        "binomial_variance",
        "Function binomial_variance(n, p) (binomial variance)",
    ),
    (
        "binomial_stddev",
        "Function binomial_stddev(n, p) (binomial standard deviation)",
    ),
    (
        "poisson",
        "Function poisson(lambda, k) (Poisson probability mass)",
    ),
    (
        "poisson_cdf",
        "Function poisson_cdf(lambda, k) (Poisson cumulative distribution)",
    ),
    (
        "poisson_mean",
        "Function poisson_mean(lambda) (Poisson mean)",
    ),
    (
        "poisson_variance",
        "Function poisson_variance(lambda) (Poisson variance)",
    ),
    (
        "poisson_stddev",
        "Function poisson_stddev(lambda) (Poisson standard deviation)",
    ),
    (
        "exponential",
        "Function exponential(lambda, x) (exponential probability density)",
    ),
    (
        "exponential_cdf",
        "Function exponential_cdf(lambda, x) (exponential cumulative distribution)",
    ),
    (
        "exponential_mean",
        "Function exponential_mean(lambda) (exponential mean)",
    ),
    (
        "exponential_variance",
        "Function exponential_variance(lambda) (exponential variance)",
    ),
    (
        "exponential_stddev",
        "Function exponential_stddev(lambda) (exponential standard deviation)",
    ),
    (
        "uniform",
        "Function uniform(a, b, x) (uniform probability density)",
    ),
    (
        "uniform_cdf",
        "Function uniform_cdf(a, b, x) (uniform cumulative distribution)",
    ),
    ("uniform_mean", "Function uniform_mean(a, b) (uniform mean)"),
    (
        "uniform_variance",
        "Function uniform_variance(a, b) (uniform variance)",
    ),
    (
        "uniform_stddev",
        "Function uniform_stddev(a, b) (uniform standard deviation)",
    ),
    (
        "geometric",
        "Function geometric(p, k) (geometric probability mass)",
    ),
    (
        "geometric_cdf",
        "Function geometric_cdf(p, k) (geometric cumulative distribution)",
    ),
    (
        "geometric_mean",
        "Function geometric_mean(p) (geometric mean)",
    ),
    (
        "geometric_variance",
        "Function geometric_variance(p) (geometric variance)",
    ),
    (
        "geometric_stddev",
        "Function geometric_stddev(p) (geometric standard deviation)",
    ),
    ("mean", "Function mean(list) (arithmetic mean)"),
    (
        "variance",
        "Function variance(list) (population variance, 1/n)",
    ),
    (
        "stddev",
        "Function stddev(list) (population standard deviation, 1/n)",
    ),
    (
        "boltzmann",
        "Function boltzmann(E, T) (Boltzmann factor exp(-E/T))",
    ),
    (
        "fermi_dirac",
        "Function fermi_dirac(E, mu, T) (Fermi-Dirac distribution)",
    ),
    (
        "bose_einstein",
        "Function bose_einstein(E, mu, T) (Bose-Einstein distribution)",
    ),
    (
        "maxwell_boltzmann",
        "Function maxwell_boltzmann(m, T, v) (Maxwell-Boltzmann speed PDF)",
    ),
    (
        "partition",
        "Function partition(levels, T) (canonical partition function)",
    ),
    (
        "unit",
        "Function unit(unit) (explicit unit quantity, e.g. unit(m) is 1 m)",
    ),
    (
        "pi",
        "Constant pi (ratio of a circle's circumference to its diameter)",
    ),
    ("e", "Constant e (base of the natural logarithm)"),
    ("inf", "Constant inf (positive infinity)"),
    ("oo", "Constant oo (positive infinity (oo))"),
    (
        "infinity",
        "Constant infinity (positive infinity (infinity))",
    ),
    (
        "golden_ratio",
        "Constant golden_ratio (golden ratio phi = (1 + sqrt(5))/2)",
    ),
    (
        "euler_gamma",
        "Constant euler_gamma (Euler-Mascheroni constant)",
    ),
    ("catalan", "Constant catalan (Catalan's constant)"),
    ("log2", "Constant log2 (natural logarithm of 2)"),
    ("khinchin", "Constant khinchin (Khinchin's constant)"),
    ("glaisher", "Constant glaisher (Glaisher-Kinkelin constant)"),
    ("twinprime", "Constant twinprime (twin prime constant)"),
    ("mertens", "Constant mertens (Meissel-Mertens constant)"),
    ("i", "Constant i (imaginary unit)"),
    ("I", "Constant I (imaginary unit; alias of i)"),
];

/// Common unit and conversion completions. These are insertion keywords rather
/// than reserved function names, so they stay separate from `FUNCTIONS`.
pub(super) static UNIT_KEYWORDS: &[(&str, &str)] = &[
    ("to", "Unit conversion keyword (expr to <unit>, to base)"),
    ("base", "SI base conversion target (to base)"),
    ("m", "Unit meter (length)"),
    ("kg", "Unit kilogram (mass)"),
    ("s", "Unit second (time)"),
    ("A", "Unit ampere (electric current)"),
    ("K", "Unit kelvin (temperature)"),
    ("mol", "Unit mole (amount)"),
    ("cd", "Unit candela (luminous intensity)"),
    ("N", "Unit newton (force)"),
    ("J", "Unit joule (energy)"),
    ("W", "Unit watt (power)"),
    ("Pa", "Unit pascal (pressure)"),
    ("Hz", "Unit hertz (frequency)"),
    ("C", "Unit coulomb (electric charge)"),
    ("V", "Unit volt (electric potential)"),
    ("ohm", "Unit ohm (resistance)"),
    ("km", "Unit kilometer (length)"),
    ("cm", "Unit centimeter (length)"),
    ("mm", "Unit millimeter (length)"),
    ("um", "Unit micrometer (length)"),
    ("nm", "Unit nanometer (length)"),
    ("ft", "Unit foot (length)"),
    ("in", "Unit inch (length)"),
    ("mi", "Unit mile (length)"),
    ("mph", "Unit miles per hour (speed)"),
    ("min", "Unit minute (time)"),
    ("h", "Unit hour (time)"),
    ("day", "Unit day (time)"),
    ("L", "Unit liter (volume)"),
    ("eV", "Unit electronvolt (energy)"),
    ("MeV", "Unit megaelectronvolt (energy)"),
    ("GeV", "Unit gigaelectronvolt (energy)"),
    ("kWh", "Unit kilowatt-hour (energy)"),
    ("deg", "Unit degree (angle)"),
    ("rad", "Unit radian (angle)"),
    ("degC", "Unit degree Celsius (temperature, °C)"),
    ("degF", "Unit degree Fahrenheit (temperature, °F)"),
    ("Ω", "Unit ohm (Unicode Ω)"),
    ("Å", "Unit angstrom (Unicode Å)"),
];

pub fn all_entries() -> &'static [HelpEntry] {
    ENTRIES
}

pub fn entry(key: &str) -> Option<&'static HelpEntry> {
    ENTRIES.iter().find(|entry| entry.key == key)
}

pub fn quick_start() -> &'static HelpEntry {
    entry("quick_start").expect("quick_start entry must exist in the registry")
}

pub fn templates() -> &'static [Template] {
    TEMPLATES
}
