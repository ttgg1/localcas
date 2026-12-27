pub mod interpreter;
pub mod protocol;
pub mod supervisor;

pub use crate::cas::{
    BackendEvent as BridgeEvent, BackendHandle as BridgeHandle, BackendRequest as EvalRequest,
    BackendResult as BridgeResult, BackendStatus as BridgeStatus,
};
pub use interpreter::{discover_interpreter, spawn_worker, Interpreter, WORKER_SCRIPT};
pub use protocol::{ConstantEntry, ErrorInfo, EvalKind, Request, Response};
