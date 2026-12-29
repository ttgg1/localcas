use std::collections::HashSet;
use std::sync::LazyLock;

/// Canonical Markdown guide sources embedded into the binary at compile time.
///
/// Each source is one topic, ordered for display in the in-app Guide browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideSource {
    pub id: &'static str,
    pub topic: &'static str,
    pub path: &'static str,
    pub markdown: &'static str,
}

pub const GUIDE_SOURCES: &[GuideSource] = &[
    GuideSource {
        id: "getting-started",
        topic: "Getting started",
        path: "docs/guide/getting-started.md",
        markdown: include_str!("../../docs/guide/getting-started.md"),
    },
    GuideSource {
        id: "installation",
        topic: "Installation and prerequisites",
        path: "docs/guide/installation.md",
        markdown: include_str!("../../docs/guide/installation.md"),
    },
    GuideSource {
        id: "backends",
        topic: "CAS backends",
        path: "docs/guide/backends.md",
        markdown: include_str!("../../docs/guide/backends.md"),
    },
    GuideSource {
        id: "notation-reference",
        topic: "Notation reference",
        path: "docs/guide/notation-reference.md",
        markdown: include_str!("../../docs/guide/notation-reference.md"),
    },
    GuideSource {
        id: "syntax-and-operators",
        topic: "Syntax and operators",
        path: "docs/guide/syntax-and-operators.md",
        markdown: include_str!("../../docs/guide/syntax-and-operators.md"),
    },
    GuideSource {
        id: "constants-and-units",
        topic: "Constants and units",
        path: "docs/guide/constants-and-units.md",
        markdown: include_str!("../../docs/guide/constants-and-units.md"),
    },
    GuideSource {
        id: "calculus-and-steps",
        topic: "Calculus and steps",
        path: "docs/guide/calculus-and-steps.md",
        markdown: include_str!("../../docs/guide/calculus-and-steps.md"),
    },
    GuideSource {
        id: "algebra-solve-systems",
        topic: "Algebra, solve, and systems",
        path: "docs/guide/algebra-solve-systems.md",
        markdown: include_str!("../../docs/guide/algebra-solve-systems.md"),
    },
    GuideSource {
        id: "vectors-matrices",
        topic: "Vectors and matrices",
        path: "docs/guide/vectors-matrices.md",
        markdown: include_str!("../../docs/guide/vectors-matrices.md"),
    },
    GuideSource {
        id: "complex-numbers",
        topic: "Complex numbers",
        path: "docs/guide/complex-numbers.md",
        markdown: include_str!("../../docs/guide/complex-numbers.md"),
    },
    GuideSource {
        id: "combinatorics-and-distributions",
        topic: "Combinatorics and distributions",
        path: "docs/guide/combinatorics-and-distributions.md",
        markdown: include_str!("../../docs/guide/combinatorics-and-distributions.md"),
    },
    GuideSource {
        id: "statmechanics-and-formulas",
        topic: "Statistical mechanics and formulas",
        path: "docs/guide/statmechanics-and-formulas.md",
        markdown: include_str!("../../docs/guide/statmechanics-and-formulas.md"),
    },
    GuideSource {
        id: "plots-and-numerics",
        topic: "Plots and numerics",
        path: "docs/guide/plots-and-numerics.md",
        markdown: include_str!("../../docs/guide/plots-and-numerics.md"),
    },
    GuideSource {
        id: "ode-pde-transforms",
        topic: "ODE, PDE, and transforms",
        path: "docs/guide/ode-pde-transforms.md",
        markdown: include_str!("../../docs/guide/ode-pde-transforms.md"),
    },
    GuideSource {
        id: "raw-sage-and-diagnostics",
        topic: "Raw Sage and diagnostics",
        path: "docs/guide/raw-sage-and-diagnostics.md",
        markdown: include_str!("../../docs/guide/raw-sage-and-diagnostics.md"),
    },
    GuideSource {
        id: "browser-settings-export",
        topic: "Browser, settings, and export",
        path: "docs/guide/browser-settings-export.md",
        markdown: include_str!("../../docs/guide/browser-settings-export.md"),
    },
    GuideSource {
        id: "cli-and-stdio-protocol",
        topic: "CLI and stdio protocol",
        path: "docs/guide/cli-and-stdio-protocol.md",
        markdown: include_str!("../../docs/guide/cli-and-stdio-protocol.md"),
    },
    GuideSource {
        id: "development",
        topic: "Testing and development",
        path: "docs/guide/development.md",
        markdown: include_str!("../../docs/guide/development.md"),
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideInline {
    Text(String),
    Code(String),
    Bold(String),
}

impl GuideInline {
    pub fn plain_text(&self) -> &str {
        match self {
            GuideInline::Text(text) | GuideInline::Code(text) | GuideInline::Bold(text) => text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideExample {
    pub id: String,
    pub document_id: &'static str,
    pub section_id: String,
    pub input: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideBlock {
    Paragraph(Vec<GuideInline>),
    Bullets(Vec<Vec<GuideInline>>),
    Code {
        language: Option<String>,
        text: String,
    },
    Example(GuideExample),
}

impl GuideBlock {
    pub fn plain_text(&self) -> String {
        match self {
            GuideBlock::Paragraph(spans) => inline_plain_text(spans),
            GuideBlock::Bullets(items) => items
                .iter()
                .map(|spans| inline_plain_text(spans))
                .collect::<Vec<_>>()
                .join(" "),
            GuideBlock::Code { text, .. } => text.clone(),
            GuideBlock::Example(example) => example.input.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideSection {
    pub id: String,
    pub level: u8,
    pub title: String,
    pub blocks: Vec<GuideBlock>,
}

impl GuideSection {
    pub fn plain_text(&self) -> String {
        self.blocks
            .iter()
            .map(GuideBlock::plain_text)
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn examples(&self) -> impl Iterator<Item = &GuideExample> {
        self.blocks.iter().filter_map(|block| match block {
            GuideBlock::Example(example) => Some(example),
            _ => None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideDocument {
    pub id: &'static str,
    pub topic: &'static str,
    pub title: String,
    pub summary: String,
    pub source_path: &'static str,
    pub sections: Vec<GuideSection>,
    pub examples: Vec<GuideExample>,
}

impl GuideDocument {
    pub fn section(&self, id: &str) -> Option<&GuideSection> {
        self.sections.iter().find(|section| section.id == id)
    }

    pub fn example(&self, id: &str) -> Option<&GuideExample> {
        self.examples.iter().find(|example| example.id == id)
    }

    pub fn plain_text(&self) -> String {
        let mut text = format!("{} {}", self.topic, self.title);
        for section in &self.sections {
            text.push(' ');
            text.push_str(&section.title);
            text.push(' ');
            text.push_str(&section.plain_text());
        }
        text
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideSearchHit {
    pub document_id: &'static str,
    pub document_title: String,
    pub topic: &'static str,
    pub section_id: String,
    pub section_title: String,
    pub heading_level: u8,
}

fn inline_plain_text(spans: &[GuideInline]) -> String {
    spans
        .iter()
        .map(GuideInline::plain_text)
        .collect::<Vec<_>>()
        .join("")
}

struct OpenSection {
    id: String,
    level: u8,
    title: String,
    blocks: Vec<GuideBlock>,
    example_count: usize,
}

struct MarkdownParser {
    document_id: &'static str,
    title: Option<String>,
    used_slugs: HashSet<String>,
    sections: Vec<GuideSection>,
    current: Option<OpenSection>,
    paragraph: Vec<String>,
    bullets: Vec<Vec<GuideInline>>,
}

impl MarkdownParser {
    fn new(document_id: &'static str) -> Self {
        Self {
            document_id,
            title: None,
            used_slugs: HashSet::new(),
            sections: Vec::new(),
            current: None,
            paragraph: Vec::new(),
            bullets: Vec::new(),
        }
    }

    fn ensure_section(&mut self) {
        if self.current.is_none() {
            let id = unique_slug("overview", &mut self.used_slugs);
            self.current = Some(OpenSection {
                id,
                level: 1,
                title: "Overview".to_string(),
                blocks: Vec::new(),
                example_count: 0,
            });
        }
    }

    fn finish_section(&mut self) {
        if let Some(section) = self.current.take() {
            self.sections.push(GuideSection {
                id: section.id,
                level: section.level,
                title: section.title,
                blocks: section.blocks,
            });
        }
    }

    fn push_block(&mut self, block: GuideBlock) {
        self.ensure_section();
        if let Some(section) = self.current.as_mut() {
            section.blocks.push(block);
        }
    }

    fn push_example(&mut self, input: String) {
        self.ensure_section();
        let example = {
            let Some(section) = self.current.as_mut() else {
                return;
            };
            section.example_count += 1;
            GuideExample {
                id: format!(
                    "{}/{}/{}",
                    self.document_id, section.id, section.example_count
                ),
                document_id: self.document_id,
                section_id: section.id.clone(),
                input,
            }
        };
        if let Some(section) = self.current.as_mut() {
            section.blocks.push(GuideBlock::Example(example));
        }
    }

    fn flush_paragraph(&mut self) {
        if self.paragraph.is_empty() {
            return;
        }
        let text = std::mem::take(&mut self.paragraph).join(" ");
        let text = text.trim();
        if !text.is_empty() {
            let spans = parse_inlines(text);
            if !spans.is_empty() {
                self.push_block(GuideBlock::Paragraph(spans));
            }
        }
    }

    fn flush_bullets(&mut self) {
        if self.bullets.is_empty() {
            return;
        }
        let items = std::mem::take(&mut self.bullets);
        self.push_block(GuideBlock::Bullets(items));
    }

    fn flush_pending(&mut self) {
        self.flush_paragraph();
        self.flush_bullets();
    }

    fn finish_code(&mut self, language: Option<String>, lines: Vec<String>) {
        if language.as_deref() == Some("localcas") {
            let input = lines.join("\n").trim().to_string();
            if !input.is_empty() {
                self.push_example(input);
            }
        } else {
            self.push_block(GuideBlock::Code {
                language,
                text: lines.join("\n"),
            });
        }
    }

    fn start_heading(&mut self, level: u8, title: String) {
        if level == 1 && self.title.is_none() {
            self.title = Some(title);
            return;
        }
        self.finish_section();
        let slug = unique_slug(&slugify(&title), &mut self.used_slugs);
        self.current = Some(OpenSection {
            id: slug,
            level,
            title,
            blocks: Vec::new(),
            example_count: 0,
        });
    }

    fn finish(mut self, topic: &'static str, source_path: &'static str) -> GuideDocument {
        self.flush_pending();
        self.finish_section();
        let title = self.title.unwrap_or_else(|| topic.to_string());
        let summary = self
            .sections
            .iter()
            .flat_map(|section| section.blocks.iter())
            .find_map(|block| match block {
                GuideBlock::Paragraph(spans) => {
                    let text = inline_plain_text(spans);
                    let trimmed = text.trim().to_string();
                    (!trimmed.is_empty()).then_some(trimmed)
                }
                _ => None,
            })
            .unwrap_or_default();
        let mut examples = Vec::new();
        for section in &self.sections {
            examples.extend(section.examples().cloned());
        }
        GuideDocument {
            id: self.document_id,
            topic,
            title,
            summary,
            source_path,
            sections: self.sections,
            examples,
        }
    }
}

/// Parse the small Markdown subset used by the offline Guide.
///
/// The parser is deterministic, tolerant of malformed input, and produces
/// stable section slugs and example ids. Fenced blocks tagged `localcas`
/// become clickable [`GuideExample`] blocks; other fences become [`GuideBlock::Code`].
pub fn parse_markdown(
    id: &'static str,
    topic: &'static str,
    source_path: &'static str,
    markdown: &str,
) -> GuideDocument {
    let mut parser = MarkdownParser::new(id);
    let mut fence: Option<(Option<String>, Vec<String>)> = None;

    for raw_line in markdown.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some((_, lines)) = fence.as_mut() {
            if line.trim_start().starts_with("```") {
                let (language, lines) = fence.take().expect("fence present");
                parser.finish_code(language, lines);
            } else {
                lines.push(line.to_string());
            }
            continue;
        }

        let trimmed_start = line.trim_start();
        if trimmed_start.starts_with("```") {
            parser.flush_pending();
            let info = trimmed_start.trim_start_matches('`').trim();
            let language = info
                .split_whitespace()
                .next()
                .filter(|token| !token.is_empty())
                .map(str::to_lowercase);
            fence = Some((language, Vec::new()));
            continue;
        }

        if line.trim().is_empty() {
            parser.flush_pending();
            continue;
        }

        if let Some((level, heading)) = parse_heading(line) {
            parser.flush_pending();
            parser.start_heading(level, heading);
            continue;
        }

        if let Some(item) = parse_bullet(line) {
            parser.flush_paragraph();
            let spans = parse_inlines(item);
            if !spans.is_empty() {
                parser.bullets.push(spans);
            }
            continue;
        }

        parser.flush_bullets();
        parser.paragraph.push(line.trim().to_string());
    }

    if let Some((language, lines)) = fence.take() {
        parser.finish_code(language, lines);
    }
    parser.finish(topic, source_path)
}

fn parse_heading(line: &str) -> Option<(u8, String)> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|&ch| ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.starts_with(' ') && !rest.starts_with('\t') {
        return None;
    }
    let title = rest.trim().trim_end_matches('#').trim();
    if title.is_empty() {
        return None;
    }
    Some((hashes as u8, title.to_string()))
}

fn parse_bullet(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let item = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))?;
    let item = item.trim();
    Some(item)
}

fn parse_inlines(text: &str) -> Vec<GuideInline> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        let Some(ch) = rest.chars().next() else {
            break;
        };
        if ch == '`' {
            if let Some(rel) = rest[1..].find('`') {
                let end = index + 1 + rel;
                let code = &text[index + 1..end];
                if !code.is_empty() {
                    flush_plain(&mut out, &mut plain);
                    out.push(GuideInline::Code(code.to_string()));
                    index = end + 1;
                    continue;
                }
            }
            plain.push('`');
            index += 1;
            continue;
        }
        if let Some(stripped) = rest.strip_prefix("**") {
            if let Some(rel) = stripped.find("**") {
                let bold = &stripped[..rel];
                if !bold.is_empty() {
                    flush_plain(&mut out, &mut plain);
                    out.push(GuideInline::Bold(bold.to_string()));
                    index += 2 + rel + 2;
                    continue;
                }
            }
            plain.push_str("**");
            index += 2;
            continue;
        }
        plain.push(ch);
        index += ch.len_utf8();
    }
    flush_plain(&mut out, &mut plain);
    out
}

fn flush_plain(out: &mut Vec<GuideInline>, plain: &mut String) {
    if !plain.is_empty() {
        out.push(GuideInline::Text(std::mem::take(plain)));
    }
}

fn slugify(input: &str) -> String {
    let mut slug = String::new();
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                slug.push(lower);
            }
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "section".to_string()
    } else {
        slug
    }
}

fn unique_slug(base: &str, used: &mut HashSet<String>) -> String {
    let base = if base.is_empty() { "section" } else { base };
    let mut candidate = base.to_string();
    let mut counter = 2;
    while used.contains(&candidate) {
        candidate = format!("{base}-{counter}");
        counter += 1;
    }
    used.insert(candidate.clone());
    candidate
}

static DOCUMENTS: LazyLock<Vec<GuideDocument>> = LazyLock::new(|| {
    GUIDE_SOURCES
        .iter()
        .map(|source| parse_markdown(source.id, source.topic, source.path, source.markdown))
        .collect()
});

/// All embedded guide topics parsed once in source order.
pub fn documents() -> &'static [GuideDocument] {
    DOCUMENTS.as_slice()
}

/// Embedded topic metadata and Markdown sources in display order.
pub fn topics() -> &'static [GuideSource] {
    GUIDE_SOURCES
}

/// Topic ids in display order.
pub fn topic_ids() -> Vec<&'static str> {
    GUIDE_SOURCES.iter().map(|source| source.id).collect()
}

/// Look up a guide document by topic id (case-insensitive).
pub fn document(id: &str) -> Option<&'static GuideDocument> {
    documents()
        .iter()
        .find(|doc| doc.id.eq_ignore_ascii_case(id))
}

/// Look up one section within a guide document.
pub fn section(document_id: &str, section_id: &str) -> Option<&'static GuideSection> {
    document(document_id).and_then(|doc| doc.section(section_id))
}

/// Every clickable `localcas` example across all guide topics in display order.
pub fn all_guide_examples() -> Vec<&'static GuideExample> {
    documents()
        .iter()
        .flat_map(|doc| doc.examples.iter())
        .collect()
}

/// Filter guide documents by optional topic id and a case-insensitive,
/// all-token search over title, topic, section body, and example text.
pub fn filter_documents(query: &str, topic: Option<&str>) -> Vec<&'static GuideDocument> {
    documents()
        .iter()
        .filter(|doc| topic_matches(doc, topic))
        .filter(|doc| tokens_match(&document_search_text(doc), query))
        .collect()
}

/// Search sections, returning one hit per matching section in document/display
/// order. All query tokens must match case-insensitively across the document
/// title/topic and the section's title, blocks, and example inputs.
pub fn search_sections(query: &str, topic: Option<&str>) -> Vec<GuideSearchHit> {
    let mut hits = Vec::new();
    for doc in documents() {
        if !topic_matches(doc, topic) {
            continue;
        }
        for section in &doc.sections {
            let haystack = section_search_text(doc, section);
            if tokens_match(&haystack, query) {
                hits.push(GuideSearchHit {
                    document_id: doc.id,
                    document_title: doc.title.clone(),
                    topic: doc.topic,
                    section_id: section.id.clone(),
                    section_title: section.title.clone(),
                    heading_level: section.level,
                });
            }
        }
    }
    hits
}

fn topic_matches(doc: &GuideDocument, topic: Option<&str>) -> bool {
    topic.is_none_or(|topic| {
        doc.id.eq_ignore_ascii_case(topic) || doc.topic.eq_ignore_ascii_case(topic)
    })
}

fn tokens_match(haystack: &str, query: &str) -> bool {
    let haystack = haystack.to_lowercase();
    query
        .split_whitespace()
        .all(|token| haystack.contains(&token.to_lowercase()))
}

fn document_search_text(doc: &GuideDocument) -> String {
    let mut text = format!("{} {} {}", doc.id, doc.topic, doc.title);
    for section in &doc.sections {
        text.push(' ');
        text.push_str(&section.title);
        text.push(' ');
        text.push_str(&section.plain_text());
    }
    text
}

fn section_search_text(doc: &GuideDocument, section: &GuideSection) -> String {
    format!(
        "{} {} {} {} {}",
        doc.id,
        doc.topic,
        doc.title,
        section.title,
        section.plain_text()
    )
}

#[cfg(test)]
#[path = "guide_tests.rs"]
mod tests;
