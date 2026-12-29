//! Bounded in-memory cache for completed pure expression evaluations.
//!
//! Keys include the active backend, the session namespace revision, and the
//! canonical lowered expression code, so identical repeated evaluations reuse
//! the worker result while session mutations, backend switches, errors, and
//! settings changes invalidate prior entries.

use std::collections::{HashMap, VecDeque};

use crate::cas::{BackendId, BackendResult};

pub(super) const RESULT_CACHE_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct ResultCacheKey {
    pub(super) backend: BackendId,
    pub(super) session_revision: u64,
    pub(super) code: String,
}

impl ResultCacheKey {
    pub(super) fn new(backend: BackendId, session_revision: u64, code: impl Into<String>) -> Self {
        Self {
            backend,
            session_revision,
            code: code.into(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct ResultCache {
    entries: HashMap<ResultCacheKey, BackendResult>,
    order: VecDeque<ResultCacheKey>,
}

impl ResultCache {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Look up a cached result, refreshing its recency when present.
    pub(super) fn get(&mut self, key: &ResultCacheKey) -> Option<BackendResult> {
        if !self.entries.contains_key(key) {
            return None;
        }
        self.order.retain(|existing| existing != key);
        self.order.push_back(key.clone());
        self.entries.get(key).cloned()
    }

    /// Insert a result, refreshing recency and evicting the least recently
    /// used entry when the cache exceeds its capacity.
    pub(super) fn insert(&mut self, key: ResultCacheKey, result: BackendResult) {
        if self.entries.insert(key.clone(), result).is_none() {
            self.order.push_back(key);
        } else {
            self.order.retain(|existing| existing != &key);
            self.order.push_back(key);
        }
        while self.entries.len() > RESULT_CACHE_CAPACITY {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }
}

#[cfg(test)]
#[path = "result_cache_tests.rs"]
mod tests;
