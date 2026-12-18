use serde::{Deserialize, Serialize};

use crate::app::scheme::PlotStyle;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorInfo {
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvalKind {
    Expression,
    Assignment,
    Plot,
    Raw,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Ping {
        id: u64,
    },
    Eval {
        id: u64,
        kind: EvalKind,
        code: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        plot_path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plot_style: Option<PlotStyle>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Pong {
        id: u64,
        sage_version: String,
    },
    Result {
        id: u64,
        ok: bool,
        #[serde(default)]
        latex: Option<String>,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        stdout: String,
        #[serde(default)]
        stderr: String,
        #[serde(default)]
        image_path: Option<String>,
        #[serde(default)]
        error: Option<ErrorInfo>,
    },
}
