# ADR 0001: Multiple local CAS backends

- Status: Accepted
- Date: 2026-12-27
- Scope: issue #77, multiple CAS backends

## Context

Localcas started as a friendly front end for one local SageMath installation.
Users may want a lighter local backend for common symbolic and numeric work
without installing SageMath. Adding a second backend must not weaken the
existing SageMath behavior, must keep the app offline, and must not pretend
that a partial backend supports features it cannot evaluate.

The backend contract also needs seams for future backend metadata and
discovery work (issue #94) without turning the TOML manifest seam into a
runtime dynamic-loader UI in this change.

## Decision

### Backend contract and identity

`src/cas/mod.rs` defines the backend-neutral contract:

- `BackendId` is the stable identity (`Sage` with persisted id `sage`, `SymPy`
  with persisted id `sympy`). `Sage` is the default.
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

### Capability metadata and gating

`BackendCapabilities::sage()` and `BackendCapabilities::sympy()` define the
feature booleans and cancellation strategy. `BackendFeature::ALL` and
`BackendFeature::label()` provide stable ordering and user-facing feature
names. Both built-in backends use `CancellationStrategy::KillAndReplay`.

`src/cas/features.rs` classifies parsed friendly input into required feature
families and computes missing features against a capability table. Lowering
checks disable unsupported families before any worker call:

- `SageLowering` keeps the existing friendly-to-Sage compilation path.
- `SymPyLowering` (`src/cas/lowering.rs`) shares parsing and LaTeX preview,
  then lowers through `src/mathlang/sympy.rs` to explicit SymPy constructor and
  helper calls. Unsupported constructs return positioned diagnostics of the
  form `unsupported by SymPy backend: <feature>; select SageMath in Settings
  for <feature>.`

The UI derives capability behavior from the active capability table instead
of maintaining a separate hardcoded backend list: Settings shows a capability
summary, the Help panel shows an active-backend support note, unit picker and
Convert-to surfaces show capability notes, next-step actions are filtered,
quick fixes that need unavailable features are filtered, and result-card copy
labels follow the entry's producing backend (`Copy Sage` or `Copy SymPy`).

### Worker runtime and lifecycle

`src/cas/worker.rs` is the shared process runtime for JSON-lines workers:
interpreter discovery and probing, spawning, bounded startup handshake,
request queueing, cancellation, kill/restart, strict root-namespace replay of
recorded assignments and raw state, event delivery, and shutdown.

`src/sage/supervisor.rs` and `src/sage/interpreter.rs` adapt the Sage worker
onto this runtime; `src/cas/sympy.rs` and
`src/cas/worker/sympy_worker.py` adapt the SymPy backend.

- Interpreter discovery probes the optional Settings override first, then the
  backend's ordered candidates. Sage probes
  `import sage.all; from sage.repl.preparse import preparse` against
  `sage -python`, `python3`, `python`, and `/usr/bin/python`. SymPy probes
  `import sympy` against `python3`, `python`, and `/usr/bin/python`.
- Startup reports `Starting`, then `Ready` with a version or `Error` with
  details. The header status pill shows `Starting…`, `Restarting…`,
  `● SageMath <version>` / `● SymPy <version>`, `<backend> not found — check
  Settings` for discovery/spawn failures, or `<backend> error — check Settings`
  for other errors; full details appear in the tooltip and Settings dialog.
- Cancellation kills the worker and restarts it, replaying recorded
  assignments and successful raw state in order in a strict namespace.
  Replay failures are reported as warnings and dropped.
- Worker errors survive the worker and do not corrupt protocol frames.
- The SymPy worker evaluates only explicit, allow-listed SymPy expressions
  through a safe AST walker; it does not use Python `eval`/`exec`, imports,
  or attribute access from user input.

### Lowering seam

`src/cas/lowering.rs` defines the pure `BackendLowering` trait and
`LoweredCalculation` (input, LaTeX, backend display code, execution code, and
calculation kind). Parsing and live preview remain shared and backend neutral.
Backend-specific lowering converts the same AST to each backend's execution
code; runtime lowering stays separate from UI and never spawns workers.

### TOML manifest seam

`src/cas/manifest.rs` adds a pure, offline, schema-versioned manifest model,
loader, validator, and `ManifestLowering`. The built-in manifests
`src/cas/manifests/sage.toml` and `src/cas/manifests/sympy.toml` are canonical
schema examples and drift guards for runtime specs, descriptors, discovery
settings, and capability tables.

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

Unknown keys at every level are rejected, errors carry TOML paths and source
line/column when available, and directory loading is deterministic with
per-file errors. Loading performs no worker calls, script execution, or
network access.

Manifest lowering is a pure integration seam, not the default runtime path.
The application still dispatches through `SageLowering` and `SymPyLowering`,
and there is no dynamic backend loading UI yet; the dropdown and automatic
installed/backend detection work remains issue #94. The SymPy manifest's
`raw_prefix = "sympy:"` is canonical manifest metadata; the current app
runtime still rejects raw code on the SymPy backend because its `raw_code`
capability is disabled.

### Settings and history provenance

`Settings` (`src/app/state.rs`) persists `backend` (`"sage"` default,
`"sympy"`), `sage_python`, and `sympy_python`. Legacy settings without
`backend` and unknown backend ids fall back to Sage without failing startup.
Blank interpreter overrides normalize to absent. Settings shows the `CAS
backend` radio choice (`SageMath (default)` and `SymPy`), active status, error
details, capability summary, and separate Sage and SymPy interpreter fields.
Save applies a backend change or an active-backend interpreter change by
spawning/switching the worker; Cancel restores drafts.

`HistoryEntry` persists `backend` per entry (legacy history entries default to
Sage). New submissions are stamped with the active backend. History cards,
result cards, and Desk history rows show a backend provenance badge; copy
labels (`Copy Sage`/`Copy SymPy`) and Desk tooltip prefixes (`Sage:`/`SymPy
code:`) follow the entry's backend. Older entries stay readable and copyable
with their original provenance after switching.

Switching the active backend:

- shuts down the previous worker and spawns the selected backend;
- marks pending entries cancelled while preserving completed history and
  selection;
- clears stale replay warnings;
- clears the previous runtime constants catalog, restores the static Sage
  mathematical constants fallback while loading, and reloads runtime SciPy
  constants from the newly active backend;
- clears the result-card unit picker and assist popup, and re-lowers the live
  preview for the new backend.

Completed history is not replayed into the new backend. Each backend worker
starts a fresh session namespace.

### Offline and no-network behavior

Backend discovery, worker startup, math evaluation, manifest loading,
capability checks, constants loading, and help/guide content are local
operations. Runtime physical constants are read from the active interpreter's
installed `scipy.constants` database when available; no values are fetched or
hardcoded. Missing SciPy gives a friendly unavailable message naming the
active backend's Python and keeps static mathematical constants usable. The
only existing caveats remain optional external export tools (`pandoc`/`typst`,
including custom templates that import packages) and installation scripts.

## Consequences

- SageMath remains the default and preserves every existing behavior and
  feature.
- SymPy support is explicit, local, testable in the default suite for
  lowering/capability/UI behavior, and covered by gated `sympy-tests`
  integration tests when a Python can import SymPy.
- Unsupported SymPy input fails before worker dispatch with a clear diagnostic
  naming the feature and the SageMath remediation.
- Manifest-driven loading is available as a tested pure seam; the UI is not
  yet dynamically driven by manifest files.
- Future backends can implement `CasBackend` and `BackendLowering` and declare
  capability metadata; full manifest-driven backend discovery and selection UI
  remains separate work under #94.
