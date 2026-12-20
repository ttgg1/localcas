use serde::{Deserialize, Serialize};

use crate::app::scheme::PlotStyle;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorInfo {
    pub kind: String,
    pub message: String,
}

/// One runtime SciPy physical constant entry in the constants catalog wire
/// response. All value/unit/uncertainty strings come from runtime SciPy calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstantEntry {
    pub name: String,
    pub title: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub scipy_key: String,
    pub value: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub uncertainty: String,
    #[serde(default)]
    pub relative_uncertainty: String,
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
        /// Internal restart/replay flag: replay requests run in strict
        /// namespace mode (no auto-created symbolic variables) and must not
        /// alter user-visible state.
        #[serde(default, skip_serializing_if = "is_false")]
        replay: bool,
    },
    Constants {
        id: u64,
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
    Constants {
        id: u64,
        ok: bool,
        available: bool,
        #[serde(default)]
        codata: Option<String>,
        #[serde(default)]
        entries: Vec<ConstantEntry>,
        #[serde(default)]
        error: Option<ErrorInfo>,
    },
}

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
