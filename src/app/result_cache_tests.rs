use super::*;

fn result(text: &str) -> BackendResult {
    BackendResult {
        ok: true,
        latex: None,
        text: Some(text.to_string()),
        stdout: String::new(),
        stderr: String::new(),
        image_path: None,
        plot_data: None,
        inspect_data: None,
        error: None,
    }
}

fn key(revision: u64, code: &str) -> ResultCacheKey {
    ResultCacheKey::new(BackendId::Sage, revision, code)
}

#[test]
fn cache_distinguishes_backend_revision_and_code() {
    let mut cache = ResultCache::new();
    let sage = key(1, "1 + 1");
    cache.insert(sage.clone(), result("2"));
    assert_eq!(
        cache.get(&sage).and_then(|value| value.text),
        Some("2".into())
    );

    assert!(cache.get(&key(2, "1 + 1")).is_none());
    assert!(cache
        .get(&ResultCacheKey::new(BackendId::SymPy, 1, "1 + 1"))
        .is_none());
    assert!(cache.get(&key(1, "2 + 2")).is_none());
}

#[test]
fn cache_is_bounded_with_lru_eviction() {
    let mut cache = ResultCache::new();
    for index in 0..RESULT_CACHE_CAPACITY {
        cache.insert(key(1, &format!("{index}")), result(&format!("v{index}")));
    }
    assert_eq!(cache.len(), RESULT_CACHE_CAPACITY);

    let first = key(1, "0");
    assert!(cache.get(&first).is_some(), "refresh first entry recency");
    cache.insert(key(1, "new"), result("new"));

    assert_eq!(cache.len(), RESULT_CACHE_CAPACITY);
    assert!(
        cache.get(&key(1, "1")).is_none(),
        "least recently used entry is evicted"
    );
    assert!(cache.get(&first).is_some());
    assert!(cache.get(&key(1, "new")).is_some());
}

#[test]
fn clear_empties_cache() {
    let mut cache = ResultCache::new();
    cache.insert(key(1, "1"), result("1"));
    cache.clear();
    assert_eq!(cache.len(), 0);
    assert!(cache.get(&key(1, "1")).is_none());
}
