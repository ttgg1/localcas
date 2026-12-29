# ADR 0001: Multiple local CAS backends

- Status: Accepted
- Date: 2026-12-27
- Scope: issue #77, multiple CAS backends (updated for Maxima in issue #95, Qalculate! in issue #96, PARI/GP in issue #97, GNU Octave in issue #98 via the manifest engine, manifest-driven generic backends in issue #104, Julia in issue #108 via the manifest engine, the Settings backend dropdown/discovery UI, and the interactive plot window with parameters in issue #78)

## Context

Localcas started as a friendly front end for one local SageMath installation.
Users may want a lighter local backend for common symbolic and numeric work
without installing SageMath. Adding a second backend must not weaken the
existing SageMath behavior, must keep the app offline, and must not pretend
that a partial backend supports features it cannot evaluate. A third backend
(Maxima), a fourth (Qalculate!), and a fifth (PARI/GP) follow the same contract
and honest-subset rules. A sixth backend (GNU Octave) proves the same honest
subset contract can be delivered entirely through the manifest engine and a
proxy script without a hardcoded `BackendId` variant or per-backend Rust
lowering module; a seventh backend (Julia) extends the same manifest+adapter
approach with exact-rational division, space-separated matrix literals,
combinatorics, and base-Julia-stdlib runtime constraints.

Issue #104 turns the TOML manifest from a metadata seam into the runtime
backend-definition engine while preserving every built-in backend's existing
behavior. Users can add a local backend by placing a schema v2 TOML manifest
(and optional adapter script) in the user manifest directory without Rust
changes, and built-in manifests remain canonical examples.

## Decision

### Backend contract and identity

`src/cas/mod.rs` defines the backend-neutral contract:

- `BackendId` is the stable identity (`Sage` with persisted id `sage`, `SymPy`
  with persisted id `sympy`, `Maxima` with persisted id `maxima`, and
  `Qalculate` with persisted id `qalculate`; display name `Qalculate!`, code
  label `Qalculate`, worker thread prefix `qalculate`, raw code label
  `raw Qalculate! code`; `PariGp` with persisted id `pari_gp`, display name
  `PARI/GP`, code label `PARI/GP`, worker thread prefix `pari_gp`, raw code
  label `raw PARI/GP code`; and `Custom(&'static str)` for manifest-defined
  ids, including the built-in GNU Octave manifest id `octave` with display name
  `GNU Octave`, code label `Octave`, error label `GNU Octave error`, raw code
  label `raw Octave code`, thread prefix `octave`, and override key
  `octave_path`; and the built-in Julia manifest id `julia` with display name
  `Julia`, code label `Julia`, error label `Julia error`, raw code label
  `raw Julia code`, thread prefix `julia`, raw prefix `julia:`, and override
  key `julia_path`). `Sage` is the default.
- `BackendDescriptor` pairs an id with its display name and capability table.
- `BackendCapabilities` is the declarative source of truth for feature support
  and cancellation strategy.
- `CasBackend` is the runtime trait: submit, cancel, refresh constants,
  shutdown, event receiver, and submitted-count access. `BackendHandle` owns a
  boxed backend and forwards this contract.
- `BackendRequest`, `BackendEvent`, and `BackendStatus` are defined in
  `src/cas/mod.rs`. `EvalKind` and the JSON-lines protocol (`Request`,
  `Response`, `ConstantEntry`, and `ErrorInfo`) in `src/cas/protocol.rs` are
  backend neutral. The Sage re-exports in `src/sage/protocol.rs` preserve
  existing Sage wire behavior.

The built-in backends are:

- **SageMath** (default): full localcas feature set through the existing Sage
  worker process.
- **SymPy**: second local worker implementing common symbolic and numeric
  calculus, solve, matrices, vectors, complex numbers, combinatorics, physical
  constants, session assignments, and replay. It is an honest subset:
  ODE/PDE solving, probability distributions, statistics, integral transforms,
  units and conversions, plots, raw backend code, and advanced Sage-only
  helpers are disabled.
- **Maxima**: third local worker implementing symbolic and numeric evaluation,
  exact rationals, calculus, matrices, solve, complex numbers, combinatorics,
  session assignments, and replay through a Python 3 proxy over a persistent
  local Maxima process. It is an honest subset: ODE/PDE solving, vectors,
  probability distributions, statistics, integral transforms, units and
  conversions, physical constants, plots, raw backend code, and advanced
  Sage-only helpers are disabled.
- **Qalculate!**: fourth local backend implementing a verified calculator-focused
  subset through a Python 3 proxy over one-shot `qalc` invocations. It supports
  symbolic and numeric evaluation, exact rationals, calculus (`diff`/`d/dx`,
  indefinite and definite `integrate`/`int`, `sum`, `product`), single-equation
  solve (explicit or inferred variable, plus single-unknown top-level `==`
  auto-solve), complex numbers and phasors, combinatorics, units and
  conversions (including affine `degC`/`degF` temperatures, gauss, and
  `to base`), a curated built-in physical-constants catalog, session
  assignments, and replay. It is an honest subset: matrices, vectors, plots,
  raw backend code, ODE/PDE solving, probability distributions, statistics,
  integral transforms, statistical mechanics, `steps(...)`, `nsolve`, advanced
  helpers, unknown functions, `approx`, `factor`, `limit`, `taylor`, `nint`,
  `find_root`, symbolic constant declarations (`name = const`), and solve
  systems are rejected with positioned Qalculate! diagnostics naming SageMath
  in Settings before dispatch. Free and bound symbolic variables are limited to
  `x`, `y`, `z`, `n`; other names must be assigned first, and assignments share
  a global namespace.
- **PARI/GP**: fifth local backend implementing an exact-arithmetic and
  algebraic subset through a stdlib Python 3 proxy over one persistent
  `gp -f -q` child process. It supports symbolic polynomial/rational
  evaluation, numeric evaluation, exact rationals, factor and number theory,
  matrices (`det`, `transpose`, `inverse`, `rank`, `trace`, `charpoly`,
  `eigenvalues`; `rref` and `eigenvectors` are rejected as not implemented),
  complex numbers and numeric phasors, combinatorics, basic constants
  `pi`/`π` (GP `Pi`), `e` (GP `exp(1)`), `i`/`I` (`I`), and
  `inf`/`oo`/`infinity` (`oo`), session assignments, and replay. Symbolic
  transcendental calls (`sin(x)`, `exp(x)`, `log(x)`, `sqrt(x)`, and related
  functions with symbolic arguments) are rejected in lowering because GP
  returns truncated power series (`O(x^17)`) instead of symbolic expressions;
  numeric or constant arguments remain supported. It is an honest subset:
  calculus (`int`/`diff`/`limit`/`sum`/`prod`/`taylor`/`nint`/`find_root` and
  `approx`), solving equations (`solve`/`nsolve`/top-level `==` auto-solve),
  ODE solving, PDE solving, vectors and vector calculus, probability
  distributions, statistics, integral transforms, units and conversions,
  physical constants catalog, plots, raw backend code, advanced Sage-only
  helpers, symbolic constant declarations (`name = const`), and named Sage
  constants (`golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`,
  `glaisher`, `twinprime`, `mertens`) are disabled or rejected with positioned
  PARI/GP diagnostics naming SageMath in Settings before dispatch. Free
  identifiers must be ASCII GP identifiers that do not collide with GP
  keywords, functions, or worker helpers; assignments use `=` and GP equality
  metadata uses `==`. Output is normalized before display: factor matrices
  render as products, `Mat(...)` wrappers are stripped, column-vector `~` marks
  and tiny `0.E-...*I` terms are removed, series `O(...)` terms are stripped,
  `Mod(...)` displays as `a mod m`, 38-digit reals are shortened, and errors
  are structured `PARI/GP error (...)` or `PARI/GP syntax error: ...`
  messages without raw `***` stderr or GP syntax leaks.
- **GNU Octave**: sixth local backend declared by the built-in schema v2
  manifest `src/cas/manifests/octave.toml` (`octave`, loaded as
  `BackendId::Custom("octave")`, with no new `BackendId` enum variant,
  hardcoded Settings/status/UI branches, or per-backend Rust lowering module).
  It uses generic `lowering = "manifest"` and an embedded stdlib Python 3 proxy
  worker, `src/cas/worker/octave_worker.py`, over a persistent `octave-cli`
  process (`--quiet`, `--no-init-all`, `--no-history`, `--no-line-editing`)
  and never shells out to SymPy. It supports numeric evaluation, matrices,
  column vectors (`[1, 2, 3]` lowers to `transpose([1, 2, 3])`, with
  `dot(u, v)`, `cross`, and `norm` because Octave's `u * v` differs in
  semantics), complex numbers and phasors (`i`/`I` lower to `1i`, with
  `conj`, `real`, `imag`, `arg`, `polar`, `rect`), session assignments, and
  replay after cancel/restart (`kill_and_replay`). It is an honest subset:
  symbolic evaluation, exact rationals, calculus, solving equations, ODE/PDE
  solving, combinatorics, probability distributions, statistics, integral
  transforms, units and conversions, physical constants catalog, plots, raw
  backend code, and advanced Sage-only helpers are disabled and rejected before
  worker dispatch with positioned GNU Octave diagnostics naming SageMath in
  Settings (examples: `unsupported by GNU Octave backend: calculus; select
  SageMath in Settings for calculus.` and `unsupported by GNU Octave backend:
  plots; select SageMath in Settings for plots.`). Unmapped functions
  (`eigenvectors`, `charpoly`, `approx`, `simplify`, `factor`, `expand`, and
  unknown names) fail in lowering as `function ... is not mapped`; binary
  `log`/`ln` are rejected because Octave `log` is unary. Matrix and vector
  result cards keep `det`/`inverse`/`eigenvalues`/`transpose` next
  steps while scalar next steps and **Convert to…** are hidden. Only basic
  constants `pi`, `e` (`exp(1)`), `i`/`I` (`1i`), and `inf`/`oo`/`infinity`
  (`Inf`) are mapped; named Sage constants are not mapped. `[catalog] kind =
  "none"` returns an unavailable constants response with the message `Physical
  constants are unavailable in the GNU Octave backend; select SageMath in
  Settings for physical constants.` and shows no stale Sage, SciPy, or
  Qalculate! rows. Output is normalized to friendly text/LaTeX without Octave
  syntax leaks, and errors are structured `GNU Octave error: ...` messages
  while the worker survives.
- **Julia**: seventh local backend declared by the built-in schema v2 manifest
  `src/cas/manifests/julia.toml` (`julia`, loaded as
  `BackendId::Custom("julia")`, with no new `BackendId` enum variant,
  hardcoded Settings/status/UI branches, or per-backend Rust lowering module).
  It uses generic `lowering = "manifest"` with
  `exact_divide_operator = "//"` for statically exact integer/rational
  division and an embedded stdlib Python 3 proxy worker,
  `src/cas/worker/julia_worker.py`, over a persistent base-stdlib `julia`
  process (`--startup-file=no`, `--history-file=no`, `--quiet`, `--color=no`;
  `LinearAlgebra` and `Base64` only, no package installs, no SymPy/Sage
  shelling, no network access). It supports numeric evaluation, exact
  rationals, matrices (space-separated cell literals such as `[1 2; 3 4]`,
  `det`, `transpose`, `inverse`/`inv`, `rank`, `trace`/`tr`,
  `eigenvalues`/`eigvals`), vectors (`[1, 2, 3]`, `dot`, `cross`, `norm`),
  complex numbers and phasors (`i`/`I` lower to `im`, with `conj`, `real`,
  `imag`, `angle`, `polar`, `rect`), combinatorics (`factorial(5)`/`5!` to
  `factorial(big(5))`, `binom`/`choose` to `binomial(big(n), k)`; `gamma` is
  unmapped), session assignments, and replay after cancel/restart
  (`kill_and_replay`). It is an honest subset: symbolic evaluation, calculus,
  solving equations, ODE/PDE solving, distributions, statistics, integral
  transforms, units and conversions, physical constants catalog, plots, raw
  backend code, and advanced Sage-only helpers are disabled and rejected
  before worker dispatch with positioned Julia diagnostics naming SageMath
  in Settings (examples: `unsupported by Julia backend: calculus; select
  SageMath in Settings for calculus.` and `unsupported by Julia backend:
  plots; select SageMath in Settings for plots.`). Unmapped functions
  (`gamma`, `erf`, `rref`, `eigenvectors`, `charpoly`, `approx`, `simplify`,
  `factor`, `expand`, vector calculus commands, and unknown names) fail in
  lowering as `function ... is not mapped`; binary `log`/`ln` are rejected
  and only unary `log(x)` is mapped. Matrix and vector result cards keep
  `det`/`inverse`/`eigenvalues`/`transpose` next steps while scalar next
  steps and **Convert to…** are hidden. Only basic constants `pi`, `e`
  (`exp(1)`), `i`/`I` (`im`), and `inf`/`oo`/`infinity` (`Inf`) are mapped;
  named Sage constants are not mapped. `[catalog] kind = "none"` returns an
  unavailable constants response with the message `Physical constants are
  unavailable in the Julia backend; select SageMath in Settings for physical
  constants.` and shows no stale Sage, SciPy, or Qalculate! rows. Output is
  normalized to friendly text/LaTeX without Julia wrappers/stacktraces or
  syntax leaks (`pi` text `3.141592653589793` with `\pi` LaTeX, rationals
  `a/b` / `\frac{a}{b}`, matrices `[1, 2; 3, 4]` / pmatrix, vectors
  `[1, 2, 3]` / column pmatrix), and errors are structured `Julia error: ...`
  messages while the worker survives.

### Capability metadata and gating

`BackendCapabilities::sage()`, `BackendCapabilities::sympy()`,
`BackendCapabilities::maxima()`, `BackendCapabilities::qalculate()`, and
`BackendCapabilities::pari_gp()` define
the feature booleans and cancellation strategy for the five core built-ins;
the built-in GNU Octave manifest declares its capability booleans (numeric
evaluation, matrices, vectors, complex numbers, session assignments, replay;
no symbolic/calculus/solve/ODE/PDE/units/constants/plots/raw/advanced), and the
built-in Julia manifest declares its capability booleans (numeric evaluation,
exact rationals, matrices, vectors, complex numbers, combinatorics, session
assignments, replay; no symbolic/calculus/solve/ODE/PDE/distributions/
statistics/transforms/units/constants/plots/raw/advanced), which the registry
converts into `BackendCapabilities`. `BackendFeature::ALL` and
`BackendFeature::label()` provide stable ordering and user-facing feature names.
All seven built-in backends use `CancellationStrategy::KillAndReplay`.

`src/cas/features.rs` classifies parsed friendly input into required feature
families and computes missing features against a capability table.
Backend-specific helpers receive a backend-aware classification where needed:
for example `nsolve` is `AdvancedHelpers` on Maxima and Qalculate! while
neutral/Sage/SymPy classification keeps `Solve` + `NumericEvaluation`. Lowering
checks disable unsupported families before any worker call:

- `SageLowering` keeps the existing friendly-to-Sage compilation path.
- `SymPyLowering` (`src/cas/lowering.rs`) shares parsing and LaTeX preview,
  then lowers through `src/mathlang/sympy.rs` to explicit SymPy constructor and
  helper calls. Unsupported constructs return positioned diagnostics of the
  form `unsupported by SymPy backend: <feature>; select SageMath in Settings
  for <feature>.`
- `MaximaLowering` shares parsing and LaTeX preview, then lowers through
  `src/mathlang/maxima.rs` to explicit Maxima expressions and helpers. Maxima
  binding constructs localize their variables with `block([var], ...)` so
  session assignments do not leak into bound variables. Unsupported constructs
  return positioned diagnostics of the form `unsupported by Maxima backend:
  <feature>; select SageMath in Settings for <feature>.`
- `QalculateLowering` shares parsing and LaTeX preview, then lowers through
  `src/mathlang/qalculate.rs` to explicit Qalculate! expressions, canonical unit
  names (`degC` -> `celsius`, `degF` -> `fahrenheit`, unit `G` -> `gauss`),
  curated constant names (for example `golden_ratio` -> `golden`, `#c`-style
  physical aliases), and capability/form diagnostics of the form `unsupported
  by Qalculate! backend: <feature>; select SageMath in Settings for <feature>.`
  Unit dimension compatibility is checked in pure lowering so mismatches such
  as `5 m to s` and `5 m + 2 s` fail before the worker. Bound variables must be
  `x`/`y`/`z`/`n`; symbolic constant declarations and systems are rejected.
- `PariGpLowering` shares parsing and LaTeX preview, then lowers through
  `src/mathlang/pari_gp.rs` to explicit GP expressions (`factor`, `matdet`,
  `mattranspose`, `^-1`, `matrank`, `trace`, `charpoly`,
  `polroots(charpoly(...))`, `binomial`, postfix `!`, factorial-product
  formulas, complex helpers, and number-theory/polynomial calls). Unsupported
  constructs and symbolic transcendentals return positioned diagnostics of the
  form `unsupported by PARI/GP backend: <feature>; select SageMath in Settings
  for <feature>.` or a symbolic-transcendental diagnostic naming `PARI/GP` and
  SageMath in Settings before worker dispatch. GP equality metadata uses `==`
  while assignment uses `=`. The classification helper treats verified
  number-theory/polynomial calls as exact arithmetic and classifies `nsolve`
  on PARI/GP with Maxima/Qalculate! as advanced helpers (while lowering rejects
  it as solving equations).
- GNU Octave uses the generic `ManifestLowering` engine (`lowering =
  "manifest"`) driven by `src/cas/manifests/octave.toml`. The capability
  extension allows expression/assignment when `SymbolicEvaluation` OR
  `NumericEvaluation` is supported and integer/division literals when
  `ExactRationals` OR `NumericEvaluation` is supported, while constant
  declarations still require `SymbolicEvaluation`; existing builtin adapters
  and tests remain unchanged. Templates lower constants (`pi` -> `pi`, `e` ->
  `exp(1)`, `i`/`I` -> `1i`, `inf`/`oo`/`infinity` -> `Inf`), operators,
  vectors (`transpose([...])`), matrices (`[row; row]`), complex helpers,
  `polar`/`rect` with parentheses, and `det`/`transpose`/`inv`/`rank`/`trace`/
  `rref`/`eig`/`dot`/`cross`/`norm`; capability checks reject unsupported
  families before emission with positioned GNU Octave diagnostics naming
  SageMath in Settings; unmapped functions fail in lowering with
  `unsupported by GNU Octave backend: function ... is not mapped in the
  backend manifest`, while wrong-arity calls produce
  `backend manifest error for GNU Octave` diagnostics. The generic engine
  emits no Octave syntax leaks, and the proxy owns result normalization.
- Julia uses the generic `ManifestLowering` engine (`lowering = "manifest"`)
  driven by `src/cas/manifests/julia.toml`. Expression/assignment and
  integer/rational division work with `NumericEvaluation`/`ExactRationals`;
  `exact_divide_operator = "//"` is used only when both operands are
  statically exact (literal integers/rationals and arithmetic over them),
  while decimals, calls, and identifiers keep floating `/`. Templates lower
  constants (`pi` -> `pi`, `e` -> `exp(1)`, `i`/`I` -> `im`, `inf`/`oo`/
  `infinity` -> `Inf`), operators, vectors (`[args]`), space-separated
  matrices (`[1 2; 3 4]`), complex helpers, `polar`/`rect` with parentheses,
  `det`/`transpose`/`inv`/`rank`/`tr`/`eigvals`/`dot`/`cross`/`norm`, and
  arbitrary-precision combinatorics (`factorial(big(...))`,
  `binomial(big(...), ...)`); unsupported families are rejected with
  positioned Julia diagnostics naming SageMath in Settings, unmapped
  functions fail with `unsupported by Julia backend: function ... is not
  mapped in the backend manifest`, and wrong-arity calls produce `backend
  manifest error for Julia` diagnostics. The generic engine emits no Julia
  syntax leaks, and the proxy owns result normalization.

The UI derives capability behavior from the active capability table instead
of maintaining a separate hardcoded backend list: Settings shows a capability
summary, the compact Help panel names the active backend in its concise
`Category · Backend` meta line and places the full readable support note and
capability limits inside its one native **Details** disclosure collapsed by default (no
duplicate capability paragraph outside **Details**), unit picker and
Convert-to surfaces show capability notes, next-step actions are filtered,
quick fixes that need unavailable features are filtered, and result-card copy
labels follow the entry's producing backend (`Copy Sage`, `Copy SymPy`,
`Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, `Copy Julia`,
or `Copy <custom code_label>` with raw custom id fallback when unavailable). Maxima's physical-constants capability is
`false`; constants catalogs and pickers stay empty with a friendly Maxima
unavailable note instead of leaking static Sage rows. Qalculate!'s physical
constants use its built-in `Qalculate!` catalog (5 mathematical plus 19
physical constants from the same lowering metadata table; source
`Qalculate!`, provenance `Qalculate! built-in catalog`) with no stale Sage or
SciPy rows; the worker's constants response is `ok:true, available:false`,
empty entries, and kind `StaticCatalog`, while `BrowserState` installs the
built-in catalog as Ready. PARI/GP's physical-constants capability is `false`;
constants catalogs and pickers stay empty with the friendly
`Physical constants are unavailable in the PARI/GP backend; select SageMath in
Settings for physical constants.` note and no stale Sage, SciPy, or Qalculate!
rows. The Help panel's expanded **Details** shows PARI/GP's unavailable feature
families and points to SageMath in Settings. GNU Octave's manifest capability
table drives the same capability summary, Help **Details** capability limits,
capability gating, picker notes,
next-step filtering, and copy labels (`Copy Octave`); its unavailable features
list covers symbolic evaluation, exact rationals, calculus, solving equations,
ODE/PDE solving, combinatorics, probability distributions, statistics, integral
transforms, units and conversions, physical constants catalog, plots, raw
backend code, and advanced Sage-only helpers, while its supported families
(numeric evaluation, matrices, vectors, complex numbers, session assignments,
replay) remain available. Julia's manifest capability table drives the same
capability summary, Help **Details** capability limits, capability gating,
picker notes, next-step filtering, and copy labels (`Copy Julia`); its unavailable features
list covers symbolic evaluation, calculus, solving equations, ODE/PDE solving,
probability distributions, statistics, integral transforms, units and
conversions, physical constants catalog, plots, raw backend code, and advanced
Sage-only helpers, while its supported families (numeric evaluation, exact
rationals, matrices, vectors, complex numbers, combinatorics, session
assignments, replay) remain available.

### Interactive plot window and parameters (issue #78)

Issue #78 adds a separate interactive plot window for completed SageMath plot
results while preserving the existing raster plot result path. The dependency
`egui_plot = "0.39"` (MIT/Apache-2.0, compatible with egui/eframe 0.38) is
declared in `Cargo.toml` with `Cargo.lock` committed; it was fetched once to
update the lockfile, and builds/tests run offline once the Cargo cache is
populated. No other dependency is added and runtime remains offline.

- **Structured data and protocol**: `src/plot/model.rs` defines pure
  `PlotPoint`/`PlotSeries`/`PlotData` (plot variable, optional x range, series
  labels/expressions/finite points) with serde, normalization, and caps of
  `MAX_PLOT_SERIES = 16` and `MAX_PLOT_POINTS_PER_SERIES = 20_000`; non-finite
  points are filtered and points sorted by x. `Outcome::Plot` remains the
  PNG/background snapshot with its existing `Eq`/serde, history export, and
  `Copy Sage` behavior; structured data lives in a separate cache file, not in
  history outcomes. The JSON-lines protocol adds optional backwards-compatible
  request `plot_params` (`BTreeMap<String, f64>`, skipped when absent) and
  response `plot_data` wire fields; old/custom workers may omit both. Sage
  lowering supports vector plot literals
  `plot([f(x), g(x)], x=-5..5)` (labels preserved per expression) and the Sage
  worker extracts bounded series from graphics `xdata`/`ydata`, applies
  parameter overrides in an isolated plotting scope that never leaks into
  session assignments or replay (`a = 5; plot(a*x)` keeps `a = 5`,
  `plot(b*x)` override creates no session `b`), rejects/sanitizes invalid
  non-finite data and invalid `plot_params`, and still writes the legacy PNG.
  Among built-in backends, only the SageMath worker emits structured plot
  data; built-in non-Sage backends keep `plots = false` and reject plot input
  before dispatch, while custom JSON-lines workers with `plots = true` may
  optionally emit `plot_data`; custom workers that omit `plot_data` and raw
  `sage:` plots fall back to legacy PNG-only result cards.
- **Structured cache**: `src/plot/state.rs` stores per-entry structured data
  atomically at `config_dir()/plot_data/<entry_id>.json` (standard
  `$XDG_CONFIG_HOME/localcas/plot_data/<entry_id>.json`) with schema version
  `1` and a 32 MiB cap; only plot data is cached, never window parameters or
  view state. Missing, corrupt, wrong-version, or oversized cache files are
  ignored. On disk load (after restart or when that entry's data is not
  already loaded in memory), a cache miss or corruption disables the
  interactive open action with a readable tooltip and degrades that entry to
  the legacy PNG result card; data already loaded in memory stays available
  and a successful resample rewrites the cache. Deleting the cache file
  intentionally restores PNG-only behavior after restart or for an entry not
  already loaded in memory.
- **Window architecture**: `src/plot/state.rs` owns pure `PlotWindows` keyed by
  history `EntryId` with independent per-window spec, parameter drafts/values,
  series visibility, last valid data, error/pending state, view controls, and
  generation/debounce state. `src/app/plot_window.rs` renders each open window
  with `Context::show_viewport_immediate` and a unique stable viewport id per
  entry, title `Plot — <input>`, native OS window on desktop backends, and
  embedded egui window fallback in headless contexts. Reopening an open entry
  raises/focuses it; multiple plots stay independent; closing a window leaves
  history/selection/editor untouched, ignores late responses, and cleans
  pending route state (a late worker completion after close may still leave
  its temporary resample PNG behind). Active scheme styling is re-applied to
  every viewport and applies live (curve colors from the scheme curve ramp
  with deterministic high-contrast fallback, window/plot/card surfaces,
  controls, validation/status colors, background, grid, axes, labels, text,
  hover readout); stored history PNGs and exports keep their original styling.
  Windows wrap grouped controls in narrow sizes and work in Rail/Desk and all
  12 schemes. The independent plot variable is displayed read-only; numeric
  default/explicit range bounds have lower/upper bound fields with
  finite/ordered inline validation, non-color-only errors, and **Reset
  range**; symbolic bounds stay read-only with a note. Valid bound edits
  rewrite the explicit plot input via the existing spec (no extra protocol
  field) and share the debounce/resample path. Selectable cards and labels
  follow the active app theme live.
- **Result-card gating**: successful plot result cards in Rail and Desk show
  **Open interactive plot** beside **Copy Sage** only when the entry is a
  completed friendly plot with structured data or valid cached data. Pending,
  cancelled, error, raw `sage:` plot, legacy/custom raster-only, and
  missing/corrupt cache entries on disk load after restart or when that entry's
  data is not already loaded in memory never open an empty interactive window
  (loaded data stays in memory and a successful resample rewrites the cache);
  unavailable actions are disabled with a tooltip reason and the legacy PNG
  card remains. Opening/raising windows and all copy actions never submit a
  bridge request or mutate history, selection, or editor input. Result-card
  plot pictures in Rail and Desk also have a bottom-right drag-resize handle
  with aspect-locked clamped sizing, focused arrow-key resizing, and a
  session-local **Reset plot size** action; resizing never mutates history,
  selection, exports, stored PNGs, or worker state, and the separate
  interactive window keeps native OS window resizing.
- **Parameters**: `src/plot/spec.rs` discovers sorted unique free symbolic
  parameters from the plot expression and bounds as free variables minus the
  plot variable, reserved math constants (`pi`, `e`, `i`/`I`,
  `inf`/`oo`/`infinity`), known functions/commands, and current session
  variable names (session variables up to the entry are excluded); raw
  `sage:` plots have no discovery. Each `PlotParameter` defaults to `1.0`,
  has compact slider bounds `-5.0..=5.0` with step `0.1`, and expands the
  slider bounds outward for out-of-range finite values. Numeric text accepts
  any finite locale-independent decimal/scientific number; blank, invalid,
  `NaN`, or infinite text shows inline validation and preserves the last valid
  parameter value and curve. Per-parameter reset and reset-all restore
  defaults. Plot range lower/upper numeric text fields validate finite ordered
  bounds while preserving the last valid curve; **Reset range** restores the
  original bounds and symbolic bounds are displayed read-only. Shared
  parameter names apply across multi-series; per-series
  visibility toggles change display only without resampling. Formatting is
  locale-independent and sorted (`a = 2, b = 1`).
- **Resampling scheduler**: valid edits are window-local display state,
  debounce `180 ms` (`RESAMPLE_DEBOUNCE_MS`), coalesce to one latest request
  after any in-flight request, and bump a generation/token per edit. Stale or
  older responses and responses for closed windows are discarded. Routine
  edits never use worker kill/replay cancellation and never add history
  entries. `src/app/plot_integration.rs` submits latest resamples through a
  synthetic request id with optional `plot_params` and a temporary PNG path,
  never touching history/selection/scroll/editor; the window shows `Pending —
  updating plot…`. Backend error, cancellation, or missing usable data keeps
  the window and parameters open, shows `Plot error: <message>`, clears/hides
  the failed curve geometry (no misleading stale curve), and offers **Retry**
  and **Reset** (Reset reschedules only when it changes a parameter value).
  Successful resamples update the window data and structured cache only;
  original PNG/export state stays intact. Backend switching cancels pending
  resamples, cleans current temp files, and hides the pending window's stale
  curve geometry with `Plot error: plot evaluation cancelled` while preserving
  parameters; a resample whose worker finishes after window close is ignored
  but may still leave its temporary PNG behind. Animation, play/pause, parameter sweep playback, and save/restore of parameter sets or presets are optional non-goals and are not implemented.
- **Navigation and accessibility**: primary-button drag and plain
  wheel/trackpad scroll pan; Ctrl/Cmd+wheel or pinch zooms; secondary-button
  drag box-zooms; double-click and **Reset view** reset to data bounds and
  re-enable auto-fit; **Auto-fit**, **Equal aspect**, and **Grid** toggle
  behavior with explicit `On`/`Off` text (not color-only). Axes label the plot
  variable and `y`; hover reads out coordinates and the nearest visible series
  point. Controls are native focusable widget/buttons with accessible names
  and tooltips; sliders step `0.1` with arrow keys, numeric text inputs are
  focusable, series checkboxes toggle with Space and expose checked state, and
  buttons support Focus/Click actions.
- **Clipboard copy and fallback**: the header shows a read-only summary of the
  current expression with sorted substitutions (`a = 2, b = 1`). **Copy
  summary** copies that text; **Copy CSV** copies visible finite sampled
  series with `series,x,y` header and CSV-escaped labels (hidden series
  omitted, disabled during error/no data); **Copy PNG fallback** copies the
  legacy PNG file path when available. The `Legacy PNG fallback` line shows
  the PNG path or unavailable reason. All copy actions are clipboard-only and
  never evaluate, submit, or mutate window/history/selection/editor state.
- **Tests**: fast default tests (`src/plot/tests.rs`,
  `src/plot/state_tests.rs`, `src/app/plot_window_tests.rs`,
  `src/app/plot_integration_tests.rs`) cover pure model/spec/state/cache and
  headless UI/resampling/gating without launching real CAS; gated
  `sage-tests` `worker_protocol` tests cover real Sage structured plot data,
  multi-series, parameter overrides, session isolation, and legacy PNG. Docs
  and drift/needle tests in `src/help/tests.rs`, `src/help/guide_tests.rs`,
  and `src/app/help_panel_tests.rs` keep README, guides, Help, ADR, AGENTS,
  and Tour copy in sync.

### Worker runtime and lifecycle

`src/cas/worker.rs` is the shared process runtime for JSON-lines workers:
interpreter discovery and probing, spawning, bounded startup handshake,
request queueing, cancellation, kill/restart, strict root-namespace replay of
recorded assignments and raw state, event delivery, and shutdown.

`src/sage/supervisor.rs` and `src/sage/interpreter.rs` adapt the Sage worker
onto this runtime; `src/cas/sympy.rs` and `src/cas/worker/sympy_worker.py`
adapt the SymPy backend; `src/cas/maxima.rs` and
`src/cas/worker/maxima_worker.py` adapt the Maxima backend; `src/cas/qalculate.rs`
and `src/cas/worker/qalculate_worker.py` adapt the Qalculate! backend;
`src/cas/pari_gp.rs` and `src/cas/worker/pari_gp_worker.py` adapt the PARI/GP
backend; and the generic manifest runtime launch path spawns the GNU Octave
manifest's embedded `src/cas/worker/octave_worker.py` proxy and the Julia
manifest's embedded `src/cas/worker/julia_worker.py` proxy.

- Interpreter discovery probes the optional Settings override first, then the
  backend's ordered candidates. Sage probes
  `import sage.all; from sage.repl.preparse import preparse` against
  `sage -python`, `python3`, `python`, and `/usr/bin/python`. SymPy probes
  `import sympy` against `python3`, `python`, and `/usr/bin/python`. Maxima
  first validates a separate Maxima executable (`Maxima executable` override or
  `LOCALCAS_MAXIMA_PATH`, else `maxima` and `/usr/bin/maxima`) with
  `maxima --version`, then probes `python3`, `python`, and `/usr/bin/python`
  for a Python 3 proxy. Python/executable env variables pass the validated
  Maxima path and version to the proxy. Qalculate! first validates a separate
  `qalc` executable (`Qalculate! executable` override or `LOCALCAS_QALC_PATH`,
  else `qalc` and `/usr/bin/qalc`) with `qalc --version`, then probes
  `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy.
  `LOCALCAS_QALC_PATH` and `LOCALCAS_QALC_VERSION` pass the validated
  executable and `Qalculate! <version>` label to the proxy. PARI/GP first
  validates a separate `gp` executable (`PARI/GP executable` override or
  `LOCALCAS_GP_PATH`, else `gp` and `/usr/bin/gp`) with `gp --version`
  (combining stdout and stderr because GP prints its version banner on
  stderr), parses `GP/PARI CALCULATOR Version <version>` into `PARI/GP
  <version>`, then probes `python3`, `python`, and `/usr/bin/python` for a
  Python 3 proxy. `LOCALCAS_GP_PATH` and `LOCALCAS_GP_VERSION` pass the
  validated executable and `PARI/GP <version>` label to the proxy;
  `LOCALCAS_GP_TIMEOUT_MS` overrides the per-evaluation timeout (default
  `5000` ms). GNU Octave validates **GNU Octave executable** (`octave_path`
  override or `LOCALCAS_OCTAVE_PATH`, else `octave-cli` and
  `/usr/bin/octave-cli`) with `octave-cli --version` and the `GNU Octave`
  marker, reporting `GNU Octave <version>` (for example `GNU Octave 11.3.0`),
  then probes `python3`, `python`, and `/usr/bin/python` for the stdlib Python
  3 proxy; `LOCALCAS_OCTAVE_PATH` and `LOCALCAS_OCTAVE_VERSION` pass the
  validated executable/version to the proxy and `LOCALCAS_OCTAVE_TIMEOUT_MS`
  overrides the per-evaluation timeout (default `5000` ms). Julia validates
  **Julia executable** (`julia_path` override or `LOCALCAS_JULIA_PATH`, else
  `julia` and `/usr/bin/julia`) with `julia --version` and the lowercase
  `julia` stdout marker, reporting `Julia <version>` (for example
  `Julia 1.12.3`), then probes `python3`, `python`, and `/usr/bin/python` for
  the stdlib Python 3 proxy; `LOCALCAS_JULIA_PATH` and
  `LOCALCAS_JULIA_VERSION` pass the validated executable/version to the
  proxy and `LOCALCAS_JULIA_TIMEOUT_MS` overrides the per-evaluation timeout
  (default `5000` ms). Executable validation is declared in manifest
  `[discovery.target]` metadata; missing or invalid discovery reports
  `failed to find a GNU Octave interpreter` / `GNU Octave not found — check
  Settings` and `failed to find a Julia interpreter` / `Julia not found —
  check Settings`.
- Startup reports `Starting`, then `Ready` with a version or `Error` with
  details. The header status pill shows `Starting…`, `Restarting…`,
  `● SageMath <version>` / `● SymPy <version>` / `● Maxima <version>` /
  `● Qalculate! <version>` / `● PARI/GP <version>` / `● GNU Octave <version>` /
  `● Julia <version>` (for example `● PARI/GP 2.19.1`, `● GNU Octave 11.3.0`,
  or `● Julia 1.12.3`), `<backend> not found — check Settings` for
  discovery/missing-interpreter failures (including `failed to find a PARI/GP
  interpreter`, `failed to find a GNU Octave interpreter`, and `failed to find
  a Julia interpreter`; PARI/GP, GNU Octave, and Julia spawn failures surface
  as `PARI/GP error — check Settings`, `GNU Octave error — check Settings`,
  and `Julia error — check Settings`), or
  `<backend> error — check Settings` for other errors. Error status pills are
  focusable/clickable `Role::Button` controls with the visible focus stroke
  that open Settings by click, Enter, or Space, with full details in the
  tooltip, accessibility description, and Settings dialog; non-error pills
  remain non-actionable `Role::Status` text. Header settings errors,
  `Manifest errors (N)` plus per-file error details, and replay warnings wrap
  in a notice area below the top header row (narrow windows wrap header
  actions so buttons stay in-window). Replay warnings show visible
  `⚠ Warning:` severity, `Session state partially restored`, wrapped warning
  detail, and a focusable `Dismiss` button (tooltip `Dismiss replay warning`)
  that clears the warning; backend switching still clears stale replay
  warnings.
- Cancellation kills the worker and restarts it, replaying recorded
  assignments and successful raw state in order in a strict namespace. Replay
  failures are reported as warnings and dropped.
- Worker errors survive the worker and do not corrupt protocol frames.
- The SymPy worker evaluates only explicit, allow-listed SymPy expressions
  through a safe AST walker; it does not use Python `eval`/`exec`, imports,
  or attribute access from user input.
- The Maxima worker is a stdlib-only Python proxy that owns one persistent
  `maxima --very-quiet --disable-readline` child process, frames requests with
  unique markers, uses `errcatch` to keep Maxima alive across evaluation
  errors, returns structured `MaximaError` failures, and rejects plot/raw
  requests with structured `UnsupportedCapability` errors. Its constants
  response is `ok:true, available:false` with empty entries and the friendly
  Maxima unavailable message. It normalizes bigfloat and matrix LaTeX output.
  Maxima cancellation is kill-and-replay; the proxy accepts strict replay
  assignments only from the supervisor's successful-assignment log.
- The Qalculate! worker is a stdlib-only Python 3 proxy that does not use
  `qalc`'s interactive mode. Each evaluation runs one-shot `qalc` invocations
  with deterministic flags (`-t`, `fractions exact`, `autoconversion none`,
  `save definitions no`, `save mode no`, Unicode/color/spacing off, and a
  timeout) inside isolated temporary `HOME`/`XDG_CONFIG_HOME`/`XDG_DATA_HOME`/
  `XDG_STATE_HOME`/`XDG_CACHE_HOME` directories with `LC_ALL=C`. Ordered silent
  assignment preludes (`name := value`) are written to a temporary file and
  loaded with `-f`. A token guard allows only lowered function, constant, unit,
  assigned-name, numeric, and `x`/`y`/`z`/`n` tokens, returning structured
  `QalculateError` for unknown identifiers before `qalc` can reinterpret them
  as units. The proxy survives errors, is killed and reaped on timeout or
  cancellation, and reapplies recorded assignments on replay; `Pong` keeps the
  wire field `sage_version` reporting `Qalculate! <version>`. It returns
  `UnsupportedCapability` for raw, plot, and non-expression/assignment requests
  and a `StaticCatalog` constants response with `ok:true, available:false` and
  empty entries.
- The PARI/GP worker is a stdlib-only Python 3 proxy that owns one persistent
  `gp -f -q` child process in an isolated temporary `HOME` with `LC_ALL=C`.
  Each evaluation uses unique marker lines and wraps the GP expression in
  `iferr`/`errname` so runtime errors become structured `PARI/GP error (<tag>):
  ...` results while parse errors become `PARI/GP syntax error: ...` without
  raw `***` caret stderr; assignment names and lowered tokens are validated
  against the allow-lists before they reach `gp`. The proxy enforces a
  wall-clock timeout (`LOCALCAS_GP_TIMEOUT_MS`, default `5000` ms); on timeout
  or unexpected child exit it kills/reaps `gp`, starts a fresh child, replays
  recorded successful assignments in order, and returns a structured `Timeout`
  or `PARI/GP error` message. Replay failures are structured errors; failed
  assignments do not enter the replay log. GP output is normalized: factor
  matrices render as products (for example `2^2 * 3` and
  `(x - 1) * (x + 1)` without matrix syntax), `Mat(...)` wrappers, `~` marks,
  tiny `0.E-...*I` terms, and
  `O(...)` series terms are stripped, `Mod(...)` becomes `a mod m`, 38-digit
  reals are shortened, and `Pong` keeps the wire field `sage_version` reporting
  `PARI/GP <version>`. The proxy returns `UnsupportedCapability` for raw,
  plot, constant, or non-expression/assignment requests and a constants
  response with `ok:true, available:false`, empty entries, and the friendly
  PARI/GP physical-constants unavailable message. `PR_SET_PDEATHSIG` ensures
  the child is cleaned up with the proxy.
- The GNU Octave worker is a stdlib-only Python 3 proxy that owns one
  persistent `octave-cli` child process (`--quiet`, `--no-init-all`,
  `--no-history`, `--no-line-editing`) with `PR_SET_PDEATHSIG` cleanup. Each
  evaluation frames unique markers, guards code in `try`/`catch` so runtime and
  syntax errors become structured `GNU Octave error: ...` results while the
  session survives, and transports values through a `mat2str` JSON string
  envelope so matrices, vectors, complex values, `Inf`, and `NaN` preserve
  their shapes and values. It normalizes output to friendly text and LaTeX
  (matrix row separators, complex formatting, no Octave syntax leaks),
  validates assignment names/tokens, and rejects raw/plot/unknown requests with
  structured `UnsupportedCapability` diagnostics naming GNU Octave and
  SageMath in Settings. On timeout (`LOCALCAS_OCTAVE_TIMEOUT_MS`, default
  `5000` ms) or unexpected child exit it kills the process group, starts a
  fresh child, replays recorded successful assignments in order, and returns a
  structured `Timeout` or `GNU Octave error` message; replay failures are
  reported and do not wedge the session. Its constants response is
  `ok:true, available:false` with empty entries and the friendly `Physical
  constants are unavailable in the GNU Octave backend; select SageMath in
  Settings for physical constants.` message.
- The Julia worker is a stdlib-only Python 3 proxy that owns one persistent
  base-stdlib `julia` child process (`--startup-file=no`, `--history-file=no`,
  `--quiet`, `--color=no`) with a generated driver script in a temporary
  directory, preserving inherited `HOME`/`PATH`, forcing
  `JULIA_LOAD_PATH=@stdlib`, `JULIA_NUM_THREADS=1`, and
  `JULIA_PKG_OFFLINE=true`, and using only `LinearAlgebra` and `Base64` with no
  package installs, no SymPy/Sage shelling, and no network access. The Julia
  driver validates protocol input/code/AST, rejects dangerous identifiers and
  raw/plot/unknown requests with structured `UnsupportedCapability` errors
  naming Julia and SageMath in Settings, transports typed values in a base64
  JSON envelope, and keeps the persistent session alive across parse/eval
  errors. The proxy enforces `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000` ms),
  cleans up the process group/`PR_SET_PDEATHSIG`, kills/restarts on timeout or
  unexpected exit, replays recorded successful assignments in order (failed
  assignments are not recorded; strict replay failure starts a clean session
  and reports a structured `ReplayError`), and returns `Timeout`/`Julia error`
  messages. Its output normalization covers integers, exact rationals
  (`1//1` -> `1`), floats, `Inf`/`NaN`, complex values, vectors, matrices,
  `pi` (`3.141592653589793` text, `\pi` LaTeX), assignment display, and
  wrapper/stacktrace cleanup. Its constants response is `ok:true,
  available:false`, empty entries, and the friendly `Physical constants are
  unavailable in the Julia backend; select SageMath in Settings for physical
  constants.` message.

### Lowering seam

`src/cas/lowering.rs` defines the pure `BackendLowering` trait and
`LoweredCalculation` (input, LaTeX, backend display code, execution code, and
calculation kind). Parsing and live preview remain shared and backend neutral.
Backend-specific lowering converts the same AST to each backend's execution
code; runtime lowering stays separate from UI and never spawns workers.

### Manifest-driven runtime engine (schema v2)

Issue #104 replaces the metadata-only schema v1 seam with schema version 2 and
promotes it to the production backend-definition and runtime path.
`src/cas/manifest.rs` defines the pure offline schema, validation, directory
loader, and generic `ManifestLowering` engine. `src/cas/registry.rs` loads the
seven built-ins plus user manifests from `<config_dir>/manifests` (standard
`$XDG_CONFIG_HOME/localcas/manifests` when using the XDG config directory).
Built-in manifests under `src/cas/manifests/` are canonical schema v2 examples,
including `octave.toml` for GNU Octave and `julia.toml` for Julia.

- **Dynamic identity and metadata**: `BackendId` remains `Copy` and keeps the
  five core built-in variants; `BackendId::Custom(&'static str)` stores an
  interned validated lowercase `[a-z0-9_]+` slug (1-48 characters), including
  the built-in manifest id `octave` for GNU Octave and `julia` for Julia.
  Built-in ids are reserved. `[backend]` declares `id`, `display_name`, `code_label`,
  `error_label`, `raw_code_label`, `thread_prefix`, `override_key`, and
  optional `override_env`. `override_env` is the Python interpreter env
  fallback in `python_probe` without a target, or must match
  `discovery.target.program_env` when a target is declared; direct discovery
  without a target rejects it and hides the Settings override field. Metadata
  drives Settings labels/fields, status and error labels, help notes, raw-code
  labels, provenance badges, copy actions, and history display. Missing/removed
  custom ids keep their raw id in settings and history and use raw-id fallback
  metadata.
- **Discovery**: `[discovery] mode = "python_probe" | "direct"` (default
  `python_probe`). Python probe manifests declare `probe`, ordered
  `[[discovery.candidates]]` (`program`, optional `args`),
  `missing_interpreter_error` (`{failures}`), and `discovery_error` (`{err}`).
  Optional `[discovery.target]` declares executable validation metadata for a
  probe or direct backend: required `program_candidates`, `version_args`, and
  `missing_error`, plus optional `version_marker`, `version_source = "stdout"
  | "stderr" | "both"` (default `"both"`), `program_env`, `version_env`,
  `override_error`, and `command_label`, plus bounded `version_regex`,
  `startup_error`, and `probe_timeout_secs` (default `5`). Generic version
  extraction and env binding drive Maxima (`maxima --version`), Qalculate!
  (`qalc --version`), PARI/GP (`gp --version`), GNU Octave (`octave-cli
  --version`, `GNU Octave` marker, `LOCALCAS_OCTAVE_PATH`/
  `LOCALCAS_OCTAVE_VERSION`), and Julia (`julia --version`, lowercase `julia`
  stdout marker, `LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION`) target
  validation instead of per-backend Rust discovery hooks; the generic runtime still preserves the legacy error/status
  messages. Direct manifests may declare target validation
  and env bindings, and otherwise launch a declared script or command without
  interpreter probing; direct discovery rejects embedded Python scripts and
  has no override field without a target. The override field targets the
  validated target executable when `[discovery.target]` is declared and the
  Python probe candidate in `python_probe` without a target. `probe_manifest`
  exposes the same declared discovery rules for non-mutating UI availability
  checks: bounded, argv-only, no-shell, offline probes that never spawn a
  worker or mutate history (Python probes use a fixed `5` s timeout; target
  validation uses `probe_timeout_secs`, default `5` s).
  `python_probe` without a target returns `ManifestProbe` version `None` with
  interpreter detail; `direct` without a target returns version `None` with
  detail `No discovery probe declared` (reported as `Available`); target
  validation returns the discovered version and target detail. Errors preserve
  the manifest error templates. Settings overrides take precedence over
  environment fallbacks and default candidates.
- **Worker launch and protocol**: `[worker]` requires
  `protocol = "json_lines" | "oneshot_cli"`, `startup_timeout_secs >= 1`,
  optional `args` and `env`, optional `spawn_error` (`{program}`, `{err}`), and
  exactly one entry point: relative `embedded_script`, relative
  `embedded_scripts` (concatenated in order), relative `external_script`, or
  non-empty `command` argv. The generic launcher validates argv/env/scripts,
  resolves built-in embedded scripts from the compile-time script map, and
  resolves user scripts strictly inside the manifest directory. The supervisor
  uses the manifest startup timeout, merges manifest/target/proxy environment,
  and speaks the existing JSON-lines wire format (`ping`/`pong` with
  `Pong.sage_version`, `eval`, `constants`, `result`) so built-in behavior and
  external adapters stay protocol-compatible. Embedded Python chunks launch
  through the Python probe; external scripts execute directly with their
  executable bit checked; command entry points execute argv directly.
  `oneshot_cli` adds a generic declarative one-shot adapter: one argv-only
  child process per evaluation, `input = "stdin" | "arg"` (`args_template` with
  `{input}` exactly once), static args/env, relative `working_dir`, prelude
  lines either prepended to stdin or written to a cleaned-up temp file via
  `prelude_args` (`{prelude_file}`), `line_endings`, `output_framing`
  (`whole_stdout`, `last_line`, or `begin_marker`/`end_marker` `markers`),
  `stderr_is_error`, `error_exit_codes`, per-request `timeout_secs`, bounded
  `[[worker.output_rules]]` (`trim`, `strip_prefix`, `strip_suffix`, `replace`,
  `regex_replace`), and process-group kill/cleanup on timeout or cancel. The
  generic one-shot adapter is stateless: validation requires
  `session_assignments = false`, `replay = false`, `cancellation_strategy =
  "none"`, and no `worker` catalog; assignments/replay remain available through
  `json_lines` adapters.
- **Capabilities and catalogs**: `[capabilities]` keeps all 21 feature
  booleans plus `cancellation_strategy`. Optional `[catalog] kind` is `worker`
  (worker runtime physical-constants catalog, SciPy constants on
  SageMath/SymPy), `none`, `qalculate` (built-in Qalculate! static
  catalog), `inline` with one or more `[[catalog.constants]]` entries (`slug`,
  `token`, `title`, `description`, `value`, `aliases`, and optional `units`,
  `physical`, `latex`, `provenance`), or `kind = "external"` with a relative `path`
  (`.json`/`.toml`) confined to the manifest directory, bounded to 256 entries
  and 256 KiB, and parsed purely at `load_manifest_file`/registry load. Both
  inline and external entries may include optional `category = "mathematical"
  | "physical"` consistent with `physical`; entries become static
  `ConstantSource::Manifest` catalog rows used by the browser, picker, inline
  help, and quick fixes, and external load errors report per manifest/file
  under `catalog.path`. Non-worker catalog kinds never leak stale Sage/SciPy
  rows.
- **Lowering**: `[syntax]` keeps raw prefix, operators, call/assignment/
  constant templates, constants/functions maps, and adds optional templates
  for derivatives, integrals, limits, sums/products, Taylor, numeric
  integrals, root finding, `nsolve`, plots, vectors, matrices (row template and
  separators), equation lists, quantities, unit quantities, conversions,
  primes, ODEs, PDEs, and transforms, plus `[syntax.units]`,
  `[syntax.unit_aliases]`, and optional `[syntax.unit_prefixes]`; unit tables
  map unit tokens for lowering only, while the exact offline unit catalog
  metadata remains built-in with no manifest units catalog or external units
  file. Manifest dispatch reads `lowering`:
  - `lowering = "manifest"` (default) is the generic production lowering
    engine for custom manifests and the built-in GNU Octave and Julia
    manifests. It lowers
    the full supported AST through templates with capability checks before
    emission, positioned diagnostics, unknown-function/unit diagnostics, and
    missing-template diagnostics naming the manifest/construct. Numeric-only
    manifests may support `numeric_evaluation` without `symbolic_evaluation` or
    `exact_rationals`: expression/assignment and integer/division literals are
    allowed, while constant declarations still require `symbolic_evaluation`.
    Optional `[syntax] exact_divide_operator` (default = `divide_operator`;
    Julia uses `"//"`) emits exact division for statically exact operands
    only when the manifest capability `exact_rationals` is enabled. Matrix
    row/cell separators are validated template text; Julia uses `; ` rows and
    a single-space cell separator because Julia matrix literals reject commas.
  - `lowering = "builtin_adapter"` plus `adapter = "sage" | "sympy" | "maxima"
    | "qalculate" | "pari_gp"` is the documented transitional escape hatch
    used only by the five core built-in manifests. Validation restricts it to a
    built-in id whose adapter matches; runtime dispatch routes it to the
    existing Rust adapter (`SageLowering`, `SymPyLowering`, `MaximaLowering`,
    `QalculateLowering`, `PariGpLowering`), preserving complex quirks such as
    arity-dependent rewrites, `block([var], ...)` localization, and
    Qalculate!/PARI/GP identifier/unit/transcendental validation. GNU Octave
    and Julia do not use this escape hatch (they run `lowering = "manifest"`). Built-in
    manifests still declare capability metadata and syntax templates as
    canonical examples; custom manifests cannot use this escape hatch.
- **Validation, loading, and security**: unknown keys at every level are
  rejected; template placeholders/required fields, control characters
  (including those in template sources, commands, args, and env values),
  malformed backend/override/env/unit tokens, and non-relative or `./`/`..`
  script paths are rejected with TOML paths and line/column when available.
  Directory loading is deterministic, ignores non-`.toml` entries, and reports
  per-file errors. Built-in ids are reserved; duplicate user ids and duplicate
  `override_key` values are per-file errors that never override valid
  manifests. Loading never executes scripts/processes and never uses the
  network. At launch, `std::process::Command` uses argv only with no shell
  interpolation; user script paths are canonicalized and must stay inside the
  manifest directory (symlink escapes rejected), external scripts must be
  executable, and command programs reject empty/`.`/`..`/control values.
  Direct discovery rejects embedded Python scripts; TOML alone suffices for an
  existing executable/CLI speaking JSON-lines or a stateless CLI framed by
  `oneshot_cli` via `[worker] command`, while an `external_script` or
  `embedded_script` adapter is needed for protocol translation, persistent
  state, or custom output normalization.
  Schema v2 JSON-lines workers have no manifest result-normalization rules:
  generic external, embedded, and command JSON-lines workers must return
  already-normalized results; normalization remains the responsibility of the
  adapter script (or built-in proxy/transitional Rust adapter). Declarative
  `oneshot_cli` workers use the generic adapter's optional output rules and
  framing, while complex quirks stay in adapter scripts. External catalog
  metadata is size/path confined and parsed without execution or network.
  User manifests are trusted local configuration because selecting one can
  execute its declared local script/command.

### Settings and history provenance

`LocalCasApp` owns a `BackendRegistry` loaded from built-ins plus the user
manifest directory. `Settings` (`src/app/state.rs`) persists `backend` (a
built-in id such as `"sage"`/`"sympy"`/`"maxima"`/`"qalculate"`/`"pari_gp"`/
`"octave"`/`"julia"` or a valid custom slug such as `"toy_fixture"`) and
`backend_overrides`, a `BTreeMap<String, String>` keyed by manifest
`override_key` (for example `octave_path` or `julia_path`). Legacy
`sage_python`, `sympy_python`, `maxima_path`, `qalc_path`, and `gp_path`
fields remain serde/default for migration and are mirrored to/from the map;
blank overrides normalize to absent. Missing `backend` or an unrepresentable
legacy value falls back to Sage without failing startup, while valid unknown
custom ids stay persisted and are shown as unavailable with a clean error when
their manifest is not loaded. Settings renders one **CAS backend dropdown**
and one override field per loaded manifest (built-ins in canonical order, then
user manifests sorted by file name), using manifest labels, override keys, and
environment notes; override fields are labeled Python interpreter or
executable from discovery mode/entrypoint and hidden (with stale keys cleared
on Save) for direct discovery without a target. Dropdown options are formatted
`label — status`, where status is `Checking…`, `Available`, the discovered
version string, or `Unavailable`; hover tooltips expose full detail/error, a
selected detail/actionable-error line appears below the dropdown, and the
inline hint reads `Auto-detected at startup; Refresh re-probes; overrides take
precedence.` The **Refresh** button re-probes all registered entries with
current draft overrides. Unavailable and unknown custom entries remain
selectable/persistable with clean Save errors and readable raw ids.
`LocalCasApp` owns an asynchronous `DiscoveryManager` keyed by
`(BackendId, override_exe)` with in-flight deduplication, stale generation/key
discard, and no worker/history/bridge mutation. Discovery auto-runs at startup,
when Settings opens, and on Refresh; override edits invalidate that key and
show stale/`Checking…` without launching a probe per keystroke, probing on the
next Settings open/Refresh/Save. The active backend row overlays live worker
status (`Starting…`/`Restarting…` → `Checking…`, `Ready` → its version,
`Error` → `Unavailable` with detail) when the draft override matches the saved
override; other rows and edited drafts use the discovery cache. The manifest
registry loads only at startup: Refresh re-probes existing loaded entries only
and never reloads manifests, so newly added or edited user manifests require
restart and then appear automatically in the dropdown.
Settings also shows active status, error details, capability summary, and
`Save switches the active backend to <backend>.` when the draft differs.
Save applies a backend change or an active-backend override change by
spawning/switching through the generic manifest launcher; Cancel restores
drafts. Loading errors from user manifests are surfaced in the header,
Settings, and Help without blocking built-ins.

Usage-ranked completion suggestions are ranked and inserted locally in
`src/assist/` rather than by a worker. Context tiers come from input/cursor classification;
capability filtering uses the active `BackendCapabilities` plus built-in
manifest syntax metadata with no backend-specific UI branches, withholds
unsupported commands/functions/constants/units while keeping unknown entries
visible, and never lets learned usage restore hidden rows or cross tiers.
Accepted suggestions persist deterministic usage counters (bounded frequency
plus recency buckets with an explicit clock) atomically in
`config_dir()/usage.json`; missing, corrupt, or version-mismatched files load
as an empty store. The editor captures `Tab`/`Shift+Tab` only while the assist
popup is open, so closed-popup `Tab`/`Shift+Tab` use native focus traversal
through interactive controls; `Ctrl+Space` opens explicit assist when the
editor is focused and no popup is open, Escape handling is gated to focused
editor or active popup, and custom Desk history/browser rows paint a
scheme-aware focus stroke while native widgets keep native focus visuals.
Custom rows use shared `accessible_row_info`/`accessible_row_child` helpers in
`src/app/scheme/styling.rs`: Desk history and browser Formulas/Constants/Guide
rows expose `Role::ListItem` and browser Examples rows expose `Role::Button`,
with full untruncated labels/descriptions, Focus/Click actions, explicit
AccessKit `selected` state on selectable rows, visual child labels under a
hidden accessibility subtree to avoid duplicate announcements, Space/Enter/
pointer/AccessKit Click activation, text-click non-selection, and the #84 focus
stroke. Desk result header and Desk history rows use distinct non-color-only
monospace glyphs (`…` Pending, `●` Result, `▲` Plot, `×` Error, `○` Cancelled)
with scheme colors, and Desk and Rail expose AccessKit `Role::Status`
label/detail (`Error: <message>`); Desk history row descriptions append
`Status: <detail>` and Rail outcome cards expose accessible status/detail only.
Long content
wraps or truncates deliberately with full tooltip and accessibility text (Desk
result header input and long custom badges, raw Sage previews and code/no-LaTeX
fallbacks, Rail history input/raw Sage display, the inert one-row at-most-24-px
inline help strip, fixed-height Examples rows keeping `Load →` in-row, and
one-row compact Rail `Copy Typst failed: <message>` while Desk wraps), keeping
existing tooltip strings, Rail compact height reservations, and Help
compactness. Help-template insertion skeletons handle `int` ->
`int  dx` with the cursor before `dx`, the duplicate `dx` guard, `d/dx `,
`solve(, x)`, and `plot(, x=-5..5)`, preserving suffix text and only editing
input/cursor/focus without auto-evaluating. Settings provides **Reset completion usage** to clear
memory, remove `usage.json`, and refresh any open completion popup while
preserving editor input, history, selection, and saved settings. Suggestion
ranking, filtering, skeleton acceptance, and reset make no worker or network
calls.

`HistoryEntry` persists `backend` per entry. Built-in provenance labels remain
`Sage`, `SymPy`, `Maxima`, `Qalculate`, `PARI/GP`, `GNU Octave`, and `Julia`
(copy labels `Copy Octave` and `Copy Julia`, Desk tooltips `Octave code:`
and `Julia code:`); custom entries use
manifest metadata (`display_name`, `code_label`, `error_label`) and fall back
to the raw custom id when the manifest is unavailable. Unknown/removed custom
ids deserialize permissively and remain readable, selectable, and copyable
rather than failing the whole history file. New submissions are stamped with
the active backend; result cards, Desk rows, and tooltips show provenance
badges and `Copy <code_label>` labels from the registry. Older entries keep
their original provenance after switching or manifest removal.

Switching the active backend:

- shuts down the previous worker and spawns the selected backend from its
  manifest/registry entry (or a clean unavailable error if its manifest is
  missing);
- marks pending entries cancelled while preserving completed history and
  selection;
- clears stale replay warnings (as does the focusable **Dismiss** button on a
  wrap-capable `⚠ Warning:` notice below the header), result-card unit picker,
  assist popup, and lowering preview diagnostics;
- resets the constants catalog from the newly active manifest: `worker`
  keeps the SageMath/SymPy SciPy behavior (12 static Sage constants remain
  usable while loading), `inline` and `external` install the manifest-defined
  catalog ready, `qalculate` installs the built-in Qalculate! catalog ready,
  and `none` shows the capability-aware unavailable note with no stale rows;
- re-lowers the live preview for the new backend.

Completed history is not replayed into the new backend. Each backend worker
starts a fresh session namespace; cancellation/recovery replays only the
worker's own recorded assignments for `kill_and_replay` backends.

### Offline and no-network behavior

Backend discovery, worker startup, math evaluation, manifest loading,
capability checks, constants loading, interactive plot rendering/resampling/
caching, and help/guide content are local
operations. Availability discovery uses bounded, argv-only, no-shell probes
with no network access and never spawns a worker or mutates history/selection;
the manifest registry loads at startup only, so new or edited manifests
require restart. Structured plot data and its cache are local files produced
by the Sage worker; parameter resamples are routine local backend evaluations
and never use network access. `egui_plot` is a compile-time dependency with
`Cargo.lock` committed, so builds need no network once dependencies are cached
or vendored. Runtime physical constants are read from the active SageMath/SymPy
interpreter's installed `scipy.constants` database when available; no SciPy
values are fetched or hardcoded. Qalculate! uses its curated built-in catalog
metadata in Rust (no network, no runtime SciPy load, no Sage/SciPy rows).
Maxima, PARI/GP, GNU Octave, and Julia have no physical-constants database or
catalog entries; PARI/GP's, GNU Octave's, and Julia's workers return
unavailable empty constants responses and the app shows their friendly
unavailable notes with no stale rows. Julia also uses only base Julia stdlib
with package installs disabled (`JULIA_PKG_OFFLINE=true`, `JULIA_LOAD_PATH=@stdlib`)
and no network access. Missing SciPy
gives a friendly unavailable message naming the active backend's Python and
keeps static mathematical constants usable on SageMath/SymPy. The only existing caveats remain optional external export
tools (`pandoc`/`typst`, including custom templates that import packages) and
installation scripts.

## Consequences

- SageMath remains the default and preserves every existing behavior and
  feature.
- SymPy support is explicit, local, testable in the default suite for
  lowering/capability/UI behavior, and covered by gated `sympy-tests`
  integration tests when a Python can import SymPy.
- Maxima support is explicit, local, testable in the default suite for
  lowering/capability/manifest/UI behavior, and covered by gated
  `maxima-tests` integration tests when Maxima and a Python 3 proxy are
  available.
- Qalculate! support is explicit, local, testable in the default suite for
  lowering/capability/manifest/UI behavior without launching `qalc`, and
  covered by gated `qalculate-tests` integration tests when `qalc` and a
  Python 3 proxy are available.
- PARI/GP support is explicit, local, testable in the default suite for
  lowering/capability/manifest/UI behavior without launching `gp`, and covered
  by gated `pari-tests` integration tests when `gp` and a Python 3 proxy are
  available. The default fast suite never launches `gp`.
- GNU Octave support is delivered through the generic manifest engine and
  embedded proxy script, testable in the default suite for
  lowering/capability/manifest/UI behavior without launching `octave-cli`, and
  covered by gated `octave-tests` integration tests when `octave-cli` and a
  Python 3 proxy are available. The default fast suite never launches
  `octave-cli`.
- Julia support is delivered through the same generic manifest engine and an
  embedded base-stdlib proxy script, testable in the default suite for
  lowering/capability/manifest/UI behavior without launching `julia`, and
  covered by gated `julia-tests` integration tests when `julia` and a Python 3
  proxy are available. The default fast suite never launches `julia`.
- Unsupported SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia input
  fails before worker dispatch with a clear diagnostic naming the feature and
  the SageMath remediation.
- Backend definitions, capabilities, runtime launch metadata, catalogs, and
  manifest-mode lowering are dynamically driven by loaded TOML manifests.
  Custom backends can be added from `$XDG_CONFIG_HOME/localcas/manifests`
  without Rust changes, and the default fast suite covers the add-a-backend
  fixture with fake local scripts (never launching real CAS tools).
- Risks and limits: GP accepts unbound symbols silently, so the proxy token
  guard and lowering validation restrict free identifiers and replay relies on
  recorded successful assignments; GP has no reliable evaluation timeout, so
  the proxy kills and restarts the child on a wall-clock deadline; GP returns
  truncated series for symbolic transcendentals, so lowering rejects them;
  matrix `rref`/`eigenvectors` are not implemented and rejected; GP output
  requires normalization to avoid leaking `Mat(...)`, `~`, `Mod(...)`, or
  `O(...)` syntax; constants and units are unavailable and must not show stale
  rows. Built-in core manifests still use the transitional `builtin_adapter`
  lowering path and proxy/Rust normalization for complex quirks; GNU Octave
  uses generic `manifest` lowering and an embedded proxy script. Schema v2
  JSON-lines workers have no manifest result-normalization rules, so external
  adapter scripts own their output shaping (declarative `oneshot_cli` workers
  use optional output rules). Selecting a user manifest executes its declared
  local script/command, so users must only install manifests they trust. GNU
  Octave numeric-only lowering has no symbolic/calculus/SymPy fallback; its
  proxy enforces single-line code, token/identifier allow-lists, unary `log`,
  column-vector semantics (`transpose([...])`, explicit `dot(u, v)`), and
  timeout/restart/replay behavior. Julia likewise has no symbolic/calculus/
  SymPy fallback; its proxy/driver enforce a strict AST and token/identifier
  allow-list, exact rational division only for statically exact operands,
  space-separated matrix cell literals, base-stdlib-only child environment
  (`JULIA_LOAD_PATH=@stdlib`, `JULIA_PKG_OFFLINE=true`), timeout/restart/replay,
  and no network/package installs. Interactive plots are window-local display
  state: cache stores data only (no parameter/view state); deleting or
  corrupting the cache degrades to legacy PNG result cards after restart or
  when that entry's data is not already loaded in memory (loaded data stays
  available and successful resamples rewrite the cache); custom JSON-lines
  workers with `plots = true` may optionally emit `plot_data`, while custom
  workers without `plot_data` and raw `sage:` plots stay raster-only; and
  structured plot resamples update the cache without changing history
  PNG/export snapshots. A resample whose worker finishes after its window
  closes is ignored but may leave its temporary PNG behind.
