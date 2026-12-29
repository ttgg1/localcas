use std::path::PathBuf;
use std::sync::Arc;

use crate::cas::BackendHandle;

impl BackendHandle {
    /// Backward-compatible Sage spawn entry point.
    pub fn spawn(
        sage_python: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> BackendHandle {
        BackendHandle::spawn_sage(sage_python, plot_dir, notify)
    }
}

#[cfg(test)]
#[path = "supervisor_tests.rs"]
mod tests;
