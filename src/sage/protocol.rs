//! Sage-compatible re-exports of the backend-neutral JSON-lines protocol.
pub use crate::cas::protocol::{ConstantEntry, ErrorInfo, EvalKind, Request, Response};

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
