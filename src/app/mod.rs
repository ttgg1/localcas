mod paths;
mod state;

pub use paths::{cache_dir, config_dir, data_dir};
pub use state::{
    load_history, load_settings, outcome_from_result, save_history, save_settings, HistoryEntry,
    LayoutMode, Outcome, Session, Settings, HISTORY_CAP,
};
