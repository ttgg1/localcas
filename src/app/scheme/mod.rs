//! Named app color schemes and scheme-driven plot styling.

mod definitions;
mod styling;

pub use crate::cas::PlotStyle;
pub use definitions::{
    all_schemes, default_scheme, scheme_by_id, ColorScheme, PlotPalette, UiPalette,
};
pub use styling::{
    accessible_row_child, accessible_row_info, apply_visuals, color32, math_style, paint_row_focus,
    plot_style, scale_percent_for_dpr, selection_text_color, status_colors, StatusColors,
    ROW_FOCUS_STROKE_WIDTH,
};

#[cfg(test)]
mod tests;
