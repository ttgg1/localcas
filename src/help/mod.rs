mod completion_meta;
mod context;
pub mod examples;
pub mod guide;
mod registry;

pub use context::{
    completion_details, completions, context_key, unit_context_at, unit_context_details,
    UnitContext, UnitContextKind,
};
pub use guide::{
    all_guide_examples, document, documents, filter_documents, parse_markdown, search_sections,
    section, topic_ids, topics, GuideBlock, GuideDocument, GuideExample, GuideInline,
    GuideSearchHit, GuideSection, GuideSource, GUIDE_SOURCES,
};
pub use registry::{all_entries, entry, quick_start, templates};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpExample {
    pub input: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpEntry {
    pub key: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub syntax: &'static [&'static str],
    pub examples: &'static [HelpExample],
    pub sage_equivalent: &'static str,
    pub note: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    pub label: &'static str,
    pub before: &'static str,
    pub after: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Command,
    Function,
    Unit,
    Variable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub text: String,
    pub detail: &'static str,
    pub kind: CompletionKind,
    pub signature: String,
    pub description: &'static str,
    pub example: String,
}

#[cfg(test)]
use context::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod test_support;
