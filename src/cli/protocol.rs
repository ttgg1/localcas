//! Protocol v1 types, strict line decoding, bounded reading, and bounded
//! response encoding for `localcas serve --stdio`.
//!
//! The protocol is newline-delimited UTF-8 JSON: exactly one JSON object per
//! line. Request lines are strictly validated and capped at
//! [`REQUEST_LINE_CAP_BYTES`]; responses are capped at the configured
//! `--max-output-bytes` value by replacing an oversized response with a
//! bounded `oversized` error correlated to the same request id.

use std::io::{self, BufRead};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use serde::Serialize;
use serde_json::{Map, Value};

use super::error::{CliError, CliErrorKind};

/// Protocol version accepted by `hello` and reported by `ready`.
pub const PROTOCOL_VERSION: u32 = 1;
/// Fixed maximum request line length in bytes (excluding the newline).
pub const REQUEST_LINE_CAP_BYTES: usize = 1_048_576;
/// Default maximum response line length in bytes (including the newline).
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 1_048_576;
/// Minimum allowed `--max-output-bytes` value. Must be large enough for the
/// handshake `ready` response (and identical `capabilities` response) with the
/// serialized capability set; 256 bytes is too small for that envelope.
pub const MIN_MAX_OUTPUT_BYTES: usize = 1024;
/// Request ids must be strictly less than this value so they never collide
/// with the worker supervisor's internal id (`u64::MAX`).
pub const MAX_REQUEST_ID_EXCLUSIVE: u64 = u64::MAX;

/// One strictly decoded protocol request.
#[derive(Debug, Clone, PartialEq)]
pub struct ProtocolRequest {
    pub id: u64,
    pub method: String,
    pub params: Map<String, Value>,
}

/// Decoding/validation failure for one input line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    /// Correlated request id when a valid id could be extracted.
    pub id: Option<u64>,
    pub message: String,
}

impl DecodeError {
    pub fn into_cli_error(self) -> CliError {
        CliError::protocol(self.message)
    }
}

fn id_error(message: impl Into<String>) -> DecodeError {
    DecodeError {
        id: None,
        message: message.into(),
    }
}

fn request_error(id: u64, message: impl Into<String>) -> DecodeError {
    DecodeError {
        id: Some(id),
        message: message.into(),
    }
}

/// Strictly decode one request line (without trailing newline).
///
/// Valid input is a UTF-8 JSON object with an integer `id` `< u64::MAX`, a
/// string `method`, and an optional object `params` (default `{}`). Unknown
/// top-level fields and wrong field types are rejected as protocol errors.
pub fn decode_request_line(line: &[u8]) -> Result<ProtocolRequest, DecodeError> {
    let text =
        std::str::from_utf8(line).map_err(|_| id_error("request line is not valid UTF-8"))?;
    let value: Value =
        serde_json::from_str(text).map_err(|err| id_error(format!("malformed JSON: {err}")))?;
    let Value::Object(object) = value else {
        return Err(id_error("request must be a JSON object"));
    };

    let id = match object.get("id") {
        Some(Value::Number(number)) => match number.as_u64() {
            Some(id) if id < MAX_REQUEST_ID_EXCLUSIVE => id,
            Some(_) => {
                return Err(id_error(format!(
                    "`id` must be an integer less than {MAX_REQUEST_ID_EXCLUSIVE}"
                )));
            }
            None => {
                return Err(id_error(format!(
                    "`id` must be an integer in 0..{MAX_REQUEST_ID_EXCLUSIVE}"
                )));
            }
        },
        Some(_) => {
            return Err(id_error(format!(
                "`id` must be an integer less than {MAX_REQUEST_ID_EXCLUSIVE}"
            )));
        }
        None => return Err(id_error("missing required `id` field")),
    };

    for key in object.keys() {
        if !matches!(key.as_str(), "id" | "method" | "params") {
            return Err(request_error(id, format!("unknown request field `{key}`")));
        }
    }

    let method = match object.get("method") {
        Some(Value::String(method)) => method.clone(),
        Some(_) => return Err(request_error(id, "`method` must be a string")),
        None => return Err(request_error(id, "missing required `method` field")),
    };

    let params = match object.get("params") {
        None => Map::new(),
        Some(Value::Object(params)) => params.clone(),
        Some(_) => return Err(request_error(id, "`params` must be a JSON object")),
    };

    Ok(ProtocolRequest { id, method, params })
}

#[derive(Debug, Serialize)]
struct SuccessEnvelope<'a> {
    id: u64,
    ok: bool,
    result: &'a Value,
}

#[derive(Debug, Serialize)]
struct ErrorEnvelope<'a> {
    id: Option<u64>,
    ok: bool,
    error: &'a CliError,
}

fn serialize_line<T: Serialize>(value: &T) -> Vec<u8> {
    let mut line = serde_json::to_vec(value).unwrap_or_default();
    line.push(b'\n');
    line
}

fn serialize_error_line(id: Option<u64>, kind: CliErrorKind, message: &str) -> Vec<u8> {
    let error = CliError::new(kind, message);
    serialize_line(&ErrorEnvelope {
        id,
        ok: false,
        error: &error,
    })
}

fn oversized_line(id: Option<u64>, cap: usize) -> Vec<u8> {
    let message = format!("response exceeded maximum output size of {cap} bytes");
    let line = serialize_error_line(id, CliErrorKind::Oversized, &message);
    if line.len() <= cap {
        return line;
    }
    let short = serialize_error_line(id, CliErrorKind::Oversized, "response too large");
    if short.len() <= cap {
        return short;
    }
    // The documented minimum cap is 1024 bytes, well above this envelope, but
    // keep the helper bounded even if called with an unusually small cap.
    serialize_error_line(id, CliErrorKind::Oversized, "oversized")
}

/// Encode a successful response line, enforcing `max_output_bytes` (including
/// the trailing newline). An oversized response becomes a bounded `oversized`
/// error correlated to `id`.
pub fn encode_success_line(id: u64, result: &Value, max_output_bytes: usize) -> Vec<u8> {
    let envelope = SuccessEnvelope {
        id,
        ok: true,
        result,
    };
    let line = serialize_line(&envelope);
    if line.len() <= max_output_bytes {
        line
    } else {
        oversized_line(Some(id), max_output_bytes)
    }
}

/// Encode an error response line, enforcing `max_output_bytes` (including the
/// trailing newline). Too-long error messages are truncated while preserving
/// the error kind; if even that does not fit, a bounded `oversized` error is
/// returned.
pub fn encode_error_line(id: Option<u64>, error: &CliError, max_output_bytes: usize) -> Vec<u8> {
    let envelope = ErrorEnvelope {
        id,
        ok: false,
        error,
    };
    let line = serialize_line(&envelope);
    if line.len() <= max_output_bytes {
        return line;
    }

    let mut limit = error.message.len();
    loop {
        let message = truncate_utf8(&error.message, limit);
        let line = serialize_error_line(id, error.kind, &message);
        if line.len() <= max_output_bytes {
            return line;
        }
        if limit == 0 {
            return oversized_line(id, max_output_bytes);
        }
        limit /= 2;
    }
}

fn truncate_utf8(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    let mut end = 0;
    for (index, ch) in text.char_indices() {
        let next = index + ch.len_utf8();
        if next > max_bytes {
            break;
        }
        end = next;
    }
    text[..end].to_string()
}

/// Result of reading one bounded line from a byte stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineRead {
    Line(Vec<u8>),
    Oversized,
    Eof,
}

/// Read one newline-delimited line with a hard content cap.
///
/// Uses `BufRead::fill_buf`/`consume` so an oversized line is discarded through
/// the next newline without buffering more than `max_line_bytes` bytes. A
/// trailing `\r` before `\n` is stripped.
pub fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    max_line_bytes: usize,
) -> io::Result<LineRead> {
    let mut buffer = Vec::new();
    let mut oversized = false;
    let mut saw_bytes = false;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            if !saw_bytes {
                return Ok(LineRead::Eof);
            }
            if oversized {
                return Ok(LineRead::Oversized);
            }
            if buffer.last() == Some(&b'\r') {
                buffer.pop();
            }
            return Ok(LineRead::Line(buffer));
        }
        saw_bytes = true;
        let newline = chunk.iter().position(|byte| *byte == b'\n');
        let take = newline.unwrap_or(chunk.len());
        if !oversized {
            if buffer.len().saturating_add(take) > max_line_bytes {
                oversized = true;
                buffer.clear();
            } else {
                buffer.extend_from_slice(&chunk[..take]);
            }
        }
        let consume = newline.map_or(chunk.len(), |position| position + 1);
        reader.consume(consume);
        if newline.is_some() {
            if oversized {
                return Ok(LineRead::Oversized);
            }
            if buffer.last() == Some(&b'\r') {
                buffer.pop();
            }
            return Ok(LineRead::Line(buffer));
        }
    }
}

/// Events produced by the stdin reader thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadEvent {
    Line(Vec<u8>),
    Oversized,
    Eof,
    Error(String),
}

/// Spawn the bounded stdin reader thread. The thread only reads stdin and
/// sends events over the returned channel; it never writes stdout.
pub fn spawn_stdin_reader(max_line_bytes: usize) -> Receiver<ReadEvent> {
    let (sender, receiver) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("localcas-serve-stdin".to_string())
        .spawn(move || {
            let stdin = io::stdin();
            let mut input = io::BufReader::new(stdin.lock());
            loop {
                let event = match read_bounded_line(&mut input, max_line_bytes) {
                    Ok(LineRead::Line(line)) => ReadEvent::Line(line),
                    Ok(LineRead::Oversized) => ReadEvent::Oversized,
                    Ok(LineRead::Eof) => ReadEvent::Eof,
                    Err(err) => ReadEvent::Error(err.to_string()),
                };
                let terminal = !matches!(event, ReadEvent::Line(_) | ReadEvent::Oversized);
                if sender.send(event).is_err() || terminal {
                    break;
                }
            }
        });
    receiver
}
