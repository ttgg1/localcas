# localcas — Design

**Date:** 2026-12-18
**Status:** Approved 2026-12-18 (builder check complete; two follow-up calls settled)
**Working name:** localcas (the repo directory name; easy to rename later)
**Distribution:** private GitHub repository on the user's account (`ttgg1/localcas`)

## Intent and why

A native desktop app for fast, one-off symbolic calculations backed by the local SageMath installation. The user is a physics student whose main work is calculus and algebra. Sage's own REPL already does the math; this app exists to make the *input, preview, results, and help* pleasant and fast — without starting a notebook.

The differentiator is **calculator-style math entry with live LaTeX typesetting**:

- Type friendly math such as `int x^2 sin(x) dx`, `d/dx (x^3 e^x)`, `solve(x^2 - 5x + 6 = 0, x)`.
- See the calculation typeset in LaTeX *as it is typed* (live preview).
- Press Enter once, get a typeset answer, and keep going.
- Help is always at hand: what the construct means, clickable examples, the methods, and the equivalent Sage command.
- Two switchable layouts ("REPL + help rail" and "Calculator desk") suit the same session.

Sage remains the source of truth for all computation; the app is the friendly front end.

## Goals

- Near-zero-friction small calculations: launch, type, see typeset preview, get typeset result.
- Friendly input language covering v1 physics-calculus/algebra needs, with a raw-Sage escape hatch.
- Native Rust + egui UI, no browser/webview, works offline at runtime against the local Sage.
- High-quality help: contextual panel, examples, template inserters, positioned syntax errors, simple completion.
- Two layouts over one shared session: **REPL + help rail** and **Calculator desk**, switchable in Settings.
- Responsive UI: Sage work and typesetting never block the frame loop; long computations can be cancelled.
- Parser/AST designed so v2 units and v2 interactive plotting drop in without a rewrite.
- **Installable Linux binary (v1, Linux x86_64 only):** a self-contained release executable distributed through GitHub Releases, with an automatic GitHub Actions nightly build/publish workflow (rolling `nightly` pre-release), a `PKGBUILD` for Arch-family packaging from that tarball, and an install script plus manual and from-source install paths.
- **Color schemes and scheme-driven plot colors (v1):** curated named app color schemes (dark/light/high-contrast plus editor-style themes) that theme the whole UI, the typeset math foreground, and the plot colors/background; switchable live in Settings and persisted. Inspired by the user's separate `vector-field-explorer` project.

## Non-goals (v1)

- Units / dimensional analysis / unit conversion (deferred to v2; parser and AST must leave room).
- Interactive plotting UI (v2). v1 provides a `plot(...)` shortcut to Sage's plot function, displayed as an image result.
- Matrices / linear-algebra notation, dedicated statistical notation, 3D plots, function definitions in friendly syntax (raw Sage can do these one-liners).
- Notebook documents, multiline cells, sharing/export, cloud sync, remote kernels.
- Natural-language input or an embedded AI chat.
- Live-pulling Sage docs from the internet; help content is curated in-app.
- Bundling or installing Sage; cross-platform packaging (macOS/Windows) and distro packages (deb/rpm/flatpak/AppImage) beyond the Linux x86_64 binary.

## Anti-goals

- Not a notebook, document editor, or Sage replacement.
- Must not hide what runs: every entry can show the equivalent Sage code, and raw Sage is always available.
- No Electron/WebView/embedded browser; no Jupyter kernel requirement.
- Must not freeze or lose typed input while Sage computes.
- Must not silently drop session variables when a calculation is cancelled.

## Constraints

- Environment verified: Sage 10.10 at `/usr/bin/sage`; Rust 1.100.1 / cargo available; Linux desktop; `latex`/`dvisvgm` present but the chosen renderer is pure Rust.
- Linux `python` can `import sage.all` (verified). The bridge must discover a working Sage-capable Python/interpreter rather than assume `sage -python` exists (it does not on this install).
- Runtime computations happen only in the local Sage process.
- Repo starts empty and is not yet a git repository.
- The project must be published to a **private GitHub repository on the user's account** (`ttgg1`; `gh` is authenticated with `repo` scope, SSH protocol). Keep the repo private.
- Packaging v1 is **Linux x86_64 only**; release artifacts still require a local Sage installation + Sage-capable Python at runtime (Sage is not bundled). The host is CachyOS/Arch-based with `makepkg`, `fakeroot`, `strip`, `pacman`, `namcap`, `gh`, `curl`, `wget`, and `sagemath` 10.10 installed; `ldd` shows the release binary needs only glibc (`libc.so.6`, `libm.so.6`, `libgcc_s.so.1`). The repo has no project LICENSE file yet — packaging must use a neutral placeholder license reference, not invent one.
- The GitHub repo is **private**, so GitHub release assets and raw files are not downloadable unauthenticated; install docs/scripts must support authenticated downloads (`gh` CLI with auth, or a bearer token env var) and treat explicit `LOCALCAS_RELEASE_BASE_URL` downloads as unauthenticated/offline-friendly.
- Plot theming relies on Sage 10.10 `Graphics` behavior verified locally: `plot(..., color=..., gridlines=..., frame=...)` options work, `axes_color`/`axes_label_color`/`tick_label_color`/`axes_width` are Graphics mutators, `gridlinesstyle` accepts a color dict, `save(..., transparent=True)` works, while `bgcolor=` is rejected (so background is composited by the app onto the scheme's plot surface).
- The reference project `vector-field-explorer` is GPL-3.0 and `localcas` has no license chosen; only ideas/palette values may be drawn from it, not copied code.

## Approaches considered and chosen

1. **Sage connection**
   - **Chosen: persistent bridge process.** A small Python worker launched with Sage's interpreter, speaking JSON lines over stdin/stdout. Sage starts once, the namespace persists, cancellation restarts the worker and replays recorded assignments.
   - Rejected: Jupyter kernel protocol (heavy: ZeroMQ + kernel discovery + protocol), and spawning `sage -c` per calculation (~0.5 s+ startup each, no persistent state).

2. **Input handling**
   - **Chosen: own lexer + parser → typed AST.** AST lowers to LaTeX (instant live preview) and to Sage source, with spans for diagnostics; it also knows which construct is under the cursor for contextual help and is the extension point for units.
   - Rejected: text rewriting to Sage and letting Sage parse (preview would need Sage per keystroke, fragile rewriting, Sage's errors).

3. **LaTeX typesetting in egui**
   - **Chosen: RaTeX** pure-Rust KaTeX-compatible engine (`ratex-parser`/`ratex-layout`/`ratex-render` or SVG, embedded KaTeX fonts via `ratex-katex-fonts`). Render to bitmap → egui texture, cached. Native, offline, fast; supports `\pu` for future units.
   - Rejected: system `latex` + `dvisvgm` (subprocess per formula, external TeX dependency), embedded webview + KaTeX (heavy, non-native).

4. **UI and state (my call, not challenged)**
   - eframe/egui; background worker thread + channels; one `Session` state shared by both layout views; plain JSON persistence for settings/history.

## Product design

### Window chrome

- Header bar: app name `localcas`, Sage status (`Starting…`, `● Sage 10.10`, `Restarting…`, `Sage not found — check Settings`), Help (`?` / F1), Settings (gear).
- Main area: one of the two layouts below.
- Settings dialog: **Layout** (`REPL + help rail` / `Calculator desk`), optional **Sage Python interpreter** override (default: auto-detect; must be a Python that can `import sage.all`), maybe history clear. Settings persist across launches.
- Default window roughly 1100×760, resizable; sensible minimum width; help rail collapses automatically when too narrow (toggleable).

### Layout B — REPL + help rail

- Main column: scrollback of past calculations (most recent at bottom), each entry showing the friendly input (monospace), the typeset LaTeX of the input, and the typeset result (or error/plot image).
- Bottom input card: live LaTeX preview above the monospace input line, cursor, hint strip (`Enter evaluate · Tab complete · F1 help · Esc clear`, `Up/Down history`).
- Right rail: contextual help for the construct/keyword in the current input (or Quick Start when empty): title + one-line meaning, syntax forms, clickable examples, equivalent Sage command, and template chips. Templates/help remain usable while computing.
- Auto-scrolls to newest entry unless the user scrolled up.

### Layout C — Calculator desk

- Left history sidebar: compact selectable list of session entries (friendly input text, newest last or first — builder's sensible call). Clicking an entry loads its input into the editor and shows its result in the result card; active entry highlighted.
- Main desk: big centered live LaTeX preview of the current calculation, monospace input line, template button row (`∫`, `d/dx`, `lim`, `Σ`, `solve`, `simplify`, `factor`, `expand`, `approx`, `plot`), and an answer/result card with copy actions (**Copy LaTeX**, **Copy Sage**, plus plain text copy where useful).
- Contextual help is the same component as the rail, shown in a collapsible right drawer toggled with `?` / F1 (and a visible "Help" button). It does not disappear — help features are available in both layouts.

### Shared behavior (both layouts)

- Switching layout keeps everything: input buffer, preview, history, selection, pending work, help state.
- **Enter** evaluates; **Esc** clears input; **Up/Down** recall previous inputs (when the completion popup is closed); **Tab** accepts a completion; **F1** toggles/focuses help; **Ctrl+,** opens Settings; a shortcut or settings menu switches layout (builder picks, e.g. Ctrl+Shift+L).
- Newest result is visibly pending (spinner + Cancel button) while Sage computes; the editor stays editable and responsive.

### Input language (v1, friendly notation)

Whitespace-insensitive; newlines not meaningful (single-line input).

**Lexical**
- Numbers: integers, decimals, scientific notation (`1.5e-3`).
- Identifiers: ASCII letters/digits/underscore (underscore allowed for subscripts, e.g. `v_0`); common Greek letters as Unicode (`θ`, `ω`, …) map to their ASCII names for Sage and render as Greek in LaTeX (`theta` and `θ` are the same variable). `pi`/`π`, `inf`/`∞` accepted. Curated function/constant vocabulary covers common physics-calculus names (sin, cos, tan, cot, sec, csc, asin/arcsin, acos, atan, sinh, cosh, tanh, exp, ln/log, sqrt, abs, e, pi, …); the exact table is data in the help registry and maps `ln` → Sage `log`, `∞` → `oo`, etc.
- Operators: `+ - * / ^`, unary `-`/`+`, parentheses. Implicit multiplication by juxtaposition (`2x`, `x sin(x)`, `(x+1)(x-1)`, `2(x+1)`).
- Precedence: `^` highest and right-associative; unary minus binds looser than `^` so `-x^2 = -(x^2)`; implicit multiplication has the same precedence as `*` and `/` and is left-to-right (`1/2x = (1/2)·x`; help examples parenthesize when in doubt).
- Punctuation for constructs: `,` (separator), `..` (range), `->` (limit arrow).

**Constructs**
- **Expression**: anything above, evaluated by Sage and typeset.
- **Assignment**: `name = expr` at top level for a single identifier. Stores the value in the Sage namespace; available afterwards (e.g. `a = 5` then `a^2` → `25`). A top-level `=` inside a larger expression is not an equation; the parser emits a hint to use `solve(...)`.
- **Integral**: `int <integrand> d<var>` (indefinite) and definite bounds, accepted in either documented form:
  - `int <integrand> d<var>, <var>=a..b` (canonical, example: `int x^2 sin(x) dx, x=0..pi`)
  - `int a..b <integrand> d<var>` (physics-style sugar, example: `int 0..pi x^2 sin(x) dx`)
  - `int 1/(1+x^2) dx` → `integrate(1/(x^2+1), x)`; with bounds → `integrate(f, (x, a, b))`. In the canonical comma form, `a`/`b` can be any expression incl. `inf`/`-inf`. In the leading-bounds form, `a` and the start of the integrand would be ambiguous if bounds were greedily parsed, so each leading bound is a **bound atom**: a number, identifier/constant, unary `+`/`-` applied to an atom, or a parenthesized expression (e.g. `int 0..(2*pi) x dx`). The same atom rule applies to the limit target (below). Help documents this.
  - The differential is `d` immediately followed by one variable letter (`dx`, `dt`, `dθ`); multi-letter integration variables are not supported in friendly syntax (use raw Sage).
  - `int` is a prefix construct that consumes the rest of the expression up to its terminator; it can be parenthesized/grouped as an operand (e.g. `2 * (int x dx)`). The helper documents that `int`/`d/dx`/`lim`/`sum` take the following expression.
- **Derivative**: `d/dx <expr>` for any variable name (`d/dθ sin(θ)`). Prefix construct consuming the following expression; parenthesize for clarity/grouping. Sage: `diff(expr, x)`. Higher orders in v2 or via `sage:`.
- **Limit**: `lim <var>-><target> <expr>`, where the target is a bound atom (number, identifier/constant incl. `inf`/`-inf`, unary minus, or parenthesized expression — e.g. `lim x->0 sin(x)/x`, `lim x->(pi/2) sin(x)`); Sage: `limit(expr, x=a)`.
- **Variables**: symbols do not need predeclaration. Unbound identifiers in a calculation become symbolic variables automatically (the bridge ensures this with Sage's `var`), while previously assigned names keep their values (`a = 5` then `a^2` → 25).
- **Sum/Product**: `sum <expr>, <var>=a..b` and `prod <expr>, <var>=a..b`; also accepted aliases `Σ`/`∏`; bounds include `inf`/`-inf`; Sage: `sum(expr, n, a, b)` / `product(...)`.
- **Solve**: `solve(<equation>, <var>)` or `solve(<equation>)` (variable inferred when only one free symbol; otherwise a friendly error). Equations use `=`. Sage: `solve([eq], var)` or `solve(eq, var)`; solutions shown typeset (list or readable `x = …` form).
- **Algebra commands**: `simplify(expr)`, `factor(expr)`, `expand(expr)`; direct Sage mappings.
- **Numeric**: `approx(expr)` or `approx(expr, digits)`, where `digits` is a count of decimal significant digits → Sage `N(expr, digits=digits)` (note: Sage's positional second argument is precision in *bits*, so lowering must use the `digits=` keyword). `approx(pi, 10)` shows `3.141592654`. (`N(...)` could be accepted as an alias if trivial.)
- **Plot shortcut**: `plot(<expr>, <var>=a..b)`; range optional (default `x=-5..5`); calls Sage `plot(...)` and saves a PNG image that the result area displays inline. Image results are first-class.
- **Raw Sage escape hatch**: lines starting with `sage:` (optional space) are sent to Sage with Sage's preparser applied (`sage.repl.preparse.preparse`, so `^`, Sage integer/preparsed syntax work) and share the same persistent namespace; the result is typeset via `latex()` when possible, else plain text/stdout is shown. No friendly preview for raw lines — show the code in a Sage-badged preview.
- **Not in friendly syntax v1**: multiple statements, function definitions, lists/matrices, inequalities, multivariate `solve`, nested assignment. Use `sage:`.

The grammar must be structured so the parser can later accept units (e.g. identifiers resolving to quantities, unit expressions, conversions) without reworking expressions; see V2 hooks.

### Live preview

- Parse on every input change (cheap, pure Rust). Valid input → AST → LaTeX → RaTeX → preview in the preview slot.
- RaTeX parsing/layout/rasterization runs off the UI thread: the UI requests `(key, latex, style)`, a worker returns RGBA, and the UI polls results each frame and uploads textures on the UI thread, showing a subtle placeholder while typesetting. Ready/failed textures are cached by LaTeX + style in a bounded LRU, and stale results are discarded via a generation counter on scheme change. Rail history (and the Desk history sidebar) are row-virtualized so only visible entries render/request formulas.
- Invalid/incomplete input while typing → no harsh error styling; show a subtle, positioned diagnostic hint under the input (e.g. "unclosed (", "expecting expression after +") and keep the last valid preview dimmed or a neutral placeholder (builder's call; must not feel flashing/jumpy). On Enter, the error becomes prominent.
- Raw `sage:` input shows a monospace code preview with a "Sage" badge; no LaTeX preview attempt.
- Typical expressions must update within a frame or two per keystroke.
- Empty input: neutral placeholder ("Type a calculation…") plus maybe one rotating quick-start example; help rail shows Quick Start.

### Execution, results, errors

- On Enter: if the input parses, produce a `CompiledCalculation` (Sage source, LaTeX of input, construct key for help, kind: expression/assignment/plot/raw) and send to the bridge; input clears immediately (or stays? — input clears and the entry becomes the pending history item so you can type the next one; keep pending visible at bottom of history/result card). If it does not parse, show the diagnostic and keep the input.
- One request in flight at a time; pressing Enter while busy queues the next request in FIFO order (or the UI clearly indicates busy — queueing is preferred).
- Result rendering: symbolic/number results come back with LaTeX (from Sage via `latex()`, guarded) and a plain-text fallback; display typeset LaTeX when available, else monospace plain text. Assignments show the assigned value. Errors show a concise Sage exception message (traceback stripped, internal bridge frames hidden) in an error card; where cheap, add a hint (e.g. unknown variable → check assignments).
- **Plot results**: bridge saves the PNG into the app cache/temp directory and returns the path (or bytes); app loads it as an image texture and shows it in the result area (scaled to fit, no interactive controls in v1).
- Copy actions (desk result card and history entries where sensible): Copy LaTeX, Copy Sage, Copy plain text result.
- Session history entry stores: friendly input, preview LaTeX (or raw flag), compiled Sage source, outcome (value LaTeX/text/stdout/image path/error), timestamp. History persists across launches (state file, capped, e.g. last 200 entries); the Sage variable namespace starts fresh per launch (documented in UI? at least expected).
- **Cancellation and recovery**: Each pending calculation has its own Cancel control. Cancelling a queued (not yet running) request simply removes it from the queue. Cancelling the running calculation kills the worker; the bridge supervisor respawns it and silently replays recorded successful top-level assignments and successful raw Sage runs (variables, functions, etc.) in order in a strict namespace with no auto-created symbolic variables, so missing dependencies fail loudly instead of becoming placeholders. A failed replay entry is reported and dropped from the log, affected queued/running requests receive terminal error outcomes, status returns to a usable state, and future submissions work without retrying poison entries. Unexpected worker death is shown in the status pill; next evaluation/restart recovers the same way. Request IDs prevent stale responses from landing in the UI. No automatic timeout (integrals can legitimately take long); Cancel is the escape hatch.

### Help and ease of use

- **Help registry** (static, in-app data): one entry per construct/keyword/function: canonical name, aliases, category, one-line description, syntax form(s), 2–3 examples, Sage equivalent template, optional notes. Quick Start entry with common calculations and keyboard hints.
- **Context selection**: derive from the construct/identifier covering the cursor or recognized in the input (e.g. typing `int ...` selects Integral help; clicking into `solve(...)` selects Solve; empty input → Quick Start). Unknown raw Sage → generic Raw Sage help.
- **Help panel** (rail in layout B, drawer in layout C): renders the entry with **clickable examples** (load the example into the input and focus it; do not auto-run) and **template chips** that insert a snippet with the cursor placed at the first blank (e.g. `int | dx`).
- **Syntax diagnostics**: span-based messages, friendly wording, hints for common mistakes (unclosed delimiter, missing `dx`, equation outside `solve`, unknown command near a known one).
- **Completion**: Tab opens/accepts completion for curated command/function names and session variable names; popup shows candidates with one-line descriptions where available. Plain typing never opens or accepts the popup, and Enter always evaluates; Shift+Tab cycles backward and Escape dismisses the popup before clearing input. Keep it simple; no Sage-namespace introspection in v1.
- Keyboard hints visible in the input card; plan for accessibility of focus (input focused on launch; clicking example focuses input).

### Persistence and settings

- Settings: layout mode, **color scheme** (named scheme id; default dark scheme), Sage Python interpreter override (optional), window size/position if easy. Stored in a local JSON config file (XDG path on Linux). Older or invalid settings without a color scheme load the default scheme without failing.
- History: persisted separately (XDG data path) with a cap; pruning oldest first.
- Plot images: app cache/temp, cleaned/reused by content hash or deleted on exit (builder's call).

### Color schemes and plot theming (v1)

- **Named schemes as pure data.** A scheme is a self-contained palette: UI colors (window/panel background, widget fills/strokes, text, accent, selection, corner rounding), the **math foreground color** used for live preview and typeset results, and a **plot palette** (background surface, grid, box/axes, axis/tick/label colors, and a curve-color ramp). Default scheme **Dark Laboratory** matches today's dark look; **White Paper** is the light scheme; **High Contrast** favors legibility. Add curated editor-style schemes inspired by `vector-field-explorer` (e.g. Tokyo Night, Catppuccin Mocha and Latte, Nord, Gruvbox Dark/Light, Solarized Dark/Light, Dracula, One Dark, Monokai; exact curated subset is the builder's call as long as there is a dark default, a light scheme, a high-contrast scheme, and several distinct named themes with distinct plot ramps). Scheme data is static/in-app (offline, no fonts fetched).
- **Application.** Selecting a scheme in Settings applies immediately everywhere: egui visuals for both layouts, help/drawers/popups, math preview and result typesetting color, and plot rendering. Selection text on the accent color is chosen (black/white) for WCAG contrast. Switching scheme never resets input, history, selection, pending work, or the bridge. Persisted in `settings.json`; missing/unknown scheme id falls back to Dark Laboratory.
- **Plot colors follow the scheme.** `plot(...)` renders with the active scheme's plot palette: curve color from the scheme's ramp (e.g. first curve color), grid/axes/tick/label colors and gridline style from the scheme, and the plot background from the scheme's plot surface. Since Sage 10.10 rejects `bgcolor=`, the plot is saved transparent with scheme-colored curves/axes/grid and composited by localcas onto the scheme's plot background (either in the app or via the worker; builder decides). The app passes the active plot style to the worker for plot kind requests (protocol extension allowed) so plot styling is not hard-coded in lowered Sage source. Already-rendered history plots keep the look they were generated with (store their background/style with the plot outcome or bake the composite opaque) so changing schemes does not produce mismatched backgrounds; newly evaluated plots use the current scheme.

### Symbolic constants and Copy Typst (v1.x follow-ups)

These follow-ups were filed as issues #17 and #18 and approved after v1. They build on the v1 seams without changing v1 behavior.

- **Symbolic constants (`name = const`).** A top-level `name = const` (single identifier on the left, the keyword `const` alone on the right) declares `name` as a symbolic constant for the session, e.g. `phi = const`. Constants stay symbolic through differentiation, integration, limits, and results (`d/dx (phi x^2)` → `2 φ x`; `int phi x dx` → `½ φ x²`; `lim x->0 phi sin(x)/x` → `φ`), and Greek/Unicode names render as their Greek symbol (`\phi`). The declaration lowers to Sage `var('phi')` and is stored/replayed like any successful session assignment, so cancellation recovery keeps it. Preview typesets as `\phi = \mathrm{const}`; equivalent Sage is `phi = var('phi')`. Built-in constants (`pi`, `e`, `inf`/`oo`) and reserved friendly names cannot be declared as constants, and `const` used anywhere else is a friendly diagnostic. Re-declaring the same constant is harmless; a later ordinary value assignment with the same name replaces the symbolic constant (help documents this). The worker's friendly namespace exposes `var`; the help registry gains a **Symbolic constants** entry with clickable examples, context selection understands top-level `name = const`, Quick Start mentions the form, completion offers declared constants, and the README cheat-sheet includes it.

- **Copy Typst.** A **Copy Typst** button sits immediately next to **Copy LaTeX** wherever Copy LaTeX exists (shared result-card action row used by the Rail history and the Desk result card), only for entries with non-empty LaTeX. Clicking converts the entry's LaTeX with local `pandoc -f latex -t typst` (input passed as `$latex$`), strips the outer `$…$` pair from the trimmed output, and copies the Typst math body; the README explains wrapping in `$…$` in Typst. Conversion runs off the UI thread via a dedicated cache: the button shows `Converting…` while pending, auto-copies when the conversion finishes, reuses cached results on repeat clicks, and shows an inline `Copy Typst failed: …` message if pandoc is missing, exits non-zero, or produces empty output — never blocking the frame loop or panicking, and Copy LaTeX continues to work. Failed conversions are retryable. Settings gains an optional **Pandoc executable (Copy Typst)** override (blank = `pandoc` on `PATH`; stored in `settings.json`, missing field loads as `None`), with draft/Save/Cancel behavior like the Sage Python override. The README documents the feature, the optional local pandoc dependency (tested with pandoc 3.11), the override, copy semantics, and failure behavior. Tests cover pure helpers, real local-pandoc conversion outputs for acceptance snippets, missing/failing/empty-output pandoc errors, cache behavior, settings persistence, and manual UI wiring in both layouts.

### Taylor series expansions (v1.x follow-up)

Filed as issue #21 and approved after v1; it builds on the friendly-notation → AST → Sage lowering pipeline.

- **Syntax.** `taylor(expr)`, `taylor(expr, x=a)`, and `taylor(expr, x=a, n)`. The expansion point `a` defaults to `0` and the order `n` defaults to `3`, meaning terms through degree `n` are included as a truncated polynomial (no big-O remainder initially; a remainder/series form can come later). Examples: `taylor(sin(x))` → `x - x^3/6`; `taylor(ln(x), x=1)` → degree-3 expansion about 1; `taylor(exp(x), x=0, 5)` → degree 5; `taylor(sin(phi*x), x=0, 3)` keeps a declared constant `phi` symbolic.
- **Rules.** The expansion variable may be inferred when the expression has exactly one free symbol; otherwise a friendly diagnostic suggests `taylor(expr, x=a)`. Orders must be non-negative integers and malformed/trailing arguments produce positioned diagnostics. Multivariate Taylor expansion is out of scope for now.
- **Lowering.** Explicit calls lower to Sage `(expr).taylor(x, a, n)`; the single-argument form uses a small worker helper (like one-argument `solve`) that inspects the expression's free variables and requires exactly one before applying `.taylor(..., 0, 3)`. Results flow through the existing typeset/copy pipeline and work with symbolic constants.
- **Help and UI.** The help registry gains a **Taylor expansions** entry with syntax, clickable examples, and equivalent Sage; context selection recognizes `taylor(...)`, completion offers `taylor`, and the README cheat-sheet documents the syntax and defaults. Tests cover parser acceptance/rejection and diagnostics, precedence/whitespace/Unicode, exact lowering, real-Sage expansions, help example compilation, and manual UI preview/result/copy checks.

### Vectors and vector calculus (v1.x follow-up)

Filed as issue #22 and approved after v1/#17/#21; built on the existing friendly-notation → AST → Sage lowering pipeline.

- **Vector literals and arithmetic.** `[1, 2, 3]`, `[x, y, z]`, `[phi, 0, 1]` create Sage vectors (`vector([...])`). Components are any friendly expressions. Vectors typeset as clear math, preferably column vectors (`\begin{pmatrix}...\end{pmatrix}`); if the renderer requires the simpler shape, Sage's row style is acceptable. In Sage 10.10, vector `+`/`-` is elementwise, scalar scaling works on either side (`2*[1,2,3]`, `[1,2,3]*2`, `x*[1,2,3]`, `[1,2,3]*x`), and vector `*` vector is the dot product (`[1,2,3]*[1,2,3]` → `14`, `[1,2,3]*[x,y,z]` → `x + 2y + 3z`).
- **Dot, cross, norm.** `dot(u, v)`, `cross(u, v)`, and `norm(u)` take vectors. Shortcut `*` between vector operands means dot product; shortcut `x` between two vector literals (`[1,2,3] x [1,2,3]`, whitespace-insensitive, optional Unicode `×`) means cross product (`(0, 0, 0)`; `[x,y,z] x [1,2,3]` → `(3y - 2z, -3x + z, 2x - y)`). `x` remains an ordinary variable everywhere else, so `cross(u, v)` is the form for vector variables. Malformed/misused vector syntax gets positioned friendly diagnostics (for example cross with a scalar literal), and the worker returns friendly errors rather than raw tracebacks for wrong operand types.
- **Gradient, divergence, curl, Laplacian.** `grad(f, [x, y, z])` returns the gradient vector; `div(F, [x, y, z])` the divergence scalar (a function name only — `/` stays division); `curl(F, [x, y, z])` the curl vector; `laplacian(f, [x, y, z])` the scalar Laplacian. The coordinate list may be omitted when the expression has exactly one free symbol (otherwise a friendly error asks for coordinates explicitly). Symbolic constants declared with `name = const` stay symbolic. Sage lowering uses worker helpers over Sage's verified `vector`, `.dot_product`, `.cross_product`, `.norm`, `.gradient`, `.div`, and `.curl` operations plus a scalar-field Laplacian (`sum(diff(f, v, 2))`); helpers live in the friendly namespace like the solve/Taylor helpers.
- **Help, completion, tests, docs.** Help gains a **Vectors & vector calculus** entry (syntax, clickable examples that compile, equivalent Sage), context selection and completion know the operator/function names, and the README cheat-sheet documents literals, shortcuts, and all four differential operators. Tests cover vector-literal and shortcut parsing/rejection/diagnostics/spans, precedence/whitespace/Unicode/reserved words, the `*` vs `x` cross-operator ambiguity (`[1,2,3]*[1,2,3]` vs `[1,2,3]x[1,2,3]`), exact LaTeX/Sage lowering, real-Sage worker results for all acceptance examples, help example compilation, and manual UI checks of previews/results/copy actions in both layouts.

### Matrices and linear systems (v1.x follow-up)

Filed as issue #23 and approved after the vectors follow-up; it builds on the same friendly-notation → AST → Sage lowering pipeline.

- **Matrix literals and arithmetic.** `[[1, 2], [3, 4]]`, `[[a, b], [c, d]]`, and `[[1, phi], [0, 2]]` create Sage matrices; every entry is a friendly expression. Rows are non-empty comma-separated lists with equal length; ragged, empty, or improperly nested literals get positioned friendly diagnostics. Matrix `+`/`-` is elementwise only between matrices of the same shape; mixing a matrix with a scalar or vector via `+`/`-` produces a friendly worker error rather than Sage's diagonal scalar shift. Scalar scaling works on either side (`2*M`, `M*2`, `x*M`, `M*x`), and `*` is shape-aware via Sage (matrix × vector yields a vector, matrix × matrix is matrix multiplication); vector `*` vector remains the dot product shortcut. Mismatched shapes and wrong operand types produce friendly errors from the worker rather than raw tracebacks.
- **Linear algebra commands.** `det(M)`, `transpose(M)`, `inverse(M)`, `rank(M)`, `trace(M)`, `rref(M)`, `eigenvalues(M)`, and `eigenvectors(M)` accept matrices (square matrices for `det`/`inverse`/`trace`/`eigen*`); `charpoly(M)` may be added if cheap. Symbolic entries and declared constants (`phi = const`) remain symbolic where Sage supports it (`det([[x, y], [1, phi]])` → `φx - y`). Eigenvalue/eigenvector results are presented readably (e.g. `[[2, -1], [-1, 2]]` eigenvalues `1, 3`). Friendly arithmetic keeps integer division exact (rational entries, determinants, inverses, and systems are exact rather than floats), while decimal literals remain approximate. `matrix(SR, rows)` (or equivalent) coercion ensures symbolic/rational entries and exact answers work; results typeset via Sage's `latex()` (documenting its `\left(\begin{array}{rr}...` form or a preferred `pmatrix` wrapper/fallback).
- **Linear systems.** `solve([x + y = 3, x - y = 1], [x, y])` extends `solve` to a list of equations with a list of variables and returns readable assignments (`x = 2, y = 1`) typeset in the result card; existing `solve(equation)` and `solve(equation, x)` behavior is unchanged (assigned vector/matrix variable arguments get a friendly error). Systems with symbolic parameters and constants stay symbolic; inconsistent, underdetermined, or malformed systems get friendly errors, while consistent redundant overdetermined equations are accepted. Built-in, command, worker, and reserved `__` names cannot be assignment targets.
- **Lowering and worker helpers.** Matrix literals lower to `matrix(SR, [[...], [...]])` (exact tests); commands map to worker helpers exposed in the friendly namespace (like solve/Taylor/vector helpers) that perform shape, type, and arity validation with friendly `ValueError` messages and call Sage's verified `.det()`, `.transpose()`, `.inverse()`, `.rank()`, `.trace()`, `.rref()`, `.eigenvalues()`, `.eigenvectors_right()`, and `solve(..., solution_dict=True)` / list forms. `solve` system lowering stays friendly-aware and never bypasses parser diagnostics. Help registry gains a **Matrices & linear systems** entry with syntax and compilable clickable examples (determinant, eigenvalue, inverse, linear system), context selection and completions know the commands, reserved/shared vocabulary drift guards stay coherent, and the README cheat-sheet documents matrix literals, commands, systems, and shape/type behavior.
- **Tests and docs.** Parser unit tests cover accepted/rejected matrix literals (ragged, empty, justified nested brackets, whitespace, Unicode, expression entries), equation/variable list parsing in `solve`, precedence/composition, and positioned diagnostics; exact LaTeX preview and Sage lowering tests; real-Sage worker integration for every acceptance example (`det([[1,2],[3,4]])` → `-2`; `eigenvalues([[2,-1],[-1,2]])` → `{1, 3}`; inverse/transpose/rank; `solve([x+y=3, x-y=1], [x,y])` → `x = 2, y = 1`; symbolic matrix with `phi`; mismatched shapes and non-square errors), help example compilation, drift guards, README, and manual UI preview/result/copy checks in both layouts.

### Complex numbers and phasors (v1.x follow-up)

Filed as issue #24 for physics work with complex arithmetic and phasors (AC circuits, waves, quantum).

- **Imaginary unit and reserved names.** In friendly input both `i` and `I` denote the imaginary unit, so `(1 + 2i) * (3 - i)`, `2i`, `i(θ)`, and `abs(3 + 4i)` work; `i`/`I` are reserved and cannot be assignment targets, symbolic-constant names, or expansion/integration/limit/sum/plot variables (positioned friendly diagnostic suggesting another name or raw `sage: var('i')`). `j` remains an ordinary variable. Raw `sage:` stays the escape hatch: use raw `sage: var('i')` to create a literal symbol named `i` (plain raw `i` is Sage's imaginary unit). Symbolic constants such as `phi = const` stay symbolic in complex expressions.
- **Functions and phasors.** Existing `abs` applies to complex values; friendly calls map to Sage's `conjugate` (alias `conj`), `re`/`real_part` → `real_part`, `im`/`imag_part` → `imag_part`, and `arg` → `arg`; the unary complex helpers reject non-scalar operands with friendly worker errors. Phasor helpers `polar(r, theta)` and `rect(r, theta)` evaluate to `r*exp(I*theta)` and `r*cos(theta) + I*r*sin(theta)` through worker helpers that validate both operands are scalar (literal vector/matrix arguments are rejected by the parser; runtime vector/matrix/list/equation arguments get friendly errors). `exp(i*pi)` evaluates to `-1` where Sage simplifies, and `exp(i*theta)` remains symbolic. Wrong arity/type forms get friendly parser/worker errors. `abs` remains Sage's built-in (non-scalar `abs` arguments give Sage's usual error).
- **Lowering and typesetting.** Friendly lowering maps the imaginary unit to Sage `I`; previews render `i` as `\mathrm{i}` (e.g. `2i` → `2\mathrm{i}`), while Sage's result typesetting (`5 i + 5`, `-1`, etc.) flows through the existing LaTeX/copy pipeline. The worker's friendly namespace exposes `I`, `conjugate`, `real_part`, `imag_part`, and `arg`; aliases lower to canonical names. The shared vocabulary, reserved-name checks, and drift guards are updated consistently.
- **Help and docs.** The help registry gains a **Complex numbers & phasors** entry with syntax, compilable clickable examples (`(1 + 2i) * (3 - i)`, `abs(3 + 4i)`, `exp(i*pi)`, `arg(i)`, `conjugate(3 + 4i)`, `polar(2, pi/3)`, `rect(2, pi/3)`), and equivalent Sage notes. Context selection and completions know the complex helpers, and the README cheat-sheet documents the syntax, reserved `i`/`I`, `polar`/`rect`, and the raw `sage: var('i')` escape.
- **Tests.** Parser unit tests cover reserved `i`/`I` behavior, implicit multiplication (`2i`), precedence/whitespace/Unicode/reserved words, accepted expressions and positioned rejections; exact LaTeX preview and lowering tests; real-Sage worker integration for arithmetic, `abs`/`arg`/`conjugate`/`re`/`im`, `exp(i*pi)` and symbolic Euler forms, phasor helpers, symbolic constants, friendly errors, and worker survival; help example compilation/context/completions/drift guards; README; manual UI preview/result/copy checks.

### Numerical integration and root finding (v1.x follow-up)

Filed as issue #25 and approved after v1; gives physics calculations numeric escape hatches when symbolic integration or solving is slow or has no closed form. All run through the existing background Sage bridge (UI never blocks; Cancel uses the same worker kill/replay behavior).

- **Numerical definite integral:** `nint(expr, x=a..b)` (range form mirrors `plot`; bounds may be `inf`/`-inf`) and the prefix shorthand `nint <integrand> <a>..<b>` (e.g. `nint x^2 0..4`, inferring the variable when the integrand has exactly one free variable, otherwise directing to the explicit call form) compute a numeric definite integral via Sage's `numerical_integral`, returning the numeric value only (error estimate discarded; full precision shown). Examples: `nint(sin(x), x=0..pi)` → `2.0`; `nint(exp(-x^2), x=-inf..inf)` → `1.7724538509055139`. The integration variable is a validated binding name (reserved names rejected) and is passed to the worker helper so it can validate against the integrand's free variable(s); constant integrands such as `nint(1, x=0..1)` are allowed and declared symbolic constants are not reported as mismatches. Lowering calls a small worker helper wrapping `numerical_integral` and friendly errors. Optional precision/digits is not part of this first cut (documented; use `approx` on symbolic integrals for decimal control).
- **Bracketed numerical root:** `find_root(expr-or-equation, x=a..b)` computes a root in the bracket via Sage's `find_root`; both `find_root(x^2 - 4, x=0..3)` and `find_root(x^2 = 4, x=0..3)` work and return `2.0`. Invalid brackets / no sign change / failures produce friendly ValueErrors.
- **Root from a starting guess:** `nsolve(<equation>, x=guess)` solves a single equation numerically starting from a numeric guess (e.g. `nsolve(cos(x) = x, x=0.7)` → `0.739085133215161`). Since Sage 10.10 does not expose an `nsolve` global, the worker helper converts the equation to SymPy and uses `sympy.nsolve` (SymPy 1.14 is available in the local Sage Python), returning a numeric Sage value and friendly diagnostics on failure/non-convergence. Existing `solve(...)` behavior is unchanged.
- **Typesetting and lowering:** LaTeX preview renders `\operatorname{nint}`/`\operatorname{find\_root}`/`\operatorname{nsolve}` with named variable/bound/guess arguments; result LaTeX comes from the numeric Sage value. `.lower()` emits worker helper calls (`__localcas_nint__`, `__localcas_find_root__`, `__localcas_nsolve__`) exposed in the friendly namespace; `nint`/`find_root`/`nsolve` join the shared vocabulary and help registry. Parser rejects malformed ranges/bindings/equations with positioned diagnostics (equations are allowed only as the first argument of `solve`/`nsolve`/`find_root`); reserved variable names and `i`/`I` remain rejected.
- **Help, README, tests.** Help entry **Numerical methods** (`numerics`) documents syntax, numeric caveats, examples that compile, and equivalent Sage/Python lowering; context selection recognizes the commands and completions include them. README adds a numeric-tools cheat-sheet section. Tests cover parser acceptance/rejection with exact diagnostics/spans, precedence/whitespace/Unicode/reserved bindings, exact LaTeX/Sage lowering, real-Sage worker integration for all acceptance examples/error paths/worker survival, and help example compilation/completion/drift guards.

### Ordinary differential equations (v1.x follow-up)

Filed as issue #26 and approved after v1, with the prime/equality shortcut proposed in the issue comments and SymPy's `dsolve` probed as the reliable solver (Sage 10.10's Maxima-backed `desolve` is brittle for unconstrained second-order parameters). Queue placement: after numerics and before PDEs.

- **Prime notation and auto-shortcut.** `'` is a postfix prime on the dependent-function name: `y'` is the first derivative of `y` with respect to the default independent variable `x`; `y''` is the second derivative; `y'(t)` names an explicit independent variable `t` (and `y''(t)` likewise). Prime is distinct from factorial `!`. A top-level differential equation using `==` automatically triggers ODE solving, mirroring the planned algebra-solver `==` shortcut: `y' == k*y`, `y'(t) == -lambda*y(t)`, `y'' + omega^2 y == 0`. Optional comma-separated initial conditions follow the equation using `==`: `y' == k*y, y(0) == 1`; `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0`. Here `y(0)` and `y'(0)` are values/derivatives at the point `0` of the independent variable. Explicit wrapper form remains available for disambiguation and embedded use: `ode(<equation using = or ==>, <dependent>, <independent>)` with optional initial-condition arguments (e.g. `ode(y' = k*y, y, x, y(0) = 1)`). Existing assignments (`a = 5`), algebraic `solve(...)`, and `=` equations remain unchanged; `==` without a differential unknown is left for the algebra-solver feature and receives a friendly diagnostic until then.
- **Scope and parameters.** First-order equations and linear constant-coefficient second-order ODEs (homogeneous or with simple forcing where SymPy `dsolve` returns a closed form); order > 2, systems of ODEs, nonlinear unsupported forms, and malformed prime/IC syntax produce positioned parser diagnostics or friendly worker errors. Non-dependent symbols (`k`, `omega`, `lambda`, and `phi = const` symbolic constants) remain symbolic parameters. `y` in the equation/ICs is the dependent function; `y'(t)` fixes the independent variable; conflicting independent variables or `i`/`I`/reserved bindings are rejected. Initial-condition count must match ODE order; missing/extra conditions produce friendly diagnostics.
- **Lowering and worker.** New AST support for prime derivative/prime-call nodes and a compiled ODE request; lowering calls a worker helper (e.g. `__localcas_ode__`) that builds SymPy `Function`/`Derivative`/`Eq`, invokes `sympy.dsolve` (SymPy 1.14 available in local Sage Python), applies initial conditions via `ics=...`, rewrites/simplifies simple results for readable output (e.g. `y(x) = C1*exp(k*x)`; `y(x) = cos(omega*x)` for harmonic with `y(0)=1, y'(0)=0`; exponential/trig equivalents acceptable for general harmonic and documented), and returns friendly ValueError on unsupported/failed solves; worker stays alive after errors; cancellation/replay uses existing bridge behavior. Equivalent Sage `desolve` form is shown in help/README for reference (solver executes SymPy).
- **Help/README/tests.** Registry entry **Differential equations** (`ode`) with syntax, clickable compilable examples (`y' == k*y`, `y'' + omega^2 y == 0`, `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0`, `ode(y' = k*y, y, x)`), equivalent Sage hint, parameter/IC notes; `ode` in shared vocabulary/help commands/drift guards; context/completions; README ODE section. Tests: parser unit tests per user priority (prime tokens/orders, `y'(t)`, `==` top-level, commas/ICs, explicit `ode`, whitespace/Greek/reserved, malformed and unsupported forms with exact diagnostics/spans, factorial `!` non-interaction), exact LaTeX/lowering tests, real SymPy-worker integration for decay/growth, decay with IC, harmonic family, harmonic ICs, repeated-root second order, forcing if supported, symbolic constants, unsupported/error survival; no regressions.

### Partial differential equations (first-order shorthand; v1.x follow-up)

Filed as issue #41 and queued after ODE solving (#26). It builds on the `==` auto-solve convention and the shared worker-helper pattern while staying honest about SymPy's PDE capabilities.

- **Textbook suffix notation.** Inside a top-level `==` equation, partial derivatives of a dependent field are written with underscore suffixes made only of the letters `x`, `y`, `z`, `t`, where each letter means one partial derivative with respect to that variable and repeated/mixed suffix letters mean higher or mixed derivatives: `u_t` = ∂u/∂t, `u_x` = ∂u/∂x, `u_tt` = ∂²u/∂t², `u_xx` = ∂²u/∂x², `u_xy` = ∂²u/∂x∂y. Examples: `u_t + c*u_x == 0`, `u_t == a*u_x`, `u_x + u_y == 0`, `u_t == 0`. The dependent field is the base name (`u`), a SymPy `Function` of the independent variables inferred from the suffixes in canonical order `(x, y, z, t)` filtered to those present (e.g. `u(x, t)`, `u(x, y)`). Bare `u` in the same PDE equation refers to that function.
- **Context and coexistence.** Suffix-partial interpretation applies only to top-level `==` equations containing at least one `base_<suffix>` identifier whose suffix uses only `x`, `y`, `z`, `t`; ordinary identifiers such as `v_0`, `T_1`, `x_max`, and uses outside such PDE equations keep their existing meaning. Existing ODE prime `==` shortcuts (`y' == ...`), assignment `name = ...`, `solve(...)`, and raw `sage:` are unchanged; raw `sage:` remains the escape hatch for ambiguous names or unsupported forms. Symbolic parameters and declared symbolic constants (`c = const`, `alpha = const`) stay symbolic; reserved names including `i`/`I` are rejected as PDE bases/bindings with positioned diagnostics.
- **First-order-only solver scope (SymPy 1.14 reality).** Per SymPy's PDE documentation (`https://docs.sympy.org/latest/modules/solvers/pde.html`), `pdsolve` currently supports only first-order PDEs: supported examples return general solutions with arbitrary functions (`u_t + c*u_x == 0` → `u(x, t) = F(x - c t)`; `u_t == a*u_x` → `u(x, t) = F(a t + x)`; `u_x + u_y == 0` → `u(x, y) = F(x - y)`; `u_t == 0` → `u(x, t) = F(x)`), rendered through the normal LaTeX result pipeline. Total derivative order is the sum of suffix letters. Any higher-order PDE — including heat `u_t == alpha*u_xx`, wave `u_tt == c^2*u_xx`, and Laplace `u_xx + u_yy == 0` — or any unsupported/nonlinear/failed `pdsolve` case must parse and preview normally but fail at solve time with a friendly error stating clearly that **only first-order PDEs are currently supported** (never a raw `NotImplementedError`/traceback); the worker stays alive. Initial/boundary-value PDEs and general second-order solving are out of scope until a solver supports them (documented in help/README).
- **Lowering and worker.** The parser/compiler preserves the PDE equation, dependent base name, and inferred independent variables and lowers through a friendly worker helper (e.g. `__localcas_pde__`; exact typed arguments pinned in tests, no raw user-code execution) exposed in `_friendly_namespace()`. The worker validates the total derivative order and variable consistency, builds SymPy `Function`/`Derivative`/`Eq`, calls SymPy 1.14 `pdsolve` for first-order cases, catches unsupported/failed solves into friendly ValueErrors including the first-order-only message, and returns a readable solution object. Existing cancellation/replay/worker-survival behavior applies. An equivalent SymPy/Sage reference is documented in help/README (execution uses SymPy via the local Sage Python).
- **Help/README/tests.** Help registry gains a **Partial differential equations** entry with syntax, clickable compilable examples (supported first-order equations plus a higher-order example whose runtime note explains the first-order-only limit), equivalent solver reference, and caveats; `REQUIRED_KEYS`, context selection (PDE suffix equation selects the entry), completions, and shared vocabulary drift guards stay green; README cheat-sheet explains suffix notation, canonical variable order, contextual rule, symbolic constants, and the first-order-only limitation with the SymPy docs link. Tests cover parser acceptance/rejection/diagnostics/spans (suffix orders, mixed/whitespace/Unicode/Greek, canonical vars, ordinary underscore identifiers untouched, reserved base rejection, coexistence with ODE prime/`==`, assignments and solve), exact LaTeX preview/lowering, real-SymPy worker integration for all supported first-order examples, symbolic parameters/constants, higher-order heat/wave/Laplace returning the exact first-order-only friendly error, unsupported/nonlinear failures, and worker survival.

## Technical design

### Stack

- Rust binary crate(s) built with cargo; eframe/egui for UI; serde + serde_json for settings, history, and bridge protocol; RaTeX crates for math rendering; embedded KaTeX fonts; PNG handling for plot images (e.g. `image` crate or egui's image loaders); clipboard via egui's copy APIs.
- Python bridge script shipped with the binary (`include_str!` to a runtime temp/app-data path, or executed via `-c`/stdin — builder's choice, but no install step for the user).
- No async runtime required: std threads + channels; UI polls result channel in `update` and workers call `ctx.request_repaint()` (or equivalent) on completion.

### Module seams and responsibilities

Proposed modules (single crate with modules, or a small workspace if the builder prefers; keep the seams testable without a GUI):

- **`mathlang`** (pure, no I/O):
  - lexer with spans; parser (hand-written lexer + Pratt/recursive-descent; no parser-generator dependency needed); AST; diagnostics; LaTeX lowering; Sage lowering; compile entry point returning `CompiledCalculation` or diagnostics.
  - AST keeps spans and is unit-ready (see V2 hooks). Context key derivation for help lives here or in help lookup from tokens/AST.
- **`sage`**:
  - bridge protocol types (request/response JSON shared logically with Python worker); supervisor that locates the Sage-capable interpreter (`sage -python` if available, otherwise discovering Python that imports `sage.all` / `sage` CLI hints, plus optional settings override), spawns worker, frames JSON lines, tracks request ids, queues, kills/restarts, replays assignments; background worker thread(s) + channels; capture of user stdout inside the bridge so protocol frames are never corrupted.
- **`render`**:
  - RaTeX wrapper: LaTeX string + style → rasterized image (RGBA) → texture handle; LRU cache; handles bad LaTeX gracefully.
- **`help`**:
  - static help registry (entries, examples, templates), lookup by context key / command name / completion vocabulary.
- **`app`**:
  - `LocalCasApp` (eframe::App), `Session`, `HistoryEntry`, `UiState`/`Settings`; components: header, input editor (buffer, cursor/key handling, completion popup, diagnostics), preview widget, history list/scrollback, result card, help panel, template chips, settings dialog; `rail_view` and `desk_view` layout functions composing the same components and state.
- **`main.rs`**: eframe launch, config/state load.

### Sage bridge protocol (draft — builder may refine field names)

- Transport: newline-delimited JSON. Requests from Rust over worker stdin; responses from Python over worker stdout. During evaluation the bridge redirects Python stdout/stderr (contextlib) into captured text so `print` from user code cannot corrupt protocol frames; protocol writes use the original stdout handle.
- Request kinds: evaluate friendly-compiled Sage source (with kind tag expression/assignment/plot/raw), maybe ping/version query at startup, cancel handled out-of-band by killing the process.
- Response fields: request `id`, status/ok, `stdout`, `stderr`, `latex` (nullable), `text` (repr fallback), `image_path` (for plots), `error` (type + message, traceback stripped or kept separately).
- Bridge evaluates in a persistent namespace dict (`sage.all` imported). For expression results it captures the object and tries `latex(obj)` safely; adjacency: assignments record name/value. For plot kind it runs `plot(...).save(path)` to an app-provided path. Startup handshake returns Sage version string.
- Worker startup: locate a Python/Sage interpreter. On this machine `/usr/bin/python` imports `sage.all`; `sage -python` is unsupported. Strategy: try configured executable → `sage -python` (if supported) → `python3`/`python` with `sage.all` import probe → derive from `sage` CLI if possible; clear error state if none.

### Rendering

- Use RaTeX parser/layout/render (or SVG→raster) with embedded KaTeX fonts (`ratex-katex-fonts`). Rasterize on a background worker thread and convert returned RGBA bitmaps to `egui::ColorImage`/textures on the UI thread; cache by `(latex, font_size, color, dpr)` in a bounded LRU, discard stale generations on scheme change, and scale by `pixels_per_point` for HiDPI. If RaTeX errors on a string, fall back to showing the raw LaTeX/text rather than crashing or blanking.

### Threading and state

- UI thread owns `Session` and `Settings`; never blocks on Sage I/O.
- Bridge supervisor thread owns child process I/O; requests/responses/cancel/status via channels; completion triggers repaint.
- Pending calculation shown as a history item; on response, matched by id; stale ids discarded. Cancellation/replay tracked in session (ordered log of successful assignments and raw Sage runs).

### Packaging and distribution (v1, Linux only)

- **Artifact:** `cargo build --release --locked` yields `target/release/localcas` — a single self-contained executable (Python worker embedded via `include_str!`, KaTeX fonts embedded); Sage and Python remain runtime prerequisites resolved locally.
- **App branding:** `packaging/localcas.png` (a 256×256 RGBA PNG rendered from the SVG logo) is embedded in the binary; the app sets it as the window icon (`ViewportBuilder::with_icon`) and shows a 24px logo beside the `localcas` title in the shared header of both layouts. PNG decode/icon/texture failures degrade gracefully to no logo. Branding decode/dimension tests run without a display.
- **CLI:** `localcas --version` / `-V` prints `localcas <version>` and exits 0 before GUI init (works headless).
- **Nightly workflow:** `.github/workflows/nightly.yml` runs on a nightly cron schedule, on `workflow_dispatch`, and on push to `main` (concurrency group `nightly`, `contents: write`). On `ubuntu-latest` it builds the release binary, packages `localcas-x86_64-unknown-linux-gnu.tar.gz` (binary `localcas` at archive root, plus the freedesktop `.desktop` entry and SVG icon assets) and `SHA256SUMS`, and creates/updates a rolling pre-release tagged `nightly` with both release assets (overwriting previous ones). Publishing happens only after a successful build/package.
- **Install script:** `scripts/install.sh` (POSIX `sh`) downloads the `nightly` release assets, verifies SHA-256, refuses non-Linux hosts, and installs the binary to `${PREFIX:-$HOME/.local/bin}/localcas` without requiring root; exits non-zero and installs nothing on any failure; prints a PATH hint when needed.
  - `LOCALCAS_RELEASE_BASE_URL` overrides the base URL for offline/local tests (`file://` supported via curl) and downloads unauthenticated from it.
  - When `LOCALCAS_RELEASE_BASE_URL` is unset: if `gh` is installed and authenticated, use `gh release download nightly --repo ttgg1/localcas` for the assets; else if `GH_TOKEN`/`GITHUB_TOKEN` is set, download with curl/wget using `Authorization: Bearer $TOKEN`; else download unauthenticated from the public GitHub release URL with curl/wget (against a private repo this fails cleanly). A missing downloader, download failure, missing asset, or checksum mismatch exits non-zero with nothing installed.
- **Desktop entry and icon:** maintain a freedesktop desktop entry template (`[Desktop Entry]`, `Type=Application`, `Name=localcas`, a short `Comment`, `Icon=localcas`, `Terminal=false`, `Categories=` with a single main category such as `Science;Math;`, useful `Keywords`, `StartupNotify=true`) and an SVG application icon (`packaging/localcas.svg` or `assets/`); `desktop-file-validate` accepts the installed entry without hints. `scripts/install.sh` installs the desktop file to `${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop` with `Exec` pointing at the absolute installed binary path (`${install_dir}/localcas`, properly quoted/escaped for Desktop Entry paths containing spaces or reserved characters) and installs the icon to `${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg`; no root is required. All checks/downloads/extraction happen before any install write, and a failed prerequisite, checksum, or missing desktop/icon asset exits non-zero with no binary, desktop file, or icon installed. Desktop/icon cache refresh tools are optional (run only when present). The installed desktop file must let the launcher launch the installed binary regardless of `PATH`.
- **PKGBUILD:** repo-root `PKGBUILD` packages `localcas` for Arch-family systems from the prebuilt `nightly` tarball: `arch=('x86_64')`, `pkgver=0.1.0`, `pkgrel=1`, `provides=('localcas')`, `source` built from `${LOCALCAS_RELEASE_BASE_URL:-https://github.com/ttgg1/localcas/releases/download/nightly}/localcas-x86_64-unknown-linux-gnu.tar.gz`, `sha256sums=('SKIP')` with a comment on pinning checksums for stable releases, `depends` covering `sagemath`, `glibc`, `gcc-libs`, and no makedepends; `package()` installs the extracted binary to `$pkgdir/usr/bin/localcas` (755), the desktop file to `$pkgdir/usr/share/applications/localcas.desktop` (with system `Exec=localcas` or the packaged absolute `/usr/bin/localcas` path), and the icon to `$pkgdir/usr/share/icons/hicolor/scalable/apps/localcas.svg`. No project license has been chosen, so `license` uses a neutral placeholder reference (e.g. `LicenseRef-proprietary`) with a TODO comment rather than inventing one. Comments document the default release source and an optional mirror/offline directory workflow: download the tarball from the release URL (or with `gh release download nightly --repo ttgg1/localcas -p localcas-x86_64-unknown-linux-gnu.tar.gz -D <dir>`), then `LOCALCAS_RELEASE_BASE_URL=file://<dir> makepkg -si`.
- **PKGBUILD tests:** `scripts/test-pkgbuild.sh` validates `PKGBUILD` syntax (`bash -n`), runs `package()` in a temp srcdir/pkgdir against a fake tarball (with desktop and icon fixtures) asserting the binary, desktop file, and icon are installed at their expected `/usr/...` paths (and desktop fields are valid), and runs a real `makepkg` build in a temp copy against a fake `file://` release tarball (namcap informational only, not a failure gate).
- **Docs:** README is public-release-ready and includes the logo image at the top (SVG in `packaging/`), quick install via raw GitHub `curl ... install.sh | sh` or clone, direct release download URLs, and no private-repo/authentication prerequisite; it documents the nightly release (Linux x86_64 only, rolling pre-release updated nightly and on merge to `main`), the desktop entry and icon paths (`${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop`, `${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg`, and `/usr/share/...` from the Arch package), how to launch from the application menu, `PKGBUILD`/`makepkg -si` (direct from the public release URL, with optional `LOCALCAS_RELEASE_BASE_URL` mirror), manual download + checksum + desktop/icon install, optional `gh`/token authenticated fallback, and from-source `cargo install --path . --locked` / `cargo build --release --locked` (noting the desktop entry is installed by the installer/PKGBUILD, not by `cargo install`).

### V2 hooks (do not implement now)

- **Units**: AST/lowering separated from surface syntax; identifiers are generic names, spans preserved; add a semantic resolution/quantity layer and unit-aware Sage emission later; RaTeX supports `\pu` for typeset units; help registry is extensible. Avoid baking "all identifiers are plain Sage symbols" assumptions outside the lowering boundary.
- **Interactive plotting**: `plot` already returns an image result variant; keep result kinds extensible (e.g. add plot-data variant later); expression AST reused for sampling.
- **More constructs**: help registry + grammar constructs are data-driven enough to add (e.g. higher derivatives, definite integral leading bounds already sugar, systems of equations).

## Development process (repo + AI pipeline)

- Initialize git in the repo; copy this design to `docs/superpowers/specs/2026-12-18-localcas-design.md` and commit.
- Create the private GitHub repository on the user's account (`gh repo create localcas --private --source=. --remote=origin --push` while authenticated as `ttgg1`; first verify `gh auth status` and that `ttgg1/localcas` does not already exist; keep it private). Push all work there as it progresses.
- Install mattpocock skills for this repo (e.g. `npx skills@latest add mattpocock/skills -a opencode` or equivalent into the repo's skills location) alongside superpowers; run `setup-matt-pocock-skills` choosing a **local Markdown file issue tracker** and docs location; keep `.superpowers/` out of git.
- Pipeline: **Orchestrator** = main session, following mattpocock spec → tickets → implementation flow (`to-spec`, `to-tickets`, `implement-spec`); **Implementer** subagents build tickets test-first (mattpocock `tdd` at pre-agreed seams); **Reviewer** subagents run the two-axis `code-review` (Standards + Spec, parallel) after integration. All pipeline agents run on `opencode-go/deepseek-v4.1-flash` (DeepSeek V4.1 Flash 1214).
- Superpowers skills remain available (brainstorming, writing-plans, verification-before-completion, etc.).

## Testing and verification

- `mathlang`: table-driven unit tests for lexing, parsing/precedence, implicit multiplication, each construct, error spans/messages, AST→LaTeX, AST→Sage; diagnostics cases (unclosed parens, missing dx, top-level equation).
- `sage`: integration tests against the real local Sage (available here) for integral/derivative/limit/solve/simplify/plot/assignment, plus a fake-worker test for protocol framing/queue/cancel/replay; skipped with clear message if Sage is missing (but must run here).
- `render`: valid LaTeX produces non-empty raster; invalid LaTeX degrades without panic; cache hits.
- `app` logic: session state updates, layout switch preserves state, history persistence round-trip, completion/help context selection (pure helpers where possible); optional `egui_kittest` smoke test.
- Manual verification (before claiming done): `cargo build`, `cargo test`, `cargo clippy`/`fmt` if configured; launch app against local Sage and walk the acceptance examples:
  - `int x^2 sin(x) dx` → preview and result typeset; compare with Sage output.
  - `int 1/(1+x^2) dx, x=-inf..inf` and `int 0..pi sin(x) dx` → `\pi`, `2`.
  - `d/dx (x^3 e^x)`, `lim x->0 sin(x)/x`, `sum 1/n^2, n=1..inf`.
  - `solve(x^2 - 5x + 6 = 0, x)`, `simplify/factor/expand`, `approx(pi, 10)`.
  - `a = 5` then `a^2` → 25; cancel a slow integral and verify `a` still works (replay).
  - `plot(sin(x), x=-5..5)` shows an image; `sage: factor(x^2 - 1)` works.
  - Switch layouts in Settings; quit and relaunch → layout and history persisted.
  - Type invalid input → friendly inline diagnostic; F1/help panel context changes with input; clickable example loads input; template inserts at cursor.
- Color schemes and plot theming: pure-table tests that every scheme is complete, distinct-named, and selection text clears WCAG contrast against the accent; math rendering uses the scheme's foreground color; `plot` lowering/worker saves a styled transparent PNG (curve color from scheme ramp, styled axes/ticks/grid) and the displayed result is composited onto the scheme's plot background; settings round-trip persists the scheme and old/invalid settings fall back to the dark default. Manual check: change scheme in Settings in both layouts, confirm preview/result math color, plot curve/axes/grid/background, and persistence after relaunch; previously rendered history plots stay legible.
- Packaging: `localcas --version`/`-V` works headless; `scripts/install.sh` tests (fake release via `file://` with isolated `HOME`/`XDG_DATA_HOME`/`PREFIX` and install/executable/content assertions; desktop file installed at `${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop` with `Type=Application`, `Terminal=false`, valid `Categories`, `Icon=localcas`, and `Exec` pointing at the absolute installed binary including for a `PREFIX` containing spaces; icon installed at `${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg`; `desktop-file-validate` passes when available, guarded for environments without it; checksum-mismatch/missing-asset/non-Linux/non-x86_64/missing-downloader failures leave no binary, desktop file, or icon installed; `gh`-auth and token paths covered or simulated; unauthenticated public default-URL path covered with a stub downloader); `scripts/test-pkgbuild.sh` (`bash -n`, `package()` harness asserting binary + `/usr/share/applications/localcas.desktop` + `/usr/share/icons/hicolor/scalable/apps/localcas.svg`, and a real `makepkg` build in a temp copy against a fake `file://` release tarball containing the desktop/icon assets); nightly workflow YAML validates, its packaging step includes the desktop/icon assets in the tarball and commands reproduce locally; app branding tests verify the embedded 256px PNG decodes to RGBA with transparency and that window icon/color image dimensions match (header logo/window icon loading falls back to no logo on decode failure); README documents the logo image and the public-release install paths aligned with the installer; after merge to `main`, the workflow run succeeds, the `nightly` pre-release carries both release assets with matching checksum, and a real `LOCALCAS_RELEASE_BASE_URL=file://...` `makepkg` build succeeds against the downloaded nightly tarball. Manual/local install verification: run the built release through the real install flow on the local machine (via a local `file://` release mirror and isolated `PREFIX`/`XDG_DATA_HOME`), confirm the installed desktop entry validates with `desktop-file-validate`, its `Exec` path exists and is executable, and its icon is present.

## What's left to the builder

- Exact crate versions/API usage for egui/eframe and RaTeX; how to feed RaTeX's rendered output into an egui texture efficiently.
- Final grammar details not pinned above (operator edge cases, number formats, identifier/constant table) with tests; exact token span UX.
- Bridge interpreter discovery details, process lifecycle/restart edge cases, replay semantics, and JSON field names; plot temp-file lifecycle.
- Config/history file locations and migration/versioning.
- Keyboard shortcut for layout switching; whether history sidebar is newest-first or oldest-first; dimmed preview behavior on incomplete input; visual polish.
- Curated color-scheme palettes (exact hex colors/themes and plot ramps), how plot background compositing is split between worker and app, and where plot styling is stored in history outcomes.
- Ticket breakdown and ordering for the implementation plan.
