//! Local, deterministic usage counters for accepted completion suggestions.
//!
//! Usage records are keyed by suggestion kind plus canonical insertion text,
//! e.g. `command:int` or `unit:m/s`. Scoring is pure and takes an explicit
//! `now_secs` timestamp so tests and ranking remain deterministic.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::assist::AssistKind;

/// File name for persisted usage data inside the app config directory.
pub const USAGE_FILE: &str = "usage.json";
/// Current on-disk schema version. Other versions load as an empty store.
pub const USAGE_VERSION: u32 = 1;
/// Maximum persisted usage entries. Newer recordings evict the lowest score.
pub const MAX_USAGE_ENTRIES: usize = 512;

/// Frequency component: each recorded use is worth 4 points, up to 20 uses
/// (80 points). Further uses do not increase the frequency component.
pub const MAX_FREQUENCY_USES: u32 = 20;
pub const FREQUENCY_POINTS_PER_USE: u32 = 4;
/// Recency component: one of the bucket values below, max 60 points.
pub const MAX_RECENCY_POINTS: u32 = 60;

const MINUTE_SECS: u64 = 60;
const HOUR_SECS: u64 = 60 * 60;
const DAY_SECS: u64 = 60 * 60 * 24;
const WEEK_SECS: u64 = 60 * 60 * 24 * 7;
const MONTH_SECS: u64 = 60 * 60 * 24 * 30;

fn default_version() -> u32 {
    USAGE_VERSION
}

/// One completion's usage counters. Counts and timestamps saturate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageEntry {
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub last_used_secs: u64,
}

/// Persisted usage data, keyed by [`usage_key`] in deterministic `BTreeMap`
/// order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageStore {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub entries: BTreeMap<String, UsageEntry>,
}

impl Default for UsageStore {
    fn default() -> Self {
        Self {
            version: USAGE_VERSION,
            entries: BTreeMap::new(),
        }
    }
}

fn kind_name(kind: AssistKind) -> &'static str {
    match kind {
        AssistKind::Command => "command",
        AssistKind::Function => "function",
        AssistKind::Unit => "unit",
        AssistKind::Constant => "constant",
        AssistKind::Variable => "variable",
    }
}

/// Stable key format: `"<kind>:<canonical insert text>"`.
///
/// The text is trimmed so surrounding whitespace cannot split one suggestion
/// into multiple records. The kind keeps same-text entries (`unit:m` and
/// `variable:m`) distinct across context changes.
pub fn usage_key(kind: AssistKind, text: &str) -> String {
    format!("{}:{}", kind_name(kind), text.trim())
}

/// Score formula (all integer, saturating):
///
/// - `count == 0`: score is 0 (`last_used_secs` alone confers no rank).
/// - Frequency points: `min(count, 20) * 4`, so 0..=80.
/// - Recency points from age `now_secs.saturating_sub(last_used_secs)`.
///   A future `last_used_secs` clamps to age 0 (most recent bucket):
///   - age <= 1 minute: 60
///   - age <= 1 hour: 45
///   - age <= 1 day: 30
///   - age <= 7 days: 15
///   - age <= 30 days: 5
///   - older: 0
/// - Total score: `frequency_points.saturating_add(recency_points)`, max 140.
///
/// Ties are intentionally not broken here; callers keep their contextual
/// catalog order and stable lexical tie-break outside this usage score.
pub fn score_entry(entry: &UsageEntry, now_secs: u64) -> u32 {
    if entry.count == 0 {
        return 0;
    }
    let frequency = entry
        .count
        .min(MAX_FREQUENCY_USES)
        .saturating_mul(FREQUENCY_POINTS_PER_USE);
    let age = now_secs.saturating_sub(entry.last_used_secs);
    let recency = if age <= MINUTE_SECS {
        MAX_RECENCY_POINTS
    } else if age <= HOUR_SECS {
        45
    } else if age <= DAY_SECS {
        30
    } else if age <= WEEK_SECS {
        15
    } else if age <= MONTH_SECS {
        5
    } else {
        0
    };
    frequency.saturating_add(recency)
}

/// Path helper inside the app config directory.
pub fn usage_path_in(config_dir: &Path) -> PathBuf {
    config_dir.join(USAGE_FILE)
}

/// Standard usage file path: `config_dir()/usage.json`.
pub fn usage_path() -> PathBuf {
    usage_path_in(&crate::app::config_dir())
}

impl UsageStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load usage data from `path`. Missing, unreadable, corrupt, wrong-shape,
    /// or unsupported-version files load as an empty current-version store.
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(store) = serde_json::from_str::<UsageStore>(&raw) else {
            return Self::default();
        };
        if store.version != USAGE_VERSION {
            return Self::default();
        }
        store.normalized()
    }

    /// Load from the standard app config path.
    pub fn load_default() -> Self {
        Self::load(&usage_path())
    }

    /// Atomically save current-version JSON to an explicit path.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let normalized = self.clone().normalized();
        let json = serde_json::to_vec_pretty(&normalized)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        crate::formulas::atomic_write(path, &json)
    }

    /// Deterministic usage score for a kind/text suggestion at `now_secs`.
    pub fn usage_score(&self, kind: AssistKind, text: &str, now_secs: u64) -> u32 {
        self.score_key(&usage_key(kind, text), now_secs)
    }

    /// Deterministic usage score for a precomputed [`usage_key`].
    pub fn score_key(&self, key: &str, now_secs: u64) -> u32 {
        self.entries
            .get(key)
            .map(|entry| score_entry(entry, now_secs))
            .unwrap_or(0)
    }

    /// Record one accepted completion at `now_secs`. Blank insertion text is
    /// ignored. Count increments saturate, and `last_used_secs` never moves
    /// backwards if a caller supplies an earlier clock.
    pub fn record_use(&mut self, kind: AssistKind, text: &str, now_secs: u64) {
        if text.trim().is_empty() {
            return;
        }
        let key = usage_key(kind, text);
        if !self.entries.contains_key(&key) && self.entries.len() >= MAX_USAGE_ENTRIES {
            self.evict_lowest(now_secs);
        }
        let entry = self.entries.entry(key).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.last_used_secs = entry.last_used_secs.max(now_secs);
    }

    /// Clear all in-memory usage records, keeping the current schema version.
    pub fn clear(&mut self) {
        self.version = USAGE_VERSION;
        self.entries.clear();
    }

    /// Alias for [`UsageStore::clear`].
    pub fn reset(&mut self) {
        self.clear();
    }

    /// Clear memory and persist the empty store atomically to `path`.
    pub fn clear_persisted(&mut self, path: &Path) -> io::Result<()> {
        self.clear();
        self.save(path)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn normalized(mut self) -> Self {
        self.version = USAGE_VERSION;
        self.entries
            .retain(|key, entry| !key.trim().is_empty() && entry.count > 0);
        if self.entries.len() > MAX_USAGE_ENTRIES {
            let keep = MAX_USAGE_ENTRIES;
            let mut ordered: Vec<(String, UsageEntry)> = self.entries.into_iter().collect();
            // Highest count, then most recent, then lexical key survive.
            ordered.sort_by(|(key_a, entry_a), (key_b, entry_b)| {
                entry_b
                    .count
                    .cmp(&entry_a.count)
                    .then_with(|| entry_b.last_used_secs.cmp(&entry_a.last_used_secs))
                    .then_with(|| key_a.cmp(key_b))
            });
            ordered.truncate(keep);
            self.entries = ordered.into_iter().collect();
        }
        self
    }

    fn evict_lowest(&mut self, now_secs: u64) {
        let victim = self
            .entries
            .iter()
            .min_by(|(key_a, entry_a), (key_b, entry_b)| {
                score_entry(entry_a, now_secs)
                    .cmp(&score_entry(entry_b, now_secs))
                    .then_with(|| entry_a.last_used_secs.cmp(&entry_b.last_used_secs))
                    .then_with(|| entry_a.count.cmp(&entry_b.count))
                    .then_with(|| key_a.cmp(key_b))
            })
            .map(|(key, _)| key.clone());
        if let Some(victim) = victim {
            self.entries.remove(&victim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "localcas-usage-test-{}-{}-{}",
                std::process::id(),
                name,
                nanos
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn entry(count: u32, last_used_secs: u64) -> UsageEntry {
        UsageEntry {
            count,
            last_used_secs,
        }
    }

    #[test]
    fn key_format_is_stable_and_kind_scoped() {
        assert_eq!(usage_key(AssistKind::Command, "int"), "command:int");
        assert_eq!(usage_key(AssistKind::Unit, " m/s "), "unit:m/s");
        assert_ne!(
            usage_key(AssistKind::Unit, "m"),
            usage_key(AssistKind::Variable, "m")
        );
        let store = UsageStore::new();
        assert_eq!(store.entries.len(), 0);
        assert_eq!(store.version, USAGE_VERSION);
    }

    #[test]
    fn zero_and_missing_entries_score_zero() {
        let store = UsageStore::new();
        assert_eq!(store.usage_score(AssistKind::Command, "int", 1_000), 0);
        assert_eq!(score_entry(&UsageEntry::default(), 1_000), 0);
        assert_eq!(score_entry(&entry(0, 1_000), 1_000), 0);
        assert_eq!(score_entry(&entry(0, u64::MAX), 0), 0);
    }

    #[test]
    fn score_formula_is_exact_and_deterministic() {
        let now = 10_000_000;
        assert_eq!(score_entry(&entry(1, now), now), 4 + 60);
        assert_eq!(score_entry(&entry(5, now), now), 20 + 60);
        assert_eq!(score_entry(&entry(20, now), now), 80 + 60);
        assert_eq!(score_entry(&entry(21, now), now), 80 + 60);
        assert_eq!(score_entry(&entry(u32::MAX, now), now), 80 + 60);

        // Bucket boundaries: minute, hour, day, week, month, old.
        assert_eq!(score_entry(&entry(1, now - MINUTE_SECS), now), 4 + 60);
        assert_eq!(score_entry(&entry(1, now - MINUTE_SECS - 1), now), 4 + 45);
        assert_eq!(score_entry(&entry(1, now - HOUR_SECS), now), 4 + 45);
        assert_eq!(score_entry(&entry(1, now - HOUR_SECS - 1), now), 4 + 30);
        assert_eq!(score_entry(&entry(1, now - DAY_SECS), now), 4 + 30);
        assert_eq!(score_entry(&entry(1, now - DAY_SECS - 1), now), 4 + 15);
        assert_eq!(score_entry(&entry(1, now - WEEK_SECS), now), 4 + 15);
        assert_eq!(score_entry(&entry(1, now - WEEK_SECS - 1), now), 4 + 5);
        assert_eq!(score_entry(&entry(1, now - MONTH_SECS), now), 4 + 5);
        assert_eq!(score_entry(&entry(1, now - MONTH_SECS - 1), now), 4);

        // Repeated calls are identical and independent of map iteration.
        let mut store = UsageStore::new();
        store.record_use(AssistKind::Function, "sin", now - 10);
        for _ in 0..5 {
            assert_eq!(store.usage_score(AssistKind::Function, "sin", now), 4 + 60);
        }
    }

    #[test]
    fn frequency_and_recency_rank_scores_as_expected() {
        let now = 50_000_000;
        // Higher count wins when timestamps match.
        assert!(
            score_entry(&entry(3, now), now) > score_entry(&entry(2, now), now),
            "frequency must raise score"
        );
        // Fresher use wins when counts match.
        let stale = score_entry(&entry(2, now - MONTH_SECS - 1), now);
        let fresh = score_entry(&entry(2, now), now);
        assert!(fresh > stale, "recency must raise score");
        // Frequency saturates instead of overflowing.
        let saturated = score_entry(&entry(u32::MAX, now), now);
        assert_eq!(
            saturated,
            MAX_FREQUENCY_USES * FREQUENCY_POINTS_PER_USE + MAX_RECENCY_POINTS
        );
    }

    #[test]
    fn future_timestamps_clamp_and_overflow_is_safe() {
        let now = 100;
        // Future last_used_secs clamps to age zero.
        assert_eq!(score_entry(&entry(1, now + 1_000), now), 4 + 60);
        assert_eq!(score_entry(&entry(1, u64::MAX), now), 4 + 60);
        // now=0 with future timestamp still clamps safely.
        assert_eq!(score_entry(&entry(1, u64::MAX), 0), 4 + 60);
        // now=u64::MAX older timestamp saturates age without panic.
        assert_eq!(score_entry(&entry(1, 0), u64::MAX), 4);

        let mut store = UsageStore::new();
        store
            .entries
            .insert(usage_key(AssistKind::Command, "int"), entry(u32::MAX, 500));
        store.record_use(AssistKind::Command, "int", 100);
        let entry = store
            .entries
            .get(&usage_key(AssistKind::Command, "int"))
            .unwrap();
        assert_eq!(entry.count, u32::MAX);
        // Clock regression does not move recency backwards.
        assert_eq!(entry.last_used_secs, 500);
        store.record_use(AssistKind::Command, "int", u64::MAX);
        let entry = store
            .entries
            .get(&usage_key(AssistKind::Command, "int"))
            .unwrap();
        assert_eq!(entry.last_used_secs, u64::MAX);
        assert_eq!(entry.count, u32::MAX);
    }

    #[test]
    fn record_use_increments_saturates_and_ignores_blank() {
        let mut store = UsageStore::new();
        store.record_use(AssistKind::Command, "", 10);
        store.record_use(AssistKind::Command, "   ", 10);
        assert!(store.is_empty());

        store.record_use(AssistKind::Command, " int ", 100);
        store.record_use(AssistKind::Command, "int", 200);
        let key = usage_key(AssistKind::Command, "int");
        assert_eq!(
            store.entries.get(&key),
            Some(&UsageEntry {
                count: 2,
                last_used_secs: 200
            })
        );
        assert_eq!(store.usage_score(AssistKind::Command, "int", 200), 8 + 60);
        assert_eq!(store.usage_score(AssistKind::Command, "solve", 200), 0);
        assert_eq!(store.score_key(&key, 200), 8 + 60);
    }

    #[test]
    fn entries_order_is_deterministic_btreemap() {
        let mut store = UsageStore::new();
        for (kind, text) in [
            (AssistKind::Variable, "z"),
            (AssistKind::Command, "int"),
            (AssistKind::Unit, "m"),
            (AssistKind::Function, "sin"),
            (AssistKind::Constant, "pi"),
        ] {
            store.record_use(kind, text, 10);
        }
        let keys: Vec<&String> = store.entries.keys().collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
        assert_eq!(
            keys,
            vec![
                "command:int",
                "constant:pi",
                "function:sin",
                "unit:m",
                "variable:z"
            ]
        );
    }

    #[test]
    fn save_and_load_roundtrip_and_creates_dirs() {
        let root = TestDir::new("roundtrip");
        let path = root.path().join("nested").join("config").join(USAGE_FILE);
        let mut store = UsageStore::new();
        store.record_use(AssistKind::Command, "int", 1_000);
        store.record_use(AssistKind::Command, "int", 2_000);
        store.record_use(AssistKind::Unit, "m/s", 500);
        store.save(&path).unwrap();
        assert!(path.exists());

        let reloaded = UsageStore::load(&path);
        assert_eq!(reloaded, store);
        assert_eq!(
            reloaded.entries.get("command:int"),
            Some(&UsageEntry {
                count: 2,
                last_used_secs: 2_000
            })
        );
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"version\": 1"));
        let int_pos = raw.find("command:int").unwrap();
        let unit_pos = raw.find("unit:m/s").unwrap();
        assert!(int_pos < unit_pos, "BTreeMap keys serialize in order");
    }

    #[test]
    fn load_missing_corrupt_wrong_shape_and_unsupported_versions_fall_back_empty() {
        let root = TestDir::new("fallback");
        let path = root.path().join(USAGE_FILE);
        assert_eq!(UsageStore::load(&path), UsageStore::default());

        fs::write(&path, "{ not json").unwrap();
        assert_eq!(UsageStore::load(&path), UsageStore::default());

        fs::write(&path, r#"{"version":1,"entries":[1,2,3]}"#).unwrap();
        assert_eq!(UsageStore::load(&path), UsageStore::default());

        fs::write(
            &path,
            r#"{"version":1,"entries":{"command:int":{"count":"many","last_used_secs":1}}}"#,
        )
        .unwrap();
        assert_eq!(UsageStore::load(&path), UsageStore::default());

        fs::write(
            &path,
            r#"{"version":999,"entries":{"command:int":{"count":5,"last_used_secs":10}}}"#,
        )
        .unwrap();
        assert_eq!(UsageStore::load(&path), UsageStore::default());

        // Read errors also fall back safely.
        assert_eq!(UsageStore::load(root.path()), UsageStore::default());
    }

    #[test]
    fn load_partial_json_uses_defaults_and_sanitizes() {
        let root = TestDir::new("partial");
        let path = root.path().join(USAGE_FILE);
        // Missing version defaults to current; missing fields default to zero.
        fs::write(
            &path,
            r#"{"entries":{"command:int":{"count":3},"function:sin":{"last_used_secs":9},"unit:m":{"count":2,"last_used_secs":50},"":{"count":1},"command:zero":{"count":0,"last_used_secs":10}}}"#,
        )
        .unwrap();
        let store = UsageStore::load(&path);
        assert_eq!(store.version, USAGE_VERSION);
        assert_eq!(
            store.entries.get("command:int"),
            Some(&UsageEntry {
                count: 3,
                last_used_secs: 0
            })
        );
        // Zero-count and blank-key records are dropped; valid ones remain.
        assert!(!store.entries.contains_key("function:sin"));
        assert!(!store.entries.contains_key(""));
        assert!(!store.entries.contains_key("command:zero"));
        assert_eq!(
            store.entries.get("unit:m"),
            Some(&UsageEntry {
                count: 2,
                last_used_secs: 50
            })
        );

        // Empty object loads as an empty current-version store.
        fs::write(&path, "{}").unwrap();
        assert_eq!(UsageStore::load(&path), UsageStore::default());
    }

    #[test]
    fn load_bounds_oversized_files_deterministically() {
        let root = TestDir::new("oversized");
        let path = root.path().join(USAGE_FILE);
        let mut entries = BTreeMap::new();
        for index in 0..(MAX_USAGE_ENTRIES + 8) {
            entries.insert(
                format!("command:c{index:04}"),
                UsageEntry {
                    count: (index as u32) + 1,
                    last_used_secs: index as u64,
                },
            );
        }
        let oversized = UsageStore {
            version: USAGE_VERSION,
            entries,
        };
        let raw = serde_json::to_vec(&oversized).unwrap();
        fs::write(&path, raw).unwrap();
        let loaded = UsageStore::load(&path);
        assert_eq!(loaded.entries.len(), MAX_USAGE_ENTRIES);
        // Lowest counts are evicted, high-count records remain.
        assert!(!loaded.entries.contains_key("command:c0000"));
        assert!(loaded
            .entries
            .contains_key(&format!("command:c{:04}", MAX_USAGE_ENTRIES + 7)));
        // Reload is deterministic.
        assert_eq!(loaded, UsageStore::load(&path));
    }

    #[test]
    fn record_use_is_bounded_and_evicts_lowest_deterministically() {
        let make_store = || {
            let mut store = UsageStore::new();
            for index in 0..MAX_USAGE_ENTRIES {
                let key = format!("command:c{index:04}");
                store.entries.insert(
                    key,
                    UsageEntry {
                        count: (index as u32 % 3) + 1,
                        last_used_secs: index as u64,
                    },
                );
            }
            store
        };
        let mut first = make_store();
        let mut second = make_store();
        let now = MAX_USAGE_ENTRIES as u64 + 100;
        first.record_use(AssistKind::Function, "sin", now);
        second.record_use(AssistKind::Function, "sin", now);
        assert_eq!(first.entries.len(), MAX_USAGE_ENTRIES);
        assert_eq!(first, second, "same inputs evict same victim");
        assert!(first.entries.contains_key("function:sin"));
        assert!(!first.entries.contains_key("command:c0000"));

        // Existing entries update in place without evicting.
        first.record_use(AssistKind::Function, "sin", now + 1);
        assert_eq!(first.entries.len(), MAX_USAGE_ENTRIES);
        assert_eq!(first.entries.get("function:sin").unwrap().count, 2);
    }

    #[test]
    fn save_failure_leaves_no_temp_files_and_preserves_existing_file() {
        let root = TestDir::new("save-fail");
        let path = root.path().join(USAGE_FILE);
        let mut store = UsageStore::new();
        store.record_use(AssistKind::Command, "int", 10);
        store.save(&path).unwrap();
        let before = fs::read_to_string(&path).unwrap();

        // Saving over a directory fails after the temp file is written.
        let blocked_root = root.path().join("blocked");
        fs::create_dir_all(&blocked_root).unwrap();
        let blocked_target = blocked_root.join(USAGE_FILE);
        fs::create_dir_all(&blocked_target).unwrap();
        assert!(store.save(&blocked_target).is_err());
        let leftovers: Vec<String> = fs::read_dir(&blocked_root)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name != USAGE_FILE)
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
    }

    #[test]
    fn clear_reset_and_clear_persisted_wipe_memory_and_file() {
        let root = TestDir::new("clear");
        let path = root.path().join(USAGE_FILE);
        let mut store = UsageStore::new();
        store.record_use(AssistKind::Command, "int", 100);
        store.record_use(AssistKind::Command, "solve", 200);
        store.save(&path).unwrap();

        store.clear();
        assert!(store.is_empty());
        assert_eq!(store.version, USAGE_VERSION);
        // In-memory clear alone leaves file until saved.
        assert!(!UsageStore::load(&path).is_empty());

        store.record_use(AssistKind::Function, "sin", 300);
        store.clear_persisted(&path).unwrap();
        assert!(store.is_empty());
        let reloaded = UsageStore::load(&path);
        assert!(reloaded.is_empty());
        assert_eq!(reloaded, UsageStore::default());

        // reset is an in-memory alias.
        store.record_use(AssistKind::Unit, "m", 400);
        store.reset();
        assert!(store.is_empty());
    }

    #[test]
    fn app_path_helper_uses_config_dir_and_usage_file() {
        let config = Path::new("/tmp/localcas-test-config");
        assert_eq!(
            usage_path_in(config),
            PathBuf::from("/tmp/localcas-test-config/usage.json")
        );
        let standard = usage_path();
        assert_eq!(
            standard.file_name().and_then(|name| name.to_str()),
            Some(USAGE_FILE)
        );
        assert!(standard.ends_with(Path::new("localcas").join(USAGE_FILE)));
    }
}
