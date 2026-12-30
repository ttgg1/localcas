# Browser, settings, and export

Localcas includes an offline Examples, Formulas & Constants browser with a Guide tab, Help panel entry points, two layouts, keyboard shortcuts, guided tour onboarding, settings persistence, and calculation-history export to PDF, Typst, or LaTeX.

## Canonical syntax

- Header **Examples** button opens the non-modal, resizable **Examples, Formulas, Constants & Guide** window (also documented as the Examples, Formulas & Constants browser) with tabs: **Examples**, **Formulas**, **Constants**, and **Guide**.
- The **Guide tab** shows the offline in-app Guide and reference topics with search, topic filtering, a section list, and clickable examples. Search matches title, topic, section, body, and example text case-insensitively; examples load into the editor without auto-running. No-results filtering shows an explicit message with a **Clear filters** action that resets the search and topic filter.
- The Help panel in both REPL + help rail and Calculator desk layouts is compact by default: entry title, one concise `Category · Backend` meta line, wrapped summary, primary actions (**Guided tour** plus up to two contextual example buttons), and one native **Details** disclosure collapsed by default. Expanding **Details** by click or by focusing it and pressing Enter/Space (visible focus ring and accessible expanded state) reveals full syntax, the Sage equivalent, remaining examples, entry notes, **Browse examples**, **Formula collection**, **Constants catalog**, **Guide & reference**, template chips, and readable active-backend capability limits; there is no duplicate capability note outside **Details**. **Details** resets collapsed on first open, contextual entry change, and close/reopen, and preserves expanded state for the same entry across redraws and Rail/Desk layout switches; F1 entry selection and example/template/Guided tour actions are unchanged. Help text wraps in narrow windows and follows active light/dark/editor color schemes; narrow Help opens as a drawer with a Close Help button below 900 px, keeping a 360 px minimum Desk center column, while wide Help stays docked.
- Successful plot result cards in both layouts show **Open interactive plot** after **Copy Sage** when structured plot data or a valid structured cache entry is available; pending/cancelled/error plot entries, raw `sage:` plots, legacy/custom workers without structured `plot_data`, and missing/corrupt cache entries on disk load after restart or when that entry's data is not already loaded in memory never open an interactive window (loaded data stays in memory and a successful resample rewrites the cache; unavailable entries show a disabled button with a tooltip reason and keep the legacy PNG result card). Opening/raising the separate per-entry `egui_plot` plot window never submits a bridge request or mutates history, selection, or editor input. It offers pan/zoom/box zoom/double-click reset, **Reset view**, **Auto-fit**, **Equal aspect**, **Grid**, hover coordinate/nearest-series readouts, series visibility checkboxes, a read-only plot variable display, numeric lower/upper plot-range bound fields with finite/ordered validation and **Reset range** (symbolic bounds read-only), parameter sliders with finite numeric text validation and inline errors, per-parameter/all parameter reset, and clipboard-only **Copy summary**, **Copy CSV**, and **Copy PNG fallback** actions. Valid parameter or numeric range-bound edits debounce about `180 ms`, coalesce to one latest resample without kill/replay or history entries, discard stale responses, show `Pending — updating plot…`, and keep the window/params open on backend error while hiding stale geometry and showing `Plot error: <message>` with **Retry** and **Reset**. The interactive plot window uses a framed header and styled grouped section cards for the range, parameter, series, view, and copy controls while keeping controls focusable and readable in narrow windows. Windows follow the active color scheme live across themed window/plot/card surfaces, controls, validation/status colors, and hover readouts; history PNGs/exports and **Copy Sage** stay unchanged. Structured plot data is cached atomically at `config_dir()/plot_data/<entry_id>.json` (schema version 1, 32 MiB cap, data only, no window params); missing, corrupt, wrong-version, or oversized files are ignored on disk load after restart or when that entry's data is not already loaded in memory, while loaded data stays in memory and a successful resample rewrites the cache.
- The **Examples tab** has a curated catalog with search, category filters (Getting started, Calculus, Algebra, Physics, Plotting, Advanced), a virtualized list, and click-to-load rows. No-results filtering shows an explicit message with a **Clear filters** action that resets the search and category filter.
- The **Formulas tab** has 500+ independently written formulas, full-text search, subject/topic/level filters, Favorites only, Favorites/Recent lists, virtualized results, and a detail pane with RaTeX preview, copy/insert/favorite actions, and an inline **Formula workbench** for machine-readable built-in formula metadata (`expression`, `output_symbol`) or an explicit `workbench_unavailable` reason; old/custom formula files without these optional fields remain valid with a clear unavailable note. The workbench shows an output-first **Substituted expression:** preview/result strip, one numeric row per non-output variable with symbol/meaning and canonical unit chip, searchable dimension-compatible input/output unit pickers, explicit **Calculate** (or Enter in a field), and **Insert into input** for the substituted expression; calculations preserve entered values/other row errors, run once through the normal parser/lowering/worker path with synthetic request ids, never mutate history/selection/editor, and respect the active backend's `units_conversions` capability with an actionable Settings message when unavailable. No-results filtering shows an explicit message with a **Clear filters** action that resets the search and filters.
- The **Constants tab** is the **Constants catalog**: on SageMath and SymPy it lists 12 static Sage mathematical constants plus runtime SciPy physical constants, with search, source filters All/Sage/SciPy, category filter Mathematical/Physical, unit text filter, Refresh, virtualized list, and detail pane. Loading/refreshing shows visible progress (spinner) and disables **Refresh** while a load is in flight; no-results filtering shows an explicit message with a **Clear filters** action that resets the search and filters. On Qalculate! it lists the built-in `Qalculate!` catalog (5 mathematical plus 19 physical constants) with provenance `Qalculate! built-in catalog`, no Sage or SciPy rows, and a Qalculate! source filter. On Maxima, PARI/GP, GNU Octave, and Julia it shows a friendly unavailable note and no rows (PARI/GP, GNU Octave, and Julia have no stale Sage, SciPy, or Qalculate! rows; GNU Octave shows `Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.` and Julia shows `Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.`).
- **Settings** is opened by the Settings button or `Ctrl+,`; it controls the **CAS backend dropdown** (`SageMath (default)`, `SymPy`, `Maxima`, `Qalculate!`, `PARI/GP`, `GNU Octave`, `Julia`, or loaded user-manifest backends), layout, color scheme, **Sage Python interpreter**, **SymPy Python interpreter**, **Maxima executable**, **Qalculate! executable**, **PARI/GP executable**, **GNU Octave executable**, and **Julia executable** overrides (custom manifest override fields follow discovery: Python interpreter for `python_probe` without a target, executable for `[discovery.target]`, hidden for `direct` without a target), Pandoc executable override for Copy Typst, export format, Typst template, LaTeX preamble, Clean export (typeset only), and Guided tour replay. Settings also shows `Active: <status>`, error details when the active backend is in error, `Save switches the active backend to <backend>.` when the draft differs, and a capability summary naming supported and unavailable families for SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia. Settings includes a keyboard-accessible **Reset completion usage** button (tooltip `Clear learned completion usage counters and remove usage.json`) that immediately clears learned completion counters, removes `usage.json`, shows `Completion usage reset.`, and refreshes any open completion popup while keeping Settings open and preserving editor input, history, selection, Settings drafts, and saved settings; it makes no worker or network calls. Opening Settings moves focus to the **CAS backend dropdown** and traps `Tab`/`Shift+Tab` within the dialog controls (wrapping at both ends) so obscured background controls cannot receive focus; `Esc`, backdrop click, **Save**, **Cancel**, or **Guided tour** closes Settings and returns focus to the editor. The dialog exposes the accessible name `Settings` and native labels on its controls, including the visible `CAS backend` label for the dropdown.
- The **CAS backend dropdown** lists all registered backends in registry order (seven built-ins: `sage`, `sympy`, `maxima`, `qalculate`, `pari_gp`, then the built-in GNU Octave manifest `octave` and Julia manifest `julia`; then user manifests sorted by file name). Each option is `label — status`, with status `Checking…`, `Available`, the discovered version string (for example `Maxima — Maxima 5.50.0`, `GNU Octave — GNU Octave 11.3.0`, or `Julia — Julia 1.12.3`), or `Unavailable`; hover tooltips expose full detail/error, a selected detail line below shows `version — detail`, `Available — detail`, `Unavailable — <error>`, or `Checking…`, and the inline hint reads `Auto-detected at startup; Refresh re-probes; overrides take precedence.` The **Refresh** button re-probes all loaded entries with the current draft overrides. Unavailable entries remain selectable/persisted with clean Save errors; unknown valid custom ids show their raw id as `id — Unavailable` plus a warning and actionable detail, and stay readable in history and provenance.
- Discovery runs automatically at startup, whenever Settings opens, and on **Refresh**, using bounded, argv-only, no-shell, offline manifest probes (Python probes use a fixed `5` s timeout; target validation uses `probe_timeout_secs`, default `5` s). Discovery never spawns a worker, changes history or selection, or uses the network; stale generations/draft keys are discarded. Settings overrides take precedence over environment fallbacks and default candidates; editing an override invalidates that entry's cached status until the next Settings open, **Refresh**, or Save/restart, with no probe launch per keystroke. The active backend row uses live worker status when its draft override matches the saved override; other rows and edited drafts use the discovery cache. The manifest registry loads only at startup: **Refresh** re-probes existing loaded entries only and never reloads manifests, so newly added or edited user manifests require restart and then appear automatically in the dropdown.
- The header status pill shows backend state: `Starting…`, `Restarting…`, `● SageMath <version>`, `● SymPy <version>`, `● Maxima <version>`, `● Qalculate! <version>`, `● PARI/GP <version>`, `● GNU Octave <version>`, or `● Julia <version>` (for example `● Qalculate! 5.13.1`, `● PARI/GP 2.19.1`, `● GNU Octave 11.3.0`, or `● Julia 1.12.3`), `<backend> not found — check Settings` for discovery failures (PARI/GP spawn failures report `PARI/GP error — check Settings`; GNU Octave spawn failures report `GNU Octave error — check Settings`; Julia spawn failures report `Julia error — check Settings`), or `<backend> error — check Settings` for other errors. Error status pills are focusable/clickable (`Role::Button`) with the visible focus stroke and open Settings by click, Enter, or Space with full diagnostic details in the tooltip and accessibility description; non-error pills remain non-actionable `Role::Status` text. Header settings errors, `Manifest errors (N)` with per-file details, and replay warnings wrap in a notice area below the top row; replay warnings show `⚠ Warning:` severity, wrapped warning detail, and a focusable **Dismiss** button (tooltip `Dismiss replay warning`) that clears the warning, while switching still clears stale replay warnings. Narrow windows wrap the header actions so buttons remain in-window.
- Backend discovery probes the Settings override first (Settings overrides take precedence over environment fallbacks and default candidates), then SageMath candidates `sage -python`, `python3`, `python`, `/usr/bin/python` for `import sage.all` plus Sage preparsing, or SymPy candidates `python3`, `python`, `/usr/bin/python` for `import sympy`. Maxima validates **Maxima executable** (or `LOCALCAS_MAXIMA_PATH`) or `maxima`/`/usr/bin/maxima` with `maxima --version`, then probes `python3`, `python`, and `/usr/bin/python` for a Python 3 proxy. Qalculate! validates **Qalculate! executable** (or `LOCALCAS_QALC_PATH`) or `qalc`/`/usr/bin/qalc` with `qalc --version`, then probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy that runs one-shot `qalc` invocations with isolated `HOME`/XDG directories and deterministic flags. PARI/GP validates **PARI/GP executable** (or `LOCALCAS_GP_PATH`) or `gp`/`/usr/bin/gp` with `gp --version`, then probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy that owns a persistent `gp -f -q` REPL child in an isolated temporary `HOME` (`LC_ALL=C`) and enforces `LOCALCAS_GP_TIMEOUT_MS` (default `5000` ms); `LOCALCAS_GP_VERSION` passes the validated `PARI/GP <version>` label. GNU Octave validates **GNU Octave executable** (`octave_path` override or `LOCALCAS_OCTAVE_PATH`) or `octave-cli`/`/usr/bin/octave-cli` with `octave-cli --version` (marker `GNU Octave`, shown as `GNU Octave <version>`), then probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy declared by `src/cas/manifests/octave.toml` and embedded as `src/cas/worker/octave_worker.py` that owns a persistent `octave-cli --quiet --no-init-all --no-history --no-line-editing` child and enforces `LOCALCAS_OCTAVE_TIMEOUT_MS` (default `5000` ms); `LOCALCAS_OCTAVE_VERSION` passes the validated `GNU Octave <version>` label and missing discovery includes `failed to find a GNU Octave interpreter`. Julia validates **Julia executable** (`julia_path` override or `LOCALCAS_JULIA_PATH`) or `julia`/`/usr/bin/julia` with `julia --version` (marker `julia`, shown as `Julia <version>` such as `Julia 1.12.3`), then probes `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy declared by `src/cas/manifests/julia.toml` and embedded as `src/cas/worker/julia_worker.py` that owns a persistent base-stdlib `julia --startup-file=no --history-file=no --quiet --color=no` child (no package installs, no network) and enforces `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000` ms); `LOCALCAS_JULIA_VERSION` passes the validated `Julia <version>` label and missing discovery includes `failed to find a Julia interpreter`. Blank override fields auto-detect.
- The shared header **Export** button exports current session history as PDF (default), Typst, or LaTeX using the Settings-controlled format.
- **Layouts**: **REPL + help rail** (default) and **Calculator desk**; switch in Settings or with `Ctrl+Shift+L`.
- The input card in both layouts renders a quiet read-only single-line inline help strip when the cursor is on or immediately adjacent to a recognized command, function, constant, or unit; it shows the canonical name/token plus signature, concise description, and compile-checked example for commands/functions, constant value/units, or unit description and prefixable marker, truncates with an ellipsis in narrow windows while its full help text remains available through its hover tooltip and accessibility description, stays inert and single-row (at most 24 px), disappears off-token, and never inserts text, steals focus, or submits. F1 or Help still toggles the full contextual Help panel.
- Desk history rows and browser Examples/Formulas/Constants/Guide rows expose actionable AccessKit roles (`Role::ListItem` for selectable rows, `Role::Button` for Examples load rows) through the shared `accessible_row_info`/`accessible_row_child` helpers with full untruncated labels and descriptions, explicit AccessKit `selected` state on selectable rows, visual child labels under a hidden accessibility subtree to avoid duplicate announcements, Focus/Click actions, Space/Enter/pointer/AccessKit Click activation, text clicks that do not select labels, and the shared scheme-aware focus stroke. Long content wraps or truncates deliberately with full tooltip and accessibility text: Desk result header input (one line with backend badge kept visible) and long custom badges, raw Sage previews and code/no-LaTeX fallbacks, Rail history input and raw Sage display, the inert one-row inline help strip, fixed-height Examples rows that reserve `Load →` and truncate title/metadata, and one-row compact Rail `Copy Typst failed: <message>` (Desk wraps); existing tooltip strings stay unchanged. Desk result header and Desk history rows use distinct non-color-only monospace glyphs (`…` Pending, `●` Result, `▲` Plot, `×` Error, `○` Cancelled) with scheme colors, and Desk and Rail expose AccessKit `Role::Status` label/detail (including `Error: <message>`); Desk history row descriptions include `Status: <detail>` and Rail cards expose accessible status/detail only. Rail compact height reservations and Help compact layout stay unchanged.
- Deterministic quick-fix buttons appear inline next to input diagnostics and on error result cards next to the backend copy action (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries, **Copy PARI/GP** on PARI/GP entries, **Copy Octave** on GNU Octave entries, **Copy Julia** on Julia entries, or `Copy <custom code_label>` on custom-manifest entries, with raw custom id fallback when the manifest is unavailable), following the shared behavior in Getting started. Examples include `Replace fot with ft`, `Replace kgg with kg`, `Add )`, `Add ]`, `Remove )`, `Remove ]`, `Use == to solve` (`x^2 = 4` to `x^2 == 4`), `Replace simplfy with simplify`, `Replace s with m`, `Solve for x`/`Solve for y`, and `Replace with #c`. Mismatched delimiters such as `(2]`, compatible conversions such as `5 m to ft`, `foo(x)`/`f(x)`, valid assignments (`x = 4`, `phi = const`), and explicit `solve(...)` show no quick fix; raw `sage:` input suppresses all quick fixes, and an unavailable active constants catalog hides `#name` fixes.

## Alternatives and assumptions

- Browser selection/filters survive closing the window, layout switches, and scheme changes while the app runs. Browser input loading is a swap: it replaces the current editor text (which is not saved), clears diagnostics, focuses the input, closes the browser, and does not auto-run; press Enter to evaluate.
- The Guide tab, Formula tab, and Constants tab each preserve search/filter state while the app runs; Guide examples behave like other browser inserts and close without auto-running. Guide search tokens are case-insensitive and all must match.
- The Examples catalog cover every implemented friendly feature and uses built-in physical constants for curated physics examples rather than hardcoded values.
- Formula search is case-insensitive over title, subject, topic, tags, description, LaTeX, variable fields, assumptions, notes, alternate forms, constants, example, and Sage equivalent. Levels are Introductory, Intermediate, Advanced, and Graduate. Recent formula ids are capped at 12, deduplicated, and most-recent-first.
- Formula detail Copy Typst converts LaTeX with local `pandoc -f latex -t typst` off the UI thread using the Settings override, shows Converting… while busy, caches finished conversions, and reports retryable inline errors. Copy Sage is disabled with a tooltip when no Sage equivalent exists; the formula insert action (labeled Insert example when the evaluable workbench is present, otherwise Insert into input) is disabled when neither friendly example nor Sage equivalent exists. Workbench inputs and unit controls use persistent accessible labels including symbol/meaning/unit, keyboard focus, non-color-only `Error:`/`Result:`/`Pending:` status text with AccessKit Status nodes, and wrap at `1280x800` and `720x440` in light, dark, and High Contrast schemes. Optional formula JSON fields `expression`, `output_symbol`, and `workbench_unavailable` are backward-compatible and omitted when absent; built-in formulas are broadly populated, while unsupported relation/vector/PDE/non-numeric entries carry explicit reasons.
- Constants catalog has no hardcoded SciPy numeric values and no network access; the active SageMath/SymPy backend's worker builds it at runtime from installed `scipy.constants`. Qalculate! instead uses its curated built-in catalog (5 mathematical plus 19 physical constants) with static metadata and `Qalculate! built-in catalog` provenance, no Sage/SciPy rows, and no runtime load. On SageMath and SymPy the 12 static Sage mathematical constants are usable immediately; Loading, unavailable (missing SciPy) with Retry naming the active Python (for example `SciPy is not available in the configured SymPy Python; physical constants are unavailable.`), and error states with Retry are shown; runtime SciPy entries clear on worker generation changes and backend switches while static entries remain usable. On SymPy, runtime physical constants are scalar approximate values without unit metadata and do not compose with units. On Qalculate!, physical constants are curated static values with units and compose with conversions; `#Wien`/unknown constants are rejected before dispatch. On Maxima there is no physical-constants catalog: the tab shows `Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.` with no static Sage or SciPy rows, and the `#` picker and inline `#name` help show the capability note. On PARI/GP there is no physical-constants catalog either: the tab shows `Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty with the capability note. GNU Octave likewise has no physical-constants catalog: the tab shows `Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty with the capability note. Julia also has no physical-constants catalog: the tab shows `Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.` with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty with the capability note; Julia maps only basic `pi`, `e` (`exp(1)`), `i`/`I` (`im`), and `inf`/`oo`/`infinity` (`Inf`).
- Constants detail actions are Copy name, Copy value, Copy units (disabled when dimensionless), Copy LaTeX, Copy Sage, Copy Python, and Insert into input; Qalculate! entries label the token action Copy insertion, label the token field `Qalculate! token` and provenance `Catalog provenance`, and hide Sage/SciPy-only actions and fields. Infinity inserts bare `inf`, not a `#` physical constant; `#name` is only for physical constants (SciPy on SageMath/SymPy, curated Qalculate! names on Qalculate!).
- Settings persist in `settings.json` under `$XDG_CONFIG_HOME/localcas` (or XDG fallback): layout, color scheme id, selected `backend` (`"sage"` default, `"sympy"`, `"maxima"`, `"qalculate"`, `"pari_gp"`, `"octave"` for the built-in GNU Octave manifest, `"julia"` for the built-in Julia manifest, or a valid custom manifest slug; missing legacy or unrepresentable values fall back to SageMath while valid unknown custom ids stay persisted and show a clean unavailable error), `backend_overrides` keyed by each manifest `override_key` (including `octave_path` for GNU Octave and `julia_path` for Julia; legacy `sage_python`, `sympy_python`, `maxima_path`, `qalc_path`, and `gp_path` fields are migrated and mirrored), Pandoc executable, tour completion, export format, Typst template, LaTeX preamble, and export clean flag. User backend manifests load from `$XDG_CONFIG_HOME/localcas/manifests` sorted by file name at startup and appear in the **CAS backend dropdown** with manifest labels, availability status, and capability summaries; newly added or edited manifests require restart, and **Refresh** re-probes existing loaded entries only. Invalid manifests report per-file errors in the header/Settings/Help without blocking built-ins. Save applies a backend change or active-backend override change by switching/restarting the worker; inactive overrides persist for the next time that backend is selected; Cancel discards drafts. Legacy files missing new fields use defaults. Missing or corrupt JSON falls back to defaults without failing startup.
- History persists in `$XDG_DATA_HOME/localcas/history.json` capped at the last 200 entries (pending calculations are not saved). Each entry stores its producing `backend` (legacy entries default to SageMath), shown as a provenance badge using built-in `SageMath`, `SymPy`, `Maxima`, `Qalculate!`, `PARI/GP`, `GNU Octave`, `Julia`, or another manifest's `display_name` (raw custom id fallback when unavailable) in Rail cards, Desk result cards, and Desk history rows; result-card copy labels are `Copy Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, `Copy Julia`, or `Copy <custom code_label>` from the entry backend (raw custom id fallback when unavailable). Desk history tooltips use `Sage:`, `Qalculate! code:`, or `<code_label> code:` (for example `SymPy code:`, `Maxima code:`, `PARI/GP code:`, `Octave code:`, `Julia code:`, or `<custom code_label> code:`, raw custom id fallback). Older entries keep their provenance and copy labels after a backend switch or manifest removal.
- Switching backend shuts down the old worker, marks pending entries `Cancelled` while preserving completed history and selection, clears stale replay warnings, clears the result-card unit picker and assist popup, resets the runtime constants catalog (SageMath and SymPy keep the 12 static Sage mathematical constants while loading; Qalculate! installs its built-in catalog ready with no Sage/SciPy rows; Maxima, PARI/GP, GNU Octave, and Julia show friendly unavailable notes with no rows; custom manifests with `inline` install their manifest-defined catalog ready, `worker` reloads the worker runtime constants catalog (SciPy constants on SageMath/SymPy), `qalculate` uses the built-in catalog, and `none` shows a capability-aware unavailable note with no stale rows), and re-lowers the live preview. Completed history is not replayed into the new backend and session variables do not transfer; each backend worker starts a fresh namespace.
- Custom formulas persist in `formulas.json`; favorites/recent in `formula_meta.json`; accepted-completion usage persists atomically in `usage.json` under `$XDG_CONFIG_HOME/localcas` (missing, corrupt, or wrong-version files load as an empty store; **Reset completion usage** removes the file); caches and plots live in `$XDG_CACHE_HOME/localcas/`; structured interactive plot data is cached per history entry at `<config_dir>/plot_data/<entry_id>.json` (schema version 1, atomic write, data only, 32 MiB cap; missing/corrupt files are ignored on disk load after restart or when not already loaded in memory and fall back to the legacy PNG result card, while loaded data stays in memory and resamples rewrite the cache). The active backend's variable namespace starts fresh each launch.
- Color schemes include default Dark Laboratory, White Paper, High Contrast, and curated editor themes (Tokyo Night, Catppuccin Mocha/Latte, Nord, Gruvbox Dark, Solarized Light, Dracula, One Dark, Monokai). Scheme selection applies live while the dialog is open; Save persists, Cancel reverts, unknown saved ids fall back to Dark Laboratory. New plots use the active palette; existing history plots keep their stored styling; open interactive plot windows follow the active scheme live (curve colors, window/plot/card surfaces, controls, grid, axes, text, validation/status colors, and hover readout) while stored history PNGs and exports remain unchanged. All 12 color schemes keep their existing scheme ids, names, and plot palettes; semantic UI text (weak/hint text, error messages, warnings, and accent hyperlink/quick-fix button labels) and quick-fix buttons meet WCAG AA contrast (at least 4.5:1) over their actual backing `background`, `surface`, `input_bg`, and resting/hovered/active button fills. Selected rows in the Formulas, Constants, and Guide browser tabs use the scheme's selection text color on the selection fill so selected labels stay legible; unselected row colors, click/truncation/tooltip behavior, and selection-over-hover precedence stay unchanged. Focused custom Desk history rows and custom browser rows (Examples, Formulas, Constants, Guide) paint a shared scheme-aware focus stroke (accent for unselected rows, selection text color on selected rows) that remains legible over hover/selection fills and preserves selected-row text contrast and row layout; native widgets use native egui focus visuals. Structured plot cache files live under `<config_dir>/plot_data` and are ignored when missing, corrupt, wrong-version, or oversized; on disk load after restart (or when that entry's data is not already loaded in memory) they disable **Open interactive plot** with a tooltip and fall back to the legacy PNG result card, while loaded data stays in memory and a successful resample rewrites the cache. Among built-in backends, structured plot data is produced only by the SageMath backend (built-in non-Sage backends have `plots` unavailable, and custom JSON-lines workers with `plots = true` may optionally emit `plot_data`; custom workers without `plot_data` fall back to the legacy PNG result card).
- Export formats: PDF via Typst backend (needs `pandoc` and `typst`), Typst `.typ` (needs `pandoc`), and LaTeX `.tex` (writes document without invoking a compiler). The bundled grape-suite-inspired (MIT) Typst template replaces defaults unless a custom template is set; custom templates must contain `// LOCALCAS_HISTORY_BODY`. Custom LaTeX preamble is prepended around the generated document.
- Export content is terminal history oldest to newest, skipping pending entries. Direct results use `=`, while solve/equation/system/ODE/PDE/transform or relational results use `\Rightarrow`. Raw `sage:` is escaped safely; plots composite their stored image over its background into a sibling `localcas-history-<UTC epoch seconds>-assets/` directory. Missing plot images get a labelled placeholder in full export; errors and cancelled entries are readable.
- **Clean export (typeset only)** / `export_clean: true` emits only typeset input/result mathematics and available plot images in chronological order, omitting raw Sage code, raw/plain input text, plain-text fallbacks, stdout, Sage equivalents, labels/descriptions, error/cancelled text, and pending entries. Entries with no typeset content or available image are omitted completely; if clean mode leaves zero exportable blocks, export returns a friendly error and writes no output file.
- Result, error, and plot card copy actions (Copy LaTeX, Copy Typst, Copy text, and the backend copy action) show a brief inline visible confirmation (`Copied LaTeX.`, `Copied Typst.`, `Copied text.`, or `Copied <backend>.`) exposed as AccessKit `Role::Status`, wrapping beside the action row, replacing any previous confirmation, clearing automatically after about 2.5 seconds, and leaving focus, history, and selection unchanged.
- Result-card plot pictures in Rail and Desk have a bottom-right drag-resize handle with a visible grip, resize cursor, tooltip, and accessible `Role::Button` labelled `Resize plot image` with current-size and keyboard/reset instructions. Dragging or focused arrow keys resize aspect-locked with clamped minimum/maximum and responsive narrow-layout column limits; double-click, Enter, Home, Space, or the visible **Reset plot size** action restores the default size. Focus/hover uses the active scheme accent stroke and visible grip/reset controls (no color-only state). Resize state is session-local per entry and never persists; resizing never changes history, selection, editor input, exports, stored plot PNG/background snapshots, structured plot cache, or worker state. The separate interactive plot window already resizes via its native OS window frame, and its pan/zoom/copy behavior is unchanged.
- Export saves atomically per file (temp file + rename) to `${XDG_DOWNLOAD_DIR:-$HOME/Downloads}/localcas-history-<UTC epoch seconds>.<ext>` (`.pdf`, `.typ`, or `.tex`), creating directories if needed, with `-1`, `-2`, … suffixes for same-second collisions within one instance. If downloads cannot be used, it falls back to `$XDG_DATA_HOME/localcas`. Exported documents remain after uninstalling.

## Sage equivalents

- The Guide, browser, settings, layouts, and export are local client features rather than math constructs, so there is no Sage math equivalent.
- Backend selection and capability metadata live in `src/cas/mod.rs` (`BackendCapabilities::sage()`/`sympy()`/`maxima()`/`qalculate()`/`pari_gp()`) and manifest capabilities (including the built-in GNU Octave manifest `src/cas/manifests/octave.toml` and Julia manifest `src/cas/manifests/julia.toml`) in `src/app/state.rs`/`chrome.rs`; the ADR is `docs/adr/0001-multiple-cas-backends.md`.
- Copy Sage copies a SageMath entry's compiled Sage lowering (or raw Sage source); `Copy SymPy` copies a SymPy entry's compiled explicit SymPy code; `Copy Maxima` copies a Maxima entry's compiled explicit Maxima code; `Copy Qalculate` copies a Qalculate! entry's compiled explicit Qalculate! code; `Copy PARI/GP` copies a PARI/GP entry's compiled explicit GP code (for example `factor(x^2 - 1)` → `factor(x^2-1)`, `det([1,2;3,4])` → `matdet([1, 2; 3, 4])`); `Copy Octave` copies a GNU Octave entry's generic manifest lowering (for example `2x + 3` → `2*x+3`, `det([1,2;3,4])` → `det([1, 2; 3, 4])`, `polar(2, pi/3)` → `((2)*exp(1i*(pi/3)))`), and `Copy Julia` copies a Julia entry's generic manifest lowering (for example `1/3` → `1//3`, `det([1,2;3,4])` → `det([1 2; 3 4])`, `polar(2, pi/3)` → `((2)*exp(im*(pi/3)))`, `5!` → `factorial(big(5))`). Labels follow the entry's producing backend, and raw `sage:` input is never rewritten.
- Constants catalog entries carry Sage definitions/expressions for static constants and `#slug` names plus SciPy keys/Python equivalents for physical constants; Qalculate! entries carry its curated built-in catalog metadata, values, units, aliases, and `Qalculate! built-in catalog` provenance; PARI/GP, GNU Octave, and Julia have no catalog entries (unavailable note, no stale rows).
- Formula entries optionally carry a `sage_equivalent`, which Copy Sage copies and Insert into input uses as `sage: <sage_equivalent>` when no friendly example is present.
- Help panel capability limits inside expanded **Details** and the Settings capability summary name unavailable SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia feature families and point to SageMath in Settings; unsupported SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia input fails before worker dispatch with a diagnostic naming SageMath in Settings. TOML backend manifests (`schema_version = 2`, canonical built-ins in `src/cas/manifests/{sage,sympy,maxima,qalculate,pari_gp,octave,julia}.toml`) drive the app runtime: `BackendRegistry` loads built-ins plus user manifests from `$XDG_CONFIG_HOME/localcas/manifests` at startup, Settings renders a **CAS backend dropdown** (with availability/version/discovered status, detail/error line, tooltips, and **Refresh**; unavailable and unknown custom entries stay selectable/persisted) and one override field per manifest with manifest labels/capabilities, histories and copy actions use manifest provenance, and custom manifests plus the built-in GNU Octave and Julia manifests lower through the generic `manifest` engine while the five core built-ins use the documented transitional `builtin_adapter` escape hatch. User manifests cannot shadow built-ins, duplicate ids, or collide on `override_key`; invalid files, reserved/duplicate ids, and unsafe paths/commands report per-file errors in the header, Settings, and Help without blocking built-ins. Schema v2 declares Maxima/Qalculate!/PARI/GP/GNU Octave/Julia executable validation under `[discovery.target]` (GNU Octave uses `octave-cli --version`, marker `GNU Octave`, override `octave_path`, env `LOCALCAS_OCTAVE_PATH`/`LOCALCAS_OCTAVE_VERSION`; Julia uses `julia --version`, marker `julia`, override `julia_path`, env `LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION`; also allowed in direct mode with optional `version_regex`, `probe_timeout_secs`, and `startup_error`), supports declarative stateless `oneshot_cli` argv-only workers with prelude/framing/timeout/kill/output rules, and can load bounded `[catalog] kind = "external"` JSON/TOML constants metadata (256 entries / 256 KiB limit) confined to the manifest directory purely at file/registry load; worker launch scripts are confined to the manifest directory (no shell interpolation, no `./`/`..`/absolute script paths, executable bit checked), and validation rejects unknown keys and control characters in templates/commands/env while loading never executes scripts. Schema v2 JSON-lines workers have no manifest result-normalization rules, so external adapter scripts own output shaping (one-shot CLI workers use optional declarative output rules); selecting a user manifest can run its local script/command, so only install trusted manifests. Backend probing, execution, manifests, and constants loading are offline with no network access. Discovery probes are bounded, argv-only, no-shell, offline checks that run at startup, when Settings opens, and on **Refresh**; overrides take precedence, override edits invalidate the cached status without per-keystroke probing, and new or edited manifests require restart.
- Export Typst/PDF conversion uses local `pandoc` and `typst`; LaTeX export writes a standalone `.tex` with an amsmath/amssymb/geometry/graphicx/lmodern preamble by default.

## Pitfalls and diagnostics

- Browser row click or Guide example click replaces the editor input without auto-running and without saving the previous draft; do not expect execution until Enter is pressed.
- Action precedence: `Esc` dismisses the guided tour first, then an open result-card **Convert to…** picker without clearing editor input or the assist/completion popup and restores editor focus, then the assist/completion popup, then clears the input; Escape handling is gated to the focused editor or an active popup so Escape from other focused controls does not clear or steal editor focus. `F1` toggles the compact Help panel (resetting **Details** collapsed on close/reopen; below 900 px an explicit open uses a non-modal overlay drawer with a focusable Close Help control) and `Ctrl+,` opens Settings. In Help, Tab reaches the **Details** header and Enter/Space expands or collapses it. Quick-fix buttons are ordinary buttons, not autocompletion rows or popups, so they add no `Esc` layer and do not change this precedence.
- Reserved math names (`i`/`I`, built-in constants, commands, and `__` names) apply only to calculator input and guide example loading; browser search, filter, and settings fields accept arbitrary text.
- The guided tour auto-starts when `tour_completed` is not `true`; Finish, Skip, or Esc marks completion and persists best-effort. The callout is an accessible region with a status-role step/progress label (`Step <n> of 8: <title>`), native keyboard-focusable buttons with a visible focus ring, and active-tour shortcuts `Alt+Left`/`Alt+Right` (back/next; `Alt+Right` finishes on the last step), `Alt+T` (Try it on the demo step), and `Esc` (skip); ordinary typing and `Enter` still reach the editor. Navigating, finishing, skipping, or pressing Esc restores editor focus unless Settings is open. Replay starts at step 1 without resetting session state. Try it loads `int 1/(1+x^2) dx` without running. The plots step says plot commands render scheme-styled plots in history or the result card and successful plot cards offer **Open interactive plot** for a separate window with pan/zoom, parameter sliders, series visibility, and copy actions before mentioning raw `sage:` input.
- Suitable completed scalar result cards also show **Inspect** (same view as the explicit `inspect(expr)` command) next to **Show steps** / **Next steps**; Inspect open/copy/insert/update actions leave history/selection unchanged (Insert edits only the editor without evaluating and is offered only for friendly-parseable text), close with Esc or **Close Inspect** restoring editor focus, and show honest per-section unsupported notes. Formulas in the Inspect view and its full plot window are typeset through the shared math renderer (unparseable or unrasterizable formulas fall back to monospace) while Copy/Insert actions remain, and the Inspect window and its full plot window use a framed header and styled grouped section cards. Expression cards/rows expose Copy and valid Insert, while tables/summaries expose Copy/CSV/text actions; extended analyses that are not implemented appear explicitly as Not computed gaps.
- Result cards in both layouts show **Show steps** and a wrapped **Next steps** row when applicable: scalar unit-free expressions offer Plot/Differentiate/Integrate/Solve = 0, quantities with known dimensions open a searchable grouped compatible-unit **Convert to…** picker (search focused on open with a persistent accessible name and description, keyboard-selected rows scrolled into view, metadata outside the scrolling list), and matrices with known unit-free shapes offer det/inverse/eigenvalues/transpose for square or transpose for non-square. Successful plot result cards instead keep their **Copy Sage** / export / legacy PNG behavior, add a session-local drag-resize corner handle with **Reset plot size** and keyboard/accessibility resizing, and add **Open interactive plot** gated on completed friendly structured plot data or cache; derived actions and conversion selections append new pending selected history entries without replacing the editor draft, diagnostics, or assist popups, and restore editor focus on close; hidden states include pending/cancelled/error/plot/raw outcomes and no valid action, and worker errors from derived entries appear in the new entry while the worker survives. Desk result cards render value math (including multi-line `steps(...)` output) at normal result text size without a plot-height cap, while Rail history cards keep the height-bounded preview so fixed-height rows stay bounded.
- Keyboard shortcuts: `Enter` evaluates (queued if busy) and always evaluates even while a popup is open; `Esc` dismisses the tour (restoring editor focus), then an open result-card **Convert to…** picker without clearing editor input and restores editor focus, then the assist/completion popup, then clears input (gated to the focused editor or an active popup); while the tour is active, `Alt+Left`/`Alt+Right` go back/next (`Alt+Right` finishes on the last step) and `Alt+T` activates Try it on the demo step without taking typing or `Enter` from the editor; `Ctrl+Space` opens the completion/unit assist when the editor is focused and no popup is open; `Tab` or a mouse click accepts the highlighted suggestion while a popup is open (`Shift+Tab` selects the previous row); with no popup open, `Tab`/`Shift+Tab` move keyboard focus out of the editor through native controls (header, Help, history, quick fixes, result actions, browser rows, and tour controls); `Up`/`Down` move the highlighted suggestion while a popup is open and scroll the selected row into view with metadata outside the scrolling list (otherwise recall history); typing filters an open list; in the result-card **Convert to…** picker, which opens with its search field focused (persistent accessible name/description), typing filters and `Up`/`Down`/`Enter` move and accept the highlighted compatible row; ordinary typing never auto-opens completion; `F1` or Help button toggles help; `Ctrl+,` opens Settings and focuses the **CAS backend dropdown**, where `Tab`/`Shift+Tab` cycle only within dialog controls (wrapping at the ends) and closing returns focus to the editor; `Ctrl+Shift+L` switches layout.
- In-place assist popups (constants picker on `#`, unit pickers after `unit(`/`to `/`-> ` or `Ctrl+Space` at unit positions such as `9.81 `, and enriched completions showing signature/description/example details) work in both REPL + help rail and Calculator desk layouts, active light/dark/editor color schemes, and narrow windows; popups clamp horizontally inside the window and close on moving away or focus loss. Usage-ranked enriched completions rank by context tier first (for example common supported commands at empty/top-level, session variables and constants first inside call arguments, functions first in function contexts, and units first at unit/conversion positions), then by deterministic local usage score from accepted completions only (bounded frequency plus recency buckets) within the same tier, with stable registry/catalog fallback ties. Capability filtering uses the active backend's capabilities and manifest syntax metadata to withhold unsupported commands/functions/constants/units without hiding unknown entries, and usage never crosses tiers or bypasses filtering. Accepting rows (`Tab` while a popup is open or click) applies Help-template skeletons such as `int` -> `int  dx` with the cursor between the spaces and a duplicate `dx` guard for existing standalone `dx` suffixes, `d/dx` -> `d/dx `, `solve` -> `solve(, x)`, and `plot` -> `plot(, x=-5..5)`; post-cursor suffix text is preserved and acceptance only edits input/cursor/focus, never auto-evaluating, submitting to the worker, or changing history. Usage persists in `$XDG_CONFIG_HOME/localcas/usage.json`; missing or corrupt JSON falls back to empty, and **Reset completion usage** clears memory and removes the file without worker or network calls.
- The read-only inline help strip is not a popup: it follows the recognized token under the cursor, is inert to hover/click (no insertion, focus loss, popup, or submission), disappears off-token, truncates with an ellipsis in narrow windows while its full help text remains available through its hover tooltip and accessibility description, stays single-row (at most 24 px), works in Rail and Desk layouts and active light/dark/editor color schemes, and coexists with F1/Help, which still opens the full contextual Help panel. The result-card **Convert to…** picker works in Rail and Desk, active color schemes, and narrow windows (clamped inside the window), is searchable and grouped by category, focuses its search field on open, scrolls keyboard-selected rows into view with metadata outside the scrolling list, restores editor focus on close, and closes on Escape without clearing editor input, on outside click, toggling, new submission, selection change, or entry invalidation. Examples include `mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])`, `normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)`, `#c — speed of light in vacuum · 299792458 m s^-1`, and `m — length (metre) · prefixable unit`.
- The Export button is disabled with no completed terminal calculations or while exporting; during export it shows Exporting… and only one export runs at a time. While an export runs, the shared header export notice shows background progress and a keyboard-accessible Cancel button wired to `ExportManager::cancel`, with a Cancelling… state; cancelling stops the background export, reports Export cancelled. cleanly instead of an error, re-enables Export, and leaves history, selection, and input unchanged. Header and export notice states wrap and remain reachable at 720x520 in both Rails and Desk layouts. Empty history writes no file. Missing `pandoc`/`typst`, invalid templates (including missing `// LOCALCAS_HISTORY_BODY`), conversion failures, or Typst compiler errors produce friendly errors and leave no partial output file.
- LaTeX export does not validate a custom preamble; compile the generated `.tex` with `pdflatex` or another TeX engine to catch invalid custom preambles. Custom Typst templates that import packages may make `typst` consult its own package cache even though localcas itself makes no network requests.
- Export external commands are bounded by timeouts and are killed/reaped on timeout or cancellation. Same-second collision checking is per-instance (check-then-rename) rather than a cross-process lock; avoid simultaneous exports to the same destination if that matters.
- Custom formula Add/Edit validates required fields (title, subject, topic, LaTeX formula, description) and live LaTeX, drops partial blank variable rows, and assigns collision-free `user-...` ids; editing one field revalidates only that field so untouched validation errors stay visible, and save I/O errors stay visible until the next Save attempt or success. Built-ins are read-only. Deleting a custom formula requires an inline confirmation naming the formula with Confirm delete and Cancel; Cancel leaves the stored formula, favorites, recents, and selection unchanged, and confirming removes it and updates the UI.
- Constants catalog copy actions copy canonical insert names (`golden_ratio`, `#speed_of_light_in_vacuum`), values/expressions, units, LaTeX, Sage, and Python; Insert into input loads the expression without auto-running.
- Choosing SymPy without SymPy installed, or with a bad override, shows `SymPy not found — check Settings`; choosing Maxima without Maxima/Python 3 or with a bad override shows `Maxima not found — check Settings`; choosing Qalculate! without `qalc`/Python 3 or with a bad override shows `Qalculate! not found — check Settings` (missing-executable errors include `failed to find a Qalculate! interpreter`); choosing PARI/GP without `gp`/Python 3 or with a bad override shows `PARI/GP not found — check Settings` (missing-executable errors include `failed to find a PARI/GP interpreter`); a discovery or spawn error includes full details in the status tooltip and Settings; PARI/GP spawn failures surface as `PARI/GP error — check Settings`; choosing GNU Octave without `octave-cli`/Python 3 or with a bad override shows `GNU Octave not found — check Settings` (missing-executable errors include `failed to find a GNU Octave interpreter`) and its spawn failures surface as `GNU Octave error — check Settings`; choosing Julia without `julia`/Python 3 or with a bad override shows `Julia not found — check Settings` (missing-executable errors include `failed to find a Julia interpreter`) and its spawn failures surface as `Julia error — check Settings`. Choosing SageMath without SageMath shows `SageMath not found — check Settings`. Other worker errors show `SageMath error — check Settings`, `SymPy error — check Settings`, `Maxima error — check Settings`, `Qalculate! error — check Settings`, `PARI/GP error — check Settings`, `GNU Octave error — check Settings`, or `Julia error — check Settings`. Qalculate! discovery validates the executable with `qalc --version` and uses `LOCALCAS_QALC_PATH`/`LOCALCAS_QALC_VERSION`; its proxy runs one-shot `qalc` invocations with isolated temporary `HOME`/XDG directories and deterministic flags (including `fractions exact`). PARI/GP discovery validates the executable with `gp --version`, persists `gp_path` for the **PARI/GP executable** override, and uses `LOCALCAS_GP_PATH`/`LOCALCAS_GP_VERSION`; its stdlib Python 3 proxy owns a persistent `gp -f -q` REPL child in isolated temporary `HOME` with `LC_ALL=C`, enforces `LOCALCAS_GP_TIMEOUT_MS` (default `5000` ms) with kill/restart and assignment replay, and normalizes GP output (for example `factor(12)` → `2^2 * 3`; no `Mat(...)`/`~`/`Mod(...)`/`O(...)` leaks). GNU Octave discovery validates `octave-cli --version` (marker `GNU Octave`, shown as `GNU Octave 11.3.0`-style version), persists `octave_path` for the **GNU Octave executable** override, and uses `LOCALCAS_OCTAVE_PATH`/`LOCALCAS_OCTAVE_VERSION`; its stdlib Python 3 proxy owns a persistent `octave-cli --quiet --no-init-all --no-history --no-line-editing` child, enforces `LOCALCAS_OCTAVE_TIMEOUT_MS` (default `5000` ms) with kill/restart and assignment replay, normalizes numeric/matrix/vector/complex output without Octave syntax leaks, and never shells out to SymPy. Julia discovery validates `julia --version` (marker `julia`, shown as `Julia 1.12.3`-style version), persists `julia_path` for the **Julia executable** override, and uses `LOCALCAS_JULIA_PATH`/`LOCALCAS_JULIA_VERSION`; its stdlib Python 3 proxy owns a persistent base-stdlib `julia --startup-file=no --history-file=no --quiet --color=no` child with no package installs or network access, enforces `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000` ms) with kill/restart and assignment replay, and normalizes numeric/exact-rational/matrix/vector/complex/combinatorics output without Julia syntax leaks.
- Missing or corrupt config JSON (`settings.json`, `usage.json`, formula files, history) falls back to empty/default values without panicking; missing, corrupt, or wrong-version `usage.json` loads as an empty completion-usage store. Atomic writes clean up temp files on failure and leave existing files untouched.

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

## Examples & Formulas browser

Open the non-modal, resizable **Examples & Formulas** window (titled
**Examples, Formulas, Constants & Guide**, also documented as the
**Examples, Formulas & Constants** browser) from the header
**Examples** button (available in both the REPL + help rail and Calculator desk
layouts) or from the Help panel **Details** disclosure buttons **Browse
examples**, **Formula collection**, **Constants catalog**, and **Guide &
reference**. The window is color-scheme aware,
does not block calculations or the active backend worker, and its filters/selection
survive closing the window, layout switches, and scheme changes while the app
runs.

### Examples tab

The Examples tab is a curated catalog covering every implemented friendly
feature of the full SageMath backend: arithmetic and implicit multiplication,
functions/constants,
assignment, symbolic constants, units and conversions (length, speed, force,
energy, affine temperature, physical-constant composition, area square roots,
angles, and the `unit(...)` escape), integrals, derivatives, limits, sums and
products, Taylor expansions, `nint`/`find_root`/`nsolve`, ODEs, PDEs, Laplace
and Fourier transforms, vectors/vector calculus, matrices/eigen/systems,
complex numbers/phasors, combinatorics and factorials, probability
distributions, statistics and statistical mechanics, plots, raw `sage:`
input, plus graduate particle and
high-energy physics worked examples (relativistic kinematics, invariant mass,
two-body decay momentum/width, Mandelstam relations, luminosity/event-rate,
Higgs vev, QCD running coupling, Pauli trace identities, Compton shift,
Rydberg transitions, relativistic Doppler).
Curated physics Examples use built-in physical constants (`#g`, `#h`,
`#m_e`, `#c`, and runtime SciPy slugs such as `#fermi_coupling_constant` and
`#rydberg_constant_times_hc_in_ev`) rather than hardcoded numerical values.
Use the search box (case-insensitive, all tokens must match title,
description, tags, or input) and the category filter (Getting started,
Calculus, Algebra, Physics, Plotting, Advanced). The list is virtualized for
fast scrolling. When no examples match, the list shows an explicit no-results
message with a **Clear filters** action that resets the search and category
filter. Clicking a row loads its friendly input into the main editor,
clears diagnostics, focuses the input, and closes the browser. This is a
simple **swap**: it replaces the current input text (which is not saved), and
it does **not** auto-run the calculation — press Enter to evaluate.

Help entries also include richer clickable example sets (Quick Start has
varied arithmetic, integral, solve, symbolic-constant, plot, assignment, and
raw-Sage examples): the compact panel shows **Guided tour** plus up to two
contextual example buttons, and **Details** contains any remaining examples
(each example is reachable exactly once), full syntax, Sage equivalents, and
notes. The Help panel remains the contextual quick reference while typing.

### Formulas tab

The embedded formula collection is compiled into the binary (no network and
no runtime asset files) and contains **500+ independently written standard
formulas** grouped under six subjects:

- **Mechanics** — kinematics, Newton's laws, friction/inclined planes, circular
  motion, work/energy, momentum/impulse, collisions, rotational dynamics,
  torque/angular momentum, moments of inertia, gravitation/orbits/Kepler, SHM,
  damped/driven oscillations, wave mechanics, fluid statics and dynamics
  (pressure, buoyancy, continuity, Bernoulli, viscosity, Poiseuille, surface
  tension, capillarity).
- **Thermodynamics & Statistical Mechanics** — temperature scales, thermal
  expansion, calorimetry/latent heat, conduction/convection/radiation and
  Stefan-Boltzmann/Wien laws, ideal gas laws, kinetic theory, processes,
  first/second laws, heat engines/Carnot/refrigerators, entropy,
  thermodynamic potentials, Maxwell-Boltzmann/Bose-Einstein/Fermi-Dirac
  distributions, partition functions.
- **Electromagnetism & Circuits** — Coulomb's law, field/potential, Gauss's
  law, dipoles, capacitance/dielectrics, DC/RC circuits, Biot-Savart/Ampere,
  Lorentz force, charged-particle motion, induction/Faraday/Lenz, inductance
  and RL, AC circuits/phasors, resonance, Maxwell's equations, EM waves and
  Poynting vector.
- **Waves, Optics & Modern Physics** — wave equation, sound/Doppler,
  superposition/standing waves, reflection/refraction/Snell, mirrors/lenses,
  interference/diffraction, gratings/Rayleigh, polarization, photoelectric
  effect, Compton scattering, de Broglie matter waves, Bohr/Rydberg/hydrogen,
  quantum bound states (box, harmonic oscillator, tunnelling), uncertainty
  and quantum numbers/Pauli exclusion, spin/Zeeman, radioactivity/decay,
  nuclear binding/mass-energy.
- **Relativity, Astrophysics & Mathematical Toolbox** — Lorentz
  transformations, time dilation/length contraction, relativistic
  momentum-energy, relativistic Doppler, astrophysics, constants/unit
  conversions, trigonometric identities, derivatives, integrals, and common
  approximations.
- **Graduate Particle & High-Energy Physics** — 120+ graduate-level entries.
  Topics: Standard Model, QED, QCD, QFT, Accelerator Physics, Collider & HEP Phenomenology.
  The **Standard Model** entries cover the gauge group/Lagrangian, covariant
  derivatives, field strengths, hypercharge relation, Higgs potential/SSB/vev,
  W/Z masses and couplings, weak mixing, Fermi constant, Yukawa couplings, CKM
  unitarity and Wolfenstein parameterisation. **QED** (Lagrangian, propagators, vertex, Noether current, Klein-Nishina,
  Thomson, R ratio, running alpha, anomalous magnetic moment), QCD (Lagrangian,
  colour factors, beta_0/asymptotic freedom, Lambda_QCD, running alpha_s,
  Cornell potential, DIS/Bjorken x/Callan-Gross, structure function cross
  section, PDF sum rules/DGLAP/parton luminosities, partonic 2->2, R-ratio
  corrections, fragmentation, quarkonium, chiral condensate), QFT (free
  scalar/Dirac Lagrangians, canonical (anti)commutators, propagators, Noether
  stress tensor, phi^4/Yukawa interactions, S-matrix/LSZ, two-body phase space
  and decay width, Mandelstam variables, Dirac trace/gamma identities, optical
  theorem, Fermi golden rule, RG/dimensional regularisation), Accelerator
  Physics (cyclotron/synchrotron/betatron relations, magnetic rigidity
  `Bρ = p/q`, RF synchronous phase/harmonic/slip factor/synchrotron tune,
  betatron tune/Twiss/Courant-Snyder/dispersion/chromaticity, admittance,
  emittance/beam size, synchrotron radiation power/energy loss/critical
  energy/damping partition and times, adiabatic damping), and Collider & HEP
  Phenomenology (luminosity and event rate, Gaussian luminosity, beam size,
  pileup, rapidity/pseudorapidity/transverse momentum/invariant mass,
  parton momentum fractions, Breit-Wigner/Z lineshape and peak cross section,
  forward-backward asymmetry, Drell-Yan convolution, crossing-angle geometric
  reduction).

The Formulas tab provides full-text search (case-insensitive tokens across
title, subject, topic, tags, description, LaTeX, variable symbols/meanings/
units, assumptions, notes, alternate forms, constants, example, and Sage
equivalent), subject/topic/level filters (Introductory, Intermediate,
Advanced, Graduate), a **Favorites only** toggle, and clickable **Favorites**
and **Recent** lists (recent formula ids are capped at 12, deduplicated, and
most-recent-first). The result list is virtualized. When no formulas match,
the list shows an explicit no-results message with a **Clear filters** action
that resets the search, subject/topic/level filters, and Favorites only.
Selecting a formula opens
a detail pane with a large live RaTeX-typeset preview (rendered
asynchronously off the UI thread, with a source fallback on failure), the
variable legend with meanings and units, assumptions/conditions, notes,
alternate forms, constants, optional friendly example, and optional Sage
equivalent.

Detail actions:

- **Copy LaTeX** copies the formula source.
- **Copy Sage** copies `sage_equivalent` when present (disabled with a tooltip
  otherwise).
- **Copy Typst** converts the formula LaTeX with local `pandoc -f latex -t
  typst` off the UI thread using the same Settings override as result cards and
  copies the Typst math body; while converting the button shows **Converting…**,
  failures show an inline `Copy Typst failed: …` message with retry, and
  finished conversions are cached.
- **Insert into input** loads the friendly example when present, otherwise
  `sage: <sage_equivalent>`, into the main input (focuses the input, closes the
  browser, and does not auto-run). If neither exists the button is disabled
  with an explanatory tooltip.
- **Favorite/Unfavorite** toggles persistence.
- **Add formula** opens the editor for a new custom formula. **Edit** and
  **Delete** appear only for user-added formulas; built-in formulas are
  read-only and cannot be edited or deleted. **Delete** first shows an inline
  confirmation naming the custom formula with **Confirm delete** and
  **Cancel**; Cancel leaves the stored formula, favorites, recents, and
  selection unchanged, while confirming removes it and updates the UI.

The Add/Edit formula editor includes title, subject/topic (with pickers for
existing values), comma-separated tags, level, multiline LaTeX with live RaTeX
preview and live LaTeX validation, description, variable legend rows
(symbol/meaning/units, with add/remove), assumptions, notes, alternate forms,
constants, optional friendly example, and optional Sage equivalent. Required
fields (title, subject, topic, LaTeX formula, description) and invalid LaTeX
are validated with friendly inline errors; editing a field revalidates only
that field so untouched field errors remain visible, and save I/O errors
persist until the next Save attempt or success. Partial/blank variable rows
are dropped when saving. Saving assigns a collision-free `user-...` id for new
formulas, preserves the id on edits, persists, and selects the saved formula;
Cancel discards edits. Custom formulas merge read-only with the built-ins in
browse/search/detail.

### Constants tab

The third **Constants** tab is the **Constants catalog** — reachable as the third tab in the Examples, Formulas & Constants browser opened by the header Examples button, and opened directly from the Help panel **Constants catalog** button inside **Details** in both Rail and Desk layouts. On SageMath and SymPy it lists the 12 **static Sage** mathematical constants
(`pi`, `e`, imaginary unit `i`, `golden_ratio`, `euler_gamma`, `catalan`,
`log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, and `inf` with
`oo`/`infinity` aliases) with canonical insert name, title, LaTeX symbol,
description/caveat, exact symbolic definition and approximation/value,
aliases, and notes. When loaded, it adds the **SciPy** physical constants from
the runtime catalog: title, `#slug` insert name, aliases, runtime value, units
(or dimensionless), uncertainty and relative precision, CODATA provenance,
SciPy key, and Python equivalent. **No SciPy numeric values or
physical-constant tables are hardcoded in Rust/JSON** and the app makes
**no network** access: the active SageMath or SymPy backend's worker builds the
catalog at runtime from the `scipy.constants` installed in its Python (see the Physical
constants (`#name`) notes above and [CAS backends](backends.md)). Exact
mathematical constants stay the 12 static Sage values for browsing and
insertion on SageMath and SymPy; physical constants are approximate runtime
floats from the active Python. On the SymPy backend, runtime physical constants
are scalar values without unit metadata. On Qalculate! the tab lists the
built-in `Qalculate!` catalog (5 mathematical plus 19 physical constants)
derived from the Qalculate! lowering metadata table, with provenance
`Qalculate! built-in catalog`; it has no Sage or SciPy rows, is Ready
immediately, and needs no worker call at display time. On Maxima the tab shows
a friendly unavailable note (`Physical constants are unavailable in the Maxima
backend; select SageMath in Settings for physical constants.`) with no rows:
no static Sage constants or SciPy entries are injected. On PARI/GP the tab
shows its friendly unavailable note (`Physical constants are unavailable in
the PARI/GP backend; select SageMath in Settings for physical constants.`)
with no rows and no stale Sage, SciPy, or Qalculate! entries. On GNU Octave the
tab shows `Physical constants are unavailable in the GNU Octave backend; select
SageMath in Settings for physical constants.` with no rows and no stale Sage,
SciPy, or Qalculate! entries; its `#` picker stays empty with the capability
note. On Julia the tab shows `Physical constants are unavailable in the Julia
backend; select SageMath in Settings for physical constants.` with no rows and
no stale Sage, SciPy, or Qalculate! entries; its `#` picker stays empty with
the capability note.

The tab provides **search** (matching name/alias/title/description/units/value
and related fields), a source filter with **All**, **Sage**, and **SciPy**
(plus **Qalculate!** when the Qalculate! catalog is loaded), a
**category** filter (`Mathematical`/`Physical`), and a unit text filter, plus a
**Refresh** button. The list is **virtualized** for fast scrolling; each row
shows the insert expression, title, source, category, and units/dimensionless
status. Selecting a row opens the detail pane with all fields, aliases,
provenance/caveats, and a live non-blocking async **RaTeX** preview of the
typeset value (with units when present) that is scheme-aware and
**stale-generation** safe (switching selection or color scheme never applies an
old preview); the symbolic LaTeX field and Copy LaTeX remain unchanged. Long
names, titles, units, and aliases wrap or truncate without panicking in narrow
windows. Detail action buttons are **Copy name**, **Copy value**, **Copy units**,
**Copy LaTeX**, **Copy Sage**, **Copy Python**, and **Insert into input**;
Qalculate! entries label the token action **Copy insertion**, label the token
field `Qalculate! token` and provenance `Catalog provenance`, and omit
Sage/SciPy-only actions and fields.
The copy buttons copy the canonical insert name (`golden_ratio` for Sage
entries and the canonical `#slug` such as `#speed_of_light_in_vacuum` for
SciPy entries; `#c` remains a supported input/search alias), value/expression,
units (disabled when dimensionless), LaTeX, Sage, and Python equivalent
(`scipy.constants.<attr>` or a `scipy.constants.physical_constants['<key>']`
lookup) using the clipboard. **Insert into input** loads the expression
(`golden_ratio`, `inf`, `#c`, `#speed_of_light_in_vacuum`, etc.) into the input
editor, focuses it, closes the browser, and **does not auto-run** — press Enter
to evaluate; like the Examples tab this replaces the current input text.
Infinity inserts bare `inf` (not a `#` physical constant); `#name` is only for
physical constants (SciPy on SageMath/SymPy, curated Qalculate! names on
Qalculate!).

Status states cover **Loading** physical constants (static Sage entries are
usable immediately on SageMath and SymPy; loading/refreshing shows a visible
progress spinner and **Refresh** is disabled while a load is in flight), a
missing SciPy **unavailable** warning with the friendly reason and a **Retry**
action while Sage entries remain usable (the message names the active Python,
for example `SciPy is not available in the configured SymPy Python; physical
constants are unavailable.`), transport or protocol **errors** with a friendly
message and **Retry**, and an explicit **Refresh** action for manual reload.
No-results filtering shows an explicit message with a **Clear filters** action
that resets the search, source, category, and unit filters. On Maxima, PARI/GP,
and GNU Octave the unavailable note names the backend limitation and points to
SageMath.
Qalculate! keeps
its built-in catalog entries retained across switches, restarts, and bridge
errors: switches and restarts install the catalog as Ready, while bridge errors
surface an Error status and retain the Qalculate! entries (no Sage/SciPy rows
and no stale entries). SciPy catalog cache
lifetime follows the **worker generation**: on worker restart, backend switch,
or recovery the runtime SciPy entries are cleared and re-requested automatically
from the active backend when the new worker becomes ready, while the **static
Sage** constants remain listed and usable offline on SageMath and SymPy.
A Retry/Refresh after an unavailable/error state re-attempts loading when the
bridge recovers.

### Guide tab

The fourth **Guide** tab exposes the offline **in-app Guide** compiled into
the binary from canonical Markdown sources under [`docs/guide/`](./):
no network access, no webview, and no runtime documentation file lookup. It is
always available from the browser and opens directly from the Help panel
**Guide & reference** button inside **Details** in both the REPL + help rail
and Calculator desk layouts. The tab has a case-insensitive **Search** field (all tokens must
match titles, topics, sections, body text, and example inputs), a **Topic**
filter with **All topics**, a **virtualized** section sidebar, and a
scheme-aware detail pane rendering headings, paragraphs, bullets, inline code
and **bold** emphasis, fenced read-only code blocks, and clickable `localcas`
examples. Clicking **Load** on a Guide example loads its input into the editor,
focuses the input, closes the browser, and does **not** auto-run; it replaces
the current input draft like other browser inserts. Empty/no-results states are
shown when no section matches, with a **Clear filters** action that resets the
search and topic filter. Search, topic filter, and selected section survive
closing and reopening the browser.

### Persistence and coverage caveats

- `$XDG_CONFIG_HOME/localcas/formulas.json` — user-added custom formulas as a
  JSON array using the same formula schema. Written atomically (sibling temp
  file + rename; on failure the temp file is cleaned up and the existing file
  is left untouched).
- `$XDG_CONFIG_HOME/localcas/formula_meta.json` — favorites and recent id
  lists as JSON, also written atomically. Missing or corrupt files load empty
  defaults without panicking; partial writes never replace a valid file.
- Built-in formulas and recipes are embedded at compile time from JSON data
  under `src/formulas/data/`; there is no runtime download or external file
  dependency.
- Formulas are independently written textbook/lecture-style relations with
  explicit variable legends, units, assumptions, and notes. Unit systems,
  metrics, and sign conventions are documented per entry in its assumptions
  and notes: SI units for most undergraduate formulas and for accelerator
  beam quantities where stated; natural units (`ℏ = c = 1`, energies,
  momenta, and masses in GeV, mostly-minus metric where relevant) for
  Standard Model, QED, QCD, QFT, and GeV-based collider-kinematics entries;
  explicit SI or mixed-unit statements for luminosity, beam-size, and
  magnetic-rigidity conversions (`GeV/c` labels and the `3.33564` T·m
  conversion are called out). Every graduate particle/HEP entry states its
  convention explicitly; angular quantities carry `rad` units in variable
  legends or state the radian convention. Selected entries include alternate
  forms (for example Feynman gauge, equivalent propagator forms, an explicit
  SI conversion, or the thin-film two-phase-flip condition), but not every
  formula has an alternate form. Formulas are intended as a study/reference
  aid, not as a peer-reviewed data compilation or a substitute for checking
  conventions against a primary source; the embedded catalog's tests verify
  uniqueness, field completeness, coverage minimums, per-graduate-entry
  convention documentation, friendly-example compilation, alternate-form
  LaTeX validity, and RaTeX rasterization of every formula and alternate
  form.


### Color schemes


The Inspect view (opened by the result-card **Inspect** action or `inspect(expr)`) follows the active color scheme live across its framed header, styled grouped section cards, shared plot canvas/axes/grid/markers, controls, status/pending/error messages, focus treatment, marker list, copy confirmations in both the main and separate interactive plot window. Its formulas are typeset through the shared math renderer (unparseable or unrasterizable formulas fall back to monospace) while Copy and parse-validated Insert remain. Completed results use a bounded in-memory cache cleared on session/backend changes; its copy/parse-validated insert and update controls are explicit, it never auto-runs on typing, forms show per-form ok/unsupported/error reasons, provenance is per result (unsupported backends never appear numeric; root brackets are approximate brackets (numeric) with sampled sign changes), and unsupported sections or Not computed gaps remain visible with readable notes instead of stale output.

Open **Settings** (gear button or `Ctrl+,`) to choose a named color scheme.
The picker includes the default **Dark Laboratory**, **White Paper**, **High
Contrast**, and curated editor themes (Tokyo Night, Catppuccin Mocha/Latte,
Nord, Gruvbox Dark, Solarized Light, Dracula, One Dark, Monokai). Selecting a
scheme applies it immediately to the whole app while the dialog is open — UI
chrome, typeset math preview/result foreground, and plot styling — and
**Save** persists the scheme id; **Cancel** reverts to the saved scheme. A
missing or unknown scheme id in settings falls back to Dark Laboratory without
failing startup. New plots use the active scheme's palette; already-rendered
history plots keep the background/style they were generated with. Open
interactive plot windows follow the active scheme live (curve palette,
background, grid, axes, text, and hover readout) while stored history PNGs and
exports stay unchanged.

All 12 color schemes keep their existing scheme ids, names, and plot palettes.
Semantic UI text — weak/hint text, error messages, warnings, and accent
hyperlink/quick-fix button labels — meets WCAG AA contrast (at least 4.5:1)
over its actual backing `background`, `surface`, `input_bg`, and
resting/hovered/active button fills. Selected rows in the Formulas, Constants,
and Guide browser tabs use the scheme's selection text color on the selection
fill so selected labels stay legible; unselected row colors,
click/truncation/tooltip behavior, and selection-over-hover precedence are
unchanged. Focused custom Desk history rows and custom browser rows
(Examples, Formulas, Constants, Guide) paint a shared scheme-aware focus
stroke (scheme accent for unselected rows, selection text color on selected
rows) that stays visible over hover and selection fills without altering
selected-row text contrast or row layout; native controls keep native egui
focus visuals.

Desk history rows and browser Examples/Formulas/Constants/Guide rows expose
actionable AccessKit semantics through `accessible_row_info` and
`accessible_row_child`: full untruncated labels and descriptions, explicit
AccessKit `selected` state on selectable rows, visual child labels under a
hidden accessibility subtree to avoid duplicate announcements, Focus/Click
actions, Space/Enter and pointer activation, text-click non-selection, and the
preserved scheme-aware focus stroke. Browser Examples rows are actionable
`Role::Button` load controls with full metadata/description/input/load-hint
descriptions; Desk history and Formulas/Constants/Guide rows use
`Role::ListItem`. Desk result header and Desk history rows show distinct
non-color-only monospace glyphs — `…` Pending, `●` Result, `▲` Plot, `×`
Error, `○` Cancelled — with scheme colors and existing status labels, while
Desk and Rail expose AccessKit `Role::Status` label/detail (`Error:
<message>` when present); Desk history descriptions include `Status:
<detail>` and Rail cards expose outcome status/detail only. Long content is deliberately wrapped or truncated with
full tooltip and accessibility disclosure: Desk result header input (one line
with backend badge kept visible) and long custom badges, raw Sage previews and
code/no-LaTeX fallbacks, Rail history input and raw Sage display, the inert
read-only single-row (at most 24 px) inline help strip, fixed-height Examples
rows that reserve `Load →` and truncate title/metadata, and one-row compact
Rail `Copy Typst failed: <message>` (Desk wraps). Existing tooltip strings
stay unchanged. Header settings errors, `Manifest errors (N)` summaries with
wrapped per-file details, and replay warnings render in a wrap-capable notice
area below the top row; replay warnings show visible `⚠ Warning:` severity,
wrapped detail, and a focusable **Dismiss** button, while error status pills
are focusable/clickable `Role::Button` controls that open Settings on
click/Enter/Space with full detail in tooltip and accessibility description
and non-error pills stay non-actionable `Role::Status` text. Rail compact
height reservations and Help compactness stay unchanged.


### Copy Typst

When a result has LaTeX, a **Copy Typst** button appears immediately next to
**Copy LaTeX** in both the REPL rail history cards and the Calculator desk
result card. It converts the result LaTeX locally with
`pandoc -f latex -t typst` (tested with pandoc 3.11) and copies the Typst
**math body without the outer `$` delimiters** — wrap it in `$…$` in your Typst
document. Conversion runs off the UI thread so the app stays responsive; while
it runs the button is disabled and shows **Converting…**, and the Typst body is
copied automatically when conversion finishes. Later clicks use the cached
result.

If `pandoc` is missing or the command fails, an inline
`Copy Typst failed: …` message appears below the action row and the button
stays available so you can retry after fixing the issue. In compact Rail cards
the failure line stays one truncated row and the full `Copy Typst failed:
<message>` line is available through its hover tooltip and accessibility
description; Desk cards wrap the full line. A hung `pandoc`
process is stopped after 10 seconds and reported as a failure. Changing the
pandoc executable invalidates cached finished conversions. **Copy LaTeX**,
the backend copy action (**Copy Sage**, **Copy SymPy**, **Copy Maxima**,
**Copy Qalculate**, **Copy PARI/GP**, **Copy Octave**, or **Copy Julia**, matching the entry's
backend), and
**Copy text** continue to work
independently. Every result-card copy action (Copy LaTeX, Copy Typst, Copy
text, and the backend copy action on result/error/plot cards) shows a brief
inline confirmation such as `Copied LaTeX.` beside the action row, exposed as
an accessible `Role::Status`, replacing the previous confirmation, clearing
automatically after about 2.5 seconds, and leaving focus, history, and
selection unchanged. To use a
different pandoc executable, set **Pandoc executable (Copy Typst)** in
**Settings**; leave it blank to use `pandoc` on `PATH`.


### Export calculation history

The shared header has a single **Export** button in both the REPL + help rail
and Calculator desk layouts. It exports the current session history in the
format selected in **Settings** — **PDF** (default), **Typst**, or **LaTeX**.
The button is disabled when there are no completed (terminal) calculations or
while an export is running; during export it shows **Exporting…** and only one
export can run at a time. While an export runs, the shared header export notice
shows background progress and a keyboard-accessible **Cancel** button that
cancels the background export, reports **Export cancelled.** cleanly (not as a
failure), re-enables **Export**, and leaves history, selection, and input
unchanged. Export work runs in a background thread so the UI stays responsive,
and exporting never changes history, selection, or input. When it finishes, the
header shows either the full saved output path (`Exported to …`) or a clear
inline error (`Export failed: …`) with a **Dismiss** button. Header and export
notice states wrap and remain reachable at 720x520 in both layouts.

**Settings** holds the export fields (saved in `settings.json` with defaults
for legacy configs):

- **Export format** — `PDF`, `Typst`, or `LaTeX` (`export_format`, default
  `Pdf`).
- **Typst template (PDF and Typst export)** — optional path to a readable
  Typst template file or inline template text (`export_typst_template`). Leave
  blank for the bundled template. Custom templates must contain the
  interpolation marker line `// LOCALCAS_HISTORY_BODY`; the generated
  calculation lines are inserted there, and a missing marker is a clear
  template error.
- **LaTeX preamble (LaTeX export)** — optional path to a readable LaTeX
  preamble file or inline preamble prefix (`export_latex_preamble`). Leave
  blank for the built-in standalone preamble (`amsmath`, `amssymb`,
  `geometry`, `graphicx`, `lmodern`, title metadata). The generator appends
  `\begin{document}` ... `\end{document}` around the generated body lines.
- **Clean export (typeset only)** — checkbox (`export_clean`, default
  `false`); see below.

How the formats are produced (local tools only; localcas itself performs no
network access):

- **PDF** is rendered through the Typst backend: localcas converts the stored
  LaTeX math to Typst with `pandoc -f latex -t typst` and runs `typst compile`
  on the document produced from the bundled or custom Typst template. It
  therefore needs `pandoc` and `typst` (with `pandoc` using the same
  **Pandoc executable** setting as Copy Typst).
- **Typst** (`.typ`) uses the same `pandoc` math conversion and the bundled or
  custom Typst template. Plot images are composited over their stored plot
  background, written as PNGs into a sibling
  `localcas-history-<UTC epoch seconds>-assets/` directory, and referenced
  relatively so the generated `.typ` is self-contained and compiles offline
  with the bundled template. A custom template that imports Typst packages
  may cause `typst` to use or download its own package cache when compiled.
- **LaTeX** (`.tex`) writes a standalone document using the built-in or custom
  preamble prefix; it needs no external tool to write the `.tex`. Plot images
  are composited over their stored plot background and written into a sibling
  `localcas-history-<UTC epoch seconds>-assets/` directory, then referenced
  with `\includegraphics` by absolute path. LaTeX export does not invoke a TeX
  compiler, so a syntactically invalid custom preamble is not detected at
  export time; compile the `.tex` locally with `pdflatex` (or another TeX
  engine) to validate it and see TeX errors.

Missing `pandoc`/`typst`, invalid Typst templates (including a missing
`// LOCALCAS_HISTORY_BODY` marker), pandoc conversion failures, or Typst
compiler errors produce friendly errors (including a summary of the tool's
stderr) and leave no partial output file. An invalid custom LaTeX preamble is
instead reported by your TeX compiler when you compile the generated `.tex`.
External commands are bounded by timeouts and are killed/reaped on timeout or
cancellation.

**Bundled Typst template:** `packaging/export/localcas-history.typ` is
embedded into the binary (`include_str!`). It is inspired by
[grape-suite](https://github.com/piepert/grape-suite) (MIT License) and works
offline with a stock Typst install (no external `#import "@preview/..."`
packages): purple primary/accent header and footer rules, Atkinson
Hyperlegible/Libertinus text font fallbacks with STIX Two Math, clean margins,
the title `localcas — Calculation history`, and per-calculation lines. Custom
templates replace it and must include `// LOCALCAS_HISTORY_BODY`; if a custom
template imports packages such as `@preview/...`, `typst` may consult or
download its own package cache even though localcas itself makes no network
requests.

**Document content and relation rule:** each export includes terminal history
entries in chronological order (oldest → newest), one calculation block per
entry, skipping `Pending` entries. Typeset input and result come from the
stored LaTeX (falling back to raw Sage display or readable text/stdout where
relevant). Direct evaluation, assignments, and declarations use `=` (for
example `2 + 5 = 7`); solve, equation, system, ODE, PDE, and transform
outcomes — or results containing a relational `=` — use `\Rightarrow` (for
example `x^2 = -1 \Rightarrow x = i`). Errors and cancelled calculations are
readable: `<input> => error: <message>` and `<input> => cancelled`. Raw
`sage:` input is escaped/verbatim safely in both LaTeX and Typst (no injection
through `#`, `$`, `\`, `%`, or braces). Plot entries composite the stored PNG
over its stored plot background (the background recorded with the plot outcome:
transparent pixels take the background color, opaque pixels are preserved) and
stage the resulting composited PNG as `plot-<id>.png` in the sibling
`…-assets/` directory; LaTeX embeds it with `\includegraphics` and Typst with
`#image` (PDF reuses the same composited PNG in its temporary build root). If
the plot image is missing, non-clean export writes a labelled placeholder
containing the entry text (`Plot unavailable: …`). Empty history never writes
an output file (the Export button is disabled and the renderer returns a
friendly error).

**Clean export (`Clean export (typeset only)` / `export_clean: true`):** when
enabled, PDF, Typst, and LaTeX export only typeset input/result mathematics
and available plot images (composited over their stored background in the same
way as full export), keeping the same chronological order, relation rule,
escaping, template, and preamble mechanics. It omits all raw Sage code,
raw/plain input text, plain-text result fallbacks, stdout, Sage equivalents,
labels/descriptions, error/cancelled text, and pending entries. Entries with no
typeset content or available plot image — raw `sage:` inputs, text-only
results, failed/cancelled calculations, and plots whose image file is missing
— are omitted completely. A plot entry with an available image keeps its
typeset input (when present) and includes the image; a missing-image plot is
omitted rather than showing a placeholder. If clean mode leaves zero
exportable blocks, export returns a friendly error and writes no output file,
consistent with empty history. With the default (`export_clean: false`),
the full export behavior above is unchanged.

**Output location:** exports are saved atomically per file (temp file + rename)
to
`${XDG_DOWNLOAD_DIR:-$HOME/Downloads}/localcas-history-<UTC epoch seconds>.<ext>`
(`.pdf`, `.typ`, or `.tex`), creating the directory if needed. Same-second
collisions within a running instance get a `-1`, `-2`, … suffix to avoid
overwriting unrelated files. The collision check followed by rename is
check-then-rename rather than a cross-process lock, so concurrent localcas
instances exporting in the same second to the same directory can race; avoid
running simultaneous exports to the same destination if that matters. If the
downloads directory cannot be used, localcas falls back to its data directory
(`$XDG_DATA_HOME/localcas`). The full saved path is shown in the header on
success. To choose another output directory, set `XDG_DOWNLOAD_DIR`
before launching localcas (for example
`XDG_DOWNLOAD_DIR="$HOME/Documents/localcas-exports" localcas`). Exported
documents remain after uninstalling localcas, as noted in **Uninstall**.


### Settings and persisted data

Settings and history are stored as JSON under the standard XDG directories
(respecting `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, with `~`
fallbacks):

- `$XDG_CONFIG_HOME/localcas/settings.json` — layout, color scheme id
  (`color_scheme`, default `"dark_laboratory"`), selected CAS backend
  (`backend`, `"sage"` default, `"sympy"`, `"maxima"`, `"qalculate"`,
  `"pari_gp"`, or a valid custom manifest slug; missing legacy values or
  unrepresentable values fall back to `"sage"`, while unknown valid custom ids
  stay persisted and show an unavailable error in the **CAS backend dropdown**),
  `backend_overrides` keyed by
  each manifest's `override_key` (legacy `sage_python`, `sympy_python`,
  `maxima_path`, `qalc_path`, and `gp_path` fields are migrated and mirrored),
  optional pandoc executable override for Copy Typst (`pandoc`), guided-tour
  onboarding state (`tour_completed`, default `false`; missing in legacy files
  means `false`, so the tour auto-starts), and history export settings:
  `export_format` (`Pdf` default, `Typst`, `Latex`), `export_typst_template`
  (optional path or inline text), `export_latex_preamble` (optional path or
  inline text), and `export_clean` (default `false`). Missing export fields in
  legacy files use these defaults.
- `$XDG_CONFIG_HOME/localcas/manifests/*.toml` — optional user backend
  manifests (`schema_version = 2`) loaded sorted by file name at startup;
  newly added or edited manifests require restart. The Settings **CAS backend
  dropdown** auto-detects availability at startup and whenever Settings opens,
  and **Refresh** re-probes existing loaded entries with current overrides.
  Invalid files and reserved/duplicate ids or override-key collisions are
  reported per file without blocking built-ins. Referenced embedded/external
  scripts resolve inside this directory.
- `$XDG_DATA_HOME/localcas/history.json` — session history (capped at the last
  200 entries; pending calculations are not saved). Each entry persists its
  producing backend (`backend`: a built-in id or valid custom slug; legacy
  entries default to SageMath; unknown/removed custom ids stay readable with
  their raw id) for provenance badges and `Copy Sage`/`Copy SymPy`/`Copy
  Maxima`/`Copy Qalculate`/`Copy PARI/GP`/`Copy Octave`/`Copy Julia`/custom
  `Copy <code_label>` labels.
- `$XDG_CONFIG_HOME/localcas/formulas.json` — user-added custom formula
  definitions (same schema as built-ins; built-ins themselves are embedded
  read-only in the binary). Written atomically via a temp file and rename.
- `$XDG_CONFIG_HOME/localcas/formula_meta.json` — favorite formula ids and
  recent formula ids (recent capped at 12, deduplicated, most recent first).
  Written atomically.
- `$XDG_CONFIG_HOME/localcas/usage.json` — local accepted-completion usage
  counters keyed by suggestion kind and insertion text (`version` schema 1).
  Written atomically when a suggestion is accepted; missing, corrupt, or
  version-mismatched files load as an empty store. **Reset completion usage**
  in Settings clears memory and removes the file.
- `$XDG_CONFIG_HOME/localcas/plot_data/<entry_id>.json` — structured plot data
  cache for completed SageMath friendly plots (plot variable, optional x range,
  finite series labels/expressions/points; schema version `1`, atomic writes,
  32 MiB cap, data only with no window parameters). For entries not already
  loaded in memory (for example after restart), missing, corrupt,
  wrong-version, or oversized files are ignored and disable **Open interactive
  plot** with a tooltip while leaving the legacy PNG result card usable;
  loaded data stays in memory and a successful resample rewrites the cache.
- `$XDG_CACHE_HOME/localcas/` — cache/plot PNG artifacts (including temporary
  resample PNGs, best-effort cleanup on completion/error/backend switch; a
  resample whose worker finishes after window close is ignored but may leave
  its temporary PNG behind).

Missing or corrupt JSON files fall back to defaults without failing startup.
The active backend's variable namespace starts fresh on each launch; switching
backends starts a fresh namespace for the new backend and does not replay old
history; history persists.


Inspect a function from the input command (or from the **Inspect** button on its scalar result card):

```localcas
inspect(x^3 - 3*x)
```
