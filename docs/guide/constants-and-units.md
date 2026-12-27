# Constants and units

Localcas distinguishes built-in mathematical constants, user-declared symbolic constants, physical constants written with `#name`, and exact offline physical units and conversions. Built-in mathematical constants are available on SageMath, SymPy, and Qalculate!; Maxima supports only basic `pi`, `e`, `i`/`I`, and `inf` (mapped to `%pi`, `%e`, `%i`, `inf`). Physical constants are available on SageMath and SymPy from runtime SciPy and on Qalculate! from its curated built-in catalog; Maxima has no physical constants. Units and conversions are available on SageMath and Qalculate! (SymPy and Maxima reject them before worker dispatch).

## Canonical syntax

- Built-in mathematical constants: `pi` or `π`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, and `inf`/`oo`/`infinity`/`∞` for infinity. On Qalculate! only `pi`, `e`, `i`/`I`, `golden_ratio` (lowered to `golden`), `catalan`, and `inf`/`oo`/`infinity` are supported; the other named Sage constants are rejected with a Qalculate! diagnostic.
- Approximate a constant with `approx(const, digits)`, for example `approx(golden_ratio, 12)`. Qalculate! rejects `approx(...)` with a Qalculate! diagnostic naming SageMath in Settings (fixed display precision).
- Declare a user symbolic constant with `phi = const` (or any valid non-reserved name); it stays symbolic through calculus and results. Qalculate! rejects symbolic constant declarations while still supporting value assignments.
- Write a physical constant with `#` immediately followed by an ASCII name: `#c`, `#hbar`, `#e`, `#m_e`, `#k_B`, `#epsilon_0`, `#g`, and (on SageMath/SymPy) normalized SciPy slugs such as `#speed_of_light_in_vacuum` or `#electron_mass`. On Qalculate! only the curated 19 physical constants in its built-in catalog are accepted; `#Wien` and unknown slugs are rejected in lowering.
- Compose physical constants with units: `#hbar * #c to eV nm` and `#k_B * 300 K to eV`.
- Units attach to numeric literals: `5 m`, `5m`, `5 m/s^2`, `100 km/h`, `1 eV`, `1 kWh`, `25 °C`, and `50 mph`.
- Convert at the end of an expression with `to` or `->`: `5 m to ft`, `50 mph -> km/h`, `5 ft + 2 in to m`, and `2 eV to base`.
- Use the explicit unit escape `unit(m)` for the quantity 1 m (for example `2 * unit(m)` or `phi * unit(m)`).
- Unit expressions support multiplication, division, parentheses `J/(kg K)`, integer or rational powers `m^2`, `s^-1`, `m^(1/2)`, and attached shorthands `m2` and `s-1`.
- SI prefixes, plurals, long aliases, unicode symbols (`Ω`/`ohm`, `Å`, `µ`/`μ`, `°`, `°C`, `°F`), and common physics units are accepted.
- Open the **Constants tab** of the Examples & Formulas browser for the **Constants catalog**: on SageMath and SymPy it lists 12 static Sage mathematical constants plus runtime SciPy physical constants loaded from the active backend's Python, with search, source/category/unit filters, provenance, and copy/insert actions. On Qalculate! it lists the built-in `Qalculate!` catalog (5 mathematical plus 19 physical constants) derived from the same metadata table as lowering, with provenance `Qalculate! built-in catalog`, no Sage or SciPy rows, and no runtime load; its detail pane uses source-aware labels (**Copy insertion**, `Qalculate! token`, `Catalog provenance`) and hides Sage/SciPy-only actions and fields. On backend switch, old runtime SciPy entries clear and reload from the new backend while SageMath and SymPy keep the 12 static entries usable; Qalculate! installs its built-in catalog as Ready immediately; a missing SciPy unavailable message names the active Python (for example `SciPy is not available in the configured SymPy Python; physical constants are unavailable.`). On Maxima the tab shows `Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.` with no static Sage or SciPy rows.
- Typing `#` opens an in-place searchable constants picker that filters aliases, titles, slugs, symbols, values, and descriptions. Selecting a physical constant inserts its preferred conventional short alias (`#c`, `#hbar`, `#k_B`, `#N_A`, ...); selecting a specific alias row inserts that exact alias, and constants without a preferred alias use the fallback `#slug`. Static Sage constants remain available when SciPy is absent, with a friendly unavailable note for physical constants. On Qalculate! the `#` picker lists the curated built-in Qalculate! catalog with no SciPy load; mathematical entries insert bare names and physical entries insert `#preferred_alias` (fallback `#slug`).
- Unit pickers open automatically after `unit(` and after `to ` / `-> ` with trailing whitespace; explicit `Tab` at a unit position such as `9.81 ` opens the full searchable unit picker grouped by category. Typing while a picker is open continues filtering; deleting the trigger, moving away, or focus loss closes it.
- A quiet read-only inline help strip appears as a single weak line in the input card whenever the cursor is on or immediately adjacent to a recognized constant or unit. Constants show their canonical token, description, and value with units (`#c — speed of light in vacuum · 299792458 m s^-1`, and static Sage constants likewise show their token and description); units show their description and prefixable/unit marker (`m — length (metre) · prefixable unit`; prefixed, compound, or non-prefixable units show `· unit`). The strip is read-only and inert (hover/click never inserts text, steals focus, opens a popup, or submits), disappears when the cursor moves off the token, truncates with an ellipsis in narrow windows, works in Rail and Desk layouts and active light/dark/editor color schemes, and never replaces F1/Help, which still opens the full contextual Help panel.
- Quick fixes for units and constants: unit typos use unit metadata and aliases only, so `unit(fot)` or `5 m to fot` offers `Replace fot with ft` (`unit(fot)` rewrites to `unit(ft)`) and `unit(kgg)` offers `Replace kgg with kg` (`unit(kgg)` rewrites to `unit(kg)`); inline unknown constants such as `#spe` and runtime error-card unknown slugs such as `#sped_of_light` offer `Replace with #c` from the active loaded constants catalog only. Constant fixes are skipped when the active constants catalog is unavailable, for raw `sage:`, or when no candidate passes the similarity threshold, and valid assignments (`x = 4`, `phi = const`) or explicit `solve(...)` show no fixes. Shared click, tooltip, and layout behavior is documented in Getting started.
- A conversion error result card such as `5 m to s` offers only dimension-compatible target units (`Replace s with m` rewrites to `5 m to m`, `Replace s with km` rewrites to `5 m to km`, and `Replace s with cm` rewrites to `5 m to cm`) and rewrites only the target span; compatible conversions such as `5 m to ft`, unknown source dimensions, and unrelated diagnostics show no conversion quick fix. Raw `sage:` suppresses all quick fixes.
- **Backend limitations**: units and conversions are available on SageMath and Qalculate!. On SymPy, `5 m`, `unit(...)`, conversions, and unit-bearing physical constants fail before worker dispatch with `unsupported by SymPy backend: units and conversions; select SageMath in Settings for units and conversions.` Maxima rejects the same constructs with `unsupported by Maxima backend: units and conversions; select SageMath in Settings for units and conversions.` On SymPy and Maxima unit picker rows are withheld with a capability note, conversion quick fixes are filtered, inline help appends the capability note for a recognized unit, and the result-card **Convert to…** action is omitted (unit-free scalar next steps for supported operations remain). Physical constants and the constants catalog are unavailable on Maxima with a friendly unavailable note and no static Sage rows. Qalculate! supports units, conversions, `to base`, affine temperatures, gauss, and its curated constants catalog; dimension mismatches still fail before dispatch with Qalculate! diagnostics, and Qalculate! free and bound variables are limited to `x`, `y`, `z`, and `n` (assign other names first).
- Conversion target pickers filter to dimension-compatible units only when the left-hand dimension is reliably inferred (`5 m to ` shows length units including `ft`, `in`, and `km`; `100 km/h to ` shows speed; temperature shows temperature units). When the dimension cannot be inferred, all units are shown grouped by category and searchable, and filtering never guesses a wrong category.
- Successful quantity result cards with a known dimension and at least one compatible unit show a **Convert to…** next step in the wrapped **Next steps** row (for example `5 m`, or the inner `5 m` of an existing `5 m to ft` conversion). Clicking **Convert to…** opens an app-level compatible-unit picker anchored to the button (clicking it again toggles it closed) with a search field and rows that reuse the offline unit picker metadata, grouped by category, filtered to dimension-compatible units only, searchable, and showing signature/description/example hover metadata and selected-row details. Choosing a row submits `<source> to <unit>` (for example `5 m to ft`) as a new pending, selected history entry through the normal bridge path while leaving editor input, diagnostics, assist popups, and focus untouched. Escape dismisses the picker without clearing editor input or disturbing the editor assist popup; an outside click, new submission, selection change, toggle, or entry invalidation also closes it. The picker is clamped inside narrow windows, uses compatible rows only, and works in Rail and Desk layouts and active light/dark/editor color schemes; quantities with unknown dimensions or no compatible units show no **Convert to…** action.

## Alternatives and assumptions

- On SageMath, SymPy, and Maxima, bare identifiers keep their ordinary variable or constant meaning: `5 m` is five meters after a numeric literal, while `5*m` multiplies by variable `m`; `x m` remains implicit multiplication by variables `x` and `m`. On Qalculate!, free identifiers colliding with Qalculate! units (including prefixed spellings), physical constants, or functions are rejected in lowering before worker dispatch; use `5 m`/`unit(m)` quantities and assigned non-colliding variable names.
- A unit is recognized after a numeric literal, inside a conversion target, or inside `unit(...)`; physical constants always require `#` and a single-atom prefix with no whitespace (`#c` works, `# c` is malformed).
- Collision table: on SageMath, SymPy, and Maxima, bare `c`, `h`, `G`, `k`, `R`, `m_e`, `m_p`, `m_n`, `u`, `alpha`, `sigma`, `eV`, `Planck`, `N_A`, `Wien`, and `Rydberg` remain ordinary variables; on Qalculate!, free identifiers colliding with Qalculate! units, physical constants, or functions are rejected in lowering before dispatch, and curated physical constants use the `#` prefix (`#c`, `#e`, `#G`). Bare `e` is Euler's number; bare `i`/`I` is the imaginary unit; use `#e` for elementary charge and `#c` for the speed of light.
- `#name` physical constants on SageMath and SymPy are approximate runtime floats lazily resolved from installed `scipy.constants` in the active backend's Python, with units, uncertainties, and CODATA provenance. On SymPy, physical constants are scalar approximate floats with no unit metadata, so unit-bearing composition such as `#hbar * #c to eV nm` requires SageMath (or Qalculate!'s curated constants). On Qalculate!, `#name` resolves only the built-in Qalculate! catalog's 19 verified physical constants (plus the 5 supported mathematical constants) from static metadata shared with lowering, with units and `Qalculate! built-in catalog` provenance; `#Wien`/unknown constants are rejected in lowering. Maxima has no physical constants: `#name` input, inline help, the `#` picker, and the Constants catalog all explain the Maxima physical-constants limitation instead of showing stale rows. Built-in mathematical constants work on SageMath and SymPy: SageMath uses Sage's exact/symbolic constants; SymPy maps `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, and `log2` to SymPy constants and uses mpmath values at default precision where available for `khinchin`, `glaisher`, `twinprime`, and `mertens` (falling back to symbols if unavailable). Maxima supports only basic `pi`, `e`, `i`/`I`, and `inf` and rejects named Sage constants with an unsupported diagnostic naming the constant and SageMath in Settings. Qalculate! supports `pi`, `e`, `i`/`I`, `golden_ratio`, `catalan`, and `inf`/`oo`/`infinity` and rejects other named Sage constants. Qalculate! free and bound symbolic variables are limited to `x`, `y`, `z`, and `n`; other names must be assigned first, and assignments share a global namespace.
- Unit-bearing physical constants on SageMath carry their SciPy units (`#c` is `m/s`, `#hbar` is `s J`, `#k_B` is `J/K`); dimensionless physical constants remain ordinary scalars. Qalculate! physical constants carry their catalog units (`#c` `m/s`, `#hbar` `J s`, `#k_B` `J/K`) and compose with unit conversions (for example `#hbar * #c to eV nm` and `#k_B * 300 K to eV`). Qalculate! affine temperatures lower `degC`/`degF` to `celsius`/`fahrenheit` and unit gauss `G` to `gauss` (while physical `#G` maps to Qalculate `G`), and exact rational output is used (`fractions exact`), so `5 m to ft` renders `(6250/381) ft`.
- The unit catalog is offline and exact: conversion factors use defined SI factors such as `1 in = 0.0254 m`, `1 eV = 1.602176634e-19 J`, `1 kWh = 3.6 MJ`, and `0 °C = 273.15 K`.
- Base dimensions are length, mass, time, current, temperature, amount, and luminous intensity. Angles (`rad`, `deg`, `°`) are dimensionless factors, so `sin(90 deg)` gives `1`.
- Affine Celsius/Fahrenheit temperatures convert to Kelvin internally for arithmetic: `25 °C` is `298.15 K`; conversion to `°C`/`°F` applies the affine offset, and compound units containing affine temperature units are rejected.
- `to base` converts to SI base units. `to optimal` is deferred and reports a positioned friendly diagnostic suggesting `to base` or an explicit target.
- Symbolic constants such as `phi = const` stay symbolic, compose with units (`phi * unit(m)`), and are excluded from single-argument solve unknown inference and numeric-method variable validation when unresolved.
- The Constants tab searches name, alias, title, description, units, value, and related fields; the source filter offers All, Sage, and SciPy, plus Qalculate! when its built-in catalog is loaded; the category filter offers Mathematical and Physical; a unit text filter and Refresh button are provided. Static Sage entries remain usable offline even if SciPy is unavailable.
- Constants picker selection inserts the preferred conventional short alias for physical constants (`#c`, `#hbar`, `#k_B`, `#N_A`, ...); alias-specific rows insert that exact alias and unaliased constants use the fallback `#slug`. When SciPy is unavailable the picker keeps static Sage constants and shows a friendly unavailable note instead of physical entries.
- Unit picker rows show signature, description, and example metadata; automatic `unit(`/conversion pickers show matching rows (dimension-filtered for conversions when reliably inferrable), while explicit `Tab` at a unit position opens the full catalog grouped by category.
- Unified keyboard model for pickers and completions: `Enter` always evaluates; `Up`/`Down` move the highlighted suggestion while a popup is open (otherwise they recall history); `Tab` or a mouse click accepts the highlighted suggestion; typing filters an open list; and `Esc` dismisses the guided tour first, then an open result-card **Convert to…** picker without clearing editor input or the editor assist popup, then the assist/completion popup, then clears input on a second `Esc`. Popups are non-blocking in both layouts, active color schemes, and narrow windows. The result-card **Convert to…** picker is separate from editor popups: its search field supports typing, `Up`/`Down`, and `Enter` to accept the highlighted compatible unit, `Esc` closes it without clearing editor input or the editor assist popup, and clicking outside or toggling the button closes it.
- **Next steps** are derived from the parsed input AST only (no extra worker/network calls) and require each derived input to compile. Unit-free scalar expressions with one free variable offer **Plot**, **Differentiate**, **Integrate**, and **Solve = 0** instead of a conversion action; quantity expressions offer **Convert to…** when their dimension is known and compatible units exist. The row is hidden for pending/cancelled/error/plot/raw outcomes and kinds, parse failures, constant declarations, and when no valid action exists; **Show steps** and copy actions remain unchanged. Derived submissions (clicking a next step or choosing a conversion unit) create a new pending, selected history entry through the normal bridge path without clearing or replacing the current editor input, diagnostics, assist popup, or focus; worker errors (for example from an unsupported conversion or singular matrix action) appear in the new entry while the worker survives.

## Sage equivalents

- `phi = const` lowers to `phi = var('phi')` on SageMath, `var('phi')` on SymPy, and the quoted symbol `'phi` on Maxima, remaining a symbolic constant in worker state; Qalculate! rejects constant declarations before dispatch.
- On SageMath, `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, and `oo` are Sage's own constants; `approx(golden_ratio, 12)` lowers to `N(golden_ratio, digits=12)`. SymPy uses its corresponding built-in constants and mpmath-backed named constants. Maxima maps `pi`, `e`, `i`/`I`, and `inf` to `%pi`, `%e`, `%i`, and `inf`; named Sage constants are unsupported. Qalculate! lowers `golden_ratio` to `golden`, `inf`/`oo`/`infinity` to `infinity`, and `#c` to `c` (and maps the other curated constants to their Qalculate! names); other named Sage constants are rejected.
- `#c` lowers to `__localcas_physical_constant__('c')`, resolved at runtime through `scipy.constants` in the active SageMath or SymPy backend's Python; on SageMath it also carries unit metadata for unit composition. On Qalculate!, `#c` lowers to the curated Qalculate! name `c` and other `#name` tokens map through the same metadata table used by the built-in catalog.
- `5 m to ft` lowers to `__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')` on SageMath; SymPy and Maxima reject units and conversions before lowering dispatch. On Qalculate!, `5 m to ft` lowers to `5 m to ft`, `25 °C` lowers to `25 celsius`, `77 degF` to `77 fahrenheit`, and `5 G` to `5 gauss`.
- `unit(m)` lowers to `__localcas_unit__('m')` on SageMath and to `1 m` on Qalculate!.
- Raw `sage:` input is untouched and does not interpret `#name` constants.

## Pitfalls and diagnostics

- Incompatible dimensions such as `5 m to s` or `5 m + 2 s`, malformed or unknown units, and non-scalar quantities give positioned parser diagnostics or friendly worker errors while the worker survives.
- Quick-fix catalogs are never mixed: unit typos use unit metadata/aliases, physical-constant typos use the active loaded constants catalog (`#spe` to `#c`, `#sped_of_light` to `#c`), and command/function typos (such as `simplfy(x)` offering `Replace simplfy with simplify`) use the Help command/function registry only. Short queries and loose lookalikes are skipped, and an unavailable active constants catalog suppresses `#name` constant fixes.
- Attached unit exponents are adjacency-only: `m2` and `s-1` work, but `m 2` and `5 m 2` are not exponent shorthand.
- Transcendental functions such as `exp`, `log`, and `ln` require dimensionless arguments; trig accepts dimensionless or angle arguments.
- `sqrt(9 m^2)` carries dimensions and gives `3 m`; rational powers are supported.
- `#` is a single-atom constant prefix, not a comment or general operator: `#` alone, `##`, non-ASCII names, accidental uppercase or malformed slugs, unknown simple names, and `#i`/`#I` get positioned parser diagnostics.
- Unknown `#foo_bar` slug-like names give a friendly worker error naming the constant, and `#i`/`#I` are rejected because bare `i`/`I` are the imaginary unit.
- If SciPy is missing, `#name` evaluation gives a friendly error stating that SciPy (`scipy.constants`) could not be imported while the worker survives and static mathematical constants remain usable. The SciPy catalog shows an unavailable state with Retry whose message names the configured Python, and clears runtime entries on worker generation changes and backend switches; the `#` constants picker keeps static Sage entries with a friendly unavailable note.
- Switching backend resets the runtime constants catalog: SageMath and SymPy keep the 12 static Sage mathematical constants while the new backend loads its SciPy catalog, Qalculate! installs its built-in `Qalculate!` catalog ready with no Sage or SciPy rows, while Maxima shows its friendly unavailable note with no rows and clears stale selection; Sage/SciPy catalog details retain `Copy Sage`/`Copy Python` actions, Qalculate! details use `Copy insertion` with `Qalculate! token` and `Catalog provenance` labels and omit Sage/SciPy-only fields, while calculation result cards use `Copy Sage`, `Copy SymPy`, `Copy Maxima`, or `Copy Qalculate` by entry backend.
- Units and conversions are available on SageMath and Qalculate!; SymPy and Maxima report an unsupported diagnostic for unit quantities, `unit(...)`, and conversions, with capability notes in inline help and pickers and no **Convert to…** action. Physical constants are available on SageMath and SymPy (runtime SciPy) and Qalculate! (curated built-in catalog); Maxima shows the friendly unavailable note in the catalog, `#` picker, and inline help. Qalculate! dimension mismatches and unsupported constants are rejected before worker dispatch with Qalculate! diagnostics naming SageMath in Settings. TOML backend manifests (`{sage,sympy,maxima,qalculate}.toml`) are a pure seam, not the default runtime yet, and there is no dynamic backend loading UI (#94). Backend discovery, constants loading, and manifests are offline with no network access.
- Ordinary typing never opens a popup by itself: only the explicit `#`, `unit(`, and `to `/`-> ` triggers (or explicit `Tab` at a unit position) do. Moving away, deleting the trigger, or losing focus closes an open popup, and typing while it is open filters it. The inline help strip follows the recognized token under the cursor (for example `mean`, `normal`, `#c`, or `m`), shows nothing off-token, for assignment targets, for raw `sage:`, or for prefixes such as `meanings`, and when SciPy is unavailable `#...` physical constants show no strip while static Sage constants still do.
- There are no uppercase Sage class aliases such as `GoldenRatio`, no `NaN`, and no `golden`/`phi` aliases; use raw `sage:` as the escape hatch.
- Built-in constants cannot be assigned, declared with `name = const`, or used as binding variables in calculus, solve, plots, numerical methods, ODEs, PDEs, or transforms.
- `approx(const, digits)` works on symbolic constants on SageMath, SymPy, and Maxima; Qalculate! rejects `approx(...)` with a Qalculate! diagnostic naming SageMath in Settings. Use `to base` or an explicit target instead of `to optimal`.
- Result formatting uses canonical ASCII unit ids in text (`16.40419948 ft`, `1.602176634e-19 J`, `77 degF`) and LaTeX unit notation; repeating rational conversions show 10 significant digits, exact terminating decimals where possible, and scientific notation for extreme magnitudes.
- **Convert to…** is hidden for unit-free scalar results (which show scalar next steps instead), unknown dimensions (`x m`, `5 m + 2 s`), and quantities with no compatible rows; it uses the inner source expression for existing conversions such as `5 m to ft` (offering `5 m to ...`, not `5 m to ft to ...`). Result-card actions never touch the editor draft: choosing a unit appends a new pending selected history entry, preserves editor input/diagnostics/assist state/focus, and surfaces any worker error in that new entry while the worker survives.

## Examples

Declare a symbolic constant:

```localcas
phi = const
```

Differentiate an expression keeping the symbolic constant symbolic:

```localcas
d/dx (phi x^2)
```

Read a built-in Sage mathematical constant:

```localcas
golden_ratio
```

Approximate a built-in constant:

```localcas
approx(golden_ratio, 12)
```

Read a runtime SciPy physical constant with units:

```localcas
#c
```

Compose physical constants with a unit conversion:

```localcas
#hbar * #c to eV nm
```

Convert length to feet:

```localcas
5 m to ft
```

Convert an affine temperature:

```localcas
25 °C to °F
```

Use the unit escape and check square-root dimensions:

```localcas
2 * unit(m)
```

```localcas
sqrt(9 m^2)
```

Evaluate a trig function with an angle unit:

```localcas
sin(90 deg)
```
