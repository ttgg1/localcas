use super::*;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "localcas-formulas-test-{}-{}-{}",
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

fn valid_formula(id: &str, title: &str) -> Formula {
    Formula {
        id: id.to_string(),
        title: title.to_string(),
        subject: "Mechanics".to_string(),
        topic: "Kinematics".to_string(),
        tags: vec!["motion".to_string()],
        level: "Introductory".to_string(),
        latex: r"v = \frac{dx}{dt}".to_string(),
        description: "Velocity is the time derivative of position.".to_string(),
        variables: vec![super::super::FormulaVariable {
            symbol: "v".to_string(),
            meaning: "velocity".to_string(),
            units: "m/s".to_string(),
        }],
        assumptions: vec!["Classical mechanics".to_string()],
        notes: vec!["SI units".to_string()],
        ..Default::default()
    }
}

#[test]
fn validation_reports_required_fields_invalid_latex_and_variable_rows() {
    let mut formula = valid_formula("", "Kinematic velocity");
    assert!(validate_formula(&formula).is_empty());

    formula.title.clear();
    formula.subject = "  ".into();
    formula.topic.clear();
    formula.description.clear();
    formula.latex = "   ".into();
    formula.variables = vec![super::super::FormulaVariable {
        symbol: "v".into(),
        meaning: "".into(),
        units: "m/s".into(),
    }];
    let errors = validate_formula(&formula);
    let fields: Vec<&str> = errors.iter().map(|e| e.field).collect();
    for field in [
        "title",
        "subject",
        "topic",
        "latex",
        "description",
        "variables",
    ] {
        assert!(
            fields.contains(&field),
            "missing error for {field}: {errors:?}"
        );
    }
    assert!(errors.iter().all(|error| !error.message.trim().is_empty()));
    assert!(errors
        .iter()
        .any(|error| error.message.to_lowercase().contains("title")));

    let mut bad_latex = valid_formula("x", "Bad LaTeX");
    bad_latex.latex = r"\frac{".into();
    let errors = validate_formula(&bad_latex);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].field, "latex");
    assert!(
        errors[0].message.to_lowercase().contains("latex"),
        "{:?}",
        errors[0]
    );

    let mut empty_variables = valid_formula("y", "Empty variables allowed");
    empty_variables.variables.clear();
    assert!(validate_formula(&empty_variables).is_empty());
}

#[test]
fn ids_are_collision_free_and_prefixed_user() {
    let existing = vec![
        valid_formula("user-1", "one"),
        valid_formula("user-2", "two"),
    ];
    let id = next_custom_id(&existing);
    assert!(id.starts_with("user-"));
    assert!(id != "user-1" && id != "user-2");
    let existing_with_gap = vec![
        valid_formula("user-1", "one"),
        valid_formula("user-3", "three"),
    ];
    let id = next_custom_id(&existing_with_gap);
    assert!(id != "user-1" && id != "user-3");
}

#[test]
fn create_update_delete_roundtrip_and_builtin_protection() {
    let root = TestDir::new("crud");
    let dir = root.path().join("config");
    let mut store = FormulaStore::load(&dir);
    assert!(store.custom.is_empty());

    let created = store
        .create_custom(&dir, valid_formula("", "First custom"))
        .unwrap();
    assert!(created.id.starts_with("user-"));
    assert_eq!(store.custom.len(), 1);
    assert!(dir.join(CUSTOM_FORMULAS_FILE).exists());
    let reloaded = FormulaStore::load(&dir);
    assert_eq!(reloaded.custom, store.custom);
    assert!(reloaded.is_custom(&created.id));
    assert!(reloaded.find(&created.id).is_some());

    let created2 = store
        .create_custom(&dir, valid_formula("ignored-id", "Second custom"))
        .unwrap();
    assert_ne!(created.id, created2.id);
    assert!(created2.id.starts_with("user-"));

    let mut edited = created.clone();
    edited.id = created.id.clone();
    edited.title = "Edited title".into();
    let updated = store.update_custom(&dir, edited.clone()).unwrap();
    assert_eq!(updated.id, created.id);
    assert_eq!(updated.title, "Edited title");
    assert_eq!(FormulaStore::load(&dir).custom[0].title, "Edited title");

    let mut invalid = valid_formula("", "Broken");
    invalid.latex = r"\sqrt{".into();
    let before = store.custom.clone();
    assert!(store.create_custom(&dir, invalid).is_err());
    assert_eq!(store.custom, before);

    let builtin_id = super::super::builtin_formulas()
        .first()
        .map(|f| f.id.clone())
        .unwrap_or_else(|| "mech-kinematics-v".to_string());
    let mut builtin_edit = valid_formula(&builtin_id, "Hack");
    builtin_edit.id = builtin_id.clone();
    assert!(store.update_custom(&dir, builtin_edit).is_err());
    assert!(store.delete_custom(&dir, &builtin_id).is_err());
    assert!(store.delete_custom(&dir, "missing-id").is_err());

    store.delete_custom(&dir, &created.id).unwrap();
    assert_eq!(store.custom.len(), 1);
    assert_eq!(store.custom[0].id, created2.id);
    assert_eq!(FormulaStore::load(&dir).custom.len(), 1);
}

#[test]
fn favorites_and_recent_roundtrip_cap_and_deduplicate() {
    let root = TestDir::new("meta");
    let dir = root.path().join("config");
    let mut store = FormulaStore::load(&dir);
    assert!(store.favorites.is_empty());
    assert!(store.recent.is_empty());

    assert!(store
        .toggle_favorite_persist(&dir, "mech-kinematics-v")
        .unwrap());
    assert!(store
        .toggle_favorite_persist(&dir, "thermo-ideal-gas-law")
        .unwrap());
    assert!(!store
        .toggle_favorite_persist(&dir, "mech-kinematics-v")
        .unwrap());
    let reloaded = FormulaStore::load(&dir);
    assert!(reloaded.favorites.contains("thermo-ideal-gas-law"));
    assert!(!reloaded.favorites.contains("mech-kinematics-v"));

    for index in 0..15 {
        store
            .record_recent_persist(&dir, &format!("id-{index}"))
            .unwrap();
    }
    store.record_recent_persist(&dir, "id-10").unwrap();
    assert_eq!(store.recent.len(), RECENT_CAP);
    assert_eq!(store.recent[0], "id-10");
    let unique: HashSet<&String> = store.recent.iter().collect();
    assert_eq!(unique.len(), store.recent.len());
    assert!(!store.recent.iter().any(|id| id == "id-0"));
    let reloaded = FormulaStore::load(&dir);
    assert_eq!(reloaded.recent, store.recent);
    assert_eq!(reloaded.favorites, store.favorites);

    record_recent(&mut store.recent, "id-14");
    assert_eq!(store.recent[0], "id-14");
    assert_eq!(store.recent.len(), RECENT_CAP);
    let mut favorites = HashSet::new();
    assert!(toggle_favorite(&mut favorites, "a"));
    assert!(!toggle_favorite(&mut favorites, "a"));
}

#[test]
fn missing_and_corrupt_files_fall_back_to_empty_defaults() {
    let root = TestDir::new("corrupt");
    let dir = root.path().join("missing");
    assert_eq!(FormulaStore::load(&dir), FormulaStore::default());

    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(CUSTOM_FORMULAS_FILE), "{ not json").unwrap();
    fs::write(dir.join(FORMULA_META_FILE), "definitely not json").unwrap();
    let store = FormulaStore::load(&dir);
    assert!(store.custom.is_empty());
    assert!(store.favorites.is_empty());
    assert!(store.recent.is_empty());

    // Wrong JSON shape also falls back.
    fs::write(dir.join(CUSTOM_FORMULAS_FILE), r#"{"not":"a list"}"#).unwrap();
    fs::write(
        dir.join(FORMULA_META_FILE),
        r#"{"favorites":"bad","recent":5}"#,
    )
    .unwrap();
    let store = FormulaStore::load(&dir);
    assert!(store.custom.is_empty());
    assert!(store.favorites.is_empty());
    assert!(store.recent.is_empty());
}

#[test]
fn atomic_write_creates_dirs_overwrites_and_cleans_up_on_failure() {
    let root = TestDir::new("atomic");
    let dir = root.path().join("nested").join("dir");
    let path = dir.join("data.json");
    atomic_write(&path, b"first").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "first");
    atomic_write(&path, b"second").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "second");

    // Make the destination a directory so the rename step fails after the
    // temp file was written. No temp files may be left behind.
    let blocked_dir = root.path().join("blocked");
    fs::create_dir_all(&blocked_dir).unwrap();
    let blocked_target = blocked_dir.join("data.json");
    fs::create_dir_all(&blocked_target).unwrap();
    assert!(atomic_write(&blocked_target, b"partial").is_err());
    let leftovers: Vec<String> = fs::read_dir(&blocked_dir)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "data.json")
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files left behind: {leftovers:?}"
    );
    assert!(blocked_target.is_dir());
}

#[test]
fn failed_create_does_not_update_memory_or_corrupt_existing_file() {
    let root = TestDir::new("failure");
    let dir = root.path().join("config");
    let mut store = FormulaStore::load(&dir);
    let created = store
        .create_custom(&dir, valid_formula("", "Persisted"))
        .unwrap();
    let file_before = fs::read_to_string(dir.join(CUSTOM_FORMULAS_FILE)).unwrap();

    // Replace the formulas file with a directory so saving fails.
    let blocked_dir = root.path().join("blocked");
    fs::create_dir_all(&blocked_dir).unwrap();
    fs::create_dir_all(blocked_dir.join(CUSTOM_FORMULAS_FILE)).unwrap();
    let mut blocked_store = FormulaStore::load(&blocked_dir);
    let err = blocked_store
        .create_custom(&blocked_dir, valid_formula("", "Nope"))
        .unwrap_err();
    assert!(!err.is_empty());
    assert!(blocked_store.custom.is_empty(), "memory rolled back");
    let leftovers: Vec<String> = fs::read_dir(&blocked_dir)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != CUSTOM_FORMULAS_FILE)
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files left behind: {leftovers:?}"
    );

    assert_eq!(
        fs::read_to_string(dir.join(CUSTOM_FORMULAS_FILE)).unwrap(),
        file_before
    );
    assert!(store.delete_custom(&dir, &created.id).is_ok());
}

#[test]
fn deleting_custom_formula_prunes_favorites_and_recent() {
    let root = TestDir::new("prune-meta");
    let dir = root.path().join("config");
    let mut store = FormulaStore::load(&dir);
    let first = store
        .create_custom(&dir, valid_formula("", "First to delete"))
        .unwrap();
    let second = store
        .create_custom(&dir, valid_formula("", "Second to keep"))
        .unwrap();
    store.toggle_favorite_persist(&dir, &first.id).unwrap();
    store.toggle_favorite_persist(&dir, &second.id).unwrap();
    store.record_recent_persist(&dir, &first.id).unwrap();
    store.record_recent_persist(&dir, &second.id).unwrap();
    store.record_recent_persist(&dir, &first.id).unwrap();
    assert_eq!(
        store.recent.first().map(String::as_str),
        Some(first.id.as_str())
    );

    store.delete_custom(&dir, &first.id).unwrap();
    assert!(!store.favorites.contains(&first.id));
    assert!(!store.recent.iter().any(|id| id == &first.id));
    assert!(store.favorites.contains(&second.id));
    assert_eq!(store.recent, vec![second.id.clone()]);

    let reloaded = FormulaStore::load(&dir);
    assert!(!reloaded.favorites.contains(&first.id));
    assert!(reloaded.favorites.contains(&second.id));
    assert_eq!(reloaded.recent, vec![second.id.clone()]);
    assert_eq!(reloaded.custom, vec![second]);
}

#[test]
fn save_custom_and_meta_are_readable_json() {
    let root = TestDir::new("json");
    let dir = root.path().join("config");
    let mut store = FormulaStore::load(&dir);
    let created = store
        .create_custom(&dir, valid_formula("", "JSON check"))
        .unwrap();
    let raw = fs::read_to_string(dir.join(CUSTOM_FORMULAS_FILE)).unwrap();
    let parsed: Vec<Formula> = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, created.id);

    store.toggle_favorite_persist(&dir, &created.id).unwrap();
    store.record_recent_persist(&dir, &created.id).unwrap();
    let meta_raw = fs::read_to_string(dir.join(FORMULA_META_FILE)).unwrap();
    let meta: FormulaMeta = serde_json::from_str(&meta_raw).unwrap();
    assert!(meta.favorites.contains(&created.id));
    assert_eq!(meta.recent, vec![created.id.clone()]);
}
