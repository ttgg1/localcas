use crate::cas::registry::builtin_registry;
use crate::cas::{BackendCapabilities, BackendFeature, BackendId};
use crate::help::{self, Template};
use crate::mathlang::CalculationKind;

use super::{HistoryEntry, Outcome};

/// Which help entry the contextual help panel should display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpContext {
    pub key: &'static str,
}

impl HelpContext {
    pub fn new(key: &'static str) -> Self {
        Self { key }
    }
}

impl Default for HelpContext {
    fn default() -> Self {
        Self { key: "quick_start" }
    }
}

/// Synchronized state for the Help panel's collapsed Details disclosure.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HelpDetailsState {
    visible: bool,
    entry_key: String,
    expanded: bool,
}

impl HelpDetailsState {
    /// Synchronize with the current Help visibility and active entry key.
    ///
    /// Details starts collapsed on first open, whenever the entry key changes,
    /// and whenever Help closes. The expanded state is preserved for the same
    /// entry while Help stays visible.
    pub fn sync(&mut self, visible: bool, entry_key: &str) {
        if !visible {
            self.visible = false;
            self.expanded = false;
            return;
        }
        if !self.visible || self.entry_key != entry_key {
            self.expanded = false;
            self.entry_key.clear();
            self.entry_key.push_str(entry_key);
        }
        self.visible = true;
    }

    pub fn expanded(&self) -> bool {
        self.expanded
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }
}

/// Number of example buttons shown in the compact Help panel before Details.
pub const PRIMARY_EXAMPLE_LIMIT: usize = 2;

/// One concise meta line for the compact Help panel header.
pub fn compact_meta_line(category: &str, backend_label: &str) -> String {
    format!("{category} · {backend_label}")
}

/// Split examples into the compact primary set and the remaining Details set.
pub fn split_primary_examples<T>(examples: &[T]) -> (&[T], &[T]) {
    let split = examples.len().min(PRIMARY_EXAMPLE_LIMIT);
    examples.split_at(split)
}

/// Actions collected while rendering the shared help panel.
///
/// The caller applies them after the panel has been drawn (for example in the
/// rail or the Calculator desk drawer).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HelpActions {
    pub load_example: Option<String>,
    pub insert_template: Option<&'static Template>,
    pub open_examples: bool,
    pub open_formulas: bool,
    pub open_constants: bool,
    pub open_guide: bool,
    pub start_tour: bool,
}

/// Render the shared contextual help panel.
///
/// Used by the right help rail and reusable by the Calculator desk drawer.
/// Interactions are collected into `actions`; the caller applies them after
/// drawing.
pub fn help_panel(
    ui: &mut egui::Ui,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
) -> egui::Rect {
    help_panel_with_backend(ui, context, actions, details, BackendId::Sage)
}

/// Render the shared contextual help panel with a short active-backend
/// capability note. Existing Sage help content is always retained.
pub fn help_panel_with_backend(
    ui: &mut egui::Ui,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    backend: BackendId,
) -> egui::Rect {
    let registry = builtin_registry();
    let display_name = registry.display_name(backend);
    let capabilities = registry
        .capabilities(backend)
        .unwrap_or_else(|| BackendCapabilities::for_backend(backend));
    help_panel_with_backend_metadata(
        ui,
        context,
        actions,
        details,
        backend,
        &display_name,
        &capabilities,
    )
}

/// Render the shared contextual help panel using manifest-provided display
/// name and capability metadata for the active backend.
pub fn help_panel_with_backend_metadata(
    ui: &mut egui::Ui,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    backend: BackendId,
    display_name: &str,
    capabilities: &BackendCapabilities,
) -> egui::Rect {
    help_panel_with_backend_metadata_and_note(
        ui,
        context,
        actions,
        details,
        backend,
        display_name,
        capabilities,
        None,
    )
}

/// Render the shared contextual help panel with an optional manifest-specific
/// note (for example a manifest-defined constants catalog).
#[allow(clippy::too_many_arguments)]
pub fn help_panel_with_backend_metadata_and_note(
    ui: &mut egui::Ui,
    context: &HelpContext,
    actions: &mut HelpActions,
    details: &mut HelpDetailsState,
    _backend: BackendId,
    display_name: &str,
    capabilities: &BackendCapabilities,
    manifest_note: Option<&str>,
) -> egui::Rect {
    let entry = help::entry(context.key).unwrap_or_else(help::quick_start);
    details.sync(true, entry.key);
    let support_note = backend_support_note_with(display_name, capabilities);
    let (primary_examples, remaining_examples) = split_primary_examples(entry.examples);

    let output = egui::ScrollArea::vertical()
        .id_salt("localcas_help_panel")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.heading(entry.title);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(compact_meta_line(entry.category, display_name)).weak(),
                )
                .wrap(),
            );
            ui.add_space(2.0);
            ui.add(egui::Label::new(entry.summary).wrap());

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Guided tour")
                    .on_hover_text("Replay the guided tour from the beginning")
                    .clicked()
                {
                    actions.start_tour = true;
                }
                for example in primary_examples {
                    let button =
                        egui::Button::new(egui::RichText::new(example.input).monospace()).wrap();
                    if ui
                        .add(button)
                        .on_hover_text("Try it: load this example into the editor")
                        .clicked()
                    {
                        actions.load_example = Some(example.input.to_string());
                    }
                }
            });

            ui.add_space(6.0);
            let was_expanded = details.expanded();
            let response = ui.scope(|ui| {
                ui.visuals_mut().collapsing_header_frame = true;
                egui::CollapsingHeader::new("Details")
                    .id_salt("localcas_help_details")
                    .open(Some(was_expanded))
                    .show_background(true)
                    .wrap_mode(egui::TextWrapMode::Wrap)
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        ui.strong("Syntax");
                        for form in entry.syntax {
                            ui.add(
                                egui::Label::new(egui::RichText::new(*form).monospace()).wrap(),
                            );
                        }

                        ui.add_space(8.0);
                        ui.strong("Sage:");
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(entry.sage_equivalent).monospace(),
                            )
                            .wrap(),
                        );

                        if !remaining_examples.is_empty() {
                            ui.add_space(8.0);
                            ui.strong("Examples");
                            for example in remaining_examples {
                                let button = egui::Button::new(
                                    egui::RichText::new(example.input).monospace(),
                                )
                                .wrap();
                                if ui.add(button).clicked() {
                                    actions.load_example = Some(example.input.to_string());
                                }
                            }
                        }

                        if let Some(note) = entry.note {
                            ui.add_space(8.0);
                            ui.add(egui::Label::new(egui::RichText::new(note).weak()).wrap());
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.strong("Collections");
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button("Browse examples")
                                .on_hover_text("Open the curated examples catalog")
                                .clicked()
                            {
                                actions.open_examples = true;
                            }
                            if ui
                                .button("Formula collection")
                                .on_hover_text("Browse the physics & math formula collection")
                                .clicked()
                            {
                                actions.open_formulas = true;
                            }
                            if ui
                                .button("Constants catalog")
                                .on_hover_text(
                                    "Browse Sage mathematical constants, SciPy physical constants, Qalculate! constants, and manifest-defined constants catalogs",
                                )
                                .clicked()
                            {
                                actions.open_constants = true;
                            }
                            if ui
                                .button("Guide & reference")
                                .on_hover_text("Browse the offline in-app Guide and reference topics")
                                .clicked()
                            {
                                actions.open_guide = true;
                            }
                        });

                        ui.add_space(8.0);
                        ui.strong("Templates");
                        ui.horizontal_wrapped(|ui| {
                            for template in help::templates() {
                                let button = egui::Button::new(template.label);
                                let response = ui.add(button).on_hover_text(format!(
                                    "Insert `{}` … `{}`",
                                    template.before, template.after
                                ));
                                if response.clicked() {
                                    actions.insert_template = Some(template);
                                }
                            }
                        });

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add(
                            egui::Label::new(egui::RichText::new(support_note).weak()).wrap(),
                        );
                        if let Some(note) = manifest_note {
                            ui.add(egui::Label::new(egui::RichText::new(note).weak()).wrap());
                        }
                    })
            });
            if response.inner.header_response.clicked() {
                details.set_expanded(!was_expanded);
                ui.ctx().request_repaint();
            }
        });
    output.inner_rect
}

/// Short capability note with explicit manifest metadata.
pub fn backend_support_note_with(display_name: &str, capabilities: &BackendCapabilities) -> String {
    let unsupported: Vec<&str> = BackendFeature::ALL
        .iter()
        .filter(|feature| !capabilities.supports(**feature))
        .map(|feature| feature.label())
        .collect();
    if unsupported.is_empty() {
        format!("Active backend: {display_name} — all localcas features are supported.")
    } else {
        format!(
            "Active backend: {display_name} — unavailable features: {}. Select SageMath in Settings to use them.",
            unsupported.join(", ")
        )
    }
}

/// Short capability note shown at the top of the shared help panel.
pub fn backend_support_note(backend: BackendId) -> String {
    let registry = builtin_registry();
    let display_name = registry.display_name(backend);
    let capabilities = registry
        .capabilities(backend)
        .unwrap_or_else(|| BackendCapabilities::for_backend(backend));
    backend_support_note_with(&display_name, &capabilities)
}

/// Clamp a byte offset to the nearest char boundary at or before it.
pub fn clamp_char_boundary_down(input: &str, offset: usize) -> usize {
    let mut offset = offset.min(input.len());
    while offset > 0 && !input.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Convert a character index from a text cursor into a clamped byte offset.
pub fn byte_offset_from_char(input: &str, char_index: usize) -> usize {
    input
        .char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(input.len())
}

/// Convert a byte offset into a character index for setting a text cursor.
pub fn char_index_from_byte(input: &str, byte_offset: usize) -> usize {
    let byte = clamp_char_boundary_down(input, byte_offset);
    input[..byte].chars().count()
}

/// Identifier prefix immediately before the cursor, plus its byte start.
///
/// Word characters are ASCII alphanumerics/underscore and alphabetic letters
/// (including Greek). Mid-character byte offsets snap back to a char boundary.
pub fn current_word(input: &str, cursor_byte: usize) -> (String, usize) {
    let cursor = clamp_char_boundary_down(input, cursor_byte);
    let mut start = cursor;
    for (index, ch) in input[..cursor].char_indices().rev() {
        if is_word_char(ch) {
            start = index;
        } else {
            break;
        }
    }
    (input[start..cursor].to_string(), start)
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch.is_alphabetic()
}

/// Insert `before` at the cursor and `after` right after it.
///
/// Returns the new text and the byte cursor position immediately after
/// `before` (between the prefix and suffix placeholders).
pub fn insert_template(input: &str, cursor_byte: usize, template: &Template) -> (String, usize) {
    let cursor = clamp_char_boundary_down(input, cursor_byte);
    let mut out = String::with_capacity(input.len() + template.before.len() + template.after.len());
    out.push_str(&input[..cursor]);
    out.push_str(template.before);
    out.push_str(template.after);
    out.push_str(&input[cursor..]);
    (out, cursor + template.before.len())
}

/// Resolve the help context key for the current input and cursor position.
pub fn context_key_for(input: &str, cursor_byte: Option<usize>) -> &'static str {
    context_key_for_with_prefix(input, cursor_byte, "sage:")
}

/// Resolve the help context key using the active manifest raw prefix.
pub fn context_key_for_with_prefix(
    input: &str,
    cursor_byte: Option<usize>,
    raw_prefix: &str,
) -> &'static str {
    if input.trim().is_empty() {
        return "quick_start";
    }
    if !raw_prefix.is_empty() && input.trim_start().starts_with(raw_prefix) {
        return "raw_sage";
    }
    help::context_key(input, cursor_byte.unwrap_or(input.len()))
}

/// Collect unique session variable and constant names from successful history
/// entries in order.
pub fn session_var_names(entries: &[HistoryEntry]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut names = Vec::new();
    for entry in entries {
        if !matches!(&entry.outcome, Outcome::Value { .. } | Outcome::Plot { .. }) {
            continue;
        }
        let name = match &entry.kind {
            CalculationKind::Assignment { name } | CalculationKind::Constant { name } => name,
            _ => continue,
        };
        if !name.is_empty() && seen.insert(name.clone()) {
            names.push(name.clone());
        }
    }
    names
}

/// Replace `word_start..cursor` with `replacement`, returning the new text and
/// cursor byte position after the replacement.
pub fn replace_completion(
    input: &str,
    cursor_byte: usize,
    word_start: usize,
    replacement: &str,
) -> (String, usize) {
    let cursor = clamp_char_boundary_down(input, cursor_byte);
    let start = clamp_char_boundary_down(input, word_start.min(cursor));
    let mut out = String::with_capacity(input.len() + replacement.len());
    out.push_str(&input[..start]);
    out.push_str(replacement);
    out.push_str(&input[cursor..]);
    (out, start + replacement.len())
}

#[cfg(test)]
#[path = "help_panel_tests.rs"]
mod tests;
