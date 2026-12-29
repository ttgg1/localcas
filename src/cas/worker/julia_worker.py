"""Long-lived localcas Julia manifest proxy worker.

Reads JSON line requests from stdin and writes JSON line responses to the saved
original stdout. A single persistent ``julia`` child process (spawned with
``--startup-file=no --history-file=no --quiet --color=no``) owns the session
namespace through a generated driver script that uses only Julia stdlib
modules (``LinearAlgebra`` and ``Base64``). Requests and typed value envelopes
are framed with marker lines and base64 payloads so no JSON package is needed
in Julia. Parse and evaluation errors become structured results while keeping
the persistent session alive. A wall-clock deadline bounds evaluation time; on
timeout or unexpected child exit the proxy kills the process group, starts a
fresh Julia process, replays successful assignments, and returns a structured
error while staying alive.
"""

import atexit
import base64
import ctypes
import json
import os
import queue
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

_PROTO_OUT = sys.__stdout__

JULIA_PATH_ENV = "LOCALCAS_JULIA_PATH"
JULIA_VERSION_ENV = "LOCALCAS_JULIA_VERSION"
JULIA_TIMEOUT_ENV = "LOCALCAS_JULIA_TIMEOUT_MS"

_DEFAULT_TIMEOUT_MS = 5000
_STARTUP_TIMEOUT_SECS = 60.0
_MAX_CODE_LENGTH = 4096
_MARKER_PREFIX = "@@LC|"

_JULIA_FLAGS = [
    "--startup-file=no",
    "--history-file=no",
    "--quiet",
    "--color=no",
]

_JULIA_ENV_OVERRIDES = {
    "JULIA_LOAD_PATH": "@stdlib",
    "JULIA_NUM_THREADS": "1",
    "JULIA_PKG_OFFLINE": "true",
}

_JULIA_CANDIDATES = (
    "julia",
    "/usr/bin/julia",
    "~/.juliaup/bin/julia",
)

_CONSTANTS_UNAVAILABLE_MESSAGE = "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants."

_IDENTIFIER_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*\Z")
_NUMBER_RE = re.compile(r"^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$")
_SCI_RE = re.compile(r"^([+-]?(?:\d+(?:\.\d*)?|\.\d+))[eE]([+-]?\d+)$")
_JULIA_VERSION_RE = re.compile(
    r"julia\s+version\s+([0-9][0-9A-Za-z._+-]*)", re.IGNORECASE
)
_REQUEST_TOKEN_RE = re.compile(r"^[A-Za-z0-9_]+\Z")

_ALLOWED_CODE_CHARS = set(
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_"
    " +-*/^=()[],.;<>"
)

_TOKEN_SCAN_RE = re.compile(
    r"[A-Za-z_][A-Za-z0-9_]*|(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
)

# Lowered function targets produced by src/cas/manifests/julia.toml plus the
# `big` helper used by its factorial/binomial templates.
ALLOWED_FUNCTIONS = {
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "asin",
    "acos",
    "atan",
    "sinh",
    "cosh",
    "tanh",
    "asinh",
    "acosh",
    "atanh",
    "log",
    "exp",
    "sqrt",
    "abs",
    "round",
    "floor",
    "ceil",
    "sign",
    "conj",
    "real",
    "imag",
    "angle",
    "det",
    "transpose",
    "inv",
    "rank",
    "tr",
    "eigvals",
    "dot",
    "cross",
    "norm",
    "factorial",
    "binomial",
    "big",
}

ALLOWED_OPERATORS = {
    "+",
    "-",
    "*",
    "/",
    "//",
    "^",
    "==",
    "<=",
    ">=",
    "<",
    ">",
}

ALLOWED_CONSTANTS = {
    "pi",
    "im",
    "Inf",
    "NaN",
    "true",
    "false",
}

# Friendly constants that must be lowered by the manifest before reaching the
# Julia proxy; direct protocol input is rejected rather than silently diverging.
_UNSUPPORTED_CONSTANTS = {
    "e",
    "E",
    "i",
    "I",
    "j",
    "J",
    "oo",
    "inf",
    "infinity",
    "Infinity",
    "NaN32",
    "Inf32",
    "tau",
    "phi",
    "eps",
}

_JULIA_KEYWORDS = {
    "abstract",
    "as",
    "baremodule",
    "begin",
    "break",
    "catch",
    "const",
    "continue",
    "do",
    "else",
    "elseif",
    "end",
    "export",
    "finally",
    "for",
    "function",
    "global",
    "if",
    "import",
    "in",
    "isa",
    "let",
    "local",
    "macro",
    "module",
    "mutable",
    "outer",
    "primitive",
    "quote",
    "return",
    "struct",
    "try",
    "type",
    "using",
    "where",
    "while",
}

_DANGEROUS_IDENTIFIERS = {
    "ARGS",
    "Base",
    "CCall",
    "Core",
    "Distributed",
    "ENV",
    "FileWatching",
    "GC",
    "HTTP",
    "IO",
    "IOBuffer",
    "IOContext",
    "IOStream",
    "InteractiveUtils",
    "Libc",
    "Libdl",
    "Main",
    "Meta",
    "Pkg",
    "Printf",
    "Random",
    "REPL",
    "Serialization",
    "Sockets",
    "Test",
    "Timer",
    "Threads",
    "atexit",
    "backtrace",
    "ccall",
    "chmod",
    "chown",
    "close",
    "connect",
    "cp",
    "download",
    "dump",
    "error",
    "eval",
    "exit",
    "fdopen",
    "flush",
    "getenv",
    "glob",
    "homedir",
    "include",
    "include_dependency",
    "include_string",
    "invokelatest",
    "isopen",
    "kill",
    "link",
    "listen",
    "load",
    "mkdir",
    "mkpath",
    "mv",
    "open",
    "parse",
    "pipe",
    "println",
    "print",
    "read",
    "readdir",
    "readline",
    "readlink",
    "realpath",
    "redirect_stderr",
    "redirect_stdin",
    "redirect_stdout",
    "rethrow",
    "rm",
    "run",
    "setenv",
    "show",
    "showerror",
    "signal",
    "socket",
    "spawn",
    "stderr",
    "stdin",
    "stdout",
    "string",
    "success",
    "symlink",
    "system",
    "tempdir",
    "tempname",
    "throw",
    "time",
    "touch",
    "truncate",
    "unlink",
    "versioninfo",
    "wait",
    "write",
    "writedlm",
    "watched_file",
}

_RESERVED_ASSIGNMENT_NAMES = (
    ALLOWED_FUNCTIONS
    | ALLOWED_CONSTANTS
    | _UNSUPPORTED_CONSTANTS
    | _JULIA_KEYWORDS
    | _DANGEROUS_IDENTIFIERS
    | {
        "ans",
        "_",
        "ARGS",
        "PROGRAM_FILE",
        "VERSION",
        "LOAD_PATH",
        "DEPOT_PATH",
    }
)

_JULIA_DRIVER_SCRIPT = r"""using LinearAlgebra
using Base64

function lc_json_quote(s::AbstractString)
    io = IOBuffer()
    print(io, '"')
    for c in s
        if c == '"'
            print(io, "\\\"")
        elseif c == '\\'
            print(io, "\\\\")
        elseif c == '\n'
            print(io, "\\n")
        elseif c == '\r'
            print(io, "\\r")
        elseif c == '\t'
            print(io, "\\t")
        elseif Int(c) < 0x20
            print(io, "\\u", lpad(string(Int(c); base=16), 4, '0'))
        else
            print(io, c)
        end
    end
    print(io, '"')
    return String(take!(io))
end

function lc_error_text(err)
    try
        return sprint(showerror, err)
    catch
        try
            return string(err)
        catch
            return "evaluation failed"
        end
    end
end

function lc_encode_int(v)
    return "{\"t\":\"int\",\"v\":" * lc_json_quote(string(v)) * "}"
end

function lc_encode_float(v)
    return "{\"t\":\"float\",\"v\":" * lc_json_quote(string(v)) * "}"
end

function lc_encode_symbol(name)
    return "{\"t\":\"symbol\",\"v\":" * lc_json_quote(name) * "}"
end

function lc_encode_value(v)
    if v isa Bool
        return "{\"t\":\"bool\",\"v\":" * (v ? "true" : "false") * "}"
    elseif v isa Integer
        return lc_encode_int(v)
    elseif v isa Rational
        return "{\"t\":\"rat\",\"n\":" * lc_json_quote(string(numerator(v))) *
               ",\"d\":" * lc_json_quote(string(denominator(v))) * "}"
    elseif v isa AbstractFloat
        return lc_encode_float(v)
    elseif v isa Irrational
        text = string(v)
        if text == "π" || text == "pi"
            return lc_encode_symbol("pi")
        end
        return lc_encode_float(Float64(v))
    elseif v isa Complex
        return "{\"t\":\"complex\",\"re\":" * lc_encode_value(real(v)) *
               ",\"im\":" * lc_encode_value(imag(v)) * "}"
    elseif v isa AbstractArray
        d = ndims(v)
        if d == 1
            items = String[]
            for item in v
                push!(items, lc_encode_value(item))
            end
            return "{\"t\":\"vector\",\"v\":[" * join(items, ",") * "]}"
        elseif d == 2
            rows = String[]
            for i in 1:size(v, 1)
                cells = String[]
                for j in 1:size(v, 2)
                    push!(cells, lc_encode_value(v[i, j]))
                end
                push!(rows, "[" * join(cells, ",") * "]")
            end
            return "{\"t\":\"matrix\",\"rows\":[" * join(rows, ",") * "]}"
        else
            error("unsupported result array dimension: " * string(d))
        end
    else
        error("unsupported result type: " * string(typeof(v)))
    end
end

function lc_unwrap_parsed(ex)
    if ex isa Expr && ex.head === :toplevel
        parts = Any[]
        for part in ex.args
            if part isa LineNumberNode
                continue
            end
            push!(parts, part)
        end
        if length(parts) == 1
            return parts[1]
        elseif length(parts) == 0
            error("empty expression")
        else
            for part in parts
                if part isa Expr && (part.head === :incomplete || part.head === :error)
                    return part
                end
            end
            error("multiple expressions are not supported")
        end
    end
    return ex
end

function lc_parse(code)
    ex = try
        lc_unwrap_parsed(Meta.parseall(code))
    catch err
        return (nothing, lc_error_text(err))
    end
    if ex === nothing
        return (nothing, "empty expression")
    end
    if ex isa Expr && ex.head === :incomplete
        if !isempty(ex.args)
            return (nothing, lc_error_text(ex.args[1]))
        end
        return (nothing, "incomplete expression")
    elseif ex isa Expr && ex.head === :error
        if !isempty(ex.args)
            return (nothing, lc_error_text(ex.args[1]))
        end
        return (nothing, "invalid syntax")
    elseif ex isa Expr && ex.head === :toplevel
        return (nothing, "multiple expressions are not supported")
    end
    return (ex, nothing)
end

const LC_ALLOWED_FUNCTIONS = Set([
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "asin",
    "acos",
    "atan",
    "sinh",
    "cosh",
    "tanh",
    "asinh",
    "acosh",
    "atanh",
    "log",
    "exp",
    "sqrt",
    "abs",
    "round",
    "floor",
    "ceil",
    "sign",
    "conj",
    "real",
    "imag",
    "angle",
    "det",
    "transpose",
    "inv",
    "rank",
    "tr",
    "eigvals",
    "dot",
    "cross",
    "norm",
    "factorial",
    "binomial",
    "big",
])

const LC_ALLOWED_OPERATORS = Set([
    "+",
    "-",
    "*",
    "/",
    "//",
    "^",
    "==",
    "<=",
    ">=",
    "<",
    ">",
])

const LC_ALLOWED_CONSTANTS = Set([
    "pi",
    "im",
    "Inf",
    "NaN",
    "true",
    "false",
])

const LC_SESSION_VARS = Set{Symbol}()

function lc_valid_assignment_name(name)
    if isempty(name) || length(name) > 63 || name == "_"
        return false
    end
    for (index, c) in enumerate(name)
        is_letter = ('a' <= c <= 'z') || ('A' <= c <= 'Z') || c == '_'
        is_digit = '0' <= c <= '9'
        if !(is_letter || (index > 1 && is_digit))
            return false
        end
    end
    if startswith(lowercase(name), "lc_") || startswith(name, "__")
        return false
    end
    if name in LC_ALLOWED_FUNCTIONS || name in LC_ALLOWED_CONSTANTS ||
       name in LC_ALLOWED_OPERATORS
        return false
    end
    return true
end

function lc_validate_expr(ex)
    if ex isa Bool || ex isa Number
        return nothing
    elseif ex isa Symbol
        name = String(ex)
        if name in LC_ALLOWED_CONSTANTS || ex in LC_SESSION_VARS
            return nothing
        end
        if startswith(lowercase(name), "lc_") || startswith(name, "__")
            return "unsupported by Julia backend: reserved identifier `" * name * "` cannot be used"
        end
        return "unsupported by Julia backend: unknown identifier `" * name *
               "`; assign it first or select SageMath in Settings for this operation."
    elseif ex isa Expr
        if !(ex.head isa Symbol)
            return "unsupported by Julia backend: malformed expression"
        end
        if endswith(String(ex.head), "=")
            return "assignment is not allowed in Julia code input"
        end
        head = ex.head
        if head === :call
            if isempty(ex.args)
                return "unsupported by Julia backend: malformed call expression"
            end
            target = ex.args[1]
            if !(target isa Symbol)
                return "unsupported by Julia backend: parenthesized or computed call targets are not allowed; select SageMath in Settings."
            end
            target_name = String(target)
            if target_name in LC_ALLOWED_FUNCTIONS ||
               target_name in LC_ALLOWED_OPERATORS
                for arg in ex.args[2:end]
                    message = lc_validate_expr(arg)
                    if message !== nothing
                        return message
                    end
                end
                return nothing
            end
            return "unsupported by Julia backend: unknown function call `" *
                   target_name * "`; select SageMath in Settings for this operation."
        elseif head === :vect || head === :vcat || head === :hcat ||
               head === :row || head === :ref || head === :ncat ||
               head === :nrow
            for arg in ex.args
                message = lc_validate_expr(arg)
                if message !== nothing
                    return message
                end
            end
            return nothing
        elseif head === :->
            return "unsupported by Julia backend: anonymous functions are not supported; select SageMath in Settings for this operation."
        end
        return "unsupported by Julia backend: unsupported Julia construct `" *
               String(head) * "`; select SageMath in Settings for this operation."
    end
    return "unsupported by Julia backend: unsupported Julia expression; select SageMath in Settings."
end

function lc_process_request(kind, name, code)
    ex, parse_error = lc_parse(code)
    if parse_error !== nothing
        return (false, "SyntaxError", parse_error)
    end
    validation_error = lc_validate_expr(ex)
    if validation_error !== nothing
        return (false, "ValueError", validation_error)
    end
    if kind == "A" && !lc_valid_assignment_name(name)
        return (false, "ValueError", "invalid assignment name")
    end
    value = try
        Core.eval(Main, ex)
    catch err
        return (false, "EvaluationError", lc_error_text(err))
    end
    payload = try
        lc_encode_value(value)
    catch err
        return (false, "EvaluationError", lc_error_text(err))
    end
    if length(payload) > 4 * 1024 * 1024
        return (false, "EvaluationError", "result is too large to return")
    end
    if kind == "A"
        symbol = Symbol(name)
        try
            Core.eval(Main, Expr(:(=), symbol, QuoteNode(value)))
        catch err
            return (false, "EvaluationError", lc_error_text(err))
        end
        push!(LC_SESSION_VARS, symbol)
    end
    return (true, "OK", payload)
end

function lc_main()
    println("@@LC|READY|" * string(VERSION))
    flush(stdout)
    while !eof(stdin)
        line = try
            readline(stdin)
        catch
            break
        end
        line = chomp(line)
        if isempty(line)
            continue
        end
        fields = split(line, "\t")
        if length(fields) != 5 || fields[1] != "LCREQ"
            continue
        end
        token = fields[2]
        kind = fields[3]
        name = ""
        code = ""
        try
            name = String(base64decode(fields[4]))
            code = String(base64decode(fields[5]))
        catch err
            println("@@LC|RESP|" * token * "|ERR|" *
                    base64encode("ValueError") * "|" *
                    base64encode("invalid request encoding"))
            flush(stdout)
            continue
        end
        if kind != "E" && kind != "A"
            println("@@LC|RESP|" * token * "|ERR|" *
                    base64encode("ValueError") * "|" *
                    base64encode("invalid request kind"))
            flush(stdout)
            continue
        end
        ok, err_kind, message = lc_process_request(kind, name, code)
        if ok
            println("@@LC|RESP|" * token * "|OK|" * base64encode(message))
        else
            println("@@LC|RESP|" * token * "|ERR|" *
                    base64encode(err_kind) * "|" * base64encode(message))
        end
        flush(stdout)
    end
end

lc_main()
"""

_WORK_DIR = None
_WORK_ENV = None
_DRIVER_PATH = None
_SHUTDOWN = threading.Event()
_EVAL_ACTIVE = False
_ACTIVE_SESSION = None


class _JuliaFailure(Exception):
    def __init__(self, kind, message):
        super().__init__(message)
        self.kind = kind
        self.message = message


class _JuliaTimeout(Exception):
    pass


class _JuliaDied(Exception):
    pass


class _ShutdownRequested(BaseException):
    """Raised inside an active evaluation when worker stdin reaches EOF."""


def _set_pdeathsig():
    if not sys.platform.startswith("linux"):
        return
    try:
        libc = ctypes.CDLL(None, use_errno=True)
        PR_SET_PDEATHSIG = 1
        libc.prctl(PR_SET_PDEATHSIG, signal.SIGKILL, 0, 0, 0)
    except Exception:
        pass


def _child_preexec():
    try:
        os.setsid()
    except Exception:
        pass
    _set_pdeathsig()


def _julia_executable():
    configured = os.environ.get(JULIA_PATH_ENV, "").strip()
    if configured:
        return configured
    for candidate in _JULIA_CANDIDATES:
        resolved = shutil.which(candidate)
        if resolved:
            return resolved
        expanded = os.path.expanduser(candidate)
        if os.path.isfile(expanded) and os.access(expanded, os.X_OK):
            return expanded
    return "julia"


def _timeout_ms():
    raw = os.environ.get(JULIA_TIMEOUT_ENV, "").strip()
    if raw:
        try:
            value = int(raw)
            if value > 0:
                return value
        except ValueError:
            pass
    return _DEFAULT_TIMEOUT_MS


def _parse_julia_version(output):
    for line in (output or "").splitlines():
        match = _JULIA_VERSION_RE.search(line)
        if match:
            token = match.group(1).rstrip(".,;)]}")
            if token:
                return "Julia %s" % (token,)
    return None


def _detect_julia_version(executable):
    configured = os.environ.get(JULIA_VERSION_ENV, "").strip()
    if configured:
        parsed = _parse_julia_version(configured)
        if parsed:
            return parsed
        if configured.startswith("Julia "):
            return configured
        return "Julia %s" % (configured,)
    try:
        result = subprocess.run(
            [executable, "--version"],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            env=_julia_env(os.environ),
            text=True,
            timeout=15,
        )
        output = result.stdout or ""
    except Exception:
        return "Julia"
    return _parse_julia_version(output) or "Julia"


def _julia_env(base):
    # Preserve inherited HOME and PATH (juliaup must not attempt network
    # installs); only add the offline/stdlib Julia settings.
    env = dict(base)
    env.update(_JULIA_ENV_OVERRIDES)
    return env


def _setup_worker_env():
    global _WORK_DIR, _WORK_ENV, _DRIVER_PATH
    _WORK_DIR = tempfile.mkdtemp(prefix="localcas-julia-")
    _DRIVER_PATH = os.path.join(_WORK_DIR, "driver.jl")
    with open(_DRIVER_PATH, "w", encoding="utf-8") as handle:
        handle.write(_JULIA_DRIVER_SCRIPT)
    _WORK_ENV = _julia_env(os.environ)
    atexit.register(_cleanup_worker_env)


def _cleanup_worker_env():
    global _WORK_DIR, _DRIVER_PATH
    work_dir = _WORK_DIR
    _WORK_DIR = None
    _DRIVER_PATH = None
    if work_dir:
        shutil.rmtree(work_dir, ignore_errors=True)


def _base_result(request_id):
    return {
        "type": "result",
        "id": request_id,
        "ok": False,
        "latex": None,
        "text": None,
        "stdout": "",
        "stderr": "",
        "image_path": None,
        "error": None,
    }


def _error_result(request_id, kind, message):
    response = _base_result(request_id)
    response["stderr"] = message
    response["error"] = {"kind": kind, "message": message}
    return response


def _unsupported_message(feature):
    return (
        "unsupported by Julia backend: %s; select SageMath in Settings "
        "for %s." % (feature, feature)
    )


def _constants_response(request_id):
    return {
        "type": "constants",
        "id": request_id,
        "ok": True,
        "available": False,
        "codata": None,
        "entries": [],
        "error": {
            "kind": "UnsupportedCapability",
            "message": _CONSTANTS_UNAVAILABLE_MESSAGE,
        },
    }


def _validate_assignment_name(name):
    if (
        not isinstance(name, str)
        or not _IDENTIFIER_RE.fullmatch(name)
        or len(name) > 63
        or any(ord(ch) < 32 or ord(ch) == 127 for ch in name)
    ):
        raise _JuliaFailure(
            "ValueError", "invalid assignment name %r" % (name,)
        )
    if (
        name in _RESERVED_ASSIGNMENT_NAMES
        or name.lower().startswith("lc_")
        or name.startswith("__")
    ):
        raise _JuliaFailure(
            "ValueError",
            "unsupported by Julia backend: reserved assignment name "
            "`%s`; choose another name or select SageMath in Settings." % (name,),
        )
    return name


def _validate_code(code, session_vars=()):
    if not isinstance(code, str) or not code.strip():
        raise _JuliaFailure(
            "ValueError", "Julia requires a non-empty expression"
        )
    allowed_vars = set(session_vars)
    if "\n" in code or "\r" in code:
        raise _JuliaFailure(
            "ValueError", "Julia code must be a single line"
        )
    if len(code) > _MAX_CODE_LENGTH:
        raise _JuliaFailure(
            "ValueError",
            "Julia code is too long (maximum %d characters)"
            % (_MAX_CODE_LENGTH,),
        )
    stack = []
    index = 0
    while index < len(code):
        ch = code[index]
        if ch == "#":
            raise _JuliaFailure(
                "ValueError", "Julia code must not contain comments"
            )
        if ch not in _ALLOWED_CODE_CHARS:
            raise _JuliaFailure(
                "ValueError",
                "Julia code contains unsupported character %r" % (ch,),
            )
        if ch == ".":
            prev_digit = index > 0 and code[index - 1].isdigit()
            next_digit = index + 1 < len(code) and code[index + 1].isdigit()
            if not (prev_digit or next_digit):
                raise _JuliaFailure(
                    "ValueError",
                    "Julia code does not allow member access or broadcast '.'",
                )
        elif ch == "(" or ch == "[":
            stack.append(ch)
        elif ch == ")":
            if not stack or stack[-1] != "(":
                raise _JuliaFailure(
                    "ValueError", "Julia code has unmatched ')'"
                )
            stack.pop()
            lookahead = index + 1
            while lookahead < len(code) and code[lookahead].isspace():
                lookahead += 1
            if lookahead < len(code) and code[lookahead] == "(":
                raise _JuliaFailure(
                    "ValueError",
                    "Julia code does not allow parenthesized call targets",
                )
        elif ch == "]":
            if not stack or stack[-1] != "[":
                raise _JuliaFailure(
                    "ValueError", "Julia code has unmatched ']'"
                )
            stack.pop()
        elif ch == ";":
            if not stack or stack[-1] != "[":
                raise _JuliaFailure(
                    "ValueError",
                    "Julia code must not contain ';' outside matrix literals",
                )
        elif ch == "=":
            if index + 1 < len(code) and code[index + 1] == "=":
                index += 2
                continue
            if index > 0 and code[index - 1] in "<>":
                index += 1
                continue
            raise _JuliaFailure(
                "ValueError",
                "Julia code must not contain assignment; use '==' for equality",
            )
        elif ch == ">":
            if index + 1 < len(code) and code[index + 1] == ">":
                raise _JuliaFailure(
                    "ValueError",
                    "Julia code contains unsupported shift operator '>>'",
                )
        elif ch == "<":
            if index + 1 < len(code) and code[index + 1] == "<":
                raise _JuliaFailure(
                    "ValueError",
                    "Julia code contains unsupported shift operator '<<'",
                )
        elif ch == "-":
            if index + 1 < len(code) and code[index + 1] == ">":
                raise _JuliaFailure(
                    "ValueError",
                    "Julia code does not allow anonymous functions ('->')",
                )
        elif ch == "*":
            if index + 1 < len(code) and code[index + 1] == "*":
                raise _JuliaFailure(
                    "ValueError",
                    "Julia code contains malformed operator '**'; use '^'",
                )
        elif ch == "/":
            if index + 1 < len(code) and code[index + 1] == "/":
                if index + 2 < len(code) and code[index + 2] == "/":
                    raise _JuliaFailure(
                        "ValueError", "Julia code contains malformed operator '///'"
                    )
                index += 2
                continue
        index += 1
    if stack:
        opener = stack[-1]
        raise _JuliaFailure(
            "ValueError",
            "Julia code has unbalanced %r"
            % ("(" if opener == "(" else "[",),
        )
    stripped = code.strip()
    if stripped[-1] in "+-*/^=,<":
        raise _JuliaFailure(
            "ValueError", "Julia code ends with an incomplete operator"
        )
    if stripped[0] in "*/^,;<":
        raise _JuliaFailure(
            "ValueError", "Julia code starts with an invalid operator"
        )

    for match in _TOKEN_SCAN_RE.finditer(code):
        token = match.group(0)
        if token[0].isdigit() or token[0] == ".":
            continue
        rest = code[match.end() :]
        is_call = rest.lstrip().startswith("(")
        if is_call:
            if token in _DANGEROUS_IDENTIFIERS:
                raise _JuliaFailure(
                    "ValueError",
                    "unsupported by Julia backend: dangerous function "
                    "`%s` cannot be called; select SageMath in Settings for "
                    "this operation." % (token,),
                )
            if token in _JULIA_KEYWORDS:
                raise _JuliaFailure(
                    "ValueError",
                    "unsupported by Julia backend: reserved keyword `%s` "
                    "cannot be called; choose another name or select SageMath "
                    "in Settings." % (token,),
                )
            if token not in ALLOWED_FUNCTIONS:
                raise _JuliaFailure(
                    "ValueError",
                    "unsupported by Julia backend: unknown function call "
                    "`%s`; select SageMath in Settings for this operation."
                    % (token,),
                )
            continue
        if token in ALLOWED_CONSTANTS:
            continue
        if token.lower().startswith("lc_") or token.startswith("__"):
            raise _JuliaFailure(
                "ValueError",
                "unsupported by Julia backend: reserved identifier `%s` "
                "cannot be used" % (token,),
            )
        if token in _UNSUPPORTED_CONSTANTS:
            raise _JuliaFailure(
                "ValueError",
                "unsupported by Julia backend: unknown constant `%s`; select "
                "SageMath in Settings for this operation." % (token,),
            )
        if token in _JULIA_KEYWORDS:
            raise _JuliaFailure(
                "ValueError",
                "unsupported by Julia backend: reserved keyword `%s` cannot "
                "be used; choose another name or select SageMath in Settings."
                % (token,),
            )
        if (
            token in _DANGEROUS_IDENTIFIERS
            or token in ALLOWED_FUNCTIONS
        ):
            raise _JuliaFailure(
                "ValueError",
                "unsupported by Julia backend: reserved identifier `%s` "
                "cannot be used as a variable; choose another name or select "
                "SageMath in Settings." % (token,),
            )
        if token in allowed_vars:
            continue
        raise _JuliaFailure(
            "ValueError",
            "unsupported by Julia backend: unknown identifier `%s`; assign "
            "it first or select SageMath in Settings for this operation."
            % (token,),
        )
    return code


def _encode_request(token, code, kind, name):
    encoded_name = base64.b64encode((name or "").encode("utf-8")).decode("ascii")
    encoded_code = base64.b64encode(code.encode("utf-8")).decode("ascii")
    kind_code = "A" if kind == "assignment" else "E"
    return "LCREQ\t%s\t%s\t%s\t%s" % (
        token,
        kind_code,
        encoded_name,
        encoded_code,
    )


_METHOD_ERROR_RE = re.compile(
    r"^MethodError: no method matching (\S+)\((.*)\)$"
)
_METHOD_ARG_TYPE_RE = re.compile(
    r"::((?:[^{},]|\{[^{}]*\})+)(?:,\s*|$)"
)


def _friendly_julia_type(raw):
    text = (raw or "").strip()
    if text.startswith("::"):
        text = text[2:]
    text = text.rsplit(".", 1)[-1]
    base = text.split("{", 1)[0]
    if base == "Rational":
        return "rational"
    if base == "Bool":
        return "boolean"
    if base in ("Integer", "Signed", "Unsigned", "BigInt") or base.startswith(
        ("Int", "UInt")
    ):
        return "integer"
    if base in (
        "AbstractFloat",
        "BigFloat",
        "Float16",
        "Float32",
        "Float64",
    ):
        return "floating-point number"
    if base == "Complex":
        return "complex number"
    if base == "Matrix":
        return "matrix"
    if base == "Vector":
        return "vector"
    if base == "Array":
        return "array"
    if base == "Tuple":
        return "tuple"
    if base == "String":
        return "string"
    if base == "Nothing":
        return "nothing"
    if base == "Missing":
        return "missing value"
    return base or "unknown"


def _is_julia_identifier(name):
    if not name:
        return False
    if not (name[0].isalpha() or name[0] == "_"):
        return False
    return all(ch.isalnum() or ch in "_!" for ch in name)


def _friendly_method_error(line):
    match = _METHOD_ERROR_RE.match(line)
    if match is None:
        return None
    name = match.group(1)
    inner = match.group(2)
    if _is_julia_identifier(name):
        subject = name
    else:
        subject = "operator %s" % (name,)
    types = [
        _friendly_julia_type(item.group(1))
        for item in _METHOD_ARG_TYPE_RE.finditer(inner)
    ]
    if not types:
        if subject.startswith("operator "):
            return "invalid arguments for %s" % (subject,)
        return "invalid arguments for %s" % (name,)
    if len(types) == 1:
        return "%s does not accept %s arguments" % (subject, types[0])
    return "%s does not accept arguments of type %s" % (
        subject,
        ", ".join(types),
    )


def _clean_julia_error(message):
    raw_lines = (message or "").splitlines()
    lines = []
    diagnostic = None
    for raw in raw_lines:
        line = raw.strip()
        if not line:
            continue
        if line.startswith("Stacktrace:") or line == "Stacktrace":
            break
        if line.startswith("Closest candidates are:"):
            break
        if line.startswith("ERROR: "):
            line = line[len("ERROR: ") :].strip()
            if not line:
                continue
        if line.startswith("# Error @"):
            continue
        if line.startswith("#") and "── " in line:
            diagnostic = line.split("── ", 1)[1].strip()
            continue
        if line.startswith("#"):
            continue
        if line.startswith("in expression starting at"):
            continue
        if line.startswith("LoadError: "):
            line = line[len("LoadError: ") :].strip()
            if not line:
                continue
        if re.match(r"^\[\d+\] ", line):
            continue
        if line.startswith("@ ") or line.startswith("top-level scope"):
            continue
        lines.append(line)
    if lines and lines[0].startswith("MethodError: no method matching "):
        friendly = _friendly_method_error(lines[0])
        if friendly is not None:
            return friendly
    if lines == ["ParseError:"] and diagnostic:
        return "syntax error: %s" % (diagnostic,)
    if lines and lines[0] in ("ParseError:", "syntax: ParseError:") and diagnostic:
        lines[0] = "syntax error: %s" % (diagnostic,)
    if not lines and diagnostic:
        return "syntax error: %s" % (diagnostic,)
    if not lines:
        fallback = (message or "").strip()
        return fallback or "evaluation failed"
    cleaned = lines[0]
    for line in lines[1:]:
        separator = " " if cleaned.endswith(":") else "; "
        cleaned = cleaned + separator + line
    return cleaned


def _normalize_integer_text(raw):
    value = (raw or "").strip()
    if value.startswith("+"):
        value = value[1:]
    if value in ("", "-0", "+0", "0"):
        return "0"
    if value.startswith("-"):
        digits = value[1:].lstrip("0") or "0"
        return "0" if digits == "0" else "-" + digits
    digits = value.lstrip("0") or "0"
    return digits


def _normalize_float_text(raw):
    value = (raw or "").strip()
    if value in ("NaN", "nan"):
        return "NaN"
    if value in ("Inf", "+Inf", "inf", "+inf"):
        return "Inf"
    if value in ("-Inf", "-inf"):
        return "-Inf"
    if value.startswith("+"):
        value = value[1:]
    exponent = None
    if "e" in value or "E" in value:
        lower = value.replace("E", "e")
        mantissa, exponent = lower.split("e", 1)
    else:
        mantissa = value
    if mantissa.endswith("."):
        mantissa = mantissa[:-1]
    if mantissa.endswith(".0"):
        mantissa = mantissa[:-2]
    if mantissa in ("-0", "-0.", "0", "-", ""):
        mantissa = "0"
    if exponent is not None:
        return "%se%s" % (mantissa, exponent)
    return mantissa


def _latex_real(text):
    value = _normalize_float_text(text) if _is_number(text) else text.strip()
    if value in ("true", "false"):
        return "\\mathrm{%s}" % (value,)
    if value == "Inf":
        return "\\infty"
    if value == "-Inf":
        return "-\\infty"
    if value == "NaN":
        return "\\mathrm{NaN}"
    match = _SCI_RE.fullmatch(value)
    if match:
        return "%s \\times 10^{%d}" % (match.group(1), int(match.group(2)))
    return value


def _is_number(text):
    return bool(_NUMBER_RE.fullmatch((text or "").strip()))


def _envelope_scalar_text(envelope):
    if not isinstance(envelope, dict):
        raise _JuliaFailure("JuliaError", "Julia error: malformed result envelope")
    kind = envelope.get("t")
    if kind == "int":
        return _normalize_integer_text(str(envelope.get("v", "")))
    if kind == "rat":
        numerator = _normalize_integer_text(str(envelope.get("n", "")))
        denominator = _normalize_integer_text(str(envelope.get("d", "")))
        if denominator == "0":
            raise _JuliaFailure("JuliaError", "Julia error: malformed rational result")
        if denominator.startswith("-"):
            numerator = _normalize_integer_text("-" + numerator)
            denominator = denominator[1:]
        if numerator == "0":
            return "0"
        if denominator == "1":
            return numerator
        return "%s/%s" % (numerator, denominator)
    if kind == "float":
        return _normalize_float_text(str(envelope.get("v", "")))
    if kind == "bool":
        return "true" if envelope.get("v") is True else "false"
    if kind == "symbol":
        symbol = str(envelope.get("v", ""))
        if symbol == "pi":
            return "3.141592653589793"
        return symbol
    return None


def _format_scalar(envelope):
    if not isinstance(envelope, dict):
        raise _JuliaFailure("JuliaError", "Julia error: malformed result envelope")
    kind = envelope.get("t")
    if kind == "complex":
        return _format_complex(
            envelope.get("re"), envelope.get("im")
        )
    text = _envelope_scalar_text(envelope)
    if text is None:
        raise _JuliaFailure(
            "JuliaError", "Julia error: unsupported result envelope type"
        )
    if kind == "symbol" and str(envelope.get("v", "")) == "pi":
        return text, "\\pi"
    if kind == "bool":
        return text, "\\mathrm{%s}" % (text,)
    if kind == "float":
        return text, _latex_real(text)
    if kind == "rat":
        if "/" in text:
            numerator, denominator = text.split("/", 1)
            if numerator.startswith("-"):
                return text, "-\\frac{%s}{%s}" % (numerator[1:], denominator)
            return text, "\\frac{%s}{%s}" % (numerator, denominator)
        return text, text
    if kind == "int":
        return text, text
    return text, _latex_real(text)


def _component_envelope(envelope):
    if isinstance(envelope, dict) and envelope.get("t") == "bool":
        return {
            "t": "int",
            "v": "1" if envelope.get("v") is True else "0",
        }
    return envelope


def _zero_or_one(envelope):
    text = _envelope_scalar_text(_component_envelope(envelope))
    if text in ("0", "-0"):
        return "zero"
    if text == "1":
        return "one"
    if text == "-1":
        return "neg_one"
    return None


def _imag_term_text(text, latex):
    if "/" in text:
        return "(%s)i" % (text,), "%si" % (latex,)
    if text in ("Inf", "NaN"):
        return "%s i" % (text,), "%s i" % (latex,)
    return "%si" % (text,), "%si" % (latex,)


def _imag_parts(envelope):
    text, latex = _format_scalar(_component_envelope(envelope))
    if text == "1":
        return "i", "i"
    if text == "-1":
        return "-i", "-i"
    if text.startswith("-"):
        positive_text = text[1:]
        positive_latex = latex[1:] if latex.startswith("-") else latex
        term_text, term_latex = _imag_term_text(positive_text, positive_latex)
        return "-" + term_text, "-" + term_latex
    return _imag_term_text(text, latex)


def _format_complex(real_envelope, imag_envelope):
    real_envelope = _component_envelope(real_envelope)
    imag_envelope = _component_envelope(imag_envelope)
    real_kind = _zero_or_one(real_envelope)
    imag_kind = _zero_or_one(imag_envelope)
    real_text, real_latex = _format_scalar(real_envelope)
    if imag_kind == "zero":
        return real_text, real_latex
    imag_text, imag_latex = _imag_parts(imag_envelope)
    if real_kind == "zero":
        return imag_text, imag_latex
    if imag_text.startswith("-"):
        return (
            "%s - %s" % (real_text, imag_text[1:]),
            "%s - %s" % (real_latex, imag_latex[1:]),
        )
    return (
        "%s + %s" % (real_text, imag_text),
        "%s + %s" % (real_latex, imag_latex),
    )


def _format_julia_value(envelope):
    if not isinstance(envelope, dict):
        raise _JuliaFailure(
            "JuliaError", "Julia error: malformed result envelope"
        )
    kind = envelope.get("t")
    if kind == "vector":
        items = envelope.get("v")
        if not isinstance(items, list):
            raise _JuliaFailure(
                "JuliaError", "Julia error: malformed vector result"
            )
        if not items:
            return "[]", "\\begin{pmatrix} \\end{pmatrix}"
        texts = []
        latexs = []
        for item in items:
            text, latex = _format_julia_value(item)
            texts.append(text)
            latexs.append(latex if latex is not None else text)
        return (
            "[" + ", ".join(texts) + "]",
            "\\begin{pmatrix} " + " \\\\ ".join(latexs) + " \\end{pmatrix}",
        )
    if kind == "matrix":
        rows = envelope.get("rows")
        if not isinstance(rows, list):
            raise _JuliaFailure(
                "JuliaError", "Julia error: malformed matrix result"
            )
        if not rows:
            return "[]", "\\begin{pmatrix} \\end{pmatrix}"
        column_count = None
        for row in rows:
            if not isinstance(row, list):
                raise _JuliaFailure(
                    "JuliaError", "Julia error: malformed matrix result"
                )
            if column_count is None:
                column_count = len(row)
            elif len(row) != column_count:
                raise _JuliaFailure(
                    "JuliaError", "Julia error: malformed matrix result"
                )
        if column_count == 0:
            return "[]", "\\begin{pmatrix} \\end{pmatrix}"
        row_texts = []
        row_latexs = []
        for row in rows:
            cell_texts = []
            cell_latexs = []
            for cell in row:
                text, latex = _format_julia_value(cell)
                cell_texts.append(text)
                cell_latexs.append(latex if latex is not None else text)
            row_texts.append(", ".join(cell_texts))
            row_latexs.append(" & ".join(cell_latexs))
        return (
            "[" + "; ".join(row_texts) + "]",
            "\\begin{pmatrix} "
            + " \\\\ ".join(row_latexs)
            + " \\end{pmatrix}",
        )
    return _format_scalar(envelope)


def _run_request(proc, token, code, kind, name, timeout):
    deadline = time.monotonic() + timeout
    proc.send(_encode_request(token, code, kind, name))
    prefix = _MARKER_PREFIX + "RESP|" + token + "|"
    while True:
        if _SHUTDOWN.is_set():
            raise _ShutdownRequested()
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise _JuliaTimeout()
        try:
            line = proc.read_line(min(remaining, 0.05))
        except _JuliaTimeout:
            continue
        if line is None:
            raise _JuliaDied("Julia process closed output")
        stripped = line.rstrip("\r\n").strip()
        if not stripped.startswith(prefix):
            continue
        rest = stripped[len(prefix) :]
        parts = rest.split("|")
        if len(parts) == 2 and parts[0] == "OK":
            try:
                payload_raw = base64.b64decode(parts[1]).decode("utf-8")
                envelope = json.loads(payload_raw)
            except Exception:
                raise _JuliaFailure(
                    "JuliaError", "malformed result envelope from Julia process"
                )
            if not isinstance(envelope, dict):
                raise _JuliaFailure(
                    "JuliaError", "malformed result envelope from Julia process"
                )
            return envelope
        if len(parts) == 3 and parts[0] == "ERR":
            try:
                kind_text = base64.b64decode(parts[1]).decode("utf-8")
                message_text = base64.b64decode(parts[2]).decode("utf-8")
            except Exception:
                raise _JuliaFailure(
                    "JuliaError", "malformed error envelope from Julia process"
                )
            cleaned = _clean_julia_error(message_text)
            if kind_text == "ValueError":
                raise _JuliaFailure("ValueError", cleaned)
            raise _JuliaFailure("JuliaError", cleaned)
        raise _JuliaFailure(
            "JuliaError", "malformed response framing from Julia process"
        )


class _JuliaProcess:
    def __init__(self, executable, env, cwd, driver_path):
        self.executable = executable
        self.env = env
        self.cwd = cwd
        self.driver_path = driver_path
        self.proc = None
        self._lines = queue.Queue()
        self._stderr_lines = []
        self._stderr_lock = threading.Lock()

    def start(self):
        self.proc = subprocess.Popen(
            [self.executable] + _JULIA_FLAGS + [self.driver_path],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
            env=self.env,
            cwd=self.cwd,
            preexec_fn=_child_preexec,
        )
        threading.Thread(
            target=self._read_stdout,
            args=(self.proc.stdout,),
            name="localcas-julia-stdout",
            daemon=True,
        ).start()
        threading.Thread(
            target=self._read_stderr,
            args=(self.proc.stderr,),
            name="localcas-julia-stderr",
            daemon=True,
        ).start()

    def _read_stdout(self, stream):
        try:
            for line in stream:
                self._lines.put(line.rstrip("\r\n"))
        except Exception:
            pass
        finally:
            self._lines.put(None)

    def _read_stderr(self, stream):
        try:
            for line in stream:
                with self._stderr_lock:
                    self._stderr_lines.append(line.rstrip("\r\n"))
        except Exception:
            pass

    def send(self, line):
        proc = self.proc
        if proc is None or proc.poll() is not None:
            raise _JuliaDied("Julia process is not running")
        try:
            proc.stdin.write(line + "\n")
            proc.stdin.flush()
        except Exception as exc:
            raise _JuliaDied("Julia process closed input: %s" % (exc,))

    def read_line(self, timeout):
        try:
            return self._lines.get(timeout=timeout)
        except queue.Empty:
            raise _JuliaTimeout()

    def stderr_text(self):
        with self._stderr_lock:
            return "\n".join(self._stderr_lines)

    def close(self):
        proc = self.proc
        self.proc = None
        if proc is None:
            return
        try:
            if proc.stdin is not None:
                proc.stdin.close()
        except Exception:
            pass
        try:
            proc.wait(timeout=0.5)
            return
        except Exception:
            pass
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        except Exception:
            try:
                proc.terminate()
            except Exception:
                pass
        try:
            proc.wait(timeout=0.5)
            return
        except Exception:
            pass
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
        except Exception:
            try:
                proc.kill()
            except Exception:
                pass
        try:
            proc.wait(timeout=0.5)
        except Exception:
            pass


class _JuliaSession:
    def __init__(self, executable, env, driver_path=None):
        self.executable = executable
        self.env = env
        self.driver_path = driver_path
        self.process = None
        self.history = []
        self._counter = 0

    def _startup_timeout(self):
        return max(_STARTUP_TIMEOUT_SECS, _timeout_ms() / 1000.0)

    def _wait_for_ready(self, proc, timeout):
        deadline = time.monotonic() + timeout
        while True:
            if _SHUTDOWN.is_set():
                raise _ShutdownRequested()
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise _JuliaTimeout()
            try:
                line = proc.read_line(min(remaining, 0.05))
            except _JuliaTimeout:
                continue
            if line is None:
                detail = proc.stderr_text().strip() if hasattr(proc, "stderr_text") else ""
                if detail:
                    raise _JuliaDied(
                        "failed to start Julia session: %s" % (detail,)
                    )
                raise _JuliaDied("Julia process closed output")
            if line.strip().startswith("@@LC|READY|"):
                return

    def _spawn_process(self):
        driver_path = self.driver_path or _DRIVER_PATH
        proc = _JuliaProcess(
            self.executable, self.env, _WORK_DIR, driver_path
        )
        proc.start()
        try:
            self._wait_for_ready(proc, self._startup_timeout())
        except Exception:
            proc.close()
            raise
        return proc

    def start(self):
        self.process = self._spawn_process()

    def _next_token(self, request_id):
        self._counter += 1
        token = "M%d_%d" % (self._counter, request_id)
        if not _REQUEST_TOKEN_RE.fullmatch(token):
            token = "M%d" % (self._counter,)
        return token

    def record_assignment(self, name, code):
        self.history.append((name, code))

    def _replay_assignment(self, proc, name, code):
        token = self._next_token(0)
        timeout = max(2.0, _timeout_ms() / 1000.0)
        try:
            _run_request(proc, token, code, "assignment", name, timeout)
        except _JuliaTimeout:
            raise _JuliaFailure(
                "ReplayError",
                "Julia error: replay of assignment `%s = %s` timed out "
                "after %d ms" % (name, code, int(timeout * 1000)),
            )
        except _JuliaDied as exc:
            raise _JuliaFailure(
                "ReplayError",
                "Julia error: Julia process closed while replaying "
                "assignment `%s = %s`: %s" % (name, code, exc),
            )
        except _JuliaFailure as exc:
            raise _JuliaFailure(
                "ReplayError",
                "Julia error: failed to replay assignment `%s = %s`: %s"
                % (name, code, exc.message),
            )

    def _restart_after_failure(self):
        old = self.process
        self.process = None
        if old is not None:
            old.close()
        had_history = bool(self.history)
        try:
            proc = self._spawn_process()
            self.process = proc
            for name, code in list(self.history):
                self._replay_assignment(proc, name, code)
            return None
        except _ShutdownRequested:
            raise
        except Exception as exc:
            if self.process is not None:
                self.process.close()
                self.process = None
            detail = str(exc) or type(exc).__name__
            if not had_history:
                return detail
            self.history = []
            try:
                proc = self._spawn_process()
                self.process = proc
                return "%s; Julia was restarted with a clean session" % (detail,)
            except _ShutdownRequested:
                raise
            except Exception as fresh_exc:
                return "%s; failed to start a clean Julia process: %s" % (
                    detail,
                    fresh_exc,
                )

    def _ensure_process(self):
        if self.process is None:
            err = self._restart_after_failure()
            if err is not None:
                raise _JuliaFailure(
                    "JuliaError",
                    "Julia error: failed to start Julia process "
                    "with session replay: %s" % (err,),
                )
        return self.process

    def evaluate(self, code, kind, name, request_id):
        proc = self._ensure_process()
        timeout_ms = _timeout_ms()
        token = self._next_token(request_id)
        try:
            return _run_request(
                proc, token, code, kind, name, timeout_ms / 1000.0
            )
        except _JuliaFailure as exc:
            if exc.kind == "ValueError":
                raise
            raise _JuliaFailure(
                "JuliaError", "Julia error: %s" % (exc.message,)
            )
        except _JuliaTimeout:
            restart_err = self._restart_after_failure()
            if restart_err is not None:
                raise _JuliaFailure(
                    "Timeout",
                    "Julia error: evaluation timed out after %d ms; "
                    "Julia failed to restart with session replay: %s"
                    % (timeout_ms, restart_err),
                )
            raise _JuliaFailure(
                "Timeout",
                "Julia error: evaluation timed out after %d ms; Julia "
                "was restarted and session assignments were replayed."
                % (timeout_ms,),
            )
        except _JuliaDied as exc:
            restart_err = self._restart_after_failure()
            if restart_err is not None:
                raise _JuliaFailure(
                    "JuliaError",
                    "Julia error: Julia process exited unexpectedly and "
                    "failed to restart with session replay: %s"
                    % (restart_err,),
                )
            raise _JuliaFailure(
                "JuliaError",
                "Julia error: Julia process exited unexpectedly (%s); "
                "Julia was restarted and session assignments were replayed."
                % (exc,),
            )

    def close(self):
        proc = self.process
        self.process = None
        if proc is not None:
            proc.close()


def _handle_evaluation(session, request):
    raw_id = request.get("id")
    request_id = (
        raw_id if isinstance(raw_id, int) and not isinstance(raw_id, bool) else 0
    )
    kind = request.get("kind")
    code = request.get("code")
    name = request.get("name")
    replay_raw = request.get("replay", False)
    if not isinstance(replay_raw, bool):
        return _error_result(
            request_id, "ValueError", "request replay flag must be a boolean"
        )
    replay = replay_raw

    if replay and kind not in ("expression", "assignment"):
        return _error_result(
            request_id,
            "UnsupportedCapability",
            _unsupported_message("unknown constructs"),
        )
    if kind in ("plot", "raw"):
        feature = "plots" if kind == "plot" else "raw backend code"
        return _error_result(
            request_id,
            "UnsupportedCapability",
            _unsupported_message(feature),
        )
    if kind not in ("expression", "assignment"):
        return _error_result(
            request_id,
            "UnsupportedCapability",
            _unsupported_message("unknown constructs"),
        )
    try:
        session_vars = [
            assigned_name
            for assigned_name, _ in getattr(session, "history", [])
        ]
        _validate_code(code, session_vars)
        if kind == "assignment":
            _validate_assignment_name(name)
        envelope = session.evaluate(code, kind, name, request_id)
        text, latex = _format_julia_value(envelope)
        if kind == "assignment":
            text = "%s = %s" % (name, text)
            if latex is not None:
                latex = "%s = %s" % (name, latex)
            session.record_assignment(name, code)
    except _JuliaFailure as exc:
        return _error_result(request_id, exc.kind, exc.message)
    except Exception as exc:
        return _error_result(request_id, type(exc).__name__, str(exc))
    response = _base_result(request_id)
    response["ok"] = True
    response["text"] = text
    response["latex"] = latex
    return response


def _write_response(response):
    _PROTO_OUT.write(json.dumps(response) + "\n")
    _PROTO_OUT.flush()


def _handle_signal(_signum, _frame):
    session = _ACTIVE_SESSION
    try:
        # Remove the temp driver directory before a slow child shutdown can
        # race a supervisor kill and leave it behind.
        _cleanup_worker_env()
        if session is not None:
            try:
                session.close()
            except Exception:
                pass
    finally:
        os._exit(0)


def _stdin_reader(lines):
    try:
        while True:
            line = sys.stdin.readline()
            if not line:
                break
            lines.put(line)
    except Exception:
        pass
    finally:
        if _EVAL_ACTIVE:
            _SHUTDOWN.set()
        lines.put(None)


def main():
    global _EVAL_ACTIVE, _ACTIVE_SESSION
    _set_pdeathsig()
    _setup_worker_env()
    try:
        signal.signal(signal.SIGTERM, _handle_signal)
        signal.signal(signal.SIGINT, _handle_signal)
    except Exception:
        pass
    executable = _julia_executable()
    version = _detect_julia_version(executable)
    session = _JuliaSession(executable, _WORK_ENV, _DRIVER_PATH)
    _ACTIVE_SESSION = session
    try:
        session.start()
    except Exception as exc:
        sys.stderr.write(
            "failed to start Julia worker process: %s\n" % (exc,)
        )
        sys.stderr.flush()
        session.close()
        _ACTIVE_SESSION = None
        _cleanup_worker_env()
        return 1
    requests = queue.Queue()
    threading.Thread(
        target=_stdin_reader,
        args=(requests,),
        name="localcas-julia-stdin",
        daemon=True,
    ).start()
    try:
        while True:
            line = requests.get()
            if line is None:
                break
            line = line.strip()
            if not line:
                continue
            request_id = 0
            try:
                request = json.loads(line)
                if not isinstance(request, dict):
                    raise ValueError("request must be a JSON object")
                raw_id = request.get("id")
                if isinstance(raw_id, int) and not isinstance(raw_id, bool):
                    request_id = raw_id
                request_type = request.get("type")
                if request_type == "ping":
                    _write_response(
                        {
                            "type": "pong",
                            "id": request_id,
                            "sage_version": version,
                        }
                    )
                elif request_type == "eval":
                    _EVAL_ACTIVE = True
                    try:
                        response = _handle_evaluation(session, request)
                    finally:
                        _EVAL_ACTIVE = False
                    response["id"] = request_id
                    _write_response(response)
                elif request_type == "constants":
                    _write_response(_constants_response(request_id))
                else:
                    raise ValueError(
                        "unknown request type: %r" % (request_type,)
                    )
            except (_ShutdownRequested, BrokenPipeError, KeyboardInterrupt):
                raise
            except Exception as exc:
                _write_response(
                    _error_result(request_id, type(exc).__name__, str(exc))
                )
    except (_ShutdownRequested, BrokenPipeError, KeyboardInterrupt):
        pass
    finally:
        _SHUTDOWN.set()
        # Clean the temp driver directory before closing a possibly busy
        # child: supervisors may kill the proxy after a 500 ms grace period.
        _cleanup_worker_env()
        session.close()
        _ACTIVE_SESSION = None
    return 0


if __name__ == "__main__":
    sys.exit(main())
