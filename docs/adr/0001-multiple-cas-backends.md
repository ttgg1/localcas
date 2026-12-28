# ADR 0001: Multiple local CAS backends

- Status: Accepted
- Date: 2026-12-27
- Scope: issue #77, multiple CAS backends (updated for Maxima in issue #95, Qalculate! in issue #96, and PARI/GP in issue #97)

## Context

Localcas started as a friendly front end for one local SageMath installation.
Users may want a lighter local backend for common symbolic and numeric work
without installing SageMath. Adding a second backend must not weaken the
existing SageMath behavior, must keep the app offline, and must not pretend
that a partial backend supports features it cannot evaluate. A third backend
(Maxima), a fourth (Qalculate!), and a fifth (PARI/GP) follow the same contract
and honest-subset rules.

The backend contract also needs seams for future backend metadata and
discovery work (issue #94) without turning the TOML manifest seam into a
runtime dynamic-loader UI in this change.

## Decision

### Backend contract and identity

`src/cas/mod.rs` defines the backend-neutral contract:

- `BackendId` is the stable identity (`Sage` with persisted id `sage`, `SymPy`
  with persisted id `sympy`, `Maxima` with persisted id `maxima`, and
  `Qalculate` with persisted id `qalculate`; display name `Qalculate!`, code
  label `Qalculate`, worker thread prefix `qalculate`, raw code label
  `raw Qalculate! code`; `PariGp` with persisted id `pari_gp`, display name
  `PARI/GP`, code label `PARI/GP`, worker thread prefix `pari_gp`, raw code
  label `raw PARI/GP code`). `Sage` is the default.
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

### Capability metadata and gating

`BackendCapabilities::sage()`, `BackendCapabilities::sympy()`,
`BackendCapabilities::maxima()`, `BackendCapabilities::qalculate()`, and
`BackendCapabilities::pari_gp()` define
the feature booleans and cancellation strategy. `BackendFeature::ALL` and
`BackendFeature::label()` provide stable ordering and user-facing feature names.
All five built-in backends use `CancellationStrategy::KillAndReplay`.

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

The UI derives capability behavior from the active capability table instead
of maintaining a separate hardcoded backend list: Settings shows a capability
summary, the Help panel shows an active-backend support note, unit picker and
Convert-to surfaces show capability notes, next-step actions are filtered,
quick fixes that need unavailable features are filtered, and result-card copy
labels follow the entry's producing backend (`Copy Sage`, `Copy SymPy`,
`Copy Maxima`, `Copy Qalculate`, or `Copy PARI/GP`). Maxima's physical-constants capability is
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
rows. The Help panel shows PARI/GP's unavailable feature families and points to
SageMath in Settings.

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
backend.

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
  `5000` ms).
- Startup reports `Starting`, then `Ready` with a version or `Error` with
  details. The header status pill shows `Starting…`, `Restarting…`,
  `● SageMath <version>` / `● SymPy <version>` / `● Maxima <version>` /
  `● Qalculate! <version>` / `● PARI/GP <version>` (for example
  `● PARI/GP 2.19.1`),
  `<backend> not found — check Settings` for discovery/missing-interpreter
  failures (including `failed to find a PARI/GP interpreter`; PARI/GP spawn
  failures surface as `PARI/GP error — check Settings`), or
  `<backend> error — check Settings` for other errors; full details appear in
  the tooltip and Settings dialog.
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

### Lowering seam

`src/cas/lowering.rs` defines the pure `BackendLowering` trait and
`LoweredCalculation` (input, LaTeX, backend display code, execution code, and
calculation kind). Parsing and live preview remain shared and backend neutral.
Backend-specific lowering converts the same AST to each backend's execution
code; runtime lowering stays separate from UI and never spawns workers.

### TOML manifest seam

`src/cas/manifest.rs` adds a pure, offline, schema-versioned manifest model,
loader, validator, and `ManifestLowering`. The built-in manifests
`src/cas/manifests/sage.toml`, `src/cas/manifests/sympy.toml`,
`src/cas/manifests/maxima.toml`, `src/cas/manifests/qalculate.toml`, and
`src/cas/manifests/pari_gp.toml` are
canonical schema examples and drift guards for runtime specs, descriptors,
discovery settings, and capability tables.

Schema version 1 defines top-level `schema_version = 1` plus these tables:

- `[backend]`: `id`, `display_name`, `raw_code_label`, `thread_prefix`.
- `[discovery]`: `probe`, ordered `[[discovery.candidates]]` (`program`,
  optional `args`), `missing_interpreter_error`, `discovery_error`.
- `[worker]`: `protocol = "json_lines"`, `startup_timeout_secs`, `args`, and
  exactly one entry point (`embedded_script`, `external_script`, or
  `command`).
- `[capabilities]`: every `BackendFeature` snake_case key as a boolean plus
  `cancellation_strategy`.
- `[syntax]`: raw prefix, operator spellings, structural templates, and the
  `[syntax.constants]` and `[syntax.functions]` mapping tables.

Unknown keys at every level are rejected; template sources reject control
characters, relative `embedded_script` paths reject `./` components, and
errors carry TOML paths and source line/column when available. Directory
loading is deterministic with per-file errors. Loading performs no worker
calls, script execution, or network access.

Schema v1 `[discovery]` models the generic Python probe and candidates; Maxima's
separate executable validation (`maxima --version`, `maxima` candidates, proxy
environment), Qalculate!'s `qalc --version` validation (`qalc` candidates and
proxy environment), and PARI/GP's `gp --version` validation (`gp` candidates,
proxy environment, and `LOCALCAS_GP_TIMEOUT_MS`) are runtime-only and cannot
be represented as data in this schema version. Runtime discovery stays
authoritative.

Manifest lowering is a pure integration seam, not the default runtime path.
The application still dispatches through `SageLowering`, `SymPyLowering`,
`MaximaLowering`, `QalculateLowering`, and `PariGpLowering`, and there is no
dynamic backend loading UI yet; the dropdown and automatic installed/backend
detection work remains issue #94. Manifest syntax entries are canonical
metadata while `MaximaLowering`, `QalculateLowering`, and `PariGpLowering`
remain the runtime lowering contracts (for example arity-dependent rewrites,
`block([var], ...)` localization, Qalculate! unit/constant/bound-variable
validation, and PARI/GP symbolic-transcendental/identifier/reserved-name
validation live in runtime lowering). The SymPy manifest's
`raw_prefix = "sympy:"`, the Maxima manifest's `raw_prefix = "maxima:"`, the
Qalculate! manifest's `raw_prefix = "qalculate:"`, and the PARI/GP manifest's
`raw_prefix = "pari_gp:"` are canonical metadata; runtime raw code remains
disabled on all four because their `raw_code` capability is disabled. The
Qalculate! and PARI/GP manifests' `constant_template` is schema-required
metadata even though runtime lowering rejects constant declarations. The GP
manifest's `equation_operator` is `==`; assignment uses `=`.

### Settings and history provenance

`Settings` (`src/app/state.rs`) persists `backend` (`"sage"` default,
`"sympy"`, `"maxima"`, `"qalculate"`, or `"pari_gp"`), `sage_python`,
`sympy_python`, `maxima_path`, `qalc_path`, and `gp_path` (serde default).
Legacy settings without
`backend` and unknown backend ids fall back to Sage without failing startup.
Blank interpreter/executable overrides normalize to absent. Settings shows the
`CAS backend` radio choice (`SageMath (default)`, `SymPy`, `Maxima`,
`Qalculate!`, and `PARI/GP`), active status, error details, capability summary, and separate
Sage Python, SymPy Python, Maxima executable, Qalculate! executable, and
PARI/GP executable fields. Save applies a backend change or an active-backend override change by
spawning/switching the worker; Cancel restores drafts. Changing only an
inactive backend's override persists for the next selection.

`HistoryEntry` persists `backend` per entry (`sage`, `sympy`, `maxima`,
`qalculate`, or `pari_gp`; permissive fallback defaults legacy/unknown entries
to Sage). New submissions are stamped with the active backend. History cards,
result cards, and Desk history rows show a backend provenance badge; copy
labels (`Copy Sage` / `Copy SymPy` / `Copy Maxima` / `Copy Qalculate` /
`Copy PARI/GP`) and Desk tooltip prefixes (`Sage:` / `SymPy code:` /
`Maxima code:` / `Qalculate! code:` / `PARI/GP code:`) follow the entry's
backend. Older entries stay readable and copyable with their original
provenance after switching.

Switching the active backend:

- shuts down the previous worker and spawns the selected backend;
- marks pending entries cancelled while preserving completed history and
  selection;
- clears stale replay warnings;
- clears the result-card unit picker and assist popup, clears the previous
  runtime constants catalog, restores the static Sage mathematical constants
  fallback on SageMath/SymPy while loading, installs the built-in Qalculate!
  catalog as Ready on Qalculate! (no stale Sage/SciPy rows), shows Maxima and
  PARI/GP their friendly unavailable notes with no rows, and reloads runtime
  SciPy constants
  from the newly active SageMath/SymPy backend;
- re-lowers the live preview for the new backend.

Completed history is not replayed into the new backend. Each backend worker
starts a fresh session namespace.

### Offline and no-network behavior

Backend discovery, worker startup, math evaluation, manifest loading,
capability checks, constants loading, and help/guide content are local
operations. Runtime physical constants are read from the active SageMath/SymPy
interpreter's installed `scipy.constants` database when available; no SciPy
values are fetched or hardcoded. Qalculate! uses its curated built-in catalog
metadata in Rust (no network, no runtime SciPy load, no Sage/SciPy rows).
Maxima and PARI/GP have no physical-constants database or catalog entries;
PARI/GP's worker returns an unavailable empty constants response and the app
shows its friendly unavailable note with no stale rows. Missing SciPy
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
- Unsupported SymPy, Maxima, Qalculate!, or PARI/GP input fails before worker
  dispatch with a clear diagnostic naming the feature and the SageMath
  remediation.
- Manifest-driven loading is available as a tested pure seam; the UI is not
  yet dynamically driven by manifest files.
- Risks and limits: GP accepts unbound symbols silently, so the proxy token
  guard and lowering validation restrict free identifiers and replay relies on
  recorded successful assignments; GP has no reliable evaluation timeout, so
  the proxy kills and restarts the child on a wall-clock deadline; GP returns
  truncated series for symbolic transcendentals, so lowering rejects them;
  matrix `rref`/`eigenvectors` are not implemented and rejected; GP output
  requires normalization to avoid leaking `Mat(...)`, `~`, `Mod(...)`, or
  `O(...)` syntax; constants and units are unavailable and must not show stale
  rows.
- Future backends can implement `CasBackend` and `BackendLowering` and declare
  capability metadata; full manifest-driven backend discovery and selection UI
  remains separate work under #94.
