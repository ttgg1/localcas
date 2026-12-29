use super::*;
use crate::mathlang::CalculationKind;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let count = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "localcas-export-test-{}-{}-{}-{}",
            std::process::id(),
            name,
            nanos,
            count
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

fn calc(
    id: u64,
    input: &str,
    latex: Option<&str>,
    kind: CalculationKind,
    outcome: Outcome,
) -> HistoryEntry {
    HistoryEntry {
        id,
        backend: crate::cas::BackendId::Sage,
        input: input.to_string(),
        latex: latex.map(str::to_string),
        sage_display: format!("sage:{input}"),
        kind,
        outcome,
        created_at_secs: id,
    }
}

fn value(latex: Option<&str>, text: &str) -> Outcome {
    Outcome::Value {
        latex: latex.map(str::to_string),
        text: text.to_string(),
        stdout: String::new(),
    }
}

fn terminal_value(id: u64, input: &str, input_latex: &str, result_latex: &str) -> HistoryEntry {
    calc(
        id,
        input,
        Some(input_latex),
        CalculationKind::Expression,
        value(Some(result_latex), result_latex),
    )
}

fn pending(id: u64, input: &str) -> HistoryEntry {
    calc(
        id,
        input,
        Some(input),
        CalculationKind::Expression,
        Outcome::Pending,
    )
}

fn plain_template() -> &'static str {
    "// LOCALCAS_HISTORY_BODY\n"
}

fn output_config(root: &Path, timestamp: u64) -> ExportOutputConfig {
    ExportOutputConfig {
        downloads_dir: Some(root.join("downloads")),
        fallback_dir: root.join("data"),
        timestamp_override: Some(timestamp),
    }
}

fn request(
    format: ExportFormat,
    entries: Vec<HistoryEntry>,
    output: ExportOutputConfig,
) -> ExportRequest {
    ExportRequest {
        format,
        entries,
        typst_template: None,
        latex_preamble: None,
        pandoc: None,
        typst_program: "typst".to_string(),
        timeout: Duration::from_secs(10),
        clean: false,
        output,
    }
}

fn fake_pandoc(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("fake-pandoc");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).unwrap();
    path
}

fn tool_available(path: &str) -> bool {
    Path::new(path).is_file()
        && Command::new(path)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
}

fn sample_entries_with_plot(plot_path: Option<PathBuf>) -> Vec<HistoryEntry> {
    let mut entries = vec![
        terminal_value(1, "2 + 5", "2 + 5", "7"),
        terminal_value(2, "x^2 + 1 = 0", "x^{2} + 1 = 0", "x = i"),
        calc(
            3,
            "sage: factor(x^2 - 1)",
            None,
            CalculationKind::RawSage,
            value(Some("x^{2} - 1"), "x^2 - 1"),
        ),
        calc(
            4,
            "1 / 0",
            Some(r"\frac{1}{0}"),
            CalculationKind::Expression,
            Outcome::Error {
                message: "division by zero".to_string(),
            },
        ),
        calc(
            5,
            "sin(x)",
            Some(r"\sin\left(x\right)"),
            CalculationKind::Expression,
            Outcome::Cancelled,
        ),
    ];
    if let Some(path) = plot_path {
        entries.push(calc(
            6,
            "plot(sin(x))",
            Some(r"\operatorname{plot}\left(\sin\left(x\right)\right)"),
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: path,
                background: [250, 250, 250],
            },
        ));
        entries.push(calc(
            7,
            "plot(cos(x))",
            Some(r"\operatorname{plot}\left(\cos\left(x\right)\right)"),
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: PathBuf::from("/nonexistent/localcas-missing-plot.png"),
                background: [10, 20, 30],
            },
        ));
    }
    entries
}

fn write_transparent_test_png(path: &Path) {
    // Pixel 0 is fully transparent; pixel 1 is opaque red.
    let rgba = vec![0, 0, 0, 0, 255, 0, 0, 255];
    image::save_buffer_with_format(
        path,
        &rgba,
        2,
        1,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .unwrap();
}

#[test]
fn latex_relation_rule_covers_expressions_assignments_solves_odes_transforms_and_matrices() {
    let entries = vec![
        terminal_value(1, "2 + 5", "2 + 5", "7"),
        calc(
            2,
            "a = 5",
            Some("a = 5"),
            CalculationKind::Assignment { name: "a".into() },
            value(Some("5"), "5"),
        ),
        calc(
            3,
            "phi = const",
            Some(r"\phi = \mathrm{const}"),
            CalculationKind::Constant { name: "phi".into() },
            value(Some(r"\phi"), "phi"),
        ),
        calc(
            4,
            "solve(x^2 = -1, x)",
            Some(r"\operatorname{solve}\left(x^{2} = -1, x\right)"),
            CalculationKind::Expression,
            value(Some("x = i"), "x = i"),
        ),
        calc(
            5,
            "y' == k*y",
            Some("y'(x) = k y(x)"),
            CalculationKind::Expression,
            value(Some("y(x) = C_{1} e^{k x}"), "y(x) = C1*e^(k*x)"),
        ),
        calc(
            6,
            "laplace(1, t, s)",
            Some(r"\operatorname{laplace}\left(1, t, s\right)"),
            CalculationKind::Expression,
            value(Some(r"\frac{1}{s}"), "1/s"),
        ),
        calc(
            7,
            "[1, 2, 3]",
            Some(r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}"),
            CalculationKind::Expression,
            value(
                Some(r"\begin{pmatrix} 1 \\ 2 \\ 3 \end{pmatrix}"),
                "[1, 2, 3]",
            ),
        ),
        terminal_value(8, "x^2 = -1", "x^{2} = -1", "x = i"),
    ];
    let doc = render_latex_document(&entries, None).unwrap();

    let line = |needle: &str| {
        doc.lines()
            .find(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("missing line containing {needle:?} in:\n{doc}"))
    };
    assert!(line("2 + 5").contains("2 + 5 = 7"));
    assert!(!line("2 + 5").contains(r"\Rightarrow"));
    assert!(line("a = 5").contains("a = 5 = 5"));
    assert!(line(r"\mathrm{const}").contains("="));
    assert!(!line(r"\mathrm{const}").contains(r"\Rightarrow"));
    assert!(line("x^{2} = -1, x").contains(r"\Rightarrow"));
    assert!(line("y'(x)").contains(r"\Rightarrow"));
    assert!(line("laplace").contains(r"\Rightarrow"));
    assert!(line("pmatrix").contains("="));
    assert!(!line("pmatrix").contains(r"\Rightarrow"));
    let equation_lines: Vec<_> = doc.lines().filter(|l| l.contains("x = i")).collect();
    assert_eq!(equation_lines.len(), 2);
    assert!(equation_lines.iter().all(|l| l.contains(r"\Rightarrow")));
}

#[test]
fn renderers_keep_chronological_order_skip_pending_and_one_block_per_entry() {
    let entries = vec![
        terminal_value(1, "first", "first", "1"),
        pending(2, "still pending"),
        terminal_value(3, "second", "second", "2"),
    ];
    let latex = render_latex_document(&entries, None).unwrap();
    assert!(!latex.contains("still pending"));
    let first = latex.find("first").unwrap();
    let second = latex.find("second").unwrap();
    assert!(first < second);
    assert_eq!(latex.matches(r"\[").count(), 2);

    let typst =
        render_typst_document(&entries, Some(plain_template()), |s| Ok(s.to_string())).unwrap();
    assert!(!typst.contains("still pending"));
    let first = typst.find("first").unwrap();
    let second = typst.find("second").unwrap();
    assert!(first < second);
    assert_eq!(
        typst
            .trim()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .count(),
        2
    );
}

#[test]
fn empty_or_pending_only_history_is_rejected_without_writing() {
    let empty: Vec<HistoryEntry> = Vec::new();
    assert!(!has_exportable_history(&empty));
    assert!(render_latex_document(&empty, None)
        .unwrap_err()
        .to_lowercase()
        .contains("nothing"));
    assert!(
        render_typst_document(&empty, Some(plain_template()), |s| Ok(s.to_string()))
            .unwrap_err()
            .to_lowercase()
            .contains("nothing")
    );

    let only_pending = vec![pending(1, "working")];
    assert!(!has_exportable_history(&only_pending));
    assert!(render_latex_document(&only_pending, None)
        .unwrap_err()
        .to_lowercase()
        .contains("nothing"));

    let dir = TestDir::new("empty-export");
    let output = output_config(dir.path(), 1700000000);
    let downloads = output.downloads_dir.clone().unwrap();
    let err = run_export(&request(ExportFormat::Latex, only_pending, output), None).unwrap_err();
    assert!(err.to_lowercase().contains("nothing"));
    assert!(!downloads.exists() || fs::read_dir(&downloads).unwrap().next().is_none());
}

#[test]
fn raw_sage_is_safely_escaped_in_latex_and_typst() {
    let raw_input = "sage: x = \"# $ % & _ { } \\end{document}";
    let raw = calc(
        1,
        raw_input,
        None,
        CalculationKind::RawSage,
        value(None, "# $ % & _ { } \\"),
    );
    let latex = render_latex_document(std::slice::from_ref(&raw), None).unwrap();
    assert_eq!(
        latex.matches(r"\end{document}").count(),
        1,
        "raw Sage must not inject an extra document end:\n{latex}"
    );
    assert!(latex.contains(r"\textbackslash{}end\{document\}"));
    assert!(latex.contains(r"\textbackslash{}"));
    for escaped in [r"\#", r"\$", r"\%", r"\&", r"\_", r"\{", r"\}"] {
        assert!(
            latex.contains(escaped),
            "missing escaped {escaped:?} in:\n{latex}"
        );
    }

    let typst =
        render_typst_document(&[raw], Some(plain_template()), |s| Ok(s.to_string())).unwrap();
    assert!(typst.contains(r##"#raw("sage: x = \"# $ % & _ { } \\end{document}")"##));
    assert!(typst.contains(r##"#raw("# $ % & _ { } \\")"##));
    assert_eq!(typst.matches("#raw(").count(), 2);
}

#[test]
fn typst_renderer_covers_relations_errors_cancelled_and_plots() {
    let dir = TestDir::new("typst-content");
    let plot_path = dir.path().join("plot.png");
    fs::write(&plot_path, b"not decoded by pure renderer").unwrap();
    let missing_path = dir.path().join("missing-plot.png");

    let entries = vec![
        terminal_value(1, "2 + 5", "2 + 5", "7"),
        terminal_value(2, "solve(x^2 = -1, x)", "solve(x^2 = -1, x)", "x = i"),
        calc(
            3,
            "sage: factor(x^2 - 1)",
            None,
            CalculationKind::RawSage,
            value(Some("x + 1"), "x + 1"),
        ),
        calc(
            4,
            "1 / 0",
            Some("1 / 0"),
            CalculationKind::Expression,
            Outcome::Error {
                message: "division by zero".to_string(),
            },
        ),
        calc(
            5,
            "sin(x)",
            Some("sin(x)"),
            CalculationKind::Expression,
            Outcome::Cancelled,
        ),
        calc(
            6,
            "plot(sin(x))",
            Some("plot(sin(x))"),
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: plot_path.clone(),
                background: [250, 250, 250],
            },
        ),
        calc(
            7,
            "plot(cos(x))",
            Some("plot(cos(x))"),
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: missing_path,
                background: [10, 20, 30],
            },
        ),
    ];
    let template = "// CUSTOM_PREFIX\n// LOCALCAS_HISTORY_BODY\n// CUSTOM_SUFFIX\n";
    let typst = render_typst_document(&entries, Some(template), |s| Ok(s.to_string())).unwrap();
    assert!(typst.contains("// CUSTOM_PREFIX"));
    assert!(typst.contains("// CUSTOM_SUFFIX"));
    assert!(!typst.contains(TYPST_TEMPLATE_MARKER));
    assert!(typst.contains("$ 2 + 5 = 7 $"));
    assert!(typst.contains("$ solve(x^2 = -1, x) => x = i $"));
    assert!(typst.contains("#raw(\"sage: factor(x^2 - 1)\") = $ x + 1 $"));
    assert!(typst.contains("$ 1 / 0 $ #raw(\"=> error: division by zero\")"));
    assert!(typst.contains("$ sin(x) $ #raw(\"=> cancelled\")"));
    assert!(typst.contains("#image(\""), "typst:\n{typst}");
    assert!(typst.contains("plot.png"));
    assert!(typst.contains("Plot unavailable"));
    assert!(typst.contains("plot(cos(x))"));
}

#[test]
fn typst_template_resolution_supports_bundled_inline_and_file_paths() {
    let bundled = resolve_typst_template(None).unwrap();
    assert!(bundled.contains(TYPST_TEMPLATE_MARKER));
    assert!(bundled.contains("localcas — Calculation history"));
    assert!(bundled.contains("Atkinson Hyperlegible"));
    assert!(bundled.contains("Libertinus"));
    assert!(bundled.contains("STIX Two Math"));
    assert!(bundled.contains("grape-suite"));
    assert!(bundled.contains("MIT"));
    assert!(!bundled.contains("#import \"@preview"));
    assert_eq!(
        resolve_typst_template(Some("   ")).unwrap(),
        bundled,
        "blank template falls back to bundled"
    );

    let inline =
        resolve_typst_template(Some("// INLINE_TEMPLATE\n// LOCALCAS_HISTORY_BODY\n")).unwrap();
    assert!(inline.contains("INLINE_TEMPLATE"));

    let dir = TestDir::new("template-resolution");
    let file = dir.path().join("custom.typ");
    fs::write(&file, "// FILE_TEMPLATE\n// LOCALCAS_HISTORY_BODY\n").unwrap();
    let from_file = resolve_typst_template(Some(file.to_str().unwrap())).unwrap();
    assert!(from_file.contains("FILE_TEMPLATE"));
    assert!(!from_file.contains("INLINE_TEMPLATE"));

    let err = resolve_typst_template(Some("// no marker here")).unwrap_err();
    assert!(err.contains(TYPST_TEMPLATE_MARKER), "err: {err}");
    assert!(err.to_lowercase().contains("marker"), "err: {err}");

    let entry = terminal_value(1, "2 + 5", "2 + 5", "7");
    let err =
        render_typst_document(&[entry], Some("// no marker"), |s| Ok(s.to_string())).unwrap_err();
    assert!(err.contains(TYPST_TEMPLATE_MARKER));
}

#[test]
fn latex_preamble_resolution_and_custom_render() {
    let default = resolve_latex_preamble(None);
    for needle in [
        r"\documentclass",
        "amsmath",
        "amssymb",
        "geometry",
        "graphicx",
        "localcas --- Calculation history",
    ] {
        assert!(
            default.contains(needle),
            "missing {needle:?} in:\n{default}"
        );
    }
    assert_eq!(resolve_latex_preamble(Some("  ")), default);

    let inline = resolve_latex_preamble(Some("\\newcommand{\\foo}{bar}"));
    assert_eq!(inline, "\\newcommand{\\foo}{bar}");

    let dir = TestDir::new("preamble-resolution");
    let file = dir.path().join("preamble.tex");
    fs::write(&file, "% FILE_PREAMBLE\n\\documentclass{article}\n").unwrap();
    let from_file = resolve_latex_preamble(Some(file.to_str().unwrap()));
    assert!(from_file.contains("FILE_PREAMBLE"));

    let entry = terminal_value(1, "2 + 5", "2 + 5", "7");
    let doc = render_latex_document(&[entry], Some(file.to_str().unwrap())).unwrap();
    assert!(doc.starts_with("% FILE_PREAMBLE"));
    assert!(
        !doc.contains("amsmath"),
        "custom preamble must replace built-in"
    );
    assert!(doc.contains("\\begin{document}"));
    assert!(doc.contains("\\end{document}"));
    assert!(doc.contains("\\[ 2 + 5 = 7 \\]"));
}

#[test]
fn output_location_respects_xdg_downloads_home_and_collisions() {
    use std::ffi::OsString;

    assert_eq!(
        resolve_downloads_dir(
            Some(OsString::from("/xdg/downloads")),
            Some("/home/u".into())
        ),
        Some(PathBuf::from("/xdg/downloads"))
    );
    assert_eq!(
        resolve_downloads_dir(Some(OsString::new()), Some("/home/u".into())),
        Some(PathBuf::from("/home/u/Downloads"))
    );
    assert_eq!(resolve_downloads_dir(None, None), None);

    let dir = TestDir::new("output-names");
    let first = choose_output_path(dir.path(), 1700000000, "tex");
    assert_eq!(
        first.file_name().and_then(|n| n.to_str()),
        Some("localcas-history-1700000000.tex")
    );
    fs::write(&first, "existing").unwrap();
    let second = choose_output_path(dir.path(), 1700000000, "tex");
    assert_eq!(
        second.file_name().and_then(|n| n.to_str()),
        Some("localcas-history-1700000000-1.tex")
    );
    fs::write(&second, "existing").unwrap();
    let third = choose_output_path(dir.path(), 1700000000, "tex");
    assert_eq!(
        third.file_name().and_then(|n| n.to_str()),
        Some("localcas-history-1700000000-2.tex")
    );
}

#[test]
fn atomic_write_is_complete_and_failure_leaves_no_partial_file() {
    let dir = TestDir::new("atomic");
    let target = dir.path().join("nested").join("result.tex");
    write_file_atomic(&target, b"hello world").unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"hello world");
    let entries: Vec<_> = fs::read_dir(target.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, vec![std::ffi::OsString::from("result.tex")]);

    let blocked_target = dir.path().join("is-a-directory");
    fs::create_dir_all(&blocked_target).unwrap();
    let err = write_file_atomic(&blocked_target, b"partial data").unwrap_err();
    assert!(blocked_target.is_dir());
    assert!(
        err.kind() == std::io::ErrorKind::IsADirectory || err.raw_os_error().is_some(),
        "unexpected error: {err}"
    );
    let leftovers: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| name.to_string_lossy().starts_with('.'))
        .collect();
    assert!(leftovers.is_empty(), "temp files leaked: {leftovers:?}");
}

#[test]
fn export_writes_to_downloads_and_falls_back_when_downloads_blocked() {
    let dir = TestDir::new("locations");
    let entries = vec![terminal_value(1, "2 + 5", "2 + 5", "7")];

    let output = output_config(dir.path(), 1700000000);
    let downloads = output.downloads_dir.clone().unwrap();
    let path = run_export(&request(ExportFormat::Latex, entries.clone(), output), None).unwrap();
    assert_eq!(path, downloads.join("localcas-history-1700000000.tex"));
    assert!(path.exists());
    let contents = fs::read_to_string(&path).unwrap();
    assert!(contents.contains("\\begin{document}"));
    assert!(contents.contains("\\[ 2 + 5 = 7 \\]"));
    assert!(contents.contains("\\end{document}"));

    // A second export in the same second gets a collision suffix.
    let second = run_export(
        &request(
            ExportFormat::Latex,
            entries.clone(),
            ExportOutputConfig {
                downloads_dir: Some(downloads.clone()),
                fallback_dir: dir.path().join("data"),
                timestamp_override: Some(1700000000),
            },
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        second.file_name().and_then(|n| n.to_str()),
        Some("localcas-history-1700000000-1.tex")
    );

    let blocked = dir.path().join("blocked-downloads");
    fs::write(&blocked, "a file blocks directory creation").unwrap();
    let fallback = dir.path().join("fallback-data");
    let path = run_export(
        &request(
            ExportFormat::Latex,
            entries,
            ExportOutputConfig {
                downloads_dir: Some(blocked),
                fallback_dir: fallback.clone(),
                timestamp_override: Some(1700000002),
            },
        ),
        None,
    )
    .unwrap();
    assert_eq!(path, fallback.join("localcas-history-1700000002.tex"));
    assert!(path.exists());
}

#[test]
fn missing_tools_and_hanging_commands_fail_cleanly_without_partial_files() {
    let dir = TestDir::new("missing-tools");
    let entries = vec![terminal_value(1, "2 + 5", "2 + 5", "7")];
    let fake = fake_pandoc(dir.path(), "cat");

    // Missing pandoc for Typst export.
    let output = output_config(dir.path(), 1700000003);
    let downloads = output.downloads_dir.clone().unwrap();
    let mut req = request(ExportFormat::Typst, entries.clone(), output);
    req.pandoc = Some("/nonexistent/localcas-pandoc".to_string());
    let err = run_export(&req, None).unwrap_err();
    assert!(err.contains("/nonexistent/localcas-pandoc"), "err: {err}");
    assert!(err.to_lowercase().contains("install"), "err: {err}");
    assert!(err.contains("Settings"), "err: {err}");
    assert!(!downloads.exists() || fs::read_dir(&downloads).unwrap().next().is_none());

    // Missing typst for PDF export (writes no partial output).
    let output = output_config(dir.path(), 1700000004);
    let downloads = output.downloads_dir.clone().unwrap();
    let mut req = request(ExportFormat::Pdf, entries.clone(), output);
    req.pandoc = Some(fake.to_string_lossy().into_owned());
    req.typst_program = "/nonexistent/localcas-typst".to_string();
    let err = run_export(&req, None).unwrap_err();
    assert!(err.contains("/nonexistent/localcas-typst"), "err: {err}");
    assert!(err.to_lowercase().contains("typst"), "err: {err}");
    assert!(
        !downloads.exists()
            || fs::read_dir(&downloads)
                .unwrap()
                .filter_map(Result::ok)
                .all(|entry| entry.file_name().to_string_lossy().starts_with('.'))
    );

    // Hanging pandoc is killed/reaped after the bounded timeout.
    let hanging = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/hanging-pandoc")
        .to_string_lossy()
        .into_owned();
    let output = output_config(dir.path(), 1700000005);
    let mut req = request(ExportFormat::Typst, entries, output);
    req.pandoc = Some(hanging);
    req.timeout = Duration::from_millis(180);
    let started = Instant::now();
    let err = run_export(&req, None).unwrap_err();
    let elapsed = started.elapsed();
    assert!(err.contains("timed out"), "err: {err}");
    assert!(
        elapsed < Duration::from_secs(3),
        "timed-out export took {elapsed:?}"
    );
}

#[test]
fn export_manager_blocks_concurrent_exports_and_honors_cancel() {
    let dir = TestDir::new("manager-cancel");
    let entries = vec![terminal_value(1, "2 + 5", "2 + 5", "7")];
    let hanging = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/hanging-pandoc")
        .to_string_lossy()
        .into_owned();
    let mut req = request(
        ExportFormat::Typst,
        entries,
        output_config(dir.path(), 1700000006),
    );
    req.pandoc = Some(hanging);
    req.timeout = Duration::from_secs(5);

    let ctx = egui::Context::default();
    let mut manager = ExportManager::new();
    assert!(!manager.is_running());
    let started = Instant::now();
    assert!(manager.start(&ctx, req.clone()));
    assert!(
        started.elapsed() < Duration::from_millis(250),
        "start must not block the UI thread"
    );
    assert!(manager.is_running());
    assert!(!manager.start(&ctx, req.clone()), "one export at a time");

    std::thread::sleep(Duration::from_millis(40));
    manager.cancel();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        manager.poll();
        if !manager.is_running() {
            break;
        }
        assert!(Instant::now() < deadline, "cancelled export did not finish");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!manager.is_running());
    assert!(manager.last_was_cancelled());
    match manager.last_result() {
        Some(Err(message)) => assert!(message.contains("cancelled"), "message: {message}"),
        other => panic!("expected cancellation error, got {other:?}"),
    }
    manager.dismiss();
    assert!(manager.last_result().is_none());
    assert!(!manager.last_was_cancelled());
}

#[test]
fn export_manager_rejects_empty_history_and_surfaces_success() {
    let dir = TestDir::new("manager-success");
    let output = output_config(dir.path(), 1700000007);
    let downloads = output.downloads_dir.clone().unwrap();
    let ctx = egui::Context::default();
    let mut manager = ExportManager::new();

    let empty = request(ExportFormat::Latex, Vec::new(), output.clone());
    assert!(!manager.start(&ctx, empty));
    assert!(!manager.is_running());

    let req = request(
        ExportFormat::Latex,
        vec![terminal_value(1, "2 + 5", "2 + 5", "7")],
        output,
    );
    assert!(manager.start(&ctx, req));
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        manager.poll();
        if !manager.is_running() {
            break;
        }
        assert!(Instant::now() < deadline, "export did not finish");
        std::thread::sleep(Duration::from_millis(10));
    }
    match manager.last_result() {
        Some(Ok(path)) => {
            assert_eq!(path, &downloads.join("localcas-history-1700000007.tex"));
            assert!(path.exists());
        }
        other => panic!("expected success, got {other:?}"),
    }
}

#[test]
fn real_typst_export_compiles_and_respects_custom_and_broken_templates() {
    if !tool_available("/usr/bin/typst") || !tool_available("/usr/bin/pandoc") {
        eprintln!("skipping real Typst export test: /usr/bin/typst or /usr/bin/pandoc unavailable");
        return;
    }
    let dir = TestDir::new("real-typst");
    let plot_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/localcas.png");
    let entries = sample_entries_with_plot(Some(plot_src));
    let output = output_config(dir.path(), 1700010000);
    let downloads = output.downloads_dir.clone().unwrap();
    let mut req = request(ExportFormat::Typst, entries.clone(), output);
    req.pandoc = Some("/usr/bin/pandoc".to_string());
    req.typst_program = "/usr/bin/typst".to_string();
    req.timeout = Duration::from_secs(20);

    let typ_path = run_export(&req, None).unwrap();
    assert_eq!(typ_path.extension().and_then(|e| e.to_str()), Some("typ"));
    let source = fs::read_to_string(&typ_path).unwrap();
    assert!(source.contains("localcas — Calculation history"));
    assert!(!source.contains(TYPST_TEMPLATE_MARKER));
    assert!(source.contains("=>"));
    assert!(source.contains("#image("));
    assert!(source.contains("Plot unavailable"));
    let asset_dir = downloads.join("localcas-history-1700010000-assets");
    assert!(asset_dir.is_dir(), "plot assets directory missing");

    let pdf_path = dir.path().join("typst-check.pdf");
    let status = Command::new("/usr/bin/typst")
        .args(["compile"])
        .arg(&typ_path)
        .arg(&pdf_path)
        .output()
        .expect("run typst");
    assert!(
        status.status.success(),
        "typst compile failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let pdf = fs::read(&pdf_path).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert!(pdf.len() > 500);

    // Custom template path override is used verbatim.
    let custom = dir.path().join("custom.typ");
    fs::write(
        &custom,
        "// CUSTOM_TYPST_SENTINEL\n#set page(width: 10cm, height: 10cm)\n// LOCALCAS_HISTORY_BODY\n",
    )
    .unwrap();
    let mut req = request(
        ExportFormat::Typst,
        vec![terminal_value(1, "2 + 5", "2 + 5", "7")],
        output_config(dir.path(), 1700010001),
    );
    req.pandoc = Some("/usr/bin/pandoc".to_string());
    req.typst_template = Some(custom.to_string_lossy().into_owned());
    let custom_path = run_export(&req, None).unwrap();
    let custom_source = fs::read_to_string(&custom_path).unwrap();
    assert!(custom_source.contains("CUSTOM_TYPST_SENTINEL"));
    let custom_pdf = dir.path().join("custom-check.pdf");
    let status = Command::new("/usr/bin/typst")
        .arg("compile")
        .arg(&custom_path)
        .arg(&custom_pdf)
        .output()
        .expect("run typst");
    assert!(
        status.status.success(),
        "custom typst compile failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );

    // Missing marker is a clear template error and writes nothing.
    let mut req = request(
        ExportFormat::Typst,
        vec![terminal_value(1, "2 + 5", "2 + 5", "7")],
        output_config(dir.path(), 1700010002),
    );
    req.pandoc = Some("/usr/bin/pandoc".to_string());
    req.typst_template = Some("// no marker".to_string());
    let err = run_export(&req, None).unwrap_err();
    assert!(err.contains(TYPST_TEMPLATE_MARKER), "err: {err}");

    // Broken template content fails in typst compile with stderr summary.
    let mut req = request(
        ExportFormat::Pdf,
        vec![terminal_value(1, "2 + 5", "2 + 5", "7")],
        output_config(dir.path(), 1700010003),
    );
    req.pandoc = Some("/usr/bin/pandoc".to_string());
    req.typst_program = "/usr/bin/typst".to_string();
    req.typst_template = Some(
        "// LOCALCAS_HISTORY_BODY\n#let broken = definitely_unknown_typst_symbol\n".to_string(),
    );
    let err = run_export(&req, None).unwrap_err();
    assert!(err.contains("typst"), "err: {err}");
    assert!(
        err.contains("definitely_unknown_typst_symbol"),
        "stderr summary missing: {err}"
    );
    let out = dir.path().join("downloads");
    assert!(
        !out.exists()
            || fs::read_dir(&out)
                .unwrap()
                .filter_map(Result::ok)
                .all(|entry| !entry.file_name().to_string_lossy().ends_with(".pdf"))
    );
}

#[test]
fn real_pdf_export_via_typst_starts_with_pdf_header_and_cleans_temp_files() {
    if !tool_available("/usr/bin/typst") || !tool_available("/usr/bin/pandoc") {
        eprintln!("skipping real PDF export test: /usr/bin/typst or /usr/bin/pandoc unavailable");
        return;
    }
    let dir = TestDir::new("real-pdf");
    let plot_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/localcas.png");
    let entries = sample_entries_with_plot(Some(plot_src));
    let output = output_config(dir.path(), 1700010004);
    let downloads = output.downloads_dir.clone().unwrap();
    let mut req = request(ExportFormat::Pdf, entries, output);
    req.pandoc = Some("/usr/bin/pandoc".to_string());
    req.typst_program = "/usr/bin/typst".to_string();
    req.timeout = Duration::from_secs(20);
    let pdf_path = run_export(&req, None).unwrap();
    assert_eq!(pdf_path, downloads.join("localcas-history-1700010004.pdf"));
    let pdf = fs::read(&pdf_path).unwrap();
    assert!(pdf.starts_with(b"%PDF"), "not a PDF");
    assert!(pdf.len() > 1000);
    let entries: Vec<_> = fs::read_dir(&downloads)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries.len(), 1, "unexpected files: {entries:?}");

    // Missing typst executable fails cleanly without writing output.
    let mut req = request(
        ExportFormat::Pdf,
        vec![terminal_value(1, "2 + 5", "2 + 5", "7")],
        output_config(dir.path(), 1700010005),
    );
    req.pandoc = Some("/usr/bin/pandoc".to_string());
    req.typst_program = "/nonexistent/localcas-typst".to_string();
    let err = run_export(&req, None).unwrap_err();
    assert!(err.contains("/nonexistent/localcas-typst"), "err: {err}");
    assert!(!dir
        .path()
        .join("downloads/localcas-history-1700010005.pdf")
        .exists());
}

#[test]
fn real_pdflatex_compiles_generated_tex_with_default_and_custom_preamble() {
    if !tool_available("/usr/bin/pdflatex") {
        eprintln!("skipping real pdflatex export test: /usr/bin/pdflatex unavailable");
        return;
    }
    let dir = TestDir::new("real-tex");
    let plot_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/localcas.png");
    let entries = sample_entries_with_plot(Some(plot_src));
    let output = output_config(dir.path(), 1700010006);
    let tex_path =
        run_export(&request(ExportFormat::Latex, entries.clone(), output), None).unwrap();
    let tex = fs::read_to_string(&tex_path).unwrap();
    assert!(tex.contains("\\begin{document}"));
    assert!(tex.contains("\\end{document}"));
    assert!(tex.contains("\\Rightarrow"));
    assert!(tex.contains("\\includegraphics"));
    assert!(tex.contains("Plot unavailable"));

    let pdf_dir = dir.path().join("pdflatex-out");
    fs::create_dir_all(&pdf_dir).unwrap();
    let output = Command::new("/usr/bin/pdflatex")
        .args(["-interaction=nonstopmode", "-halt-on-error"])
        .arg(format!("-output-directory={}", pdf_dir.display()))
        .arg(&tex_path)
        .output()
        .expect("run pdflatex");
    assert!(
        output.status.success(),
        "pdflatex failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let pdf = fs::read(pdf_dir.join("localcas-history-1700010006.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert!(pdf.len() > 500);

    let preamble_file = dir.path().join("custom-preamble.tex");
    fs::write(
        &preamble_file,
        "% CUSTOM_PREAMBLE_SENTINEL\n\\documentclass{article}\n\\usepackage{amsmath}\n\\usepackage{amssymb}\n\\usepackage{graphicx}\n\\usepackage[margin=1.5cm]{geometry}\n",
    )
    .unwrap();
    let mut req = request(
        ExportFormat::Latex,
        vec![terminal_value(1, "2 + 5", "2 + 5", "7")],
        output_config(dir.path(), 1700010007),
    );
    req.latex_preamble = Some(preamble_file.to_string_lossy().into_owned());
    let custom_tex_path = run_export(&req, None).unwrap();
    let custom_tex = fs::read_to_string(&custom_tex_path).unwrap();
    assert!(custom_tex.starts_with("% CUSTOM_PREAMBLE_SENTINEL"));
    assert!(!custom_tex.contains("lmodern"));
    let custom_pdf_dir = dir.path().join("pdflatex-custom-out");
    fs::create_dir_all(&custom_pdf_dir).unwrap();
    let output = Command::new("/usr/bin/pdflatex")
        .args(["-interaction=nonstopmode", "-halt-on-error"])
        .arg(format!("-output-directory={}", custom_pdf_dir.display()))
        .arg(&custom_tex_path)
        .output()
        .expect("run pdflatex");
    assert!(
        output.status.success(),
        "custom pdflatex failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn clean_renderers_emit_only_typeset_math_and_existing_plot_images() {
    let dir = TestDir::new("clean-render");
    let plot_path = dir.path().join("plot.png");
    fs::write(&plot_path, b"plot image bytes").unwrap();
    let entries = vec![
        terminal_value(1, "2 + 5", "2 + 5", "7"),
        terminal_value(2, "x^2 + 1 = 0", "x^{2} + 1 = 0", "x = i"),
        calc(
            3,
            "sage: factor(x^2 - 1)",
            None,
            CalculationKind::RawSage,
            value(Some("x^{2} - 1"), "x^2 - 1"),
        ),
        calc(
            4,
            "plain input",
            Some("plain input"),
            CalculationKind::Expression,
            value(None, "plain fallback"),
        ),
        calc(
            5,
            "stdout only",
            Some("stdout only"),
            CalculationKind::Expression,
            Outcome::Value {
                latex: None,
                text: String::new(),
                stdout: "some stdout".to_string(),
            },
        ),
        calc(
            6,
            "1 / 0",
            Some("1 / 0"),
            CalculationKind::Expression,
            Outcome::Error {
                message: "division by zero".to_string(),
            },
        ),
        calc(
            7,
            "z + 9",
            Some("z + 9"),
            CalculationKind::Expression,
            Outcome::Cancelled,
        ),
        pending(8, "pending input"),
        calc(
            9,
            "plot(sin(x))",
            Some("plot(sin(x))"),
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: plot_path.clone(),
                background: [250, 250, 250],
            },
        ),
        calc(
            10,
            "plot(cos(x))",
            Some("plot(cos(x))"),
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: dir.path().join("missing-plot.png"),
                background: [10, 20, 30],
            },
        ),
        calc(
            11,
            "sage: plot(sin(x))",
            None,
            CalculationKind::RawSage,
            Outcome::Plot {
                image_path: plot_path.clone(),
                background: [250, 250, 250],
            },
        ),
    ];

    // Full export is unchanged and still includes every terminal entry.
    let full_typst =
        render_typst_document(&entries, Some(plain_template()), |s| Ok(s.to_string())).unwrap();
    assert!(full_typst.contains("#raw(\"sage: factor(x^2 - 1)\")"));
    assert!(full_typst.contains("plain fallback"));
    assert!(full_typst.contains("some stdout"));
    assert!(full_typst.contains("=> error: division by zero"));
    assert!(full_typst.contains("=> cancelled"));
    assert!(full_typst.contains("Plot unavailable: plot(cos(x))"));

    let latex = render_latex_document_with_clean(&entries, None, true).unwrap();
    for kept in ["2 + 5 = 7", r"\Rightarrow", "x = i", r"\includegraphics"] {
        assert!(
            latex.contains(kept),
            "clean LaTeX missing {kept:?}:\n{latex}"
        );
    }
    for omitted in [
        "sage:",
        "factor(x",
        "plain input",
        "plain fallback",
        "some stdout",
        "1 / 0",
        "division by zero",
        "z + 9",
        "Plot unavailable",
        "missing-plot",
        "plot(cos(x))",
        "pending input",
        "cancelled",
    ] {
        assert!(
            !latex.contains(omitted),
            "clean LaTeX leaked {omitted:?}:\n{latex}"
        );
    }
    let first = latex.find("2 + 5 = 7").unwrap();
    let plot = latex.find("\\includegraphics").unwrap();
    assert!(first < plot, "chronological order broken:\n{latex}");
    // Keep math entries 1, 2, 9, plus the image from raw plot entry 11
    // (which has no typeset input).
    assert_eq!(latex.matches(r"\[").count(), 3);

    let typst = render_typst_document_with_clean(&entries, Some(plain_template()), true, |s| {
        Ok(s.to_string())
    })
    .unwrap();
    for kept in ["$ 2 + 5 = 7 $", "$ x^{2} + 1 = 0 => x = i $", "#image("] {
        assert!(
            typst.contains(kept),
            "clean Typst missing {kept:?}:\n{typst}"
        );
    }
    for omitted in [
        "#raw(",
        "sage:",
        "factor(x",
        "plain input",
        "plain fallback",
        "some stdout",
        "1 / 0",
        "division by zero",
        "z + 9",
        "Plot unavailable",
        "missing-plot",
        "plot(cos(x))",
        "pending input",
        "cancelled",
    ] {
        assert!(
            !typst.contains(omitted),
            "clean Typst leaked {omitted:?}:\n{typst}"
        );
    }
    assert!(typst.find("2 + 5 = 7").unwrap() < typst.find("#image(").unwrap());
    assert_eq!(typst.matches("#image(").count(), 2);
}

#[test]
fn clean_export_with_zero_exportable_blocks_errors_and_writes_nothing() {
    let raw = calc(
        1,
        "sage: print(1)",
        None,
        CalculationKind::RawSage,
        value(None, "stdout text"),
    );
    let error = calc(
        2,
        "1 / 0",
        Some("1 / 0"),
        CalculationKind::Expression,
        Outcome::Error {
            message: "boom".to_string(),
        },
    );
    let cancelled = calc(
        3,
        "sin(x)",
        Some("sin(x)"),
        CalculationKind::Expression,
        Outcome::Cancelled,
    );
    let text_result = calc(
        4,
        "sqrt(2)",
        Some("sqrt(2)"),
        CalculationKind::Expression,
        value(None, "1.414"),
    );
    let missing_plot = calc(
        5,
        "plot(sin(x))",
        Some("plot(sin(x))"),
        CalculationKind::Plot,
        Outcome::Plot {
            image_path: PathBuf::from("/nonexistent/localcas-clean-plot.png"),
            background: [0, 0, 0],
        },
    );
    let entries = vec![
        raw,
        error,
        cancelled,
        text_result,
        missing_plot,
        pending(6, "waiting"),
    ];

    let latex_err = render_latex_document_with_clean(&entries, None, true).unwrap_err();
    assert!(
        latex_err.to_lowercase().contains("nothing"),
        "err: {latex_err}"
    );
    let typst_err = render_typst_document_with_clean(&entries, Some(plain_template()), true, |s| {
        Ok(s.to_string())
    })
    .unwrap_err();
    assert!(
        typst_err.to_lowercase().contains("nothing"),
        "err: {typst_err}"
    );

    for (index, format) in [ExportFormat::Latex, ExportFormat::Typst, ExportFormat::Pdf]
        .into_iter()
        .enumerate()
    {
        let dir = TestDir::new("clean-empty");
        let output = output_config(dir.path(), 1700020000 + index as u64);
        let downloads = output.downloads_dir.clone().unwrap();
        let mut req = request(format, entries.clone(), output);
        req.clean = true;
        let err = run_export(&req, None).unwrap_err();
        assert!(err.to_lowercase().contains("nothing"), "err: {err}");
        assert!(
            !downloads.exists() || fs::read_dir(&downloads).unwrap().next().is_none(),
            "{format:?} wrote output for zero clean blocks"
        );
    }
}

#[test]
fn real_clean_export_all_formats_omit_non_typeset_content_and_compile() {
    let dir = TestDir::new("real-clean");
    let plot_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/localcas.png");
    let entries = vec![
        terminal_value(1, "2 + 5", "2 + 5", "7"),
        terminal_value(2, "x^2 + 1 = 0", "x^{2} + 1 = 0", "x = i"),
        calc(
            3,
            "sage: factor(x^2 - 1)",
            None,
            CalculationKind::RawSage,
            value(Some("x^{2} - 1"), "x^2 - 1"),
        ),
        calc(
            4,
            "q + 1",
            Some("q + 1"),
            CalculationKind::Expression,
            value(None, "plain fallback"),
        ),
        calc(
            5,
            "e + 1",
            Some("e + 1"),
            CalculationKind::Expression,
            Outcome::Error {
                message: "division by zero".to_string(),
            },
        ),
        calc(
            6,
            "c + 1",
            Some("c + 1"),
            CalculationKind::Expression,
            Outcome::Cancelled,
        ),
        pending(7, "waiting input"),
        calc(
            8,
            "plot(sin(x))",
            Some("plot(sin(x))"),
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: plot_src,
                background: [250, 250, 250],
            },
        ),
        calc(
            9,
            "plot(missing)",
            Some("plot(missing)"),
            CalculationKind::Plot,
            Outcome::Plot {
                image_path: PathBuf::from("/nonexistent/localcas-missing-plot.png"),
                background: [10, 20, 30],
            },
        ),
    ];
    let omitted = [
        "sage:",
        "factor(x",
        "q + 1",
        "plain fallback",
        "e + 1",
        "division by zero",
        "c + 1",
        "waiting input",
        "plot(missing)",
        "Plot unavailable",
        "missing-plot",
        "cancelled",
    ];

    // LaTeX export needs no external tool to write; compile when pdflatex exists.
    let mut req = request(
        ExportFormat::Latex,
        entries.clone(),
        output_config(dir.path(), 1700030000),
    );
    req.clean = true;
    let tex_path = run_export(&req, None).unwrap();
    let tex = fs::read_to_string(&tex_path).unwrap();
    for kept in [
        "2 + 5 = 7",
        r"\Rightarrow",
        r"\includegraphics",
        "plot(sin(x))",
    ] {
        assert!(tex.contains(kept), "clean LaTeX missing {kept:?}:\n{tex}");
    }
    for needle in omitted {
        assert!(
            !tex.contains(needle),
            "clean LaTeX leaked {needle:?}:\n{tex}"
        );
    }
    if tool_available("/usr/bin/pdflatex") {
        let pdf_dir = dir.path().join("clean-pdflatex-out");
        fs::create_dir_all(&pdf_dir).unwrap();
        let output = Command::new("/usr/bin/pdflatex")
            .args(["-interaction=nonstopmode", "-halt-on-error"])
            .arg(format!("-output-directory={}", pdf_dir.display()))
            .arg(&tex_path)
            .output()
            .expect("run pdflatex");
        assert!(
            output.status.success(),
            "clean pdflatex failed:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let pdf = fs::read(pdf_dir.join("localcas-history-1700030000.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
    } else {
        eprintln!("skipping clean pdflatex compile: /usr/bin/pdflatex unavailable");
    }

    if !tool_available("/usr/bin/pandoc") || !tool_available("/usr/bin/typst") {
        eprintln!(
            "skipping clean Typst/PDF compile tests: /usr/bin/pandoc or /usr/bin/typst unavailable"
        );
        return;
    }

    let mut req = request(
        ExportFormat::Typst,
        entries.clone(),
        output_config(dir.path(), 1700030001),
    );
    req.clean = true;
    req.pandoc = Some("/usr/bin/pandoc".to_string());
    req.typst_program = "/usr/bin/typst".to_string();
    req.timeout = Duration::from_secs(20);
    let typ_path = run_export(&req, None).unwrap();
    let typ = fs::read_to_string(&typ_path).unwrap();
    for kept in [
        "localcas — Calculation history",
        "2 + 5 = 7",
        "=>",
        "#image(",
    ] {
        assert!(typ.contains(kept), "clean Typst missing {kept:?}:\n{typ}");
    }
    for needle in omitted.iter().chain(["#raw("].iter()) {
        assert!(
            !typ.contains(needle),
            "clean Typst leaked {needle:?}:\n{typ}"
        );
    }
    let typ_pdf = dir.path().join("clean-typst-check.pdf");
    let output = Command::new("/usr/bin/typst")
        .arg("compile")
        .arg(&typ_path)
        .arg(&typ_pdf)
        .output()
        .expect("run typst");
    assert!(
        output.status.success(),
        "clean typst compile failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(fs::read(&typ_pdf).unwrap().starts_with(b"%PDF"));

    let mut req = request(
        ExportFormat::Pdf,
        entries,
        output_config(dir.path(), 1700030002),
    );
    req.clean = true;
    req.pandoc = Some("/usr/bin/pandoc".to_string());
    req.typst_program = "/usr/bin/typst".to_string();
    req.timeout = Duration::from_secs(20);
    let pdf_path = run_export(&req, None).unwrap();
    let pdf = fs::read(&pdf_path).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert!(pdf.len() > 500);
}

#[test]
fn plot_export_composites_stored_background_across_formats_and_clean_modes() {
    let dir = TestDir::new("plot-background");
    let source = dir.path().join("transparent-source.png");
    write_transparent_test_png(&source);
    let background = [12u8, 34, 56];
    let entries = vec![calc(
        42,
        "sage: plot(sin(x))",
        None,
        CalculationKind::RawSage,
        Outcome::Plot {
            image_path: source.clone(),
            background,
        },
    )];
    let check_composited = |path: &Path, context: &str| {
        let bytes = fs::read(path)
            .unwrap_or_else(|err| panic!("{context}: cannot read {}: {err}", path.display()));
        let image = image::load_from_memory(&bytes)
            .unwrap_or_else(|err| panic!("{context}: cannot decode exported PNG: {err}"))
            .to_rgba8();
        assert_eq!(image.dimensions(), (2, 1), "{context}");
        assert_eq!(
            image.get_pixel(0, 0).0,
            [background[0], background[1], background[2], 255],
            "{context}: transparent pixel must composite over stored background"
        );
        assert_eq!(
            image.get_pixel(1, 0).0,
            [255, 0, 0, 255],
            "{context}: opaque pixel must be preserved"
        );
    };

    let mut timestamp = 1700040000u64;
    for clean in [false, true] {
        for format in [ExportFormat::Latex, ExportFormat::Typst, ExportFormat::Pdf] {
            let ts = timestamp;
            timestamp += 1;
            let root = dir.path().join(format!(
                "{}-{}",
                format!("{format:?}").to_lowercase(),
                clean
            ));
            fs::create_dir_all(&root).unwrap();
            let output = ExportOutputConfig {
                downloads_dir: Some(root.join("downloads")),
                fallback_dir: root.join("data"),
                timestamp_override: Some(ts),
            };
            let mut req = request(format, entries.clone(), output);
            req.clean = clean;
            req.pandoc = Some("/nonexistent/localcas-pandoc-not-used".to_string());
            let capture = root.join("captured-pdf-asset.png");
            if matches!(format, ExportFormat::Pdf) {
                let script_body = format!(
                    "cp \"$3/assets/plot-42.png\" \"{}\" || exit 1\nprintf '%%PDF-1.7\\nfake\\n' > \"$5\"",
                    capture.display()
                );
                req.typst_program = fake_pandoc(dir.path(), &script_body)
                    .to_string_lossy()
                    .into_owned();
            }
            let export_path = run_export(&req, None)
                .unwrap_or_else(|err| panic!("{format:?} clean={clean} failed: {err}"));
            let context = format!("{format:?} clean={clean}");

            match format {
                ExportFormat::Latex => {
                    let tex = fs::read_to_string(&export_path).unwrap();
                    assert!(tex.contains("\\includegraphics"), "{context}:\n{tex}");
                    let start = tex.find("\\detokenize{").expect("detokenize path") + 12;
                    let end = tex[start..].find('}').expect("end of path") + start;
                    let asset_path = PathBuf::from(&tex[start..end]);
                    assert!(
                        asset_path
                            .to_string_lossy()
                            .ends_with(&format!("localcas-history-{ts}-assets/plot-42.png")),
                        "{context}: unexpected asset path {}:\n{tex}",
                        asset_path.display()
                    );
                    assert!(asset_path.is_file(), "{context}: missing asset");
                    check_composited(&asset_path, &context);
                    if clean {
                        assert!(!tex.contains("sage:"), "{context}: leaked raw Sage");
                    } else {
                        assert!(tex.contains("sage:"), "{context}: missing raw Sage");
                    }
                }
                ExportFormat::Typst => {
                    let assets_path = root
                        .join("downloads")
                        .join(format!("localcas-history-{ts}-assets"))
                        .join("plot-42.png");
                    assert!(assets_path.is_file(), "{context}: missing staged asset");
                    check_composited(&assets_path, &context);
                    let typst = fs::read_to_string(&export_path).unwrap();
                    assert!(
                        typst.contains(&format!("localcas-history-{ts}-assets/plot-42.png")),
                        "{context}: asset reference missing:\n{typst}"
                    );
                    if clean {
                        assert!(!typst.contains("#raw("), "{context}: leaked raw Sage");
                    } else {
                        assert!(typst.contains("#raw("), "{context}: missing raw Sage");
                    }
                }
                ExportFormat::Pdf => {
                    assert!(capture.is_file(), "{context}: fake typst captured no asset");
                    check_composited(&capture, &context);
                    let pdf = fs::read(&export_path).unwrap();
                    assert!(pdf.starts_with(b"%PDF"), "{context}: invalid fake PDF");
                }
            }
        }
    }

    // The stored source PNG must remain untouched/transparent.
    let original = image::load_from_memory(&fs::read(&source).unwrap())
        .unwrap()
        .to_rgba8();
    assert_eq!(original.get_pixel(0, 0).0, [0, 0, 0, 0]);
}

#[test]
fn relational_operation_detection_tolerates_whitespace_before_parentheses() {
    let entries = vec![
        calc(
            1,
            "2 inverse_fourier (F, k, x)",
            Some(r"2 \operatorname{inverse\_fourier}(F, k, x)"),
            CalculationKind::Expression,
            value(Some("F"), "F"),
        ),
        calc(
            2,
            "2 inverse_laplace (F, s, t)",
            Some(r"2 \operatorname{inverse\_laplace}(F, s, t)"),
            CalculationKind::Expression,
            value(Some("F"), "F"),
        ),
        calc(
            3,
            "2 * laplace (1, t, s)",
            Some(r"2 \operatorname{laplace}(1, t, s)"),
            CalculationKind::Expression,
            value(Some(r"\frac{1}{s}"), "1/s"),
        ),
        calc(
            4,
            "solve (x^2 - 1 = 0, x)",
            Some(r"\operatorname{solve}(x^{2} - 1 = 0, x)"),
            CalculationKind::Expression,
            value(Some("x = 1"), "x = 1"),
        ),
        calc(
            5,
            "2 mysolve(x)",
            Some(r"2 \operatorname{mysolve}(x)"),
            CalculationKind::Expression,
            value(Some("42"), "42"),
        ),
    ];
    let latex = render_latex_document(&entries, None).unwrap();
    let line = |needle: &str| {
        latex
            .lines()
            .find(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("missing line {needle:?} in:\n{latex}"))
    };
    assert!(line("inverse\\_fourier").contains(r"\Rightarrow"));
    assert!(line("inverse\\_laplace").contains(r"\Rightarrow"));
    assert!(line("laplace").contains(r"\Rightarrow"));
    assert!(line("operatorname{solve}").contains(r"\Rightarrow"));
    let plain = line("mysolve");
    assert!(plain.contains(" = "), "plain line: {plain}");
    assert!(!plain.contains(r"\Rightarrow"), "plain line: {plain}");
}

#[test]
fn raw_export_prefixes_come_from_manifests_and_accept_custom_raw_input() {
    use crate::cas::{BackendId, BackendRegistry};

    // Built-in raw prefix fallback comes from manifest metadata, not hardcoded sage:.
    let mut sympy = calc(1, "", None, CalculationKind::RawSage, value(None, "x+1"));
    sympy.backend = BackendId::SymPy;
    sympy.sage_display = "x+1".to_string();
    let latex = render_latex_document(std::slice::from_ref(&sympy), None).unwrap();
    assert!(latex.contains("sympy: x+1"), "{latex}");
    assert!(!latex.contains("sage: x+1"), "{latex}");

    // A custom raw input is detected and preserved even without registry info.
    let custom = BackendId::custom("toy_cas").unwrap();
    let mut custom_entry = calc(
        2,
        "toy: x^2",
        None,
        CalculationKind::Expression,
        value(None, "x^2"),
    );
    custom_entry.backend = custom;
    custom_entry.sage_display = "x^2".to_string();
    let latex = render_latex_document(std::slice::from_ref(&custom_entry), None).unwrap();
    assert!(latex.contains("toy: x\\^{}2"), "{latex}");
    assert!(!latex.contains("sage:"), "{latex}");

    // Registry-aware export resolves empty/legacy custom raw input using the
    // loaded manifest's syntax.raw_prefix.
    let dir = TestDir::new("export-custom-raw-prefix");
    let manifests = dir.path().join("config").join("manifests");
    fs::create_dir_all(&manifests).unwrap();
    fs::write(
        manifests.join("toy_cas.toml"),
        r#"schema_version = 2

[backend]
id = "toy_cas"
display_name = "Toy CAS"
code_label = "Toy"
error_label = "Toy CAS error"
raw_code_label = "raw toy code"
thread_prefix = "toy"
override_key = "toy_path"
override_env = ""

[discovery]
mode = "direct"

[worker]
protocol = "json_lines"
startup_timeout_secs = 5
command = ["/bin/true"]
args = []

[capabilities]
cancellation_strategy = "none"
symbolic_evaluation = true
numeric_evaluation = false
exact_rationals = true
calculus = false
matrices = false
solve = false
odes = false
pdes = false
vectors = false
complex = false
combinatorics = false
distributions = false
statistics = false
transforms = false
units_conversions = false
physical_constants = false
plots = false
raw_code = true
session_assignments = true
replay = false
advanced_helpers = false

[catalog]
kind = "none"

[syntax]
raw_prefix = "toy:"
assignment_template = "{name} := {value}"
constant_template = "const('{name}')"
call_template = "{name}({args})"
equation_operator = "=="
add_operator = "+"
subtract_operator = "-"
multiply_operator = "*"
divide_operator = "/"
power_operator = "^"
cross_template = "cross({lhs}, {rhs})"
factorial_template = "fact({expr})"
physical_constant_template = "const('{name}')"

[syntax.constants]

[syntax.functions]
"#,
    )
    .unwrap();
    let registry = BackendRegistry::load_from_config_dir(&dir.path().join("config")).unwrap();
    let mut legacy_custom = calc(3, "", None, CalculationKind::RawSage, value(None, "x^2"));
    legacy_custom.backend = custom;
    legacy_custom.sage_display = "x^2".to_string();

    let prefixes = RawPrefixes::from_registry(&registry);
    let latex = render_latex_document_with_clean_images_prefixes(
        std::slice::from_ref(&legacy_custom),
        None,
        false,
        |_, path| path.display().to_string(),
        &prefixes,
    )
    .unwrap();
    assert!(latex.contains("toy: x\\^{}2"), "{latex}");
    assert!(!latex.contains("sage:"), "{latex}");

    let output = output_config(dir.path(), 1700000001);
    let path = run_export_with_registry(
        &request(ExportFormat::Latex, vec![legacy_custom], output),
        None,
        Some(&registry),
    )
    .unwrap();
    let exported = fs::read_to_string(path).unwrap();
    assert!(exported.contains("toy: x\\^{}2"), "{exported}");
    assert!(!exported.contains("sage:"), "{exported}");
}
