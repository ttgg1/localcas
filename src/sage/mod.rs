pub mod interpreter;
pub mod protocol;

pub use interpreter::{discover_interpreter, spawn_worker, Interpreter, WORKER_SCRIPT};
pub use protocol::{ErrorInfo, EvalKind, Request, Response};
