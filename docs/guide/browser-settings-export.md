# Browser, settings, and export

Localcas includes an offline Examples, Formulas & Constants browser with a Guide tab, Help panel entry points, two layouts, keyboard shortcuts, guided tour onboarding, settings persistence, and calculation-history export to PDF, Typst, or LaTeX.

## Canonical syntax

- Header **Examples** button opens the non-modal, resizable **Examples, Formulas, Constants & Guide** window (also documented as the Examples, Formulas & Constants browser) with tabs: **Examples**, **Formulas**, **Constants**, and **Guide**.
- The **Guide tab** shows the offline in-app Guide and reference topics with search, topic filtering, a section list, and clickable examples. Search matches title, topic, section, body, and example text case-insensitively; examples load into the editor without auto-running.
- The Help panel in both REPL + help rail and Calculator desk layouts offers **Browse examples**, **Formula collection**, **Constants catalog**, **Guide & reference**, template chips, and **Guided tour**.
- The **Examples tab** has a curated catalog with search, category filters (Getting started, Calculus, Algebra, Physics, Plotting, Advanced), a virtualized list, and click-to-load rows.
- The **Formulas tab** has 500+ independently written formulas, full-text search, subject/topic/level filters, Favorites only, Favorites/Recent lists, virtualized results, and a detail pane with RaTeX preview and copy/insert/favorite actions.
- The **Constants tab** is the **Constants catalog**: 12 static Sage mathematical constants plus runtime SciPy physical constants, search, source filters All/Sage/SciPy, category filter Mathematical/Physical, unit text filter, Refresh, virtualized list, and detail pane.
- **Settings** is opened by the Settings button or `Ctrl+,`; it controls color scheme, layout, Sage Python interpreter override, Pandoc executable override for Copy Typst, export format, Typst template, LaTeX preamble, Clean export (typeset only), and Guided tour replay.
- The shared header **Export** button exports current session history as PDF (default), Typst, or LaTeX using the Settings-controlled format.
- **Layouts**: **REPL + help rail** (default) and **Calculator desk**; switch in Settings or with `Ctrl+Shift+L`.
- The input card in both layouts renders a quiet read-only single-line inline help strip when the cursor is on or immediately adjacent to a recognized command, function, constant, or unit; it shows the canonical name/token plus signature, concise description, and compile-checked example for commands/functions, constant value/units, or unit description and prefixable marker, truncates with an ellipsis in narrow windows, disappears off-token, and never inserts text, steals focus, or submits. F1 or Help still toggles the full contextual Help panel.
- Deterministic quick-fix buttons appear inline next to input diagnostics and on error result cards next to **Copy Sage**, following the shared behavior in Getting started. Examples include `Replace fot with ft`, `Replace kgg with kg`, `Add )`, `Add ]`, `Remove )`, `Remove ]`, `Use == to solve` (`x^2 = 4` to `x^2 == 4`), `Replace simplfy with simplify`, `Replace s with m`, `Solve for x`/`Solve for y`, and `Replace with #c`. Mismatched delimiters such as `(2]`, compatible conversions such as `5 m to ft`, `foo(x)`/`f(x)`, valid assignments (`x = 4`, `phi = const`), and explicit `solve(...)` show no quick fix; raw `sage:` input suppresses all quick fixes, and missing SciPy/catalog hides `#name` fixes.

## Alternatives and assumptions

- Browser selection/filters survive closing the window, layout switches, and scheme changes while the app runs. Browser input loading is a swap: it replaces the current editor text (which is not saved), clears diagnostics, focuses the input, closes the browser, and does not auto-run; press Enter to evaluate.
- The Guide tab, Formula tab, and Constants tab each preserve search/filter state while the app runs; Guide examples behave like other browser inserts and close without auto-running. Guide search tokens are case-insensitive and all must match.
- The Examples catalog cover every implemented friendly feature and uses built-in physical constants for curated physics examples rather than hardcoded values.
- Formula search is case-insensitive over title, subject, topic, tags, description, LaTeX, variable fields, assumptions, notes, alternate forms, constants, example, and Sage equivalent. Levels are Introductory, Intermediate, Advanced, and Graduate. Recent formula ids are capped at 12, deduplicated, and most-recent-first.
- Formula detail Copy Typst converts LaTeX with local `pandoc -f latex -t typst` off the UI thread using the Settings override, shows Converting… while busy, caches finished conversions, and reports retryable inline errors. Copy Sage is disabled with a tooltip when no Sage equivalent exists; Insert into input is disabled when neither friendly example nor Sage equivalent exists.
- Constants catalog has no hardcoded SciPy numeric values and no network access; the worker builds it at runtime from installed `scipy.constants`. Static Sage entries are usable immediately; Loading, unavailable (missing SciPy) with Retry, and error states with Retry are shown; runtime SciPy entries clear on worker generation changes.
- Constants detail actions are Copy name, Copy value, Copy units (disabled when dimensionless), Copy LaTeX, Copy Sage, Copy Python, and Insert into input. Infinity inserts bare `inf`, not a `#` physical constant; `#name` is only for SciPy physical constants.
- Settings persist in `settings.json` under `$XDG_CONFIG_HOME/localcas` (or XDG fallback): layout, color scheme id, Sage Python interpreter override, Pandoc executable, tour completion, export format, Typst template, LaTeX preamble, and export clean flag. Legacy files missing new fields use defaults. Missing or corrupt JSON falls back to defaults without failing startup.
- History persists in `$XDG_DATA_HOME/localcas/history.json` capped at the last 200 entries (pending calculations are not saved). Custom formulas persist in `formulas.json`; favorites/recent in `formula_meta.json`; caches and plots live in `$XDG_CACHE_HOME/localcas/`. The Sage variable namespace starts fresh each launch.
- Color schemes include default Dark Laboratory, White Paper, High Contrast, and curated editor themes (Tokyo Night, Catppuccin Mocha/Latte, Nord, Gruvbox Dark, Solarized Light, Dracula, One Dark, Monokai). Scheme selection applies live while the dialog is open; Save persists, Cancel reverts, unknown saved ids fall back to Dark Laboratory. New plots use the active palette; existing history plots keep their stored styling.
- Export formats: PDF via Typst backend (needs `pandoc` and `typst`), Typst `.typ` (needs `pandoc`), and LaTeX `.tex` (writes document without invoking a compiler). The bundled grape-suite-inspired (MIT) Typst template replaces defaults unless a custom template is set; custom templates must contain `// LOCALCAS_HISTORY_BODY`. Custom LaTeX preamble is prepended around the generated document.
- Export content is terminal history oldest to newest, skipping pending entries. Direct results use `=`, while solve/equation/system/ODE/PDE/transform or relational results use `\Rightarrow`. Raw `sage:` is escaped safely; plots composite their stored image over its background into a sibling `localcas-history-<UTC epoch seconds>-assets/` directory. Missing plot images get a labelled placeholder in full export; errors and cancelled entries are readable.
- **Clean export (typeset only)** / `export_clean: true` emits only typeset input/result mathematics and available plot images in chronological order, omitting raw Sage code, raw/plain input text, plain-text fallbacks, stdout, Sage equivalents, labels/descriptions, error/cancelled text, and pending entries. Entries with no typeset content or available image are omitted completely; if clean mode leaves zero exportable blocks, export returns a friendly error and writes no output file.
- Export saves atomically per file (temp file + rename) to `${XDG_DOWNLOAD_DIR:-$HOME/Downloads}/localcas-history-<UTC epoch seconds>.<ext>` (`.pdf`, `.typ`, or `.tex`), creating directories if needed, with `-1`, `-2`, … suffixes for same-second collisions within one instance. If downloads cannot be used, it falls back to `$XDG_DATA_HOME/localcas`. Exported documents remain after uninstalling.

## Sage equivalents

- The Guide, browser, settings, layouts, and export are local client features rather than math constructs, so there is no Sage math equivalent.
- Copy Sage copies each calculation's compiled Sage lowering (or raw Sage source); raw `sage:` input is never rewritten.
- Constants catalog entries carry Sage definitions/expressions for static constants and `#slug` names plus SciPy keys/Python equivalents for physical constants.
- Formula entries optionally carry a `sage_equivalent`, which Copy Sage copies and Insert into input uses as `sage: <sage_equivalent>` when no friendly example is present.
- Export Typst/PDF conversion uses local `pandoc` and `typst`; LaTeX export writes a standalone `.tex` with an amsmath/amssymb/geometry/graphicx/lmodern preamble by default.

## Pitfalls and diagnostics

- Browser row click or Guide example click replaces the editor input without auto-running and without saving the previous draft; do not expect execution until Enter is pressed.
- Action precedence: `Esc` dismisses the guided tour first, then an open result-card **Convert to…** picker without clearing editor input or the assist/completion popup, then the assist/completion popup, then clears the input; `F1` toggles Help and `Ctrl+,` opens Settings. Quick-fix buttons are ordinary buttons, not autocompletion rows or popups, so they add no `Esc` layer and do not change this precedence.
- Reserved math names (`i`/`I`, built-in constants, commands, and `__` names) apply only to calculator input and guide example loading; browser search, filter, and settings fields accept arbitrary text.
- The guided tour auto-starts when `tour_completed` is not `true`; Finish, Skip, or Esc marks completion and persists best-effort. Replay starts at step 1 without resetting session state. Try it loads `int 1/(1+x^2) dx` without running.
- Result cards in both layouts show **Show steps** and a wrapped **Next steps** row when applicable: scalar unit-free expressions offer Plot/Differentiate/Integrate/Solve = 0, quantities with known dimensions open a searchable grouped compatible-unit **Convert to…** picker, and matrices with known unit-free shapes offer det/inverse/eigenvalues/transpose for square or transpose for non-square. Derived actions and conversion selections append new pending selected history entries without replacing the editor draft, diagnostics, assist popups, or focus; hidden states include pending/cancelled/error/plot/raw outcomes and no valid action, and worker errors from derived entries appear in the new entry while the worker survives.
- Keyboard shortcuts: `Enter` evaluates (queued if busy) and always evaluates even while a popup is open; `Esc` dismisses the tour, then an open result-card **Convert to…** picker without clearing editor input, then the assist/completion popup, then clears input; `Up`/`Down` move the highlighted suggestion while a popup is open (otherwise recall history); `Tab` opens the completion/unit picker when no popup is open and accepts the highlighted suggestion when one is open (clicking a row also accepts it); typing filters an open list; ordinary typing never auto-opens completion; `F1` or Help button toggles help; `Ctrl+,` opens Settings; `Ctrl+Shift+L` switches layout.
- In-place assist popups (constants picker on `#`, unit pickers after `unit(`/`to `/`-> ` or explicit `Tab` at unit positions such as `9.81 `, and enriched completions showing signature/description/example details) work in both REPL + help rail and Calculator desk layouts, active light/dark/editor color schemes, and narrow windows; popups clamp horizontally inside the window and close on moving away or focus loss.
- The read-only inline help strip is not a popup: it follows the recognized token under the cursor, is inert to hover/click (no insertion, focus loss, popup, or submission), disappears off-token, truncates with an ellipsis in narrow windows, works in Rail and Desk layouts and active light/dark/editor color schemes, and coexists with F1/Help, which still opens the full contextual Help panel. The result-card **Convert to…** picker works in Rail and Desk, active color schemes, and narrow windows (clamped inside the window), is searchable and grouped by category, and closes on Escape without clearing editor input, on outside click, toggling, new submission, selection change, or entry invalidation. Examples include `mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])`, `normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)`, `#c — speed of light in vacuum · 299792458 m s^-1`, and `m — length (metre) · prefixable unit`.
- The Export button is disabled with no completed terminal calculations or while exporting; during export it shows Exporting… and only one export runs at a time. Empty history writes no file. Missing `pandoc`/`typst`, invalid templates (including missing `// LOCALCAS_HISTORY_BODY`), conversion failures, or Typst compiler errors produce friendly errors and leave no partial output file.
- LaTeX export does not validate a custom preamble; compile the generated `.tex` with `pdflatex` or another TeX engine to catch invalid custom preambles. Custom Typst templates that import packages may make `typst` consult its own package cache even though localcas itself makes no network requests.
- Export external commands are bounded by timeouts and are killed/reaped on timeout or cancellation. Same-second collision checking is per-instance (check-then-rename) rather than a cross-process lock; avoid simultaneous exports to the same destination if that matters.
- Custom formula Add/Edit validates required fields (title, subject, topic, LaTeX formula, description) and live LaTeX, drops partial blank variable rows, and assigns collision-free `user-...` ids; built-ins are read-only.
- Constants catalog copy actions copy canonical insert names (`golden_ratio`, `#speed_of_light_in_vacuum`), values/expressions, units, LaTeX, Sage, and Python; Insert into input loads the expression without auto-running.
- Missing or corrupt config JSON falls back to empty/default values without panicking; atomic writes clean up temp files on failure and leave existing files untouched.

## Examples

Load a tour/example integral into the editor:

```localcas
int 1/(1+x^2) dx
```

Load a physical-constant example:

```localcas
#c
```

Load a canonical unit conversion; the Guide and Examples browser can insert inputs like this without auto-running:

```localcas
5 m to ft
```
