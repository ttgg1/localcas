pub mod interpreter;
pub mod protocol;
pub mod supervisor;

pub use interpreter::{discover_interpreter, spawn_worker, Interpreter, WORKER_SCRIPT};
pub use protocol::{ConstantEntry, ErrorInfo, EvalKind, Request, Response};
pub use supervisor::{BridgeEvent, BridgeHandle, BridgeResult, BridgeStatus, EvalRequest};
