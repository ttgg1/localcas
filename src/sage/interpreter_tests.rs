use super::*;

#[test]
fn worker_script_chunks_are_bounded_utf8_safe_and_reassemble() {
    let chunks = worker_script_chunks();
    assert!(
        chunks.len() >= 3,
        "worker script should require multiple argv chunks"
    );
    for chunk in &chunks {
        assert!(!chunk.is_empty());
        assert!(
            chunk.len() <= WORKER_SCRIPT_CHUNK_BYTES,
            "chunk exceeds limit: {}",
            chunk.len()
        );
    }
    assert_eq!(chunks.concat(), WORKER_SCRIPT);
    assert!(
        WORKER_SCRIPT.len() > 2 * WORKER_SCRIPT_CHUNK_BYTES,
        "combined worker script should exceed two chunks"
    );
}
