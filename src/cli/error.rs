//! Shared CLI error, exit-code, and JSON error envelope types.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Process exit codes shared by all localcas CLI commands.
pub const EXIT_OK: i32 = 0;
/// Evaluation/check operation failure (parse, unsupported, backend, timeout,
/// cancelled).
pub const EXIT_FAILURE: i32 = 1;
/// Usage error, invalid arguments, or unknown backend.
pub const EXIT_USAGE: i32 = 2;
/// Backend unavailable (discovery probe, spawn, or startup Ready failure).
pub const EXIT_BACKEND_UNAVAILABLE: i32 = 3;

/// Stable error kinds shared by one-shot `--json` envelopes and the stdio
/// protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CliErrorKind {
    Parse,
    Unsupported,
    Backend,
    Timeout,
    Oversized,
    Cancelled,
    Protocol,
}

impl CliErrorKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Unsupported => "unsupported",
            Self::Backend => "backend",
            Self::Timeout => "timeout",
            Self::Oversized => "oversized",
            Self::Cancelled => "cancelled",
            Self::Protocol => "protocol",
        }
    }
}

impl fmt::Display for CliErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One user-visible CLI/protocol error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliError {
    pub kind: CliErrorKind,
    pub message: String,
}

impl CliError {
    pub fn new(kind: CliErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn parse(message: impl Into<String>) -> Self {
        Self::new(CliErrorKind::Parse, message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(CliErrorKind::Unsupported, message)
    }

    pub fn backend(message: impl Into<String>) -> Self {
        Self::new(CliErrorKind::Backend, message)
    }

    pub fn timeout(message: impl Into<String>) -> Self {
        Self::new(CliErrorKind::Timeout, message)
    }

    pub fn cancelled(message: impl Into<String>) -> Self {
        Self::new(CliErrorKind::Cancelled, message)
    }

    pub fn protocol(message: impl Into<String>) -> Self {
        Self::new(CliErrorKind::Protocol, message)
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)
    }
}

/// Error paired with the process exit code it should produce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliFailure {
    pub error: CliError,
    pub exit_code: i32,
}

impl CliFailure {
    pub fn new(error: CliError, exit_code: i32) -> Self {
        Self { error, exit_code }
    }

    pub fn usage(error: CliError) -> Self {
        Self::new(error, EXIT_USAGE)
    }

    pub fn operation(error: CliError) -> Self {
        Self::new(error, EXIT_FAILURE)
    }

    pub fn backend_unavailable(message: impl Into<String>) -> Self {
        Self::new(CliError::backend(message), EXIT_BACKEND_UNAVAILABLE)
    }
}
