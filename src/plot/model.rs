use serde::{Deserialize, Serialize};

/// Maximum number of series retained in one structured plot result.
pub const MAX_PLOT_SERIES: usize = 16;
/// Maximum number of finite points retained per plot series.
pub const MAX_PLOT_POINTS_PER_SERIES: usize = 20_000;

pub fn default_plot_var() -> String {
    "x".to_string()
}

/// One sampled finite `(x, y)` point in a plot series.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlotPoint {
    pub x: f64,
    pub y: f64,
}

impl PlotPoint {
    /// Build a point only when both coordinates are finite.
    pub fn new(x: f64, y: f64) -> Option<Self> {
        (x.is_finite() && y.is_finite()).then_some(Self { x, y })
    }

    pub fn from_array(point: [f64; 2]) -> Option<Self> {
        Self::new(point[0], point[1])
    }

    pub fn into_array(self) -> [f64; 2] {
        [self.x, self.y]
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// One labelled curve of sampled points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotSeries {
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub expression: String,
    pub points: Vec<PlotPoint>,
}

impl PlotSeries {
    pub fn new(
        label: impl Into<String>,
        expression: impl Into<String>,
        points: Vec<PlotPoint>,
    ) -> Self {
        Self {
            label: label.into(),
            expression: expression.into(),
            points,
        }
    }

    /// Filter non-finite points, sort by x, and cap the point count.
    /// Returns `None` when no finite point remains.
    pub fn normalized(mut self) -> Option<Self> {
        self.points.retain(|point| point.is_finite());
        if self.points.is_empty() {
            return None;
        }
        self.points
            .sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
        self.points = downsample_points(self.points, MAX_PLOT_POINTS_PER_SERIES);
        Some(self)
    }

    /// Strict validation of shape and numeric finiteness.
    pub fn validate(&self, index: usize) -> Result<(), PlotDataError> {
        if self.points.is_empty() {
            return Err(PlotDataError::EmptySeries { series: index });
        }
        if self.points.len() > MAX_PLOT_POINTS_PER_SERIES {
            return Err(PlotDataError::TooManyPoints {
                series: index,
                count: self.points.len(),
            });
        }
        for (point_index, point) in self.points.iter().copied().enumerate() {
            if !point.is_finite() {
                return Err(PlotDataError::NonFinitePoint {
                    series: index,
                    point: point_index,
                });
            }
        }
        Ok(())
    }
}

/// Structured plot result: plot variable, optional range, and finite series.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotData {
    #[serde(default = "default_plot_var")]
    pub var: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_range: Option<[f64; 2]>,
    #[serde(default)]
    pub series: Vec<PlotSeries>,
}

impl PlotData {
    pub fn new(var: impl Into<String>, x_range: Option<[f64; 2]>, series: Vec<PlotSeries>) -> Self {
        Self {
            var: var.into(),
            x_range,
            series,
        }
    }

    /// Sanitize wire/extracted data: normalize range, filter and cap series
    /// and points, and return `None` if no usable series remains.
    pub fn normalized(mut self) -> Option<Self> {
        self.var = self.var.trim().to_string();
        if self.var.is_empty() {
            self.var = default_plot_var();
        }
        self.x_range = self
            .x_range
            .filter(|range| range[0].is_finite() && range[1].is_finite())
            .map(|range| {
                if range[0] <= range[1] {
                    range
                } else {
                    [range[1], range[0]]
                }
            });
        self.series = self
            .series
            .into_iter()
            .filter_map(PlotSeries::normalized)
            .take(MAX_PLOT_SERIES)
            .collect();
        (!self.series.is_empty()).then_some(self)
    }

    /// Strict validation of range/series shape and finite point data.
    pub fn validate(&self) -> Result<(), PlotDataError> {
        if self.var.trim().is_empty() {
            return Err(PlotDataError::EmptyVar);
        }
        if let Some(range) = self.x_range {
            if !range[0].is_finite() || !range[1].is_finite() || range[0] > range[1] {
                return Err(PlotDataError::InvalidRange);
            }
        }
        if self.series.is_empty() {
            return Err(PlotDataError::NoSeries);
        }
        if self.series.len() > MAX_PLOT_SERIES {
            return Err(PlotDataError::TooManySeries {
                count: self.series.len(),
            });
        }
        for (index, series) in self.series.iter().enumerate() {
            series.validate(index)?;
        }
        Ok(())
    }

    pub fn point_count(&self) -> usize {
        self.series.iter().map(|series| series.points.len()).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlotDataError {
    EmptyVar,
    InvalidRange,
    NoSeries,
    TooManySeries { count: usize },
    EmptySeries { series: usize },
    TooManyPoints { series: usize, count: usize },
    NonFinitePoint { series: usize, point: usize },
}

impl std::fmt::Display for PlotDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyVar => write!(f, "plot variable is empty"),
            Self::InvalidRange => write!(f, "plot x range must be finite and ordered"),
            Self::NoSeries => write!(f, "plot has no series"),
            Self::TooManySeries { count } => {
                write!(f, "plot has {count} series (maximum {MAX_PLOT_SERIES})")
            }
            Self::EmptySeries { series } => write!(f, "plot series {series} has no points"),
            Self::TooManyPoints { series, count } => write!(
                f,
                "plot series {series} has {count} points (maximum {MAX_PLOT_POINTS_PER_SERIES})"
            ),
            Self::NonFinitePoint { series, point } => {
                write!(f, "plot series {series} point {point} is not finite")
            }
        }
    }
}

impl std::error::Error for PlotDataError {}

fn downsample_points(points: Vec<PlotPoint>, max_points: usize) -> Vec<PlotPoint> {
    if points.len() <= max_points || max_points < 2 {
        return points;
    }
    let last_index = points.len() - 1;
    let mut sampled = Vec::with_capacity(max_points);
    for index in 0..max_points {
        let source_index = index * last_index / (max_points - 1);
        sampled.push(points[source_index]);
    }
    sampled
}
