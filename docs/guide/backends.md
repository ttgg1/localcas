# CAS backends

Localcas runs friendly math in one active local CAS backend process. SageMath is the default backend and supports every localcas feature. SymPy is a second local backend that supports a documented subset of features and reports clear diagnostics for unavailable feature families. Maxima is a third local backend that supports a smaller documented subset (symbolic/numeric work, calculus, matrices, solve, complex numbers, combinatorics, assignments, and replay) and rejects unavailable families before worker dispatch. Qalculate! is a fourth local backend with a calculator-focused documented subset (symbolic/numeric evaluation, exact rationals, calculus, single-equation solve, complex numbers, combinatorics, units and conversions, curated physical constants, assignments, and replay) and rejects unavailable families before worker dispatch. PARI/GP is a fifth local backend with an exact-arithmetic and algebraic documented subset (symbolic polynomial/rational evaluation, exact rationals, factor and number theory, matrices, complex numbers, combinatorics, assignments, and replay) and rejects unavailable families before worker dispatch. GNU Octave is a sixth local backend declared by the built-in manifest engine with a numeric/matrix/vector/complex documented subset (numeric evaluation, matrices, vectors, complex numbers, session assignments, and replay) and rejects unavailable families before worker dispatch. Julia is a seventh local backend declared by the built-in manifest engine with a numeric/exact-rational/matrix/vector/complex/combinatorics documented subset (numeric evaluation, exact rationals, matrices, vectors, complex numbers, combinatorics, session assignments, and replay) using only base Julia stdlib with no package installs, and rejects unavailable families before worker dispatch. All seven built-in backends are offline and use no network access. Localcas also loads user-defined TOML backend manifests from `$XDG_CONFIG_HOME/localcas/manifests` (usually `~/.config/localcas/manifests`), so a local backend can be added with a schema v2 TOML manifest plus an optional script in the same directory without Rust changes.

## Canonical syntax

- Open **Settings** (`Ctrl+,` or the **Settings** button), choose a **CAS backend** from the **CAS backend dropdown** (`SageMath (default)`, `SymPy`, `Maxima`, `Qalculate!`, `PARI/GP`, `GNU Octave`, `Julia`, or a loaded user-manifest backend), then press **Save**. Save applies a backend change or an active override change and restarts or switches the worker; **Cancel** discards the drafts. User-manifest backends appear after the seven built-ins sorted by manifest file name, with one override field per manifest.
- The **CAS backend dropdown** lists all registered backend entries in registry order. Each option is `label — status`, where status is `Checking…`, `Available`, the discovered version string (for example `Maxima — Maxima 5.50.0`), or `Unavailable`; `SageMath (default)` keeps its default label. Hovering an option shows its full detail or actionable error, and a selected detail line below the dropdown shows `version — detail`, `Available — detail`, `Unavailable — <error>`, or `Checking…`. The inline hint reads `Auto-detected at startup; Refresh re-probes; overrides take precedence.`, and the **Refresh** button re-probes all registered backends using the current draft overrides.
- Backend discovery runs automatically at startup, whenever Settings opens, and on **Refresh**. It probes each loaded manifest's declared `[discovery]` rules through bounded, argv-only, no-shell, offline checks (Python probes use a fixed `5` s timeout; target validation uses `[discovery.target].probe_timeout_secs`, default `5` s). Discovery never spawns a worker, changes history or selection, issues bridge requests, or touches the network; only the latest generation and draft key are accepted, so stale results are discarded. Settings overrides take precedence over environment fallbacks and default candidates. Editing an override invalidates that entry's cached status and shows `Checking…`; no probe launches per keystroke, and the latest override is probed on the next Settings open, **Refresh**, or Save/restart. The active backend's row uses live worker status when the draft override matches the saved override; other rows and edited drafts use the discovery cache.
- The manifest registry loads only at startup. **Refresh** re-probes existing loaded entries only; it never reloads manifests or discovers new manifests. Newly added or edited user manifests require restart, after which they appear automatically in the **CAS backend dropdown**.
- Unavailable entries remain selectable and persistable, and Save reports a clean unavailable error. Unknown valid custom ids (for example a removed manifest) show their raw id as `id — Unavailable` plus a warning and actionable detail, stay persisted, and remain readable in history and provenance badges. A custom manifest's `python_probe` without a target reports `Available` with no version and interpreter detail; `direct` without a target reports `Available` with detail `No discovery probe declared`; target validation reports its discovered version and target detail.
- Set **Sage Python interpreter** for SageMath, **SymPy Python interpreter** for SymPy, **Maxima executable** for Maxima, **Qalculate! executable** for Qalculate!, **PARI/GP executable** for PARI/GP, **GNU Octave executable** for GNU Octave, **Julia executable** for Julia, or a custom manifest's override field, or leave the field blank to auto-detect. Custom manifest override labels and behavior follow discovery: with `[discovery.target]`, the field overrides the validated target executable (blank falls back to `discovery.target.program_env`); in `python_probe` mode without a target, the field overrides the Python interpreter probe candidate (blank falls back to `override_env` when declared); `direct` discovery without a target has no executable override field and clears any stale persisted value on Save. Settings overrides take precedence over environment fallbacks and default candidates; editing an override invalidates that backend's cached discovery status until the next Settings open, **Refresh**, or Save/restart. A custom manifest's `override_env` is honored only as the Python fallback in `python_probe` without a target or must match `discovery.target.program_env` when a target is declared; it is rejected for direct discovery without a target. Persisted settings use `backend` plus `backend_overrides` keyed by each manifest's `override_key` (for example `sage_python`, `sympy_python`, `maxima_path`, `qalc_path`, `gp_path`, `octave_path` for GNU Octave, `julia_path` for Julia, or a custom key); legacy fields and missing backend values default to SageMath, while valid unknown custom backend ids stay persisted and report a clean unavailable error until their manifest is loaded. When **Maxima executable** is blank, `LOCALCAS_MAXIMA_PATH` is also honored; when **Qalculate! executable** is blank, `LOCALCAS_QALC_PATH` is also honored; when **PARI/GP executable** is blank, `LOCALCAS_GP_PATH` is also honored; when **GNU Octave executable** is blank, `LOCALCAS_OCTAVE_PATH` is also honored; when **Julia executable** is blank, `LOCALCAS_JULIA_PATH` is also honored.
- The header status pill shows the active backend state: `Starting…`, `Restarting…`, `● SageMath <version>`, `● SymPy <version>`, `● Maxima <version>`, `● Qalculate! <version>`, `● PARI/GP <version>`, `● GNU Octave <version>`, `● Julia <version>`, or `● <custom display name> <version>` (for example `● SageMath 10.10`, `● Maxima 5.50.0`, `● Qalculate! 5.13.1`, `● PARI/GP 2.19.1`, `● GNU Octave 11.3.0`, or `● Julia 1.12.3`), `SageMath not found — check Settings`, `SymPy not found — check Settings`, `Maxima not found — check Settings`, `Qalculate! not found — check Settings`, `PARI/GP not found — check Settings`, `GNU Octave not found — check Settings`, or `Julia not found — check Settings` for discovery/missing-interpreter failures (PARI/GP spawn failures report `PARI/GP error — check Settings`; GNU Octave spawn failures report `GNU Octave error — check Settings`; Julia spawn failures report `Julia error — check Settings`), or `SageMath error — check Settings`, `SymPy error — check Settings`, `Maxima error — check Settings`, `Qalculate! error — check Settings`, `PARI/GP error — check Settings`, `GNU Octave error — check Settings`, or `Julia error — check Settings` for other errors. Unavailable/removed custom backends use their raw id with `error — check Settings`. Error status pills are focusable/clickable (`Role::Button`) and open Settings by click, Enter, or Space with full error details in the tooltip, accessibility description, and Settings; non-error status pills remain non-actionable `Role::Status` text. Header settings/manifest/replay notices wrap below the top header row, and replay warnings show `⚠ Warning:` severity with wrapped detail and a focusable `Dismiss` button.
- Settings shows the active status, `Active: <status>`, `Save switches the active backend to <backend>.` when the draft differs from the active backend, and a capability summary: SageMath reports that all localcas features are supported; SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia list supported and unavailable feature families; custom backends list the capability booleans declared by their manifest. The **CAS backend dropdown**, its selected detail line, and its hover tooltips show discovery availability, discovered versions, or actionable errors; the active backend row reflects live worker status when the draft override matches the saved override.
- Switch backends in Settings with **Save**. Switching shuts down the old worker, cancels pending entries, preserves completed history and selection, clears stale replay warnings and runtime constants, resets the runtime constants catalog while the new backend loads (SageMath and SymPy keep the 12 static Sage mathematical constants usable; Qalculate! installs its built-in Qalculate! catalog ready with no Sage or SciPy rows; Maxima, PARI/GP, GNU Octave, and Julia show unavailable notes with no rows; an `inline` or `external` custom catalog installs its manifest-defined constants ready; a `none` custom catalog shows a capability-aware unavailable note), and re-lowers the live preview.
- History entries keep their producing backend as provenance across switches: badges show `SageMath`, `SymPy`, `Maxima`, `Qalculate!`, `PARI/GP`, `GNU Octave`, `Julia`, or a custom manifest's display name (raw custom id when unavailable), copy actions show `Copy Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, `Copy Julia`, or `Copy <custom code_label>` (raw custom id fallback when unavailable), and Desk history tooltips show `Sage:` (SageMath), `Qalculate! code:` (Qalculate!), or `<code_label> code:` otherwise (`SymPy code:`, `Maxima code:`, `PARI/GP code:`, `Octave code:`, `Julia code:`, or `<custom code_label> code:`, falling back to the raw custom id when unavailable). Completed history is never replayed into another backend, and old session variables do not transfer.
- SageMath supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, matrices, solving equations, ODE solving, PDE solving, vectors, complex numbers, combinatorics, probability distributions, statistics, integral transforms, units and conversions, physical constants catalog, plots, raw backend code, session assignments, session replay after cancel or restart, advanced Sage-only helpers.
- SymPy supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, matrices, solving equations, vectors, complex numbers, combinatorics, physical constants catalog, session assignments, session replay after cancel or restart.
- SymPy does not support: ODE solving, PDE solving, probability distributions, statistics, integral transforms, units and conversions, plots, raw backend code, advanced Sage-only helpers.
- Maxima supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, matrices, solving equations, complex numbers, combinatorics, session assignments, session replay after cancel or restart.
- Maxima does not support: ODE solving, PDE solving, vectors, probability distributions, statistics, integral transforms, units and conversions, physical constants catalog, plots, raw backend code, advanced Sage-only helpers.
- Qalculate supports: symbolic evaluation, numeric evaluation, exact rationals, calculus, solving equations, complex numbers, combinatorics, units and conversions, physical constants catalog, session assignments, session replay after cancel or restart.
- Qalculate does not support: matrices, ODE solving, PDE solving, vectors, probability distributions, statistics, integral transforms, plots, raw backend code, advanced Sage-only helpers.
- PARI/GP supports: symbolic evaluation, numeric evaluation, exact rationals, matrices, complex numbers, combinatorics, session assignments, session replay after cancel or restart.
- PARI/GP does not support: calculus, solving equations, ODE solving, PDE solving, vectors, probability distributions, statistics, integral transforms, units and conversions, physical constants catalog, plots, raw backend code, advanced Sage-only helpers.
- GNU Octave supports: numeric evaluation, matrices, vectors, complex numbers, session assignments, session replay after cancel or restart.
- GNU Octave does not support: symbolic evaluation, exact rationals, calculus, solving equations, ODE solving, PDE solving, combinatorics, probability distributions, statistics, integral transforms, units and conversions, physical constants catalog, plots, raw backend code, advanced Sage-only helpers.
- Julia supports: numeric evaluation, exact rationals, matrices, vectors, complex numbers, combinatorics, session assignments, session replay after cancel or restart.
- Julia does not support: symbolic evaluation, calculus, solving equations, ODE solving, PDE solving, probability distributions, statistics, integral transforms, units and conversions, physical constants catalog, plots, raw backend code, advanced Sage-only helpers.

## Alternatives and assumptions

- **SageMath discovery**: probe `import sage.all; from sage.repl.preparse import preparse` against the Settings override first, then `sage -python`, `python3`, `python`, and `/usr/bin/python`; the first working interpreter wins. SageMath requires a local SageMath installation.
- **SymPy discovery**: probe `import sympy` against the Settings override first, then `python3`, `python`, and `/usr/bin/python`; the first working interpreter wins. SymPy requires only a local Python that can import SymPy. SciPy in that same interpreter is optional and supplies runtime `#name` physical constants and the constants catalog. Without SciPy, `#name` evaluation gives a friendly error stating that SciPy (`scipy.constants`) could not be imported, the worker survives, and the 12 static Sage mathematical constants remain listed and usable; the catalog instead shows an unavailable message naming the configured SymPy Python.
- **Maxima discovery**: validate the **Maxima executable** override (or `LOCALCAS_MAXIMA_PATH`) with `maxima --version`; otherwise try `maxima` and `/usr/bin/maxima`. Then find a Python 3 proxy interpreter from `python3`, `python`, and `/usr/bin/python`. Maxima requires a local Maxima executable and Python 3; the worker runs a persistent local Maxima process behind a Python proxy. The executable validation is declared by the built-in manifest's `[discovery.target]` metadata (`program_candidates`, `version_args`, `version_env`, `missing_error`, and `override_error`), not hardcoded Rust hooks. Missing or invalid discovery reports `Maxima not found — check Settings` in the status pill with full install-or-override details in the tooltip and Settings.
- **Qalculate! discovery**: validate the **Qalculate! executable** override (or `LOCALCAS_QALC_PATH`) with `qalc --version`; otherwise try `qalc` and `/usr/bin/qalc`. Then find a Python 3 proxy interpreter from `python3`, `python`, and `/usr/bin/python`. Qalculate! requires a local `qalc` executable and Python 3; the worker is a stdlib Python 3 proxy that runs one-shot `qalc` invocations with deterministic flags (including `fractions exact`), isolated temporary `HOME`/XDG configuration directories, and ordered silent assignment preludes loaded with `-f`. Missing or invalid discovery reports `Qalculate! not found — check Settings` in the status pill; a missing executable error includes `failed to find a Qalculate! interpreter`, with full details in the tooltip and Settings. `LOCALCAS_QALC_PATH` and `LOCALCAS_QALC_VERSION` pass the validated executable and version label to the proxy. Executable validation is manifest `[discovery.target]` data.
- **PARI/GP discovery**: validate the **PARI/GP executable** override (or `LOCALCAS_GP_PATH`) with `gp --version`; otherwise try `gp` and `/usr/bin/gp`. The version banner (printed on stderr as `GP/PARI CALCULATOR Version <version>`) is shown as `PARI/GP <version>`. Then find a Python 3 proxy interpreter from `python3`, `python`, and `/usr/bin/python`. PARI/GP requires a local `gp` executable and Python 3; the worker is a stdlib Python 3 proxy that owns a persistent `gp -f -q` REPL child process in an isolated temporary `HOME` with `LC_ALL=C`. `LOCALCAS_GP_PATH` and `LOCALCAS_GP_VERSION` pass the validated executable and version label to the proxy; `LOCALCAS_GP_TIMEOUT_MS` overrides the per-evaluation timeout (default `5000` ms). Missing or invalid discovery reports `PARI/GP not found — check Settings` in the status pill; a missing executable error includes `failed to find a PARI/GP interpreter`, with full details in the tooltip and Settings. Executable validation is manifest `[discovery.target]` data.
- **GNU Octave discovery**: validate the **GNU Octave executable** override (or `LOCALCAS_OCTAVE_PATH`) with `octave-cli --version`; otherwise try `octave-cli` and `/usr/bin/octave-cli`. The `GNU Octave` version marker (stdout) is shown as `GNU Octave <version>` (for example `GNU Octave 11.3.0`). Then find a Python 3 proxy interpreter from `python3`, `python`, and `/usr/bin/python`. GNU Octave requires a local `octave-cli` executable and Python 3; the worker is a stdlib Python 3 proxy declared by `src/cas/manifests/octave.toml` and embedded as `src/cas/worker/octave_worker.py`, owning a persistent `octave-cli --quiet --no-init-all --no-history --no-line-editing` child process and never shells out to SymPy. `LOCALCAS_OCTAVE_PATH` and `LOCALCAS_OCTAVE_VERSION` pass the validated executable and version label to the proxy; `LOCALCAS_OCTAVE_TIMEOUT_MS` overrides the per-evaluation timeout (default `5000` ms) with kill/restart and assignment replay. Missing or invalid discovery reports `GNU Octave not found — check Settings` in the status pill; a missing executable error includes `failed to find a GNU Octave interpreter`, with full details in the tooltip and Settings. Executable validation is manifest `[discovery.target]` data.
- **Julia discovery**: validate the **Julia executable** override (or `LOCALCAS_JULIA_PATH`) with `julia --version`; otherwise try `julia` and `/usr/bin/julia`. The lowercase `julia` version marker (stdout) is shown as `Julia <version>` (for example `Julia 1.12.3`). Then find a Python 3 proxy interpreter from `python3`, `python`, and `/usr/bin/python`. Julia requires a local `julia` executable and Python 3; the worker is a stdlib Python 3 proxy declared by `src/cas/manifests/julia.toml` and embedded as `src/cas/worker/julia_worker.py`, owning a persistent `julia --startup-file=no --history-file=no --quiet --color=no` child process with base Julia stdlib only (`LinearAlgebra`, `Base64`), no package installs, no SymPy/Sage shelling, and no network access. `LOCALCAS_JULIA_PATH` and `LOCALCAS_JULIA_VERSION` pass the validated executable and version label to the proxy; `LOCALCAS_JULIA_TIMEOUT_MS` overrides the per-evaluation timeout (default `5000` ms) with kill/restart and assignment replay. Missing or invalid discovery reports `Julia not found — check Settings` in the status pill; a missing executable error includes `failed to find a Julia interpreter`, with full details in the tooltip and Settings. Executable validation is manifest `[discovery.target]` data.
- Capability checks run before worker dispatch. Unsupported input fails with a positioned diagnostic such as `unsupported by SymPy backend: plots; select SageMath in Settings for plots.`, `unsupported by Maxima backend: plots; select SageMath in Settings for plots.`, `unsupported by Qalculate! backend: plots; select SageMath in Settings for plots.`, `unsupported by PARI/GP backend: plots; select SageMath in Settings for plots.`, `unsupported by GNU Octave backend: plots; select SageMath in Settings for plots.`, `unsupported by Julia backend: plots; select SageMath in Settings for plots.`, or `unsupported by Maxima backend: units and conversions; select SageMath in Settings for units and conversions.` Custom manifests use their manifest display name and affect only the same generic capability gating. The worker is not called for rejected input.
- Usage-ranked completion suggestions derive from Help metadata and share the same capability/manifest classification (no backend-specific completion UI branches): unsupported commands, functions, constants, and units are withheld while unknown entries stay visible; dedicated `#` and unit/conversion pickers remain capability-aware and stale-free; learned usage never restores hidden rows or crosses a context tier. Accepted usage persists locally in `$XDG_CONFIG_HOME/localcas/usage.json` and can be cleared with **Reset completion usage** in Settings; suggestion ranking, filtering, skeletons, and reset make no worker or network calls and never auto-evaluate input.
- **Function Inspect support**: the Inspect view (`inspect(expr)` or result-card **Inspect**) is SageMath-richest and SymPy-supported for its symbolic subset (forms with per-form status, derivatives, series, real/complex roots with approximate brackets/sign changes, real stationary extrema, finite limits/asymptotes, polynomial anatomy, notable values, optional calculus extras); numeric approximations/integrals are labelled numeric (per-result provenance). Formulas in the Inspect view and its full plot window are typeset through the shared math renderer (unparseable or unrasterizable formulas fall back to monospace) while Copy and parse-validated Insert actions remain, and the Inspect window and its full plot window use a framed header and styled grouped section cards. SymPy reports plots as unsupported with a SageMath note, and Maxima, Qalculate!, PARI/GP, GNU Octave, Julia, and custom backends show the local overview plus explicit per-section unsupported notes and unsupported/not-computed provenance without stale or guessed output or an extra worker request. Both workers share `src/cas/worker/inspect_common.py` for limit classification, stationary classification, root brackets/sign changes, and explicit Not computed gaps for unimplemented extended analyses.
- **SymPy limitations**: units and conversions (`5 m`, `unit(...)`, `to`), plots and the Plot next step, raw `sage:` code, ODE and PDE shorthand/`ode`, Laplace/Fourier transforms, probability distributions, list statistics (`mean`, `variance`, `stddev`), `steps(...)` walkthroughs and Show steps, and statistical-mechanics helpers are unavailable on SymPy. ODE, PDE, transform, and step features run inside the SageMath backend even when that Sage worker uses SymPy libraries internally; they do not run on the separate SymPy backend.
- **Maxima limitations**: Maxima supports ordinary arithmetic and exact rationals, symbolic simplification/factoring/expansion, `approx`, calculus (`int`, `d/dx`, `lim`, `sum`, `prod`, `taylor` with an explicit expansion variable, `nint`, `find_root`), matrices and solve, complex numbers and phasors, combinatorics, session assignments, symbolic constants, and replay after cancel/restart. Maxima does not support ODEs, PDEs, vectors and vector calculus, probability distributions, list statistics, statistical mechanics, Laplace/Fourier transforms, units and conversions, physical constants or the constants catalog, plots and the Plot next step, raw backend code, `steps(...)`, `nsolve`, or other advanced Sage-only helpers. Named Sage constants (`golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`) are unavailable on Maxima; basic `pi`, `e`, `i`/`I`, and `inf` map to Maxima `%pi`, `%e`, `%i`, and `inf`. Select SageMath in Settings for unavailable features.
- **Qalculate! limitations**: Qalculate! supports ordinary arithmetic, symbolic/numeric evaluation, exact rationals (`fractions exact`; `5 m to ft` renders `(6250/381) ft`), `simplify`/`expand` (lowered to the expression because Qalculate auto-simplifies), calculus (`int`/`d/dx`, `sum`, `prod`, indefinite and definite `integrate`), single-equation solve and single-unknown top-level `==` auto-solve, complex numbers and phasors, combinatorics and factorials, units and conversions (including affine `degC`/`degF` temperatures, gauss `G`, `to base`, unit pickers, and **Convert to…**), the curated built-in physical-constants catalog, session assignments, and replay after cancel/restart. It does not support matrices, vectors and vector calculus, plots and the Plot next step, raw backend code (`sage:`), ODEs, PDEs, probability distributions, list statistics, statistical mechanics, Laplace/Fourier transforms, `steps(...)`/Show steps, `nsolve`, or other advanced helpers or unknown functions. `approx(...)`, `factor(...)`, `limit`, `taylor`, `nint`, `find_root`, symbolic constant declarations (`phi = const`), solve systems/equation lists/variable lists, and other unsupported forms are rejected before worker dispatch with Qalculate! diagnostics naming SageMath in Settings. Free and bound symbolic variables are limited to `x`, `y`, `z`, and `n`; free identifiers colliding with Qalculate! units (including prefixed spellings), physical constants, or functions are rejected in lowering before worker dispatch, while other non-colliding names must be assigned first and assignments share a global namespace. Named Sage constants other than `pi`, `e`, `i`/`I`, `golden_ratio`, `catalan`, and `inf`/`oo`/`infinity` are unavailable on Qalculate!. Finite sums and products evaluate on Qalculate!, while an infinite upper limit such as `sum 1/n^2, n=1..inf` lowers to `sum(1/n^2, 1, infinity, n)` and returns the unevaluated symbolic sum `sum(1/n^2,1,+infinity)` rather than a numeric value; ambiguous `integrate`/`sum`/`prod` call forms whose second and fourth arguments are both bound variables are rejected with a Qalculate! diagnostic. Select SageMath in Settings for unavailable features.
- **PARI/GP limitations**: PARI/GP supports ordinary arithmetic and exact rationals, arbitrary integers, symbolic polynomial/rational algebra (`simplify`, `expand`, `factor`, `subst`, polynomial functions), factor and number theory (`factor`, `gcd`, `lcm`, `mod`, `isprime`, `nextprime`, `precprime`, `prime`, `primepi`, `eulerphi`, `numdiv`, `moebius`, `valuation`, `polresultant`, `poldegree`, `polcoeff`, `pollead`, `polroots`), matrices (`det`, `transpose`, `inverse`, `rank`, `trace`, `charpoly`, `eigenvalues`), complex numbers and numeric phasors, combinatorics and factorials (`binom`, `choose`, `factorial`, `n!`, `multinomial`, `perm`, `arrangements`, `falling_factorial`, `rising_factorial`, `gamma`), built-in constants `pi`/`π` (GP `Pi`), `e` (GP `exp(1)`), `i`/`I` (GP `I`), and `inf`/`oo`/`infinity` (GP `oo`), session assignments, and replay after cancel/restart. `rref` and `eigenvectors` are not implemented and produce a PARI/GP diagnostic; matrix literals and `det`/`inverse`/`eigenvalues`/`transpose` next steps work, while all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) and **Convert to…** are hidden. It does not support calculus (including `approx`, `nint`, `find_root`, `taylor`, `sum`, `prod`, `int`, `diff`, `lim`), solving equations (`solve`, `nsolve`, top-level `==` auto-solve, equation lists), ODEs, PDEs, vectors and vector calculus, probability distributions, list statistics, statistical mechanics, Laplace/Fourier transforms, units and conversions, physical constants or the constants catalog, plots, raw backend code (`sage:`), advanced helpers, symbolic constant declarations (`phi = const`), or named Sage constants (`golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`). Unsupported forms fail before worker dispatch with PARI/GP diagnostics naming SageMath in Settings. Symbolic transcendental calls (`sin(x)`, `exp(x)`, `log(x)`, `sqrt(x)`, and related functions with symbolic arguments) are rejected because GP returns truncated series; numeric or constant arguments remain supported, while `cot`, `sec`, `csc`, and `erf` are unavailable. Free identifiers are ASCII GP identifiers that cannot collide with GP keywords, functions, worker helpers, or reserved names; assignments use `=` and GP equality metadata uses `==`. GP output is normalized before display: direct `factor(...)` expressions normalize factor matrices to products (for example `factor(12)` → `2^2 * 3` and `factor(1)` → `1`), while factor assignments keep GP matrix text so display and later variable reads match (composites such as `2*factor(12)` are not rewritten); `Mat(...)`/`~`/`0.E-...*I`/`O(...)` leaks are stripped, `Mod(...)` displays as `a mod m`, 38-digit reals are shortened, and errors are structured `PARI/GP error (...)` or `PARI/GP syntax error: ...` messages while the worker survives. `LOCALCAS_GP_TIMEOUT_MS` controls the per-evaluation timeout (default `5000` ms); timeouts or unexpected `gp` exits kill and restart `gp`, replay recorded assignments in order, and return structured `Timeout`/`PARI/GP error` messages. PARI/GP has no physical constants or catalog entries: the Constants tab shows `Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows and the `#` picker stays empty with a capability note. Select SageMath in Settings for unavailable features.
- **GNU Octave limitations**: GNU Octave supports ordinary numeric arithmetic (integer/float/division), matrices (`[1, 2; 3, 4]`, `det`, `transpose`, `inverse`/`inv`, `rank`, `trace`, `rref`, `eigenvalues`/`eig`), column vectors lowered with `transpose([...])`, `dot(u, v)`/`cross`/`norm`, complex numbers and phasors (`i`/`I` lower to `1i`; `conj`, `real`, `imag`, `arg`, `polar`, `rect`), session assignments, and replay after cancel/restart. It does not support symbolic evaluation (`phi = const`), exact rationals, calculus (`int`, `d/dx`, limits, sums/products, Taylor, `nint`), solving equations (`solve`, `nsolve`, `find_root`, top-level `==` auto-solve), ODE solving, PDE solving, combinatorics (`5!`, `factorial`, `binom`), probability distributions, statistics, integral transforms, units and conversions (`5 m`, `unit(...)`, `to`), physical constants catalog (`#name`), plots, raw backend code (`octave:` is a reserved prefix but raw code is rejected), or advanced Sage-only helpers (`steps(...)`, statistical-mechanics helpers). Unsupported forms fail before worker dispatch with GNU Octave diagnostics naming SageMath in Settings; unmapped functions (`eigenvectors`, `charpoly`, `approx`, `simplify`, `factor`, `expand`, and unknown names) fail in lowering with `unsupported by GNU Octave backend: function ... is not mapped`, binary `log(x, base)`/`ln(x, base)` are rejected because Octave `log` is unary, and vector calculus commands (`grad`, `div`, `curl`, `laplacian`) are unmapped. Friendly `2x + 3` lowers to `2*x+3`, `[1, 2, 3]` to `transpose([1, 2, 3])`, `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` to `[1, 2; 3, 4]`, `det([1, 2; 3, 4])` to `det([1, 2; 3, 4])`, `inverse(...)` to `inv(...)`, `eigenvalues(...)` to `eig(...)`, `polar(2, pi/3)` to `((2)*exp(1i*(pi/3)))`, and `rect(2, pi/3)` to `((2)*cos(pi/3)+1i*(2)*sin(pi/3))` (operands are parenthesized, so `polar(1 + 2, pi/3)` lowers to `((1+2)*exp(1i*(pi/3)))` and `rect(1 + 1, 0)` to `((1+1)*cos(0)+1i*(1+1)*sin(0))`). Matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`) remain; all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) and **Convert to…** are hidden. GNU Octave has no physical-constants catalog or units support: `#name` is rejected before worker dispatch, the Constants tab shows `Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty with the capability note. `LOCALCAS_OCTAVE_TIMEOUT_MS` controls the per-evaluation timeout (default `5000` ms); timeouts and unexpected `octave-cli` exits kill/restart the process group, replay recorded assignments in order, and return structured `Timeout`/`GNU Octave error` messages while the worker survives. `src/cas/manifests/octave.toml` is the built-in schema v2 manifest (`octave` id loaded as `BackendId::Custom("octave")`, display name `GNU Octave`, code label `Octave`, error label `GNU Octave error`, raw code label `raw Octave code`, thread prefix `octave`, override key `octave_path`, embedded worker script `src/cas/worker/octave_worker.py`, `lowering = "manifest"` through the generic manifest engine rather than `builtin_adapter`, and `[catalog] kind = "none"`). The generic manifest lowering capability extension permits numeric-only backends: expression/assignment and integer/division literals work with `numeric_evaluation` even when `symbolic_evaluation` and `exact_rationals` are false, while constant declarations still require `symbolic_evaluation`. There is no hardcoded `BackendId` variant, Settings branch, or per-backend Rust lowering module for GNU Octave. Select SageMath in Settings for unavailable features.
- **Julia limitations**: Julia supports ordinary numeric arithmetic, exact rationals (statically exact integer/rational arithmetic lowers `/` to `//`, so `1/3` displays `1/3` with `\frac{1}{3}` LaTeX; variables and decimals keep floating `/`), matrices (`[1, 2; 3, 4]` and nested literals lower to space-separated Julia `[1 2; 3 4]`; single-column matrices keep 2-D shape via Julia's `;;` separator, so `[1; 2; 3]` lowers to `[1; 2; 3;;]` and `[[1]]` to `[1;;]`; `det`, `transpose`, `inverse`/`inv`, `rank`, `trace`/`tr`, and `eigenvalues`/`eigvals` work), vectors (`[1, 2, 3]` with `dot`/`cross`/`norm`), complex numbers and phasors (`i`/`I` lower to `im`; `conj`, `real`, `imag`, `angle`, `polar`, `rect`), combinatorics (`factorial(5)`/`5!` lower to `factorial(big(5))`, `binom`/`choose` to `binomial(big(n), k)`; `gamma` is unmapped), session assignments, and replay after cancel/restart. It does not support symbolic evaluation (`phi = const`), calculus (`int`, `d/dx`, limits, sums/products, Taylor, `nint`), solving equations (`solve`, `nsolve`, `find_root`, top-level `==` auto-solve), ODE solving, PDE solving, probability distributions, statistics, integral transforms, units and conversions (`5 m`, `unit(...)`, `to`), physical constants catalog (`#name`), plots, raw backend code (`julia:` is a reserved prefix but raw code is rejected), or advanced Sage-only helpers (`steps(...)`, statistical-mechanics helpers). Unsupported forms fail before worker dispatch with Julia diagnostics naming SageMath in Settings; unmapped functions (`gamma`, `erf`, `rref`, `eigenvectors`, `charpoly`, `approx`, `simplify`, `factor`, `expand`, vector calculus commands, and unknown names) fail in lowering with `unsupported by Julia backend: function ... is not mapped`, and binary `log(x, base)`/`ln(x, base)` are rejected because the manifest maps unary `log(x)` only. Friendly `2x + 3` lowers to `2*x+3`, `1/3` to `1//3`, `[1, 2, 3]` to `[1, 2, 3]`, `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` to `[1 2; 3 4]`, `det([1,2;3,4])` to `det([1 2; 3 4])`, `inverse(...)` to `inv(...)`, `eigenvalues(...)` to `eigvals(...)`, `trace(...)` to `tr(...)`, `polar(2, pi/3)` to `((2)*exp(im*(pi/3)))`, `rect(2, pi/3)` to `((2)*cos(pi/3)+im*(2)*sin(pi/3))`, and `factorial(5)`/`5!` to `factorial(big(5))` (operands are parenthesized, so `polar(1 + 2, pi/3)` lowers to `((1+2)*exp(im*(pi/3)))` and `rect(1 + 1, 0)` to `((1+1)*cos(0)+im*(1+1)*sin(0))`). Matrix next steps (`det`/`inverse`/`eigenvalues`/`transpose`) remain; all scalar next steps (Plot, Differentiate, Integrate, Solve = 0) and **Convert to…** are hidden. Julia has no physical-constants catalog or units support: `#name` is rejected before worker dispatch, the Constants tab shows `Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty with the capability note. `LOCALCAS_JULIA_TIMEOUT_MS` controls the per-evaluation timeout (default `5000` ms); the proxy's 60 s startup handshake timeout matches the manifest `startup_timeout_secs = 60`; timeouts and unexpected `julia` exits kill/restart the process group, replay recorded assignments in order, and return structured `Timeout`/`Julia error` messages while the worker survives. The stdlib Python 3 proxy runs base Julia stdlib only (`LinearAlgebra`, `Base64`) with `--startup-file=no --history-file=no --quiet --color=no`, preserves inherited `HOME`/`PATH`, forces `JULIA_LOAD_PATH=@stdlib`, `JULIA_NUM_THREADS=1`, and `JULIA_PKG_OFFLINE=true`, installs no packages, and makes no network access. `src/cas/manifests/julia.toml` is the built-in schema v2 manifest (`julia` id loaded as `BackendId::Custom("julia")`, display name `Julia`, code label `Julia`, error label `Julia error`, raw code label `raw Julia code`, thread prefix `julia`, override key `julia_path`, embedded worker script `src/cas/worker/julia_worker.py`, `lowering = "manifest"`, `exact_divide_operator = "//"`, and `[catalog] kind = "none"`). There is no hardcoded `BackendId` variant, Settings branch, or per-backend Rust lowering module for Julia. Select SageMath in Settings for unavailable features.
- **Constants across backends**: SageMath and SymPy support the friendly built-in mathematical constant names; SymPy maps `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, and `log2` to SymPy constants and uses mpmath values at default precision where available for `khinchin`, `glaisher`, `twinprime`, and `mertens`. Maxima supports basic `pi`, `e`, `i`/`I`, and `inf` only. Qalculate! supports `pi`, `e`, `i`/`I`, `golden_ratio` (Qalculate `golden`), `catalan`, and `inf`/`oo`/`infinity` (Qalculate `infinity`) and rejects other named Sage constants. Physical `#name` constants use SciPy from the active SageMath or SymPy Python and are scalar approximate values. Unit-bearing physical constants compose with unit conversions on SageMath and Qalculate!; on SymPy, units are unavailable and `#name` values are scalar approximate floats with no unit metadata. Qalculate! uses a curated built-in catalog (5 mathematical plus 19 physical constants) derived from the same metadata table as lowering with provenance `Qalculate! built-in catalog`, never shows stale Sage or SciPy rows, keeps it Ready across switches/restarts (bridge errors surface an Error status while retaining the catalog entries), and rejects `#Wien` and unknown constants in lowering. Maxima has no physical constants: `#name` input is rejected with an unsupported capability diagnostic, inline help and the `#` picker explain the limitation, and the Constants catalog shows a friendly unavailable note (`Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.`) with no rows. PARI/GP also has no physical constants or constants catalog: `#name` is rejected before worker dispatch, the Constants catalog shows `Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty with the capability note. GNU Octave also has no physical constants or constants catalog: `#name` is rejected before worker dispatch, the Constants catalog shows `Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty with the capability note. GNU Octave maps basic constants `pi`, `e` (`exp(1)`), `i`/`I` (`1i`), and `inf`/`oo`/`infinity` (`Inf`); named Sage constants are not mapped. Julia likewise has no physical constants or constants catalog: `#name` is rejected before worker dispatch, the Constants catalog shows `Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty with the capability note. Julia maps basic constants `pi`, `e` (`exp(1)`), `i`/`I` (`im`), and `inf`/`oo`/`infinity` (`Inf`); named Sage constants are not mapped. A custom manifest can declare `[catalog] kind = "inline"` with `[[catalog.constants]]` entries (`slug`, `token`, `title`, `description`, `value`, `aliases`, and optional `units`, `physical`, `latex`, `provenance`), and may also declare optional `category = "mathematical" | "physical"` consistent with `physical`; alternatively use `kind = "external"` with a relative `.json`/`.toml` metadata `path` confined to the manifest directory (256-entry/256 KiB limits, loaded purely at file/registry load, errors reported per manifest/file under `catalog.path`); both become static `ConstantSource::Manifest` rows in the browser, `#` picker, inline help, and quick fixes with the manifest display name as provenance. `kind = "worker"` loads the worker's runtime physical-constants catalog (SciPy constants on SageMath/SymPy), `kind = "qalculate"` uses the built-in Qalculate! catalog, and `kind = "none"` (the custom default) shows a capability-aware unavailable state with no stale rows.
- **Persisted history and settings**: `history.json` entries store a `backend` field (`sage`, `sympy`, `maxima`, `qalculate`, `pari_gp`, `octave`, `julia`, or a custom slug; legacy entries default to SageMath); `settings.json` stores `backend` plus `backend_overrides` keyed by each manifest's `override_key` (including `octave_path` for GNU Octave and `julia_path` for Julia, with legacy `sage_python`, `sympy_python`, `maxima_path`, `qalc_path`, and `gp_path` fields migrated). Missing or corrupt files fall back to defaults without failing startup; unknown valid custom ids stay persisted and display their raw id in history even when their manifest is removed.
- **Offline behavior**: backend probing, worker execution, constants loading, capability metadata, and manifest loading are local. No network request is made at runtime. Availability discovery uses bounded, argv-only, no-shell, offline checks; it never spawns a worker or changes history/selection. The manifest registry loads only at startup, so newly added or edited manifests require restart and **Refresh** re-probes existing loaded entries only.
- **TOML backend manifests (schema v2)**: `src/cas/manifest.rs` defines a strict offline TOML manifest schema (`schema_version = 2`) with canonical built-in examples `src/cas/manifests/sage.toml`, `src/cas/manifests/sympy.toml`, `src/cas/manifests/maxima.toml`, `src/cas/manifests/qalculate.toml`, `src/cas/manifests/pari_gp.toml`, `src/cas/manifests/octave.toml`, and `src/cas/manifests/julia.toml`. Tables are `[backend]` (`id`, `display_name`, `code_label`, `error_label`, `raw_code_label`, `thread_prefix`, `override_key`, optional `override_env`), `[discovery]` (`mode = "python_probe" | "direct"`, `probe`, `[[discovery.candidates]]`, error templates, optional `[discovery.target]` executable/version validation metadata with required `program_candidates`, `version_args`, `missing_error` and optional `version_marker`, `version_source` (default `"both"`), `program_env`, `version_env`, `override_error`, `command_label`), `[worker]` (`protocol = "json_lines" | "oneshot_cli"`, `startup_timeout_secs >= 1`, optional `args`/`env`/`spawn_error`, and exactly one of relative `embedded_script`, relative `embedded_scripts`, relative `external_script`, or non-empty `command` argv; `direct` discovery rejects embedded Python scripts), `[capabilities]` (all 21 `BackendFeature` booleans plus `cancellation_strategy`), optional `[catalog]` (`kind = "worker" | "none" | "inline" | "qalculate" | "external"` with inline `[[catalog.constants]]` or an external relative metadata `path`), and `[syntax]` (`lowering = "manifest" | "builtin_adapter"`, optional `adapter`, raw prefix/operators, assignment/constant/call/calculus/solve/matrix/vector/unit/conversion/plot/ODE/PDE/transform templates (including optional `matrix_column_template` for single-column matrices, falling back to `matrix_template`), and `[syntax.constants]`, `[syntax.functions]`, `[syntax.units]`, `[syntax.unit_aliases]`, optional `[syntax.unit_prefixes]`). Unit tables map unit tokens for lowering only; the exact offline unit catalog metadata (factors, dimensions, previews, aliases) remains built-in and manifests cannot declare a separate units catalog or external units file. Bounded manifest probes (`probe_manifest`) use the same `[discovery]` rules: `python_probe` without a target returns `Available` with no version and interpreter detail, `direct` without a target returns `Available` with detail `No discovery probe declared`, target validation returns the discovered version and target detail, and errors preserve the manifest's error templates.
- **When TOML alone suffices vs an adapter script**: TOML alone configures a local backend whose worker is an existing executable/CLI launched with `[worker] command`: either a process that already speaks the JSON-lines protocol or a stateless CLI used through `oneshot_cli` framing and output rules, with optional `[discovery.target]` validation. Write an adapter script referenced by `external_script` or `embedded_script` when the backend needs protocol translation, persistent session handling, custom result normalization (JSON-lines workers own text/LaTeX normalization), or runtime behavior the generic templates cannot express.
- **Add-a-backend TOML flow without Rust changes**: create `$XDG_CONFIG_HOME/localcas/manifests/<id>.toml` with a lowercase `[a-z0-9_]+` id, set `[discovery] mode = "direct"` or `python_probe` (`embedded_script`/`embedded_scripts` require `python_probe`; `direct` accepts `external_script` or `command`), choose one worker entry point (`external_script = "adapter.py"` or `embedded_script` relative to the manifest file, or `command` argv), enable the capability booleans your adapter implements, provide the required lowering templates, and optionally point `[catalog] kind = "inline"` at manifest constants. Put any referenced script in the same manifest directory and make external scripts executable. Restart localcas (manifests load only at startup; Refresh re-probes existing entries and does not reload or discover new manifests) and select the backend from the **CAS backend dropdown** in Settings; after restart the new entry appears automatically in the dropdown. Save persists its id and override key, spawning launches the generic worker, lowering uses the manifest `manifest` engine, evaluation/assignment/constants use the JSON-lines protocol, provenance uses manifest labels, and removing the manifest later leaves history readable and shows a clean unavailable error rather than panicking. User manifests cannot override built-in ids, duplicate another user id, or reuse another manifest's `override_key`; invalid files, reserved/duplicate ids, missing fields/templates, and override collisions are reported per file in the header/Settings/Help without blocking built-ins or other valid user manifests.
- **Schema v2 additions for direct targets, one-shot CLI workers, and external catalogs**: `[discovery.target]` is allowed in both `python_probe` and `direct` modes; besides the fields listed above it accepts optional `version_regex` (bounded dependency-free regex used for version extraction), `startup_error` (`{path}`/`{err}` probe-spawn template), and `probe_timeout_secs` (default `5`); runtime validates the target executable/version for direct discovery and binds `program_env`/`version_env` into the spawned worker environment. `[worker] protocol = "oneshot_cli"` declares a stateless one-process-per-evaluation CLI adapter: exactly one of relative `external_script` or `command` argv (no shell), required `input = "stdin" | "arg"` (`arg` requires `args_template` containing `{input}` exactly once), optional `args`, `env`, relative `working_dir`, `timeout_secs` (default `30`), `prelude` lines, `prelude_args` containing `{prelude_file}` (temp file written in a private temp dir and cleaned up), `line_endings = "lf" | "crlf" | "none"`, `output_framing = "whole_stdout" | "last_line" | "markers"` with distinct `begin_marker`/`end_marker`, `stderr_is_error` (default `true`), `error_exit_codes`, and bounded `[[worker.output_rules]]` (`trim`, `strip_prefix`, `strip_suffix`, `replace`, `regex_replace` with `$1` captures). One-shot manifests must set `session_assignments = false`, `replay = false`, `cancellation_strategy = "none"`, and cannot use `kind = "worker"` catalogs; timeout/cancel kills the process group and cleans temp files, and per-request failures return structured errors without losing backend readiness. `[catalog] kind = "external"` requires a relative `path` ending in `.json` or `.toml`, confined to the manifest directory after canonicalization, capped at 256 entries and 256 KiB, with entries using the same constant fields plus optional `category = "mathematical" | "physical"` consistent with `physical`; it is loaded purely at file/registry load into `ConstantSource::Manifest` rows (browser, picker, inline help, quick fixes) and errors report per manifest/file under `catalog.path`. `[catalog]` entries in both inline and external forms may also declare optional `category`, and external metadata never executes scripts or touches the network.
- **Structured plot data and interactive `egui_plot` window**: among built-in backends, only the SageMath worker emits structured plot data for friendly plot requests (`plot(...)` and prefix shorthand); built-in non-Sage backends have `plots = false` and reject plot input before dispatch, while custom JSON-lines workers with `plots = true` may optionally emit `plot_data`. Sage lowering handles single expressions and vector literals (`plot([sin(x), cos(x)], x=-5..5)` lowers to `plot([sin(x), cos(x)], (x, -5, 5), legend_label=["sin(x)", "cos(x)"])`); the worker extracts bounded series (`xdata`/`ydata`, cap 16 series and 20,000 points per series), filters/sanitizes non-finite points, applies `plot_params` overrides in an isolated plotting scope (never leaking into session assignments or replay), and still writes the PNG image. Structured data is cached atomically in `config_dir()/plot_data/<entry_id>.json` (schema version 1, data only, 32 MiB cap; missing/corrupt/wrong-version files are ignored on disk load after restart or when not already loaded in memory, while loaded data stays in memory and a successful resample rewrites the cache) and powers the separate interactive plot window opened by **Open interactive plot** for completed friendly plot entries; custom/legacy workers omitting optional `plot_data` and raw `sage:` plots fall back to legacy PNG result cards. The interactive plot window uses a framed header and styled grouped section cards for the range, parameter, series, view, and copy controls while keeping controls focusable and readable in narrow windows. Parameters are rediscovered locally from expression/bounds free variables (excluding plot variable, reserved constants/functions, and current session variable names), default to `1.0`, use an expanding `-5..=5` step `0.1` slider plus validated finite numeric text, debounce/coalesce resamples (~`180 ms`), discard stale responses, and show backend errors while hiding stale geometry. Copy summary/CSV/PNG-path actions are clipboard-only; existing PNG rendering, history `Outcome::Plot`, `Copy Sage`, and export behavior are unchanged.
- **External adapter protocol and normalization limits**: schema v2 workers speak the existing JSON-lines protocol unchanged with optional backwards-compatible plot fields: requests are `{"type":"ping","id":...}`, `{"type":"eval","id":...,"kind":"expression|assignment|plot|raw","code":...,"name":...}` (with `replay: true` on supervisor replay and optional `plot_params` on plot requests), and `{"type":"constants","id":...}`; replies are `{"type":"pong","id":...,"sage_version":"<display> <version>"}`, `{"type":"result","id":...,"ok":true,"latex":...,"text":...,"stdout":...,"stderr":...,"image_path":...}` with optional `plot_data` (`var`, optional `x_range`, finite series labels/expressions/points) or `{"type":"result","id":...,"ok":false,"error":{"kind":...,"message":...}}`, and `{"type":"constants","id":...,"ok":true,"available":false,"entries":[]}`. Startup uses the manifest `startup_timeout_secs` handshake timeout; `kill_and_replay` replays successful assignment/raw requests in order after crash/cancel. Schema v2 JSON-lines workers have no manifest result-normalization rules: external/embedded/command adapters must return already-normalized text/LaTeX and own any parsing or wrapper stripping; custom JSON-lines workers with `plots = true` may optionally emit `plot_data`, and custom plot workers that omit `plot_data` still work as legacy PNG-only plots. Declarative `oneshot_cli` workers use the generic framing/normalization rules above (and remain stateless: no session assignments or replay). The five core built-in manifests keep `lowering = "builtin_adapter"` with `adapter = "sage" | "sympy" | "maxima" | "qalculate" | "pari_gp"` as a documented transitional escape hatch for complex built-in quirks (arity-dependent rewrites, `block([var], ...)` localization, Qalculate!/PARI/GP identifier/unit/transcendental validation, proxy output normalization); validation restricts that mode to the matching built-in id. The built-in GNU Octave and Julia manifests use `lowering = "manifest"` through the generic template engine with the numeric-only capability extension (expression/assignment and integer/division literals allowed with `numeric_evaluation`, while constant declarations still require `symbolic_evaluation`), and custom manifests must also use `lowering = "manifest"`. Julia additionally declares optional `exact_divide_operator = "//"`, used only for statically exact integer/rational division when `exact_rationals` is enabled (decimals, calls, and variables keep `/`).
- **Security and errors**: manifest loading/validation is pure metadata and never runs scripts/processes or touches the network. Discovery probes (`probe_manifest`) are bounded, argv-only, no-shell, offline checks that never spawn workers or mutate history/selection; Python probes use a fixed `5` s timeout and target validation uses `probe_timeout_secs` (default `5`). Launch uses `std::process::Command` argv only with no shell interpolation. Validation rejects unknown keys, control characters in template sources/commands/args/env, and absolute or `./`/`..` script paths; runtime rejects symlink escapes outside the manifest directory, non-executable external scripts, empty/`.`/`..`/control command programs or arguments, and invalid env names/values, naming the backend in the error. User manifests are trusted local configuration because selecting one can run its declared local script/command, so only install manifests you trust. If a selected custom manifest disappears, the app shows a clean unavailable error (`<id> error — check Settings`), keeps history/settings readable, and selecting another backend recovers.
- **Test commands**: fast default `cargo test --offline` never launches `qalc`, `gp`, `octave-cli`, `julia`, or real Sage/SymPy/Maxima; it includes the add-a-backend TOML/external-script fixture, manifest/runtime security tests with fake scripts, and pure/headless plot model/spec/state/renderer/integration tests. Full suite includes `cargo test --offline --features pari-tests`, `cargo test --offline --features octave-tests`, `cargo test --offline --features julia-tests`, and combined `cargo test --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests`; the gated `sage-tests` `worker_protocol` target covers real Sage structured plot data, multi-series, parameter overrides, session isolation, and legacy PNG output; clippy with `cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -D warnings`; targeted `cargo test --offline --test pari_backend --features pari-tests`, `cargo test --offline --test octave_backend --features octave-tests`, and `cargo test --offline --test julia_backend --features julia-tests` skip gracefully with `skipping PARI/GP backend integration tests: ...` / `skipping GNU Octave backend integration tests: ...` / `skipping Julia backend integration tests: ...` when `gp` / `octave-cli` / `julia` is missing. See docs/guide/development.md Testing and development for the full suite.

## Sage equivalents

- SageMath friendly input lowers to Sage calls shown in Help and copied with `Copy Sage`.
- SymPy friendly input lowers to explicit SymPy function and constructor calls copied with `Copy SymPy`; for example `x^2 + 1` becomes `x**2+1` and `int 0..1 x^2 dx` becomes `integrate(x**2, var('x'), 0, 1)`.
- Maxima friendly input lowers to explicit Maxima expressions copied with `Copy Maxima`; for example `x^2 + 1` becomes `x^2+1`, `int 0..1 x^2 dx` becomes `block([x], integrate(x^2, x, 0, 1))`, and `phi = const` binds the quoted symbol `'phi`.
- Qalculate! friendly input lowers to explicit Qalculate! expressions copied with `Copy Qalculate`; for example `x^2 + 1` becomes `x^2+1`, `5 m to ft` becomes `5 m to ft`, `golden_ratio` becomes `golden`, `#c` becomes `c`, and `int 0..1 x^2 dx` becomes `integrate(x^2, 0, 1, x)`.
- PARI/GP friendly input lowers to explicit GP expressions copied with `Copy PARI/GP`; for example `x^2 + 1` becomes `x^2+1`, `factor(x^2 - 1)` becomes `factor(x^2-1)`, `det([1,2;3,4])` becomes `matdet([1, 2; 3, 4])`, `inverse([1,2;3,4])` becomes `([1, 2; 3, 4])^-1`, `eigenvalues([1,2;3,4])` becomes `polroots(charpoly([1, 2; 3, 4]))`, `binomial`/`choose` becomes `binomial(...)`, and `a = 5` copies `a = 5`. GP equality metadata uses `==` while assignment uses `=`; `#c` and `int ...` are rejected before worker dispatch. Output is normalized (for example `factor(12)` displays `2^2 * 3`) with no GP syntax leaks; the proxy runs a persistent `gp -f -q` REPL child behind the Python 3 worker.
- GNU Octave friendly input lowers through the generic `manifest` engine and is copied with `Copy Octave`; for example `2x + 3` becomes `2*x+3`, `[1, 2, 3]` becomes `transpose([1, 2, 3])`, `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` become `[1, 2; 3, 4]`, `det([1,2;3,4])` becomes `det([1, 2; 3, 4])`, `inverse([1,2;3,4])` becomes `inv([1, 2; 3, 4])`, `eigenvalues([1,2;3,4])` becomes `eig([1, 2; 3, 4])`, `polar(2, pi/3)` becomes `((2)*exp(1i*(pi/3)))`, and `rect(2, pi/3)` becomes `((2)*cos(pi/3)+1i*(2)*sin(pi/3))`; use `dot(u, v)` for vector dot products because Octave `u * v` differs in semantics. Output is normalized without Octave syntax leaks and the proxy runs a persistent `octave-cli` proxy child.
- Julia friendly input lowers through the generic `manifest` engine and is copied with `Copy Julia`; for example `2x + 3` becomes `2*x+3`, `1/3` becomes `1//3`, `[1, 2, 3]` becomes `[1, 2, 3]`, `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` become `[1 2; 3 4]`, `det([1,2;3,4])` becomes `det([1 2; 3 4])`, `inverse([1,2;3,4])` becomes `inv([1 2; 3 4])`, `eigenvalues([1,2;3,4])` becomes `eigvals([1 2; 3 4])`, `trace([1,2;3,4])` becomes `tr([1 2; 3 4])`, `polar(2, pi/3)` becomes `((2)*exp(im*(pi/3)))`, `rect(2, pi/3)` becomes `((2)*cos(pi/3)+im*(2)*sin(pi/3))`, and `factorial(5)`/`5!` becomes `factorial(big(5))`; `[1; 2; 3]` becomes `[1; 2; 3;;]` and `[[1]]` becomes `[1;;]`. Matrix literals use space-separated cells because Julia rejects comma-separated matrix cells; single-column matrices use the `matrix_column_template` trailing `;;` separator to preserve 2-D shape; output is normalized to friendly text/LaTeX without Julia syntax leaks and the proxy runs a persistent base-stdlib `julia` child.
- Custom manifest backends lower through the generic `manifest` engine templates into their own adapter code shown in preview/copy actions; for example a custom `assignment_template = "{name} := {value}"` copies `x := 4` while sending the adapter's protocol request.
- Raw `sage: <code>` input sends Sage code directly to the SageMath worker; SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia do not accept raw backend code (GNU Octave reserves the `octave:` prefix and Julia reserves the `julia:` prefix, but both reject raw code).
- The architecture is recorded in `docs/adr/0001-multiple-cas-backends.md`.

## Pitfalls and diagnostics

- Do not select SymPy and expect units, plots, raw Sage, ODE/PDE, transforms, distributions, statistics, statistical mechanics, or `steps(...)` to run; select SageMath in Settings for those features. Maxima also lacks those families plus vectors, physical constants, and `nsolve`, so select SageMath there too. Qalculate! supports units, conversions, physical constants, calculus, single-equation solve, complex numbers, and combinatorics, but lacks matrices, vectors, plots, raw code, ODE/PDE, transforms, distributions, statistics, statistical mechanics, `steps(...)`, `approx`, `factor`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, and symbolic constant declarations; select SageMath for those. PARI/GP supports polynomial/rational algebra, factor/number theory, matrices, complex numbers, combinatorics, assignments, and replay, but lacks calculus, solving equations, ODE/PDE, vectors, distributions, statistics, transforms, units and conversions, physical constants catalog, plots, raw code, advanced helpers, symbolic constant declarations, named Sage constants, and `rref`/`eigenvectors`; select SageMath in Settings for those features. GNU Octave supports numeric arithmetic, matrices, vectors, complex numbers, assignments, and replay, but lacks symbolic evaluation, exact rationals, calculus, solving equations, ODE/PDE, combinatorics, distributions, statistics, transforms, units and conversions, physical constants catalog, plots, raw code, advanced helpers, named Sage constants, `eigenvectors`/`charpoly`, and vector calculus commands; select SageMath in Settings for those features. Julia supports numeric arithmetic, exact rationals, matrices, vectors, complex numbers, combinatorics, assignments, and replay, but lacks symbolic evaluation, calculus, solving equations, ODE/PDE, distributions, statistics, transforms, units and conversions, physical constants catalog, plots, raw code, advanced helpers, named Sage constants, and `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly`; select SageMath in Settings for those features. Among built-in backends, structured plot data for the interactive plot window comes only from the SageMath backend; built-in non-Sage backends keep `plots = false`, and custom JSON-lines workers that enable plots may optionally emit structured `plot_data`, while custom workers without it fall back to legacy PNG-only result cards.
- Switching backend cancels pending calculations (they display `Cancelled`), keeps completed history and selection, and clears replay warnings (as does the focusable **Dismiss** button on a replay warning). It does not replay old history or transfer session variables into the new backend.
- Changing an inactive backend's interpreter override (including **Maxima executable**, **Qalculate! executable**, **PARI/GP executable**, **GNU Octave executable**, and **Julia executable**) persists the value for the next time that backend is selected; Save restarts the worker only when the active backend or the active backend's interpreter override changes.
- A background worker crash or error marks the status pill with `<backend> error — check Settings`; missing interpreters or discovery failures show `<backend> not found — check Settings`, while PARI/GP, GNU Octave, and Julia spawn failures (for example `failed to start PARI/GP proxy worker: ...`, `failed to start GNU Octave proxy worker: ...`, or `failed to start Julia proxy worker: ...`) show `PARI/GP error — check Settings`, `GNU Octave error — check Settings`, or `Julia error — check Settings`. Open the tooltip, accessibility description, or Settings for the full diagnostic.
- `SymPy` physical constants are approximate floats without unit composition; `#hbar * #c to eV nm` requires SageMath (or Qalculate! with its curated constants). Missing SciPy keeps static mathematical constants usable and shows an unavailable state with Retry in the constants catalog. Maxima, PARI/GP, GNU Octave, and Julia have no physical constants or constants catalog entries; select SageMath for physical constants. Qalculate! shows its built-in Qalculate! catalog with no Sage or SciPy rows and rejects unsupported constants such as `#Wien`. PARI/GP, GNU Octave, and Julia show no stale Sage, SciPy, or Qalculate! rows and reject `#name` with their own diagnostics.
- `Copy Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, and `Copy Julia` copy the entry's own backend code; an older history entry keeps its provenance badge and label after a backend switch. Custom backends use manifest `code_label`/`display_name` and raw-id fallback for badges, copy labels, and tooltips when unavailable.
- Maxima cancellation kills and restarts the worker and replays successful assignments in order; replay failures become structured errors and warnings instead of corrupting later calculations. Qalculate! uses the same kill-and-replay behavior with ordered assignment preludes. PARI/GP uses kill-and-replay through its Python 3 proxy and persistent `gp -f -q` REPL child; timeouts or unexpected child exits also restart `gp` and replay successful assignments in order (`LOCALCAS_GP_TIMEOUT_MS`, default `5000` ms), while failed assignments are dropped from replay. GNU Octave uses kill-and-replay through its Python 3 proxy and persistent `octave-cli` child; timeouts (`LOCALCAS_OCTAVE_TIMEOUT_MS`, default `5000` ms) or unexpected child exits restart `octave-cli` and replay successful assignments in order, while failed assignments are dropped from replay. Julia uses the same kill-and-replay pattern through its Python 3 proxy and persistent `julia` child; timeouts (`LOCALCAS_JULIA_TIMEOUT_MS`, default `5000` ms) or unexpected exits restart Julia and replay successful assignments in order, while failed assignments are dropped from replay.
- Qalculate! free and bound symbolic variables are limited to `x`, `y`, `z`, and `n`; assign other non-colliding names first (`a = 5`), and note that assigning `x` shadows bound `x` in later calculus. Free identifiers that collide with Qalculate! units (including prefixed spellings such as `km`), physical constants, or functions (for example `m`, `s`, `c`, `G`, `alpha`, `eV`, or `sin`) are rejected in lowering before worker dispatch with a Qalculate! diagnostic. Unknown non-colliding identifiers are rejected by the token guard with a structured `QalculateError` before `qalc` can interpret them as units.
- Qalculate! rejects `approx(...)`, `factor(...)`, `limit`, `taylor`, `nint`, `find_root`, `nsolve`, `phi = const`, and solve systems; select SageMath in Settings for those features.
- PARI/GP rejects symbolic transcendentals (`sin(x)`, `exp(x)`, `log(x)`, `sqrt(x)` with symbolic arguments), `approx`, calculus, solve/equations, units, physical constants (`#name`), plots, raw code, `phi = const`, named Sage constants, and `rref`/`eigenvectors`; numeric/constant transcendentals and the supported polynomial, matrix, complex, and combinatorics subset work. PARI/GP `gp_path`/`PARI/GP executable` override and `LOCALCAS_GP_PATH`/`LOCALCAS_GP_VERSION` mirror the other backends, the proxy enforces `LOCALCAS_GP_TIMEOUT_MS` (default `5000` ms), and output is normalized without GP syntax leaks.
- GNU Octave rejects symbolic evaluation, exact rationals, calculus, solve/equations, ODE/PDE, combinatorics, distributions, statistics, transforms, units, physical constants (`#name`), plots, raw code (`octave:` is reserved but rejected), symbolic constant declarations, named Sage constants, `eigenvectors`/`charpoly`, and vector calculus commands; numeric arithmetic, matrices, column vectors with `dot(u, v)`, complex numbers/phasors, assignments, and replay work. `octave_path`/**GNU Octave executable** and `LOCALCAS_OCTAVE_PATH`/`LOCALCAS_OCTAVE_VERSION` mirror the other backends, the proxy enforces `LOCALCAS_OCTAVE_TIMEOUT_MS` (default `5000` ms), binary `log`/`ln` are rejected as unary, and output is normalized without Octave syntax leaks. Its manifest `src/cas/manifests/octave.toml` uses the generic `manifest` lowering engine and embedded proxy `src/cas/worker/octave_worker.py`.
- Julia rejects symbolic evaluation, calculus, solve/equations, ODE/PDE, distributions, statistics, transforms, units, physical constants (`#name`), plots, raw code (`julia:` is reserved but rejected), symbolic constant declarations, named Sage constants, `gamma`/`erf`/`rref`/`eigenvectors`/`charpoly`, and vector calculus commands; numeric arithmetic, exact rationals, matrices, vectors, complex numbers/phasors, combinatorics, assignments, and replay work. `julia_path`/**Julia executable** and `LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION` mirror the other backends, the proxy enforces `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000` ms), binary `log`/`ln` are rejected, and output is normalized without Julia syntax leaks. Its manifest `src/cas/manifests/julia.toml` uses the generic `manifest` lowering engine and embedded base-stdlib proxy `src/cas/worker/julia_worker.py`.
- TOML manifests are runtime-affecting for user backends: a custom TOML plus script is discoverable, selectable, persisted, lowered, spawned, and evaluated without Rust changes. The five core built-in manifests use the transitional `builtin_adapter` lowering mode and existing Rust/proxy normalization, while the built-in GNU Octave and Julia manifests use the generic `manifest` engine and their embedded proxies; JSON-lines schema v2 workers have no manifest result-normalization rules, while declarative `oneshot_cli` workers support framing, timeout/kill, exit/stderr mapping, and optional `[[worker.output_rules]]` (stateless: no assignment/replay). Loading never executes scripts; selected manifests can launch local scripts/commands and are trusted local configuration, so review manifests before installing them. Invalid manifests, unsafe paths, malformed/oversized external catalogs, and command violations fail cleanly with per-file errors in the header/Settings/Help while valid backends remain usable.
- Test commands: fast default `cargo test --offline` never launches `qalc`, `gp`, `octave-cli`, `julia`, or real Sage/SymPy/Maxima; full suite includes `cargo test --offline --features pari-tests`, `cargo test --offline --features octave-tests`, `cargo test --offline --features julia-tests`, and combined `cargo test --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests`; clippy with `cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -D warnings`; targeted `cargo test --offline --test pari_backend --features pari-tests`, `cargo test --offline --test octave_backend --features octave-tests`, and `cargo test --offline --test julia_backend --features julia-tests` skip gracefully with `skipping PARI/GP backend integration tests: ...` / `skipping GNU Octave backend integration tests: ...` / `skipping Julia backend integration tests: ...` when `gp` / `octave-cli` / `julia` is missing. See docs/guide/development.md Testing and development for the full suite.

## Examples

Evaluate an expression that works on all backend choices:

```localcas
2x + 3
```

Evaluate an indefinite integral supported by SageMath, SymPy, Maxima, and Qalculate! (PARI/GP, GNU Octave, and Julia reject calculus):

```localcas
int x^2 dx
```

Factor a polynomial on PARI/GP (and other supported backends):

```localcas
factor(x^2 - 1)
```

Solve a quadratic explicitly:

```localcas
solve(x^2 - 5x + 6 = 0, x)
```

## CAS backends

Localcas selects one active local CAS backend. **SageMath** is the default and
supports every localcas feature. **SymPy** is a second local backend that
supports a documented subset and rejects unavailable feature families with a
friendly diagnostic before calling its worker. **Maxima** is a third local
backend with a smaller documented subset; it also rejects unavailable feature
families before calling its worker. **Qalculate!** is a fourth local backend
with a calculator-focused documented subset; it also rejects unavailable feature
families with positioned diagnostics before calling its worker. **PARI/GP** is
a fifth local backend with an exact-arithmetic and algebraic documented subset;
it rejects unavailable feature families with positioned diagnostics before
calling its worker. **GNU Octave** is a sixth local backend declared through
the built-in manifest engine with a numeric/matrix/vector/complex documented
subset; it rejects unavailable feature families with positioned diagnostics
before calling its worker. **Julia** is a seventh local backend declared
through the built-in manifest engine with a numeric/exact-rational/
matrix/vector/complex/combinatorics documented subset; it rejects unavailable
feature families with positioned diagnostics before calling its worker. GNU
Octave is the built-in manifest `octave` (`src/cas/manifests/octave.toml`,
`BackendId::Custom("octave")`) and Julia is the built-in manifest `julia`
(`src/cas/manifests/julia.toml`, `BackendId::Custom("julia")`), each with an
embedded stdlib Python 3 proxy worker (`src/cas/worker/octave_worker.py`,
`src/cas/worker/julia_worker.py`) and generic `manifest` lowering; neither has
a hardcoded `BackendId` variant, Settings branch, or per-backend Rust lowering
module. Julia uses only the base Julia stdlib (`LinearAlgebra`, `Base64`) with
no package installs and no network access. Localcas also loads user-defined
TOML backend manifests from `$XDG_CONFIG_HOME/localcas/manifests` (schema
`schema_version = 2`); user
backends appear in Settings after the seven built-ins sorted by manifest file
name and drive their own metadata, capabilities, lowering templates, catalogs,
and generic JSON-lines or declarative `oneshot_cli` worker launch. The registry
loads user manifests at startup; adding or editing a manifest requires a
restart. All workers run as local processes; backend discovery is bounded and
offline, and execution, manifests, and constants loading are local and make no
network access.

### Selection, discovery, and status

- Open **Settings** (`Ctrl+,` or the header's **Settings** button), choose a
  **CAS backend** from the **CAS backend dropdown** (`SageMath (default)`,
  `SymPy`, `Maxima`, `Qalculate!`, `PARI/GP`, `GNU Octave`, `Julia`, or a loaded
  user-manifest backend), and press **Save**. **Cancel** discards drafts. Settings renders
  the **CAS backend dropdown** and one override field per loaded manifest with
  manifest-provided labels, override keys, and environment notes; the override
  field targets a discovered executable when `[discovery.target]` is declared,
  targets the Python interpreter in `python_probe` mode without a target, and
  is hidden for `direct` discovery without a target. Settings also shows
  `Active: <status>`, red error details when the active backend is in error, a
  capability summary, and `Save switches the active backend to <backend>.` when
  the draft backend differs from the active one. User-manifest load errors are
  summarized in the header, Settings, and Help without blocking built-ins or
  valid user manifests. Opening Settings moves focus to the **CAS backend dropdown**
  and traps `Tab`/`Shift+Tab` within the dialog controls (wrapping at both ends)
  so obscured background controls cannot receive focus; `Esc`, backdrop click,
  **Save**, **Cancel**, or **Guided tour** closes Settings and returns focus to
  the editor. The dialog exposes the accessible name `Settings` and native
  labels on its controls, including the visible `CAS backend` label for the
  dropdown.
- The **CAS backend dropdown** lists all registered backends in registry order:
  the seven built-ins first (`sage`, `sympy`, `maxima`, `qalculate`, `pari_gp`,
  `octave`, `julia`), then user manifests sorted by file name. Each option
  is formatted `label — status`, where status is `Checking…`, `Available`, the
  discovered version string (for example `Maxima — Maxima 5.50.0`,
  `Qalculate! — Qalculate! 5.13.1`, `GNU Octave — GNU Octave 11.3.0`, or
  `Julia — Julia 1.12.3`), or
  `Unavailable`; `SageMath (default)`
  keeps its default label. Hovering an option shows its full detail or
  actionable error, and a selected detail line below the dropdown shows
  `version — detail`, `Available — detail`, `Unavailable — <error>`, or
  `Checking…`. The inline hint reads `Auto-detected at startup; Refresh
  re-probes; overrides take precedence.` The **Refresh** button re-probes all
  registered backends using the current draft overrides. Unavailable entries
  remain selectable and persistable, and Save reports a clean unavailable
  error. Unknown valid custom ids (for example a removed manifest) show their
  raw id as `id — Unavailable` plus a warning and actionable detail, stay
  persisted, and remain readable in history and provenance badges.
- Backend discovery runs automatically at startup, whenever Settings opens, and
  on the explicit **Refresh** button. It probes each registered manifest's
  declared `[discovery]` metadata through bounded, argv-only, no-shell, offline
  checks (Python probes use a fixed `5` s timeout; target validation uses
  `[discovery.target].probe_timeout_secs`, default `5` s). Discovery never spawns a worker, changes history or
  selection, issues bridge requests, or touches the network; only the latest
  generation and draft key are accepted, so stale results are discarded.
  Settings overrides take precedence over environment fallbacks and default
  candidates. Editing an override invalidates that backend's cached status
  (showing `Checking…`); no probe launches per keystroke, and the latest
  override is probed on the next Settings open, **Refresh**, Save/restart. The
  active backend's row uses live worker status (`Starting…`/`Restarting…` →
  `Checking…`, `Ready` → its version, `Error` → `Unavailable` with detail) when
  the draft override matches the saved override; other rows and edited drafts
  use the discovery cache.
- The manifest registry loads once at startup. **Refresh** re-probes the
  existing loaded entries only; it never reloads manifests or discovers new
  manifests. Newly added or edited user manifests require restart, after which
  they appear automatically in the **CAS backend dropdown**.
- **SageMath discovery** probes `import sage.all; from sage.repl.preparse
  import preparse` against, in order: the **Sage Python interpreter** override
  from Settings, `sage -python`, `python3`, `python`, and `/usr/bin/python`.
- **SymPy discovery** probes `import sympy` against, in order: the **SymPy
  Python interpreter** override from Settings, `python3`, `python`, and
  `/usr/bin/python`.
- **Maxima discovery** validates **Maxima executable** from Settings (or
  `LOCALCAS_MAXIMA_PATH`) with `maxima --version`, otherwise tries `maxima` and
  `/usr/bin/maxima`; the detected version is shown as `Maxima <version>`. It
  then probes `python3`, `python`, and `/usr/bin/python` for a Python 3 proxy
  that runs a persistent local Maxima process. Maxima requires both the Maxima
  executable and a Python 3 interpreter. Executable validation is declared by
  the built-in manifest's `[discovery.target]` metadata.
- **Qalculate! discovery** validates **Qalculate! executable** from Settings (or
  `LOCALCAS_QALC_PATH`) with `qalc --version`, otherwise tries `qalc` and
  `/usr/bin/qalc`; the detected version is shown as `Qalculate! <version>`. It
  then probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3
  proxy. The proxy runs one-shot `qalc` invocations with isolated temporary
  `HOME`/XDG configuration directories, deterministic output options (including
  `fractions exact`), and ordered silent assignment preludes loaded through
  `-f`; it validates identifiers against the lowered function, constant, unit,
  and assignment tokens. Qalculate! requires both the `qalc` executable and
  Python 3. Its `[discovery.target]` manifest metadata declares `qalc`
  validation (`qalc --version`, `LOCALCAS_QALC_PATH`, `LOCALCAS_QALC_VERSION`).
- **PARI/GP discovery** validates **PARI/GP executable** from Settings (or
  `LOCALCAS_GP_PATH`) with `gp --version`, otherwise tries `gp` and
  `/usr/bin/gp`; the detected version is shown as `PARI/GP <version>`. It then
  probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy
  that owns a persistent `gp -f -q` child process in an isolated temporary
  `HOME` with `LC_ALL=C`. `LOCALCAS_GP_PATH` and `LOCALCAS_GP_VERSION` pass
  the validated executable and `PARI/GP <version>` label to the proxy.
  `LOCALCAS_GP_TIMEOUT_MS` overrides the per-evaluation timeout (default
  `5000` ms); timeouts kill and restart `gp` and replay recorded assignments.
  PARI/GP requires both the `gp` executable and Python 3. Its
  `[discovery.target]` manifest metadata declares `gp` validation (`gp
  --version`, `LOCALCAS_GP_PATH`, `LOCALCAS_GP_VERSION`).
- **GNU Octave discovery** validates **GNU Octave executable** from Settings
  (or `LOCALCAS_OCTAVE_PATH`) with `octave-cli --version`, otherwise tries
  `octave-cli` and `/usr/bin/octave-cli`; the version marker `GNU Octave` is
  shown as `GNU Octave <version>` (for example `GNU Octave 11.3.0`). It then
  probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy
  that owns a persistent `octave-cli --quiet --no-init-all --no-history
  --no-line-editing` process. `LOCALCAS_OCTAVE_PATH` and
  `LOCALCAS_OCTAVE_VERSION` pass the validated executable and version label to
  the proxy; `LOCALCAS_OCTAVE_TIMEOUT_MS` overrides the per-evaluation timeout
  (default `5000` ms), and timeouts kill/restart `octave-cli` and replay
  recorded assignments. GNU Octave requires both the `octave-cli` executable
  and Python 3. Its `[discovery.target]` manifest metadata declares `octave-cli
  --version` validation (`LOCALCAS_OCTAVE_PATH`, `LOCALCAS_OCTAVE_VERSION`);
  missing or invalid discovery reports `failed to find a GNU Octave
  interpreter` and `GNU Octave not found — check Settings` with full install or
  override details in the tooltip and Settings.
- **Julia discovery** validates **Julia executable** from Settings (or
  `LOCALCAS_JULIA_PATH`) with `julia --version`, otherwise tries `julia` and
  `/usr/bin/julia`; the lowercase `julia` marker (stdout) is shown as
  `Julia <version>` (for example `Julia 1.12.3`). It then probes `python3`,
  `python`, and `/usr/bin/python` for a stdlib Python 3 proxy that owns a
  persistent `julia --startup-file=no --history-file=no --quiet --color=no`
  process using base Julia stdlib only. `LOCALCAS_JULIA_PATH` and
  `LOCALCAS_JULIA_VERSION` pass the validated executable and version label to
  the proxy; `LOCALCAS_JULIA_TIMEOUT_MS` overrides the per-evaluation timeout
  (default `5000` ms), and timeouts kill/restart `julia` and replay recorded
  assignments. Julia requires both the `julia` executable and Python 3. Its
  `[discovery.target]` manifest metadata declares `julia --version` validation
  (`LOCALCAS_JULIA_PATH`, `LOCALCAS_JULIA_VERSION`); missing or invalid
  discovery reports `failed to find a Julia interpreter` and `Julia not found —
  check Settings` with full install or override details in the tooltip and
  Settings.
- Settings overrides take precedence over environment fallbacks and default
  candidates. Blank interpreter/executable fields mean auto-detect. Saving
  applies a backend change or an active backend interpreter/Maxima executable/
  Qalculate! executable/PARI/GP executable/GNU Octave executable/Julia
  executable/custom manifest override change by spawning/switching the worker;
  changing only the
  inactive backend's override persists for the next time that backend is
  selected.
- The header status pill shows `Starting…`, `Restarting…`, `● SageMath
  <version>`, `● SymPy <version>`, `● Maxima <version>`, `● Qalculate!
  <version>`, `● PARI/GP <version>`, `● GNU Octave <version>`, `● Julia
  <version>`, or `● <custom display name> <version>`
  (for example `● Maxima 5.50.0`, `● Qalculate! 5.13.1`, `● PARI/GP 2.19.1`,
  `● GNU Octave 11.3.0`, or `● Julia 1.12.3`),
  `SageMath not found — check Settings`, `SymPy not found — check Settings`,
  `Maxima not found — check Settings`, `Qalculate! not found — check
  Settings`, `PARI/GP not found — check Settings`, `GNU Octave not found —
  check Settings`, or `Julia not found — check Settings` (for discovery
  failures; PARI/GP spawn failures report `PARI/GP error — check Settings`,
  GNU Octave spawn failures report `GNU Octave error — check Settings`, and
  Julia spawn failures report `Julia error — check Settings`), or
  `SageMath error — check Settings`, `SymPy error — check Settings`,
  `Maxima error — check Settings`, `Qalculate! error — check Settings`,
  `PARI/GP error — check Settings`, `GNU Octave error — check Settings`, or
  `Julia error — check Settings` (for other errors). Error status pills are
  focusable/clickable `Role::Button` controls with the visible focus stroke and
  open Settings by click, Enter, or Space; hovering or the accessibility
  description shows full diagnostic details, which also appear wrapped in red
  in Settings when present. Non-error status pills remain non-actionable
  `Role::Status` text. Header settings errors, `Manifest errors (N)` plus
  wrapped per-file error details, and replay warnings render in a wrap-capable
  notice area below the top header row; replay warnings show visible
  `⚠ Warning:` severity alongside `Session state partially restored`, wrapped
  warning detail, and a focusable `Dismiss` button (tooltip `Dismiss replay
  warning`) that clears the warning. Narrow windows wrap the header actions
  so buttons stay in-window.
- `settings.json` persists `backend` (`"sage"` default, `"sympy"`, `"maxima"`,
  `"qalculate"`, `"pari_gp"`, `"octave"` for the built-in GNU Octave manifest,
  `"julia"` for the built-in Julia manifest, or a valid custom manifest slug)
  and `backend_overrides` keyed by each manifest's `override_key` (`octave_path`
  for GNU Octave, `julia_path` for Julia; legacy `sage_python`, `sympy_python`, `maxima_path`,
  `qalc_path`, and `gp_path` fields are migrated and mirrored). Legacy settings without `backend` or with
  an unrepresentable value fall back to SageMath without failing startup;
  valid unknown custom ids remain persisted and report a clean unavailable
  error when their manifest is absent.

### Capability table

| Capability | SageMath (default) | SymPy | Maxima | Qalculate! | PARI/GP | GNU Octave | Julia |
|---|---|---|---|---|---|---|---|
| symbolic evaluation | yes | yes | yes | yes | yes | no | no |
| numeric evaluation | yes | yes | yes | yes | yes | yes | yes |
| exact rationals | yes | yes | yes | yes | yes | no | yes |
| calculus | yes | yes | yes | yes | no | no | no |
| matrices | yes | yes | yes | no | yes | yes | yes |
| solving equations | yes | yes | yes | yes | no | no | no |
| ODE solving | yes | no | no | no | no | no | no |
| PDE solving | yes | no | no | no | no | no | no |
| vectors | yes | yes | no | no | no | yes | yes |
| complex numbers | yes | yes | yes | yes | yes | yes | yes |
| combinatorics | yes | yes | yes | yes | yes | no | yes |
| probability distributions | yes | no | no | no | no | no | no |
| statistics | yes | no | no | no | no | no | no |
| integral transforms | yes | no | no | no | no | no | no |
| units and conversions | yes | no | no | yes | no | no | no |
| physical constants catalog | yes | yes | no | yes | no | no | no |
| plots | yes | no | no | no | no | no | no |
| raw backend code | yes | no | no | no | no | no | no |
| session assignments | yes | yes | yes | yes | yes | yes | yes |
| session replay after cancel or restart | yes | yes | yes | yes | yes | yes | yes |
| advanced Sage-only helpers | yes | no | no | no | no | no | no |

Among built-in backends, structured plot data for the interactive plot window
is emitted only by the SageMath worker for friendly plot requests: it extracts
bounded series (`xdata`/`ydata`, at most 16 series and 20,000 points per
series, finite points only), applies optional `plot_params` overrides in an
isolated scope that never leaks into session assignments/replay, and still
writes the PNG. Built-in non-Sage backends have `plots` unavailable and reject
plot input before dispatch; custom JSON-lines workers with `plots = true` may
optionally emit structured `plot_data`, while custom workers that omit optional
`plot_data` and raw `sage:` plots fall back to legacy PNG-only result cards. The Settings capability summary and the Help panel's readable capability limits
(inside expanded **Details**) are derived from the same capability metadata as
this table (GNU Octave's and Julia's capabilities come from their built-in
manifests). SymPy, Maxima, Qalculate!,
PARI/GP, GNU Octave, and Julia unavailable input fails before worker dispatch
with diagnostics such as
`unsupported by SymPy backend: plots; select SageMath in Settings for plots.`,
`unsupported by Maxima backend: plots; select SageMath in Settings for plots.`,
`unsupported by Qalculate! backend: plots; select SageMath in Settings for
plots.`, `unsupported by PARI/GP backend: plots; select SageMath in Settings
for plots.`, `unsupported by GNU Octave backend: plots; select SageMath in
Settings for plots.`, `unsupported by Julia backend: plots; select SageMath in
Settings for plots.`, or `unsupported by SymPy backend: units and conversions;
select SageMath in Settings for units and conversions.`

### SymPy limitations

- **Units and conversions**: `5 m`, `unit(...)`, `to`, and unit-bearing
  physical-constant composition are unsupported on SymPy. Unit picker rows are
  withheld with a capability note, the result-card **Convert to…** action is
  omitted, conversion quick fixes are filtered, and inline help appends the
  capability note when the cursor is on a unit.
- **Plots**: `plot(...)` and prefix plot shorthand are rejected before worker
  dispatch, and the **Plot** Next step is hidden on SymPy.
- **Raw code**: raw `sage:` input and raw backend code are rejected with
  `unsupported by SymPy backend: raw backend code; select SageMath in Settings
  for raw backend code.` There is no raw SymPy input escape hatch in the app
  runtime yet.
- **ODE/PDE/transforms**: `y' == ...`, `ode(...)`, PDE suffix shorthand, and
  `laplace`/`inverse_laplace`/`fourier`/`inverse_fourier` are rejected on
  SymPy even though the SageMath backend's own worker uses SymPy libraries
  internally for those commands. Select SageMath in Settings to use them.
- **Distributions and statistics**: probability distribution helpers and list
  statistics (`mean`, `variance`, `stddev`) are rejected on SymPy.
- **Advanced helpers**: `steps(...)`, **Show steps**, and
  statistical-mechanics helpers (`boltzmann`, `fermi_dirac`, `bose_einstein`,
  `maxwell_boltzmann`, `partition`) are rejected or hidden on SymPy under
  advanced Sage-only helpers.
- **What works on SymPy**: ordinary arithmetic, exact rationals, numeric
  approximation, integrals, derivatives, limits, sums/products, Taylor
  expansions, `nint`/`find_root`/`nsolve`, `solve` and systems, vectors and
  vector calculus, matrices, complex numbers and phasors, combinatorics,
  physical constants, assignments, symbolic constants, replay after
  cancel/restart, and `approx` work on SymPy. `Show steps` and the Plot next
  step are omitted; Differentiate/Integrate/Solve = 0 next steps remain
  available.

### Maxima limitations

- **What works on Maxima**: ordinary arithmetic and exact rationals, numeric
  approximation (`approx`), symbolic simplification/factoring/expansion,
  integrals, derivatives, limits, sums/products, Taylor expansions with an
  explicit expansion variable, `nint`/`find_root`, `solve` (single equation,
  explicit variable, or equation/variable lists), matrices and matrix
  commands, complex numbers and phasors, combinatorics, `pi`/`e`/`i`/`inf`
  built-ins, session assignments, symbolic constants (`name = const`), and
  replay after cancel/restart. Cancellation kills and restarts the worker,
  replaying recorded assignments in order; replay failures are structured
  warnings and errors, never silent symbolic placeholders.
- **Unsupported families**: ODE solving, PDE solving (including `ode(...)`,
  prime shorthand, and PDE suffix shorthand), vectors and vector calculus,
  probability distributions, statistics, integral transforms, units and
  conversions, physical constants catalog (`#name` and the Constants tab),
  plots and the **Plot** next step, raw backend code (`sage:`), advanced
  Sage-only helpers (`steps(...)`/Show steps, statistical-mechanics helpers,
  `nsolve`, unknown functions), and named Sage constants (`golden_ratio`,
  `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`,
  `mertens`) are rejected or hidden on Maxima with a diagnostic naming
  SageMath in Settings. Examples: `unsupported by Maxima backend: ODE solving;
  select SageMath in Settings for ODE solving.`, `unsupported by Maxima
  backend: vectors; select SageMath in Settings for vectors.`, and `unsupported
  by Maxima backend: physical constants catalog; select SageMath in Settings
  for physical constants catalog.`
- **Plot next step**: on SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and
  Julia the **Plot** action is hidden while supported **Differentiate**,
  **Integrate**, and **Solve = 0** actions remain on SymPy, Maxima, and
  Qalculate! (Qalculate! supports calculus and scalar solve); PARI/GP, GNU
  Octave, and Julia hide all four scalar next steps while matrix actions
  remain. Unit picker rows are withheld and the **Convert to…** action is
  omitted on Maxima, SymPy, PARI/GP, GNU Octave, and Julia; Qalculate! keeps
  unit pickers and **Convert to…** because it supports units.
- **Constants catalog**: Maxima has no physical-constants catalog or static
  Sage fallback rows; the Constants tab shows a friendly unavailable note
  (`Physical constants are unavailable in the Maxima backend; select SageMath
  in Settings for physical constants.`), the `#` picker stays empty with a
  capability note, and inline help for `#name` names the limitation. Raw
  `sage:` is rejected on Maxima just like SymPy.

### Qalculate! limitations

- **What works on Qalculate!**: ordinary arithmetic, symbolic and numeric
  evaluation, exact rationals (`fractions exact`; for example `5 m to ft`
  displays `(6250/381) ft`), `simplify`/`expand` (which lower to the expression
  because Qalculate simplifies and expands automatically), calculus (`int` /
  `d/dx`, `sum`, `prod`, and `integrate`/`diff` calls; finite sums and products
  evaluate, while infinite upper limits remain unevaluated symbolic sums as
  noted below), single-equation
  `solve` (with or without an inferred single variable) and top-level `==`
  auto-solve, complex numbers and phasors, combinatorics and factorials,
  units and conversions (`5 m to ft`, `50 mph -> km/h`, affine `degC`/`degF`
  temperatures, gauss `G`, `to base`, unit pickers, and **Convert to…**), the
  curated built-in physical-constants catalog, session assignments, and replay
  after cancel/restart. `Differentiate`, `Integrate`, and `Solve = 0` next
  steps remain available when supported.
- **Unsupported families**: matrices, vectors and vector calculus, plots and
  the **Plot** next step, raw backend code (`sage:` and raw `qalculate:`),
  ODE solving, PDE solving, probability distributions, statistics, integral transforms,
  statistical-mechanics helpers, `steps(...)`/Show steps, `nsolve`, and other
  advanced Sage-only helpers or unknown functions are rejected with a
  diagnostic naming `Qalculate!` and SageMath in Settings before worker
  dispatch. Examples: `unsupported by Qalculate! backend: matrices; select
  SageMath in Settings for matrices.`, `unsupported by Qalculate! backend:
  plots; select SageMath in Settings for plots.`, and `unsupported by
  Qalculate! backend: unknown function `foo`; select SageMath in Settings for
  advanced Sage-only helpers.`
- **Rejected commands/forms**: `approx(...)` is unsupported (fixed display
  precision), `factor(...)` is rejected (Qalculate returns factor vectors rather
  than the expected product), and `limit`, `taylor`, `nint`, and `find_root`
  are unsupported. Symbolic constant declarations (`phi = const`), multi-equation
  or variable-list `solve` systems, and lists are rejected with Qalculate!
  diagnostics; use SageMath in Settings for these features.
- **Namespace and bound variables**: free symbolic unknown variables are limited
  to `x`, `y`, `z`, and `n`. Bound variables in derivatives, integrals,
  sums/products, and `solve` must also be one of `x`, `y`, `z`, or `n`; other
  names are rejected with a Qalculate! diagnostic naming SageMath in Settings.
  Free identifiers that collide with Qalculate! units (including prefixed
  spellings), physical constants, or functions (for example `m`, `s`, `km`,
  `c`, `G`, `alpha`, `eV`, or `sin`) are rejected in lowering with a Qalculate!
  diagnostic before worker dispatch. Other non-colliding names must be assigned
  first (`a = 5`, then `a^2`), and the token guard rejects unknown free
  identifiers with a structured `QalculateError`. Assignments share a global
  namespace, so assigning `x` shadows bound `x` in later calculus.
- **Sums and products**: finite `sum`/`prod` ranges evaluate on Qalculate!. An
  infinite upper limit such as `sum 1/n^2, n=1..inf` lowers to
  `sum(1/n^2, 1, infinity, n)` and Qalculate! returns the unevaluated symbolic
  sum (`sum(1/n^2,1,+infinity)`) rather than a numeric value. Call forms of
  `integrate`, `sum`, and `prod` whose second and fourth arguments are both
  allowed bound variables are rejected as ambiguous rather than guessed.
- **Units details**: Qalculate! supports unit quantities, `unit(...)`,
  conversions, `to base`, affine temperatures (`degC` lowers to `celsius`,
  `degF` to `fahrenheit`), and unit gauss (`G` lowers to `gauss`; physical
  `#G` maps to Qalculate `G`). Dimension mismatches such as `5 m to s` and
  `5 m + 2 s` are rejected before `qalc` with friendly Qalculate! diagnostics.
  Unit pickers, conversion quick fixes, and the **Convert to…** next step work
  on Qalculate!.
- **Constants details**: Qalculate! uses its own curated built-in catalog (5
  mathematical plus 19 physical constants) derived from the single lowering
  metadata table; it never shows stale Sage or SciPy rows. `#Wien` and unknown
  or unavailable constants are rejected in lowering with a Qalculate!
  diagnostic. The catalog is Ready immediately with provenance
  `Qalculate! built-in catalog`; inline help and the `#` picker work under
  Qalculate!, and quick fixes can suggest Qalculate! aliases when its catalog is
  loaded. Qalculate! detail panes are source-aware: the token action is
  **Copy insertion**, the token field is `Qalculate! token`, provenance is
  `Catalog provenance`, and Sage/SciPy-only actions and fields are hidden.
- **Raw code**: raw `sage:` input is rejected with `unsupported by Qalculate!
  backend: raw backend code; select SageMath in Settings for raw backend code.`
  Qalculate! has no raw input escape hatch in the app runtime and hides the
  Plot and Show steps actions.

### PARI/GP limitations

- **What works on PARI/GP**: ordinary arithmetic and exact rationals, arbitrary
  integers, symbolic polynomial/rational algebra (`simplify`, `expand`,
  `factor`, `subst`, polynomial functions), factor and number theory (`factor`,
  `gcd`, `lcm`, `mod`, `isprime`, `nextprime`, `precprime`, `prime`,
  `primepi`, `eulerphi`, `numdiv`, `moebius`, `valuation`, `polresultant`,
  `poldegree`, `polcoeff`, `pollead`, `polroots`), matrices
  (`det`, `transpose`, `inverse`, `rank`, `trace`, `charpoly`, and
  `eigenvalues`; literals and matrix multiplication work, while `rref` and
  `eigenvectors` are not implemented and produce a PARI/GP diagnostic),
  complex numbers and phasors, combinatorics and factorials (`binom`, `choose`,
  `factorial`, `n!`, `multinomial`, `perm`, `arrangements`,
  `falling_factorial`, `rising_factorial`, `gamma`), built-in constants
  `pi`/`π`, `e`, `i`/`I`, and `inf`/`oo`/`infinity`, session assignments, and
  replay after cancel or restart. Cancellation kills the worker and restarts
  `gp`, replaying recorded assignments in order.
- **Unsupported families**: `calculus` (integrals, derivatives, limits,
  sums/products, Taylor series, `nint`, `find_root`, and `approx`), `solving
  equations` (`solve`, `nsolve`, top-level `==` auto-solve, equation lists),
  `ODE solving`, `PDE solving`, `vectors` and vector calculus, probability
  distributions, statistics, integral transforms, units and conversions,
  physical constants catalog, plots, raw backend code, and advanced Sage-only
  helpers (`steps(...)`, statistical-mechanics helpers, and unknown functions)
  are rejected with positioned PARI/GP diagnostics naming SageMath in Settings
  before worker dispatch. Examples: `unsupported by PARI/GP backend: plots;
  select SageMath in Settings for plots.`, `unsupported by PARI/GP backend:
  calculus; select SageMath in Settings for calculus.`, and `unsupported by
  PARI/GP backend: solving equations; select SageMath in Settings for solving
  equations.` Symbolic constant declarations (`phi = const`) and named Sage
  constants (`golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`,
  `glaisher`, `twinprime`, `mertens`) are rejected; only the basic constants
  above are available. GNU Octave maps `pi`, `e` (`exp(1)`), `i`/`I` (`1i`),
  and `inf`/`oo`/`infinity` (`Inf`); Julia maps `pi`, `e` (`exp(1)`),
  `i`/`I` (`im`), and `inf`/`oo`/`infinity` (`Inf`); named Sage constants are
  not mapped and are not usable there.
- **Symbolic transcendentals**: PARI/GP's `sin(x)`, `cos(x)`, `tan(x)`,
  `exp(x)`, `log(x)`, `sqrt(x)`, and related transcendental functions return
  truncated power series for symbolic arguments (`O(x^17)`). Localcas rejects
  symbolic transcendental calls in lowering with a PARI/GP diagnostic naming
  SageMath in Settings instead of exposing series output; numeric or constant
  arguments such as `sin(pi/6)`, `sqrt(2)`, `log(8, 2)`, `exp(1)`, and
  `polar(2, pi/3)` remain supported. `log(x, base)` is supported for numeric
  arguments; `cot`, `sec`, `csc`, and `erf` are rejected as unavailable
  functions.
- **Matrix and symbolic variable scope**: free identifiers are validated GP
  identifiers (ASCII letters, digits, and underscores) and cannot collide with
  GP reserved keywords, functions, or worker helpers; GP reserved keywords and
  dangerous functions are rejected. Expressions use GP `=` for assignments and
  `==` for equality predicates, while top-level equation auto-solve remains
  unsupported. Matrix `rref`/`eigenvectors` are rejected as not implemented;
  the supported matrix **Next steps** (`det`, `inverse`, `eigenvalues`,
  `transpose`) work, while scalar **Next steps** (Plot, Differentiate,
  Integrate, Solve = 0) and **Convert to…** are hidden.
- **Output normalization**: the worker normalizes GP output before displaying
  it and never leaks GP syntax such as `Mat(...)`, `~` column-vector marks,
  `O(...)` series terms, `Mod(...)`, raw `***` stderr blocks, or 38-digit
  fixed reals; direct `factor(...)` expressions display factor matrices as
  products (for example `factor(12)` → `2^2 * 3` and `factor(1)` → `1`), while
  factor assignments keep GP matrix text so display and later variable reads
  match (composites such as `2*factor(12)` are not rewritten), tiny
  `0.E-...*I` imaginary parts are dropped, modular values
  render as `a mod m`, and errors become structured `PARI/GP error (...)`
  messages (syntax errors as `PARI/GP syntax error: ...`) while the worker
  survives.
- **Constants, units, and stale catalog**: PARI/GP has no physical-constants
  catalog and no units/conversions support. `#name` physical constants and
  `unit(...)`/`5 m`/`to` conversions are rejected before worker dispatch; the
  Constants tab shows `Physical constants are unavailable in the PARI/GP
  backend; select SageMath in Settings for physical constants.` with no rows
  (no stale Sage, SciPy, or Qalculate! entries), the `#` picker stays empty
  with the capability note, and inline `#name` help names the limitation.
- **Timeout and replay**: `LOCALCAS_GP_TIMEOUT_MS` controls the per-evaluation
  timeout (default `5000` ms). On timeout or unexpected `gp` exit the proxy
  kills and restarts `gp`, replays successful assignments in order, and returns
  a structured `Timeout` or `PARI/GP error` message such as `PARI/GP evaluation
  timed out after 5000 ms; gp was restarted and session assignments were
  replayed.` Failed assignments do not enter the replay log. The proxy runs
  `gp -f -q` in a temporary `HOME` with `LC_ALL=C` and no network access.
- **Provenance and manifest**: result-card copy labels follow the entry's
  backend (`Copy PARI/GP`), and Desk history tooltips use the `PARI/GP code:`
  prefix. `src/cas/manifests/pari_gp.toml` is the built-in schema v2 manifest
  (`pari_gp` id, display name `PARI/GP`, thread prefix `pari_gp`, Python 3
  proxy candidates, `[discovery.target]` `gp --version` validation,
  `raw_prefix = "pari_gp:"`, `lowering = "builtin_adapter"`, `adapter =
  "pari_gp"`). As with Maxima and Qalculate!, `gp` executable validation is
  declared in manifest `[discovery.target]` metadata; runtime lowering keeps
  the explicit built-in adapter because of PARI/GP-specific validation and
  normalization quirks.

### GNU Octave limitations

- **What works on GNU Octave**: ordinary numeric arithmetic (integers, floats,
  and division results), matrices (`[1, 2; 3, 4]` literals, matrix
  multiplication, `det`, `transpose`, `inverse`, `rank`, `trace`, `rref`, and
  `eigenvalues`), column vectors (`[1, 2, 3]` lowers to
  `transpose([1, 2, 3])`) with `dot`, `cross`, and `norm`, complex numbers and
  phasors (`i`/`I` lower to `1i`, with `conjugate`/`conj`, `real_part`/`re`,
  `imag_part`/`im`, `arg`, `polar`, and `rect`), session assignments, and
  replay after cancel or restart. Cancellation kills and restarts the worker,
  replaying recorded assignments in order. Basic functions such as `sin`,
  `cos`, `tan`, `cot`, `sec`, `csc`, `asin`/`arcsin`, `acos`/`arccos`,
  `atan`/`arctan`, `sinh`/`cosh`/`tanh`, `asinh`/`acosh`/`atanh`, unary
  `ln`/`log`, `exp`, `sqrt`, `abs`, `round`, `floor`, `ceil`, `sign`/`sgn`,
  `erf`, and `gamma` are mapped. GNU Octave supports `pi`, `e` (`exp(1)`),
  `i`/`I` (`1i`), and `inf`/`oo`/`infinity` (`Inf`) as basic constants. Use `dot(u, v)` for
  the vector dot product because Octave's `u * v` differs in semantics from
  the friendly vector product. GNU Octave output is normalized to friendly text
  and LaTeX with no Octave syntax leaks, and the worker survives errors and
  timeouts.
- **Unsupported families**: GNU Octave does not support `symbolic evaluation`
  (`phi = const`), `exact rationals`, `calculus` (`int`, `d/dx`, limits,
  sums/products, Taylor series, `nint`), `solving equations`
  (`solve`, `nsolve`, `find_root`, top-level `==` auto-solve), `ODE solving`, `PDE solving`,
  `combinatorics` (`5!`, `factorial`, `binom`), `probability distributions`,
  `statistics` (`mean`/`variance`/`stddev`), `integral transforms`, `units and
  conversions` (`5 m`, `unit(...)`, `to`), `physical constants catalog`
  (`#name`), `plots`, `raw backend code` (the `octave:` prefix is reserved but
  raw code is rejected), and `advanced Sage-only helpers` (`steps(...)`,
  statistical-mechanics helpers). These constructs are rejected before worker
  dispatch with positioned diagnostics naming GNU Octave and SageMath in
  Settings, for example `unsupported by GNU Octave backend: calculus; select
  SageMath in Settings for calculus.`, `unsupported by GNU Octave backend:
  symbolic evaluation; select SageMath in Settings for symbolic evaluation.`,
  and `unsupported by GNU Octave backend: plots; select SageMath in Settings
  for plots.` Unmapped functions (`eigenvectors`, `charpoly`, `approx`,
  `simplify`, `factor`, `expand`, and unknown names) fail in lowering with
  `unsupported by GNU Octave backend: function ... is not mapped`; binary
  `log(x, base)` and `ln(x, base)` are rejected because Octave `log` is unary.
  The GNU Octave worker is a stdlib Python 3 proxy over a persistent
  `octave-cli` process and never shells out to SymPy.
- **Lowering and vector/matrix notes**: friendly `2x + 3` lowers to `2*x+3`,
  `[1, 2, 3]` lowers to `transpose([1, 2, 3])` (a column vector),
  `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` both lower to `[1, 2; 3, 4]`,
  `det([1, 2; 3, 4])` lowers to `det([1, 2; 3, 4])`, `inverse(...)` to
  `inv(...)`, `eigenvalues(...)` to `eig(...)`, `polar(2, pi/3)` to
  `((2)*exp(1i*(pi/3)))`, and `rect(2, pi/3)` to
  `((2)*cos(pi/3)+1i*(2)*sin(pi/3))`. Compound operands stay grouped, e.g.
  `polar(1 + 2, pi/3)` and `rect(1 + 1, 0)` render as
  `((1+2)*exp(1i*(pi/3)))` and `((1+1)*cos(0)+1i*(1+1)*sin(0))`. Matrix result
  cards keep `det`/`inverse`/`eigenvalues`/`transpose` **Next steps**; all
  scalar next steps (Plot, Differentiate, Integrate, Solve = 0) and **Convert
  to…** are hidden. `eigenvectors`, `charpoly`, and vector calculus commands
  (`grad`, `div`, `curl`, `laplacian`) are not mapped and are rejected in
  lowering.
- **Constants, units, and stale catalog**: GNU Octave has no physical-constants
  catalog or units/conversions support. `#name` physical constants and
  `unit(...)`/`5 m`/`to` conversions are rejected before worker dispatch; the
  Constants tab shows `Physical constants are unavailable in the GNU Octave
  backend; select SageMath in Settings for physical constants.` with no rows
  (no stale Sage, SciPy, or Qalculate! entries), the `#` picker stays empty
  with the capability note, and inline `#name` help names the limitation. Only
  the basic constants `pi`, `e`, `i`/`I`, and `inf`/`oo`/`infinity` are mapped;
  named Sage constants such as `golden_ratio` are not mapped and are not
  usable on GNU Octave.
- **Timeout and replay**: `LOCALCAS_OCTAVE_TIMEOUT_MS` controls the
  per-evaluation timeout (default `5000` ms). On timeout or unexpected
  `octave-cli` exit the proxy kills/restarts the process group, starts a fresh
  `octave-cli`, replays recorded successful assignments in order, and returns a
  structured `Timeout` or `GNU Octave error` message while the worker survives;
  replay failures are structured errors and failed assignments do not enter the
  replay log. The proxy runs `octave-cli --quiet --no-init-all --no-history
  --no-line-editing` with no shell and no network access.
- **Provenance and manifest**: result-card copy labels follow the entry's
  backend (`Copy Octave`), Desk history tooltips use the `Octave code:`
  prefix, and provenance badges show `GNU Octave`.
  `src/cas/manifests/octave.toml` is the built-in schema v2 manifest with id
  `octave` (loaded as `BackendId::Custom("octave")`, with no hardcoded
  `BackendId` variant or UI/lowering branches), display name `GNU Octave`, code
  label `Octave`, error label `GNU Octave error`, raw code label `raw Octave
  code`, thread prefix `octave`, override key `octave_path`, embedded worker
  script `src/cas/worker/octave_worker.py`, and `lowering = "manifest"` through
  the generic manifest engine (not `builtin_adapter`). Its manifest metadata
  declares `[catalog] kind = "none"`, capability booleans, lowering templates,
  and discovery; the generic lowering capability extension permits numeric-only
  backends (expression/assignment and integer/division literals work with
  `numeric_evaluation` even when `symbolic_evaluation` and `exact_rationals`
  are false, while constant declarations still require
  `symbolic_evaluation`).

### Julia limitations

- **What works on Julia**: ordinary numeric arithmetic, exact rationals
  (statically exact integer/rational arithmetic lowers `/` to Julia `//`, so
  `1/3` becomes `1//3` and displays `1/3`; variable or decimal division stays
  floating `/`), matrices (`[1, 2; 3, 4]` and nested literals lower to
  space-separated Julia matrix literals `[1 2; 3 4]`; single-column matrices
  keep 2-D shape via Julia's `;;` separator, so `[1; 2; 3]` lowers to
  `[1; 2; 3;;]` and `[[1]]` to `[1;;]`; `det`, `transpose`,
  `inverse`/`inv`, `rank`, `trace`/`tr`, and `eigenvalues`/`eigvals` work),
  vectors (`[1, 2, 3]` with `dot`, `cross`, and `norm`), complex numbers and
  phasors (`i`/`I` lower to `im`; `conjugate`/`conj`, `real_part`/`re`,
  `imag_part`/`im`, `arg`/`angle`, `polar`, and `rect` with parenthesized
  operands), combinatorics (`factorial(5)`/`5!` lower to
  `factorial(big(5))`, `binom`/`choose` to `binomial(big(n), k)` for
  arbitrary-precision results; `gamma` is unavailable), session assignments,
  and replay after cancel or restart. Basic functions such as `sin`, `cos`,
  `tan`, `cot`, `sec`, `csc`, `asin`/`arcsin`, `acos`/`arccos`,
  `atan`/`arctan`, `sinh`/`cosh`/`tanh`, `asinh`/`acosh`/`atanh`, unary
  `ln`/`log`, `exp`, `sqrt`, `abs`, `round` (ties-to-even, so `round(2.5)` is
  `2`), `floor`, `ceil`, and `sign`/`sgn` are mapped. Julia maps `pi`, `e` (`exp(1)`), `i`/`I` (`im`), and `inf`/`oo`/`infinity`
  (`Inf`); named Sage constants are not mapped. `pi` displays as
  `3.141592653589793` in text with `\pi` LaTeX, rationals display as `a/b`
  and `\frac{a}{b}`, vectors display as `[1, 2, 3]`, and matrices display as
  `[1, 2; 3, 4]`; Julia output is normalized to friendly text and LaTeX with
  no Julia wrappers, stacktraces, or syntax leaks.
- **Unsupported families**: Julia does not support `symbolic evaluation`
  (`phi = const` is rejected because constant declarations require symbolic
  evaluation), `calculus` (`int`, `d/dx`, limits, sums/products, Taylor
  series, `nint`), `solving equations` (`solve`, `nsolve`, `find_root`,
  top-level `==` auto-solve), `ODE solving`, `PDE solving`, `probability
  distributions`, `statistics` (`mean`/`variance`/`stddev`), `integral
  transforms`, `units and conversions` (`5 m`, `unit(...)`, `to`),
  `physical constants catalog` (`#name`), `plots`, `raw backend code` (the
  `julia:` prefix is reserved but raw code is rejected), and `advanced
  Sage-only helpers` (`steps(...)`, statistical-mechanics helpers). These
  constructs are rejected before worker dispatch with positioned diagnostics
  naming Julia and SageMath in Settings, for example `unsupported by Julia
  backend: calculus; select SageMath in Settings for calculus.`,
  `unsupported by Julia backend: symbolic evaluation; select SageMath in
  Settings for symbolic evaluation.`, and `unsupported by Julia backend:
  plots; select SageMath in Settings for plots.` Unmapped functions (`gamma`,
  `erf`, `rref`, `eigenvectors`, `charpoly`, `approx`, `simplify`, `factor`,
  `expand`, vector calculus commands such as `grad`/`div`/`curl`/`laplacian`,
  and unknown names) fail in lowering with `unsupported by Julia backend:
  function ... is not mapped`; binary `log(x, base)` and `ln(x, base)` are
  rejected because the manifest maps only unary Julia `log(x)` (Julia's
  binary `log(base, x)` has reversed arguments).
- **Lowering and vector/matrix notes**: friendly `2x + 3` lowers to `2*x+3`,
  `1/3` to `1//3`, `[1, 2, 3]` to `[1, 2, 3]`, `[[1, 2], [3, 4]]` and
  `[1, 2; 3, 4]` both lower to `[1 2; 3 4]`, `[1; 2; 3]` to `[1; 2; 3;;]`,
  `[[1]]` to `[1;;]`, `det([1, 2; 3, 4])` to
  `det([1 2; 3 4])`, `inverse(...)` to `inv(...)`, `eigenvalues(...)` to
  `eigvals(...)`, `trace(...)` to `tr(...)`, `polar(2, pi/3)` to
  `((2)*exp(im*(pi/3)))`, `rect(2, pi/3)` to
  `((2)*cos(pi/3)+im*(2)*sin(pi/3))`, and `factorial(5)`/`5!` to
  `factorial(big(5))`. Compound operands stay grouped, e.g. `polar(1 + 2,
  pi/3)` and `rect(1 + 1, 0)` render as `((1+2)*exp(im*(pi/3)))` and
  `((1+1)*cos(0)+im*(1+1)*sin(0))`. Matrix result cards keep
  `det`/`inverse`/`eigenvalues`/`transpose` **Next steps**; all scalar next
  steps (Plot, Differentiate, Integrate, Solve = 0) and **Convert to…** are
  hidden. `gamma`, `erf`, `rref`, `eigenvectors`, `charpoly`, and vector
  calculus commands are not mapped and are rejected in lowering.
- **Constants, units, and stale catalog**: Julia has no physical-constants
  catalog or units/conversions support. `#name` physical constants and
  `unit(...)`/`5 m`/`to` conversions are rejected before worker dispatch; the
  Constants tab shows `Physical constants are unavailable in the Julia
  backend; select SageMath in Settings for physical constants.` with no rows
  (no stale Sage, SciPy, or Qalculate! entries), the `#` picker stays empty
  with the capability note, and inline `#name` help names the limitation. Only
  the basic constants `pi`, `e`, `i`/`I`, and `inf`/`oo`/`infinity` are
  mapped; named Sage constants such as `golden_ratio` are not mapped and are
  not usable on Julia.
- **Timeout, replay, and base-stdlib runtime**: `LOCALCAS_JULIA_TIMEOUT_MS`
  controls the per-evaluation timeout (default `5000` ms). On timeout or
  unexpected `julia` exit the proxy kills/restarts the process group, starts a
  fresh Julia process, replays recorded successful assignments in order, and
  returns a structured `Timeout` or `Julia error` message while the worker
  survives; replay failures are structured errors and failed assignments do
  not enter the replay log. The stdlib Python 3 proxy runs
  `julia --startup-file=no --history-file=no --quiet --color=no` with a
  generated driver script in a temporary directory, preserves inherited
  `HOME`/`PATH`, sets `JULIA_LOAD_PATH=@stdlib`, `JULIA_NUM_THREADS=1`, and
  `JULIA_PKG_OFFLINE=true`, uses only base Julia stdlib (`LinearAlgebra`,
  `Base64`), installs no packages, shells out to no other CAS, and makes no
  network access.
- **Provenance and manifest**: result-card copy labels follow the entry's
  backend (`Copy Julia`), Desk history tooltips use the `Julia code:` prefix,
  and provenance badges show `Julia`. `src/cas/manifests/julia.toml` is the
  built-in schema v2 manifest with id `julia` (loaded as
  `BackendId::Custom("julia")`, with no hardcoded `BackendId` variant or
  UI/lowering branches), display name `Julia`, code label `Julia`, error label
  `Julia error`, raw code label `raw Julia code`, thread prefix `julia`,
  override key `julia_path`, embedded worker script
  `src/cas/worker/julia_worker.py`, `lowering = "manifest"`, and
  `exact_divide_operator = "//"`. It declares `[catalog] kind = "none"`,
  honest capability booleans, lowering templates, and `[discovery.target]`
  `julia --version` validation (marker `julia`, `Julia 1.12.3`-style version).

### Constants across backends

- SageMath, SymPy, and Qalculate! support friendly built-in mathematical
  constant names. SageMath copies Sage's exact/symbolic constants. SymPy maps
  `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, and `log2` to SymPy
  constants and uses mpmath values at default precision where available for
  `khinchin`, `glaisher`, `twinprime`, and `mertens`. Maxima supports basic
  `pi`, `e`, `i`, and `inf` (lowered to `%pi`, `%e`, `%i`, and `inf`) and
  rejects the named Sage constants with an unsupported diagnostic. Qalculate!
  supports `pi`, `e`, `i`/`I`, `golden_ratio`, `catalan`, and
  `inf`/`oo`/`infinity` (golden ratio lowers to Qalculate `golden`; other named
  Sage constants such as `euler_gamma`, `log2`, `khinchin`, `glaisher`,
  `twinprime`, and `mertens` are rejected). PARI/GP supports `pi`/`π` (`Pi`),
  `e` (`exp(1)`), `i`/`I` (`I`), and
  `inf`/`oo`/`infinity` (`oo`), and rejects the named Sage constants with a
  PARI/GP diagnostic.
- `#name` physical constants on SageMath and SymPy use `scipy.constants` from
  the active backend's Python. They are approximate runtime floats with CODATA
  provenance; no SciPy numeric values are hardcoded. Qalculate! instead uses
  its curated built-in catalog of verified Qalculate! metadata for 19 physical
  constants (`#c`/`#speed_of_light`, `#h`/`#Planck`, `#hbar`, `#G`, `#g`,
  `#e`/`#elementary_charge`, `#eV`, `#R`/`#gas_constant`, `#alpha`, `#N_A`,
  `#k`/`#Boltzmann`/`#k_B`, `#sigma`, `#Rydberg`, `#m_e`, `#m_p`, `#m_n`,
  `#u`/`#atomic_mass`, `#epsilon_0`, `#mu_0`) with static values, units, titles,
  descriptions, and `Qalculate! built-in catalog` provenance; `#Wien` and
  unknown constants are rejected in lowering. Maxima has no physical
  constants: `#name` input is rejected before worker dispatch, and the catalog
  shows its friendly unavailable note with no rows. PARI/GP also has no
  physical constants or constants catalog: `#name` input is rejected before
  worker dispatch (`unsupported by PARI/GP backend: physical constants catalog;
  select SageMath in Settings for physical constants catalog.`), and the
  catalog shows `Physical constants are unavailable in the PARI/GP backend;
  select SageMath in Settings for physical constants.` with no rows. GNU
  Octave likewise has no physical constants or constants catalog: `#name` input
  is rejected before worker dispatch (`unsupported by GNU Octave backend:
  physical constants catalog; select SageMath in Settings for physical
  constants catalog.`), and the catalog shows `Physical constants are
  unavailable in the GNU Octave backend; select SageMath in Settings for
  physical constants.` with no stale Sage, SciPy, or Qalculate! rows. Julia
  likewise has no physical constants or constants catalog: `#name` input is
  rejected before worker dispatch (`unsupported by Julia backend: physical
  constants catalog; select SageMath in Settings for physical constants
  catalog.`), and the catalog shows `Physical constants are unavailable in the
  Julia backend; select SageMath in Settings for physical constants.` with no
  stale Sage, SciPy, or Qalculate! rows.
- On SageMath and SymPy the Constants catalog starts with 12 static Sage
  mathematical constants; a missing SciPy leaves those 12 static entries usable
  and shows a friendly unavailable warning with **Retry** naming the active
  Python (for example `SciPy is not available in the configured SymPy Python;
  physical constants are unavailable.`). On a backend switch, old runtime SciPy
  entries are cleared and the runtime catalog reloads from the new backend;
  SageMath and SymPy keep the 12 static entries during loading, Qalculate!
  installs its built-in `Qalculate!` catalog as Ready immediately with no Sage
  or SciPy rows, and Maxima, PARI/GP, GNU Octave, and Julia show the
  unavailable state with no rows (no stale Sage, SciPy, or Qalculate! entries).
- When SciPy is missing on SageMath/SymPy, the `#` picker keeps static entries
  with an unavailable note for physical constants, and `#name` evaluation
  reports a friendly error such as `physical constants are unavailable because
  SciPy (scipy.constants) could not be imported: ...` while the worker
  survives. On Qalculate! the worker reports its built-in `StaticCatalog`
  constants response (`Qalculate! uses its built-in constants catalog; runtime
  SciPy physical constants are unavailable; select SageMath in Settings for
  runtime SciPy constants.`), while `BrowserState` keeps the built-in
  Qalculate! catalog Ready; no worker call is needed at display time.
- Unit-bearing `#name` constants compose with unit conversions on SageMath and
  Qalculate!. On SymPy, `#name` values are scalar approximate floats without
  unit metadata because units and conversions are unsupported, and Maxima,
  PARI/GP, GNU Octave, and Julia reject physical constants and units entirely.
  A custom manifest can
  declare `[catalog] kind = "inline"` with `[[catalog.constants]]` entries
  (`slug`, `token`, `title`, `description`, `value`, `aliases`, and optional
  `units`, `physical`, `category`, `latex`, `provenance`), or `kind =
  "external"` with a relative `.json`/`.toml` metadata `path` confined to the
  manifest directory; both become static `ConstantSource::Manifest` rows in
  the browser, `#` picker, inline help, and quick fixes with the manifest
  display name as provenance. `kind = "worker"` loads the worker's runtime
  physical-constants catalog (SciPy constants on SageMath/SymPy), `kind =
  "qalculate"` uses the built-in Qalculate! catalog, and `kind = "none"` (the
  custom default) shows a capability-aware unavailable state with no stale
  rows.

### Switching and history provenance

- Saving a backend change shuts down the old worker and spawns the new one.
  Pending entries are marked cancelled (`Cancelled`) while completed history
  and selection are preserved.
- Switching clears stale replay warnings (as does the focusable **Dismiss**
  button on a replay warning, which shows `⚠ Warning:` severity and wrapped
  detail below the header), clears the result-card unit picker
  and assist popup, clears the old runtime constants catalog, restores the 12
  static Sage mathematical constants fallback on SageMath/SymPy, installs the
  built-in Qalculate! catalog as Ready on Qalculate! (no Sage or SciPy rows),
  shows the unavailable note with no rows on Maxima, PARI/GP, GNU Octave, and
  Julia, and re-lowers the live input preview for the new backend.
- Completed history is not replayed into another backend, and session
  variables do not transfer; each backend worker starts a fresh namespace.
- Every history entry stores its producing `backend` in `history.json`
  (legacy entries default to SageMath); custom manifest slugs are preserved,
  and unknown/removed custom ids deserialize permissively and stay readable
  with their raw id. Rail cards, Desk result cards, and Desk history rows show
  a `SageMath`, `SymPy`, `Maxima`, `Qalculate!`, `PARI/GP`, `GNU Octave`,
  `Julia`, or custom manifest display-name provenance badge (raw id when
  unavailable).
- Result-card copy labels follow the entry's backend: `Copy Sage`,
  `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`,
  `Copy Julia`, or `Copy <custom code_label>` (raw custom id fallback when the
  manifest is unavailable). Desk history tooltips use `Sage:`,
  `SymPy code:`, `Maxima code:`, `Qalculate! code:`, `PARI/GP code:`,
  `Octave code:`, `Julia code:`, or `<custom code_label> code:` (raw custom id
  fallback when the manifest is unavailable). Selecting an older entry after
  switching or removing a manifest
  keeps its original label, badge, and copied code.
- The Help panel's concise `Category · Backend` meta line names the active
  backend (`Getting started · SageMath`, `Calculus · SymPy`, `Getting
  started · Maxima`, `Getting started · Qalculate!`, `Getting started ·
  PARI/GP`, `Getting started · GNU Octave`, `Getting started · Julia`, or a
  custom manifest display name/raw id), and its expanded **Details**
  disclosure shows the full readable active-backend capability limits and
  manifest metadata; for SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, Julia,
  and custom manifests it lists unavailable feature families from the manifest
  capability table and points to SageMath in Settings while retaining the
  existing Sage-oriented help content. Manifest load errors are also surfaced
  in Help.

### TOML backend manifests

`src/cas/manifest.rs` defines the strict, offline, schema-versioned TOML
manifest model (`schema_version = 2`), validation, directory loader, and
generic `ManifestLowering` engine. Canonical built-in examples live in
`src/cas/manifests/sage.toml`, `src/cas/manifests/sympy.toml`,
`src/cas/manifests/maxima.toml`, `src/cas/manifests/qalculate.toml`,
`src/cas/manifests/pari_gp.toml`, `src/cas/manifests/octave.toml`, and
`src/cas/manifests/julia.toml`.
`src/cas/registry.rs` loads those built-ins
plus user manifests from `$XDG_CONFIG_HOME/localcas/manifests` (normally
`~/.config/localcas/manifests`, `.toml` files sorted by file name; a missing
directory is normal). Built-in ids are reserved; user manifests cannot shadow
built-ins, duplicate another user id, or reuse another manifest's
`override_key`. Invalid files, reserved/duplicate ids, and override-key
collisions are collected as per-file errors and surfaced in the header,
Settings, and Help without blocking built-ins or other valid user manifests.

Schema v2 tables are:

- `[backend]`: `id` (built-in id or custom lowercase `[a-z0-9_]+` slug, 1-48
  chars), `display_name`, `code_label`, `error_label`, `raw_code_label`,
  `thread_prefix`, `override_key`, optional `override_env`. `override_env` is
  honored as the environment fallback for the Python interpreter in
  `python_probe` mode without a target; when `[discovery.target]` is declared
  it must equal `discovery.target.program_env`, and it is rejected for
  `direct` discovery without a target.
- `[discovery]`: `mode = "python_probe" | "direct"` (default
  `python_probe`). `python_probe` requires `probe`, ordered
  `[[discovery.candidates]]` (`program`, optional `args`),
  `missing_interpreter_error` (`{failures}`), and `discovery_error` (`{err}`),
  and either mode may declare `[discovery.target]` executable validation
  metadata: required `program_candidates`, `version_args`, `missing_error`,
  and optional `version_marker`, `version_source = "stdout" | "stderr" |
  "both"` (default `"both"`), `program_env`, `version_env`, `override_error`,
  and `command_label`, plus `version_regex` (bounded dependency-free regex),
  `startup_error` (`{path}`/`{err}`), and `probe_timeout_secs` (default `5`).
  `direct` allows `mode` and optional `target`, rejects embedded Python scripts,
  has no override field without a target, and otherwise launches its declared
  script or command directly; with a target, runtime validates the target
  executable/version and binds its env to launches. Discovery probes are
  bounded, argv-only, no-shell, offline checks. `python_probe` without a target
  reports `Available` with no version and interpreter detail; `direct` without
  a target reports `Available` with detail `No discovery probe declared`;
  target validation reports the discovered version and target detail.
- `[worker]`: `protocol = "json_lines" | "oneshot_cli"`,
  `startup_timeout_secs >= 1`, optional `args`/`env`/`spawn_error`, and exactly
  one entry point: for `json_lines` relative `embedded_script`, relative
  `embedded_scripts` list, relative `external_script`, or non-empty `command`
  argv; for `oneshot_cli` one relative `external_script` or `command` argv
  plus `input = "stdin" | "arg"` (`arg` needs `args_template` containing
  `{input}` exactly once), optional `timeout_secs`, relative `working_dir`,
  `prelude` lines, `prelude_args` containing `{prelude_file}`, `line_endings =
  "lf" | "crlf" | "none"`, `output_framing = "whole_stdout" | "last_line" |
  "markers"` with `begin_marker`/`end_marker`, `stderr_is_error`,
  `error_exit_codes`, and `[[worker.output_rules]]` (`trim`, `strip_prefix`,
  `strip_suffix`, `replace`, `regex_replace`). One-shot CLI workers spawn one
  argv-only process per evaluation, enforce timeout/kill on cancel, and are
  stateless: their manifests require `session_assignments = false`, `replay =
  false`, `cancellation_strategy = "none"`, and no `worker` catalog.
- `[capabilities]`: all 21 backend feature booleans plus
  `cancellation_strategy` (`"kill_and_replay"` or `"none"`).
- `[catalog]` optional: `kind = "worker" | "none" | "inline" | "qalculate" |
  "external"` (`none` default for custom manifests); `inline` requires
  `[[catalog.constants]]` entries (`slug`, `token`, `title`, `description`,
  `value`, `aliases`, and optional `units`, `physical`, `latex`, `provenance`)
  that may also declare optional `category = "mathematical" | "physical"`
  consistent with `physical`; `external` requires a relative `path` (`.json` or `.toml`)
  confined to the manifest directory, bounded to 256 entries and 256 KiB,
  loaded purely at file/registry load into the same `ConstantSource::Manifest`
  catalog rows with errors reported per manifest/file under `catalog.path`.
- `[syntax]`: `lowering = "manifest" | "builtin_adapter"` (default
  `manifest`), optional `adapter`, raw prefix/operators, templates for
  assignment/constants/calls and calculus/solve/matrix/vector/unit/conversion/
  plot/ODE/PDE/transform constructs, plus `[syntax.constants]`,
  `[syntax.functions]`, `[syntax.units]`, `[syntax.unit_aliases]`, and
  optional `[syntax.unit_prefixes]`. Unit tables map unit tokens for lowering
  only; the exact offline unit catalog metadata (factors, dimensions, previews,
  aliases) remains built-in and manifests cannot declare a separate units
  catalog or external units file.

**When TOML alone suffices vs an adapter script**: TOML alone configures a
local backend whose worker is an existing executable/CLI launched with
`[worker] command`: either a process that already speaks the JSON-lines
protocol or a stateless CLI used through `oneshot_cli` framing and output
rules, with optional `[discovery.target]` validation. Write an adapter script
referenced by `external_script` or `embedded_script` when the backend needs
protocol translation, persistent session handling, custom result normalization
(JSON-lines workers own text/LaTeX normalization), or runtime behavior the
generic templates cannot express.

**Add a backend with TOML without Rust changes**: put a manifest and optional
adapter script in `$XDG_CONFIG_HOME/localcas/manifests`, restart localcas
(the manifest registry loads only at startup; Refresh re-probes existing
loaded entries and does not reload or discover new manifests), then select the
backend from the **CAS backend dropdown** in Settings and evaluate. For example, a minimal
direct manifest can declare `[discovery] mode = "direct"`, `[worker]
external_script = "adapter.py"` (or `command`), capability booleans, an
optional inline `[catalog]`, and `[syntax]` operators/templates; use
`python_probe` when the worker needs an embedded Python script.
External scripts must be relative to the manifest directory, make no `.`/`..`
or absolute path components, stay inside the manifest directory after
canonicalization (symlink escapes rejected), and be executable. Registry
loading discovers, validates, and lists the backend; Save persists `backend`
plus its visible `override_key` in `backend_overrides` (hidden direct no-target
overrides are cleared); generic launch starts the
adapter/command with argv only (no shell interpolation); evaluation,
assignments, constants, replay/restart, provenance, and error labels use the
manifest metadata; and removing the manifest leaves settings/history readable
and reports a clean unavailable error. Built-in behavior is unchanged.

**External adapter script protocol**: schema v2 workers speak the existing
JSON-lines protocol unchanged: requests are `{"type":"ping","id":...}`,
`{"type":"eval","id":...,"kind":"expression|assignment|plot|raw","code":...,
"name":...}` (with `replay: true` for supervisor replay and optional
`plot_params` on plot requests), and `{"type":"constants","id":...}`; replies
are `{"type":"pong","id":...,"sage_version":"<display> <version>"}`,
`{"type":"result","id":...,"ok":true,"latex":...,"text":...,"stdout":...,
"stderr":...,"image_path":...}` with optional `plot_data` (plot variable,
optional x range, finite series labels/expressions/points) or
`{"type":"result","id":...,"ok":false,"error":{"kind":...,"message":...}}`,
and `{"type":"constants","id":...,"ok":true,"available":false,"entries":[]}`.
The plot fields are optional and additive: legacy/custom workers omitting
`plot_params`/`plot_data` keep working and custom workers with `plots = true`
but no structured `plot_data` produce legacy PNG-only result cards. Startup
honors `startup_timeout_secs`; `kill_and_replay` replays successful
assignment/raw requests in order after cancel/crash. Schema v2 JSON-lines workers have no manifest
result-normalization rules, so external/embedded/command adapters must return
already-normalized text/LaTeX and own parsing/wrapper stripping; declarative
`oneshot_cli` workers perform framing, exit-code/stderr mapping, kill-on-
cancel/timeout, and optional `[[worker.output_rules]]` normalization in the
generic adapter.

**Built-in transitional adapters and lowering**: the five core built-in
manifests declare `lowering = "builtin_adapter"` with `adapter = "sage" |
"sympy" | "maxima" | "qalculate" | "pari_gp"` matching their built-in id. This
is a documented transitional escape hatch for complex built-in quirks
(arity-dependent rewrites, Maxima `block([var], ...)` localization,
Qalculate!/PARI/GP identifier/unit/transcendental validation, and proxy output
normalization); validation restricts it to matching built-in ids. The built-in
GNU Octave and Julia manifests use `lowering = "manifest"` through the generic
template engine with capability enforcement and positioned diagnostics
(disabled construct -> standard capability diagnostic before worker dispatch;
missing template -> diagnostic naming manifest/construct), and the generic
capability check permits numeric-only backends (expression/assignment and
integer/division literals with `numeric_evaluation` even when
`symbolic_evaluation` and `exact_rationals` are false; constant declarations
still require `symbolic_evaluation`). The optional
`exact_divide_operator` (`"//"` for Julia) emits exact division only for
statically exact integer/rational operands when `exact_rationals` is
supported; decimals, calls, and variable operands keep `/`. All manifests
still declare capability metadata and syntax templates as canonical schema
examples.

**Security and validation errors**: loading/validation never executes scripts
or processes and never uses the network. Unknown keys at every level are
rejected with TOML paths and line/column when available; validation rejects
control characters in template/command/args/env fields, malformed
ids/override keys/env/unit tokens, and absolute or `./`/`..` script paths.
Launch uses `std::process::Command` argv only; command programs reject empty/
`.`/`..`/control values, env names/values are validated, external scripts
must be executable, and script paths are canonicalized inside the manifest
directory. User manifests are trusted local configuration because selecting
one can execute its declared local script/command; only install manifests you
trust. See `docs/guide/backends.md` for the full schema, protocol, workflow,
and security details.
