# Statistical mechanics and formula collection

This topic covers list statistics, statistical-mechanics distribution helpers, partition functions, and the embedded formula collection. List statistics and statistical-mechanics helpers require the SageMath backend; the SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends report statistics helpers as unavailable and statistical-mechanics helpers as advanced Sage-only helpers, rejecting them before worker dispatch with diagnostics naming SageMath in Settings. PARI/GP also rejects vector/list inputs and symbolic transcendentals and has no physical constants or calculus. The formula collection itself is a local client feature available on all backends.

## Canonical syntax

- List statistics: `mean(v)`, `variance(v)`, and `stddev(v)` on a scalar vector/list, for example `mean([1, 2, 3, 4])`.
- Boltzmann factor: `boltzmann(E, T)` returns `exp(-E/T)`.
- Fermi-Dirac distribution: `fermi_dirac(E, mu, T)` returns `1/(exp((E-mu)/T)+1)`.
- Bose-Einstein distribution: `bose_einstein(E, mu, T)` returns `1/(exp((E-mu)/T)-1)` with support `E > mu`.
- Maxwell-Boltzmann distribution: `maxwell_boltzmann(m, T, v)` returns `sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T))`.
- Partition function: `partition(levels, T)` takes a bracket matrix of `[energy, degeneracy]` rows and returns `Z(T) = sum_i g_i*exp(-E_i/T)`.
- Canonical average-energy relation: `U = T^2 * d/dT ln Z`, written using existing differentiation, for example `T^2*d/dT ln(partition([[0, 1], [1, 3]], T))`.
- Formula collection: the embedded **Formulas tab** in the Examples, Formulas & Constants browser contains 500+ independently written standard formulas grouped under six subjects.
- Formula subjects include Mechanics, Thermodynamics & Statistical Mechanics, Electromagnetism & Circuits, Waves, Optics & Modern Physics, Relativity, Astrophysics & Mathematical Toolbox, and Graduate Particle & High-Energy Physics (Standard Model, QED, QCD, QFT, Accelerator Physics, Collider & HEP Phenomenology).
- Formula detail actions include Copy LaTeX, Copy Sage, Copy Typst, Insert into input (or Insert example when the workbench is available), Favorite/Unfavorite, and Add/Edit/Delete for user-added custom formulas.
- Built-in formulas may carry optional backward-compatible `expression` (friendly machine-readable expression), `output_symbol`, and `workbench_unavailable` metadata; custom and older formula files without these fields remain valid with a clear unavailable note. Evaluable entries show an inline **Formula workbench** with an output-first **Substituted expression:** preview and result/unit strip, one numeric input per non-output variable with persistent symbol/meaning/unit labels, searchable dimension-compatible unit pickers, and explicit **Calculate** (or Enter in a field) and **Insert into input** actions.
- The workbench converts chosen input units to each variable's canonical unit and can convert the output to a chosen compatible unit, including affine `degC`/`degF` input/output conversions where supported. Invalid/non-finite values, dimension mismatches, and backend errors show inline on the affected row/status while preserving all entered text and other rows. **Calculate** evaluates once through the normal parser/lowering/worker path with a synthetic request id (no per-keystroke evaluation, no history/selection/editor mutation, stale results discarded including after reselecting the same formula, backend switch cancels pending work and invalidates results); **Insert into input** loads the substituted expression into the editor through the existing swap/close path without auto-running.
- Workbench evaluation uses the active backend's `units_conversions` capability honestly: SageMath and Qalculate! support unit conversion controls, while SymPy, Maxima, PARI/GP, GNU Octave, and Julia show a clear unsupported message naming Settings and disable unit-bearing workbench calculations instead of approximating. Controls are keyboard-reachable with visible focus, accessible names/status announcements, non-color-only `Error:`/`Result:`/`Pending:` text, and wrap without clipping at `1280x800` and `720x440` in light, dark, and High Contrast schemes.

## Alternatives and assumptions

- List statistics use the population convention `1/n` (population variance divides by `n`): `mean([1, 2, 3, 4])` is `5/2`, `variance([1, 2, 3, 4])` is `5/4`, and `stddev([1, 2, 3, 4])` is `sqrt(5)/2`.
- Stat-mech helpers use the `k_B = 1` energy scale convention: `T` denotes `k_B * T_physical`; no `k_B` constant is added by the helpers.
- Values may be exact rationals or symbolic expressions; symbolic constants stay symbolic and compose with stat-mech formulas.
- `approx` and `plot` work on returned expressions, for example `plot(maxwell_boltzmann(1, 1, v), v=0..3)`.
- `partition(levels, T)` requires a bracket matrix literal with at least one row and exactly two columns; malformed shapes give positioned parser diagnostics.
- All arguments are scalar except the partition levels matrix; runtime non-scalars give friendly worker errors and the worker survives.
- Concrete `T <= 0`, or mass `m <= 0` for Maxwell-Boltzmann, gives a friendly worker error; symbolic `T` and `m` stay symbolic.
- There are no distribution objects and no `mean_energy` or `expectation` helper; use the canonical `T^2 * d/dT ln Z` relation or existing entropy formulas. On Maxima, vectors, statistics, and statistical-mechanics helpers are unavailable, so `mean`-style vector statistics, `boltzmann`/`fermi_dirac`/`bose_einstein`/`maxwell_boltzmann`/`partition`, and the `T^2 * d/dT ln Z` example require SageMath. On Qalculate!, statistics helpers are unavailable, statistical-mechanics helpers are rejected as advanced Sage-only helpers, and lists/vectors are unsupported, so the same examples require SageMath; Qalculate! still supports calculus such as `d/dx` for supported scalar expressions and its formula collection. On PARI/GP, list statistics (`mean`/`variance`/`stddev`) are rejected under statistics, `boltzmann`/`fermi_dirac`/`bose_einstein`/`maxwell_boltzmann`/`partition` are rejected as advanced Sage-only helpers, and vectors/lists, calculus, and symbolic transcendentals are unsupported, so the same examples require SageMath; the formula collection remains available and result cards use `Copy PARI/GP`. GNU Octave rejects list statistics (`mean`/`variance`/`stddev`) under statistics and `boltzmann`/`fermi_dirac`/`bose_einstein`/`maxwell_boltzmann`/`partition` as advanced Sage-only helpers with GNU Octave diagnostics naming SageMath in Settings; its supported numeric/matrix/vector/complex subset remains available, and result cards use `Copy Octave`. Julia rejects list statistics (`mean`/`variance`/`stddev`) under statistics and `boltzmann`/`fermi_dirac`/`bose_einstein`/`maxwell_boltzmann`/`partition` as advanced Sage-only helpers with Julia diagnostics naming SageMath in Settings; its supported numeric/exact-rational/matrix/vector/complex/combinatorics subset remains available, and result cards use `Copy Julia`.
- `maxwell_speed`, `mean_energy`, and `expectation` are deferred in v1.
- The formula collection is embedded at compile time with no downloads or runtime asset files; built-in formulas are read-only and user formulas are stored locally.
- Formula search is case-insensitive across title, subject, topic, tags, description, LaTeX, variable symbols/meanings/units, assumptions, notes, alternate forms, constants, example, and Sage equivalent; filters cover subject, topic, level (Introductory, Intermediate, Advanced, Graduate), and a Favorites only toggle.
- Favorites and Recent lists persist; recent formula ids are capped at 12, deduplicated, and most-recent-first. Add/Edit validates required fields and live LaTeX, drops partial blank variable rows, and assigns collision-free `user-...` ids. Editing one field preserves untouched validation errors and save I/O errors until retried or fixed. Deleting a custom formula asks for inline confirmation naming the formula (Confirm delete/Cancel); Cancel preserves the stored formula and favorites, recents, and selection.

## Sage equivalents

- `mean(v)` lowers to the sum of components divided by `n`; `variance(v)` uses the population `1/n` sum of squared deviations; `stddev(v)` is its square root.
- `boltzmann(E, T)` is `exp(-E/T)`.
- `fermi_dirac(E, mu, T)` is `1/(exp((E-mu)/T)+1)`.
- `bose_einstein(E, mu, T)` is `1/(exp((E-mu)/T)-1)` on `E > mu`.
- `maxwell_boltzmann(m, T, v)` is `sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T))` for `m > 0`, `T > 0`.
- `partition(levels, T)` is `sum_i g_i*exp(-E_i/T)`.
- `T^2*d/dT ln(partition([[0, 1], [1, 3]], T))` lowers to `T**2*diff(log(exp(-1/T)*3 + 1), T)` style Sage differentiation.

## Pitfalls and diagnostics

- Variance is population variance (`1/n`), not sample variance (`1/(n-1)`).
- Precedence follows normal arithmetic rules: `^` binds tighter than unary minus (`-v^2` is `-(v^2)`), and `d/dT` differentiates the following expression, so write `T^2*d/dT ln(partition([[0, 1], [1, 3]], T))`.
- Reserved names, built-in constants, and `i`/`I` cannot be assignment targets, symbolic constant names, or variable bindings; declared symbolic constants such as `phi = const` stay symbolic in stat-mech expressions.
- Empty lists, runtime non-vectors, matrices, strings, and non-scalar list entries give friendly worker errors while the worker survives.
- `bose_einstein` uses support `E > mu`; `maxwell_boltzmann` requires `m > 0` and `T > 0` at concrete parameters.
- `partition` with malformed bracket shape is a positioned parser diagnostic; non-scalar energies/degeneracies fail at runtime with a friendly error.
- Symbolic `T` and `m` stay symbolic; concrete invalid values are rejected rather than silently returning complex or divergent expressions.
- `mean_energy`, `expectation`, `maxwell_speed`, and sampling helpers are not implemented in v1.
- On SymPy, `mean`, `variance`, and `stddev` fail with `unsupported by SymPy backend: statistics; select SageMath in Settings for statistics.` and `boltzmann`, `fermi_dirac`, `bose_einstein`, `maxwell_boltzmann`, and `partition` fail as advanced Sage-only helpers; select SageMath in Settings to use them. Maxima rejects the same statistics helpers under statistics and statistical-mechanics helpers under advanced Sage-only helpers, and list/vector statistics are blocked by Maxima's lack of vectors as well. Qalculate! rejects statistics helpers under statistics, statistical-mechanics helpers under advanced Sage-only helpers, and list/vector inputs under vectors, all before worker dispatch with diagnostics naming SageMath in Settings. PARI/GP rejects statistics helpers under statistics, statistical-mechanics helpers under advanced Sage-only helpers, and list/vector inputs under vectors, all before worker dispatch with PARI/GP diagnostics naming SageMath in Settings. GNU Octave rejects statistics helpers under statistics and statistical-mechanics helpers under advanced Sage-only helpers before worker dispatch with GNU Octave diagnostics naming SageMath in Settings; its vectors/matrices work for numeric linear algebra, but `mean`/`variance`/`stddev` and standalone statistical-mechanics helpers remain unsupported. Julia likewise rejects statistics helpers under statistics and statistical-mechanics helpers under advanced Sage-only helpers before worker dispatch with Julia diagnostics naming SageMath in Settings; its vectors/matrices work for numeric/exact linear algebra, but `mean`/`variance`/`stddev` and standalone statistical-mechanics helpers remain unsupported. Formula browsing and formula collection remain available on all backends; formula Sage equivalents can still be copied, while evaluating examples requires a backend that supports the needed features. The Formula workbench requires the active backend's `units_conversions` capability for unit-bearing formulas (SageMath and Qalculate!); other backends show a clear actionable Settings message and disable workbench calculation rather than approximating. Formula Copy Sage/Copy Typst remain local client features, and Qalculate!, PARI/GP, GNU Octave, and Julia result cards use `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, and `Copy Julia` respectively for their lowering.
- In formula details, Copy Sage is disabled with a tooltip when `sage_equivalent` is absent, and the formula Insert action is disabled when neither a friendly example nor a Sage equivalent exists. Built-in non-scalar, relation-only, PDE/field, vector/tensor, multi-output, reserved-symbol or non-friendly output, unused-input, or non-catalog-unit entries show `Workbench unavailable: <reason>`; old/custom formulas without workbench metadata show a clear unavailable note instead of failing silently.
- Custom formula Add/Edit requires title, subject, topic, LaTeX formula, and description; invalid LaTeX is rejected inline. Built-in formulas cannot be edited or deleted.
- Formula Copy Typst uses the same local pandoc integration and settings override as result cards and caches completed conversions; failures show an inline retryable message.
- Formula persistence writes `formulas.json` and `formula_meta.json` atomically; missing or corrupt files load empty defaults without panicking. Optional workbench metadata fields (`expression`, `output_symbol`, `workbench_unavailable`) are omitted when absent, keeping custom formula files backward-compatible.

## Examples

Compute a list mean:

```localcas
mean([1, 2, 3, 4])
```

Compute population variance:

```localcas
variance([1, 2, 3, 4])
```

Compute population standard deviation:

```localcas
stddev([1, 2, 3, 4])
```

Read the Boltzmann factor:

```localcas
boltzmann(E, T)
```

Read the Fermi-Dirac distribution:

```localcas
fermi_dirac(0, 0, T)
```

Read the Bose-Einstein distribution:

```localcas
bose_einstein(E, mu, T)
```

Read the Maxwell-Boltzmann distribution:

```localcas
maxwell_boltzmann(1, 1, v)
```

Construct a partition function from energy/degeneracy rows:

```localcas
partition([[0, 1], [1, 3]], T)
```

Differentiate the log partition function for average energy:

```localcas
T^2*d/dT ln(partition([[0, 1], [1, 3]], T))
```
