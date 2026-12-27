# CAS backends

Localcas runs friendly math in one active local CAS backend process. SageMath is the default backend and supports every localcas feature. SymPy is a second local backend that supports a documented subset of features and reports clear diagnostics for unavailable feature families. Maxima is a third local backend that supports a smaller documented subset (symbolic/numeric work, calculus, matrices, solve, complex numbers, combinatorics, assignments, and replay) and rejects unavailable families before worker dispatch. All three backends are offline and use no network access.

## Canonical syntax

- Open **Settings** (`Ctrl+,` or the **Settings** button), choose a **CAS backend** (`SageMath (default)`, `SymPy`, or `Maxima`), then press **Save**. Save applies a backend change or an active interpreter-override change and restarts or switches the worker; **Cancel** discards the drafts.
- Set **Sage Python interpreter** for SageMath, **SymPy Python interpreter** for SymPy, or **Maxima executable** for Maxima to an executable path, or leave the field blank to auto-detect. Persisted settings use `backend`, `sage_python`, `sympy_python`, and `maxima_path`; legacy files and unknown backend ids default to SageMath. When **Maxima executable** is blank, `LOCALCAS_MAXIMA_PATH` is also honored.
- The header status pill shows the active backend state: `Starting…`, `Restarting…`, `● SageMath <version>`, `● SymPy <version>`, or `● Maxima <version>` (for example `● Maxima 5.50.0`), `SageMath not found — check Settings`, `SymPy not found — check Settings`, or `Maxima not found — check Settings` for a discovery or spawn failure, or `SageMath error — check Settings`, `SymPy error — check Settings`, or `Maxima error — check Settings` for other errors. Full error details appear in the tooltip and in Settings.
- Settings shows the active status, `Active: <status>`, `Save switches the active backend to <backend>.` when the draft differs from the active backend, and a capability summary: SageMath reports that all localcas features are supported; SymPy and Maxima list supported and unavailable feature families.
- Switch backends in Settings with **Save**. Switching shuts down the old worker, cancels pending entries, preserves completed history and selection, clears stale replay warnings and runtime constants, resets the runtime constants catalog while the new backend loads (SageMath and SymPy keep the 12 static Sage mathematical constants usable; Maxima shows an unavailable note with no rows), and re-lowers the live preview.
- History entries keep their producing backend as provenance across switches: badges show `SageMath`, `SymPy`, or `Maxima`, copy actions show `Copy Sage`, `Copy SymPy`, or `Copy Maxima`, and Desk history tooltips show `Sage:`, `SymPy code:`, or `Maxima code:`. Completed history is never replayed into another backend, and old session variables do not transfer.
- SageMath supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, matrices, solving equations, ODE solving, PDE solving, vectors, complex numbers, combinatorics, probability distributions, statistics, integral transforms, units and conversions, physical constants catalog, plots, raw backend code, session assignments, session replay after cancel or restart, advanced Sage-only helpers.
- SymPy supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, matrices, solving equations, vectors, complex numbers, combinatorics, physical constants catalog, session assignments, session replay after cancel or restart.
- SymPy does not support: ODE solving, PDE solving, probability distributions, statistics, integral transforms, units and conversions, plots, raw backend code, advanced Sage-only helpers.
- Maxima supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, matrices, solving equations, complex numbers, combinatorics, session assignments, session replay after cancel or restart.
- Maxima does not support: ODE solving, PDE solving, vectors, probability distributions, statistics, integral transforms, units and conversions, physical constants catalog, plots, raw backend code, advanced Sage-only helpers.

## Alternatives and assumptions

- **SageMath discovery**: probe `import sage.all; from sage.repl.preparse import preparse` against the Settings override first, then `sage -python`, `python3`, `python`, and `/usr/bin/python`; the first working interpreter wins. SageMath requires a local SageMath installation.
- **SymPy discovery**: probe `import sympy` against the Settings override first, then `python3`, `python`, and `/usr/bin/python`; the first working interpreter wins. SymPy requires only a local Python that can import SymPy. SciPy in that same interpreter is optional and supplies runtime `#name` physical constants and the constants catalog. Without SciPy, `#name` evaluation gives a friendly error stating that SciPy (`scipy.constants`) could not be imported, the worker survives, and the 12 static Sage mathematical constants remain listed and usable; the catalog instead shows an unavailable message naming the configured SymPy Python.
- **Maxima discovery**: validate the **Maxima executable** override (or `LOCALCAS_MAXIMA_PATH`) with `maxima --version`; otherwise try `maxima` and `/usr/bin/maxima`. Then find a Python 3 proxy interpreter from `python3`, `python`, and `/usr/bin/python`. Maxima requires a local Maxima executable and Python 3; the worker runs a persistent local Maxima process behind a Python proxy. Missing or invalid discovery reports `Maxima not found — check Settings` in the status pill with full install-or-override details in the tooltip and Settings.
- Capability checks run before worker dispatch. Unsupported input fails with a positioned diagnostic such as `unsupported by SymPy backend: plots; select SageMath in Settings for plots.`, `unsupported by Maxima backend: plots; select SageMath in Settings for plots.`, or `unsupported by Maxima backend: units and conversions; select SageMath in Settings for units and conversions.` The worker is not called for rejected input.
- **SymPy limitations**: units and conversions (`5 m`, `unit(...)`, `to`), plots and the Plot next step, raw `sage:` code, ODE and PDE shorthand/`ode`, Laplace/Fourier transforms, probability distributions, list statistics (`mean`, `variance`, `stddev`), `steps(...)` walkthroughs and Show steps, and statistical-mechanics helpers are unavailable on SymPy. ODE, PDE, transform, and step features run inside the SageMath backend even when that Sage worker uses SymPy libraries internally; they do not run on the separate SymPy backend.
- **Maxima limitations**: Maxima supports ordinary arithmetic and exact rationals, symbolic simplification/factoring/expansion, `approx`, calculus (`int`, `d/dx`, `lim`, `sum`, `prod`, `taylor` with an explicit expansion variable, `nint`, `find_root`), matrices and solve, complex numbers and phasors, combinatorics, session assignments, symbolic constants, and replay after cancel/restart. Maxima does not support ODEs, PDEs, vectors and vector calculus, probability distributions, list statistics, statistical mechanics, Laplace/Fourier transforms, units and conversions, physical constants or the constants catalog, plots and the Plot next step, raw backend code, `steps(...)`, `nsolve`, or other advanced Sage-only helpers. Named Sage constants (`golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`) are unavailable on Maxima; basic `pi`, `e`, `i`/`I`, and `inf` map to Maxima `%pi`, `%e`, `%i`, and `inf`. Select SageMath in Settings for unavailable features.
- **Constants across backends**: SageMath and SymPy support the friendly built-in mathematical constant names; SymPy maps `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, and `log2` to SymPy constants and uses mpmath values at default precision where available for `khinchin`, `glaisher`, `twinprime`, and `mertens`. Maxima supports basic `pi`, `e`, `i`/`I`, and `inf` only. Physical `#name` constants use SciPy from the active SageMath or SymPy Python and are scalar approximate values. Unit-bearing physical constants compose with unit conversions only on SageMath; on SymPy, units are unavailable and `#name` values are scalar approximate floats with no unit metadata. Maxima has no physical constants: `#name` input is rejected with an unsupported capability diagnostic, inline help and the `#` picker explain the limitation, and the Constants catalog shows a friendly unavailable note (`Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.`) with no rows.
- **Persisted history and settings**: `history.json` entries store a `backend` field (`sage`, `sympy`, or `maxima`; legacy entries default to SageMath); `settings.json` stores `backend` plus optional `sage_python`, `sympy_python`, and `maxima_path` overrides. Missing or corrupt files fall back to defaults without failing startup.
- **Offline behavior**: backend probing, worker execution, constants loading, capability metadata, and manifest loading are local. No network request is made at runtime.
- **TOML manifests**: `src/cas/manifest.rs` provides a pure, offline TOML manifest schema (`schema_version = 1`; tables `[backend]`, `[discovery]`, `[worker]`, `[capabilities]`, `[syntax]`) with built-in `src/cas/manifests/sage.toml`, `src/cas/manifests/sympy.toml`, and `src/cas/manifests/maxima.toml` examples, strict unknown-key rejection, line/column diagnostics, and manifest-driven lowering. Validation rejects control characters in template sources and `./` path segments in relative `embedded_script` paths. Schema v1 `[discovery]` models the generic Python probe and candidates; Maxima's separate executable validation is runtime-only, so runtime discovery and Maxima lowering remain authoritative, and manifest lowering is a pure integration seam, not the default app runtime yet. Full dynamic backend loading and dropdown/discovery UI remains issue #94.

## Sage equivalents

- SageMath friendly input lowers to Sage calls shown in Help and copied with `Copy Sage`.
- SymPy friendly input lowers to explicit SymPy function and constructor calls copied with `Copy SymPy`; for example `x^2 + 1` becomes `x**2+1` and `int 0..1 x^2 dx` becomes `integrate(x**2, var('x'), 0, 1)`.
- Maxima friendly input lowers to explicit Maxima expressions copied with `Copy Maxima`; for example `x^2 + 1` becomes `x^2+1`, `int 0..1 x^2 dx` becomes `block([x], integrate(x^2, x, 0, 1))`, and `phi = const` binds the quoted symbol `'phi`.
- Raw `sage: <code>` input sends Sage code directly to the SageMath worker; SymPy and Maxima do not accept raw backend code.
- The architecture is recorded in `docs/adr/0001-multiple-cas-backends.md`.

## Pitfalls and diagnostics

- Do not select SymPy and expect units, plots, raw Sage, ODE/PDE, transforms, distributions, statistics, statistical mechanics, or `steps(...)` to run; select SageMath in Settings for those features. Maxima also lacks those families plus vectors, physical constants, and `nsolve`, so select SageMath there too.
- Switching backend cancels pending calculations (they display `Cancelled`), keeps completed history and selection, and clears replay warnings. It does not replay old history or transfer session variables into the new backend.
- Changing an inactive backend's interpreter override (including **Maxima executable**) persists the value for the next time that backend is selected; Save restarts the worker only when the active backend or the active backend's interpreter override changes.
- A background worker crash or error marks the status pill with `<backend> error — check Settings`; missing interpreters or spawn failures show `<backend> not found — check Settings`. Open the tooltip or Settings for the full diagnostic.
- `SymPy` physical constants are approximate floats without unit composition; `#hbar * #c to eV nm` requires SageMath. Missing SciPy keeps static mathematical constants usable and shows an unavailable state with Retry in the constants catalog. Maxima has no physical constants or constants catalog entries; select SageMath for physical constants.
- `Copy Sage`, `Copy SymPy`, and `Copy Maxima` copy the entry's own backend code; an older history entry keeps its provenance badge and label after a backend switch.
- Maxima cancellation kills and restarts the worker and replays successful assignments in order; replay failures become structured errors and warnings instead of corrupting later calculations.
- The TOML manifests describe backend metadata and a lowering seam only; editing a manifest does not dynamically load a new backend into the running app in this release (#94).

## Examples

Evaluate an expression that works on all backend choices:

```localcas
2x + 3
```

Evaluate an indefinite integral supported by all backend choices:

```localcas
int x^2 dx
```

Solve a quadratic explicitly:

```localcas
solve(x^2 - 5x + 6 = 0, x)
```
