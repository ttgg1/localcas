use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use crate::cas::manifest_runtime;
use crate::cas::worker::WorkerBackend;
use crate::cas::{
    BackendCapabilities, BackendDescriptor, BackendEvent, BackendHandle, BackendId, BackendRequest,
    CasBackend,
};

/// SageMath backend adapter over the generic worker runtime.
pub struct SageBackend {
    worker: WorkerBackend,
}

impl SageBackend {
    #[allow(dead_code)]
    pub(crate) fn spawn(
        sage_python: Option<String>,
        plot_dir: PathBuf,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> SageBackend {
        let spec = manifest_runtime::builtin_runtime_spec(BackendId::Sage)
            .expect("canonical SageMath manifest must compile");
        SageBackend {
            worker: WorkerBackend::spawn_runtime(spec, sage_python, plot_dir, notify),
        }
    }
}

impl CasBackend for SageBackend {
    fn id(&self) -> BackendId {
        BackendId::Sage
    }

    fn descriptor(&self) -> BackendDescriptor {
        BackendDescriptor::sage()
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities::sage()
    }

    fn submit(&self, request: BackendRequest) {
        self.worker.submit(request);
    }

    fn cancel(&self, id: u64) {
        self.worker.cancel(id);
    }

    fn refresh_constants(&self) {
        self.worker.refresh_constants();
    }

    fn shutdown(&self) {
        self.worker.shutdown();
    }

    fn events(&self) -> &Receiver<BackendEvent> {
        self.worker.events()
    }

    fn submitted_count(&self) -> usize {
        self.worker.submitted_count()
    }
}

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
