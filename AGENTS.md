# localcas

Native Rust/egui calculator front end for the local SageMath installation. See `docs/superpowers/specs/2026-12-18-localcas-design.md` for the approved design and `docs/superpowers/plans/2026-12-18-localcas-plan.md` for the implementation plan.

## License

`localcas` is public-release software licensed under `GPL-3.0-or-later`. The full unmodified GNU GPL v3 text is in the repository-root `LICENSE` file, and Cargo/PKGBUILD/README metadata declare the same SPDX identifier. By contributing, you agree that your contributions are licensed under `GPL-3.0-or-later`.

## Agent skills

### Issue tracker

Issues live in GitHub Issues on `ttgg1/localcas`; use `gh`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default canonical labels: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: root `GLOSSARY.md` and `docs/adr/` when they exist. See `docs/agents/domain.md`.

## Backend manifests (issue #104)

Backend definitions are TOML manifests validated by `src/cas/manifest.rs`
(`SCHEMA_VERSION = 2`, strict unknown-key rejection with TOML path and
line/column diagnostics). The canonical built-in manifests live in
`src/cas/manifests/{sage,sympy,maxima,qalculate,pari_gp,octave,julia}.toml`. The
GNU Octave built-in is manifest id `octave` loaded as `BackendId::Custom("octave")`
with `lowering = "manifest"` and embedded proxy `src/cas/worker/octave_worker.py`
(no hardcoded `BackendId` variant, UI branch, or per-backend Rust lowering
module); the generic lowering capability check allows numeric-only backends
(expression/assignment and integer/division literals with `numeric_evaluation`
while constant declarations still require `symbolic_evaluation`). Its
discovery uses Python 3 probe candidates plus `[discovery.target]`
`octave-cli --version` validation (`GNU Octave` marker), override key
`octave_path`, `LOCALCAS_OCTAVE_PATH`/`LOCALCAS_OCTAVE_VERSION`, and the proxy
enforces `LOCALCAS_OCTAVE_TIMEOUT_MS` (default `5000` ms) with
kill/restart/replay. Capabilities are honest: numeric evaluation, matrices,
vectors, complex numbers, session assignments, and replay; no symbolic
evaluation, exact rationals, calculus, solve, ODE/PDE, combinatorics,
distributions, statistics, transforms, units/conversions, physical constants,
plots, raw code, or advanced helpers; `[catalog] kind = "none"` returns the
friendly GNU Octave unavailable note with no stale rows. The Julia built-in is
manifest id `julia` loaded as `BackendId::Custom("julia")` with
`lowering = "manifest"` and embedded proxy `src/cas/worker/julia_worker.py`
(no hardcoded `BackendId` variant, UI branch, or per-backend Rust lowering
module). Its discovery uses Python 3 probe candidates plus `[discovery.target]`
`julia --version` validation (lowercase `julia` stdout marker, version
`Julia 1.12.3`-style), override key `julia_path`,
`LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION`, and the proxy enforces
`LOCALCAS_JULIA_TIMEOUT_MS` (default `5000` ms) with kill/restart/replay. It
uses only base Julia stdlib (`LinearAlgebra`, `Base64`) with
`JULIA_LOAD_PATH=@stdlib`, `JULIA_NUM_THREADS=1`, `JULIA_PKG_OFFLINE=true`, no
package installs, and no network access. Capabilities are honest: numeric
evaluation, exact rationals (statically exact `/` lowers to `//`),
matrices (space-separated cell literals), vectors, complex numbers,
combinatorics (`factorial(big(...))`/`binomial(big(...), ...)`), session
assignments, and replay; no symbolic evaluation, calculus, solve, ODE/PDE,
distributions, statistics, transforms, units/conversions, physical constants,
plots, raw code (`julia:` prefix reserved but rejected), or advanced helpers;
`[catalog] kind = "none"` returns the friendly Julia unavailable note with no
stale rows. Julia `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly` and vector
calculus calls are unmapped and rejected in lowering.

- **Runtime roles**: `src/cas/registry.rs` loads built-ins plus user manifests
  from `$XDG_CONFIG_HOME/localcas/manifests` (`config_dir()/manifests`, sorted
  by file name; a missing directory is normal). `src/cas/manifest_runtime.rs`
  provides generic discovery, launch specs, and `BackendHandle` construction;
  `src/cas/worker.rs` is the shared JSON-lines supervisor.
  `src/cas/manifest.rs`/`src/cas/lowering.rs` dispatch lowering by manifest
  `[syntax]` mode: custom manifests and the built-in GNU Octave and Julia
  manifests use the generic `manifest` engine, while the five core built-ins
  explicitly use
  `lowering = "builtin_adapter"` with an adapter matching their built-in id as
  a documented transitional escape hatch for complex built-in lowering/
  normalization quirks.
- **User manifests**: user manifests cannot shadow built-in ids, duplicate
  another user id, or reuse another manifest `override_key`. Invalid files,
  reserved/duplicate ids, and override-key collisions are collected per file
  and surfaced in the UI without discarding valid manifests or built-ins.
  Custom ids are lowercase `[a-z0-9_]+` slugs (1-48 chars) and remain readable
  in settings/history even if their manifest is later removed; selecting an
  unavailable custom backend reports a clean error.
- **Add-a-backend workflow** (no Rust changes): place `<id>.toml` and any
  optional embedded/external script in the user manifest directory, restart
  localcas (the registry loads only at startup; Refresh re-probes existing
  entries and does not load new manifests), select the backend from the
  Settings **CAS backend** dropdown, and evaluate. Manifests
  declare `[backend]` metadata, `[discovery]` (`python_probe` or `direct`,
  both with optional `[discovery.target]` executable/version validation,
  regex/marker extraction, env bindings, probe timeout, and error templates),
  `[worker]` (`json_lines` startup timeout, args/env, exactly one of
  `embedded_script`, `embedded_scripts`, `external_script`, or `command`; or
  declarative stateless `oneshot_cli` with one `external_script`/`command`,
  input/args template/prelude/framing/timeout/kill/output rules and no
  assignment/replay/worker catalog), `[capabilities]` (21 feature booleans plus
  `cancellation_strategy`), optional `[catalog]`
  (`worker`/`none`/`inline`/`qalculate`/`external`, with inline entries or a
  directory-confined bounded `.json`/`.toml` metadata path for `external`),
  and `[syntax]` (lowering mode, operators/templates including optional
  `matrix_column_template` for single-column matrices, constants, functions,
  units/aliases/prefixes). Schema v2 JSON-lines workers have no manifest result
  normalization rules: external/embedded/command workers speak the existing
  JSON-lines protocol and own any text/LaTeX normalization; `oneshot_cli`
  workers use the generic adapter's framing and optionally bounded output
  normalization rules.
- **Security**: loading/validation never executes scripts or processes and
  never touches the network. Manifest command/script launch uses
  `std::process::Command` argv only with no shell interpolation; rejects NUL
  and control characters in paths/args/env/templates; user script paths must
  be relative with no `./`, `..`, or root components, resolve inside the
  manifest directory after symlink canonicalization, and external scripts must
  have the executable bit. User manifests are trusted local configuration:
  selecting one can run its declared local script/command, so only install
  manifests you trust.
- **Docs/protocol/security truth lives in** `docs/guide/backends.md`,
  `README.md`, and `docs/adr/0001-multiple-cas-backends.md`; keep their doc
  drift tests in sync when changing manifest schema/runtime behavior.

## Backend dropdown and discovery UI (issue #94)

- **Settings selector**: `src/app/chrome.rs` renders the **CAS backend** dropdown
  (`egui::ComboBox`, stable id `localcas_settings_cas_backend`) from
  `BackendRegistry.manifests()` in registry order (seven built-ins: `sage`,
  `sympy`, `maxima`, `qalculate`, `pari_gp`, then the built-in GNU Octave
  manifest `octave` and Julia manifest `julia`; then user manifests sorted by
  file name). Options are `label — status` with
  `Checking…`, `Available`, the discovered version, or `Unavailable`; hover
  tooltips show full detail/error, the selected detail line below shows
  `version — detail`/`Available — detail`/`Unavailable — <error>`/`Checking…`,
  and **Refresh** re-probes loaded entries with current draft overrides. The
  hint reads `Auto-detected at startup; Refresh re-probes; overrides take
  precedence.` Unavailable and unknown custom entries remain selectable and
  persisted with clean errors and readable raw ids.
- **Discovery**: `src/app/discovery.rs` owns the asynchronous `DiscoveryManager`
  (in-flight dedupe, stale generation/key discard, cache by `(BackendId,
  override_exe)`), backed by `cas::probe_manifest`. Auto-probe runs at startup,
  on `open_settings`, and on explicit Refresh; override edits only invalidate
  that cache key (no per-keystroke process launch) and probe on the next
  open/Refresh/Save. Discovery is bounded (Python probes use a fixed `5` s
  timeout; target validation uses `probe_timeout_secs`, default `5` s),
  argv-only with no shell, offline, and never spawns workers or mutates
  history/selection/bridge state. The active row overlays live worker status when the draft override
  matches the saved override; other rows/edited drafts use cached discovery.
- **Registry lifetime**: user manifests load only at startup. Refresh re-probes
  existing loaded entries only and never reloads manifests; newly added or
  edited user manifests require restart. Update `README.md`, guides,
  `docs/adr/0001-multiple-cas-backends.md`, Help quick_start notes, and drift
  tests (`src/help/tests.rs`, `src/help/guide_tests.rs`,
  `src/app/help_panel_tests.rs`) when this UI/discovery behavior changes.

## Usage-aware completions and insertion skeletons (issue #106)

Completion assist code lives in `src/assist/` (`completion.rs`, `context.rs`,
`capability.rs`, `usage.rs`, `insertion.rs`). Ranking is deterministic and
local: context tiers always dominate; capability filtering derives from
`BackendCapabilities` and built-in manifest syntax metadata with no
backend-specific UI branches and never hides unknown/unclassified entries;
accepted-only usage counters (kind + insertion text) persist atomically at
`config_dir()/usage.json` and use bounded frequency plus recency buckets with
an explicit clock within the same tier only. Help-template skeletons handle
`int` (`int  dx`, cursor offset 4, duplicate `dx` guard), `d/dx`, `solve`, and
`plot`, preserving suffix text and only editing input/cursor/focus; unmatched
rows plain-insert. Settings has **Reset completion usage**, which clears
memory, removes `usage.json`, refreshes an open popup, and preserves input,
history, selection, and saved settings. No suggestion, skeleton, or reset path
calls a worker or the network, parses result text, or auto-evaluates. Behavior
truth/drift tests live in `src/help/tests.rs`, `src/help/guide_tests.rs`, and
`src/app/help_panel_tests.rs`; keep `README.md`, Help registry notes,
`docs/guide/`, and `docs/adr/0001-multiple-cas-backends.md` in sync when this
behavior or its UI labels/commands change.

## Compact Help panel and collapsed Details (issue #107)

The shared Help renderer (`src/app/help_panel.rs`) used by Rail and Desk opens
compact: entry title, one concise `Category · Backend` meta line, wrapped
normal-size summary, primary actions (**Guided tour** plus up to
`PRIMARY_EXAMPLE_LIMIT = 2` contextual example buttons in a wrapping row), and
one native `egui::CollapsingHeader` **Details** disclosure (collapsed by
default, background/focus treatment, accessible expanded state, Enter/Space
toggle). Expanded **Details** contains full syntax, Sage equivalent, remaining
examples (every example reachable exactly once), entry note, Collections
buttons, template chips, readable backend capability limits, and manifest
notes; there is no duplicate capability paragraph outside **Details**.
`HelpDetailsState` resets collapsed on first open, contextual entry/context-key
change, and close/reopen (including F1 narrow reopen), and preserves expanded
state for the same entry across frames and Rail/Desk layout switches. F1 entry
selection, focus, click, example/template, and Guided tour behavior stay
unchanged. Scope is Help presentation only: it does not fix narrow Desk panel
widths (#89), generic Desk truncation/accessibility (#90/#92), or browser
empty/loading states (#91). Behavior truth and drift tests live in
`src/help/tests.rs`, `src/help/guide_tests.rs`, and
`src/app/help_panel_tests.rs`; keep `README.md`, Help quick_start/notes,
`docs/guide/getting-started.md`, `docs/guide/browser-settings-export.md`, and
`docs/adr/0001-multiple-cas-backends.md` in sync when compact Help behavior or
labels change.

## Interactive plot window and parameters (issue #78)

SageMath friendly plot results carry optional structured plot data and open in
a separate interactive `egui_plot` window; legacy PNG/background `Outcome::Plot`
history and export behavior remain unchanged. Dependency: `egui_plot = "0.39"`
(MIT/Apache-2.0, compatible with egui/eframe 0.38) in `Cargo.toml` with
`Cargo.lock` committed; one online fetch added it, and all builds/tests run
offline once cached. Do not switch egui/eframe versions or add other
dependencies.

- **Pure modules** (`src/plot/`): `model.rs` defines serde `PlotPoint`,
  `PlotSeries`, `PlotData` (plot variable, optional `x_range`, series labels/
  expressions/finite points) with caps `MAX_PLOT_SERIES = 16` and
  `MAX_PLOT_POINTS_PER_SERIES = 20_000`, finite filtering, x-sorting, and
  normalization. `spec.rs` parses plot specs (single series and vector literal
  `plot([f(x), g(x)], x=...)`, nested items flattened, source labels
  preserved), discovers sorted free parameters as free variables in expression
  and bounds minus plot variable, reserved math constants (`pi`, `e`, `i`/`I`,
  `inf`/`oo`/`infinity`), known functions/commands, and current session variable
  names, validates finite locale-independent parameter text, formats sorted
  substitutions (`a = 2, b = 1`), serializes CSV (`series,x,y`), and computes
  nearest visible point. `state.rs` owns per-entry `PlotWindows` (parameters
  default `1.0`, slider `-5.0..=5.0` step `0.1` expanding outward, drafts/
  inline errors preserving last valid value/curve, reset one/all, visibility,
  view controls, last valid data, errors), debounce/coalescing scheduler
  (`RESAMPLE_DEBOUNCE_MS = 180`, one in-flight/latest, generation/token stale
  discard, backend error clears geometry while preserving window/params,
  successful resample updates data/cache only), and atomic structured cache at
  `config_dir()/plot_data/<entry_id>.json` (schema version `1`, 32 MiB cap,
  data only; missing/corrupt/wrong-version/oversize ignored on disk load after
  restart or when entry data is not already loaded in memory; loaded data
  stays in memory and a successful resample rewrites the cache).
- **Protocol/Sage worker**: optional request `plot_params` (`BTreeMap<String,
  f64>`) and response `plot_data` wire fields are additive/backwards compatible
  and skipped when absent; old/custom workers keep working. Sage lowering emits
  `legend_label` per series; worker extraction caps/sanitizes graphics
  `xdata`/`ydata` series, supports single/multi-series, applies overrides only
  in the plot's isolated scope (no session/replay leaks; `a = 5; plot(a*x)`
  keeps `5`, `plot(b*x)` override creates no `b`), validates `plot_params`, and
  still writes the PNG. Among built-in backends only Sage emits structured
  plot data; built-in non-Sage backends have `plots = false` and reject plot
  input before dispatch; custom JSON-lines workers with `plots = true` may
  optionally emit `plot_data`, while custom workers without `plot_data` and
  raw `sage:` plots fall back to legacy PNG-only cards.
- **App/UI**: `src/app/plot_window.rs` renders each open window with
  `Context::show_viewport_immediate`, unique stable viewport id per entry,
  title `Plot — <input>`, native OS window on desktop and embedded fallback in
  headless contexts; multiple windows are independent, reopening raises/
  focuses, closing ignores late responses and cleans pending route state (a
  worker completing after close may still leave its temporary PNG behind). Navigation:
  primary-drag/plain-scroll pan, Ctrl/Cmd+wheel or pinch zoom, secondary-drag
  box zoom, double-click/`Reset view`, `Auto-fit`, `Equal aspect`, `Grid`,
  hover coordinates/nearest visible series, axes labels plot variable and `y`,
  wrapped narrow controls, native focusable/keyboard-accessible controls with
  accessible names/tooltips and explicit `On`/`Off` text (no color-only state).
  Active scheme styling applies live; stored history PNGs/exports keep original
  background. Backend switch cancellation hides a pending window's stale curve
  geometry with `Plot error: plot evaluation cancelled` while preserving its
  parameters and window; animation, play/pause, parameter sweep playback, and
  save/restore of parameter sets or presets are optional non-goals and are not
  implemented. `src/app/plot_integration.rs` gates result-card **Open interactive
  plot** to completed friendly plots with data/valid cache (pending/cancelled/
  error/raw/legacy/corrupt disabled with tooltip and legacy PNG remains),
  opens/raises without bridge/history/selection/editor mutation, submits
  debounced coalesced resamples via synthetic request ids and temporary PNGs
  with generation stale discard, never creates history entries, shows
  `Pending — updating plot…` / `Plot error: <message>` with **Retry**/**Reset**
  (Reset reschedules only when it changes a parameter value), updates cache on
  success without touching original PNG, cancels pending resamples/temp files
  and hides stale geometry on backend switch, and provides clipboard-only **Copy
  summary**, **Copy CSV**, **Copy PNG fallback** actions (no evaluation or
  mutation). Window params/view are session-local and not restored from cache.
- **Docs/tests**: behavior truth lives in `docs/guide/plots-and-numerics.md`,
  `docs/guide/getting-started.md`, `docs/guide/browser-settings-export.md`,
  `docs/guide/raw-sage-and-diagnostics.md`, `docs/guide/backends.md`,
  `README.md`, `docs/adr/0001-multiple-cas-backends.md`, Help plot/quick_start
  notes, and Tour plot copy; keep drift/needle tests in `src/help/tests.rs`,
  `src/help/guide_tests.rs`, `src/app/help_panel_tests.rs`, and
  `src/app/tour/tests.rs` in sync. Fast default tests (`src/plot/tests.rs`,
  `src/plot/state_tests.rs`, `src/app/plot_window_tests.rs`,
  `src/app/plot_integration_tests.rs`) never launch real CAS; gated
  `sage-tests` `worker_protocol` tests cover real Sage structured plot data.

## Build and test

Fast default suite (routine development; does not launch real Sage, SymPy, Maxima, Qalculate!, PARI/GP `gp`, GNU Octave `octave-cli`, or Julia `julia`):

- `cargo build`
- `cargo test`
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets -- -D warnings`

Full suite (real Sage, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia integration tests; required before commit/merge/PR —
interpreter startup dominates test time, so the default `cargo test` gates the
`worker_protocol` and `sage_bridge` targets behind `sage-tests`,
`sympy_backend` behind `sympy-tests`, `maxima_backend` behind
`maxima-tests`, `qalculate_backend` behind `qalculate-tests`,
`pari_backend` behind `pari-tests`, `octave_backend` behind
`octave-tests`, and `julia_backend` behind `julia-tests`; the default fast
suite never launches `qalc`, `gp`, `octave-cli`, or `julia`):

- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features sage-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features sympy-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features maxima-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features qalculate-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features pari-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features octave-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features julia-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests`
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -D warnings`

Targeted real-Sage, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia runs:

- `cargo test --offline --test worker_protocol --features sage-tests`
- `cargo test --offline --test sage_bridge --features sage-tests`
- `cargo test --offline --test sympy_backend --features sympy-tests`
- `cargo test --offline --test maxima_backend --features maxima-tests`
- `cargo test --offline --test qalculate_backend --features qalculate-tests`
- `cargo test --offline --test pari_backend --features pari-tests`
- `cargo test --offline --test octave_backend --features octave-tests`
- `cargo test --offline --test julia_backend --features julia-tests`

## Execution pipeline

Orchestrator (main session) coordinates implementer and reviewer subagents, using the non-fast model `opencode-go/deepseek-v4.1-flash` (DeepSeek V4.1 Flash 1214) for all pipeline subagents per user direction. Implementers work ticket-by-ticket following the plan; reviewers check each task and then the whole branch using the `code-review` skill (Standards + Spec). Commit and push to the `ttgg1/localcas` repo as work progresses.

## Context-efficient workflow

- **One active task per main-session context.** Finish, review, merge, and clean up the current task before starting the next (except genuinely independent work with a shared Cargo thread budget).
- **Durable progress file.** Keep a compact Markdown progress file for the active task (use `docs/agents/progress-template.md`; store it at `.superpowers/PROGRESS.md` inside the active worktree, which is git-ignored). Update it at every handoff/review/merge boundary. Read only the relevant section with `grep`/`sed`/`head` — never load the whole file or plan into context.
- **Files are handoffs.** Task briefs, implementer reports, review diffs, and fix reports stay on disk. Dispatch prompts point to file paths plus the minimum interface/decision notes; subagents return only status, commits, test summary, concerns, and report path.
- **Read and verify narrowly.** Prefer `rg -n`, `sed -n`, `git diff --stat`, and `tail` of test logs over full-file/full-suite output in the main session. Subagents run their own focused tests; the main session reruns full checks only at branch integration.
- **Compress closed work.** After each task/PR merge, overwrite the progress summary with current state, compress closed conversation ranges, and discard raw logs/tool output. Drop superseded exploration and completed-task detail.
- **Clean up after merge.** Remove merged worktrees, branches, and task scratch/SDD workspaces; GitHub Issues remain the durable long-term queue. Keep only the current task’s progress file and references in active context.
- **Structured checkpoints.** At task boundaries record: current issue/goal, branch + base/HEAD, pushed state, next exact commands, decisions/rulings and their cost if wrong, parked review notes, and remaining queue order.
