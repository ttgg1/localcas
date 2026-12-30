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
  `docs/guide/installation.md`, and `docs/adr/0001-multiple-cas-backends.md`
  (`README.md` is the concise project overview); keep their doc drift tests in
  sync when changing manifest schema/runtime behavior.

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
  edited user manifests require restart. Update `docs/guide/backends.md`,
  `docs/guide/installation.md`, guides, `docs/adr/0001-multiple-cas-backends.md`,
  Help quick_start notes, and drift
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
`src/app/help_panel_tests.rs`; keep `docs/guide/getting-started.md`,
`docs/guide/browser-settings-export.md`, `docs/guide/notation-reference.md`,
Help registry notes, `docs/guide/`, and `docs/adr/0001-multiple-cas-backends.md`
in sync when this behavior or its UI labels/commands change.

## Editor Tab focus, Ctrl+Space assist, and custom-row focus (issue #84)

`src/app/input.rs` captures `Tab`/`Shift+Tab` in the editor only while the
assist popup is open (`editor_event_filter` sets `tab: popup_open`; stored
egui focus-lock filters are reconciled before the TextEdit and after popup
settlement so opening/closing has no one-frame trap). With no popup open,
`Tab`/`Shift+Tab` use native egui traversal and never refocus the editor;
native render-order traversal is kept (no custom focus-order framework).
`Ctrl+Space` opens the existing explicit ranked assist popup when the editor
is focused and no popup is open (at a unit position such as `9.81 ` it opens
the full searchable unit picker) and does not duplicate or consume the key
when a popup is already open; automatic `#`, `unit(`, and `to `/`-> ` triggers
are unchanged. While a popup is open, `Tab` accepts, `Shift+Tab` selects the
previous row, `Up`/`Down` select, `Enter` evaluates/submits, `Esc`
dismisses/clears, and mouse click accepts and restores editor focus as before.
Escape routing is gated to the focused editor or an active popup so Escape
from another focused control never clears input or steals editor focus. The
inline input footer documents `Ctrl+Space`, open-popup `Tab` acceptance,
closed-popup `Tab`/`Shift+Tab` focus movement, `Up`/`Down` selection/history,
`Enter`, `Esc`, and `F1` (compact `.small()` weak labels preserve narrow Desk
layout height).

Custom focusable rows paint a visible shared focus stroke through
`src/app/scheme/styling.rs` (`ROW_FOCUS_STROKE_WIDTH = 2.0`,
`paint_row_focus`): Desk history rows and browser Examples/Formulas/Constants/
Guide rows use the scheme accent for unselected focus and the selection text
color for selected focus, legible across schemes and preserving #82 selected
contrast, click selection, Space/Enter activation, truncation, tooltips, and
hover/selection precedence; native widgets keep native egui focus visuals.
Behavior truth/drift tests live in `src/app/input_tests.rs`,
`src/app/mod_tests.rs`, `src/app/browser/tests.rs`, `src/help/tests.rs`,
`src/help/guide_tests.rs`, `src/app/help_panel_tests.rs`, and
`src/app/tour/tests.rs`; keep `docs/guide/getting-started.md`,
`docs/guide/browser-settings-export.md`, `docs/guide/`, Help registry notes, and
Tour copy in sync when focus/keyboard behavior or labels change.

## Guided tour keyboard controls and focus restoration (issue #87)

The guided tour callout (`src/app/tour/overlay.rs`) is an AccessKit
`Role::Region` named `Guided tour` with a `Role::Status` step/progress label
`Step <n> of 8: <title>` and native keyboard-focusable Back/Next/Finish/Skip
and Try it buttons painted with a visible accent focus ring (`paint_row_focus`).
While the tour is active, `consume_shortcuts` in `src/app/tour/mod.rs` consumes
only `Alt+Left` (Back), `Alt+Right` (Next, or Finish on the last step), and
`Alt+T` (Try it only on the demo step); ordinary typing, `Enter`, and open
popup/editor shortcuts still reach the editor, and `Esc` keeps its global
tour-dismiss precedence. Overlay clicks and shortcuts share
`LocalCasApp::apply_tour_overlay_result`/`restore_editor_focus_after_tour` in
`src/app/mod.rs`: navigating, Try it, finishing, skipping, or pressing Esc
sets `focus_input` and explicitly requests editor focus unless Settings is
open. Navigating, Try it, finishing, skipping, and Esc therefore restore editor
focus consistently. Tour lifecycle/persistence, callout geometry/size settling, non-blocking
backdrop click-through, pass-through typing/Enter, and mid-tour Rail/Desk step
clamping/narrow centering fallback stay unchanged. Behavior truth lives in
`src/app/tour/tests.rs` and `src/app/mod_tests.rs` (`keyboard_shortcuts_*`,
`overlay_exposes_accessible_step_progress_and_controls`,
`tour_keyboard_shortcuts_navigate_try_it_finish_and_restore_focus`,
`tour_keyboard_navigation_survives_mid_tour_layout_switch_and_narrow_window`);
docs truth lives in `docs/guide/getting-started.md`,
`docs/guide/browser-settings-export.md`, Tour welcome copy, and Help
quick_start notes, with drift tests in `src/help/tests.rs` and
`src/help/guide_tests.rs`.

## Settings modal focus and Tab trap (issue #86)

Opening Settings (header button, `Ctrl+,`, or error status pill) requests focus
for the first dialog control, the **CAS backend dropdown**, and the modal
exposes the AccessKit `Dialog` name `Settings` with its backend combo labelled
by the visible `CAS backend` label. While Settings is open,
`handle_global_shortcuts` pins the Settings modal layer via
`settings_modal_layer()` before background rendering so obscured
header/editor/Help/history/browser/tour controls cannot receive focus; native egui traversal keeps `Tab`/`Shift+Tab` cycling only
within dialog controls and wrapping at both ends (no custom focus-order
framework). `Esc`, backdrop click, **Save**, **Cancel**, or **Guided tour**
closes Settings and returns focus to the editor (`focus_input` plus an explicit
input focus request). Narrow `720x520` reachability, live scheme preview,
persistence, and compact Help/layout remain unchanged. Behavior truth lives in
`src/app/mod_tests.rs` (`settings_keyboard_open_focuses_dialog_control_and_traps_tab_cycle`,
`settings_escape_closes_and_returns_focus_to_editor`,
`settings_modal_exposes_dialog_name_and_labelled_backend_control`, plus existing
Save/Cancel/narrow tests); docs truth lives in
`docs/guide/browser-settings-export.md` and Help quick_start notes, with drift
tests in `src/help/guide_tests.rs`.

## Accessible custom rows, outcome status, notices, and truncated details (issue #85/#90)

Desk history rows and browser Examples/Formulas/Constants/Guide rows expose
actionable AccessKit roles through `accessible_row_info` and
`accessible_row_child` in `src/app/scheme/styling.rs`: Desk history and
Formulas/Constants/Guide rows use `Role::ListItem`, browser Examples rows use
`Role::Button`, and every row carries a full untruncated label and description
(including full metadata/input/status detail) plus Focus/Click actions.
Selectable rows set explicit selected state via AccessKit `selected` (not
`WidgetInfo::selected`, which maps to toggled); `widget_info` runs before
`on_hover_text` so tooltips remain accessible descriptions, and visual child
labels under a hidden accessibility subtree avoid duplicate announcements.
Rows stay keyboard-focusable and activate with Space/Enter,
pointer click, or AccessKit Click; text clicks never select label text, and
the shared `paint_row_focus` scheme-aware focus stroke, #82 selection/hover
precedence, truncation, and existing tooltip strings are preserved.

Outcome status uses distinct non-color-only monospace glyphs in
`src/app/result_card.rs` (`outcome_status_glyph`: `…` Pending, `●` Result,
`▲` Plot, `×` Error, `○` Cancelled) with existing scheme colors and existing
status labels (`Pending`, `Result`, `Plot`, `Error`, `Cancelled`). Visible
glyphs appear in the Desk result header and Desk history rows; each outcome
is exposed as an AccessKit `Role::Status` node on Desk and Rail with the status
label and detail (`Error: <message>` when present) and the raw glyph value
cleared; Desk history row descriptions append `Status: <detail>`, and Rail
outcome cards expose the same accessible status/detail only. The Ready/status
pill `●` and status-pill text stay unchanged.

Long content wraps or truncates deliberately while keeping full text available
through tooltips and accessibility descriptions. The Desk result header
constrains/truncates the input to one line so the backend badge stays in the
card (full input in tooltip and AccessKit text; long custom backend badges
truncate with a full provenance tooltip). Raw Sage previews and code/no-LaTeX
fallback labels truncate to one row with full tooltip/accessibility text, and
Rail history inputs/raw Sage displays truncate to one row with full tooltips
and accessible descriptions, preserving exact existing tooltip strings and
Rail compact height reservations. The inline help strip stays inert,
read-only, single-row (at most 24 px) with a narrow ellipsis and exposes full
help text via hover tooltip and AccessKit description. Browser Examples rows
reserve `Load →` in-row and truncate title/metadata into fitting budgets within
the fixed-height Examples row (96 px) while the row's accessible description
carries full metadata, description, input, and load hint. Compact Rail
`Copy Typst failed: <message>` stays one truncated row with the full failure
line in tooltip/accessibility description while Desk wraps the full line.

Header notices render in a wrap-capable notice area below the top header row,
so long settings errors, `Manifest errors (N)` summaries plus per-file error
details, and replay warnings wrap visibly and stay in the window without
pushing buttons offscreen; narrow windows wrap the top row's actions. Replay
warnings show visible `⚠ Warning:` severity alongside `Session state partially
restored`, wrapped warning detail, and a native keyboard-focusable `Dismiss`
button (tooltip `Dismiss replay warning`) that clears `replay_warning`; backend
switching still clears stale replay warnings. Error status pills
(`<backend> not found — check Settings` / `<backend> error — check Settings`)
are focusable/clickable `Role::Button` controls with the visible focus stroke
that open Settings by click, Enter, or Space (or AccessKit Click), preserving
existing message text, hover detail, and full AccessKit description. Non-error status
pills stay non-actionable `Role::Status` text. Rail compact reservations and
Help compactness/layouts are preserved.

Behavior truth/drift tests live in `src/app/mod_tests.rs`,
`src/app/browser/tests.rs`, `src/app/result_card_tests.rs`,
`src/app/rail_tests.rs`, `src/help/tests.rs`, `src/help/guide_tests.rs`,
`src/app/help_panel_tests.rs`, and `src/app/tour/tests.rs`; keep
`docs/guide/getting-started.md`, `docs/guide/browser-settings-export.md`,
`docs/guide/`, `docs/adr/0001-multiple-cas-backends.md`, Help
quick_start/notes, and Tour copy in sync when behavior, labels, or
accessibility semantics change.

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
unchanged. Scope is Help presentation; narrow Help drawer and Desk center
minimum behavior (#89) is documented below. Scope does not include generic Desk
accessibility beyond the #90 truncation/disclosure work (#92), or browser
empty/loading states (#91). Behavior truth and drift tests live in
`src/help/tests.rs`, `src/help/guide_tests.rs`, and
`src/app/help_panel_tests.rs`; keep Help quick_start/notes,
`docs/guide/getting-started.md`, `docs/guide/browser-settings-export.md`, and
`docs/adr/0001-multiple-cas-backends.md` in sync when compact Help behavior or
labels change.

## Narrow Help drawer and Desk center minimum (issue #89)

Below `HELP_AUTO_COLLAPSE_WIDTH = 900.0`, Help still auto-collapses unless
explicitly toggled open, but an explicit narrow open (F1 or the header Help
button) renders the shared Help panel as a non-modal `egui::Area` overlay
drawer in both Rail and Desk layouts (`src/app/chrome.rs` `help_drawer_ui`).
The drawer is right-aligned, bounded to `HELP_DRAWER_MAX_WIDTH = 340.0` with
`HELP_DRAWER_MARGIN = 8.0`, scrolls vertically, exposes an accessible `Region`
named `Help drawer`, and shows a visible focusable `Close Help` button
(tooltip `Close the Help drawer (F1)`) beside the `Help drawer` label; F1 and
the header Help button still toggle it. At or above 900 px Help stays docked in
the right side panel. Docked and narrow Desk side panels are capped so the
center column keeps `DESK_CENTER_MIN_WIDTH = 360.0` (`DESK_HISTORY_MIN_WIDTH =
180.0`, `DESK_HELP_MIN_WIDTH = 220.0`); input card, result header/actions, and
Help controls render without horizontal clipping in Rail and Desk across
schemes. Pure helpers `help_presentation`, `help_drawer_width`,
`help_panel_visible`, and `toggle_help_state` live in `src/app/mod.rs`.
Behavior truth lives in `src/app/mod_tests.rs`
(`narrow_explicit_help_drawer_keeps_rail_desk_and_center_readable_and_toggleable`,
`help_panel_narrow_layouts_and_schemes_keep_primary_content_readable_and_unclipped`,
`help_panel_auto_collapses_when_narrow_but_stays_toggleable`); docs truth lives
in `docs/guide/getting-started.md`,
`docs/guide/browser-settings-export.md`, and the quick_start Help note, with
drift tests in `src/help/tests.rs`, `src/help/guide_tests.rs`, and
`src/app/help_panel_tests.rs`.

## Color scheme contrast and selected browser rows (issue #82)

All 12 schemes in `src/app/scheme/definitions.rs` keep their existing scheme
ids, names, and plot palettes. Palette-only corrections and central styling in
`src/app/scheme/styling.rs` keep semantic UI text (weak/hint text, error
messages, warnings, and accent hyperlink/quick-fix button labels) at WCAG AA
contrast (at least 4.5:1) over its actual backing `background`, `surface`,
`input_bg`, and resting/hovered/active button fills. Selected rows in the
Formulas, Constants, and Guide browser tabs use the scheme's selection text
color on primary and metadata/secondary text over the selection fill so selected
labels stay legible; unselected row colors, click/truncation/tooltip behavior,
and selection-over-hover precedence stay unchanged. Rendered/contrast tests
live in `src/app/scheme/tests.rs`, `src/app/browser/tests.rs`, and
`src/app/mod_tests.rs`; docs truth lives in
`docs/guide/browser-settings-export.md` with drift tests in
`src/help/tests.rs`, `src/help/guide_tests.rs`, and
`src/app/help_panel_tests.rs`.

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
  nearest visible point. `spec.rs` also builds canonical explicit-bound input
  (`plot_input_with_bounds`) from existing series expressions without a second
  parser/solver. `state.rs` owns per-entry `PlotWindows` (parameters default
  `1.0`, slider `-5.0..=5.0` step `0.1` expanding outward, drafts/inline
  errors preserving last valid value/curve, reset one/all; read-only plot
  variable display; editable numeric lower/upper range bounds with
  finite/ordered validation preserving last valid bounds/curve, **Reset
  range**, read-only symbolic bounds, and bound edits rewriting explicit spec
  input and sharing the same debounce path with no extra protocol field;
  visibility, view controls, last valid data, errors), debounce/coalescing scheduler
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
  framed window header, accent-bar section headings, grouped themed
  range/parameter/series/view/copy section cards, read-only plot
  variable label, editable numeric range-bound fields (accessible names `Plot
  <var> lower bound`/`upper bound`, inline errors, **Reset range**, symbolic
  read-only note), wrapped narrow controls, native focusable/keyboard-
  accessible controls with accessible names/tooltips and explicit `On`/`Off`
  text (no color-only state). Active scheme styling applies live: `apply_visuals`
  re-applies the active scheme to every viewport and window surface
  (window/plot/card surfaces, controls, validation/status colors and hover
  readout); stored history PNGs/exports keep original background. Backend switch cancellation hides a pending window's stale curve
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
  `docs/adr/0001-multiple-cas-backends.md`, Help plot/quick_start
  notes, and Tour plot copy; keep drift/needle tests in `src/help/tests.rs`,
  `src/help/guide_tests.rs`, `src/app/help_panel_tests.rs`, and
  `src/app/tour/tests.rs` in sync. Fast default tests (`src/plot/tests.rs`,
  `src/plot/state_tests.rs`, `src/app/plot_window_tests.rs`,
  `src/app/plot_integration_tests.rs`) never launch real CAS; gated
  `sage-tests` `worker_protocol` tests cover real Sage structured plot data.

## Drag-resizable plot pictures

Result-card plot pictures (legacy PNG and structured plot cards alike) in Rail
and Desk have an overlay bottom-right corner resize handle
(`src/app/plot_image_resize.rs`) with a visible diagonal grip, resize cursor,
tooltip, and accessible `Role::Button` labelled `Resize plot image` (description
includes current size and instructions). Width and height stay aspect-locked;
minimum is `96 × 64` unless the default is smaller, maximum is `960 × 640`
(clamped to the current column width and never below the legacy default), and
resizing clamps responsively in narrow layouts without losing the session-local
requested width. Dragging, focused arrow keys (32 px steps), double-click,
Enter, Home, Space, or the visible **Reset plot size** action (shown while
resized) update only per-entry session-local `PlotImageResizes` state on
`LocalCasApp` in `show_resizable_plot_image`; they never call the worker or
network, touch history, selection, editor input, exports, stored PNG/background
snapshots, structured plot cache, or the legacy PNG rendering path. Handle
focus uses a scheme-accent focus stroke; the visible grip, tooltip, and reset
action avoid color-only state. The separate interactive plot window is already
resized by its native OS window frame (`with_resizable(true)`) and needs no
extra canvas drag handle; its pan/zoom controls remain unchanged. Behavior
truth lives in `src/app/plot_image_resize.rs` unit tests and
`src/app/mod_tests.rs` (`plot_picture_resize_*`), with drift tests in
`src/app/help_panel_tests.rs`, `src/help/tests.rs`, `src/help/guide_tests.rs`,
and `src/app/tour/tests.rs`; keep `docs/guide/plots-and-numerics.md`,
`docs/guide/getting-started.md`, `docs/guide/browser-settings-export.md`,
`docs/guide/raw-sage-and-diagnostics.md`,
`docs/adr/0001-multiple-cas-backends.md`, README, Help plot/quick_start notes,
and Tour plot copy in sync.

## CLI and stdio protocol (issue #100)

Headless CLI lives in `src/cli/` (`mod.rs`, `args.rs`, `backend.rs`, `error.rs`,
`one_shot.rs`, `protocol.rs`, `serve.rs`, `tests.rs`) and is dispatched from
`src/main.rs` only when at least one argument is present; zero arguments still
launch the GUI. Dependency: pinned `clap = "=4.6.7"` with
`default-features = false` and features
`["std", "derive", "help", "usage", "error-context", "suggestions"]`; no
second parser, lowering engine, or solver (reuse `mathlang`/`cas` lowering,
manifest registry/discovery, worker supervisor, cancellation/kill/restart/
replay, and capability metadata). `localcas --version`/`-V` remains exact
`localcas 0.1.0\n` on stdout, exit `0`, empty stderr, without a display.

- **Commands and defaults**: `eval <EXPRESSION>` (`--backend` default `sage`,
  `--python`/`--executable` mutually exclusive argv-only aliases for manifest
  `override_exe`: built-in Python-probe manifests `sage`/`sympy` try the
  override as preferred first discovery candidate with fallback to declared
  candidates, so an invalid override path can still succeed; target-bearing
  built-ins `maxima`/`qalculate`/`pari_gp`/`octave`/`julia` validate an
  explicit override immediately and fail without fallback; `eval` and `serve`
  exit `3` when the backend is unavailable, while `backends` exits `0` with
  unavailable rows),
  `--timeout-ms` default `30000` minimum `1` (one-shot `eval` deadline covers
  startup readiness plus evaluation), `--json`),
  `backends` (optional `--backend`, overrides, `--json`; bounded discovery
  probes only, never spawns workers; unavailable rows still exit `0`),
  `check <EXPRESSION>` (`--backend`, `--json`; parse/lower only, never probes
  or spawns a worker), and `serve --stdio` (`--stdio` required, `--backend`
  default `sage` restricted to built-in `sage|sympy`, overrides,
  `--timeout-ms` default `30000` minimum `1` bounding each evaluation, startup
  readiness using manifest `worker.startup_timeout_secs` (`60` s built-ins)
  separate from per-evaluation timeouts, `--max-output-bytes` default
  `1048576` minimum `1024` so the `ready`/`capabilities` envelope with the
  serialized capability set, about `613` bytes, always fits).
- **Exit codes**: `0` success/clean EOF/shutdown; `1` eval/check operation
  failure (parse, unsupported, backend worker error, timeout, cancelled); `2`
  usage/invalid arguments/unknown backend/protocol startup failure; `3` backend
  unavailable for `eval` and `serve` (discovery probe, invalid target
  override, spawn, or startup Ready failure; `backends` exits `0` with
  unavailable rows). Clap argument errors print human-readable stderr and exit
  `2` even with `--json`;
  one-shot `eval`/`check` failure `--json` echoes the requested `--backend`
  verbatim while success uses the resolved backend id.
- **Protocol v1 (`protocol.rs`/`serve.rs`)**: newline-delimited UTF-8 JSON, one
  object per line; stdout carries protocol output only and is flushed per line,
  diagnostics go to stderr only. Request
  `{id:<u64 < u64::MAX>, method:<string>, params:<object optional>}`, success
  `{id, ok:true, result:{...}}`, error
  `{id:<id|null>, ok:false, error:{kind:<parse|unsupported|backend|timeout|oversized|cancelled|protocol>, message:<string>}}`.
  Request ids are unique among pending requests (internal remap avoids worker
  `INTERNAL_ID`); every accepted request gets exactly one completion. A
  duplicate pending id is rejected with a `protocol` error using that id
  while the original request still completes; invalid/missing ids use
  `id:null`. First valid method must be `hello {"protocol_version":1}` and
  returns `ready` with protocol version, localcas version, backend id/version,
  and capabilities; pre-ready malformed/oversized lines return bounded errors
  and keep waiting, unsupported/missing versions return a `protocol` error
  naming version `1` and exit `2`, and backend unavailable before ready writes
  stderr and exits `3`. Methods after ready: `eval {input}` (parse,
  unsupported, backend, timeout errors; timeout cancels worker and ignores late
  events), `cancel {target_id}`, `capabilities`, `shutdown`; unknown methods,
  duplicate pending ids, and `hello` after ready return `protocol` errors; the
  method namespace is extensible. `cancel` sends the target `cancelled`
  completion before the cancel result (`cancelled:true`); unknown/completed
  targets return `cancelled:false` with no extra target completion. `shutdown`
  finalizes pending evals with `cancelled`, sends `shutdown`, and exits `0`;
  EOF cancels pending evals and exits `0`. Request line cap is fixed
  `1048576` bytes (over-cap lines return `id:null` `oversized`, discard bytes
  through the newline, and keep serving); response lines include the trailing
  newline in `--max-output-bytes`, and oversized responses become correlated
  bounded `oversized` errors while overlong error messages are truncated
  preserving their kind.
- **Security/no-state**: CLI paths never initialize the GUI or read/write GUI
  history, settings, usage, or plot cache, and use no network access; temporary
  plot directories under the system temp directory are cleaned on exit;
  manifest loading, discovery, and worker spawn stay bounded, argv-only,
  offline; one-shot commands may load user manifests read-only from
  `$XDG_CONFIG_HOME/localcas/manifests`, while `serve --stdio` uses built-in manifests
  only (`sage|sympy`).
- **Tests/docs**: fast default targets `cli_version`, `cli_stdio`, `cli_serve`
  (deterministic fake worker via `--python`, no real CAS); gated `cli_sage`
  behind `sage-tests` and `cli_sympy` behind `sympy-tests` cover real SageMath
  and SymPy one-shot/serve/cancel/replay/shutdown. Targeted commands:
  `cargo test --offline --test cli_version`,
  `cargo test --offline --test cli_stdio`,
  `cargo test --offline --test cli_serve`,
  `cargo test --offline --test cli_sage --features sage-tests`,
  `cargo test --offline --test cli_sympy --features sympy-tests`. Docs truth
  lives in `docs/guide/cli-and-stdio-protocol.md`, Help quick_start notes, and
  drift tests in `src/help/tests.rs`,
  `src/help/guide_tests.rs`, and `src/app/help_panel_tests.rs`; keep them in
  sync with CLI/protocol behavior.

## Function Inspect view (issue #133)

`src/inspect/model.rs` is the pure backend-neutral model and wire format
(`InspectWire`, explicit `Section::Ready`/`Section::Unsupported`/`Section::Error`
states, `InspectAnalysis`, marker kinds, CSV/text helpers, `parse_inspect_command`,
canonical `target_for_input` eligibility shared with `src/assist/next_steps.rs`,
and structural family/parity summaries including correct parity composition for
`(x+1)^2`). `inspect(expr)` is an explicit input command handled before normal
evaluation; it opens the same themed non-modal Inspect window as the visible
**Inspect** button on suitable completed scalar result cards (unit-free
single-variable expressions or assignment right-hand sides; `i`/`I` are filtered
as imaginary units consistently). `INSPECT_CAPABLE_BACKENDS` is the declarative
capability table (`SageMath`, `SymPy`); Inspect uses the existing shared
parser/lowering/worker/session path, lowers to `__localcas_inspect__` through
`src/mathlang/{sage,sympy}.rs`, returns an optional structured `inspect_data`
protocol response (`src/cas/protocol.rs`), and is routed with synthetic request
ids (`src/app/inspect_integration.rs`, `INSPECT_REQUEST_ID_BASE = 1 << 61`) so
the Inspect action never creates or mutates history entries, selection, or
editor input (except explicit **Insert**). Inspect results are cached in a
bounded in-memory LRU (`INSPECT_CACHE_CAPACITY = 16`) keyed by backend, session
revision, expression, variable, plot range, Taylor point, and Taylor order;
session mutations, backend switches, errors, cancellations/restarts, replay
warnings, and Settings override changes clear it, and it is never persisted.
Worker payloads and `src/app/inspect_integration.rs` share the pure helper prelude
`src/cas/worker/inspect_common.py` (limit classification, stationary
classification, root brackets/sign changes) with backend-specific symbolic
operations kept in each worker.

Critical correctness: stationary points include only real roots (complex
critical roots never become stationary points); classification checks
successive derivatives to find the first exact nonzero value, so even-order
points (`x^4`) are local minima/maxima, odd-order points are stationary
inflections, and all-vanishing checks are explicitly flat rather than guessed.
Only finite limits become horizontal asymptotes; `AccumBounds`, `ind`, `nan`, and
unevaluated `limit(...)` outputs are reported as `nonconvergent`/`unevaluated`
limits and never as asymptotes. One-sided limits at denominator roots show
endpoint/jump behavior; infinite one-sided limits become vertical asymptotes,
both-finite become removable discontinuities, and other non-finite pairs become
explicit discontinuity entries. Real-root brackets are explicitly approximate
numeric brackets; sign-change notes are sampled around real roots.

Sections: overview (original/simplified forms, variable, backend,
domain/assumptions, structural family/parity), alternative/simplified forms
(preferred simplified form plus equivalent forms with per-form
`ok`/`unsupported`/`error` status, explicit reasons and caveats, and failed
forms kept visible rather than dropped), interactive plot (shared
`draw_shared_plot_canvas` renderer with the same theme/navigation/hover
behavior as history plot windows, range controls, series visibility, Reset
view/Auto-fit/Equal aspect/Grid/Reset range toggles, shape/line-style-coded
markers, bidirectional canvas-click/marker-list/card selection, and an
**Open interactive plot window** that opens or raises/focuses the shared
`Plot — inspect(...)` viewport with identical controls and accessible copy
confirmation), derivatives (first three orders, simplified forms,
monotonicity/concavity intervals from numeric sign samples, inflection points),
Taylor/Maclaurin series (defaults a=0, n=3, point/order controls with inline
validation and explicit update), real/complex roots (multiplicity/approximations/
approximate brackets, sign-change notes, real first), stationary points/extrema
(real roots only, min/max/stationary-inflection/flat classification,
per-result numeric provenance, plus a multivariable architecture card that is
explicitly unsupported for single-variable inspection), domain/limits/asymptotes,
monotonicity/symmetry/periodicity (periodicity computed where the backend
supports it and explicit otherwise), additional analysis (polynomial/rational
anatomy, numeric notable-values table, antiderivative, numeric definite
integral/arc length, curvature, fixed points/removable holes), and CAS
provenance/assumptions/warnings/unsupported reasons. Provenance is per result
(`exact / symbolic`, `numeric`, `structural`, `unsupported / not computed`, or
`not computed`) with numeric forms/approximations/samples/integrals never
labelled exact; unsupported backends show `unsupported / not computed` rather
than `numeric`.

Expression-bearing cards and rows expose **Copy** and, only when the text parses
in friendly syntax, **Insert** (editor only, no auto-evaluation); Inspect
formulas are typeset through the shared `MathRenderer` (unparseable or
unrasterizable formulas fall back to monospace) while Copy/Insert remain, and
the Inspect window, its full plot window, and the interactive plot window use
framed headers and styled grouped section cards. Tables and
summaries expose Copy/CSV/text actions (roots, stationary, limits, intervals,
notable values, multivariable, provenance). The plot window copy confirmation is
shown in both the Inspect window and the separate plot window. Pending/cancel/
retry/stale-response and backend-switch handling discard stale data, Esc/Close
Inspect restore editor focus, and the window follows the active color scheme
live across surfaces, plot styling, controls, statuses, focus, and
confirmations. Extended issue #133 analyses that are not implemented are listed
explicitly as `Not computed` gaps in worker payloads/UI and docs, never silently
omitted: plot trace/tangent/normal/secant/shaded-area/discontinuity-jump
overlays, chosen-point evaluation control, complex poles/residues/branch-cut
classification, series convergence radius/remainder and precision estimates,
surface area/volume of revolution, area between curves, inverse
existence/expression, curve intersections, amplitude/phase/vertex/axis/focus
family properties, and multivariable inspection. Fast tests live in
`src/inspect/tests.rs` and `src/app/inspect_integration_tests.rs` (fake/headless
only, never launch real CAS); gated real-backend coverage lives in
`tests/sage_bridge.rs` and `tests/sympy_backend.rs`. Docs truth lives in
`docs/guide/calculus-and-steps.md`, `docs/guide/plots-and-numerics.md`,
`docs/guide/getting-started.md`, `docs/guide/browser-settings-export.md`,
`docs/guide/backends.md`, `docs/guide/development.md`, `README.md`, and the Help
`inspect` entry with drift tests in `src/help/guide_tests.rs`.

## Result text sizing and steps output

`src/app/result_card.rs` `outcome_view` renders completed `Outcome::Value`
math with unbounded `preview::math_or_fallback` in Desk result cards
(`compact_failure == false`), so multi-line `steps(...)` and other value math
keep normal result text size instead of shrinking to a plot-height cap. Rail
history cards (`compact_failure == true`) keep
`preview::math_or_fallback_limited` with the compact height cap so fixed-height
rows stay bounded. Typeset math images expose their fallback text (or LaTeX
when the fallback is empty) as image `alt_text` and hover tooltip/accessible
description in `src/app/preview.rs`. Behavior truth lives in
`src/app/mod_tests.rs`
(`desk_value_math_is_not_height_capped_while_rail_value_math_stays_bounded`,
`typeset_math_preview_exposes_accessible_alt_text_and_tooltip`); docs truth
lives in `docs/guide/calculus-and-steps.md`, `docs/guide/getting-started.md`,
and `docs/guide/browser-settings-export.md`.

## Result cache and startup prewarm (issue #131)

Completed pure expression evaluations are cached in bounded in-memory LRU
`src/app/result_cache.rs` (`RESULT_CACHE_CAPACITY = 64`) keyed by
`(BackendId, session_revision, lowered code)`. Identical repeated expression
submissions append a new completed history entry from the cache without a
worker request; assignments, declared constants, and raw `sage:` input bump
the revision and clear entries/pending inserts, as do backend switches,
errors, cancellations/restarts, replay warnings, and effective Settings
override changes; the cache is never persisted and is not used for workbench,
plot, or derived action paths that need fresh worker state. At startup the
selected backend worker is spawned before history load, renderer, and browser
initialization so discovery, import, and handshake overlap startup work; once
ready, a queued user request runs before the automatic constants catalog fetch.
Behavior tests live in `src/app/eval_cache_tests.rs` and
`src/app/result_cache_tests.rs`; docs truth lives in
`docs/guide/getting-started.md` and `docs/guide/development.md`.

## Formula workbench (issue #127)

Built-in formula JSON records in `src/formulas/data/*.json` may carry optional
backward-compatible `expression` (friendly machine-readable scalar
expression), `output_symbol` (explicit output variable), and
`workbench_unavailable` (explicit reason numeric workbench evaluation is
unavailable) metadata; missing fields keep old/custom formula files valid and
show a clear unavailable note instead of failing silently. Formulas
(`src/formulas/workbench.rs`) resolves canonical units with the existing
offline unit catalog, builds substituted expressions with per-input conversions
to canonical units and optional output conversion (including affine
`degC`/`degF`), validates finite locale-independent numbers and compatible
units inline while preserving entered rows/errors, and gates non-scalar,
relation-only, differential, vector/tensor, multi-output, reserved-symbol or
non-friendly output symbols, unused inputs, and non-catalog-unit entries with
explicit reasons. Workbench request tokens are monotonic across session resets
(including reselecting the same formula), and the production manifest backend
switch invalidates pending workbench state and marks cleared formula routes
cancelled/error before dropping them. The Formulas tab detail (`src/app/browser/formulas.rs`)
renders an inline **Formula workbench** with an output-first substituted
expression preview/result strip, one numeric field per non-output variable with
persistent symbol/meaning/unit labels, searchable dimension-compatible unit
pickers, explicit **Calculate** (or Enter in a field), and **Insert into input**
(substituted expression through the existing swap/close insertion path).
Calculations use the normal parser/lowering/worker path once per explicit
request via synthetic request ids in `src/app/formula_integration.rs`
(`FORMULA_REQUEST_ID_BASE = 1 << 62`), never create/mutate history, selection,
or editor state, discard stale/backend-switch responses, and report
pending/result/error states with AccessKit `Role::Status` nodes and
non-color-only `Pending:`/`Result:`/`Error:` text. Backends without
`units_conversions` (SymPy, Maxima, PARI/GP, GNU Octave, Julia) show an
actionable Settings capability message and disable unit-bearing workbench
calculation; SageMath and Qalculate! support it. Controls are keyboard
reachable with visible focus, persistent accessible labels, and wrap without
clipping at `1280x800` and `720x440` across schemes. Parenthesized expressions
may contain conversions (`src/mathlang/parser/core.rs` `parse_group`) so
substituted input conversions compose inside one expression. Behavior truth;
docs live in `docs/guide/statmechanics-and-formulas.md`,
`docs/guide/browser-settings-export.md`, and `docs/guide/constants-and-units.md`
(the README is only a project overview).
Fast tests never launch real CAS and live in `src/formulas/tests.rs`,
`src/app/browser/tests.rs`, and `src/app/formula_integration_tests.rs`.

## README setup and installer SageMath support

`README.md` has a `## Setup` section documenting the Linux x86_64 prebuilt
scope, SageMath installation (distro commands `sudo pacman -S sagemath`,
`sudo apt install sagemath`, `sudo dnf install sagemath`; official SageMath
docs/conda for other systems; verification `sage --version` and
`python3 -c 'import sage.all, sage.repl.preparse'`), localcas installation
(prebuilt nightly installer, clone installer, optional `--install-sagemath` /
`LOCALCAS_INSTALL_SAGEMATH=1`, Arch `PKGBUILD` `makepkg -si` for the latest
stable release with a `sagemath` dependency, and source builds via `cargo
install --path . --locked` / `cargo build --release --locked` requiring
Rust/Cargo), brief optional-backend setup (SymPy via Python/pip or distro
package; `maxima`, `qalc`, `gp`, `octave-cli`, `julia` executables), and
verification (`localcas --version`, `localcas backends`, launching `localcas`,
Settings **Sage Python interpreter** override when auto-discovery fails).

`scripts/install.sh` keeps the existing no-root localcas install flow and adds
opt-in SageMath setup: detection via `sage --version` or `python3`/`python`
importing `sage.all, sage.repl.preparse` (never absolute `/usr/bin/python`);
`--install-sagemath` or truthy `LOCALCAS_INSTALL_SAGEMATH` (`1`, `true`, `yes`,
`on`); `-h`/`--help` usage and unknown-option rejection; argv-only package
manager install using `pacman -S --needed --noconfirm sagemath`, `apt-get
update` + `apt-get install -y sagemath`, `dnf install -y sagemath`, or
`zypper --non-interactive install sagemath`, run directly as root or through
`sudo`/`doas`, failing clearly before installing localcas when explicit
SageMath installation fails or no supported package manager/privilege tool is
available; skipping the package manager when SageMath is already available;
and after a default successful localcas install printing a non-fatal
missing-SageMath `Note:` with distro commands,
`--install-sagemath`/`LOCALCAS_INSTALL_SAGEMATH=1` hint, and installation
guide URL, or a short `SageMath detected.` line when present. Missing SageMath
never fails the default installer. `scripts/test-install.sh` (run by `cargo
test install_script`) covers missing-SageMath guidance, SageMath-detected
output, CLI/env explicit install with stub `sudo`/`pacman` creating `sage`,
already-available package-manager skip, missing package manager failure without
localcas files, and unknown-option rejection. Truth/drift tests live in
`src/help/guide_tests.rs`; keep `README.md`, `docs/guide/installation.md`,
`scripts/install.sh`, `scripts/test-install.sh`, and this section in sync.

## Build and test

Always run Cargo with all available CPU threads: prefix every compile/test/clippy
invocation with `CARGO_BUILD_JOBS=$(nproc)` (or pass `-j "$(nproc)"`), including
targeted tests and subagent runs. Do not leave Cargo on its default job limit.

Fast default suite (routine development; does not launch real Sage, SymPy, Maxima, Qalculate!, PARI/GP `gp`, GNU Octave `octave-cli`, or Julia `julia`; includes `cli_version`, `cli_stdio`, and `cli_serve`):

- `CARGO_BUILD_JOBS=$(nproc) cargo build`
- `CARGO_BUILD_JOBS=$(nproc) cargo test`
- `cargo fmt --all -- --check`
- `CARGO_BUILD_JOBS=$(nproc) cargo clippy --all-targets -- -D warnings`

Full suite (real Sage, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia integration tests; required before commit/merge/PR —
interpreter startup dominates test time, so the default `cargo test` gates the
`worker_protocol`, `sage_bridge`, and `cli_sage` targets behind `sage-tests`,
`sympy_backend` and `cli_sympy` behind `sympy-tests`, `maxima_backend` behind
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
- `CARGO_BUILD_JOBS=$(nproc) cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -D warnings`

Targeted real-Sage, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia runs:

- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test cli_stdio`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test cli_serve`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test worker_protocol --features sage-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test sage_bridge --features sage-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test cli_sage --features sage-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test sympy_backend --features sympy-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test cli_sympy --features sympy-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test maxima_backend --features maxima-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test qalculate_backend --features qalculate-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test pari_backend --features pari-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test octave_backend --features octave-tests`
- `CARGO_BUILD_JOBS=$(nproc) cargo test --offline --test julia_backend --features julia-tests`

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
