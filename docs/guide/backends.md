# CAS backends

Localcas runs friendly math in one active local CAS backend process. SageMath is the default backend and supports every localcas feature. SymPy is a second local backend that supports a documented subset of features and reports clear diagnostics for unavailable feature families. Both backends are offline and use no network access.

## Canonical syntax

- Open **Settings** (`Ctrl+,` or the **Settings** button), choose a **CAS backend** (`SageMath (default)` or `SymPy`), then press **Save**. Save applies a backend change or an active interpreter-override change and restarts or switches the worker; **Cancel** discards the drafts.
- Set **Sage Python interpreter** for SageMath or **SymPy Python interpreter** for SymPy to an executable path, or leave the field blank to auto-detect. Persisted settings use `backend`, `sage_python`, and `sympy_python`; legacy files and unknown backend ids default to SageMath.
- The header status pill shows the active backend state: `Starting…`, `Restarting…`, `● SageMath <version>` or `● SymPy <version>`, `SageMath not found — check Settings` or `SymPy not found — check Settings` for a discovery or spawn failure, or `SageMath error — check Settings` or `SymPy error — check Settings` for other errors. Full error details appear in the tooltip and in Settings.
- Settings shows the active status, `Active: <status>`, `Save switches the active backend to <backend>.` when the draft differs from the active backend, and a capability summary: SageMath reports that all localcas features are supported; SymPy lists supported and unavailable feature families.
- Switch backends in Settings with **Save**. Switching shuts down the old worker, cancels pending entries, preserves completed history and selection, clears stale replay warnings and runtime constants, resets the constants catalog to the 12 static Sage mathematical constants while the new backend loads, and re-lowers the live preview.
- History entries keep their producing backend as provenance across switches: badges show `SageMath` or `SymPy`, copy actions show `Copy Sage` or `Copy SymPy`, and Desk history tooltips show `Sage:` or `SymPy code:`. Completed history is never replayed into another backend, and old session variables do not transfer.
- SageMath supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, matrices, solving equations, ODE solving, PDE solving, vectors, complex numbers, combinatorics, probability distributions, statistics, integral transforms, units and conversions, physical constants catalog, plots, raw backend code, session assignments, session replay after cancel or restart, advanced Sage-only helpers.
- SymPy supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, matrices, solving equations, vectors, complex numbers, combinatorics, physical constants catalog, session assignments, session replay after cancel or restart.
- SymPy does not support: ODE solving, PDE solving, probability distributions, statistics, integral transforms, units and conversions, plots, raw backend code, advanced Sage-only helpers.

## Alternatives and assumptions

- **SageMath discovery**: probe `import sage.all; from sage.repl.preparse import preparse` against the Settings override first, then `sage -python`, `python3`, `python`, and `/usr/bin/python`; the first working interpreter wins. SageMath requires a local SageMath installation.
- **SymPy discovery**: probe `import sympy` against the Settings override first, then `python3`, `python`, and `/usr/bin/python`; the first working interpreter wins. SymPy requires only a local Python that can import SymPy. SciPy in that same interpreter is optional and supplies runtime `#name` physical constants and the constants catalog. Without SciPy, `#name` evaluation gives a friendly error stating that SciPy (`scipy.constants`) could not be imported, the worker survives, and the 12 static Sage mathematical constants remain listed and usable; the catalog instead shows an unavailable message naming the configured SymPy Python.
- Capability checks run before worker dispatch. Unsupported SymPy input fails with a positioned diagnostic such as `unsupported by SymPy backend: plots; select SageMath in Settings for plots.` or `unsupported by SymPy backend: units and conversions; select SageMath in Settings for units and conversions.` The worker is not called for rejected input.
- **SymPy limitations**: units and conversions (`5 m`, `unit(...)`, `to`), plots and the Plot next step, raw `sage:` code, ODE and PDE shorthand/`ode`, Laplace/Fourier transforms, probability distributions, list statistics (`mean`, `variance`, `stddev`), `steps(...)` walkthroughs and Show steps, and statistical-mechanics helpers are unavailable on SymPy. ODE, PDE, transform, and step features run inside the SageMath backend even when that Sage worker uses SymPy libraries internally; they do not run on the separate SymPy backend.
- **Constants across backends**: both backends support the friendly built-in mathematical constant names; SymPy maps `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, and `log2` to SymPy constants and uses mpmath values at default precision where available for `khinchin`, `glaisher`, `twinprime`, and `mertens`. Physical `#name` constants use SciPy from the active backend's Python and are scalar approximate values. Unit-bearing physical constants compose with unit conversions only on SageMath; on SymPy, units are unavailable and `#name` values are scalar approximate floats with no unit metadata.
- **Persisted history and settings**: `history.json` entries store a `backend` field (legacy entries default to SageMath); `settings.json` stores `backend` plus optional `sage_python` and `sympy_python` overrides. Missing or corrupt files fall back to defaults without failing startup.
- **Offline behavior**: backend probing, worker execution, constants loading, capability metadata, and manifest loading are local. No network request is made at runtime.
- **TOML manifests**: `src/cas/manifest.rs` provides a pure, offline TOML manifest schema (`schema_version = 1`; tables `[backend]`, `[discovery]`, `[worker]`, `[capabilities]`, `[syntax]`) with built-in `src/cas/manifests/sage.toml` and `src/cas/manifests/sympy.toml` examples, strict unknown-key rejection, line/column diagnostics, and manifest-driven lowering. Manifest lowering is a pure integration seam, not the default app runtime yet; the app uses the existing Sage and SymPy lowering paths. Full dynamic backend loading and dropdown/discovery UI remains issue #94.

## Sage equivalents

- SageMath friendly input lowers to Sage calls shown in Help and copied with `Copy Sage`.
- SymPy friendly input lowers to explicit SymPy function and constructor calls copied with `Copy SymPy`; for example `x^2 + 1` becomes `x**2+1` and `int 0..1 x^2 dx` becomes `integrate(x**2, var('x'), 0, 1)`.
- Raw `sage: <code>` input sends Sage code directly to the SageMath worker; SymPy does not accept raw backend code.
- The architecture is recorded in `docs/adr/0001-multiple-cas-backends.md`.

## Pitfalls and diagnostics

- Do not select SymPy and expect units, plots, raw Sage, ODE/PDE, transforms, distributions, statistics, statistical mechanics, or `steps(...)` to run; select SageMath in Settings for those features.
- Switching backend cancels pending calculations (they display `Cancelled`), keeps completed history and selection, and clears replay warnings. It does not replay old history or transfer session variables into the new backend.
- Changing an inactive backend's interpreter override persists the value for the next time that backend is selected; Save restarts the worker only when the active backend or the active backend's interpreter override changes.
- A background worker crash or error marks the status pill with `<backend> error — check Settings`; missing interpreters or spawn failures show `<backend> not found — check Settings`. Open the tooltip or Settings for the full diagnostic.
- `SymPy` physical constants are approximate floats without unit composition; `#hbar * #c to eV nm` requires SageMath. Missing SciPy keeps static mathematical constants usable and shows an unavailable state with Retry in the constants catalog.
- `Copy Sage` and `Copy SymPy` copy the entry's own backend code; an older history entry keeps its provenance badge and label after a backend switch.
- The TOML manifests describe backend metadata and a lowering seam only; editing a manifest does not dynamically load a new backend into the running app in this release (#94).

## Examples

Evaluate an expression that works on either backend:

```localcas
2x + 3
```

Evaluate an indefinite integral supported by both backends:

```localcas
int x^2 dx
```

Solve a quadratic explicitly:

```localcas
solve(x^2 - 5x + 6 = 0, x)
```
