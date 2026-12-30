use super::*;
use crate::cas::BackendLowering;
use std::collections::HashSet;

const REQUIRED_TOPICS: &[&str] = &[
    "getting-started",
    "installation",
    "backends",
    "notation-reference",
    "syntax-and-operators",
    "constants-and-units",
    "calculus-and-steps",
    "algebra-solve-systems",
    "vectors-matrices",
    "complex-numbers",
    "combinatorics-and-distributions",
    "statmechanics-and-formulas",
    "plots-and-numerics",
    "ode-pde-transforms",
    "raw-sage-and-diagnostics",
    "browser-settings-export",
    "cli-and-stdio-protocol",
    "development",
];

#[test]
fn guide_sources_embed_all_topics_and_parse_stably() {
    assert_eq!(GUIDE_SOURCES.len(), REQUIRED_TOPICS.len());
    assert_eq!(
        GUIDE_SOURCES
            .iter()
            .map(|source| source.id)
            .collect::<Vec<_>>(),
        REQUIRED_TOPICS.to_vec()
    );
    assert_eq!(topic_ids(), REQUIRED_TOPICS.to_vec());
    assert_eq!(topics().len(), GUIDE_SOURCES.len());
    assert_eq!(documents().len(), GUIDE_SOURCES.len());

    let mut seen_sources = HashSet::new();
    let mut seen_examples = HashSet::new();
    for (source, expected_id) in GUIDE_SOURCES.iter().zip(REQUIRED_TOPICS) {
        assert_eq!(source.id, *expected_id);
        assert!(
            source.path.starts_with("docs/guide/"),
            "unexpected guide path {}",
            source.path
        );
        assert!(source.path.ends_with(".md"));
        assert!(!source.topic.trim().is_empty());
        assert!(!source.markdown.trim().is_empty());
        assert!(
            seen_sources.insert(source.id),
            "duplicate source {}",
            source.id
        );

        let doc = document(source.id).unwrap_or_else(|| panic!("missing doc {}", source.id));
        assert_eq!(doc.id, source.id);
        assert_eq!(doc.topic, source.topic);
        assert_eq!(doc.source_path, source.path);
        assert_eq!(
            doc,
            documents().iter().find(|doc| doc.id == source.id).unwrap()
        );
        assert_eq!(
            doc,
            &parse_markdown(source.id, source.topic, source.path, source.markdown),
            "parse must be deterministic for {}",
            source.id
        );
        assert!(!doc.title.trim().is_empty(), "{} title", source.id);
        assert!(!doc.summary.trim().is_empty(), "{} summary", source.id);
        assert!(!doc.sections.is_empty(), "{} sections", source.id);

        let mut seen_sections = HashSet::new();
        for section in &doc.sections {
            assert!(
                !section.id.trim().is_empty(),
                "{} empty section id",
                source.id
            );
            assert!(
                !section.title.trim().is_empty(),
                "{} empty section title",
                source.id
            );
            assert!(
                seen_sections.insert(section.id.clone()),
                "{} duplicate section id {}",
                source.id,
                section.id
            );
            assert!(doc.section(&section.id).is_some());
            for example in section.examples() {
                assert_eq!(example.document_id, doc.id);
                assert_eq!(example.section_id, section.id);
            }
        }
        for example in &doc.examples {
            assert!(
                seen_examples.insert(example.id.clone()),
                "duplicate example id {}",
                example.id
            );
            assert!(!example.id.is_empty());
        }
    }
    assert!(document("does-not-exist").is_none());
    assert!(section("does-not-exist", "overview").is_none());
}

#[test]
fn guide_parser_supports_headings_paragraphs_bullets_inline_and_fences() {
    let markdown = "# Demo Guide\n\nIntro with `code` and **bold** emphasis.\n\n## Canonical syntax\n\n- First bullet with `alpha`\n- Second bullet\n\n```localcas\n2 + 3\n```\n\n```text\nplain block\n```\n\n### Duplicate\n\nOne.\n\n### Duplicate\n\nTwo.\n";
    let doc = parse_markdown("demo", "Demo topic", "docs/guide/demo.md", markdown);

    assert_eq!(doc.id, "demo");
    assert_eq!(doc.topic, "Demo topic");
    assert_eq!(doc.title, "Demo Guide");
    assert!(doc.summary.contains("Intro with"));
    assert_eq!(doc.source_path, "docs/guide/demo.md");

    assert_eq!(doc.sections.len(), 4);
    let overview = &doc.sections[0];
    assert_eq!(overview.id, "overview");
    assert_eq!(overview.title, "Overview");
    assert_eq!(overview.level, 1);
    let GuideBlock::Paragraph(spans) = &overview.blocks[0] else {
        panic!("expected intro paragraph, got {:?}", overview.blocks);
    };
    assert_eq!(
        spans,
        &vec![
            GuideInline::Text("Intro with ".into()),
            GuideInline::Code("code".into()),
            GuideInline::Text(" and ".into()),
            GuideInline::Bold("bold".into()),
            GuideInline::Text(" emphasis.".into()),
        ]
    );

    let syntax = &doc.sections[1];
    assert_eq!(syntax.id, "canonical-syntax");
    assert_eq!(syntax.level, 2);
    let GuideBlock::Bullets(items) = &syntax.blocks[0] else {
        panic!("expected bullets, got {:?}", syntax.blocks);
    };
    assert_eq!(items.len(), 2);
    assert_eq!(
        items[0],
        vec![
            GuideInline::Text("First bullet with ".into()),
            GuideInline::Code("alpha".into()),
        ]
    );
    assert_eq!(items[1], vec![GuideInline::Text("Second bullet".into())]);
    assert!(matches!(
        &syntax.blocks[1],
        GuideBlock::Example(GuideExample {
            input,
            document_id: "demo",
            section_id,
            ..
        }) if input == "2 + 3" && section_id == "canonical-syntax"
    ));
    assert!(matches!(
        &syntax.blocks[2],
        GuideBlock::Code { language: Some(language), text }
            if language == "text" && text == "plain block"
    ));
    assert_eq!(doc.sections[2].id, "duplicate");
    assert_eq!(doc.sections[2].title, "Duplicate");
    assert_eq!(doc.sections[3].id, "duplicate-2");
    assert_eq!(doc.sections[3].title, "Duplicate");
    assert_eq!(doc.examples.len(), 1);
    assert_eq!(doc.examples[0].id, "demo/canonical-syntax/1");
    assert_eq!(
        doc.sections[1].plain_text().to_lowercase(),
        "first bullet with alpha second bullet 2 + 3 plain block"
    );
    assert_eq!(
        doc.section("duplicate-2").map(|s| s.title.as_str()),
        Some("Duplicate")
    );
}

#[test]
fn guide_parser_handles_malformed_markdown_without_panicking() {
    let cases = [
        "",
        "#\n",
        "# Only Title\n",
        "```\nunclosed fence\n",
        "```localcas\n\n```",
        "```localcas\n2 + 2",
        "**unmatched `code\n\n- \n- \n## \n## \n## Same\n## Same\n",
        "# CRLF\r\n\r\n## Section\r\n- item\r\n",
        "# Unicode 标题\n\n## Café & 数学\n\nText with `unterminated\n",
        "```localcas\n\n```\n```localcas\n\n```",
    ];
    for (index, markdown) in cases.iter().enumerate() {
        let first = parse_markdown(
            "malformed",
            "Malformed topic",
            "docs/guide/malformed.md",
            markdown,
        );
        let second = parse_markdown(
            "malformed",
            "Malformed topic",
            "docs/guide/malformed.md",
            markdown,
        );
        assert_eq!(first, second, "case {index} must be deterministic");
        assert_eq!(first.id, "malformed");
        assert_eq!(first.topic, "Malformed topic");
        assert_eq!(first.source_path, "docs/guide/malformed.md");
        let mut seen = HashSet::new();
        for section in &first.sections {
            assert!(!section.id.is_empty(), "case {index}");
            assert!(seen.insert(section.id.clone()), "case {index} duplicate id");
        }
        for example in &first.examples {
            assert!(!example.input.is_empty(), "case {index} empty example");
        }
    }
    let no_title = parse_markdown(
        "untitled",
        "Fallback topic",
        "docs/guide/x.md",
        "Just text.",
    );
    assert_eq!(no_title.title, "Fallback topic");
    assert_eq!(no_title.sections.len(), 1);
    assert_eq!(no_title.sections[0].id, "overview");
    assert!(no_title.examples.is_empty());
}

#[test]
fn unique_slug_uses_fallback_base_for_suffix_collisions() {
    let mut used = HashSet::new();
    assert_eq!(unique_slug("", &mut used), "section");
    assert_eq!(unique_slug("", &mut used), "section-2");
    assert_eq!(unique_slug("", &mut used), "section-3");
    assert_eq!(unique_slug("demo", &mut used), "demo");
    assert_eq!(unique_slug("demo", &mut used), "demo-2");
}

#[test]
fn guide_search_and_topic_filter_are_case_insensitive() {
    assert_eq!(filter_documents("", None).len(), documents().len());
    let complex = filter_documents("", Some("complex-numbers"));
    assert_eq!(complex.len(), 1);
    assert_eq!(complex[0].id, "complex-numbers");
    assert!(filter_documents("", Some("does-not-exist")).is_empty());

    // Title/topic matching.
    assert_eq!(
        filter_documents("COMPLEX NUMBERS", Some("complex-numbers"))
            .iter()
            .map(|doc| doc.id)
            .collect::<Vec<_>>(),
        vec!["complex-numbers"]
    );
    // Body matching.
    let body = filter_documents("IMPLICIT MULTIPLICATION", None);
    assert!(
        body.iter().any(|doc| doc.id == "syntax-and-operators"),
        "body search should find syntax-and-operators: {:?}",
        body.iter().map(|doc| doc.id).collect::<Vec<_>>()
    );
    // Example-text matching.
    let examples = filter_documents("#HBAR * #C TO EV NM", None);
    assert!(
        examples.iter().any(|doc| doc.id == "constants-and-units"),
        "example search should find constants-and-units"
    );
    // All query tokens must match and the topic filter narrows the result.
    assert_eq!(
        filter_documents("prefix plot shorthand", Some("plots-and-numerics"))
            .iter()
            .map(|doc| doc.id)
            .collect::<Vec<_>>(),
        vec!["plots-and-numerics"]
    );
    assert!(filter_documents("prefix zzz-no-such-token", None).is_empty());

    let hits = search_sections("MATLAB SEMICOLON", Some("vectors-matrices"));
    assert!(
        !hits.is_empty(),
        "section search should find MATLAB semicolon docs"
    );
    assert!(hits
        .iter()
        .all(|hit| hit.document_id == "vectors-matrices" && hit.topic == "Vectors and matrices"));
    for hit in &hits {
        let section = section(hit.document_id, &hit.section_id).expect("hit section exists");
        assert_eq!(section.title, hit.section_title);
    }
    assert!(search_sections("zzzz-no-such-word", None).is_empty());
    let all_hits = search_sections("", None);
    let total_sections: usize = documents().iter().map(|doc| doc.sections.len()).sum();
    assert_eq!(all_hits.len(), total_sections);
    assert!(section("vectors-matrices", "missing-section").is_none());

    let examples = all_guide_examples();
    let total_examples: usize = documents()
        .iter()
        .map(|doc| doc.examples.len())
        .sum::<usize>();
    assert_eq!(examples.len(), total_examples);
    assert!(examples
        .iter()
        .all(|example| example.input == example.input.trim()));
    assert!(examples.iter().all(|example| !example.input.is_empty()));
    assert!(examples.iter().all(|example| !example.id.is_empty()));
}

#[test]
fn guide_topics_have_required_structure_and_examples() {
    for doc in documents() {
        assert!(!doc.title.trim().is_empty(), "{} title", doc.id);
        assert!(!doc.topic.trim().is_empty(), "{} topic", doc.id);
        assert!(!doc.summary.trim().is_empty(), "{} summary", doc.id);
        let titles: Vec<String> = doc
            .sections
            .iter()
            .map(|section| section.title.to_lowercase())
            .collect();
        for needle in [
            "canonical syntax",
            "alternatives",
            "assumptions",
            "sage equivalent",
            "pitfall",
            "diagnostic",
            "example",
        ] {
            assert!(
                titles.iter().any(|title| title.contains(needle)),
                "{} missing a section titled with {needle:?}: {titles:?}",
                doc.id
            );
        }
        assert!(
            doc.examples.len() >= 2,
            "{} needs at least 2 clickable examples, has {}",
            doc.id,
            doc.examples.len()
        );
        for example in &doc.examples {
            assert!(!example.input.is_empty(), "{} empty example", example.id);
            assert_eq!(
                example.input.trim(),
                example.input,
                "{} example must be trimmed",
                example.id
            );
            assert!(
                !example.input.contains('\n'),
                "{} example must be a single-line input: {:?}",
                example.id,
                example.input
            );
        }
    }
}

#[test]
fn guide_content_and_examples_cover_spec_features() {
    let mut text = String::new();
    for doc in documents() {
        text.push_str(&doc.title);
        text.push('\n');
        text.push_str(doc.topic);
        text.push('\n');
        for section in &doc.sections {
            text.push_str(&section.title);
            text.push('\n');
            for block in &section.blocks {
                text.push_str(&block.plain_text());
                text.push('\n');
            }
        }
    }
    let text = text.to_lowercase();
    for needle in [
        "quick start",
        "precedence",
        "implicit multiplication",
        "golden_ratio",
        "euler_gamma",
        "constants catalog",
        "scipy",
        "codata",
        "symbolic constant",
        "to base",
        "affine",
        "fahrenheit",
        "canonical syntax",
        "sage equivalents",
        "pitfalls",
        "show steps",
        "manualintegrate",
        "top-level ==",
        "matlab",
        "semicolon",
        "vector calculus",
        "complex",
        "phasor",
        "binomial",
        "multinomial",
        "probability distributions",
        "normal_cdf",
        "statistical mechanics",
        "boltzmann",
        "fermi_dirac",
        "bose_einstein",
        "maxwell_boltzmann",
        "partition",
        "formulas tab",
        "500+",
        "mechanics",
        "graduate particle",
        "prefix plot",
        "taylor",
        "nint",
        "find_root",
        "nsolve",
        "ode",
        "pde",
        "laplace",
        "fourier",
        "raw sage",
        "worker survives",
        "diagnostics",
        "examples tab",
        "constants tab",
        "guide tab",
        "settings",
        "ctrl+,",
        "ctrl+shift+l",
        "f1",
        "keyboard shortcuts",
        "guided tour",
        "help panel",
        "guide & reference",
        "export",
        "pdf",
        "typst",
        "latex",
        "clean export",
        "typeset only",
        "formula collection",
        "clickable",
        "no network",
        "in-place",
        "constants picker",
        "unit picker",
        "preferred conventional short alias",
        "dimension-compatible",
        "signature, description, and example",
        "highlighted suggestion",
        "ctrl+space",
        "shift+tab",
        "move keyboard focus",
        "scheme-aware focus stroke",
        "focused editor or an active popup",
        "ordinary typing never",
        "narrow windows",
        "inline help strip",
        "read-only",
        "compile-checked example",
        "prefixable unit",
        "full contextual help panel",
        "next steps",
        "derived from the input ast only",
        "differentiate",
        "integrate",
        "solve = 0",
        "single-character differential variable",
        "convert to…",
        "compatible-unit picker",
        "searchable",
        "grouped by category",
        "dimension-compatible",
        "entry invalidation",
        "outside click",
        "worker survives",
        "editor input",
        "diagnostics",
        "assist popups",
        "narrow rail and desk",
        "color schemes",
        "singular",
        "non-square",
        "show steps",
        "quick-fix",
        "unit(fot)",
        "replace fot with ft",
        "use == to solve",
        "solve for x",
        "replace with #c",
        "without auto-evaluating",
    ] {
        assert!(
            text.contains(needle),
            "guide content missing coverage phrase {needle:?}"
        );
    }

    let inputs: Vec<String> = all_guide_examples()
        .into_iter()
        .map(|example| example.input.to_lowercase())
        .collect();
    let has = |needle: &str| inputs.iter().any(|input| input.contains(needle));
    for needle in [
        "ans =",
        "phi = const",
        "int ",
        "d/dx",
        "lim ",
        "sum ",
        "prod ",
        "taylor(",
        "steps(",
        "solve(",
        "==",
        "simplify(",
        "factor(",
        "expand(",
        "approx(",
        "sage:",
        "#c",
        "#hbar * #c to ev nm",
        "5 m to ft",
        "25 °c to °f",
        "unit(",
        "plot(",
        "plot x^2",
        "nint",
        "find_root",
        "nsolve",
        "dot(",
        "cross(",
        "norm(",
        "grad(",
        "div(",
        "curl(",
        "laplacian(",
        "[[",
        "[1, 2; 3, 4]",
        "[1; 2; 3]",
        "det(",
        "inverse(",
        "eigenvalues(",
        "conjugate(",
        "polar(",
        "rect(",
        "binom(",
        "(5; 2)",
        "5!",
        "multinomial(",
        "perm(",
        "gamma(",
        "normal(",
        "gaussian(",
        "binomial(",
        "poisson(",
        "exponential(",
        "uniform(",
        "geometric(",
        "_cdf(",
        "mean(",
        "variance(",
        "stddev(",
        "boltzmann(",
        "fermi_dirac(",
        "bose_einstein(",
        "maxwell_boltzmann(",
        "partition(",
        "y' ==",
        "ode(",
        "u_t",
        "laplace(",
        "inverse_laplace(",
        "fourier(",
        "inverse_fourier(",
    ] {
        assert!(
            has(needle),
            "guide examples missing coverage input needle {needle:?}"
        );
    }
}

#[test]
fn guide_covers_all_help_registry_entries() {
    let mut text = String::new();
    for doc in documents() {
        text.push_str(&doc.plain_text());
        text.push('\n');
    }
    let text = text.to_lowercase();
    for (key, needle) in [
        ("quick_start", "quick start"),
        ("int", "integral"),
        ("derivative", "derivative"),
        ("limit", "limit"),
        ("sum", "sum"),
        ("prod", "product"),
        ("taylor", "taylor"),
        ("solve", "solve"),
        ("simplify", "simplify"),
        ("factor", "factor"),
        ("expand", "expand"),
        ("approx", "approx"),
        ("plot", "plot"),
        ("assignment", "assignment"),
        ("constants", "constants"),
        ("raw_sage", "raw sage"),
        ("functions", "functions"),
        ("vectors", "vectors"),
        ("matrices", "matrices"),
        ("complex", "complex"),
        ("numerics", "numerical"),
        ("ode", "ode"),
        ("pde", "pde"),
        ("transforms", "transforms"),
        ("combinatorics", "combinatorics"),
        ("distributions", "probability distributions"),
        ("statmech", "statistical mechanics"),
        ("units", "units"),
    ] {
        assert!(
            text.contains(needle),
            "guide content missing help registry entry {key:?} ({needle:?})"
        );
    }
}

#[test]
fn guide_documents_compact_help_details_state_and_scope() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let mut guide_text = String::new();
    for doc in documents() {
        guide_text.push_str(&doc.plain_text());
        guide_text.push('\n');
    }
    let guide_text = normalize(&guide_text);
    let getting_started = normalize(include_str!("../../docs/guide/getting-started.md"));
    let browser_settings = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    let quick_start_note = normalize(crate::help::quick_start().note.expect("quick_start note"));

    let raw_needles = [
        "compact",
        "category · backend",
        "wrapped summary",
        "primary actions",
        "guided tour",
        "up to two",
        "one native **details** disclosure collapsed by default",
        "enter/space",
        "visible focus",
        "accessible expanded state",
        "full syntax",
        "sage equivalent",
        "remaining examples",
        "template chips",
        "readable",
        "capability limits",
        "no duplicate capability",
        "resets collapsed",
        "same entry",
        "layout switches",
        "rail",
        "desk",
        "color schemes",
        "narrow windows",
        "f1 entry selection",
        "unchanged",
        "narrow help opens as a drawer with a close help button",
    ];
    for (source, text) in [
        ("docs/guide/getting-started.md", &getting_started),
        ("docs/guide/browser-settings-export.md", &browser_settings),
        ("quick_start note", &quick_start_note),
    ] {
        for needle in raw_needles {
            assert!(
                text.contains(needle),
                "{source} missing compact Help needle {needle:?}"
            );
        }
    }

    for (source, text) in [
        ("guide content", &guide_text),
        ("docs/guide/getting-started.md", &getting_started),
        ("docs/guide/browser-settings-export.md", &browser_settings),
        ("quick_start note", &quick_start_note),
    ] {
        let plain_text = text.replace("**", "").replace('`', "");
        for needle in [
            "compact",
            "category · backend",
            "wrapped summary",
            "primary actions",
            "guided tour",
            "up to two",
            "native details disclosure collapsed by default",
            "enter/space",
            "visible focus",
            "accessible expanded state",
            "full syntax",
            "sage equivalent",
            "remaining examples",
            "template chips",
            "readable",
            "capability limits",
            "no duplicate capability",
            "resets collapsed",
            "same entry",
            "layout switches",
            "rail",
            "desk",
            "color schemes",
            "narrow windows",
            "f1 entry selection",
            "unchanged",
            "narrow help opens as a drawer with a close help button",
        ] {
            assert!(
                plain_text.contains(needle),
                "{source} missing compact Help needle {needle:?}"
            );
        }
        for stale in [
            "all help sections expanded",
            "expanded by default",
            "backend: sagemath",
            "no details disclosure",
        ] {
            assert!(
                !plain_text.contains(stale),
                "{source} still contains stale compact Help wording {stale:?}"
            );
        }
    }
}

#[test]
fn guide_documents_result_card_next_steps_and_conversion_picker() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let checks: [(&str, &str, &[&str]); 7] = [
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            &[
                "next steps",
                "plot",
                "differentiate",
                "integrate",
                "solve = 0",
                "x^2 - 1",
                "convert to…",
                "compatible-unit picker",
                "searchable",
                "grouped by category",
                "hidden",
                "pending/cancelled/error/plot/raw",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "escape",
                "outside click",
                "toggle",
                "entry invalidation",
                "narrow rail and desk",
                "color schemes",
                "show steps",
                "worker survives",
                "worker error",
                "derived from the input ast only",
                "guided tour first, then an open result-card",
                "without clearing editor input or the assist/completion popup",
                "then the assist/completion popup, then clears",
            ],
        ),
        (
            "docs/guide/calculus-and-steps.md",
            include_str!("../../docs/guide/calculus-and-steps.md"),
            &[
                "next steps",
                "wrap",
                "plot",
                "differentiate",
                "integrate",
                "solve = 0",
                "plot(x^2 - 1, x=-5..5)",
                "d/dx (x^2 - 1)",
                "int (x^2 - 1) dx",
                "x^2 - 1 == 0",
                "single-character differential variable",
                "multi-character",
                "derived from the parsed input ast only",
                "must compile",
                "show steps",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "hidden",
                "pending/cancelled/error/plot/raw",
                "worker survives",
                "narrow rail and desk",
                "color schemes",
            ],
        ),
        (
            "docs/guide/algebra-solve-systems.md",
            include_str!("../../docs/guide/algebra-solve-systems.md"),
            &[
                "next steps",
                "solve = 0",
                "expr == 0",
                "x^2 - 1 == 0",
                "exactly one free variable",
                "derived from the input ast only",
                "show no scalar solve action",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "worker survives",
            ],
        ),
        (
            "docs/guide/vectors-matrices.md",
            include_str!("../../docs/guide/vectors-matrices.md"),
            &[
                "next steps",
                "known unit-free shape",
                "square matrices",
                "non-square",
                "det([1,2;3,4])",
                "inverse([1,2;3,4])",
                "eigenvalues([1,2;3,4])",
                "transpose([1,2;3,4])",
                "transpose([1;2;3])",
                "assignment",
                "right-hand side",
                "tooltip",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "worker survives",
                "singular",
                "hidden",
                "wrap",
                "narrow rail and desk",
                "color schemes",
                "show steps",
            ],
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
            &[
                "next steps",
                "convert to…",
                "compatible-unit picker",
                "searchable",
                "grouped by category",
                "dimension-compatible",
                "signature/description/example",
                "escape",
                "without clearing editor input",
                "assist popup",
                "outside click",
                "toggle",
                "entry invalidation",
                "new submission",
                "selection change",
                "narrow",
                "rail and desk",
                "color schemes",
                "unknown dimensions",
                "no compatible",
                "worker survives",
                "editor input",
                "diagnostics",
                "focus",
                "show steps",
                "guided tour first, then an open result-card",
                "without clearing editor input or the editor assist popup",
                "then the assist/completion popup, then clears input",
            ],
        ),
        (
            "docs/guide/plots-and-numerics.md",
            include_str!("../../docs/guide/plots-and-numerics.md"),
            &[
                "next steps",
                "plot",
                "plot(x^2 - 1, x=-5..5)",
                "plot(t^2, t=-5..5)",
                "plot(θ^2 - 1, θ=-5..5)",
                "actual free variable",
                "plot entries themselves",
                "hidden",
                "zero or multiple free variables",
                "editor input",
                "diagnostics",
                "assist popup",
                "focus",
                "wrapped",
                "narrow rail and desk",
                "color schemes",
                "worker survives",
                "worker error",
            ],
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
            &[
                "next steps",
                "show steps",
                "convert to…",
                "compatible-unit",
                "searchable",
                "grouped by category",
                "escape",
                "narrow",
                "rail and desk",
                "color schemes",
                "editor input",
                "worker survives",
                "guided tour first, then an open result-card",
                "without clearing editor input or the assist/completion popup",
                "then the assist/completion popup, then clears",
            ],
        ),
    ];

    for (path, doc, needles) in checks {
        let lower = normalize(&doc.to_lowercase());
        for needle in needles {
            assert!(
                lower.contains(needle),
                "{path} missing next-steps documentation needle {needle:?}"
            );
        }
    }

    let stale_needles = [
        "next steps are not implemented",
        "no next steps",
        "next steps replace",
        "next steps clear the editor",
        "show steps replaces the editor",
        "show steps clears the editor",
        "tour first, then the assist/completion popup",
        "tour, then the assist/completion popup",
        "tour or assist/completion popup first",
        "clears the input (or dismisses the guided tour",
        "before clearing input or a completion popup",
        "dismisses the popup first, then clears input",
        "dismisses the popup first and clears input",
        "dismisses the popup before clearing input",
        "to dismiss the popup before clearing input",
        "dismisses the picker before clearing input",
    ];
    for (path, doc) in [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/calculus-and-steps.md",
            include_str!("../../docs/guide/calculus-and-steps.md"),
        ),
        (
            "docs/guide/algebra-solve-systems.md",
            include_str!("../../docs/guide/algebra-solve-systems.md"),
        ),
        (
            "docs/guide/vectors-matrices.md",
            include_str!("../../docs/guide/vectors-matrices.md"),
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
        ),
        (
            "docs/guide/plots-and-numerics.md",
            include_str!("../../docs/guide/plots-and-numerics.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
    ] {
        let lower = normalize(&doc.to_lowercase());
        for stale in stale_needles {
            assert!(
                !lower.contains(stale),
                "{path} still contains stale next-steps wording {stale:?}"
            );
        }
    }

    for entry in crate::help::all_entries() {
        let text = format!("{} {}", entry.summary, entry.note.unwrap_or_default());
        let lower = normalize(&text.to_lowercase());
        for stale in stale_needles {
            assert!(
                !lower.contains(stale),
                "help entry {} still contains stale wording {stale:?}",
                entry.key
            );
        }
    }

    // Keep the documented action labels and derived examples honest against
    // the pure derivation API for representative inputs.
    let mut all_docs = String::new();
    all_docs.push_str(&crate::help::test_support::canonical_docs());
    for doc in documents() {
        all_docs.push_str(&doc.plain_text());
        all_docs.push('\n');
    }
    let all_docs = normalize(&all_docs.to_lowercase());
    for input in [
        "x^2 - 1",
        "t^2",
        "θ^2 - 1",
        "theta^2 - 1",
        "[1,2;3,4]",
        "[1;2;3]",
        "5 m",
    ] {
        let actions = crate::assist::next_step_actions(input);
        assert!(
            !actions.is_empty(),
            "representative next-step input `{input}` must derive actions"
        );
        for action in actions {
            let label = action.label().to_lowercase();
            assert!(
                all_docs.contains(&label),
                "docs missing documented Next steps label {label:?} for `{input}`"
            );
            if let crate::assist::NextStepAction::Submit { input: derived, .. } = action {
                if matches!(input, "x^2 - 1" | "[1,2;3,4]" | "[1;2;3]") {
                    let derived = normalize(&derived.to_lowercase());
                    assert!(
                        all_docs.contains(&derived),
                        "docs missing derived next-step input {derived:?} for `{input}`"
                    );
                }
            }
        }
    }
    assert!(
        all_docs.contains(&normalize(
            &crate::assist::conversion_input("5 m", "ft").to_lowercase()
        )),
        "docs missing derived conversion input `5 m to ft`"
    );
}

#[test]
fn guide_localcas_examples_compile_through_mathlang() {
    let mut topics = HashSet::new();
    for example in all_guide_examples() {
        let compiled = crate::mathlang::compile(&example.input).unwrap_or_else(|diags| {
            panic!(
                "guide example {} `{}` failed to compile: {diags:?}",
                example.id, example.input
            )
        });
        assert!(
            !compiled.sage_code.trim().is_empty(),
            "guide example {} `{}` compiled to empty Sage",
            example.id,
            example.input
        );
        if compiled.kind != crate::mathlang::CalculationKind::RawSage {
            assert!(
                compiled.latex.is_some(),
                "guide example {} `{}` has no LaTeX preview",
                example.id,
                example.input
            );
        }
        topics.insert(example.document_id);
    }
    for doc in documents() {
        assert!(
            topics.contains(doc.id),
            "{} has no compiled localcas examples",
            doc.id
        );
    }
}

#[test]
fn guide_documents_quick_fixes_and_matches_pure_helpers() {
    crate::help::test_support::assert_guide_quick_fix_needles();
    crate::help::test_support::assert_documented_quick_fixes_match_helpers();
    crate::help::test_support::assert_no_stale_quick_fix_wording();
}

#[test]
fn guide_documents_backends_selection_switching_and_limitations() {
    let backends = include_str!("../../docs/guide/backends.md");
    let backends_normalized = backends.split_whitespace().collect::<Vec<_>>().join(" ");
    for needle in [
        "SageMath is the default backend",
        "second local backend",
        "third local backend",
        "fourth local backend",
        "fifth local backend",
        "sixth local backend",
        "seventh local backend",
        "CAS backend",
        "CAS backend dropdown",
        "`label — status`",
        "Checking…",
        "Available",
        "Unavailable",
        "Refresh",
        "Auto-detected at startup; Refresh re-probes; overrides take precedence.",
        "bounded, argv-only, no-shell, offline",
        "require restart",
        "No discovery probe declared",
        "SageMath (default)",
        "SymPy Python interpreter",
        "Sage Python interpreter",
        "Maxima executable",
        "Qalculate! executable",
        "import sympy",
        "import sage.all",
        "sage -python",
        "python3",
        "/usr/bin/python",
        "`maxima --version`",
        "`maxima` and `/usr/bin/maxima`",
        "`qalc --version`",
        "`qalc` and `/usr/bin/qalc`",
        "`LOCALCAS_QALC_PATH`",
        "`LOCALCAS_QALC_VERSION`",
        "`qalc_path`",
        "PARI/GP executable",
        "`gp_path`",
        "`gp --version`",
        "`gp` and `/usr/bin/gp`",
        "`LOCALCAS_GP_PATH`",
        "`LOCALCAS_GP_VERSION`",
        "`LOCALCAS_GP_TIMEOUT_MS`",
        "default `5000` ms",
        "GNU Octave executable",
        "`octave_path`",
        "`octave-cli --version`",
        "`octave-cli` and `/usr/bin/octave-cli`",
        "`LOCALCAS_OCTAVE_PATH`",
        "`LOCALCAS_OCTAVE_VERSION`",
        "`LOCALCAS_OCTAVE_TIMEOUT_MS`",
        "`GNU Octave 11.3.0`",
        "Julia executable",
        "`julia_path`",
        "`julia --version`",
        "`julia` and `/usr/bin/julia`",
        "`LOCALCAS_JULIA_PATH`",
        "`LOCALCAS_JULIA_VERSION`",
        "`LOCALCAS_JULIA_TIMEOUT_MS`",
        "`Julia 1.12.3`",
        "failed to find a Qalculate! interpreter",
        "failed to find a PARI/GP interpreter",
        "failed to find a GNU Octave interpreter",
        "failed to find a Julia interpreter",
        "Qalculate! built-in catalog",
        "5 mathematical plus 19 physical constants",
        "Starting…",
        "Restarting…",
        "● SageMath",
        "● SymPy",
        "● Maxima",
        "● Qalculate!",
        "● PARI/GP",
        "● PARI/GP 2.19.1",
        "● GNU Octave",
        "● GNU Octave 11.3.0",
        "● Julia",
        "● Julia 1.12.3",
        "SageMath not found — check Settings",
        "SymPy not found — check Settings",
        "Maxima not found — check Settings",
        "Qalculate! not found — check Settings",
        "PARI/GP not found — check Settings",
        "SageMath error — check Settings",
        "SymPy error — check Settings",
        "Maxima error — check Settings",
        "Qalculate! error — check Settings",
        "PARI/GP error — check Settings",
        "PARI/GP spawn failures report `PARI/GP error — check Settings`",
        "GNU Octave not found — check Settings",
        "GNU Octave error — check Settings",
        "GNU Octave spawn failures report `GNU Octave error — check Settings`",
        "Julia not found — check Settings",
        "Julia error — check Settings",
        "Julia spawn failures report `Julia error — check Settings`",
        "Active:",
        "Save switches the active backend to",
        "cancels pending entries",
        "preserves completed history",
        "replay warnings",
        "12 static Sage mathematical constants",
        "provenance",
        "Copy Sage",
        "Copy SymPy",
        "Copy Maxima",
        "Copy Qalculate",
        "Copy PARI/GP",
        "Copy Octave",
        "Copy Julia",
        "SymPy code:",
        "Sage:",
        "Maxima code:",
        "Qalculate! code:",
        "PARI/GP code:",
        "Octave code:",
        "Julia code:",
        "maxima_path",
        "gp_path",
        "Maxima supports:",
        "Maxima does not support:",
        "Qalculate supports:",
        "Qalculate does not support:",
        "PARI/GP supports:",
        "PARI/GP does not support:",
        "GNU Octave supports:",
        "GNU Octave does not support:",
        "Julia supports:",
        "Julia does not support:",
        "Maxima supports basic `pi`",
        "Maxima limitations",
        "Qalculate! limitations",
        "PARI/GP limitations",
        "Physical constants are unavailable in the Maxima backend; select SageMath in Settings for physical constants.",
        "Physical constants are unavailable in the PARI/GP backend; select SageMath in Settings for physical constants.",
        "GNU Octave limitations",
        "Physical constants are unavailable in the GNU Octave backend; select SageMath in Settings for physical constants.",
        "Julia limitations",
        "Physical constants are unavailable in the Julia backend; select SageMath in Settings for physical constants.",
        "matrix_column_template",
        "[1; 2; 3;;]",
        "[1;;]",
        "startup_timeout_secs = 60",
        "no stale Sage, SciPy, or Qalculate! rows",
        "symbolic transcendentals",
        "normalized",
        "no unit metadata",
        "could not be imported",
        "configured SymPy Python",
        "mpmath values at default precision",
        "TOML",
        "schema_version = 2",
        "src/cas/manifests/maxima.toml",
        "src/cas/manifests/qalculate.toml",
        "src/cas/manifests/pari_gp.toml",
        "src/cas/manifests/octave.toml",
        "src/cas/worker/octave_worker.py",
        "src/cas/manifests/julia.toml",
        "src/cas/worker/julia_worker.py",
        "exact_divide_operator = \"//\"",
        "control characters in template sources",
        "`./`/`..` script paths",
        "executable validation",
        "`[discovery.target]`",
        "user manifest",
        "`$XDG_CONFIG_HOME/localcas/manifests`",
        "lowering = \"manifest\"",
        "builtin_adapter",
        "External adapter protocol and normalization limits",
        "json_lines",
        "shell interpolation",
        "per file",
        "TOML manifest schema",
        "no manifest result-normalization rules",
        "no network",
        "cargo test --offline --features pari-tests",
        "cargo test --offline --features octave-tests",
        "cargo test --offline --features julia-tests",
        "sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -D warnings",
        "cargo test --offline --test pari_backend --features pari-tests",
        "cargo test --offline --test octave_backend --features octave-tests",
        "cargo test --offline --test julia_backend --features julia-tests",
        "skipping PARI/GP backend integration tests",
        "skipping GNU Octave backend integration tests",
        "skipping Julia backend integration tests",
        "never launches `qalc`, `gp`, `octave-cli`, `julia`",
    ] {
        assert!(
            backends_normalized.contains(needle),
            "backends guide missing needle {needle:?}"
        );
    }

    let checks: [(&str, &str, &[&str]); 13] = [
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            &[
                "CAS backend",
                "CAS backend dropdown",
                "Checking…",
                "Available",
                "Unavailable",
                "Refresh",
                "overrides take precedence",
                "bounded, argv-only, no-shell, offline",
                "require restart",
                "SageMath (default)",
                "Maxima",
                "SymPy",
                "Maxima executable",
                "Copy SymPy",
                "Copy Maxima",
                "capability",
                "not replayed",
                "no network",
                "SageMath in Settings",
                "Qalculate!",
                "Qalculate! executable",
                "Copy Qalculate",
                "built-in Qalculate! catalog",
                "Copy Qalculate** on Qalculate! entries",
                "active constants catalog is loaded",
                "active loaded constants catalog",
                "PARI/GP",
                "PARI/GP executable",
                "gp_path",
                "Copy PARI/GP",
                "GNU Octave",
                "GNU Octave executable",
                "octave_path",
                "Copy Octave",
                "LOCALCAS_OCTAVE_PATH",
                "LOCALCAS_OCTAVE_VERSION",
                "LOCALCAS_OCTAVE_TIMEOUT_MS",
                "octave-cli --version",
                "GNU Octave 11.3.0",
                "src/cas/manifests/octave.toml",
                "src/cas/worker/octave_worker.py",
                "Physical constants are unavailable in the GNU Octave backend",
                "Julia",
                "Julia executable",
                "julia_path",
                "Copy Julia",
                "LOCALCAS_JULIA_PATH",
                "LOCALCAS_JULIA_VERSION",
                "LOCALCAS_JULIA_TIMEOUT_MS",
                "julia --version",
                "Julia 1.12.3",
                "src/cas/manifests/julia.toml",
                "src/cas/worker/julia_worker.py",
                "Physical constants are unavailable in the Julia backend",
            ],
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
            &[
                "CAS backend",
                "CAS backend dropdown",
                "Checking…",
                "Available",
                "Unavailable",
                "Refresh",
                "Auto-detected at startup; Refresh re-probes; overrides take precedence.",
                "bounded, argv-only, no-shell, offline",
                "require restart",
                "raw id",
                "SageMath (default)",
                "Maxima",
                "SymPy Python interpreter",
                "Maxima executable",
                "maxima_path",
                "status pill",
                "Save switches the active backend to",
                "provenance",
                "Copy SymPy",
                "Copy Maxima",
                "Maxima code:",
                "12 static Sage mathematical constants",
                "Physical constants are unavailable in the Maxima backend",
                "no network",
                "`$XDG_CONFIG_HOME/localcas/manifests`",
                "schema_version = 2",
                "builtin_adapter",
                "no manifest result-normalization rules",
                "per-file errors",
                "Qalculate!",
                "Qalculate! executable",
                "qalc_path",
                "Qalculate! code:",
                "Copy Qalculate",
                "Qalculate! built-in catalog",
                "Qalculate! source filter",
                "an unavailable active constants catalog hides",
                "PARI/GP",
                "PARI/GP executable",
                "gp_path",
                "PARI/GP code:",
                "Copy PARI/GP",
                "Physical constants are unavailable in the PARI/GP backend",
                "PARI/GP spawn failures report `PARI/GP error — check Settings`",
                "GNU Octave",
                "GNU Octave executable",
                "octave_path",
                "Copy Octave",
                "Octave code:",
                "Physical constants are unavailable in the GNU Octave backend",
                "GNU Octave spawn failures report `GNU Octave error — check Settings`",
                "LOCALCAS_OCTAVE_PATH",
                "LOCALCAS_OCTAVE_VERSION",
                "LOCALCAS_OCTAVE_TIMEOUT_MS",
                "GNU Octave 11.3.0",
                "src/cas/manifests/octave.toml",
                "src/cas/worker/octave_worker.py",
                "Julia",
                "Julia executable",
                "julia_path",
                "Copy Julia",
                "Julia code:",
                "LOCALCAS_JULIA_PATH",
                "LOCALCAS_JULIA_VERSION",
                "LOCALCAS_JULIA_TIMEOUT_MS",
                "Julia 1.12.3",
                "src/cas/manifests/julia.toml",
                "src/cas/worker/julia_worker.py",
                "Physical constants are unavailable in the Julia backend",
            ],
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
            &[
                "requires the default SageMath backend",
                "backends reject raw backend code",
                "Maxima backend",
                "unsupported by Maxima backend",
                "Copy Maxima",
                "provenance",
                "no network",
                "schema_version = 2",
                "`$XDG_CONFIG_HOME/localcas/manifests`",
                "`[discovery.target]`",
                "custom backend",
                "generic `manifest` engine",
                "builtin_adapter",
                "stay inside the manifest directory",
                "per-file errors",
                "Qalculate!",
                "unsupported by Qalculate! backend",
                "Copy Qalculate",
                "exact rational output",
                "Units and conversions require SageMath or Qalculate!",
                "active loaded constants catalog",
                "active constants catalog is unavailable",
                "PARI/GP",
                "unsupported by PARI/GP backend",
                "Copy PARI/GP",
                "gp_path",
                "PARI/GP not found — check Settings",
                "PARI/GP spawn failures surface as `PARI/GP error — check Settings`",
                "failed to find a PARI/GP interpreter",
                "GNU Octave",
                "GNU Octave executable",
                "octave_path",
                "Copy Octave",
                "unsupported by GNU Octave backend",
                "GNU Octave not found — check Settings",
                "spawn failures surface as `GNU Octave error — check Settings`",
                "failed to find a GNU Octave interpreter",
                "src/cas/manifests/octave.toml",
                "src/cas/worker/octave_worker.py",
                "LOCALCAS_OCTAVE_TIMEOUT_MS",
                "Julia",
                "Julia executable",
                "julia_path",
                "Copy Julia",
                "unsupported by Julia backend",
                "LOCALCAS_JULIA_PATH",
                "LOCALCAS_JULIA_VERSION",
                "LOCALCAS_JULIA_TIMEOUT_MS",
                "julia:",
            ],
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
            &[
                "available on SageMath and Qalculate!",
                "SymPy",
                "Maxima",
                "Maxima supports only basic",
                "Physical constants are unavailable in the Maxima backend",
                "Copy Maxima",
                "mpmath values at default precision",
                "could not be imported",
                "configured Python",
                "12 static Sage mathematical constants",
                "no unit metadata",
                "no network",
                "schema_version = 2",
                "`$XDG_CONFIG_HOME/localcas/manifests`",
                "inline",
                "`ConstantSource::Manifest`",
                "per-file errors",
                "Qalculate!",
                "Qalculate! built-in catalog",
                "5 mathematical plus 19 physical constants",
                "celsius",
                "gauss",
                "Copy Qalculate",
                "no Sage or SciPy rows",
                "source filter offers All, Sage, and SciPy, plus Qalculate! when its built-in catalog is loaded",
                "active loaded constants catalog",
                "PARI/GP",
                "Physical constants are unavailable in the PARI/GP backend",
                "PARI/GP backend; select SageMath in Settings for physical constants.",
                "no stale Sage, SciPy, or Qalculate! rows",
                "gp_path",
                "PARI/GP executable",
                "GNU Octave",
                "GNU Octave executable",
                "octave_path",
                "Physical constants are unavailable in the GNU Octave backend",
                "LOCALCAS_OCTAVE_PATH",
                "LOCALCAS_OCTAVE_VERSION",
                "octave-cli --version",
                "GNU Octave 11.3.0",
                "GNU Octave backend; select SageMath in Settings for physical constants.",
                "no stale Sage, SciPy, or Qalculate! rows",
                "Julia",
                "Julia executable",
                "julia_path",
                "Physical constants are unavailable in the Julia backend",
                "LOCALCAS_JULIA_PATH",
                "LOCALCAS_JULIA_VERSION",
                "julia --version",
                "Julia 1.12.3",
                "Julia backend; select SageMath in Settings for physical constants.",
            ],
        ),
        (
            "docs/guide/plots-and-numerics.md",
            include_str!("../../docs/guide/plots-and-numerics.md"),
            &[
                "Plots require the SageMath backend",
                "SymPy rejects plot",
                "Maxima rejects plot",
                "Plot** next step",
                "supported on SymPy",
                "explicit-variable `taylor`",
                "`nsolve` is unavailable on Maxima",
                "Qalculate!",
                "unsupported by Qalculate! backend",
                "rejects `plot`, `nint`, `find_root`, `nsolve`, `approx`, and `taylor`",
                "PARI/GP",
                "unsupported by PARI/GP backend",
                "PARI/GP rejects plot input",
                "GNU Octave",
                "GNU Octave rejects plot input",
                "Julia rejects plot input",
                "`approx` as an unmapped function",
                "`nint`/`taylor` as calculus",
                "`find_root`/`nsolve` as solving equations",
                "all scalar next steps",
            ],
        ),
        (
            "docs/guide/ode-pde-transforms.md",
            include_str!("../../docs/guide/ode-pde-transforms.md"),
            &[
                "require the default SageMath backend",
                "separate SymPy backend",
                "Maxima",
                "unsupported by Maxima backend",
                "unsupported diagnostic",
                "Qalculate!",
                "unsupported by Qalculate! backend",
                "PARI/GP",
                "unsupported by PARI/GP backend",
                "PARI/GP rejects",
                "GNU Octave",
                "unsupported by GNU Octave backend",
                "GNU Octave rejects",
                "Julia",
                "unsupported by Julia backend",
                "Julia rejects",
            ],
        ),
        (
            "docs/guide/calculus-and-steps.md",
            include_str!("../../docs/guide/calculus-and-steps.md"),
            &[
                "require the SageMath backend",
                "SymPy rejects",
                "Maxima rejects",
                "explicit expansion variable",
                "steps(...)",
                "Plot",
                "Qalculate!",
                "x`, `y`, `z`, and `n",
                "unsupported by Qalculate! backend",
                "On SymPy, Maxima, Qalculate!, PARI/GP, GNU Octave, and Julia the **Plot** action is hidden",
                "PARI/GP",
                "PARI/GP has no calculus support",
                "PARI/GP, GNU Octave, and Julia reject all calculus",
                "GNU Octave",
                "GNU Octave also has no calculus support",
                "Julia also has no calculus support",
                "all scalar next steps",
            ],
        ),
        (
            "docs/guide/combinatorics-and-distributions.md",
            include_str!("../../docs/guide/combinatorics-and-distributions.md"),
            &[
                "require the SageMath backend",
                "SymPy",
                "Maxima",
                "unavailable on SymPy and Maxima",
                "probability distribution",
                "Qalculate!",
                "comb(n, j)",
                "x`, `y`, `z`, and `n",
                "PARI/GP",
                "PARI/GP also supports combinatorics",
                "Copy PARI/GP",
                "GNU Octave",
                "GNU Octave rejects combinatorics",
                "Julia supports combinatorics",
                "`gamma(x)` remains available",
            ],
        ),
        (
            "docs/guide/statmechanics-and-formulas.md",
            include_str!("../../docs/guide/statmechanics-and-formulas.md"),
            &[
                "require the SageMath backend",
                "SymPy",
                "Maxima",
                "statistics",
                "advanced Sage-only helpers",
                "Qalculate!",
                "PARI/GP",
                "PARI/GP rejects statistics helpers",
                "Copy PARI/GP",
                "GNU Octave",
                "GNU Octave rejects list statistics",
                "Julia rejects list statistics",
                "Formula workbench",
                "expression",
                "output_symbol",
                "workbench_unavailable",
                "Calculate",
                "Insert into input",
                "units_conversions",
                "degC",
                "1280x800",
                "720x440",
            ],
        ),
        (
            "docs/guide/algebra-solve-systems.md",
            include_str!("../../docs/guide/algebra-solve-systems.md"),
            &[
                "SageMath",
                "SymPy",
                "Maxima",
                "Copy SymPy",
                "Copy Maxima",
                "named Sage constants",
                "provenance",
                "Qalculate!",
                "Copy Qalculate",
                "rejects `factor(...)`",
                "rejects `approx(...)`",
                "single-equation `solve`",
                "x`, `y`, `z`, and `n",
                "PARI/GP",
                "PARI/GP supports `simplify`",
                "PARI/GP rejects",
                "Copy PARI/GP",
                "GNU Octave",
                "GNU Octave rejects",
                "Copy Octave",
                "Julia",
                "Copy Julia",
                "unsupported by Julia backend",
            ],
        ),
        (
            "docs/guide/vectors-matrices.md",
            include_str!("../../docs/guide/vectors-matrices.md"),
            &[
                "supported on both SageMath and SymPy",
                "Maxima",
                "Copy Sage",
                "Copy SymPy",
                "Copy Maxima",
                "unsupported by Maxima backend",
                "provenance",
                "re-lowers",
                "Qalculate!",
                "Copy Qalculate",
                "unsupported by Qalculate! backend",
                "PARI/GP",
                "PARI/GP supports matrices",
                "rref",
                "Copy PARI/GP",
                "GNU Octave",
                "GNU Octave supports matrix literals",
                "dot(u, v)",
                "Copy Octave",
                "Julia",
                "Copy Julia",
                "Julia supports matrix literals",
                "[1; 2; 3;;]",
                "[1;;]",
            ],
        ),
        (
            "docs/guide/complex-numbers.md",
            include_str!("../../docs/guide/complex-numbers.md"),
            &[
                "supported on both SageMath and SymPy",
                "Maxima",
                "%i",
                "raw backend code",
                "unsupported diagnostic naming SageMath in Settings",
                "Qalculate!",
                "r*exp(i*theta)",
                "PARI/GP",
                "on PARI/GP, `i`/`I` lowers to",
                "PARI/GP supports numeric complex/phasor",
                "Copy PARI/GP",
                "GNU Octave",
                "GNU Octave also supports complex numbers and phasors",
                "Copy Octave",
                "Julia",
                "Julia supports numeric complex numbers and phasors",
                "Copy Julia",
            ],
        ),
        (
            "docs/guide/syntax-and-operators.md",
            include_str!("../../docs/guide/syntax-and-operators.md"),
            &[
                "SageMath default",
                "SymPy",
                "Maxima",
                "named Sage constants",
                "unsupported diagnostic naming SageMath in Settings",
                "CAS backends",
                "Qalculate!",
                "x`, `y`, `z`, and `n",
                "golden",
                "reinterpret them as units",
                "PARI/GP",
                "gp_path",
                "PARI/GP executable",
                "REPL child behind the Python proxy",
                "symbolic variables",
                "normalizes output",
                "Copy PARI/GP",
                "GNU Octave",
                "Copy Octave",
                "octave_path",
                "GNU Octave executable",
                "LOCALCAS_OCTAVE_TIMEOUT_MS",
                "Julia",
                "julia_path",
                "Copy Julia",
                "LOCALCAS_JULIA_TIMEOUT_MS",
                "julia --version",
            ],
        ),
    ];
    let normalize = |text: &str| {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    for (path, doc, needles) in checks {
        let lower = normalize(doc);
        for needle in needles {
            assert!(
                lower.contains(&normalize(needle)),
                "{path} missing backend documentation needle {needle:?}"
            );
        }
    }

    let mut backend_docs = crate::help::test_support::canonical_docs();
    backend_docs.push_str(include_str!("../../docs/guide/backends.md"));
    for source in GUIDE_SOURCES {
        backend_docs.push_str(source.markdown);
    }
    for entry in crate::help::all_entries() {
        backend_docs.push_str(entry.summary);
        backend_docs.push_str(entry.note.unwrap_or_default());
    }
    let backend_docs = normalize(&backend_docs.to_lowercase());
    for stale in [
        "maxima supports units",
        "maxima supports plots",
        "maxima supports raw",
        "maxima supports ode",
        "maxima supports pde",
        "maxima supports vectors",
        "maxima supports transforms",
        "maxima supports distributions",
        "maxima supports statistics",
        "maxima supports statistical mechanics",
        "maxima supports physical constants",
        "maxima supports steps",
        "maxima supports named sage constants",
        "qalculate supports matrices",
        "qalculate supports plots",
        "qalculate supports raw",
        "qalculate supports ode",
        "qalculate supports pde",
        "qalculate supports vectors",
        "qalculate supports transforms",
        "qalculate supports distributions",
        "qalculate supports statistics",
        "qalculate supports statistical mechanics",
        "qalculate supports steps",
        "qalculate supports approx",
        "qalculate supports factor",
        "qalculate supports limit",
        "qalculate supports taylor",
        "qalculate supports nint",
        "qalculate supports find_root",
        "qalculate supports nsolve",
        "qalculate supports systems",
        "qalculate supports symbolic constant declarations",
        "qalculate supports named sage constants",
        "qalculate is the default backend",
        "qalculate is the only backend",
        "pari/gp supports calculus",
        "pari/gp supports solving equations",
        "pari/gp supports units",
        "pari/gp supports physical constants",
        "pari/gp supports plots",
        "pari/gp supports raw",
        "pari/gp supports ode",
        "pari/gp supports pde",
        "pari/gp supports vectors",
        "pari/gp supports distributions",
        "pari/gp supports statistics",
        "pari/gp supports transforms",
        "pari/gp supports steps",
        "pari/gp supports symbolic constant declarations",
        "pari/gp supports named sage constants",
        "pari/gp is the default backend",
        "pari/gp is the only backend",
        "gnu octave supports symbolic",
        "gnu octave supports calculus",
        "gnu octave supports solving equations",
        "gnu octave supports units",
        "gnu octave supports physical constants",
        "gnu octave supports plots",
        "gnu octave supports raw",
        "gnu octave supports ode",
        "gnu octave supports pde",
        "gnu octave supports combinatorics",
        "gnu octave supports transforms",
        "gnu octave supports steps",
        "octave supports symbolic",
        "octave supports calculus",
        "octave supports units",
        "octave supports physical constants",
        "octave supports plots",
        "octave supports raw code",
        "gnu octave is the default backend",
        "gnu octave is the only backend",
        "maxima is the default backend",
        "sagemath is the only backend",
        "sympy is the only backend",
        "units and conversions require the sagemath backend",
        "compose with units only on sagemath",
        "source filter offers all, sage, and scipy;",
        "if the scipy catalog is unavailable",
        "when the scipy catalog is loaded",
        "missing scipy suppresses",
        "missing scipy/catalog hides",
        "loaded runtime constants catalog",
        "raw backend code requires the sagemath backend; the sympy and maxima backends reject",
        "on sympy and maxima the **plot** action is hidden",
    ] {
        assert!(
            !backend_docs.contains(stale),
            "backend docs contain unsupported or stale claim {stale:?}"
        );
    }
}

#[test]
fn guide_documents_qalculate_limits_and_test_commands() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme = normalize(&canonical.to_lowercase());
    let backends = normalize(&include_str!("../../docs/guide/backends.md").to_lowercase());
    for needle in [
        "qalculate! limitations",
        "qalculate supports:",
        "qalculate does not support:",
        "qalc --version",
        "qalc` and `/usr/bin/qalc",
        "failed to find a qalculate! interpreter",
        "unsupported by qalculate! backend: plots",
        "5 mathematical plus 19 physical constants",
        "qalculate! built-in catalog",
        "no sage or scipy rows",
        "localcas_qalc_path",
        "qalc_path",
        "copy qalculate",
        "x`, `y`, `z`, and `n",
        "one-shot `qalc` invocations",
        "fractions exact",
        "isolated temporary",
        "approx(...)",
        "factor(...)",
    ] {
        assert!(
            backends.contains(&normalize(needle)),
            "backends guide missing Qalculate documentation needle {needle:?}"
        );
    }

    for needle in [
        "qalculate! limitations",
        "what works on qalculate!",
        "qalculate! supports `pi`",
        "x`, `y`, `z`, and `n",
        "qalculate! built-in catalog",
        "5 mathematical",
        "19 physical constants",
        "no sage or scipy rows",
        "localcas_qalc_path",
        "localcas_qalc_version",
        "qalc_path",
        "qalculate! executable",
        "`qalc --version`",
        "`qalc` and `/usr/bin/qalc`",
        "● qalculate! <version>",
        "qalculate! not found — check settings",
        "qalculate! error — check settings",
        "copy qalculate",
        "qalculate! code:",
        "src/cas/manifests/qalculate.toml",
        "cargo test --offline --features qalculate-tests",
        "sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -d warnings",
        "cargo test --offline --test qalculate_backend --features qalculate-tests",
        "skipping qalculate! backend integration tests",
        "the default fast suite never launches `qalc`, `gp`",
        "active loaded constants catalog",
        "active constants catalog is unavailable",
        "the sympy, maxima, qalculate!, pari/gp, gnu octave, and julia backends reject",
        "corresponding maxima, qalculate!, pari/gp, gnu octave, or julia diagnostic",
        "**qalculate!** when the qalculate! catalog is loaded",
    ] {
        assert!(
            readme.contains(&normalize(needle)),
            "README missing Qalculate documentation needle {needle:?}"
        );
    }

    for stale in [
        "qalculate supports matrices",
        "qalculate supports plots",
        "qalculate supports raw",
        "qalculate supports ode",
        "qalculate supports pde",
        "qalculate supports vectors",
        "qalculate supports distributions",
        "qalculate supports statistics",
        "qalculate supports transforms",
        "qalculate supports steps",
        "qalculate supports solve systems",
        "qalculate supports symbolic constant declarations",
        "qalculate is the default backend",
        "qalculate is the only backend",
        "pari/gp supports calculus",
        "pari/gp supports solving equations",
        "pari/gp supports units",
        "pari/gp supports physical constants",
        "pari/gp supports plots",
        "pari/gp supports raw",
        "pari/gp supports ode",
        "pari/gp supports pde",
        "pari/gp supports vectors",
        "pari/gp supports distributions",
        "pari/gp supports statistics",
        "pari/gp supports transforms",
        "pari/gp supports steps",
        "pari/gp supports solve systems",
        "pari/gp supports symbolic constant declarations",
        "pari/gp is the default backend",
        "pari/gp is the only backend",
    ] {
        for (path, text) in [
            ("canonical docs", &readme),
            ("docs/guide/backends.md", &backends),
        ] {
            assert!(
                !text.contains(stale),
                "{path} contains stale Qalculate claim {stale:?}"
            );
        }
    }
}

#[test]
fn guide_documents_pari_gp_limits_and_test_commands() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme_raw = canonical.as_str();
    let readme = normalize(&readme_raw.to_lowercase());
    let backends = normalize(&include_str!("../../docs/guide/backends.md").to_lowercase());
    for needle in [
        "pari/gp limitations",
        "pari/gp supports:",
        "pari/gp does not support:",
        "gp --version",
        "gp` and `/usr/bin/gp",
        "failed to find a pari/gp interpreter",
        "unsupported by pari/gp backend: plots",
        "pari/gp spawn failures report `pari/gp error — check settings`",
        "physical constants are unavailable in the pari/gp backend; select sagemath in settings for physical constants.",
        "no stale sage, scipy, or qalculate! rows",
        "localcas_gp_path",
        "localcas_gp_version",
        "localcas_gp_timeout_ms",
        "default `5000` ms",
        "gp_path",
        "pari/gp executable",
        "copy pari/gp",
        "persistent `gp -f -q` repl child",
        "normalized",
        "symbolic transcendentals",
        "src/cas/manifests/pari_gp.toml",
        "cargo test --offline --features pari-tests",
        "sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -d warnings",
        "cargo test --offline --test pari_backend --features pari-tests",
        "skipping pari/gp backend integration tests",
        "never launches `qalc`, `gp`",
    ] {
        assert!(
            backends.contains(&normalize(needle)),
            "backends guide missing PARI/GP documentation needle {needle:?}"
        );
    }

    for needle in [
        "pari/gp limitations",
        "what works on pari/gp",
        "pari/gp supports `pi`",
        "physical constants are unavailable in the pari/gp backend; select sagemath in settings for physical constants.",
        "no stale sage, scipy, or qalculate! rows",
        "symbolic transcendentals",
        "factor(12)",
        "localcas_gp_path",
        "localcas_gp_version",
        "localcas_gp_timeout_ms",
        "5000",
        "gp_path",
        "pari/gp executable",
        "`gp --version`",
        "`gp` and `/usr/bin/gp`",
        "● pari/gp 2.19.1",
        "● pari/gp <version>",
        "pari/gp not found — check settings",
        "pari/gp error — check settings",
        "pari/gp spawn failures report `pari/gp error — check settings`",
        "failed to find a pari/gp interpreter",
        "copy pari/gp",
        "pari/gp code:",
        "src/cas/manifests/pari_gp.toml",
        "manifest `[discovery.target]` metadata",
        "cargo test --offline --features pari-tests",
        "sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -d warnings",
        "cargo test --offline --test pari_backend --features pari-tests",
        "skipping pari/gp backend integration tests",
        "never launches `qalc`, `gp`",
        "the sympy, maxima, qalculate!, pari/gp, gnu octave, and julia backends reject",
        "corresponding maxima, qalculate!, pari/gp, gnu octave, or julia diagnostic",
        "gp -f -q",
        "repl",
    ] {
        assert!(
            readme.contains(&normalize(needle)),
            "README missing PARI/GP documentation needle {needle:?}"
        );
    }

    let mut all_docs = crate::help::test_support::canonical_docs();
    for source in GUIDE_SOURCES {
        all_docs.push_str(source.markdown);
    }
    for entry in crate::help::all_entries() {
        all_docs.push_str(entry.summary);
        all_docs.push_str(entry.note.unwrap_or_default());
    }
    let all_docs = normalize(&all_docs.to_lowercase());
    for stale in [
        "pari/gp supports calculus",
        "pari/gp supports solving equations",
        "pari/gp supports units",
        "pari/gp supports physical constants",
        "pari/gp supports plots",
        "pari/gp supports raw",
        "pari/gp supports ode",
        "pari/gp supports pde",
        "pari/gp supports vectors",
        "pari/gp supports distributions",
        "pari/gp supports statistics",
        "pari/gp supports transforms",
        "pari/gp supports steps",
        "pari/gp supports solve systems",
        "pari/gp supports symbolic constant declarations",
        "pari/gp is the default backend",
        "pari/gp is the only backend",
    ] {
        assert!(
            !all_docs.contains(stale),
            "README, guides, or Help contain stale PARI/GP claim {stale:?}"
        );
    }

    for source in GUIDE_SOURCES {
        let doc = normalize(&source.markdown.to_lowercase());
        assert!(
            doc.contains("pari/gp"),
            "{} must mention PARI/GP backend selection, limits, or commands",
            source.path
        );
        assert!(
            doc.contains("settings") || doc.contains("backend"),
            "{} must mention backend selection",
            source.path
        );
    }
}

#[test]
fn guide_pari_gp_lowering_examples_match_actual_lowering() {
    let cases = [
        (
            "docs/guide/backends.md",
            include_str!("../../docs/guide/backends.md"),
            vec![
                ("det([1,2;3,4])", "matdet([1, 2; 3, 4])"),
                ("inverse([1,2;3,4])", "([1, 2; 3, 4])^-1"),
                ("eigenvalues([1,2;3,4])", "polroots(charpoly([1, 2; 3, 4]))"),
            ],
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
            vec![
                ("factor(x^2 - 1)", "factor(x^2-1)"),
                ("det([1,2;3,4])", "matdet([1, 2; 3, 4])"),
            ],
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
            vec![
                ("factor(x^2 - 1)", "factor(x^2-1)"),
                ("det([1,2;3,4])", "matdet([1, 2; 3, 4])"),
            ],
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            vec![
                ("factor(x^2 - 1)", "factor(x^2-1)"),
                ("det([1,2;3,4])", "matdet([1, 2; 3, 4])"),
            ],
        ),
        (
            "docs/guide/algebra-solve-systems.md",
            include_str!("../../docs/guide/algebra-solve-systems.md"),
            vec![
                ("factor(x^2 - 1)", "factor(x^2-1)"),
                ("expand((x+1)^2)", "((x+1)^2)"),
            ],
        ),
    ];
    for (path, doc, examples) in cases {
        for (input, expected) in examples {
            let lowered = crate::cas::PariGpLowering::new()
                .lower(input)
                .unwrap_or_else(|diagnostics| panic!("{input}: {diagnostics:?}"));
            assert_eq!(lowered.code, expected, "{path}: lowering {input}");
            assert!(
                doc.contains(&format!("`{expected}`")),
                "{path} is missing exact lowered example `{expected}`"
            );
        }
    }
}

#[test]
fn guide_documents_gnu_octave_limits_and_test_commands() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme_raw = canonical.as_str();
    let readme = normalize(&readme_raw.to_lowercase());
    let backends = normalize(&include_str!("../../docs/guide/backends.md").to_lowercase());
    for needle in [
        "gnu octave limitations",
        "gnu octave supports:",
        "gnu octave does not support:",
        "sixth local backend",
        "octave-cli --version",
        "octave-cli` and `/usr/bin/octave-cli",
        "failed to find a gnu octave interpreter",
        "unsupported by gnu octave backend: plots",
        "gnu octave not found — check settings",
        "gnu octave error — check settings",
        "physical constants are unavailable in the gnu octave backend; select sagemath in settings for physical constants.",
        "no stale sage, scipy, or qalculate! rows",
        "localcas_octave_path",
        "localcas_octave_version",
        "localcas_octave_timeout_ms",
        "default `5000` ms",
        "octave_path",
        "gnu octave executable",
        "copy octave",
        "octave code:",
        "src/cas/manifests/octave.toml",
        "src/cas/worker/octave_worker.py",
        "lowering = \"manifest\"",
        "transpose([1, 2, 3])",
        "dot(u, v)",
        "never shells out to sympy",
        "cargo test --offline --features octave-tests",
        "cargo test --offline --features julia-tests",
        "sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -d warnings",
        "cargo test --offline --test octave_backend --features octave-tests",
        "skipping gnu octave backend integration tests",
        "never launches `qalc`, `gp`, `octave-cli`, `julia`",
    ] {
        assert!(
            backends.contains(&normalize(needle)),
            "backends guide missing GNU Octave documentation needle {needle:?}"
        );
    }

    for needle in [
        "gnu octave limitations",
        "what works on gnu octave",
        "gnu octave maps `pi`",
        "physical constants are unavailable in the gnu octave backend; select sagemath in settings for physical constants.",
        "no stale sage, scipy, or qalculate! rows",
        "localcas_octave_path",
        "localcas_octave_version",
        "localcas_octave_timeout_ms",
        "5000",
        "octave_path",
        "gnu octave executable",
        "`octave-cli --version`",
        "`octave-cli` and `/usr/bin/octave-cli`",
        "● gnu octave 11.3.0",
        "● gnu octave <version>",
        "gnu octave not found — check settings",
        "gnu octave error — check settings",
        "gnu octave spawn failures report `gnu octave error — check settings`",
        "failed to find a gnu octave interpreter",
        "copy octave",
        "octave code:",
        "src/cas/manifests/octave.toml",
        "src/cas/worker/octave_worker.py",
        "`[discovery.target]` manifest metadata",
        "cargo test --offline --features octave-tests",
        "cargo test --offline --features julia-tests",
        "sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -d warnings",
        "cargo test --offline --test octave_backend --features octave-tests",
        "skipping gnu octave backend integration tests",
        "never launches `qalc`, `gp`, `octave-cli`, `julia`",
        "the sympy, maxima, qalculate!, pari/gp, gnu octave, and julia backends reject",
        "corresponding maxima, qalculate!, pari/gp, gnu octave, or julia diagnostic",
        "transpose([1, 2, 3])",
        "never shells out to sympy",
    ] {
        assert!(
            readme.contains(&normalize(needle)),
            "README missing GNU Octave documentation needle {needle:?}"
        );
    }

    let mut all_docs = String::from(readme_raw);
    for source in GUIDE_SOURCES {
        all_docs.push_str(source.markdown);
    }
    for entry in crate::help::all_entries() {
        all_docs.push_str(entry.summary);
        all_docs.push_str(entry.note.unwrap_or_default());
    }
    let all_docs = normalize(&all_docs.to_lowercase());
    for stale in [
        "gnu octave supports symbolic",
        "gnu octave supports calculus",
        "gnu octave supports solving equations",
        "gnu octave supports units",
        "gnu octave supports physical constants",
        "gnu octave supports plots",
        "gnu octave supports raw",
        "gnu octave supports ode",
        "gnu octave supports pde",
        "gnu octave supports combinatorics",
        "gnu octave supports transforms",
        "gnu octave supports steps",
        "octave supports symbolic",
        "octave supports calculus",
        "octave supports units",
        "octave supports physical constants",
        "octave supports plots",
        "octave supports raw code",
        "gnu octave is the default backend",
        "gnu octave is the only backend",
    ] {
        assert!(
            !all_docs.contains(stale),
            "README, guides, or Help contain stale GNU Octave claim {stale:?}"
        );
    }

    for source in GUIDE_SOURCES {
        let doc = normalize(&source.markdown.to_lowercase());
        assert!(
            doc.contains("gnu octave"),
            "{} must mention GNU Octave backend selection, limits, or commands",
            source.path
        );
        assert!(
            doc.contains("settings") || doc.contains("backend"),
            "{} must mention backend selection",
            source.path
        );
    }
}

#[test]
fn guide_gnu_octave_lowering_examples_match_actual_lowering() {
    let lowering = crate::cas::ManifestLowering::new(
        crate::cas::load_manifest(crate::cas::OCTAVE_MANIFEST_TOML)
            .expect("GNU Octave manifest validates"),
    );
    let cases = [
        (
            "docs/guide/backends.md",
            include_str!("../../docs/guide/backends.md"),
            vec![
                ("2x + 3", "2*x+3"),
                ("[1, 2, 3]", "transpose([1, 2, 3])"),
                ("[[1, 2], [3, 4]]", "[1, 2; 3, 4]"),
                ("[1, 2; 3, 4]", "[1, 2; 3, 4]"),
                ("det([1,2;3,4])", "det([1, 2; 3, 4])"),
                ("inverse([1,2;3,4])", "inv([1, 2; 3, 4])"),
                ("eigenvalues([1,2;3,4])", "eig([1, 2; 3, 4])"),
                ("polar(2, pi/3)", "((2)*exp(1i*(pi/3)))"),
                ("rect(2, pi/3)", "((2)*cos(pi/3)+1i*(2)*sin(pi/3))"),
            ],
        ),
        (
            "docs/guide/vectors-matrices.md",
            include_str!("../../docs/guide/vectors-matrices.md"),
            vec![
                ("[1, 2, 3]", "transpose([1, 2, 3])"),
                ("[1,2;3,4]", "[1, 2; 3, 4]"),
            ],
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            vec![
                ("2x + 3", "2*x+3"),
                ("[1, 2, 3]", "transpose([1, 2, 3])"),
                ("[1,2;3,4]", "[1, 2; 3, 4]"),
            ],
        ),
    ];
    for (path, doc, examples) in cases {
        for (input, expected) in examples {
            let lowered = lowering
                .lower(input)
                .unwrap_or_else(|diagnostics| panic!("{input}: {diagnostics:?}"));
            assert_eq!(lowered.code, expected, "{path}: lowering {input}");
            assert!(
                doc.contains(&format!("`{expected}`")),
                "{path} is missing exact lowered GNU Octave example `{expected}`"
            );
        }
    }
}

#[test]
fn guide_documents_julia_limits_and_test_commands() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme_raw = canonical.as_str();
    let readme = normalize(&readme_raw.to_lowercase());
    let backends = normalize(&include_str!("../../docs/guide/backends.md").to_lowercase());
    for needle in [
        "julia limitations",
        "julia supports:",
        "julia does not support:",
        "seventh local backend",
        "julia --version",
        "julia` and `/usr/bin/julia",
        "failed to find a julia interpreter",
        "unsupported by julia backend: plots",
        "julia not found — check settings",
        "julia error — check settings",
        "physical constants are unavailable in the julia backend; select sagemath in settings for physical constants.",
        "no stale sage, scipy, or qalculate! rows",
        "localcas_julia_path",
        "localcas_julia_version",
        "localcas_julia_timeout_ms",
        "default `5000` ms",
        "julia_path",
        "julia executable",
        "copy julia",
        "julia code:",
        "src/cas/manifests/julia.toml",
        "src/cas/worker/julia_worker.py",
        "lowering = \"manifest\"",
        "exact_divide_operator = \"//\"",
        "[1 2; 3 4]",
        "factorial(big(5))",
        "(`solve`, `nsolve`, `find_root`, top-level `==` auto-solve)",
        "base julia stdlib",
        "no package installs",
        "no network access",
        "cargo test --offline --features julia-tests",
        "sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -d warnings",
        "cargo test --offline --test julia_backend --features julia-tests",
        "skipping julia backend integration tests",
        "never launches `qalc`, `gp`, `octave-cli`, `julia`",
    ] {
        assert!(
            backends.contains(&normalize(needle)),
            "backends guide missing Julia documentation needle {needle:?}"
        );
    }

    for needle in [
        "julia limitations",
        "what works on julia",
        "julia maps `pi`",
        "physical constants are unavailable in the julia backend; select sagemath in settings for physical constants.",
        "no stale sage, scipy, or qalculate! rows",
        "localcas_julia_path",
        "localcas_julia_version",
        "localcas_julia_timeout_ms",
        "5000",
        "julia_path",
        "julia executable",
        "`julia --version`",
        "`julia` and `/usr/bin/julia`",
        "● julia 1.12.3",
        "● julia <version>",
        "julia not found — check settings",
        "julia error — check settings",
        "julia spawn failures report `julia error — check settings`",
        "failed to find a julia interpreter",
        "copy julia",
        "julia code:",
        "src/cas/manifests/julia.toml",
        "src/cas/worker/julia_worker.py",
        "`[discovery.target]` manifest metadata",
        "exact_divide_operator = \"//\"",
        "factorial(big(5))",
        "gamma",
        "erf",
        "rref",
        "eigenvectors",
        "charpoly",
        "(`solve`, `nsolve`, `find_root`, top-level `==` auto-solve)",
        "base julia stdlib",
        "no package installs",
        "no network access",
        "cargo test --offline --features julia-tests",
        "sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests",
        "cargo clippy --all-targets --offline --features sage-tests,sympy-tests,maxima-tests,qalculate-tests,pari-tests,octave-tests,julia-tests -- -d warnings",
        "cargo test --offline --test julia_backend --features julia-tests",
        "skipping julia backend integration tests",
        "never launches `qalc`, `gp`, `octave-cli`, `julia`",
        "the sympy, maxima, qalculate!, pari/gp, gnu octave, and julia backends reject",
        "corresponding maxima, qalculate!, pari/gp, gnu octave, or julia diagnostic",
    ] {
        assert!(
            readme.contains(&normalize(needle)),
            "README missing Julia documentation needle {needle:?}"
        );
    }

    let mut all_docs = String::from(readme_raw);
    for source in GUIDE_SOURCES {
        all_docs.push_str(source.markdown);
    }
    for entry in crate::help::all_entries() {
        all_docs.push_str(entry.summary);
        all_docs.push_str(entry.note.unwrap_or_default());
    }
    let all_docs = normalize(&all_docs.to_lowercase());
    for stale in [
        "julia supports symbolic",
        "julia supports calculus",
        "julia supports solving equations",
        "julia supports units",
        "julia supports physical constants",
        "julia supports plots",
        "julia supports raw",
        "julia supports ode",
        "julia supports pde",
        "julia supports transforms",
        "julia supports steps",
        "julia supports named sage constants",
        "julia is the default backend",
        "julia is the only backend",
        "all six built-in backends",
        "six built-in backends",
        "six built-ins first",
        "after the six built-ins",
    ] {
        assert!(
            !all_docs.contains(stale),
            "README, guides, or Help contain stale Julia/six-backend claim {stale:?}"
        );
    }

    for source in GUIDE_SOURCES {
        let doc = normalize(&source.markdown.to_lowercase());
        assert!(
            doc.contains("julia"),
            "{} must mention Julia backend selection, limits, or commands",
            source.path
        );
        assert!(
            doc.contains("settings") || doc.contains("backend"),
            "{} must mention backend selection",
            source.path
        );
    }
}

#[test]
fn guide_julia_lowering_examples_match_actual_lowering() {
    let lowering = crate::cas::ManifestLowering::new(
        crate::cas::load_manifest(crate::cas::JULIA_MANIFEST_TOML)
            .expect("Julia manifest validates"),
    );
    let cases = [
        (
            "docs/guide/backends.md",
            include_str!("../../docs/guide/backends.md"),
            vec![
                ("2x + 3", "2*x+3"),
                ("1/3", "1//3"),
                ("[1, 2, 3]", "[1, 2, 3]"),
                ("[[1, 2], [3, 4]]", "[1 2; 3 4]"),
                ("[1, 2; 3, 4]", "[1 2; 3 4]"),
                ("det([1,2;3,4])", "det([1 2; 3 4])"),
                ("inverse([1,2;3,4])", "inv([1 2; 3 4])"),
                ("eigenvalues([1,2;3,4])", "eigvals([1 2; 3 4])"),
                ("trace([1,2;3,4])", "tr([1 2; 3 4])"),
                ("polar(2, pi/3)", "((2)*exp(im*(pi/3)))"),
                ("rect(2, pi/3)", "((2)*cos(pi/3)+im*(2)*sin(pi/3))"),
                ("factorial(5)", "factorial(big(5))"),
            ],
        ),
        (
            "docs/guide/vectors-matrices.md",
            include_str!("../../docs/guide/vectors-matrices.md"),
            vec![("[1,2;3,4]", "[1 2; 3 4]")],
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            vec![
                ("2x + 3", "2*x+3"),
                ("1/3", "1//3"),
                ("[1, 2, 3]", "[1, 2, 3]"),
                ("[[1, 2], [3, 4]]", "[1 2; 3 4]"),
                ("det([1,2;3,4])", "det([1 2; 3 4])"),
                ("polar(2, pi/3)", "((2)*exp(im*(pi/3)))"),
                ("factorial(5)", "factorial(big(5))"),
            ],
        ),
    ];
    for (path, doc, examples) in cases {
        for (input, expected) in examples {
            let lowered = lowering
                .lower(input)
                .unwrap_or_else(|diagnostics| panic!("{input}: {diagnostics:?}"));
            assert_eq!(lowered.code, expected, "{path}: lowering {input}");
            assert!(
                doc.contains(&format!("`{expected}`")),
                "{path} is missing exact lowered Julia example `{expected}`"
            );
        }
    }
}

#[test]
fn docs_document_usage_ranked_completions_skeletons_and_reset() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let skeleton_docs: [(&str, &str); 6] = [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/syntax-and-operators.md",
            include_str!("../../docs/guide/syntax-and-operators.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
        (
            "docs/adr/0001-multiple-cas-backends.md",
            include_str!("../../docs/adr/0001-multiple-cas-backends.md"),
        ),
    ];
    for (path, raw) in skeleton_docs {
        let doc = normalize(raw);
        for exact in [
            "int  dx",
            "`d/dx `",
            "`solve(, x)`",
            "`plot(, x=-5..5)`",
            "duplicate `dx` guard",
        ] {
            assert!(
                raw.contains(exact),
                "{path} missing exact completion skeleton documentation needle {exact:?}"
            );
        }
        for needle in ["duplicate `dx` guard", "preserv", "auto-evaluat"] {
            assert!(
                doc.contains(needle),
                "{path} missing completion skeleton documentation needle {needle:?}"
            );
        }
    }

    let feature_docs: [(&str, &str); 5] = [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
        (
            "docs/adr/0001-multiple-cas-backends.md",
            include_str!("../../docs/adr/0001-multiple-cas-backends.md"),
        ),
    ];
    for (path, raw) in feature_docs {
        let doc = normalize(raw);
        for needle in [
            "usage-ranked",
            "frequency",
            "recency",
            "context tier",
            "capability filtering",
            "solve(, x)",
            "plot(, x=-5..5)",
            "usage.json",
            "reset completion usage",
            "worker",
            "network",
        ] {
            assert!(
                doc.contains(needle),
                "{path} missing usage-ranked completion documentation needle {needle:?}"
            );
        }
    }

    let support_docs: [(&str, &str); 2] = [
        (
            "docs/guide/backends.md",
            include_str!("../../docs/guide/backends.md"),
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
        ),
    ];
    for (path, raw) in support_docs {
        let doc = normalize(raw);
        for needle in [
            "capability",
            "usage.json",
            "reset completion usage",
            "no worker or network calls",
        ] {
            assert!(
                doc.contains(needle),
                "{path} missing completion capability/usage documentation needle {needle:?}"
            );
        }
    }
    let backends = normalize(include_str!("../../docs/guide/backends.md"));
    assert!(
        backends.contains("no backend-specific completion ui branches"),
        "backends guide missing no-backend-specific-UI-branches claim"
    );
    assert!(
        backends.contains("unknown entries stay visible")
            && backends.contains("never restores hidden rows or crosses a context tier"),
        "backends guide missing unknown/usage filtering guarantees"
    );
    let constants = normalize(include_str!("../../docs/guide/constants-and-units.md"));
    assert!(
        constants.contains("dedicated `#` and unit/conversion pickers")
            && constants.contains("never mix stale or unsupported entries"),
        "constants guide missing capability-aware picker guarantees"
    );

    let browser = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    assert!(
        browser.contains("session variables and constants first inside call arguments"),
        "browser guide must describe call-argument ordering as session variables/constants first"
    );
    for (path, raw) in [
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
    ] {
        let doc = normalize(raw);
        assert!(
            doc.contains("session variables and constants") && doc.contains("call arguments"),
            "{path} missing accurate call-argument completion ordering wording"
        );
    }

    let mut corpus = String::new();
    for (_, raw) in skeleton_docs {
        corpus.push_str(&normalize(raw));
    }
    corpus.push_str(&normalize(include_str!("../../docs/guide/backends.md")));
    corpus.push_str(&normalize(include_str!(
        "../../docs/guide/constants-and-units.md"
    )));
    for stale in [
        "functions inside calls",
        "functions first inside call arguments",
        "functions first in call arguments",
        "usage ranking overrides context tiers",
        "usage ranking bypasses capability filtering",
        "reset completion usage clears history",
        "reset completion usage clears editor input",
        "usage.json stores calculation history",
        "usage data is sent to the worker",
        "completions auto-evaluate",
        "accepting a completion evaluates",
    ] {
        assert!(
            !corpus.contains(stale),
            "docs still contain stale completion claim {stale:?}"
        );
    }
}

#[test]
fn docs_document_manifest_v2_runtime_and_reject_stale_v1_claims() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let mut corpus = crate::help::test_support::canonical_docs();
    corpus.push_str(include_str!("../../docs/guide/backends.md"));
    corpus.push_str(include_str!("../../docs/guide/getting-started.md"));
    corpus.push_str(include_str!("../../docs/guide/browser-settings-export.md"));
    corpus.push_str(include_str!("../../docs/guide/raw-sage-and-diagnostics.md"));
    corpus.push_str(include_str!("../../docs/guide/constants-and-units.md"));
    for entry in crate::help::all_entries() {
        corpus.push_str(entry.summary);
        corpus.push_str(entry.note.unwrap_or_default());
        corpus.push_str(&entry.syntax.join(" "));
    }
    let corpus = normalize(&corpus);

    for needle in [
        "schema_version = 2",
        "schema v2",
        "`$xdg_config_home/localcas/manifests`",
        "add a backend with toml without rust changes",
        "external adapter",
        "json-lines",
        "builtin_adapter",
        "lowering = \"manifest\"",
        "src/cas/manifests/julia.toml",
        "src/cas/worker/julia_worker.py",
        "per-file errors",
        "no manifest result-normalization rules",
        "no shell interpolation",
        "symlink escapes",
        "executable bit",
        "unsupported by",
        "select sagemath in settings",
        "CAS backend dropdown",
        "Checking…",
        "overrides take precedence",
        "bounded, argv-only, no-shell, offline",
        "require restart",
        "No discovery probe declared",
    ] {
        let needle = normalize(needle);
        assert!(
            corpus.contains(&needle),
            "docs/Help missing manifest v2 documentation needle {needle:?}"
        );
    }

    for stale in [
        "schema v1",
        "schema_version = 1",
        "pure integration seam",
        "not the default app runtime yet",
        "not the default runtime yet",
        "dynamic backend loading ui",
        "#94",
        "runtime-only in the schema v1 manifest",
        "runtime-only in schema v1",
        "maxima custom executable discovery is runtime-only",
        "qalculate! custom executable discovery is runtime-only",
        "pari/gp custom executable discovery is runtime-only",
        "unknown backend ids fall back to sagemath without failing startup",
    ] {
        let stale = normalize(stale);
        assert!(
            !corpus.contains(&stale),
            "docs/Help still contains stale manifest claim {stale:?}"
        );
    }
}

#[test]
fn docs_verify_manifest_schema_required_optional_fields_and_custom_surfaces() {
    fn normalize(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme = normalize(&canonical);
    let adr = normalize(include_str!("../../docs/adr/0001-multiple-cas-backends.md"));
    let backends = normalize(include_str!("../../docs/guide/backends.md"));
    let constants = normalize(include_str!("../../docs/guide/constants-and-units.md"));
    let browser = normalize(include_str!("../../docs/guide/browser-settings-export.md"));

    // Issue #94 dropdown/discovery behavior is documented in README, ADR,
    // and guides, including dynamic custom ids staying readable.
    for (path, doc) in [
        ("canonical docs", &readme),
        ("docs/adr/0001-multiple-cas-backends.md", &adr),
        ("docs/guide/backends.md", &backends),
        ("docs/guide/browser-settings-export.md", &browser),
        ("docs/guide/constants-and-units.md", &constants),
    ] {
        for needle in [
            "CAS backend dropdown",
            "Checking…",
            "Available",
            "Unavailable",
            "Refresh",
            "overrides take precedence",
            "bounded, argv-only, no-shell, offline",
            "require restart",
        ] {
            assert!(
                doc.contains(&normalize(needle)),
                "{path} missing backend dropdown/discovery needle {needle:?}"
            );
        }
    }
    for (path, doc) in [
        ("canonical docs", &readme),
        ("docs/adr/0001-multiple-cas-backends.md", &adr),
        ("docs/guide/backends.md", &backends),
    ] {
        for needle in ["`[a-z0-9_]+`", "raw id"] {
            assert!(
                doc.contains(&normalize(needle)),
                "{path} missing dynamic custom-id readability needle {needle:?}"
            );
        }
    }
    for (path, doc) in [
        ("docs/guide/browser-settings-export.md", &browser),
        ("docs/guide/backends.md", &backends),
    ] {
        for needle in ["unknown valid custom ids", "raw id", "readable in history"] {
            assert!(
                doc.contains(&normalize(needle)),
                "{path} missing unknown custom-id documentation needle {needle:?}"
            );
        }
    }

    // Inline catalog entries require aliases; only units/physical/latex/
    // provenance are optional (matching parse_catalog_constants).
    let catalog_fact = "(`slug`, `token`, `title`, `description`, `value`, `aliases`, and optional `units`, `physical`, `latex`, `provenance`)";
    for (path, doc) in [
        ("canonical docs", &readme),
        ("docs/adr/0001-multiple-cas-backends.md", &adr),
        ("docs/guide/backends.md", &backends),
        ("docs/guide/constants-and-units.md", &constants),
    ] {
        assert!(
            doc.contains(&normalize(catalog_fact)),
            "{path} missing exact inline catalog required/optional field order"
        );
        assert!(
            !doc.contains("optional `units`, `physical`, `aliases`"),
            "{path} incorrectly marks aliases optional"
        );
    }
    assert!(readme.contains(&normalize(
        "(`slug`, `token`, `title`, `description`, `value`, `aliases`, and optional `units`, `physical`, `latex`, `provenance`)"
    )));

    // [discovery.target] requires program_candidates, version_args, and
    // missing_error; version_marker, version_source, program_env, version_env,
    // override_error, and command_label are optional (matching
    // parse_discovery_target).
    assert!(readme.contains(&normalize(
        "required `program_candidates`, `version_args`, `missing_error`, and optional `version_marker`, `version_source = \"stdout\" | \"stderr\" | \"both\"` (default `\"both\"`), `program_env`, `version_env`, `override_error`, and `command_label`"
    )));
    assert!(adr.contains(&normalize(
        "required `program_candidates`, `version_args`, and `missing_error`, plus optional `version_marker`, `version_source = \"stdout\" | \"stderr\" | \"both\"` (default `\"both\"`), `program_env`, `version_env`, `override_error`, and `command_label`"
    )));
    assert!(backends.contains(&normalize(
        "required `program_candidates`, `version_args`, `missing_error` and optional `version_marker`, `version_source` (default `\"both\"`), `program_env`, `version_env`, `override_error`, `command_label`"
    )));
    for (path, doc) in [
        ("canonical docs", &readme),
        ("docs/adr/0001-multiple-cas-backends.md", &adr),
        ("docs/guide/backends.md", &backends),
    ] {
        assert!(
            !doc.contains("`program_candidates`, `version_args`, `version_marker`"),
            "{path} still lists version_marker as required target metadata"
        );
        assert!(
            !doc.contains("`program_candidates`, `version_args`, `version_source`"),
            "{path} still lists version_source as required target metadata"
        );
    }

    // Task 6 schema additions (steps/targets/external/oneshot) are documented
    // across README/ADR/guides with accurate validation constraints.
    for (path, doc) in [
        ("canonical docs", &readme),
        ("docs/adr/0001-multiple-cas-backends.md", &adr),
        ("docs/guide/backends.md", &backends),
    ] {
        for needle in [
            "oneshot_cli",
            "prelude_args",
            "prelude_file",
            "output_framing",
            "[[worker.output_rules]]",
            "version_regex",
            "probe_timeout_secs",
            "startup_error",
            "kind = \"external\"",
            "`catalog.path`",
            "256 KiB",
        ] {
            assert!(
                doc.contains(&normalize(needle)),
                "{path} missing Task 6 schema documentation needle {needle:?}"
            );
        }
    }
    for (path, doc) in [
        ("canonical docs", &readme),
        ("docs/guide/backends.md", &backends),
        ("docs/guide/constants-and-units.md", &constants),
        ("docs/guide/browser-settings-export.md", &browser),
    ] {
        for needle in ["external", "256"] {
            assert!(
                doc.contains(needle),
                "{path} missing external catalog documentation needle {needle:?}"
            );
        }
    }
    assert!(normalize(&readme).contains("session_assignments = false"));
    assert!(normalize(&backends).contains("session_assignments = false"));
    assert!(normalize(&adr).contains("session_assignments = false"));

    // Custom manifest provenance, copy labels, tooltips, and catalog reset
    // rules are documented in the secondary guides too.
    for needle in [
        "Copy <custom code_label>",
        "display_name",
        "raw custom id fallback",
        "custom manifests with `inline` install their manifest-defined catalog ready",
        "`worker` reloads the worker runtime constants catalog (SciPy constants on SageMath/SymPy)",
        "`qalculate` uses the built-in catalog",
        "`none` shows a capability-aware unavailable note",
        "custom manifest override fields follow discovery: Python interpreter for `python_probe` without a target, executable for `[discovery.target]`, hidden for `direct` without a target",
    ] {
        assert!(
            browser.contains(&normalize(needle)),
            "browser-settings-export guide missing custom manifest needle {needle:?}"
        );
    }
    for needle in [
        "Copy <custom code_label>",
        "display name for provenance badges",
        "`inline` installs the manifest-defined catalog ready",
        "`worker` reloads the worker runtime constants catalog (SciPy constants on SageMath/SymPy)",
        "`qalculate` uses the built-in Qalculate! catalog",
        "`none` shows a capability-aware unavailable note",
    ] {
        assert!(
            constants.contains(&normalize(needle)),
            "constants guide missing custom manifest needle {needle:?}"
        );
    }
    for needle in [
        "When TOML alone suffices vs an adapter script",
        "TOML alone configures a local backend whose worker is an existing executable/CLI launched with `[worker] command`",
        "Write an adapter script referenced by `external_script` or `embedded_script`",
    ] {
        assert!(
            readme.contains(&normalize(needle)) && backends.contains(&normalize(needle)),
            "README/backends guide missing TOML-vs-adapter documentation needle {needle:?}"
        );
    }
    for needle in [
        "Unit tables map unit tokens for lowering only",
        "exact offline unit catalog metadata (factors, dimensions, previews, aliases) remains built-in",
        "manifests cannot declare a separate units catalog or external units file",
        "override_env",
        "`direct` discovery without a target",
    ] {
        assert!(
            readme.contains(&normalize(needle)) && backends.contains(&normalize(needle)),
            "README/backends guide missing manifest override/units documentation needle {needle:?}"
        );
    }
    assert!(backends.contains(&normalize(
        "Desk history tooltips show `Sage:` (SageMath), `Qalculate! code:` (Qalculate!), or `<code_label> code:` otherwise"
    )));
    assert!(backends.contains("`<custom code_label> code:`"));
    assert!(!backends.contains("thread/code metadata"));
}

#[test]
fn docs_document_backend_dropdown_discovery_and_reject_radio_wording() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let canonical = crate::help::test_support::canonical_docs();
    let readme = normalize(&canonical);
    let backends = normalize(include_str!("../../docs/guide/backends.md"));
    let browser = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    let getting_started = normalize(include_str!("../../docs/guide/getting-started.md"));
    let constants = normalize(include_str!("../../docs/guide/constants-and-units.md"));
    let raw = normalize(include_str!("../../docs/guide/raw-sage-and-diagnostics.md"));
    let adr = normalize(include_str!("../../docs/adr/0001-multiple-cas-backends.md"));
    let quick = normalize(crate::help::quick_start().note.expect("quick_start note"));

    let checks: [(&str, &str, &[&str]); 8] = [
        (
            "canonical docs",
            &readme,
            &[
                "CAS backend dropdown",
                "`label — status`",
                "Checking…",
                "Available",
                "discovered version",
                "Unavailable",
                "Hovering an option shows its full detail or actionable error",
                "Refresh",
                "Auto-detected at startup; Refresh re-probes; overrides take precedence.",
                "runs automatically at startup, whenever Settings opens, and on the explicit **Refresh** button",
                "bounded, argv-only, no-shell, offline",
                "stale results are discarded",
                "no probe launches per keystroke",
                "active backend's row uses live worker status",
                "never reloads manifests or discovers new manifests",
                "Newly added or edited user manifests require restart",
                "Unavailable entries remain selectable and persistable",
                "raw id",
                "remain readable in history and provenance badges",
                "`[a-z0-9_]+`",
                "no network access",
                "No discovery probe declared",
            ],
        ),
        (
            "docs/guide/backends.md",
            &backends,
            &[
                "CAS backend dropdown",
                "`label — status`",
                "Checking…",
                "Available",
                "discovered version string",
                "Unavailable",
                "Refresh",
                "Auto-detected at startup; Refresh re-probes; overrides take precedence.",
                "runs automatically at startup, whenever Settings opens, and on **Refresh**",
                "bounded, argv-only, no-shell, offline",
                "stale results are discarded",
                "no probe launches per keystroke",
                "live worker status",
                "never reloads manifests or discovers new manifests",
                "require restart",
                "one override field per manifest",
                "raw id",
                "probe_manifest",
                "No discovery probe declared",
                "target validation uses `[discovery.target].probe_timeout_secs`",
                "Python probes use a fixed `5` s timeout",
            ],
        ),
        (
            "docs/guide/browser-settings-export.md",
            &browser,
            &[
                "CAS backend dropdown",
                "Checking…",
                "Available",
                "Unavailable",
                "Refresh",
                "Auto-detected at startup; Refresh re-probes; overrides take precedence.",
                "runs automatically at startup, whenever Settings opens, and on **Refresh**",
                "bounded, argv-only, no-shell, offline",
                "stale generations/draft keys are discarded",
                "no probe launch per keystroke",
                "live worker status",
                "never reloads manifests",
                "require restart",
                "raw id",
                "one override field per manifest",
            ],
        ),
        (
            "docs/guide/getting-started.md",
            &getting_started,
            &[
                "CAS backend dropdown",
                "Checking…",
                "Available",
                "discovered version",
                "Unavailable",
                "Refresh",
                "overrides take precedence",
                "bounded, argv-only, no-shell, offline",
                "auto-detects at startup, when Settings opens, and on **Refresh**",
                "discard stale results",
                "never spawn workers or launch per keystroke",
                "newly added or edited manifests require restart",
                "Refresh re-probes existing entries only",
                "raw ids",
            ],
        ),
        (
            "docs/guide/constants-and-units.md",
            &constants,
            &[
                "CAS backend dropdown",
                "Checking…",
                "Available",
                "discovered version",
                "Unavailable",
                "Refresh",
                "overrides take precedence",
                "bounded, argv-only, no-shell, offline",
                "auto-detects availability",
                "re-probes loaded entries with current overrides",
                "require restart",
                "registry loads only at startup",
                "never spawn workers or mutate history/selection",
            ],
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            &raw,
            &[
                "CAS backend dropdown",
                "Checking…",
                "Available",
                "Unavailable",
                "Refresh",
                "overrides take precedence",
                "bounded, argv-only, no-shell, offline",
                "never spawn workers or mutate history/selection",
                "require restart",
                "Refresh re-probes existing loaded entries only",
            ],
        ),
        (
            "docs/adr/0001-multiple-cas-backends.md",
            &adr,
            &[
                "CAS backend dropdown",
                "`label — status`",
                "Checking…",
                "Available",
                "Unavailable",
                "probe_manifest",
                "ManifestProbe",
                "No discovery probe declared",
                "bounded, argv-only, no-shell, offline",
                "overrides take precedence",
                "Discovery auto-runs at startup, when Settings opens, and on Refresh",
                "live worker status",
                "stale generation/key discard",
                "never reloads manifests",
                "require restart",
            ],
        ),
        (
            "quick_start help note",
            &quick,
            &[
                "CAS backend dropdown",
                "Checking…",
                "Available",
                "discovered version",
                "Unavailable",
                "Refresh",
                "auto-detects at startup and when Settings opens",
                "overrides take precedence",
                "bounded, argv-only, no shell, and offline",
                "require restart",
                "raw ids",
            ],
        ),
    ];
    for (path, doc, needles) in checks {
        for needle in needles {
            assert!(
                doc.contains(&normalize(needle)),
                "{path} missing backend dropdown/discovery documentation needle {needle:?}"
            );
        }
    }

    let mut corpus = String::new();
    corpus.push_str(&readme);
    corpus.push_str(&backends);
    corpus.push_str(&browser);
    corpus.push_str(&getting_started);
    corpus.push_str(&constants);
    corpus.push_str(&raw);
    corpus.push_str(&adr);
    for entry in crate::help::all_entries() {
        corpus.push_str(&normalize(entry.summary));
        corpus.push_str(&normalize(entry.note.unwrap_or_default()));
    }
    for stale in [
        "one radio",
        "backend radio",
        "radio choice",
        "radio and an override field",
        "radio and override field",
        "renders one radio",
        "with one radio",
        "refresh reloads manifests",
        "refresh loads new manifests",
        "refresh discovers new manifests",
        "hot-reload",
        "hot reload",
        "probes on every keystroke",
        "probe on each keystroke",
        "probe launches on every keystroke",
        "automatically per keystroke",
    ] {
        assert!(
            !corpus.contains(&normalize(stale)),
            "docs/Help still contain stale backend selector/discovery claim {stale:?}"
        );
    }
}

#[test]
fn guides_document_interactive_plot_window_parameters_resampling_and_fallback() {
    fn plain(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let plots = plain(include_str!("../../docs/guide/plots-and-numerics.md"));
    for needle in [
        "open interactive plot",
        "egui_plot",
        "plot — <input>",
        "immediate viewport",
        "native os window",
        "embedded egui window fallback",
        "config_dir()/plot_data/<entry_id>.json",
        "schema version 1",
        "data only",
        "32 mib",
        "missing, corrupt",
        "wrong-version",
        "oversized",
        "outcome::plot",
        "copy sage",
        "180 ms",
        "coalesced",
        "generation/token",
        "stale",
        "debounce",
        "pending — updating plot…",
        "plot error: <message>",
        "retry",
        "legacy png fallback",
        "copy summary",
        "copy csv",
        "copy png fallback",
        "series,x,y",
        "a = 2, b = 1",
        "clipboard-only",
        "slider",
        "-5.0..=5.0",
        "step 0.1",
        "inline validation",
        "last valid",
        "reset <name>",
        "reset all parameters",
        "multi-series",
        "plot([sin(x), cos(x)], x=-5..5)",
        "plot([f(x), g(x)], x=-5..5)",
        "shared parameters apply by name",
        "free variable",
        "session variable names",
        "reserved math constants",
        "known functions/commands",
        "bounds",
        "primary-button drag",
        "plain wheel/trackpad scroll pan",
        "ctrl/cmd+wheel",
        "pinch",
        "secondary-button drag",
        "box zoom",
        "double-click",
        "reset view",
        "auto-fit",
        "equal aspect",
        "grid",
        "on/off",
        "focusable",
        "plots = false",
        "raw sage:",
        "custom workers",
        "20,000",
        "16",
        "shared parameters",
        "after restart",
        "not already loaded in memory",
        "rewrites the cache",
        "custom json-lines workers",
        "may optionally emit",
        "changes a parameter value",
        "temporary png",
        "defaults does not reschedule",
        "missing/corrupt cache entries on disk load after restart or when that entry's data is not already loaded in memory",
        "animation",
        "play/pause",
        "parameter sweep playback",
        "save/restore",
        "parameter sets",
        "presets",
        "non-goals",
        "plot evaluation cancelled",
        "plot variable",
        "reset range",
        "symbolic bounds",
        "finite/ordered",
        "card surfaces",
    ] {
        assert!(
            plots.contains(needle),
            "docs/guide/plots-and-numerics.md missing interactive plot needle {needle:?}"
        );
    }
    assert!(
        !plots.contains("missing/corrupt cache entries, while pending"),
        "docs/guide/plots-and-numerics.md must qualify missing/corrupt cache gating by restart/loaded-memory state"
    );

    let getting_started = plain(include_str!("../../docs/guide/getting-started.md"));
    for needle in [
        "open interactive plot",
        "separate per-entry interactive egui_plot plot window",
        "plot — <input>",
        "config_dir()/plot_data/<entry_id>.json",
        "parameter",
        "slider",
        "inline validation",
        "180 ms",
        "coalesce",
        "pending — updating plot…",
        "plot error: <message>",
        "copy summary",
        "copy csv",
        "copy png fallback",
        "series,x,y",
        "legacy png",
        "active color scheme live",
        "plots = false",
        "no kill/replay",
        "resamples never create history entries",
        "guided tour",
        "separate window",
        "after restart",
        "loaded in memory",
        "rewrites the cache",
        "may optionally emit",
        "changes a parameter value",
        "temporary resample png",
        "plot variable",
        "reset range",
        "symbolic bounds",
    ] {
        assert!(
            getting_started.contains(needle),
            "docs/guide/getting-started.md missing interactive plot needle {needle:?}"
        );
    }

    let browser = plain(include_str!("../../docs/guide/browser-settings-export.md"));
    for needle in [
        "open interactive plot",
        "config_dir()/plot_data/<entry_id>.json",
        "schema version 1",
        "32 mib",
        "data only",
        "missing, corrupt, wrong-version, or oversized",
        "open interactive plot windows follow the active scheme live",
        "guided tour",
        "plots step",
        "open interactive plot",
        "among built-in backends, structured plot data is produced only by the sagemath backend",
        "custom json-lines workers with plots = true may optionally emit plot_data",
        "plots unavailable",
        "custom workers without plot_data fall back to the legacy png result card",
        "after restart",
        "loaded in memory",
        "rewrites the cache",
        "missing/corrupt cache entries on disk load after restart or when that entry's data is not already loaded in memory",
        "files are ignored on disk load after restart or when that entry's data is not already loaded in memory, while loaded data stays in memory and a successful resample rewrites the cache",
        "plot variable",
        "reset range",
        "symbolic bounds",
        "finite/ordered",
        "themed window/plot/card surfaces",
    ] {
        assert!(
            browser.contains(needle),
            "docs/guide/browser-settings-export.md missing interactive plot needle {needle:?}"
        );
    }
    assert!(
        !browser.contains("also follow the active scheme live"),
        "docs/guide/browser-settings-export.md must not duplicate the live-scheme window sentence"
    );
    assert!(
        !browser.contains("missing/corrupt cache entries never open an interactive window"),
        "docs/guide/browser-settings-export.md must qualify missing/corrupt cache gating by restart/loaded-memory state"
    );
    assert!(
        !browser.contains("missing, corrupt, wrong-version, or oversized files are ignored."),
        "docs/guide/browser-settings-export.md must qualify cache ignore behavior by restart/loaded-memory state"
    );

    let raw = plain(include_str!("../../docs/guide/raw-sage-and-diagnostics.md"));
    for needle in [
        "raw sage: plot results remain legacy raster-only",
        "no parameter discovery",
        "structured plot data",
        "open interactive plot",
        "plot error: <message>",
        "retry",
        "reset",
        "png",
    ] {
        assert!(
            raw.contains(needle),
            "docs/guide/raw-sage-and-diagnostics.md missing interactive plot needle {needle:?}"
        );
    }

    let backends = plain(include_str!("../../docs/guide/backends.md"));
    for needle in [
        "structured plot data and interactive egui_plot window",
        "plot_params",
        "plot_data",
        "plot([sin(x), cos(x)], x=-5..5)",
        "16 series and 20,000 points per series",
        "isolated plotting scope",
        "config_dir()/plot_data/<entry_id>.json",
        "schema version 1",
        "32 mib",
        "open interactive plot",
        "plots = false",
        "custom plot workers that omit plot_data still work as legacy png-only plots",
        "worker_protocol",
        "structured plot data",
        "parameter overrides",
        "may optionally emit",
        "after restart",
        "loaded in memory",
        "rewrites the cache",
    ] {
        assert!(
            backends.contains(needle),
            "docs/guide/backends.md missing interactive plot needle {needle:?}"
        );
    }

    let stale = [
        "interactive plot windows are not implemented",
        "no interactive plot window",
        "plot parameters are unsupported",
        "plot window is always png-only",
        "parameter edits submit new history entries",
        "resample errors keep stale geometry",
        "structured plot data uses a new outcome variant",
        "hides the stale curve until retry, reset, or a corrected edit succeeds",
        "returns that entry to png-only behavior.",
        "only the built-in sagemath worker emits structured plot data",
    ];
    for (path, text) in [
        ("docs/guide/plots-and-numerics.md", &plots),
        ("docs/guide/getting-started.md", &getting_started),
        ("docs/guide/browser-settings-export.md", &browser),
        ("docs/guide/raw-sage-and-diagnostics.md", &raw),
        ("docs/guide/backends.md", &backends),
    ] {
        for needle in stale {
            assert!(
                !text.contains(needle),
                "{path} still contains stale interactive plot wording {needle:?}"
            );
        }
    }
}

#[test]
fn guide_documents_cli_and_stdio_protocol_contract() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let guide = normalize(include_str!("../../docs/guide/cli-and-stdio-protocol.md"));
    for needle in [
        "localcas eval",
        "localcas backends",
        "localcas check",
        "localcas serve --stdio",
        "--backend",
        "--python",
        "--executable",
        "--timeout-ms",
        "--max-output-bytes",
        "--json",
        "`--python` and `--executable` are mutually exclusive aliases",
        "exit codes",
        "`0` success",
        "`1` evaluation",
        "`2` usage",
        "`3` backend unavailable",
        "defaults to `30000`",
        "minimum `1`",
        "defaults to `1048576`",
        "minimum of `1024`",
        "about `613` bytes",
        "`1048576` bytes",
        "protocol v1",
        "hello",
        "ready",
        "protocol_version",
        "eval",
        "cancel",
        "capabilities",
        "shutdown",
        "eof",
        "extensible",
        "duplicate pending id",
        "one completion",
        "accepted request receives exactly one completion",
        "duplicate pending id is rejected with a `protocol` error using that duplicate id",
        "original pending request still completes normally",
        "preferred discovery candidate",
        "fall back to a declared interpreter",
        "nonexistent or invalid override path can still succeed",
        "built-in target-bearing manifests (`maxima`, `qalculate`, `pari_gp`, `octave`, `julia`) validate an explicit override immediately and fail without falling back to declared candidates",
        "`eval` and `serve` exit `3` when the backend is unavailable",
        "`backends` still exits `0` when rows are unavailable",
        "`3` backend unavailable for `eval` and `serve`",
        "falls back to declared candidates only for the built-in python-probe manifests",
        "an unavailable row (exit `0`) in `backends` and exit `3` in `eval`",
        "argv-only and never shell-interpolated",
        "worker.startup_timeout_secs",
        "`60` seconds for built-in manifests",
        "across both startup readiness and evaluation",
        "u64::max",
        "parse",
        "unsupported",
        "backend",
        "timeout",
        "oversized",
        "cancelled",
        "protocol",
        "strict stdout framing",
        "protocol output only",
        "stderr",
        "no banners, prompts, progress indicators, ansi escapes, or log lines",
        "never initialize the gui",
        "settings.json",
        "history.json",
        "usage.json",
        "plot_data",
        "network",
        "temporary plot directory",
        "cleaned up on exit",
        "built-in `sage` and `sympy`",
        "--stdio` is required",
        "clap argument errors",
        "human-readable stderr",
        "even when `--json` is present",
        "echoes the requested `--backend` value verbatim",
        "one-shot",
        "cli_stdio",
        "cli_serve",
        "cli_version",
        "install_script",
        "cli_sage",
        "cli_sympy",
        "sage-tests",
        "sympy-tests",
        "fake worker",
        "max-output-bytes` below `1024`",
        "timeout-ms` below `1`",
    ] {
        assert!(
            guide.contains(needle),
            "CLI guide missing documentation needle {needle:?}"
        );
    }

    for stale in [
        "minimum `256`",
        "minimum 256",
        "serve accepts custom manifests",
        "serve allows custom backends",
        "clap argument errors print json",
        "clap errors emit json",
        "failure envelope uses the resolved backend id",
        "invalid paths fail cleanly",
        "each request id receives exactly one completion",
        "every request id receives exactly one completion",
        "only failure of all candidates makes the backend unavailable",
        "all discovery candidates (including the override) fail",
        "only when all candidates fail",
        "`3` backend unavailable (discovery probe, spawn, or startup ready failure).",
    ] {
        assert!(
            !guide.contains(stale),
            "CLI guide contains stale or overclaimed wording {stale:?}"
        );
    }
}

#[test]
fn guide_documents_wcag_aa_contrast_and_selected_browser_rows() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let browser = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    for needle in [
        "wcag aa",
        "at least 4.5:1",
        "weak/hint text",
        "error messages",
        "warnings",
        "accent hyperlink/quick-fix button labels",
        "actual backing",
        "background",
        "surface",
        "input_bg",
        "resting/hovered/active button fills",
        "scheme ids, names, and plot palettes",
        "selected rows in the formulas, constants, and guide browser tabs",
        "selection text color",
        "selection fill",
        "unselected row colors",
        "click/truncation/tooltip behavior",
        "selection-over-hover precedence",
        "focused custom desk history rows and custom browser rows",
        "scheme-aware focus stroke",
        "selected-row text contrast",
        "native widgets use native egui focus visuals",
    ] {
        assert!(
            browser.contains(needle),
            "docs/guide/browser-settings-export.md missing WCAG AA contrast/selected-row needle {needle:?}"
        );
    }
}

#[test]
fn guide_documents_editor_tab_focus_ctrl_space_and_custom_row_focus() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    for (path, doc, needles) in [
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
            &[
                "ctrl+space",
                "shift+tab",
                "move keyboard focus",
                "tab or a mouse click accepts",
                "popup is open",
                "focused editor or an active popup",
                "scheme-aware focus stroke",
            ][..],
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
            &[
                "ctrl+space opens the completion/unit assist",
                "with no popup open, tab/shift+tab move keyboard focus",
                "shift+tab selects the previous row",
                "focused editor or an active popup",
                "scheme-aware focus stroke",
            ][..],
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
            &[
                "ctrl+space",
                "shift+tab",
                "move keyboard focus",
                "popup is open",
                "focused editor or an active popup",
            ][..],
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
            &[
                "ctrl+space opens the ranked assist",
                "tab/shift+tab move keyboard focus",
                "while a popup is open",
                "focused editor or an active popup",
            ][..],
        ),
        (
            "docs/guide/syntax-and-operators.md",
            include_str!("../../docs/guide/syntax-and-operators.md"),
            &[
                "ctrl+space",
                "shift+tab",
                "move keyboard focus",
                "while a popup is open",
                "focused editor or an active popup",
            ][..],
        ),
    ] {
        let text = normalize(doc);
        for needle in needles {
            assert!(
                text.contains(needle),
                "{path} missing editor Tab focus/Ctrl+Space/custom-row focus needle {needle:?}"
            );
        }
    }

    for (path, doc) in [
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/constants-and-units.md",
            include_str!("../../docs/guide/constants-and-units.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
        (
            "docs/guide/syntax-and-operators.md",
            include_str!("../../docs/guide/syntax-and-operators.md"),
        ),
    ] {
        let text = normalize(doc);
        for stale in [
            "explicit tab at a unit",
            "tab opens the completion",
            "tab opens the unit",
            "tab opens the popup",
            "tab opens or accepts",
        ] {
            assert!(
                !text.contains(stale),
                "{path} still contains stale Tab wording {stale:?}"
            );
        }
    }
}

#[test]
fn guide_documents_accessible_rows_status_truncation_and_header_notices() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .replace('-', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let guide_needles = [
        "accesskit",
        "selected state",
        "visual child labels under a hidden accessibility subtree",
        "scheme aware focus stroke",
        "space/enter",
        "text click",
        "non color only",
        "… pending",
        "● result",
        "▲ plot",
        "× error",
        "○ cancelled",
        "role::status",
        "error: <message>",
        "status: <detail>",
        "desk result header",
        "desk result header and desk history rows",
        "status/detail only",
        "raw sage preview",
        "rail history input",
        "inline help strip",
        "at most 24 px",
        "fixed height examples",
        "load →",
        "copy typst failed: <message>",
        "manifest errors (n)",
        "⚠ warning:",
        "dismiss replay warning",
        "error status pills",
        "open settings by click, enter, or space",
        "non error",
        "accessibility description",
        "rail compact",
        "help compact",
    ];
    for (path, doc) in [
        (
            "docs/guide/getting-started.md",
            include_str!("../../docs/guide/getting-started.md"),
        ),
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "docs/guide/raw-sage-and-diagnostics.md",
            include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
        ),
    ] {
        let text = normalize(doc);
        for needle in guide_needles {
            assert!(
                text.contains(needle),
                "{path} missing accessible rows/status/truncation/notices needle {needle:?}"
            );
        }
        for stale in ["hidden visual child labels", "result/value", "value/result"] {
            assert!(
                !text.contains(stale),
                "{path} contains stale accessible wording {stale:?}"
            );
        }
    }

    let constants = normalize(include_str!("../../docs/guide/constants-and-units.md"));
    for needle in [
        "inline help strip",
        "hover tooltip and accessibility description",
        "inert",
        "single row",
        "at most 24 px",
        "accesskit roles",
        "explicit selected state",
        "visual child labels under a hidden accessibility subtree",
        "desk result header and desk history rows",
        "text click non selection",
        "non color only",
        "… pending",
        "● result",
        "▲ plot",
        "× error",
        "○ cancelled",
        "scheme aware focus stroke",
    ] {
        assert!(
            constants.contains(needle),
            "docs/guide/constants-and-units.md missing accessible/truncation needle {needle:?}"
        );
    }

    let mut guide_text = String::new();
    for doc in documents() {
        guide_text.push_str(&doc.plain_text());
        guide_text.push('\n');
    }
    let guide_text = normalize(&guide_text);
    for needle in [
        "actionable accesskit roles",
        "visual child labels under a hidden accessibility subtree",
        "desk result header and desk history rows",
        "status/detail only",
        "scheme aware focus stroke",
        "non color only",
        "⚠ warning:",
        "dismiss replay warning",
        "copy typst failed: <message>",
        "at most 24 px",
    ] {
        assert!(
            guide_text.contains(needle),
            "embedded Guide content missing accessible rows/status/notices needle {needle:?}"
        );
    }

    let adr = normalize(include_str!("../../docs/adr/0001-multiple-cas-backends.md"));
    for needle in [
        "accessible_row_info",
        "accessible_row_child",
        "role::listitem",
        "role::button",
        "role::status",
        "visual child labels under a hidden accessibility subtree",
        "desk result header and desk history rows",
        "status/detail only",
        "non color only",
        "… pending",
        "● result",
        "▲ plot",
        "× error",
        "○ cancelled",
        "⚠ warning:",
        "dismiss replay warning",
        "open settings by click, enter, or space",
    ] {
        assert!(
            adr.contains(needle),
            "ADR missing accessible rows/status/notices needle {needle:?}"
        );
    }

    let raw = normalize(include_str!("../../docs/guide/raw-sage-and-diagnostics.md"));
    for needle in [
        "raw sage previews",
        "hover tooltip and accessibility description",
        "⚠ warning:",
        "dismiss replay warning",
        "error status pills",
        "open settings by click, enter, or space",
    ] {
        assert!(
            raw.contains(needle),
            "raw-sage guide missing disclosure/notice needle {needle:?}"
        );
    }

    let quick = normalize(crate::help::quick_start().note.expect("quick_start note"));
    for needle in [
        "accesskit roles",
        "visual child labels under a hidden accessibility subtree",
        "desk result header and desk history rows",
        "desk and rail expose accessible role::status",
        "selected state",
        "non color only",
        "error: <message>",
        "status: <detail>",
        "⚠ warning:",
        "dismiss replay warning",
        "open settings by click/enter/space",
        "rail compact reservations",
        "help compact layout",
    ] {
        assert!(
            quick.contains(needle),
            "quick_start note missing accessible rows/status/notices needle {needle:?}"
        );
    }
}

#[test]
fn settings_modal_focus_trap_and_editor_return_contract_is_documented() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    for (path, doc) in [
        (
            "docs/guide/browser-settings-export.md",
            include_str!("../../docs/guide/browser-settings-export.md"),
        ),
        (
            "canonical docs",
            crate::help::test_support::canonical_docs().leak() as &str,
        ),
    ] {
        let text = normalize(doc);
        for needle in [
            "cas backend dropdown",
            "traps tab/shift+tab within the dialog",
            "returns focus to the editor",
            "accessible name settings",
            "visible cas backend label",
        ] {
            assert!(
                text.contains(needle),
                "{path} missing settings modal focus needle {needle:?}"
            );
        }
    }

    let agents = normalize(include_str!("../../AGENTS.md"));
    for needle in [
        "settings modal focus and tab trap (issue #86)",
        "settings_modal_layer",
        "tab/shift+tab cycling only within dialog controls",
        "returns focus to the editor",
        "settings_keyboard_open_focuses_dialog_control_and_traps_tab_cycle",
        "settings_escape_closes_and_returns_focus_to_editor",
    ] {
        assert!(
            agents.contains(needle),
            "AGENTS.md missing settings modal focus needle {needle:?}"
        );
    }

    let quick = normalize(crate::help::quick_start().note.expect("quick_start note"));
    for needle in [
        "cas backend dropdown",
        "traps tab/shift+tab within the dialog controls",
        "returns focus to the editor",
        "accessible name settings",
    ] {
        assert!(
            quick.contains(needle),
            "quick_start note missing settings modal focus needle {needle:?}"
        );
    }
}

#[test]
fn tour_keyboard_controls_and_focus_restoration_contract_is_documented() {
    fn normalize(text: &str) -> String {
        text.replace('`', "")
            .replace("**", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let tour_copy = normalize(
        &crate::app::tour::steps_for_layout(crate::app::LayoutMode::Rail)
            .iter()
            .chain(crate::app::tour::steps_for_layout(
                crate::app::LayoutMode::Desk,
            ))
            .map(|step| step.body)
            .collect::<Vec<_>>()
            .join(" "),
    );
    let quick = normalize(crate::help::quick_start().note.expect("quick_start note"));
    let cases = [
        (
            "canonical docs",
            normalize(&crate::help::test_support::canonical_docs()),
            "visible focus ring",
            "status role",
        ),
        (
            "docs/guide/getting-started.md",
            normalize(include_str!("../../docs/guide/getting-started.md")),
            "visible-focus",
            "status-role",
        ),
        (
            "docs/guide/browser-settings-export.md",
            normalize(include_str!("../../docs/guide/browser-settings-export.md")),
            "visible focus ring",
            "status-role",
        ),
        (
            "quick_start note",
            quick.clone(),
            "visible-focus",
            "status-role",
        ),
    ];
    for (source, text, visible_focus, status_role) in cases {
        for needle in [
            "alt+left",
            "alt+right",
            "alt+t",
            "esc",
            "step <n> of 8",
            "accessible region",
            "typing",
            "enter",
            "restores editor focus",
            visible_focus,
            status_role,
        ] {
            assert!(
                text.contains(needle),
                "{source} missing tour keyboard/focus needle {needle:?}"
            );
        }
    }
    for needle in [
        "alt+left",
        "alt+right",
        "alt+t",
        "esc skips",
        "tab reaches the callout buttons",
        "never traps focus",
        "returns focus to the editor",
    ] {
        assert!(
            tour_copy.contains(needle),
            "Tour welcome copy missing issue #87 needle {needle:?}"
        );
    }
    let agents = normalize(include_str!("../../AGENTS.md"));
    for needle in [
        "guided tour keyboard controls and focus restoration (issue #87)",
        "consume_shortcuts",
        "apply_tour_overlay_result",
        "restore_editor_focus_after_tour",
        "role::region",
        "role::status",
        "alt+left",
        "alt+right",
        "alt+t",
        "restores editor focus",
    ] {
        assert!(
            agents.contains(needle),
            "AGENTS.md missing tour keyboard/focus needle {needle:?}"
        );
    }
}

#[test]
fn docs_help_readme_and_agents_document_function_inspect_view() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }
    let sources = [
        (
            "docs/guide/calculus-and-steps.md",
            normalize(include_str!("../../docs/guide/calculus-and-steps.md")),
        ),
        (
            "docs/guide/plots-and-numerics.md",
            normalize(include_str!("../../docs/guide/plots-and-numerics.md")),
        ),
        (
            "docs/guide/getting-started.md",
            normalize(include_str!("../../docs/guide/getting-started.md")),
        ),
        (
            "docs/guide/browser-settings-export.md",
            normalize(include_str!("../../docs/guide/browser-settings-export.md")),
        ),
        (
            "docs/guide/development.md",
            normalize(include_str!("../../docs/guide/development.md")),
        ),
        ("README.md", normalize(include_str!("../../README.md"))),
        ("AGENTS.md", normalize(include_str!("../../AGENTS.md"))),
        (
            "help inspect entry",
            normalize(&format!(
                "{} {} {}",
                crate::help::entry("inspect")
                    .expect("inspect help entry")
                    .summary,
                crate::help::entry("inspect")
                    .expect("inspect help entry")
                    .note
                    .unwrap_or_default(),
                crate::help::entry("inspect")
                    .expect("inspect help entry")
                    .examples
                    .iter()
                    .map(|example| example.input)
                    .collect::<Vec<_>>()
                    .join(" ")
            )),
        ),
    ];
    for (name, text) in &sources {
        for needle in [
            "inspect",
            "sagemath",
            "sympy",
            "unsupported",
            "inspect(expr)",
        ] {
            assert!(
                text.contains(needle),
                "{name} missing Inspect documentation needle {needle:?}"
            );
        }
    }
    for (name, text) in [
        (
            "docs/guide/calculus-and-steps.md",
            normalize(include_str!("../../docs/guide/calculus-and-steps.md")),
        ),
        (
            "docs/guide/plots-and-numerics.md",
            normalize(include_str!("../../docs/guide/plots-and-numerics.md")),
        ),
        (
            "docs/guide/getting-started.md",
            normalize(include_str!("../../docs/guide/getting-started.md")),
        ),
        (
            "help inspect entry",
            normalize(&format!(
                "{} {}",
                crate::help::entry("inspect").unwrap().summary,
                crate::help::entry("inspect")
                    .unwrap()
                    .note
                    .unwrap_or_default()
            )),
        ),
    ] {
        for needle in [
            "simplified",
            "plot",
            "derivative",
            "series",
            "root",
            "stationary",
            "copy",
            "insert",
            "color",
            "esc",
            "history",
            "stale",
        ] {
            assert!(
                text.contains(needle),
                "{name} missing Inspect feature needle {needle:?}"
            );
        }
    }
    assert!(
        crate::help::entry("inspect")
            .expect("inspect help entry")
            .examples
            .iter()
            .all(|example| crate::mathlang::compile(example.input).is_ok()),
        "inspect help examples must compile"
    );
    assert!(
        crate::inspect::parse_inspect_command("inspect(x^3 - 3*x)")
            .expect("inspect command")
            .is_some(),
        "inspect command must parse"
    );
    // Truthful scoped-review contract: per-result provenance, explicit
    // not-computed gaps, real-root stationary filtering, approximate brackets,
    // shared plot controls, caching, and no "every card has Copy/Insert" claim.
    for (name, text) in &sources {
        for needle in ["provenance", "not computed", "approximate bracket", "cache"] {
            assert!(
                text.contains(needle),
                "{name} missing Inspect truth needle {needle:?}"
            );
        }
    }
    for (name, text) in [
        ("AGENTS.md", normalize(include_str!("../../AGENTS.md"))),
        (
            "help inspect entry",
            normalize(&format!(
                "{} {}",
                crate::help::entry("inspect").unwrap().summary,
                crate::help::entry("inspect")
                    .unwrap()
                    .note
                    .unwrap_or_default()
            )),
        ),
        (
            "docs/guide/plots-and-numerics.md",
            normalize(include_str!("../../docs/guide/plots-and-numerics.md")),
        ),
    ] {
        for needle in ["shared", "reset view", "auto-fit", "equal aspect", "grid"] {
            assert!(
                text.contains(needle),
                "{name} missing shared plot control needle {needle:?}"
            );
        }
    }
    let help_note = normalize(
        crate::help::entry("inspect")
            .expect("inspect help entry")
            .note
            .unwrap_or_default(),
    );
    assert!(
        !help_note.contains("each section has **copy** and **insert**"),
        "help inspect note must not overclaim Copy/Insert on every section"
    );
    let agents = normalize(include_str!("../../AGENTS.md"));
    assert!(!agents.contains("every card has explicit copy/insert"));
    assert!(agents.contains("real roots"));
    assert!(agents.contains("nonconvergent") || agents.contains("non-convergent"));
}

#[test]
fn docs_help_and_agents_document_typeset_inspect_styled_plot_ui_and_steps_sizing() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }
    let calculus = normalize(include_str!("../../docs/guide/calculus-and-steps.md"));
    let plots = normalize(include_str!("../../docs/guide/plots-and-numerics.md"));
    let getting_started = normalize(include_str!("../../docs/guide/getting-started.md"));
    let browser_settings = normalize(include_str!("../../docs/guide/browser-settings-export.md"));
    let backends = normalize(include_str!("../../docs/guide/backends.md"));
    let installation = normalize(include_str!("../../docs/guide/installation.md"));
    let agents = normalize(include_str!("../../AGENTS.md"));
    let inspect_help = normalize(&format!(
        "{} {}",
        crate::help::entry("inspect").expect("inspect help").summary,
        crate::help::entry("inspect")
            .expect("inspect help")
            .note
            .unwrap_or_default()
    ));
    let plot_help = normalize(&format!(
        "{} {}",
        crate::help::entry("plot").expect("plot help").summary,
        crate::help::entry("plot")
            .expect("plot help")
            .note
            .unwrap_or_default()
    ));
    let int_help = normalize(&format!(
        "{} {}",
        crate::help::entry("int").expect("int help").summary,
        crate::help::entry("int")
            .expect("int help")
            .note
            .unwrap_or_default()
    ));

    for (name, text) in [
        ("docs/guide/calculus-and-steps.md", &calculus),
        ("docs/guide/plots-and-numerics.md", &plots),
        ("AGENTS.md", &agents),
        ("help inspect entry", &inspect_help),
    ] {
        for needle in ["typeset", "copy", "insert", "grouped", "styled"] {
            assert!(
                text.contains(needle),
                "{name} missing typeset/styled Inspect needle {needle:?}"
            );
        }
    }
    for (name, text) in [
        ("docs/guide/calculus-and-steps.md", &calculus),
        ("docs/guide/plots-and-numerics.md", &plots),
        ("AGENTS.md", &agents),
        ("help inspect entry", &inspect_help),
        ("help plot entry", &plot_help),
    ] {
        assert!(
            text.contains("framed header") || text.contains("framed window header"),
            "{name} missing framed header documentation"
        );
    }
    for (name, text) in [
        ("docs/guide/calculus-and-steps.md", &calculus),
        ("AGENTS.md", &agents),
        ("help int entry", &int_help),
    ] {
        for needle in ["normal result text size", "plot-height cap", "rail"] {
            assert!(
                text.contains(needle),
                "{name} missing steps output sizing needle {needle:?}"
            );
        }
    }

    for (name, text) in [
        ("docs/guide/getting-started.md", &getting_started),
        ("docs/guide/browser-settings-export.md", &browser_settings),
        ("docs/guide/backends.md", &backends),
    ] {
        for needle in [
            "typeset",
            "monospace",
            "copy",
            "insert",
            "framed header",
            "grouped",
            "styled",
        ] {
            assert!(
                text.contains(needle),
                "{name} missing typeset/styled Inspect or plot UI needle {needle:?}"
            );
        }
    }
    for (name, text) in [
        ("docs/guide/getting-started.md", &getting_started),
        ("docs/guide/browser-settings-export.md", &browser_settings),
    ] {
        for needle in ["normal result text size", "plot-height cap", "rail"] {
            assert!(
                text.contains(needle),
                "{name} missing desk steps/value sizing needle {needle:?}"
            );
        }
    }
    for needle in [
        "latest stable release tarball",
        "releases/latest/download",
        "unique cache filename per makepkg invocation",
        "reusing a stale tarball",
        "localcas-latest-*.tar.gz",
        "localcas_version",
        "localcas_release_base_url",
        "leading `v`",
        "invalid value fails immediately",
        "file://",
        "version-qualified source cache filename",
        "reuses its cached archive",
        "sha256sums=('skip')",
        "will not verify the tarball's integrity",
        "published `sha256sums`",
        "checksum",
    ] {
        assert!(
            installation.contains(needle),
            "docs/guide/installation.md missing PKGBUILD latest-release/cache/override/checksum needle {needle:?}"
        );
    }
}

#[test]
fn docs_readme_installation_guide_and_installer_document_setup_and_sagemath() {
    fn normalize(text: &str) -> String {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }

    let readme_raw = include_str!("../../README.md");
    let readme = normalize(readme_raw);
    let installation = normalize(include_str!("../../docs/guide/installation.md"));
    let installer_raw = include_str!("../../scripts/install.sh");
    let installer = normalize(installer_raw);
    let test_installer = normalize(include_str!("../../scripts/test-install.sh"));

    assert!(
        readme.contains("## setup"),
        "README must have a ## Setup section"
    );
    for needle in [
        "linux x86_64",
        "sage 10.10",
        "sudo pacman -s sagemath",
        "sudo apt install sagemath",
        "sudo dnf install sagemath",
        "doc.sagemath.org",
        "conda install -c conda-forge sage",
        "sage --version",
        "python3 -c 'import sage.all, sage.repl.preparse'",
        "sage python interpreter",
        "settings",
        "nightly",
        "scripts/install.sh",
        "--install-sagemath",
        "localcas_install_sagemath=1",
        "pkgbuild",
        "latest stable release",
        "sagemath` dependency",
        "makepkg -si",
        "cargo install --path . --locked",
        "cargo build --release --locked",
        "rust/cargo",
        "sympy",
        "pip",
        "maxima",
        "qalc",
        "gp",
        "octave-cli",
        "julia",
        "localcas --version",
        "localcas backends",
        "docs/guide/installation.md",
    ] {
        assert!(
            readme.contains(&normalize(needle)),
            "README Setup missing setup documentation needle {needle:?}"
        );
    }

    for needle in [
        "--install-sagemath",
        "localcas_install_sagemath=1",
        "sage --version",
        "python3 -c 'import sage.all, sage.repl.preparse'",
        "pacman -s sagemath",
        "apt install sagemath",
        "dnf install sagemath",
        "pacman -s --needed --noconfirm sagemath",
        "apt-get update",
        "apt-get install -y sagemath",
        "dnf install -y sagemath",
        "zypper --non-interactive install sagemath",
        "sudo",
        "doas",
        "already available",
        "non-fatal",
        "no localcas files are written",
        "no supported package manager",
        "sagemath detected",
        "help",
    ] {
        assert!(
            installation.contains(&normalize(needle)),
            "docs/guide/installation.md missing installer SageMath needle {needle:?}"
        );
    }

    for needle in [
        "#!/bin/sh",
        "--install-sagemath",
        "localcas_install_sagemath",
        "usage()",
        "-h|--help",
        "unknown option",
        "detect_sagemath",
        "sage --version",
        "import sage.all, sage.repl.preparse",
        "python3 python",
        "pacman -s --needed --noconfirm sagemath",
        "apt-get update",
        "apt-get install -y sagemath",
        "dnf install -y sagemath",
        "zypper --non-interactive install sagemath",
        "sudo \"$@\"",
        "doas \"$@\"",
        "id -u",
        "already available",
        "sagemath detected",
        "sagemath was not detected",
        "note:",
        "docs/guide/installation.md",
    ] {
        assert!(
            installer.contains(&normalize(needle)),
            "scripts/install.sh missing SageMath support needle {needle:?}"
        );
    }
    assert!(
        !installer_raw.contains("/usr/bin/python"),
        "scripts/install.sh must not use absolute /usr/bin/python for SageMath detection"
    );

    for needle in [
        "sage-missing",
        "--install-sagemath",
        "localcas_install_sagemath=1",
        "sage-detected",
        "pacman -s --needed --noconfirm sagemath",
        "sage-no-pm",
        "unknown-option",
    ] {
        assert!(
            test_installer.contains(&normalize(needle)),
            "scripts/test-install.sh missing SageMath test needle {needle:?}"
        );
    }
}
