//! Pure plot data structures shared by the protocol, workers, and UI.

pub mod model;

pub use model::{
    default_plot_var, PlotData, PlotDataError, PlotPoint, PlotSeries, MAX_PLOT_POINTS_PER_SERIES,
    MAX_PLOT_SERIES,
};

#[cfg(test)]
mod tests;
