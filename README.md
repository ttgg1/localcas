<p align="center">
  <img src="packaging/localcas.svg" width="128" height="128" alt="localcas logo">
</p>

# localcas

**Friendly calculator math, typeset live and computed locally by SageMath (default), SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia.**

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Release: nightly](https://img.shields.io/badge/release-nightly-blue.svg)](https://github.com/ttgg1/localcas/releases/tag/nightly)
[![Repository: ttgg1/localcas](https://img.shields.io/badge/repository-ttgg1%2Flocalcas-181717.svg)](https://github.com/ttgg1/localcas)

`localcas` is a native desktop calculator front end for local computer algebra
backends. SageMath is the default backend and supports the full localcas
feature set; SymPy is an optional second local backend that supports a
documented subset; Maxima is an optional third local backend with a smaller
documented subset; Qalculate! is an optional fourth local backend with a
calculator-focused documented subset; PARI/GP is an optional fifth local
backend with an exact-arithmetic and algebraic documented subset; GNU Octave is
an optional sixth local backend declared by a built-in manifest with a
numeric/matrix/vector/complex documented subset; Julia is an optional seventh
local backend declared by a built-in manifest with a numeric/exact-rational/
matrix/vector/complex/combinatorics documented subset. You can also
add a local backend with a schema v2 TOML manifest (and optional adapter
script) under `$XDG_CONFIG_HOME/localcas/manifests` without Rust changes. You type
friendly, calculator-style math (such as
`int x^2 sin(x) dx` or `solve(x^2 - 5x + 6 = 0, x)`), see it typeset live in
LaTeX as you type, and press Enter to evaluate it in the active backend's
persistent local worker. The active backend remains the source of truth for
each calculation; `localcas` handles input, live preview, typeset results, and
contextual help.

Repository: <https://github.com/ttgg1/localcas> · Releases: <https://github.com/ttgg1/localcas/releases> · License: [GPL-3.0-or-later](LICENSE)

## Features

- **Friendly math input with live preview**: integrals, derivatives, limits,
  Taylor series, numerical methods, ODEs and first-order PDEs, Laplace/Fourier
  transforms, top-level `==` equation auto-solve shorthand, sums/products,
  solve, algebra, combinatorics and factorials,
  probability distributions, statistics and statistical mechanics, units and
  conversions, vectors and vector calculus, matrices and linear systems,
  complex numbers and phasors, plots, assignments, symbolic constants,
  and a raw `sage:` escape hatch.
- **Local CAS engines (SageMath default, optional SymPy, optional Maxima, optional Qalculate!, optional PARI/GP, optional GNU Octave, optional Julia)**:
  SageMath is the default backend and supports every localcas feature; SymPy
  is a second local backend with a documented capability subset (common
  symbolic/numeric calculus, solve, matrices, vectors, complex numbers,
  combinatorics, physical constants, and replay); Maxima is a third local
  backend with a smaller documented subset (symbolic/numeric evaluation, exact
  rationals, calculus, matrices, solve, complex numbers, combinatorics,
  session assignments, and replay); Qalculate! is a fourth local backend with a
  calculator-focused subset (symbolic/numeric evaluation, exact rationals,
  calculus, single-equation solve, complex numbers, combinatorics, units and
  conversions, a curated built-in physical-constants catalog, session
  assignments, and replay); PARI/GP is a fifth local backend with an
  exact-arithmetic and algebraic subset (symbolic polynomial/rational
  evaluation, numeric evaluation, exact rationals, factor and number theory,
  matrices, complex numbers, combinatorics, assignments, and replay); GNU
  Octave is a sixth local backend declared by the built-in manifest engine with
  a numeric/matrix/vector/complex subset (numeric evaluation, matrices, column
  vectors, complex numbers, assignments, and replay) and rejects unavailable
  families before worker dispatch; Julia is a seventh local backend declared
  by the built-in manifest engine with a numeric/exact-rational/matrix/vector/
  complex/combinatorics subset (numeric evaluation, exact rationals, matrices,
  vectors, complex numbers, combinatorics, assignments, and replay) and rejects
  unavailable families before worker dispatch. Julia uses only base Julia
  stdlib with no package installs and no network access.
  Local backends can also be defined by TOML manifests (`schema_version = 2`)
  in `$XDG_CONFIG_HOME/localcas/manifests` plus an optional JSON-lines adapter
  script or command; registry loading, Settings selection, lowering,
  capabilities, catalogs, provenance, and runtime launch all read the loaded
  manifest.
  Calculations run in the active backend's
  installed local process in a persistent session, with cancellation and
  worker recovery that replay prior assignments. Selecting a backend or editing
  an interpreter, Maxima executable, Qalculate! executable, PARI/GP executable,
  GNU Octave executable, or Julia executable override happens in Settings through the **CAS backend dropdown**,
  which auto-detects availability and discovered versions for loaded backend
  manifests. localcas
  itself uses no network connection at runtime (optional export tools such as
  Typst may consult their own package caches if you supply a custom template
  that imports packages). See [CAS backends](#cas-backends).
- **Typeset results and contextual help**: RaTeX-rendered LaTeX previews and
  results, diagnostics, a compact cursor-aware help panel (entry title,
  concise `Category · Backend` meta line, wrapped summary, **Guided tour**,
  and up to two contextual example buttons) with one native **Details**
  disclosure collapsed by default for full syntax, Sage equivalent, remaining examples,
  notes, collections, template chips, and readable backend capability limits,
  a guided first-run tour, backend provenance badges, and shared result-card
  actions (**Show steps** and a wrapped **Next steps** row with derived actions
  and a compatible-unit **Convert to…** picker).
- **Accessible rows, outcome status, and deliberate truncation**: Desk history
  rows and browser Examples/Formulas/Constants/Guide rows expose actionable
  AccessKit roles with full untruncated labels and descriptions, explicit
  selected state for selectable rows, visual child labels under a hidden
  accessibility subtree, Space/Enter, pointer, and AccessKit Click activation,
  text-click non-selection, and the shared scheme-aware focus stroke. Desk
  result header and Desk history rows use distinct non-color-only monospace
  glyphs (`…` Pending, `●` Result, `▲` Plot, `×` Error, `○` Cancelled) with
  scheme colors, and Desk and Rail expose AccessKit `Role::Status`
  status/detail (`Error: <message>`). Long content wraps or truncates deliberately
  with full tooltip and accessibility text: Desk result header input and
  custom badge, raw Sage previews, Rail history input/raw display, the inert
  one-row inline help strip, fixed-height Examples rows with `Load →` kept
  in-row, and one-row compact Rail `Copy Typst failed: <message>` (Desk
  wraps). Header settings/manifest/replay notices wrap in a notice area below
  the top row, replay warnings show `⚠ Warning:` severity and a focusable
  `Dismiss` button, and error status pills are focusable/clickable and open
  Settings with full detail in tooltip/accessibility description.
- **In-place assist and pickers**: a quiet read-only inline help strip shows
  the recognized command, function, constant, or unit under the cursor (for
  example `mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])`,
  `#c — speed of light in vacuum · 299792458 m s^-1`, or
  `m — length (metre) · prefixable unit`) without inserting text or stealing
  focus; deterministic quick-fix buttons appear inline with input
  diagnostics and on error result cards, rewriting the editor without
  evaluating or submitting; typing `#` opens a searchable constants picker;
  `unit(` and `to `/`-> ` open unit/conversion pickers with
  dimension-compatible filtering for conversions, and `Ctrl+Space` opens the
  ranked assist popup (`Ctrl+Space` at a unit position such as `9.81 ` opens
  the full searchable unit picker). While a popup is open, `Tab` or a mouse
  click accepts the highlighted suggestion and `Shift+Tab` selects the
  previous row; with no popup open, `Tab`/`Shift+Tab` move keyboard focus out
  of the editor through native controls. Enriched completions show signature,
  description, and example details with contextual ranking, local
  accepted-usage frequency/recency ranking (within the same context tier),
  capability filtering, and insertion skeletons such as `int` -> `int  dx`
  (cursor before `dx`); F1 or Help still opens the full contextual Help
  panel.
- **Interactive plot windows with parameters (SageMath)**: successful plot
  result cards with structured plot data show **Open interactive plot** to open
  or raise a separate per-entry `egui_plot` window (native OS window with an
  embedded fallback in headless contexts) without touching history, selection,
  editor input, or stored PNG/export snapshots. Windows offer pan (primary drag
  or plain scroll), zoom (Ctrl/Cmd+wheel or pinch), box zoom (secondary drag),
  double-click/**Reset view**, **Auto-fit**, **Equal aspect**, **Grid**, hover
  coordinate/nearest-series readouts, series visibility toggles, and a
  parameter panel for discovered free parameters (expression and bounds
  defaults `1`, expanding `-5..=5` step `0.1` slider plus validated finite
  numeric text, per-parameter/all reset, shared across multi-series
  `plot([f(x), g(x)], ...)` plots). Valid edits debounce about `180 ms`,
  coalesce to one latest resample, discard stale responses, hide stale
  geometry on backend error, and never add history entries; **Copy summary**,
  **Copy CSV**, and **Copy PNG fallback** are clipboard-only. Windows follow
  the active color scheme live; structured data is cached atomically at
  `config_dir()/plot_data/<entry_id>.json`. Missing/corrupt cache entries after
  restart (or before their data is loaded into memory), legacy/custom workers
  without `plot_data`, and raw `sage:` plots keep the legacy PNG-only result
  card.
- **Examples & Formulas browser**: curated friendly examples (including units
  and conversions on SageMath), 500+ independently written standard physics and
  math formulas, and a Constants catalog: SageMath and SymPy list 12 static
  Sage mathematical constants plus runtime SciPy physical constants loaded from
  the active backend's Python, Qalculate! lists its built-in `Qalculate!`
  catalog of 5 mathematical plus 19 physical constants with no Sage or SciPy
  rows, Maxima, PARI/GP, GNU Octave, and Julia show a friendly unavailable
  note with no rows, and custom manifests with `[catalog] kind = "inline"`
  provide their own static
  manifest catalog; search, filters, favorites, recent items, and user-added
  custom formulas are included.
- **Calculation history export**: one shared-header **Export** button in both
  layouts for the current session history — as PDF (default, rendered through
  Typst), Typst, or LaTeX — with Settings-controlled format, optional Typst
  template/LaTeX preamble overrides, a bundled grape-suite-inspired template,
  and a **Clean export (typeset only)** option.
- **Two layouts and polished desktop integration**: REPL + help rail and
  Calculator desk layouts, curated color schemes, copy as LaTeX/Typst/backend
  code (`Copy Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy Octave`, or `Copy Julia`), keyboard shortcuts,
  persistent history/settings with per-entry backend provenance, desktop
  entry, and SVG icon.

## Project status

`localcas` is in early development (version 0.1.0). Prebuilt **Linux x86_64**
binaries are published as a rolling `nightly` pre-release at
<https://github.com/ttgg1/localcas/releases/tag/nightly>, rebuilt nightly and
on every push to `main`. Other platforms are not packaged in v1. The runtime
prerequisites below still apply: the binary includes its helper code and fonts,
but the default SageMath backend needs a local SageMath installation and a
Sage-capable Python interpreter; the optional SymPy backend needs a local
Python that can import SymPy; the optional Maxima backend needs a local Maxima
executable and Python 3; the optional Qalculate! backend needs a local `qalc`
executable and Python 3; the optional PARI/GP backend needs a local `gp`
executable and Python 3; the optional GNU Octave backend needs a local
`octave-cli` executable and Python 3; the optional Julia backend needs a local
`julia` executable and Python 3. Custom backends need whatever local program their
user manifest declares (for example an executable script or command); no
network access is used.

## Contents

- [Features](#features)
- [Project status](#project-status)
- [Prerequisites](#prerequisites)
- [CAS backends](#cas-backends)
- [Architecture](#architecture)
- [Install](#install)
  - [Quick install](#quick-install)
  - [Install script (from a clone)](#install-script-from-a-clone)
  - [Arch Linux / pacman (`PKGBUILD`)](#arch-linux--pacman-pkgbuild)
  - [Manual download](#manual-download)
  - [From source](#from-source)
  - [Uninstall](#uninstall)
- [Run from source](#run-from-source)
- [CLI and stdio protocol](#cli-and-stdio-protocol)
- [Notation cheat-sheet](#notation-cheat-sheet)
- [Examples & Formulas browser](#examples--formulas-browser)
- [Guide and reference](#guide-and-reference)
- [Layouts, help, and shortcuts](#layouts-help-and-shortcuts)
  - [Export calculation history](#export-calculation-history)
- [Testing and development](#testing-and-development)
- [Contributing and reporting issues](#contributing-and-reporting-issues)
- [License](#license)

## Prerequisites

- **Rust** (stable toolchain with Cargo) only for building from source.
- **Linux x86_64** for the prebuilt release binaries: only Linux x86_64
  binaries are packaged in v1, and `scripts/install.sh` refuses other
  operating systems and architectures (e.g. ARM Linux). From-source builds
  need a Linux desktop with the toolchain and Sage below.
- **A local SageMath installation** (tested with Sage 10.10) plus a Python
  interpreter that can `import sage.all` and
  `from sage.repl.preparse import preparse`. This is required for the default
  SageMath backend and all SageMath-specific features.
  - `localcas` discovers an interpreter automatically at startup by probing,
    in order: the Settings override, `sage -python`, `python3`, `python`, and
    `/usr/bin/python`, using the first one that can import `sage.all` and
    `sage.repl.preparse.preparse`.
  - On a typical Linux install where Sage is exposed through system Python
    (e.g. `/usr/bin/python` imports `sage.all`), discovery succeeds with no
    configuration.
  - If auto-discovery fails or you want a specific interpreter, open
    **Settings** (the header's **Settings** button or `Ctrl+,`) and set **Sage Python
    interpreter** to the path of a Python executable that can import
    `sage.all`. Saving Settings applies a change to the active backend's
    interpreter override by restarting or switching the worker. The header
    status pill shows the connection state (e.g. `● SageMath 10.10`),
    `SageMath not found — check Settings`, or `SageMath error — check
    Settings`; full details appear in the tooltip and Settings dialog.
- **Optional: local SymPy** (second backend) plus a Python interpreter that can
  `import sympy`. Select **SymPy** under **CAS backend** in **Settings**.
  - `localcas` discovers a SymPy interpreter automatically by probing, in
    order: the Settings override, `python3`, `python`, and `/usr/bin/python`,
    using the first one that can `import sympy`.
  - If auto-discovery fails or you want a specific interpreter, set **SymPy
    Python interpreter** in **Settings** to the path of a Python executable
    that can import `sympy`; leave it blank to auto-detect.
  - SciPy in that same interpreter is optional. When present, it supplies the
    runtime `#name` physical constants and the Constants catalog's SciPy
    entries. When absent, `#name` evaluation gives a friendly error stating
    that SciPy (`scipy.constants`) could not be imported, static mathematical
    constants remain usable, and the catalog shows an unavailable state with
    **Retry** and a message naming the active SymPy Python.
  - The SymPy backend supports a documented subset of features; see
    [CAS backends](#cas-backends) for the capability table and limitations.
    SymPy itself is not bundled; the installed package and Python must be
    present at runtime.
- **Optional: local Maxima** (third backend) plus a Python 3 interpreter for
  the proxy worker. Select **Maxima** under **CAS backend** in **Settings**.
  - `localcas` discovers Maxima by validating **Maxima executable** from
    Settings (or `LOCALCAS_MAXIMA_PATH`) with `maxima --version`, otherwise it
    tries `maxima` and `/usr/bin/maxima`. It then probes `python3`, `python`,
    and `/usr/bin/python` for a Python 3 proxy that launches a persistent
    local Maxima process. Set **Maxima executable** in **Settings** to override
    the executable path; leave it blank to auto-detect.
  - The header status pill shows `● Maxima 5.50.0` (or the detected
    `Maxima <version>`), `Maxima not found — check Settings` for
    discovery/spawn failures, or `Maxima error — check Settings` for other
    errors; full details appear in the tooltip and Settings.
  - The Maxima backend supports a documented subset of features; see
    [CAS backends](#cas-backends) for the capability table and limitations.
    Maxima itself is not bundled; the executable and Python 3 must be present
    at runtime.
- **Optional: local Qalculate!** (fourth backend) plus a Python 3 interpreter
  for the proxy worker. Select **Qalculate!** under **CAS backend** in
  **Settings**.
  - `localcas` discovers Qalculate! by validating **Qalculate! executable**
    from Settings (or `LOCALCAS_QALC_PATH`) with `qalc --version`, otherwise it
    tries `qalc` and `/usr/bin/qalc`. It then probes `python3`, `python`, and
    `/usr/bin/python` for a stdlib Python 3 proxy that runs one-shot `qalc`
    invocations in isolated temporary `HOME`/XDG directories with deterministic
    flags. Set **Qalculate! executable** in **Settings** to override the
    executable path; leave it blank to auto-detect. `LOCALCAS_QALC_VERSION` is
    passed to the proxy after validation as `Qalculate! <version>`.
  - The header status pill shows `● Qalculate! 5.13.1` (or the detected
    `Qalculate! <version>`), `Qalculate! not found — check Settings` for
    discovery/spawn failures (including `failed to find a Qalculate!
    interpreter`), or `Qalculate! error — check Settings` for other errors; full
    details appear in the tooltip and Settings.
  - The Qalculate! backend supports a documented subset of features; see
    [CAS backends](#cas-backends) for the capability table and limitations.
    Qalculate! itself is not bundled; the `qalc` executable and Python 3 must
    be present at runtime.
- **Optional: local PARI/GP** (fifth backend) plus a Python 3 interpreter for
  the proxy worker. Select **PARI/GP** under **CAS backend** in **Settings**.
  - `localcas` discovers PARI/GP by validating **PARI/GP executable** from
    Settings (or `LOCALCAS_GP_PATH`) with `gp --version`, otherwise it tries
    `gp` and `/usr/bin/gp`. It then probes `python3`, `python`, and
    `/usr/bin/python` for a stdlib Python 3 proxy that owns a persistent
    `gp -f -q` child process in an isolated temporary `HOME` with `LC_ALL=C`.
    Set **PARI/GP executable** in **Settings** to override the executable path;
    leave it blank to auto-detect. `LOCALCAS_GP_VERSION` passes the validated
    version label (`PARI/GP <version>`) to the proxy. Each evaluation is
    bounded by `LOCALCAS_GP_TIMEOUT_MS` (default `5000` ms); a timeout kills
    and restarts `gp` and replays recorded assignments.
  - The header status pill shows `● PARI/GP 2.19.1` (or the detected
    `PARI/GP <version>`), `PARI/GP not found — check Settings` for
    discovery/missing-interpreter failures (including `failed to find a
    PARI/GP interpreter`), or `PARI/GP error — check Settings` for spawn
    failures and other errors; full details appear in the tooltip and
    Settings.
  - The PARI/GP backend supports a documented subset of features; see
    [CAS backends](#cas-backends) for the capability table and limitations.
    PARI/GP itself is not bundled; the `gp` executable and Python 3 must be
    present at runtime.
- **Optional: local GNU Octave** (sixth backend, declared by the built-in
  manifest engine) plus a Python 3 interpreter for the proxy worker. Select
  **GNU Octave** under **CAS backend** in **Settings**.
  - `localcas` discovers GNU Octave by validating **GNU Octave executable**
    from Settings (or `LOCALCAS_OCTAVE_PATH`) with `octave-cli --version`,
    otherwise it tries `octave-cli` and `/usr/bin/octave-cli`; the version
    marker `GNU Octave` is shown as `GNU Octave <version>` (for example
    `GNU Octave 11.3.0`). It then probes `python3`, `python`, and
    `/usr/bin/python` for a stdlib Python 3 proxy that owns a persistent
    `octave-cli` process with `--quiet`, `--no-init-all`, `--no-history`, and
    `--no-line-editing` flags. Set **GNU Octave executable** in **Settings** to
    override the executable path; leave it blank to auto-detect.
    `LOCALCAS_OCTAVE_VERSION` passes the validated version label to the proxy.
    Each evaluation is bounded by `LOCALCAS_OCTAVE_TIMEOUT_MS` (default
    `5000` ms); a timeout kills and restarts `octave-cli` and replays recorded
    assignments.
  - The header status pill shows `● GNU Octave 11.3.0` (or the detected
    `GNU Octave <version>`), `GNU Octave not found — check Settings` for
    discovery/missing-interpreter failures (including `failed to find a GNU
    Octave interpreter`), or `GNU Octave error — check Settings` for spawn
    failures and other errors; full details appear in the tooltip and
    Settings.
  - The GNU Octave backend supports a documented numeric/matrix/vector/complex
    subset of features; see [CAS backends](#cas-backends) for the capability
    table and limitations. GNU Octave itself is not bundled; the `octave-cli`
    executable and Python 3 must be present at runtime.
- **Optional: local Julia** (seventh backend, declared by the built-in
  manifest engine) plus a Python 3 interpreter for the proxy worker. Select
  **Julia** under **CAS backend** in **Settings**.
  - `localcas` discovers Julia by validating **Julia executable** from
    Settings (or `LOCALCAS_JULIA_PATH`) with `julia --version`, otherwise it
    tries `julia` and `/usr/bin/julia`; the lowercase `julia` marker is shown
    as `Julia <version>` (for example `Julia 1.12.3`). It then probes
    `python3`, `python`, and `/usr/bin/python` for a stdlib Python 3 proxy that
    owns a persistent `julia` process with `--startup-file=no`,
    `--history-file=no`, `--quiet`, and `--color=no` flags and a generated
    driver script in a temporary directory. Set **Julia executable** in
    Settings to override the executable path; leave it blank to auto-detect.
    `LOCALCAS_JULIA_VERSION` passes the validated version label to the proxy.
    Each evaluation is bounded by `LOCALCAS_JULIA_TIMEOUT_MS` (default `5000`
    ms); a timeout kills and restarts `julia` and replays recorded assignments.
  - The Julia proxy preserves inherited `HOME`/`PATH`, forces
    `JULIA_LOAD_PATH=@stdlib`, `JULIA_NUM_THREADS=1`, and
    `JULIA_PKG_OFFLINE=true`, uses only base Julia stdlib (`LinearAlgebra`,
    `Base64`), installs no packages, and makes no network access.
  - The header status pill shows `● Julia 1.12.3` (or the detected
    `Julia <version>`), `Julia not found — check Settings` for
    discovery/missing-interpreter failures (including `failed to find a Julia
    interpreter`), or `Julia error — check Settings` for spawn failures and
    other errors; full details appear in the tooltip and Settings.
  - The Julia backend supports a documented numeric/exact-rational/matrix/
    vector/complex/combinatorics subset of features; see
    [CAS backends](#cas-backends) for the capability table and limitations.
    Julia itself is not bundled; the `julia` executable and Python 3 must be
    present at runtime.
- **Optional: `pandoc`** for **Copy Typst** and Typst/PDF history export
  (tested with pandoc 3.11). It calls `pandoc -f latex -t typst` locally to
  convert result LaTeX to Typst math. By default it runs `pandoc` from `PATH`;
  open **Settings** and set **Pandoc executable (Copy Typst)** to override the
  executable path (leave blank to use `pandoc` on `PATH`).
- **Optional: `typst`** for history **PDF** export (tested with Typst 0.15);
  localcas runs `typst compile` locally on the generated Typst document. A
  `typst` on `PATH` is used. localcas itself performs no network access, and
  the bundled template needs no downloads; however, a custom Typst template
  that imports a package (for example `@preview/...`) may cause `typst` to
  consult or download its own package cache.
- **Optional: `pdflatex`** (TeX Live) for compiling and validating LaTeX
  **`.tex`** export files yourself (or running the real-tool validation tests).
  LaTeX export itself writes the `.tex` document without invoking a compiler,
  so a syntactically invalid custom preamble is not caught until you compile
  the `.tex` with `pdflatex`/TeX.

None of the backends is bundled; the installed Sage, SymPy, Maxima,
Qalculate!, PARI/GP, GNU Octave, or Julia environment must be present at
runtime.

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

## Architecture

- [ADR 0001: Multiple local CAS backends](docs/adr/0001-multiple-cas-backends.md)
  documents the backend contract, capability metadata, worker lifecycle,
  lowering seam, TOML manifest schema, history provenance, and offline rules.
- The original design is in
  [docs/superpowers/specs/2026-12-18-localcas-design.md](docs/superpowers/specs/2026-12-18-localcas-design.md).
- Interactive plots use the `egui_plot = "0.39"` crate (MIT/Apache-2.0,
  compatible with egui/eframe 0.38) in `Cargo.toml` with `Cargo.lock`
  committed. `src/plot/` holds pure plot model/spec/state/cache helpers,
  `src/app/plot_window.rs` renders immediate viewports, and
  `src/app/plot_integration.rs` wires result cards, cache, and debounced
  resampling without extending `Outcome::Plot`. One online fetch was used to
  add the lockfile entry; all builds and tests run `--offline` once the Cargo
  cache is populated, and runtime has no network access.

## Install

Prebuilt **Linux x86_64** binaries are published as a rolling `nightly`
pre-release at <https://github.com/ttgg1/localcas/releases/tag/nightly>. It is
rebuilt nightly and on every push to `main`, replacing the previous nightly
assets. Other platforms are not packaged in v1. The runtime prerequisites above
still apply: the binary includes its helper code and fonts, but you need a
local SageMath installation and a Sage-capable Python interpreter.

### Quick install

```sh
curl -fsSL https://raw.githubusercontent.com/ttgg1/localcas/main/scripts/install.sh | sh
```

This downloads the rolling `nightly` Linux x86_64 release from GitHub,
verifies its checksum, and installs the binary, desktop entry, icon, and
license without root.

### Install script (from a clone)

```sh
git clone https://github.com/ttgg1/localcas.git
cd localcas
sh scripts/install.sh    # installs binary + desktop entry + icon + license (no root needed)
```

`scripts/install.sh` downloads the `nightly` release assets
(`localcas-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS`), verifies the
SHA-256 checksum before extracting, refuses non-Linux hosts and non-x86_64
architectures (e.g. ARM Linux), requires the archive to contain the binary
`localcas`, desktop template `localcas.desktop.in`, icon `localcas.svg`, and
license `LICENSE`, and exits non-zero without installing anything on failure
(missing asset, checksum mismatch, download failure, or missing
desktop/icon/license file).

On success it installs, without root:

- the binary to `${PREFIX:-$HOME/.local/bin}/localcas` (mode 755);
- the desktop entry to
  `${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop`, with
  `Exec=` set to the absolute installed binary path (`${PREFIX:-$HOME/.local/bin}/localcas`,
  quoted/escaped as needed when the path contains spaces or reserved
  characters) so the launcher works even when `~/.local/bin` is not on `PATH`;
- the icon to
  `${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg`
  (mode 644);
- the license to
  `${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE` (mode 644).

With the default locations, **localcas** appears in your desktop application
menu after installation; launch it from there, or run `localcas` /
`~/.local/bin/localcas`. The installer prints the installed binary, desktop
entry, icon, and license paths. When available, the installer refreshes the
desktop and icon caches with `update-desktop-database` and
`gtk-update-icon-cache` (best-effort only).

- When `LOCALCAS_RELEASE_BASE_URL` is unset, downloads come from the public
  GitHub release URL. The script uses an authenticated `gh` CLI if available,
  otherwise `GH_TOKEN` or `GITHUB_TOKEN` if set, and otherwise downloads
  directly with curl or wget (no authentication is required).
- Set `PREFIX` to change the binary's install directory and `XDG_DATA_HOME` to
  change the data directory that holds the desktop entry, icon, and license,
  e.g.
  `PREFIX="$HOME/bin" XDG_DATA_HOME="$HOME/.local/share" sh scripts/install.sh`.
  When `XDG_DATA_HOME` is unset or empty, the script uses
  `$HOME/.local/share`. Both paths may contain spaces.
- Set `LOCALCAS_RELEASE_BASE_URL` to download both assets from another base
  URL (a mirror, or a local `file://` directory prepared with
  `gh release download`).
- If the install directory is not on your `PATH`, the script prints a hint;
  add it with e.g. `export PATH="$HOME/.local/bin:$PATH"`.

### Arch Linux / pacman (`PKGBUILD`)

The repository-root `PKGBUILD` packages the prebuilt nightly tarball (runtime
dependencies: `glibc`, `gcc-libs`, `sagemath`). The built package installs the
binary as `/usr/bin/localcas`, the desktop entry as
`/usr/share/applications/localcas.desktop` (with `Exec=/usr/bin/localcas`),
the icon as
`/usr/share/icons/hicolor/scalable/apps/localcas.svg`, and the license as
`/usr/share/licenses/localcas/LICENSE`, so the launcher appears in your
application menu. From a clone of the repository, build and install the
package (`makepkg` downloads the nightly tarball from the public release
URL):

```sh
git clone https://github.com/ttgg1/localcas.git
cd localcas
makepkg -si
```

For mirrors or offline builds, set `LOCALCAS_RELEASE_BASE_URL` to another
release base URL or a local `file://` directory and run `makepkg -si` with that
environment. Nightly builds skip the checksum (`sha256sums=('SKIP')`); stable
releases will pin checksums.

### Manual download

The release tarball extracts `localcas`, `localcas.desktop.in`,
`localcas.svg`, and `LICENSE` at its root. After verifying the checksum,
install them all (or at least the binary, keeping `LICENSE` alongside it when
redistributing):

```sh
curl -fLO https://github.com/ttgg1/localcas/releases/download/nightly/localcas-x86_64-unknown-linux-gnu.tar.gz
curl -fLO https://github.com/ttgg1/localcas/releases/download/nightly/SHA256SUMS
sha256sum -c SHA256SUMS
tar -xzf localcas-x86_64-unknown-linux-gnu.tar.gz
install -Dm755 localcas "$HOME/.local/bin/localcas"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
install -d "$data_home/applications" \
  "$data_home/icons/hicolor/scalable/apps" "$data_home/licenses/localcas"
sed "s|@EXEC@|\"$HOME/.local/bin/localcas\"|g" localcas.desktop.in \
  > "$data_home/applications/localcas.desktop"
chmod 644 "$data_home/applications/localcas.desktop"
install -Dm644 localcas.svg \
  "$data_home/icons/hicolor/scalable/apps/localcas.svg"
install -Dm644 LICENSE "$data_home/licenses/localcas/LICENSE"
```

If you install the binary elsewhere, adjust the desktop entry's `Exec=` path
accordingly (quote it if the path contains spaces).

### From source

```sh
cargo install --path . --locked
# or build a release binary without installing it:
cargo build --release --locked
# then use target/release/localcas
```

`cargo install` installs only the binary (by default to `~/.cargo/bin/localcas`);
it does not install the desktop entry, icon, or license. Use
`scripts/install.sh` or the manual steps above if you want an
application-menu launcher and the installed license copy; the repository-root
`LICENSE` is the project's full GPL-3.0-or-later license text.

Run `localcas --version` (or `-V`) to print the installed version without
opening a window (works headless).

### Uninstall

```sh
rm -f "${PREFIX:-$HOME/.local/bin}/localcas"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/applications/localcas.desktop"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/localcas.svg"
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE"
```

For the Arch package use `pacman -R localcas`. You can refresh desktop/icon
caches with `update-desktop-database` / `gtk-update-icon-cache` if desired.

Uninstalling removes the application, desktop entry, icon, and license copy; it
does **not** remove your exported calculation-history documents (or settings,
history, and formulas) under your downloads/data/config directories. Exported
documents are user documents and remain on disk until you delete them yourself.

## Run from source

```sh
cargo run
```

The app opens a native desktop window. Calculations run in a background worker
process for the active CAS backend, so the UI stays responsive while the
backend computes.

## CLI and stdio protocol

Running `localcas` with no arguments launches the GUI as before. Any arguments
dispatch the headless CLI built with the pinned `clap` dependency
(`clap = "=4.6.7"`, `default-features = false`, features `std`, `derive`,
`help`, `usage`, `error-context`, `suggestions`) declared in `Cargo.toml` and
`Cargo.lock`; it introduces no network access and all builds/tests run
`--offline`. `localcas --version` and `localcas -V` print exactly
`localcas 0.1.0` to stdout, exit `0`, write empty stderr, and work without a
display; `localcas --help` lists the subcommands.

The CLI reuses the existing friendly `mathlang` parser/lowering, backend
manifest registry and discovery, worker supervisor, cancellation/kill/restart/
replay, and capability metadata for SageMath, SymPy, Maxima, Qalculate!,
PARI/GP, GNU Octave, Julia, and custom user manifests. It is not a second
parser or solver. CLI paths never initialize the GUI, never read or write GUI
`settings.json`, `history.json`, `usage.json`, or `plot_data` caches, and use
no network access. One-shot `eval`, `backends`, and `check` may load user manifests from
`$XDG_CONFIG_HOME/localcas/manifests` read-only (a missing directory is normal);
`serve --stdio` accepts only the built-in `sage` and `sympy` backends.

### One-shot commands

```sh
localcas eval "1 + 1"
localcas eval "1 + 1" --backend sympy --json
localcas backends
localcas backends --backend sage --python /path/to/python --json
localcas check "int x^2 dx"
localcas serve --stdio --backend sage --timeout-ms 30000
```

- `localcas eval <EXPRESSION> [--backend <ID>] [--python <PATH> | --executable <PATH>] [--timeout-ms <MS>] [--json]`
  parses, lowers, and evaluates one expression in a temporary worker session.
  Defaults are `--backend sage` and `--timeout-ms 30000` (minimum `1`); the
  positional expression accepts hyphen-leading values. The `--timeout-ms`
  deadline covers both worker startup readiness and the evaluation itself.
  Human mode prints
  successful result text to stdout (non-empty `text`, else `latex`, else
  `stdout`) and failures to stderr as `<kind>: <message>`. `--json` prints one
  stable JSON envelope to stdout for both success and failure while preserving
  the nonzero exit code. A success envelope uses the resolved backend id:
  `{"ok":true,"backend":"sage","result":{"latex":"2","text":"2","stdout":"","stderr":"","image_path":null,"plot_data":null}}`.
  A failure envelope echoes the requested `--backend` value verbatim in
  `backend` (here for `eval`/`check`): `{"ok":false,"backend":"sage","error":{"kind":"parse","message":"expected expression, found end of input"}}`.
- `localcas backends [--backend <ID>] [--python <PATH> | --executable <PATH>] [--json]`
  lists the seven built-ins (`sage`, `sympy`, `maxima`, `qalculate`,
  `pari_gp`, `octave`, `julia`) plus valid user manifests. It runs bounded
  discovery probes only and never spawns workers; unavailable backends remain
  listed with `availability: "unavailable"` and an `error`, and the command
  still exits `0`. Unknown `--backend` exits `2`.
- `localcas check <EXPRESSION> [--backend <ID>] [--json]` parses and lowers one
  expression without discovery or worker launch; it has no interpreter
  override flags. Human mode prints `valid: <display>` or a stderr error;
  `--json` prints `{"ok":true,"backend":"sage","valid":true,"result":{"input":"1 + 1","code":"1+1","display":"1+1","latex":"1 + 1","kind":"Expression"}}`
  or `{"ok":false,"backend":"sage","valid":false,"error":{"kind":"parse","message":"..."}}`.
- `--python` and `--executable` are mutually exclusive aliases mapping to the
  selected manifest's `override_exe` when the manifest uses an override.
  Overrides are always argv-only, never shell-interpolated. The built-in
  Python-probe manifests (`sage`, `sympy`) try the override first as the
  preferred discovery candidate, then the manifest's declared candidates in
  order; discovery can therefore fall back to a declared interpreter, so a
  nonexistent or invalid override path can still succeed (exit `0`). The
  built-in target-bearing manifests (`maxima`, `qalculate`, `pari_gp`,
  `octave`, `julia`) validate an explicit override immediately against the
  target probe and fail without falling back to declared candidates. For
  `eval` and `serve`, an unavailable backend exits `3`; `backends` still lists
  unavailable rows and exits `0`.

### Persistent stdio server (`serve --stdio`)

```sh
localcas serve --stdio [--backend sage|sympy] [--python <PATH> | --executable <PATH>] \
  [--timeout-ms <MS>] [--max-output-bytes <BYTES>]
```

- `--stdio` is required. `--backend` defaults to `sage` and is restricted to
  the built-in `sage` or `sympy` manifests; other built-ins and custom ids are
  rejected with exit `2` and a stderr diagnostic.
- `--timeout-ms` defaults to `30000` (minimum `1`) and bounds each evaluation.
  Server startup readiness is separate: it waits up to the manifest's
  `worker.startup_timeout_secs` (`60` seconds for built-in manifests) before
  failing with exit `3`. One-shot `eval` instead applies its single
  `--timeout-ms` deadline across both startup readiness and evaluation.
- `--max-output-bytes` defaults to `1048576` (1 MiB) with a minimum of `1024`;
  the minimum exists so the `ready`/`capabilities` envelope with the
  serialized capability set (about `613` bytes) always fits. Response lines
  include the trailing newline in this cap.
- Strict stdout framing: stdout carries protocol output only, one JSON object
  per line, flushed per line. Diagnostics, startup errors, replay warnings, and
  backend error notes go to stderr; there are no banners, prompts, progress
  indicators, ANSI escapes, or log lines on stdout.
- The server uses built-in manifests only and a unique temporary plot directory
  under the system temp directory that is cleaned up on exit. It reads no GUI
  settings, history, usage, or plot cache and makes no network requests.

### Exit codes

- `0`: success, clean EOF, or clean `shutdown`.
- `1`: evaluation or check operation failure (parse, unsupported, backend
  worker error, timeout, cancelled).
- `2`: usage or invalid arguments, unknown backend, or protocol startup failure
  such as an unsupported `hello` protocol version.
- `3`: backend unavailable for `eval` and `serve` (discovery probe, invalid
  target override, spawn, or startup Ready failure); `backends` exits `0` with
  unavailable rows.

Clap `--help` and `--version` exit `0`. Clap argument errors print
human-readable stderr and exit `2` even when `--json` is present; they never
print a JSON envelope. Reachable `eval`/`backends`/`check` runtime errors with
`--json` do emit their JSON envelopes. `serve` startup backend-unavailable
errors write a stderr diagnostic and exit `3` without writing protocol stdout.

### Protocol v1

The persistent protocol is newline-delimited UTF-8 JSON: one JSON object per
line on stdin and stdout. Request lines are strictly decoded and capped at
`1048576` bytes (1 MiB, excluding the newline). Responses are capped by
`--max-output-bytes` (including the newline).

- Request: `{"id":<integer>,"method":"<name>","params":{...}}`; `params` is
  optional and defaults to `{}`. Only `id`, `method`, and `params` are allowed
  top-level fields; unknown top-level fields, wrong types, non-UTF-8 lines, and
  malformed JSON are `protocol` errors.
- Response envelope: success `{"id":<id>,"ok":true,"result":{...}}`; error
  `{"id":<id|null>,"ok":false,"error":{"kind":"<kind>","message":"<string>"}}`.
- Request ids are integers in `0..18446744073709551615` (`u64::MAX` is
  excluded so ids never collide with the worker supervisor's internal id; the
  server remaps client ids internally). Ids must be unique among pending
  requests. Every accepted request receives exactly one completion (success
  or correlated error). A duplicate pending id is rejected with a `protocol`
  error using that duplicate id while the original pending request still
  completes normally. Errors that occur before a valid id can be extracted
  use `"id":null`.
- Handshake: the first valid method must be `hello` with
  `params.protocol_version` equal to the number `1`. Malformed or oversized
  lines before `ready` return bounded errors and the server keeps waiting for a
  valid `hello`; a valid non-`hello` request before the handshake returns a
  `protocol` error and also keeps waiting. An unsupported, missing, or
  wrong-typed `protocol_version` returns a `protocol` error naming version `1`
  and then exits `2`. If the selected backend is unavailable before `ready`,
  the server writes a stderr diagnostic and exits `3` without protocol stdout.
- After `ready`, methods are `eval` (`params.input` string), `capabilities`,
  `cancel` (`params.target_id` pending request id), and `shutdown`. Unknown
  methods return `protocol` errors; `hello` after `ready` is a `protocol`
  error. The method namespace is extensible: `method` is a string and future
  protocol versions can add methods behind version negotiation, while v1
  rejects unknown methods and unknown top-level request fields.
- `eval` uses one persistent worker session, so assignments and raw session
  state persist across requests. Parse failures return `parse`; lowering
  failures after parse (for example unsupported features or raw code on SymPy)
  return `unsupported`; worker failures return `backend`. Per-evaluation
  timeout cancels the worker, returns `timeout`, ignores late worker events,
  and keeps the server usable; kill-and-replay backends replay prior
  assignments for later evaluations.
- `cancel` for a pending `eval` cancels the worker request, sends a `cancelled`
  error completion for the target id, and then sends
  `{"type":"cancel","target_id":<target>,"cancelled":true}` to the cancel
  request. Unknown or already-completed targets receive `cancelled:false` with
  no extra target completion.
- `capabilities` returns `{"type":"capabilities","capabilities":{...}}` with
  the same capability object as `ready` (backend id, 21 capability booleans,
  and `cancellation_strategy` `kill_and_replay` or `none`).
- `shutdown` finalizes pending evaluations with `cancelled` error completions,
  sends `{"type":"shutdown"}` to the shutdown request, and exits `0`. EOF on
  stdin finalizes pending evaluations with `cancelled` completions and exits
  `0` without a shutdown response.
- Error kinds: `parse`, `unsupported`, `backend`, `timeout`, `oversized`,
  `cancelled`, `protocol`.
- Request lines over the fixed `1048576`-byte cap return an `id:null`
  `oversized` error, discard bytes through the next newline, and keep serving.
  Any normal response line exceeding `--max-output-bytes` (default `1048576`,
  minimum `1024`, including newline) is replaced by a bounded `oversized` error
  correlated to the same request id; overlong error messages are truncated
  while preserving the error kind, then fall back to a bounded `oversized`
  error if needed.

Handshake and evaluation examples:

```json
{"id":1,"method":"hello","params":{"protocol_version":1}}
```

```json
{"id":1,"ok":true,"result":{"type":"ready","protocol_version":1,"localcas_version":"0.1.0","backend_id":"sage","backend_version":"10.10","capabilities":{"backend":"sage","symbolic_evaluation":true,"numeric_evaluation":true,"exact_rationals":true,"calculus":true,"matrices":true,"solve":true,"odes":true,"pdes":true,"vectors":true,"complex":true,"combinatorics":true,"distributions":true,"statistics":true,"transforms":true,"units_conversions":true,"physical_constants":true,"plots":true,"raw_code":true,"session_assignments":true,"replay":true,"advanced_helpers":true,"cancellation_strategy":"kill_and_replay"}}}
```

```json
{"id":2,"method":"eval","params":{"input":"1 + 1"}}
```

```json
{"id":2,"ok":true,"result":{"type":"eval","latex":"2","text":"2","stdout":"","stderr":"","image_path":null,"plot_data":null}}
```

```json
{"id":3,"ok":false,"error":{"kind":"parse","message":"expected expression, found end of input"}}
```

```json
{"id":4,"ok":false,"error":{"kind":"unsupported","message":"unsupported by SymPy backend: plots; select SageMath in Settings for plots."}}
```

```json
{"id":5,"ok":false,"error":{"kind":"backend","message":"boom"}}
```

```json
{"id":6,"ok":false,"error":{"kind":"timeout","message":"evaluation timed out after 30000 ms"}}
```

```json
{"id":7,"ok":false,"error":{"kind":"cancelled","message":"evaluation cancelled by client request"}}
```

```json
{"id":8,"ok":false,"error":{"kind":"oversized","message":"response exceeded maximum output size of 1024 bytes"}}
```

```json
{"id":9,"ok":false,"error":{"kind":"protocol","message":"unknown method `frobnicate`"}}
```

```json
{"id":null,"ok":false,"error":{"kind":"protocol","message":"malformed JSON: expected ident at line 1 column 2"}}
```

```json
{"id":10,"method":"cancel","params":{"target_id":7}}
```

```json
{"id":7,"ok":false,"error":{"kind":"cancelled","message":"evaluation cancelled by client request"}}
```

```json
{"id":10,"ok":true,"result":{"type":"cancel","target_id":7,"cancelled":true}}
```

```json
{"id":11,"method":"cancel","params":{"target_id":999}}
```

```json
{"id":11,"ok":true,"result":{"type":"cancel","target_id":999,"cancelled":false}}
```

```json
{"id":12,"method":"capabilities"}
```

```json
{"id":12,"ok":true,"result":{"type":"capabilities","capabilities":{"backend":"sage","symbolic_evaluation":true,"numeric_evaluation":true,"exact_rationals":true,"calculus":true,"matrices":true,"solve":true,"odes":true,"pdes":true,"vectors":true,"complex":true,"combinatorics":true,"distributions":true,"statistics":true,"transforms":true,"units_conversions":true,"physical_constants":true,"plots":true,"raw_code":true,"session_assignments":true,"replay":true,"advanced_helpers":true,"cancellation_strategy":"kill_and_replay"}}}
```

```json
{"id":13,"method":"shutdown"}
```

```json
{"id":13,"ok":true,"result":{"type":"shutdown"}}
```

Fast fake-worker-backed CLI tests are `cli_stdio`, `cli_serve`, and
`cli_version`; real-backend CLI tests are gated as `cli_sage` (behind
`sage-tests`) and `cli_sympy` (behind `sympy-tests`).

## Notation cheat-sheet

Friendly input is whitespace-insensitive, single-line math. The live preview
above the input shows how your input is parsed, and every result can be copied
as LaTeX, Typst (via local pandoc), or as its equivalent backend code (`Copy
Sage`, `Copy SymPy`, `Copy Maxima`, `Copy Qalculate`, `Copy PARI/GP`, `Copy
Octave`, or `Copy Julia`). The
examples below assume the default SageMath backend; SymPy, Maxima, Qalculate!,
PARI/GP, GNU Octave, and Julia support the
subsets listed in [CAS backends](#cas-backends) and reject unsupported
constructs with a friendly diagnostic instead of claiming they work.

| Construct | Examples | Sage equivalent |
|---|---|---|
| **Integral** (indefinite or definite) | `int x^2 sin(x) dx`, `int x^2 dx, x=0..pi`, `int 0..pi sin(x) dx`, `int 1/(1+x^2) dx, x=-inf..inf` | `integrate(x**2*sin(x), x)`, `integrate(sin(x), (x, 0, pi))` |
| **Step-by-step integration** | `steps(int x^2 dx)`, `steps(int 0..1 x^2 dx)`, `steps(int x*exp(x) dx)` | `__localcas_integration_steps__(x**2, 'x', None, None)`, `__localcas_integration_steps__(x**2, 'x', 0, 1)` |
| **Derivative** | `d/dx (x^3 e^x)`, `d/dθ sin(θ)` | `diff(x**3*e**x, x)` |
| **Limit** | `lim x->0 sin(x)/x`, `lim x->-inf 1/x`, `lim x->(pi/2) sin(x)` | `limit(sin(x)/x, x=0)` |
| **Taylor series** | `taylor(sin(x))` → `x - x^3/6`, `taylor(ln(x), x=1)`, `taylor(exp(x), x=0, 5)` | `f.taylor(x, a, n)` |
| **Numerical methods** | `nint(sin(x), x=0..pi)` → `2.0`, `nint x^2 0..4`, `nint(exp(-x^2), x=-inf..inf)`, `find_root(x^2 = 4, x=0..3)`, `find_root(x^2 - 4, x=0..3)`, `nsolve(cos(x) = x, x=0.7)` | `numerical_integral(sin(x), 0, pi)[0]`, `find_root(x**2-4, 0, 3)`, `sympy.nsolve(cos(x)-x, Symbol('x'), 0.7)` |
| **Differential equations** | `y' == k*y` → `y(x) = C1*e^(k*x)`, `y' == k*y, y(0) == y0` → `y(x) = y0*e^(k*x)`, `y'(t) == -lambda*y(t)`, `y'' + omega^2 y == 0`, `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0` → `y(x) = cos(omega*x)`, `ode(y' = k*y, y, x)` | `dsolve(Eq(Function('y')(x).diff(x), k*Function('y')(x)), Function('y')(x))` (SymPy); Sage reference `desolve(diff(y(x), x) == k*y(x), y(x))` |
| **Partial differential equations** | `u_t + c*u_x == 0` → `u(x, t) = F(x - c*t)`, `u_t == a*u_x`, `u_x + u_y == 0` → `u(x, y) = F(x - y)`, `u_t == 0` → `u(x, t) = F(x)`, `u_t == alpha*u_xx` (higher-order: parses/previews, solve reports first-order-only error) | `pdsolve(Eq(Derivative(Function('u')(x, t), t) + c*Derivative(Function('u')(x, t), x), 0), Function('u')(x, t))` (SymPy) |
| **Laplace & Fourier transforms** | `laplace(1, t, s)` → `1/s`, `laplace(exp(-a*t), t, s)` → `1/(a + s)`, `inverse_laplace(1/(s + a), s, t)` → `exp(-a*t)`, `fourier(exp(-x^2), x, k)` → `sqrt(pi)*exp(-k^2/4)`, `inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)` → `exp(-x^2)` | `laplace_transform(expr, t, s, noconds=True)`, `inverse_laplace_transform(F, s, t)`, `fourier_transform(f, x, k/(2*pi))`, `inverse_fourier_transform(F, k, x/(2*pi))/(2*pi)` (SymPy); Sage reference `laplace(expr, t, s)` |
| **Sum / product** | `sum 1/n^2, n=1..inf`, `prod n, n=1..5` | `sum(1/n**2, n, 1, oo)`, `product(n, n, 1, 5)` |
| **Solve** | `solve(x^2 - 5x + 6 = 0, x)`, `solve(x^2 = 4)`, `solve(x^2 = 4, x)`, `x^2 - 5x + 6 == 0` (top-level auto-solve), `x^2 == -1`, `solve(x^2 == 4)`, `solve([x + y == 3, x - y == 1], [x, y])` | `solve(x**2-5*x+6==0, x)`, `__localcas_solve_auto__(x**2==-1)` |
| **Algebra** | `simplify(x + x)`, `factor(x^2 - 1)`, `expand((x+1)^2)` | `simplify(x+x)`, `factor(x**2-1)`, `expand((x+1)**2)` |
| **Combinatorics and factorials** | `binom(5, 2)` → `10`, `choose(5, 2)`, `(5; 2)` → `10`, `5!` → `120`, `n!`, `multinomial(3, 1, 2)` → `60`, `perm(5, 2)` → `20`, `arrangements(5, 2)`, `falling_factorial(5, 2)`, `rising_factorial(5, 2)`, `gamma(5)` → `24` | `binomial(5, 2)`, `factorial(5)`, `multinomial(3, 1, 2)`, `falling_factorial(5, 2)`, `rising_factorial(5, 2)`, `gamma(5)` |
| **Probability distributions** | `normal(0, 1, x)`, `gaussian(0, sigma, 0)`, `binomial(10, 1/2, 5)` → `63/256`, `poisson(2, 3)` → `4/3*e^(-2)`, `exponential(2, x)`, `uniform(0, 2, 1)`, `geometric(1/2, 3)`; companions `normal_cdf(0, 1, 0)` → `1/2`, `binomial_cdf(10, 1/2, 5)` → `319/512`, `<family>_mean`, `<family>_variance`, `<family>_stddev` | closed-form Sage SR expressions; e.g. `normal` PDF `exp(-((x-mu)^2)/(2*sigma^2))/(sqrt(2*pi)*sigma)` and binomial CDF `sum(binomial(n,j)*p^j*(1-p)^(n-j), j, 0, k)` |
| **Statistics and statistical mechanics** | `mean([1, 2, 3, 4])` → `5/2`, `variance([1, 2, 3, 4])` → `5/4`, `stddev([1, 2, 3, 4])` → `sqrt(5)/2`; `boltzmann(E, T)`, `fermi_dirac(0, 0, T)` → `1/2`, `bose_einstein(E, mu, T)` (support `E > mu`), `maxwell_boltzmann(m, T, v)` (`T > 0`, `m > 0`), `partition([[0, 1], [1, 3]], T)` → `1 + 3*exp(-1/T)` | `sum_i v_i/n` (population variance `1/n`), `exp(-E/T)`, `1/(exp((E-mu)/T)+1)`, `1/(exp((E-mu)/T)-1)`, `sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T))`, `sum_i g_i*exp(-E_i/T)` with `k_B = 1` energy-scale convention |
| **Numeric approximation** | `approx(pi)`, `approx(pi, 10)` | `N(pi, digits=10)` |
| **Plot** | `plot(sin(x))`, `plot(sin(x), x=-5..5)`, `plot x^2 0 2`, `plot sin(t)^2 -pi pi` | `plot(sin(x), (x, -5, 5), legend_label="sin(x)")`, `plot(x**2, (x, 0, 2), legend_label="x^2")` |
| **Assignment** | `a = 5` then `a^2` | `a = 5` |
| **Symbolic constant** | `phi = const`, then `d/dx (phi x^2)`, `int phi x dx` | `phi = var('phi')` |
| **Built-in Sage constants** | `pi`/`π`, `e`, `golden_ratio` → `\phi`, `euler_gamma` → `\gamma_E`, `catalan` → `G`, `log2` → `\log(2)`, `khinchin` → `K_0`, `glaisher` → `A`, `twinprime` → `C_2`, `mertens` → `B_1`, `inf`/`oo`/`infinity`/`∞` → `\infty`; `approx(golden_ratio, 12)` → `1.61803398875` | `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, `oo`, `N(golden_ratio, digits=12)` |
| **Physical constants (`#name`)** | `#c` → `299792458 m/s`, `#hbar * #c`, `#e / #m_e`, `#k_B`, `#epsilon_0`, `#speed_of_light`, `#speed_of_light_in_vacuum`; bare `e`, `c`, `h`, `G`, `k`, `R`, `m_e` keep their existing meanings | `__localcas_physical_constant__('c')` resolved at runtime via `scipy.constants` |
| **Units & conversions** | `5 m to ft` → `16.40419948 ft`, `50 mph -> km/h` → `80.4672 km/h`, `5 ft + 2 in to m` → `1.5748 m`, `#g * 2 kg to N` → `19.6133 N`, `1 eV to J` → `1.602176634e-19 J`, `25 °C to °F` → `77 degF`, `1 kWh to MJ` → `3.6 MJ`, `sqrt(9 m^2)` → `3 m`, `sin(90 deg)` → `1`, `#hbar * #c to eV nm`, `#k_B * 300 K to eV`, `phi * unit(m)`, `unit(m)`, `2 eV to base` | `__localcas_quantity__(5, 'm')`, `__localcas_unit__('m')`, `__localcas_convert__(__localcas_quantity__(5, 'm'), 'ft')`, `'base'` target for `to base` |
| **Vectors & vector calculus** | `[1, 2, 3]`, `[x, y, z]`, `[phi, 0, 1]`; dot `[1,2,3]*[x,y,z]` or `dot([1,2,3], [x,y,z])`; cross `[x,y,z] x [1,2,3]` (or `×`) or `cross(u, v)`; `norm([1,2,3])`; `grad(x^2*y + z^3, [x,y,z])`, `div([x^2*y, y*z, z^2], [x,y,z])`, `curl([x^2*y, y*z, z^2], [x,y,z])`, `laplacian(x^2*y + z^3, [x,y,z])` | `vector([...])`, `.dot_product(v)`, `.cross_product(v)`, `.norm()`, `.gradient(coords)`, `.div(coords)`, `.curl(coords)`, `sum(diff(f, v, 2) for v in coords)` |
| **Matrices & linear systems** | `[[1, 2], [3, 4]]`, `[1, 2; 3, 4]`, `[1;2;3]`, `[1,0,0;0,1,0;0,0,1]`, `[1,0;0,1] * [x; y]`; `[[x, y], [1, phi]]`; `det([[1,2],[3,4]])`, `transpose(M)`, `inverse(M)`, `rank(M)`, `trace(M)`, `rref(M)`, `eigenvalues(M)`, `eigenvectors(M)`, `charpoly(M)`; `solve([x + y = 3, x - y = 1], [x, y])` | `matrix(SR, [[...], [...]]), M.det(), M.transpose(), M.inverse(), M.rank(), M.trace(), M.rref(), M.eigenvalues(), M.eigenvectors_right(), M.charpoly(), solve([...], [...], solution_dict=True)` |
| **Complex numbers & phasors** | `(1 + 2i) * (3 - i)`, `2i`, `abs(3 + 4i)`, `exp(i*pi)`, `arg(i)`, `conjugate(3 + 4i)`, `conj`, `real_part`/`re`, `imag_part`/`im`; `polar(2, pi/3)`, `rect(2, pi/3)` | `(1+2*I)*(3-I)`, `abs(3+4*I)`, `exp(I*pi)`, `arg(I)`, `conjugate(3+4*I)`, `real_part(3+4*I)`, `imag_part(3+4*I)`, `2*exp(I*pi/3)`, `2*cos(pi/3) + I*2*sin(pi/3)` |
| **Raw Sage escape hatch** | `sage: factor(x^2 - 1)` | sent to Sage as-is (with Sage preparsing) |

Details worth knowing:

- **Implicit multiplication** works by juxtaposition: `2x`, `x sin(x)`,
  `(x+1)(x-1)`, `2(x+1)`. It has the same precedence as `*` and `/` and is
  left-associative, so `1/2x` means `(1/2)*x`.
- **Powers and unary minus**: `^` binds tighter than unary minus, so
  `-x^2` means `-(x^2)`. `^` is right-associative.
- **Paren-free prefix plot shorthand**: as a whole top-level input,
  `plot <expr> <lower> <upper>` and `plot <expr> <lower>..<upper>` plot the
  scalar expression over the inferred single free variable, e.g.
  `plot x^2 0 2`, `plot x^2 0..2`, and `plot sin(t)^2 -pi pi` lower to
  `plot(x**2, (x, 0, 2), legend_label="x^2")` style
  `plot(expr, (var, lower, upper), legend_label="...")` calls.
  Each bound is a bound atom: optional unary `+`/`-` on a number,
  identifier/constant (`inf`, `pi`, etc.), physical constant, or a
  parenthesized scalar expression such as `(2*pi)`. Bounds must be scalar and
  dimensionless; unit quantities and structural vectors/matrices/lists are
  rejected with positioned diagnostics. Whitespace-separated bounds are split
  deterministically, so implicit multiplication cannot swallow them. The
  expression must be scalar and have exactly one free variable after excluding
  built-in/reserved constants; zero or multiple free variables give a friendly
  diagnostic pointing to the explicit form `plot(expr, x=lower..upper)`.
  Prefix plot is whole-input top-level shorthand; use call syntax
  `plot(expr, x=lower..upper)` inside assignments or other expressions, and
  existing `plot(expr)` default-range and call forms are unchanged.
  Successful scalar unit-free result cards whose input has one free variable
  also offer a **Plot** next step that derives `plot(expr, var=-5..5)` using
  that actual free variable; plot outcomes themselves show no **Next steps**
  row.
- **Interactive plot windows**: successful friendly plot results on SageMath
  carry structured plot data and show **Open interactive plot** on their
  result cards; pending/cancelled/error entries, raw `sage:` plots, legacy or
  custom workers without `plot_data`, and missing/corrupt cache entries (after
  restart or when not already loaded in memory) never open an empty window and
  stay PNG-only. The separate per-entry window
  (`Plot — <input>`, immediate viewport native OS window with embedded
  fallback in headless contexts) has pan/zoom/box zoom/double-click reset,
  **Reset view**, **Auto-fit**, **Equal aspect**, **Grid**, hover
  coordinate/nearest-series readouts, series visibility toggles, and a
  parameter panel. Multi-series plots use `plot([sin(x), cos(x)], x=-5..5)`;
  discovered free parameters in the expression and bounds (excluding plot
  variable, reserved constants/functions, and current session variables)
  default to `1`, use an expanding `-5..=5` step `0.1` slider and finite text
  entry with inline validation preserving the last valid curve, and reset per
  parameter/all. Valid edits debounce ~`180 ms`, coalesce latest, discard stale
  responses, show `Pending — updating plot…`, and on backend error hide stale
  geometry while keeping the window/params and showing `Plot error: <message>`
  with **Retry**/**Reset**; copy actions copy the read-only summary with sorted
  substitutions (for example `a = 2, b = 1`), visible CSV (`series,x,y`), or
  legacy PNG path, never mutate history/selection/editor, and stored PNGs and
  exports stay unchanged. See **Interactive plot window** under Layouts, help,
  and shortcuts and the [Plots and numerics](docs/guide/plots-and-numerics.md)
  guide.
- **Constants and names**: `pi`/`π`, `inf`/`∞`, `e`, and Greek letters such as
  `θ`, `ω` are accepted; Greek letters map to their ASCII names for Sage.
  Variables do not need to be declared — unbound symbols become symbolic
  variables automatically. Previously assigned names keep their values.
- **Symbolic constants**: `name = const` declares a symbolic constant such as
  `phi = const` (rejected with a PARI/GP diagnostic; PARI/GP supports only
  value assignments; GNU Octave and Julia also reject symbolic constant declarations
  because they are numeric-focused). Symbolic constants stay symbolic in results instead of
  becoming values, including through `d/dx`, `int`, and `lim`; for
  example `d/dx (phi x^2)` keeps `phi`. Built-in names (`pi`, `e`, `inf`,
  `golden_ratio`, function and command names) and reserved `__` worker names
  can't be declared as constants or used as ordinary assignment targets (e.g.
  `matrix = 5` is rejected). Redeclaring a constant is harmless, and a later
  `name = <expression>` assignment replaces it with a value. Qalculate! rejects
  constant declarations (`phi = const`) with a positioned Qalculate! diagnostic
  naming SageMath in Settings while still supporting value assignments. PARI/GP
  rejects `phi = const` too and supports value assignments.
- **Built-in Sage constants**: friendly notation recognizes the exact Sage
  symbolic constants `pi`/`π`, `e`, `golden_ratio` (`\phi` preview),
  `euler_gamma` (`\gamma_E`), `catalan` (`G`), `log2` (`\log(2)`),
  `khinchin` (`K_0`), `glaisher` (`A`), `twinprime` (`C_2`), `mertens`
  (`B_1`), `inf`/`oo`/`infinity`/`∞` (`\infty`, with unary minus for
  `-infinity`), and imaginary `i`/`I`. They are copied from Sage's own
  namespace and evaluated exactly/symbolically through Sage (no hardcoded
  numeric approximations in Rust); use `approx(golden_ratio, 12)` →
  `1.61803398875` or `approx(const, digits)` for decimals. They work with
  `diff`/`d/dx`, `int`, `lim`, `simplify`, `solve`, `taylor`, plots, and
  session replay. `phi` is **not** reserved: `phi = const` (and Greek `φ`) is
  an ordinary user symbolic constant that coexists with `golden_ratio`.
  Built-in constants (including `golden_ratio`, `euler_gamma`, `catalan`,
  `log2`, `khinchin`, `glaisher`, `twinprime`, `mertens`, `infinity`) cannot be
  assigned, declared with `name = const`, or used as binding variables in
  integrals, derivatives, limits, sums/products, taylor, plot, solve, numerical
  methods, ODEs, PDEs, or transforms; `i`/`I` keep their imaginary-unit
  diagnostics. There are no uppercase Sage class aliases (`GoldenRatio`),
  no `NaN`, and no `golden`/`phi` aliases; use raw `sage:` as the escape hatch
  on SageMath. On the SymPy backend the same friendly built-in names are
  available: `pi`, `e`, `golden_ratio`, `euler_gamma`, `catalan`, and `log2`
  map to SymPy constants, while `khinchin`, `glaisher`, `twinprime`, and
  `mertens` use mpmath values at default precision when available (otherwise
  stay symbolic). On the Maxima backend only basic `pi`, `e`, `i`/`I`, and
  `inf` map to Maxima `%pi`, `%e`, `%i`, and `inf`; the named Sage constants are
  rejected with an unsupported diagnostic. On the Qalculate! backend only
  `pi`/`π`, `e`, `i`/`I`, `golden_ratio` (lowered to Qalculate `golden`),
  `catalan`, and `inf`/`oo`/`infinity` (lowered to `infinity`) are supported;
  other named Sage constants (`euler_gamma`, `log2`, `khinchin`, `glaisher`,
  `twinprime`, `mertens`) are rejected with a Qalculate! diagnostic. On the
  PARI/GP backend only `pi`/`π` (GP `Pi`), `e` (GP `exp(1)`), `i`/`I` (GP `I`),
  and `inf`/`oo`/`infinity` (GP `oo`) are supported; named Sage constants are
  rejected with a PARI/GP diagnostic. On the GNU Octave backend only `pi`,
  `e` (`exp(1)`), `i`/`I` (`1i`), and `inf`/`oo`/`infinity` (`Inf`) are mapped;
  named Sage constants are not mapped or usable there. On the Julia backend
  only `pi`, `e` (`exp(1)`), `i`/`I` (`im`), and `inf`/`oo`/`infinity`
  (`Inf`) are mapped; named Sage constants are not mapped or usable there.
  Symbolic transcendental
  functions with
  free symbolic variables are rejected in PARI/GP lowering (use numeric or
  constant arguments, or SageMath in Settings).
- **Physical constants (`#name`)**: prefix a physical constant with `#`
  to keep it distinct from ordinary variables: `#c` → `299792458 m/s`,
  `#hbar * #c`, `#e / #m_e`, `#k_B`, `#epsilon_0`. On SageMath and SymPy,
  supported names are the exact SciPy aliases `c`/`speed_of_light`, `mu_0`,
  `epsilon_0`, `h`/`Planck`, `hbar`, `G`/`gravitational_constant`, `g`,
  `e`/`elementary_charge`, `eV`/`electron_volt`, `R`/`gas_constant`,
  `alpha`/`fine_structure`, `N_A`/`Avogadro`, `k`/`Boltzmann`/`k_B`,
  `sigma`/`Stefan_Boltzmann`, `Wien`, `Rydberg`, `m_e`/`electron_mass`,
  `m_p`/`proton_mass`, `m_n`/`neutron_mass`, and `u`/`atomic_mass`, or
  case-sensitive lowercase normalized slugs of any
  `scipy.constants.physical_constants` key (runs of non-`[a-z0-9]` become `_`;
  e.g. `#speed_of_light_in_vacuum`, `#electron_mass`). On Qalculate!, `#name`
  resolves only the curated Qalculate! catalog's 19 verified physical constants
  plus the 5 supported mathematical constants: `#c`/`#speed_of_light`,
  `#h`/`#Planck`, `#hbar`, `#G`/`#gravitational_constant`, `#g`,
  `#e`/`#elementary_charge`, `#eV`, `#R`/`#gas_constant`,
  `#alpha`/`#fine_structure`, `#N_A`/`#Avogadro`,
  `#k`/`#Boltzmann`/`#k_B`, `#sigma`/`#Stefan_Boltzmann`, `#Rydberg`,
  `#m_e`, `#m_p`, `#m_n`, `#u`/`#atomic_mass`, `#epsilon_0`, and `#mu_0`;
  `#Wien`, unknown/unavailable names, and non-curated slugs are rejected in
  lowering with a Qalculate! diagnostic naming SageMath in Settings. `#` is a
  single-atom prefix, not a comment or operator,
  and must immediately precede an ASCII name with no whitespace (`#c` works,
  `# c` is malformed); `#` alone, `##`, non-ASCII names, uppercase/malformed
  slugs, unknown simple names, and `#i`/`#I` (use bare `i`/`I`) get positioned
  parser diagnostics, and unknown `#foo_bar` slugs give a friendly worker
  error naming the constant. **Collision table**: bare `c`, `h`, `G`, `k`,
  `R`, `m_e`, `m_p`, `m_n`, `u`, `alpha`, `sigma`, `eV`, `Planck`, `N_A`,
  `Wien`, `Rydberg`, etc. remain ordinary variables/parameters; bare `e` is
  Euler's number (`#e` is elementary charge); bare `i`/`I` are the imaginary
  unit; bare `pi`/`π` remain pi; physical constants always require `#`.
  Physical constants are **approximate** runtime floats resolved by the worker
  lazily from the installed `scipy.constants` database (with its units,
  uncertainties, and CODATA provenance; exact mathematical constants remain
  bare/Sage). Unit-bearing `#name` constants carry their SciPy units (`#c` is
  `m/s`, `#g` is `m/s^2`, `#hbar` is `s J`, `#k_B` is `J/K`) so they compose
  with friendly unit conversions such as `#hbar * #c to eV nm` and
  `#k_B * 300 K to eV`;
  dimensionless constants remain ordinary scalars. Values/arithmetic,
  `approx`, calculus, plots, session replay, and Copy Sage work on SageMath;
  `#name` values, arithmetic, and `approx` work on SymPy as scalar floats
  without unit metadata because units and plots require SageMath. On
  Qalculate!, `#name` values are curated static catalog values with units and
  work with unit composition, conversions, and Qalculate!'s supported
  arithmetic/calculus; `approx` and plots are unsupported there. Maxima has
  no physical constants: `#name` is rejected with a capability diagnostic
  naming SageMath in Settings, and the Constants catalog shows a friendly
  unavailable note with no rows. PARI/GP also has no physical constants:
  `#name` is rejected before worker dispatch, the Constants catalog shows
  `Physical constants are unavailable in the PARI/GP backend; select SageMath
  in Settings for physical constants.` with no stale Sage, SciPy, or
  Qalculate! rows, and the `#` picker stays empty with the capability note.
  GNU Octave also has no physical constants: `#name` is rejected before worker
  dispatch, the Constants catalog shows `Physical constants are unavailable in
  the GNU Octave backend; select SageMath in Settings for physical constants.`
  with no stale Sage, SciPy, or Qalculate! rows, and the `#` picker stays empty
  with the capability note. On
  SageMath and SymPy the constants are also
  available in the runtime SciPy constants catalog loaded from the active
  backend's Python (no numeric SciPy values or physical-constant tables are
  hardcoded in Rust/JSON for those runtime catalogs); Qalculate! uses its own
  curated built-in catalog in Rust with static values, titles, descriptions,
  units, and `Qalculate! built-in catalog` provenance, with no Sage or SciPy
  rows. `#` syntax is `case-sensitive` and no sampling/rvs helpers are
  provided. If SciPy is missing on SageMath/SymPy, `#name` evaluation gives a
  friendly error stating that SciPy (`scipy.constants`) could not be imported
  and the worker survives while Sage constants remain usable; the Constants
  catalog instead shows an unavailable warning naming the active backend's
  Python. Raw `sage:` code is untouched on SageMath and rejected on SymPy,
  Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia.
- **Constants picker (`#`)**: typing `#` opens an in-place, searchable
  constants picker that filters aliases, titles, slugs, symbols, values, and
  descriptions as you type. Selecting a physical constant inserts its
  conventional short alias (`#c`, `#hbar`, `#k_B`, `#N_A`, ...); selecting a
  specific alias row (for example `#speed_of_light`) inserts that alias, and
  constants without a preferred alias use the fallback `#slug`.
  On SageMath and SymPy, static Sage mathematical constants remain listed and
  insertable when SciPy is absent, with a friendly unavailable note for
  physical constants. On Maxima the `#` picker stays empty with the Maxima
  capability note and no static Sage rows. On Qalculate! the `#` picker lists
  the built-in Qalculate! catalog's mathematical and physical entries with
  preferred aliases and fallback `#slug`, and needs no SciPy load. On PARI/GP,
  GNU Octave, and Julia the `#` picker stays empty with the physical-constants
  capability note and no stale rows.
- **Units and conversions**: numeric literals followed by a unit expression
  are quantities (`5 m`, `5m`, `5 m/s^2`, `100 km/h`), evaluated against an
  offline exact-factor catalog. **Collision rule**: on SageMath, SymPy, and
  Maxima, bare identifiers keep their ordinary variable/constant meaning (`m`,
  `s`, `G`, `phi`, etc.; `i`/`I` remain imaginary units), and a unit is
  recognized only after a numeric literal, inside a conversion target, or
  inside the explicit `unit(...)` escape — so `5 m` is five meters while `5*m`
  multiplies by variable `m`, `x m` stays implicit variable multiplication, and
  `unit(m)` is the quantity 1 m (`2 * unit(m)` and `phi * unit(m)` stay
  symbolic while carrying units). On Qalculate!, free identifiers colliding
  with its units (including prefixed spellings), physical constants, or
  functions are rejected in lowering before dispatch, so use `5 m`/`unit(m)`
  quantities and assigned non-colliding names for symbols. PARI/GP and GNU
  Octave reject all unit quantities, `unit(...)`, conversions, and physical
  constants before worker dispatch with their own capability diagnostics naming
  SageMath in Settings. Unit expressions support implicit or `*` multiplication,
  `/`, parentheses (`J/(kg K)`), integer or rational powers (`m^2`, `s^-1`,
  `m^(1/2)`), and attached exponent shorthands (`m2`, `s-1`) whose exponent
  must be adjacent to its unit with no whitespace (`m 2` and `5 m 2` are not
  exponent shorthand); whitespace between unit factors, operators, and
  parentheses is otherwise ignored. Immediate SI prefixes (`km`, `mm`, `cm`,
  `µm`/`μm`/`um`, `nm`,
  `MeV`, `GeV`, `kPa`, `ns`, `kWh`, `kcal`, ...), plural/long aliases
  (`meters`, `feet`, `seconds`, ...), and common non-SI/physics units are
  included: SI base and derived units plus `min`, `h`, `day`, `L`, `t`, `ft`,
  `in`, `yd`, `mi`, `lb`, `eV` family, `Å`/`angstrom`, `fm`, `barn`,
  `u`/`amu`, `au`, `ly`, `pc`, `bar`, `atm`, `torr`/`mmHg`, `cal`/`kcal`,
  `erg`, `dyn`, `G`/`gauss`, `Mx`, `Oe`, `deg`/`rad`/`arcmin`/`arcsec`, `sr`,
  `rpm`, `mph`, and `kWh`. Unicode symbols are accepted (`Ω`/`ohm`, `Å`,
  `µ`/`μ` micro prefixes, `°`, `°C`, `°F`). Conversions use `to` or `->` at
  the end of an expression (`5 m to ft`, `50 mph -> km/h`); the target may be
  a unit expression, `base` (SI base units), or `optimal` (`to optimal` is
  deferred / not implemented yet and reports a positioned friendly diagnostic
  suggesting `to base` or an explicit unit). Conversion and arithmetic require
  matching dimensions: incompatible dimensions (`5 m to s`), incompatible
  arithmetic (`5 m + 2 s`), malformed or unknown units, and non-scalar
  quantities give positioned parser diagnostics or friendly worker errors
  while the worker survives. Base dimensions are length, mass, time, current,
  temperature, amount, and luminous intensity; angles (`rad`, `deg`, `°`) are
  dimensionless factors (`sin(90 deg)` gives `1`), trig accepts
  dimensionless/angle arguments, and `exp`/`log`/`ln` and other transcendentals
  require dimensionless arguments. `sqrt` and powers carry dimensions
  (`sqrt(9 m^2)` gives `3 m`; rational exponents are supported). Affine
  Celsius/Fahrenheit literals convert to Kelvin internally for arithmetic
  (`25 °C` is `298.15 K`); conversions to/from `°C`/`°F` apply the affine
  offset (`25 °C to °F` gives `77 degF`), and compound units containing affine
  temperature units are rejected. Results without an explicit `to` display SI
  base units after addition/dimension normalization by default; explicit
  conversions display the requested target unit. Results render with units in
  text using ASCII canonical ids (`16.40419948 ft`, `1.602176634e-19 J`,
  `77 degF`) and in LaTeX (`16.40419948\,\mathrm{ft}`,
  `\mathrm{m}/\mathrm{s}^{2}`, `77\,{}^\circ\mathrm{F}`, `\Omega`), using
  exact terminating decimals where possible, scientific notation for extreme
  magnitudes, and 10 significant digits for repeating rational conversions;
  `approx`/`N` preserve units while approximating the numeric coefficient.
  Symbolic Sage constants compose with units, and `#name` physical constants
  carry runtime SciPy unit metadata (`#c` is `m/s`, `#hbar` is `s J`, `#k_B`
  is `J/K`) so `#hbar * #c to eV nm` and `#k_B * 300 K to eV` work;
  dimensionless `#name` constants stay ordinary scalars. Copy Sage lowers
  quantities/conversions to the internal `__localcas_quantity__`,
  `__localcas_unit__`, and `__localcas_convert__` helpers, while raw `sage:`
  is untouched. Provenance is offline with no network: the exact-factor unit
  catalog uses exact SI definitions and defined conversion factors (for
  example `1 in = 0.0254 m`, `1 eV = 1.602176634e-19 J`, `1 kWh = 3.6 MJ`,
  `0 °C = 273.15 K`), while `#name` physical constants are approximate runtime
  values with CODATA provenance from the installed SciPy `scipy.constants`
  database. On Qalculate!, `#name` physical constants are curated static values
  from the built-in `Qalculate! built-in catalog` (no Sage or SciPy rows), with
  units and titles/descriptions derived from the same metadata table used by
  lowering. **Units and conversions are supported on SageMath and Qalculate!**: on SymPy,
  Maxima, PARI/GP, GNU Octave, and Julia, unit quantities, `unit(...)`, conversions,
  and unit-bearing physical-constant composition are rejected before worker
  dispatch, unit picker rows are withheld with a capability note, and the
  result-card **Convert to…** action is omitted (GNU Octave and Julia also hide all
  scalar next steps while matrix actions remain). Qalculate! supports unit quantities,
  `unit(...)`, conversions, `to base`, affine temperatures (`degC` lowers to
  `celsius`, `degF` to `fahrenheit`), unit gauss (`G` -> `gauss`; physical
  `#G` -> `G`), unit pickers, conversion quick fixes, and **Convert to…**;
  incompatible dimensions such as `5 m to s` and `5 m + 2 s` are rejected
  before `qalc` with Qalculate! diagnostics. Qalculate! results use exact
  rational output (`fractions exact`), for example `5 m to ft` renders
  `(6250/381) ft`.
- **Unit and conversion picker**: unit suggestions open automatically after
  `unit(` and after `to ` / `-> ` with trailing whitespace; `Ctrl+Space` at a
  unit position such as `9.81 ` opens the full searchable unit picker grouped
  by category, and typing while it is open continues filtering. Conversion
  target pickers filter to dimension-compatible units when the left-hand
  dimension is reliably inferred (`5 m to ` shows length units including `ft`,
  `in`, and `km`; `100 km/h to ` shows speed; temperature shows temperature
  units). When the dimension is unknown, all units are shown grouped by
  category and searchable, and filtering never guesses a wrong category.
  Successful quantity result cards with a known dimension and compatible
  units also offer a **Convert to…** next step (for example `5 m`, or the
  inner `5 m` of an existing `5 m to ft` conversion) that opens the
  app-level result-card compatible-unit picker described below; quantities
  with unknown dimensions or no compatible units show no conversion action.
- **Result-card Next steps**: successful `Outcome::Value` result cards show
  the same action rows in Rail history cards and the Desk result card, after
  the copy actions and **Show steps** button: a wrapped **Next steps** row
  whose buttons are derived from the input AST only (no extra worker or
  network calls, and every derived expression must compile through the
  friendly parser; buttons show their derived input in the hover tooltip).
  - **Scalar, unit-free expressions** with exactly one free variable (ignoring
    the imaginary unit) offer **Plot**, **Differentiate**, **Integrate**, and
    **Solve = 0** in that order, skipping actions whose derived input does not
    compile. For example `x^2 - 1` offers **Plot** (`plot(x^2 - 1, x=-5..5)`),
    **Differentiate** (`d/dx (x^2 - 1)`), **Integrate**
    (`int (x^2 - 1) dx`), and **Solve = 0** (`x^2 - 1 == 0`); `t^2` derives
    its range and differential with `t`, and single-character Greek variables
    such as `θ` work too. **Differentiate** and **Integrate** appear only
    when the variable is a single-character differential variable (one ASCII
    letter or Greek letter); multi-character names such as `theta` keep
    **Plot** and **Solve = 0** only. Expressions with zero or multiple free
    variables, matrix/vector/equation/control forms, unit-bearing expressions,
    physical constants, and operator forms such as `solve(...)`, `steps(...)`,
    `plot(...)`, ODE/PDE shorthand, and transforms offer no scalar actions.
  - **Quantities** with a known dimension offer **Convert to…** when at least
    one compatible unit exists. Clicking it opens an app-level picker anchored
    at the button (clicking again toggles it closed) with a search field and
    rows reusing the offline unit picker metadata, grouped by category and
    filtered to dimension-compatible units only, with signature, description,
    and example hover metadata and selected-row details. The search field
    takes focus when the picker opens and exposes a persistent accessible name
    and description, so typing filters, `Up`/`Down` move the highlighted row
    and scroll it into view, and `Enter` accepts without a pointer click;
    selected-row metadata renders outside the scrolling list so it stays
    visible in long lists and narrow windows. Choosing a row submits
    `source to unit` (for example `5 m to ft` from `5 m`) as a new pending,
    selected history entry through the normal bridge path; editor input,
    diagnostics, and assist popups stay untouched, and editor focus returns on
    close. Escape dismisses the picker without clearing editor input or
    disturbing the editor assist popup; an outside click, new submission,
    selection change, or entry invalidation (entry removed, outcome no longer a
    value, raw/plot kind, action mismatch, or no compatible rows) also closes
    it. The picker is clamped inside narrow windows and works in Rail and Desk
    layouts and active light/dark/editor color schemes.
  - **Matrices** with a known unit-free shape offer matrix actions after
    deriving `command(source)` from the input expression (or the right-hand
    side of an assignment): square matrices offer `det`, `inverse`,
    `eigenvalues`, and `transpose`, while non-square matrices offer
    `transpose` only (for example `[1,2;3,4]` derives `det([1,2;3,4])`,
    `inverse([1,2;3,4])`, `eigenvalues([1,2;3,4])`, and
    `transpose([1,2;3,4])`; `[1;2;3]` derives `transpose([1;2;3])`). Matrices
    with unknown, mismatched, or unit-bearing entries show no matrix actions.
  - **Hidden and failure states**: the **Next steps** row is hidden entirely
    for pending, cancelled, error, plot, and raw `sage:` outcomes and kinds,
    parse failures, constant declarations, and when no valid derived action
    exists or compiles; quantities with unknown dimensions or no compatible
    units hide their conversion action. Clicking a derived next-step action (like **Show
    steps** and **Convert to…** selection) submits a new pending, selected
    history entry through the normal bridge path without replacing or clearing
    the current editor input, diagnostics, assist popup, or focus. Worker
    errors from a derived action (for example a singular `inverse(...)`) are
    shown in that new history entry while the worker survives for the next
    calculation. Existing copy actions and **Show steps** remain unchanged.
- **Inline and error-card quick fixes**: deterministic quick-fix buttons
  appear inline in the input card with the active input diagnostic and hint,
  and on error result cards next to the backend copy action (**Copy Sage** on
  SageMath entries, **Copy SymPy** on SymPy entries, **Copy Maxima** on Maxima
  entries, **Copy Qalculate** on Qalculate! entries, **Copy PARI/GP** on
  PARI/GP entries, **Copy Octave** on GNU Octave entries, **Copy Julia** on Julia entries). Each button is a native,
  keyboard-accessible control with a hover tooltip that states the exact
  rewrite and that the input is only rewritten and will not be evaluated until
  you press Enter or submit. Clicking one rewrites the editor at the exact
  token or span (UTF-8 safe), places the cursor after the replacement, clears
  stale popup/history-cursor state, refreshes the live preview and
  diagnostics, and focuses the editor. It never evaluates or submits, and does
  not change history or change selection.
  Suggestions are deterministic, deduplicated, capped at three per rule, and
  derived only from local parsing, diagnostics, and the existing
  unit/Help/constants catalogs; no extra worker calls, network access,
  or new dependencies are used, and every candidate rewrite must compile
  through the friendly parser before it is offered. Rules:
  - **Unit and name typos**: in unit positions such as `unit(fot)` or
    `5 m to fot`, `fot` offers `Replace fot with ft` (rewriting `unit(fot)`
    to `unit(ft)` and `5 m to fot` to `5 m to ft`), while `unit(kgg)` offers
    `Replace kgg with kg` (rewriting to `unit(kg)`); an unknown simple physical constant such as
    `#spe` offers `Replace with #c` (rewriting to `#c`) from the active loaded
    constants catalog (SciPy runtime on SageMath/SymPy or the built-in
    Qalculate! catalog on Qalculate!; PARI/GP, GNU Octave, and Julia have no loaded
    catalog and skip constant fixes); an unknown command/function such as `simplfy(x)` offers
    `Replace simplfy with simplify` (rewriting to `simplify(x)`) using only the
    Help command/function registry. Candidates must pass the similarity
    threshold and compile; short queries, unrelated catalogs, and
    missing-catalog constant fixes are skipped.
  - **Delimiter repair**: unclosed opening delimiters append their closer
    (`(2 + 3` offers `Add )` and rewrites to `(2 + 3)`, `[1, 2` offers
    `Add ]` and rewrites to `[1, 2]`), and an unambiguous unmatched extra
    closer is removed (`2)` offers `Remove )` and rewrites to `2`, `[1, 2]]`
    offers `Remove ]` and rewrites to `[1, 2]`). Mismatched delimiters such
    as `(2]` are never rewritten into invalid input.
  - **Equation operator**: a top-level single `=` that is not an assignment
    offers `Use == to solve` (for example `x^2 = 4` rewrites to
    `x^2 == 4`); valid leading assignments (`x = 4`, `phi = const`),
    explicit `solve(...)` calls, and nested equals are never offered this fix.
  - **Conversion dimension mismatch**: on an error result card for an
    incompatible conversion such as `5 m to s`, quick fixes offer
    dimension-compatible target units only (`Replace s with m` rewrites to
    `5 m to m`, `Replace s with km` rewrites to `5 m to km`, and
    `Replace s with cm` rewrites to `5 m to cm`) and rewrite only the target
    span; unknown source dimensions and compatible conversions show no fix.
  - **Auto-solve unknown count**: on an error result card for a top-level `==`
    equation with two or more free unknowns (after filtering session names
    and constants), such as `x + y == 3`, each unknown gets a button:
    `Solve for x` rewrites the whole trimmed input to `solve(x + y == 3, x)`
    and `Solve for y` rewrites it to `solve(x + y == 3, y)`. Zero-unknown and
    single-unknown auto-solve equations, explicit `solve(...)`, and
    assignments show no solve quick fix.
  - **Unknown physical constant**: a runtime unknown `#slug` error such as
    `#sped_of_light` offers `Replace with #c` (rewriting to `#c`) from the
    active loaded constants catalog only (SciPy runtime on SageMath/SymPy or
    the built-in Qalculate! catalog on Qalculate!; unavailable on PARI/GP and
    GNU Octave),
    rewriting the exact `#token` span. If the active constants catalog is unavailable, the input is
    raw `sage:`, or no candidate passes the threshold, no fix is shown.
  Valid assignments (`x = 4`, `phi = const`), explicit `solve(...)` calls, and
  raw `sage:` input never show quick fixes (raw `sage:` suppresses all quick
  fixes). Quick-fix rows render with native egui controls, wrap in narrow
  windows, have accessible labels and hover tooltips, and work in Rail and
  Desk layouts and active light/dark/editor color schemes. Hovering a button
  does not steal focus from the editor; clicking it focuses the editor, and
  keyboard/mouse handling for popups and **Next steps** is unchanged.
- **Step-by-step integration**: `steps(...)` and **Show steps** require the
  SageMath backend (advanced Sage-only helpers); on SymPy, Maxima,
  Qalculate!, PARI/GP, GNU Octave, and Julia they are rejected or hidden. On SageMath, `steps(...)` wraps exactly one integral argument in any
  of the three `int` forms: `steps(int x^2 dx)`,
  `steps(int x^2 dx, x=0..1)`, and `steps(int 0..1 x^2 dx)` (for example
  `steps(int x*exp(x) dx)` for integration by parts). The worker runs SymPy's
  `manualintegrate` rule tree and lists each step with its rule label (constant
  rule, Power rule, reciprocal rule, trig/exp/arctan/erf rules, substitution
  `u = ...`, rewrite as ..., and integration by parts/cyclic parts), its
  sub-integrand, and the intermediate `rule.eval()` antiderivative. Alternative
  rules pick the first viable branch; unsupported integrands give a friendly
  error suggesting `try int(...) or simplify` and divergent or unevaluable
  definite bounds also give a friendly error. Indefinite results end in `+ C`;
  definite results evaluate the antiderivative at the bounds (including
  numeric and symbolic bounds) and include the evaluation step. Unit-bearing
  expressions and non-scalar integrands are rejected with friendly errors and
  the worker survives errors. Results render as multi-line plain text and as
  LaTeX in a `\begin{aligned}...\end{aligned}` aligned environment with escaped
  step descriptions and typeset equations. Completed successful top-level
  integral results also show a **Show steps** button in the shared result
  action row (Rail history cards and Desk result card): clicking it submits
  the wrapped `steps(...)` walkthrough as a new pending history entry without
  clearing or replacing the current editor input, hides it for non-integral
  results, entries already using `steps(...)`, and pending/cancelled/plot/raw
  entries, and shows worker errors in that new entry while the worker survives.
  **Show steps** stays separate from and unchanged by the wrapped **Next
  steps** row described above; both share the same derived-entry submission
  behavior that preserves editor input, diagnostics, assist popup, and focus.
  Copy Sage lowers `steps(...)` to
  `__localcas_integration_steps__(integrand, 'var', lower_or_None, upper_or_None)`
  where indefinite bounds and one-sided values are `None` (lower_or_None /
  upper_or_None). Wrong-arity, non-integral, or nested `steps(...)` calls give
  positioned parser diagnostics, while ordinary `int ...` integration behavior
  is unchanged.
- **Taylor series**: syntax is `taylor(expr)`, `taylor(expr, x=a)`, or
  `taylor(expr, x=a, n)`. Defaults are `a=0` (Maclaurin) and `n=3`; terms
  through degree `n` are returned as a truncated polynomial (no `O(...)`
  remainder), and `n` must be a non-negative integer. With one argument, the
  expansion variable is inferred only when `expr` has exactly one free symbol;
  otherwise pass it explicitly, e.g. `taylor(x*y, x=0)`. Declared symbolic
  constants stay symbolic, e.g. after `phi = const`,
  `taylor(sin(phi*x), x=0, 3)` keeps `phi`. Examples: `taylor(sin(x))` →
  `x - x^3/6`, `taylor(ln(x), x=1)`, `taylor(exp(x), x=0, 5)`.
- **Numerical methods**: `nint(expr, x=a..b)` computes a numerical definite
  integral through Sage's `numerical_integral` and returns only the numeric
  value (the error estimate is discarded): `nint(sin(x), x=0..pi)` → `2.0`,
  `nint(exp(-x^2), x=-inf..inf)` → `1.7724538509055139`. The prefix shorthand
  `nint <integrand> <a>..<b>` works too, e.g. `nint x^2 0..4` or
  `nint sin(x) 0..pi`: bounds are bound atoms (numbers, constants/variables,
  signed atoms such as `-inf`, or parenthesized expressions), and the
  integration variable is inferred when the integrand has exactly one free
  variable. With no or several free variables (including a symbolic constant
  in a multi-symbol integrand) it reports a positioned diagnostic directing to
  the explicit call form `nint(expr, x=a..b)`. The range is required (there
  are no default bounds), and in the explicit form bounds are ordinary
  expressions that may use `inf`/`-inf` while the variable is a validated
  binding name.
  `find_root(expr-or-equation, x=a..b)` finds a bracketed root through Sage's
  `find_root`; both `find_root(x^2 - 4, x=0..3)` and
  `find_root(x^2 = 4, x=0..3)` return `2.0`. The bracket needs a sign change;
  otherwise a friendly error is shown. `nsolve(equation, x=guess)` requires an
  equation with `=` or `==` and a numeric starting guess, and uses SymPy's `nsolve`
  because Sage 10.10 has no global `nsolve`:
  `nsolve(cos(x) = x, x=0.7)` → `0.739085133215161`; non-convergence or an
  invalid guess gives a friendly error suggesting another guess. Results are
  floating-point approximations shown at full precision; optional
  precision/digits is not supported in this first cut (use `approx` on a
  symbolic integral for decimal control). Reserved names, including `i`/`I`,
  are rejected as range/guess variable bindings. The declared variable must
  match the expression's free variable(s): a mismatch (for example
  `nint(x, t=0..2)` or `find_root(x^2 - 4, t=0..3)`) gives a friendly error
  naming the declared variable and found free variables. `nint` accepts
  constant integrands with no free variable such as `nint(1, x=0..1)`, while
  `find_root` and `nsolve` require the declared variable to appear
  (`nsolve(x^2 = 4, y=2)` is rejected before SymPy runs). Declared symbolic
  constants such as `phi = const` are treated as constants during variable
  validation (so `phi` is not reported as a mismatch), but numeric methods
  still need them to resolve to numbers; an unresolved symbolic constant
  gives a friendly error, and reassigning it to a number (`phi = 2`) makes it
  usable.
- **Differential equations**: ODEs require the SageMath backend; the separate
  SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject `y' == ...` and `ode(...)` with
  an unsupported diagnostic. `'` is a postfix derivative on the dependent
  name: `y'` is the first derivative with respect to the default independent
  variable `x`, `y''` is second order, and `y'(t)`/`y''(t)` name an explicit
  independent variable `t`. Prime is distinct from factorial `!`
  (postfix factorial is supported; see Combinatorics and factorials). A
  top-level differential equation with
  `==` auto-solves: `y' == k*y` → `y(x) = C1*e^(k*x)`,
  `y' == k*y, y(0) == y0` → `y(x) = y0*e^(k*x)` (literal
  `y(0) == 1` gives `e^(k*x)`), `y'(t) == -lambda*y(t)` solves with respect
  to `t`, and `y'' + omega^2 y == 0` returns the harmonic family (displayed
  in exponential form with `C1`/`C2`). Optional comma-separated initial
  conditions use `==`, e.g. `y'' + omega^2 y == 0, y(0) == 1, y'(0) == 0` →
  `y(x) = cos(omega*x)`; initial conditions must be `y(point) == value` or
  `y'(point) == value` and, when given, their count and derivative orders
  must match the ODE order (one for first order, `y` and `y'` for second
  order). The explicit form `ode(equation, y, x)` accepts `=` or `==` for
  the equation and initial conditions (do not mix operators) and supports
  optional initial conditions: `ode(y' = k*y, y, x, y(0) = 1)`. Supported
  scope is first-order linear ODEs and linear constant-coefficient
  second-order ODEs (homogeneous or with simple forcing); nonlinear terms,
  variable-coefficient second-order equations, higher-order equations,
  systems, malformed primes/initial conditions, conflicting independent
  variables, reserved names, and `i`/`I` bindings give positioned parser
  diagnostics or friendly worker errors. Algebraic equations with `==` and
  no derivative are handled by the top-level equation auto-solve shorthand for
  a single unknown (use `solve(equation, variable)` or
  `solve([equations], [variables])` for explicit control). Non-dependent symbols such as `k`,
  `omega`, and `lambda`, and declared symbolic constants such as
  `phi = const`, remain symbolic parameters. ODEs are solved with SymPy's
  `dsolve` because Sage 10.10's `desolve` is brittle for unconstrained
  second-order parameters; the equivalent Sage form for reference is
  `desolve(diff(y(x), x) == k*y(x), y(x))`.
- **Partial differential equations**: PDEs require the SageMath backend; the
  separate SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject PDE suffix shorthand
  with an unsupported diagnostic. Textbook suffix shorthand works inside
  top-level `==` PDE equations: `u_t` is ∂u/∂t, `u_x` is ∂u/∂x, repeated or
  mixed suffix letters mean higher or mixed partial derivatives (`u_tt`,
  `u_xx`, `u_xy`), and bare `u` in the same equation refers to the dependent
  function. The base name is the dependent field and independent variables are
  inferred from the suffixes present in canonical order `x, y, z, t` filtered
  to those present, e.g. `u_t + c*u_x == 0` uses `u(x, t)` and
  `u_x + u_y == 0` uses `u(x, y)`; `u_t == 0` also uses `u(x, t)` so its
  general solution is `F(x)`. Suffix interpretation is contextual: it applies
  only to top-level `==` equations containing at least one `base_<suffix>`
  identifier whose suffix uses only the letters `x`, `y`, `z`, `t`; ordinary
  identifiers such as `v_0`, `T_1`, and `x_max`, non-PDE expressions,
  assignments (`u_t = 5`), `solve(...)`, ODE prime shorthand (`y' == ...`),
  and raw `sage:` keep their existing meaning. Reserved names and `i`/`I`
  bases are rejected with positioned diagnostics; malformed or inconsistent
  suffixes, multiple dependent fields, and initial/boundary conditions (not
  supported in this first cut) also give positioned diagnostics. Symbolic
  parameters and declared symbolic constants (`c = const`, `alpha = const`)
  stay symbolic. **Only first-order PDEs are currently supported** through
  SymPy 1.14 `pdsolve` (in two independent variables): `u_t + c*u_x == 0` →
  `u(x, t) = F(x - c*t)`, `u_t == a*u_x` → `u(x, t) = F(x + a*t)` (equivalent
  to `F(a*t + x)`), `u_x + u_y == 0` → `u(x, y) = F(x - y)`, and
  `u_t == 0` → `u(x, t) = F(x)`. Higher-order PDEs such as heat
  `u_t == alpha*u_xx`, wave `u_tt == c^2*u_xx`, and Laplace
  `u_xx + u_yy == 0`, plus nonlinear or otherwise unsupported/failed
  `pdsolve` cases, parse and preview normally but fail at solve time with a
  friendly error stating that only first-order PDEs are currently supported;
  raw `sage:` remains the escape hatch. See SymPy's PDE documentation:
  https://docs.sympy.org/latest/modules/solvers/pde.html.
- **Laplace and Fourier transforms**: transforms require the SageMath backend;
  the separate SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject them with an
  unsupported diagnostic. Four
  three-argument commands are
  available: `laplace(expr, t, s)`, `inverse_laplace(expr, s, t)`,
  `fourier(expr, x, k)`, and `inverse_fourier(expr, k, x)`. The first argument
  must be a scalar expression (equations, vectors, matrices, and lists are
  rejected at parse time; runtime non-scalars give a friendly worker error).
  The next two arguments are plain variable-name bindings, must be distinct,
  and cannot be reserved names or `i`/`I`; malformed, missing, or extra
  arguments get positioned diagnostics. The source variable may be absent from
  a constant input such as `laplace(1, t, s)`, but the target variable must be
  fresh: it cannot appear free in the input expression or be a declared
  symbolic constant, and declared symbolic constants also cannot be source or
  target variables. Other free symbols and declared symbolic constants such as
  `phi = const` stay symbolic parameters.
  Laplace uses the standard one-sided transform `∫_0^∞ f(t)e^{-st}dt`:
  `laplace(1, t, s)` → `1/s`, `laplace(exp(-a*t), t, s)` → `1/(a + s)`,
  `laplace(t^2, t, s)` → `2/s^3`, and `laplace(sin(omega*t), t, s)` →
  `omega/(omega^2 + s^2)`. Inverse Laplace uses the causal convention on the
  domain `t >= 0`: a pure `Heaviside(t)` factor from SymPy's result is
  stripped, so `inverse_laplace(1/(s + a), s, t)` → `exp(-a*t)`,
  `inverse_laplace(1/s, s, t)` → `1`, and
  `inverse_laplace(s/(s^2 + omega^2), s, t)` → `cos(omega*t)`.
  Fourier uses the physics non-unitary angular-frequency convention
  `F(k) = ∫ f(x)e^{-ikx}dx` with inverse
  `f(x) = (1/(2π))∫F(k)e^{ikx}dk`: `fourier(exp(-x^2), x, k)` →
  `sqrt(pi)*exp(-k^2/4)` and
  `inverse_fourier(sqrt(pi)*exp(-k^2/4), k, x)` → `exp(-x^2)`. Localcas
  evaluates all four transforms with SymPy 1.14 (Sage 10.10 has only a partial
  `laplace`/`inverse_laplace` and no symbolic `fourier`) and formats results
  through the normal Sage/LaTeX result pipeline; equivalent SymPy calls are
  `laplace_transform(expr, t, s, noconds=True)`,
  `inverse_laplace_transform(F, s, t)`,
  `fourier_transform(f, x, k/(2*pi))`, and
  `inverse_fourier_transform(F, k, x/(2*pi))/(2*pi)`. Unsupported or
  unevaluated transform forms (for example `laplace(exp(t^2), t, s)` or
  `fourier(exp(x^3), x, k)`) return a friendly error naming the command and
  unsupported form rather than a raw traceback, and the worker survives; raw
  `sage:` remains the escape hatch. This first cut covers basic
  SymPy-evaluable scalar forms; general piecewise, distributional, or
  assumption-dependent forms may be unsupported.
- **Combinatorics and factorials**: `binom(n, k)` and `choose(n, k)` are
  aliases for Sage `binomial(n, k)`, and `(n; k)` is the parenthesized
  binomial shortcut requiring exactly two comma-free expressions separated by
  one `;` (whitespace-insensitive, nested expressions allowed, e.g.
  `(n + 1; 2)` and `(5; 2 + 1)`); ordinary `(expr)` is unchanged. The
  generalized and negative binomial coefficients stay exact: `binom(-3, 2)` → `6`,
  `binom(5, -1)` → `0`, and `binom(-1/2, k)` remains an exact rational
  symbolic coefficient without float contamination. `factorial(n)` and
  postfix `n!` compute factorials (`5!` → `120`, `0!` → `1`); postfix `!`
  binds tighter than `^` (precedence: `-n!` is `-(n!)`, `2n!` is `2*(n!)`,
  `n!^2` is `(n!)^2`, and `(n!)!` is allowed). Prefix or lone `!` and double
  factorial `n!!` are rejected with positioned diagnostics; double factorial is
  out of scope for this cut (use `(n!)!` or `factorial(n)*factorial(n-1)`).
  `multinomial(k1, k2, ...)` takes comma-separated numeric parts (at least
  two) and matches Sage `multinomial`; symbolic or invalid parts give a
  friendly worker error suggesting numeric parts or `binom(n, k)` for two
  symbolic parts. `perm(n, k)` and `arrangements(n, k)` alias
  `falling_factorial(n, k)` (`perm(5, 2)` → `20`); `falling_factorial`,
  `rising_factorial`, and `gamma` are also available, e.g. `gamma(5)` → `24`
  and `gamma(1/2)` → `sqrt(pi)`. `gamma(x)` calls Sage's gamma function
  internally, while Greek `γ` normalizes to `gamma` and remains an ordinary
  variable (`γ = 2`, `gamma*x`) that does not collide with the helper.
  Combinatorics helpers reject vectors, matrices, lists, and equations with
  positioned parser diagnostics; runtime non-scalars give friendly worker
  errors. Double factorial and Stirling numbers are out of scope. Combinatorics,
  factorials, and `gamma` also work on PARI/GP (lowered to GP `binomial`,
  postfix `!`, and factorial-product formulas; GP `gamma` is numeric);
  probability distributions remain unsupported there, and GNU Octave rejects
  combinatorics and factorials as an unsupported capability.
- **Probability distributions**: distribution helpers require the SageMath
  backend; the SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject them with an
  unsupported diagnostic.
  Direct scalar PDF/PMF helpers with companion
  `<family>_cdf`, `<family>_mean`, `<family>_variance`, and `<family>_stddev`
  functions (no distribution objects; help category Statistics). Families are
  `normal` (also the `gaussian` PDF alias), `binomial`, `poisson`,
  `exponential`, `uniform`, and `geometric`; `gaussian(mu, sigma, x)` has no
  `gaussian_*` companions, so use `normal_*` for its CDF/statistics. Examples:
  `normal(0, 1, x)`, `gaussian(0, sigma, 0)` → exact
  `1/(sqrt(2*pi)*sigma)` (canonical Sage display `1/2*sqrt(2)/(sqrt(pi)*sigma)`),
  `binomial(10, 1/2, 5)` → `63/256`, `poisson(2, 3)` → `4/3*e^(-2)`,
  `normal_cdf(0, 1, 0)` → `1/2`, `binomial_cdf(10, 1/2, 5)` → `319/512`,
  `exponential(2, x)`, `uniform(0, 2, 1)`, `geometric(1/2, 3)`, and
  `normal_mean(0, sigma)`. `binomial(n, p, k)` is the 3-argument PMF, while
  `binom(n, k)` and `choose(n, k)` remain 2-argument binomial coefficients
  (wrong-arity `binomial` points to them). Closed forms are algebraic on their
  documented support conventions without Piecewise truncation: exponential
  support `x >= 0`, uniform support `a <= x <= b`, geometric support `k >= 1`,
  and binomial/Poisson support `k >= 0`. Discrete CDFs use an exact finite sum
  for concrete nonnegative integer `k` and a symbolic Sage sum for symbolic
  `k`; concrete negative or non-integer `k` gives a friendly error. Parameters
  may be symbolic, including `lambda`/Greek `λ` (lowered as the Sage symbol
  `lambda`), exact rationals stay exact, and `approx`/`N` and plots work on
  returned expressions. All arguments are scalar (vectors, matrices, lists,
  and equations are rejected with positioned parser diagnostics or friendly
  worker errors, and the worker survives); sampling/`rvs` is deferred in v1.
- **Statistics and statistical mechanics**: list statistics and
  statistical-mechanics helpers require the SageMath backend; the SymPy,
  Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject `mean`/`variance`/`stddev` as statistics and
  `boltzmann`, `fermi_dirac`, `bose_einstein`, `maxwell_boltzmann`, and
  `partition` as advanced Sage-only helpers. List statistics `mean(v)`,
  `variance(v)`, and `stddev(v)` take one vector/list of scalar values and use
  the population convention `1/n` (population variance divides by `n`), e.g.
  `mean([1, 2, 3, 4])` → `5/2`, `variance([1, 2, 3, 4])` → `5/4`,
  `stddev([1, 2, 3, 4])` → `sqrt(5)/2` (canonical display
  `1/2*sqrt(5)`). Values may be exact rationals or symbolic expressions;
  symbolic constants stay symbolic, and runtime non-vectors, empty lists,
  matrices, strings, and non-scalar entries give friendly worker errors while
  the worker survives. Statistical-mechanics helpers use the `k_B = 1`
  energy scale convention: `T` denotes `k_B * T_physical` (no `k_B` constant is
  added). `boltzmann(E, T)` = `exp(-E/T)`;
  `fermi_dirac(E, mu, T)` = `1/(exp((E-mu)/T)+1)`;
  `bose_einstein(E, mu, T)` = `1/(exp((E-mu)/T)-1)` with support `E > mu`;
  `maxwell_boltzmann(m, T, v)` =
  `sqrt(2/pi)*(m/T)^(3/2)*v^2*exp(-m*v^2/(2*T))` with `m > 0` and `T > 0`;
  and `partition(levels, T)` accepts `levels` as a bracket matrix literal of
  `[energy, degeneracy]` rows (at least one row, exactly two columns) and
  returns `Z(T) = sum_i g_i*exp(-E_i/T)`, e.g.
  `partition([[0, 1], [1, 3]], T)` → `1 + 3*exp(-1/T)`. All arguments are
  scalar except the partition levels matrix; malformed partition shapes are
  rejected with positioned parser diagnostics, and runtime non-scalars plus
  concrete `T <= 0` (or mass `m <= 0` for Maxwell-Boltzmann) give friendly
  worker errors while symbolic `T`/`m` stay symbolic and the worker survives.
  Symbolic constants such as `phi = const` compose, and `approx`/`N` and
  plots work on returned expressions (for example
  `plot(maxwell_boltzmann(1, 1, v), v=0..3)`). There are no distribution
  objects and no `mean_energy` or `expectation` helper; the canonical average
  energy relation is `U = T^2 * d/dT ln Z` using existing differentiation, e.g.
  `T^2*d/dT ln(partition([[0, 1], [1, 3]], T))`. `maxwell_speed`,
  `mean_energy`, and `expectation` are deferred in v1.
- **Bounds and limit targets** (leading integral bounds and limit targets)
  must be a bound atom: a number, identifier/constant, signed atom, or a
  parenthesized expression (e.g. `int 0..(2*pi) x dx`, `lim x->(pi/2) sin(x)`).
  The comma form `int f dx, x=a..b` accepts any expressions as bounds.
- **Equations**: a leading `name = expression` is a session assignment
  (`a = 5` remains an assignment), and `name = const` declares a symbolic
  constant. A top-level equation written with `==` (no assignment `=`, no
  ODE/PDE shorthand) auto-solves for its single unknown through the existing
  single-argument solve machinery: `x^2 == -1` returns the complex roots
  `x = -i, i` (typeset as the existing solve result), `x^2 - 5x + 6 == 0`
  returns the quadratic roots `x = 2, 3` (existing solve result order/typeset),
  and after `a = const` the equation `x^2 == a` solves symbolically for `x`.
  Unknown inference excludes assigned values, unit variables, and declared
  symbolic constants; zero or multiple free unknowns give a friendly error
  naming the variable(s) and suggesting `solve(equation, x)` or
  `solve([equations], [variables])`. `CompiledCalculation.input` keeps the
  source text, the live preview uses the normal solve-call LaTeX,
  `__localcas_solve_auto__(lhs==rhs)` is the Copy Sage lowering, and results,
  replay, worker survival, and errors behave like existing `solve(...)`.
  Inside `solve(...)`, `ode(...)`, `find_root(...)`, and `nsolve(...)`,
  equations accept `=` or `==` (for example `solve(x^2 == 4)`,
  `solve([x + y == 3, x - y == 1], [x, y])`, `find_root(x^2 == 4, x=0..3)`,
  and `nsolve(cos(x) == x, x=0.7)`), while `=` and `==` remain distinct
  tokens with positioned diagnostics for malformed, mixed, or extra equation
  operators. Top-level ODE shorthand still uses `==` with prime notation
  (for example `y' == k*y`), and PDE suffix shorthand keeps priority.
  `solve(equation)` infers the variable only when exactly one free symbol
  remains (assigned names count as values, so after `a = 5` the equation
  `a*x^2 = 4` has one free symbol `x`); with several free symbols it returns a
  friendly error asking you to pass the variable, e.g.
  `solve(x + y = 1, x)`. PARI/GP rejects `solve(...)`, `nsolve(...)`, equation
  lists, and top-level `==` auto-solve before worker dispatch with a PARI/GP
  diagnostic naming SageMath in Settings; GP lowering metadata still uses `==`
  for the GP equality operator, while `=` remains the assignment operator.
  GNU Octave likewise rejects `solve(...)`, `nsolve(...)`, equation lists, and
  top-level `==` auto-solve under solving equations with a GNU Octave
  diagnostic naming SageMath in Settings. Julia likewise rejects `solve(...)`,
  `nsolve(...)`, equation lists, and top-level `==` auto-solve under solving
  equations with a Julia diagnostic naming SageMath in Settings.
- **Vectors and vector calculus**: `[a, b, c]` creates a Sage vector;
  components may be any scalar friendly expressions (including symbolic
  constants, e.g. `[phi, 0, 1]`; nested vectors are rejected, and vector
  powers are unsupported — use `norm(u)`, `dot(u, u)`, or components).
  Vector `+`/`-` is elementwise, `*` between two vectors
  is the dot product (`[1,2,3]*[1,2,3]` → `14`, `[1,2,3]*[x,y,z]` →
  `x + 2y + 3z`), and scalar scaling works on either side (`2*[1,2,3]`,
  `[1,2,3]*2`, `x*[1,2,3]`, `[1,2,3]*x`). Explicit `dot(u, v)`,
  `cross(u, v)`, and `norm(u)` are also available. The cross-product shortcut
  is `u x v` (or `u×v`) only between vector literals, with or without spaces
  (`[1,2,3] x [1,2,3]`, `[1,2,3]x[1,2,3]`, `[x,y,z] x [1,2,3]`); `x` stays
  an ordinary variable everywhere else, so use `cross(u, v)` for vector
  variables and `*` for scalar multiplication. Numeric cross misuse such as
  `[1,2,3] x 2` or `2 x [1,2,3]` is rejected with a friendly diagnostic, while
  `[1,2,3] x y` remains implicit multiplication by `x` and `y`. `grad(f, [x, y, z])`,
  `div(F, [x, y, z])`, `curl(F, [x, y, z])`, and `laplacian(f, [x, y, z])`
  compute vector calculus (`div(...)` is a function; `/` remains division).
  The coordinate list may be omitted only when the expression (or vector
  field) has exactly one free symbol, e.g. `grad(x^2)`. Declared symbolic
  constants (`name = const`) count as free symbols, so after `phi = const`
  write `grad(phi*x^2, [x])`; `div`/`curl` also require the coordinate list
  length to match the vector field dimension (e.g. a 3-component field needs
  explicit `[x, y, z]`). Otherwise pass coordinates explicitly such as
  `[x, y, z]`. Symbolic constants stay symbolic through vector calculus, e.g.
  `grad(phi*x^2, [x])`. SymPy also supports vectors, while Maxima, Qalculate!,
  and PARI/GP reject vectors and vector calculus before worker dispatch with
  their own diagnostics naming SageMath in Settings. GNU Octave supports
  vector literals lowered to column vectors with `dot`, `cross`, and `norm`
  (use `dot(u, v)` because Octave `u * v` differs in semantics), but vector
  calculus commands (`grad`, `div`, `curl`, `laplacian`) are not mapped and are
  rejected in lowering. Julia supports vector literals (`[1, 2, 3]` stays
  `[1, 2, 3]`) with `dot`, `cross`, and `norm`, while vector calculus commands
  (`grad`, `div`, `curl`, `laplacian`) are unmapped and rejected in lowering.
- **Matrices and linear systems**: matrices can be written with nested
  bracket rows or MATLAB-style semicolon-separated rows inside single
  brackets. `[[1, 2], [3, 4]]` and `[1, 2; 3, 4]` both create the same 2x2
  Sage matrix over the symbolic ring; `[1;2;3]` is a 3x1 column matrix (not
  a vector), and `[1,0,0;0,1,0;0,0,1]` is the 3x3 identity. In semicolon
  literals commas separate entries within a row and top-level semicolons
  separate rows; rows must be non-empty and equal length, entries must be
  scalar expressions, and leading/trailing/double semicolons, empty entries,
  ragged rows, and nested vectors/matrices get positioned diagnostics.
  `[1, 2, 3]` remains a vector literal, and semicolons inside parentheses
  remain the binomial shortcut `(n; k)`, so `(5; 2)` and `[1; 2]` coexist
  unambiguously. For nested-bracket literals rows are non-empty
  comma-separated bracket lists of equal length, and entries may be any
  scalar friendly expressions (ragged, empty, or nested row literals get
  positioned diagnostics; matrix-valued commands are rejected as entries).
  Matrix `+`/`-` is elementwise only between matrices with the same shape;
  matrix `+`/`-` scalar or vector produces a friendly error instead of
  shifting the diagonal, and scalar scaling works on either side (`2*M`,
  `M*2`, `x*M`, `M*x`). `*` is shape-aware via Sage: matrix × vector yields
  a vector (`[[1,2],[3,4]]*[x,y]` → `(x + 2y, 3x + 4y)`), matrix × matrix
  is matrix multiplication (`[1,0;0,1] * [x; y]` is the 2x1 column matrix
  with entries `x` and `y`), and vector × vector remains the dot product
  shortcut.
  Integer division and rational entries stay exact in matrices,
  determinants, inverses, and systems (e.g. `x + 1/2` stays `x + 1/2`, not
  `x + 0.5`); decimal literals stay approximate and `approx(...)` works as
  before.
  `det(M)`, `transpose(M)`, `inverse(M)`, `rank(M)`, `trace(M)`, `rref(M)`,
  `eigenvalues(M)`, `eigenvectors(M)`, and `charpoly(M)` are available;
  `det`, `inverse`, `trace`, `eigenvalues`, `eigenvectors`, and `charpoly`
  require square matrices, `inverse` also requires a nonsingular matrix, and
  `transpose`, `rank`, and `rref` accept rectangular matrices. Mismatched
  shapes and wrong operand types produce friendly errors from the worker.
  Semicolon literals compose with the same operations, e.g.
  Successful matrix result cards with a known unit-free shape show **Next
  steps** matrix actions derived from the input AST (or an assignment's
  right-hand side): `det`, `inverse`, `eigenvalues`, and `transpose` for
  square matrices, and `transpose` only for non-square matrices, with the
  derived expression displayed in each tooltip. Matrix actions are hidden for
  unknown shapes, mismatched products/operations, unit-bearing entries, and
  non-value outcomes; errors from a derived action (such as a singular
  `inverse`) appear in the new history entry while the worker survives.
  `det([1, 2; 3, 4])` → `-2`, `inverse([1, 2; 3, 4])`, and
  `eigenvalues([2, -1; -1, 2])` → `{1, 3}`;
  `eigenvalues([[2,-1],[-1,2]])` displays as `{1, 3}`;
  `det([[x, y], [1, phi]])` stays symbolic as `phi*x - y`; `inverse` and
  `rref` return matrices typeset as matrices. Solve linear systems with a list
  of equations and a list of variables: `solve([x + y = 3, x - y = 1], [x, y])`
  → `x = 2, y = 1`; symbolic parameters/constants stay symbolic when the
  variable list is passed explicitly (the omitted-variable-list form infers
  all free symbols in the equations, including declared constants, so pass
  `[x, y]` for parameterized systems). Single equations use
  `solve(equation, variable)` with one variable and reject vector variable
  lists (including assigned vectors/matrices). Inconsistent, underdetermined,
  or malformed systems return friendly errors; consistent redundant
  overdetermined equations are accepted. `div(...)` remains the divergence
  function, unrelated to determinants or division (`/` is division). PARI/GP
  supports matrix literals and `det`, `transpose`, `inverse`, `rank`, `trace`,
  `charpoly`, and `eigenvalues` (lowered to `matdet`, `mattranspose`, `^-1`,
  `matrank`, `trace`, `charpoly`, and `polroots(charpoly(...))`); `rref` and
  `eigenvectors` are rejected as not implemented, matrices are stored in GP
  and normalized before display, solve systems are rejected, and vectors above
  remain unsupported. GNU Octave supports matrix literals lowered to
  `[row; row]`, matrix multiplication, `det`, `transpose`, `inverse` (`inv`),
  `rank`, `trace`, `rref`, and `eigenvalues` (`eig`), with matrix **Next
  steps** available; `eigenvectors` and `charpoly` are unmapped and rejected
  in lowering, solve systems are rejected under solving equations, and all
  scalar next steps remain hidden. Julia supports space-separated matrix
  literals (`[1 2; 3 4]`, with single-column matrices preserved as 2-D via
  `[1; 2; 3;;]` and `[[1]]` as `[1;;]`), matrix multiplication, `det`, `transpose`,
  `inverse` (`inv`), `rank`, `trace` (`tr`), and `eigenvalues` (`eigvals`) with
  matrix **Next steps** available; `rref`, `eigenvectors`, and `charpoly` are
  unmapped and rejected in lowering, solve systems are rejected under solving
  equations, and all scalar next steps remain hidden.
- **Complex numbers and phasors**: both `i` and `I` denote the imaginary
  unit in friendly input, so `(1 + 2i) * (3 - i)` → `5i + 5`, `2i`, and
  `abs(3 + 4i)` → `5` work with normal implicit multiplication (`2i`, `i θ`,
  and `i(θ)`). `i`/`I` are reserved: they cannot be assignment targets
  (`i = 5`), symbolic constant names (`I = const`), or variable names in
  integrals (`int x di`), derivatives (`d/di`), limits (`lim i->0`),
  sums/products (`sum ..., i=1..2`), `taylor`, `plot`, `solve`, `nint`,
  `find_root`, `nsolve`, or ODE dependent/independent variables (`ode(...)`,
  `y'(i)`); the parser
  reports a positioned diagnostic explaining the imaginary unit and suggesting
  another variable name such as `j`, or raw `sage: var('i')` to create a
  literal symbolic variable named `i`. `j` remains an ordinary variable, and
  raw `sage:` input is unchanged. `exp(i*pi)` simplifies to `-1` while
  `exp(i*theta)` stays symbolic; declared constants such as `phi = const`
  stay symbolic in complex expressions. Helpers: `arg(z)`, `conjugate(z)`
  (alias `conj`), `real_part(z)` (alias `re`), and `imag_part(z)` (alias
  `im`) lower to Sage's `arg`, `conjugate`, `real_part`, and `imag_part`;
  these unary helpers reject vector/matrix operands with a friendly error from
  the worker. Phasor helpers `polar(r, theta)` → `r*exp(I*theta)` and
  `rect(r, theta)` → `r*cos(theta) + I*r*sin(theta)` require scalar operands:
  vector/matrix literals are rejected at parse time, and non-scalar runtime
  values (vectors, matrices, lists, or equations) produce a friendly error
  from the worker. Previews render `i` as `\mathrm{i}` (e.g. `2i` →
  `2\mathrm{i}`), and `abs` applies to complex values (it remains Sage's
  built-in `abs`, so non-scalar `abs` arguments give Sage's usual error).
  Helper arity is enforced at parse time (`polar`/`rect` take two arguments;
  unary helpers take one). PARI/GP supports complex numbers and numeric phasors
  (`i`/`I` lowers to GP `I`, `conjugate`/`conj` to `conj`, `real_part`/`re` to
  `real`, `imag_part`/`im` to `imag`, `arg` to `arg`, and `polar`/`rect` to
  `exp`/`cos`/`sin` formulas); symbolic `exp(i*theta)` and other symbolic
  transcendental calls are rejected because GP returns truncated series, and
  named Sage constants are rejected. GNU Octave also supports complex numbers
  and phasors: `i`/`I` lower to `1i`, `conjugate`/`conj` to `conj`,
  `real_part`/`re` to `real`, `imag_part`/`im` to `imag`, `arg` to `arg`,
  `polar(r, theta)` to `((r)*exp(1i*(theta)))`, and `rect(r, theta)` to
  `((r)*cos(theta)+1i*(r)*sin(theta))` with compound operands parenthesized.
- **Raw Sage**: raw backend code requires the SageMath backend; the SymPy,
  Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia backends reject `sage:` input
  with
  `unsupported by SymPy backend: raw backend code; select SageMath in Settings
  for raw backend code.` (or the corresponding Maxima, Qalculate!, PARI/GP,
  GNU Octave, or Julia diagnostic; GNU Octave reserves the `octave:` prefix
  and Julia reserves the `julia:` prefix while both still reject raw code).
  On SageMath, lines starting with `sage:`
  are sent to Sage with Sage's
  preparser applied and share the same session namespace. They have no
  friendly LaTeX preview; the result is typeset via Sage's `latex()` when
  possible, otherwise plain text/stdout is shown. Raw statements that produce
  no value (such as `print(...)` or `rawvar = 2`) show only their stdout, not a
  `None` result.
- **Not in friendly notation (use `sage:`)**: multiple statements, function
  definitions, general lists/matrices (other than vector and matrix literals),
  inequalities, nonlinear systems.
- **Cancellation**: each running calculation has a **Cancel** button. A
  cancelled running calculation is killed and the worker restarts, replaying
  previously recorded assignments and successful raw Sage state (variables,
  functions, etc.) in order in a strict namespace so dependencies fail loudly
  instead of becoming symbolic placeholders. If a replay entry still fails, it
  is reported and dropped, affected queued work gets an error outcome, and
  later calculations continue normally. Queued calculations run in order.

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

The detail pane also includes an inline **Formula workbench** for built-in
formula records that carry optional backward-compatible metadata:
`expression` (machine-readable friendly scalar expression),
`output_symbol` (explicit output variable), or `workbench_unavailable` (an
explicit reason numeric evaluation is not supported). Existing and custom
formulas without this metadata remain valid and show a clear unavailable note
instead of failing silently; recent built-ins are populated broadly with
evaluable expressions while relation-only, differential, vector, tensor,
multi-output, and non-catalog-unit entries are explicitly gated with a reason.
The workbench shows an output-first **Substituted expression** preview and result
strip, distinguishes output from inputs, renders one numeric field per input
variable with symbol/meaning and canonical unit chip, and opens a searchable
dimension-compatible unit picker that reuses the offline unit catalog for each
input and output conversion (including affine `degC`/`degF` conversions where
supported). **Calculate** (or Enter in a numeric field) validates finite values
and compatible units inline while preserving all entered rows and errors, then
evaluates once through the normal parser/lowering/worker path with a synthetic
request id; it never evaluates per keystroke, never creates or mutates history
or selection, and cancels stale responses/backend switches. Backends without
`units_conversions` show a clear capability message pointing to Settings and
disable unit-bearing workbench calculations rather than approximating.
**Insert into input** loads the substituted expression with units into the
editor without auto-running. Inputs, unit controls, buttons, and status/error
messages expose persistent accessible names, keyboard focus, non-color-only
`Error:`/`Result:`/`Pending:` text with AccessKit status announcements, and wrap
at `1280x800` and `720x440` light/dark/High Contrast browser sizes.

Detail actions:

- **Copy LaTeX** copies the formula source.
- **Copy Sage** copies `sage_equivalent` when present (disabled with a tooltip
  otherwise).
- **Copy Typst** converts the formula LaTeX with local `pandoc -f latex -t
  typst` off the UI thread using the same Settings override as result cards and
  copies the Typst math body; while converting the button shows **Converting…**,
  failures show an inline `Copy Typst failed: …` message with retry, and
  finished conversions are cached.
- **Insert into input** (labeled **Insert example** when the evaluable Formula
  workbench is present) loads the friendly example when present, otherwise
  `sage: <sage_equivalent>`, into the main input (focuses the input, closes the
  browser, and does not auto-run). If neither exists the button is disabled
  with an explanatory tooltip; the workbench has its own **Insert into input**
  action for substituted workbench expressions.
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
constants (`#name`) notes above and [CAS backends](#cas-backends)). Exact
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
the binary from canonical Markdown sources under [`docs/guide/`](docs/guide/):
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
  JSON array using the same formula schema (optional `expression`,
  `output_symbol`, and `workbench_unavailable` metadata are backward-compatible
  and omitted when absent). Written atomically (sibling temp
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

## Guide and reference

Localcas includes an offline **in-app Guide** compiled into the binary from
canonical Markdown sources in [`docs/guide/`](docs/guide/) — there is no
network access and no runtime documentation file lookup. Open the **Guide** tab
in the Examples, Formulas & Constants browser, or use the Help panel's
**Guide & reference** button inside **Details** in either the REPL + help rail
or Calculator desk layout. The Guide has case-insensitive Search across titles, topics, sections,
body text, and example inputs, a topic filter, and a section view. Fenced
`localcas` examples are clickable and load into the editor without
auto-running; press Enter to evaluate.

Every canonical topic covers canonical syntax, alternatives and assumptions,
Sage equivalents, pitfalls and diagnostics, and clickable examples:

- [Getting started](docs/guide/getting-started.md)
- [CAS backends](docs/guide/backends.md)
- [Syntax and operators](docs/guide/syntax-and-operators.md)
- [Constants and units](docs/guide/constants-and-units.md)
- [Calculus and steps](docs/guide/calculus-and-steps.md)
- [Algebra, solve, and systems](docs/guide/algebra-solve-systems.md)
- [Vectors and matrices](docs/guide/vectors-matrices.md)
- [Complex numbers](docs/guide/complex-numbers.md)
- [Combinatorics and distributions](docs/guide/combinatorics-and-distributions.md)
- [Statistical mechanics and formulas](docs/guide/statmechanics-and-formulas.md)
- [Plots and numerics](docs/guide/plots-and-numerics.md)
- [ODE, PDE, and transforms](docs/guide/ode-pde-transforms.md)
- [Raw Sage and diagnostics](docs/guide/raw-sage-and-diagnostics.md)
- [Browser, settings, and export](docs/guide/browser-settings-export.md)
- [CLI and stdio protocol](docs/guide/cli-and-stdio-protocol.md)

## Layouts, help, and shortcuts

Two layouts share the same session; switch them in **Settings** or with
`Ctrl+Shift+L`. Switching keeps the input buffer, preview, history, selection,
pending work, and help state.

- **REPL + help rail** (default): scrollback of calculations with the input
  card and live preview at the bottom, plus a contextual help rail on the
  right.
- **Calculator desk**: selectable history sidebar on the left, large live
  preview and input line in the center, template buttons
  (`∫`, `d/dx`, `lim`, `Σ`, `solve`, `simplify`, `factor`, `expand`, `approx`,
  `plot`), a result card with **Copy LaTeX** / **Copy Typst** / **Copy Sage**
  or **Copy SymPy** or **Copy Maxima** or **Copy Qalculate** or **Copy PARI/GP**
  **Copy Octave** / **Copy Julia** / **Copy text** buttons (Copy Typst appears when the result has LaTeX; the
  code copy label follows the entry's backend), **Show steps**
  and the wrapped **Next steps** row (with **Convert to…** compatible-unit
  picker) when applicable and supported by the active backend, and a
  help panel (docked when wide, a non-modal overlay drawer below 900 px when
  explicitly opened, with a focusable Close Help control). The same result-card action rows and backend
  provenance badges render in the REPL + help rail history cards. Successful
  plot result cards add **Open interactive plot** beside **Copy Sage** when
  structured data or a valid cache entry is available.

### Interactive plot window

Successful plot result cards on the SageMath backend carry
structured plot data and show **Open interactive plot** next to **Copy Sage**.
The action is enabled only for a completed friendly plot with structured data
or a valid cached file; pending, cancelled, error, raw `sage:` plot,
custom/legacy worker without `plot_data`, and missing/corrupt cache entries
(after restart or when not already loaded in memory) never open an empty
interactive window and keep the legacy PNG result card (disabled action shows
a tooltip reason). Opening or raising a window never
submits a bridge request or mutates history, selection, or editor input.

Each open plot has its own immediate viewport (`Context::show_viewport_immediate`)
with a unique stable viewport id per history entry and title `Plot — <input>`;
on desktop backends this is a native OS window, with an embedded egui window
fallback in headless contexts. Multiple plot windows keep independent state,
and reopening an already-open entry focuses/raises it. Closing a window leaves
history, selection, and editor untouched. Window styling follows the active
color scheme live for curve colors (scheme curve ramp with a deterministic
high-contrast fallback palette), background, grid, axes, labels, text, and
hover readout; the stored history PNG, its background, **Copy Sage**, and
history export remain unchanged.

Navigation and accessibility: primary-button drag and plain wheel/trackpad
scroll pan; Ctrl/Cmd+wheel or pinch zooms; secondary-button drag box-zooms;
double-click and **Reset view** restore data bounds and re-enable auto-fit;
**Auto-fit**, **Equal aspect**, and **Grid** toggle plotting behavior with
explicit `On`/`Off` text so state is not color-only. Axes label the plot
variable and `y`; hovering reads out coordinates and the nearest visible
series point. Controls wrap in narrow windows and are native focusable
controls with labels/tooltips; sliders step `0.1` with arrow keys, numeric
parameter fields are focusable text inputs with accessible names, and series
checkboxes toggle with Space and expose their checked state.

Parameter discovery and validation: free symbolic parameters come from the plot
expression and bounds as free variables minus the plot variable, reserved math
constants (`pi`, `e`, `i`/`I`, `inf`/`oo`/`infinity`), known functions/commands,
and current session variable names (session variables assigned before the
entry are excluded); raw `sage:` plots have no discovery and stay raster-only.
Parameters default to `1.0`, show a labeled slider in `-5.0..=5.0` with step
`0.1` that expands outward to include finite values outside that range, and
accept any finite locale-independent decimal/scientific text. Blank, invalid,
`NaN`, or infinite text shows inline validation and preserves the last valid
parameter value and curve until corrected. **Reset <name>** resets one
parameter and **Reset all parameters** restores every parameter to `1.0`.
Multi-series syntax `plot([f(x), g(x)], x=-5..5)` (including nested vectors)
derives labels from each series expression/worker `legend_label`; shared
parameters apply by name across series, and per-series checkboxes toggle
visibility without resampling. Structured data is capped at 16 series and
20,000 points per series, sorts points by x, and filters non-finite points.

Resampling and errors: valid parameter edits update window-local display state
and schedule a debounced resample after about `180 ms`. Edits are coalesced so
only the latest request is sent after any in-flight one; each edit bumps a
generation/token and stale or older responses are discarded. Routine edits
never use worker kill/replay cancellation and never create history entries,
move selection, or mutate editor input. The window shows `Pending — updating
plot…` while debouncing/in flight. A backend error, cancellation, or response
without usable data keeps the window and current parameters open, shows
`Plot error: <message>`, hides the failed/stale curve geometry so no
misleading old curve remains, and offers **Retry** and **Reset**; **Reset**
reschedules only when it changes a parameter value. Closing a window ignores
late responses and cleans up pending route state, but a resample whose worker
finishes after close is ignored and may leave its temporary PNG behind;
switching backends cancels pending resamples, hides the pending window's stale
curve geometry with `Plot error: plot evaluation cancelled`, and preserves open
windows and parameters.
Successful resamples update window data and the structured cache only; the
original history PNG/export stays intact, and window parameter/view state is
session-local (not persisted), so reopening a historical entry uses default
parameter widgets with the cached curve. Parameter overrides evaluate in an
isolated worker scope that never leaks into session assignments or replay
(`a = 5; plot(a*x)` keeps `a = 5`, and overriding `plot(b*x)` creates no
session `b`).

Copy and fallback: the header shows a read-only summary with sorted,
locale-independent substitutions such as `plot(a*x + b, x=-5..5) (a = 2, b = 1)`.
**Copy summary** copies that expression plus substitutions; **Copy CSV**
copies visible finite sampled series with a `series,x,y` header and
CSV-escaped labels (hidden series omitted; disabled when there is no usable
data or a backend error is showing); **Copy PNG fallback** copies the legacy
PNG file path when available (disabled otherwise). The `Legacy PNG fallback`
status line shows the stored PNG path or unavailable reason. Copy actions are
clipboard-only and never evaluate, submit, or mutate history, selection, or
editor state. Existing PNG rendering, history `Outcome::Plot`, **Copy Sage**,
and PDF/Typst/LaTeX/PNG export remain unchanged.

Cache and limits: structured plot data is stored atomically per history entry
at `config_dir()/plot_data/<entry_id>.json` (standard
`$XDG_CONFIG_HOME/localcas/plot_data/<entry_id>.json`) using JSON schema
version `1`, with a 32 MiB size cap and data-only contents (plot variable,
optional x range, series labels/expressions/finite points; no window params).
Missing, corrupt, wrong-version, or oversized cache files are ignored. On disk
load (after restart or when that entry's data is not already loaded in
memory), a cache miss or corruption disables **Open interactive plot** with a
tooltip and degrades that entry to the legacy PNG result card; structured data
already loaded in memory stays usable, and a successful resample rewrites the
cache. Among built-in backends, only the SageMath worker emits structured plot
data for friendly plot requests; built-in non-Sage backends have `plots =
false` and reject plot input before dispatch, while custom JSON-lines workers
with `plots = true` may optionally emit `plot_data` (custom workers that omit
`plot_data` fall back to legacy PNG result cards), and raw `sage:` plots stay
legacy PNG-only. The optional protocol fields are backward-compatible:
`plot_params` on eval requests and `plot_data` on result responses.

Animation, play/pause, parameter sweep playback, and save/restore of parameter sets or presets are optional non-goals and are not implemented.

The help panel shows the construct currently under the cursor (or Quick Start
when the input is empty) in the same shared renderer for the REPL + help rail
and Calculator desk. It opens compact: the entry title, one concise
`Category · Backend` meta line (for example `Calculus · SageMath` or
`Getting started · SymPy`), a wrapped summary (normal readable text, never
truncated), primary actions (**Guided tour** plus up to two contextual example
buttons, wrapping at narrow widths; examples load into the input without
running), and one native **Details** disclosure collapsed by default. Expanding
**Details** (click, or focus its header with Tab and press Enter/Space; the
focused header has a visible focus ring/stroke and accessible expanded state)
reveals the full syntax forms, the Sage equivalent, any remaining
example buttons (each example appears exactly once), the entry note,
**Browse examples**, **Formula collection**, **Constants catalog**, and
**Guide & reference** buttons that open the Examples & Formulas browser (the
Constants catalog button opens the Constants tab, and Guide & reference opens
the Guide tab), template chips that insert a snippet with the cursor in the
first blank, and the full readable backend capability limits plus manifest
notes. The expanded support text names SageMath as supporting all localcas
features, or lists unavailable feature families for SymPy, Maxima,
Qalculate!, PARI/GP, GNU Octave, Julia, and custom manifests and points to
SageMath in Settings; there is no duplicate capability paragraph outside
**Details**.
**Details** starts collapsed on first open, resets collapsed whenever the
contextual entry key changes and whenever Help closes and reopens, and stays
expanded for the same entry across frames and Rail/Desk layout switches. F1
entry selection, example/template actions, **Guided tour**, and Esc behavior
are unchanged. Existing Sage-oriented help content stays available on all
seven backends, text wraps in narrow windows and follows active light/dark/
editor color schemes; narrow Help opens as a drawer with a Close Help button below 900 px, keeping a 360 px minimum Desk center column, while wide Help stays docked. A quiet read-only inline help strip in the input card previews
recognized command/function/constant/unit metadata while you type, while F1 or
the Help button still opens this full contextual Help panel.

### In-place assist and completion

- **Triggers**: typing `#` opens the searchable constants picker; `unit(`
  opens the unit picker; `to ` and `-> ` (with trailing whitespace) open a
  conversion target picker; and `Ctrl+Space` while the editor is focused opens
  the explicit assist popup (ranked completions, or the full searchable unit
  picker grouped by category at a unit position such as `9.81 `). Ordinary
  typing never opens a popup by itself, and plain identifiers are never
  auto-completed.
- **Filtering and closing**: typing while a popup is open filters its list;
  deleting the trigger, moving the cursor away, or losing focus closes it.
- **Enriched completions**: suggestion rows show signature, description, and
  example details and rank by context first. At empty/top-level positions,
  common supported commands (`int`, `d/dx`, `solve`, `simplify`, `plot`) come
  first, then other commands, functions, session variables, units, and
  constants; inside call arguments, session variables and constants come
  before functions, units, and commands; after an operator or operand,
  functions and mathematical constants come before variables, units, and
  commands; functions come first in function contexts; units come first at
  unit positions and conversion targets; and constants come first in the
  dedicated `#` picker.
- **Usage-ranked suggestions**: only accepted suggestions (`Tab` while a
  popup is open or click acceptance, never highlighting or merely opening a
  popup) record local usage counters keyed by suggestion kind and insertion
  text. Ranking is
  deterministic and local: bounded frequency plus recency buckets (within one
  minute, hour, day, week, month, or older) reorder rows only within the same
  context tier, and ties fall back to stable registry/catalog order. Usage
  never overrides context tiers or capability filtering, and scoring makes no
  worker, result-text, or network calls.
- **Capability filtering**: suggestion rows follow the active backend's
  capability table and built-in manifest syntax metadata, so unsupported
  commands, functions, constants, and units are withheld (for example
  calculus rows on PARI/GP, GNU Octave, and Julia, or plots on non-SageMath
  backends). Unknown/unclassified entries stay visible, dedicated `#` and
  unit/conversion pickers keep their capability-aware stale-free rows, and
  learned usage never restores an unsupported row. Switching backends
  refreshes suggestions for the new backend.
- **Insertion skeletons**: accepting a supported command row applies its Help
  template skeleton. `int` inserts `int  dx` with the cursor between the two
  spaces (offset 4), so typing `x^2` produces `int x^2 dx`; when the suffix
  after the replacement already supplies a standalone `dx` token (with or
  without leading whitespace), the duplicate `dx` guard inserts `int ` with
  the cursor after the space and preserves the existing suffix. `d/dx`
  inserts `d/dx `, `solve` inserts `solve(, x)`, and `plot` inserts
  `plot(, x=-5..5)` with the cursor inside the arguments. Acceptance replaces
  only the active trigger span, preserves text after the cursor, falls back
  to plain insertion for rows without a template, and only edits input,
  cursor, and focus. It never auto-evaluates, submits to the worker, changes
  history, or calls the network.
- **Usage storage and reset**: accepted usage persists atomically in
  `$XDG_CONFIG_HOME/localcas/usage.json` (respecting XDG fallback); missing,
  corrupt, or version-mismatched files load as an empty store without error.
  Settings has a keyboard-accessible **Reset completion usage** button
  (tooltip `Clear learned completion usage counters and remove usage.json`)
  that clears in-memory usage, removes `usage.json`, shows `Completion usage
  reset.`, and refreshes any open completion popup while leaving editor input,
  history, selection, Settings drafts, and saved settings untouched.
- **Inline help strip**: when the cursor is on or immediately adjacent to a
  recognized command, function, constant, or unit in friendly input, the shared
  input card renders a quiet read-only single-line strip with a weak label. It
  shows the canonical name/token plus the signature, concise description, and
  compile-checked example for commands and functions; the canonical token,
  description, value, and units for constants; or the description and
  prefixable/unit marker for units. It is inert: hovering or clicking never
  inserts or replaces input, opens a popup, steals focus, or submits. Moving
  the cursor off the token (onto whitespace, operators, an unrelated token, raw
  `sage:`, an assignment target, or an ordinary variable) hides it, and
  recognized names match exactly (`meanings` does not trigger `mean`). It never
  replaces the full Help panel: F1 or the Help button still opens the full
  contextual Help panel, with syntax, examples, and templates in its
  **Details** disclosure. The strip stays
  on one line and truncates with an ellipsis in narrow windows while the full
  help text remains available through its hover tooltip and accessibility
  description, and works in both the REPL + help rail and Calculator desk
  layouts and active light/dark/editor color schemes.
- **Quick fixes**: deterministic quick-fix buttons appear inline with input
  diagnostics and on error result cards next to the backend copy action
  (**Copy Sage** on SageMath entries, **Copy SymPy** on SymPy entries,
  **Copy Maxima** on Maxima entries, **Copy Qalculate** on Qalculate! entries,
  **Copy PARI/GP** on PARI/GP entries, **Copy Octave** on GNU Octave entries, **Copy Julia** on Julia entries);
  see
  **Inline and error-card quick fixes** above for rule details, exact labels,
  click behavior, and suppression cases. Examples include `Replace fot with ft`,
  `Replace kgg with kg`, `Add )`, `Use == to solve`, `Replace simplfy with
  simplify`, `Replace s with m`, `Solve for x`, and `Replace with #c`; valid
  assignments (`x = 4`, `phi = const`), explicit `solve(...)`, and raw `sage:`
  show no fixes.
- **Unified keyboard model**: `Enter` always evaluates (queued if busy);
  `Ctrl+Space` opens the ranked assist popup when the editor is focused and no
  popup is open; while a popup is open, `Tab` or a mouse click accepts the
  highlighted suggestion, `Shift+Tab` selects the previous row, `Up`/`Down`
  move the selection and scroll the highlighted row into view, and typing
  filters the open list. Selected-row metadata renders outside the scrolling
  rows so it stays visible in long lists and narrow windows. With no popup
  open, `Tab` and `Shift+Tab` move keyboard focus out of the editor through the
  native egui traversal order, and `Up`/`Down` recall history. `Esc` dismisses
  the guided tour first, then an open result-card **Convert to…** picker
  without clearing editor input or the assist/completion popup, then the
  assist/completion popup, then clears editor input; Escape handling is gated
  to the focused editor or an active popup so pressing it on another focused
  control never clears or steals editor focus. The result-card **Convert to…**
  picker is separate: opening focuses its search field (persistent accessible
  name and description), typing filters, `Up`/`Down` move and scroll the
  highlighted compatible row into view, `Enter` accepts it, `Esc` closes it
  without clearing editor input or disturbing the assist popup and restores
  editor focus, and outside click or toggling closes it. Popups work in both
  layouts, active color schemes, and narrow windows. Quick-fix buttons are
  ordinary clickable controls, not autocompletion rows or popups, so they
  never change this `Esc` precedence or keyboard selection behavior.
- **Layout and display**: popups are non-blocking and work in both the REPL +
  help rail and Calculator desk layouts, active light/dark/editor color
  schemes, and narrow windows (clamped horizontally inside the window so rows
  stay reachable). Result-card **Next steps** rows wrap onto multiple lines in
  narrow Rail and Desk cards and remain clickable without clipping; the
  **Convert to…** picker is anchored to its button, clamped inside the window,
  uses the shared compatible-unit rows, and closes on Escape, outside click,
  toggling, new submission, selection change, or entry invalidation. In both
  editor popups and the **Convert to…** picker, keyboard selection keeps the
  highlighted row scrolled into view and its metadata remains visible outside
  the scrolling list; the Convert picker search accepts keyboard input on open
  with a persistent accessible name and description. Clicking next-step actions
  or selecting a conversion unit preserves editor input, diagnostics, inline
  help, and assist popups, and restores editor focus on close; derived entries
  submit through the normal bridge path and display worker errors in the new
  history entry while the worker survives.

When the cursor is on or immediately adjacent to a recognized token, the inline
help strip reads, for example:

```text
mean(list) — arithmetic mean · example: mean([1, 2, 3, 4])
normal(mu, sigma, x) — normal probability density · example: normal(0, 1, x)
#c — speed of light in vacuum · 299792458 m s^-1
m — length (metre) · prefixable unit
```

### Guided tour (first-run onboarding)

On a fresh install (or any launch where `tour_completed` is not `true` in
settings), localcas automatically starts a short guided tour after the window
opens. The tour has 8 steps in both layouts (REPL + help rail and Calculator
desk), walking through the header/status/logo, the input card and live typeset
preview, Enter evaluation with `#`/unit pickers, `Ctrl+Space` assist opening,
and Tab-accepted suggestions while the assist popup is open,
results and copy actions (the guided-tour text currently lists **Copy Sage**;
actual result-card copy labels follow each entry's backend: **Copy Sage**,
**Copy SymPy**, **Copy Maxima**, **Copy Qalculate**, **Copy PARI/GP**,
**Copy Octave**, or **Copy Julia**, while
**Copy LaTeX** and **Copy Typst** stay available), contextual help
and clickable
examples and templates, session variables and symbolic constants (`a = 5`,
`phi = const`), Settings (layout switch, color schemes, **CAS backend dropdown**
with availability discovery/Refresh, and
Sage/SymPy/Maxima/Qalculate!/PARI/GP/GNU Octave/Julia/Pandoc interpreter and tool overrides) and the
Examples/formulas/constants browser, and plots/raw Sage (the plots step notes
that plot commands render scheme-styled plots in history or the result card
and successful plot cards offer **Open interactive plot** for a separate
window with pan/zoom navigation, parameter sliders, series visibility, and
copy actions before mentioning raw `sage:` input). The callout shows
progress (for example `2 / 8`) and **Back** / **Next** / **Skip** / **Finish**
controls; **Finish** appears on the last step, and **Esc** dismisses the tour
first (before the result-card **Convert to…** picker, the assist/completion popup,
or clearing input). The callout is an accessible region whose progress is
exposed as `Step <n> of 8: <title>` with a status role, and its native buttons
are keyboard-focusable with a visible focus ring. While the tour is active,
`Alt+Left` goes back, `Alt+Right` advances (and finishes on the last step),
`Alt+T` activates **Try it** on the demo step, and `Esc` skips; these
shortcuts do not intercept ordinary typing or `Enter`.

The **Try it** button on the input step loads `int 1/(1+x^2) dx` into the
editor and focuses it without auto-running the calculation. The dimmed backdrop
and highlighted target are painted as non-interactable shapes, so underlying
controls — including a running calculation's **Cancel** button — remain
usable, and the callout never traps keyboard focus. Enter, `Ctrl+Space`,
typing, and `Tab` while an assist popup is open continue to work in the editor
while the tour is open; with no popup open, `Tab`/`Shift+Tab` move keyboard
focus through the window and tour controls. Navigating, finishing, skipping,
or pressing Esc on the tour restores editor focus (unless Settings is open).
When a step's target is absent, off-screen, or hidden (for example the
help panel when it is auto-collapsed), the callout falls back to a centered
card with no highlight. On very narrow viewports (under 480 px) the callout is
centered as well, though visible targets can still be highlighted; callout
positions are always clamped inside the window.

Finishing, skipping, or pressing Esc on the tour sets `tour_completed: true`
and persists settings best-effort; save errors surface through the existing
settings error message. Closing, skipping, or replaying the tour preserves
session history, the input buffer, history selection, pending calculations, the
open browser window, and help state. **Try it** intentionally replaces the
editor text with `int 1/(1+x^2) dx` and focuses the editor without running it. You can replay it at any time from **Guided tour** in the help
panel or in **Settings**; replay starts at step 1 without resetting session
state. Changing layout mid-tour switches to that layout's steps and targets
and clamps the step index safely; changing color scheme re-themes the callout.

### Keyboard shortcuts

| Key | Action |
|---|---|
| `Enter` | Evaluate input (queued if another calculation is running); always evaluates even while a popup is open; while the result-card **Convert to…** picker is open (its search field takes focus on open), accepts the highlighted compatible unit |
| `Esc` | Close Settings (also via backdrop click) and return focus to the editor if Settings is open; otherwise dismiss the guided tour if active (persists completion and restores editor focus); otherwise dismiss the result-card **Convert to…** picker if open (without clearing editor input or the assist popup, restoring editor focus); otherwise dismiss the assist/completion popup if open; otherwise clear input when the editor is focused (Escape from other focused controls does not clear or steal editor focus) |
| `Alt+Left` / `Alt+Right` | While the guided tour is active, go to the previous / next step; `Alt+Right` finishes on the last step |
| `Alt+T` | While the guided tour is active on the **Try it** step, load the demo input without running it |
| `Up` / `Down` | Move the highlighted suggestion (scrolling it into view) while a popup is open; in the focused result-card **Convert to…** search move and scroll the highlighted compatible row; otherwise recall previous/next history input |
| `Ctrl+Space` | Open the completion/unit assist popup when the editor is focused and no popup is open (at a unit position such as `9.81 ` opens the full searchable unit picker); does not duplicate an open popup |
| `Tab` | When Settings is open, move focus to the next dialog control (wrapping within the dialog); when the assist/completion popup is open, accept the highlighted suggestion (clicking a row also accepts it); when no popup is open, move keyboard focus to the next native control |
| `Shift+Tab` | When Settings is open, move focus to the previous dialog control (wrapping within the dialog); when the assist/completion popup is open, select the previous suggestion row; when no popup is open, move keyboard focus to the previous native control |
| `F1` or the **Help** button | Toggle the help panel (collapses automatically below 900 px; explicit narrow opens use a non-modal overlay drawer with a focusable Close Help control); opening starts with **Details** collapsed, and closing resets it |
| `Enter` / `Space` on focused **Details** | Expand or collapse the Help panel's **Details** disclosure |
| `Ctrl+,` or the **Settings** button | Open Settings |
| `Ctrl+Shift+L` | Switch layout (REPL + help rail / Calculator desk) |

Typing plain identifiers never opens or accepts the completion popup: automatic
popups open only for `#`, `unit(`, and `to `/`-> ` with trailing whitespace,
and `Ctrl+Space` opens explicit assist at a unit position such as `9.81 `.
Typing while a popup is open filters it; moving away, deleting the trigger, or
losing focus closes it. `Enter` always evaluates, `Up`/`Down` move the
highlighted suggestion instead of recalling history while the popup is open,
`Tab` or a mouse click accepts the highlighted suggestion while a popup is open
(`Shift+Tab` selects the previous row), and with no popup open `Tab`/`Shift+Tab`
move keyboard focus out of the editor. `Esc` dismisses the guided tour first,
then an open result-card **Convert to…** picker without clearing editor input
or the assist/completion popup, then the assist/completion popup before
clearing input on a second press (Escape handling is gated to the focused
editor or an active popup). Popups work in both layouts, active color schemes,
and narrow windows. The inline help strip described above follows the cursor while typing;
it is read-only and non-blocking (hovering or clicking it never inserts text,
steals focus, or submits), disappears when the cursor leaves the token,
truncates with an ellipsis in narrow windows, works in both layouts and active
color schemes, and never replaces the full contextual Help panel opened by
`F1` or the Help button. Result-card **Next steps** buttons are ordinary
clickable actions (not editor completions): clicking one submits its derived
expression as a new pending selected history entry without changing the editor
input, diagnostics, assist popup, or focus, and its hover tooltip shows the
derived input. **Convert to…** opens the result-card compatible-unit picker
(searchable, grouped, dimension-filtered, narrow-safe, Rail/Desk and scheme
aware), whose selected row submits `<source> to <unit>` the same way.
Inline and error-card quick-fix buttons are ordinary buttons (not popups or
autocompletion rows), so `Enter`, `Up`/`Down`, `Tab`, and `Esc` precedence
above stay unchanged; see **Inline and error-card quick fixes** above for
click, rewrite, and focus behavior.

### Color schemes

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
  check the [CAS backends](#cas-backends) limitations and whether the SageMath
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
  same terms (see [`LICENSE`](LICENSE)).

## License

Copyright (C) 2026 localcas contributors.

`localcas` is free software: you can redistribute it and/or modify it under
the terms of the GNU General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later
version.

`localcas` is distributed in the hope that it will be useful, but **WITHOUT
ANY WARRANTY**; without even the implied warranty of MERCHANTABILITY or
FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more
details.

You should have received a copy of the GNU General Public License along with
`localcas` (in the repository-root [`LICENSE`](LICENSE) file, installed by
`scripts/install.sh` to
`${XDG_DATA_HOME:-$HOME/.local/share}/licenses/localcas/LICENSE`, and by the
Arch package to `/usr/share/licenses/localcas/LICENSE`). If not, see
<https://www.gnu.org/licenses/>.

SPDX license identifier: `GPL-3.0-or-later`.
