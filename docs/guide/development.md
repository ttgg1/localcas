# Testing and development

Localcas uses a fast offline default test suite for routine development and gated real-backend integration suites for full verification. This topic documents the architecture references, test commands, contribution workflow, and issue-reporting guidance.

## Architecture

- [ADR 0001: Multiple local CAS backends](../adr/0001-multiple-cas-backends.md)
  documents the backend contract, capability metadata, worker lifecycle,
  lowering seam, TOML manifest schema, history provenance, and offline rules.
- The original design is in
  [docs/superpowers/specs/2026-12-18-localcas-design.md](../superpowers/specs/2026-12-18-localcas-design.md).
- `src/app/result_cache.rs` holds the bounded in-memory repeated-expression
  result cache (backend + session revision + lowered code keys; assignments,
  constants, raw Sage, backend switches, errors/cancels/restarts, replay
  warnings, and override changes invalidate it). Startup spawns the active
  backend worker before history/renderer/browser setup so startup work
  overlaps, and a ready worker runs queued user requests before its automatic
  constants catalog fetch; see `src/app/eval_cache_tests.rs` and
  `src/app/result_cache_tests.rs`.
- Interactive plots use the `egui_plot = "0.39"` crate (MIT/Apache-2.0,
  compatible with egui/eframe 0.38) in `Cargo.toml` with `Cargo.lock`
  committed. `src/plot/` holds pure plot model/spec/state/cache helpers,
  `src/app/plot_window.rs` renders immediate viewports, and
  `src/app/plot_integration.rs` wires result cards, cache, and debounced
  resampling without extending `Outcome::Plot`. One online fetch was used to
  add the lockfile entry; all builds and tests run `--offline` once the Cargo
  cache is populated, and runtime has no network access.


## Testing and development

Fast routine development checks (do not launch real Sage, SymPy, Maxima, Qalculate!, PARI/GP `gp`, GNU Octave `octave-cli`, or Julia `julia`):

```sh
cargo build --offline
cargo test --offline
cargo fmt --all -- --check
cargo clippy --all-targets --offline -- -D warnings
```

`cargo test` includes unit tests for the parser/LaTeX/Sage/SymPy/Maxima/Qalculate!/PARI/GP/GNU Octave/Julia
lowering, backend contract, manifest loader/schema v2 validation, generic
manifest runtime and add-a-backend TOML fixture with fake local JSON-lines
scripts, registry/UI provenance and persistence, security path/command
rejection, renderer, help registry and docs drift checks, pure/headless
interactive plot model/spec/state/renderer/integration tests (windows,
parameter discovery/validation/reset, debouncing/coalescing/stale response
discard, backend error geometry clearing, cache roundtrip/corruption,
result-card gating, all 12 schemes, Rail/Desk, narrow layouts, accessibility,
and clipboard copy actions), and app state, plus
the fast `cli_version`, `cli_stdio`, `cli_serve`, and `install_script`
integration tests. The fake-worker-backed CLI stdio tests use a deterministic
fake worker executable through `--python` and never launch real backends. The default fast
suite never launches `qalc`, `gp`, `octave-cli`, `julia`, real Sage, SymPy, or Maxima tools; fixture
workers are short-lived shell scripts and Qalculate!/PARI/GP/GNU Octave/Julia script self-tests
inspect embedded Python source or run pure helper functions only. The real-Sage
integration targets (`worker_protocol`, `sage_bridge`, and `cli_sage`) are gated behind the
`sage-tests` feature (including structured plot data, multi-series, parameter
override isolation, error handling, and legacy PNG output) because Sage
interpreter startup dominates test runtime;
the real-SymPy integration targets (`sympy_backend` and `cli_sympy`) are gated behind
`sympy-tests`, the real-Maxima integration target (`maxima_backend`) is gated
behind `maxima-tests`, the real-Qalculate! integration target
(`qalculate_backend`) is gated behind `qalculate-tests`, the real-PARI/GP
integration target (`pari_backend`) is gated behind `pari-tests`, the
real-GNU Octave integration target (`octave_backend`) is gated behind
`octave-tests`, and the real-Julia integration target (`julia_backend`) is
gated behind `julia-tests`.

Full suite (required before commit/merge/PR):

```sh
CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features sage-tests
CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features sympy-tests
CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features maxima-tests
CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features qalculate-tests
CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features pari-tests
CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features octave-tests
CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features julia-tests
CARGO_BUILD_JOBS=$(nproc) cargo test --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests
cargo fmt --all -- --check
cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -D warnings
```

Targeted fast CLI and real-Sage, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia runs:

```sh
cargo test --offline --test cli_stdio
cargo test --offline --test cli_serve
cargo test --offline --test cli_sage --features sage-tests
cargo test --offline --test cli_sympy --features sympy-tests
cargo test --offline --test worker_protocol --features sage-tests
cargo test --offline --test sage_bridge --features sage-tests
cargo test --offline --test sympy_backend --features sympy-tests
cargo test --offline --test maxima_backend --features maxima-tests
cargo test --offline --test qalculate_backend --features qalculate-tests
cargo test --offline --test pari_backend --features pari-tests
cargo test --offline --test octave_backend --features octave-tests
cargo test --offline --test julia_backend --features julia-tests
```

The real-Sage `worker_protocol` and `sage_bridge` integration tests require
Sage: if no Sage-capable Python interpreter is found they fail with a clear
message rather than being skipped (by contrast, the gated `cli_sage` target
below skips with a discovery diagnostic). The `sympy_backend` integration tests skip gracefully (printing `skipping SymPy
backend integration tests: ...` with the discovery error) when no Python
interpreter can `import sympy`; when SymPy is present they run against the
real local worker. The gated `cli_sage` and `cli_sympy` targets exercise
one-shot `eval`/`backends`/`check` and persistent `serve --stdio` sessions
(session assignments, cancellation/replay, shutdown, and no GUI state files)
against real SageMath or SymPy and skip with a discovery diagnostic when that
backend is unavailable. The `maxima_backend` integration tests skip gracefully
(printing `skipping Maxima backend integration tests: ...` with the discovery
error) when no Maxima executable or Python 3 proxy is discovered; when Maxima
is present they run against the real local worker and persistent Maxima
process. The `qalculate_backend` integration tests skip gracefully (printing
`skipping Qalculate! backend integration tests: ...` with the discovery error)
when no `qalc` executable or Python 3 proxy is discovered; when Qalculate! is
present they run against the real local proxy and one-shot `qalc` backend. The
`pari_backend` integration tests skip gracefully (printing `skipping PARI/GP
backend integration tests: ...` with the discovery error) when no `gp`
executable or Python 3 proxy is discovered; when PARI/GP is present they run
against the real persistent `gp -f -q` proxy and cover timeout handling via
`LOCALCAS_GP_TIMEOUT_MS` (default `5000` ms). The `octave_backend` integration
tests skip gracefully (printing `skipping GNU Octave backend integration
tests: ...` with the discovery error) when no `octave-cli` executable or Python
3 proxy is discovered; when GNU Octave is present they run against the real
manifest backend and persistent `octave-cli` proxy and cover timeout handling
via `LOCALCAS_OCTAVE_TIMEOUT_MS` (default `5000` ms). The `julia_backend`
integration tests skip gracefully (printing `skipping Julia backend
integration tests: ...` with the discovery error) when no `julia` executable or
Python 3 proxy is discovered; when Julia is present they run against the real
manifest backend and persistent base-stdlib Julia proxy and cover timeout
handling via `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000` ms). The manifest
tests and default doc/drift tests always run in the fast suite and never launch
Julia.

The interactive plot window depends on `egui_plot = "0.39"` (MIT/Apache-2.0,
compatible with egui/eframe 0.38), declared in `Cargo.toml` with `Cargo.lock`
committed. All build/test commands use `--offline`; once the dependency is in
the Cargo cache/vendor directory, no network is needed for builds or runtime.
The gated `sage-tests` `worker_protocol` target includes the structured
plot-data tests; the fast suite never launches Sage for plots.

Installer and packaging scripts also have standalone shell tests (the packaging
test needs `makepkg` on an Arch-family system):

```sh
sh scripts/test-install.sh
sh scripts/test-pkgbuild.sh
```

`cargo test` already runs `scripts/test-install.sh` through the
`install_script` target, so run it standalone when iterating on the installer
rather than as a second gate. `scripts/test-pkgbuild.sh` is not part of
`cargo test`; run it as a standalone targeted check when changing `PKGBUILD`
or packaging.


## Contributing and reporting issues

Issues and pull requests are welcome on GitHub:
<https://github.com/ttgg1/localcas/issues>.

- **Reporting a bug**: include the input (or example/formula), what you
  expected, what happened instead, your OS and architecture, the localcas
  version (`localcas --version`), the active CAS backend, and its version
  (shown in the header status pill; for SageMath also `sage --version`, for
  Maxima `maxima --version`, for Qalculate! `qalc --version`, for PARI/GP also
  `gp --version`, for GNU Octave `octave-cli --version`, and for Julia
  `julia --version`). For UI issues, mention the layout and color scheme when
  relevant.
- **Feature requests**: describe the math or workflow you want and an example
  input if possible. On SageMath, check whether the raw `sage:` escape hatch
  already covers it; on SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia,
  check the [CAS backends](backends.md) limitations and whether the SageMath
  backend provides the feature.
- **Pull requests**: keep changes focused, add or update tests where behavior
  changes, and follow the [Testing and development](#testing-and-development)
  workflow: run the fast routine checks while developing, then the full suite
  before commit/merge/PR (`CARGO_BUILD_JOBS=$(nproc) cargo test --offline
  --features sage-tests`, `CARGO_BUILD_JOBS=$(nproc) cargo test --offline
  --features sympy-tests`, `CARGO_BUILD_JOBS=$(nproc) cargo test --offline
  --features maxima-tests`, `CARGO_BUILD_JOBS=$(nproc) cargo test --offline
  --features qalculate-tests`, `CARGO_BUILD_JOBS=$(nproc) cargo test --offline
  --features pari-tests`, `CARGO_BUILD_JOBS=$(nproc) cargo test --offline
  --features octave-tests`, `CARGO_BUILD_JOBS=$(nproc) cargo test --offline
  --features julia-tests`, `CARGO_BUILD_JOBS=$(nproc) cargo test --offline
  --features
  sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests`,
  `cargo fmt --all -- --check`, `cargo clippy --all-targets --offline --features
  sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests --
  -D warnings`). Use the standalone shell checks as
  targeted checks when changing the installer or packaging. Do not include
  secrets, credentials, or unrelated generated files.
- Contributions are accepted under the project's GPL-3.0-or-later license; by
  submitting a pull request you agree your contribution is licensed under the
  same terms (see [`LICENSE`](../../LICENSE)).


## Canonical syntax

- Fast routine checks: `cargo build --offline`, `cargo test --offline`, `cargo fmt --all -- --check`, and `cargo clippy --all-targets --offline -- -D warnings`.
- Full suite: gated real-backend features `sage-tests`, `sympy-tests`, `maxima-tests`, `qalculate-tests`, `pari-tests`, `octave-tests`, and `julia-tests`.
- Packaging checks: `sh scripts/test-install.sh` (also run by `install_script`) and `sh scripts/test-pkgbuild.sh`.

## Alternatives and assumptions

- Routine development uses only the fast offline suite; full real-backend integration suites are required before commit, merge, or PR.
- Gated real-backend targets skip with a discovery diagnostic when their local backend is unavailable; the Sage `worker_protocol` and `sage_bridge` targets fail with a clear message when Sage is missing.
- All build and test commands run offline once dependencies are cached in Cargo.

## Sage equivalents

- Development commands and architecture references are local project tooling and have no Sage math equivalent. Real SageMath integration is exercised by the gated `sage-tests` feature.

## Pitfalls and diagnostics

- Do not include secrets, credentials, or unrelated generated files in pull requests.
- `scripts/test-pkgbuild.sh` is not part of `cargo test`; run it as a standalone targeted check when changing `PKGBUILD` or packaging.
- The gated features require their local executable or Python package; missing discovery produces skip diagnostics for optional backends and clear failure diagnostics for required Sage targets.

## Examples

Run a friendly expression through the parser:

```localcas
2 + 3
```

Evaluate an integral:

```localcas
int x^2 dx
```


The function Inspect view (`inspect(expr)` / result-card **Inspect**, with per-form status/caveats, shared plot renderer/view controls, real/complex roots with approximate brackets, bidirectionally linked markers, per-result provenance, explicit Not computed gaps, bounded in-memory caching, copy/parse-validated insert actions, stale-response handling, and honest unsupported-backend notes) has fast fake/headless tests in `src/inspect/tests.rs` and `src/app/inspect_integration_tests.rs` that never launch a real CAS; the two workers share the pure `src/cas/worker/inspect_common.py` prelude for limit/stationary/root helpers, and gated real-backend Inspect coverage lives in `tests/sage_bridge.rs` and `tests/sympy_backend.rs` behind `sage-tests` and `sympy-tests`.
