//! Backend-neutral function inspection model and wire format.

pub mod model;

pub use model::{
    analysis_from_wire, friendly_expression, insert_text_for_form, notable_values_csv,
    parse_inspect_command, plot_marker_counts, roots_csv, stationary_csv, structural_summary,
    target_for_input, unsupported_analysis, AdditionalSection, AsymptoteEntry, DerivativeEntry,
    DerivativesSection, FormEntry, FormsSection, InspectAnalysis, InspectAsymptoteWire,
    InspectFormWire, InspectIntervalWire, InspectLimitWire, InspectMultivariableWire,
    InspectNotableValueWire, InspectPointWire, InspectPolynomialWire, InspectRootWire,
    InspectStationaryWire, InspectStatus, InspectTarget, InspectTaylorWire, InspectUnsupportedWire,
    InspectWire, IntervalsSection, LimitEntry, LimitsSection, MarkerKind, MarkerKindKey,
    MultivariableSection, NotableValue, Overview, PlotMarker, PlotSection, PointEntry,
    PolynomialAnatomy, Provenance, ProvenanceSection, RootEntry, RootsSection, Section,
    SeriesSection, StationaryEntry, StationarySection, DEFAULT_INSPECT_RANGE, DEFAULT_SERIES_ORDER,
    DEFAULT_SERIES_POINT, MAX_SERIES_ORDER,
};

#[cfg(test)]
mod tests;
