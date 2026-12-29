# CLI and stdio protocol

`localcas` is a native desktop calculator by default, and it also ships a headless command-line interface built with `clap` plus a persistent newline-delimited JSON protocol v1 over stdin/stdout. Running `localcas` with no arguments launches the GUI; `localcas --version` (or `-V`) prints `localcas 0.1.0` to stdout and exits `0` with empty stderr and no display; any arguments dispatch the CLI (`localcas --help` lists the commands). The CLI reuses the existing friendly `mathlang` parser and lowering, the backend manifest registry and discovery, the existing worker supervisor, cancellation/kill/restart/replay, and capability metadata for SageMath, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, Julia, and custom user manifests. It is not a second parser, lowering engine, or solver.

CLI paths never initialize the GUI, never read or write GUI `settings.json`, `history.json`, `usage.json`, or `plot_data` caches, and use no network access. Backend selection in Settings remains a GUI feature; CLI commands select a backend explicitly with `--backend` (default `sage`). One-shot `eval`, `backends`, and `check` may load user manifests from `$XDG_CONFIG_HOME/localcas/manifests` read-only (a missing directory is normal), while `serve --stdio` accepts only the built-in `sage` and `sympy` backends.

## Canonical syntax

- `localcas eval <EXPRESSION> [--backend <ID>] [--python <PATH> | --executable <PATH>] [--timeout-ms <MS>] [--json]` parses, lowers, and evaluates one expression in a temporary worker session. Defaults are `--backend sage` and `--timeout-ms 30000` (minimum `1`). The single `--timeout-ms` deadline covers both worker startup readiness and evaluation. The positional expression accepts hyphen-leading values. Human mode prints successful result text to stdout (non-empty `text`, else `latex`, else `stdout`); failures go to stderr as `<kind>: <message>`. `--json` prints one stable JSON envelope to stdout for both success and failure while preserving the nonzero exit code. A success envelope uses the resolved backend id, for example `{"ok":true,"backend":"sage","result":{"latex":"2","text":"2","stdout":"","stderr":"","image_path":null,"plot_data":null}}`; a failure envelope echoes the requested `--backend` value verbatim in `backend`, for example `{"ok":false,"backend":"sage","error":{"kind":"parse","message":"expected expression, found end of input"}}`.
- `localcas backends [--backend <ID>] [--python <PATH> | --executable <PATH>] [--json]` lists the seven built-in backends (`sage`, `sympy`, `maxima`, `qalculate`, `pari_gp`, `octave`, `julia`) plus valid user manifests from the read-only config manifest directory. It runs bounded discovery probes only and never spawns workers. Unavailable backends are still listed with `availability: "unavailable"` and an `error`, and the command exits `0`; an unknown `--backend` id exits `2`.
- `localcas check <EXPRESSION> [--backend <ID>] [--json]` parses and lowers one expression without probing discovery or launching a worker. Human mode prints `valid: <display>` on success and `<kind>: <message>` on failure; `--json` prints `{"ok":true,"backend":"sage","valid":true,"result":{"input":"1 + 1","code":"1+1","display":"1+1","latex":"1 + 1","kind":"Expression"}}` or `{"ok":false,"backend":"sage","valid":false,"error":{"kind":"parse","message":"..."}}`. `check` does not accept interpreter override flags.
- `localcas serve --stdio [--backend sage|sympy] [--python <PATH> | --executable <PATH>] [--timeout-ms <MS>] [--max-output-bytes <BYTES>]` runs the persistent protocol v1 server. `--stdio` is required; `--backend` defaults to `sage` and is restricted to the built-in `sage` or `sympy` backends. Other built-ins and custom manifests are rejected with exit `2`. `--timeout-ms` defaults to `30000` (minimum `1`) and bounds each evaluation; startup readiness is separate and uses the manifest's `worker.startup_timeout_secs` (`60` seconds for built-in manifests), while one-shot `eval` applies its `--timeout-ms` deadline across both startup readiness and evaluation. `--max-output-bytes` defaults to `1048576` (1 MiB) with a minimum of `1024`; the minimum accommodates the `ready`/`capabilities` envelope with the serialized capability set, which is about `613` bytes. The server uses built-in manifests only and a unique temporary plot directory under the system temp directory that is cleaned up on exit.
- `--python` and `--executable` are mutually exclusive aliases that map to the selected manifest's `override_exe` when the manifest uses an override. Overrides are argv-only and never shell-interpolated. The built-in Python-probe manifests (`sage`, `sympy`) try the override first as the preferred discovery candidate, followed by the manifest's declared candidates; discovery may fall back to a declared interpreter, so a nonexistent or invalid override path can still succeed (exit `0`). The built-in target-bearing manifests (`maxima`, `qalculate`, `pari_gp`, `octave`, `julia`) validate an explicit override immediately and fail without falling back to declared candidates. `eval` and `serve` exit `3` when the backend is unavailable (probe failure, spawn failure, or startup Ready failure); `backends` still exits `0` when rows are unavailable. Supplying both, or a non-integer timeout, a timeout below `1`, output bytes below `1024`, or a missing `serve --stdio` exits `2`.
- Strict stdout framing: `serve --stdio` stdout is protocol output only, exactly one JSON object per line, flushed per line. Diagnostics, startup errors, replay warnings, and backend error notes go to stderr. There are no banners, prompts, progress indicators, ANSI escapes, or log lines on stdout. One-shot human failures also go to stderr, while `--json` envelopes go to stdout.
- Exit codes: `0` success, clean EOF, or clean `shutdown`; `1` evaluation or check operation failure (parse, unsupported, backend worker error, timeout, cancelled); `2` usage or invalid arguments, unknown backend, or protocol startup failure such as an unsupported `hello` protocol version; `3` backend unavailable for `eval` and `serve` (discovery probe, spawn, or startup Ready failure; `backends` exits `0` with unavailable rows). Clap `--help` and `--version` exit `0`; clap argument errors print human-readable stderr and exit `2` even when `--json` is present, and never print a JSON envelope.
- No GUI state: CLI paths do not initialize a window or read/write GUI history, settings, completion usage, or GUI plot caches. Temporary plot directories are removed when the command or server exits.

Common command examples:

```sh
localcas eval "1 + 1"
localcas eval "1 + 1" --backend sympy --json
localcas backends
localcas backends --backend sage --python /path/to/python --json
localcas check "int x^2 dx"
localcas serve --stdio --backend sage --timeout-ms 30000
```

## Protocol v1

The persistent protocol is newline-delimited UTF-8 JSON over stdin/stdout. Each request and response is exactly one JSON object on one line. Request lines are strictly decoded and capped at `1048576` bytes (1 MiB, excluding the newline). Response lines are capped by `--max-output-bytes` (including the trailing newline).

- Requests have the shape `{"id":<integer>,"method":"<name>","params":{...}}`; `params` is optional and defaults to `{}`. Only `id`, `method`, and `params` are allowed as top-level fields; unknown top-level fields, wrong field types, non-UTF-8 lines, missing required fields, and malformed JSON are `protocol` errors.
- Request ids are integers in `0..18446744073709551615` (`u64::MAX` is excluded so ids never collide with the worker supervisor's internal id; the server remaps client ids internally). Ids must be unique among pending requests. Every accepted request receives exactly one completion: a success response or an error response correlated to that id. A duplicate pending id is rejected with a `protocol` error using that duplicate id while the original pending request still completes normally. Errors that occur before a valid id can be extracted use `"id":null`.
- Successful responses have the shape `{"id":<id>,"ok":true,"result":{...}}`; failures have the shape `{"id":<id|null>,"ok":false,"error":{"kind":"<kind>","message":"<string>"}}`.
- Handshake: the first valid method must be `hello` with `params.protocol_version` equal to the number `1`. Malformed or oversized lines before `ready` return bounded errors and the server keeps waiting for a valid `hello`; a valid non-`hello` request before the handshake returns a `protocol` error and also keeps waiting. An unsupported, missing, or wrong-typed `protocol_version` returns a `protocol` error naming version `1` and then exits `2`. If the selected backend is unavailable before `ready`, the server writes a stderr diagnostic and exits `3` without writing protocol stdout.
- After `ready`, supported methods are `eval` (`params.input` string), `capabilities`, `cancel` (`params.target_id` pending request id), and `shutdown`. Unknown methods return `protocol` errors; `hello` after `ready` is a `protocol` error. The method namespace is extensible: `method` is a string and future protocol versions can add methods behind version negotiation, while protocol v1 rejects unknown methods and unknown top-level request fields.
- `eval` runs in one persistent backend worker session, so assignments and raw session state persist across requests. Parse failures return `parse`; lowering failures after a successful parse (for example unsupported features or raw code on SymPy) return `unsupported`; worker evaluation failures return `backend`. Each evaluation has the configured timeout; expiry cancels the worker, returns `timeout`, ignores late worker events, and keeps the server usable. On kill-and-replay backends, cancellation/restart replays prior assignments for later evaluations.
- `cancel` for a pending `eval` cancels the worker request, sends a `cancelled` error completion for the target id, and then sends `{"type":"cancel","target_id":<target>,"cancelled":true}` to the cancel request. Unknown or already-completed targets receive `cancelled:false` with no extra target completion.
- `capabilities` returns `{"type":"capabilities","capabilities":{...}}` with the same capability object as `ready`. The object includes `backend` and the 21 capability booleans plus `cancellation_strategy` (`kill_and_replay` or `none`).
- `shutdown` finalizes pending evaluations with `cancelled` error completions, sends `{"type":"shutdown"}` to the shutdown request, stops the worker, and exits `0`. EOF on stdin behaves similarly: pending evaluations receive `cancelled` completions and the server exits `0` without a shutdown response.
- Error kinds: `parse` for invalid friendly math; `unsupported` for parsed input unsupported by the selected backend; `backend` for worker/backend evaluation or availability failures; `timeout` for expired evaluations; `oversized` for over-cap request lines or oversized responses; `cancelled` for client cancellation, shutdown/EOF cancellation, or worker cancellation; `protocol` for framing, decoding, handshake, method, or duplicate-pending-id violations.
- Request line cap is fixed at `1048576` bytes. A request line over the cap returns an `id:null` `oversized` error, discards bytes through the next newline, and keeps serving. Any normal response line exceeding `--max-output-bytes` (default `1048576`, minimum `1024`, including newline) is replaced by a bounded `oversized` error correlated to the same request id; overlong error messages are truncated while preserving the error kind. The minimum output cap of `1024` always fits the `ready` and `capabilities` envelopes (about `613` bytes with the serialized capability set).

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

Error examples for `eval`:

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

`cancel`, `capabilities`, and `shutdown` examples:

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

## Alternatives and assumptions

- Human one-shot output is for shell use; `--json` is for scripts. Human success prints result text only, human failures print `<kind>: <message>` to stderr, and `--json` always prints one JSON object to stdout for both success and failure while keeping the matching exit code. `backends --json` and `check --json` use their own stable envelopes (`backends` rows, `valid` boolean).
- One-shot `eval`, `backends`, and `check` allow custom user manifests and all seven built-in manifests (SageMath, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, Julia). `serve --stdio` intentionally supports only built-in `sage` and `sympy` for protocol v1; choose `--backend` accordingly.
- CLI overrides are explicit, argv-only `--python`/`--executable` paths (mutually exclusive aliases for manifest `override_exe`), not settings reads. The GUI Settings overrides remain separate and are not consulted by CLI commands.
- Protocol v1 assumes a UTF-8 client that sends one complete JSON object per line and reads one line per response. It is strict about top-level request fields, requires `hello` first, rejects duplicate pending ids, and expects the client to match responses by `id`. `params` unknown keys are not treated as an extensible top-level contract; only the documented top-level request shape is accepted.
- Fast tests use a deterministic fake worker executable through `--python` (`cli_stdio` and `cli_serve`), so they never launch real Sage, SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, or Julia. Real-backend CLI tests are gated as `cli_sage` behind `sage-tests` and `cli_sympy` behind `sympy-tests`; `cli_version` checks the exact version flags and `install_script` covers installer behavior.
- The CLI never initializes the GUI or writes `settings.json`, `history.json`, `usage.json`, or `plot_data`; one-shot evaluation and serve use a temporary plot directory under the system temp directory cleaned up on exit. Runtime code makes no network requests, and backend discovery/worker launch stay bounded, argv-only, and offline.

## Sage equivalents

- CLI and protocol behavior are local front-end and transport features rather than math constructs, so there is no Sage math equivalent. `localcas eval`, `localcas check`, and `serve --stdio` `eval` requests lower through the same `mathlang` and backend manifest paths the GUI uses; SageMath and SymPy requests run in their normal local workers, and custom manifests use their declared adapter protocol. `serve --stdio` is limited to built-in `sage` and `sympy`; SageMath remains the default backend for `eval`, `check`, `backends`, and `serve`.
- Capability metadata in `ready`/`capabilities` matches the backend capability table shared with Settings, including honest limits for SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia.

## Pitfalls and diagnostics

- `serve` requires `--stdio`; omitting it is a clap usage error (exit `2`). `--backend` for `serve` accepts only `sage` or `sympy`; other built-ins and custom ids are rejected with exit `2` and a stderr diagnostic, not a protocol error line.
- Clap argument errors always print human-readable stderr and exit `2`, even when `--json` appears in the arguments; they do not emit a JSON envelope. Reachable `eval`/`backends`/`check` runtime errors with `--json` do emit their envelopes.
- In one-shot `eval`/`check` failure JSON envelopes, `backend` echoes the requested `--backend` value verbatim rather than a normalized/resolved id; successful envelopes report the resolved backend id. Do not assume failure and success envelopes normalize backend ids identically.
- Unknown backend is a usage error (exit `2`), an unavailable or startup-failing backend is exit `3` for `eval` and `serve`, and a worker evaluation error or timeout is exit `1`. `backends` exits `0` even when some rows are unavailable; `check` never probes or spawns a worker.
- An invalid `--python`/`--executable` override falls back to declared candidates only for the built-in Python-probe manifests (`sage`, `sympy`); target-bearing built-ins (`maxima`, `qalculate`, `pari_gp`, `octave`, `julia`) fail immediately, which is an unavailable row (exit `0`) in `backends` and exit `3` in `eval`.
- `--max-output-bytes` below `1024`, `--timeout-ms` below `1`, non-numeric values, and conflicting `--python`/`--executable` flags exit `2`. The minimum output cap must fit the `ready`/`capabilities` envelope with the serialized capability set (about `613` bytes), so values below `1024` are rejected.
- Pre-handshake malformed or oversized lines return bounded errors and the server keeps waiting for a valid `hello`; an unsupported/missing `protocol_version` returns a `protocol` error naming version `1` and exits `2`. Backend unavailable before `ready` writes only a stderr diagnostic and exits `3`.
- Request lines over `1048576` bytes return `id:null` `oversized` and discard through the newline; oversized normal responses become an `oversized` error correlated to the request id. Never rely on stdout for diagnostics or logs; protocol output only must stay parseable line-by-line, and errors may be truncated to fit the output cap while preserving their kind.
- Cancelling a pending `eval` emits the target `cancelled` completion before the cancel result. Unknown or completed cancel targets report `cancelled:false` with no extra target completion. `shutdown` and EOF finalize pending evaluations with `cancelled` completions before exiting `0`; do not wait for responses after shutdown or EOF.

## Examples

Load a friendly expression into the editor:

```localcas
2 + 3
```

Load a calculus example that lowers through the same math path used by `localcas eval` and `localcas check`:

```localcas
int x^2 dx
```

Run a one-shot evaluation and inspect backend availability:

```sh
localcas eval "1 + 1" --json
localcas check "1 + 1" --json
localcas backends --json
```

Send a protocol v1 session over a pipe:

```sh
printf '%s\n' \
  '{"id":1,"method":"hello","params":{"protocol_version":1}}' \
  '{"id":2,"method":"eval","params":{"input":"1 + 1"}}' \
  '{"id":3,"method":"shutdown"}' | localcas serve --stdio
```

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

