use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::cas::PlotStyle;
use crate::plot::{default_plot_var, PlotData, PlotPoint, PlotSeries};

fn is_false(value: &bool) -> bool {
    !*value
}

/// Stable wire representation of one structured plot series.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotSeriesWire {
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub expression: String,
    pub points: Vec<[f64; 2]>,
}

/// Stable wire representation of structured plot data in worker responses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotDataWire {
    #[serde(default = "default_plot_var")]
    pub var: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_range: Option<[f64; 2]>,
    #[serde(default)]
    pub series: Vec<PlotSeriesWire>,
}

impl PlotDataWire {
    pub fn from_model(data: &PlotData) -> Self {
        Self {
            var: data.var.clone(),
            x_range: data.x_range,
            series: data
                .series
                .iter()
                .map(|series| PlotSeriesWire {
                    label: series.label.clone(),
                    expression: series.expression.clone(),
                    points: series
                        .points
                        .iter()
                        .map(|point| point.into_array())
                        .collect(),
                })
                .collect(),
        }
    }

    /// Convert wire data into the validated pure model, sanitizing and capping
    /// untrusted worker output. Returns `None` when nothing usable remains.
    pub fn into_model(self) -> Option<PlotData> {
        PlotData::new(
            self.var,
            self.x_range,
            self.series
                .into_iter()
                .map(|series| {
                    PlotSeries::new(
                        series.label,
                        series.expression,
                        series
                            .points
                            .into_iter()
                            .filter_map(PlotPoint::from_array)
                            .collect(),
                    )
                })
                .collect(),
        )
        .normalized()
    }
}

impl From<&PlotData> for PlotDataWire {
    fn from(data: &PlotData) -> Self {
        Self::from_model(data)
    }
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
        /// Optional plot parameter overrides applied only in the plot's
        /// isolated evaluation scope; older workers ignore unknown keys.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plot_params: Option<BTreeMap<String, f64>>,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
        /// Optional structured plot result; omitted by legacy/custom workers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plot_data: Option<PlotDataWire>,
        /// Optional structured function inspection payload emitted by
        /// workers that implement the inspect helper.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        inspect_data: Option<Box<crate::inspect::InspectWire>>,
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
