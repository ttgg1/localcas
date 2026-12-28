//! App-level asynchronous backend discovery state.
//!
//! Discovery runs manifest probes off the UI thread, caches availability by
//! backend draft key `(BackendId, override_exe)`, and discards results from
//! stale generations or invalidated keys. It never spawns workers, touches
//! history, or issues bridge requests.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use crate::cas::{BackendId, ManifestProbe};

/// Availability shown for a backend entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackendAvailability {
    /// Not checked for the current draft key.
    Unknown,
    /// A probe is in flight for the current draft key.
    Checking,
    /// Probe succeeded; version/detail are optional.
    Available {
        version: Option<String>,
        detail: Option<String>,
    },
    /// Probe failed with an actionable message.
    Unavailable { message: String },
}

impl BackendAvailability {
    /// Short status text used in backend selectors.
    pub fn status_text(&self) -> String {
        match self {
            BackendAvailability::Unknown | BackendAvailability::Checking => "Checking…".to_string(),
            BackendAvailability::Available {
                version: Some(version),
                ..
            } if !version.trim().is_empty() => version.trim().to_string(),
            BackendAvailability::Available { .. } => "Available".to_string(),
            BackendAvailability::Unavailable { .. } => "Unavailable".to_string(),
        }
    }

    /// Full detail or actionable error text when present.
    pub fn detail_text(&self) -> Option<&str> {
        match self {
            BackendAvailability::Available {
                detail: Some(detail),
                ..
            } if !detail.trim().is_empty() => Some(detail.as_str()),
            BackendAvailability::Unavailable { message } => Some(message.as_str()),
            _ => None,
        }
    }
}

/// Probe seam injected into the app and discovery manager.
pub type DiscoveryProbe =
    Arc<dyn Fn(BackendId, Option<String>) -> Result<ManifestProbe, String> + Send + Sync>;

/// Optional completion wake callback (for example `egui::Context::request_repaint`).
pub type DiscoveryWake = Arc<dyn Fn() + Send + Sync>;

/// A probe request key including the generation active when it was issued.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DiscoveryRequest {
    pub id: BackendId,
    pub generation: u64,
    pub override_exe: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct DiscoveryKey {
    id: BackendId,
    override_exe: Option<String>,
}

impl DiscoveryKey {
    fn new(id: BackendId, override_exe: Option<&str>) -> Self {
        Self {
            id,
            override_exe: normalize_override_exe(override_exe),
        }
    }
}

#[derive(Clone, Debug)]
struct CachedAvailability {
    generation: u64,
    availability: BackendAvailability,
}

struct DiscoveryResult {
    request: DiscoveryRequest,
    token: u64,
    availability: BackendAvailability,
}

pub(super) fn normalize_override_exe(override_exe: Option<&str>) -> Option<String> {
    override_exe
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Owns the discovery probe, generation counter, cache, and worker channels.
pub struct DiscoveryManager {
    probe: DiscoveryProbe,
    wake: Option<DiscoveryWake>,
    generation: u64,
    next_token: u64,
    cache: HashMap<DiscoveryKey, CachedAvailability>,
    current_keys: HashMap<BackendId, DiscoveryKey>,
    pending_tokens: HashMap<DiscoveryKey, u64>,
    in_flight: HashSet<DiscoveryRequest>,
    sender: Sender<DiscoveryResult>,
    receiver: Receiver<DiscoveryResult>,
}

impl DiscoveryManager {
    pub fn new(probe: DiscoveryProbe) -> Self {
        Self::with_wake(probe, None)
    }

    pub fn with_wake(probe: DiscoveryProbe, wake: Option<DiscoveryWake>) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            probe,
            wake,
            generation: 0,
            next_token: 0,
            cache: HashMap::new(),
            current_keys: HashMap::new(),
            pending_tokens: HashMap::new(),
            in_flight: HashSet::new(),
            sender,
            receiver,
        }
    }

    /// Current discovery generation. Incremented by every `refresh`.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// True while any probe thread has not yet had its result drained.
    pub fn has_in_flight(&self) -> bool {
        !self.in_flight.is_empty()
    }

    /// Request discovery for one backend draft key without bumping generation.
    pub fn request(&mut self, id: BackendId, override_exe: Option<String>) {
        self.request_key(DiscoveryKey::new(id, override_exe.as_deref()));
    }

    /// Bump generation and re-probe every supplied `(id, override_exe)` entry.
    ///
    /// Older generation results are still drained but discarded. Entries not
    /// present in `entries` lose their current key, so late results for them
    /// are discarded too.
    pub fn refresh(&mut self, entries: &[(BackendId, Option<String>)]) {
        self.generation = self.generation.wrapping_add(1);
        self.current_keys.clear();
        self.pending_tokens.clear();
        for (id, override_exe) in entries {
            self.request_key(DiscoveryKey::new(*id, override_exe.as_deref()));
        }
    }

    /// Invalidate cached availability and any pending result for `id`.
    pub fn invalidate(&mut self, id: BackendId) {
        self.current_keys.remove(&id);
        self.pending_tokens.retain(|key, _| key.id != id);
        self.in_flight.retain(|request| request.id != id);
        self.cache.retain(|key, _| key.id != id);
    }

    fn request_key(&mut self, key: DiscoveryKey) {
        let id = key.id;
        // Keep only the latest draft key for this backend.
        self.cache
            .retain(|cached_key, _| cached_key.id != id || cached_key == &key);
        self.current_keys.insert(id, key.clone());

        let request = DiscoveryRequest {
            id,
            generation: self.generation,
            override_exe: key.override_exe.clone(),
        };

        if self.in_flight.contains(&request) {
            self.cache.insert(
                key,
                CachedAvailability {
                    generation: self.generation,
                    availability: BackendAvailability::Checking,
                },
            );
            return;
        }

        let has_current_result = self.cache.get(&key).is_some_and(|cached| {
            cached.generation == self.generation
                && !matches!(cached.availability, BackendAvailability::Unknown)
        });
        if has_current_result {
            return;
        }

        let token = self.next_token;
        self.next_token = self.next_token.wrapping_add(1);
        self.in_flight.insert(request.clone());
        self.pending_tokens.insert(key.clone(), token);
        self.cache.insert(
            key,
            CachedAvailability {
                generation: self.generation,
                availability: BackendAvailability::Checking,
            },
        );

        let probe = self.probe.clone();
        let wake = self.wake.clone();
        let sender = self.sender.clone();
        let request_for_thread = request;
        std::thread::spawn(move || {
            let availability = match probe(
                request_for_thread.id,
                request_for_thread.override_exe.clone(),
            ) {
                Ok(ManifestProbe { version, detail }) => {
                    BackendAvailability::Available { version, detail }
                }
                Err(message) => BackendAvailability::Unavailable { message },
            };
            let _ = sender.send(DiscoveryResult {
                request: request_for_thread,
                token,
                availability,
            });
            if let Some(wake) = wake {
                wake();
            }
        });
    }

    /// Drain completed probe results. Returns true when cached availability
    /// changed and the UI should repaint.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(result) = self.receiver.try_recv() {
            self.in_flight.remove(&result.request);
            let key = DiscoveryKey {
                id: result.request.id,
                override_exe: result.request.override_exe.clone(),
            };
            let token_matches = self.pending_tokens.get(&key) == Some(&result.token);
            if result.request.generation != self.generation
                || self.current_keys.get(&result.request.id) != Some(&key)
                || !token_matches
            {
                continue;
            }
            self.pending_tokens.remove(&key);
            self.cache.insert(
                key,
                CachedAvailability {
                    generation: self.generation,
                    availability: result.availability,
                },
            );
            changed = true;
        }
        changed
    }

    /// Cached availability for `id` with the current override draft.
    pub fn availability(
        &self,
        id: BackendId,
        current_override: Option<&str>,
    ) -> BackendAvailability {
        let key = DiscoveryKey::new(id, current_override);
        self.cache
            .get(&key)
            .filter(|cached| cached.generation == self.generation)
            .map(|cached| cached.availability.clone())
            .unwrap_or(BackendAvailability::Unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    fn wait_until(mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if condition() {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("condition not reached within timeout");
    }

    fn probe_returning(
        probe: impl Fn(BackendId, Option<String>) -> Result<ManifestProbe, String>
            + Send
            + Sync
            + 'static,
    ) -> DiscoveryProbe {
        Arc::new(probe)
    }

    #[test]
    fn availability_display_helpers_cover_all_states() {
        let checking = BackendAvailability::Checking;
        assert_eq!(checking.status_text(), "Checking…");
        assert_eq!(checking.detail_text(), None);
        assert_eq!(BackendAvailability::Unknown.status_text(), "Checking…");

        let available = BackendAvailability::Available {
            version: Some("Maxima 5.50.0".to_string()),
            detail: Some("Maxima target: /usr/bin/maxima".to_string()),
        };
        assert_eq!(available.status_text(), "Maxima 5.50.0");
        assert_eq!(
            available.detail_text(),
            Some("Maxima target: /usr/bin/maxima")
        );

        let no_version = BackendAvailability::Available {
            version: None,
            detail: Some("Python 3 available: /usr/bin/python3".to_string()),
        };
        assert_eq!(no_version.status_text(), "Available");
        assert_eq!(
            no_version.detail_text(),
            Some("Python 3 available: /usr/bin/python3")
        );
        let blank_version = BackendAvailability::Available {
            version: Some("   ".to_string()),
            detail: None,
        };
        assert_eq!(blank_version.status_text(), "Available");
        assert_eq!(blank_version.detail_text(), None);

        let unavailable = BackendAvailability::Unavailable {
            message: "no Maxima found".to_string(),
        };
        assert_eq!(unavailable.status_text(), "Unavailable");
        assert_eq!(unavailable.detail_text(), Some("no Maxima found"));
    }

    #[test]
    fn refresh_requests_all_entries_and_maps_results() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let calls_clone = calls.clone();
        let manager_probe = probe_returning(move |id, override_exe| {
            calls_clone.lock().unwrap().push((id, override_exe));
            match id {
                BackendId::Sage => Err("Sage missing".to_string()),
                BackendId::SymPy => Ok(ManifestProbe {
                    version: None,
                    detail: Some("Python 3 available".to_string()),
                }),
                BackendId::Maxima => Ok(ManifestProbe {
                    version: Some("Maxima 5.50.0".to_string()),
                    detail: Some("target /usr/bin/maxima".to_string()),
                }),
                _ => Ok(ManifestProbe {
                    version: None,
                    detail: Some("No discovery probe declared".to_string()),
                }),
            }
        });
        let mut manager = DiscoveryManager::new(manager_probe);
        assert_eq!(manager.generation(), 0);
        assert_eq!(
            manager.availability(BackendId::Sage, None),
            BackendAvailability::Unknown
        );

        let entries = vec![
            (BackendId::Sage, None),
            (BackendId::SymPy, Some("/custom/sympy".to_string())),
            (BackendId::Maxima, None),
            (BackendId::Qalculate, None),
        ];
        manager.refresh(&entries);
        assert_eq!(manager.generation(), 1);
        for (id, override_exe) in &entries {
            assert_eq!(
                manager.availability(*id, override_exe.as_deref()),
                BackendAvailability::Checking
            );
        }

        wait_until(|| {
            manager.poll();
            !manager.has_in_flight()
        });
        assert!(
            manager.availability(BackendId::Sage, None)
                == BackendAvailability::Unavailable {
                    message: "Sage missing".to_string(),
                }
        );
        assert_eq!(
            manager.availability(BackendId::SymPy, Some("/custom/sympy")),
            BackendAvailability::Available {
                version: None,
                detail: Some("Python 3 available".to_string()),
            }
        );
        assert_eq!(
            manager.availability(BackendId::Maxima, None),
            BackendAvailability::Available {
                version: Some("Maxima 5.50.0".to_string()),
                detail: Some("target /usr/bin/maxima".to_string()),
            }
        );
        assert_eq!(
            manager.availability(BackendId::Qalculate, None),
            BackendAvailability::Available {
                version: None,
                detail: Some("No discovery probe declared".to_string()),
            }
        );
        assert!(!manager.has_in_flight());

        let mut recorded = calls.lock().unwrap().clone();
        recorded.sort_by_key(|(id, _)| *id);
        assert_eq!(
            recorded,
            vec![
                (BackendId::Sage, None),
                (BackendId::SymPy, Some("/custom/sympy".to_string())),
                (BackendId::Maxima, None),
                (BackendId::Qalculate, None),
            ]
        );

        // Refresh bumps generation and re-probes.
        calls.lock().unwrap().clear();
        manager.refresh(&entries);
        assert_eq!(manager.generation(), 2);
        wait_until(|| {
            manager.poll();
            !manager.has_in_flight()
        });
        assert_eq!(calls.lock().unwrap().len(), entries.len());
        assert_eq!(
            manager.availability(BackendId::Maxima, None),
            BackendAvailability::Available {
                version: Some("Maxima 5.50.0".to_string()),
                detail: Some("target /usr/bin/maxima".to_string()),
            }
        );
    }

    #[test]
    fn duplicate_in_flight_request_for_same_key_is_deduplicated() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let release_rx = Arc::new(Mutex::new(release_rx));
        let calls_clone = calls.clone();
        let manager_probe = probe_returning(move |_id, _override_exe| {
            calls_clone.fetch_add(1, Ordering::SeqCst);
            release_rx.lock().unwrap().recv().unwrap();
            Ok(ManifestProbe {
                version: Some("1.0".to_string()),
                detail: None,
            })
        });
        let mut manager = DiscoveryManager::new(manager_probe);
        manager.refresh(&[(BackendId::Sage, None)]);
        manager.request(BackendId::Sage, None);
        manager.request(BackendId::Sage, Some("   ".to_string()));
        manager.request(BackendId::Sage, None);
        wait_until(|| calls.load(Ordering::SeqCst) == 1);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            manager.availability(BackendId::Sage, None),
            BackendAvailability::Checking
        );

        release_tx.send(()).unwrap();
        wait_until(|| manager.poll());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            manager.availability(BackendId::Sage, None),
            BackendAvailability::Available {
                version: Some("1.0".to_string()),
                detail: None,
            }
        );

        // Once settled for the current generation, requesting the same key is a no-op.
        manager.request(BackendId::Sage, None);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn stale_generation_result_is_discarded() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let started_tx = Arc::new(Mutex::new(Some(started_tx)));
        let (release_old_tx, release_old_rx) = mpsc::channel::<()>();
        let release_old_rx = Arc::new(Mutex::new(release_old_rx));
        let calls_for_probe = calls.clone();
        let manager_probe = probe_returning(move |_id, _override_exe| {
            let call = calls_for_probe.fetch_add(1, Ordering::SeqCst);
            if call == 0 {
                if let Some(started) = started_tx.lock().unwrap().take() {
                    started.send(()).unwrap();
                }
                release_old_rx.lock().unwrap().recv().unwrap();
                Ok(ManifestProbe {
                    version: Some("old-generation".to_string()),
                    detail: None,
                })
            } else {
                Ok(ManifestProbe {
                    version: Some("new-generation".to_string()),
                    detail: None,
                })
            }
        });
        let mut manager = DiscoveryManager::new(manager_probe);
        let entries = vec![(BackendId::Sage, Some("/slow".to_string()))];
        manager.refresh(&entries);
        started_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("generation 1 probe should start");
        // Generation 2 starts while generation 1 is still blocked.
        manager.refresh(&entries);
        wait_until(|| {
            manager.poll();
            matches!(
                manager.availability(BackendId::Sage, Some("/slow")),
                BackendAvailability::Available { .. }
            )
        });
        assert_eq!(
            manager.availability(BackendId::Sage, Some("/slow")),
            BackendAvailability::Available {
                version: Some("new-generation".to_string()),
                detail: None,
            }
        );

        // Release the stale generation 1 result; it must not overwrite generation 2.
        release_old_tx.send(()).unwrap();
        wait_until(|| {
            manager.poll();
            !manager.has_in_flight()
        });
        assert_eq!(
            manager.availability(BackendId::Sage, Some("/slow")),
            BackendAvailability::Available {
                version: Some("new-generation".to_string()),
                detail: None,
            }
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn stale_key_result_after_invalidate_and_override_change_is_discarded() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (started_tx, started_rx) = mpsc::channel::<()>();
        let started_tx = Arc::new(Mutex::new(Some(started_tx)));
        let (release_old_tx, release_old_rx) = mpsc::channel::<()>();
        let release_old_rx = Arc::new(Mutex::new(release_old_rx));
        let calls_for_probe = calls.clone();
        let manager_probe = probe_returning(move |_id, override_exe| {
            let call = calls_for_probe.fetch_add(1, Ordering::SeqCst);
            if call == 0 {
                if let Some(started) = started_tx.lock().unwrap().take() {
                    started.send(()).unwrap();
                }
                release_old_rx.lock().unwrap().recv().unwrap();
                Ok(ManifestProbe {
                    version: Some(format!("stale:{}", override_exe.unwrap_or_default())),
                    detail: None,
                })
            } else {
                Ok(ManifestProbe {
                    version: Some(format!("fresh:{}", override_exe.unwrap_or_default())),
                    detail: None,
                })
            }
        });
        let mut manager = DiscoveryManager::new(manager_probe);
        manager.refresh(&[(BackendId::Maxima, Some("/old".to_string()))]);
        started_rx
            .recv_timeout(Duration::from_secs(3))
            .expect("old-key probe should start");
        manager.invalidate(BackendId::Maxima);
        assert_eq!(
            manager.availability(BackendId::Maxima, Some("/old")),
            BackendAvailability::Unknown
        );
        manager.request(BackendId::Maxima, Some("/new".to_string()));
        wait_until(|| {
            manager.poll();
            matches!(
                manager.availability(BackendId::Maxima, Some("/new")),
                BackendAvailability::Available { .. }
            )
        });
        assert_eq!(
            manager.availability(BackendId::Maxima, Some("/new")),
            BackendAvailability::Available {
                version: Some("fresh:/new".to_string()),
                detail: None,
            }
        );

        release_old_tx.send(()).unwrap();
        wait_until(|| {
            manager.poll();
            !manager.has_in_flight()
        });
        assert_eq!(
            manager.availability(BackendId::Maxima, Some("/old")),
            BackendAvailability::Unknown
        );
        assert_eq!(
            manager.availability(BackendId::Maxima, Some("/new")),
            BackendAvailability::Available {
                version: Some("fresh:/new".to_string()),
                detail: None,
            }
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn invalidate_clears_cache_and_allows_re_request() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_clone = calls.clone();
        let manager_probe = probe_returning(move |_id, override_exe| {
            let call = calls_clone.fetch_add(1, Ordering::SeqCst);
            Ok(ManifestProbe {
                version: Some(format!(
                    "call-{call}:{}",
                    override_exe.unwrap_or_else(|| "auto".to_string())
                )),
                detail: None,
            })
        });
        let mut manager = DiscoveryManager::new(manager_probe);
        manager.request(BackendId::SymPy, Some(" /custom/python ".to_string()));
        wait_until(|| manager.poll());
        assert_eq!(
            manager.availability(BackendId::SymPy, Some("/custom/python")),
            BackendAvailability::Available {
                version: Some("call-0:/custom/python".to_string()),
                detail: None,
            }
        );
        assert_eq!(
            manager.availability(BackendId::SymPy, Some("/other")),
            BackendAvailability::Unknown
        );

        manager.invalidate(BackendId::SymPy);
        assert_eq!(
            manager.availability(BackendId::SymPy, Some("/custom/python")),
            BackendAvailability::Unknown
        );
        manager.request(BackendId::SymPy, Some("/custom/python".to_string()));
        assert_eq!(
            manager.availability(BackendId::SymPy, Some("/custom/python")),
            BackendAvailability::Checking
        );
        wait_until(|| manager.poll());
        assert_eq!(
            manager.availability(BackendId::SymPy, Some("/custom/python")),
            BackendAvailability::Available {
                version: Some("call-1:/custom/python".to_string()),
                detail: None,
            }
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn blocking_probe_does_not_block_poll() {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let release_rx = Arc::new(Mutex::new(release_rx));
        let manager_probe = probe_returning(move |_id, _override_exe| {
            release_rx.lock().unwrap().recv().unwrap();
            Ok(ManifestProbe {
                version: Some("ready".to_string()),
                detail: None,
            })
        });
        let mut manager = DiscoveryManager::new(manager_probe);
        let started = Instant::now();
        manager.request(BackendId::Qalculate, Some("/custom/qalc".to_string()));
        assert!(started.elapsed() < Duration::from_millis(200));
        assert!(!manager.poll());
        assert!(
            started.elapsed() < Duration::from_millis(200),
            "poll must not wait for blocking probe"
        );
        assert!(manager.has_in_flight());
        assert_eq!(
            manager.availability(BackendId::Qalculate, Some("/custom/qalc")),
            BackendAvailability::Checking
        );

        release_tx.send(()).unwrap();
        wait_until(|| manager.poll());
        assert!(!manager.has_in_flight());
        assert_eq!(
            manager.availability(BackendId::Qalculate, Some("/custom/qalc")),
            BackendAvailability::Available {
                version: Some("ready".to_string()),
                detail: None,
            }
        );
    }

    #[test]
    fn wake_callback_runs_after_result_is_sent() {
        let woken = Arc::new(AtomicUsize::new(0));
        let woken_clone = woken.clone();
        let manager_probe = probe_returning(|_id, _override_exe| {
            Ok(ManifestProbe {
                version: Some("1".to_string()),
                detail: None,
            })
        });
        let wake: DiscoveryWake = Arc::new(move || {
            woken_clone.fetch_add(1, Ordering::SeqCst);
        });
        let mut manager = DiscoveryManager::with_wake(manager_probe, Some(wake));
        manager.request(BackendId::PariGp, None);
        wait_until(|| woken.load(Ordering::SeqCst) == 1);
        assert!(manager.poll());
    }
}
